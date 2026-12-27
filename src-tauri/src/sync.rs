use rusqlite::{params, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::{get_meta, now_iso, remote_wins_lww, set_meta, DbState};
use crate::errors::{AppError, AppResult};
use crate::keyring_store::get_sync_token;
use crate::models::{Customer, Product, SyncOutboxItem, SyncRunResult};

#[derive(Debug, Serialize)]
struct SyncPushPayload {
    device_id: String,
    cursor: Option<String>,
    mutations: Vec<SyncMutation>,
}

#[derive(Debug, Serialize)]
struct SyncMutation {
    idempotency_key: String,
    entity_type: String,
    entity_id: String,
    operation: String,
    device_id: String,
    updated_at: String,
    payload: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct SyncResponse {
    accepted_keys: Vec<String>,
    #[serde(default)]
    rejected: Vec<RejectedMutation>,
    #[serde(default)]
    remote_products: Vec<Product>,
    #[serde(default)]
    remote_customers: Vec<Customer>,
    next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RejectedMutation {
    idempotency_key: String,
    reason: String,
}

/// Performs a real HTTP sync against the Next.js/Supabase PostgreSQL endpoint:
/// 1. Reads API bearer token from the OS keyring (never plaintext SQLite).
/// 2. Sends pending `sync_outbox` mutations with idempotency keys.
/// 3. Applies pulled remote product updates/tombstones with deterministic LWW.
/// 4. Logs every divergence into `sync_conflicts` for inspection.
pub async fn run_sync(state: &DbState, endpoint_url: &str) -> AppResult<SyncRunResult> {
    let endpoint = endpoint_url.trim().trim_end_matches('/');
    if endpoint.is_empty() {
        return Err(AppError::Validation(
            "Sync endpoint URL is required (e.g. https://your-app.vercel.app/api/sync)".into(),
        ));
    }

    let token = get_sync_token()?.ok_or_else(|| {
        AppError::Keyring(
            "No sync API token found in OS keyring. Configure your token in Sync Settings.".into(),
        )
    })?;

    let (pending, cursor, device_id) = {
        let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, idempotency_key, entity_type, entity_id, operation, payload_json,
                    status, retry_count, last_error, device_id, entity_updated_at, created_at, synced_at
             FROM sync_outbox
             WHERE status IN ('PENDING', 'FAILED')
             ORDER BY created_at ASC
             LIMIT 100",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(SyncOutboxItem {
                    id: r.get(0)?,
                    idempotency_key: r.get(1)?,
                    entity_type: r.get(2)?,
                    entity_id: r.get(3)?,
                    operation: r.get(4)?,
                    payload_json: r.get(5)?,
                    status: r.get(6)?,
                    retry_count: r.get(7)?,
                    last_error: r.get(8)?,
                    device_id: r.get(9)?,
                    entity_updated_at: r.get(10)?,
                    created_at: r.get(11)?,
                    synced_at: r.get(12)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let cursor = get_meta(&conn, "sync_cursor")?;
        (rows, cursor, state.device_id.clone())
    };

    let mutations: Vec<SyncMutation> = pending
        .iter()
        .map(|item| SyncMutation {
            idempotency_key: item.idempotency_key.clone(),
            entity_type: item.entity_type.clone(),
            entity_id: item.entity_id.clone(),
            operation: item.operation.clone(),
            device_id: item.device_id.clone(),
            updated_at: item.entity_updated_at.clone(),
            payload: serde_json::from_str(&item.payload_json).unwrap_or(serde_json::Value::Null),
        })
        .collect();

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))?;

    let response = client
        .post(endpoint)
        .bearer_auth(token)
        .header("X-LedgerDesk-Device", &device_id)
        .json(&SyncPushPayload {
            device_id,
            cursor,
            mutations,
        })
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Sync request failed: {e}")))?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        return Err(AppError::Network(format!(
            "Sync server returned HTTP {status}: {body}"
        )));
    }

    let sync_res: SyncResponse = response
        .json()
        .await
        .map_err(|e| AppError::Network(format!("Invalid sync response payload: {e}")))?;

    let mut conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ts = now_iso();

    let mut pushed = 0usize;
    for key in &sync_res.accepted_keys {
        pushed += tx.execute(
            "UPDATE sync_outbox SET status = 'SYNCED', synced_at = ?1, last_error = NULL
             WHERE idempotency_key = ?2",
            params![ts, key],
        )?;
    }

    let mut failed = 0usize;
    for rej in &sync_res.rejected {
        failed += tx.execute(
            "UPDATE sync_outbox
             SET status = 'FAILED', retry_count = retry_count + 1, last_error = ?1
             WHERE idempotency_key = ?2",
            params![rej.reason, rej.idempotency_key],
        )?;
    }

    let mut pulled = 0usize;
    let mut conflicts = 0usize;

    for remote in &sync_res.remote_products {
        let local_opt: Option<(String, String, String)> = tx
            .query_row(
                "SELECT updated_at, device_id,
                        json_object(
                            'id', id, 'sku', sku, 'name', name,
                            'stock_qty', stock_qty, 'unit_price', unit_price,
                            'deleted_at', deleted_at, 'version', version
                        )
                 FROM products WHERE id = ?1",
                params![remote.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;

        if let Some((local_updated_at, local_device_id, local_payload)) = local_opt {
            let remote_json = serde_json::to_string(remote).unwrap_or_default();
            if local_updated_at != remote.updated_at || local_device_id != remote.device_id {
                let remote_wins = remote_wins_lww(
                    &local_updated_at,
                    &local_device_id,
                    &remote.updated_at,
                    &remote.device_id,
                );
                let (resolution, win_dev, win_ts, lose_dev, lose_ts) = if remote_wins {
                    (
                        "REMOTE_WINS_LWW",
                        &remote.device_id,
                        &remote.updated_at,
                        &local_device_id,
                        &local_updated_at,
                    )
                } else {
                    (
                        "LOCAL_WINS_LWW",
                        &local_device_id,
                        &local_updated_at,
                        &remote.device_id,
                        &remote.updated_at,
                    )
                };

                tx.execute(
                    "INSERT INTO sync_conflicts (
                        id, entity_type, entity_id, resolution,
                        winner_device_id, winner_updated_at,
                        loser_device_id, loser_updated_at,
                        local_payload, remote_payload, created_at
                     ) VALUES (?1, 'product', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        format!("cnf-{}", Uuid::new_v4()),
                        remote.id,
                        resolution,
                        win_dev,
                        win_ts,
                        lose_dev,
                        lose_ts,
                        local_payload,
                        remote_json,
                        ts,
                    ],
                )?;
                conflicts += 1;

                if !remote_wins {
                    continue;
                }
            } else {
                continue;
            }
        }

        tx.execute(
            "INSERT INTO products (
                id, sku, barcode, name, category, hsn_code, unit,
                unit_price, purchase_cost, gst_rate, stock_qty, reorder_level,
                is_active, version, device_id, deleted_at, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
             ON CONFLICT(id) DO UPDATE SET
                sku = excluded.sku,
                barcode = excluded.barcode,
                name = excluded.name,
                category = excluded.category,
                hsn_code = excluded.hsn_code,
                unit = excluded.unit,
                unit_price = excluded.unit_price,
                purchase_cost = excluded.purchase_cost,
                gst_rate = excluded.gst_rate,
                stock_qty = excluded.stock_qty,
                reorder_level = excluded.reorder_level,
                is_active = excluded.is_active,
                version = excluded.version,
                device_id = excluded.device_id,
                deleted_at = excluded.deleted_at,
                updated_at = excluded.updated_at",
            params![
                remote.id,
                remote.sku,
                remote.barcode,
                remote.name,
                remote.category,
                remote.hsn_code,
                remote.unit,
                remote.unit_price,
                remote.purchase_cost,
                remote.gst_rate,
                remote.stock_qty,
                remote.reorder_level,
                if remote.deleted_at.is_some() { 0 } else { remote.is_active },
                remote.version,
                remote.device_id,
                remote.deleted_at,
                remote.created_at,
                remote.updated_at,
            ],
        )?;
        pulled += 1;
    }

    // Apply remote customer deltas (including Udhaar balances & tombstones) via LWW.
    for remote in &sync_res.remote_customers {
        let local_opt: Option<(String, String, String)> = tx
            .query_row(
                "SELECT updated_at, device_id,
                        json_object(
                            'id', id, 'name', name, 'phone', phone,
                            'outstanding_balance', outstanding_balance,
                            'credit_limit', credit_limit, 'deleted_at', deleted_at
                        )
                 FROM customers WHERE id = ?1",
                params![remote.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;

        if let Some((local_updated_at, local_device_id, local_payload)) = local_opt {
            let remote_json = serde_json::to_string(remote).unwrap_or_default();
            if local_updated_at != remote.updated_at || local_device_id != remote.device_id {
                let remote_wins = remote_wins_lww(
                    &local_updated_at,
                    &local_device_id,
                    &remote.updated_at,
                    &remote.device_id,
                );
                let (resolution, win_dev, win_ts, lose_dev, lose_ts) = if remote_wins {
                    (
                        "REMOTE_WINS_LWW",
                        &remote.device_id,
                        &remote.updated_at,
                        &local_device_id,
                        &local_updated_at,
                    )
                } else {
                    (
                        "LOCAL_WINS_LWW",
                        &local_device_id,
                        &local_updated_at,
                        &remote.device_id,
                        &remote.updated_at,
                    )
                };
                tx.execute(
                    "INSERT INTO sync_conflicts (
                        id, entity_type, entity_id, resolution,
                        winner_device_id, winner_updated_at,
                        loser_device_id, loser_updated_at,
                        local_payload, remote_payload, created_at
                     ) VALUES (?1, 'customer', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        format!("cnf-{}", Uuid::new_v4()),
                        remote.id,
                        resolution,
                        win_dev,
                        win_ts,
                        lose_dev,
                        lose_ts,
                        local_payload,
                        remote_json,
                        ts,
                    ],
                )?;
                conflicts += 1;
                if !remote_wins {
                    continue;
                }
            } else {
                continue;
            }
        }

        tx.execute(
            "INSERT INTO customers (
                id, name, phone, gstin, place_of_supply, credit_limit,
                outstanding_balance, version, device_id, deleted_at, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                phone = excluded.phone,
                gstin = excluded.gstin,
                place_of_supply = excluded.place_of_supply,
                credit_limit = excluded.credit_limit,
                outstanding_balance = excluded.outstanding_balance,
                version = excluded.version,
                device_id = excluded.device_id,
                deleted_at = excluded.deleted_at,
                updated_at = excluded.updated_at",
            params![
                remote.id,
                remote.name,
                remote.phone,
                remote.gstin,
                remote.place_of_supply,
                remote.credit_limit,
                remote.outstanding_balance,
                remote.version,
                remote.device_id,
                remote.deleted_at,
                remote.created_at,
                remote.updated_at,
            ],
        )?;
        pulled += 1;
    }

    if let Some(ref next) = sync_res.next_cursor {
        set_meta(&tx, "sync_cursor", next)?;
    }

    tx.commit()?;

    Ok(SyncRunResult {
        pushed,
        pulled,
        conflicts,
        failed,
        cursor: sync_res.next_cursor,
        message: format!(
            "Synced: {pushed} pushed, {pulled} pulled, {conflicts} LWW conflict(s), {failed} failed"
        ),
    })
}

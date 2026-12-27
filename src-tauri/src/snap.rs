use std::path::PathBuf;

use base64::Engine;
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use uuid::Uuid;

use crate::db::{map_product, now_iso, queue_outbox_tx, round2, DbState, PRODUCT_SELECT};
use crate::errors::{AppError, AppResult};
use crate::keyring_store::get_ai_api_key;
use crate::models::{
    CommitPurchaseBillInput, ExtractedBillItemInput, Product, PurchaseBill, PurchaseBillItem,
    PurchaseCostHistory, QueuePurchaseBillInput,
};

/// Computes landed unit cost (including GST) and profit margin vs selling price.
/// Returns `(landed_unit_cost, profit_margin_inr, profit_margin_pct)`.
pub fn compute_landed_margin(
    unit_purchase_price: f64,
    gst_rate: f64,
    selling_price: f64,
) -> (f64, f64, f64) {
    let landed = round2(unit_purchase_price * (1.0 + gst_rate / 100.0));
    let margin_inr = round2(selling_price - landed);
    let margin_pct = if selling_price > 0.0 {
        round2((margin_inr / selling_price) * 100.0)
    } else {
        0.0
    };
    (landed, margin_inr, margin_pct)
}

pub fn queue_purchase_bill(
    state: &DbState,
    bills_dir: PathBuf,
    input: QueuePurchaseBillInput,
) -> AppResult<PurchaseBill> {
    if input.supplier_name.trim().is_empty() {
        return Err(AppError::Validation("Supplier name is required".into()));
    }

    let bill_id = format!("pb-{}", Uuid::new_v4());
    let mut image_path: Option<String> = None;

    if let Some(ref b64) = input.image_base64 {
        let stripped = b64
            .split_once(',')
            .map(|(_, rest)| rest)
            .unwrap_or(b64.as_str())
            .trim();
        if !stripped.is_empty() {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(stripped)
                .map_err(|e| AppError::Validation(format!("Invalid base64 bill image: {e}")))?;
            std::fs::create_dir_all(&bills_dir)?;
            let ext = input
                .image_ext
                .as_deref()
                .unwrap_or("jpg")
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>();
            let path = bills_dir.join(format!(
                "{bill_id}.{}",
                if ext.is_empty() { "jpg" } else { &ext }
            ));
            std::fs::write(&path, bytes)?;
            image_path = Some(path.to_string_lossy().to_string());
        }
    }

    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let ts = now_iso();
    conn.execute(
        "INSERT INTO purchase_bills (
            id, supplier_name, bill_number, bill_date, image_path,
            status, total_cost, notes, device_id, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, 'QUEUED_OFFLINE', 0, ?6, ?7, ?8, ?8)",
        params![
            bill_id,
            input.supplier_name.trim(),
            input.bill_number,
            input.bill_date,
            image_path,
            input.notes,
            state.device_id,
            ts,
        ],
    )?;

    Ok(PurchaseBill {
        id: bill_id,
        supplier_name: input.supplier_name.trim().to_string(),
        bill_number: input.bill_number,
        bill_date: input.bill_date,
        image_path,
        status: "QUEUED_OFFLINE".into(),
        total_cost: 0.0,
        notes: input.notes,
        device_id: state.device_id.clone(),
        created_at: ts.clone(),
        updated_at: ts,
        items: Vec::new(),
    })
}

/// Extracts structured line items from a queued purchase bill image via an
/// OpenAI-compatible Vision API endpoint. The AI API key is read strictly from
/// the OS keyring inside Rust and never exposed to the WebView.
pub async fn extract_bill_with_vision(
    state: &DbState,
    bill_id: &str,
    vision_endpoint: &str,
    model: &str,
) -> AppResult<Vec<ExtractedBillItemInput>> {
    let api_key = get_ai_api_key()?.ok_or_else(|| {
        AppError::Keyring(
            "No Snap-to-Stock AI API key stored in OS keyring. Add one in Settings or enter rows manually.".into(),
        )
    })?;

    let image_path: String = {
        let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
        conn.query_row(
            "SELECT image_path FROM purchase_bills WHERE id = ?1",
            params![bill_id],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten()
        .ok_or_else(|| AppError::Validation("This purchase bill has no attached image".into()))?
    };

    let bytes = std::fs::read(&image_path)?;
    let mime = if image_path.ends_with(".png") {
        "image/png"
    } else if image_path.ends_with(".webp") {
        "image/webp"
    } else {
        "image/jpeg"
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let data_url = format!("data:{mime};base64,{b64}");

    let prompt = "Extract all purchase bill/challan line items as strict JSON: {\"items\":[{\"name\":\"\",\"sku\":\"\",\"hsn_code\":\"\",\"gst_rate\":18,\"qty\":1,\"unit\":\"pcs\",\"unit_purchase_price\":0,\"selling_price\":0,\"batch_no\":null,\"expiry_date\":null}]}. Return JSON only.";

    let payload = serde_json::json!({
        "model": if model.trim().is_empty() { "gpt-4o-mini" } else { model.trim() },
        "response_format": { "type": "json_object" },
        "messages": [{
            "role": "user",
            "content": [
                { "type": "text", "text": prompt },
                { "type": "image_url", "image_url": { "url": data_url } }
            ]
        }]
    });

    let endpoint = if vision_endpoint.trim().is_empty() {
        "https://api.openai.com/v1/chat/completions"
    } else {
        vision_endpoint.trim()
    };

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))?;

    let resp = client
        .post(endpoint)
        .bearer_auth(api_key)
        .json(&payload)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Vision OCR request failed: {e}")))?;

    if !resp.status().is_success() {
        let code = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Network(format!(
            "Vision API returned HTTP {code}: {body}"
        )));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| AppError::Network(format!("Invalid Vision JSON response: {e}")))?;

    let raw_content = json["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| AppError::Validation("Vision API response missing message content".into()))?;

    #[derive(serde::Deserialize)]
    struct Wrapper {
        items: Vec<ExtractedBillItemInput>,
    }

    let parsed: Wrapper = serde_json::from_str(raw_content).map_err(|e| {
        AppError::Validation(format!("Could not parse extracted items JSON: {e}"))
    })?;

    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    conn.execute(
        "UPDATE purchase_bills SET status = 'EXTRACTED', updated_at = ?1 WHERE id = ?2",
        params![now_iso(), bill_id],
    )?;

    Ok(parsed.items)
}

/// Atomically commits reviewed Snap-to-Stock rows into SQLite WAL:
/// creates/updates products, increments stock, records `purchase_cost_history`,
/// computes authoritative per-item profit margin, and queues `sync_outbox`.
pub fn commit_purchase_bill(
    state: &DbState,
    input: CommitPurchaseBillInput,
) -> AppResult<PurchaseBill> {
    if input.items.is_empty() {
        return Err(AppError::Validation(
            "Purchase bill must contain at least one confirmed item".into(),
        ));
    }

    let mut conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ts = now_iso();

    let exists: Option<String> = tx
        .query_row(
            "SELECT id FROM purchase_bills WHERE id = ?1",
            params![input.bill_id],
            |r| r.get(0),
        )
        .optional()?;

    if exists.is_none() {
        tx.execute(
            "INSERT INTO purchase_bills (
                id, supplier_name, bill_number, bill_date, image_path,
                status, total_cost, notes, device_id, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, NULL, 'EXTRACTED', 0, NULL, ?5, ?6, ?6)",
            params![
                input.bill_id,
                input.supplier_name.trim(),
                input.bill_number,
                input.bill_date,
                state.device_id,
                ts,
            ],
        )?;
    }

    let mut total_cost = 0.0;
    let mut committed_items = Vec::with_capacity(input.items.len());

    for row in &input.items {
        if row.name.trim().is_empty() || row.sku.trim().is_empty() || row.qty <= 0.0 {
            return Err(AppError::Validation(
                "Each purchase item requires name, SKU, and qty > 0".into(),
            ));
        }

        let (landed, margin_inr, margin_pct) =
            compute_landed_margin(row.unit_purchase_price, row.gst_rate, row.selling_price);
        let line_cost = round2(landed * row.qty);
        total_cost = round2(total_cost + line_cost);

        let existing_prod: Option<Product> = tx
            .query_row(
                &format!("{PRODUCT_SELECT} WHERE LOWER(sku) = LOWER(?1) LIMIT 1"),
                params![row.sku.trim()],
                map_product,
            )
            .optional()?;

        let product_id = match existing_prod {
            Some(p) => {
                tx.execute(
                    "UPDATE products
                     SET name = ?1, hsn_code = ?2, gst_rate = ?3,
                         unit_price = ?4, purchase_cost = ?5,
                         stock_qty = stock_qty + ?6, is_active = 1, deleted_at = NULL,
                         version = version + 1, device_id = ?7, updated_at = ?8
                     WHERE id = ?9",
                    params![
                        row.name.trim(),
                        row.hsn_code.trim(),
                        round2(row.gst_rate),
                        round2(row.selling_price),
                        landed,
                        round2(row.qty),
                        state.device_id,
                        ts,
                        p.id,
                    ],
                )?;
                p.id
            }
            None => {
                let new_id = format!("prd-{}", Uuid::new_v4());
                tx.execute(
                    "INSERT INTO products (
                        id, sku, barcode, name, category, hsn_code, unit,
                        unit_price, purchase_cost, gst_rate, stock_qty, reorder_level,
                        is_active, version, device_id, deleted_at, created_at, updated_at
                     ) VALUES (?1, ?2, NULL, ?3, 'Purchased', ?4, ?5, ?6, ?7, ?8, ?9, 5, 1, 1, ?10, NULL, ?11, ?11)",
                    params![
                        new_id,
                        row.sku.trim(),
                        row.name.trim(),
                        row.hsn_code.trim(),
                        if row.unit.trim().is_empty() { "pcs" } else { row.unit.trim() },
                        round2(row.selling_price),
                        landed,
                        round2(row.gst_rate),
                        round2(row.qty),
                        state.device_id,
                        ts,
                    ],
                )?;
                new_id
            }
        };

        let updated_prod: Product = tx.query_row(
            &format!("{PRODUCT_SELECT} WHERE id = ?1"),
            params![product_id],
            map_product,
        )?;
        queue_outbox_tx(
            &tx,
            "product",
            &updated_prod.id,
            "UPSERT",
            &format!(
                "product:{}:snap:v{}:{}",
                updated_prod.id, updated_prod.version, state.device_id
            ),
            &serde_json::to_string(&updated_prod)?,
            &state.device_id,
            &ts,
        )?;

        let item_id = format!("pbi-{}", Uuid::new_v4());
        tx.execute(
            "INSERT INTO purchase_bill_items (
                id, bill_id, product_id, name, sku, hsn_code, gst_rate, qty, unit,
                unit_purchase_price, selling_price, landed_unit_cost,
                profit_margin_inr, profit_margin_pct, batch_no, expiry_date
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
                item_id,
                input.bill_id,
                product_id,
                row.name.trim(),
                row.sku.trim(),
                row.hsn_code.trim(),
                round2(row.gst_rate),
                round2(row.qty),
                row.unit.trim(),
                round2(row.unit_purchase_price),
                round2(row.selling_price),
                landed,
                margin_inr,
                margin_pct,
                row.batch_no,
                row.expiry_date,
            ],
        )?;

        tx.execute(
            "INSERT INTO purchase_cost_history (
                id, product_id, bill_id, supplier_name, unit_purchase_price, gst_rate,
                landed_unit_cost, selling_price_at_purchase, profit_margin_inr,
                profit_margin_pct, qty, batch_no, expiry_date, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                format!("pch-{}", Uuid::new_v4()),
                product_id,
                input.bill_id,
                input.supplier_name.trim(),
                round2(row.unit_purchase_price),
                round2(row.gst_rate),
                landed,
                round2(row.selling_price),
                margin_inr,
                margin_pct,
                round2(row.qty),
                row.batch_no,
                row.expiry_date,
                ts,
            ],
        )?;

        committed_items.push(PurchaseBillItem {
            id: item_id,
            bill_id: input.bill_id.clone(),
            product_id: Some(product_id),
            name: row.name.trim().to_string(),
            sku: row.sku.trim().to_string(),
            hsn_code: row.hsn_code.trim().to_string(),
            gst_rate: round2(row.gst_rate),
            qty: round2(row.qty),
            unit: row.unit.trim().to_string(),
            unit_purchase_price: round2(row.unit_purchase_price),
            selling_price: round2(row.selling_price),
            landed_unit_cost: landed,
            profit_margin_inr: margin_inr,
            profit_margin_pct: margin_pct,
            batch_no: row.batch_no.clone(),
            expiry_date: row.expiry_date.clone(),
        });
    }

    tx.execute(
        "UPDATE purchase_bills
         SET supplier_name = ?1, bill_number = ?2, bill_date = ?3,
             status = 'COMMITTED', total_cost = ?4, updated_at = ?5
         WHERE id = ?6",
        params![
            input.supplier_name.trim(),
            input.bill_number,
            input.bill_date,
            total_cost,
            ts,
            input.bill_id,
        ],
    )?;

    let bill = PurchaseBill {
        id: input.bill_id.clone(),
        supplier_name: input.supplier_name.trim().to_string(),
        bill_number: input.bill_number,
        bill_date: input.bill_date,
        image_path: None,
        status: "COMMITTED".into(),
        total_cost,
        notes: None,
        device_id: state.device_id.clone(),
        created_at: ts.clone(),
        updated_at: ts.clone(),
        items: committed_items,
    };

    queue_outbox_tx(
        &tx,
        "purchase_bill",
        &bill.id,
        "UPSERT",
        &format!("purchase_bill:{}:commit:{}", bill.id, state.device_id),
        &serde_json::to_string(&bill)?,
        &state.device_id,
        &ts,
    )?;

    tx.commit()?;
    Ok(bill)
}

pub fn list_purchase_bills(state: &DbState) -> AppResult<Vec<PurchaseBill>> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let mut stmt = conn.prepare(
        "SELECT id, supplier_name, bill_number, bill_date, image_path, status,
                total_cost, notes, device_id, created_at, updated_at
         FROM purchase_bills ORDER BY created_at DESC LIMIT 50",
    )?;
    let bills = stmt
        .query_map([], |r| {
            Ok(PurchaseBill {
                id: r.get(0)?,
                supplier_name: r.get(1)?,
                bill_number: r.get(2)?,
                bill_date: r.get(3)?,
                image_path: r.get(4)?,
                status: r.get(5)?,
                total_cost: r.get(6)?,
                notes: r.get(7)?,
                device_id: r.get(8)?,
                created_at: r.get(9)?,
                updated_at: r.get(10)?,
                items: Vec::new(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(bills)
}

pub fn list_cost_history(state: &DbState, product_id: Option<String>) -> AppResult<Vec<PurchaseCostHistory>> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let (sql, bind): (&str, Vec<String>) = match product_id {
        Some(pid) => (
            "SELECT id, product_id, bill_id, supplier_name, unit_purchase_price, gst_rate,
                    landed_unit_cost, selling_price_at_purchase, profit_margin_inr,
                    profit_margin_pct, qty, batch_no, expiry_date, created_at
             FROM purchase_cost_history WHERE product_id = ?1 ORDER BY created_at DESC LIMIT 100",
            vec![pid],
        ),
        None => (
            "SELECT id, product_id, bill_id, supplier_name, unit_purchase_price, gst_rate,
                    landed_unit_cost, selling_price_at_purchase, profit_margin_inr,
                    profit_margin_pct, qty, batch_no, expiry_date, created_at
             FROM purchase_cost_history ORDER BY created_at DESC LIMIT 100",
            vec![],
        ),
    };
    let mut stmt = conn.prepare(sql)?;
    let rows = if bind.is_empty() {
        stmt.query_map([], map_history)?
            .collect::<Result<Vec<_>, _>>()?
    } else {
        stmt.query_map(params![bind[0]], map_history)?
            .collect::<Result<Vec<_>, _>>()?
    };
    Ok(rows)
}

fn map_history(r: &rusqlite::Row<'_>) -> rusqlite::Result<PurchaseCostHistory> {
    Ok(PurchaseCostHistory {
        id: r.get(0)?,
        product_id: r.get(1)?,
        bill_id: r.get(2)?,
        supplier_name: r.get(3)?,
        unit_purchase_price: r.get(4)?,
        gst_rate: r.get(5)?,
        landed_unit_cost: r.get(6)?,
        selling_price_at_purchase: r.get(7)?,
        profit_margin_inr: r.get(8)?,
        profit_margin_pct: r.get(9)?,
        qty: r.get(10)?,
        batch_no: r.get(11)?,
        expiry_date: r.get(12)?,
        created_at: r.get(13)?,
    })
}

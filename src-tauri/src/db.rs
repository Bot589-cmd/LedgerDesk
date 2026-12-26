use std::path::PathBuf;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use uuid::Uuid;

use crate::errors::{AppError, AppResult};
use crate::models::{
    CreateInvoiceInput, DbStatus, Invoice, InvoiceLineItem, Product, SyncConflict, SyncOutboxItem,
    UpsertProductInput,
};

pub struct DbState {
    pub conn: Mutex<Connection>,
    pub db_path: PathBuf,
    pub device_id: String,
}

pub fn round2(v: f64) -> f64 {
    ((v + f64::EPSILON) * 100.0).round() / 100.0
}

pub fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn open_and_migrate(db_path: PathBuf) -> AppResult<DbState> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let conn = Connection::open(&db_path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "busy_timeout", 5000i64)?;

    run_migrations(&conn)?;

    let device_id = ensure_device_id(&conn)?;

    Ok(DbState {
        conn: Mutex::new(conn),
        db_path,
        device_id,
    })
}

fn run_migrations(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        r#"
CREATE TABLE IF NOT EXISTS _meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS products (
    id TEXT PRIMARY KEY,
    sku TEXT NOT NULL UNIQUE,
    barcode TEXT UNIQUE,
    name TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'General',
    hsn_code TEXT NOT NULL DEFAULT '',
    unit TEXT NOT NULL DEFAULT 'pcs',
    unit_price REAL NOT NULL CHECK (unit_price >= 0),
    gst_rate REAL NOT NULL DEFAULT 18.0 CHECK (gst_rate >= 0 AND gst_rate <= 28),
    stock_qty REAL NOT NULL DEFAULT 0 CHECK (stock_qty >= 0),
    reorder_level REAL NOT NULL DEFAULT 5 CHECK (reorder_level >= 0),
    is_active INTEGER NOT NULL DEFAULT 1,
    version INTEGER NOT NULL DEFAULT 1,
    device_id TEXT NOT NULL DEFAULT 'local',
    deleted_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_products_barcode ON products(barcode);
CREATE INDEX IF NOT EXISTS idx_products_name ON products(name);
CREATE INDEX IF NOT EXISTS idx_products_updated_at ON products(updated_at);

CREATE TABLE IF NOT EXISTS invoices (
    id TEXT PRIMARY KEY,
    invoice_number TEXT NOT NULL UNIQUE,
    customer_name TEXT NOT NULL DEFAULT 'Walk-in Customer',
    customer_gstin TEXT,
    customer_phone TEXT,
    place_of_supply TEXT NOT NULL DEFAULT '27-Maharashtra',
    is_interstate INTEGER NOT NULL DEFAULT 0,
    subtotal REAL NOT NULL DEFAULT 0,
    cgst_total REAL NOT NULL DEFAULT 0,
    sgst_total REAL NOT NULL DEFAULT 0,
    igst_total REAL NOT NULL DEFAULT 0,
    discount_total REAL NOT NULL DEFAULT 0,
    grand_total REAL NOT NULL DEFAULT 0,
    payment_method TEXT NOT NULL DEFAULT 'CASH',
    status TEXT NOT NULL DEFAULT 'PAID',
    device_id TEXT NOT NULL DEFAULT 'local',
    deleted_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_invoices_created_at ON invoices(created_at DESC);

CREATE TABLE IF NOT EXISTS invoice_items (
    id TEXT PRIMARY KEY,
    invoice_id TEXT NOT NULL,
    product_id TEXT NOT NULL,
    product_name TEXT NOT NULL,
    sku TEXT NOT NULL,
    hsn_code TEXT NOT NULL DEFAULT '',
    qty REAL NOT NULL CHECK (qty > 0),
    unit TEXT NOT NULL DEFAULT 'pcs',
    unit_price REAL NOT NULL CHECK (unit_price >= 0),
    discount REAL NOT NULL DEFAULT 0 CHECK (discount >= 0),
    taxable_value REAL NOT NULL,
    gst_rate REAL NOT NULL DEFAULT 18.0,
    cgst_amount REAL NOT NULL DEFAULT 0,
    sgst_amount REAL NOT NULL DEFAULT 0,
    igst_amount REAL NOT NULL DEFAULT 0,
    line_total REAL NOT NULL,
    FOREIGN KEY (invoice_id) REFERENCES invoices(id) ON DELETE CASCADE,
    FOREIGN KEY (product_id) REFERENCES products(id) ON DELETE RESTRICT
);

CREATE INDEX IF NOT EXISTS idx_invoice_items_invoice_id ON invoice_items(invoice_id);

CREATE TABLE IF NOT EXISTS sync_outbox (
    id TEXT PRIMARY KEY,
    idempotency_key TEXT NOT NULL UNIQUE,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    operation TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'PENDING',
    retry_count INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    device_id TEXT NOT NULL,
    entity_updated_at TEXT NOT NULL,
    created_at TEXT NOT NULL,
    synced_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_sync_outbox_status ON sync_outbox(status, created_at);

CREATE TABLE IF NOT EXISTS sync_conflicts (
    id TEXT PRIMARY KEY,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    resolution TEXT NOT NULL,
    winner_device_id TEXT NOT NULL,
    winner_updated_at TEXT NOT NULL,
    loser_device_id TEXT NOT NULL,
    loser_updated_at TEXT NOT NULL,
    local_payload TEXT NOT NULL,
    remote_payload TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sync_conflicts_created_at ON sync_conflicts(created_at DESC);
"#,
    )?;

    Ok(())
}

fn ensure_device_id(conn: &Connection) -> AppResult<String> {
    let existing: Option<String> = conn
        .query_row(
            "SELECT value FROM _meta WHERE key = 'device_id'",
            [],
            |row| row.get(0),
        )
        .optional()?;

    if let Some(id) = existing {
        return Ok(id);
    }

    let id = format!("desk-{}", &Uuid::new_v4().to_string()[..8]);
    conn.execute(
        "INSERT INTO _meta (key, value) VALUES ('device_id', ?1)",
        params![id],
    )?;
    Ok(id)
}

pub fn get_meta(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    conn.query_row("SELECT value FROM _meta WHERE key = ?1", params![key], |r| {
        r.get(0)
    })
    .optional()
    .map_err(Into::into)
}

pub fn set_meta(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO _meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn get_db_status(state: &DbState) -> AppResult<DbStatus> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let journal_mode: String = conn.pragma_query_value(None, "journal_mode", |r| r.get(0))?;
    let sync_int: i64 = conn.pragma_query_value(None, "synchronous", |r| r.get(0))?;
    let fk_int: i64 = conn.pragma_query_value(None, "foreign_keys", |r| r.get(0))?;

    let synchronous_mode = match sync_int {
        0 => "OFF",
        1 => "NORMAL",
        2 => "FULL",
        3 => "EXTRA",
        _ => "UNKNOWN",
    }
    .to_string();

    Ok(DbStatus {
        mode: "tauri-rusqlite",
        journal_mode: journal_mode.to_uppercase(),
        synchronous_mode,
        foreign_keys: fk_int == 1,
        device_id: state.device_id.clone(),
        db_path: state.db_path.to_string_lossy().to_string(),
        ready: true,
    })
}

fn map_product(row: &rusqlite::Row<'_>) -> rusqlite::Result<Product> {
    Ok(Product {
        id: row.get(0)?,
        sku: row.get(1)?,
        barcode: row.get(2)?,
        name: row.get(3)?,
        category: row.get(4)?,
        hsn_code: row.get(5)?,
        unit: row.get(6)?,
        unit_price: row.get(7)?,
        gst_rate: row.get(8)?,
        stock_qty: row.get(9)?,
        reorder_level: row.get(10)?,
        is_active: row.get(11)?,
        version: row.get(12)?,
        device_id: row.get(13)?,
        deleted_at: row.get(14)?,
        created_at: row.get(15)?,
        updated_at: row.get(16)?,
    })
}

const PRODUCT_SELECT: &str = "SELECT id, sku, barcode, name, category, hsn_code, unit, unit_price, gst_rate, stock_qty, reorder_level, is_active, version, device_id, deleted_at, created_at, updated_at FROM products";

pub fn list_products(state: &DbState, include_deleted: bool) -> AppResult<Vec<Product>> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let sql = if include_deleted {
        format!("{PRODUCT_SELECT} ORDER BY name ASC")
    } else {
        format!("{PRODUCT_SELECT} WHERE deleted_at IS NULL AND is_active = 1 ORDER BY name ASC")
    };
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map([], map_product)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn upsert_product(state: &DbState, input: UpsertProductInput) -> AppResult<Product> {
    if input.name.trim().is_empty() || input.sku.trim().is_empty() {
        return Err(AppError::Validation("SKU and product name are required".into()));
    }
    if input.unit_price < 0.0 || input.stock_qty < 0.0 || input.gst_rate < 0.0 || input.gst_rate > 28.0 {
        return Err(AppError::Validation("Invalid price, stock quantity, or GST rate".into()));
    }

    let mut conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

    let ts = now_iso();
    let id = input
        .id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("prd-{}", Uuid::new_v4()));
    let barcode = input
        .barcode
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let existing_version: Option<i64> = tx
        .query_row(
            "SELECT version FROM products WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?;

    let (operation, version) = match existing_version {
        Some(v) => {
            tx.execute(
                "UPDATE products
                 SET sku = ?1, barcode = ?2, name = ?3, category = ?4, hsn_code = ?5,
                     unit = ?6, unit_price = ?7, gst_rate = ?8, stock_qty = ?9,
                     reorder_level = ?10, is_active = 1, deleted_at = NULL,
                     version = ?11, device_id = ?12, updated_at = ?13
                 WHERE id = ?14",
                params![
                    input.sku.trim(),
                    barcode,
                    input.name.trim(),
                    input.category.trim(),
                    input.hsn_code.trim(),
                    input.unit.trim(),
                    round2(input.unit_price),
                    round2(input.gst_rate),
                    round2(input.stock_qty),
                    round2(input.reorder_level),
                    v + 1,
                    state.device_id,
                    ts,
                    id,
                ],
            )?;
            ("UPSERT", v + 1)
        }
        None => {
            tx.execute(
                "INSERT INTO products (
                    id, sku, barcode, name, category, hsn_code, unit,
                    unit_price, gst_rate, stock_qty, reorder_level,
                    is_active, version, device_id, deleted_at, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 1, 1, ?12, NULL, ?13, ?13)",
                params![
                    id,
                    input.sku.trim(),
                    barcode,
                    input.name.trim(),
                    input.category.trim(),
                    input.hsn_code.trim(),
                    input.unit.trim(),
                    round2(input.unit_price),
                    round2(input.gst_rate),
                    round2(input.stock_qty),
                    round2(input.reorder_level),
                    state.device_id,
                    ts,
                ],
            )?;
            ("UPSERT", 1)
        }
    };

    let product: Product = tx.query_row(
        &format!("{PRODUCT_SELECT} WHERE id = ?1"),
        params![id],
        map_product,
    )?;

    let outbox_id = format!("out-{}", Uuid::new_v4());
    let idem_key = format!("product:{id}:v{version}:{}", state.device_id);
    tx.execute(
        "INSERT INTO sync_outbox (
            id, idempotency_key, entity_type, entity_id, operation, payload_json,
            status, retry_count, device_id, entity_updated_at, created_at
         ) VALUES (?1, ?2, 'product', ?3, ?4, ?5, 'PENDING', 0, ?6, ?7, ?7)",
        params![
            outbox_id,
            idem_key,
            product.id,
            operation,
            serde_json::to_string(&product)?,
            state.device_id,
            ts,
        ],
    )?;

    tx.commit()?;
    Ok(product)
}

/// Tombstone soft delete so deletes propagate deterministically across devices.
pub fn soft_delete_product(state: &DbState, product_id: &str) -> AppResult<()> {
    let mut conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ts = now_iso();

    let updated = tx.execute(
        "UPDATE products
         SET is_active = 0, deleted_at = ?1, version = version + 1,
             device_id = ?2, updated_at = ?1
         WHERE id = ?3 AND deleted_at IS NULL",
        params![ts, state.device_id, product_id],
    )?;

    if updated == 0 {
        return Err(AppError::NotFound {
            entity: "product".into(),
            id: product_id.into(),
        });
    }

    let product: Product = tx.query_row(
        &format!("{PRODUCT_SELECT} WHERE id = ?1"),
        params![product_id],
        map_product,
    )?;

    let outbox_id = format!("out-{}", Uuid::new_v4());
    let idem_key = format!("product:{}:del:v{}:{}", product.id, product.version, state.device_id);
    tx.execute(
        "INSERT INTO sync_outbox (
            id, idempotency_key, entity_type, entity_id, operation, payload_json,
            status, retry_count, device_id, entity_updated_at, created_at
         ) VALUES (?1, ?2, 'product', ?3, 'DELETE', ?4, 'PENDING', 0, ?5, ?6, ?6)",
        params![
            outbox_id,
            idem_key,
            product.id,
            serde_json::to_string(&product)?,
            state.device_id,
            ts,
        ],
    )?;

    tx.commit()?;
    Ok(())
}

/// Atomic stock adjustment inside a BEGIN IMMEDIATE transaction.
pub fn adjust_product_stock(state: &DbState, product_id: &str, delta_qty: f64) -> AppResult<Product> {
    let mut conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ts = now_iso();

    let current: Option<(String, f64)> = tx
        .query_row(
            "SELECT sku, stock_qty FROM products WHERE id = ?1 AND deleted_at IS NULL",
            params![product_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    let (sku, available) = current.ok_or_else(|| AppError::NotFound {
        entity: "product".into(),
        id: product_id.into(),
    })?;

    let new_qty = round2(available + delta_qty);
    if new_qty < 0.0 {
        return Err(AppError::InsufficientStock {
            sku,
            requested: delta_qty.abs(),
            available,
        });
    }

    let updated = tx.execute(
        "UPDATE products
         SET stock_qty = stock_qty + ?1, version = version + 1,
             device_id = ?2, updated_at = ?3
         WHERE id = ?4 AND (stock_qty + ?1) >= 0",
        params![round2(delta_qty), state.device_id, ts, product_id],
    )?;

    if updated == 0 {
        return Err(AppError::InsufficientStock {
            sku,
            requested: delta_qty.abs(),
            available,
        });
    }

    let product: Product = tx.query_row(
        &format!("{PRODUCT_SELECT} WHERE id = ?1"),
        params![product_id],
        map_product,
    )?;

    let outbox_id = format!("out-{}", Uuid::new_v4());
    let idem_key = format!("product:{}:stk:v{}:{}", product.id, product.version, state.device_id);
    tx.execute(
        "INSERT INTO sync_outbox (
            id, idempotency_key, entity_type, entity_id, operation, payload_json,
            status, retry_count, device_id, entity_updated_at, created_at
         ) VALUES (?1, ?2, 'product', ?3, 'UPSERT', ?4, 'PENDING', 0, ?5, ?6, ?6)",
        params![
            outbox_id,
            idem_key,
            product.id,
            serde_json::to_string(&product)?,
            state.device_id,
            ts,
        ],
    )?;

    tx.commit()?;
    Ok(product)
}

/// Authoritative ACID checkout: computes all GST totals server-side in Rust,
/// verifies & deducts stock atomically under BEGIN IMMEDIATE, inserts invoice + items,
/// and appends an idempotent sync_outbox entry — all in ONE transaction.
pub fn create_invoice_atomic(state: &DbState, input: CreateInvoiceInput) -> AppResult<Invoice> {
    if input.items.is_empty() {
        return Err(AppError::Validation("Cart must contain at least one item".into()));
    }

    let mut conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ts = now_iso();

    let seq: i64 = tx.query_row("SELECT COUNT(*) FROM invoices", [], |r| r.get(0))?;
    let year = Utc::now().format("%y").to_string().parse::<i32>().unwrap_or(26);
    let invoice_number = format!("LD/{year:02}-{:02}/{:04}", year + 1, seq + 1);
    let invoice_id = format!("inv-{}", Uuid::new_v4());

    let mut subtotal = 0.0;
    let mut discount_total = 0.0;
    let mut cgst_total = 0.0;
    let mut sgst_total = 0.0;
    let mut igst_total = 0.0;
    let mut lines: Vec<InvoiceLineItem> = Vec::with_capacity(input.items.len());

    for (idx, req_item) in input.items.iter().enumerate() {
        if req_item.qty <= 0.0 {
            return Err(AppError::Validation("Item quantity must be greater than zero".into()));
        }

        let product: Product = tx
            .query_row(
                &format!("{PRODUCT_SELECT} WHERE id = ?1 AND deleted_at IS NULL"),
                params![req_item.product_id],
                map_product,
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound {
                entity: "product".into(),
                id: req_item.product_id.clone(),
            })?;

        // Atomic conditional stock deduction guards against concurrent oversell.
        let deducted = tx.execute(
            "UPDATE products
             SET stock_qty = stock_qty - ?1,
                 version = version + 1,
                 device_id = ?2,
                 updated_at = ?3
             WHERE id = ?4 AND deleted_at IS NULL AND stock_qty >= ?1",
            params![round2(req_item.qty), state.device_id, ts, product.id],
        )?;

        if deducted == 0 {
            return Err(AppError::InsufficientStock {
                sku: product.sku,
                requested: req_item.qty,
                available: product.stock_qty,
            });
        }

        let gross = round2(product.unit_price * req_item.qty);
        let discount = round2(req_item.discount.clamp(0.0, gross));
        let taxable = round2(gross - discount);
        let gst_amount = round2(taxable * product.gst_rate / 100.0);

        let (cgst, sgst, igst) = if input.is_interstate {
            (0.0, 0.0, gst_amount)
        } else {
            let c = round2(gst_amount / 2.0);
            let s = round2(gst_amount - c);
            (c, s, 0.0)
        };
        let line_total = round2(taxable + cgst + sgst + igst);

        subtotal = round2(subtotal + gross);
        discount_total = round2(discount_total + discount);
        cgst_total = round2(cgst_total + cgst);
        sgst_total = round2(sgst_total + sgst);
        igst_total = round2(igst_total + igst);

        lines.push(InvoiceLineItem {
            id: format!("{invoice_id}-ln-{}", idx + 1),
            invoice_id: invoice_id.clone(),
            product_id: product.id.clone(),
            product_name: product.name,
            sku: product.sku,
            hsn_code: product.hsn_code,
            qty: round2(req_item.qty),
            unit: product.unit,
            unit_price: product.unit_price,
            discount,
            taxable_value: taxable,
            gst_rate: product.gst_rate,
            cgst_amount: cgst,
            sgst_amount: sgst,
            igst_amount: igst,
            line_total,
        });

        // Queue updated product stock snapshot in outbox for LWW replication
        let updated_prod: Product = tx.query_row(
            &format!("{PRODUCT_SELECT} WHERE id = ?1"),
            params![product.id],
            map_product,
        )?;
        let prod_outbox_id = format!("out-{}", Uuid::new_v4());
        let prod_idem = format!(
            "product:{}:sale:v{}:{}",
            updated_prod.id, updated_prod.version, state.device_id
        );
        tx.execute(
            "INSERT INTO sync_outbox (
                id, idempotency_key, entity_type, entity_id, operation, payload_json,
                status, retry_count, device_id, entity_updated_at, created_at
             ) VALUES (?1, ?2, 'product', ?3, 'UPSERT', ?4, 'PENDING', 0, ?5, ?6, ?6)",
            params![
                prod_outbox_id,
                prod_idem,
                updated_prod.id,
                serde_json::to_string(&updated_prod)?,
                state.device_id,
                ts,
            ],
        )?;
    }

    let grand_total = round2(subtotal - discount_total + cgst_total + sgst_total + igst_total);
    let customer_name = if input.customer_name.trim().is_empty() {
        "Walk-in Customer".to_string()
    } else {
        input.customer_name.trim().to_string()
    };

    tx.execute(
        "INSERT INTO invoices (
            id, invoice_number, customer_name, customer_gstin, customer_phone,
            place_of_supply, is_interstate, subtotal, cgst_total, sgst_total,
            igst_total, discount_total, grand_total, payment_method, status,
            device_id, deleted_at, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 'PAID', ?15, NULL, ?16, ?16)",
        params![
            invoice_id,
            invoice_number,
            customer_name,
            input.customer_gstin.filter(|s| !s.trim().is_empty()),
            input.customer_phone.filter(|s| !s.trim().is_empty()),
            input.place_of_supply,
            if input.is_interstate { 1 } else { 0 },
            subtotal,
            cgst_total,
            sgst_total,
            igst_total,
            discount_total,
            grand_total,
            input.payment_method,
            state.device_id,
            ts,
        ],
    )?;

    for line in &lines {
        tx.execute(
            "INSERT INTO invoice_items (
                id, invoice_id, product_id, product_name, sku, hsn_code,
                qty, unit, unit_price, discount, taxable_value, gst_rate,
                cgst_amount, sgst_amount, igst_amount, line_total
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
                line.id,
                line.invoice_id,
                line.product_id,
                line.product_name,
                line.sku,
                line.hsn_code,
                line.qty,
                line.unit,
                line.unit_price,
                line.discount,
                line.taxable_value,
                line.gst_rate,
                line.cgst_amount,
                line.sgst_amount,
                line.igst_amount,
                line.line_total,
            ],
        )?;
    }

    let invoice = Invoice {
        id: invoice_id.clone(),
        invoice_number,
        customer_name,
        customer_gstin: None,
        customer_phone: None,
        place_of_supply: input.place_of_supply,
        is_interstate: if input.is_interstate { 1 } else { 0 },
        subtotal,
        cgst_total,
        sgst_total,
        igst_total,
        discount_total,
        grand_total,
        payment_method: input.payment_method,
        status: "PAID".into(),
        device_id: state.device_id.clone(),
        deleted_at: None,
        created_at: ts.clone(),
        updated_at: ts.clone(),
        items: lines,
    };

    let inv_outbox_id = format!("out-{}", Uuid::new_v4());
    let inv_idem = format!("invoice:{invoice_id}:create:{}", state.device_id);
    tx.execute(
        "INSERT INTO sync_outbox (
            id, idempotency_key, entity_type, entity_id, operation, payload_json,
            status, retry_count, device_id, entity_updated_at, created_at
         ) VALUES (?1, ?2, 'invoice', ?3, 'UPSERT', ?4, 'PENDING', 0, ?5, ?6, ?6)",
        params![
            inv_outbox_id,
            inv_idem,
            invoice_id,
            serde_json::to_string(&invoice)?,
            state.device_id,
            ts,
        ],
    )?;

    tx.commit()?;
    Ok(invoice)
}

pub fn list_invoices(state: &DbState) -> AppResult<Vec<Invoice>> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let mut stmt = conn.prepare(
        "SELECT id, invoice_number, customer_name, customer_gstin, customer_phone,
                place_of_supply, is_interstate, subtotal, cgst_total, sgst_total,
                igst_total, discount_total, grand_total, payment_method, status,
                device_id, deleted_at, created_at, updated_at
         FROM invoices
         WHERE deleted_at IS NULL
         ORDER BY created_at DESC LIMIT 100",
    )?;
    let invoices = stmt
        .query_map([], |r| {
            Ok(Invoice {
                id: r.get(0)?,
                invoice_number: r.get(1)?,
                customer_name: r.get(2)?,
                customer_gstin: r.get(3)?,
                customer_phone: r.get(4)?,
                place_of_supply: r.get(5)?,
                is_interstate: r.get(6)?,
                subtotal: r.get(7)?,
                cgst_total: r.get(8)?,
                sgst_total: r.get(9)?,
                igst_total: r.get(10)?,
                discount_total: r.get(11)?,
                grand_total: r.get(12)?,
                payment_method: r.get(13)?,
                status: r.get(14)?,
                device_id: r.get(15)?,
                deleted_at: r.get(16)?,
                created_at: r.get(17)?,
                updated_at: r.get(18)?,
                items: Vec::new(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(invoices)
}

pub fn get_invoice_with_items(state: &DbState, invoice_id: &str) -> AppResult<Invoice> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let mut invoice = conn
        .query_row(
            "SELECT id, invoice_number, customer_name, customer_gstin, customer_phone,
                    place_of_supply, is_interstate, subtotal, cgst_total, sgst_total,
                    igst_total, discount_total, grand_total, payment_method, status,
                    device_id, deleted_at, created_at, updated_at
             FROM invoices WHERE id = ?1",
            params![invoice_id],
            |r| {
                Ok(Invoice {
                    id: r.get(0)?,
                    invoice_number: r.get(1)?,
                    customer_name: r.get(2)?,
                    customer_gstin: r.get(3)?,
                    customer_phone: r.get(4)?,
                    place_of_supply: r.get(5)?,
                    is_interstate: r.get(6)?,
                    subtotal: r.get(7)?,
                    cgst_total: r.get(8)?,
                    sgst_total: r.get(9)?,
                    igst_total: r.get(10)?,
                    discount_total: r.get(11)?,
                    grand_total: r.get(12)?,
                    payment_method: r.get(13)?,
                    status: r.get(14)?,
                    device_id: r.get(15)?,
                    deleted_at: r.get(16)?,
                    created_at: r.get(17)?,
                    updated_at: r.get(18)?,
                    items: Vec::new(),
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound {
            entity: "invoice".into(),
            id: invoice_id.into(),
        })?;

    let mut stmt = conn.prepare(
        "SELECT id, invoice_id, product_id, product_name, sku, hsn_code,
                qty, unit, unit_price, discount, taxable_value, gst_rate,
                cgst_amount, sgst_amount, igst_amount, line_total
         FROM invoice_items WHERE invoice_id = ?1",
    )?;
    invoice.items = stmt
        .query_map(params![invoice_id], |r| {
            Ok(InvoiceLineItem {
                id: r.get(0)?,
                invoice_id: r.get(1)?,
                product_id: r.get(2)?,
                product_name: r.get(3)?,
                sku: r.get(4)?,
                hsn_code: r.get(5)?,
                qty: r.get(6)?,
                unit: r.get(7)?,
                unit_price: r.get(8)?,
                discount: r.get(9)?,
                taxable_value: r.get(10)?,
                gst_rate: r.get(11)?,
                cgst_amount: r.get(12)?,
                sgst_amount: r.get(13)?,
                igst_amount: r.get(14)?,
                line_total: r.get(15)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(invoice)
}

pub fn list_outbox(state: &DbState) -> AppResult<Vec<SyncOutboxItem>> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let mut stmt = conn.prepare(
        "SELECT id, idempotency_key, entity_type, entity_id, operation, payload_json,
                status, retry_count, last_error, device_id, entity_updated_at, created_at, synced_at
         FROM sync_outbox ORDER BY created_at DESC LIMIT 150",
    )?;
    let items = stmt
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
    Ok(items)
}

pub fn list_conflicts(state: &DbState) -> AppResult<Vec<SyncConflict>> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let mut stmt = conn.prepare(
        "SELECT id, entity_type, entity_id, resolution, winner_device_id, winner_updated_at,
                loser_device_id, loser_updated_at, local_payload, remote_payload, created_at
         FROM sync_conflicts ORDER BY created_at DESC LIMIT 100",
    )?;
    let items = stmt
        .query_map([], |r| {
            Ok(SyncConflict {
                id: r.get(0)?,
                entity_type: r.get(1)?,
                entity_id: r.get(2)?,
                resolution: r.get(3)?,
                winner_device_id: r.get(4)?,
                winner_updated_at: r.get(5)?,
                loser_device_id: r.get(6)?,
                loser_updated_at: r.get(7)?,
                local_payload: r.get(8)?,
                remote_payload: r.get(9)?,
                created_at: r.get(10)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(items)
}

/// Deterministic Last-Write-Wins comparator:
/// Orders by (updated_at, device_id) descending.
pub fn remote_wins_lww(
    local_updated_at: &str,
    local_device_id: &str,
    remote_updated_at: &str,
    remote_device_id: &str,
) -> bool {
    (remote_updated_at, remote_device_id) > (local_updated_at, local_device_id)
}

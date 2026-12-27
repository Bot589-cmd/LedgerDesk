use std::path::PathBuf;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use uuid::Uuid;

use crate::errors::{AppError, AppResult};
use crate::models::{
    BusinessSettings, CreateInvoiceInput, DbStatus, Invoice, InvoiceLineItem, Product,
    SyncConflict, SyncOutboxItem, UpsertBusinessSettingsInput, UpsertProductInput,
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

/// Pure, authoritative GST line math used by both checkout and unit tests.
/// Returns `(taxable_value, cgst, sgst, igst, line_total)`.
pub fn compute_gst_line(
    unit_price: f64,
    qty: f64,
    discount: f64,
    gst_rate: f64,
    is_interstate: bool,
) -> (f64, f64, f64, f64, f64) {
    let gross = round2(unit_price * qty);
    let disc = round2(discount.clamp(0.0, gross));
    let taxable = round2(gross - disc);
    let gst_amount = round2(taxable * gst_rate / 100.0);

    let (cgst, sgst, igst) = if is_interstate {
        (0.0, 0.0, gst_amount)
    } else {
        let c = round2(gst_amount / 2.0);
        let s = round2(gst_amount - c);
        (c, s, 0.0)
    };
    let line_total = round2(taxable + cgst + sgst + igst);
    (taxable, cgst, sgst, igst, line_total)
}

/// Validate Indian 15-character GSTIN format (`27AABCL1234F1Z5`).
pub fn is_valid_gstin(gstin: &str) -> bool {
    let g = gstin.trim().to_uppercase();
    let bytes = g.as_bytes();
    if bytes.len() != 15 {
        return false;
    }
    let state_ok = bytes[0].is_ascii_digit() && bytes[1].is_ascii_digit();
    let state_num: u8 = g[0..2].parse().unwrap_or(0);
    let pan_ok = bytes[2..7].iter().all(|b| b.is_ascii_uppercase())
        && bytes[7..11].iter().all(|b| b.is_ascii_digit())
        && bytes[11].is_ascii_uppercase();
    let entity_ok = bytes[12].is_ascii_alphanumeric() && bytes[13] == b'Z' && bytes[14].is_ascii_alphanumeric();
    state_ok && (1..=38).contains(&state_num) && pan_ok && entity_ok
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

fn ensure_column(conn: &Connection, table: &str, column: &str, col_def: &str) -> AppResult<()> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let existing = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    if !existing.iter().any(|c| c == column) {
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {col_def};"))?;
    }
    Ok(())
}

fn run_migrations(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        r#"
CREATE TABLE IF NOT EXISTS _meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS business_settings (
    id TEXT PRIMARY KEY,
    legal_name TEXT NOT NULL DEFAULT 'LedgerDesk Store',
    trade_name TEXT NOT NULL DEFAULT 'LedgerDesk Store',
    gstin TEXT NOT NULL DEFAULT '',
    state_code TEXT NOT NULL DEFAULT '27-Maharashtra',
    address TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    upi_vpa TEXT NOT NULL DEFAULT '',
    upi_payee_name TEXT NOT NULL DEFAULT 'LedgerDesk Store',
    updated_at TEXT NOT NULL,
    device_id TEXT NOT NULL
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
    purchase_cost REAL NOT NULL DEFAULT 0 CHECK (purchase_cost >= 0),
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

CREATE TABLE IF NOT EXISTS customers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    phone TEXT NOT NULL,
    gstin TEXT,
    place_of_supply TEXT NOT NULL DEFAULT '27-Maharashtra',
    credit_limit REAL NOT NULL DEFAULT 25000 CHECK (credit_limit >= 0),
    outstanding_balance REAL NOT NULL DEFAULT 0 CHECK (outstanding_balance >= 0),
    version INTEGER NOT NULL DEFAULT 1,
    device_id TEXT NOT NULL DEFAULT 'local',
    deleted_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_customers_phone ON customers(phone);
CREATE INDEX IF NOT EXISTS idx_customers_updated_at ON customers(updated_at);

CREATE TABLE IF NOT EXISTS invoices (
    id TEXT PRIMARY KEY,
    invoice_number TEXT NOT NULL UNIQUE,
    customer_id TEXT,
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

CREATE TABLE IF NOT EXISTS credit_ledger_entries (
    id TEXT PRIMARY KEY,
    customer_id TEXT NOT NULL,
    invoice_id TEXT,
    entry_type TEXT NOT NULL CHECK (entry_type IN ('DEBIT', 'CREDIT')),
    amount REAL NOT NULL CHECK (amount > 0),
    balance_after REAL NOT NULL CHECK (balance_after >= 0),
    payment_method TEXT,
    reference_note TEXT,
    device_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (customer_id) REFERENCES customers(id) ON DELETE RESTRICT
);

CREATE INDEX IF NOT EXISTS idx_credit_ledger_customer ON credit_ledger_entries(customer_id, created_at DESC);

CREATE TABLE IF NOT EXISTS purchase_bills (
    id TEXT PRIMARY KEY,
    supplier_name TEXT NOT NULL,
    bill_number TEXT,
    bill_date TEXT,
    image_path TEXT,
    status TEXT NOT NULL DEFAULT 'QUEUED_OFFLINE',
    total_cost REAL NOT NULL DEFAULT 0,
    notes TEXT,
    device_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS purchase_bill_items (
    id TEXT PRIMARY KEY,
    bill_id TEXT NOT NULL,
    product_id TEXT,
    name TEXT NOT NULL,
    sku TEXT NOT NULL,
    hsn_code TEXT NOT NULL DEFAULT '',
    gst_rate REAL NOT NULL DEFAULT 18.0,
    qty REAL NOT NULL CHECK (qty > 0),
    unit TEXT NOT NULL DEFAULT 'pcs',
    unit_purchase_price REAL NOT NULL CHECK (unit_purchase_price >= 0),
    selling_price REAL NOT NULL CHECK (selling_price >= 0),
    landed_unit_cost REAL NOT NULL CHECK (landed_unit_cost >= 0),
    profit_margin_inr REAL NOT NULL,
    profit_margin_pct REAL NOT NULL,
    batch_no TEXT,
    expiry_date TEXT,
    FOREIGN KEY (bill_id) REFERENCES purchase_bills(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS purchase_cost_history (
    id TEXT PRIMARY KEY,
    product_id TEXT NOT NULL,
    bill_id TEXT NOT NULL,
    supplier_name TEXT NOT NULL,
    unit_purchase_price REAL NOT NULL,
    gst_rate REAL NOT NULL,
    landed_unit_cost REAL NOT NULL,
    selling_price_at_purchase REAL NOT NULL,
    profit_margin_inr REAL NOT NULL,
    profit_margin_pct REAL NOT NULL,
    qty REAL NOT NULL,
    batch_no TEXT,
    expiry_date TEXT,
    created_at TEXT NOT NULL,
    FOREIGN KEY (product_id) REFERENCES products(id) ON DELETE RESTRICT,
    FOREIGN KEY (bill_id) REFERENCES purchase_bills(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_cost_history_product ON purchase_cost_history(product_id, created_at DESC);

CREATE TABLE IF NOT EXISTS gst_notes (
    id TEXT PRIMARY KEY,
    note_number TEXT NOT NULL UNIQUE,
    note_type TEXT NOT NULL CHECK (note_type IN ('CREDIT', 'DEBIT')),
    invoice_id TEXT NOT NULL,
    invoice_number TEXT NOT NULL,
    customer_gstin TEXT,
    place_of_supply TEXT NOT NULL,
    is_interstate INTEGER NOT NULL DEFAULT 0,
    reason TEXT NOT NULL,
    taxable_value REAL NOT NULL CHECK (taxable_value > 0),
    gst_rate REAL NOT NULL CHECK (gst_rate >= 0 AND gst_rate <= 28),
    cgst_amount REAL NOT NULL DEFAULT 0,
    sgst_amount REAL NOT NULL DEFAULT 0,
    igst_amount REAL NOT NULL DEFAULT 0,
    total_amount REAL NOT NULL,
    device_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (invoice_id) REFERENCES invoices(id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS printer_profiles (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    transport TEXT NOT NULL CHECK (transport IN ('web_bt', 'raw_tcp', 'bluetooth_spp')),
    address TEXT NOT NULL,
    paper_width_mm INTEGER NOT NULL CHECK (paper_width_mm IN (58, 80)),
    is_default INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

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

    // Idempotent column migrations for pre-v0.3 databases.
    ensure_column(conn, "products", "purchase_cost", "REAL NOT NULL DEFAULT 0")?;
    ensure_column(conn, "invoices", "customer_id", "TEXT")?;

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

pub fn queue_outbox_tx(
    tx: &Connection,
    entity_type: &str,
    entity_id: &str,
    operation: &str,
    idem_key: &str,
    payload_json: &str,
    device_id: &str,
    ts: &str,
) -> AppResult<()> {
    tx.execute(
        "INSERT INTO sync_outbox (
            id, idempotency_key, entity_type, entity_id, operation, payload_json,
            status, retry_count, device_id, entity_updated_at, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'PENDING', 0, ?7, ?8, ?8)",
        params![
            format!("out-{}", Uuid::new_v4()),
            idem_key,
            entity_type,
            entity_id,
            operation,
            payload_json,
            device_id,
            ts,
        ],
    )?;
    Ok(())
}

pub fn get_business_settings(state: &DbState) -> AppResult<BusinessSettings> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let row = conn
        .query_row(
            "SELECT id, legal_name, trade_name, gstin, state_code, address, phone,
                    upi_vpa, upi_payee_name, updated_at, device_id
             FROM business_settings WHERE id = 'default'",
            [],
            |r| {
                Ok(BusinessSettings {
                    id: r.get(0)?,
                    legal_name: r.get(1)?,
                    trade_name: r.get(2)?,
                    gstin: r.get(3)?,
                    state_code: r.get(4)?,
                    address: r.get(5)?,
                    phone: r.get(6)?,
                    upi_vpa: r.get(7)?,
                    upi_payee_name: r.get(8)?,
                    updated_at: r.get(9)?,
                    device_id: r.get(10)?,
                })
            },
        )
        .optional()?;

    Ok(row.unwrap_or_else(|| BusinessSettings {
        id: "default".into(),
        legal_name: "LedgerDesk Store".into(),
        trade_name: "LedgerDesk Store".into(),
        gstin: String::new(),
        state_code: "27-Maharashtra".into(),
        address: String::new(),
        phone: String::new(),
        upi_vpa: String::new(),
        upi_payee_name: "LedgerDesk Store".into(),
        updated_at: now_iso(),
        device_id: state.device_id.clone(),
    }))
}

pub fn upsert_business_settings(
    state: &DbState,
    input: UpsertBusinessSettingsInput,
) -> AppResult<BusinessSettings> {
    if !input.gstin.trim().is_empty() && !is_valid_gstin(&input.gstin) {
        return Err(AppError::Validation(format!(
            "Invalid business GSTIN format: {}",
            input.gstin
        )));
    }

    let mut conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ts = now_iso();

    let settings = BusinessSettings {
        id: "default".into(),
        legal_name: input.legal_name.trim().to_string(),
        trade_name: if input.trade_name.trim().is_empty() {
            input.legal_name.trim().to_string()
        } else {
            input.trade_name.trim().to_string()
        },
        gstin: input.gstin.trim().to_uppercase(),
        state_code: input.state_code.trim().to_string(),
        address: input.address.trim().to_string(),
        phone: input.phone.trim().to_string(),
        upi_vpa: input.upi_vpa.trim().to_lowercase(),
        upi_payee_name: if input.upi_payee_name.trim().is_empty() {
            input.legal_name.trim().to_string()
        } else {
            input.upi_payee_name.trim().to_string()
        },
        updated_at: ts.clone(),
        device_id: state.device_id.clone(),
    };

    tx.execute(
        "INSERT INTO business_settings (
            id, legal_name, trade_name, gstin, state_code, address, phone,
            upi_vpa, upi_payee_name, updated_at, device_id
         ) VALUES ('default', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(id) DO UPDATE SET
            legal_name = excluded.legal_name,
            trade_name = excluded.trade_name,
            gstin = excluded.gstin,
            state_code = excluded.state_code,
            address = excluded.address,
            phone = excluded.phone,
            upi_vpa = excluded.upi_vpa,
            upi_payee_name = excluded.upi_payee_name,
            updated_at = excluded.updated_at,
            device_id = excluded.device_id",
        params![
            settings.legal_name,
            settings.trade_name,
            settings.gstin,
            settings.state_code,
            settings.address,
            settings.phone,
            settings.upi_vpa,
            settings.upi_payee_name,
            settings.updated_at,
            settings.device_id,
        ],
    )?;

    let idem_key = format!("business_settings:default:{}:{}", ts, state.device_id);
    queue_outbox_tx(
        &tx,
        "business_settings",
        "default",
        "UPSERT",
        &idem_key,
        &serde_json::to_string(&settings)?,
        &state.device_id,
        &ts,
    )?;

    tx.commit()?;
    Ok(settings)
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

pub fn map_product(row: &rusqlite::Row<'_>) -> rusqlite::Result<Product> {
    Ok(Product {
        id: row.get(0)?,
        sku: row.get(1)?,
        barcode: row.get(2)?,
        name: row.get(3)?,
        category: row.get(4)?,
        hsn_code: row.get(5)?,
        unit: row.get(6)?,
        unit_price: row.get(7)?,
        purchase_cost: row.get(8)?,
        gst_rate: row.get(9)?,
        stock_qty: row.get(10)?,
        reorder_level: row.get(11)?,
        is_active: row.get(12)?,
        version: row.get(13)?,
        device_id: row.get(14)?,
        deleted_at: row.get(15)?,
        created_at: row.get(16)?,
        updated_at: row.get(17)?,
    })
}

pub const PRODUCT_SELECT: &str = "SELECT id, sku, barcode, name, category, hsn_code, unit, unit_price, purchase_cost, gst_rate, stock_qty, reorder_level, is_active, version, device_id, deleted_at, created_at, updated_at FROM products";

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

pub fn find_product_by_barcode(state: &DbState, code: &str) -> AppResult<Option<Product>> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    conn.query_row(
        &format!(
            "{PRODUCT_SELECT} WHERE deleted_at IS NULL AND is_active = 1 AND (LOWER(barcode) = LOWER(?1) OR LOWER(sku) = LOWER(?1)) LIMIT 1"
        ),
        params![trimmed],
        map_product,
    )
    .optional()
    .map_err(Into::into)
}

pub fn upsert_product(state: &DbState, input: UpsertProductInput) -> AppResult<Product> {
    if input.name.trim().is_empty() || input.sku.trim().is_empty() {
        return Err(AppError::Validation("SKU and product name are required".into()));
    }
    if input.unit_price < 0.0
        || input.purchase_cost < 0.0
        || input.stock_qty < 0.0
        || input.gst_rate < 0.0
        || input.gst_rate > 28.0
    {
        return Err(AppError::Validation(
            "Invalid price, purchase cost, stock quantity, or GST rate".into(),
        ));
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

    let version = match existing_version {
        Some(v) => {
            tx.execute(
                "UPDATE products
                 SET sku = ?1, barcode = ?2, name = ?3, category = ?4, hsn_code = ?5,
                     unit = ?6, unit_price = ?7, purchase_cost = ?8, gst_rate = ?9,
                     stock_qty = ?10, reorder_level = ?11, is_active = 1, deleted_at = NULL,
                     version = ?12, device_id = ?13, updated_at = ?14
                 WHERE id = ?15",
                params![
                    input.sku.trim(),
                    barcode,
                    input.name.trim(),
                    input.category.trim(),
                    input.hsn_code.trim(),
                    input.unit.trim(),
                    round2(input.unit_price),
                    round2(input.purchase_cost),
                    round2(input.gst_rate),
                    round2(input.stock_qty),
                    round2(input.reorder_level),
                    v + 1,
                    state.device_id,
                    ts,
                    id,
                ],
            )?;
            v + 1
        }
        None => {
            tx.execute(
                "INSERT INTO products (
                    id, sku, barcode, name, category, hsn_code, unit,
                    unit_price, purchase_cost, gst_rate, stock_qty, reorder_level,
                    is_active, version, device_id, deleted_at, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 1, 1, ?13, NULL, ?14, ?14)",
                params![
                    id,
                    input.sku.trim(),
                    barcode,
                    input.name.trim(),
                    input.category.trim(),
                    input.hsn_code.trim(),
                    input.unit.trim(),
                    round2(input.unit_price),
                    round2(input.purchase_cost),
                    round2(input.gst_rate),
                    round2(input.stock_qty),
                    round2(input.reorder_level),
                    state.device_id,
                    ts,
                ],
            )?;
            1
        }
    };

    let product: Product = tx.query_row(
        &format!("{PRODUCT_SELECT} WHERE id = ?1"),
        params![id],
        map_product,
    )?;

    let idem_key = format!("product:{id}:v{version}:{}", state.device_id);
    queue_outbox_tx(
        &tx,
        "product",
        &product.id,
        "UPSERT",
        &idem_key,
        &serde_json::to_string(&product)?,
        &state.device_id,
        &ts,
    )?;

    tx.commit()?;
    Ok(product)
}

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

    let idem_key = format!("product:{}:del:v{}:{}", product.id, product.version, state.device_id);
    queue_outbox_tx(
        &tx,
        "product",
        &product.id,
        "DELETE",
        &idem_key,
        &serde_json::to_string(&product)?,
        &state.device_id,
        &ts,
    )?;

    tx.commit()?;
    Ok(())
}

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

    let idem_key = format!("product:{}:stk:v{}:{}", product.id, product.version, state.device_id);
    queue_outbox_tx(
        &tx,
        "product",
        &product.id,
        "UPSERT",
        &idem_key,
        &serde_json::to_string(&product)?,
        &state.device_id,
        &ts,
    )?;

    tx.commit()?;
    Ok(product)
}

/// Authoritative ACID checkout under `BEGIN IMMEDIATE`:
/// - Computes GST totals in Rust (never trusts UI totals)
/// - Atomically checks & deducts stock
/// - For `CREDIT` payment method, atomically checks credit limit, updates
///   customer `outstanding_balance`, inserts `credit_ledger_entries` DEBIT,
///   and queues all mutations into `sync_outbox`.
pub fn create_invoice_atomic(state: &DbState, input: CreateInvoiceInput) -> AppResult<Invoice> {
    if input.items.is_empty() {
        return Err(AppError::Validation("Cart must contain at least one item".into()));
    }
    if let Some(ref g) = input.customer_gstin {
        if !g.trim().is_empty() && !is_valid_gstin(g) {
            return Err(AppError::Validation(format!("Invalid customer GSTIN: {g}")));
        }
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
            return Err(AppError::Validation(
                "Item quantity must be greater than zero".into(),
            ));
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
        let (taxable, cgst, sgst, igst, line_total) = compute_gst_line(
            product.unit_price,
            req_item.qty,
            discount,
            product.gst_rate,
            input.is_interstate,
        );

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

        let updated_prod: Product = tx.query_row(
            &format!("{PRODUCT_SELECT} WHERE id = ?1"),
            params![product.id],
            map_product,
        )?;
        let prod_idem = format!(
            "product:{}:sale:v{}:{}",
            updated_prod.id, updated_prod.version, state.device_id
        );
        queue_outbox_tx(
            &tx,
            "product",
            &updated_prod.id,
            "UPSERT",
            &prod_idem,
            &serde_json::to_string(&updated_prod)?,
            &state.device_id,
            &ts,
        )?;
    }

    let grand_total = round2(subtotal - discount_total + cgst_total + sgst_total + igst_total);
    let customer_name = if input.customer_name.trim().is_empty() {
        "Walk-in Customer".to_string()
    } else {
        input.customer_name.trim().to_string()
    };
    let customer_gstin = input
        .customer_gstin
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty());
    let customer_phone = input
        .customer_phone
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let invoice_status = if input.payment_method == "CREDIT" {
        "UNPAID"
    } else {
        "PAID"
    };

    tx.execute(
        "INSERT INTO invoices (
            id, invoice_number, customer_id, customer_name, customer_gstin, customer_phone,
            place_of_supply, is_interstate, subtotal, cgst_total, sgst_total,
            igst_total, discount_total, grand_total, payment_method, status,
            device_id, deleted_at, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, NULL, ?18, ?18)",
        params![
            invoice_id,
            invoice_number,
            input.customer_id,
            customer_name,
            customer_gstin,
            customer_phone,
            input.place_of_supply,
            if input.is_interstate { 1 } else { 0 },
            subtotal,
            cgst_total,
            sgst_total,
            igst_total,
            discount_total,
            grand_total,
            input.payment_method,
            invoice_status,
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

    // If billed on CREDIT (Udhaar), atomically charge customer credit account.
    if input.payment_method == "CREDIT" {
        let cust_id = input.customer_id.as_deref().ok_or_else(|| {
            AppError::Validation("Select a Udhaar customer account for CREDIT invoices".into())
        })?;
        crate::udhaar::debit_customer_tx(
            &tx,
            cust_id,
            &invoice_id,
            grand_total,
            &format!("Invoice {invoice_number}"),
            &state.device_id,
            &ts,
        )?;
    }

    let invoice = Invoice {
        id: invoice_id.clone(),
        invoice_number,
        customer_id: input.customer_id,
        customer_name,
        customer_gstin,
        customer_phone,
        place_of_supply: input.place_of_supply,
        is_interstate: if input.is_interstate { 1 } else { 0 },
        subtotal,
        cgst_total,
        sgst_total,
        igst_total,
        discount_total,
        grand_total,
        payment_method: input.payment_method,
        status: invoice_status.into(),
        device_id: state.device_id.clone(),
        deleted_at: None,
        created_at: ts.clone(),
        updated_at: ts.clone(),
        items: lines,
    };

    let inv_idem = format!("invoice:{invoice_id}:create:{}", state.device_id);
    queue_outbox_tx(
        &tx,
        "invoice",
        &invoice_id,
        "UPSERT",
        &inv_idem,
        &serde_json::to_string(&invoice)?,
        &state.device_id,
        &ts,
    )?;

    tx.commit()?;
    Ok(invoice)
}

pub fn list_invoices(state: &DbState) -> AppResult<Vec<Invoice>> {
    let conn = state.conn.lock().map_err(|_| AppError::LockPoisoned)?;
    let mut stmt = conn.prepare(
        "SELECT id, invoice_number, customer_id, customer_name, customer_gstin, customer_phone,
                place_of_supply, is_interstate, subtotal, cgst_total, sgst_total,
                igst_total, discount_total, grand_total, payment_method, status,
                device_id, deleted_at, created_at, updated_at
         FROM invoices
         WHERE deleted_at IS NULL
         ORDER BY created_at DESC LIMIT 200",
    )?;
    let invoices = stmt
        .query_map([], |r| {
            Ok(Invoice {
                id: r.get(0)?,
                invoice_number: r.get(1)?,
                customer_id: r.get(2)?,
                customer_name: r.get(3)?,
                customer_gstin: r.get(4)?,
                customer_phone: r.get(5)?,
                place_of_supply: r.get(6)?,
                is_interstate: r.get(7)?,
                subtotal: r.get(8)?,
                cgst_total: r.get(9)?,
                sgst_total: r.get(10)?,
                igst_total: r.get(11)?,
                discount_total: r.get(12)?,
                grand_total: r.get(13)?,
                payment_method: r.get(14)?,
                status: r.get(15)?,
                device_id: r.get(16)?,
                deleted_at: r.get(17)?,
                created_at: r.get(18)?,
                updated_at: r.get(19)?,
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
            "SELECT id, invoice_number, customer_id, customer_name, customer_gstin, customer_phone,
                    place_of_supply, is_interstate, subtotal, cgst_total, sgst_total,
                    igst_total, discount_total, grand_total, payment_method, status,
                    device_id, deleted_at, created_at, updated_at
             FROM invoices WHERE id = ?1",
            params![invoice_id],
            |r| {
                Ok(Invoice {
                    id: r.get(0)?,
                    invoice_number: r.get(1)?,
                    customer_id: r.get(2)?,
                    customer_name: r.get(3)?,
                    customer_gstin: r.get(4)?,
                    customer_phone: r.get(5)?,
                    place_of_supply: r.get(6)?,
                    is_interstate: r.get(7)?,
                    subtotal: r.get(8)?,
                    cgst_total: r.get(9)?,
                    sgst_total: r.get(10)?,
                    igst_total: r.get(11)?,
                    discount_total: r.get(12)?,
                    grand_total: r.get(13)?,
                    payment_method: r.get(14)?,
                    status: r.get(15)?,
                    device_id: r.get(16)?,
                    deleted_at: r.get(17)?,
                    created_at: r.get(18)?,
                    updated_at: r.get(19)?,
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
         FROM sync_outbox ORDER BY created_at DESC LIMIT 200",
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

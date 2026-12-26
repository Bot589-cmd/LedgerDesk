use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: String,
    pub sku: String,
    pub barcode: Option<String>,
    pub name: String,
    pub category: String,
    pub hsn_code: String,
    pub unit: String,
    pub unit_price: f64,
    pub gst_rate: f64,
    pub stock_qty: f64,
    pub reorder_level: f64,
    pub is_active: i64,
    pub version: i64,
    pub device_id: String,
    pub deleted_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertProductInput {
    pub id: Option<String>,
    pub sku: String,
    pub barcode: Option<String>,
    pub name: String,
    pub category: String,
    pub hsn_code: String,
    pub unit: String,
    pub unit_price: f64,
    pub gst_rate: f64,
    pub stock_qty: f64,
    pub reorder_level: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CheckoutItemInput {
    pub product_id: String,
    pub qty: f64,
    pub discount: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateInvoiceInput {
    pub customer_name: String,
    pub customer_gstin: Option<String>,
    pub customer_phone: Option<String>,
    pub place_of_supply: String,
    pub is_interstate: bool,
    pub payment_method: String,
    pub items: Vec<CheckoutItemInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceLineItem {
    pub id: String,
    pub invoice_id: String,
    pub product_id: String,
    pub product_name: String,
    pub sku: String,
    pub hsn_code: String,
    pub qty: f64,
    pub unit: String,
    pub unit_price: f64,
    pub discount: f64,
    pub taxable_value: f64,
    pub gst_rate: f64,
    pub cgst_amount: f64,
    pub sgst_amount: f64,
    pub igst_amount: f64,
    pub line_total: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invoice {
    pub id: String,
    pub invoice_number: String,
    pub customer_name: String,
    pub customer_gstin: Option<String>,
    pub customer_phone: Option<String>,
    pub place_of_supply: String,
    pub is_interstate: i64,
    pub subtotal: f64,
    pub cgst_total: f64,
    pub sgst_total: f64,
    pub igst_total: f64,
    pub discount_total: f64,
    pub grand_total: f64,
    pub payment_method: String,
    pub status: String,
    pub device_id: String,
    pub deleted_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub items: Vec<InvoiceLineItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncOutboxItem {
    pub id: String,
    pub idempotency_key: String,
    pub entity_type: String,
    pub entity_id: String,
    pub operation: String,
    pub payload_json: String,
    pub status: String,
    pub retry_count: i64,
    pub last_error: Option<String>,
    pub device_id: String,
    pub entity_updated_at: String,
    pub created_at: String,
    pub synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncConflict {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub resolution: String,
    pub winner_device_id: String,
    pub winner_updated_at: String,
    pub loser_device_id: String,
    pub loser_updated_at: String,
    pub local_payload: String,
    pub remote_payload: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DbStatus {
    pub mode: &'static str,
    pub journal_mode: String,
    pub synchronous_mode: String,
    pub foreign_keys: bool,
    pub device_id: String,
    pub db_path: String,
    pub ready: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncRunResult {
    pub pushed: usize,
    pub pulled: usize,
    pub conflicts: usize,
    pub failed: usize,
    pub cursor: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfExportResult {
    pub file_path: String,
    pub format: String,
    pub bytes_written: usize,
}

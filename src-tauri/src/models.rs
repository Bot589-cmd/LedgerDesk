use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessSettings {
    pub id: String,
    pub legal_name: String,
    pub trade_name: String,
    pub gstin: String,
    pub state_code: String,
    pub address: String,
    pub phone: String,
    pub upi_vpa: String,
    pub upi_payee_name: String,
    pub updated_at: String,
    pub device_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertBusinessSettingsInput {
    pub legal_name: String,
    pub trade_name: String,
    pub gstin: String,
    pub state_code: String,
    pub address: String,
    pub phone: String,
    pub upi_vpa: String,
    pub upi_payee_name: String,
}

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
    #[serde(default)]
    pub purchase_cost: f64,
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
    #[serde(default)]
    pub purchase_cost: f64,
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
    pub customer_id: Option<String>,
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
    pub customer_id: Option<String>,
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

// ---------- Upgrade 1: Udhaar (Credit) Ledger & WhatsApp Reminders ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgingBuckets {
    pub current_0_14: f64,
    pub days_15_29: f64,
    pub days_30_59: f64,
    pub days_60_plus: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Customer {
    pub id: String,
    pub name: String,
    pub phone: String,
    pub gstin: Option<String>,
    pub place_of_supply: String,
    pub credit_limit: f64,
    pub outstanding_balance: f64,
    pub version: i64,
    pub device_id: String,
    pub deleted_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub aging: Option<AgingBuckets>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertCustomerInput {
    pub id: Option<String>,
    pub name: String,
    pub phone: String,
    pub gstin: Option<String>,
    pub place_of_supply: String,
    pub credit_limit: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditLedgerEntry {
    pub id: String,
    pub customer_id: String,
    pub invoice_id: Option<String>,
    pub entry_type: String, // "DEBIT" | "CREDIT"
    pub amount: f64,
    pub balance_after: f64,
    pub payment_method: Option<String>,
    pub reference_note: Option<String>,
    pub device_id: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RecordSettlementInput {
    pub customer_id: String,
    pub invoice_id: Option<String>,
    pub amount: f64,
    pub payment_method: String,
    pub reference_note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SettlementResult {
    pub entry: CreditLedgerEntry,
    pub customer: Customer,
    pub receipt_message: String,
    pub whatsapp_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WhatsappReminderPayload {
    pub customer_name: String,
    pub customer_phone: String,
    pub pending_balance: f64,
    pub upi_deep_link: String,
    pub transaction_ref: String,
    pub invoice_pdf_path: Option<String>,
    pub message_text: String,
    pub whatsapp_url: String,
}

// ---------- Upgrade 2: Snap-to-Stock (AI Purchase Bill Scanner) ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseBillItem {
    pub id: String,
    pub bill_id: String,
    pub product_id: Option<String>,
    pub name: String,
    pub sku: String,
    pub hsn_code: String,
    pub gst_rate: f64,
    pub qty: f64,
    pub unit: String,
    pub unit_purchase_price: f64,
    pub selling_price: f64,
    pub landed_unit_cost: f64,
    pub profit_margin_inr: f64,
    pub profit_margin_pct: f64,
    pub batch_no: Option<String>,
    pub expiry_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseBill {
    pub id: String,
    pub supplier_name: String,
    pub bill_number: Option<String>,
    pub bill_date: Option<String>,
    pub image_path: Option<String>,
    pub status: String, // "QUEUED_OFFLINE" | "EXTRACTED" | "COMMITTED" | "FAILED"
    pub total_cost: f64,
    pub notes: Option<String>,
    pub device_id: String,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub items: Vec<PurchaseBillItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedBillItemInput {
    pub name: String,
    pub sku: String,
    pub hsn_code: String,
    pub gst_rate: f64,
    pub qty: f64,
    pub unit: String,
    pub unit_purchase_price: f64,
    pub selling_price: f64,
    pub batch_no: Option<String>,
    pub expiry_date: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QueuePurchaseBillInput {
    pub supplier_name: String,
    pub bill_number: Option<String>,
    pub bill_date: Option<String>,
    pub image_base64: Option<String>,
    pub image_ext: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CommitPurchaseBillInput {
    pub bill_id: String,
    pub supplier_name: String,
    pub bill_number: Option<String>,
    pub bill_date: Option<String>,
    pub items: Vec<ExtractedBillItemInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseCostHistory {
    pub id: String,
    pub product_id: String,
    pub bill_id: String,
    pub supplier_name: String,
    pub unit_purchase_price: f64,
    pub gst_rate: f64,
    pub landed_unit_cost: f64,
    pub selling_price_at_purchase: f64,
    pub profit_margin_inr: f64,
    pub profit_margin_pct: f64,
    pub qty: f64,
    pub batch_no: Option<String>,
    pub expiry_date: Option<String>,
    pub created_at: String,
}

// ---------- Upgrade 3: GST Notes & CA-Ready GSTR-1 / GSTR-3B Export ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GstNote {
    pub id: String,
    pub note_number: String,
    pub note_type: String, // "CREDIT" | "DEBIT"
    pub invoice_id: String,
    pub invoice_number: String,
    pub customer_gstin: Option<String>,
    pub place_of_supply: String,
    pub is_interstate: i64,
    pub reason: String,
    pub taxable_value: f64,
    pub gst_rate: f64,
    pub cgst_amount: f64,
    pub sgst_amount: f64,
    pub igst_amount: f64,
    pub total_amount: f64,
    pub device_id: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateGstNoteInput {
    pub invoice_id: String,
    pub note_type: String, // "CREDIT" | "DEBIT"
    pub reason: String,
    pub taxable_value: f64,
    pub gst_rate: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GstValidationIssue {
    pub severity: &'static str, // "ERROR" | "WARNING"
    pub code: &'static str,
    pub entity_id: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GstValidationReport {
    pub period: String,
    pub ready_for_filing: bool,
    pub invoice_count: usize,
    pub note_count: usize,
    pub unsynced_outbox_count: usize,
    pub issues: Vec<GstValidationIssue>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gstr3bSummary {
    pub period: String,
    pub taxable_outward_supplies: f64,
    pub igst_payable: f64,
    pub cgst_payable: f64,
    pub sgst_payable: f64,
    pub total_tax_payable: f64,
    pub credit_notes_taxable: f64,
    pub debit_notes_taxable: f64,
    pub net_taxable_value: f64,
    pub net_igst: f64,
    pub net_cgst: f64,
    pub net_sgst: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GstExportResult {
    pub period: String,
    pub gstr1_json_path: String,
    pub workbook_path: String,
    pub csv_dir: String,
    pub gstr3b: Gstr3bSummary,
    pub validation: GstValidationReport,
    pub gstr1_json_preview: String,
}

// ---------- Upgrade 4: Printer Profiles & ESC/POS Thermal Printing ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrinterProfile {
    pub id: String,
    pub name: String,
    pub transport: String, // "web_bt" | "raw_tcp" | "bluetooth_spp"
    pub address: String,
    pub paper_width_mm: i64, // 58 | 80
    pub is_default: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertPrinterProfileInput {
    pub id: Option<String>,
    pub name: String,
    pub transport: String,
    pub address: String,
    pub paper_width_mm: i64,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct EscPosPayload {
    pub invoice_number: String,
    pub paper_width_mm: i64,
    pub bytes: Vec<u8>,
    pub byte_count: usize,
}

// ---------- Sync & Status ----------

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

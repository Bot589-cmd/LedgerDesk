mod db;
mod errors;
mod escpos;
mod gst_export;
mod keyring_store;
mod models;
mod pdf;
mod snap;
mod sync;
mod udhaar;

#[cfg(test)]
mod tests;

use tauri::{Manager, State};

use db::DbState;
use errors::AppResult;
use models::{
    BusinessSettings, CommitPurchaseBillInput, CreateGstNoteInput, CreateInvoiceInput,
    CreditLedgerEntry, Customer, DbStatus, EscPosPayload, ExtractedBillItemInput,
    GstExportResult, GstNote, GstValidationReport, Invoice, PdfExportResult, PrinterProfile,
    Product, PurchaseBill, PurchaseCostHistory, QueuePurchaseBillInput, RecordSettlementInput,
    SettlementResult, SyncConflict, SyncOutboxItem, SyncRunResult, UpsertBusinessSettingsInput,
    UpsertCustomerInput, UpsertPrinterProfileInput, UpsertProductInput, WhatsappReminderPayload,
};

#[tauri::command]
fn get_db_status(state: State<'_, DbState>) -> AppResult<DbStatus> {
    db::get_db_status(&state)
}

#[tauri::command]
fn get_business_settings(state: State<'_, DbState>) -> AppResult<BusinessSettings> {
    db::get_business_settings(&state)
}

#[tauri::command]
fn upsert_business_settings(
    state: State<'_, DbState>,
    input: UpsertBusinessSettingsInput,
) -> AppResult<BusinessSettings> {
    db::upsert_business_settings(&state, input)
}

#[tauri::command]
fn list_products(state: State<'_, DbState>, include_deleted: Option<bool>) -> AppResult<Vec<Product>> {
    db::list_products(&state, include_deleted.unwrap_or(false))
}

#[tauri::command]
fn find_product_by_barcode(state: State<'_, DbState>, code: String) -> AppResult<Option<Product>> {
    db::find_product_by_barcode(&state, &code)
}

#[tauri::command]
fn upsert_product(state: State<'_, DbState>, input: UpsertProductInput) -> AppResult<Product> {
    db::upsert_product(&state, input)
}

#[tauri::command]
fn soft_delete_product(state: State<'_, DbState>, product_id: String) -> AppResult<()> {
    db::soft_delete_product(&state, &product_id)
}

#[tauri::command]
fn adjust_product_stock(
    state: State<'_, DbState>,
    product_id: String,
    delta_qty: f64,
) -> AppResult<Product> {
    db::adjust_product_stock(&state, &product_id, delta_qty)
}

#[tauri::command]
fn create_invoice(state: State<'_, DbState>, input: CreateInvoiceInput) -> AppResult<Invoice> {
    db::create_invoice_atomic(&state, input)
}

#[tauri::command]
fn list_invoices(state: State<'_, DbState>) -> AppResult<Vec<Invoice>> {
    db::list_invoices(&state)
}

#[tauri::command]
fn get_invoice_with_items(state: State<'_, DbState>, invoice_id: String) -> AppResult<Invoice> {
    db::get_invoice_with_items(&state, &invoice_id)
}

#[tauri::command]
fn list_outbox(state: State<'_, DbState>) -> AppResult<Vec<SyncOutboxItem>> {
    db::list_outbox(&state)
}

#[tauri::command]
fn list_conflicts(state: State<'_, DbState>) -> AppResult<Vec<SyncConflict>> {
    db::list_conflicts(&state)
}

#[tauri::command]
fn export_invoice_pdf(
    app: tauri::AppHandle,
    state: State<'_, DbState>,
    invoice_id: String,
    format: String,
) -> AppResult<PdfExportResult> {
    let invoice = db::get_invoice_with_items(&state, &invoice_id)?;
    let settings = db::get_business_settings(&state)?;
    let base_dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(|e| errors::AppError::Pdf(e.to_string()))?;
    pdf::export_invoice_pdf(&invoice, &settings, &format, base_dir.join("LedgerDesk-Invoices"))
}

// --- Upgrade 1: Udhaar Credit Ledger & WhatsApp Reminders ---

#[tauri::command]
fn upsert_customer(state: State<'_, DbState>, input: UpsertCustomerInput) -> AppResult<Customer> {
    udhaar::upsert_customer(&state, input)
}

#[tauri::command]
fn list_customers(state: State<'_, DbState>) -> AppResult<Vec<Customer>> {
    udhaar::list_customers(&state)
}

#[tauri::command]
fn list_customer_ledger(
    state: State<'_, DbState>,
    customer_id: String,
) -> AppResult<Vec<CreditLedgerEntry>> {
    udhaar::list_customer_ledger(&state, &customer_id)
}

#[tauri::command]
fn record_udhaar_settlement(
    state: State<'_, DbState>,
    input: RecordSettlementInput,
) -> AppResult<SettlementResult> {
    udhaar::record_udhaar_settlement(&state, input)
}

#[tauri::command]
fn build_whatsapp_reminder(
    state: State<'_, DbState>,
    customer_id: String,
    invoice_pdf_path: Option<String>,
) -> AppResult<WhatsappReminderPayload> {
    udhaar::build_whatsapp_reminder(&state, &customer_id, invoice_pdf_path)
}

// --- Upgrade 2: Snap-to-Stock ---

#[tauri::command]
fn queue_purchase_bill(
    app: tauri::AppHandle,
    state: State<'_, DbState>,
    input: QueuePurchaseBillInput,
) -> AppResult<PurchaseBill> {
    let bills_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| errors::AppError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?
        .join("purchase_bills");
    snap::queue_purchase_bill(&state, bills_dir, input)
}

#[tauri::command]
async fn extract_bill_with_vision(
    state: State<'_, DbState>,
    bill_id: String,
    vision_endpoint: String,
    model: String,
) -> AppResult<Vec<ExtractedBillItemInput>> {
    snap::extract_bill_with_vision(&state, &bill_id, &vision_endpoint, &model).await
}

#[tauri::command]
fn commit_purchase_bill(
    state: State<'_, DbState>,
    input: CommitPurchaseBillInput,
) -> AppResult<PurchaseBill> {
    snap::commit_purchase_bill(&state, input)
}

#[tauri::command]
fn list_purchase_bills(state: State<'_, DbState>) -> AppResult<Vec<PurchaseBill>> {
    snap::list_purchase_bills(&state)
}

#[tauri::command]
fn list_cost_history(
    state: State<'_, DbState>,
    product_id: Option<String>,
) -> AppResult<Vec<PurchaseCostHistory>> {
    snap::list_cost_history(&state, product_id)
}

// --- Upgrade 3: GST Notes & CA-Ready GSTR-1 / GSTR-3B Export ---

#[tauri::command]
fn create_gst_note(state: State<'_, DbState>, input: CreateGstNoteInput) -> AppResult<GstNote> {
    gst_export::create_gst_note(&state, input)
}

#[tauri::command]
fn list_gst_notes(state: State<'_, DbState>) -> AppResult<Vec<GstNote>> {
    gst_export::list_gst_notes(&state)
}

#[tauri::command]
fn validate_gst_period(state: State<'_, DbState>, period: String) -> AppResult<GstValidationReport> {
    gst_export::validate_gst_period(&state, &period)
}

#[tauri::command]
fn export_gst_package(
    app: tauri::AppHandle,
    state: State<'_, DbState>,
    period: String,
) -> AppResult<GstExportResult> {
    let base_dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(|e| errors::AppError::Export(e.to_string()))?;
    gst_export::export_gst_package(&state, &period, base_dir.join("LedgerDesk-GST-Exports"))
}

// --- Upgrade 4: Direct ESC/POS Thermal Printing ---

#[tauri::command]
fn build_escpos_receipt(
    state: State<'_, DbState>,
    invoice_id: String,
    paper_width_mm: i64,
) -> AppResult<EscPosPayload> {
    let invoice = db::get_invoice_with_items(&state, &invoice_id)?;
    let settings = db::get_business_settings(&state)?;
    Ok(escpos::build_escpos_receipt(&invoice, &settings, paper_width_mm))
}

#[tauri::command]
fn print_escpos_tcp(
    state: State<'_, DbState>,
    invoice_id: String,
    address: String,
    paper_width_mm: i64,
) -> AppResult<usize> {
    let invoice = db::get_invoice_with_items(&state, &invoice_id)?;
    let settings = db::get_business_settings(&state)?;
    let payload = escpos::build_escpos_receipt(&invoice, &settings, paper_width_mm);
    escpos::send_raw_tcp_with_retry(&address, &payload.bytes, 2)?;
    Ok(payload.byte_count)
}

#[tauri::command]
fn upsert_printer_profile(
    state: State<'_, DbState>,
    input: UpsertPrinterProfileInput,
) -> AppResult<PrinterProfile> {
    escpos::upsert_printer_profile(&state, input)
}

#[tauri::command]
fn list_printer_profiles(state: State<'_, DbState>) -> AppResult<Vec<PrinterProfile>> {
    escpos::list_printer_profiles(&state)
}

#[tauri::command]
fn delete_printer_profile(state: State<'_, DbState>, id: String) -> AppResult<()> {
    escpos::delete_printer_profile(&state, &id)
}

// --- OS Keyring Secrets ---

#[tauri::command]
fn store_sync_token(token: String) -> AppResult<()> {
    keyring_store::store_sync_token(&token)
}

#[tauri::command]
fn has_sync_token() -> AppResult<bool> {
    Ok(keyring_store::get_sync_token()?.is_some())
}

#[tauri::command]
fn delete_sync_token() -> AppResult<()> {
    keyring_store::delete_sync_token()
}

#[tauri::command]
fn store_ai_api_key(key: String) -> AppResult<()> {
    keyring_store::store_ai_api_key(&key)
}

#[tauri::command]
fn has_ai_api_key() -> AppResult<bool> {
    Ok(keyring_store::get_ai_api_key()?.is_some())
}

#[tauri::command]
fn delete_ai_api_key() -> AppResult<()> {
    keyring_store::delete_ai_api_key()
}

#[tauri::command]
async fn trigger_sync(state: State<'_, DbState>, endpoint_url: String) -> AppResult<SyncRunResult> {
    sync::run_sync(&state, &endpoint_url).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let db_path = data_dir.join("ledgerdesk.db");
            let state = db::open_and_migrate(db_path)
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_db_status,
            get_business_settings,
            upsert_business_settings,
            list_products,
            find_product_by_barcode,
            upsert_product,
            soft_delete_product,
            adjust_product_stock,
            create_invoice,
            list_invoices,
            get_invoice_with_items,
            list_outbox,
            list_conflicts,
            export_invoice_pdf,
            upsert_customer,
            list_customers,
            list_customer_ledger,
            record_udhaar_settlement,
            build_whatsapp_reminder,
            queue_purchase_bill,
            extract_bill_with_vision,
            commit_purchase_bill,
            list_purchase_bills,
            list_cost_history,
            create_gst_note,
            list_gst_notes,
            validate_gst_period,
            export_gst_package,
            build_escpos_receipt,
            print_escpos_tcp,
            upsert_printer_profile,
            list_printer_profiles,
            delete_printer_profile,
            store_sync_token,
            has_sync_token,
            delete_sync_token,
            store_ai_api_key,
            has_ai_api_key,
            delete_ai_api_key,
            trigger_sync,
        ])
        .run(tauri::generate_context!())
        .expect("error while running LedgerDesk");
}

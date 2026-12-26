mod db;
mod errors;
mod keyring_store;
mod models;
mod pdf;
mod sync;

use tauri::{Manager, State};

use db::DbState;
use errors::AppResult;
use models::{
    CreateInvoiceInput, DbStatus, Invoice, PdfExportResult, Product, SyncConflict,
    SyncOutboxItem, SyncRunResult, UpsertProductInput,
};

#[tauri::command]
fn get_db_status(state: State<'_, DbState>) -> AppResult<DbStatus> {
    db::get_db_status(&state)
}

#[tauri::command]
fn list_products(state: State<'_, DbState>, include_deleted: Option<bool>) -> AppResult<Vec<Product>> {
    db::list_products(&state, include_deleted.unwrap_or(false))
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
    let base_dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(|e| errors::AppError::Pdf(e.to_string()))?;
    pdf::export_invoice_pdf(&invoice, &format, base_dir.join("LedgerDesk-Invoices"))
}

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
            list_products,
            upsert_product,
            soft_delete_product,
            adjust_product_stock,
            create_invoice,
            list_invoices,
            get_invoice_with_items,
            list_outbox,
            list_conflicts,
            export_invoice_pdf,
            store_sync_token,
            has_sync_token,
            delete_sync_token,
            trigger_sync,
        ])
        .run(tauri::generate_context!())
        .expect("error while running LedgerDesk");
}

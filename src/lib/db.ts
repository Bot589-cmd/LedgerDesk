import { invoke } from "@tauri-apps/api/core";
import type {
  AppErrorPayload,
  BusinessSettings,
  CreditLedgerEntry,
  Customer,
  DbStatus,
  EscPosPayload,
  ExtractedBillItemInput,
  GstExportResult,
  GstNote,
  GstValidationReport,
  Invoice,
  PaymentMethod,
  PdfExportResult,
  PrinterProfile,
  Product,
  PurchaseBill,
  PurchaseCostHistory,
  SettlementResult,
  SyncConflict,
  SyncOutboxItem,
  SyncRunResult,
  UpsertBusinessSettingsInput,
  UpsertCustomerInput,
  UpsertProductInput,
  WhatsappReminderPayload,
} from "../types/ledger";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function formatError(err: unknown): string {
  if (typeof err === "string") return err;
  if (err && typeof err === "object") {
    const payload = err as AppErrorPayload;
    if (payload.code && payload.message) {
      return `[${payload.code}] ${payload.message}`;
    }
    if (payload.message) return payload.message;
  }
  return "Unexpected application error";
}

function assertDesktop(): void {
  if (!isTauriRuntime()) {
    throw new Error(
      "LedgerDesk requires the Tauri runtime for SQLite WAL, OS keyring, and native PDF/ESC-POS export."
    );
  }
}

export async function getDbStatus(): Promise<DbStatus> {
  assertDesktop();
  return invoke<DbStatus>("get_db_status");
}

export async function getBusinessSettings(): Promise<BusinessSettings> {
  assertDesktop();
  return invoke<BusinessSettings>("get_business_settings");
}

export async function upsertBusinessSettings(
  input: UpsertBusinessSettingsInput
): Promise<BusinessSettings> {
  assertDesktop();
  return invoke<BusinessSettings>("upsert_business_settings", { input });
}

export async function listProducts(includeDeleted = false): Promise<Product[]> {
  assertDesktop();
  return invoke<Product[]>("list_products", { includeDeleted });
}

export async function findProductByBarcode(code: string): Promise<Product | null> {
  assertDesktop();
  return invoke<Product | null>("find_product_by_barcode", { code });
}

export async function upsertProduct(input: UpsertProductInput): Promise<Product> {
  assertDesktop();
  return invoke<Product>("upsert_product", { input });
}

export async function softDeleteProduct(productId: string): Promise<void> {
  assertDesktop();
  return invoke<void>("soft_delete_product", { productId });
}

export async function adjustProductStock(
  productId: string,
  deltaQty: number
): Promise<Product> {
  assertDesktop();
  return invoke<Product>("adjust_product_stock", { productId, deltaQty });
}

export interface CreateInvoicePayload {
  customer_id: string | null;
  customer_name: string;
  customer_gstin: string | null;
  customer_phone: string | null;
  place_of_supply: string;
  is_interstate: boolean;
  payment_method: PaymentMethod;
  items: Array<{ product_id: string; qty: number; discount: number }>;
}

export async function createInvoice(input: CreateInvoicePayload): Promise<Invoice> {
  assertDesktop();
  return invoke<Invoice>("create_invoice", { input });
}

export async function listInvoices(): Promise<Invoice[]> {
  assertDesktop();
  return invoke<Invoice[]>("list_invoices");
}

export async function getInvoiceWithItems(invoiceId: string): Promise<Invoice> {
  assertDesktop();
  return invoke<Invoice>("get_invoice_with_items", { invoiceId });
}

export async function listOutbox(): Promise<SyncOutboxItem[]> {
  assertDesktop();
  return invoke<SyncOutboxItem[]>("list_outbox");
}

export async function listConflicts(): Promise<SyncConflict[]> {
  assertDesktop();
  return invoke<SyncConflict[]>("list_conflicts");
}

export async function exportInvoicePdf(
  invoiceId: string,
  format: "a4" | "thermal"
): Promise<PdfExportResult> {
  assertDesktop();
  return invoke<PdfExportResult>("export_invoice_pdf", { invoiceId, format });
}

// --- Upgrade 1: Udhaar ---
export async function upsertCustomer(input: UpsertCustomerInput): Promise<Customer> {
  assertDesktop();
  return invoke<Customer>("upsert_customer", { input });
}

export async function listCustomers(): Promise<Customer[]> {
  assertDesktop();
  return invoke<Customer[]>("list_customers");
}

export async function listCustomerLedger(
  customerId: string
): Promise<CreditLedgerEntry[]> {
  assertDesktop();
  return invoke<CreditLedgerEntry[]>("list_customer_ledger", { customerId });
}

export async function recordUdhaarSettlement(input: {
  customer_id: string;
  invoice_id: string | null;
  amount: number;
  payment_method: string;
  reference_note: string | null;
}): Promise<SettlementResult> {
  assertDesktop();
  return invoke<SettlementResult>("record_udhaar_settlement", { input });
}

export async function buildWhatsappReminder(
  customerId: string,
  invoicePdfPath: string | null
): Promise<WhatsappReminderPayload> {
  assertDesktop();
  return invoke<WhatsappReminderPayload>("build_whatsapp_reminder", {
    customerId,
    invoicePdfPath,
  });
}

// --- Upgrade 2: Snap-to-Stock ---
export async function queuePurchaseBill(input: {
  supplier_name: string;
  bill_number: string | null;
  bill_date: string | null;
  image_base64: string | null;
  image_ext: string | null;
  notes: string | null;
}): Promise<PurchaseBill> {
  assertDesktop();
  return invoke<PurchaseBill>("queue_purchase_bill", { input });
}

export async function extractBillWithVision(
  billId: string,
  visionEndpoint: string,
  model: string
): Promise<ExtractedBillItemInput[]> {
  assertDesktop();
  return invoke<ExtractedBillItemInput[]>("extract_bill_with_vision", {
    billId,
    visionEndpoint,
    model,
  });
}

export async function commitPurchaseBill(input: {
  bill_id: string;
  supplier_name: string;
  bill_number: string | null;
  bill_date: string | null;
  items: ExtractedBillItemInput[];
}): Promise<PurchaseBill> {
  assertDesktop();
  return invoke<PurchaseBill>("commit_purchase_bill", { input });
}

export async function listPurchaseBills(): Promise<PurchaseBill[]> {
  assertDesktop();
  return invoke<PurchaseBill[]>("list_purchase_bills");
}

export async function listCostHistory(
  productId: string | null = null
): Promise<PurchaseCostHistory[]> {
  assertDesktop();
  return invoke<PurchaseCostHistory[]>("list_cost_history", { productId });
}

// --- Upgrade 3: GST Notes & Export ---
export async function createGstNote(input: {
  invoice_id: string;
  note_type: "CREDIT" | "DEBIT";
  reason: string;
  taxable_value: number;
  gst_rate: number;
}): Promise<GstNote> {
  assertDesktop();
  return invoke<GstNote>("create_gst_note", { input });
}

export async function listGstNotes(): Promise<GstNote[]> {
  assertDesktop();
  return invoke<GstNote[]>("list_gst_notes");
}

export async function validateGstPeriod(period: string): Promise<GstValidationReport> {
  assertDesktop();
  return invoke<GstValidationReport>("validate_gst_period", { period });
}

export async function exportGstPackage(period: string): Promise<GstExportResult> {
  assertDesktop();
  return invoke<GstExportResult>("export_gst_package", { period });
}

// --- Upgrade 4: ESC/POS Bluetooth & TCP Printing ---
export async function buildEscposReceipt(
  invoiceId: string,
  paperWidthMm: 58 | 80
): Promise<EscPosPayload> {
  assertDesktop();
  return invoke<EscPosPayload>("build_escpos_receipt", {
    invoiceId,
    paperWidthMm,
  });
}

export async function printEscposTcp(
  invoiceId: string,
  address: string,
  paperWidthMm: 58 | 80
): Promise<number> {
  assertDesktop();
  return invoke<number>("print_escpos_tcp", {
    invoiceId,
    address,
    paperWidthMm,
  });
}

export async function upsertPrinterProfile(input: {
  id?: string;
  name: string;
  transport: "web_bt" | "raw_tcp" | "bluetooth_spp";
  address: string;
  paper_width_mm: 58 | 80;
  is_default: boolean;
}): Promise<PrinterProfile> {
  assertDesktop();
  return invoke<PrinterProfile>("upsert_printer_profile", { input });
}

export async function listPrinterProfiles(): Promise<PrinterProfile[]> {
  assertDesktop();
  return invoke<PrinterProfile[]>("list_printer_profiles");
}

export async function deletePrinterProfile(id: string): Promise<void> {
  assertDesktop();
  return invoke<void>("delete_printer_profile", { id });
}

// --- OS Keyring Secrets ---
export async function storeSyncToken(token: string): Promise<void> {
  assertDesktop();
  return invoke<void>("store_sync_token", { token });
}

export async function hasSyncToken(): Promise<boolean> {
  assertDesktop();
  return invoke<boolean>("has_sync_token");
}

export async function deleteSyncToken(): Promise<void> {
  assertDesktop();
  return invoke<void>("delete_sync_token");
}

export async function storeAiApiKey(key: string): Promise<void> {
  assertDesktop();
  return invoke<void>("store_ai_api_key", { key });
}

export async function hasAiApiKey(): Promise<boolean> {
  assertDesktop();
  return invoke<boolean>("has_ai_api_key");
}

export async function deleteAiApiKey(): Promise<void> {
  assertDesktop();
  return invoke<void>("delete_ai_api_key");
}

export async function triggerSync(endpointUrl: string): Promise<SyncRunResult> {
  assertDesktop();
  return invoke<SyncRunResult>("trigger_sync", { endpointUrl });
}

export interface BusinessSettings {
  id: string;
  legal_name: string;
  trade_name: string;
  gstin: string;
  state_code: string;
  address: string;
  phone: string;
  upi_vpa: string;
  upi_payee_name: string;
  updated_at: string;
  device_id: string;
}

export interface UpsertBusinessSettingsInput {
  legal_name: string;
  trade_name: string;
  gstin: string;
  state_code: string;
  address: string;
  phone: string;
  upi_vpa: string;
  upi_payee_name: string;
}

export interface Product {
  id: string;
  sku: string;
  barcode: string | null;
  name: string;
  category: string;
  hsn_code: string;
  unit: string;
  unit_price: number;
  purchase_cost: number;
  gst_rate: number;
  stock_qty: number;
  reorder_level: number;
  is_active: number;
  version: number;
  device_id: string;
  deleted_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface UpsertProductInput {
  id?: string;
  sku: string;
  barcode?: string | null;
  name: string;
  category: string;
  hsn_code: string;
  unit: string;
  unit_price: number;
  purchase_cost?: number;
  gst_rate: number;
  stock_qty: number;
  reorder_level: number;
}

export interface CartItem {
  product: Product;
  qty: number;
  discount: number;
}

export interface InvoiceLineItem {
  id: string;
  invoice_id: string;
  product_id: string;
  product_name: string;
  sku: string;
  hsn_code: string;
  qty: number;
  unit: string;
  unit_price: number;
  discount: number;
  taxable_value: number;
  gst_rate: number;
  cgst_amount: number;
  sgst_amount: number;
  igst_amount: number;
  line_total: number;
}

export type PaymentMethod = "CASH" | "UPI" | "CARD" | "CREDIT";

export interface Invoice {
  id: string;
  invoice_number: string;
  customer_id: string | null;
  customer_name: string;
  customer_gstin: string | null;
  customer_phone: string | null;
  place_of_supply: string;
  is_interstate: number;
  subtotal: number;
  cgst_total: number;
  sgst_total: number;
  igst_total: number;
  discount_total: number;
  grand_total: number;
  payment_method: PaymentMethod;
  status: string;
  device_id: string;
  deleted_at: string | null;
  created_at: string;
  updated_at: string;
  items?: InvoiceLineItem[];
}

export interface AgingBuckets {
  current_0_14: number;
  days_15_29: number;
  days_30_59: number;
  days_60_plus: number;
}

export interface Customer {
  id: string;
  name: string;
  phone: string;
  gstin: string | null;
  place_of_supply: string;
  credit_limit: number;
  outstanding_balance: number;
  version: number;
  device_id: string;
  deleted_at: string | null;
  created_at: string;
  updated_at: string;
  aging?: AgingBuckets | null;
}

export interface UpsertCustomerInput {
  id?: string;
  name: string;
  phone: string;
  gstin?: string | null;
  place_of_supply: string;
  credit_limit: number;
}

export interface CreditLedgerEntry {
  id: string;
  customer_id: string;
  invoice_id: string | null;
  entry_type: "DEBIT" | "CREDIT";
  amount: number;
  balance_after: number;
  payment_method: string | null;
  reference_note: string | null;
  device_id: string;
  created_at: string;
  updated_at: string;
}

export interface SettlementResult {
  entry: CreditLedgerEntry;
  customer: Customer;
  receipt_message: string;
  whatsapp_url: string;
}

export interface WhatsappReminderPayload {
  customer_name: string;
  customer_phone: string;
  pending_balance: number;
  upi_deep_link: string;
  transaction_ref: string;
  invoice_pdf_path: string | null;
  message_text: string;
  whatsapp_url: string;
}

export interface ExtractedBillItemInput {
  name: string;
  sku: string;
  hsn_code: string;
  gst_rate: number;
  qty: number;
  unit: string;
  unit_purchase_price: number;
  selling_price: number;
  batch_no: string | null;
  expiry_date: string | null;
}

export interface PurchaseBillItem extends ExtractedBillItemInput {
  id: string;
  bill_id: string;
  product_id: string | null;
  landed_unit_cost: number;
  profit_margin_inr: number;
  profit_margin_pct: number;
}

export interface PurchaseBill {
  id: string;
  supplier_name: string;
  bill_number: string | null;
  bill_date: string | null;
  image_path: string | null;
  status: string;
  total_cost: number;
  notes: string | null;
  device_id: string;
  created_at: string;
  updated_at: string;
  items?: PurchaseBillItem[];
}

export interface PurchaseCostHistory {
  id: string;
  product_id: string;
  bill_id: string;
  supplier_name: string;
  unit_purchase_price: number;
  gst_rate: number;
  landed_unit_cost: number;
  selling_price_at_purchase: number;
  profit_margin_inr: number;
  profit_margin_pct: number;
  qty: number;
  batch_no: string | null;
  expiry_date: string | null;
  created_at: string;
}

export interface GstNote {
  id: string;
  note_number: string;
  note_type: "CREDIT" | "DEBIT";
  invoice_id: string;
  invoice_number: string;
  customer_gstin: string | null;
  place_of_supply: string;
  is_interstate: number;
  reason: string;
  taxable_value: number;
  gst_rate: number;
  cgst_amount: number;
  sgst_amount: number;
  igst_amount: number;
  total_amount: number;
  device_id: string;
  created_at: string;
  updated_at: string;
}

export interface GstValidationIssue {
  severity: "ERROR" | "WARNING";
  code: string;
  entity_id: string;
  message: string;
}

export interface GstValidationReport {
  period: string;
  ready_for_filing: boolean;
  invoice_count: number;
  note_count: number;
  unsynced_outbox_count: number;
  issues: GstValidationIssue[];
}

export interface Gstr3bSummary {
  period: string;
  taxable_outward_supplies: number;
  igst_payable: number;
  cgst_payable: number;
  sgst_payable: number;
  total_tax_payable: number;
  credit_notes_taxable: number;
  debit_notes_taxable: number;
  net_taxable_value: number;
  net_igst: number;
  net_cgst: number;
  net_sgst: number;
}

export interface GstExportResult {
  period: string;
  gstr1_json_path: string;
  workbook_path: string;
  csv_dir: string;
  gstr3b: Gstr3bSummary;
  validation: GstValidationReport;
  gstr1_json_preview: string;
}

export interface PrinterProfile {
  id: string;
  name: string;
  transport: "web_bt" | "raw_tcp" | "bluetooth_spp";
  address: string;
  paper_width_mm: 58 | 80;
  is_default: number;
  created_at: string;
  updated_at: string;
}

export interface EscPosPayload {
  invoice_number: string;
  paper_width_mm: number;
  bytes: number[];
  byte_count: number;
}

export type SyncStatus = "PENDING" | "SYNCED" | "FAILED";

export interface SyncOutboxItem {
  id: string;
  idempotency_key: string;
  entity_type: string;
  entity_id: string;
  operation: string;
  payload_json: string;
  status: SyncStatus;
  retry_count: number;
  last_error: string | null;
  device_id: string;
  entity_updated_at: string;
  created_at: string;
  synced_at: string | null;
}

export interface SyncConflict {
  id: string;
  entity_type: string;
  entity_id: string;
  resolution: string;
  winner_device_id: string;
  winner_updated_at: string;
  loser_device_id: string;
  loser_updated_at: string;
  local_payload: string;
  remote_payload: string;
  created_at: string;
}

export interface DbStatus {
  mode: string;
  journal_mode: string;
  synchronous_mode: string;
  foreign_keys: boolean;
  device_id: string;
  db_path: string;
  ready: boolean;
}

export interface SyncRunResult {
  pushed: number;
  pulled: number;
  conflicts: number;
  failed: number;
  cursor: string | null;
  message: string;
}

export interface PdfExportResult {
  file_path: string;
  format: string;
  bytes_written: number;
}

export interface AppErrorPayload {
  code?: string;
  message?: string;
  details?: Record<string, unknown>;
}

export interface Product {
  id: string;
  sku: string;
  barcode: string | null;
  name: string;
  category: string;
  hsn_code: string;
  unit: string;
  unit_price: number;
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

import { invoke } from "@tauri-apps/api/core";
import type {
  AppErrorPayload,
  DbStatus,
  Invoice,
  PaymentMethod,
  PdfExportResult,
  Product,
  SyncConflict,
  SyncOutboxItem,
  SyncRunResult,
  UpsertProductInput,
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
      "LedgerDesk requires the Tauri desktop runtime for SQLite WAL, OS keyring, and native PDF export."
    );
  }
}

export async function getDbStatus(): Promise<DbStatus> {
  assertDesktop();
  return invoke<DbStatus>("get_db_status");
}

export async function listProducts(includeDeleted = false): Promise<Product[]> {
  assertDesktop();
  return invoke<Product[]>("list_products", { includeDeleted });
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

export async function triggerSync(endpointUrl: string): Promise<SyncRunResult> {
  assertDesktop();
  return invoke<SyncRunResult>("trigger_sync", { endpointUrl });
}

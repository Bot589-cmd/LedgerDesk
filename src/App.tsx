import { useEffect, useState } from "react";
import { AlertCircle, Boxes, ReceiptIndianRupee } from "lucide-react";
import type {
  CartItem,
  DbStatus,
  Invoice,
  InvoiceLineItem,
  PaymentMethod,
  Product,
  SyncConflict,
  SyncOutboxItem,
  UpsertProductInput,
} from "./types/ledger";
import {
  adjustProductStock,
  createInvoice,
  deleteSyncToken,
  exportInvoicePdf,
  formatError,
  getDbStatus,
  getInvoiceWithItems,
  hasSyncToken,
  isTauriRuntime,
  listConflicts,
  listInvoices,
  listOutbox,
  listProducts,
  softDeleteProduct,
  storeSyncToken,
  triggerSync,
  upsertProduct,
} from "./lib/db";
import {
  buildInvoiceLineItems,
  calculateCartTotals,
  generateInvoiceNumber,
} from "./lib/tax";
import { SyncStatusBadge } from "./components/SyncStatusBadge";
import { ProductSearchPanel } from "./components/ProductSearchPanel";
import { CartCheckoutPanel } from "./components/CartCheckoutPanel";
import { InvoicePreviewModal } from "./components/InvoicePreviewModal";
import { StockLedgerView } from "./components/StockLedgerView";
import { ProductFormModal } from "./components/ProductFormModal";
import { SyncSettingsModal } from "./components/SyncSettingsModal";

type ActiveTab = "billing" | "ledger";

interface PreviewState {
  invoice: Invoice;
  items: InvoiceLineItem[];
  isDraft: boolean;
}

const ENDPOINT_STORAGE_KEY = "ledgerdesk_sync_endpoint";

export default function App() {
  const [activeTab, setActiveTab] = useState<ActiveTab>("billing");
  const [dbStatus, setDbStatus] = useState<DbStatus>({
    mode: isTauriRuntime() ? "tauri-rusqlite" : "browser-disabled",
    journal_mode: "—",
    synchronous_mode: "—",
    foreign_keys: false,
    device_id: "",
    db_path: "",
    ready: false,
  });
  const [desktopMissing, setDesktopMissing] = useState(false);

  const [products, setProducts] = useState<Product[]>([]);
  const [invoices, setInvoices] = useState<Invoice[]>([]);
  const [outbox, setOutbox] = useState<SyncOutboxItem[]>([]);
  const [conflicts, setConflicts] = useState<SyncConflict[]>([]);
  const [cart, setCart] = useState<CartItem[]>([]);

  const [customerName, setCustomerName] = useState("Walk-in Customer");
  const [customerGstin, setCustomerGstin] = useState("");
  const [customerPhone, setCustomerPhone] = useState("");
  const [placeOfSupply, setPlaceOfSupply] = useState("27-Maharashtra");
  const [isInterstate, setIsInterstate] = useState(false);
  const [paymentMethod, setPaymentMethod] = useState<PaymentMethod>("UPI");

  const [endpointUrl, setEndpointUrl] = useState(
    () => localStorage.getItem(ENDPOINT_STORAGE_KEY) || ""
  );
  const [tokenConfigured, setTokenConfigured] = useState(false);
  const [showSyncSettings, setShowSyncSettings] = useState(false);
  const [editingProduct, setEditingProduct] = useState<Product | null | undefined>(
    undefined
  );

  const [isOnline, setIsOnline] = useState(() =>
    typeof navigator !== "undefined" ? navigator.onLine : true
  );
  const [isSyncing, setIsSyncing] = useState(false);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [preview, setPreview] = useState<PreviewState | null>(null);
  const [toast, setToast] = useState<{ text: string; tone: "ok" | "err" } | null>(
    null
  );

  function showToast(text: string, tone: "ok" | "err" = "ok") {
    setToast({ text, tone });
    window.setTimeout(() => setToast(null), tone === "err" ? 4500 : 2800);
  }

  async function refreshAll() {
    const [status, p, inv, out, cnf, hasTok] = await Promise.all([
      getDbStatus(),
      listProducts(),
      listInvoices(),
      listOutbox(),
      listConflicts(),
      hasSyncToken(),
    ]);
    setDbStatus(status);
    setProducts(p);
    setInvoices(inv);
    setOutbox(out);
    setConflicts(cnf);
    setTokenConfigured(hasTok);
  }

  useEffect(() => {
    if (!isTauriRuntime()) {
      setDesktopMissing(true);
      return;
    }

    refreshAll().catch((err) => showToast(formatError(err), "err"));

    const onOnline = () => setIsOnline(true);
    const onOffline = () => setIsOnline(false);
    window.addEventListener("online", onOnline);
    window.addEventListener("offline", onOffline);
    return () => {
      window.removeEventListener("online", onOnline);
      window.removeEventListener("offline", onOffline);
    };
  }, []);

  function handleAddToCart(product: Product) {
    setCart((prev) => {
      const existing = prev.find((i) => i.product.id === product.id);
      if (existing) {
        if (existing.qty >= product.stock_qty) return prev;
        return prev.map((i) =>
          i.product.id === product.id ? { ...i, qty: i.qty + 1 } : i
        );
      }
      if (product.stock_qty <= 0) return prev;
      return [...prev, { product, qty: 1, discount: 0 }];
    });
  }

  function handleUpdateQty(productId: string, delta: number) {
    setCart((prev) =>
      prev
        .map((i) => {
          if (i.product.id !== productId) return i;
          const next = i.qty + delta;
          if (next <= 0) return null;
          return { ...i, qty: Math.min(next, i.product.stock_qty) };
        })
        .filter((item): item is CartItem => item !== null)
    );
  }

  function handleUpdateDiscount(productId: string, discount: number) {
    setCart((prev) =>
      prev.map((i) => (i.product.id === productId ? { ...i, discount } : i))
    );
  }

  function handleRemoveItem(productId: string) {
    setCart((prev) => prev.filter((i) => i.product.id !== productId));
  }

  function handlePreviewDraft() {
    if (cart.length === 0) return;
    const totals = calculateCartTotals(cart, isInterstate);
    const draftId = "draft";
    const draftInvoice: Invoice = {
      id: draftId,
      invoice_number: generateInvoiceNumber(invoices.length + 1),
      customer_name: customerName.trim() || "Walk-in Customer",
      customer_gstin: customerGstin.trim() || null,
      customer_phone: customerPhone.trim() || null,
      place_of_supply: placeOfSupply,
      is_interstate: isInterstate ? 1 : 0,
      subtotal: totals.subtotal,
      cgst_total: totals.cgstTotal,
      sgst_total: totals.sgstTotal,
      igst_total: totals.igstTotal,
      discount_total: totals.discountTotal,
      grand_total: totals.grandTotal,
      payment_method: paymentMethod,
      status: "DRAFT",
      device_id: dbStatus.device_id,
      deleted_at: null,
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    };
    setPreview({
      invoice: draftInvoice,
      items: buildInvoiceLineItems(draftId, totals),
      isDraft: true,
    });
  }

  async function handleCheckout() {
    if (cart.length === 0 || isSubmitting) return;
    setIsSubmitting(true);
    try {
      const committed = await createInvoice({
        customer_name: customerName.trim() || "Walk-in Customer",
        customer_gstin: customerGstin.trim() || null,
        customer_phone: customerPhone.trim() || null,
        place_of_supply: placeOfSupply,
        is_interstate: isInterstate,
        payment_method: paymentMethod,
        items: cart.map((i) => ({
          product_id: i.product.id,
          qty: i.qty,
          discount: i.discount,
        })),
      });
      await refreshAll();
      setCart([]);
      setCustomerGstin("");
      setCustomerPhone("");
      setCustomerName("Walk-in Customer");
      setPreview({
        invoice: committed,
        items: committed.items ?? [],
        isDraft: false,
      });
      showToast(`Invoice ${committed.invoice_number} committed atomically`);
    } catch (err) {
      showToast(formatError(err), "err");
    } finally {
      setIsSubmitting(false);
    }
  }

  async function handleOpenInvoice(invoiceId: string) {
    try {
      const inv = await getInvoiceWithItems(invoiceId);
      setPreview({ invoice: inv, items: inv.items ?? [], isDraft: false });
    } catch (err) {
      showToast(formatError(err), "err");
    }
  }

  async function handleExportPdf(invoiceId: string, format: "a4" | "thermal") {
    try {
      const res = await exportInvoicePdf(invoiceId, format);
      showToast(`Saved ${res.format.toUpperCase()} PDF (${res.bytes_written} bytes): ${res.file_path}`);
    } catch (err) {
      showToast(formatError(err), "err");
    }
  }

  async function handleUpsertProduct(input: UpsertProductInput) {
    try {
      await upsertProduct(input);
      await refreshAll();
      showToast("Product saved to SQLite & queued for sync");
    } catch (err) {
      showToast(formatError(err), "err");
      throw err;
    }
  }

  async function handleDeleteProduct(productId: string) {
    try {
      await softDeleteProduct(productId);
      await refreshAll();
      showToast("Product tombstoned (soft delete queued for sync)");
    } catch (err) {
      showToast(formatError(err), "err");
    }
  }

  async function handleAdjustStock(productId: string, delta: number) {
    try {
      await adjustProductStock(productId, delta);
      await refreshAll();
      showToast("Stock updated atomically");
    } catch (err) {
      showToast(formatError(err), "err");
    }
  }

  async function handleSyncNow() {
    if (!endpointUrl.trim()) {
      setShowSyncSettings(true);
      showToast("Configure your Next.js/Supabase sync endpoint URL first", "err");
      return;
    }
    if (!tokenConfigured) {
      setShowSyncSettings(true);
      showToast("Store your API bearer token in OS keyring first", "err");
      return;
    }
    setIsSyncing(true);
    try {
      const res = await triggerSync(endpointUrl);
      await refreshAll();
      showToast(res.message);
    } catch (err) {
      showToast(formatError(err), "err");
    } finally {
      setIsSyncing(false);
    }
  }

  const pendingCount = outbox.filter((o) => o.status !== "SYNCED").length;

  return (
    <div className="min-h-screen flex flex-col bg-slate-50 text-slate-900">
      <header className="no-print sticky top-0 z-30 border-b border-slate-200 bg-white/95 backdrop-blur-xs">
        <div className="mx-auto flex h-14 max-w-[1600px] items-center justify-between gap-4 px-4">
          <div className="flex items-center gap-5">
            <div className="flex items-center gap-2.5">
              <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-indigo-600 text-white shadow-xs">
                <ReceiptIndianRupee className="h-4 w-4" />
              </div>
              <div className="leading-tight">
                <span className="text-sm font-bold tracking-tight text-slate-900">
                  LedgerDesk
                </span>
                <span className="block text-[10px] font-medium text-slate-500">
                  SQLite WAL · Rust ACID
                </span>
              </div>
            </div>

            <nav className="flex items-center gap-1 rounded-lg bg-slate-100 p-1">
              <button
                type="button"
                onClick={() => setActiveTab("billing")}
                className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-semibold transition cursor-pointer ${
                  activeTab === "billing"
                    ? "bg-white text-indigo-700 shadow-xs"
                    : "text-slate-600 hover:text-slate-900"
                }`}
              >
                <ReceiptIndianRupee className="h-3.5 w-3.5" />
                Billing
              </button>
              <button
                type="button"
                onClick={() => setActiveTab("ledger")}
                className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-semibold transition cursor-pointer ${
                  activeTab === "ledger"
                    ? "bg-white text-indigo-700 shadow-xs"
                    : "text-slate-600 hover:text-slate-900"
                }`}
              >
                <Boxes className="h-3.5 w-3.5" />
                Stock Ledger
              </button>
            </nav>
          </div>

          <SyncStatusBadge
            dbStatus={dbStatus}
            pendingCount={pendingCount}
            conflictCount={conflicts.length}
            isOnline={isOnline}
            isSyncing={isSyncing}
            onSyncNow={handleSyncNow}
            onOpenSettings={() => setShowSyncSettings(true)}
          />
        </div>
      </header>

      <main className="no-print mx-auto flex-1 w-full max-w-[1600px] p-4 min-h-0">
        {desktopMissing && (
          <div className="mb-4 flex items-center gap-2.5 rounded-xl border border-amber-300 bg-amber-50 px-4 py-3 text-xs text-amber-900">
            <AlertCircle className="h-4 w-4 shrink-0" />
            <span>
              Mock/browser fallback has been removed. Run <code className="font-mono font-semibold">npm run tauri dev</code> to launch LedgerDesk with real SQLite WAL transactions, OS keyring storage, and native PDF export.
            </span>
          </div>
        )}

        {activeTab === "billing" ? (
          <div className="grid grid-cols-1 lg:grid-cols-12 gap-4 lg:h-[calc(100vh-5.5rem)]">
            <div className="lg:col-span-7 xl:col-span-8 flex flex-col min-h-[420px]">
              <ProductSearchPanel
                products={products}
                onAddToCart={handleAddToCart}
              />
            </div>
            <div className="lg:col-span-5 xl:col-span-4 flex flex-col min-h-[480px]">
              <CartCheckoutPanel
                cart={cart}
                customerName={customerName}
                customerGstin={customerGstin}
                customerPhone={customerPhone}
                placeOfSupply={placeOfSupply}
                isInterstate={isInterstate}
                paymentMethod={paymentMethod}
                isSubmitting={isSubmitting}
                onChangeCustomerName={setCustomerName}
                onChangeCustomerGstin={setCustomerGstin}
                onChangeCustomerPhone={setCustomerPhone}
                onChangePlaceOfSupply={setPlaceOfSupply}
                onChangeInterstate={setIsInterstate}
                onChangePaymentMethod={setPaymentMethod}
                onUpdateQty={handleUpdateQty}
                onUpdateDiscount={handleUpdateDiscount}
                onRemoveItem={handleRemoveItem}
                onClearCart={() => setCart([])}
                onPreviewInvoice={handlePreviewDraft}
                onCheckout={handleCheckout}
              />
            </div>
          </div>
        ) : (
          <StockLedgerView
            products={products}
            invoices={invoices}
            outbox={outbox}
            conflicts={conflicts}
            onAddProduct={() => setEditingProduct(null)}
            onEditProduct={(p) => setEditingProduct(p)}
            onDeleteProduct={handleDeleteProduct}
            onAdjustStock={handleAdjustStock}
            onOpenInvoice={handleOpenInvoice}
          />
        )}
      </main>

      {preview && (
        <InvoicePreviewModal
          invoice={preview.invoice}
          items={preview.items}
          isDraft={preview.isDraft}
          onExportPdf={handleExportPdf}
          onClose={() => setPreview(null)}
        />
      )}

      {editingProduct !== undefined && (
        <ProductFormModal
          existing={editingProduct}
          onSubmit={handleUpsertProduct}
          onClose={() => setEditingProduct(undefined)}
        />
      )}

      {showSyncSettings && (
        <SyncSettingsModal
          endpointUrl={endpointUrl}
          tokenConfigured={tokenConfigured}
          deviceId={dbStatus.device_id}
          onSaveEndpoint={(url) => {
            setEndpointUrl(url);
            localStorage.setItem(ENDPOINT_STORAGE_KEY, url);
          }}
          onStoreToken={async (token) => {
            await storeSyncToken(token);
            setTokenConfigured(true);
            showToast("API token stored securely in OS keyring");
          }}
          onDeleteToken={async () => {
            await deleteSyncToken();
            setTokenConfigured(false);
            showToast("API token removed from OS keyring");
          }}
          onClose={() => setShowSyncSettings(false)}
        />
      )}

      {toast && (
        <div
          className={`no-print fixed bottom-4 left-1/2 -translate-x-1/2 z-50 rounded-full px-4 py-2 text-xs font-medium text-white shadow-lg max-w-xl text-center ${
            toast.tone === "err" ? "bg-rose-700" : "bg-slate-900"
          }`}
        >
          {toast.text}
        </div>
      )}
    </div>
  );
}

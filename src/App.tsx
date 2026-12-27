import { useCallback, useEffect, useState } from "react";
import {
  AlertCircle,
  Boxes,
  Camera,
  FileJson,
  ReceiptIndianRupee,
  Wallet,
} from "lucide-react";
import type {
  BusinessSettings,
  CartItem,
  Customer,
  DbStatus,
  GstNote,
  Invoice,
  InvoiceLineItem,
  PaymentMethod,
  PrinterProfile,
  Product,
  PurchaseBill,
  PurchaseCostHistory,
  SyncConflict,
  SyncOutboxItem,
  UpsertBusinessSettingsInput,
  UpsertCustomerInput,
  UpsertProductInput,
} from "./types/ledger";
import {
  adjustProductStock,
  buildEscposReceipt,
  buildWhatsappReminder,
  commitPurchaseBill,
  createGstNote,
  createInvoice,
  deleteAiApiKey,
  deletePrinterProfile,
  deleteSyncToken,
  exportGstPackage,
  exportInvoicePdf,
  extractBillWithVision,
  findProductByBarcode,
  formatError,
  getBusinessSettings,
  getDbStatus,
  getInvoiceWithItems,
  hasAiApiKey,
  hasSyncToken,
  isTauriRuntime,
  listConflicts,
  listCostHistory,
  listCustomerLedger,
  listCustomers,
  listGstNotes,
  listInvoices,
  listOutbox,
  listPrinterProfiles,
  listProducts,
  listPurchaseBills,
  printEscposTcp,
  queuePurchaseBill,
  recordUdhaarSettlement,
  softDeleteProduct,
  storeAiApiKey,
  storeSyncToken,
  triggerSync,
  upsertBusinessSettings,
  upsertCustomer,
  upsertPrinterProfile,
  upsertProduct,
  validateGstPeriod,
} from "./lib/db";
import { streamEscPosOverBluetooth } from "./lib/bluetoothPrinter";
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
import { UdhaarView } from "./components/UdhaarView";
import { SnapToStockView } from "./components/SnapToStockView";
import { GstExportView } from "./components/GstExportView";
import { BarcodeScannerModal } from "./components/BarcodeScannerModal";

type ActiveTab = "billing" | "udhaar" | "snap" | "ledger" | "gst";

interface PreviewState {
  invoice: Invoice;
  items: InvoiceLineItem[];
  isDraft: boolean;
}

const ENDPOINT_STORAGE_KEY = "ledgerdesk_sync_endpoint";

const EMPTY_SETTINGS: BusinessSettings = {
  id: "default",
  legal_name: "LedgerDesk Store",
  trade_name: "LedgerDesk Store",
  gstin: "",
  state_code: "27-Maharashtra",
  address: "",
  phone: "",
  upi_vpa: "",
  upi_payee_name: "LedgerDesk Store",
  updated_at: "",
  device_id: "",
};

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

  const [businessSettings, setBusinessSettings] = useState<BusinessSettings>(EMPTY_SETTINGS);
  const [products, setProducts] = useState<Product[]>([]);
  const [customers, setCustomers] = useState<Customer[]>([]);
  const [invoices, setInvoices] = useState<Invoice[]>([]);
  const [bills, setBills] = useState<PurchaseBill[]>([]);
  const [costHistory, setCostHistory] = useState<PurchaseCostHistory[]>([]);
  const [gstNotes, setGstNotes] = useState<GstNote[]>([]);
  const [printers, setPrinters] = useState<PrinterProfile[]>([]);
  const [outbox, setOutbox] = useState<SyncOutboxItem[]>([]);
  const [conflicts, setConflicts] = useState<SyncConflict[]>([]);
  const [cart, setCart] = useState<CartItem[]>([]);

  const [selectedCustomerId, setSelectedCustomerId] = useState("");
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
  const [aiKeyConfigured, setAiKeyConfigured] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [showScanner, setShowScanner] = useState(false);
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

  const showToast = useCallback((text: string, tone: "ok" | "err" = "ok") => {
    setToast({ text, tone });
    window.setTimeout(() => setToast(null), tone === "err" ? 4500 : 2800);
  }, []);

  const refreshAll = useCallback(async () => {
    const [status, biz, p, c, inv, bl, hist, notes, prt, out, cnf, hasTok, hasAi] =
      await Promise.all([
        getDbStatus(),
        getBusinessSettings(),
        listProducts(),
        listCustomers(),
        listInvoices(),
        listPurchaseBills(),
        listCostHistory(),
        listGstNotes(),
        listPrinterProfiles(),
        listOutbox(),
        listConflicts(),
        hasSyncToken(),
        hasAiApiKey(),
      ]);
    setDbStatus(status);
    setBusinessSettings(biz);
    setProducts(p);
    setCustomers(c);
    setInvoices(inv);
    setBills(bl);
    setCostHistory(hist);
    setGstNotes(notes);
    setPrinters(prt);
    setOutbox(out);
    setConflicts(cnf);
    setTokenConfigured(hasTok);
    setAiKeyConfigured(hasAi);
  }, []);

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
  }, [refreshAll, showToast]);

  const handleAddToCart = useCallback((product: Product) => {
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
  }, []);

  const handleCameraScan = useCallback(
    async (code: string) => {
      try {
        const match = await findProductByBarcode(code);
        if (match) {
          handleAddToCart(match);
          showToast(`Scanned: ${match.name}`);
        } else {
          showToast(`No product matches barcode "${code}"`, "err");
        }
      } catch (err) {
        showToast(formatError(err), "err");
      }
    },
    [handleAddToCart, showToast]
  );

  function handleSelectCustomer(customerId: string) {
    setSelectedCustomerId(customerId);
    const found = customers.find((c) => c.id === customerId);
    if (found) {
      setCustomerName(found.name);
      setCustomerPhone(found.phone);
      setCustomerGstin(found.gstin || "");
      setPlaceOfSupply(found.place_of_supply);
    } else {
      setCustomerName("Walk-in Customer");
      setCustomerPhone("");
      setCustomerGstin("");
    }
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
      customer_id: selectedCustomerId || null,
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
        customer_id: selectedCustomerId || null,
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
      setSelectedCustomerId("");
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
      showToast(`Saved ${res.format.toUpperCase()} PDF (${res.bytes_written} bytes)`);
    } catch (err) {
      showToast(formatError(err), "err");
    }
  }

  async function handleDirectPrintEscPos(invoiceId: string) {
    try {
      const def = printers.find((p) => p.is_default === 1) ?? printers[0];
      const width: 58 | 80 = def?.paper_width_mm === 58 ? 58 : 80;
      if (def?.transport === "raw_tcp" && def.address) {
        const bytes = await printEscposTcp(invoiceId, def.address, width);
        showToast(`Printed ${bytes} ESC/POS bytes to ${def.name}`);
      } else {
        const payload = await buildEscposReceipt(invoiceId, width);
        await streamEscPosOverBluetooth(payload.bytes);
        showToast(`Streamed ${payload.byte_count} ESC/POS bytes over Bluetooth`);
      }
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

  async function handleSyncNow() {
    if (!endpointUrl.trim()) {
      setShowSettings(true);
      showToast("Configure your sync endpoint URL first", "err");
      return;
    }
    if (!tokenConfigured) {
      setShowSettings(true);
      showToast("Store your sync token in OS keyring first", "err");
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

  const navItems: Array<{ id: ActiveTab; label: string; icon: typeof Boxes }> = [
    { id: "billing", label: "Billing", icon: ReceiptIndianRupee },
    { id: "udhaar", label: "Udhaar", icon: Wallet },
    { id: "snap", label: "Snap-to-Stock", icon: Camera },
    { id: "ledger", label: "Stock", icon: Boxes },
    { id: "gst", label: "GST Export", icon: FileJson },
  ];

  return (
    <div className="min-h-screen flex flex-col bg-slate-50 text-slate-900">
      <header className="no-print sticky top-0 z-30 border-b border-slate-200 bg-white/95 backdrop-blur-xs">
        <div className="mx-auto flex h-14 max-w-[1600px] items-center justify-between gap-3 px-3 sm:px-4">
          <div className="flex items-center gap-3 sm:gap-5 min-w-0">
            <div className="flex items-center gap-2 shrink-0">
              <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-indigo-600 text-white shadow-xs">
                <ReceiptIndianRupee className="h-4 w-4" />
              </div>
              <div className="leading-tight hidden sm:block">
                <span className="text-sm font-bold tracking-tight text-slate-900">
                  LedgerDesk
                </span>
                <span className="block text-[10px] font-medium text-slate-500">
                  v0.3 · Desktop &amp; Mobile
                </span>
              </div>
            </div>

            <nav className="flex items-center gap-1 rounded-lg bg-slate-100 p-1 overflow-x-auto">
              {navItems.map(({ id, label, icon: Icon }) => (
                <button
                  key={id}
                  type="button"
                  onClick={() => setActiveTab(id)}
                  className={`shrink-0 inline-flex items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs font-semibold transition cursor-pointer ${
                    activeTab === id
                      ? "bg-white text-indigo-700 shadow-xs"
                      : "text-slate-600 hover:text-slate-900"
                  }`}
                >
                  <Icon className="h-3.5 w-3.5" />
                  <span>{label}</span>
                </button>
              ))}
            </nav>
          </div>

          <SyncStatusBadge
            dbStatus={dbStatus}
            pendingCount={pendingCount}
            conflictCount={conflicts.length}
            isOnline={isOnline}
            isSyncing={isSyncing}
            onSyncNow={handleSyncNow}
            onOpenSettings={() => setShowSettings(true)}
          />
        </div>
      </header>

      <main className="no-print mx-auto flex-1 w-full max-w-[1600px] p-3 sm:p-4 min-h-0">
        {desktopMissing && (
          <div className="mb-4 flex items-center gap-2.5 rounded-xl border border-amber-300 bg-amber-50 px-4 py-3 text-xs text-amber-900">
            <AlertCircle className="h-4 w-4 shrink-0" />
            <span>
              Run <code className="font-mono font-semibold">npm run tauri dev</code> (desktop) or{" "}
              <code className="font-mono font-semibold">npm run tauri android dev</code> (Android) for SQLite WAL, OS keyring, camera scanning, and native PDF/ESC-POS printing.
            </span>
          </div>
        )}

        {activeTab === "billing" && (
          <div className="grid grid-cols-1 lg:grid-cols-12 gap-4 lg:h-[calc(100vh-5.5rem)]">
            <div className="lg:col-span-7 xl:col-span-8 flex flex-col min-h-[420px]">
              <ProductSearchPanel
                products={products}
                onAddToCart={handleAddToCart}
                onOpenCameraScanner={() => setShowScanner(true)}
              />
            </div>
            <div className="lg:col-span-5 xl:col-span-4 flex flex-col min-h-[480px]">
              <CartCheckoutPanel
                cart={cart}
                customers={customers}
                selectedCustomerId={selectedCustomerId}
                customerName={customerName}
                customerGstin={customerGstin}
                customerPhone={customerPhone}
                placeOfSupply={placeOfSupply}
                isInterstate={isInterstate}
                paymentMethod={paymentMethod}
                isSubmitting={isSubmitting}
                onSelectCustomer={handleSelectCustomer}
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
        )}

        {activeTab === "udhaar" && (
          <UdhaarView
            customers={customers}
            onUpsertCustomer={async (input: UpsertCustomerInput) => {
              try {
                await upsertCustomer(input);
                await refreshAll();
                showToast("Udhaar customer saved");
              } catch (err) {
                showToast(formatError(err), "err");
              }
            }}
            onLoadLedger={(id) => listCustomerLedger(id)}
            onRecordSettlement={async (input) => {
              const res = await recordUdhaarSettlement({ ...input, invoice_id: null });
              await refreshAll();
              showToast(`Received ₹${input.amount.toFixed(2)} — balance updated atomically`);
              return res;
            }}
            onBuildReminder={async (id) => {
              try {
                return await buildWhatsappReminder(id, null);
              } catch (err) {
                showToast(formatError(err), "err");
                throw err;
              }
            }}
          />
        )}

        {activeTab === "snap" && (
          <SnapToStockView
            bills={bills}
            costHistory={costHistory}
            aiKeyConfigured={aiKeyConfigured}
            onQueueBill={async (input) => {
              const b = await queuePurchaseBill(input);
              await refreshAll();
              showToast("Purchase bill queued locally");
              return b;
            }}
            onExtractVision={async (id, ep, model) => {
              try {
                return await extractBillWithVision(id, ep, model);
              } catch (err) {
                showToast(formatError(err), "err");
                throw err;
              }
            }}
            onCommitBill={async (input) => {
              try {
                await commitPurchaseBill(input);
                await refreshAll();
                showToast("Stock incremented & profit margins recorded atomically");
              } catch (err) {
                showToast(formatError(err), "err");
                throw err;
              }
            }}
          />
        )}

        {activeTab === "ledger" && (
          <StockLedgerView
            products={products}
            invoices={invoices}
            outbox={outbox}
            conflicts={conflicts}
            onAddProduct={() => setEditingProduct(null)}
            onEditProduct={(p) => setEditingProduct(p)}
            onDeleteProduct={async (id) => {
              try {
                await softDeleteProduct(id);
                await refreshAll();
                showToast("Product tombstoned (soft delete queued)");
              } catch (err) {
                showToast(formatError(err), "err");
              }
            }}
            onAdjustStock={async (id, delta) => {
              try {
                await adjustProductStock(id, delta);
                await refreshAll();
                showToast("Stock updated atomically");
              } catch (err) {
                showToast(formatError(err), "err");
              }
            }}
            onOpenInvoice={handleOpenInvoice}
          />
        )}

        {activeTab === "gst" && (
          <GstExportView
            invoices={invoices}
            notes={gstNotes}
            onValidate={(period) => validateGstPeriod(period)}
            onExport={async (period) => {
              try {
                const res = await exportGstPackage(period);
                showToast(`Exported GSTR-1 & 3B package to ${res.csv_dir}`);
                return res;
              } catch (err) {
                showToast(formatError(err), "err");
                throw err;
              }
            }}
            onCreateNote={async (input) => {
              try {
                await createGstNote(input);
                await refreshAll();
                showToast("GST Credit/Debit note issued");
              } catch (err) {
                showToast(formatError(err), "err");
              }
            }}
          />
        )}
      </main>

      {preview && (
        <InvoicePreviewModal
          invoice={preview.invoice}
          items={preview.items}
          businessSettings={businessSettings}
          isDraft={preview.isDraft}
          onExportPdf={handleExportPdf}
          onDirectPrintEscPos={handleDirectPrintEscPos}
          onClose={() => setPreview(null)}
        />
      )}

      {showScanner && (
        <BarcodeScannerModal
          onScan={handleCameraScan}
          onClose={() => setShowScanner(false)}
        />
      )}

      {editingProduct !== undefined && (
        <ProductFormModal
          existing={editingProduct}
          onSubmit={handleUpsertProduct}
          onClose={() => setEditingProduct(undefined)}
        />
      )}

      {showSettings && (
        <SyncSettingsModal
          endpointUrl={endpointUrl}
          tokenConfigured={tokenConfigured}
          aiKeyConfigured={aiKeyConfigured}
          deviceId={dbStatus.device_id}
          businessSettings={businessSettings}
          printers={printers}
          onSaveEndpoint={(url) => {
            setEndpointUrl(url);
            localStorage.setItem(ENDPOINT_STORAGE_KEY, url);
            showToast("Sync endpoint saved");
          }}
          onStoreToken={async (token) => {
            await storeSyncToken(token);
            setTokenConfigured(true);
            showToast("Sync token stored in OS keyring");
          }}
          onDeleteToken={async () => {
            await deleteSyncToken();
            setTokenConfigured(false);
            showToast("Sync token removed");
          }}
          onStoreAiKey={async (key) => {
            await storeAiApiKey(key);
            setAiKeyConfigured(true);
            showToast("Vision AI key stored in OS keyring");
          }}
          onDeleteAiKey={async () => {
            await deleteAiApiKey();
            setAiKeyConfigured(false);
            showToast("Vision AI key removed");
          }}
          onSaveBusiness={async (input: UpsertBusinessSettingsInput) => {
            try {
              await upsertBusinessSettings(input);
              await refreshAll();
              showToast("Business settings saved");
            } catch (err) {
              showToast(formatError(err), "err");
            }
          }}
          onSavePrinter={async (input) => {
            try {
              await upsertPrinterProfile(input);
              await refreshAll();
              showToast("Printer profile saved");
            } catch (err) {
              showToast(formatError(err), "err");
            }
          }}
          onDeletePrinter={async (id) => {
            await deletePrinterProfile(id);
            await refreshAll();
            showToast("Printer profile removed");
          }}
          onClose={() => setShowSettings(false)}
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

import {
  AlertTriangle,
  ArrowDownCircle,
  ArrowUpCircle,
  Clock,
  GitCompareArrows,
  PackageCheck,
  Pencil,
  Plus,
  Receipt,
  Trash2,
} from "lucide-react";
import type { Invoice, Product, SyncConflict, SyncOutboxItem } from "../types/ledger";
import { formatINR } from "../lib/tax";

interface StockLedgerViewProps {
  products: Product[];
  invoices: Invoice[];
  outbox: SyncOutboxItem[];
  conflicts: SyncConflict[];
  onAddProduct: () => void;
  onEditProduct: (product: Product) => void;
  onDeleteProduct: (productId: string) => void;
  onAdjustStock: (productId: string, delta: number) => void;
  onOpenInvoice: (invoiceId: string) => void;
}

export function StockLedgerView({
  products,
  invoices,
  outbox,
  conflicts,
  onAddProduct,
  onEditProduct,
  onDeleteProduct,
  onAdjustStock,
  onOpenInvoice,
}: StockLedgerViewProps) {
  const lowStockCount = products.filter(
    (p) => p.stock_qty <= p.reorder_level
  ).length;
  const totalStockValue = products.reduce(
    (sum, p) => sum + p.stock_qty * p.unit_price,
    0
  );
  const pendingOutboxCount = outbox.filter((o) => o.status !== "SYNCED").length;

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
        <div className="rounded-xl border border-slate-200 bg-white p-4 shadow-xs">
          <p className="text-xs font-medium text-slate-500">Active SKUs</p>
          <p className="mt-1 text-2xl font-bold text-slate-900">{products.length}</p>
        </div>
        <div className="rounded-xl border border-slate-200 bg-white p-4 shadow-xs">
          <p className="text-xs font-medium text-slate-500">Inventory Value</p>
          <p className="mt-1 text-2xl font-bold text-slate-900">
            {formatINR(totalStockValue)}
          </p>
        </div>
        <div className="rounded-xl border border-slate-200 bg-white p-4 shadow-xs">
          <p className="text-xs font-medium text-slate-500">Low Stock Alerts</p>
          <p
            className={`mt-1 text-2xl font-bold ${
              lowStockCount > 0 ? "text-amber-600" : "text-emerald-600"
            }`}
          >
            {lowStockCount}
          </p>
        </div>
        <div className="rounded-xl border border-slate-200 bg-white p-4 shadow-xs">
          <p className="text-xs font-medium text-slate-500">Outbox / Conflicts</p>
          <p className="mt-1 text-2xl font-bold text-indigo-600">
            {pendingOutboxCount}
            <span className="text-sm font-medium text-slate-400"> / {conflicts.length}</span>
          </p>
        </div>
      </div>

      <section className="rounded-xl border border-slate-200 bg-white shadow-xs overflow-hidden">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-100 px-4 py-3">
          <h2 className="text-sm font-semibold text-slate-900 flex items-center gap-2">
            <PackageCheck className="h-4 w-4 text-indigo-600" />
            Stock Ledger (Real SQLite WAL)
          </h2>
          <button
            type="button"
            onClick={onAddProduct}
            className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-indigo-700 cursor-pointer"
          >
            <Plus className="h-3.5 w-3.5" />
            Add Product
          </button>
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead>
              <tr className="bg-slate-50 text-slate-600 border-b border-slate-200">
                <th className="px-4 py-2.5 font-semibold">SKU / Barcode</th>
                <th className="px-4 py-2.5 font-semibold">Product</th>
                <th className="px-4 py-2.5 font-semibold">HSN</th>
                <th className="px-4 py-2.5 font-semibold text-right">Rate</th>
                <th className="px-4 py-2.5 font-semibold text-right">GST</th>
                <th className="px-4 py-2.5 font-semibold text-right">Stock</th>
                <th className="px-4 py-2.5 font-semibold">Ver</th>
                <th className="px-4 py-2.5 font-semibold">Status</th>
                <th className="px-4 py-2.5 font-semibold text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {products.length === 0 ? (
                <tr>
                  <td colSpan={9} className="px-4 py-10 text-center text-slate-400">
                    No products in SQLite yet. Click <strong>Add Product</strong> to create your first SKU.
                  </td>
                </tr>
              ) : (
                products.map((p) => {
                  const isLow = p.stock_qty <= p.reorder_level;
                  const isOut = p.stock_qty <= 0;
                  return (
                    <tr key={p.id} className="hover:bg-slate-50/70">
                      <td className="px-4 py-2.5">
                        <span className="font-mono font-medium text-slate-900">
                          {p.sku}
                        </span>
                        <span className="block font-mono text-[10px] text-slate-400">
                          {p.barcode || "—"}
                        </span>
                      </td>
                      <td className="px-4 py-2.5 font-medium text-slate-900">
                        {p.name}
                        <span className="block text-[10px] font-normal text-slate-500">
                          {p.category}
                        </span>
                      </td>
                      <td className="px-4 py-2.5 font-mono text-slate-600">
                        {p.hsn_code}
                      </td>
                      <td className="px-4 py-2.5 text-right font-medium text-slate-900">
                        {formatINR(p.unit_price)}
                      </td>
                      <td className="px-4 py-2.5 text-right text-slate-600">
                        {p.gst_rate}%
                      </td>
                      <td className="px-4 py-2.5 text-right font-semibold text-slate-900">
                        {p.stock_qty} {p.unit}
                      </td>
                      <td className="px-4 py-2.5 font-mono text-[10px] text-slate-500">
                        v{p.version}
                      </td>
                      <td className="px-4 py-2.5">
                        {isOut ? (
                          <span className="inline-flex rounded-full bg-rose-50 px-2 py-0.5 text-[10px] font-semibold text-rose-700 border border-rose-200">
                            Out
                          </span>
                        ) : isLow ? (
                          <span className="inline-flex items-center gap-1 rounded-full bg-amber-50 px-2 py-0.5 text-[10px] font-semibold text-amber-800 border border-amber-200">
                            <AlertTriangle className="h-3 w-3" />
                            Low
                          </span>
                        ) : (
                          <span className="inline-flex rounded-full bg-emerald-50 px-2 py-0.5 text-[10px] font-semibold text-emerald-700 border border-emerald-200">
                            Healthy
                          </span>
                        )}
                      </td>
                      <td className="px-4 py-2.5 text-right">
                        <div className="inline-flex items-center gap-1">
                          <button
                            type="button"
                            onClick={() => onAdjustStock(p.id, -1)}
                            disabled={p.stock_qty <= 0}
                            className="inline-flex items-center rounded border border-slate-200 bg-white px-1.5 py-1 text-[11px] text-slate-700 hover:bg-slate-100 disabled:opacity-40 cursor-pointer"
                            title="Deduct 1 atomically"
                          >
                            <ArrowDownCircle className="h-3 w-3 text-rose-500" />
                          </button>
                          <button
                            type="button"
                            onClick={() => onAdjustStock(p.id, 10)}
                            className="inline-flex items-center rounded border border-slate-200 bg-white px-1.5 py-1 text-[11px] text-slate-700 hover:bg-slate-100 cursor-pointer"
                            title="Add 10 atomically"
                          >
                            <ArrowUpCircle className="h-3 w-3 text-emerald-600" />
                          </button>
                          <button
                            type="button"
                            onClick={() => onEditProduct(p)}
                            className="inline-flex items-center rounded border border-slate-200 bg-white p-1 text-slate-600 hover:bg-slate-100 cursor-pointer"
                            title="Edit product"
                          >
                            <Pencil className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            onClick={() => onDeleteProduct(p.id)}
                            className="inline-flex items-center rounded border border-slate-200 bg-white p-1 text-rose-600 hover:bg-rose-50 cursor-pointer"
                            title="Tombstone delete (propagates on sync)"
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </section>

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
        <section className="rounded-xl border border-slate-200 bg-white shadow-xs overflow-hidden">
          <div className="border-b border-slate-100 px-4 py-3 flex items-center gap-2">
            <Receipt className="h-4 w-4 text-indigo-600" />
            <h3 className="text-sm font-semibold text-slate-900">Recent Invoices</h3>
          </div>
          <div className="divide-y divide-slate-100 max-h-64 overflow-y-auto">
            {invoices.length === 0 ? (
              <p className="p-6 text-center text-xs text-slate-400">No invoices yet.</p>
            ) : (
              invoices.map((inv) => (
                <button
                  key={inv.id}
                  type="button"
                  onClick={() => onOpenInvoice(inv.id)}
                  className="w-full flex items-center justify-between px-4 py-2.5 text-xs hover:bg-slate-50 text-left cursor-pointer"
                >
                  <div>
                    <p className="font-mono font-semibold text-slate-900">
                      {inv.invoice_number}
                    </p>
                    <p className="text-slate-500">
                      {inv.customer_name} · {inv.payment_method}
                    </p>
                  </div>
                  <div className="text-right">
                    <p className="font-semibold text-slate-900">
                      {formatINR(inv.grand_total)}
                    </p>
                    <p className="text-[10px] text-indigo-600">Open / Export PDF</p>
                  </div>
                </button>
              ))
            )}
          </div>
        </section>

        <section className="rounded-xl border border-slate-200 bg-white shadow-xs overflow-hidden">
          <div className="border-b border-slate-100 px-4 py-3 flex items-center gap-2">
            <Clock className="h-4 w-4 text-indigo-600" />
            <h3 className="text-sm font-semibold text-slate-900">Sync Outbox</h3>
          </div>
          <div className="divide-y divide-slate-100 max-h-64 overflow-y-auto">
            {outbox.length === 0 ? (
              <p className="p-6 text-center text-xs text-slate-400">Outbox is empty.</p>
            ) : (
              outbox.map((item) => (
                <div
                  key={item.id}
                  className="flex items-center justify-between px-4 py-2.5 text-xs gap-2"
                >
                  <div className="min-w-0">
                    <p className="font-medium text-slate-900 truncate">
                      {item.entity_type.toUpperCase()} ·{" "}
                      <span className="font-mono text-indigo-600">{item.operation}</span>
                    </p>
                    <p className="font-mono text-[10px] text-slate-400 truncate">
                      {item.idempotency_key}
                    </p>
                    {item.last_error && (
                      <p className="text-[10px] text-rose-600 truncate">
                        {item.last_error}
                      </p>
                    )}
                  </div>
                  <span
                    className={`shrink-0 rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                      item.status === "SYNCED"
                        ? "bg-emerald-50 text-emerald-700 border border-emerald-200"
                        : item.status === "FAILED"
                          ? "bg-rose-50 text-rose-700 border border-rose-200"
                          : "bg-amber-50 text-amber-800 border border-amber-200"
                    }`}
                  >
                    {item.status}
                  </span>
                </div>
              ))
            )}
          </div>
        </section>

        <section className="rounded-xl border border-slate-200 bg-white shadow-xs overflow-hidden">
          <div className="border-b border-slate-100 px-4 py-3 flex items-center gap-2">
            <GitCompareArrows className="h-4 w-4 text-rose-600" />
            <h3 className="text-sm font-semibold text-slate-900">
              LWW Conflict Log ({conflicts.length})
            </h3>
          </div>
          <div className="divide-y divide-slate-100 max-h-64 overflow-y-auto">
            {conflicts.length === 0 ? (
              <p className="p-6 text-center text-xs text-slate-400">
                No sync conflicts recorded.
              </p>
            ) : (
              conflicts.map((c) => (
                <div key={c.id} className="px-4 py-2.5 text-xs space-y-1">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-mono font-semibold text-slate-900 truncate">
                      {c.entity_id}
                    </span>
                    <span className="shrink-0 rounded bg-rose-50 border border-rose-200 px-1.5 py-0.5 text-[10px] font-semibold text-rose-700">
                      {c.resolution}
                    </span>
                  </div>
                  <p className="text-[10px] text-slate-500">
                    Winner: <span className="font-mono">{c.winner_device_id}</span> ({c.winner_updated_at.slice(0, 19)})
                  </p>
                  <p className="text-[10px] text-slate-400">
                    Loser: <span className="font-mono">{c.loser_device_id}</span> ({c.loser_updated_at.slice(0, 19)})
                  </p>
                </div>
              ))
            )}
          </div>
        </section>
      </div>
    </div>
  );
}

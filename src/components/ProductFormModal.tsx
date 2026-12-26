import { useState } from "react";
import { PackagePlus, X } from "lucide-react";
import type { Product, UpsertProductInput } from "../types/ledger";

interface ProductFormModalProps {
  existing?: Product | null;
  onSubmit: (input: UpsertProductInput) => Promise<void>;
  onClose: () => void;
}

export function ProductFormModal({
  existing,
  onSubmit,
  onClose,
}: ProductFormModalProps) {
  const [sku, setSku] = useState(existing?.sku ?? "");
  const [barcode, setBarcode] = useState(existing?.barcode ?? "");
  const [name, setName] = useState(existing?.name ?? "");
  const [category, setCategory] = useState(existing?.category ?? "General");
  const [hsnCode, setHsnCode] = useState(existing?.hsn_code ?? "");
  const [unit, setUnit] = useState(existing?.unit ?? "pcs");
  const [unitPrice, setUnitPrice] = useState(existing ? String(existing.unit_price) : "");
  const [gstRate, setGstRate] = useState(existing ? String(existing.gst_rate) : "18");
  const [stockQty, setStockQty] = useState(existing ? String(existing.stock_qty) : "0");
  const [reorderLevel, setReorderLevel] = useState(
    existing ? String(existing.reorder_level) : "5"
  );
  const [saving, setSaving] = useState(false);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setSaving(true);
    try {
      await onSubmit({
        id: existing?.id,
        sku: sku.trim(),
        barcode: barcode.trim() || null,
        name: name.trim(),
        category: category.trim() || "General",
        hsn_code: hsnCode.trim(),
        unit: unit.trim() || "pcs",
        unit_price: Number(unitPrice) || 0,
        gst_rate: Number(gstRate) || 0,
        stock_qty: Number(stockQty) || 0,
        reorder_level: Number(reorderLevel) || 0,
      });
      onClose();
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4">
      <div className="w-full max-w-lg rounded-xl border border-slate-200 bg-white shadow-2xl overflow-hidden">
        <div className="flex items-center justify-between border-b border-slate-100 px-5 py-3.5 bg-slate-50">
          <h3 className="text-sm font-semibold text-slate-900 flex items-center gap-2">
            <PackagePlus className="h-4 w-4 text-indigo-600" />
            {existing ? "Edit Product" : "Add Product to SQLite Ledger"}
          </h3>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-slate-500 hover:bg-slate-200 cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="p-5 grid grid-cols-2 gap-3 text-xs">
          <div className="col-span-2">
            <label className="font-semibold text-slate-700">Product Name *</label>
            <input
              required
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. Thermal Paper Roll 80mm"
              className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2 focus:border-indigo-500 focus:outline-none"
            />
          </div>

          <div>
            <label className="font-semibold text-slate-700">SKU *</label>
            <input
              required
              value={sku}
              onChange={(e) => setSku(e.target.value)}
              placeholder="SKU-1001"
              className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2 font-mono focus:border-indigo-500 focus:outline-none"
            />
          </div>
          <div>
            <label className="font-semibold text-slate-700">Barcode</label>
            <input
              value={barcode}
              onChange={(e) => setBarcode(e.target.value)}
              placeholder="8901..."
              className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2 font-mono focus:border-indigo-500 focus:outline-none"
            />
          </div>

          <div>
            <label className="font-semibold text-slate-700">Category</label>
            <input
              value={category}
              onChange={(e) => setCategory(e.target.value)}
              className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2 focus:border-indigo-500 focus:outline-none"
            />
          </div>
          <div>
            <label className="font-semibold text-slate-700">HSN Code</label>
            <input
              value={hsnCode}
              onChange={(e) => setHsnCode(e.target.value)}
              placeholder="4811"
              className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2 font-mono focus:border-indigo-500 focus:outline-none"
            />
          </div>

          <div>
            <label className="font-semibold text-slate-700">Unit Price (INR) *</label>
            <input
              required
              type="number"
              min="0"
              step="0.01"
              value={unitPrice}
              onChange={(e) => setUnitPrice(e.target.value)}
              className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2 focus:border-indigo-500 focus:outline-none"
            />
          </div>
          <div>
            <label className="font-semibold text-slate-700">GST Rate (%) *</label>
            <select
              value={gstRate}
              onChange={(e) => setGstRate(e.target.value)}
              className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2 focus:border-indigo-500 focus:outline-none"
            >
              {[0, 5, 12, 18, 28].map((r) => (
                <option key={r} value={r}>
                  {r}%
                </option>
              ))}
            </select>
          </div>

          <div>
            <label className="font-semibold text-slate-700">Opening Stock *</label>
            <input
              required
              type="number"
              min="0"
              step="1"
              value={stockQty}
              onChange={(e) => setStockQty(e.target.value)}
              className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2 focus:border-indigo-500 focus:outline-none"
            />
          </div>
          <div className="grid grid-cols-2 gap-2">
            <div>
              <label className="font-semibold text-slate-700">Unit</label>
              <input
                value={unit}
                onChange={(e) => setUnit(e.target.value)}
                className="mt-1 w-full rounded-lg border border-slate-200 px-2 py-2 focus:border-indigo-500 focus:outline-none"
              />
            </div>
            <div>
              <label className="font-semibold text-slate-700">Reorder</label>
              <input
                type="number"
                min="0"
                value={reorderLevel}
                onChange={(e) => setReorderLevel(e.target.value)}
                className="mt-1 w-full rounded-lg border border-slate-200 px-2 py-2 focus:border-indigo-500 focus:outline-none"
              />
            </div>
          </div>

          <div className="col-span-2 flex justify-end gap-2 pt-3 border-t border-slate-100">
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg border border-slate-200 px-3 py-2 font-semibold text-slate-600 hover:bg-slate-100 cursor-pointer"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={saving}
              className="rounded-lg bg-indigo-600 px-4 py-2 font-semibold text-white hover:bg-indigo-700 disabled:opacity-50 cursor-pointer"
            >
              {saving ? "Saving..." : existing ? "Update Product" : "Save Product"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

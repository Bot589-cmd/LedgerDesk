import { useState } from "react";
import { Camera, CheckCircle2, Plus, Sparkles, Trash2 } from "lucide-react";
import type {
  ExtractedBillItemInput,
  PurchaseBill,
  PurchaseCostHistory,
} from "../types/ledger";
import { formatINR } from "../lib/tax";

interface SnapToStockViewProps {
  bills: PurchaseBill[];
  costHistory: PurchaseCostHistory[];
  aiKeyConfigured: boolean;
  onQueueBill: (input: {
    supplier_name: string;
    bill_number: string | null;
    bill_date: string | null;
    image_base64: string | null;
    image_ext: string | null;
    notes: string | null;
  }) => Promise<PurchaseBill>;
  onExtractVision: (
    billId: string,
    visionEndpoint: string,
    model: string
  ) => Promise<ExtractedBillItemInput[]>;
  onCommitBill: (input: {
    bill_id: string;
    supplier_name: string;
    bill_number: string | null;
    bill_date: string | null;
    items: ExtractedBillItemInput[];
  }) => Promise<void>;
}

function calcMargin(purchase: number, gst: number, selling: number) {
  const landed = purchase * (1 + gst / 100);
  const inr = selling - landed;
  const pct = selling > 0 ? (inr / selling) * 100 : 0;
  return { landed, inr, pct };
}

const EMPTY_ROW: ExtractedBillItemInput = {
  name: "",
  sku: "",
  hsn_code: "",
  gst_rate: 18,
  qty: 1,
  unit: "pcs",
  unit_purchase_price: 0,
  selling_price: 0,
  batch_no: null,
  expiry_date: null,
};

export function SnapToStockView({
  bills,
  costHistory,
  aiKeyConfigured,
  onQueueBill,
  onExtractVision,
  onCommitBill,
}: SnapToStockViewProps) {
  const [supplierName, setSupplierName] = useState("");
  const [billNumber, setBillNumber] = useState("");
  const [billDate, setBillDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [imageBase64, setImageBase64] = useState<string | null>(null);
  const [imageExt, setImageExt] = useState<string>("jpg");
  const [activeBillId, setActiveBillId] = useState<string | null>(null);
  const [rows, setRows] = useState<ExtractedBillItemInput[]>([{ ...EMPTY_ROW }]);
  const [extracting, setExtracting] = useState(false);
  const [committing, setCommitting] = useState(false);

  function handleFileChange(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (!file) return;
    setImageExt(file.name.split(".").pop() || "jpg");
    const reader = new FileReader();
    reader.onload = () => setImageBase64(reader.result as string);
    reader.readAsDataURL(file);
  }

  async function handleQueueAndScan() {
    if (!supplierName.trim()) return;
    const bill = await onQueueBill({
      supplier_name: supplierName.trim(),
      bill_number: billNumber.trim() || null,
      bill_date: billDate || null,
      image_base64: imageBase64,
      image_ext: imageExt,
      notes: null,
    });
    setActiveBillId(bill.id);

    if (imageBase64 && aiKeyConfigured) {
      setExtracting(true);
      try {
        const extracted = await onExtractVision(
          bill.id,
          "https://api.openai.com/v1/chat/completions",
          "gpt-4o-mini"
        );
        if (extracted.length > 0) setRows(extracted);
      } finally {
        setExtracting(false);
      }
    }
  }

  function updateRow(idx: number, patch: Partial<ExtractedBillItemInput>) {
    setRows((prev) => prev.map((r, i) => (i === idx ? { ...r, ...patch } : r)));
  }

  async function handleCommit() {
    const valid = rows.filter((r) => r.name.trim() && r.sku.trim() && r.qty > 0);
    if (!supplierName.trim() || valid.length === 0) return;
    setCommitting(true);
    try {
      await onCommitBill({
        bill_id: activeBillId || `pb-${crypto.randomUUID()}`,
        supplier_name: supplierName.trim(),
        bill_number: billNumber.trim() || null,
        bill_date: billDate || null,
        items: valid,
      });
      setRows([{ ...EMPTY_ROW }]);
      setImageBase64(null);
      setActiveBillId(null);
      setBillNumber("");
    } finally {
      setCommitting(false);
    }
  }

  return (
    <div className="space-y-4">
      <section className="rounded-xl border border-slate-200 bg-white p-4 shadow-xs space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-semibold text-slate-900 flex items-center gap-2">
              <Camera className="h-4 w-4 text-indigo-600" />
              Snap-to-Stock (Purchase Bill / Challan Scanner)
            </h2>
            <p className="text-xs text-slate-500">
              Captures images offline into SQLite. AI Vision runs strictly from Rust using your OS keyring API key.
            </p>
          </div>
          <span
            className={`rounded-full px-2.5 py-1 text-[10px] font-semibold border ${
              aiKeyConfigured
                ? "bg-emerald-50 text-emerald-700 border-emerald-200"
                : "bg-amber-50 text-amber-800 border-amber-200"
            }`}
          >
            {aiKeyConfigured ? "AI Key Ready (Keyring)" : "Manual Review Mode"}
          </span>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-4 gap-3 text-xs">
          <input
            value={supplierName}
            onChange={(e) => setSupplierName(e.target.value)}
            placeholder="Supplier name *"
            className="rounded-lg border border-slate-200 px-3 py-2"
          />
          <input
            value={billNumber}
            onChange={(e) => setBillNumber(e.target.value)}
            placeholder="Bill / Challan No."
            className="rounded-lg border border-slate-200 px-3 py-2 font-mono"
          />
          <input
            type="date"
            value={billDate}
            onChange={(e) => setBillDate(e.target.value)}
            className="rounded-lg border border-slate-200 px-3 py-2"
          />
          <label className="inline-flex items-center justify-center gap-2 rounded-lg border border-dashed border-indigo-300 bg-indigo-50 px-3 py-2 font-semibold text-indigo-700 hover:bg-indigo-100 cursor-pointer">
            <Camera className="h-4 w-4" />
            {imageBase64 ? "Bill Captured" : "Snap / Pick Bill"}
            <input
              type="file"
              accept="image/*"
              capture="environment"
              onChange={handleFileChange}
              className="hidden"
            />
          </label>
        </div>

        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            disabled={!supplierName.trim() || extracting}
            onClick={handleQueueAndScan}
            className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3.5 py-2 text-xs font-semibold text-white hover:bg-indigo-700 disabled:opacity-50 cursor-pointer"
          >
            <Sparkles className="h-3.5 w-3.5" />
            {extracting ? "Extracting via Vision AI..." : imageBase64 ? "Queue Offline & Extract" : "Queue Bill"}
          </button>
          <button
            type="button"
            onClick={() => setRows((prev) => [...prev, { ...EMPTY_ROW }])}
            className="inline-flex items-center gap-1 rounded-lg border border-slate-200 bg-white px-3 py-2 text-xs font-semibold text-slate-700 hover:bg-slate-100 cursor-pointer"
          >
            <Plus className="h-3.5 w-3.5" />
            Add Row
          </button>
        </div>

        {/* Review & Confirm editable table with live profit margin */}
        <div className="overflow-x-auto rounded-lg border border-slate-200">
          <table className="w-full text-left text-xs">
            <thead>
              <tr className="bg-slate-50 border-b border-slate-200 text-slate-600">
                <th className="px-2 py-2">Item Name</th>
                <th className="px-2 py-2">SKU</th>
                <th className="px-2 py-2">HSN</th>
                <th className="px-2 py-2">Qty</th>
                <th className="px-2 py-2">GST%</th>
                <th className="px-2 py-2">Buy ₹</th>
                <th className="px-2 py-2">Sell ₹</th>
                <th className="px-2 py-2">Landed / Margin</th>
                <th className="px-2 py-2" />
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {rows.map((r, idx) => {
                const m = calcMargin(r.unit_purchase_price, r.gst_rate, r.selling_price);
                return (
                  <tr key={idx}>
                    <td className="p-1.5">
                      <input
                        value={r.name}
                        onChange={(e) => updateRow(idx, { name: e.target.value })}
                        placeholder="Item name"
                        className="w-40 rounded border border-slate-200 px-2 py-1"
                      />
                    </td>
                    <td className="p-1.5">
                      <input
                        value={r.sku}
                        onChange={(e) => updateRow(idx, { sku: e.target.value })}
                        placeholder="SKU"
                        className="w-24 rounded border border-slate-200 px-2 py-1 font-mono"
                      />
                    </td>
                    <td className="p-1.5">
                      <input
                        value={r.hsn_code}
                        onChange={(e) => updateRow(idx, { hsn_code: e.target.value })}
                        placeholder="HSN"
                        className="w-20 rounded border border-slate-200 px-2 py-1 font-mono"
                      />
                    </td>
                    <td className="p-1.5">
                      <input
                        type="number"
                        min="1"
                        value={r.qty}
                        onChange={(e) => updateRow(idx, { qty: Number(e.target.value) || 0 })}
                        className="w-16 rounded border border-slate-200 px-2 py-1 text-right"
                      />
                    </td>
                    <td className="p-1.5">
                      <select
                        value={r.gst_rate}
                        onChange={(e) => updateRow(idx, { gst_rate: Number(e.target.value) })}
                        className="rounded border border-slate-200 px-1.5 py-1"
                      >
                        {[0, 5, 12, 18, 28].map((g) => (
                          <option key={g} value={g}>
                            {g}%
                          </option>
                        ))}
                      </select>
                    </td>
                    <td className="p-1.5">
                      <input
                        type="number"
                        step="0.01"
                        min="0"
                        value={r.unit_purchase_price || ""}
                        onChange={(e) =>
                          updateRow(idx, { unit_purchase_price: Number(e.target.value) || 0 })
                        }
                        className="w-20 rounded border border-slate-200 px-2 py-1 text-right"
                      />
                    </td>
                    <td className="p-1.5">
                      <input
                        type="number"
                        step="0.01"
                        min="0"
                        value={r.selling_price || ""}
                        onChange={(e) =>
                          updateRow(idx, { selling_price: Number(e.target.value) || 0 })
                        }
                        className="w-20 rounded border border-slate-200 px-2 py-1 text-right"
                      />
                    </td>
                    <td className="p-1.5 text-[11px] whitespace-nowrap">
                      <span className="text-slate-600">{formatINR(m.landed)}</span>
                      <span
                        className={`ml-1.5 font-semibold ${
                          m.inr >= 0 ? "text-emerald-700" : "text-rose-700"
                        }`}
                      >
                        {m.inr >= 0 ? "+" : ""}
                        {formatINR(m.inr)} ({m.pct.toFixed(1)}%)
                      </span>
                    </td>
                    <td className="p-1.5">
                      <button
                        type="button"
                        onClick={() => setRows((prev) => prev.filter((_, i) => i !== idx))}
                        className="text-slate-400 hover:text-rose-600 cursor-pointer"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>

        <div className="flex justify-end">
          <button
            type="button"
            disabled={committing || !supplierName.trim()}
            onClick={handleCommit}
            className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-600 px-4 py-2 text-xs font-semibold text-white hover:bg-emerald-700 disabled:opacity-50 cursor-pointer"
          >
            <CheckCircle2 className="h-4 w-4" />
            {committing ? "Committing Stock..." : "Confirm & Increment Stock Atomically"}
          </button>
        </div>
      </section>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <section className="rounded-xl border border-slate-200 bg-white shadow-xs overflow-hidden">
          <div className="border-b border-slate-100 px-4 py-3 text-sm font-semibold text-slate-900">
            Queued &amp; Committed Bills ({bills.length})
          </div>
          <div className="divide-y divide-slate-100 max-h-56 overflow-y-auto text-xs">
            {bills.length === 0 ? (
              <p className="p-6 text-center text-slate-400">No purchase bills yet.</p>
            ) : (
              bills.map((b) => (
                <div key={b.id} className="flex items-center justify-between px-4 py-2.5">
                  <div>
                    <p className="font-semibold text-slate-900">{b.supplier_name}</p>
                    <p className="text-[10px] text-slate-500 font-mono">
                      {b.bill_number || b.id} · {b.status}
                    </p>
                  </div>
                  <span className="font-semibold text-slate-900">
                    {formatINR(b.total_cost)}
                  </span>
                </div>
              ))
            )}
          </div>
        </section>

        <section className="rounded-xl border border-slate-200 bg-white shadow-xs overflow-hidden">
          <div className="border-b border-slate-100 px-4 py-3 text-sm font-semibold text-slate-900">
            Purchase Cost &amp; Margin History
          </div>
          <div className="divide-y divide-slate-100 max-h-56 overflow-y-auto text-xs">
            {costHistory.length === 0 ? (
              <p className="p-6 text-center text-slate-400">No cost history recorded yet.</p>
            ) : (
              costHistory.map((h) => (
                <div key={h.id} className="flex items-center justify-between px-4 py-2.5">
                  <div>
                    <p className="font-medium text-slate-900">
                      {h.supplier_name} · Qty {h.qty}
                    </p>
                    <p className="text-[10px] text-slate-500">
                      Landed {formatINR(h.landed_unit_cost)} vs Sell {formatINR(h.selling_price_at_purchase)}
                    </p>
                  </div>
                  <span className={`font-bold ${h.profit_margin_inr >= 0 ? "text-emerald-700" : "text-rose-700"}`}>
                    {h.profit_margin_pct.toFixed(1)}%
                  </span>
                </div>
              ))
            )}
          </div>
        </section>
      </div>
    </div>
  );
}

import { useState } from "react";
import { AlertTriangle, CheckCircle2, FileJson, FileSpreadsheet, Plus } from "lucide-react";
import type {
  GstExportResult,
  GstNote,
  GstValidationReport,
  Invoice,
} from "../types/ledger";
import { formatINR } from "../lib/tax";

interface GstExportViewProps {
  invoices: Invoice[];
  notes: GstNote[];
  onValidate: (period: string) => Promise<GstValidationReport>;
  onExport: (period: string) => Promise<GstExportResult>;
  onCreateNote: (input: {
    invoice_id: string;
    note_type: "CREDIT" | "DEBIT";
    reason: string;
    taxable_value: number;
    gst_rate: number;
  }) => Promise<void>;
}

export function GstExportView({
  invoices,
  notes,
  onValidate,
  onExport,
  onCreateNote,
}: GstExportViewProps) {
  const [period, setPeriod] = useState(() => new Date().toISOString().slice(0, 7));
  const [report, setReport] = useState<GstValidationReport | null>(null);
  const [exportRes, setExportRes] = useState<GstExportResult | null>(null);

  // Note creation state
  const [noteInvId, setNoteInvId] = useState("");
  const [noteType, setNoteType] = useState<"CREDIT" | "DEBIT">("CREDIT");
  const [noteReason, setNoteReason] = useState("");
  const [noteTaxable, setNoteTaxable] = useState("");
  const [noteRate, setNoteRate] = useState("18");

  async function handleValidate() {
    setReport(await onValidate(period));
  }

  async function handleExport() {
    const res = await onExport(period);
    setExportRes(res);
    setReport(res.validation);
  }

  async function handleCreateNote(e: React.FormEvent) {
    e.preventDefault();
    if (!noteInvId) return;
    await onCreateNote({
      invoice_id: noteInvId,
      note_type: noteType,
      reason: noteReason.trim() || "Adjustment",
      taxable_value: Number(noteTaxable) || 0,
      gst_rate: Number(noteRate) || 18,
    });
    setNoteReason("");
    setNoteTaxable("");
  }

  return (
    <div className="space-y-4">
      <section className="rounded-xl border border-slate-200 bg-white p-4 shadow-xs space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-sm font-semibold text-slate-900">
              CA-Ready GST Export (GSTR-1 &amp; GSTR-3B)
            </h2>
            <p className="text-xs text-slate-500">
              Runs pre-export validation &amp; reconciliation, then generates GSTR-1 JSON, Excel workbook, and CSV bundle.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="month"
              value={period}
              onChange={(e) => setPeriod(e.target.value)}
              className="rounded-lg border border-slate-200 px-3 py-1.5 text-xs font-mono"
            />
            <button
              type="button"
              onClick={handleValidate}
              className="rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs font-semibold text-slate-700 hover:bg-slate-100 cursor-pointer"
            >
              Run Validation
            </button>
            <button
              type="button"
              onClick={handleExport}
              className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3.5 py-1.5 text-xs font-semibold text-white hover:bg-indigo-700 cursor-pointer"
            >
              <FileJson className="h-3.5 w-3.5" />
              Export GSTR-1 &amp; 3B
            </button>
          </div>
        </div>

        {report && (
          <div
            className={`rounded-lg border p-3 text-xs space-y-2 ${
              report.ready_for_filing
                ? "border-emerald-200 bg-emerald-50 text-emerald-900"
                : "border-rose-200 bg-rose-50 text-rose-900"
            }`}
          >
            <div className="flex items-center gap-2 font-semibold">
              {report.ready_for_filing ? (
                <CheckCircle2 className="h-4 w-4 text-emerald-700" />
              ) : (
                <AlertTriangle className="h-4 w-4 text-rose-700" />
              )}
              <span>
                {report.ready_for_filing
                  ? `Ready for CA Review (${report.invoice_count} invoices, ${report.note_count} notes)`
                  : `Action Needed before filing (${report.issues.length} issue(s))`}
              </span>
            </div>
            {report.issues.length > 0 && (
              <ul className="list-disc pl-5 space-y-0.5 text-[11px]">
                {report.issues.map((i, idx) => (
                  <li key={idx}>
                    <strong>[{i.severity}]</strong> {i.message}
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}

        {exportRes && (
          <div className="space-y-3">
            <div className="grid grid-cols-2 lg:grid-cols-4 gap-3 text-xs">
              <div className="rounded-lg border border-slate-200 bg-slate-50 p-3">
                <p className="text-slate-500">Net Taxable Value</p>
                <p className="mt-1 text-lg font-bold text-slate-900">
                  {formatINR(exportRes.gstr3b.net_taxable_value)}
                </p>
              </div>
              <div className="rounded-lg border border-slate-200 bg-slate-50 p-3">
                <p className="text-slate-500">Net CGST / SGST</p>
                <p className="mt-1 text-sm font-bold text-slate-900">
                  {formatINR(exportRes.gstr3b.net_cgst)} / {formatINR(exportRes.gstr3b.net_sgst)}
                </p>
              </div>
              <div className="rounded-lg border border-slate-200 bg-slate-50 p-3">
                <p className="text-slate-500">Net IGST</p>
                <p className="mt-1 text-lg font-bold text-slate-900">
                  {formatINR(exportRes.gstr3b.net_igst)}
                </p>
              </div>
              <div className="rounded-lg border border-indigo-200 bg-indigo-50 p-3">
                <p className="text-indigo-700 font-medium">Total Tax Payable</p>
                <p className="mt-1 text-lg font-bold text-indigo-900">
                  {formatINR(exportRes.gstr3b.total_tax_payable)}
                </p>
              </div>
            </div>
            <div className="rounded-lg bg-slate-900 text-slate-100 p-3 text-[11px] font-mono space-y-1">
              <p className="flex items-center gap-1.5 text-emerald-400">
                <FileSpreadsheet className="h-3.5 w-3.5" />
                Saved to: {exportRes.csv_dir}
              </p>
              <p className="truncate opacity-80">JSON: {exportRes.gstr1_json_path}</p>
              <p className="truncate opacity-80">Excel: {exportRes.workbook_path}</p>
            </div>
          </div>
        )}
      </section>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <form
          onSubmit={handleCreateNote}
          className="rounded-xl border border-slate-200 bg-white p-4 shadow-xs space-y-3 text-xs"
        >
          <h3 className="text-sm font-semibold text-slate-900 flex items-center gap-2">
            <Plus className="h-4 w-4 text-indigo-600" />
            Issue Credit / Debit Note (CDNR)
          </h3>
          <div className="grid grid-cols-2 gap-2">
            <select
              required
              value={noteInvId}
              onChange={(e) => setNoteInvId(e.target.value)}
              className="rounded-lg border border-slate-200 px-2.5 py-2"
            >
              <option value="">Select Invoice *</option>
              {invoices.map((inv) => (
                <option key={inv.id} value={inv.id}>
                  {inv.invoice_number} ({formatINR(inv.grand_total)})
                </option>
              ))}
            </select>
            <select
              value={noteType}
              onChange={(e) => setNoteType(e.target.value as "CREDIT" | "DEBIT")}
              className="rounded-lg border border-slate-200 px-2.5 py-2"
            >
              <option value="CREDIT">Credit Note (Sales Return)</option>
              <option value="DEBIT">Debit Note (Additional Charge)</option>
            </select>
          </div>
          <div className="grid grid-cols-2 gap-2">
            <input
              required
              type="number"
              min="1"
              step="0.01"
              value={noteTaxable}
              onChange={(e) => setNoteTaxable(e.target.value)}
              placeholder="Taxable Value ₹ *"
              className="rounded-lg border border-slate-200 px-3 py-2"
            />
            <select
              value={noteRate}
              onChange={(e) => setNoteRate(e.target.value)}
              className="rounded-lg border border-slate-200 px-2.5 py-2"
            >
              {[0, 5, 12, 18, 28].map((r) => (
                <option key={r} value={r}>
                  GST {r}%
                </option>
              ))}
            </select>
          </div>
          <input
            value={noteReason}
            onChange={(e) => setNoteReason(e.target.value)}
            placeholder="Reason (e.g. Damaged return)"
            className="w-full rounded-lg border border-slate-200 px-3 py-2"
          />
          <button
            type="submit"
            className="w-full rounded-lg bg-indigo-600 py-2 font-semibold text-white hover:bg-indigo-700 cursor-pointer"
          >
            Create GST Note
          </button>
        </form>

        <section className="rounded-xl border border-slate-200 bg-white shadow-xs overflow-hidden">
          <div className="border-b border-slate-100 px-4 py-3 text-sm font-semibold text-slate-900">
            Credit / Debit Notes ({notes.length})
          </div>
          <div className="divide-y divide-slate-100 max-h-60 overflow-y-auto text-xs">
            {notes.length === 0 ? (
              <p className="p-6 text-center text-slate-400">No credit or debit notes issued.</p>
            ) : (
              notes.map((n) => (
                <div key={n.id} className="flex items-center justify-between px-4 py-2.5">
                  <div>
                    <p className="font-mono font-semibold text-slate-900">
                      {n.note_number} · {n.note_type}
                    </p>
                    <p className="text-[10px] text-slate-500">
                      Ref {n.invoice_number} — {n.reason}
                    </p>
                  </div>
                  <span className="font-semibold text-slate-900">
                    {formatINR(n.total_amount)}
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

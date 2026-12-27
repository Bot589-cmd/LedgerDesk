import { Bluetooth, FileDown, Printer, Receipt, X } from "lucide-react";
import type { BusinessSettings, Invoice, InvoiceLineItem } from "../types/ledger";
import { formatINR } from "../lib/tax";

interface InvoicePreviewModalProps {
  invoice: Invoice;
  items: InvoiceLineItem[];
  businessSettings: BusinessSettings;
  isDraft?: boolean;
  onExportPdf?: (invoiceId: string, format: "a4" | "thermal") => void;
  onDirectPrintEscPos?: (invoiceId: string) => void;
  onClose: () => void;
}

export function InvoicePreviewModal({
  invoice,
  items,
  businessSettings,
  isDraft = false,
  onExportPdf,
  onDirectPrintEscPos,
  onClose,
}: InvoicePreviewModalProps) {
  const isInterstate = invoice.is_interstate === 1;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4 backdrop-blur-[1px]">
      <div className="print-only-area flex max-h-[90vh] w-full max-w-3xl flex-col overflow-hidden rounded-xl bg-white shadow-2xl border border-slate-200">
        <div className="no-print flex flex-wrap items-center justify-between gap-2 border-b border-slate-200 px-5 py-3 bg-slate-50">
          <div className="flex items-center gap-2">
            <h3 className="text-sm font-semibold text-slate-900">
              GST Tax Invoice
            </h3>
            {isDraft && (
              <span className="rounded-full bg-amber-100 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-amber-800">
                Draft Preview
              </span>
            )}
          </div>
          <div className="flex items-center gap-2">
            {!isDraft && onDirectPrintEscPos && (
              <button
                type="button"
                onClick={() => onDirectPrintEscPos(invoice.id)}
                className="inline-flex items-center gap-1.5 rounded-md border border-emerald-300 bg-emerald-50 px-2.5 py-1.5 text-xs font-medium text-emerald-800 hover:bg-emerald-100 cursor-pointer"
                title="Direct ESC/POS thermal print (no PDF needed)"
              >
                <Bluetooth className="h-3.5 w-3.5" />
                ESC/POS Print
              </button>
            )}
            {!isDraft && onExportPdf && (
              <>
                <button
                  type="button"
                  onClick={() => onExportPdf(invoice.id, "thermal")}
                  className="inline-flex items-center gap-1.5 rounded-md border border-indigo-200 bg-indigo-50 px-2.5 py-1.5 text-xs font-medium text-indigo-700 hover:bg-indigo-100 cursor-pointer"
                >
                  <Receipt className="h-3.5 w-3.5" />
                  80mm PDF
                </button>
                <button
                  type="button"
                  onClick={() => onExportPdf(invoice.id, "a4")}
                  className="inline-flex items-center gap-1.5 rounded-md border border-indigo-600 bg-indigo-600 px-2.5 py-1.5 text-xs font-medium text-white hover:bg-indigo-700 cursor-pointer"
                >
                  <FileDown className="h-3.5 w-3.5" />
                  A4 PDF
                </button>
              </>
            )}
            <button
              type="button"
              onClick={() => window.print()}
              className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 cursor-pointer"
            >
              <Printer className="h-3.5 w-3.5" />
              Print
            </button>
            <button
              type="button"
              onClick={onClose}
              className="rounded-md p-1.5 text-slate-500 hover:bg-slate-200/70 hover:text-slate-900 cursor-pointer"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        <div className="overflow-y-auto p-6 space-y-6 text-xs text-slate-800">
          <div className="flex flex-wrap items-start justify-between gap-4 border-b border-slate-200 pb-4">
            <div>
              <h1 className="text-lg font-bold tracking-tight text-slate-900">
                {businessSettings.legal_name}
              </h1>
              <p className="text-slate-600 mt-0.5">
                GSTIN:{" "}
                <span className="font-mono font-semibold">
                  {businessSettings.gstin || "Configure in Settings"}
                </span>
              </p>
              <p className="text-slate-500">
                {businessSettings.address || businessSettings.state_code}
              </p>
            </div>
            <div className="text-right">
              <p className="text-sm font-bold uppercase tracking-wider text-indigo-700">
                Tax Invoice
              </p>
              <p className="font-mono font-semibold text-slate-900 mt-1">
                {invoice.invoice_number}
              </p>
              <p className="text-slate-500">
                {new Date(invoice.created_at).toLocaleString("en-IN")}
              </p>
            </div>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 rounded-lg bg-slate-50 p-3 border border-slate-100">
            <div>
              <p className="text-[10px] font-semibold uppercase tracking-wide text-slate-400">
                Bill To
              </p>
              <p className="text-sm font-semibold text-slate-900 mt-0.5">
                {invoice.customer_name || "Walk-in Customer"}
              </p>
              {invoice.customer_phone && (
                <p className="text-slate-600">Ph: {invoice.customer_phone}</p>
              )}
              <p className="text-slate-600">
                GSTIN:{" "}
                <span className="font-mono">
                  {invoice.customer_gstin || "Unregistered (B2C)"}
                </span>
              </p>
            </div>
            <div className="sm:text-right">
              <p className="text-[10px] font-semibold uppercase tracking-wide text-slate-400">
                Supply Details
              </p>
              <p className="mt-0.5 text-slate-700">
                Place of Supply: <strong>{invoice.place_of_supply}</strong>
              </p>
              <p className="text-slate-700">
                Tax Mode:{" "}
                <strong>{isInterstate ? "Inter-state (IGST)" : "Intra-state (CGST+SGST)"}</strong>
              </p>
              <p className="text-slate-700">
                Payment: <strong>{invoice.payment_method}</strong>
              </p>
            </div>
          </div>

          <div className="overflow-x-auto rounded-lg border border-slate-200">
            <table className="w-full border-collapse text-left">
              <thead>
                <tr className="bg-slate-100 text-[11px] font-semibold text-slate-700">
                  <th className="px-3 py-2">#</th>
                  <th className="px-3 py-2">Item Description</th>
                  <th className="px-3 py-2">HSN</th>
                  <th className="px-3 py-2 text-right">Qty</th>
                  <th className="px-3 py-2 text-right">Rate</th>
                  <th className="px-3 py-2 text-right">Taxable</th>
                  <th className="px-3 py-2 text-right">GST%</th>
                  {isInterstate ? (
                    <th className="px-3 py-2 text-right">IGST</th>
                  ) : (
                    <>
                      <th className="px-3 py-2 text-right">CGST</th>
                      <th className="px-3 py-2 text-right">SGST</th>
                    </>
                  )}
                  <th className="px-3 py-2 text-right">Amount</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {items.map((line, idx) => (
                  <tr key={line.id}>
                    <td className="px-3 py-2 text-slate-500">{idx + 1}</td>
                    <td className="px-3 py-2 font-medium text-slate-900">
                      {line.product_name}
                      {line.discount > 0 && (
                        <span className="block text-[10px] text-emerald-700">
                          Discount: {formatINR(line.discount)}
                        </span>
                      )}
                    </td>
                    <td className="px-3 py-2 font-mono text-slate-600">
                      {line.hsn_code}
                    </td>
                    <td className="px-3 py-2 text-right">
                      {line.qty} {line.unit}
                    </td>
                    <td className="px-3 py-2 text-right">
                      {formatINR(line.unit_price)}
                    </td>
                    <td className="px-3 py-2 text-right">
                      {formatINR(line.taxable_value)}
                    </td>
                    <td className="px-3 py-2 text-right">{line.gst_rate}%</td>
                    {isInterstate ? (
                      <td className="px-3 py-2 text-right">
                        {formatINR(line.igst_amount)}
                      </td>
                    ) : (
                      <>
                        <td className="px-3 py-2 text-right">
                          {formatINR(line.cgst_amount)}
                        </td>
                        <td className="px-3 py-2 text-right">
                          {formatINR(line.sgst_amount)}
                        </td>
                      </>
                    )}
                    <td className="px-3 py-2 text-right font-semibold text-slate-900">
                      {formatINR(line.line_total)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="flex justify-end">
            <div className="w-full max-w-xs space-y-1.5 rounded-lg border border-slate-200 bg-slate-50 p-3">
              <div className="flex justify-between text-slate-600">
                <span>Subtotal</span>
                <span>{formatINR(invoice.subtotal)}</span>
              </div>
              {invoice.discount_total > 0 && (
                <div className="flex justify-between text-emerald-700">
                  <span>Discount</span>
                  <span>− {formatINR(invoice.discount_total)}</span>
                </div>
              )}
              {isInterstate ? (
                <div className="flex justify-between text-slate-600">
                  <span>IGST Total</span>
                  <span>{formatINR(invoice.igst_total)}</span>
                </div>
              ) : (
                <>
                  <div className="flex justify-between text-slate-600">
                    <span>CGST Total</span>
                    <span>{formatINR(invoice.cgst_total)}</span>
                  </div>
                  <div className="flex justify-between text-slate-600">
                    <span>SGST Total</span>
                    <span>{formatINR(invoice.sgst_total)}</span>
                  </div>
                </>
              )}
              <div className="flex justify-between border-t border-slate-200 pt-2 text-sm font-bold text-slate-900">
                <span>Grand Total</span>
                <span>{formatINR(invoice.grand_total)}</span>
              </div>
            </div>
          </div>

          <p className="border-t border-slate-100 pt-3 text-center text-[11px] text-slate-400">
            Authoritative totals calculated &amp; committed in Rust via SQLite WAL ACID transaction
          </p>
        </div>
      </div>
    </div>
  );
}

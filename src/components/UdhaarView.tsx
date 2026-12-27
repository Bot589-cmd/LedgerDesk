import { useEffect, useRef, useState } from "react";
import QRCode from "qrcode";
import {
  CheckCircle2,
  Copy,
  MessageCircle,
  Plus,
  UserCheck,
  Wallet,
  X,
} from "lucide-react";
import type {
  CreditLedgerEntry,
  Customer,
  UpsertCustomerInput,
  WhatsappReminderPayload,
} from "../types/ledger";
import { formatINR } from "../lib/tax";

interface UdhaarViewProps {
  customers: Customer[];
  onUpsertCustomer: (input: UpsertCustomerInput) => Promise<void>;
  onLoadLedger: (customerId: string) => Promise<CreditLedgerEntry[]>;
  onRecordSettlement: (input: {
    customer_id: string;
    amount: number;
    payment_method: string;
    reference_note: string | null;
  }) => Promise<{ whatsapp_url: string; receipt_message: string }>;
  onBuildReminder: (customerId: string) => Promise<WhatsappReminderPayload>;
}

export function UdhaarView({
  customers,
  onUpsertCustomer,
  onLoadLedger,
  onRecordSettlement,
  onBuildReminder,
}: UdhaarViewProps) {
  const [selected, setSelected] = useState<Customer | null>(null);
  const [entries, setEntries] = useState<CreditLedgerEntry[]>([]);
  const [showAdd, setShowAdd] = useState(false);
  const [settleAmount, setSettleAmount] = useState("");
  const [settleMethod, setSettleMethod] = useState("UPI");
  const [settleNote, setSettleNote] = useState("");
  const [reminder, setReminder] = useState<WhatsappReminderPayload | null>(null);
  const qrCanvasRef = useRef<HTMLCanvasElement>(null);

  // Add-customer form state
  const [cName, setCName] = useState("");
  const [cPhone, setCPhone] = useState("");
  const [cGstin, setCGstin] = useState("");
  const [cPos, setCPos] = useState("27-Maharashtra");
  const [cLimit, setCLimit] = useState("25000");

  useEffect(() => {
    if (reminder?.upi_deep_link && qrCanvasRef.current) {
      QRCode.toCanvas(qrCanvasRef.current, reminder.upi_deep_link, {
        width: 180,
        margin: 1,
      }).catch(() => {});
    }
  }, [reminder]);

  async function selectCustomer(c: Customer) {
    setSelected(c);
    setSettleAmount(c.outstanding_balance > 0 ? String(c.outstanding_balance) : "");
    const list = await onLoadLedger(c.id);
    setEntries(list);
  }

  async function handleAddCustomer(e: React.FormEvent) {
    e.preventDefault();
    await onUpsertCustomer({
      name: cName.trim(),
      phone: cPhone.trim(),
      gstin: cGstin.trim() || null,
      place_of_supply: cPos,
      credit_limit: Number(cLimit) || 0,
    });
    setCName("");
    setCPhone("");
    setCGstin("");
    setShowAdd(false);
  }

  async function handleSettle(e: React.FormEvent) {
    e.preventDefault();
    if (!selected) return;
    const res = await onRecordSettlement({
      customer_id: selected.id,
      amount: Number(settleAmount) || 0,
      payment_method: settleMethod,
      reference_note: settleNote.trim() || null,
    });
    setSettleNote("");
    const updated = await onLoadLedger(selected.id);
    setEntries(updated);
    window.open(res.whatsapp_url, "_blank", "noopener,noreferrer");
  }

  async function handleReminder(customerId: string) {
    const payload = await onBuildReminder(customerId);
    setReminder(payload);
  }

  const totalReceivable = customers.reduce((s, c) => s + c.outstanding_balance, 0);
  const aged60Plus = customers.reduce(
    (s, c) => s + (c.aging?.days_60_plus ?? 0),
    0
  );

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
        <div className="rounded-xl border border-slate-200 bg-white p-4 shadow-xs">
          <p className="text-xs font-medium text-slate-500">Total Udhaar Pending</p>
          <p className="mt-1 text-2xl font-bold text-slate-900">
            {formatINR(totalReceivable)}
          </p>
        </div>
        <div className="rounded-xl border border-slate-200 bg-white p-4 shadow-xs">
          <p className="text-xs font-medium text-slate-500">Overdue 60d+</p>
          <p className={`mt-1 text-2xl font-bold ${aged60Plus > 0 ? "text-rose-600" : "text-emerald-600"}`}>
            {formatINR(aged60Plus)}
          </p>
        </div>
        <div className="rounded-xl border border-slate-200 bg-white p-4 shadow-xs">
          <p className="text-xs font-medium text-slate-500">Credit Accounts</p>
          <p className="mt-1 text-2xl font-bold text-slate-900">{customers.length}</p>
        </div>
        <div className="rounded-xl border border-slate-200 bg-white p-4 shadow-xs flex items-center justify-between">
          <div>
            <p className="text-xs font-medium text-slate-500">New Account</p>
            <p className="text-[11px] text-slate-400">WhatsApp &amp; UPI ready</p>
          </div>
          <button
            type="button"
            onClick={() => setShowAdd(true)}
            className="inline-flex items-center gap-1 rounded-lg bg-indigo-600 px-3 py-2 text-xs font-semibold text-white hover:bg-indigo-700 cursor-pointer"
          >
            <Plus className="h-3.5 w-3.5" />
            Add
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        <section className="lg:col-span-7 rounded-xl border border-slate-200 bg-white shadow-xs overflow-hidden">
          <div className="border-b border-slate-100 px-4 py-3 flex items-center gap-2">
            <Wallet className="h-4 w-4 text-indigo-600" />
            <h2 className="text-sm font-semibold text-slate-900">
              Customer Udhaar Accounts &amp; Aging
            </h2>
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-left text-xs">
              <thead>
                <tr className="bg-slate-50 border-b border-slate-200 text-slate-600">
                  <th className="px-3 py-2 font-semibold">Customer</th>
                  <th className="px-3 py-2 font-semibold text-right">Balance</th>
                  <th className="px-3 py-2 font-semibold text-right">0–14d</th>
                  <th className="px-3 py-2 font-semibold text-right">15–29d</th>
                  <th className="px-3 py-2 font-semibold text-right">30–59d</th>
                  <th className="px-3 py-2 font-semibold text-right">60d+</th>
                  <th className="px-3 py-2 font-semibold text-right">Remind</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {customers.length === 0 ? (
                  <tr>
                    <td colSpan={7} className="p-8 text-center text-slate-400">
                      No credit customers yet. Click <strong>Add</strong> to create an Udhaar account.
                    </td>
                  </tr>
                ) : (
                  customers.map((c) => (
                    <tr
                      key={c.id}
                      onClick={() => selectCustomer(c)}
                      className={`cursor-pointer hover:bg-indigo-50/40 ${
                        selected?.id === c.id ? "bg-indigo-50/70" : ""
                      }`}
                    >
                      <td className="px-3 py-2.5">
                        <p className="font-semibold text-slate-900">{c.name}</p>
                        <p className="text-[10px] text-slate-500 font-mono">
                          {c.phone} · Limit {formatINR(c.credit_limit)}
                        </p>
                      </td>
                      <td className="px-3 py-2.5 text-right font-bold text-slate-900">
                        {formatINR(c.outstanding_balance)}
                      </td>
                      <td className="px-3 py-2.5 text-right text-slate-600">
                        {formatINR(c.aging?.current_0_14 ?? 0)}
                      </td>
                      <td className="px-3 py-2.5 text-right text-amber-700">
                        {formatINR(c.aging?.days_15_29 ?? 0)}
                      </td>
                      <td className="px-3 py-2.5 text-right text-orange-700">
                        {formatINR(c.aging?.days_30_59 ?? 0)}
                      </td>
                      <td className="px-3 py-2.5 text-right font-semibold text-rose-700">
                        {formatINR(c.aging?.days_60_plus ?? 0)}
                      </td>
                      <td className="px-3 py-2.5 text-right">
                        <button
                          type="button"
                          disabled={c.outstanding_balance <= 0}
                          onClick={(e) => {
                            e.stopPropagation();
                            handleReminder(c.id);
                          }}
                          className="inline-flex items-center gap-1 rounded-md bg-emerald-600 px-2 py-1 text-[11px] font-semibold text-white hover:bg-emerald-700 disabled:opacity-40 cursor-pointer"
                        >
                          <MessageCircle className="h-3 w-3" />
                          WhatsApp
                        </button>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </section>

        <section className="lg:col-span-5 rounded-xl border border-slate-200 bg-white shadow-xs overflow-hidden flex flex-col">
          <div className="border-b border-slate-100 px-4 py-3 flex items-center justify-between">
            <h3 className="text-sm font-semibold text-slate-900 flex items-center gap-2">
              <UserCheck className="h-4 w-4 text-indigo-600" />
              {selected ? selected.name : "Select Customer"}
            </h3>
            {selected && (
              <span className="text-xs font-bold text-indigo-700">
                Due: {formatINR(selected.outstanding_balance)}
              </span>
            )}
          </div>

          {selected ? (
            <div className="p-4 space-y-4">
              {selected.outstanding_balance > 0 && (
                <form
                  onSubmit={handleSettle}
                  className="rounded-lg bg-slate-50 border border-slate-200 p-3 space-y-2 text-xs"
                >
                  <p className="font-semibold text-slate-800">
                    Mark Settled / Partial Payment
                  </p>
                  <div className="grid grid-cols-2 gap-2">
                    <input
                      required
                      type="number"
                      step="0.01"
                      min="1"
                      max={selected.outstanding_balance}
                      value={settleAmount}
                      onChange={(e) => setSettleAmount(e.target.value)}
                      placeholder="Amount ₹"
                      className="rounded-md border border-slate-200 bg-white px-2.5 py-1.5"
                    />
                    <select
                      value={settleMethod}
                      onChange={(e) => setSettleMethod(e.target.value)}
                      className="rounded-md border border-slate-200 bg-white px-2 py-1.5"
                    >
                      <option value="UPI">UPI</option>
                      <option value="CASH">CASH</option>
                      <option value="CARD">CARD</option>
                      <option value="BANK">BANK</option>
                    </select>
                  </div>
                  <input
                    value={settleNote}
                    onChange={(e) => setSettleNote(e.target.value)}
                    placeholder="UTR / reference note (optional)"
                    className="w-full rounded-md border border-slate-200 bg-white px-2.5 py-1.5"
                  />
                  <button
                    type="submit"
                    className="w-full inline-flex items-center justify-center gap-1.5 rounded-lg bg-emerald-600 py-2 font-semibold text-white hover:bg-emerald-700 cursor-pointer"
                  >
                    <CheckCircle2 className="h-3.5 w-3.5" />
                    Record Payment &amp; Share Receipt
                  </button>
                </form>
              )}

              <div className="max-h-72 overflow-y-auto divide-y divide-slate-100">
                {entries.length === 0 ? (
                  <p className="py-8 text-center text-xs text-slate-400">
                    No ledger entries yet.
                  </p>
                ) : (
                  entries.map((entry) => (
                    <div
                      key={entry.id}
                      className="flex items-center justify-between py-2 text-xs"
                    >
                      <div>
                        <p className="font-medium text-slate-900">
                          {entry.entry_type === "DEBIT" ? "Credit Invoice" : "Payment Received"}
                        </p>
                        <p className="text-[10px] text-slate-500">
                          {entry.reference_note || entry.payment_method || "—"} ·{" "}
                          {entry.created_at.slice(0, 10)}
                        </p>
                      </div>
                      <div className="text-right">
                        <p
                          className={`font-bold ${
                            entry.entry_type === "DEBIT"
                              ? "text-rose-700"
                              : "text-emerald-700"
                          }`}
                        >
                          {entry.entry_type === "DEBIT" ? "+" : "−"}
                          {formatINR(entry.amount)}
                        </p>
                        <p className="text-[10px] text-slate-400">
                          Bal: {formatINR(entry.balance_after)}
                        </p>
                      </div>
                    </div>
                  ))
                )}
              </div>
            </div>
          ) : (
            <p className="p-10 text-center text-xs text-slate-400">
              Select a customer row to inspect aging ledger or record a settlement.
            </p>
          )}
        </section>
      </div>

      {/* Add customer modal */}
      {showAdd && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4">
          <form
            onSubmit={handleAddCustomer}
            className="w-full max-w-md rounded-xl bg-white shadow-2xl border border-slate-200 p-5 space-y-3 text-xs"
          >
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-semibold text-slate-900">New Udhaar Customer</h3>
              <button type="button" onClick={() => setShowAdd(false)} className="cursor-pointer">
                <X className="h-4 w-4 text-slate-500" />
              </button>
            </div>
            <input
              required
              value={cName}
              onChange={(e) => setCName(e.target.value)}
              placeholder="Customer / Business Name *"
              className="w-full rounded-lg border border-slate-200 px-3 py-2"
            />
            <input
              required
              value={cPhone}
              onChange={(e) => setCPhone(e.target.value)}
              placeholder="WhatsApp Phone (10 digits) *"
              className="w-full rounded-lg border border-slate-200 px-3 py-2"
            />
            <div className="grid grid-cols-2 gap-2">
              <input
                value={cGstin}
                onChange={(e) => setCGstin(e.target.value.toUpperCase())}
                placeholder="GSTIN (optional)"
                maxLength={15}
                className="rounded-lg border border-slate-200 px-3 py-2 font-mono"
              />
              <input
                type="number"
                min="0"
                value={cLimit}
                onChange={(e) => setCLimit(e.target.value)}
                placeholder="Credit Limit ₹"
                className="rounded-lg border border-slate-200 px-3 py-2"
              />
            </div>
            <input
              value={cPos}
              onChange={(e) => setCPos(e.target.value)}
              placeholder="Place of Supply (e.g. 27-Maharashtra)"
              className="w-full rounded-lg border border-slate-200 px-3 py-2"
            />
            <button
              type="submit"
              className="w-full rounded-lg bg-indigo-600 py-2 font-semibold text-white hover:bg-indigo-700 cursor-pointer"
            >
              Save Udhaar Account
            </button>
          </form>
        </div>
      )}

      {/* WhatsApp Reminder + Scannable UPI QR modal */}
      {reminder && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4">
          <div className="w-full max-w-md rounded-xl bg-white shadow-2xl border border-slate-200 overflow-hidden">
            <div className="flex items-center justify-between px-4 py-3 bg-emerald-50 border-b border-emerald-200">
              <h3 className="text-sm font-semibold text-emerald-900 flex items-center gap-2">
                <MessageCircle className="h-4 w-4" />
                WhatsApp Reminder &amp; UPI QR
              </h3>
              <button type="button" onClick={() => setReminder(null)} className="cursor-pointer">
                <X className="h-4 w-4 text-emerald-800" />
              </button>
            </div>
            <div className="p-5 space-y-4 text-xs">
              <div className="flex flex-col items-center">
                <canvas ref={qrCanvasRef} className="rounded-lg border border-slate-200 p-1" />
                <p className="mt-2 font-bold text-slate-900">
                  {formatINR(reminder.pending_balance)} · Ref {reminder.transaction_ref}
                </p>
              </div>
              <pre className="whitespace-pre-wrap rounded-lg bg-slate-50 border border-slate-200 p-3 text-[11px] font-sans text-slate-700 max-h-40 overflow-y-auto">
                {reminder.message_text}
              </pre>
              <div className="flex gap-2">
                <button
                  type="button"
                  onClick={() => navigator.clipboard.writeText(reminder.message_text)}
                  className="flex-1 inline-flex items-center justify-center gap-1.5 rounded-lg border border-slate-300 py-2 font-semibold text-slate-700 hover:bg-slate-100 cursor-pointer"
                >
                  <Copy className="h-3.5 w-3.5" />
                  Copy Text
                </button>
                <a
                  href={reminder.whatsapp_url}
                  target="_blank"
                  rel="noreferrer"
                  className="flex-1 inline-flex items-center justify-center gap-1.5 rounded-lg bg-emerald-600 py-2 font-semibold text-white hover:bg-emerald-700"
                >
                  <MessageCircle className="h-3.5 w-3.5" />
                  Open WhatsApp
                </a>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

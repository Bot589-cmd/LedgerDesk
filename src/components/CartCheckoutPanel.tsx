import { Minus, Plus, ReceiptText, ShoppingCart, Trash2 } from "lucide-react";
import type { CartItem, Customer, PaymentMethod } from "../types/ledger";
import { calculateCartTotals, formatINR } from "../lib/tax";

interface CartCheckoutPanelProps {
  cart: CartItem[];
  customers: Customer[];
  selectedCustomerId: string;
  customerName: string;
  customerGstin: string;
  customerPhone: string;
  placeOfSupply: string;
  isInterstate: boolean;
  paymentMethod: PaymentMethod;
  isSubmitting: boolean;
  onSelectCustomer: (customerId: string) => void;
  onChangeCustomerName: (value: string) => void;
  onChangeCustomerGstin: (value: string) => void;
  onChangeCustomerPhone: (value: string) => void;
  onChangePlaceOfSupply: (value: string) => void;
  onChangeInterstate: (value: boolean) => void;
  onChangePaymentMethod: (value: PaymentMethod) => void;
  onUpdateQty: (productId: string, delta: number) => void;
  onUpdateDiscount: (productId: string, discount: number) => void;
  onRemoveItem: (productId: string) => void;
  onClearCart: () => void;
  onPreviewInvoice: () => void;
  onCheckout: () => void;
}

const STATES = [
  "27-Maharashtra",
  "07-Delhi",
  "29-Karnataka",
  "33-Tamil Nadu",
  "24-Gujarat",
  "03-Punjab",
  "09-Uttar Pradesh",
];

const PAYMENT_METHODS: PaymentMethod[] = ["CASH", "UPI", "CARD", "CREDIT"];

export function CartCheckoutPanel({
  cart,
  customers,
  selectedCustomerId,
  customerName,
  customerGstin,
  customerPhone,
  placeOfSupply,
  isInterstate,
  paymentMethod,
  isSubmitting,
  onSelectCustomer,
  onChangeCustomerName,
  onChangeCustomerGstin,
  onChangeCustomerPhone,
  onChangePlaceOfSupply,
  onChangeInterstate,
  onChangePaymentMethod,
  onUpdateQty,
  onUpdateDiscount,
  onRemoveItem,
  onClearCart,
  onPreviewInvoice,
  onCheckout,
}: CartCheckoutPanelProps) {
  const totals = calculateCartTotals(cart, isInterstate);

  return (
    <section className="flex flex-col rounded-xl border border-slate-200 bg-white shadow-xs overflow-hidden min-h-0">
      <div className="flex items-center justify-between border-b border-slate-100 px-4 py-3">
        <h2 className="text-sm font-semibold text-slate-900 flex items-center gap-2">
          <ShoppingCart className="h-4 w-4 text-indigo-600" />
          Cart Checkout
          <span className="rounded-full bg-indigo-50 px-2 py-0.5 text-xs font-semibold text-indigo-700">
            {cart.reduce((sum, item) => sum + item.qty, 0)}
          </span>
        </h2>
        {cart.length > 0 && (
          <button
            type="button"
            onClick={onClearCart}
            className="text-xs font-medium text-rose-600 hover:text-rose-700 cursor-pointer"
          >
            Clear
          </button>
        )}
      </div>

      {/* Customer & GST supply details */}
      <div className="border-b border-slate-100 bg-slate-50/70 px-4 py-3 space-y-2">
        {customers.length > 0 && (
          <select
            value={selectedCustomerId}
            onChange={(e) => onSelectCustomer(e.target.value)}
            className="w-full rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-900 focus:border-indigo-500 focus:outline-none"
          >
            <option value="">Walk-in / Custom Customer</option>
            {customers.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name} — {c.phone} (Due ₹{c.outstanding_balance.toFixed(0)})
              </option>
            ))}
          </select>
        )}
        <div className="grid grid-cols-2 gap-2">
          <input
            type="text"
            value={customerName}
            onChange={(e) => onChangeCustomerName(e.target.value)}
            placeholder="Customer name"
            className="rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none"
          />
          <input
            type="text"
            value={customerPhone}
            onChange={(e) => onChangeCustomerPhone(e.target.value)}
            placeholder="Phone (optional)"
            className="rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none"
          />
        </div>
        <div className="grid grid-cols-2 gap-2">
          <input
            type="text"
            value={customerGstin}
            onChange={(e) => onChangeCustomerGstin(e.target.value.toUpperCase())}
            placeholder="GSTIN (optional)"
            maxLength={15}
            className="rounded-md border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-mono uppercase text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none"
          />
          <select
            value={placeOfSupply}
            onChange={(e) => onChangePlaceOfSupply(e.target.value)}
            className="rounded-md border border-slate-200 bg-white px-2 py-1.5 text-xs text-slate-900 focus:border-indigo-500 focus:outline-none"
          >
            {STATES.map((st) => (
              <option key={st} value={st}>
                {st}
              </option>
            ))}
          </select>
        </div>
        <label className="flex items-center gap-2 text-xs text-slate-600 cursor-pointer select-none">
          <input
            type="checkbox"
            checked={isInterstate}
            onChange={(e) => onChangeInterstate(e.target.checked)}
            className="rounded border-slate-300 text-indigo-600 focus:ring-indigo-500"
          />
          Inter-state supply (apply IGST instead of CGST + SGST)
        </label>
      </div>

      {/* Cart line items */}
      <div className="flex-1 overflow-y-auto px-4 py-2 divide-y divide-slate-100">
        {cart.length === 0 ? (
          <div className="flex flex-col items-center justify-center py-14 text-center text-slate-400">
            <ShoppingCart className="h-8 w-8 mb-2 stroke-[1.5]" />
            <p className="text-sm font-medium text-slate-600">Cart is empty</p>
            <p className="text-xs mt-0.5">Select or scan a product to start billing.</p>
          </div>
        ) : (
          totals.lines.map(({ item, lineTotal }) => (
            <div key={item.product.id} className="py-2.5 space-y-1.5">
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <p className="text-xs font-medium text-slate-900 truncate">
                    {item.product.name}
                  </p>
                  <p className="text-[11px] text-slate-500">
                    {formatINR(item.product.unit_price)} × {item.qty} · GST{" "}
                    {item.product.gst_rate}%
                  </p>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  <span className="text-xs font-semibold text-slate-900">
                    {formatINR(lineTotal)}
                  </span>
                  <button
                    type="button"
                    onClick={() => onRemoveItem(item.product.id)}
                    className="text-slate-400 hover:text-rose-600 cursor-pointer"
                    aria-label="Remove item"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>

              <div className="flex items-center justify-between gap-2">
                <div className="inline-flex items-center rounded-md border border-slate-200 bg-slate-50">
                  <button
                    type="button"
                    onClick={() => onUpdateQty(item.product.id, -1)}
                    className="px-2 py-1 text-slate-600 hover:bg-slate-200/70 rounded-l-md cursor-pointer"
                  >
                    <Minus className="h-3 w-3" />
                  </button>
                  <span className="w-8 text-center text-xs font-semibold text-slate-900">
                    {item.qty}
                  </span>
                  <button
                    type="button"
                    onClick={() => onUpdateQty(item.product.id, 1)}
                    disabled={item.qty >= item.product.stock_qty}
                    className="px-2 py-1 text-slate-600 hover:bg-slate-200/70 rounded-r-md disabled:opacity-40 cursor-pointer"
                  >
                    <Plus className="h-3 w-3" />
                  </button>
                </div>

                <label className="flex items-center gap-1.5 text-[11px] text-slate-500">
                  Disc ₹
                  <input
                    type="number"
                    min={0}
                    step="1"
                    value={item.discount === 0 ? "" : item.discount}
                    onChange={(e) =>
                      onUpdateDiscount(
                        item.product.id,
                        Math.max(0, Number(e.target.value) || 0)
                      )
                    }
                    placeholder="0"
                    className="w-16 rounded border border-slate-200 bg-white px-1.5 py-0.5 text-right text-xs text-slate-900 focus:border-indigo-500 focus:outline-none"
                  />
                </label>
              </div>
            </div>
          ))
        )}
      </div>

      {/* GST Summary & Checkout actions */}
      <div className="border-t border-slate-200 bg-slate-50/80 p-4 space-y-3">
        <div className="flex gap-1.5">
          {PAYMENT_METHODS.map((method) => (
            <button
              key={method}
              type="button"
              onClick={() => onChangePaymentMethod(method)}
              className={`flex-1 rounded-md border py-1.5 text-[11px] font-semibold transition cursor-pointer ${
                paymentMethod === method
                  ? "border-indigo-600 bg-indigo-600 text-white"
                  : "border-slate-200 bg-white text-slate-600 hover:bg-slate-100"
              }`}
            >
              {method}
            </button>
          ))}
        </div>

        <div className="space-y-1 text-xs text-slate-600">
          <div className="flex justify-between">
            <span>Subtotal</span>
            <span>{formatINR(totals.subtotal)}</span>
          </div>
          {totals.discountTotal > 0 && (
            <div className="flex justify-between text-emerald-700">
              <span>Discount</span>
              <span>− {formatINR(totals.discountTotal)}</span>
            </div>
          )}
          <div className="flex justify-between">
            <span>Taxable Value</span>
            <span>{formatINR(totals.taxableTotal)}</span>
          </div>
          {isInterstate ? (
            <div className="flex justify-between">
              <span>IGST</span>
              <span>{formatINR(totals.igstTotal)}</span>
            </div>
          ) : (
            <>
              <div className="flex justify-between">
                <span>CGST</span>
                <span>{formatINR(totals.cgstTotal)}</span>
              </div>
              <div className="flex justify-between">
                <span>SGST</span>
                <span>{formatINR(totals.sgstTotal)}</span>
              </div>
            </>
          )}
          <div className="flex justify-between border-t border-slate-200 pt-2 text-base font-bold text-slate-900">
            <span>Grand Total</span>
            <span>{formatINR(totals.grandTotal)}</span>
          </div>
        </div>

        <div className="grid grid-cols-5 gap-2">
          <button
            type="button"
            disabled={cart.length === 0}
            onClick={onPreviewInvoice}
            className="col-span-2 inline-flex items-center justify-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3 py-2.5 text-xs font-semibold text-slate-700 hover:bg-slate-100 disabled:opacity-45 cursor-pointer"
          >
            <ReceiptText className="h-3.5 w-3.5" />
            GST Preview
          </button>
          <button
            type="button"
            disabled={cart.length === 0 || isSubmitting}
            onClick={onCheckout}
            className="col-span-3 inline-flex items-center justify-center gap-1.5 rounded-lg bg-indigo-600 px-3 py-2.5 text-xs font-semibold text-white hover:bg-indigo-700 disabled:opacity-45 cursor-pointer shadow-xs"
          >
            {isSubmitting ? "Saving..." : "Issue GST Invoice"}
          </button>
        </div>
      </div>
    </section>
  );
}

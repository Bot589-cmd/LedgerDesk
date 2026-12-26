import type { CartItem, InvoiceLineItem } from "../types/ledger";

export function round2(value: number): number {
  return Math.round((value + Number.EPSILON) * 100) / 100;
}

export function formatINR(value: number): string {
  return new Intl.NumberFormat("en-IN", {
    style: "currency",
    currency: "INR",
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  }).format(value);
}

export interface CartTotals {
  subtotal: number;
  discountTotal: number;
  taxableTotal: number;
  cgstTotal: number;
  sgstTotal: number;
  igstTotal: number;
  grandTotal: number;
  lines: Array<{
    item: CartItem;
    taxableValue: number;
    cgst: number;
    sgst: number;
    igst: number;
    lineTotal: number;
  }>;
}

export function calculateCartTotals(
  cart: CartItem[],
  isInterstate: boolean
): CartTotals {
  let subtotal = 0;
  let discountTotal = 0;
  let taxableTotal = 0;
  let cgstTotal = 0;
  let sgstTotal = 0;
  let igstTotal = 0;

  const lines = cart.map((item) => {
    const gross = round2(item.product.unit_price * item.qty);
    const discount = round2(Math.min(Math.max(item.discount, 0), gross));
    const taxableValue = round2(gross - discount);
    const gstAmount = round2((taxableValue * item.product.gst_rate) / 100);

    const cgst = isInterstate ? 0 : round2(gstAmount / 2);
    const sgst = isInterstate ? 0 : round2(gstAmount - cgst);
    const igst = isInterstate ? gstAmount : 0;
    const lineTotal = round2(taxableValue + cgst + sgst + igst);

    subtotal = round2(subtotal + gross);
    discountTotal = round2(discountTotal + discount);
    taxableTotal = round2(taxableTotal + taxableValue);
    cgstTotal = round2(cgstTotal + cgst);
    sgstTotal = round2(sgstTotal + sgst);
    igstTotal = round2(igstTotal + igst);

    return { item, taxableValue, cgst, sgst, igst, lineTotal };
  });

  const grandTotal = round2(taxableTotal + cgstTotal + sgstTotal + igstTotal);

  return {
    subtotal,
    discountTotal,
    taxableTotal,
    cgstTotal,
    sgstTotal,
    igstTotal,
    grandTotal,
    lines,
  };
}

export function buildInvoiceLineItems(
  invoiceId: string,
  totals: CartTotals
): InvoiceLineItem[] {
  return totals.lines.map(({ item, taxableValue, cgst, sgst, igst, lineTotal }, idx) => ({
    id: `${invoiceId}-ln-${idx + 1}`,
    invoice_id: invoiceId,
    product_id: item.product.id,
    product_name: item.product.name,
    sku: item.product.sku,
    hsn_code: item.product.hsn_code,
    qty: item.qty,
    unit: item.product.unit,
    unit_price: item.product.unit_price,
    discount: item.discount,
    taxable_value: taxableValue,
    gst_rate: item.product.gst_rate,
    cgst_amount: cgst,
    sgst_amount: sgst,
    igst_amount: igst,
    line_total: lineTotal,
  }));
}

export function generateInvoiceNumber(sequence: number): string {
  const now = new Date();
  const year = now.getFullYear().toString().slice(-2);
  const nextYear = (now.getFullYear() + 1).toString().slice(-2);
  const seq = String(sequence).padStart(4, "0");
  return `LD/${year}-${nextYear}/${seq}`;
}

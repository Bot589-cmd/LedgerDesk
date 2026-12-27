-- LedgerDesk v0.3 Upgrades Migration (Udhaar, Snap-to-Stock, GST Notes, Business Settings)
-- Preserves full backward compatibility with 0001_ledgerdesk_sync.sql.

ALTER TABLE public.products
    ADD COLUMN IF NOT EXISTS purchase_cost NUMERIC(12, 2) NOT NULL DEFAULT 0 CHECK (purchase_cost >= 0);

ALTER TABLE public.invoices
    ADD COLUMN IF NOT EXISTS customer_id TEXT;

CREATE TABLE IF NOT EXISTS public.business_settings (
    id TEXT PRIMARY KEY,
    legal_name TEXT NOT NULL,
    trade_name TEXT NOT NULL,
    gstin TEXT NOT NULL DEFAULT '',
    state_code TEXT NOT NULL DEFAULT '27-Maharashtra',
    address TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    upi_vpa TEXT NOT NULL DEFAULT '',
    upi_payee_name TEXT NOT NULL DEFAULT '',
    device_id TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS public.customers (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    phone TEXT NOT NULL,
    gstin TEXT,
    place_of_supply TEXT NOT NULL DEFAULT '27-Maharashtra',
    credit_limit NUMERIC(12, 2) NOT NULL DEFAULT 25000 CHECK (credit_limit >= 0),
    outstanding_balance NUMERIC(12, 2) NOT NULL DEFAULT 0 CHECK (outstanding_balance >= 0),
    version BIGINT NOT NULL DEFAULT 1,
    device_id TEXT NOT NULL,
    deleted_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_pg_customers_updated_at ON public.customers(updated_at DESC);

CREATE TABLE IF NOT EXISTS public.credit_ledger_entries (
    id TEXT PRIMARY KEY,
    customer_id TEXT NOT NULL REFERENCES public.customers(id) ON DELETE RESTRICT,
    invoice_id TEXT,
    entry_type TEXT NOT NULL CHECK (entry_type IN ('DEBIT', 'CREDIT')),
    amount NUMERIC(12, 2) NOT NULL CHECK (amount > 0),
    balance_after NUMERIC(12, 2) NOT NULL CHECK (balance_after >= 0),
    payment_method TEXT,
    reference_note TEXT,
    device_id TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS public.purchase_bills (
    id TEXT PRIMARY KEY,
    supplier_name TEXT NOT NULL,
    bill_number TEXT,
    bill_date TEXT,
    status TEXT NOT NULL DEFAULT 'COMMITTED',
    total_cost NUMERIC(12, 2) NOT NULL DEFAULT 0,
    notes TEXT,
    device_id TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS public.purchase_bill_items (
    id TEXT PRIMARY KEY,
    bill_id TEXT NOT NULL REFERENCES public.purchase_bills(id) ON DELETE CASCADE,
    product_id TEXT,
    name TEXT NOT NULL,
    sku TEXT NOT NULL,
    hsn_code TEXT NOT NULL DEFAULT '',
    gst_rate NUMERIC(5, 2) NOT NULL DEFAULT 18.0,
    qty NUMERIC(12, 2) NOT NULL CHECK (qty > 0),
    unit TEXT NOT NULL DEFAULT 'pcs',
    unit_purchase_price NUMERIC(12, 2) NOT NULL DEFAULT 0,
    selling_price NUMERIC(12, 2) NOT NULL DEFAULT 0,
    landed_unit_cost NUMERIC(12, 2) NOT NULL DEFAULT 0,
    profit_margin_inr NUMERIC(12, 2) NOT NULL DEFAULT 0,
    profit_margin_pct NUMERIC(8, 2) NOT NULL DEFAULT 0,
    batch_no TEXT,
    expiry_date TEXT
);

CREATE TABLE IF NOT EXISTS public.gst_notes (
    id TEXT PRIMARY KEY,
    note_number TEXT NOT NULL UNIQUE,
    note_type TEXT NOT NULL CHECK (note_type IN ('CREDIT', 'DEBIT')),
    invoice_id TEXT NOT NULL REFERENCES public.invoices(id) ON DELETE RESTRICT,
    invoice_number TEXT NOT NULL,
    customer_gstin TEXT,
    place_of_supply TEXT NOT NULL,
    is_interstate INTEGER NOT NULL DEFAULT 0,
    reason TEXT NOT NULL,
    taxable_value NUMERIC(12, 2) NOT NULL CHECK (taxable_value > 0),
    gst_rate NUMERIC(5, 2) NOT NULL,
    cgst_amount NUMERIC(12, 2) NOT NULL DEFAULT 0,
    sgst_amount NUMERIC(12, 2) NOT NULL DEFAULT 0,
    igst_amount NUMERIC(12, 2) NOT NULL DEFAULT 0,
    total_amount NUMERIC(12, 2) NOT NULL,
    device_id TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE public.business_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.customers ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.credit_ledger_entries ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.purchase_bills ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.purchase_bill_items ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.gst_notes ENABLE ROW LEVEL SECURITY;

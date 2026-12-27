import { createClient } from "@supabase/supabase-js";
import { NextRequest, NextResponse } from "next/server";

type EntityType =
  | "product"
  | "invoice"
  | "customer"
  | "credit_ledger_entry"
  | "purchase_bill"
  | "gst_note"
  | "business_settings";

interface SyncMutation {
  idempotency_key: string;
  entity_type: EntityType;
  entity_id: string;
  operation: "UPSERT" | "DELETE";
  device_id: string;
  updated_at: string;
  payload: Record<string, unknown>;
}

interface SyncRequestBody {
  device_id: string;
  cursor?: string | null;
  mutations: SyncMutation[];
}

function isAuthorized(req: NextRequest): boolean {
  const expected = process.env.LEDGERDESK_SYNC_TOKEN;
  if (!expected) return false;
  const auth = req.headers.get("authorization") ?? "";
  return auth === `Bearer ${expected}`;
}

function incomingWinsLww(
  existingUpdatedAt: string,
  existingDeviceId: string,
  incomingUpdatedAt: string,
  incomingDeviceId: string
): boolean {
  const eTime = Date.parse(existingUpdatedAt);
  const iTime = Date.parse(incomingUpdatedAt);
  if (iTime !== eTime) return iTime > eTime;
  return incomingDeviceId > existingDeviceId;
}

export async function GET() {
  return NextResponse.json({
    service: "ledgerdesk-sync-api",
    status: "ok",
    version: "0.3.0",
    endpoint: "/api/sync",
    methods: ["GET", "POST"],
    entities: [
      "product",
      "invoice",
      "customer",
      "credit_ledger_entry",
      "purchase_bill",
      "gst_note",
      "business_settings",
    ],
    env: {
      supabase_url: Boolean(process.env.SUPABASE_URL),
      service_role_key: Boolean(process.env.SUPABASE_SERVICE_ROLE_KEY),
      sync_token: Boolean(process.env.LEDGERDESK_SYNC_TOKEN),
    },
  });
}

export async function POST(req: NextRequest) {
  if (!isAuthorized(req)) {
    return NextResponse.json({ error: "Unauthorized" }, { status: 401 });
  }

  const supabaseUrl = process.env.SUPABASE_URL;
  const serviceKey = process.env.SUPABASE_SERVICE_ROLE_KEY;
  if (!supabaseUrl || !serviceKey) {
    return NextResponse.json(
      { error: "Missing SUPABASE_URL or SUPABASE_SERVICE_ROLE_KEY" },
      { status: 500 }
    );
  }

  const supabase = createClient(supabaseUrl, serviceKey, {
    auth: { persistSession: false },
  });

  const body = (await req.json()) as SyncRequestBody;
  const acceptedKeys: string[] = [];
  const rejected: Array<{ idempotency_key: string; reason: string }> = [];

  const recordIdem = (mut: SyncMutation) =>
    supabase.from("sync_idempotency_keys").insert({
      idempotency_key: mut.idempotency_key,
      device_id: mut.device_id,
      entity_type: mut.entity_type,
      entity_id: mut.entity_id,
      operation: mut.operation,
    });

  for (const mut of body.mutations ?? []) {
    try {
      // 1. Idempotency check: skip already-processed mutations safely.
      const { data: seen } = await supabase
        .from("sync_idempotency_keys")
        .select("idempotency_key")
        .eq("idempotency_key", mut.idempotency_key)
        .maybeSingle();

      if (seen) {
        acceptedKeys.push(mut.idempotency_key);
        continue;
      }

      const p = mut.payload;

      if (mut.entity_type === "product") {
        const { data: existing } = await supabase
          .from("products")
          .select("*")
          .eq("id", mut.entity_id)
          .maybeSingle();

        if (
          existing &&
          !incomingWinsLww(existing.updated_at, existing.device_id, mut.updated_at, mut.device_id)
        ) {
          await supabase.from("sync_conflicts").insert({
            entity_type: "product",
            entity_id: mut.entity_id,
            resolution: "SERVER_WINS_LWW",
            winner_device_id: existing.device_id,
            winner_updated_at: existing.updated_at,
            loser_device_id: mut.device_id,
            loser_updated_at: mut.updated_at,
            incoming_payload: p,
            existing_payload: existing,
          });
          await recordIdem(mut);
          acceptedKeys.push(mut.idempotency_key);
          continue;
        }

        const isDelete = mut.operation === "DELETE" || Boolean(p.deleted_at);
        const { error } = await supabase.from("products").upsert({
          id: mut.entity_id,
          sku: p.sku,
          barcode: p.barcode ?? null,
          name: p.name,
          category: p.category ?? "General",
          hsn_code: p.hsn_code ?? "",
          unit: p.unit ?? "pcs",
          unit_price: p.unit_price,
          purchase_cost: p.purchase_cost ?? 0,
          gst_rate: p.gst_rate ?? 18,
          stock_qty: p.stock_qty ?? 0,
          reorder_level: p.reorder_level ?? 5,
          is_active: isDelete ? 0 : 1,
          version: p.version ?? 1,
          device_id: mut.device_id,
          deleted_at: isDelete ? (p.deleted_at ?? mut.updated_at) : null,
          created_at: p.created_at ?? mut.updated_at,
          updated_at: mut.updated_at,
        });
        if (error) throw error;
      } else if (mut.entity_type === "customer") {
        const { data: existing } = await supabase
          .from("customers")
          .select("*")
          .eq("id", mut.entity_id)
          .maybeSingle();

        if (
          existing &&
          !incomingWinsLww(existing.updated_at, existing.device_id, mut.updated_at, mut.device_id)
        ) {
          await supabase.from("sync_conflicts").insert({
            entity_type: "customer",
            entity_id: mut.entity_id,
            resolution: "SERVER_WINS_LWW",
            winner_device_id: existing.device_id,
            winner_updated_at: existing.updated_at,
            loser_device_id: mut.device_id,
            loser_updated_at: mut.updated_at,
            incoming_payload: p,
            existing_payload: existing,
          });
          await recordIdem(mut);
          acceptedKeys.push(mut.idempotency_key);
          continue;
        }

        const isDelete = mut.operation === "DELETE" || Boolean(p.deleted_at);
        const { error } = await supabase.from("customers").upsert({
          id: mut.entity_id,
          name: p.name,
          phone: p.phone,
          gstin: p.gstin ?? null,
          place_of_supply: p.place_of_supply ?? "27-Maharashtra",
          credit_limit: p.credit_limit ?? 25000,
          outstanding_balance: p.outstanding_balance ?? 0,
          version: p.version ?? 1,
          device_id: mut.device_id,
          deleted_at: isDelete ? (p.deleted_at ?? mut.updated_at) : null,
          created_at: p.created_at ?? mut.updated_at,
          updated_at: mut.updated_at,
        });
        if (error) throw error;
      } else if (mut.entity_type === "credit_ledger_entry") {
        const { error } = await supabase.from("credit_ledger_entries").upsert({
          id: mut.entity_id,
          customer_id: p.customer_id,
          invoice_id: p.invoice_id ?? null,
          entry_type: p.entry_type,
          amount: p.amount,
          balance_after: p.balance_after,
          payment_method: p.payment_method ?? null,
          reference_note: p.reference_note ?? null,
          device_id: mut.device_id,
          created_at: p.created_at ?? mut.updated_at,
          updated_at: mut.updated_at,
        });
        if (error) throw error;
      } else if (mut.entity_type === "invoice") {
        const items = (p.items as Array<Record<string, unknown>>) ?? [];
        const { error: invErr } = await supabase.from("invoices").upsert({
          id: mut.entity_id,
          invoice_number: p.invoice_number,
          customer_id: p.customer_id ?? null,
          customer_name: p.customer_name ?? "Walk-in Customer",
          customer_gstin: p.customer_gstin ?? null,
          customer_phone: p.customer_phone ?? null,
          place_of_supply: p.place_of_supply ?? "27-Maharashtra",
          is_interstate: p.is_interstate ?? 0,
          subtotal: p.subtotal ?? 0,
          cgst_total: p.cgst_total ?? 0,
          sgst_total: p.sgst_total ?? 0,
          igst_total: p.igst_total ?? 0,
          discount_total: p.discount_total ?? 0,
          grand_total: p.grand_total ?? 0,
          payment_method: p.payment_method ?? "CASH",
          status: p.status ?? "PAID",
          device_id: mut.device_id,
          deleted_at: p.deleted_at ?? null,
          created_at: p.created_at ?? mut.updated_at,
          updated_at: mut.updated_at,
        });
        if (invErr) throw invErr;

        if (items.length > 0) {
          const { error: lineErr } = await supabase.from("invoice_items").upsert(items);
          if (lineErr) throw lineErr;
        }
      } else if (mut.entity_type === "purchase_bill") {
        const items = (p.items as Array<Record<string, unknown>>) ?? [];
        const { error: billErr } = await supabase.from("purchase_bills").upsert({
          id: mut.entity_id,
          supplier_name: p.supplier_name,
          bill_number: p.bill_number ?? null,
          bill_date: p.bill_date ?? null,
          status: p.status ?? "COMMITTED",
          total_cost: p.total_cost ?? 0,
          notes: p.notes ?? null,
          device_id: mut.device_id,
          created_at: p.created_at ?? mut.updated_at,
          updated_at: mut.updated_at,
        });
        if (billErr) throw billErr;

        if (items.length > 0) {
          const { error: biErr } = await supabase.from("purchase_bill_items").upsert(items);
          if (biErr) throw biErr;
        }
      } else if (mut.entity_type === "gst_note") {
        const { error } = await supabase.from("gst_notes").upsert({
          id: mut.entity_id,
          note_number: p.note_number,
          note_type: p.note_type,
          invoice_id: p.invoice_id,
          invoice_number: p.invoice_number,
          customer_gstin: p.customer_gstin ?? null,
          place_of_supply: p.place_of_supply,
          is_interstate: p.is_interstate ?? 0,
          reason: p.reason ?? "",
          taxable_value: p.taxable_value,
          gst_rate: p.gst_rate,
          cgst_amount: p.cgst_amount ?? 0,
          sgst_amount: p.sgst_amount ?? 0,
          igst_amount: p.igst_amount ?? 0,
          total_amount: p.total_amount,
          device_id: mut.device_id,
          created_at: p.created_at ?? mut.updated_at,
          updated_at: mut.updated_at,
        });
        if (error) throw error;
      } else if (mut.entity_type === "business_settings") {
        const { error } = await supabase.from("business_settings").upsert({
          id: "default",
          legal_name: p.legal_name,
          trade_name: p.trade_name,
          gstin: p.gstin ?? "",
          state_code: p.state_code ?? "27-Maharashtra",
          address: p.address ?? "",
          phone: p.phone ?? "",
          upi_vpa: p.upi_vpa ?? "",
          upi_payee_name: p.upi_payee_name ?? "",
          device_id: mut.device_id,
          updated_at: mut.updated_at,
        });
        if (error) throw error;
      }

      await recordIdem(mut);
      acceptedKeys.push(mut.idempotency_key);
    } catch (err) {
      rejected.push({
        idempotency_key: mut.idempotency_key,
        reason: err instanceof Error ? err.message : String(err),
      });
    }
  }

  // Pull remote product and customer deltas (including tombstones) since cursor.
  let prodQuery = supabase
    .from("products")
    .select("*")
    .order("updated_at", { ascending: true })
    .limit(500);
  let custQuery = supabase
    .from("customers")
    .select("*")
    .order("updated_at", { ascending: true })
    .limit(500);
  if (body.cursor) {
    prodQuery = prodQuery.gt("updated_at", body.cursor);
    custQuery = custQuery.gt("updated_at", body.cursor);
  }

  const [{ data: remoteProducts, error: pullProdErr }, { data: remoteCustomers, error: pullCustErr }] =
    await Promise.all([prodQuery, custQuery]);

  if (pullProdErr) {
    return NextResponse.json({ error: pullProdErr.message }, { status: 500 });
  }
  if (pullCustErr) {
    return NextResponse.json({ error: pullCustErr.message }, { status: 500 });
  }

  const timestamps = [
    ...(remoteProducts ?? []).map((r) => r.updated_at as string),
    ...(remoteCustomers ?? []).map((r) => r.updated_at as string),
  ].sort();

  const nextCursor =
    timestamps.length > 0
      ? timestamps[timestamps.length - 1]
      : (body.cursor ?? new Date().toISOString());

  return NextResponse.json({
    accepted_keys: acceptedKeys,
    rejected,
    remote_products: remoteProducts ?? [],
    remote_customers: remoteCustomers ?? [],
    next_cursor: nextCursor,
  });
}

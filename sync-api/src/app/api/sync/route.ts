import { createClient } from "@supabase/supabase-js";
import { NextRequest, NextResponse } from "next/server";

interface SyncMutation {
  idempotency_key: string;
  entity_type: "product" | "invoice";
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
    endpoint: "/api/sync",
    methods: ["GET", "POST"],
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

      if (mut.entity_type === "product") {
        const { data: existing } = await supabase
          .from("products")
          .select("*")
          .eq("id", mut.entity_id)
          .maybeSingle();

        if (existing) {
          const wins = incomingWinsLww(
            existing.updated_at,
            existing.device_id,
            mut.updated_at,
            mut.device_id
          );

          if (!wins) {
            await supabase.from("sync_conflicts").insert({
              entity_type: "product",
              entity_id: mut.entity_id,
              resolution: "SERVER_WINS_LWW",
              winner_device_id: existing.device_id,
              winner_updated_at: existing.updated_at,
              loser_device_id: mut.device_id,
              loser_updated_at: mut.updated_at,
              incoming_payload: mut.payload,
              existing_payload: existing,
            });
            await supabase.from("sync_idempotency_keys").insert({
              idempotency_key: mut.idempotency_key,
              device_id: mut.device_id,
              entity_type: mut.entity_type,
              entity_id: mut.entity_id,
              operation: mut.operation,
            });
            acceptedKeys.push(mut.idempotency_key);
            continue;
          }
        }

        const p = mut.payload;
        const isDelete = mut.operation === "DELETE" || Boolean(p.deleted_at);
        const { error: upsertErr } = await supabase.from("products").upsert({
          id: mut.entity_id,
          sku: p.sku,
          barcode: p.barcode ?? null,
          name: p.name,
          category: p.category ?? "General",
          hsn_code: p.hsn_code ?? "",
          unit: p.unit ?? "pcs",
          unit_price: p.unit_price,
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

        if (upsertErr) throw upsertErr;
      } else if (mut.entity_type === "invoice") {
        const inv = mut.payload;
        const items = (inv.items as Array<Record<string, unknown>>) ?? [];
        const { error: invErr } = await supabase.from("invoices").upsert({
          id: mut.entity_id,
          invoice_number: inv.invoice_number,
          customer_name: inv.customer_name ?? "Walk-in Customer",
          customer_gstin: inv.customer_gstin ?? null,
          customer_phone: inv.customer_phone ?? null,
          place_of_supply: inv.place_of_supply ?? "27-Maharashtra",
          is_interstate: inv.is_interstate ?? 0,
          subtotal: inv.subtotal ?? 0,
          cgst_total: inv.cgst_total ?? 0,
          sgst_total: inv.sgst_total ?? 0,
          igst_total: inv.igst_total ?? 0,
          discount_total: inv.discount_total ?? 0,
          grand_total: inv.grand_total ?? 0,
          payment_method: inv.payment_method ?? "CASH",
          status: inv.status ?? "PAID",
          device_id: mut.device_id,
          deleted_at: inv.deleted_at ?? null,
          created_at: inv.created_at ?? mut.updated_at,
          updated_at: mut.updated_at,
        });
        if (invErr) throw invErr;

        if (items.length > 0) {
          const { error: lineErr } = await supabase
            .from("invoice_items")
            .upsert(items);
          if (lineErr) throw lineErr;
        }
      }

      await supabase.from("sync_idempotency_keys").insert({
        idempotency_key: mut.idempotency_key,
        device_id: mut.device_id,
        entity_type: mut.entity_type,
        entity_id: mut.entity_id,
        operation: mut.operation,
      });

      acceptedKeys.push(mut.idempotency_key);
    } catch (err) {
      rejected.push({
        idempotency_key: mut.idempotency_key,
        reason: err instanceof Error ? err.message : String(err),
      });
    }
  }

  // Pull remote product updates (including tombstones) since cursor.
  let pullQuery = supabase
    .from("products")
    .select("*")
    .order("updated_at", { ascending: true })
    .limit(500);
  if (body.cursor) {
    pullQuery = pullQuery.gt("updated_at", body.cursor);
  }
  const { data: remoteProducts, error: pullErr } = await pullQuery;
  if (pullErr) {
    return NextResponse.json({ error: pullErr.message }, { status: 500 });
  }

  const nextCursor =
    remoteProducts && remoteProducts.length > 0
      ? remoteProducts[remoteProducts.length - 1].updated_at
      : (body.cursor ?? new Date().toISOString());

  return NextResponse.json({
    accepted_keys: acceptedKeys,
    rejected,
    remote_products: remoteProducts ?? [],
    next_cursor: nextCursor,
  });
}

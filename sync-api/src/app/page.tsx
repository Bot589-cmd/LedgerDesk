export default function HomePage() {
  const hasSupabaseUrl = Boolean(process.env.SUPABASE_URL);
  const hasServiceKey = Boolean(process.env.SUPABASE_SERVICE_ROLE_KEY);
  const hasSyncToken = Boolean(process.env.LEDGERDESK_SYNC_TOKEN);

  return (
    <main style={{ maxWidth: 680, margin: "64px auto", padding: "0 24px" }}>
      <div
        style={{
          background: "#ffffff",
          border: "1px solid #e2e8f0",
          borderRadius: 12,
          padding: 28,
          boxShadow: "0 1px 3px rgba(15,23,42,0.06)",
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
          <span
            style={{
              display: "inline-block",
              width: 10,
              height: 10,
              borderRadius: "50%",
              background: "#10b981",
            }}
          />
          <h1 style={{ margin: 0, fontSize: 20 }}>LedgerDesk Sync API</h1>
        </div>
        <p style={{ color: "#475569", fontSize: 14, marginTop: 8 }}>
          Offline-first replication endpoint backed by Supabase PostgreSQL with
          idempotency keys, tombstone deletes, and deterministic Last-Write-Wins
          conflict logging.
        </p>

        <div
          style={{
            marginTop: 20,
            padding: "12px 14px",
            background: "#f1f5f9",
            borderRadius: 8,
            fontSize: 13,
            fontFamily: "monospace",
          }}
        >
          <div>
            <strong>POST</strong> /api/sync &nbsp;— push outbox &amp; pull delta
          </div>
          <div style={{ marginTop: 4 }}>
            <strong>GET</strong> &nbsp;/api/sync &nbsp;— health check
          </div>
        </div>

        <h2 style={{ fontSize: 14, marginTop: 24, marginBottom: 8 }}>
          Environment Status
        </h2>
        <ul style={{ listStyle: "none", padding: 0, margin: 0, fontSize: 13 }}>
          <li style={{ padding: "4px 0" }}>
            {hasSupabaseUrl ? "✅" : "⚠️"} <code>SUPABASE_URL</code>
          </li>
          <li style={{ padding: "4px 0" }}>
            {hasServiceKey ? "✅" : "⚠️"} <code>SUPABASE_SERVICE_ROLE_KEY</code>
          </li>
          <li style={{ padding: "4px 0" }}>
            {hasSyncToken ? "✅" : "⚠️"} <code>LEDGERDESK_SYNC_TOKEN</code>
          </li>
        </ul>
      </div>
    </main>
  );
}

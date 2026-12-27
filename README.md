# LedgerDesk

**LedgerDesk** is an offline-first desktop **GST billing and stock ledger** application built with **Tauri v2**, **React**, **TypeScript**, **Tailwind CSS**, and **Rust (`rusqlite`)**, with an optional **Next.js + Supabase PostgreSQL** sync backend.

It is designed for retail counters and small businesses that need fast, reliable billing even when the internet is down — every invoice, tax calculation, and stock deduction runs inside a real **ACID SQLite WAL transaction** in Rust.

---

## Features

- **Barcode / Name Item Search** — Filter by category or scan a barcode / type a SKU or HSN and press `Enter` to add directly to the cart.
- **GST Cart Checkout** — Supports intra-state (**CGST + SGST**) and inter-state (**IGST**) supplies, customer GSTIN/phone, place of supply, line-item discounts, and payment methods (`CASH`, `UPI`, `CARD`, `CREDIT`).
- **Authoritative Rust Billing & Atomic Stock Deduction** — All GST totals are computed in Rust inside a `BEGIN IMMEDIATE` transaction. Conditional stock updates prevent overselling during concurrent writes.
- **Real PDF Invoice Export (A4 & Thermal 80mm)** — Pure-Rust PDF 1.4 generator saves ready-to-print A4 tax invoices and 80mm thermal receipts to `Downloads/LedgerDesk-Invoices/`.
- **Stock Ledger & Tombstone Deletes** — Full product CRUD (add, edit, quick `+10`/`-1` stock adjustments) with soft-delete tombstones (`deleted_at`) so deletions propagate cleanly across devices.
- **Offline Outbox & Deterministic LWW Sync** — Every local change is queued in `sync_outbox` with an `idempotency_key`. Sync pushes batches to PostgreSQL, pulls deltas since the last cursor, resolves conflicts deterministically by **Last-Write-Wins** `(updated_at, device_id)`, and logs divergences in the **LWW Conflict Log**.
- **OS Keyring Security** — Sync API bearer tokens are stored in your OS credential store (Windows Credential Manager / Keychain / Secret Service) via the Rust `keyring` crate — never in SQLite or `localStorage`.
- **Structured Rust Errors & Least-Privilege Capabilities** — Typed `AppError` JSON payloads (`code`, `message`, `details`) and a locked-down Tauri v2 capability allowlist with no raw SQL exposed to the webview.

---

## Tech Stack

| Layer | Technology |
| --- | --- |
| Desktop Shell | Tauri v2 |
| Frontend | React 19, TypeScript, Vite 6, Tailwind CSS v4, Lucide Icons |
| Backend & DB | Rust, `rusqlite` (SQLite bundled, WAL mode, `synchronous = FULL`), `thiserror`, `reqwest`, `keyring` |
| Sync API *(optional)* | Next.js 15 App Router, Supabase PostgreSQL (`@supabase/supabase-js`) |

---

### Platform Setup (Desktop + Android-first)

#### Desktop (Windows / macOS / Linux)
- **Node.js 20+** and **npm**
- **Rust (stable via `rustup`)**
- On Windows: Microsoft C++ Build Tools + WebView2 Runtime.

#### Android (Tauri v2 Mobile)
```powershell
# 1. Install Android SDK, NDK, and Java 17+, and set ANDROID_HOME + NDK_HOME
# 2. Add Rust Android targets
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android

# 3. Initialize Tauri Android project (one-time)
npm run tauri android init

# 4. Run on a connected Android device or emulator
npm run tauri android dev

# 5. Build release APK/AAB
npm run tauri android build
```

When you run `tauri android init`, add these permissions to `src-tauri/gen/android/app/src/main/AndroidManifest.xml`:
```xml
<uses-permission android:name="android.permission.CAMERA" />
<uses-permission android:name="android.permission.BLUETOOTH" />
<uses-permission android:name="android.permission.BLUETOOTH_ADMIN" />
<uses-permission android:name="android.permission.BLUETOOTH_CONNECT" />
<uses-permission android:name="android.permission.BLUETOOTH_SCAN" />
```

### Environment Variables (`sync-api/.env.local`)
| Variable | Purpose |
| --- | --- |
| `SUPABASE_URL` | Your Supabase project URL |
| `SUPABASE_SERVICE_ROLE_KEY` | Service role key used only server-side by `/api/sync` |
| `LEDGERDESK_SYNC_TOKEN` | Long random Bearer token (also stored in the app's OS keyring) |

*(Optional Snap-to-Stock Vision AI key is stored directly in your OS keyring inside **Settings → Sync & Keyring** — never in `.env` inside the frontend, SQLite, or `localStorage`.)*

---

## Quick Start (Desktop App)

From the repository root:

```powershell
# 1. Install frontend dependencies
npm install

# 2. Launch LedgerDesk (compiles Rust backend + starts Vite dev server)
npm run tauri dev
```

On first launch, LedgerDesk automatically creates and migrates `ledgerdesk.db` in your OS app data directory with:
- `PRAGMA journal_mode = WAL`
- `PRAGMA synchronous = FULL`
- `PRAGMA foreign_keys = ON`
- `PRAGMA busy_timeout = 5000`

### Production Build

```powershell
# Build frontend bundle only (typecheck + Vite)
npm run build

# Build native desktop installer
npm run tauri build
```

---

## Optional: Setting Up the Cloud Sync API (`sync-api/`)

LedgerDesk works completely offline out of the box. To replicate products, tombstones, and invoices across devices using Supabase PostgreSQL:

1. **Apply the database schema** in your Supabase SQL Editor:
   Run [`sync-api/supabase/migrations/0001_ledgerdesk_sync.sql`](sync-api/supabase/migrations/0001_ledgerdesk_sync.sql).

2. **Configure environment variables**:
   ```powershell
   cd sync-api
   Copy-Item .env.example .env.local
   ```
   Edit `.env.local`:
   ```env
   SUPABASE_URL=https://YOUR_PROJECT.supabase.co
   SUPABASE_SERVICE_ROLE_KEY=your-service-role-key
   LEDGERDESK_SYNC_TOKEN=your-long-random-bearer-token
   ```

3. **Install and run the sync server**:
   ```powershell
   npm install
   npm run dev
   ```
   - Status page: `http://localhost:3000/`
   - Health check: `GET http://localhost:3000/api/sync`
   - Sync endpoint: `POST http://localhost:3000/api/sync`

4. **Connect the desktop app**:
   Click the **gear icon** (top-right bar) in LedgerDesk to open **Sync & Keyring Security**:
   - Set the endpoint URL to `http://localhost:3000/api/sync` (or your deployed Vercel URL).
   - Paste the exact `LEDGERDESK_SYNC_TOKEN` value and save — it is stored securely in your OS keyring.

---

## How to Use LedgerDesk

### 1. Add Your Products
1. Open the **Stock Ledger** tab.
2. Click **Add Product** and enter the product name, SKU, optional barcode, HSN code, unit price (INR), GST rate (`0%`, `5%`, `12%`, `18%`, `28%`), opening stock, unit, and reorder threshold.
3. Click **Save Product** — the item is committed to SQLite and queued in `sync_outbox`.

### 2. Bill a Customer
1. Switch to the **Billing** tab.
2. Search by name, SKU, or HSN — or scan a barcode and press **Enter** to add the item instantly.
3. Adjust quantities and per-line discounts in **Cart Checkout**.
4. Enter customer details (optional phone/GSTIN), choose **Place of Supply**, and check **Inter-state supply** if **IGST** applies instead of **CGST + SGST**.
5. Pick a payment method (`CASH`, `UPI`, `CARD`, `CREDIT`).
6. Click **GST Preview** to review a draft invoice, or **Issue GST Invoice** to commit atomically (deducting stock and recording the invoice + outbox entry in a single transaction).

### 3. Export Real PDFs
- After issuing an invoice (or by clicking any row in **Recent Invoices** on the **Stock Ledger** tab), click:
  - **80mm PDF** for a thermal receipt PDF
  - **A4 PDF** for a full-page tax invoice PDF
- Files are written to `Downloads/LedgerDesk-Invoices/`.
- Use **Print** to print directly from the invoice preview.

### 4. Manage Stock & Resolve Sync Conflicts
- Use **+10** / **-1** on any row in **Stock Ledger** for atomic stock adjustments.
- Use the **pencil** icon to edit product details, or the **trash** icon to perform a **tombstone soft delete** (propagates on sync).
- Click the **Pending / Synced** badge in the top bar to run a sync cycle with your configured `sync-api` server.
- Inspect queued/failed mutations under **Sync Outbox** and any deterministic Last-Write-Wins resolutions under **LWW Conflict Log**.

---

## Project Structure

```text
LedgerDesk/
├── src/                         # React + TypeScript + Tailwind frontend
│   ├── App.tsx                  # Workspace shell, tabs, sync & modal wiring
│   ├── lib/
│   │   ├── db.ts                # Typed Tauri invoke() client (no mock fallback)
│   │   └── tax.ts               # Draft GST preview & INR formatting helpers
│   ├── types/ledger.ts          # Shared TypeScript interfaces
│   └── components/
│       ├── ProductSearchPanel.tsx
│       ├── CartCheckoutPanel.tsx
│       ├── InvoicePreviewModal.tsx
│       ├── StockLedgerView.tsx
│       ├── ProductFormModal.tsx
│       ├── SyncSettingsModal.tsx
│       └── SyncStatusBadge.tsx
├── src-tauri/                   # Rust backend & Tauri v2 config
│   ├── Cargo.toml
│   ├── tauri.conf.json          # Window config & CSP
│   ├── capabilities/default.json# Least-privilege allowlist
│   └── src/
│       ├── main.rs / lib.rs     # App bootstrap & registered IPC commands
│       ├── db.rs                # SQLite WAL engine, migrations & ACID checkout
│       ├── errors.rs            # Structured AppError enum
│       ├── keyring_store.rs     # OS keyring token storage
│       ├── models.rs            # Serde DTOs
│       ├── pdf.rs               # Pure-Rust A4 & Thermal 80mm PDF writer
│       └── sync.rs              # HTTP outbox push, cursor pull & LWW engine
└── sync-api/                    # Optional Next.js + Supabase sync backend
    ├── next.config.ts
    ├── .env.example
    ├── supabase/migrations/0001_ledgerdesk_sync.sql
    └── src/app/
        ├── layout.tsx / page.tsx
        └── api/sync/route.ts    # GET health check + POST idempotent LWW sync
```

---

## Useful Commands

| Command | Directory | Purpose |
| --- | --- | --- |
| `npm run tauri dev` | `/` | Start desktop app with hot reload |
| `npm run build` | `/` | Typecheck and build Vite frontend bundle |
| `npm run tauri build` | `/` | Build production desktop installer |
| `npm run dev` | `/sync-api` | Run local Next.js sync server on port 3000 |

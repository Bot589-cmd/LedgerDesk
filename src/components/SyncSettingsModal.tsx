import { useState } from "react";
import { KeyRound, ShieldCheck, Trash2, X } from "lucide-react";

interface SyncSettingsModalProps {
  endpointUrl: string;
  tokenConfigured: boolean;
  deviceId: string;
  onSaveEndpoint: (url: string) => void;
  onStoreToken: (token: string) => Promise<void>;
  onDeleteToken: () => Promise<void>;
  onClose: () => void;
}

export function SyncSettingsModal({
  endpointUrl,
  tokenConfigured,
  deviceId,
  onSaveEndpoint,
  onStoreToken,
  onDeleteToken,
  onClose,
}: SyncSettingsModalProps) {
  const [url, setUrl] = useState(endpointUrl);
  const [token, setToken] = useState("");
  const [saving, setSaving] = useState(false);

  async function handleSave(e: React.FormEvent) {
    e.preventDefault();
    setSaving(true);
    try {
      onSaveEndpoint(url.trim());
      if (token.trim()) {
        await onStoreToken(token.trim());
        setToken("");
      }
      onClose();
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4">
      <div className="w-full max-w-md rounded-xl border border-slate-200 bg-white shadow-2xl overflow-hidden">
        <div className="flex items-center justify-between border-b border-slate-100 px-5 py-3.5 bg-slate-50">
          <h3 className="text-sm font-semibold text-slate-900 flex items-center gap-2">
            <ShieldCheck className="h-4 w-4 text-indigo-600" />
            Sync & Keyring Security
          </h3>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-slate-500 hover:bg-slate-200 cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSave} className="p-5 space-y-4 text-xs">
          <div className="rounded-lg bg-slate-50 border border-slate-200 p-3 flex items-center justify-between">
            <span className="text-slate-600">Local Device ID</span>
            <span className="font-mono font-semibold text-slate-900">{deviceId || "—"}</span>
          </div>

          <div className="space-y-1">
            <label className="font-semibold text-slate-700">
              Next.js / Supabase Sync Endpoint
            </label>
            <input
              type="url"
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              placeholder="https://your-app.vercel.app/api/sync"
              className="w-full rounded-lg border border-slate-200 px-3 py-2 text-xs focus:border-indigo-500 focus:outline-none"
            />
          </div>

          <div className="space-y-1.5">
            <div className="flex items-center justify-between">
              <label className="font-semibold text-slate-700 flex items-center gap-1.5">
                <KeyRound className="h-3.5 w-3.5 text-indigo-600" />
                API Bearer Token (OS Keyring)
              </label>
              <span
                className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                  tokenConfigured
                    ? "bg-emerald-50 text-emerald-700 border border-emerald-200"
                    : "bg-amber-50 text-amber-800 border border-amber-200"
                }`}
              >
                {tokenConfigured ? "Stored securely" : "Not set"}
              </span>
            </div>
            <input
              type="password"
              value={token}
              onChange={(e) => setToken(e.target.value)}
              placeholder={
                tokenConfigured ? "Enter new token to replace" : "Paste LEDGERDESK_SYNC_TOKEN"
              }
              className="w-full rounded-lg border border-slate-200 px-3 py-2 text-xs focus:border-indigo-500 focus:outline-none"
            />
            <p className="text-[11px] text-slate-500">
              Stored in Windows Credential Manager via Rust <code className="font-mono">keyring</code> — never written to SQLite or localStorage.
            </p>
          </div>

          <div className="flex items-center justify-between pt-2">
            {tokenConfigured ? (
              <button
                type="button"
                onClick={async () => {
                  await onDeleteToken();
                }}
                className="inline-flex items-center gap-1 text-rose-600 hover:text-rose-700 font-medium cursor-pointer"
              >
                <Trash2 className="h-3.5 w-3.5" />
                Remove Token
              </button>
            ) : (
              <span />
            )}
            <div className="flex gap-2">
              <button
                type="button"
                onClick={onClose}
                className="rounded-lg border border-slate-200 px-3 py-2 font-semibold text-slate-600 hover:bg-slate-100 cursor-pointer"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={saving}
                className="rounded-lg bg-indigo-600 px-4 py-2 font-semibold text-white hover:bg-indigo-700 disabled:opacity-50 cursor-pointer"
              >
                {saving ? "Saving..." : "Save Settings"}
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
}

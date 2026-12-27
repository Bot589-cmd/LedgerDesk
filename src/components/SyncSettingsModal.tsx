import { useState } from "react";
import { Building2, KeyRound, Printer, ShieldCheck, Trash2, X } from "lucide-react";
import type {
  BusinessSettings,
  PrinterProfile,
  UpsertBusinessSettingsInput,
} from "../types/ledger";

interface SyncSettingsModalProps {
  endpointUrl: string;
  tokenConfigured: boolean;
  aiKeyConfigured: boolean;
  deviceId: string;
  businessSettings: BusinessSettings;
  printers: PrinterProfile[];
  onSaveEndpoint: (url: string) => void;
  onStoreToken: (token: string) => Promise<void>;
  onDeleteToken: () => Promise<void>;
  onStoreAiKey: (key: string) => Promise<void>;
  onDeleteAiKey: () => Promise<void>;
  onSaveBusiness: (input: UpsertBusinessSettingsInput) => Promise<void>;
  onSavePrinter: (input: {
    name: string;
    transport: "web_bt" | "raw_tcp" | "bluetooth_spp";
    address: string;
    paper_width_mm: 58 | 80;
    is_default: boolean;
  }) => Promise<void>;
  onDeletePrinter: (id: string) => Promise<void>;
  onClose: () => void;
}

type SettingsTab = "security" | "business" | "printers";

export function SyncSettingsModal({
  endpointUrl,
  tokenConfigured,
  aiKeyConfigured,
  deviceId,
  businessSettings,
  printers,
  onSaveEndpoint,
  onStoreToken,
  onDeleteToken,
  onStoreAiKey,
  onDeleteAiKey,
  onSaveBusiness,
  onSavePrinter,
  onDeletePrinter,
  onClose,
}: SyncSettingsModalProps) {
  const [tab, setTab] = useState<SettingsTab>("security");
  const [url, setUrl] = useState(endpointUrl);
  const [token, setToken] = useState("");
  const [aiKey, setAiKey] = useState("");

  const [biz, setBiz] = useState<UpsertBusinessSettingsInput>({
    legal_name: businessSettings.legal_name,
    trade_name: businessSettings.trade_name,
    gstin: businessSettings.gstin,
    state_code: businessSettings.state_code,
    address: businessSettings.address,
    phone: businessSettings.phone,
    upi_vpa: businessSettings.upi_vpa,
    upi_payee_name: businessSettings.upi_payee_name,
  });

  const [pName, setPName] = useState("");
  const [pTransport, setPTransport] = useState<"web_bt" | "raw_tcp" | "bluetooth_spp">("web_bt");
  const [pAddress, setPAddress] = useState("");
  const [pWidth, setPWidth] = useState<58 | 80>(80);

  async function handleSaveSecurity(e: React.FormEvent) {
    e.preventDefault();
    onSaveEndpoint(url.trim());
    if (token.trim()) {
      await onStoreToken(token.trim());
      setToken("");
    }
    if (aiKey.trim()) {
      await onStoreAiKey(aiKey.trim());
      setAiKey("");
    }
  }

  async function handleSaveBiz(e: React.FormEvent) {
    e.preventDefault();
    await onSaveBusiness(biz);
  }

  async function handleAddPrinter(e: React.FormEvent) {
    e.preventDefault();
    if (!pName.trim()) return;
    await onSavePrinter({
      name: pName.trim(),
      transport: pTransport,
      address: pAddress.trim(),
      paper_width_mm: pWidth,
      is_default: printers.length === 0,
    });
    setPName("");
    setPAddress("");
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4">
      <div className="w-full max-w-lg rounded-xl border border-slate-200 bg-white shadow-2xl overflow-hidden max-h-[90vh] flex flex-col">
        <div className="flex items-center justify-between border-b border-slate-100 px-5 py-3.5 bg-slate-50">
          <h3 className="text-sm font-semibold text-slate-900 flex items-center gap-2">
            <ShieldCheck className="h-4 w-4 text-indigo-600" />
            LedgerDesk Settings
          </h3>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-slate-500 hover:bg-slate-200 cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex border-b border-slate-200 px-4 pt-2 gap-2 text-xs">
          {(
            [
              ["security", "Sync & Keyring", KeyRound],
              ["business", "Business & UPI", Building2],
              ["printers", "Thermal Printers", Printer],
            ] as const
          ).map(([id, label, Icon]) => (
            <button
              key={id}
              type="button"
              onClick={() => setTab(id)}
              className={`inline-flex items-center gap-1.5 px-3 py-2 border-b-2 font-semibold cursor-pointer ${
                tab === id
                  ? "border-indigo-600 text-indigo-700"
                  : "border-transparent text-slate-500 hover:text-slate-800"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {label}
            </button>
          ))}
        </div>

        <div className="p-5 overflow-y-auto text-xs space-y-4">
          {tab === "security" && (
            <form onSubmit={handleSaveSecurity} className="space-y-4">
              <div className="rounded-lg bg-slate-50 border border-slate-200 p-3 flex items-center justify-between">
                <span className="text-slate-600">Local Device ID</span>
                <span className="font-mono font-semibold text-slate-900">
                  {deviceId || "—"}
                </span>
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
                  className="w-full rounded-lg border border-slate-200 px-3 py-2"
                />
              </div>

              <div className="space-y-1">
                <div className="flex items-center justify-between">
                  <label className="font-semibold text-slate-700">
                    Sync API Bearer Token (OS Keyring)
                  </label>
                  <span
                    className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                      tokenConfigured
                        ? "bg-emerald-50 text-emerald-700 border border-emerald-200"
                        : "bg-amber-50 text-amber-800 border border-amber-200"
                    }`}
                  >
                    {tokenConfigured ? "Stored" : "Not set"}
                  </span>
                </div>
                <input
                  type="password"
                  value={token}
                  onChange={(e) => setToken(e.target.value)}
                  placeholder="Paste LEDGERDESK_SYNC_TOKEN"
                  className="w-full rounded-lg border border-slate-200 px-3 py-2"
                />
                {tokenConfigured && (
                  <button
                    type="button"
                    onClick={onDeleteToken}
                    className="text-[11px] text-rose-600 hover:underline cursor-pointer"
                  >
                    Remove sync token from keyring
                  </button>
                )}
              </div>

              <div className="space-y-1">
                <div className="flex items-center justify-between">
                  <label className="font-semibold text-slate-700">
                    Snap-to-Stock Vision AI Key (OS Keyring)
                  </label>
                  <span
                    className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                      aiKeyConfigured
                        ? "bg-emerald-50 text-emerald-700 border border-emerald-200"
                        : "bg-slate-100 text-slate-600"
                    }`}
                  >
                    {aiKeyConfigured ? "Stored" : "Optional"}
                  </span>
                </div>
                <input
                  type="password"
                  value={aiKey}
                  onChange={(e) => setAiKey(e.target.value)}
                  placeholder="OpenAI-compatible Vision API key"
                  className="w-full rounded-lg border border-slate-200 px-3 py-2"
                />
                {aiKeyConfigured && (
                  <button
                    type="button"
                    onClick={onDeleteAiKey}
                    className="text-[11px] text-rose-600 hover:underline cursor-pointer"
                  >
                    Remove AI key from keyring
                  </button>
                )}
              </div>

              <button
                type="submit"
                className="w-full rounded-lg bg-indigo-600 py-2 font-semibold text-white hover:bg-indigo-700 cursor-pointer"
              >
                Save Security Settings
              </button>
            </form>
          )}

          {tab === "business" && (
            <form onSubmit={handleSaveBiz} className="grid grid-cols-2 gap-3">
              <div className="col-span-2">
                <label className="font-semibold text-slate-700">Legal Business Name *</label>
                <input
                  required
                  value={biz.legal_name}
                  onChange={(e) => setBiz({ ...biz, legal_name: e.target.value })}
                  className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2"
                />
              </div>
              <div>
                <label className="font-semibold text-slate-700">GSTIN (15 chars)</label>
                <input
                  value={biz.gstin}
                  onChange={(e) => setBiz({ ...biz, gstin: e.target.value.toUpperCase() })}
                  maxLength={15}
                  placeholder="27AABCL1234F1Z5"
                  className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2 font-mono"
                />
              </div>
              <div>
                <label className="font-semibold text-slate-700">State Code</label>
                <input
                  value={biz.state_code}
                  onChange={(e) => setBiz({ ...biz, state_code: e.target.value })}
                  placeholder="27-Maharashtra"
                  className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2"
                />
              </div>
              <div className="col-span-2">
                <label className="font-semibold text-slate-700">Address</label>
                <input
                  value={biz.address}
                  onChange={(e) => setBiz({ ...biz, address: e.target.value })}
                  className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2"
                />
              </div>
              <div>
                <label className="font-semibold text-slate-700">UPI VPA (for Udhaar QR)</label>
                <input
                  value={biz.upi_vpa}
                  onChange={(e) => setBiz({ ...biz, upi_vpa: e.target.value })}
                  placeholder="mystore@okaxis"
                  className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2 font-mono"
                />
              </div>
              <div>
                <label className="font-semibold text-slate-700">UPI Payee Name</label>
                <input
                  value={biz.upi_payee_name}
                  onChange={(e) => setBiz({ ...biz, upi_payee_name: e.target.value })}
                  className="mt-1 w-full rounded-lg border border-slate-200 px-3 py-2"
                />
              </div>
              <button
                type="submit"
                className="col-span-2 rounded-lg bg-indigo-600 py-2 font-semibold text-white hover:bg-indigo-700 cursor-pointer"
              >
                Save Business Profile
              </button>
            </form>
          )}

          {tab === "printers" && (
            <div className="space-y-4">
              <form onSubmit={handleAddPrinter} className="grid grid-cols-2 gap-2.5">
                <input
                  required
                  value={pName}
                  onChange={(e) => setPName(e.target.value)}
                  placeholder="Printer Name (e.g. Counter 80mm)"
                  className="col-span-2 rounded-lg border border-slate-200 px-3 py-2"
                />
                <select
                  value={pTransport}
                  onChange={(e) =>
                    setPTransport(e.target.value as "web_bt" | "raw_tcp" | "bluetooth_spp")
                  }
                  className="rounded-lg border border-slate-200 px-2.5 py-2"
                >
                  <option value="web_bt">Bluetooth BLE (Web Bluetooth)</option>
                  <option value="raw_tcp">Network Raw TCP (port 9100)</option>
                  <option value="bluetooth_spp">Android Bluetooth SPP</option>
                </select>
                <select
                  value={pWidth}
                  onChange={(e) => setPWidth(Number(e.target.value) as 58 | 80)}
                  className="rounded-lg border border-slate-200 px-2.5 py-2"
                >
                  <option value={80}>80mm (48 cols)</option>
                  <option value={58}>58mm (32 cols)</option>
                </select>
                <input
                  value={pAddress}
                  onChange={(e) => setPAddress(e.target.value)}
                  placeholder={pTransport === "raw_tcp" ? "192.168.1.100:9100" : "Device MAC / Name (optional)"}
                  className="col-span-2 rounded-lg border border-slate-200 px-3 py-2 font-mono"
                />
                <button
                  type="submit"
                  className="col-span-2 rounded-lg bg-indigo-600 py-2 font-semibold text-white hover:bg-indigo-700 cursor-pointer"
                >
                  Save Printer Profile
                </button>
              </form>

              <div className="divide-y divide-slate-100 rounded-lg border border-slate-200">
                {printers.length === 0 ? (
                  <p className="p-4 text-center text-slate-400">No saved printer profiles.</p>
                ) : (
                  printers.map((p) => (
                    <div key={p.id} className="flex items-center justify-between p-3">
                      <div>
                        <p className="font-semibold text-slate-900">
                          {p.name} {p.is_default === 1 && <span className="text-[10px] text-indigo-600">(Default)</span>}
                        </p>
                        <p className="text-[10px] text-slate-500 font-mono">
                          {p.transport} · {p.paper_width_mm}mm · {p.address || "pair on print"}
                        </p>
                      </div>
                      <button
                        type="button"
                        onClick={() => onDeletePrinter(p.id)}
                        className="text-rose-600 hover:bg-rose-50 p-1 rounded cursor-pointer"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  ))
                )}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

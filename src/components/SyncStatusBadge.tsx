import { CheckCircle2, CloudOff, Database, RefreshCw, Settings2 } from "lucide-react";
import type { DbStatus } from "../types/ledger";

interface SyncStatusBadgeProps {
  dbStatus: DbStatus;
  pendingCount: number;
  conflictCount: number;
  isOnline: boolean;
  isSyncing: boolean;
  onSyncNow: () => void;
  onOpenSettings: () => void;
}

export function SyncStatusBadge({
  dbStatus,
  pendingCount,
  conflictCount,
  isOnline,
  isSyncing,
  onSyncNow,
  onOpenSettings,
}: SyncStatusBadgeProps) {
  return (
    <div className="flex items-center gap-2">
      <div
        className="hidden md:flex items-center gap-1.5 rounded-full border border-slate-200 bg-slate-100/80 px-2.5 py-1 text-xs font-medium text-slate-600"
        title={`SQLite path: ${dbStatus.db_path} | sync=${dbStatus.synchronous_mode} | fk=${dbStatus.foreign_keys}`}
      >
        <Database className="h-3.5 w-3.5 text-indigo-600" />
        <span>WAL</span>
        <span className="rounded bg-indigo-100 px-1.5 py-0.5 text-[10px] font-semibold tracking-wide text-indigo-700">
          {dbStatus.synchronous_mode || "INIT"}
        </span>
      </div>

      {conflictCount > 0 && (
        <span className="hidden sm:inline-flex rounded-full border border-rose-200 bg-rose-50 px-2.5 py-1 text-xs font-semibold text-rose-700">
          {conflictCount} Conflict{conflictCount === 1 ? "" : "s"}
        </span>
      )}

      <button
        type="button"
        onClick={onSyncNow}
        disabled={isSyncing}
        className={`flex items-center gap-1.5 rounded-full border px-3 py-1 text-xs font-medium transition cursor-pointer ${
          !isOnline
            ? "border-amber-200 bg-amber-50 text-amber-800"
            : pendingCount > 0
              ? "border-amber-300 bg-amber-50 text-amber-900 hover:bg-amber-100"
              : "border-emerald-200 bg-emerald-50 text-emerald-800 hover:bg-emerald-100"
        }`}
        title="Push pending sync_outbox mutations and pull LWW updates"
      >
        {!isOnline ? (
          <CloudOff className="h-3.5 w-3.5" />
        ) : isSyncing ? (
          <RefreshCw className="h-3.5 w-3.5 animate-spin" />
        ) : (
          <CheckCircle2 className="h-3.5 w-3.5" />
        )}
        <span>
          {!isOnline
            ? "Offline"
            : isSyncing
              ? "Syncing..."
              : pendingCount > 0
                ? `${pendingCount} Pending`
                : "Synced"}
        </span>
      </button>

      <button
        type="button"
        onClick={onOpenSettings}
        className="rounded-full border border-slate-200 bg-white p-1.5 text-slate-600 hover:bg-slate-100 hover:text-slate-900 cursor-pointer"
        title="Sync endpoint & OS keyring token settings"
      >
        <Settings2 className="h-3.5 w-3.5" />
      </button>
    </div>
  );
}

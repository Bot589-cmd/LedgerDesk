import { useEffect, useRef, useState } from "react";
import { BrowserMultiFormatReader, type IScannerControls } from "@zxing/browser";
import { Camera, Volume2, VolumeX, X } from "lucide-react";

interface BarcodeScannerModalProps {
  onScan: (code: string) => void;
  onClose: () => void;
}

function playBeep() {
  try {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    const ctx = new AudioCtx();
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = "sine";
    osc.frequency.value = 1480;
    gain.gain.value = 0.08;
    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + 0.08);
  } catch {
    // AudioContext blocked or unsupported
  }
}

export function BarcodeScannerModal({ onScan, onClose }: BarcodeScannerModalProps) {
  const videoRef = useRef<HTMLVideoElement>(null);
  const lastScanRef = useRef<{ code: string; at: number }>({ code: "", at: 0 });
  const [soundEnabled, setSoundEnabled] = useState(true);
  const [lastCode, setLastCode] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    let controls: IScannerControls | null = null;
    const reader = new BrowserMultiFormatReader();

    reader
      .decodeFromConstraints(
        { video: { facingMode: { ideal: "environment" } } },
        videoRef.current!,
        (result) => {
          if (!active || !result) return;
          const code = result.getText().trim();
          if (!code) return;

          const now = Date.now();
          // 1.5s debounce per same barcode so rapid scans don't flood the cart.
          if (lastScanRef.current.code === code && now - lastScanRef.current.at < 1500) {
            return;
          }
          lastScanRef.current = { code, at: now };
          setLastCode(code);

          if (soundEnabled) playBeep();
          if (typeof navigator !== "undefined" && navigator.vibrate) {
            navigator.vibrate(60);
          }
          onScan(code);
        }
      )
      .then((ctrl) => {
        if (!active) {
          ctrl.stop();
          return;
        }
        controls = ctrl;
      })
      .catch((err) => {
        if (!active) return;
        setError(
          err instanceof Error
            ? err.message
            : "Camera access denied or no camera detected."
        );
      });

    return () => {
      active = false;
      controls?.stop();
    };
  }, [onScan, soundEnabled]);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/80 p-4">
      <div className="w-full max-w-md overflow-hidden rounded-2xl bg-slate-950 text-white shadow-2xl border border-slate-800">
        <div className="flex items-center justify-between px-4 py-3 border-b border-slate-800">
          <div className="flex items-center gap-2 text-sm font-semibold">
            <Camera className="h-4 w-4 text-emerald-400" />
            Continuous Barcode Scanner
          </div>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => setSoundEnabled((v) => !v)}
              className="rounded-lg p-1.5 text-slate-300 hover:bg-slate-800 cursor-pointer"
              title="Toggle scan beep"
            >
              {soundEnabled ? <Volume2 className="h-4 w-4" /> : <VolumeX className="h-4 w-4" />}
            </button>
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg p-1.5 text-slate-300 hover:bg-slate-800 cursor-pointer"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        <div className="relative aspect-[4/3] bg-black overflow-hidden">
          <video
            ref={videoRef}
            className="h-full w-full object-cover"
            playsInline
            muted
          />
          <div className="pointer-events-none absolute inset-0 flex items-center justify-center">
            <div className="h-32 w-64 rounded-xl border-2 border-emerald-400/80 shadow-[0_0_0_9999px_rgba(0,0,0,0.35)]" />
          </div>
          {error && (
            <div className="absolute inset-0 flex items-center justify-center bg-slate-950/90 p-6 text-center text-xs text-rose-300">
              {error}
            </div>
          )}
        </div>

        <div className="flex items-center justify-between px-4 py-3 text-xs text-slate-300">
          <span>
            {lastCode ? (
              <>
                Last scan: <strong className="font-mono text-emerald-400">{lastCode}</strong>
              </>
            ) : (
              "Aim camera at barcode (1.5s debounce active)"
            )}
          </span>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg bg-slate-800 px-3 py-1.5 font-semibold text-white hover:bg-slate-700 cursor-pointer"
          >
            Done
          </button>
        </div>
      </div>
    </div>
  );
}

import React from 'react';
import { AlertTriangle, CheckCircle2, ExternalLink, X } from 'lucide-react';
import { AlertWithDevice, formatTime, getCategoryMeta } from '../lib/api';

interface ToastProps {
  toasts: AlertWithDevice[];
  onDismiss: (id: number) => void;
  onOpenDevice: (deviceId: number, alertId: number) => void;
  onWhitelist: (domain: string, alertId: number) => void;
}

export function playAlertSound() {
  try {
    const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;
    const ctx = new AudioCtx();
    const now = ctx.currentTime;
    [0, 0.18].forEach((offset) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(880, now + offset);
      gain.gain.setValueAtTime(0.08, now + offset);
      gain.gain.exponentialRampToValueAtTime(0.001, now + offset + 0.14);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now + offset);
      osc.stop(now + offset + 0.15);
    });
  } catch {
    // Abaikan jika browser membatasi AudioContext sebelum interaksi pengguna
  }
}

export const ToastContainer: React.FC<ToastProps> = ({
  toasts,
  onDismiss,
  onOpenDevice,
  onWhitelist,
}) => {
  if (toasts.length === 0) return null;

  return (
    <div className="fixed bottom-4 right-4 z-50 flex w-full max-w-sm flex-col gap-3 px-4 sm:px-0">
      {toasts.map((alert) => {
        const isDanger =
          alert.alert_type === 'category' &&
          ['pornografi', 'judi_online', 'malware_phishing'].includes(alert.category);
        const meta = getCategoryMeta(alert.category);
        const deviceLabel = alert.device_name || 'Belum diberi nama';

        return (
          <div
            key={alert.id}
            role="alert"
            className={`animate-slide-in rounded-xl border p-4 shadow-2xl backdrop-blur-md ${
              isDanger
                ? 'border-red-500/70 bg-red-950/95 text-red-50 shadow-red-950/60'
                : 'border-amber-500/60 bg-slate-900/95 text-slate-100'
            }`}
          >
            <div className="flex items-start justify-between gap-2">
              <div className="flex items-center gap-2">
                <span
                  className={`flex h-8 w-8 shrink-0 items-center justify-center rounded-lg ${
                    isDanger ? 'bg-red-500/30 text-red-200' : 'bg-amber-500/20 text-amber-300'
                  }`}
                >
                  <AlertTriangle className="h-4 w-4" />
                </span>
                <div>
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="text-xs font-bold uppercase tracking-wide">
                      {alert.alert_type === 'category' ? meta.label : 'Peringatan Sistem'}
                    </span>
                    {alert.category_source === 'keyword' && (
                      <span className="rounded bg-amber-500/30 px-1.5 py-0.5 text-[10px] font-semibold text-amber-200">
                        Dugaan
                      </span>
                    )}
                    {alert.hit_count > 1 && (
                      <span className="rounded bg-white/15 px-1.5 py-0.5 text-[10px] font-semibold">
                        {alert.hit_count}x
                      </span>
                    )}
                  </div>
                  <p className="text-xs opacity-80">{formatTime(alert.updated_at)}</p>
                </div>
              </div>
              <button
                onClick={() => onDismiss(alert.id)}
                aria-label="Tutup notifikasi"
                className="rounded p-1 opacity-70 transition hover:bg-white/10 hover:opacity-100"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="mt-2.5 text-sm leading-snug">
              {alert.alert_type === 'category' ? (
                <>
                  <span className="font-semibold">{deviceLabel}</span>{' '}
                  <span className="opacity-80">({alert.device_ip || '-'})</span> membuka{' '}
                  <code className="rounded bg-black/30 px-1.5 py-0.5 text-xs font-mono">
                    {alert.domain}
                  </code>
                </>
              ) : (
                <p>{alert.message}</p>
              )}
            </div>

            <div className="mt-3 flex flex-wrap gap-2">
              {alert.device_id && (
                <button
                  onClick={() => onOpenDevice(alert.device_id!, alert.id)}
                  className="inline-flex items-center gap-1 rounded-lg bg-white/15 px-2.5 py-1 text-xs font-medium transition hover:bg-white/25"
                >
                  <ExternalLink className="h-3 w-3" />
                  Detail Perangkat
                </button>
              )}
              {alert.alert_type === 'category' && alert.domain && (
                <button
                  onClick={() => onWhitelist(alert.domain, alert.id)}
                  className="inline-flex items-center gap-1 rounded-lg bg-emerald-500/20 px-2.5 py-1 text-xs font-medium text-emerald-200 transition hover:bg-emerald-500/35"
                >
                  <CheckCircle2 className="h-3 w-3" />
                  Tandai Aman
                </button>
              )}
            </div>
          </div>
        );
      })}
    </div>
  );
};

import React, { useEffect, useRef } from 'react';
import { AlertTriangle, CheckCircle2, ExternalLink, X } from 'lucide-react';
import { AlertWithDevice, formatTime, getCategoryMeta } from '../lib/api';

const TOAST_AUTO_DISMISS_MS = 3000;

interface ToastProps {
  toasts: AlertWithDevice[];
  onDismiss: (id: number) => void;
  onOpenDevice: (deviceId: number, alertId: number) => void;
  onWhitelist: (domain: string, alertId: number) => void;
}

export function playAlertSound() {
  try {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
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

interface ToastItemProps {
  alert: AlertWithDevice;
  onDismiss: (id: number) => void;
  onOpenDevice: (deviceId: number, alertId: number) => void;
  onWhitelist: (domain: string, alertId: number) => void;
}

const ToastItem: React.FC<ToastItemProps> = ({
  alert,
  onDismiss,
  onOpenDevice,
  onWhitelist,
}) => {
  const onDismissRef = useRef(onDismiss);
  onDismissRef.current = onDismiss;

  useEffect(() => {
    const timer = window.setTimeout(() => {
      onDismissRef.current(alert.id);
    }, TOAST_AUTO_DISMISS_MS);
    return () => window.clearTimeout(timer);
  }, [alert.id, alert.updated_at, alert.hit_count]);

  const isDanger =
    alert.alert_type === 'category' &&
    ['pornografi', 'judi_online', 'malware_phishing'].includes(alert.category);
  const meta = getCategoryMeta(alert.category);
  const deviceLabel = alert.device_name || 'Belum diberi nama';

  return (
    <div
      role="alert"
      className={`animate-slide-in rounded-md border border-l-4 p-3.5 shadow-lg ${
        isDanger
          ? 'border-[#ff8182] border-l-[#cf222e] bg-[#ffebe9] text-[#1f2328]'
          : 'border-[#d4a72c] border-l-[#9a6700] bg-[#fff8c5] text-[#1f2328]'
      }`}
    >
      <div className="flex items-start justify-between gap-2">
        <div className="flex items-center gap-2">
          <AlertTriangle
            className={`h-4 w-4 shrink-0 ${
              isDanger ? 'text-[#cf222e]' : 'text-[#9a6700]'
            }`}
          />
          <div>
            <div className="flex flex-wrap items-center gap-1.5">
              <span
                className={`text-xs font-bold uppercase tracking-wide ${
                  isDanger ? 'text-[#cf222e]' : 'text-[#9a6700]'
                }`}
              >
                {alert.alert_type === 'category' ? meta.label : 'Peringatan Sistem'}
              </span>
              {alert.category_source === 'keyword' && (
                <span className="rounded-full border border-[#d4a72c66] bg-white px-1.5 py-0.5 text-[10px] font-semibold text-[#9a6700]">
                  Dugaan
                </span>
              )}
              {alert.hit_count > 1 && (
                <span className="rounded-full bg-white px-1.5 py-0.5 font-mono text-[10px] font-semibold text-[#1f2328]">
                  {alert.hit_count}x
                </span>
              )}
            </div>
            <p className="font-mono text-[11px] text-[#59636e]">
              {formatTime(alert.updated_at)}
            </p>
          </div>
        </div>
        <button
          onClick={() => onDismiss(alert.id)}
          aria-label="Tutup notifikasi"
          className="rounded-md p-1 text-[#59636e] transition hover:bg-black/5 hover:text-[#1f2328]"
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      <div className="mt-2 text-xs leading-relaxed text-[#1f2328]">
        {alert.alert_type === 'category' ? (
          <>
            <strong className="font-semibold">{deviceLabel}</strong>{' '}
            <span className="text-[#59636e]">({alert.device_ip || '-'})</span> membuka{' '}
            <code className="rounded border border-black/10 bg-white px-1.5 py-0.5 font-mono text-[11px]">
              {alert.domain}
            </code>
          </>
        ) : (
          <p>{alert.message}</p>
        )}
      </div>

      <div className="mt-2.5 flex flex-wrap gap-1.5">
        {alert.device_id && (
          <button
            onClick={() => onOpenDevice(alert.device_id!, alert.id)}
            className="inline-flex items-center gap-1 rounded-md border border-[#d0d7de] bg-white px-2 py-1 text-xs font-medium text-[#1f2328] hover:bg-[#f6f8fa]"
          >
            <ExternalLink className="h-3 w-3 text-[#59636e]" />
            Detail Perangkat
          </button>
        )}
        {alert.alert_type === 'category' && alert.domain && (
          <button
            onClick={() => onWhitelist(alert.domain, alert.id)}
            className="inline-flex items-center gap-1 rounded-md border border-[#4ac26b66] bg-[#dafbe1] px-2 py-1 text-xs font-medium text-[#116329] hover:bg-[#aceebb]"
          >
            <CheckCircle2 className="h-3 w-3" />
            Tandai Aman
          </button>
        )}
      </div>
    </div>
  );
};

export const ToastContainer: React.FC<ToastProps> = ({
  toasts,
  onDismiss,
  onOpenDevice,
  onWhitelist,
}) => {
  if (toasts.length === 0) return null;

  return (
    <div className="fixed bottom-4 right-4 z-50 flex w-full max-w-sm flex-col gap-2.5 px-4 sm:px-0">
      {toasts.map((alert) => (
        <ToastItem
          key={alert.id}
          alert={alert}
          onDismiss={onDismiss}
          onOpenDevice={onOpenDevice}
          onWhitelist={onWhitelist}
        />
      ))}
    </div>
  );
};

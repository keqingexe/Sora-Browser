import React, { useMemo, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import { Check, Copy, Cpu, ShieldAlert, Usb, X } from 'lucide-react';
import type { HidChooserOpenHostEvent, NativeHidDeviceRecord } from '../ipc/soraBridge';

interface HidChooserPopoverProps {
  request: HidChooserOpenHostEvent | null;
  onSelect: (requestId: string, deviceId: string) => void;
  onCancel: (requestId: string) => void;
}

function formatHex4(num: number): string {
  return '0x' + (num & 0xffff).toString(16).toUpperCase().padStart(4, '0');
}

function deviceMatchesFilters(
  dev: NativeHidDeviceRecord,
  filters: Array<{ vendorId?: number; productId?: number; usagePage?: number; usage?: number }>
): boolean {
  if (!filters || filters.length === 0) return true;
  return filters.some((f) => {
    if (typeof f.vendorId === 'number' && dev.vendorId !== f.vendorId) return false;
    if (typeof f.productId === 'number' && dev.productId !== f.productId) return false;
    if (typeof f.usagePage === 'number') {
      const hasUp = (dev.collections || []).some(
        (c) =>
          c.usagePage === f.usagePage &&
          (typeof f.usage !== 'number' || c.usage === f.usage)
      );
      if (!hasUp) return false;
    }
    return true;
  });
}

export const HidChooserPopover: React.FC<HidChooserPopoverProps> = ({
  request,
  onSelect,
  onCancel,
}) => {
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [showAll, setShowAll] = useState(false);
  const [copiedCmd, setCopiedCmd] = useState<string | null>(null);

  const visibleDevices = useMemo(() => {
    if (!request) return [];
    const all = request.devices || [];
    if (showAll || !request.filters || request.filters.length === 0) return all;
    const matched = all.filter((d) => deviceMatchesFilters(d, request.filters));
    return matched.length > 0 ? matched : all;
  }, [request, showAll]);

  const effectiveSelectedId =
    selectedId && visibleDevices.some((d) => d.id === selectedId)
      ? selectedId
      : visibleDevices[0]?.id ?? null;

  const selectedDevice = visibleDevices.find((d) => d.id === effectiveSelectedId) ?? null;

  return (
    <AnimatePresence>
      {request && (
        <>
          <motion.div
            key="hid-backdrop"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onClick={() => onCancel(request.requestId)}
            className="fixed inset-0 z-40 bg-black/35"
          />

          <motion.div
            key="hid-popover"
            initial={{ opacity: 0, y: -10, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -8, scale: 0.96 }}
            transition={{ type: 'spring', stiffness: 420, damping: 30 }}
            className="fixed right-4 top-12 z-50 w-[390px] max-w-[calc(100vw-2rem)] overflow-hidden rounded-2xl border border-[var(--v-accent-border)] bg-[var(--v-surface)] text-[var(--v-text)] shadow-2xl"
          >
            {/* Header */}
            <div className="flex items-start justify-between gap-3 border-b border-white/10 px-4 py-3.5">
              <div className="flex items-start gap-2.5 min-w-0">
                <div className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-xl border border-[var(--v-accent-border)] bg-[var(--v-accent-soft)]">
                  <Usb className="h-4 w-4 text-[var(--v-accent-to)]" />
                </div>
                <div className="min-w-0">
                  <div className="truncate text-xs font-semibold text-[var(--v-text)]">
                    {request.origin || 'Web Driver'}
                  </div>
                  <div className="text-[11px] text-[var(--v-muted)]">
                    Bir HID / Mouse cihazına bağlanmak istiyor
                  </div>
                </div>
              </div>
              <button
                type="button"
                onClick={() => onCancel(request.requestId)}
                className="flex h-6 w-6 shrink-0 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>

            {/* Device List */}
            <div className="max-h-64 space-y-1.5 overflow-y-auto p-3">
              {visibleDevices.length === 0 ? (
                <div className="flex flex-col items-center gap-2 rounded-xl border border-white/10 bg-white/[0.03] px-4 py-7 text-center">
                  <Cpu className="h-6 w-6 text-[var(--v-muted)]/60" />
                  <div className="text-xs font-medium text-[var(--v-text)]">
                    Uyumlu HID cihazı bulunamadı
                  </div>
                  <div className="text-[11px] text-[var(--v-muted)]">
                    Farenizin kablosunun veya 2.4 GHz alıcısının takılı olduğundan emin olun.
                  </div>
                </div>
              ) : (
                visibleDevices.map((dev) => {
                  const isSel = dev.id === effectiveSelectedId;
                  return (
                    <button
                      key={dev.id}
                      type="button"
                      onClick={() => setSelectedId(dev.id)}
                      className={`flex w-full items-center justify-between gap-2.5 rounded-xl border px-3 py-2.5 text-left transition-all ${
                        isSel
                          ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)]'
                          : 'border-white/10 bg-white/[0.03] hover:bg-white/[0.07]'
                      }`}
                    >
                      <div className="min-w-0 flex-1">
                        <div className="truncate text-xs font-semibold text-[var(--v-text)]">
                          {dev.productName}
                        </div>
                        <div className="mt-0.5 flex items-center gap-2 font-mono text-[10px] text-[var(--v-muted)]">
                          <span>
                            {formatHex4(dev.vendorId)}:{formatHex4(dev.productId)}
                          </span>
                          <span>·</span>
                          <span>{dev.devName}</span>
                        </div>
                      </div>
                      <span
                        className={`shrink-0 rounded-full px-2 py-0.5 text-[10px] font-medium ${
                          dev.accessible
                            ? 'bg-[#10B981]/15 text-[#34D399]'
                            : 'bg-amber-500/15 text-amber-300'
                        }`}
                      >
                        {dev.accessible ? 'Hazır' : 'İzin Gerekli'}
                      </span>
                    </button>
                  );
                })
              )}
            </div>

            {/* Linux udev permission helper if selected device is not writable */}
            {selectedDevice && !selectedDevice.accessible && (
              <div className="mx-3 mb-3 rounded-xl border border-amber-400/30 bg-amber-500/10 p-2.5 text-[11px] text-amber-200">
                <div className="flex items-start gap-2">
                  <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-300" />
                  <div className="min-w-0 flex-1">
                    <div className="font-semibold text-amber-100">
                      Linux cihaz yazma izni gerekiyor
                    </div>
                    <div className="mt-1 flex items-center justify-between gap-2 rounded-lg bg-black/35 px-2 py-1 font-mono text-[10px] text-amber-100">
                      <span className="truncate">sudo chmod a+rw {selectedDevice.path}</span>
                      <button
                        type="button"
                        onClick={() => {
                          const cmd = `sudo chmod a+rw ${selectedDevice.path}`;
                          navigator.clipboard?.writeText(cmd).catch(() => {});
                          setCopiedCmd(selectedDevice.id);
                          window.setTimeout(() => setCopiedCmd(null), 2000);
                        }}
                        className="shrink-0 text-amber-300 hover:text-white"
                        title="Komutu kopyala"
                      >
                        {copiedCmd === selectedDevice.id ? (
                          <Check className="h-3.5 w-3.5 text-[#34D399]" />
                        ) : (
                          <Copy className="h-3.5 w-3.5" />
                        )}
                      </button>
                    </div>
                  </div>
                </div>
              </div>
            )}

            {/* Footer */}
            <div className="flex items-center justify-between gap-2 border-t border-white/10 px-4 py-3">
              {request.filters && request.filters.length > 0 ? (
                <button
                  type="button"
                  onClick={() => setShowAll((v) => !v)}
                  className="text-[11px] text-[var(--v-muted)] hover:text-[var(--v-text)]"
                >
                  {showAll ? 'Yalnızca eşleşenler' : 'Tüm HID cihazları'}
                </button>
              ) : (
                <span className="text-[10.5px] text-[var(--v-muted)]">WebHID</span>
              )}

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => onCancel(request.requestId)}
                  className="rounded-xl border border-white/15 bg-white/[0.06] px-3 py-1.5 text-xs font-medium text-[var(--v-text)] hover:bg-white/[0.12]"
                >
                  İptal
                </button>
                <button
                  type="button"
                  disabled={!effectiveSelectedId}
                  onClick={() => {
                    if (effectiveSelectedId) {
                      onSelect(request.requestId, effectiveSelectedId);
                    }
                  }}
                  className="sora-accent-gradient rounded-xl px-4 py-1.5 text-xs font-semibold shadow-md transition-opacity hover:opacity-90 disabled:opacity-40"
                >
                  Bağlan
                </button>
              </div>
            </div>
          </motion.div>
        </>
      )}
    </AnimatePresence>
  );
};

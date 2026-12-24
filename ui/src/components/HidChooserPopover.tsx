import React, { useMemo, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import { Check, Copy, Cpu, ShieldAlert, Usb, X } from 'lucide-react';
import { useTranslation } from '../i18n/LanguageContext';
import type { HidChooserOpenHostEvent, NativeHidDeviceRecord } from '../ipc/magpieBridge';

interface HidChooserPopoverProps {
  request: HidChooserOpenHostEvent | null;
  standalone?: boolean;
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
  standalone = false,
  onSelect,
  onCancel,
}) => {
  const { t } = useTranslation();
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

  const card = request ? (
    <div
      className={
        standalone
          ? 'flex h-full w-full flex-col overflow-hidden text-[var(--v-text)]'
          : 'fixed right-4 top-12 z-50 flex w-[390px] max-w-[calc(100vw-2rem)] flex-col overflow-hidden rounded-2xl border border-[var(--v-accent-border)] bg-[var(--v-surface)] text-[var(--v-text)] shadow-2xl'
      }
    >
      {/* Header */}
      <div className="flex items-center justify-between gap-3 border-b border-white/[0.07] px-4 pb-3 pt-3.5">
        <div className="flex items-center gap-3 min-w-0">
          <div className="magpie-accent-gradient flex h-9 w-9 shrink-0 items-center justify-center rounded-[11px] shadow-[0_6px_16px_-4px_var(--v-accent-glow)]">
            <Usb className="h-4 w-4" />
          </div>
          <div className="min-w-0">
            <div className="truncate text-[13px] font-semibold tracking-[-0.01em] text-[var(--v-text)]">
              {request.origin || 'WebHID'}
            </div>
            <div className="text-[11px] text-[var(--v-muted)]">
              {t('hidWantsConnect')}
            </div>
          </div>
        </div>
        <button
          type="button"
          title={t('close')}
          onClick={() => onCancel(request.requestId)}
          className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-white/[0.05] text-[var(--v-muted)] transition-all hover:rotate-90 hover:bg-white/[0.12] hover:text-[var(--v-text)] active:scale-90"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>

      {/* Device List */}
      <div className="flex-1 max-h-64 space-y-1.5 overflow-y-auto p-3">
        {visibleDevices.length === 0 ? (
          <div className="flex flex-col items-center gap-2 rounded-xl border border-white/10 bg-white/[0.03] px-4 py-7 text-center">
            <Cpu className="h-6 w-6 text-[var(--v-muted)]/60" />
            <div className="text-xs font-medium text-[var(--v-text)]">
              {t('hidNoDevices')}
            </div>
            <div className="text-[11px] text-[var(--v-muted)]">
              {t('hidCheckCable')}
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
                data-active={isSel}
                className="magpie-pop-tile flex w-full items-center justify-between gap-3 rounded-xl px-2.5 py-2.5 text-left"
              >
                <span
                  className={`flex h-4 w-4 shrink-0 items-center justify-center rounded-full border-2 transition-colors ${
                    isSel ? 'border-[var(--v-accent-solid)]' : 'border-white/25'
                  }`}
                >
                  {isSel && <span className="h-1.5 w-1.5 rounded-full bg-[var(--v-accent-solid)]" />}
                </span>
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
                  {dev.accessible ? t('hidReady') : t('hidPermRequired')}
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
                {t('hidLinuxPermTitle')}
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
                  title={t('copyCommand')}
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
      <div className="mt-auto flex items-center justify-between gap-2 border-t border-white/[0.07] bg-black/10 px-4 py-3">
        {request.filters && request.filters.length > 0 ? (
          <button
            type="button"
            onClick={() => setShowAll((v) => !v)}
            className="text-[11px] text-[var(--v-muted)] hover:text-[var(--v-text)]"
          >
            {showAll ? t('hidMatchingOnly') : t('hidShowAll')}
          </button>
        ) : (
          <span className="text-[10.5px] text-[var(--v-muted)]">WebHID</span>
        )}

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => onCancel(request.requestId)}
            className="rounded-full bg-white/[0.06] px-3.5 py-1.5 text-xs font-medium text-[var(--v-text)] transition-all hover:bg-white/[0.12] active:scale-95"
          >
            {t('cancel')}
          </button>
          <button
            type="button"
            disabled={!effectiveSelectedId}
            onClick={() => {
              if (effectiveSelectedId) {
                onSelect(request.requestId, effectiveSelectedId);
              }
            }}
            className="magpie-accent-gradient rounded-full px-4 py-1.5 text-xs font-semibold shadow-[0_6px_16px_-4px_var(--v-accent-glow)] transition-all hover:brightness-110 active:scale-95 disabled:opacity-40"
          >
            {t('hidConnect')}
          </button>
        </div>
      </div>
    </div>
  ) : null;

  if (standalone) {
    return card;
  }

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
          >
            {card}
          </motion.div>
        </>
      )}
    </AnimatePresence>
  );
};

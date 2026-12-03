import React, { useEffect, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import { Bluetooth, CheckCircle2, Cpu, RefreshCw, Usb, X } from 'lucide-react';
import { useTranslation } from '../i18n/LanguageContext';
import type { HardwareDeviceInfo } from '../ipc/vellumBridge';

interface DevicePickerModalProps {
  isOpen: boolean;
  devices: HardwareDeviceInfo[];
  onClose: () => void;
  onScan: (kind: 'all' | 'hid' | 'usb' | 'bluetooth') => void;
  onConnect: (device: HardwareDeviceInfo) => void;
}

export const DevicePickerModal: React.FC<DevicePickerModalProps> = ({
  isOpen,
  devices,
  onClose,
  onScan,
  onConnect,
}) => {
  const { t } = useTranslation();
  const [filterKind, setFilterKind] = useState<'all' | 'hid' | 'usb' | 'bluetooth'>('all');
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [connectedId, setConnectedId] = useState<string | null>(null);

  useEffect(() => {
    if (isOpen) {
      onScan(filterKind);
    }
  }, [isOpen, filterKind, onScan]);

  const selectedDevice = devices.find((d) => d.device_id === selectedId) ?? null;

  return (
    <AnimatePresence>
      {isOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onClick={onClose}
            className="fixed inset-0 bg-black/70 backdrop-blur-sm"
          />

          <motion.div
            initial={{ opacity: 0, scale: 0.96, y: 10 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.96, y: 8 }}
            className="relative z-10 flex max-h-[80vh] w-full max-w-lg flex-col overflow-hidden rounded-2xl border border-white/15 bg-[var(--v-surface)]/95 text-[var(--v-text)] shadow-2xl backdrop-blur-xl"
          >
            <div className="flex items-center justify-between border-b border-white/10 px-5 py-4">
              <div className="flex items-center gap-2.5">
                <Usb className="h-4 w-4 text-[var(--v-accent-to)]" />
                <div>
                  <h2 className="text-sm font-semibold">{t('selectAndConnectDevice')}</h2>
                  <p className="text-[11px] text-[var(--v-muted)]">
                    WebHID · WebUSB · WebBluetooth (Wootility, VIA, Keychron, Lamzu...)
                  </p>
                </div>
              </div>
              <button
                type="button"
                onClick={onClose}
                className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="flex items-center justify-between gap-2 border-b border-white/10 px-5 py-3">
              <div className="flex items-center gap-1">
                {(
                  [
                    { id: 'all', label: t('all') },
                    { id: 'hid', label: 'WebHID' },
                    { id: 'usb', label: 'WebUSB' },
                    { id: 'bluetooth', label: 'WebBT' },
                  ] as const
                ).map((tab) => (
                  <button
                    key={tab.id}
                    type="button"
                    onClick={() => setFilterKind(tab.id)}
                    className={`rounded-lg px-2.5 py-1 text-[11px] font-medium transition-colors ${
                      filterKind === tab.id
                        ? 'bg-white/15 text-[var(--v-accent-to)]'
                        : 'text-[var(--v-muted)] hover:bg-white/[0.06] hover:text-[var(--v-text)]'
                    }`}
                  >
                    {tab.label}
                  </button>
                ))}
              </div>
              <button
                type="button"
                onClick={() => onScan(filterKind)}
                className="inline-flex items-center gap-1.5 rounded-lg border border-white/15 bg-white/[0.05] px-2.5 py-1 text-[11px] text-[var(--v-text)] hover:border-[var(--v-accent-solid)]"
              >
                <RefreshCw className="h-3 w-3 text-[var(--v-accent-to)]" />
                {t('scanDevices')}
              </button>
            </div>

            <div className="flex-1 space-y-2 overflow-y-auto p-4">
              {devices.length === 0 ? (
                <div className="rounded-xl border border-white/10 bg-white/[0.03] py-10 text-center text-xs text-[var(--v-muted)]">
                  {t('noHardwareDevices')}
                </div>
              ) : (
                devices.map((dev) => {
                  const isSel = selectedId === dev.device_id;
                  const isConn = connectedId === dev.device_id;
                  return (
                    <button
                      key={dev.device_id}
                      type="button"
                      onClick={() => setSelectedId(dev.device_id)}
                      className={`flex w-full items-center justify-between gap-3 rounded-xl border px-3.5 py-2.5 text-left transition-colors ${
                        isSel
                          ? 'border-[var(--v-accent-solid)] bg-white/[0.1]'
                          : 'border-white/10 bg-white/[0.04] hover:bg-white/[0.07]'
                      }`}
                    >
                      <div className="flex min-w-0 items-center gap-2.5">
                        {dev.kind === 'bluetooth' ? (
                          <Bluetooth className="h-4 w-4 shrink-0 text-[#38BDF8]" />
                        ) : dev.kind === 'usb' ? (
                          <Usb className="h-4 w-4 shrink-0 text-[var(--v-accent-to)]" />
                        ) : (
                          <Cpu className="h-4 w-4 shrink-0 text-[#34D399]" />
                        )}
                        <div className="min-w-0">
                          <div className="truncate text-xs font-medium text-[var(--v-text)]">
                            {dev.name}
                          </div>
                          <div className="truncate font-mono text-[10.5px] text-[var(--v-muted)]">
                            {dev.manufacturer} · VID {dev.vendor_id} / PID {dev.product_id}
                          </div>
                        </div>
                      </div>
                      {isConn && (
                        <span className="inline-flex items-center gap-1 text-[10.5px] font-medium text-[#34D399]">
                          <CheckCircle2 className="h-3.5 w-3.5" />
                          {t('connected')}
                        </span>
                      )}
                    </button>
                  );
                })
              )}
            </div>

            <div className="flex items-center justify-end gap-2 border-t border-white/10 px-5 py-3">
              <button
                type="button"
                onClick={onClose}
                className="rounded-xl border border-white/10 bg-white/[0.05] px-3.5 py-1.5 text-xs text-[var(--v-muted)] hover:text-[var(--v-text)]"
              >
                {t('cancel')}
              </button>
              <button
                type="button"
                disabled={!selectedDevice}
                onClick={() => {
                  if (!selectedDevice) return;
                  setConnectedId(selectedDevice.device_id);
                  onConnect(selectedDevice);
                }}
                className="vellum-accent-gradient rounded-xl px-4 py-1.5 text-xs font-semibold shadow disabled:opacity-40"
              >
                {t('connect')}
              </button>
            </div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
};

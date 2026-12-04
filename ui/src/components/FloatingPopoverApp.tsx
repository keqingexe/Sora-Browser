import React, { useCallback, useEffect, useState } from 'react';
import { motion } from 'framer-motion';
import {
  Download,
  FolderOpen,
  Headphones,
  Pause,
  PictureInPicture2,
  Play,
  Radio,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import { useSettings } from '../hooks/useSettings';
import { useTranslation } from '../i18n/LanguageContext';
import { soraIpc, type HidChooserOpenHostEvent } from '../ipc/soraBridge';
import type { DownloadEntry } from '../types/browser';
import { HidChooserPopover } from './HidChooserPopover';

type PopoverKind = 'media' | 'downloads' | 'hid';

interface FloatingPopoverAppProps {
  kind: PopoverKind;
}

declare global {
  interface Window {
    __SORA_POPOVER_SWITCH__?: (nextKind: PopoverKind) => void;
  }
}

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB'];
  let idx = 0;
  let val = bytes;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx += 1;
  }
  return `${val.toFixed(idx === 0 ? 0 : 1)} ${units[idx]}`;
}

export const FloatingPopoverApp: React.FC<FloatingPopoverAppProps> = ({ kind: initialKind }) => {
  // Ensures theme CSS variables (--v-surface, --v-accent-*, etc.) stay synced on documentElement
  useSettings();
  const { t } = useTranslation();

  const [kind, setKind] = useState<PopoverKind>(initialKind);
  const [animKey, setAnimKey] = useState<number>(1);
  const [hidRequest, setHidRequest] = useState<HidChooserOpenHostEvent | null>(null);
  const [downloads, setDownloads] = useState<DownloadEntry[]>([]);
  const [mediaTabId, setMediaTabId] = useState<string>('tab-welcome');
  const [volumeBoost, setVolumeBoost] = useState<number>(100);
  const [bassBoost, setBassBoost] = useState<boolean>(false);
  const [muted, setMuted] = useState<boolean>(false);
  const [audioOnly, setAudioOnly] = useState<boolean>(false);

  // Make document transparent so rounded corners & glassmorphism show cleanly without black corner triangles
  useEffect(() => {
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';
    document.body.style.overflow = 'hidden';
  }, []);

  const loadState = useCallback(async () => {
    try {
      const res = await fetch('/api/popover-state', { cache: 'no-store' });
      const json = await res.json();
      if (!json) return;
      if (json.hidRequest) {
        setHidRequest(json.hidRequest);
      }
      if (Array.isArray(json.downloads)) {
        setDownloads(
          json.downloads.map((item: Record<string, unknown>) => ({
            id: String(item.id || ''),
            filename: String(item.filename || 'download'),
            url: String(item.url || ''),
            savePath: String(item.savePath || ''),
            receivedBytes: Number(item.receivedBytes || 0),
            totalBytes: Number(item.totalBytes || 0),
            speedBytesPerSec: Number(item.speedBytesPerSec || 0),
            status: (item.state as DownloadEntry['status']) || 'inprogress',
          }))
        );
      }
      if (json.media && typeof json.media === 'object') {
        if (typeof json.media.tabId === 'string' && json.media.tabId) {
          setMediaTabId(json.media.tabId);
        }
        if (typeof json.media.volumeBoost === 'number') setVolumeBoost(json.media.volumeBoost);
        if (typeof json.media.bassBoost === 'boolean') setBassBoost(json.media.bassBoost);
        if (typeof json.media.muted === 'boolean') setMuted(json.media.muted);
        if (typeof json.media.audioOnly === 'boolean') setAudioOnly(json.media.audioOnly);
      }
    } catch {
      // Ignore transient poll errors
    }
  }, []);

  // Instant 0ms switch hook invoked from Rust CEF host without reloading the page
  useEffect(() => {
    window.__SORA_POPOVER_SWITCH__ = (nextKind: PopoverKind) => {
      setKind(nextKind);
      setAnimKey((k) => k + 1);
      void loadState();
    };
    return () => {
      delete window.__SORA_POPOVER_SWITCH__;
    };
  }, [loadState]);

  useEffect(() => {
    void loadState();
    const timer = window.setInterval(() => void loadState(), kind === 'downloads' ? 500 : 1200);
    return () => {
      window.clearInterval(timer);
    };
  }, [kind, loadState]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        if (kind === 'hid' && hidRequest) {
          soraIpc.send({
            domain: 'device',
            payload: { action: 'cancel', request_id: hidRequest.requestId },
          });
        } else if (kind === 'media') {
          soraIpc.send({ domain: 'window', payload: { action: 'closeMediaPopover' } });
        } else {
          soraIpc.send({ domain: 'window', payload: { action: 'closeDownloadsPopover' } });
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [kind, hidRequest]);

  const cardShellStyle: React.CSSProperties = {
    background:
      'radial-gradient(120% 90% at 10% 0%, var(--v-accent-soft) 0%, transparent 58%), linear-gradient(160deg, color-mix(in srgb, var(--v-surface) 92%, white 8%) 0%, color-mix(in srgb, var(--v-bg) 94%, transparent 6%) 100%)',
    boxShadow:
      'inset 0 1px 0 rgba(255,255,255,0.14), inset 0 0 28px rgba(0,0,0,0.35), 0 18px 42px rgba(0,0,0,0.55)',
  };

  if (kind === 'hid') {
    return (
      <motion.div
        key={`hid-${animKey}`}
        initial={{ opacity: 0, scale: 0.94, y: -8 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        transition={{ type: 'spring', stiffness: 420, damping: 30, mass: 0.7 }}
        style={cardShellStyle}
        className="relative h-screen w-screen overflow-hidden border-[1.5px] border-[var(--v-accent-border)] backdrop-blur-2xl"
      >
        <div className="sora-accent-gradient h-[2px] w-full opacity-90" />
        <div className="h-[calc(100%-2px)] w-full">
          <HidChooserPopover
            standalone
            request={hidRequest}
            onSelect={(requestId, deviceId) => {
              soraIpc.send({
                domain: 'device',
                payload: { action: 'select', request_id: requestId, device_id: deviceId },
              });
            }}
            onCancel={(requestId) => {
              soraIpc.send({
                domain: 'device',
                payload: { action: 'cancel', request_id: requestId },
              });
            }}
          />
        </div>
      </motion.div>
    );
  }

  if (kind === 'downloads') {
    return (
      <motion.div
        key={`downloads-${animKey}`}
        initial={{ opacity: 0, scale: 0.94, y: 8 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        transition={{ type: 'spring', stiffness: 420, damping: 30, mass: 0.7 }}
        style={cardShellStyle}
        className="relative flex h-screen w-screen flex-col overflow-hidden border-[1.5px] border-[var(--v-accent-border)] text-[var(--v-text)] backdrop-blur-2xl"
      >
        {/* Top luminous accent bar */}
        <div className="sora-accent-gradient h-[2px] w-full shrink-0 opacity-90" />

        <div className="flex items-center justify-between border-b border-white/10 bg-white/[0.02] px-4 py-3">
          <div className="flex items-center gap-2.5">
            <span className="flex h-7 w-7 items-center justify-center rounded-lg border border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)] shadow-sm">
              <Download className="h-3.5 w-3.5" />
            </span>
            <span className="font-serif text-sm font-semibold tracking-wide text-[var(--v-text)]">
              {t('downloads')}
            </span>
          </div>
          <button
            type="button"
            title={t('close')}
            onClick={() =>
              soraIpc.send({ domain: 'window', payload: { action: 'closeDownloadsPopover' } })
            }
            className="flex h-7 w-7 items-center justify-center rounded-lg border border-transparent text-[var(--v-muted)] transition-all hover:border-white/10 hover:bg-white/10 hover:text-[var(--v-text)] active:scale-95"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>

        <div className="flex-1 space-y-2 overflow-y-auto p-3.5">
          {downloads.length === 0 ? (
            <div className="flex h-full flex-col items-center justify-center gap-2.5 text-center">
              <span className="flex h-11 w-11 items-center justify-center rounded-2xl border border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)] opacity-85">
                <Download className="h-5 w-5" />
              </span>
              <span className="text-xs font-medium text-[var(--v-muted)]">
                {t('noDownloadsYet')}
              </span>
            </div>
          ) : (
            downloads.map((dl) => {
              const pct =
                dl.totalBytes > 0
                  ? Math.min(100, Math.round((dl.receivedBytes / dl.totalBytes) * 100))
                  : dl.status === 'completed'
                    ? 100
                    : 0;
              return (
                <div
                  key={dl.id}
                  className="rounded-xl border border-white/10 bg-white/[0.045] p-2.5 backdrop-blur-md transition-colors hover:border-[var(--v-accent-border)] hover:bg-white/[0.07]"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="truncate text-xs font-medium text-[var(--v-text)]">
                      {dl.filename}
                    </span>
                    <div className="flex shrink-0 items-center gap-1">
                      {(dl.status === 'inprogress' || dl.status === 'paused') && (
                        <>
                          <button
                            type="button"
                            onClick={() =>
                              soraIpc.send({
                                domain: 'download',
                                payload: { action: 'pause', download_id: dl.id },
                              })
                            }
                            className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] transition-all hover:bg-white/10 hover:text-[var(--v-text)] active:scale-95"
                          >
                            {dl.status === 'paused' ? (
                              <Play className="h-3 w-3" />
                            ) : (
                              <Pause className="h-3 w-3" />
                            )}
                          </button>
                          <button
                            type="button"
                            onClick={() =>
                              soraIpc.send({
                                domain: 'download',
                                payload: { action: 'cancel', download_id: dl.id },
                              })
                            }
                            className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] transition-all hover:bg-white/10 hover:text-rose-400 active:scale-95"
                          >
                            <X className="h-3 w-3" />
                          </button>
                        </>
                      )}
                      {dl.status === 'completed' && (
                        <button
                          type="button"
                          onClick={() =>
                            soraIpc.send({
                              domain: 'download',
                              payload: { action: 'revealInFolder', download_id: dl.id },
                            })
                          }
                          className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-accent-to)] transition-all hover:bg-white/10 active:scale-95"
                        >
                          <FolderOpen className="h-3.5 w-3.5" />
                        </button>
                      )}
                    </div>
                  </div>
                  <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-white/10">
                    <div
                      style={{ width: `${pct}%` }}
                      className="sora-accent-gradient h-full rounded-full transition-all duration-300"
                    />
                  </div>
                  <div className="mt-1 flex items-center justify-between font-mono text-[10px] text-[var(--v-muted)]">
                    <span>
                      {formatBytes(dl.receivedBytes)}
                      {dl.totalBytes > 0 ? ` / ${formatBytes(dl.totalBytes)}` : ''}
                    </span>
                    <span className="font-semibold text-[var(--v-accent-to)]">
                      {dl.status === 'completed'
                        ? '100%'
                        : dl.status === 'cancelled'
                          ? t('cancel')
                          : `${pct}%`}
                    </span>
                  </div>
                </div>
              );
            })
          )}
        </div>
      </motion.div>
    );
  }

  // kind === 'media'
  return (
    <motion.div
      key={`media-${animKey}`}
      initial={{ opacity: 0, scale: 0.94, y: -8 }}
      animate={{ opacity: 1, scale: 1, y: 0 }}
      transition={{ type: 'spring', stiffness: 420, damping: 30, mass: 0.7 }}
      style={cardShellStyle}
      className="relative flex h-screen w-screen flex-col justify-between overflow-hidden border-[1.5px] border-[var(--v-accent-border)] text-[var(--v-text)] backdrop-blur-2xl"
    >
      <div>
        {/* Top luminous accent bar */}
        <div className="sora-accent-gradient h-[2px] w-full opacity-90" />

        <div className="flex items-center justify-between border-b border-white/10 bg-white/[0.02] px-4 py-3">
          <div className="flex items-center gap-2.5">
            <span className="flex h-7 w-7 items-center justify-center rounded-lg border border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)] shadow-sm">
              <Headphones className="h-3.5 w-3.5" />
            </span>
            <span className="font-serif text-sm font-semibold tracking-wide text-[var(--v-text)]">
              {t('mediaEngine')}
            </span>
          </div>
          <button
            type="button"
            title={t('close')}
            onClick={() =>
              soraIpc.send({ domain: 'window', payload: { action: 'closeMediaPopover' } })
            }
            className="flex h-7 w-7 items-center justify-center rounded-lg border border-transparent text-[var(--v-muted)] transition-all hover:border-white/10 hover:bg-white/10 hover:text-[var(--v-text)] active:scale-95"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>

        {/* Volume Boost Slider */}
        <div className="px-4 pt-4">
          <div className="rounded-xl border border-white/10 bg-white/[0.035] p-3 backdrop-blur-md">
            <div className="mb-2 flex items-center justify-between text-xs">
              <span className="font-medium text-[var(--v-muted)]">{t('volumeBooster')}</span>
              <span className="rounded-md border border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] px-1.5 py-0.5 font-mono text-[11px] font-semibold text-[var(--v-accent-to)]">
                {volumeBoost}%
              </span>
            </div>
            <input
              type="range"
              min={0}
              max={400}
              step={5}
              value={volumeBoost}
              onChange={(e) => {
                const v = Number(e.target.value);
                setVolumeBoost(v);
                soraIpc.send({
                  domain: 'media',
                  payload: {
                    action: 'setVolumeBoost',
                    tab_id: mediaTabId,
                    gain_percent: v,
                    bass_boost: bassBoost,
                  },
                });
              }}
              className="w-full cursor-pointer accent-[var(--v-accent-solid)]"
            />
          </div>

          {/* Quick Toggles */}
          <div className="mt-3 grid grid-cols-2 gap-2">
            <button
              type="button"
              onClick={() => {
                const next = !bassBoost;
                setBassBoost(next);
                soraIpc.send({
                  domain: 'media',
                  payload: {
                    action: 'setVolumeBoost',
                    tab_id: mediaTabId,
                    gain_percent: volumeBoost,
                    bass_boost: next,
                  },
                });
              }}
              className={`flex items-center justify-center gap-1.5 rounded-xl border px-3 py-2 text-xs font-medium transition-all active:scale-95 ${
                bassBoost
                  ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)] shadow-sm'
                  : 'border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:border-white/20 hover:bg-white/[0.08] hover:text-[var(--v-text)]'
              }`}
            >
              <Volume2 className="h-3.5 w-3.5" />
              <span>{t('bassBoost')}</span>
            </button>

            <button
              type="button"
              onClick={() => {
                const next = !muted;
                setMuted(next);
                soraIpc.send({
                  domain: 'media',
                  payload: { action: 'setMuted', tab_id: mediaTabId, muted: next },
                });
              }}
              className={`flex items-center justify-center gap-1.5 rounded-xl border px-3 py-2 text-xs font-medium transition-all active:scale-95 ${
                muted
                  ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)] shadow-sm'
                  : 'border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:border-white/20 hover:bg-white/[0.08] hover:text-[var(--v-text)]'
              }`}
            >
              <VolumeX className="h-3.5 w-3.5" />
              <span>{muted ? t('off') : t('reset')}</span>
            </button>

            <button
              type="button"
              onClick={() => {
                const next = !audioOnly;
                setAudioOnly(next);
                soraIpc.send({
                  domain: 'media',
                  payload: { action: 'setAudioOnly', tab_id: mediaTabId, enabled: next },
                });
              }}
              className={`flex items-center justify-center gap-1.5 rounded-xl border px-3 py-2 text-xs font-medium transition-all active:scale-95 ${
                audioOnly
                  ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)] shadow-sm'
                  : 'border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:border-white/20 hover:bg-white/[0.08] hover:text-[var(--v-text)]'
              }`}
            >
              <Radio className="h-3.5 w-3.5" />
              <span>{t('audioOnly')}</span>
            </button>

            <button
              type="button"
              onClick={() => {
                soraIpc.send({
                  domain: 'media',
                  payload: { action: 'togglePip', tab_id: mediaTabId },
                });
              }}
              className="flex items-center justify-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.04] px-3 py-2 text-xs font-medium text-[var(--v-muted)] transition-all hover:border-white/20 hover:bg-white/[0.08] hover:text-[var(--v-text)] active:scale-95"
            >
              <PictureInPicture2 className="h-3.5 w-3.5" />
              <span>PiP</span>
            </button>
          </div>
        </div>
      </div>

      {/* Transport Controls */}
      <div className="flex items-center justify-center gap-3 border-t border-white/10 bg-white/[0.02] px-4 py-3">
        <button
          type="button"
          onClick={() =>
            soraIpc.send({
              domain: 'media',
              payload: { action: 'transport', tab_id: mediaTabId, control: 'previous' },
            })
          }
          className="flex h-9 w-9 items-center justify-center rounded-xl border border-white/10 bg-white/[0.05] text-[var(--v-text)] transition-all hover:border-[var(--v-accent-border)] hover:bg-white/[0.12] active:scale-95"
        >
          <SkipBack className="h-4 w-4" />
        </button>
        <button
          type="button"
          onClick={() =>
            soraIpc.send({
              domain: 'media',
              payload: { action: 'transport', tab_id: mediaTabId, control: 'playPause' },
            })
          }
          className="sora-accent-gradient flex h-10 w-10 items-center justify-center rounded-xl shadow-lg transition-transform hover:scale-105 active:scale-95"
        >
          <Play className="h-4 w-4" />
        </button>
        <button
          type="button"
          onClick={() =>
            soraIpc.send({
              domain: 'media',
              payload: { action: 'transport', tab_id: mediaTabId, control: 'next' },
            })
          }
          className="flex h-9 w-9 items-center justify-center rounded-xl border border-white/10 bg-white/[0.05] text-[var(--v-text)] transition-all hover:border-[var(--v-accent-border)] hover:bg-white/[0.12] active:scale-95"
        >
          <SkipForward className="h-4 w-4" />
        </button>
      </div>
    </motion.div>
  );
};

import React, { useEffect, useState } from 'react';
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

interface FloatingPopoverAppProps {
  kind: 'media' | 'downloads' | 'hid';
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

export const FloatingPopoverApp: React.FC<FloatingPopoverAppProps> = ({ kind }) => {
  // Ensures theme CSS variables (--v-surface, --v-accent-*, etc.) are applied on documentElement
  useSettings();
  const { t } = useTranslation();

  const [hidRequest, setHidRequest] = useState<HidChooserOpenHostEvent | null>(null);
  const [downloads, setDownloads] = useState<DownloadEntry[]>([]);
  const [mediaTabId, setMediaTabId] = useState<string>('tab-welcome');
  const [volumeBoost, setVolumeBoost] = useState<number>(100);
  const [bassBoost, setBassBoost] = useState<boolean>(false);
  const [muted, setMuted] = useState<boolean>(false);
  const [audioOnly, setAudioOnly] = useState<boolean>(false);

  useEffect(() => {
    let active = true;
    const loadState = async () => {
      try {
        const res = await fetch('/api/popover-state', { cache: 'no-store' });
        const json = await res.json();
        if (!active || !json) return;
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
    };
    loadState();
    const timer = window.setInterval(loadState, kind === 'downloads' ? 500 : 1200);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [kind]);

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

  if (kind === 'hid') {
    return (
      <div className="h-screen w-screen overflow-hidden bg-[var(--v-bg)] p-0">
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
    );
  }

  if (kind === 'downloads') {
    return (
      <div className="flex h-screen w-screen flex-col overflow-hidden rounded-2xl border border-white/10 bg-[var(--v-surface)] text-[var(--v-text)]">
        <div className="flex items-center justify-between border-b border-white/10 px-4 py-3">
          <div className="flex items-center gap-2">
            <Download className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
            <span className="font-serif text-sm font-medium text-[var(--v-text)]">
              {t('downloads')}
            </span>
          </div>
          <button
            type="button"
            title={t('close')}
            onClick={() =>
              soraIpc.send({ domain: 'window', payload: { action: 'closeDownloadsPopover' } })
            }
            className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>

        <div className="flex-1 space-y-2 overflow-y-auto p-3">
          {downloads.length === 0 ? (
            <div className="flex h-full items-center justify-center text-center text-xs text-[var(--v-muted)]">
              {t('noDownloadsYet')}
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
                  className="rounded-xl border border-white/10 bg-white/[0.04] p-2.5"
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
                            className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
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
                            className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-white/10 hover:text-rose-400"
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
                          className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-accent-to)] hover:bg-white/10"
                        >
                          <FolderOpen className="h-3.5 w-3.5" />
                        </button>
                      )}
                    </div>
                  </div>
                  <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-white/10">
                    <div
                      style={{ width: `${pct}%` }}
                      className="sora-accent-gradient h-full rounded-full transition-all"
                    />
                  </div>
                  <div className="mt-1 flex items-center justify-between font-mono text-[10px] text-[var(--v-muted)]">
                    <span>
                      {formatBytes(dl.receivedBytes)}
                      {dl.totalBytes > 0 ? ` / ${formatBytes(dl.totalBytes)}` : ''}
                    </span>
                    <span>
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
      </div>
    );
  }

  // kind === 'media'
  return (
    <div className="flex h-screen w-screen flex-col justify-between overflow-hidden rounded-2xl border border-white/10 bg-[var(--v-surface)] p-4 text-[var(--v-text)]">
      <div>
        <div className="flex items-center justify-between border-b border-white/10 pb-3">
          <div className="flex items-center gap-2">
            <Headphones className="h-4 w-4 text-[var(--v-accent-to)]" />
            <span className="font-serif text-sm font-medium">{t('mediaEngine')}</span>
          </div>
          <button
            type="button"
            title={t('close')}
            onClick={() =>
              soraIpc.send({ domain: 'window', payload: { action: 'closeMediaPopover' } })
            }
            className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>

        {/* Volume Boost Slider */}
        <div className="mt-4 space-y-2">
          <div className="flex items-center justify-between text-xs">
            <span className="text-[var(--v-muted)]">{t('volumeBooster')}</span>
            <span className="font-mono font-semibold text-[var(--v-accent-to)]">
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
            className="w-full accent-[var(--v-accent-solid)]"
          />
        </div>

        {/* Quick Toggles */}
        <div className="mt-4 grid grid-cols-2 gap-2">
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
            className={`flex items-center justify-center gap-1.5 rounded-xl border px-3 py-2 text-xs font-medium transition-colors ${
              bassBoost
                ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                : 'border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:text-[var(--v-text)]'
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
            className={`flex items-center justify-center gap-1.5 rounded-xl border px-3 py-2 text-xs font-medium transition-colors ${
              muted
                ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                : 'border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:text-[var(--v-text)]'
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
            className={`flex items-center justify-center gap-1.5 rounded-xl border px-3 py-2 text-xs font-medium transition-colors ${
              audioOnly
                ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                : 'border-white/10 bg-white/[0.04] text-[var(--v-muted)] hover:text-[var(--v-text)]'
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
            className="flex items-center justify-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.04] px-3 py-2 text-xs font-medium text-[var(--v-muted)] transition-colors hover:text-[var(--v-text)]"
          >
            <PictureInPicture2 className="h-3.5 w-3.5" />
            <span>PiP</span>
          </button>
        </div>
      </div>

      {/* Transport Controls */}
      <div className="flex items-center justify-center gap-3 border-t border-white/10 pt-3">
        <button
          type="button"
          onClick={() =>
            soraIpc.send({
              domain: 'media',
              payload: { action: 'transport', tab_id: mediaTabId, control: 'previous' },
            })
          }
          className="flex h-9 w-9 items-center justify-center rounded-xl border border-white/10 bg-white/[0.05] text-[var(--v-text)] hover:bg-white/[0.12]"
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
          className="sora-accent-gradient flex h-10 w-10 items-center justify-center rounded-xl shadow-md"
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
          className="flex h-9 w-9 items-center justify-center rounded-xl border border-white/10 bg-white/[0.05] text-[var(--v-text)] hover:bg-white/[0.12]"
        >
          <SkipForward className="h-4 w-4" />
        </button>
      </div>
    </div>
  );
};

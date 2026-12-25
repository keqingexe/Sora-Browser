import React, { useCallback, useEffect, useRef, useState } from 'react';
import { motion } from 'framer-motion';
import {
  Archive,
  Check,
  Clock,
  Download,
  File as FileIcon,
  FileAudio,
  FileImage,
  FileText,
  FileVideo,
  Flame,
  FolderOpen,
  Headphones,
  KeyRound,
  Package,
  Pause,
  PictureInPicture2,
  Play,
  Radio,
  RotateCcw,
  Search,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import { useSettings } from '../hooks/useSettings';
import { useTranslation } from '../i18n/LanguageContext';
import { weaselIpc, type HidChooserOpenHostEvent } from '../ipc/weaselBridge';
import type { DownloadEntry } from '../types/browser';
import { HidChooserPopover } from './HidChooserPopover';

type PopoverKind = 'media' | 'downloads' | 'hid' | 'password' | 'omnibox';

interface OmniboxPopoverItem {
  key: string;
  kind: 'topsite' | 'url' | 'search';
  title: string;
  value: string;
  displayUrl?: string;
  visitCount?: number;
  historyId?: string;
}

interface OmniboxPopoverState {
  selectedIndex: number;
  suggestions: OmniboxPopoverItem[];
}

interface PasswordPromptState {
  mode: 'save' | 'autofill';
  tabId: string;
  domain: string;
  username?: string;
  password?: string;
  items?: Array<{ id: string; origin: string; username: string; password: string }>;
}

/** Animated opening/closing eye icon for password reveal toggle. */
const AnimatedEyeToggle: React.FC<{
  visible: boolean;
  showLabel: string;
  hideLabel: string;
  onClick: () => void;
}> = ({ visible, showLabel, hideLabel, onClick }) => (
  <button
    type="button"
    onClick={onClick}
    title={visible ? hideLabel : showLabel}
    className="flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-[var(--v-muted)] transition-colors hover:bg-white/[0.08] hover:text-[var(--v-text)]"
  >
    <motion.svg
      width="16"
      height="16"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      animate={{ scaleY: visible ? 1 : 0.88 }}
      transition={{ type: 'spring', stiffness: 420, damping: 24 }}
    >
      <path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0" />
      <motion.circle
        cx="12"
        cy="12"
        r="3"
        animate={{ scale: visible ? 1 : 0.65, opacity: visible ? 1 : 0.45 }}
        transition={{ duration: 0.18 }}
      />
      <motion.line
        x1="3"
        y1="3"
        x2="21"
        y2="21"
        initial={false}
        animate={{ pathLength: visible ? 0 : 1, opacity: visible ? 0 : 1 }}
        transition={{ duration: 0.22, ease: 'easeInOut' }}
      />
    </motion.svg>
  </button>
);

interface FloatingPopoverAppProps {
  kind: PopoverKind;
}

declare global {
  interface Window {
    __WEASEL_POPOVER_SWITCH__?: (nextKind: PopoverKind) => void;
    __WEASEL_POPOVER_HIDE__?: () => void;
    __WEASEL_OMNIBOX_UPDATE__?: (nextState: OmniboxPopoverState) => void;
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

function hostOf(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, '');
  } catch {
    return '';
  }
}

function fileVisual(name: string): { Icon: React.ElementType; tint: string } {
  const ext = name.split('.').pop()?.toLowerCase() ?? '';
  if (['mp4', 'mkv', 'webm', 'mov', 'avi'].includes(ext)) return { Icon: FileVideo, tint: '#f472b6' };
  if (['mp3', 'wav', 'flac', 'ogg', 'm4a', 'opus'].includes(ext)) return { Icon: FileAudio, tint: '#a78bfa' };
  if (['png', 'jpg', 'jpeg', 'gif', 'webp', 'svg', 'avif'].includes(ext)) return { Icon: FileImage, tint: '#34d399' };
  if (['zip', 'rar', '7z', 'tar', 'gz', 'xz', 'zst'].includes(ext)) return { Icon: Archive, tint: '#fbbf24' };
  if (['deb', 'rpm', 'appimage', 'exe', 'msi', 'dmg', 'flatpak'].includes(ext)) return { Icon: Package, tint: '#60a5fa' };
  if (['pdf', 'txt', 'md', 'doc', 'docx', 'odt'].includes(ext)) return { Icon: FileText, tint: '#f87171' };
  return { Icon: FileIcon, tint: '#94a3b8' };
}

const spring = { type: 'spring' as const, stiffness: 460, damping: 32, mass: 0.6 };

/** Shared header used by every popover kind. */
const PopHeader: React.FC<{
  icon: React.ReactNode;
  title: string;
  subtitle?: React.ReactNode;
  onClose: () => void;
  closeLabel: string;
}> = ({ icon, title, subtitle, onClose, closeLabel }) => (
  <div className="flex items-center justify-between gap-3 px-4 pb-3 pt-3.5">
    <div className="flex min-w-0 items-center gap-3">
      <div className="weasel-accent-gradient flex h-9 w-9 shrink-0 items-center justify-center rounded-[11px] shadow-[0_6px_16px_-4px_var(--v-accent-glow)]">
        {icon}
      </div>
      <div className="min-w-0 leading-tight">
        <div className="truncate text-[13px] font-semibold tracking-[-0.01em] text-[var(--v-text)]">
          {title}
        </div>
        {subtitle && (
          <div className="mt-0.5 truncate text-[11px] text-[var(--v-muted)]">{subtitle}</div>
        )}
      </div>
    </div>
    <button
      type="button"
      title={closeLabel}
      onClick={onClose}
      className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-white/[0.05] text-[var(--v-muted)] transition-all hover:rotate-90 hover:bg-white/[0.12] hover:text-[var(--v-text)] active:scale-90"
    >
      <X className="h-3.5 w-3.5" />
    </button>
  </div>
);

export const FloatingPopoverApp: React.FC<FloatingPopoverAppProps> = ({ kind: initialKind }) => {
  useSettings();
  const { t } = useTranslation();

  const [kind, setKind] = useState<PopoverKind>(initialKind);
  const [isVisible, setIsVisible] = useState<boolean>(false);
  const [animKey, setAnimKey] = useState<number>(1);
  const [hidRequest, setHidRequest] = useState<HidChooserOpenHostEvent | null>(null);
  const [downloads, setDownloads] = useState<DownloadEntry[]>([]);
  const [mediaTabId, setMediaTabId] = useState<string>('tab-welcome');
  const [mediaUrl, setMediaUrl] = useState<string>('');
  const [volumeBoost, setVolumeBoost] = useState<number>(100);
  const [pwPrompt, setPwPrompt] = useState<PasswordPromptState | null>(null);
  const [pwUserInput, setPwUserInput] = useState<string>('');
  const [pwPassInput, setPwPassInput] = useState<string>('');
  const [pwVisible, setPwVisible] = useState<boolean>(false);
  const [pwSavedDone, setPwSavedDone] = useState<boolean>(false);
  const [selectedPwIdx, setSelectedPwIdx] = useState<number>(0);
  const [bassBoost, setBassBoost] = useState<boolean>(false);
  const [muted, setMuted] = useState<boolean>(false);
  const [audioOnly, setAudioOnly] = useState<boolean>(false);
  const [eqBands, setEqBands] = useState<[number, number, number, number, number]>([0, 0, 0, 0, 0]);
  const [eqPreset, setEqPreset] = useState<string>('flat');
  const [omniboxState, setOmniboxState] = useState<OmniboxPopoverState>({
    selectedIndex: -1,
    suggestions: [],
  });

  useEffect(() => {
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';
    document.body.style.overflow = 'hidden';
    const rootEl = document.getElementById('root');
    if (rootEl) rootEl.style.background = 'transparent';
  }, []);

  const lastPwKeyRef = useRef<string>('');

  const loadState = useCallback(async () => {
    try {
      const token = (window as unknown as { __WEASEL_IPC_TOKEN__?: string }).__WEASEL_IPC_TOKEN__ || '';
      const res = await fetch('/api/popover-state', {
        cache: 'no-store',
        headers: { 'X-Weasel-Token': token },
      });
      const json = await res.json();
      if (!json) return;
      if (json.hidRequest) setHidRequest(json.hidRequest);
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
        if (typeof json.media.tabId === 'string' && json.media.tabId) setMediaTabId(json.media.tabId);
        if (typeof json.media.url === 'string') setMediaUrl(json.media.url);
        if (typeof json.media.volumeBoost === 'number') setVolumeBoost(json.media.volumeBoost);
        if (typeof json.media.bassBoost === 'boolean') setBassBoost(json.media.bassBoost);
        if (typeof json.media.muted === 'boolean') setMuted(json.media.muted);
        if (typeof json.media.audioOnly === 'boolean') setAudioOnly(json.media.audioOnly);
      }
      if (json.password && typeof json.password === 'object') {
        const p = json.password as PasswordPromptState;
        const pwKey = `${p.mode}|${p.domain}|${p.username || ''}|${p.password || ''}`;
        if (pwKey !== lastPwKeyRef.current) {
          lastPwKeyRef.current = pwKey;
          setPwUserInput(p.username || '');
          setPwPassInput(p.password || '');
          setPwVisible(false);
          setPwSavedDone(false);
          setSelectedPwIdx(0);
        }
        setPwPrompt(p);
      }
      if (json.omnibox && typeof json.omnibox === 'object') {
        const o = json.omnibox as OmniboxPopoverState;
        setOmniboxState({
          selectedIndex: typeof o.selectedIndex === 'number' ? o.selectedIndex : -1,
          suggestions: Array.isArray(o.suggestions) ? o.suggestions : [],
        });
      }
    } catch {
      // ignore transient poll errors
    }
  }, []);

  useEffect(() => {
    window.__WEASEL_POPOVER_SWITCH__ = (nextKind: PopoverKind) => {
      setKind(nextKind);
      setIsVisible(true);
      setAnimKey((k) => k + 1);
      void loadState();
    };
    window.__WEASEL_POPOVER_HIDE__ = () => {
      setIsVisible(false);
    };
    window.__WEASEL_OMNIBOX_UPDATE__ = (nextState: OmniboxPopoverState) => {
      if (!nextState) return;
      setKind('omnibox');
      setIsVisible(true);
      setOmniboxState({
        selectedIndex: typeof nextState.selectedIndex === 'number' ? nextState.selectedIndex : -1,
        suggestions: Array.isArray(nextState.suggestions) ? nextState.suggestions : [],
      });
    };
    return () => {
      delete window.__WEASEL_POPOVER_SWITCH__;
      delete window.__WEASEL_POPOVER_HIDE__;
      delete window.__WEASEL_OMNIBOX_UPDATE__;
    };
  }, [loadState]);

  useEffect(() => {
    if (!isVisible) return;
    void loadState();
    if (kind === 'omnibox') return;
    const timer = window.setInterval(() => void loadState(), kind === 'downloads' ? 500 : 1200);
    return () => window.clearInterval(timer);
  }, [isVisible, kind, loadState]);

  const closeCurrent = useCallback(() => {
    if (kind === 'hid' && hidRequest) {
      weaselIpc.send({ domain: 'device', payload: { action: 'cancel', request_id: hidRequest.requestId } });
    } else if (kind === 'media') {
      weaselIpc.send({ domain: 'window', payload: { action: 'closeMediaPopover' } });
    } else if (kind === 'password') {
      weaselIpc.send({ domain: 'window', payload: { action: 'closePasswordPopover' } });
    } else if (kind === 'omnibox') {
      weaselIpc.send({ domain: 'window', payload: { action: 'setOmniboxPopover', open: false } });
    } else {
      weaselIpc.send({ domain: 'window', payload: { action: 'closeDownloadsPopover' } });
    }
  }, [kind, hidRequest]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') closeCurrent();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [closeCurrent]);

  const shellClass =
    'weasel-pop flex h-screen w-screen flex-col overflow-hidden rounded-[14px] text-[var(--v-text)]';

  if (!isVisible) {
    return null;
  }

  /* ------------------------------- Omnibox -------------------------------- */
  if (kind === 'omnibox') {
    const items = omniboxState.suggestions;
    if (items.length === 0) {
      return null;
    }
    return (
      <div className="h-screen w-screen overflow-hidden rounded-2xl border border-white/15 bg-[var(--v-surface)] p-1.5 text-[var(--v-text)] shadow-2xl">
        <div className="max-h-full overflow-y-auto space-y-0.5">
          {items.map((item, idx) => {
            const isActive = idx === omniboxState.selectedIndex;
            return (
              <div
                key={item.key}
                onMouseEnter={() =>
                  setOmniboxState((prev) => ({ ...prev, selectedIndex: idx }))
                }
                className={`group flex items-center justify-between gap-2 rounded-xl px-3 py-2 transition-colors ${
                  isActive ? 'bg-white/[0.1]' : 'hover:bg-white/[0.06]'
                }`}
              >
                <button
                  type="button"
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() =>
                    weaselIpc.send({
                      domain: 'window',
                      payload: { action: 'omniboxPopoverSelect', value: item.value },
                    })
                  }
                  className="flex min-w-0 flex-1 items-center gap-2.5 text-left"
                >
                  {item.kind === 'search' ? (
                    <Search className="h-3.5 w-3.5 shrink-0 text-[var(--v-accent-to)]" />
                  ) : item.kind === 'topsite' ? (
                    <Flame className="h-3.5 w-3.5 shrink-0 text-[var(--v-accent-from)]" />
                  ) : (
                    <Clock className="h-3.5 w-3.5 shrink-0 text-[var(--v-muted)]" />
                  )}
                  <span className="truncate text-[12.5px] font-medium text-[var(--v-text)]">
                    {item.title}
                  </span>
                  {item.displayUrl && (
                    <span className="min-w-0 truncate font-mono text-[11px] text-[var(--v-muted)]/75">
                      — {item.displayUrl}
                    </span>
                  )}
                </button>

                <div className="flex shrink-0 items-center gap-1.5">
                  {item.kind === 'topsite' && item.visitCount && item.visitCount > 1 && (
                    <span className="rounded-md border border-white/10 bg-white/[0.05] px-1.5 py-0.5 font-mono text-[10px] text-[var(--v-muted)]">
                      {item.visitCount}×
                    </span>
                  )}
                  {item.historyId && (
                    <button
                      type="button"
                      onMouseDown={(e) => e.preventDefault()}
                      onClick={() =>
                        weaselIpc.send({
                          domain: 'window',
                          payload: {
                            action: 'omniboxPopoverRemoveHistory',
                            id: item.historyId!,
                          },
                        })
                      }
                      className="flex h-5 w-5 items-center justify-center rounded-md text-[var(--v-muted)]/60 opacity-0 transition-opacity group-hover:opacity-100 hover:bg-[var(--v-accent-soft)] hover:text-[var(--v-accent-to)]"
                    >
                      <X className="h-3 w-3" />
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </div>
    );
  }

  /* ------------------------------ PASSWORD --------------------------------- */
  if (kind === 'password') {
    const mode = pwPrompt?.mode || 'save';
    const domain = pwPrompt?.domain || '';
    const items = pwPrompt?.items || [];

    const compactHeader = (titleText: string) => (
      <div className="flex items-center justify-between gap-2 px-2.5 py-1.5">
        <div className="flex min-w-0 items-center gap-2">
          <div className="weasel-accent-gradient flex h-6 w-6 shrink-0 items-center justify-center rounded-md shadow-[0_3px_10px_-3px_var(--v-accent-glow)]">
            <KeyRound className="h-3 w-3 text-white" />
          </div>
          <div className="flex min-w-0 items-baseline gap-1.5 leading-none">
            <span className="truncate text-[11.5px] font-semibold tracking-[-0.01em] text-[var(--v-text)]">
              {titleText}
            </span>
            {domain && (
              <span className="truncate text-[10px] text-[var(--v-muted)]">· {domain}</span>
            )}
          </div>
        </div>
        <button
          type="button"
          title={t('laterBtn')}
          onClick={closeCurrent}
          className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-white/[0.05] text-[var(--v-muted)] transition-all hover:rotate-90 hover:bg-white/[0.12] hover:text-[var(--v-text)] active:scale-90"
        >
          <X className="h-2.5 w-2.5" />
        </button>
      </div>
    );

    if (mode === 'autofill') {
      const chosen = items[selectedPwIdx] || items[0];
      return (
        <motion.div
          key={`pw-autofill-${animKey}`}
          initial={{ opacity: 0, scale: 0.96, y: -8 }}
          animate={{ opacity: 1, scale: 1, y: 0 }}
          transition={spring}
          className={shellClass}
        >
          {compactHeader(t('autofillPromptTitle'))}
          <div className="h-px bg-gradient-to-r from-transparent via-white/10 to-transparent" />
          <div className="flex flex-1 flex-col justify-between px-2.5 py-1.5">
            <div className="space-y-1 overflow-y-auto">
              {items.slice(0, 3).map((item, idx) => (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setSelectedPwIdx(idx)}
                  className={`flex w-full items-center justify-between rounded-md border px-2.5 py-1 text-left transition-all ${
                    idx === selectedPwIdx
                      ? 'border-[var(--v-accent-solid)] bg-white/[0.08]'
                      : 'border-white/10 bg-white/[0.03] hover:bg-white/[0.06]'
                  }`}
                >
                  <div className="min-w-0">
                    <div className="truncate text-[11px] font-medium text-[var(--v-text)]">
                      {item.username || domain}
                    </div>
                  </div>
                  {idx === selectedPwIdx && (
                    <Check className="h-3 w-3 shrink-0 text-[var(--v-accent-to)]" />
                  )}
                </button>
              ))}
            </div>
            <div className="mt-1.5 flex items-center justify-end gap-1.5">
              <button
                type="button"
                onClick={closeCurrent}
                className="rounded-md border border-white/12 bg-white/[0.05] px-2.5 py-0.5 text-[10.5px] font-medium text-[var(--v-muted)] transition-colors hover:bg-white/[0.1] hover:text-[var(--v-text)]"
              >
                {t('laterBtn')}
              </button>
              <button
                type="button"
                disabled={!chosen}
                onClick={() => {
                  if (!chosen || !pwPrompt) return;
                  weaselIpc.send({
                    domain: 'password',
                    payload: {
                      action: 'fill',
                      tab_id: pwPrompt.tabId,
                      username: chosen.username,
                      password: chosen.password,
                    },
                  });
                }}
                className="weasel-accent-gradient rounded-md px-3 py-0.5 text-[10.5px] font-semibold text-white shadow-sm transition-opacity hover:opacity-90 disabled:opacity-40"
              >
                {t('autofillBtn')}
              </button>
            </div>
          </div>
        </motion.div>
      );
    }

    return (
      <motion.div
        key={`pw-save-${animKey}`}
        initial={{ opacity: 0, scale: 0.96, y: -8 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        transition={spring}
        className={shellClass}
      >
        {compactHeader(t('savePasswordPromptTitle'))}
        <div className="h-px bg-gradient-to-r from-transparent via-white/10 to-transparent" />
        <div className="flex flex-1 flex-col justify-between gap-1.5 px-2.5 py-1.5">
          <div className="space-y-1">
            <input
              type="text"
              value={pwUserInput}
              onChange={(e) => setPwUserInput(e.target.value)}
              placeholder={t('usernameLabel')}
              className="w-full rounded-md border border-white/12 bg-black/25 px-2 py-1 text-[11px] leading-tight text-[var(--v-text)] outline-none focus:border-[var(--v-accent-solid)]"
            />
            <div className="flex items-center gap-1 rounded-md border border-white/12 bg-black/25 px-2 py-0 focus-within:border-[var(--v-accent-solid)]">
              <input
                type={pwVisible ? 'text' : 'password'}
                value={pwPassInput}
                onChange={(e) => setPwPassInput(e.target.value)}
                placeholder={t('passwordLabel')}
                className="min-w-0 flex-1 bg-transparent py-1 text-[11px] leading-tight text-[var(--v-text)] outline-none"
              />
              <AnimatedEyeToggle
                visible={pwVisible}
                showLabel={t('showPasswordTooltip')}
                hideLabel={t('hidePasswordTooltip')}
                onClick={() => setPwVisible((v) => !v)}
              />
            </div>
          </div>
          <div className="flex items-center justify-end gap-1.5">
            <button
              type="button"
              onClick={closeCurrent}
              className="rounded-md border border-white/12 bg-white/[0.05] px-2.5 py-0.5 text-[10.5px] font-medium text-[var(--v-muted)] transition-colors hover:bg-white/[0.1] hover:text-[var(--v-text)]"
            >
              {t('laterBtn')}
            </button>
            <button
              type="button"
              disabled={!pwPassInput || !domain}
              onClick={async () => {
                if (!pwPassInput || !domain) return;
                await weaselIpc.request({
                  domain: 'password',
                  payload: {
                    action: 'save',
                    origin: domain,
                    username: pwUserInput.trim(),
                    password: pwPassInput,
                  },
                });
                setPwSavedDone(true);
                setTimeout(() => closeCurrent(), 350);
              }}
              className="weasel-accent-gradient inline-flex items-center gap-1 rounded-md px-3 py-0.5 text-[10.5px] font-semibold text-white shadow-sm transition-opacity hover:opacity-90 disabled:opacity-40"
            >
              {pwSavedDone ? (
                <>
                  <Check className="h-3 w-3" />
                  {t('savedBtn')}
                </>
              ) : (
                t('saveBtn')
              )}
            </button>
          </div>
        </div>
      </motion.div>
    );
  }

  /* ---------------------------------- HID ---------------------------------- */
  if (kind === 'hid') {
    return (
      <motion.div
        key={`hid-${animKey}`}
        initial={{ opacity: 0, scale: 0.96, y: -6 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        transition={spring}
        className={shellClass}
      >
        <HidChooserPopover
          standalone
          request={hidRequest}
          onSelect={(requestId, deviceId) =>
            weaselIpc.send({ domain: 'device', payload: { action: 'select', request_id: requestId, device_id: deviceId } })
          }
          onCancel={(requestId) =>
            weaselIpc.send({ domain: 'device', payload: { action: 'cancel', request_id: requestId } })
          }
        />
      </motion.div>
    );
  }

  /* ------------------------------- Downloads ------------------------------- */
  if (kind === 'downloads') {
    const activeCount = downloads.filter((d) => d.status === 'inprogress').length;
    return (
      <motion.div
        key={`downloads-${animKey}`}
        initial={{ opacity: 0, scale: 0.96, y: 6 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        transition={spring}
        className={shellClass}
      >
        <PopHeader
          icon={<Download className="h-4 w-4" />}
          title={t('downloads')}
          subtitle={
            downloads.length > 0 ? (
              <span className="flex items-center gap-1.5">
                <span>{downloads.length}</span>
                {activeCount > 0 && (
                  <>
                    <span className="opacity-40">•</span>
                    <span className="inline-flex items-center gap-1 text-[var(--v-accent-to)]">
                      <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-[var(--v-accent-to)]" />
                      {activeCount}
                    </span>
                  </>
                )}
              </span>
            ) : undefined
          }
          onClose={closeCurrent}
          closeLabel={t('close')}
        />
        <div className="mx-4 h-px bg-gradient-to-r from-transparent via-white/10 to-transparent" />

        <div className="flex-1 space-y-1.5 overflow-y-auto px-2.5 py-2.5">
          {downloads.length === 0 ? (
            <div className="flex h-full flex-col items-center justify-center gap-3 pb-4 text-center">
              <div className="relative">
                <div className="absolute inset-0 rounded-full bg-[var(--v-accent-glow)] blur-xl" />
                <div className="relative flex h-14 w-14 items-center justify-center rounded-2xl border border-white/10 bg-white/[0.04]">
                  <Download className="h-6 w-6 text-[var(--v-accent-to)]" />
                </div>
              </div>
              <span className="text-[12px] font-medium text-[var(--v-muted)]">{t('noDownloadsYet')}</span>
            </div>
          ) : (
            downloads.map((dl, idx) => {
              const pct =
                dl.totalBytes > 0
                  ? Math.min(100, Math.round((dl.receivedBytes / dl.totalBytes) * 100))
                  : dl.status === 'completed'
                    ? 100
                    : 0;
              const { Icon, tint } = fileVisual(dl.filename);
              const running = dl.status === 'inprogress';
              const paused = dl.status === 'paused';
              const done = dl.status === 'completed';
              const cancelled = dl.status === 'cancelled';
              return (
                <motion.div
                  key={dl.id}
                  initial={{ opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={{ ...spring, delay: Math.min(idx, 6) * 0.03 }}
                  className="group flex items-center gap-3 rounded-xl px-2 py-2 transition-colors hover:bg-white/[0.045]"
                >
                  <div
                    className="relative flex h-10 w-10 shrink-0 items-center justify-center rounded-[10px]"
                    style={{ background: `${tint}1f`, boxShadow: `inset 0 0 0 1px ${tint}33` }}
                  >
                    <Icon className="h-[18px] w-[18px]" style={{ color: tint }} />
                    {done && (
                      <span className="absolute -bottom-1 -right-1 flex h-4 w-4 items-center justify-center rounded-full bg-[#10b981] ring-2 ring-[var(--v-surface)]">
                        <Check className="h-2.5 w-2.5 text-white" strokeWidth={3} />
                      </span>
                    )}
                  </div>

                  <div className="min-w-0 flex-1">
                    <div
                      className={`truncate text-[12.5px] font-medium ${cancelled ? 'text-[var(--v-muted)] line-through' : 'text-[var(--v-text)]'}`}
                      title={dl.filename}
                    >
                      {dl.filename}
                    </div>
                    {(running || paused) && (
                      <div className="relative mt-1.5 h-[5px] w-full overflow-hidden rounded-full bg-white/[0.08]">
                        <motion.div
                          className="weasel-accent-gradient relative h-full overflow-hidden rounded-full"
                          animate={{ width: `${Math.max(pct, 3)}%` }}
                          transition={{ duration: 0.35, ease: 'easeOut' }}
                        >
                          {running && (
                            <span className="weasel-shimmer absolute inset-y-0 left-0 w-1/3 bg-gradient-to-r from-transparent via-white/45 to-transparent" />
                          )}
                        </motion.div>
                      </div>
                    )}
                    <div className="mt-1 flex items-center gap-1.5 text-[10.5px] text-[var(--v-muted)]">
                      {done ? (
                        <span>{formatBytes(dl.totalBytes || dl.receivedBytes)} · {t('completed')}</span>
                      ) : cancelled ? (
                        <span>{t('cancelled')}</span>
                      ) : (
                        <>
                          <span className="font-mono">
                            {formatBytes(dl.receivedBytes)}
                            {dl.totalBytes > 0 ? ` / ${formatBytes(dl.totalBytes)}` : ''}
                          </span>
                          <span className="opacity-40">•</span>
                          {paused ? (
                            <span className="text-amber-300">{t('paused')}</span>
                          ) : (
                            <span className="font-mono text-[var(--v-accent-to)]">
                              {dl.speedBytesPerSec > 0 ? `${formatBytes(dl.speedBytesPerSec)}/s` : `${pct}%`}
                            </span>
                          )}
                        </>
                      )}
                    </div>
                  </div>

                  <div className="flex shrink-0 items-center gap-1">
                    {(running || paused) && (
                      <>
                        <button
                          type="button"
                          title={paused ? t('resume') : t('pause')}
                          onClick={() =>
                            paused
                              ? weaselIpc.send({ domain: 'download', payload: { action: 'resume', download_id: dl.id } })
                              : weaselIpc.send({ domain: 'download', payload: { action: 'pause', download_id: dl.id } })
                          }
                          className="flex h-7 w-7 items-center justify-center rounded-full bg-white/[0.06] text-[var(--v-text)] transition-all hover:bg-white/[0.14] active:scale-90"
                        >
                          {paused ? <Play className="h-3 w-3" /> : <Pause className="h-3 w-3" />}
                        </button>
                        <button
                          type="button"
                          title={t('cancel')}
                          onClick={() =>
                            weaselIpc.send({ domain: 'download', payload: { action: 'cancel', download_id: dl.id } })
                          }
                          className="flex h-7 w-7 items-center justify-center rounded-full bg-white/[0.06] text-[var(--v-muted)] transition-all hover:bg-rose-500/20 hover:text-rose-300 active:scale-90"
                        >
                          <X className="h-3 w-3" />
                        </button>
                      </>
                    )}
                    {done && (
                      <button
                        type="button"
                        title={t('showInFolder')}
                        onClick={() =>
                          weaselIpc.send({ domain: 'download', payload: { action: 'revealInFolder', download_id: dl.id } })
                        }
                        className="flex h-7 w-7 items-center justify-center rounded-full bg-white/[0.06] text-[var(--v-accent-to)] opacity-70 transition-all hover:bg-white/[0.14] hover:opacity-100 group-hover:opacity-100 active:scale-90"
                      >
                        <FolderOpen className="h-3.5 w-3.5" />
                      </button>
                    )}
                  </div>
                </motion.div>
              );
            })
          )}
        </div>
      </motion.div>
    );
  }

  /* --------------------------------- Media --------------------------------- */
  const host = hostOf(mediaUrl);
  const fillPct = (volumeBoost / 400) * 100;
  const sendBoost = (gain: number, bass: boolean) =>
    weaselIpc.send({
      domain: 'media',
      payload: { action: 'setVolumeBoost', tab_id: mediaTabId, gain_percent: gain, bass_boost: bass },
    });

  const toggles: Array<{
    key: string;
    label: string;
    Icon: React.ElementType;
    active: boolean;
    onClick: () => void;
  }> = [
    {
      key: 'bass',
      label: t('bassBoost'),
      Icon: Volume2,
      active: bassBoost,
      onClick: () => {
        const next = !bassBoost;
        setBassBoost(next);
        sendBoost(volumeBoost, next);
      },
    },
    {
      key: 'mute',
      label: muted ? t('unmuteTab') : t('muteTab'),
      Icon: VolumeX,
      active: muted,
      onClick: () => {
        const next = !muted;
        setMuted(next);
        weaselIpc.send({ domain: 'media', payload: { action: 'setMuted', tab_id: mediaTabId, muted: next } });
      },
    },
    {
      key: 'audio',
      label: t('audioOnly'),
      Icon: Radio,
      active: audioOnly,
      onClick: () => {
        const next = !audioOnly;
        setAudioOnly(next);
        weaselIpc.send({ domain: 'media', payload: { action: 'setAudioOnly', tab_id: mediaTabId, enabled: next } });
      },
    },
    {
      key: 'pip',
      label: 'PiP',
      Icon: PictureInPicture2,
      active: false,
      onClick: () => weaselIpc.send({ domain: 'media', payload: { action: 'togglePip', tab_id: mediaTabId } }),
    },
  ];

  return (
    <motion.div
      key={`media-${animKey}`}
      initial={{ opacity: 0, scale: 0.96, y: -6 }}
      animate={{ opacity: 1, scale: 1, y: 0 }}
      transition={spring}
      className={shellClass}
    >
      <PopHeader
        icon={<Headphones className="h-4 w-4" />}
        title={t('mediaEngine')}
        subtitle={
          host ? (
            <span className="flex items-center gap-1.5">
              <span className="flex h-3.5 w-3.5 items-center justify-center rounded-[4px] bg-white/10 text-[8px] font-bold uppercase text-[var(--v-text)]">
                {host[0]}
              </span>
              {host}
            </span>
          ) : undefined
        }
        onClose={closeCurrent}
        closeLabel={t('close')}
      />

      <div className="flex flex-1 flex-col gap-2.5 px-3.5 pb-3">
        {/* Volume booster */}
        <div className="weasel-pop-tile rounded-xl px-3 pb-3 pt-2.5">
          <div className="mb-2.5 flex items-center justify-between">
            <span className="text-[11.5px] font-medium text-[var(--v-muted)]">{t('volumeBooster')}</span>
            <div className="flex items-center gap-1.5">
              {volumeBoost !== 100 && (
                <button
                  type="button"
                  title={t('reset')}
                  onClick={() => {
                    setVolumeBoost(100);
                    sendBoost(100, bassBoost);
                  }}
                  className="flex h-5 w-5 items-center justify-center rounded-full text-[var(--v-muted)] transition-colors hover:bg-white/10 hover:text-[var(--v-text)]"
                >
                  <RotateCcw className="h-3 w-3" />
                </button>
              )}
              <span className="weasel-accent-gradient rounded-full px-2 py-[1px] font-mono text-[11px] font-bold tabular-nums">
                {volumeBoost}%
              </span>
            </div>
          </div>
          <input
            type="range"
            min={0}
            max={400}
            step={5}
            value={volumeBoost}
            style={{ ['--fill' as string]: `${fillPct}%` } as React.CSSProperties}
            onChange={(e) => {
              const v = Number(e.target.value);
              setVolumeBoost(v);
              sendBoost(v, bassBoost);
            }}
            className="weasel-range"
          />
          <div className="mt-1.5 flex justify-between font-mono text-[9px] text-[var(--v-muted)]/60">
            <span>0</span>
            <span>100</span>
            <span>200</span>
            <span>300</span>
            <span>400</span>
          </div>
        </div>

        {/* Toggle tiles */}
        <div className="grid grid-cols-4 gap-2">
          {toggles.map(({ key, label, Icon, active, onClick }) => (
            <button
              key={key}
              type="button"
              data-active={active}
              onClick={onClick}
              title={label}
              className="weasel-pop-tile flex flex-col items-center justify-center gap-1 rounded-xl px-1 py-2"
            >
              <Icon className={`h-4 w-4 ${active ? 'text-[var(--v-accent-to)]' : 'text-[var(--v-text)]/80'}`} />
              <span
                className={`line-clamp-2 w-full text-center text-[9.5px] font-medium leading-[1.15] ${active ? 'text-[var(--v-accent-to)]' : 'text-[var(--v-muted)]'}`}
              >
                {label}
              </span>
            </button>
          ))}
        </div>

        {/* Weasel Audio Studio 2.0 — 5-Band Real-Time Equalizer */}
        <div className="weasel-pop-tile rounded-xl px-3 py-2.5">
          <div className="mb-2 flex items-center justify-between gap-1">
            <span className="text-[11px] font-medium text-[var(--v-muted)]">{t('studioEqTitle')}</span>
            <div className="flex items-center gap-1">
              {(
                [
                  { id: 'flat', label: t('eqFlat'), bands: [0, 0, 0, 0, 0] },
                  { id: 'music', label: t('eqMusic'), bands: [3, 1, 0, 2, 4] },
                  { id: 'bass', label: t('eqBass'), bands: [7, 4, 0, -1, 1] },
                  { id: 'podcast', label: t('eqVoice'), bands: [-3, 1, 4, 3, -1] },
                  { id: 'game', label: t('eqGame'), bands: [4, 1, -1, 3, 5] },
                ] as const
              ).map((p) => (
                <button
                  key={p.id}
                  type="button"
                  onClick={() => {
                    const next: [number, number, number, number, number] = [
                      p.bands[0],
                      p.bands[1],
                      p.bands[2],
                      p.bands[3],
                      p.bands[4],
                    ];
                    setEqPreset(p.id);
                    setEqBands(next);
                    weaselIpc.send({
                      domain: 'media',
                      payload: { action: 'setEqualizer', tab_id: mediaTabId, bands: next, preset: p.id },
                    });
                  }}
                  className={`rounded-md px-1.5 py-0.5 text-[9.5px] font-medium transition-colors ${
                    eqPreset === p.id
                      ? 'weasel-accent-gradient'
                      : 'bg-white/[0.06] text-[var(--v-muted)] hover:bg-white/[0.12] hover:text-[var(--v-text)]'
                  }`}
                >
                  {p.label}
                </button>
              ))}
            </div>
          </div>

          <div className="grid grid-cols-5 gap-1.5">
            {(['60Hz', '230Hz', '910Hz', '3.6k', '14k'] as const).map((lbl, idx) => {
              const val = eqBands[idx];
              return (
                <div key={lbl} className="flex flex-col items-center gap-1">
                  <span className="font-mono text-[9px] tabular-nums text-[var(--v-accent-to)]">
                    {val > 0 ? `+${val}` : val}
                  </span>
                  <input
                    type="range"
                    min={-12}
                    max={12}
                    step={1}
                    value={val}
                    aria-label={`${lbl} EQ`}
                    onChange={(e) => {
                      const next: [number, number, number, number, number] = [...eqBands] as [
                        number,
                        number,
                        number,
                        number,
                        number,
                      ];
                      next[idx] = Number(e.target.value);
                      setEqBands(next);
                      setEqPreset('custom');
                      weaselIpc.send({
                        domain: 'media',
                        payload: { action: 'setEqualizer', tab_id: mediaTabId, bands: next, preset: 'custom' },
                      });
                    }}
                    className="h-1.5 w-full cursor-pointer appearance-none rounded-full bg-white/10 accent-[var(--v-accent-solid)]"
                  />
                  <span className="font-mono text-[8.5px] text-[var(--v-muted)]/75">{lbl}</span>
                </div>
              );
            })}
          </div>
        </div>

        {/* Transport */}
        <div className="mt-auto flex items-center justify-center gap-4 pt-1">
          <button
            type="button"
            onClick={() =>
              weaselIpc.send({ domain: 'media', payload: { action: 'transport', tab_id: mediaTabId, control: 'previous' } })
            }
            className="flex h-9 w-9 items-center justify-center rounded-full text-[var(--v-text)]/85 transition-all hover:bg-white/[0.08] hover:text-[var(--v-text)] active:scale-90"
          >
            <SkipBack className="h-4 w-4" fill="currentColor" />
          </button>
          <button
            type="button"
            onClick={() =>
              weaselIpc.send({ domain: 'media', payload: { action: 'transport', tab_id: mediaTabId, control: 'playPause' } })
            }
            className="weasel-accent-gradient flex h-11 w-11 items-center justify-center rounded-full shadow-[0_8px_22px_-6px_var(--v-accent-glow)] ring-4 ring-[var(--v-accent-soft)] transition-transform hover:scale-105 active:scale-95"
          >
            <Play className="ml-0.5 h-4 w-4" fill="currentColor" />
          </button>
          <button
            type="button"
            onClick={() =>
              weaselIpc.send({ domain: 'media', payload: { action: 'transport', tab_id: mediaTabId, control: 'next' } })
            }
            className="flex h-9 w-9 items-center justify-center rounded-full text-[var(--v-text)]/85 transition-all hover:bg-white/[0.08] hover:text-[var(--v-text)] active:scale-90"
          >
            <SkipForward className="h-4 w-4" fill="currentColor" />
          </button>
        </div>
      </div>
    </motion.div>
  );
};

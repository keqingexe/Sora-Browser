import React, { useEffect, useState } from 'react';
import { Activity, Cpu, Moon, Play, Volume2, VolumeX, X } from 'lucide-react';
import type { BrowserTab } from '../types/browser';
import { weaselIpc } from '../ipc/weaselBridge';
import { useTranslation } from '../i18n/LanguageContext';

interface TaskManagerModalProps {
  isOpen: boolean;
  tabs: BrowserTab[];
  activeTabId: string;
  onClose: () => void;
  onSelectTab: (tabId: string) => void;
  onToggleMuteTab: (tabId: string) => void;
  onSleepTab: (tabId: string) => void;
  onWakeTab: (tabId: string) => void;
  onCloseTab: (tabId: string) => void;
  onSleepInactive: () => void;
}

interface ProcessMemInfo {
  pid: number;
  kind: 'browser' | 'gpu' | 'utility' | 'renderer' | string;
  pssMb: number;
}

interface SystemMemStats {
  pssMb: number;
  rssMb: number;
  rendererPssMb?: number;
  rendererCount?: number;
  processCount: number;
  processes?: ProcessMemInfo[];
  platform: string;
}

export const TaskManagerModal: React.FC<TaskManagerModalProps> = ({
  isOpen,
  tabs,
  activeTabId,
  onClose,
  onSelectTab,
  onToggleMuteTab,
  onSleepTab,
  onWakeTab,
  onCloseTab,
  onSleepInactive,
}) => {
  const { t } = useTranslation();
  const [stats, setStats] = useState<SystemMemStats | null>(null);

  useEffect(() => {
    if (!isOpen) return;
    let cancelled = false;
    const poll = () => {
      weaselIpc
        .request<SystemMemStats>({ domain: 'settings', payload: { action: 'getSystemStats' } })
        .then((res) => {
          if (!cancelled && res) setStats(res);
        })
        .catch(() => {});
    };
    poll();
    const timer = window.setInterval(poll, 2000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [isOpen]);

  useEffect(() => {
    if (!isOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [isOpen, onClose]);

  const awakeCount = tabs.filter((tab) => tab.lifecycle !== 'sleeping').length;
  const sleepingCount = tabs.filter((tab) => tab.lifecycle === 'sleeping').length;

  // Distribute real renderer PSS across awake tabs proportionally by workload weight
  const tabRamMap = React.useMemo(() => {
    const map = new Map<string, number>();
    const totalRendererMb = stats?.rendererPssMb && stats.rendererPssMb > 0 ? stats.rendererPssMb : 0;
    const weights: Array<{ id: string; w: number }> = [];
    for (const tab of tabs) {
      if (tab.lifecycle === 'sleeping') {
        map.set(tab.id, 0);
        continue;
      }
      const isInternal = tab.url.startsWith('weasel://');
      let w = isInternal ? 0.35 : 1.0;
      if (tab.id === activeTabId) w += 0.45;
      if (tab.hasActiveVideo || tab.isAudible) w += 0.65;
      weights.push({ id: tab.id, w });
    }
    const sumW = weights.reduce((acc, item) => acc + item.w, 0) || 1;
    for (const item of weights) {
      const mb =
        totalRendererMb > 0
          ? (totalRendererMb * item.w) / sumW
          : (tabs.find((x) => x.id === item.id)?.estimatedRamMb ?? 48);
      map.set(item.id, Math.round(mb * 10) / 10);
    }
    return map;
  }, [tabs, activeTabId, stats?.rendererPssMb]);

  if (!isOpen) return null;

  const kindLabel = (kind: string) => {
    if (kind === 'browser') return 'Weasel Core';
    if (kind === 'gpu') return 'GPU';
    if (kind === 'renderer') return 'Renderer';
    if (kind === 'utility') return 'Network / Utility';
    return kind;
  };

  return (
    <div
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-md p-4"
    >
      <div className="flex max-h-[82vh] w-full max-w-2xl flex-col overflow-hidden rounded-2xl border border-white/15 bg-[var(--v-surface)] shadow-2xl">
        {/* Header */}
        <div className="flex items-center justify-between gap-3 border-b border-white/10 px-5 py-3.5">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-xl bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]">
              <Activity className="h-4 w-4" />
            </div>
            <div>
              <h2 className="text-sm font-semibold text-[var(--v-text)]">{t('taskManagerTitle')}</h2>
              <p className="text-[11px] text-[var(--v-muted)]">
                Shift+Esc · {awakeCount} {t('activeTabsLabel')} · {sleepingCount} {t('sleepingTabsLabel')}
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onSleepInactive}
              className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/[0.06] px-3 py-1.5 text-xs font-medium text-[var(--v-text)] transition-colors hover:border-[var(--v-accent-solid)] hover:bg-white/[0.1]"
            >
              <Moon className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
              {t('sleepInactiveTabs')}
            </button>
            <button
              type="button"
              onClick={onClose}
              className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        {/* Live RAM Bar */}
        <div className="grid grid-cols-3 gap-2.5 border-b border-white/10 bg-white/[0.02] px-5 py-3">
          <div className="rounded-xl border border-white/10 bg-white/[0.04] px-3 py-2">
            <div className="text-[10px] uppercase tracking-wider text-[var(--v-muted)]">
              {t('realRamUsage')}
            </div>
            <div className="mt-0.5 flex items-baseline gap-1 text-base font-bold text-[#34D399]">
              <Cpu className="h-3.5 w-3.5 shrink-0" />
              {stats && stats.pssMb > 0 ? `${stats.pssMb.toFixed(1)} MB` : `${tabs.length} tab`}
            </div>
          </div>
          <div className="rounded-xl border border-white/10 bg-white/[0.04] px-3 py-2">
            <div className="text-[10px] uppercase tracking-wider text-[var(--v-muted)]">
              {t('processCount')}
            </div>
            <div className="mt-0.5 text-base font-bold text-[var(--v-text)]">
              {stats ? stats.processCount : '—'}
            </div>
          </div>
          <div className="rounded-xl border border-white/10 bg-white/[0.04] px-3 py-2">
            <div className="text-[10px] uppercase tracking-wider text-[var(--v-muted)]">
              {t('openTabsCount')}
            </div>
            <div className="mt-0.5 text-base font-bold text-[var(--v-accent-to)]">
              {tabs.length}
            </div>
          </div>
        </div>

        {/* Tab List */}
        <div className="flex-1 overflow-y-auto divide-y divide-white/[0.06] px-3 py-2">
          {tabs.map((tab) => {
            const isCurrent = tab.id === activeTabId;
            return (
              <div
                key={tab.id}
                className={`flex items-center justify-between gap-3 rounded-xl px-3 py-2.5 transition-colors hover:bg-white/[0.05] ${
                  isCurrent ? 'bg-[var(--v-accent-soft)]/40' : ''
                }`}
              >
                <button
                  type="button"
                  onClick={() => {
                    onSelectTab(tab.id);
                    onClose();
                  }}
                  className="flex min-w-0 flex-1 items-center gap-2.5 text-left"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="truncate text-xs font-medium text-[var(--v-text)]">
                        {tab.title || tab.url}
                      </span>
                      {isCurrent && (
                        <span className="shrink-0 rounded-full bg-[var(--v-accent-soft)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--v-accent-to)]">
                          {t('activeLabel')}
                        </span>
                      )}
                      {tab.lifecycle === 'sleeping' && (
                        <span className="shrink-0 rounded-full bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-amber-300">
                          {t('sleepingLabel')}
                        </span>
                      )}
                      {tab.isMuted && (
                        <span className="shrink-0 rounded-full bg-rose-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-rose-300">
                          Muted
                        </span>
                      )}
                    </div>
                    <div className="truncate text-[11px] text-[var(--v-muted)]">{tab.url}</div>
                  </div>
                </button>

                <span
                  className={`shrink-0 rounded-lg px-2 py-0.5 font-mono text-[11px] font-semibold tabular-nums ${
                    tab.lifecycle === 'sleeping'
                      ? 'bg-emerald-500/10 text-emerald-300'
                      : 'bg-white/[0.06] text-[var(--v-text)]'
                  }`}
                >
                  {(tabRamMap.get(tab.id) ?? 0).toFixed(1)} MB
                </span>

                <div className="flex shrink-0 items-center gap-1">
                  <button
                    type="button"
                    onClick={() => onToggleMuteTab(tab.id)}
                    title={tab.isMuted ? t('unmuteTab') : t('muteTab')}
                    className={`flex h-7 w-7 items-center justify-center rounded-lg border border-white/10 transition-colors ${
                      tab.isMuted
                        ? 'bg-rose-500/15 text-rose-300 hover:bg-rose-500/25'
                        : 'bg-white/[0.04] text-[var(--v-muted)] hover:bg-white/[0.1] hover:text-[var(--v-text)]'
                    }`}
                  >
                    {tab.isMuted ? (
                      <VolumeX className="h-3.5 w-3.5" />
                    ) : (
                      <Volume2 className="h-3.5 w-3.5" />
                    )}
                  </button>
                  {tab.lifecycle === 'sleeping' ? (
                    <button
                      type="button"
                      onClick={() => onWakeTab(tab.id)}
                      title={t('wakeTab')}
                      className="flex h-7 w-7 items-center justify-center rounded-lg border border-white/10 bg-white/[0.04] text-emerald-400 transition-colors hover:bg-emerald-500/20"
                    >
                      <Play className="h-3.5 w-3.5" />
                    </button>
                  ) : (
                    !isCurrent && (
                      <button
                        type="button"
                        onClick={() => onSleepTab(tab.id)}
                        title={t('sleepTab')}
                        className="flex h-7 w-7 items-center justify-center rounded-lg border border-white/10 bg-white/[0.04] text-amber-300 transition-colors hover:bg-amber-500/20"
                      >
                        <Moon className="h-3.5 w-3.5" />
                      </button>
                    )
                  )}
                  <button
                    type="button"
                    onClick={() => onCloseTab(tab.id)}
                    title={t('closeTab')}
                    className="flex h-7 w-7 items-center justify-center rounded-lg border border-white/10 bg-white/[0.04] text-[var(--v-muted)] transition-colors hover:bg-rose-500/20 hover:text-rose-300"
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            );
          })}

          {stats?.processes && stats.processes.length > 0 && (
            <div className="pt-3 mt-2">
              <div className="px-3 pb-1.5 text-[10px] font-semibold uppercase tracking-wider text-[var(--v-muted)]">
                {t('processCount')} ({stats.processes.length}) · Live PSS
              </div>
              <div className="grid grid-cols-2 gap-1.5 px-2 pb-2">
                {stats.processes.map((proc) => (
                  <div
                    key={proc.pid}
                    className="flex items-center justify-between rounded-xl border border-white/[0.08] bg-white/[0.03] px-3 py-1.5 text-[11px]"
                  >
                    <span className="truncate text-[var(--v-muted)]">
                      <span className="font-medium text-[var(--v-text)]">{kindLabel(proc.kind)}</span>{' '}
                      <span className="font-mono text-[10px] opacity-70">#{proc.pid}</span>
                    </span>
                    <span className="font-mono font-semibold text-[#34D399] tabular-nums">
                      {proc.pssMb.toFixed(1)} MB
                    </span>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};

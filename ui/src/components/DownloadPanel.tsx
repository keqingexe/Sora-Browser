import React from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import { Download, FolderOpen, Pause, Play, X } from 'lucide-react';
import { useTranslation } from '../i18n/LanguageContext';
import type { DownloadEntry } from '../types/browser';

interface DownloadPanelProps {
  isOpen: boolean;
  downloads: DownloadEntry[];
  onClose: () => void;
  onTogglePause: (id: string) => void;
  onCancel: (id: string) => void;
  onRevealInFolder: (id: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export const DownloadPanel: React.FC<DownloadPanelProps> = ({
  isOpen,
  downloads,
  onClose,
  onTogglePause,
  onCancel,
  onRevealInFolder,
}) => {
  const { t } = useTranslation();
  return (
    <AnimatePresence>
      {isOpen && (
        <motion.div
          key="download-panel"
          data-popover-trigger="true"
          initial={{ opacity: 0, y: -8, scale: 0.97 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: -6, scale: 0.97 }}
          transition={{ type: 'spring', stiffness: 380, damping: 32 }}
          className="fixed left-[246px] bottom-4 z-50 w-80 overflow-hidden rounded-2xl border border-white/15 bg-[var(--v-surface)]/92 backdrop-blur-xl text-[var(--v-text)] shadow-2xl"
        >
          <div className="flex items-center justify-between border-b border-white/10 px-4 py-3">
            <div className="flex items-center gap-2">
              <Download className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
              <span className="font-serif text-sm font-medium text-[var(--v-text)]">{t('downloads')}</span>
            </div>
            <button
              onClick={onClose}
              className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>

          <div className="max-h-80 space-y-2 overflow-y-auto p-3">
            {downloads.length === 0 ? (
              <div className="py-10 text-center text-xs text-[var(--v-muted)]">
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
                    className="rounded-xl border border-white/10 bg-white/[0.05] p-3"
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0 flex-1">
                        <div className="truncate text-xs font-medium text-[var(--v-text)]">
                          {dl.filename}
                        </div>
                        <div className="mt-0.5 text-[10.5px] text-[var(--v-muted)]">
                          {dl.status === 'completed'
                            ? `${formatBytes(dl.totalBytes || dl.receivedBytes)} · ${t('completed')}`
                            : dl.status === 'cancelled'
                              ? t('cancelled')
                              : `${pct}% · ${formatBytes(dl.receivedBytes)}${dl.totalBytes ? ` / ${formatBytes(dl.totalBytes)}` : ''}${dl.speedBytesPerSec ? ` · ${formatBytes(dl.speedBytesPerSec)}/s` : ''}`}
                        </div>
                      </div>

                      <div className="flex items-center gap-1">
                        {dl.status === 'completed' ? (
                          <button
                            onClick={() => onRevealInFolder(dl.id)}
                            title={t('showInFolder')}
                            className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-accent-to)] hover:bg-white/[0.08]"
                          >
                            <FolderOpen className="h-3.5 w-3.5" />
                          </button>
                        ) : dl.status !== 'cancelled' ? (
                          <>
                            <button
                              onClick={() => onTogglePause(dl.id)}
                              title={dl.status === 'paused' ? t('resume') : t('pause')}
                              className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]"
                            >
                              {dl.status === 'paused' ? (
                                <Play className="h-3 w-3" />
                              ) : (
                                <Pause className="h-3 w-3" />
                              )}
                            </button>
                            <button
                              onClick={() => onCancel(dl.id)}
                              title={t('cancel')}
                              className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-[var(--v-accent-from)] hover:text-[var(--v-accent-contrast)]"
                            >
                              <X className="h-3 w-3" />
                            </button>
                          </>
                        ) : null}
                      </div>
                    </div>

                    {dl.status !== 'completed' && dl.status !== 'cancelled' && (
                      <div className="mt-2.5 h-1 w-full overflow-hidden rounded-full bg-white/10">
                        <div
                          style={{ width: `${pct}%` }}
                          className="h-full rounded-full magpie-accent-gradient transition-all duration-300"
                        />
                      </div>
                    )}
                  </div>
                );
              })
            )}
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};

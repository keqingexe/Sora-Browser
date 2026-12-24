import React from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import {
  Headphones,
  PictureInPicture2,
  Play,
  SkipBack,
  SkipForward,
  Sliders,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import { useTranslation } from '../i18n/LanguageContext';
import type { BrowserTab } from '../types/browser';

interface MediaControlPopoverProps {
  isOpen: boolean;
  sidebarCollapsed?: boolean;
  tab: BrowserTab;
  onClose: () => void;
  onVolumeChange: (percent: number, bassBoost: boolean) => void;
  onToggleMute: () => void;
  onToggleAudioOnly: () => void;
  onTogglePip: () => void;
  onTransport: (control: 'playPause' | 'next' | 'previous') => void;
}

export const MediaControlPopover: React.FC<MediaControlPopoverProps> = ({
  isOpen,
  sidebarCollapsed = false,
  tab,
  onClose,
  onVolumeChange,
  onToggleMute,
  onToggleAudioOnly,
  onTogglePip,
  onTransport,
}) => {
  const { t } = useTranslation();
  const volume = tab.volumePercent ?? 100;
  const bassBoost = Boolean(tab.bassBoost);
  const audioOnly = Boolean(tab.audioOnly);
  const isMuted = Boolean(tab.isMuted);

  return (
    <AnimatePresence>
      {isOpen && (
        <motion.div
          key="media-popover"
          data-popover-trigger="true"
          initial={{ opacity: 0, x: -12, scale: 0.98 }}
          animate={{ opacity: 1, x: 0, scale: 1 }}
          exit={{ opacity: 0, x: -10, scale: 0.98 }}
          transition={{ type: 'spring', stiffness: 380, damping: 32 }}
          className={`fixed ${
            sidebarCollapsed ? 'left-[72px]' : 'left-[246px]'
          } top-[86px] z-50 w-[336px] overflow-hidden rounded-2xl border border-white/15 bg-[var(--v-surface)]/92 backdrop-blur-xl p-4 text-[var(--v-text)] shadow-2xl`}
        >
          {/* Header */}
          <div className="flex items-center justify-between border-b border-white/10 pb-3">
            <div className="min-w-0 pr-2">
              <div className="flex items-center gap-2">
                <Headphones className="h-4 w-4 shrink-0 text-[var(--v-accent-to)]" />
                <span className="font-serif text-[15px] font-medium text-[var(--v-text)]">
                  {t('mediaEngine')}
                </span>
              </div>
              <p className="mt-0.5 truncate text-xs text-[var(--v-muted)]">{tab.title}</p>
            </div>
            <button
              onClick={onClose}
              className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]"
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          {/* OS Media Session Transport Controls */}
          <div className="mt-3.5 flex items-center justify-between rounded-xl border border-white/10 bg-white/[0.05] px-3 py-2">
            <span className="text-xs text-[var(--v-muted)]">{t('playbackControl')}</span>
            <div className="flex items-center gap-1">
              <button
                onClick={() => onTransport('previous')}
                title={t('previousTrack')}
                className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]"
              >
                <SkipBack className="h-3.5 w-3.5" />
              </button>
              <button
                onClick={() => onTransport('playPause')}
                title={t('playPauseTrack')}
                className="flex h-8 w-8 items-center justify-center rounded-lg magpie-accent-gradient shadow-md transition-opacity hover:opacity-90"
              >
                <Play className="h-3.5 w-3.5 fill-current" />
              </button>
              <button
                onClick={() => onTransport('next')}
                title={t('nextTrack')}
                className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]"
              >
                <SkipForward className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>

          {/* Volume Booster (0% - 300% Web Audio GainNode) */}
          <div className="mt-3.5 rounded-xl border border-white/10 bg-white/[0.05] p-3">
            <div className="flex items-center justify-between text-xs">
              <button
                onClick={onToggleMute}
                className="flex items-center gap-2 font-medium text-[var(--v-text)] hover:text-[var(--v-accent-to)]"
              >
                {isMuted ? (
                  <VolumeX className="h-4 w-4 text-[var(--v-muted)]" />
                ) : (
                  <Volume2 className="h-4 w-4 text-[var(--v-accent-to)]" />
                )}
                <span>{t('volumeBooster')}</span>
              </button>
              <div className="flex items-center gap-2">
                <span className="font-mono text-xs text-[var(--v-accent-to)]">
                  {isMuted ? '0%' : `${volume}%`}
                </span>
                {volume !== 100 && (
                  <button
                    onClick={() => onVolumeChange(100, bassBoost)}
                    className="rounded px-1.5 py-0.5 text-[10px] text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]"
                  >
                    {t('reset')}
                  </button>
                )}
              </div>
            </div>

            <input
              type="range"
              min={0}
              max={300}
              step={5}
              value={isMuted ? 0 : volume}
              onChange={(e) => onVolumeChange(Number(e.target.value), bassBoost)}
              className="mt-3 h-1.5 w-full cursor-pointer appearance-none rounded-full bg-white/10 accent-[var(--v-accent-solid)]"
            />

            <div className="mt-1.5 flex justify-between font-mono text-[10px] text-[var(--v-muted)]/70">
              <span>0%</span>
              <span>100%</span>
              <span>200%</span>
              <span>300%</span>
            </div>

            {/* Bass Boost Toggle */}
            <div className="mt-3 flex items-center justify-between border-t border-white/10 pt-2.5">
              <span className="flex items-center gap-2 text-xs text-[var(--v-muted)]">
                <Sliders className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
                {t('bassBoost')}
              </span>
              <button
                onClick={() => onVolumeChange(volume, !bassBoost)}
                className={`relative h-5 w-9 rounded-full transition-colors ${
                  bassBoost ? 'magpie-accent-gradient' : 'bg-white/10'
                }`}
              >
                <span
                  className={`absolute top-0.5 h-4 w-4 rounded-full bg-white transition-transform ${
                    bassBoost ? 'left-[18px]' : 'left-0.5'
                  }`}
                />
              </button>
            </div>
          </div>

          {/* Audio-Only Mode & Picture-in-Picture */}
          <div className="mt-3 grid grid-cols-2 gap-2">
            <button
              onClick={onToggleAudioOnly}
              className={`flex items-center justify-center gap-2 rounded-xl border px-3 py-2.5 text-xs font-medium transition-colors ${
                audioOnly
                  ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                  : 'border-white/10 bg-white/[0.05] text-[var(--v-muted)] hover:border-[var(--v-accent-border)] hover:bg-white/[0.09] hover:text-[var(--v-text)]'
              }`}
            >
              <Headphones className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
              <span>{t('audioOnly')}</span>
            </button>

            <button
              onClick={onTogglePip}
              className="flex items-center justify-center gap-2 rounded-xl border border-white/10 bg-white/[0.05] px-3 py-2.5 text-xs font-medium text-[var(--v-muted)] transition-colors hover:border-[var(--v-accent-border)] hover:bg-white/[0.09] hover:text-[var(--v-text)]"
            >
              <PictureInPicture2 className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
              <span>{t('pipWindow')}</span>
            </button>
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};

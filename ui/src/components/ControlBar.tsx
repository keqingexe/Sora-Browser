import React, { useEffect, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import {
  ArrowLeft,
  ArrowRight,
  Bookmark,
  Download,
  Headphones,
  Menu,
  Puzzle,
  RotateCw,
  Shield,
  ShieldOff,
  Star,
  X,
} from 'lucide-react';
import type { BrowserTab } from '../types/browser';

interface ControlBarProps {
  activeTab: BrowserTab;
  isBookmarked: boolean;
  shieldEnabled: boolean;
  blockedTrackers: number;
  bookmarksOpen: boolean;
  downloadsOpen: boolean;
  mediaOpen: boolean;
  onNavigate: (input: string) => void;
  onBack: () => void;
  onForward: () => void;
  onReload: () => void;
  onToggleBookmark: () => void;
  onToggleShield: () => void;
  onToggleMedia: () => void;
  onToggleBookmarks: () => void;
  onToggleDownloads: () => void;
  onOpenExtensions: () => void;
  onOpenMenu: () => void;
}

export const ControlBar: React.FC<ControlBarProps> = ({
  activeTab,
  isBookmarked,
  shieldEnabled,
  blockedTrackers,
  bookmarksOpen,
  downloadsOpen,
  mediaOpen,
  onNavigate,
  onBack,
  onForward,
  onReload,
  onToggleBookmark,
  onToggleShield,
  onToggleMedia,
  onToggleBookmarks,
  onToggleDownloads,
  onOpenExtensions,
  onOpenMenu,
}) => {
  const [inputValue, setInputValue] = useState(activeTab.url);

  useEffect(() => {
    setInputValue(activeTab.url === 'magpie://newtab' ? '' : activeTab.url);
  }, [activeTab.id, activeTab.url]);

  const canGoBack = activeTab.historyIndex > 0;
  const canGoForward = activeTab.historyIndex + 1 < activeTab.history.length;

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = inputValue.trim();
    if (!trimmed) return;
    onNavigate(trimmed);
  };

  return (
    <div className="relative z-20 flex h-[48px] w-full shrink-0 items-center justify-between gap-3 border-b border-white/[0.06] bg-[#232024] px-3">
      {/* Left: Back, Forward, Reload (34px x 34px) */}
      <div className="flex items-center gap-1">
        <button
          disabled={!canGoBack}
          onClick={onBack}
          title="Geri"
          className="flex h-[34px] w-[34px] items-center justify-center rounded-lg text-[#F2EFE9] transition-colors hover:bg-[#2C282E] disabled:opacity-30 disabled:hover:bg-transparent"
        >
          <ArrowLeft className="h-[17px] w-[17px]" />
        </button>

        <button
          disabled={!canGoForward}
          onClick={onForward}
          title="İleri"
          className="flex h-[34px] w-[34px] items-center justify-center rounded-lg text-[var(--v-text)] transition-colors hover:bg-white/[0.08] disabled:opacity-30 disabled:hover:bg-transparent"
        >
          <ArrowRight className="h-[17px] w-[17px]" />
        </button>

        <button
          onClick={onReload}
          title={activeTab.isLoading ? 'Durdur' : 'Yenile'}
          className="flex h-[34px] w-[34px] items-center justify-center rounded-lg text-[var(--v-text)] transition-colors hover:bg-white/[0.08]"
        >
          {activeTab.isLoading ? (
            <X className="h-[17px] w-[17px] text-[var(--v-accent-solid)]" />
          ) : (
            <RotateCw className="h-4 w-4" />
          )}
        </button>
      </div>

      {/* Center: Clean Address Bar */}
      <form
        onSubmit={handleSubmit}
        className="mx-auto flex h-[38px] max-w-3xl flex-1 items-center gap-2 rounded-lg border border-white/[0.07] bg-[var(--v-input-bg)] px-2.5 transition-colors focus-within:border-[var(--v-accent-border)]"
      >
        <button
          type="button"
          onClick={onToggleShield}
          title={
            shieldEnabled
              ? `Gizlilik Kalkanı Aktif (${blockedTrackers} izleyici engellendi)`
              : 'Gizlilik Kalkanı Kapalı'
          }
          className={`flex h-7 w-7 shrink-0 items-center justify-center rounded-md transition-colors hover:bg-white/[0.08] ${
            shieldEnabled ? 'text-[var(--v-accent-solid)]' : 'text-[var(--v-muted)]'
          }`}
        >
          {shieldEnabled ? <Shield className="h-4 w-4" /> : <ShieldOff className="h-4 w-4" />}
        </button>

        <input
          type="text"
          value={inputValue}
          onChange={(e) => setInputValue(e.target.value)}
          onFocus={(e) => e.currentTarget.select()}
          placeholder="Ara veya adres girin..."
          className="w-full bg-transparent text-[14px] text-[var(--v-text)] placeholder-[var(--v-muted)] outline-none"
        />

        <button
          type="button"
          onClick={onToggleMedia}
          title="Medya & Ses Kontrolleri"
          className={`flex h-7 w-7 shrink-0 items-center justify-center rounded-md transition-colors hover:bg-white/[0.08] ${
            mediaOpen || activeTab.isAudible ? 'text-[var(--v-accent-solid)]' : 'text-[var(--v-muted)]'
          }`}
        >
          <Headphones className="h-4 w-4" />
        </button>

        <button
          type="button"
          onClick={onToggleBookmark}
          title={isBookmarked ? 'Yer İmlerinden Kaldır' : 'Yer İmlerine Ekle'}
          className={`flex h-7 w-7 shrink-0 items-center justify-center rounded-md transition-colors hover:bg-white/[0.08] ${
            isBookmarked ? 'text-[var(--v-accent-solid)]' : 'text-[var(--v-muted)]'
          }`}
        >
          <Star className={`h-4 w-4 ${isBookmarked ? 'fill-[var(--v-accent-solid)]' : ''}`} />
        </button>
      </form>

      {/* Right: Bookmarks, Downloads, Extensions, Hamburger Menu */}
      <div className="flex items-center gap-1">
        <button
          onClick={onToggleBookmarks}
          title="Yer İmleri"
          className={`flex h-[34px] w-[34px] items-center justify-center rounded-lg transition-colors ${
            bookmarksOpen
              ? 'bg-[var(--v-accent-soft)] text-[var(--v-text)]'
              : 'text-[var(--v-text)] hover:bg-white/[0.08]'
          }`}
        >
          <Bookmark className="h-[17px] w-[17px]" />
        </button>

        <button
          onClick={onToggleDownloads}
          title="İndirmeler"
          className={`flex h-[34px] w-[34px] items-center justify-center rounded-lg transition-colors ${
            downloadsOpen
              ? 'bg-[var(--v-accent-soft)] text-[var(--v-text)]'
              : 'text-[var(--v-text)] hover:bg-white/[0.08]'
          }`}
        >
          <Download className="h-[17px] w-[17px]" />
        </button>

        <button
          onClick={onOpenExtensions}
          title="Eklentiler"
          className="flex h-[34px] w-[34px] items-center justify-center rounded-lg text-[var(--v-text)] transition-colors hover:bg-white/[0.08]"
        >
          <Puzzle className="h-[17px] w-[17px]" />
        </button>

        <button
          onClick={onOpenMenu}
          title="Menü & Ayarlar"
          className="flex h-[34px] w-[34px] items-center justify-center rounded-lg text-[var(--v-text)] transition-colors hover:bg-white/[0.08]"
        >
          <Menu className="h-[18px] w-[18px]" />
        </button>
      </div>

      {/* Subtle Loading Progress Line */}
      <div className="pointer-events-none absolute bottom-0 left-0 right-0 h-[2px] overflow-hidden">
        <AnimatePresence>
          {activeTab.isLoading && (
            <motion.div
              key={`loader-${activeTab.id}`}
              initial={{ width: '10%', opacity: 1 }}
              animate={{ width: `${Math.min(activeTab.loadProgress, 100)}%`, opacity: 1 }}
              exit={{ opacity: 0, transition: { duration: 0.25 } }}
              transition={{ duration: 0.3, ease: [0.22, 1, 0.36, 1] }}
              className="h-full magpie-accent-gradient"
            />
          )}
        </AnimatePresence>
      </div>
    </div>
  );
};

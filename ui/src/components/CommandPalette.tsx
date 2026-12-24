import React, { useEffect, useMemo, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import {
  Bookmark,
  Compass,
  CornerDownLeft,
  Layers,
  Moon,
  PanelLeft,
  Plus,
  Puzzle,
  Search,
  Settings,
} from 'lucide-react';
import type { BookmarkItem, BrowserTab } from '../types/browser';

interface CommandPaletteProps {
  isOpen: boolean;
  tabs: BrowserTab[];
  bookmarks: BookmarkItem[];
  onClose: () => void;
  onNavigate: (url: string) => void;
  onSelectTab: (tabId: string) => void;
  onNewTab: () => void;
  onToggleSidebar: () => void;
  onToggleBookmarks: () => void;
  onSleepInactiveTabs: () => void;
}

interface PaletteOption {
  id: string;
  group: string;
  label: string;
  sublabel?: string;
  icon: React.ReactNode;
  shortcut?: string;
  action: () => void;
}

export const CommandPalette: React.FC<CommandPaletteProps> = ({
  isOpen,
  tabs,
  bookmarks,
  onClose,
  onNavigate,
  onSelectTab,
  onNewTab,
  onToggleSidebar,
  onToggleBookmarks,
  onSleepInactiveTabs,
}) => {
  const [query, setQuery] = useState('');
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (isOpen) {
      setQuery('');
      setSelectedIndex(0);
      setTimeout(() => inputRef.current?.focus(), 30);
    }
  }, [isOpen]);

  const options = useMemo<PaletteOption[]>(() => {
    const q = query.trim().toLowerCase();
    const list: PaletteOption[] = [];

    if (q) {
      const looksLikeUrl =
        q.includes('.') ||
        q.startsWith('magpie://') ||
        q.startsWith('http') ||
        q.startsWith('file://') ||
        /^localhost(:\d+)?(\/|$)/.test(q) ||
        /^\[::1\](:\d+)?(\/|$)/.test(q);
      list.push({
        id: 'direct-nav',
        group: 'Gezinme',
        label: looksLikeUrl ? `Git: ${query.trim()}` : `Ara: "${query.trim()}"`,
        sublabel: looksLikeUrl ? 'Adrese git' : 'Web araması',
        icon: <Compass className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />,
        action: () => onNavigate(query.trim()),
      });
    }

    const commands: PaletteOption[] = [
      {
        id: 'cmd-new-tab',
        group: 'Komutlar',
        label: 'Yeni Sekme Aç',
        icon: <Plus className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />,
        shortcut: 'Ctrl+T',
        action: onNewTab,
      },
      {
        id: 'cmd-sleep-tabs',
        group: 'Komutlar',
        label: 'Boştaki Sekmeleri Uyut',
        icon: <Moon className="h-3.5 w-3.5 text-[var(--v-muted)]" />,
        action: onSleepInactiveTabs,
      },
      {
        id: 'cmd-toggle-sidebar',
        group: 'Komutlar',
        label: 'Sekme Çubuğunu Aç / Kapat',
        icon: <PanelLeft className="h-3.5 w-3.5 text-[var(--v-muted)]" />,
        shortcut: 'Ctrl+B',
        action: onToggleSidebar,
      },
      {
        id: 'cmd-toggle-bookmarks',
        group: 'Komutlar',
        label: 'Yer İmleri Çekmecesi',
        icon: <Bookmark className="h-3.5 w-3.5 text-[var(--v-muted)]" />,
        action: onToggleBookmarks,
      },
      {
        id: 'cmd-extensions',
        group: 'Komutlar',
        label: 'Chrome Eklentileri',
        sublabel: 'magpie://extensions',
        icon: <Puzzle className="h-3.5 w-3.5 text-[var(--v-muted)]" />,
        action: () => onNavigate('magpie://extensions'),
      },
      {
        id: 'cmd-settings',
        group: 'Komutlar',
        label: 'Ayarlar',
        sublabel: 'magpie://settings',
        icon: <Settings className="h-3.5 w-3.5 text-[var(--v-muted)]" />,
        action: () => onNavigate('magpie://settings'),
      },
      {
        id: 'cmd-about',
        group: 'Komutlar',
        label: 'Magpie Hakkında & Lisanslar',
        sublabel: 'magpie://about',
        icon: <Compass className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />,
        action: () => onNavigate('magpie://about'),
      },
    ];

    commands
      .filter((c) => !q || c.label.toLowerCase().includes(q))
      .forEach((c) => list.push(c));

    tabs
      .filter(
        (t) =>
          !q ||
          t.title.toLowerCase().includes(q) ||
          t.url.toLowerCase().includes(q)
      )
      .forEach((t) =>
        list.push({
          id: `tab-${t.id}`,
          group: 'Açık Sekmeler',
          label: t.title,
          sublabel: t.url,
          icon: <Layers className="h-3.5 w-3.5 text-[#E6DCCD]/55" />,
          action: () => onSelectTab(t.id),
        })
      );

    bookmarks
      .filter(
        (b) =>
          !q ||
          b.title.toLowerCase().includes(q) ||
          b.url.toLowerCase().includes(q)
      )
      .forEach((b) =>
        list.push({
          id: `bm-${b.id}`,
          group: 'Yer İmleri',
          label: b.title,
          sublabel: b.url,
          icon: <Bookmark className="h-3.5 w-3.5 text-[#E6DCCD]/55" />,
          action: () => onNavigate(b.url),
        })
      );

    return list;
  }, [
    query,
    tabs,
    bookmarks,
    onNavigate,
    onSelectTab,
    onNewTab,
    onToggleSidebar,
    onToggleBookmarks,
    onSleepInactiveTabs,
  ]);

  useEffect(() => {
    setSelectedIndex(0);
  }, [query]);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      setSelectedIndex((prev) => (prev + 1) % Math.max(options.length, 1));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setSelectedIndex((prev) => (prev - 1 + options.length) % Math.max(options.length, 1));
    } else if (e.key === 'Enter' && options[selectedIndex]) {
      e.preventDefault();
      options[selectedIndex].action();
      onClose();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
    }
  };

  return (
    <AnimatePresence>
      {isOpen && (
        <div
          className="fixed inset-0 z-50 flex items-start justify-center pt-[14vh] px-4"
          onKeyDown={handleKeyDown}
        >
          {/* Quiet Dark Backdrop */}
          <motion.div
            key="palette-backdrop"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.2 }}
            onClick={onClose}
            className="fixed inset-0 bg-black/65 backdrop-blur-md"
          />

          {/* Minimalist Matte Modal */}
          <motion.div
            key="palette-modal"
            initial={{ opacity: 0, scale: 0.96, y: -12 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.97, y: -8 }}
            transition={{ type: 'spring', stiffness: 380, damping: 32 }}
            className="magpie-glass relative z-10 w-full max-w-xl overflow-hidden rounded-2xl border border-white/[0.08] shadow-[0_24px_70px_-16px_rgba(0,0,0,0.85)]"
          >
            {/* Input Row */}
            <div className="flex items-center gap-3 border-b border-white/10 px-4 py-3.5">
              <Search className="h-4 w-4 text-[var(--v-muted)]" />
              <input
                ref={inputRef}
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Adres yazın, sekme değiştirin veya komut arayın..."
                className="w-full bg-transparent text-sm text-[var(--v-text)] placeholder-[var(--v-muted)]/70 outline-none"
              />
              <kbd className="rounded-md border border-white/10 bg-white/[0.05] px-1.5 py-0.5 font-mono text-[10px] text-[var(--v-muted)]">
                ESC
              </kbd>
            </div>

            {/* Results */}
            <div className="max-h-[340px] overflow-y-auto p-2">
              {options.map((opt, idx) => {
                const isSelected = idx === selectedIndex;
                const showGroupHeader =
                  idx === 0 || options[idx - 1].group !== opt.group;

                return (
                  <React.Fragment key={opt.id}>
                    {showGroupHeader && (
                      <div className="px-3 pt-2.5 pb-1 text-[10px] font-medium uppercase tracking-[0.12em] text-[var(--v-muted)]/70">
                        {opt.group}
                      </div>
                    )}
                    <button
                      onMouseEnter={() => setSelectedIndex(idx)}
                      onClick={() => {
                        opt.action();
                        onClose();
                      }}
                      className={`relative flex w-full items-center justify-between rounded-xl px-3 py-2 text-left transition-colors ${
                        isSelected
                          ? 'bg-gradient-to-r from-[#FF5E5B]/25 to-[#FF9966]/20 text-[var(--v-text)] border border-[var(--v-accent-border)]'
                          : 'text-[var(--v-muted)] border border-transparent hover:bg-white/[0.05] hover:text-[var(--v-text)]'
                      }`}
                    >
                      <div className="flex min-w-0 items-center gap-3">
                        <div className="flex h-6 w-6 shrink-0 items-center justify-center rounded-lg bg-white/[0.06]">
                          {opt.icon}
                        </div>
                        <div className="min-w-0">
                          <div className="truncate text-xs font-medium">{opt.label}</div>
                          {opt.sublabel && (
                            <div className="truncate font-mono text-[10px] text-[var(--v-muted)]/70">
                              {opt.sublabel}
                            </div>
                          )}
                        </div>
                      </div>

                      <div className="flex items-center gap-2 pl-2">
                        {opt.shortcut && (
                          <kbd className="rounded border border-white/10 bg-white/[0.05] px-1.5 py-0.5 font-mono text-[10px] text-[var(--v-muted)]">
                            {opt.shortcut}
                          </kbd>
                        )}
                        {isSelected && (
                          <CornerDownLeft className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
                        )}
                      </div>
                    </button>
                  </React.Fragment>
                );
              })}
            </div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>
  );
};

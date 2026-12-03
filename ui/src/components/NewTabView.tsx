import React, { useMemo, useRef, useState } from 'react';
import { motion } from 'framer-motion';
import { Clock, Globe, Pin, PinOff, Search, Trash2, X } from 'lucide-react';
import { SoraLogo } from './SoraLogo';
import { useTranslation } from '../i18n/LanguageContext';
import type { HistoryEntry, TopSiteItem } from '../types/browser';

interface NewTabViewProps {
  topSites: TopSiteItem[];
  history: HistoryEntry[];
  showQuickAccess?: boolean;
  backgroundImage?: string | null;
  onNavigate: (url: string) => void;
  onTogglePinSite: (id: string) => void;
  onRemoveSite: (id: string) => void;
  onRemoveHistoryEntry: (id: string) => void;
  onClearHistory: () => void;
}

const SiteFavicon: React.FC<{ hostname: string; title: string }> = ({ hostname, title }) => {
  const [failed, setFailed] = useState(false);
  const faviconUrl = `https://www.google.com/s2/favicons?domain=${encodeURIComponent(hostname)}&sz=64`;
  const initial = (title.trim()[0] || hostname[0] || 'V').toUpperCase();

  if (failed) {
    return (
      <span className="font-serif text-2xl font-semibold text-[var(--v-text)] select-none">
        {initial}
      </span>
    );
  }

  return (
    <img
      src={faviconUrl}
      alt={title}
      width={28}
      height={28}
      loading="lazy"
      onError={() => setFailed(true)}
      className="h-7 w-7 rounded-md object-contain"
    />
  );
};

export const NewTabView: React.FC<NewTabViewProps> = ({
  topSites,
  history,
  showQuickAccess = true,
  backgroundImage = null,
  onNavigate,
  onTogglePinSite,
  onRemoveSite,
  onRemoveHistoryEntry,
  onClearHistory,
}) => {
  const { t } = useTranslation();
  const [query, setQuery] = useState('');
  const [dropdownOpen, setDropdownOpen] = useState(false);
  const [selectedIndex, setSelectedIndex] = useState(-1);
  const searchBoxRef = useRef<HTMLDivElement>(null);

  const filteredHistory = useMemo(() => {
    const q = query.trim().toLowerCase();
    // On New Tab under the Sora logo, ONLY show searched keywords/phrases (never URLs)
    const source = history.filter(
      (item) =>
        item.type === 'search' &&
        item.queryOrUrl.trim().length > 0 &&
        !/^https?:\/\//i.test(item.queryOrUrl.trim())
    );
    const list = q
      ? source.filter(
          (item) =>
            item.queryOrUrl.toLowerCase().includes(q) || item.title.toLowerCase().includes(q)
        )
      : source;
    return list.slice(0, 7);
  }, [history, query]);

  const inlineGhost = useMemo(() => {
    const raw = query;
    if (!dropdownOpen || !raw || raw.startsWith(' ')) return null;
    const lower = raw.toLowerCase();
    const match = filteredHistory.find(
      (item) =>
        item.queryOrUrl.toLowerCase().startsWith(lower) && item.queryOrUrl.length > raw.length
    );
    if (!match) return null;
    return {
      full: match.queryOrUrl,
      suffix: match.queryOrUrl.slice(raw.length),
    };
  }, [dropdownOpen, query, filteredHistory]);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (selectedIndex >= 0 && selectedIndex < filteredHistory.length) {
      const picked = filteredHistory[selectedIndex];
      setDropdownOpen(false);
      setSelectedIndex(-1);
      onNavigate(picked.queryOrUrl);
      setQuery('');
      return;
    }
    const trimmed = query.trim();
    if (!trimmed) return;
    setDropdownOpen(false);
    setSelectedIndex(-1);
    onNavigate(trimmed);
    setQuery('');
  };

  return (
    <div
      style={
        backgroundImage
          ? {
              backgroundImage: `url(${backgroundImage})`,
              backgroundSize: 'cover',
              backgroundPosition: 'center',
              backgroundRepeat: 'no-repeat',
            }
          : undefined
      }
      className={`relative flex h-full w-full flex-col items-center justify-center overflow-y-auto px-6 py-10 text-[var(--v-text)] ${
        backgroundImage ? '' : 'vellum-radial-bg'
      }`}
    >
      {backgroundImage && (
        <div className="pointer-events-none absolute inset-0 bg-black/45" />
      )}
      <motion.div
        initial={{ opacity: 0, y: 12 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ type: 'spring', stiffness: 320, damping: 30 }}
        className="relative z-10 flex w-full max-w-[680px] flex-col items-center"
      >
        {/* Top Center: Geometric "S" Emblem + Wide-Tracked SORA Wordmark */}
        <SoraLogo size={50} />
        <h1 className="mt-4 font-serif text-3xl font-semibold tracking-[0.34em] text-[var(--v-text)] pl-[0.34em]">
          SORA
        </h1>

        {/* Middle: 640px x 52px Crisp Search/URL Bar + Dropdown History */}
        <div
          ref={searchBoxRef}
          onBlur={(e) => {
            if (!searchBoxRef.current?.contains(e.relatedTarget as Node)) {
              setDropdownOpen(false);
            }
          }}
          className="relative mt-9 w-[640px] max-w-full"
        >
          <form
            onSubmit={handleSubmit}
            className="flex h-[52px] w-full items-center gap-3.5 rounded-2xl border border-white/10 bg-[var(--v-input-bg)] px-5 transition-colors duration-200 focus-within:border-[var(--v-accent-solid)] focus-within:shadow-[0_0_20px_rgba(255,94,91,0.2)]"
          >
            <Search className="h-[18px] w-[18px] shrink-0 text-[var(--v-muted)]" />
            <div className="relative flex min-w-0 flex-1 items-center">
              {inlineGhost && (
                <div
                  aria-hidden="true"
                  className="pointer-events-none absolute inset-0 flex items-center overflow-hidden whitespace-pre text-[14.5px]"
                >
                  <span className="invisible">{query}</span>
                  <span className="text-[var(--v-muted)]/55">{inlineGhost.suffix}</span>
                </div>
              )}
              <input
                type="text"
                value={query}
                onFocus={() => setDropdownOpen(true)}
                onChange={(e) => {
                  setQuery(e.target.value);
                  setSelectedIndex(-1);
                  setDropdownOpen(true);
                }}
                onKeyDown={(e) => {
                  if (e.key === 'Escape') {
                    setDropdownOpen(false);
                    setSelectedIndex(-1);
                  } else if (e.key === 'ArrowDown' && filteredHistory.length > 0) {
                    e.preventDefault();
                    setSelectedIndex((prev) => (prev + 1) % filteredHistory.length);
                  } else if (e.key === 'ArrowUp' && filteredHistory.length > 0) {
                    e.preventDefault();
                    setSelectedIndex((prev) =>
                      prev <= 0 ? filteredHistory.length - 1 : prev - 1
                    );
                  } else if (
                    (e.key === 'Tab' ||
                      (e.key === 'ArrowRight' &&
                        e.currentTarget.selectionStart === query.length)) &&
                    inlineGhost
                  ) {
                    e.preventDefault();
                    setQuery(inlineGhost.full);
                  }
                }}
                placeholder={t('searchPlaceholder')}
                className="relative z-10 w-full bg-transparent text-[14.5px] text-[var(--v-text)] placeholder-[var(--v-muted)]/80 outline-none"
              />
            </div>
          </form>

          {dropdownOpen && filteredHistory.length > 0 && (
            <div className="absolute left-0 right-0 top-[60px] z-30 overflow-hidden rounded-2xl border border-white/10 bg-[var(--v-surface)] shadow-2xl">
              <div className="flex items-center justify-between border-b border-white/10 px-4 py-2">
                <span className="flex items-center gap-1.5 text-[10.5px] font-medium uppercase tracking-wider text-[var(--v-muted)]">
                  <Clock className="h-3 w-3 text-[var(--v-accent-to)]" />
                  {t('recentSearchesVisits')}
                </span>
                <button
                  type="button"
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={onClearHistory}
                  className="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[10.5px] text-[var(--v-muted)] transition-colors hover:bg-white/[0.08] hover:text-[var(--v-accent-to)]"
                >
                  <Trash2 className="h-3 w-3" />
                  {t('clearAllHistory')}
                </button>
              </div>

              <div className="max-h-64 overflow-y-auto p-1.5">
                {filteredHistory.map((item, idx) => (
                  <div
                    key={item.id}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    className={`group flex items-center justify-between gap-2 rounded-xl px-3 py-2 transition-colors ${
                      idx === selectedIndex ? 'bg-white/[0.1]' : 'hover:bg-white/[0.06]'
                    }`}
                  >
                    <button
                      type="button"
                      onMouseDown={(e) => e.preventDefault()}
                      onClick={() => {
                        setDropdownOpen(false);
                        onNavigate(item.queryOrUrl);
                        setQuery('');
                      }}
                      className="flex min-w-0 flex-1 items-center gap-2.5 text-left"
                    >
                      {item.type === 'search' ? (
                        <Search className="h-3.5 w-3.5 shrink-0 text-[var(--v-accent-to)]" />
                      ) : (
                        <Globe className="h-3.5 w-3.5 shrink-0 text-[var(--v-muted)]" />
                      )}
                      <span className="min-w-0 flex-1 truncate text-[13px] text-[var(--v-text)]">
                        {item.type === 'search' ? item.queryOrUrl : item.title}
                      </span>
                      {item.type === 'url' && (
                        <span className="hidden max-w-[200px] truncate font-mono text-[11px] text-[var(--v-muted)]/70 sm:inline">
                          {item.queryOrUrl.replace(/^https?:\/\/(www\.)?/, '')}
                        </span>
                      )}
                    </button>
                    <button
                      type="button"
                      onMouseDown={(e) => e.preventDefault()}
                      onClick={() => onRemoveHistoryEntry(item.id)}
                      title={t('remove')}
                      className="flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-[var(--v-muted)]/60 opacity-0 transition-all group-hover:opacity-100 hover:bg-[var(--v-accent-soft)] hover:text-[var(--v-accent-to)]"
                    >
                      <X className="h-3.5 w-3.5" />
                    </button>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>

        {/* Bottom: 8-Item Glass Quick Access Shortcuts */}
        {showQuickAccess && (
        <div className="mt-11 grid w-[640px] max-w-full grid-cols-4 gap-x-4 gap-y-6">
          {topSites.slice(0, 8).map((site, idx) => (
            <motion.div
              key={site.id}
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: idx * 0.03, type: 'spring', stiffness: 340, damping: 28 }}
              className="group relative flex flex-col items-center"
            >
              {/* Hover-only Pin / Remove */}
              <div className="absolute -top-1.5 right-3 z-10 flex items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100">
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    onTogglePinSite(site.id);
                  }}
                  title={site.pinned ? t('unpinTab') : t('pinTab')}
                  className="flex h-6 w-6 items-center justify-center rounded-md border border-white/10 bg-[var(--v-surface)]/90 text-[var(--v-muted)] backdrop-blur-md transition-colors hover:border-[var(--v-accent-border)] hover:text-[var(--v-text)]"
                >
                  {site.pinned ? <PinOff className="h-3.5 w-3.5" /> : <Pin className="h-3.5 w-3.5" />}
                </button>
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    onRemoveSite(site.id);
                  }}
                  title={t('remove')}
                  className="flex h-6 w-6 items-center justify-center rounded-md border border-white/10 bg-[var(--v-surface)]/90 text-[var(--v-muted)] backdrop-blur-md transition-colors hover:border-[#FF5E5B] hover:bg-[var(--v-accent-from)] hover:text-[var(--v-accent-contrast)]"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>

              <button
                type="button"
                onClick={() => onNavigate(site.url)}
                className="flex flex-col items-center"
              >
                <div className="relative flex h-[74px] w-[74px] items-center justify-center rounded-2xl border border-white/10 bg-white/[0.05] backdrop-blur-md transition-all duration-200 hover:-translate-y-1 group-hover:-translate-y-1 group-hover:border-[var(--v-accent-border)] group-hover:bg-white/[0.09] group-hover:shadow-[0_10px_24px_-8px_rgba(255,94,91,0.22)]">
                  <SiteFavicon hostname={site.hostname} title={site.title} />
                  {site.pinned && (
                    <span className="absolute bottom-2 right-2 h-1.5 w-1.5 rounded-full vellum-accent-gradient" />
                  )}
                </div>
                <span className="mt-2.5 max-w-[96px] truncate text-[12px] font-medium text-[var(--v-muted)] transition-colors group-hover:text-[var(--v-text)]">
                  {site.title}
                </span>
              </button>
            </motion.div>
          ))}
        </div>
        )}
      </motion.div>
    </div>
  );
};

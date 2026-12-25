import React, { useEffect, useMemo, useRef, useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { BookOpen, Check, Clock, Download, Flame, Globe, Loader2, Lock, MonitorDown, Moon, PictureInPicture2, Search, Shield, ShieldOff, Star, X } from 'lucide-react';
import type { BrowserTab, HistoryEntry, TopSiteItem } from '../types/browser';
import type { UpdateProgressInfo, UpdateStatusInfo } from '../ipc/weaselBridge';
import { useTranslation } from '../i18n/LanguageContext';
import { weaselIpc } from '../ipc/weaselBridge';

interface TopAddressBarProps {
  activeTab: BrowserTab;
  isBookmarked: boolean;
  history: HistoryEntry[];
  topSites: TopSiteItem[];
  updateStatus?: UpdateStatusInfo | null;
  updateProgress?: UpdateProgressInfo | null;
  onInstallUpdate?: () => void;
  onNavigate: (input: string) => void;
  onStopLoad?: () => void;
  onToggleBookmark: () => void;
  onCreateDesktopShortcut?: () => void;
  onRemoveHistoryEntry: (id: string) => void;
  onOpenCommandPalette: () => void;
  onInspectSsl?: () => void;
  onDropdownOpenChange?: (open: boolean) => void;
  siteShieldPaused?: boolean;
  onToggleSiteShield?: () => void;
  forceDarkEnabled?: boolean;
  onToggleForceDark?: () => void;
  onToggleReaderMode?: () => void;
  onTogglePip?: () => void;
}

interface OmniboxSuggestion {
  key: string;
  kind: 'topsite' | 'url' | 'search';
  title: string;
  value: string;
  displayUrl?: string;
  completionText: string;
  visitCount?: number;
  historyId?: string;
  score: number;
}

function cleanHostDisplay(url: string): string {
  return url
    .replace(/^https?:\/\//i, '')
    .replace(/^www\./i, '')
    .replace(/\/$/, '');
}

export const TopAddressBar: React.FC<TopAddressBarProps> = ({
  activeTab,
  isBookmarked,
  history,
  topSites,
  updateStatus = null,
  updateProgress = null,
  onInstallUpdate,
  onNavigate,
  onStopLoad,
  onToggleBookmark,
  onCreateDesktopShortcut,
  onRemoveHistoryEntry,
  onOpenCommandPalette,
  onInspectSsl,
  onDropdownOpenChange,
  siteShieldPaused = false,
  onToggleSiteShield,
  forceDarkEnabled = false,
  onToggleForceDark,
  onToggleReaderMode,
  onTogglePip,
}) => {
  const { t } = useTranslation();
  const [focused, setFocused] = useState(false);
  const isUpdating = Boolean(updateProgress);
  const [shortcutCreated, setShortcutCreated] = useState(false);
  const [inputValue, setInputValue] = useState('');
  const [isDirty, setIsDirty] = useState(false);
  const [selectedIndex, setSelectedIndex] = useState<number>(-1);
  const containerRef = useRef<HTMLDivElement | null>(null);
  const inputWrapperRef = useRef<HTMLDivElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const isInternalNewTab =
    activeTab.url === 'weasel://newtab' ||
    activeTab.url === 'weasel://newtab' ||
    activeTab.url === 'weasel://newtab';
  const canBookmark =
    !isInternalNewTab &&
    activeTab.url.trim().length > 0 &&
    !activeTab.url.startsWith('weasel://') &&
    !activeTab.url.startsWith('weasel://') &&
    !activeTab.url.startsWith('weasel://');

  const formattedDisplayUrl = isInternalNewTab
    ? ''
    : activeTab.url.replace(/^weasel:\/\//, 'weasel://');

  useEffect(() => {
    if (!focused) {
      setInputValue(formattedDisplayUrl);
      setIsDirty(false);
      setSelectedIndex(-1);
    }
  }, [formattedDisplayUrl, focused]);

  const suggestions = useMemo<OmniboxSuggestion[]>(() => {
    const q = (isDirty ? inputValue : '').trim().toLowerCase();
    const seen = new Set<string>();
    const items: OmniboxSuggestion[] = [];

    // 1. Frequently visited / pinned sites (TopSites)
    for (const site of topSites) {
      const hostClean = cleanHostDisplay(site.url);
      const dedupeKey = `url:${hostClean.toLowerCase()}`;
      if (seen.has(dedupeKey)) continue;

      const hostLower = hostClean.toLowerCase();
      const titleLower = site.title.toLowerCase();
      let score = 0;

      if (!q) {
        score = 100 + Math.min(site.visitCount * 4, 80) + (site.pinned ? 30 : 0);
      } else if (hostLower.startsWith(q)) {
        score = 500 + Math.min(site.visitCount * 5, 100) + (site.pinned ? 25 : 0);
      } else if (titleLower.startsWith(q)) {
        score = 380 + Math.min(site.visitCount * 4, 80);
      } else if (hostLower.includes(q) || titleLower.includes(q)) {
        score = 220 + Math.min(site.visitCount * 3, 60);
      }

      if (score > 0) {
        seen.add(dedupeKey);
        items.push({
          key: `top-${site.id}`,
          kind: 'topsite',
          title: site.title,
          value: site.url,
          displayUrl: hostClean,
          completionText: hostClean,
          visitCount: site.visitCount,
          score,
        });
      }
    }

    // 2. History entries (both past searches and visited URLs)
    for (let idx = 0; idx < history.length; idx += 1) {
      const entry = history[idx];
      const recencyBonus = Math.max(0, 60 - idx);

      if (entry.type === 'search') {
        const text = entry.queryOrUrl.trim();
        const lower = text.toLowerCase();
        const dedupeKey = `search:${lower}`;
        if (!text || seen.has(dedupeKey)) continue;

        let score = 0;
        if (!q) {
          score = 90 + recencyBonus;
        } else if (lower.startsWith(q)) {
          score = 440 + recencyBonus;
        } else if (lower.includes(q)) {
          score = 200 + recencyBonus;
        }

        if (score > 0) {
          seen.add(dedupeKey);
          items.push({
            key: `hist-s-${entry.id}`,
            kind: 'search',
            title: text,
            value: text,
            completionText: text,
            historyId: entry.id,
            score,
          });
        }
      } else {
        const urlClean = cleanHostDisplay(entry.queryOrUrl);
        const urlLower = urlClean.toLowerCase();
        const titleLower = entry.title.toLowerCase();
        const dedupeKey = `url:${urlLower}`;
        if (!urlClean || seen.has(dedupeKey)) continue;

        let score = 0;
        if (!q) {
          score = 75 + recencyBonus;
        } else if (urlLower.startsWith(q)) {
          score = 460 + recencyBonus;
        } else if (titleLower.startsWith(q)) {
          score = 320 + recencyBonus;
        } else if (urlLower.includes(q) || titleLower.includes(q)) {
          score = 180 + recencyBonus;
        }

        if (score > 0) {
          seen.add(dedupeKey);
          items.push({
            key: `hist-u-${entry.id}`,
            kind: 'url',
            title: entry.title,
            value: entry.queryOrUrl,
            displayUrl: urlClean,
            completionText: urlClean,
            historyId: entry.id,
            score,
          });
        }
      }
    }

    items.sort((a, b) => b.score - a.score);
    return items.slice(0, 8);
  }, [history, topSites, inputValue, isDirty]);

  // Inline type-ahead completion (Chrome/Brave Omnibox style)
  const inlineCompletion = useMemo(() => {
    if (!focused || !isDirty) return null;
    const raw = inputValue;
    if (!raw || raw.startsWith(' ')) return null;
    const lower = raw.toLowerCase();
    const match = suggestions.find((s) =>
      s.completionText.toLowerCase().startsWith(lower) &&
      s.completionText.length > raw.length
    );
    if (!match) return null;
    return {
      suggestion: match,
      suffix: match.completionText.slice(raw.length),
    };
  }, [focused, isDirty, inputValue, suggestions]);

  const useExternalOmnibox = weaselIpc.usesExternalPopovers;
  const showDropdown = focused && suggestions.length > 0;

  useEffect(() => {
    onDropdownOpenChange?.(showDropdown);
  }, [showDropdown, onDropdownOpenChange]);

  useEffect(() => {
    return () => onDropdownOpenChange?.(false);
  }, [onDropdownOpenChange]);

  useEffect(() => {
    if (!useExternalOmnibox) return;
    if (!showDropdown) {
      weaselIpc.send({
        domain: 'window',
        payload: { action: 'setOmniboxPopover', open: false },
      });
      return;
    }
    const anchor = inputWrapperRef.current ?? containerRef.current;
    if (!anchor) return;
    const rect = anchor.getBoundingClientRect();
    const rowHeight = 38;
    const computedHeight = Math.min(300, Math.max(52, suggestions.length * rowHeight + 16));
    weaselIpc.send({
      domain: 'window',
      payload: {
        action: 'setOmniboxPopover',
        open: true,
        x: Math.round(rect.left),
        y: Math.round(rect.bottom + 6),
        width: Math.round(rect.width),
        height: computedHeight,
        selectedIndex,
        suggestions: suggestions.map((item) => ({
          key: item.key,
          kind: item.kind,
          title: item.title,
          value: item.value,
          displayUrl: item.displayUrl,
          visitCount: item.visitCount,
          historyId: item.historyId,
        })),
      },
    });
  }, [useExternalOmnibox, showDropdown, suggestions, selectedIndex]);

  useEffect(() => {
    if (!useExternalOmnibox) return;
    return () => {
      weaselIpc.send({
        domain: 'window',
        payload: { action: 'setOmniboxPopover', open: false },
      });
    };
  }, [useExternalOmnibox]);

  const commitNavigation = (target: string) => {
    const cleaned = target.trim();
    if (!cleaned) return;
    setFocused(false);
    setIsDirty(false);
    setSelectedIndex(-1);
    inputRef.current?.blur();
    onNavigate(cleaned);
  };

  useEffect(() => {
    if (!useExternalOmnibox) return;
    const onSelect = (ev: Event) => {
      const value = (ev as CustomEvent<string>).detail;
      if (typeof value === 'string' && value.trim()) {
        setFocused(false);
        setIsDirty(false);
        setSelectedIndex(-1);
        inputRef.current?.blur();
        onNavigate(value.trim());
      }
    };
    const onRemoveHistory = (ev: Event) => {
      const id = (ev as CustomEvent<string>).detail;
      if (typeof id === 'string' && id) {
        onRemoveHistoryEntry(id);
      }
    };
    window.addEventListener('weasel-omnibox-select', onSelect);
    window.addEventListener('weasel-omnibox-remove-history', onRemoveHistory);
    return () => {
      window.removeEventListener('weasel-omnibox-select', onSelect);
      window.removeEventListener('weasel-omnibox-remove-history', onRemoveHistory);
    };
  }, [useExternalOmnibox, onNavigate, onRemoveHistoryEntry]);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (selectedIndex >= 0 && selectedIndex < suggestions.length) {
      commitNavigation(suggestions[selectedIndex].value);
      return;
    }
    if (
      inlineCompletion &&
      (inlineCompletion.suggestion.kind === 'topsite' || inlineCompletion.suggestion.kind === 'url') &&
      !inputValue.includes(' ')
    ) {
      commitNavigation(inlineCompletion.suggestion.value);
      return;
    }
    commitNavigation(inputValue);
  };

  return (
    <motion.div
      ref={containerRef}
      initial={{ opacity: 0, y: -8 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
      className="weasel-no-drag relative z-40 flex h-[44px] w-full shrink-0 items-center justify-center gap-2.5 px-2"
    >
      {/* Dynamic Update Button between Headphones icon & Address Bar — ONLY visible when an update exists */}
      {updateStatus?.updateAvailable && onInstallUpdate && (
        <motion.button
          type="button"
          initial={{ opacity: 0, scale: 0.9 }}
          animate={{ opacity: 1, scale: 1 }}
          disabled={isUpdating}
          onClick={onInstallUpdate}
          title={`${t('updateAvailableLabel')} ${updateStatus.latestVersion}`}
          className="weasel-accent-gradient relative z-10 inline-flex h-8 shrink-0 items-center gap-1.5 overflow-hidden whitespace-nowrap rounded-xl px-2.5 text-[11px] font-semibold shadow-lg transition-opacity hover:opacity-90 disabled:opacity-90"
        >
          {updateProgress && (
            <span
              className="pointer-events-none absolute inset-y-0 left-0 bg-white/25 transition-[width] duration-200"
              style={{ width: `${Math.min(100, Math.max(0, updateProgress.percent))}%` }}
            />
          )}
          <span className="relative z-10 inline-flex items-center gap-1.5">
            {isUpdating ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Download className="h-3.5 w-3.5" />
            )}
            <span className="hidden sm:inline tabular-nums">
              {updateProgress
                ? updateProgress.stage === 'installing'
                  ? `100%`
                  : `${updateProgress.percent}%`
                : `${t('updateBtn')} (${updateStatus.latestVersion})`}
            </span>
          </span>
        </motion.button>
      )}

      <div ref={inputWrapperRef} className="relative min-w-0 flex-1 max-w-3xl">
        <motion.form
          onSubmit={handleSubmit}
          onClick={(e) => {
            if (e.target === e.currentTarget) {
              inputRef.current?.focus();
            }
          }}
          animate={{
            scale: focused ? 1.006 : 1,
          }}
          transition={{ type: 'spring', stiffness: 420, damping: 32 }}
          style={
            focused
              ? {
                  borderColor: 'var(--v-accent-solid)',
                  boxShadow:
                    '0 0 0 1px var(--v-accent-solid), 0 8px 26px -10px var(--v-accent-from)',
                }
              : undefined
          }
          className={`relative flex h-9 w-full items-center gap-2.5 overflow-hidden rounded-xl border px-3 transition-colors duration-200 ${
            focused
              ? 'bg-[var(--v-input-bg)]'
              : 'border-white/10 bg-white/[0.05] hover:border-white/20 hover:bg-white/[0.08]'
          }`}
        >
          {/* Left status / clickable SSL lock / search icon */}
          <motion.button
            type="button"
            disabled={isInternalNewTab || !activeTab.isSecure}
            onClick={() => {
              if (!isInternalNewTab && activeTab.isSecure && onInspectSsl) {
                onInspectSsl();
              }
            }}
            title={
              !isInternalNewTab && activeTab.isSecure ? t('viewSslCert') : undefined
            }
            key={isInternalNewTab ? 'search' : activeTab.isSecure ? 'lock' : 'globe'}
            initial={{ opacity: 0, scale: 0.8 }}
            animate={{ opacity: 1, scale: 1 }}
            transition={{ duration: 0.16 }}
            className={`flex h-6 w-6 shrink-0 items-center justify-center rounded-md ${
              !isInternalNewTab && activeTab.isSecure
                ? 'hover:bg-white/10 cursor-pointer'
                : 'cursor-default'
            }`}
          >
            {isInternalNewTab || focused ? (
              <Search
                className={`h-3.5 w-3.5 transition-colors ${
                  focused ? 'text-[var(--v-accent-to)]' : 'text-[var(--v-muted)]'
                }`}
              />
            ) : activeTab.isSecure ? (
              <Lock className="h-3.5 w-3.5 text-[#10B981]" />
            ) : (
              <Globe className="h-3.5 w-3.5 text-[var(--v-muted)]" />
            )}
          </motion.button>

          {/* Editable URL / Search Input with Inline Ghost Autocomplete */}
          <div className="relative flex min-w-0 flex-1 items-center">
            {inlineCompletion && (
              <div
                aria-hidden="true"
                className="pointer-events-none absolute inset-0 flex items-center overflow-hidden whitespace-pre text-[12.5px] font-normal"
              >
                <span className="invisible">{inputValue}</span>
                <span className="text-[var(--v-muted)]/55">{inlineCompletion.suffix}</span>
              </div>
            )}
            <input
              ref={inputRef}
              type="text"
              value={inputValue}
              onChange={(e) => {
                setInputValue(e.target.value);
                setIsDirty(true);
                setSelectedIndex(-1);
              }}
              onFocus={(e) => {
                setFocused(true);
                setSelectedIndex(-1);
                e.currentTarget.select();
              }}
              onBlur={(e) => {
                if (containerRef.current?.contains(e.relatedTarget as Node)) return;
                setFocused(false);
                setIsDirty(false);
                setSelectedIndex(-1);
                setInputValue(formattedDisplayUrl);
              }}
              onKeyDown={(e) => {
                if (e.key === 'Escape') {
                  setFocused(false);
                  setIsDirty(false);
                  setSelectedIndex(-1);
                  setInputValue(formattedDisplayUrl);
                  inputRef.current?.blur();
                } else if (e.key === 'ArrowDown') {
                  if (suggestions.length > 0) {
                    e.preventDefault();
                    setSelectedIndex((prev) => (prev + 1) % suggestions.length);
                  }
                } else if (e.key === 'ArrowUp') {
                  if (suggestions.length > 0) {
                    e.preventDefault();
                    setSelectedIndex((prev) =>
                      prev <= 0 ? suggestions.length - 1 : prev - 1
                    );
                  }
                } else if (
                  (e.key === 'Tab' ||
                    (e.key === 'ArrowRight' &&
                      e.currentTarget.selectionStart === inputValue.length)) &&
                  inlineCompletion
                ) {
                  e.preventDefault();
                  setInputValue(inlineCompletion.suggestion.completionText);
                  setIsDirty(true);
                }
              }}
              placeholder={t('searchPlaceholder')}
              spellCheck={false}
              autoComplete="off"
              className="relative z-10 w-full bg-transparent text-[12.5px] font-normal text-[var(--v-text)] placeholder-[var(--v-muted)]/75 outline-none"
            />
          </div>

          {/* Clear button while typing */}
          <AnimatePresence>
            {focused && inputValue.length > 0 && (
              <motion.button
                type="button"
                initial={{ opacity: 0, scale: 0.7 }}
                animate={{ opacity: 1, scale: 1 }}
                exit={{ opacity: 0, scale: 0.7 }}
                transition={{ duration: 0.12 }}
                onMouseDown={(e) => {
                  e.preventDefault();
                  setInputValue('');
                  setIsDirty(true);
                  setSelectedIndex(-1);
                  inputRef.current?.focus();
                }}
                className="flex h-5 w-5 shrink-0 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
              >
                <X className="h-3 w-3" />
              </motion.button>
            )}
          </AnimatePresence>

          {/* Shortcut hint pill when unfocused */}
          {!focused && (
            <button
              type="button"
              onClick={onOpenCommandPalette}
              title="Ctrl+K"
              className="hidden sm:inline-flex shrink-0 items-center rounded-md border border-white/10 bg-white/[0.04] px-1.5 py-0.5 font-mono text-[10px] text-[var(--v-muted)] transition-colors hover:border-white/25 hover:text-[var(--v-text)]"
            >
              Ctrl+K
            </button>
          )}

          {/* Live Loading Spinner + Stop Loading Button */}
          {activeTab.isLoading && (
            <div className="flex shrink-0 items-center gap-1">
              <Loader2 className="h-3.5 w-3.5 animate-spin text-[var(--v-accent-to)]" />
              {onStopLoad && (
                <button
                  type="button"
                  onClick={onStopLoad}
                  title={t('stopLoading')}
                  className="flex h-6 w-6 items-center justify-center rounded-lg bg-[var(--v-accent-soft)] text-[var(--v-accent-to)] transition-colors hover:bg-[var(--v-accent-solid)] hover:text-white"
                >
                  <X className="h-3 w-3" />
                </button>
              )}
            </div>
          )}

          {/* Per-site Shield Whitelist, Reader Mode, Force Dark, PiP (visible on http/https pages) */}
          {canBookmark && !focused && (
            <div className="hidden md:flex shrink-0 items-center gap-0.5">
              {onToggleSiteShield && (
                <button
                  type="button"
                  onClick={onToggleSiteShield}
                  title={siteShieldPaused ? t('siteShieldResume') : t('siteShieldPause')}
                  className={`flex h-6 w-6 items-center justify-center rounded-lg transition-colors ${
                    siteShieldPaused
                      ? 'bg-amber-500/15 text-amber-400 hover:bg-amber-500/25'
                      : 'text-emerald-400/80 hover:bg-white/[0.08] hover:text-emerald-300'
                  }`}
                >
                  {siteShieldPaused ? (
                    <ShieldOff className="h-3.5 w-3.5" />
                  ) : (
                    <Shield className="h-3.5 w-3.5" />
                  )}
                </button>
              )}
              {onToggleReaderMode && (
                <button
                  type="button"
                  onClick={onToggleReaderMode}
                  title={t('readerMode')}
                  className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-white/[0.08] hover:text-[var(--v-text)]"
                >
                  <BookOpen className="h-3.5 w-3.5" />
                </button>
              )}
              {onToggleForceDark && (
                <button
                  type="button"
                  onClick={onToggleForceDark}
                  title={t('forceDarkMode')}
                  className={`flex h-6 w-6 items-center justify-center rounded-lg transition-colors ${
                    forceDarkEnabled
                      ? 'bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                      : 'text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]'
                  }`}
                >
                  <Moon className="h-3.5 w-3.5" />
                </button>
              )}
              {onTogglePip && (
                <button
                  type="button"
                  onClick={onTogglePip}
                  title={t('pictureInPicture')}
                  className="flex h-6 w-6 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-white/[0.08] hover:text-[var(--v-text)]"
                >
                  <PictureInPicture2 className="h-3.5 w-3.5" />
                </button>
              )}
            </div>
          )}

          {/* Create Desktop Shortcut Button (visible on real http/https websites) */}
          {canBookmark && onCreateDesktopShortcut && (
            <motion.button
              type="button"
              whileTap={{ scale: 0.85 }}
              onClick={() => {
                onCreateDesktopShortcut();
                setShortcutCreated(true);
                window.setTimeout(() => setShortcutCreated(false), 2500);
              }}
              title={shortcutCreated ? t('desktopShortcutCreated') : t('createDesktopShortcut')}
              className={`flex h-6 w-6 shrink-0 items-center justify-center rounded-lg transition-colors ${
                shortcutCreated
                  ? 'text-[#34D399]'
                  : 'text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]'
              }`}
            >
              {shortcutCreated ? (
                <Check className="h-3.5 w-3.5" />
              ) : (
                <MonitorDown className="h-3.5 w-3.5" />
              )}
            </motion.button>
          )}

          {/* Animated Star Bookmark Toggle */}
          <motion.button
            type="button"
            disabled={!canBookmark}
            whileTap={canBookmark ? { scale: 0.82 } : undefined}
            animate={isBookmarked ? { scale: [1, 1.22, 1] } : { scale: 1 }}
            transition={{ duration: 0.25 }}
            onClick={onToggleBookmark}
            title={isBookmarked ? t('editBookmark') : t('addBookmark')}
            className={`flex h-6 w-6 shrink-0 items-center justify-center rounded-lg transition-colors disabled:opacity-30 ${
              isBookmarked
                ? 'text-[var(--v-accent-to)]'
                : 'text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]'
            }`}
          >
            <Star className={`h-3.5 w-3.5 ${isBookmarked ? 'fill-current' : ''}`} />
          </motion.button>

          {/* Smooth loading progress bar along the bottom edge */}
          <AnimatePresence>
            {activeTab.isLoading && (
              <motion.div
                initial={{ scaleX: 0, opacity: 0.9 }}
                animate={{
                  scaleX: Math.max(0.15, Math.min(1, (activeTab.loadProgress || 35) / 100)),
                  opacity: 1,
                }}
                exit={{ scaleX: 1, opacity: 0 }}
                transition={{ duration: 0.25, ease: 'easeOut' }}
                style={{
                  originX: 0,
                  background: 'linear-gradient(90deg, var(--v-accent-from), var(--v-accent-to))',
                }}
                className="pointer-events-none absolute bottom-0 left-0 h-[2px] w-full"
              />
            )}
          </AnimatePresence>
        </motion.form>

        {/* Omnibox Autocomplete Dropdown (inline only when host doesn't provide floating popover) */}
        <AnimatePresence>
          {showDropdown && !useExternalOmnibox && (
            <motion.div
              initial={{ opacity: 0, y: -6, scale: 0.99 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: -4, scale: 0.99 }}
              transition={{ duration: 0.14 }}
              className="absolute left-0 right-0 top-[42px] z-50 overflow-hidden rounded-2xl border border-white/15 bg-[var(--v-surface)] p-1.5 shadow-2xl"
            >
              <div className="max-h-72 overflow-y-auto space-y-0.5">
                {suggestions.map((item, idx) => {
                  const isActive = idx === selectedIndex;
                  return (
                    <div
                      key={item.key}
                      onMouseEnter={() => setSelectedIndex(idx)}
                      className={`group flex items-center justify-between gap-2 rounded-xl px-3 py-2 transition-colors ${
                        isActive ? 'bg-white/[0.1]' : 'hover:bg-white/[0.06]'
                      }`}
                    >
                      <button
                        type="button"
                        onMouseDown={(e) => e.preventDefault()}
                        onClick={() => commitNavigation(item.value)}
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
                            onClick={() => onRemoveHistoryEntry(item.historyId!)}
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
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </motion.div>
  );
};

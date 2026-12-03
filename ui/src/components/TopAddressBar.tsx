import React, { useEffect, useRef, useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { Globe, Lock, Search, Star, X } from 'lucide-react';
import type { BrowserTab } from '../types/browser';
import { useTranslation } from '../i18n/LanguageContext';

interface TopAddressBarProps {
  activeTab: BrowserTab;
  isBookmarked: boolean;
  onNavigate: (input: string) => void;
  onToggleBookmark: () => void;
  onOpenCommandPalette: () => void;
}

export const TopAddressBar: React.FC<TopAddressBarProps> = ({
  activeTab,
  isBookmarked,
  onNavigate,
  onToggleBookmark,
  onOpenCommandPalette,
}) => {
  const { t } = useTranslation();
  const [focused, setFocused] = useState(false);
  const [inputValue, setInputValue] = useState('');
  const inputRef = useRef<HTMLInputElement | null>(null);

  const isInternalNewTab =
    activeTab.url === 'vesper://newtab' || activeTab.url === 'vellum://newtab';
  const canBookmark =
    !isInternalNewTab &&
    activeTab.url.trim().length > 0 &&
    !activeTab.url.startsWith('vesper://') &&
    !activeTab.url.startsWith('vellum://');

  const formattedDisplayUrl = isInternalNewTab
    ? ''
    : activeTab.url.replace(/^vesper:\/\//, 'vellum://');

  useEffect(() => {
    if (!focused) {
      setInputValue(formattedDisplayUrl);
    }
  }, [formattedDisplayUrl, focused]);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const cleaned = inputValue.trim();
    if (!cleaned) return;
    onNavigate(cleaned);
    setFocused(false);
    inputRef.current?.blur();
  };

  return (
    <motion.div
      initial={{ opacity: 0, y: -8 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
      className="relative flex h-[44px] w-full shrink-0 items-center justify-center px-1"
    >
      <motion.form
        onSubmit={handleSubmit}
        animate={{
          scale: focused ? 1.006 : 1,
        }}
        transition={{ type: 'spring', stiffness: 420, damping: 32 }}
        style={
          focused
            ? {
                borderColor: 'var(--v-accent-solid)',
                boxShadow: '0 0 0 1px var(--v-accent-solid), 0 8px 26px -10px var(--v-accent-from)',
              }
            : undefined
        }
        className={`relative flex h-9 w-full max-w-3xl items-center gap-2.5 overflow-hidden rounded-xl border px-3 transition-colors duration-200 ${
          focused
            ? 'bg-[var(--v-input-bg)]'
            : 'border-white/10 bg-white/[0.05] hover:border-white/20 hover:bg-white/[0.08]'
        }`}
      >
        {/* Left status / search icon */}
        <motion.span
          key={isInternalNewTab ? 'search' : activeTab.isSecure ? 'lock' : 'globe'}
          initial={{ opacity: 0, scale: 0.8 }}
          animate={{ opacity: 1, scale: 1 }}
          transition={{ duration: 0.16 }}
          className="flex shrink-0 items-center justify-center"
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
        </motion.span>

        {/* Editable URL / Search Input */}
        <input
          ref={inputRef}
          type="text"
          value={inputValue}
          onChange={(e) => setInputValue(e.target.value)}
          onFocus={(e) => {
            setFocused(true);
            e.currentTarget.select();
          }}
          onBlur={() => {
            setFocused(false);
            setInputValue(formattedDisplayUrl);
          }}
          onKeyDown={(e) => {
            if (e.key === 'Escape') {
              setFocused(false);
              setInputValue(formattedDisplayUrl);
              inputRef.current?.blur();
            }
          }}
          placeholder={t('searchPlaceholder')}
          spellCheck={false}
          autoComplete="off"
          className="min-w-0 flex-1 bg-transparent text-[12.5px] font-normal text-[var(--v-text)] placeholder-[var(--v-muted)]/75 outline-none"
        />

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
    </motion.div>
  );
};

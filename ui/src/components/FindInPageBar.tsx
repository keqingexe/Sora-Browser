import React, { useEffect, useRef } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import { ChevronDown, ChevronUp, Search, X } from 'lucide-react';

interface FindInPageBarProps {
  isOpen: boolean;
  query: string;
  activeMatch: number;
  totalMatches: number;
  onQueryChange: (q: string) => void;
  onFindNext: (forward: boolean) => void;
  onClose: () => void;
}

export const FindInPageBar: React.FC<FindInPageBarProps> = ({
  isOpen,
  query,
  activeMatch,
  totalMatches,
  onQueryChange,
  onFindNext,
  onClose,
}) => {
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (isOpen) {
      setTimeout(() => {
        inputRef.current?.focus();
        inputRef.current?.select();
      }, 25);
    }
  }, [isOpen]);

  return (
    <AnimatePresence>
      {isOpen && (
        <motion.div
          key="find-in-page"
          initial={{ opacity: 0, y: -12, scale: 0.97 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: -10, scale: 0.97 }}
          transition={{ type: 'spring', stiffness: 400, damping: 32 }}
          className="vesper-glass absolute top-3 right-4 z-30 flex items-center gap-2 rounded-xl border border-white/10 px-3 py-1.5 shadow-2xl focus-within:border-[var(--v-accent-solid)]"
        >
          <Search className="h-3.5 w-3.5 text-[var(--v-muted)]" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => onQueryChange(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                onFindNext(!e.shiftKey);
              } else if (e.key === 'Escape') {
                e.preventDefault();
                onClose();
              }
            }}
            placeholder="Sayfada bul..."
            className="w-44 bg-transparent text-xs text-[var(--v-text)] placeholder-[var(--v-muted)]/70 outline-none"
          />
          {query && (
            <span className="font-mono text-[10.5px] text-[var(--v-muted)]">
              {totalMatches > 0 ? `${activeMatch}/${totalMatches}` : '0/0'}
            </span>
          )}
          <div className="flex items-center gap-0.5 border-l border-white/10 pl-1.5">
            <button
              onClick={() => onFindNext(false)}
              title="Önceki (Shift+Enter)"
              className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]"
            >
              <ChevronUp className="h-3.5 w-3.5" />
            </button>
            <button
              onClick={() => onFindNext(true)}
              title="Sonraki (Enter)"
              className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]"
            >
              <ChevronDown className="h-3.5 w-3.5" />
            </button>
            <button
              onClick={onClose}
              title="Kapat (Esc)"
              className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};

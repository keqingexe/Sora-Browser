import React, { useMemo, useState } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import { Bookmark, ExternalLink, Search, Trash2, X } from 'lucide-react';
import { SiteFavicon } from './SiteFavicon';
import type { BookmarkItem } from '../types/browser';

interface BookmarkDrawerProps {
  isOpen: boolean;
  bookmarks: BookmarkItem[];
  onClose: () => void;
  onOpenBookmark: (url: string, inNewTab?: boolean) => void;
  onRemoveBookmark: (id: string) => void;
}

export const BookmarkDrawer: React.FC<BookmarkDrawerProps> = ({
  isOpen,
  bookmarks,
  onClose,
  onOpenBookmark,
  onRemoveBookmark,
}) => {
  const [query, setQuery] = useState('');
  const [selectedFolder, setSelectedFolder] = useState<string>('Tümü');

  const folders = useMemo(() => {
    const unique = Array.from(new Set(bookmarks.map((b) => b.folder)));
    return ['Tümü', ...unique];
  }, [bookmarks]);

  const filtered = useMemo(() => {
    return bookmarks.filter((b) => {
      const folderMatch = selectedFolder === 'Tümü' || b.folder === selectedFolder;
      const q = query.trim().toLowerCase();
      const textMatch =
        !q || b.title.toLowerCase().includes(q) || b.url.toLowerCase().includes(q);
      return folderMatch && textMatch;
    });
  }, [bookmarks, query, selectedFolder]);

  return (
    <AnimatePresence>
      {isOpen && (
        <>
          <motion.div
            key="bookmark-backdrop"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onClick={onClose}
            className="fixed inset-0 z-30 bg-black/40 backdrop-blur-[2px]"
          />

          <motion.aside
            key="bookmark-drawer"
            initial={{ x: 320, opacity: 0.4 }}
            animate={{ x: 0, opacity: 1 }}
            exit={{ x: 320, opacity: 0 }}
            transition={{ type: 'spring', stiffness: 330, damping: 34 }}
            className="fixed right-2 top-[44px] bottom-2 z-40 flex w-80 flex-col rounded-2xl border border-white/10 bg-[var(--v-surface)]/95 backdrop-blur-md text-[var(--v-text)] shadow-2xl"
          >
            {/* Header */}
            <div className="flex items-center justify-between border-b border-white/10 px-4 py-3">
              <div className="flex items-center gap-2">
                <Bookmark className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
                <h2 className="font-serif text-base font-medium tracking-wide text-[var(--v-text)]">
                  Yer İmleri
                </h2>
              </div>
              <motion.button
                whileTap={{ scale: 0.9 }}
                onClick={onClose}
                className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]"
              >
                <X className="h-3.5 w-3.5" />
              </motion.button>
            </div>

            {/* Search & Folders */}
            <div className="space-y-2.5 border-b border-white/10 p-3.5">
              <div className="flex items-center gap-2 rounded-xl border border-white/10 bg-white/[0.05] px-2.5 py-1.5 focus-within:border-[var(--v-accent-solid)]">
                <Search className="h-3.5 w-3.5 text-[var(--v-muted)]" />
                <input
                  type="text"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder="Koleksiyonda ara..."
                  className="w-full bg-transparent text-xs text-[var(--v-text)] placeholder-[var(--v-muted)]/70 outline-none"
                />
              </div>

              <div className="flex flex-wrap gap-1.5">
                {folders.map((folder) => {
                  const active = selectedFolder === folder;
                  return (
                    <button
                      key={folder}
                      onClick={() => setSelectedFolder(folder)}
                      className={`rounded-full border px-2.5 py-0.5 text-[11px] transition-colors ${
                        active
                          ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                          : 'border-transparent bg-white/[0.04] text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]'
                      }`}
                    >
                      {folder}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Bookmark List */}
            <div className="flex-1 space-y-1 overflow-y-auto p-2.5">
              {filtered.length === 0 ? (
                <div className="py-12 text-center text-xs text-[var(--v-muted)]">
                  Eşleşen yer imi bulunamadı.
                </div>
              ) : (
                filtered.map((bm) => (
                  <motion.div
                    key={bm.id}
                    layout
                    onClick={() => {
                      onOpenBookmark(bm.url, false);
                      onClose();
                    }}
                    className="group flex cursor-pointer items-center justify-between gap-2 rounded-xl border border-transparent p-2.5 transition-colors hover:border-white/10 hover:bg-white/[0.05]"
                  >
                    <div className="flex min-w-0 flex-1 items-center gap-2.5">
                      <SiteFavicon url={bm.url} title={bm.title} size={16} />
                      <div className="min-w-0 flex-1">
                        <div className="truncate text-xs font-medium text-[var(--v-text)]">
                          {bm.title}
                        </div>
                        <div className="mt-0.5 truncate font-mono text-[10px] text-[var(--v-muted)]">
                          {bm.url}
                        </div>
                      </div>
                    </div>

                    <div className="flex items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100">
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          onOpenBookmark(bm.url, true);
                        }}
                        title="Yeni Sekmede Aç"
                        className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]"
                      >
                        <ExternalLink className="h-3 w-3" />
                      </button>
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          onRemoveBookmark(bm.id);
                        }}
                        title="Kaldır"
                        className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-[var(--v-accent-from)] hover:text-[var(--v-accent-contrast)]"
                      >
                        <Trash2 className="h-3 w-3" />
                      </button>
                    </div>
                  </motion.div>
                ))
              )}
            </div>
          </motion.aside>
        </>
      )}
    </AnimatePresence>
  );
};

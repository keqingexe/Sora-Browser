import React, { useEffect, useState } from 'react';
import { AnimatePresence, Reorder, motion } from 'framer-motion';
import {
  ArrowLeft,
  ArrowRight,
  Bookmark,
  Check,
  ChevronDown,
  ChevronRight,
  Clock,
  Compass,
  Download,
  Folder,
  FolderPlus,
  Github,
  Globe,
  Headphones,
  Loader2,
  Pencil,
  Pin,
  PinOff,
  Plus,
  Puzzle,
  RotateCw,
  Settings,
  Shield,
  ShieldOff,
  Sparkles,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import type { BlockedRequestLog, BookmarkItem, BrowserTab, WorkspaceId } from '../types/browser';
import type { UpdateProgressInfo, UpdateStatusInfo, WebStoreDetectionEvent } from '../ipc/soraBridge';
import { useTranslation } from '../i18n/LanguageContext';
import { translateDefaultFolder } from '../i18n/translations';

interface ZenSidebarProps {
  collapsed: boolean;
  tabs: BrowserTab[];
  activeTab: BrowserTab;
  activeWorkspace: WorkspaceId;
  bookmarks: BookmarkItem[];
  bookmarkFolders: string[];
  shieldEnabled: boolean;
  shieldPanelOpen: boolean;
  activeSiteHost: string;
  blockedLogs: BlockedRequestLog[];
  detectedWebStoreExt?: WebStoreDetectionEvent | null;
  installedExtensionIds?: string[];
  crxInstalling?: boolean;
  onInstallWebStoreExt?: (extensionId: string) => void;
  showDefaultBrowserPrompt?: boolean;
  onSetDefaultBrowser?: () => void;
  onDismissDefaultBrowser?: () => void;
  updateStatus?: UpdateStatusInfo | null;
  updateProgress?: UpdateProgressInfo | null;
  onInstallUpdate?: () => void;
  downloadsOpen: boolean;
  activeDownloadCount?: number;
  mediaOpen: boolean;
  onSelectWorkspace: (ws: WorkspaceId) => void;
  onSelectTab: (tabId: string) => void;
  onCloseTab: (tabId: string) => void;
  onTogglePinTab: (tabId: string) => void;
  onNewTab: () => void;
  onSaveBookmark: (url: string, title: string, folder: string) => void;
  onRenameBookmark: (id: string, newTitle: string) => void;
  onRemoveBookmark: (id: string) => void;
  onRemoveBookmarkByUrl: (url: string) => void;
  onCreateBookmarkFolder: (folderName: string) => void;
  onOpenBookmark: (url: string, inNewTab?: boolean) => void;
  onToggleMuteTab: (tabId: string) => void;
  onReorderWorkspaceTabs: (reordered: BrowserTab[]) => void;
  onBack: () => void;
  onForward: () => void;
  onReload: () => void;
  onStopLoad?: () => void;
  onOpenUrlBar: () => void;
  onToggleShield: () => void;
  onToggleShieldPanel: () => void;
  onCloseShieldPanel: () => void;
  onToggleDownloads: () => void;
  onToggleMedia: () => void;
  onOpenHistory: () => void;
  onOpenExtensions: () => void;
  onOpenSettings: () => void;
  onOpenGithub: () => void;
}

const TabFavicon: React.FC<{ url: string; size?: number }> = ({ url, size = 16 }) => {
  const [failed, setFailed] = useState(false);
  if (url.startsWith('sora://') || url.startsWith('sora://')) {
    return <Sparkles className="h-4 w-4 shrink-0" />;
  }
  let host = '';
  try {
    host = new URL(url).hostname;
  } catch {
    host = '';
  }
  if (!host || failed) {
    return <Globe className="h-4 w-4 shrink-0" />;
  }
  return (
    <img
      src={`https://www.google.com/s2/favicons?domain=${encodeURIComponent(host)}&sz=64`}
      alt=""
      width={size}
      height={size}
      onError={() => setFailed(true)}
      className="h-4 w-4 shrink-0 rounded-sm object-contain"
    />
  );
};

export const ZenSidebar: React.FC<ZenSidebarProps> = ({
  collapsed,
  tabs,
  activeTab,
  activeWorkspace,
  bookmarks,
  bookmarkFolders,
  shieldEnabled,
  shieldPanelOpen,
  activeSiteHost,
  blockedLogs,
  detectedWebStoreExt: _detectedWebStoreExt = null,
  installedExtensionIds: _installedExtensionIds = [],
  crxInstalling: _crxInstalling = false,
  onInstallWebStoreExt: _onInstallWebStoreExt,
  showDefaultBrowserPrompt = false,
  onSetDefaultBrowser,
  onDismissDefaultBrowser,
  updateStatus = null,
  updateProgress = null,
  onInstallUpdate,
  downloadsOpen,
  activeDownloadCount = 0,
  mediaOpen,
  onSelectWorkspace,
  onSelectTab,
  onCloseTab,
  onTogglePinTab,
  onNewTab,
  onSaveBookmark: _onSaveBookmark,
  onRenameBookmark,
  onRemoveBookmark,
  onRemoveBookmarkByUrl: _onRemoveBookmarkByUrl,
  onCreateBookmarkFolder,
  onOpenBookmark,
  onToggleMuteTab,
  onReorderWorkspaceTabs,
  onBack,
  onForward,
  onReload,
  onStopLoad,
  onOpenUrlBar: _onOpenUrlBar,
  onToggleShield,
  onToggleShieldPanel,
  onCloseShieldPanel,
  onToggleDownloads,
  onToggleMedia,
  onOpenHistory,
  onOpenExtensions,
  onOpenSettings,
  onOpenGithub,
}) => {
  const { t } = useTranslation();
  const [bookmarksExpanded, setBookmarksExpanded] = useState(false);
  const [selectedFolder, setSelectedFolder] = useState<string>('Tümü');
  const [newFolderInput, setNewFolderInput] = useState('');
  const [showNewFolderInput, setShowNewFolderInput] = useState(false);
  const [editingBookmarkId, setEditingBookmarkId] = useState<string | null>(null);
  const [editingBookmarkTitle, setEditingBookmarkTitle] = useState('');
  const [tabContextMenu, setTabContextMenu] = useState<{
    tabId: string;
    x: number;
    y: number;
  } | null>(null);

  useEffect(() => {
    if (!tabContextMenu) return;
    const dismiss = () => setTabContextMenu(null);
    window.addEventListener('click', dismiss);
    window.addEventListener('contextmenu', dismiss);
    return () => {
      window.removeEventListener('click', dismiss);
      window.removeEventListener('contextmenu', dismiss);
    };
  }, [tabContextMenu]);

  const workspaceTabs = tabs.filter((t) => t.workspace === activeWorkspace);
  const pinnedTabs = workspaceTabs.filter((t) => t.pinned);
  const regularTabs = workspaceTabs.filter((t) => !t.pinned);
  const canGoBack = activeTab.historyIndex > 0;
  const canGoForward = activeTab.historyIndex + 1 < activeTab.history.length;
  const blockedCount = blockedLogs.length;
  const adCount = blockedLogs.filter((l) => l.category === 'Reklam').length;
  const trackerCount = blockedLogs.filter((l) => l.category === 'İzleyici').length;
  const telemetryCount = blockedLogs.filter((l) => l.category === 'Telemetri').length;

  const visibleBookmarks =
    selectedFolder === 'Tümü'
      ? bookmarks
      : bookmarks.filter((b) => b.folder === selectedFolder);

  const getTabDisplayTitle = (tab: BrowserTab): string => {
    const norm = tab.url.replace(/^sora:\/\//, 'sora://');
    if (norm === 'sora://newtab') return t('newTab');
    if (norm === 'sora://settings') return t('settings');
    if (norm === 'sora://history') return t('history');
    if (norm === 'sora://extensions') return t('extensions');
    return tab.title;
  };

  return (
    <motion.aside
      animate={{ width: collapsed ? 56 : 230 }}
      transition={{ type: 'spring', stiffness: 360, damping: 34 }}
      className="flex min-h-0 self-stretch shrink-0 flex-col bg-[var(--v-bg)] text-[var(--v-text)] overflow-hidden"
    >
      {/* Top: Back / Forward / Reload + Compact URL/Search Pill */}
      <div className="shrink-0 space-y-2 pb-2.5">
        {!collapsed ? (
          <div className="flex items-center justify-between px-0.5">
            <div className="flex items-center gap-1">
              <button
                disabled={!canGoBack}
                onClick={onBack}
                title={t('back')}
                className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-white/[0.08] hover:text-[var(--v-text)] disabled:opacity-25 disabled:hover:bg-transparent"
              >
                <ArrowLeft className="h-4 w-4" />
              </button>
              <button
                disabled={!canGoForward}
                onClick={onForward}
                title={t('forward')}
                className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-white/[0.08] hover:text-[var(--v-text)] disabled:opacity-25 disabled:hover:bg-transparent"
              >
                <ArrowRight className="h-4 w-4" />
              </button>
              {activeTab.isLoading && onStopLoad ? (
                <button
                  onClick={onStopLoad}
                  title={t('stopLoading')}
                  className="flex h-8 w-8 items-center justify-center rounded-lg bg-[var(--v-accent-soft)] text-[var(--v-accent-to)] transition-colors hover:bg-[var(--v-accent-solid)] hover:text-white"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              ) : (
                <button
                  onClick={onReload}
                  title={t('reload')}
                  className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-white/[0.08] hover:text-[var(--v-text)]"
                >
                  <RotateCw className="h-3.5 w-3.5" />
                </button>
              )}
            </div>

            <button
              onClick={onToggleMedia}
              data-popover-trigger="true"
              title={t('mediaEngine')}
              className={`flex h-8 w-8 items-center justify-center rounded-lg transition-colors ${
                mediaOpen || activeTab.isAudible
                  ? 'bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                  : 'text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]'
              }`}
            >
              <Headphones className="h-4 w-4" />
            </button>
          </div>
        ) : (
          <div className="flex justify-center">
            {activeTab.isLoading && onStopLoad ? (
              <button
                onClick={onStopLoad}
                title={t('stopLoading')}
                className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--v-accent-soft)] text-[var(--v-accent-to)] transition-colors hover:bg-[var(--v-accent-solid)] hover:text-white"
              >
                <X className="h-4 w-4" />
              </button>
            ) : (
              <button
                onClick={onReload}
                title={t('reload')}
                className="flex h-9 w-9 items-center justify-center rounded-xl text-[var(--v-muted)] transition-colors hover:bg-white/[0.08] hover:text-[var(--v-text)]"
              >
                <RotateCw className="h-4 w-4" />
              </button>
            )}
          </div>
        )}

        {/* Default Browser Startup Prompt */}
        {!collapsed && showDefaultBrowserPrompt && onSetDefaultBrowser && (
          <div className="rounded-xl border border-[var(--v-accent-border)] bg-[var(--v-surface)] p-2.5 shadow-lg">
            <div className="flex items-center justify-between gap-1 text-[11px] font-semibold text-[var(--v-text)]">
              <span className="flex items-center gap-1.5 truncate">
                <Globe className="h-3.5 w-3.5 shrink-0 text-[var(--v-accent-to)]" />
                {t('defaultBrowserTitle')}
              </span>
              {onDismissDefaultBrowser && (
                <button
                  type="button"
                  onClick={onDismissDefaultBrowser}
                  className="text-[var(--v-muted)] hover:text-[var(--v-text)]"
                >
                  <X className="h-3 w-3" />
                </button>
              )}
            </div>
            <p className="mt-1 text-[10px] leading-snug text-[var(--v-muted)]">
              {t('defaultBrowserDesc')}
            </p>
            <div className="mt-2 flex items-center gap-1.5">
              <button
                type="button"
                onClick={onSetDefaultBrowser}
                className="sora-accent-gradient flex-1 rounded-lg py-1 text-[10.5px] font-semibold"
              >
                {t('makeDefaultBrowser')}
              </button>
              {onDismissDefaultBrowser && (
                <button
                  type="button"
                  onClick={onDismissDefaultBrowser}
                  className="rounded-lg border border-white/10 bg-white/[0.05] px-2 py-1 text-[10.5px] text-[var(--v-muted)] hover:text-[var(--v-text)]"
                >
                  {t('notNow')}
                </button>
              )}
            </div>
          </div>
        )}

      </div>

      {/* Workspaces & Quick GitHub Shortcut (Genel / GitHub) */}
      <div
        className={`shrink-0 mb-2.5 border-y border-white/10 py-2 ${
          collapsed ? 'flex flex-col items-center gap-1' : 'grid grid-cols-2 gap-1.5'
        }`}
      >
        <button
          type="button"
          onClick={() => onSelectWorkspace('genel')}
          title={t('general')}
          className={`relative flex items-center justify-center rounded-lg border py-1.5 text-[11.5px] font-medium transition-all duration-200 ${
            collapsed ? 'h-8 w-8 px-0' : 'gap-1.5 px-2'
          } ${
            activeWorkspace === 'genel'
              ? 'border-[var(--v-accent-border)] bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
              : 'border-transparent bg-white/[0.04] text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]'
          }`}
        >
          <Compass className="h-3.5 w-3.5 shrink-0" />
          {!collapsed && <span className="truncate">{t('general')}</span>}
        </button>

        <button
          type="button"
          onClick={onOpenGithub}
          title="GitHub (https://github.com)"
          className={`relative flex items-center justify-center rounded-lg border border-transparent bg-white/[0.04] py-1.5 text-[11.5px] font-medium text-[var(--v-muted)] transition-all duration-200 hover:border-[var(--v-accent-border)] hover:bg-white/[0.09] hover:text-[var(--v-text)] ${
            collapsed ? 'h-8 w-8 px-0' : 'gap-1.5 px-2'
          }`}
        >
          <Github className="h-3.5 w-3.5 shrink-0" />
          {!collapsed && <span className="truncate">GitHub</span>}
        </button>
      </div>

      {/* Collapsible Bookmarks & Folders Drawer */}
      {!collapsed && (
        <div className="shrink-0 mb-2 rounded-xl border border-white/10 bg-white/[0.03]">
          <div className="flex items-center justify-between px-2.5 py-1.5">
            <button
              type="button"
              onClick={() => setBookmarksExpanded((v) => !v)}
              className="flex flex-1 items-center gap-1.5 text-[11.5px] font-medium text-[var(--v-muted)] hover:text-[var(--v-text)]"
            >
              {bookmarksExpanded ? (
                <ChevronDown className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
              ) : (
                <ChevronRight className="h-3.5 w-3.5" />
              )}
              <Bookmark className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
              <span>{t('bookmarks')}</span>
              <span className="ml-auto font-mono text-[10px] text-[var(--v-muted)]/70">
                {bookmarks.length}
              </span>
            </button>
            {bookmarksExpanded && (
              <button
                type="button"
                onClick={() => setShowNewFolderInput((v) => !v)}
                title="Yeni Klasör Oluştur"
                className="ml-1.5 flex h-5 w-5 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
              >
                <FolderPlus className="h-3.5 w-3.5" />
              </button>
            )}
          </div>

          {bookmarksExpanded && (
            <div className="space-y-2 border-t border-white/10 p-2">
              {showNewFolderInput && (
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    if (!newFolderInput.trim()) return;
                    onCreateBookmarkFolder(newFolderInput.trim());
                    setSelectedFolder(newFolderInput.trim());
                    setNewFolderInput('');
                    setShowNewFolderInput(false);
                  }}
                  className="flex items-center gap-1"
                >
                  <input
                    type="text"
                    value={newFolderInput}
                    onChange={(e) => setNewFolderInput(e.target.value)}
                    placeholder={t('folderNamePlaceholder')}
                    className="min-w-0 flex-1 rounded-lg border border-white/10 bg-[var(--v-input-bg)] px-2 py-1 text-[11px] text-[var(--v-text)] outline-none focus:border-[var(--v-accent-solid)]"
                  />
                  <button
                    type="submit"
                    className="sora-accent-gradient rounded-lg px-2 py-1 text-[10.5px] font-semibold"
                  >
                    {t('add')}
                  </button>
                </form>
              )}

              {/* Folder Filter Chips */}
              <div className="flex flex-wrap gap-1">
                {['Tümü', ...bookmarkFolders].map((folder) => {
                  const isSel = selectedFolder === folder;
                  return (
                    <button
                      key={folder}
                      type="button"
                      onClick={() => setSelectedFolder(folder)}
                      className={`inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[10px] transition-colors ${
                        isSel
                          ? 'bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                          : 'bg-white/[0.05] text-[var(--v-muted)] hover:text-[var(--v-text)]'
                      }`}
                    >
                      {folder !== 'Tümü' && <Folder className="h-2.5 w-2.5" />}
                      <span>{folder === 'Tümü' ? t('all') : translateDefaultFolder(folder, t)}</span>
                    </button>
                  );
                })}
              </div>

              {/* Bookmark Entries */}
              <div className="max-h-32 space-y-0.5 overflow-y-auto pr-0.5">
                {visibleBookmarks.length === 0 ? (
                  <div className="py-2 text-center text-[10.5px] text-[var(--v-muted)]/70">
                    {t('noBookmarksInFolder')}
                  </div>
                ) : (
                  visibleBookmarks.map((bm) => {
                    const isEditing = editingBookmarkId === bm.id;
                    if (isEditing) {
                      return (
                        <form
                          key={bm.id}
                          onSubmit={(e) => {
                            e.preventDefault();
                            const trimmed = editingBookmarkTitle.trim();
                            if (trimmed) onRenameBookmark(bm.id, trimmed);
                            setEditingBookmarkId(null);
                          }}
                          className="flex items-center gap-1 rounded-lg bg-white/[0.08] px-1.5 py-1"
                        >
                          <input
                            type="text"
                            autoFocus
                            value={editingBookmarkTitle}
                            onChange={(e) => setEditingBookmarkTitle(e.target.value)}
                            onKeyDown={(e) => {
                              if (e.key === 'Escape') setEditingBookmarkId(null);
                            }}
                            className="min-w-0 flex-1 rounded bg-[var(--v-input-bg)] px-1.5 py-0.5 text-[11px] text-[var(--v-text)] outline-none ring-1 ring-[var(--v-accent-solid)]"
                          />
                          <button
                            type="submit"
                            title={t('save')}
                            className="flex h-5 w-5 shrink-0 items-center justify-center rounded bg-[#10B981]/20 text-[#34D399] hover:bg-[#10B981]/35"
                          >
                            <Check className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            onClick={() => setEditingBookmarkId(null)}
                            className="flex h-5 w-5 shrink-0 items-center justify-center rounded text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
                          >
                            <X className="h-3 w-3" />
                          </button>
                        </form>
                      );
                    }

                    return (
                      <div
                        key={bm.id}
                        className="group flex items-center justify-between gap-1 rounded-lg px-1.5 py-1 hover:bg-white/[0.06]"
                      >
                        <button
                          type="button"
                          onClick={() => onOpenBookmark(bm.url, false)}
                          title={bm.url}
                          className="flex min-w-0 flex-1 items-center gap-1.5 text-left"
                        >
                          <TabFavicon url={bm.url} size={13} />
                          <span className="truncate text-[11.5px] text-[var(--v-text)]/90">{bm.title}</span>
                        </button>
                        <div className="flex shrink-0 items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100">
                          <button
                            type="button"
                            onClick={() => {
                              setEditingBookmarkId(bm.id);
                              setEditingBookmarkTitle(bm.title);
                            }}
                            title={t('renameBookmark')}
                            className="flex h-5 w-5 items-center justify-center rounded text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-accent-to)]"
                          >
                            <Pencil className="h-2.5 w-2.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => onRemoveBookmark(bm.id)}
                            title="Sil"
                            className="flex h-5 w-5 items-center justify-center rounded text-[var(--v-muted)] hover:bg-[var(--v-accent-soft)] hover:text-[var(--v-accent-to)]"
                          >
                            <X className="h-2.5 w-2.5" />
                          </button>
                        </div>
                      </div>
                    );
                  })
                )}
              </div>
            </div>
          )}
        </div>
      )}

      {/* New Tab Action */}
      <button
        type="button"
        onClick={onNewTab}
        title={`${t('newTab')} (Ctrl+T)`}
        className={`mb-2 flex h-9 w-full shrink-0 items-center rounded-xl border border-white/10 bg-white/[0.04] text-[13px] font-medium text-[var(--v-muted)] transition-all duration-200 hover:border-[var(--v-accent-border)] hover:bg-white/[0.09] hover:text-[var(--v-text)] ${
          collapsed ? 'justify-center px-0' : 'gap-2 px-3'
        }`}
      >
        <Plus className="h-4 w-4 shrink-0" />
        {!collapsed && <span>{t('newTab')}</span>}
      </button>

      {/* Zen Pinned Tabs Grid */}
      {pinnedTabs.length > 0 && (
        <div
          className={`shrink-0 mb-2 pb-2 border-b border-white/10 ${
            collapsed ? 'flex flex-col items-center gap-1.5' : 'grid grid-cols-3 gap-1.5'
          }`}
        >
          {pinnedTabs.map((tab) => {
            const isActive = tab.id === activeTab.id;
            return (
              <div
                key={tab.id}
                onClick={() => onSelectTab(tab.id)}
                onAuxClick={(e) => {
                  if (e.button === 1) {
                    e.preventDefault();
                    e.stopPropagation();
                    onCloseTab(tab.id);
                  }
                }}
                onContextMenu={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  setTabContextMenu({ tabId: tab.id, x: e.clientX, y: e.clientY });
                }}
                title={`${tab.title} (Sabitlenmiş — kapatmak için × veya sağ tık)`}
                className={`group relative flex cursor-pointer flex-col items-center justify-center rounded-xl border transition-all duration-200 ${
                  collapsed ? 'h-9 w-9 p-0' : 'gap-1 px-1.5 py-2'
                } ${
                  isActive
                    ? 'sora-accent-gradient border-transparent font-semibold shadow-md'
                    : 'border-white/10 bg-white/[0.05] text-[var(--v-muted)] hover:border-[var(--v-accent-border)] hover:bg-white/[0.09] hover:text-[var(--v-text)]'
                }`}
              >
                {!collapsed && (
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onCloseTab(tab.id);
                    }}
                    title={t('closeTab')}
                    className={`absolute right-1 top-1 flex h-4 w-4 items-center justify-center rounded-md opacity-0 transition-opacity group-hover:opacity-100 ${
                      isActive
                        ? 'text-white/90 hover:bg-black/20'
                        : 'text-[var(--v-muted)] hover:bg-white/15 hover:text-[var(--v-text)]'
                    }`}
                  >
                    <X className="h-2.5 w-2.5" />
                  </button>
                )}
                <TabFavicon url={tab.url} size={16} />
                {!collapsed && (
                  <span className="w-full truncate text-center text-[10px] leading-tight">
                    {getTabDisplayTitle(tab)}
                  </span>
                )}
              </div>
            );
          })}
        </div>
      )}

      {/* Animated Vertical Tab List */}
      <div className="min-h-0 flex-1 overflow-y-auto pr-0.5">
        <Reorder.Group
          axis="y"
          values={regularTabs}
          onReorder={(reorderedRegular) => onReorderWorkspaceTabs([...pinnedTabs, ...reorderedRegular])}
          className="space-y-1"
        >
          <AnimatePresence initial={false}>
            {regularTabs.map((tab) => {
              const isActive = tab.id === activeTab.id;
              return (
                <Reorder.Item
                  key={tab.id}
                  value={tab}
                  layout
                  initial={{ opacity: 0, y: -6, scale: 0.96 }}
                  animate={{ opacity: 1, y: 0, scale: 1 }}
                  exit={{ opacity: 0, x: -12, scale: 0.94 }}
                  transition={{ type: 'spring', stiffness: 420, damping: 32 }}
                  className="list-none"
                >
                  <div
                    onClick={() => onSelectTab(tab.id)}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      setTabContextMenu({ tabId: tab.id, x: e.clientX, y: e.clientY });
                    }}
                    title={tab.title}
                    className={`group relative flex h-9 cursor-pointer items-center rounded-xl transition-all duration-200 ${
                      collapsed ? 'justify-center px-0' : 'gap-2.5 px-3'
                    } ${
                      isActive
                        ? 'sora-accent-gradient font-semibold shadow-lg'
                        : 'text-[var(--v-muted)] hover:bg-white/[0.06] hover:text-[var(--v-text)]'
                    }`}
                  >
                    <span className="flex h-4 w-4 shrink-0 items-center justify-center">
                      <TabFavicon url={tab.url} size={16} />
                    </span>

                    {!collapsed && (
                      <span className="min-w-0 flex-1 truncate text-[13px]">
                        {getTabDisplayTitle(tab)}
                      </span>
                    )}

                    {!collapsed && tab.isAudible && (
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          onToggleMuteTab(tab.id);
                        }}
                        title={tab.isMuted ? 'Sesi Aç' : 'Sustur'}
                        className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-md transition-colors ${
                          isActive ? 'hover:bg-black/20' : 'hover:bg-white/10'
                        }`}
                      >
                        {tab.isMuted ? (
                          <VolumeX className="h-3.5 w-3.5 opacity-60" />
                        ) : (
                          <Volume2 className="h-3.5 w-3.5" />
                        )}
                      </button>
                    )}

                    {!collapsed && (
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          onTogglePinTab(tab.id);
                        }}
                        title="Sekmeyi Sabitle"
                        className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-md opacity-0 transition-opacity group-hover:opacity-100 ${
                          isActive
                            ? 'text-white/80 hover:bg-black/20 hover:text-white'
                            : 'text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]'
                        }`}
                      >
                        <Pin className="h-3 w-3" />
                      </button>
                    )}

                    {!collapsed && (
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          onCloseTab(tab.id);
                        }}
                        title={t('closeTab')}
                        className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-md opacity-0 transition-opacity group-hover:opacity-100 ${
                          isActive
                            ? 'text-white/80 hover:bg-black/20 hover:text-white'
                            : 'text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]'
                        }`}
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    )}
                  </div>
                </Reorder.Item>
              );
            })}
          </AnimatePresence>
        </Reorder.Group>
      </div>

      {/* Tab Right-Click Context Menu (Pin / Unpin / Close) */}
      {tabContextMenu && (() => {
        const targetTab = tabs.find((t) => t.id === tabContextMenu.tabId);
        if (!targetTab) return null;
        return (
          <div
            style={{ left: Math.min(tabContextMenu.x, 120), top: tabContextMenu.y }}
            onClick={(e) => e.stopPropagation()}
            className="fixed z-50 w-44 rounded-xl border border-white/15 bg-[var(--v-surface)] p-1 shadow-2xl"
          >
            <button
              type="button"
              onClick={() => {
                onTogglePinTab(targetTab.id);
                setTabContextMenu(null);
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs text-[var(--v-text)] hover:bg-white/[0.08]"
            >
              {targetTab.pinned ? (
                <>
                  <PinOff className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
                  <span>{t('unpinTab')}</span>
                </>
              ) : (
                <>
                  <Pin className="h-3.5 w-3.5 text-[var(--v-accent-to)]" />
                  <span>{t('pinTab')}</span>
                </>
              )}
            </button>
            <button
              type="button"
              onClick={() => {
                onCloseTab(targetTab.id);
                setTabContextMenu(null);
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs text-[var(--v-accent-to)] hover:bg-[var(--v-accent-soft)]"
            >
              <X className="h-3.5 w-3.5" />
              <span>{t('closeTab')}</span>
            </button>
          </div>
        );
      })()}

      {/* Bottom Security Shield Detail Card, Badge & Utility Bar */}
      <div className="mt-auto shrink-0 space-y-2 border-t border-white/10 pt-2.5">
        <AnimatePresence>
          {shieldPanelOpen && !collapsed && (
            <motion.div
              key="shield-detail-card"
              initial={{ opacity: 0, y: 10, scale: 0.97 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: 8, scale: 0.97 }}
              transition={{ type: 'spring', stiffness: 380, damping: 30 }}
              className="rounded-2xl border border-white/10 bg-[var(--v-surface)] p-3 shadow-2xl"
            >
              {/* Header + Site-Specific Toggle */}
              <div className="flex items-center justify-between gap-2 border-b border-white/10 pb-2.5">
                <div className="min-w-0">
                  <div className="flex items-center gap-1.5 text-[11.5px] font-semibold text-[var(--v-text)]">
                    <Shield
                      className={`h-3.5 w-3.5 shrink-0 ${
                        shieldEnabled ? 'text-[#10B981]' : 'text-[var(--v-muted)]'
                      }`}
                    />
                    <span className="truncate">{activeSiteHost || t('generalProtection')}</span>
                  </div>
                  <div className="mt-0.5 text-[10px] text-[var(--v-muted)]">
                    {shieldEnabled ? t('shieldOnSite') : t('shieldOffSite')}
                  </div>
                </div>

                <div className="flex items-center gap-1.5 shrink-0">
                  <button
                    type="button"
                    onClick={onToggleShield}
                    title={shieldEnabled ? 'Kalkanı Kapat' : 'Kalkanı Aç'}
                    className={`relative h-5 w-9 rounded-full transition-colors ${
                      shieldEnabled ? 'bg-[#10B981]' : 'bg-white/15'
                    }`}
                  >
                    <span
                      className={`absolute top-0.5 h-4 w-4 rounded-full bg-white transition-transform ${
                        shieldEnabled ? 'left-[18px]' : 'left-0.5'
                      }`}
                    />
                  </button>
                  <button
                    type="button"
                    onClick={onCloseShieldPanel}
                    title={t('close')}
                    className="flex h-5 w-5 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </div>
              </div>

              {/* Category Breakdown */}
              <div className="mt-2.5 grid grid-cols-3 gap-1">
                <div className="rounded-lg border border-white/10 bg-white/[0.04] px-1.5 py-1.5 text-center">
                  <div className="font-mono text-xs font-semibold text-[var(--v-accent-to)]">{adCount}</div>
                  <div className="text-[9.5px] text-[var(--v-muted)]">{t('categoryAd')}</div>
                </div>
                <div className="rounded-lg border border-white/10 bg-white/[0.04] px-1.5 py-1.5 text-center">
                  <div className="font-mono text-xs font-semibold text-[#34D399]">
                    {trackerCount}
                  </div>
                  <div className="text-[9.5px] text-[var(--v-muted)]">{t('categoryTracker')}</div>
                </div>
                <div className="rounded-lg border border-white/10 bg-white/[0.04] px-1.5 py-1.5 text-center">
                  <div className="font-mono text-xs font-semibold text-[#38BDF8]">
                    {telemetryCount}
                  </div>
                  <div className="text-[9.5px] text-[var(--v-muted)]">{t('categoryTelemetry')}</div>
                </div>
              </div>

              {/* Live Blocked Domains Log */}
              <div className="mt-2.5">
                <div className="mb-1 flex items-center justify-between text-[10px] font-medium uppercase tracking-wider text-[var(--v-muted)]/80">
                  <span>{t('blockedDomains')}</span>
                  <span className="font-mono text-[#34D399]">{blockedCount}</span>
                </div>
                <div className="max-h-36 space-y-1 overflow-y-auto pr-0.5">
                  {blockedLogs.length === 0 ? (
                    <div className="rounded-lg bg-white/[0.03] px-2 py-3 text-center text-[10.5px] text-[var(--v-muted)]">
                      {t('noBlockedYet')}
                    </div>
                  ) : (
                    blockedLogs.slice(0, 25).map((item, idx) => (
                      <div
                        key={`${item.timestamp}-${idx}`}
                        title={item.url}
                        className="flex items-center justify-between gap-1.5 rounded-lg bg-white/[0.04] px-2 py-1 text-[10.5px]"
                      >
                        <span className="min-w-0 truncate font-mono text-[var(--v-text)]/90">
                          {item.domain}
                        </span>
                        <span
                          className={`shrink-0 rounded px-1 py-0.5 text-[9px] font-medium ${
                            item.category === 'Reklam'
                              ? 'bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                              : item.category === 'İzleyici'
                                ? 'bg-[#10B981]/20 text-[#34D399]'
                                : 'bg-[#38BDF8]/20 text-[#38BDF8]'
                          }`}
                        >
                          {item.category}
                        </span>
                      </div>
                    ))
                  )}
                </div>
              </div>
            </motion.div>
          )}
        </AnimatePresence>

        <button
          type="button"
          onClick={onToggleShieldPanel}
          title={
            shieldEnabled
              ? `Sora Kalkanı Aktif (${blockedCount} istek engellendi) — Detaylar için tıkla`
              : 'Sora Kalkanı Devre Dışı — Detaylar için tıkla'
          }
          className={`flex h-9 w-full items-center rounded-xl border bg-white/[0.05] backdrop-blur-md text-xs transition-all duration-200 ${
            shieldPanelOpen
              ? 'border-[#10B981]/70 bg-[#10B981]/15'
              : shieldEnabled
                ? 'border-[#10B981]/30 hover:border-[#10B981]/60 hover:bg-[#10B981]/10'
                : 'border-white/10 hover:border-white/20 hover:bg-white/[0.08]'
          } ${collapsed ? 'justify-center px-0' : 'justify-between px-3'}`}
        >
          <span className="flex items-center gap-2 font-medium text-[var(--v-text)]">
            {shieldEnabled ? (
              <Shield className="h-4 w-4 shrink-0 text-[#10B981] drop-shadow-[0_0_8px_rgba(16,185,129,0.5)]" />
            ) : (
              <ShieldOff className="h-4 w-4 shrink-0 text-[var(--v-muted)]/60" />
            )}
            {!collapsed && <span>{t('shield')}</span>}
          </span>
          {!collapsed && (
            <span
              className={`rounded-md px-1.5 py-0.5 font-mono text-[11px] font-semibold ${
                shieldEnabled
                  ? 'bg-[#10B981]/20 text-[#34D399]'
                  : 'bg-white/[0.06] text-[var(--v-muted)]'
              }`}
            >
              {shieldEnabled ? blockedCount : t('off')}
            </span>
          )}
        </button>

        {/* Dynamic Auto-Updater Button: ONLY visible when a newer GitHub Release exists */}
        {updateStatus?.updateAvailable && onInstallUpdate && (
          <button
            type="button"
            disabled={Boolean(updateProgress)}
            onClick={onInstallUpdate}
            title={`${t('updateBtn')} (${updateStatus.latestVersion})`}
            className={`sora-accent-gradient relative overflow-hidden flex w-full items-center justify-center gap-1.5 rounded-xl py-1.5 text-[11px] font-semibold shadow-md transition-opacity hover:opacity-90 disabled:opacity-90 ${
              collapsed ? 'px-0' : 'px-2.5'
            }`}
          >
            {updateProgress && (
              <span
                className="pointer-events-none absolute inset-y-0 left-0 bg-white/25 transition-[width] duration-200"
                style={{ width: `${Math.min(100, Math.max(0, updateProgress.percent))}%` }}
              />
            )}
            <span className="relative z-10 flex items-center justify-center gap-1.5 truncate">
              {updateProgress ? (
                <Loader2 className="h-3.5 w-3.5 shrink-0 animate-spin" />
              ) : (
                <Download className="h-3.5 w-3.5 shrink-0" />
              )}
              {!collapsed && (
                <span className="truncate tabular-nums">
                  {updateProgress
                    ? `${updateProgress.percent}%`
                    : `${t('updateBtn')} (${updateStatus.latestVersion})`}
                </span>
              )}
            </span>
          </button>
        )}

        <div
          className={`flex items-center ${
            collapsed ? 'flex-col gap-1' : 'justify-around'
          }`}
        >
          <button
            type="button"
            onClick={onToggleDownloads}
            data-popover-trigger="true"
            title={t('downloads')}
            className={`relative flex h-8 w-8 items-center justify-center rounded-lg transition-colors ${
              downloadsOpen
                ? 'sora-accent-gradient shadow-md'
                : activeDownloadCount > 0
                  ? 'bg-[var(--v-accent-soft)] text-[var(--v-accent-to)] ring-1 ring-[var(--v-accent-border)]'
                  : 'text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]'
            }`}
          >
            <Download className={`h-4 w-4 ${activeDownloadCount > 0 && !downloadsOpen ? 'animate-bounce' : ''}`} />
            {activeDownloadCount > 0 && (
              <span className="absolute -right-1 -top-1 flex h-4 min-w-[16px] items-center justify-center rounded-full sora-accent-gradient px-1 text-[9px] font-bold shadow">
                {activeDownloadCount}
              </span>
            )}
          </button>

          <button
            type="button"
            onClick={onOpenHistory}
            title={t('history')}
            className={`flex h-8 w-8 items-center justify-center rounded-lg transition-colors ${
              activeTab.url === 'sora://history' || activeTab.url === 'sora://history' || activeTab.url === 'sora://history'
                ? 'bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                : 'text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]'
            }`}
          >
            <Clock className="h-4 w-4" />
          </button>

          <button
            type="button"
            onClick={onOpenExtensions}
            title={t('extensions')}
            className={`flex h-8 w-8 items-center justify-center rounded-lg transition-colors ${
              activeTab.url === 'sora://extensions' || activeTab.url === 'sora://extensions' || activeTab.url === 'sora://extensions'
                ? 'bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                : 'text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]'
            }`}
          >
            <Puzzle className="h-4 w-4" />
          </button>

          <button
            type="button"
            onClick={onOpenSettings}
            title={t('settings')}
            className={`flex h-8 w-8 items-center justify-center rounded-lg transition-colors ${
              activeTab.url === 'sora://settings' || activeTab.url === 'sora://settings' || activeTab.url === 'sora://settings'
                ? 'bg-[var(--v-accent-soft)] text-[var(--v-accent-to)]'
                : 'text-[var(--v-muted)] hover:bg-white/[0.08] hover:text-[var(--v-text)]'
            }`}
          >
            <Settings className="h-4 w-4" />
          </button>
        </div>
      </div>
    </motion.aside>
  );
};

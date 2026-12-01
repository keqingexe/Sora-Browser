import React, { useEffect, useState } from 'react';
import { AnimatePresence, Reorder, motion } from 'framer-motion';
import {
  ArrowLeft,
  ArrowRight,
  Bookmark,
  ChevronDown,
  ChevronRight,
  Clock,
  Compass,
  Download,
  ExternalLink,
  Folder,
  FolderPlus,
  Github,
  Globe,
  Headphones,
  Pin,
  PinOff,
  Plus,
  Puzzle,
  RotateCw,
  Search,
  Settings,
  Shield,
  ShieldOff,
  Sparkles,
  Star,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import type { BlockedRequestLog, BookmarkItem, BrowserTab, WorkspaceId } from '../types/browser';
import type { WebStoreDetectionEvent } from '../ipc/vesperBridge';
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
  downloadsOpen: boolean;
  mediaOpen: boolean;
  onSelectWorkspace: (ws: WorkspaceId) => void;
  onSelectTab: (tabId: string) => void;
  onCloseTab: (tabId: string) => void;
  onTogglePinTab: (tabId: string) => void;
  onNewTab: () => void;
  onSaveBookmark: (url: string, title: string, folder: string) => void;
  onRemoveBookmark: (id: string) => void;
  onRemoveBookmarkByUrl: (url: string) => void;
  onCreateBookmarkFolder: (folderName: string) => void;
  onOpenBookmark: (url: string, inNewTab?: boolean) => void;
  onToggleMuteTab: (tabId: string) => void;
  onReorderWorkspaceTabs: (reordered: BrowserTab[]) => void;
  onBack: () => void;
  onForward: () => void;
  onReload: () => void;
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
  if (url.startsWith('vesper://') || url.startsWith('vellum://')) {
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
  detectedWebStoreExt = null,
  installedExtensionIds = [],
  crxInstalling = false,
  onInstallWebStoreExt,
  showDefaultBrowserPrompt = false,
  onSetDefaultBrowser,
  onDismissDefaultBrowser,
  downloadsOpen,
  mediaOpen,
  onSelectWorkspace,
  onSelectTab,
  onCloseTab,
  onTogglePinTab,
  onNewTab,
  onSaveBookmark,
  onRemoveBookmark,
  onRemoveBookmarkByUrl,
  onCreateBookmarkFolder,
  onOpenBookmark,
  onToggleMuteTab,
  onReorderWorkspaceTabs,
  onBack,
  onForward,
  onReload,
  onOpenUrlBar,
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
  const [starPopoverOpen, setStarPopoverOpen] = useState(false);
  const [starFolder, setStarFolder] = useState<string>(bookmarkFolders[0] || 'Genel');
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

  const activeBookmark = bookmarks.find((b) => b.url === activeTab.url);
  const isBookmarked = Boolean(activeBookmark);
  const canBookmarkActive =
    activeTab.url !== 'vesper://newtab' && activeTab.url !== 'vellum://newtab';

  const visibleBookmarks =
    selectedFolder === 'Tümü'
      ? bookmarks
      : bookmarks.filter((b) => b.folder === selectedFolder);

  const getTabDisplayTitle = (tab: BrowserTab): string => {
    const norm = tab.url.replace(/^vellum:\/\//, 'vesper://');
    if (norm === 'vesper://newtab') return t('newTab');
    if (norm === 'vesper://settings') return t('settings');
    if (norm === 'vesper://history') return t('history');
    if (norm === 'vesper://extensions') return t('extensions');
    return tab.title;
  };

  const displayAddress =
    activeTab.url === 'vesper://newtab'
      ? t('sidebarSearchPlaceholder')
      : activeTab.url.startsWith('vesper://')
        ? activeTab.url.replace(/^vesper:\/\//, 'vellum://')
        : activeTab.url.replace(/^https?:\/\/(www\.)?/, '');

  return (
    <motion.aside
      animate={{ width: collapsed ? 56 : 230 }}
      transition={{ type: 'spring', stiffness: 360, damping: 34 }}
      className="flex h-full shrink-0 flex-col bg-[var(--v-bg)] text-[var(--v-text)] overflow-hidden"
    >
      {/* Top: Back / Forward / Reload + Compact URL/Search Pill */}
      <div className="space-y-2 pb-2.5">
        {!collapsed ? (
          <div className="flex items-center justify-between px-0.5">
            <div className="flex items-center gap-1">
              <button
                disabled={!canGoBack}
                onClick={onBack}
                title="Geri"
                className="flex h-8 w-8 items-center justify-center rounded-lg text-[#94A3B8] transition-colors hover:bg-white/[0.08] hover:text-[#F8FAFC] disabled:opacity-25 disabled:hover:bg-transparent"
              >
                <ArrowLeft className="h-4 w-4" />
              </button>
              <button
                disabled={!canGoForward}
                onClick={onForward}
                title="İleri"
                className="flex h-8 w-8 items-center justify-center rounded-lg text-[#94A3B8] transition-colors hover:bg-white/[0.08] hover:text-[#F8FAFC] disabled:opacity-25 disabled:hover:bg-transparent"
              >
                <ArrowRight className="h-4 w-4" />
              </button>
              <button
                onClick={onReload}
                title="Yenile"
                className="flex h-8 w-8 items-center justify-center rounded-lg text-[#94A3B8] transition-colors hover:bg-white/[0.08] hover:text-[#F8FAFC]"
              >
                <RotateCw className="h-3.5 w-3.5" />
              </button>
            </div>

            <button
              onClick={onToggleMedia}
              title="Medya & Ses Motoru"
              className={`flex h-8 w-8 items-center justify-center rounded-lg transition-colors ${
                mediaOpen || activeTab.isAudible
                  ? 'bg-[#FF5E5B]/20 text-[#FF9966]'
                  : 'text-[#94A3B8] hover:bg-white/[0.08] hover:text-[#F8FAFC]'
              }`}
            >
              <Headphones className="h-4 w-4" />
            </button>
          </div>
        ) : (
          <div className="flex justify-center">
            <button
              onClick={onReload}
              title="Yenile"
              className="flex h-9 w-9 items-center justify-center rounded-xl text-[#94A3B8] transition-colors hover:bg-white/[0.08] hover:text-[#F8FAFC]"
            >
              <RotateCw className="h-4 w-4" />
            </button>
          </div>
        )}

        {/* Compact Glass URL / Search Trigger Pill + Star Bookmark Button */}
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={onOpenUrlBar}
            title="Komut Paleti & Adres Çubuğu (Ctrl+K)"
            className={`flex h-9 min-w-0 flex-1 items-center rounded-xl border border-white/10 bg-white/[0.05] backdrop-blur-md text-[#F8FAFC] transition-all duration-200 hover:border-[#FF7B54]/60 hover:bg-white/[0.09] ${
              collapsed ? 'justify-center px-0' : 'gap-2 px-2.5'
            }`}
          >
            <Search className="h-3.5 w-3.5 shrink-0 text-[#94A3B8]" />
            {!collapsed && (
              <span className="min-w-0 flex-1 truncate text-left text-[12px] text-[#94A3B8]">
                {displayAddress}
              </span>
            )}
          </button>

          {!collapsed && (
            <button
              type="button"
              disabled={!canBookmarkActive}
              onClick={() => {
                setStarFolder(activeBookmark?.folder || bookmarkFolders[0] || 'Genel');
                setStarPopoverOpen((v) => !v);
              }}
              title={isBookmarked ? 'Yer İmini Düzenle / Kaldır' : 'Yer İmlerine Ekle'}
              className={`flex h-9 w-8 shrink-0 items-center justify-center rounded-xl border border-white/10 bg-white/[0.05] transition-colors disabled:opacity-30 ${
                isBookmarked
                  ? 'border-[#FF9966]/50 text-[#FF9966]'
                  : 'text-[#94A3B8] hover:border-white/25 hover:text-[#F8FAFC]'
              }`}
            >
              <Star className={`h-3.5 w-3.5 ${isBookmarked ? 'fill-current' : ''}`} />
            </button>
          )}
        </div>

        {/* Inline Star Folder Picker Popover */}
        {!collapsed && starPopoverOpen && canBookmarkActive && (
          <div className="rounded-xl border border-white/15 bg-[#131620] p-2.5 shadow-xl">
            <div className="mb-1.5 flex items-center justify-between text-[11px] font-semibold text-[#F8FAFC]">
              <span>{isBookmarked ? t('editBookmark') : t('addBookmark')}</span>
              <button
                type="button"
                onClick={() => setStarPopoverOpen(false)}
                className="text-[#94A3B8] hover:text-[#F8FAFC]"
              >
                <X className="h-3 w-3" />
              </button>
            </div>
            <div className="truncate text-[10.5px] text-[#94A3B8]">{getTabDisplayTitle(activeTab)}</div>
            <select
              value={starFolder}
              onChange={(e) => setStarFolder(e.target.value)}
              className="mt-2 w-full rounded-lg border border-white/10 bg-[#161B28] px-2 py-1.5 text-[11px] text-[#F8FAFC] outline-none"
            >
              {bookmarkFolders.map((folder) => (
                <option key={folder} value={folder} className="bg-[#131620]">
                  {translateDefaultFolder(folder, t)}
                </option>
              ))}
            </select>
            <div className="mt-2 flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => {
                  onSaveBookmark(activeTab.url, getTabDisplayTitle(activeTab), starFolder);
                  setStarPopoverOpen(false);
                }}
                className="vellum-accent-gradient flex-1 rounded-lg py-1 text-[11px] font-semibold"
              >
                {t('save')}
              </button>
              {isBookmarked && (
                <button
                  type="button"
                  onClick={() => {
                    onRemoveBookmarkByUrl(activeTab.url);
                    setStarPopoverOpen(false);
                  }}
                  className="rounded-lg border border-[#FF5E5B]/40 bg-[#FF5E5B]/15 px-2 py-1 text-[11px] text-[#FF9966] hover:bg-[#FF5E5B] hover:text-white"
                >
                  {t('remove')}
                </button>
              )}
            </div>
          </div>
        )}

        {/* Default Browser Startup Prompt */}
        {!collapsed && showDefaultBrowserPrompt && onSetDefaultBrowser && (
          <div className="rounded-xl border border-[#FF7B54]/40 bg-[#131620] p-2.5 shadow-lg">
            <div className="flex items-center justify-between gap-1 text-[11px] font-semibold text-[#F8FAFC]">
              <span className="flex items-center gap-1.5 truncate">
                <Globe className="h-3.5 w-3.5 shrink-0 text-[#FF9966]" />
                {t('defaultBrowserTitle')}
              </span>
              {onDismissDefaultBrowser && (
                <button
                  type="button"
                  onClick={onDismissDefaultBrowser}
                  className="text-[#94A3B8] hover:text-[#F8FAFC]"
                >
                  <X className="h-3 w-3" />
                </button>
              )}
            </div>
            <p className="mt-1 text-[10px] leading-snug text-[#94A3B8]">
              {t('defaultBrowserDesc')}
            </p>
            <div className="mt-2 flex items-center gap-1.5">
              <button
                type="button"
                onClick={onSetDefaultBrowser}
                className="vellum-accent-gradient flex-1 rounded-lg py-1 text-[10.5px] font-semibold"
              >
                {t('makeDefaultBrowser')}
              </button>
              {onDismissDefaultBrowser && (
                <button
                  type="button"
                  onClick={onDismissDefaultBrowser}
                  className="rounded-lg border border-white/10 bg-white/[0.05] px-2 py-1 text-[10.5px] text-[#94A3B8] hover:text-[#F8FAFC]"
                >
                  {t('notNow')}
                </button>
              )}
            </div>
          </div>
        )}

        {/* One-Click Chrome Web Store Extension Install Banner */}
        {!collapsed && detectedWebStoreExt?.extensionId && onInstallWebStoreExt && (
          <div className="rounded-xl border border-[#FF7B54]/45 bg-[#FF5E5B]/15 p-2.5">
            <div className="flex items-center gap-1.5 text-[11px] font-semibold text-[#F8FAFC]">
              <Puzzle className="h-3.5 w-3.5 shrink-0 text-[#FF9966]" />
              <span className="truncate">{detectedWebStoreExt.title}</span>
            </div>
            {installedExtensionIds.includes(detectedWebStoreExt.extensionId) ? (
              <div className="mt-2 rounded-lg bg-[#10B981]/20 px-2.5 py-1 text-center text-[11px] font-semibold text-[#34D399]">
                Vellum&apos;da Kurulu ✓
              </div>
            ) : (
              <button
                type="button"
                disabled={crxInstalling}
                onClick={() => onInstallWebStoreExt(detectedWebStoreExt.extensionId!)}
                className="vellum-accent-gradient mt-2 flex w-full items-center justify-center gap-1.5 rounded-lg px-2.5 py-1.5 text-[11px] font-semibold shadow-md transition-opacity hover:opacity-90 disabled:opacity-60"
              >
                {crxInstalling ? 'Kuruluyor...' : "Bu Eklentiyi Vellum'a Kur"}
              </button>
            )}
          </div>
        )}
      </div>

      {/* Workspaces & Quick GitHub Shortcut (Genel / GitHub) */}
      <div
        className={`mb-2.5 border-y border-white/10 py-2 ${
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
              ? 'border-[#FF6B6B]/60 bg-[#FF5E5B]/15 text-[#FF9966]'
              : 'border-transparent bg-white/[0.04] text-[#94A3B8] hover:bg-white/[0.08] hover:text-[#F8FAFC]'
          }`}
        >
          <Compass className="h-3.5 w-3.5 shrink-0" />
          {!collapsed && <span className="truncate">{t('general')}</span>}
        </button>

        <button
          type="button"
          onClick={onOpenGithub}
          title="GitHub (https://github.com)"
          className={`relative flex items-center justify-center rounded-lg border border-transparent bg-white/[0.04] py-1.5 text-[11.5px] font-medium text-[#94A3B8] transition-all duration-200 hover:border-[#FF8E53]/50 hover:bg-white/[0.09] hover:text-[#F8FAFC] ${
            collapsed ? 'h-8 w-8 px-0' : 'gap-1.5 px-2'
          }`}
        >
          <Github className="h-3.5 w-3.5 shrink-0" />
          {!collapsed && <span className="truncate">GitHub</span>}
        </button>
      </div>

      {/* Collapsible Bookmarks & Folders Drawer */}
      {!collapsed && (
        <div className="mb-2 rounded-xl border border-white/10 bg-white/[0.03]">
          <div className="flex items-center justify-between px-2.5 py-1.5">
            <button
              type="button"
              onClick={() => setBookmarksExpanded((v) => !v)}
              className="flex flex-1 items-center gap-1.5 text-[11.5px] font-medium text-[#94A3B8] hover:text-[#F8FAFC]"
            >
              {bookmarksExpanded ? (
                <ChevronDown className="h-3.5 w-3.5 text-[#FF9966]" />
              ) : (
                <ChevronRight className="h-3.5 w-3.5" />
              )}
              <Bookmark className="h-3.5 w-3.5 text-[#FF9966]" />
              <span>{t('bookmarks')}</span>
              <span className="ml-auto font-mono text-[10px] text-[#94A3B8]/70">
                {bookmarks.length}
              </span>
            </button>
            {bookmarksExpanded && (
              <button
                type="button"
                onClick={() => setShowNewFolderInput((v) => !v)}
                title="Yeni Klasör Oluştur"
                className="ml-1.5 flex h-5 w-5 items-center justify-center rounded-md text-[#94A3B8] hover:bg-white/10 hover:text-[#F8FAFC]"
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
                    className="min-w-0 flex-1 rounded-lg border border-white/10 bg-[#161B28] px-2 py-1 text-[11px] text-[#F8FAFC] outline-none focus:border-[#FF7B54]"
                  />
                  <button
                    type="submit"
                    className="vellum-accent-gradient rounded-lg px-2 py-1 text-[10.5px] font-semibold"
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
                          ? 'bg-[#FF5E5B]/20 text-[#FF9966]'
                          : 'bg-white/[0.05] text-[#94A3B8] hover:text-[#F8FAFC]'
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
                  <div className="py-2 text-center text-[10.5px] text-[#94A3B8]/70">
                    {t('noBookmarksInFolder')}
                  </div>
                ) : (
                  visibleBookmarks.map((bm) => (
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
                        <span className="truncate text-[11.5px] text-[#F8FAFC]/90">{bm.title}</span>
                      </button>
                      <div className="flex shrink-0 items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100">
                        <button
                          type="button"
                          onClick={() => onOpenBookmark(bm.url, true)}
                          title="Yeni Sekmede Aç"
                          className="flex h-5 w-5 items-center justify-center rounded text-[#94A3B8] hover:bg-white/10 hover:text-[#F8FAFC]"
                        >
                          <ExternalLink className="h-2.5 w-2.5" />
                        </button>
                        <button
                          type="button"
                          onClick={() => onRemoveBookmark(bm.id)}
                          title="Sil"
                          className="flex h-5 w-5 items-center justify-center rounded text-[#94A3B8] hover:bg-[#FF5E5B]/25 hover:text-[#FF9966]"
                        >
                          <X className="h-2.5 w-2.5" />
                        </button>
                      </div>
                    </div>
                  ))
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
        className={`mb-2 flex h-9 w-full shrink-0 items-center rounded-xl border border-white/10 bg-white/[0.04] text-[13px] font-medium text-[#94A3B8] transition-all duration-200 hover:border-[#FF8E53]/50 hover:bg-white/[0.09] hover:text-[#F8FAFC] ${
          collapsed ? 'justify-center px-0' : 'gap-2 px-3'
        }`}
      >
        <Plus className="h-4 w-4 shrink-0" />
        {!collapsed && <span>{t('newTab')}</span>}
      </button>

      {/* Zen Pinned Tabs Grid */}
      {pinnedTabs.length > 0 && (
        <div
          className={`mb-2 pb-2 border-b border-white/10 ${
            collapsed ? 'flex flex-col items-center gap-1.5' : 'grid grid-cols-3 gap-1.5'
          }`}
        >
          {pinnedTabs.map((tab) => {
            const isActive = tab.id === activeTab.id;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => onSelectTab(tab.id)}
                onContextMenu={(e) => {
                  e.preventDefault();
                  setTabContextMenu({ tabId: tab.id, x: e.clientX, y: e.clientY });
                }}
                title={`${tab.title} (Sabitlenmiş — sağ tıkla)`}
                className={`flex flex-col items-center justify-center rounded-xl border transition-all duration-200 ${
                  collapsed ? 'h-9 w-9 p-0' : 'gap-1 px-1.5 py-2'
                } ${
                  isActive
                    ? 'vellum-accent-gradient border-transparent font-semibold shadow-md'
                    : 'border-white/10 bg-white/[0.05] text-[#94A3B8] hover:border-[#FF8E53]/50 hover:bg-white/[0.09] hover:text-[#F8FAFC]'
                }`}
              >
                <TabFavicon url={tab.url} size={16} />
                {!collapsed && (
                  <span className="w-full truncate text-center text-[10px] leading-tight">
                    {getTabDisplayTitle(tab)}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      )}

      {/* Animated Vertical Tab List */}
      <div className="flex-1 overflow-y-auto pr-0.5">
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
                      setTabContextMenu({ tabId: tab.id, x: e.clientX, y: e.clientY });
                    }}
                    title={tab.title}
                    className={`group relative flex h-9 cursor-pointer items-center rounded-xl transition-all duration-200 ${
                      collapsed ? 'justify-center px-0' : 'gap-2.5 px-3'
                    } ${
                      isActive
                        ? 'vellum-accent-gradient font-semibold shadow-lg'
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
                            : 'text-[#94A3B8] hover:bg-white/10 hover:text-[#F8FAFC]'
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
                        title="Sekmeyi Kapat"
                        className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-md opacity-0 transition-opacity group-hover:opacity-100 ${
                          isActive
                            ? 'text-white/80 hover:bg-black/20 hover:text-white'
                            : 'text-[#94A3B8] hover:bg-white/10 hover:text-[#F8FAFC]'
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
            className="fixed z-50 w-44 rounded-xl border border-white/15 bg-[#131620] p-1 shadow-2xl"
          >
            <button
              type="button"
              onClick={() => {
                onTogglePinTab(targetTab.id);
                setTabContextMenu(null);
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs text-[#F8FAFC] hover:bg-white/[0.08]"
            >
              {targetTab.pinned ? (
                <>
                  <PinOff className="h-3.5 w-3.5 text-[#FF9966]" />
                  <span>{t('unpinTab')}</span>
                </>
              ) : (
                <>
                  <Pin className="h-3.5 w-3.5 text-[#FF9966]" />
                  <span>{t('pinTab')}</span>
                </>
              )}
            </button>
            {!targetTab.pinned && (
              <button
                type="button"
                onClick={() => {
                  onCloseTab(targetTab.id);
                  setTabContextMenu(null);
                }}
                className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-xs text-[#FF9966] hover:bg-[#FF5E5B]/20"
              >
                <X className="h-3.5 w-3.5" />
                <span>{t('closeTab')}</span>
              </button>
            )}
          </div>
        );
      })()}

      {/* Bottom Security Shield Detail Card, Badge & Utility Bar */}
      <div className="mt-2 space-y-2 border-t border-white/10 pt-2.5">
        <AnimatePresence>
          {shieldPanelOpen && !collapsed && (
            <motion.div
              key="shield-detail-card"
              initial={{ opacity: 0, y: 10, scale: 0.97 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: 8, scale: 0.97 }}
              transition={{ type: 'spring', stiffness: 380, damping: 30 }}
              className="rounded-2xl border border-white/10 bg-[#131620] p-3 shadow-2xl"
            >
              {/* Header + Site-Specific Toggle */}
              <div className="flex items-center justify-between gap-2 border-b border-white/10 pb-2.5">
                <div className="min-w-0">
                  <div className="flex items-center gap-1.5 text-[11.5px] font-semibold text-[#F8FAFC]">
                    <Shield
                      className={`h-3.5 w-3.5 shrink-0 ${
                        shieldEnabled ? 'text-[#10B981]' : 'text-[#94A3B8]'
                      }`}
                    />
                    <span className="truncate">{activeSiteHost || t('generalProtection')}</span>
                  </div>
                  <div className="mt-0.5 text-[10px] text-[#94A3B8]">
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
                    title="Kapat"
                    className="flex h-5 w-5 items-center justify-center rounded-md text-[#94A3B8] hover:bg-white/10 hover:text-[#F8FAFC]"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </div>
              </div>

              {/* Category Breakdown */}
              <div className="mt-2.5 grid grid-cols-3 gap-1">
                <div className="rounded-lg border border-white/10 bg-white/[0.04] px-1.5 py-1.5 text-center">
                  <div className="font-mono text-xs font-semibold text-[#FF9966]">{adCount}</div>
                  <div className="text-[9.5px] text-[#94A3B8]">{t('categoryAd')}</div>
                </div>
                <div className="rounded-lg border border-white/10 bg-white/[0.04] px-1.5 py-1.5 text-center">
                  <div className="font-mono text-xs font-semibold text-[#34D399]">
                    {trackerCount}
                  </div>
                  <div className="text-[9.5px] text-[#94A3B8]">{t('categoryTracker')}</div>
                </div>
                <div className="rounded-lg border border-white/10 bg-white/[0.04] px-1.5 py-1.5 text-center">
                  <div className="font-mono text-xs font-semibold text-[#38BDF8]">
                    {telemetryCount}
                  </div>
                  <div className="text-[9.5px] text-[#94A3B8]">{t('categoryTelemetry')}</div>
                </div>
              </div>

              {/* Live Blocked Domains Log */}
              <div className="mt-2.5">
                <div className="mb-1 flex items-center justify-between text-[10px] font-medium uppercase tracking-wider text-[#94A3B8]/80">
                  <span>{t('blockedDomains')}</span>
                  <span className="font-mono text-[#34D399]">{blockedCount}</span>
                </div>
                <div className="max-h-36 space-y-1 overflow-y-auto pr-0.5">
                  {blockedLogs.length === 0 ? (
                    <div className="rounded-lg bg-white/[0.03] px-2 py-3 text-center text-[10.5px] text-[#94A3B8]">
                      {t('noBlockedYet')}
                    </div>
                  ) : (
                    blockedLogs.slice(0, 25).map((item, idx) => (
                      <div
                        key={`${item.timestamp}-${idx}`}
                        title={item.url}
                        className="flex items-center justify-between gap-1.5 rounded-lg bg-white/[0.04] px-2 py-1 text-[10.5px]"
                      >
                        <span className="min-w-0 truncate font-mono text-[#F8FAFC]/90">
                          {item.domain}
                        </span>
                        <span
                          className={`shrink-0 rounded px-1 py-0.5 text-[9px] font-medium ${
                            item.category === 'Reklam'
                              ? 'bg-[#FF5E5B]/20 text-[#FF9966]'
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
              ? `Vellum Kalkanı Aktif (${blockedCount} istek engellendi) — Detaylar için tıkla`
              : 'Vellum Kalkanı Devre Dışı — Detaylar için tıkla'
          }
          className={`flex h-9 w-full items-center rounded-xl border bg-white/[0.05] backdrop-blur-md text-xs transition-all duration-200 ${
            shieldPanelOpen
              ? 'border-[#10B981]/70 bg-[#10B981]/15'
              : shieldEnabled
                ? 'border-[#10B981]/30 hover:border-[#10B981]/60 hover:bg-[#10B981]/10'
                : 'border-white/10 hover:border-white/20 hover:bg-white/[0.08]'
          } ${collapsed ? 'justify-center px-0' : 'justify-between px-3'}`}
        >
          <span className="flex items-center gap-2 font-medium text-[#F8FAFC]">
            {shieldEnabled ? (
              <Shield className="h-4 w-4 shrink-0 text-[#10B981] drop-shadow-[0_0_8px_rgba(16,185,129,0.5)]" />
            ) : (
              <ShieldOff className="h-4 w-4 shrink-0 text-[#94A3B8]/60" />
            )}
            {!collapsed && <span>{t('shield')}</span>}
          </span>
          {!collapsed && (
            <span
              className={`rounded-md px-1.5 py-0.5 font-mono text-[11px] font-semibold ${
                shieldEnabled
                  ? 'bg-[#10B981]/20 text-[#34D399]'
                  : 'bg-white/[0.06] text-[#94A3B8]'
              }`}
            >
              {shieldEnabled ? blockedCount : t('off')}
            </span>
          )}
        </button>

        <div
          className={`flex items-center ${
            collapsed ? 'flex-col gap-1' : 'justify-around'
          }`}
        >
          <button
            type="button"
            onClick={onToggleDownloads}
            title={t('downloads')}
            className={`flex h-8 w-8 items-center justify-center rounded-lg transition-colors ${
              downloadsOpen
                ? 'bg-gradient-to-r from-[#FF5E5B] to-[#FF9966] text-white shadow-md shadow-[#FF5E5B]/25'
                : 'text-[#94A3B8] hover:bg-white/[0.08] hover:text-[#F8FAFC]'
            }`}
          >
            <Download className="h-4 w-4" />
          </button>

          <button
            type="button"
            onClick={onOpenHistory}
            title={t('history')}
            className={`flex h-8 w-8 items-center justify-center rounded-lg transition-colors ${
              activeTab.url === 'vesper://history' || activeTab.url === 'vellum://history'
                ? 'bg-[#FF5E5B]/20 text-[#FF9966]'
                : 'text-[#94A3B8] hover:bg-white/[0.08] hover:text-[#F8FAFC]'
            }`}
          >
            <Clock className="h-4 w-4" />
          </button>

          <button
            type="button"
            onClick={onOpenExtensions}
            title={t('extensions')}
            className={`flex h-8 w-8 items-center justify-center rounded-lg transition-colors ${
              activeTab.url === 'vesper://extensions' || activeTab.url === 'vellum://extensions'
                ? 'bg-[#FF5E5B]/20 text-[#FF9966]'
                : 'text-[#94A3B8] hover:bg-white/[0.08] hover:text-[#F8FAFC]'
            }`}
          >
            <Puzzle className="h-4 w-4" />
          </button>

          <button
            type="button"
            onClick={onOpenSettings}
            title={t('settings')}
            className={`flex h-8 w-8 items-center justify-center rounded-lg transition-colors ${
              activeTab.url === 'vesper://settings' || activeTab.url === 'vellum://settings'
                ? 'bg-[#FF5E5B]/20 text-[#FF9966]'
                : 'text-[#94A3B8] hover:bg-white/[0.08] hover:text-[#F8FAFC]'
            }`}
          >
            <Settings className="h-4 w-4" />
          </button>
        </div>
      </div>
    </motion.aside>
  );
};

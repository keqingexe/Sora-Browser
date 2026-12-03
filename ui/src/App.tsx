import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Copy, Minus, PanelLeft, Square, X } from 'lucide-react';
import { ZenSidebar } from './components/ZenSidebar';
import { BookmarkDrawer } from './components/BookmarkDrawer';
import { CommandPalette } from './components/CommandPalette';
import { DownloadPanel } from './components/DownloadPanel';
import { FindInPageBar } from './components/FindInPageBar';
import { MediaControlPopover } from './components/MediaControlPopover';
import { PermissionBanner } from './components/PermissionBanner';
import { TopAddressBar } from './components/TopAddressBar';
import { WebViewport } from './components/WebViewport';
import { INITIAL_BOOKMARKS, INITIAL_TABS } from './data/defaults';
import { useSearchHistory } from './hooks/useSearchHistory';
import { useSettings } from './hooks/useSettings';
import { useTopSites } from './hooks/useTopSites';
import { useTranslation } from './i18n/LanguageContext';
import { vesperIpc } from './ipc/vesperBridge';
import type {
  NotificationPermissionEntry,
  WebStoreDetectionEvent,
} from './ipc/vesperBridge';
import { playModernNotificationChime } from './utils/notificationSound';
import type {
  BlockedRequestLog,
  BookmarkItem,
  BrowserTab,
  CertificateSummary,
  DownloadEntry,
  InstalledExtension,
  PermissionRequestItem,
  SearchEngineId,
  WindowState,
  WorkspaceId,
} from './types/browser';

function createFreshNewTab(workspace: WorkspaceId = 'genel'): BrowserTab {
  return {
    id: `tab-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
    workspace,
    title: 'Yeni Sekme',
    url: 'vesper://newtab',
    pinned: false,
    lifecycle: 'active',
    estimatedRamMb: 64,
    isLoading: false,
    loadProgress: 100,
    isSecure: true,
    history: ['vesper://newtab'],
    historyIndex: 0,
  };
}

function isMediaPlatformUrl(url: string): boolean {
  return /(youtube\.com|youtu\.be|spotify\.com|netflix\.com|twitch\.tv|soundcloud\.com|music\.apple\.com)/i.test(
    url
  );
}

function buildSearchUrl(query: string, engine: SearchEngineId): string {
  const encoded = encodeURIComponent(query);
  switch (engine) {
    case 'google':
      return `https://www.google.com/search?q=${encoded}`;
    case 'brave':
      return `https://search.brave.com/search?q=${encoded}`;
    case 'startpage':
      return `https://www.startpage.com/sp/search?query=${encoded}`;
    case 'duckduckgo':
    default:
      return `https://duckduckgo.com/?q=${encoded}`;
  }
}

function normalizeNavigationInput(
  raw: string,
  searchEngine: SearchEngineId = 'duckduckgo'
): {
  url: string;
  title: string;
  isSecure: boolean;
  kind: 'internal' | 'url' | 'search';
  rawQuery: string;
} {
  const trimmed = raw.trim();
  if (trimmed.startsWith('vesper://') || trimmed.startsWith('vellum://')) {
    const normalized = trimmed.replace(/^vellum:\/\//, 'vesper://');
    const page = normalized.replace('vesper://', '');
    const titleMap: Record<string, string> = {
      newtab: 'Yeni Sekme',
      history: 'Geçmiş',
      extensions: 'Eklentiler',
      settings: 'Ayarlar',
      about: 'Hakkında',
      architecture: 'Mimari',
    };
    return {
      url: normalized,
      title: titleMap[page] ?? `Vellum · ${page}`,
      isSecure: true,
      kind: 'internal',
      rawQuery: trimmed,
    };
  }

  if (trimmed.startsWith('view-source:')) {
    return {
      url: trimmed,
      title: `Kaynak · ${trimmed.replace(/^view-source:/, '')}`,
      isSecure: true,
      kind: 'url',
      rawQuery: trimmed,
    };
  }

  const hasProtocol = /^https?:\/\//i.test(trimmed);
  const looksLikeDomain = /^[^\s]+\.[^\s]{2,}$/.test(trimmed);

  if (hasProtocol || looksLikeDomain) {
    const finalUrl = hasProtocol ? trimmed : `https://${trimmed}`;
    try {
      const parsed = new URL(finalUrl);
      return {
        url: finalUrl,
        title: parsed.hostname.replace(/^www\./, ''),
        isSecure: parsed.protocol === 'https:',
        kind: 'url',
        rawQuery: finalUrl,
      };
    } catch {
      // Fall through to search
    }
  }

  const queryUrl = buildSearchUrl(trimmed, searchEngine);
  return {
    url: queryUrl,
    title: `${trimmed} — Arama`,
    isSecure: true,
    kind: 'search',
    rawQuery: trimmed,
  };
}

const PINNED_TABS_KEY = 'vellum.pinnedTabs.v1';
const BOOKMARKS_KEY = 'vellum.bookmarks.v1';
const BOOKMARK_FOLDERS_KEY = 'vellum.bookmarkFolders.v1';
const DEFAULT_BOOKMARK_FOLDERS = ['Genel', 'Geliştirme', 'Koleksiyon'];

function loadInitialTabsWithPinned(): BrowserTab[] {
  if (typeof window === 'undefined') return INITIAL_TABS;
  try {
    const raw = window.localStorage.getItem(PINNED_TABS_KEY);
    if (!raw) return INITIAL_TABS;
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed) || parsed.length === 0) return INITIAL_TABS;
    const restored: BrowserTab[] = parsed
      .filter((p) => p && typeof p.url === 'string' && typeof p.title === 'string')
      .map((p, i) => ({
        id: typeof p.id === 'string' ? p.id : `pinned-${Date.now()}-${i}`,
        workspace: 'genel' as WorkspaceId,
        title: p.title,
        url: p.url,
        pinned: true,
        lifecycle: 'background' as const,
        estimatedRamMb: 64,
        isLoading: false,
        loadProgress: 100,
        isSecure: p.url.startsWith('https://') || p.url.startsWith('vellum://') || p.url.startsWith('vesper://'),
        history: [p.url],
        historyIndex: 0,
      }));
    return [...restored, ...INITIAL_TABS];
  } catch {
    return INITIAL_TABS;
  }
}

function loadPersistedBookmarks(): BookmarkItem[] {
  if (typeof window === 'undefined') return INITIAL_BOOKMARKS;
  try {
    const raw = window.localStorage.getItem(BOOKMARKS_KEY);
    if (!raw) return INITIAL_BOOKMARKS;
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : INITIAL_BOOKMARKS;
  } catch {
    return INITIAL_BOOKMARKS;
  }
}

function loadPersistedBookmarkFolders(): string[] {
  if (typeof window === 'undefined') return DEFAULT_BOOKMARK_FOLDERS;
  try {
    const raw = window.localStorage.getItem(BOOKMARK_FOLDERS_KEY);
    if (!raw) return DEFAULT_BOOKMARK_FOLDERS;
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed) || parsed.length === 0) return DEFAULT_BOOKMARK_FOLDERS;
    return Array.from(new Set([...DEFAULT_BOOKMARK_FOLDERS, ...parsed.filter((x) => typeof x === 'string' && x.trim())]));
  } catch {
    return DEFAULT_BOOKMARK_FOLDERS;
  }
}

export const App: React.FC = () => {
  const [tabs, setTabs] = useState<BrowserTab[]>(loadInitialTabsWithPinned);
  const [activeWorkspace, setActiveWorkspace] = useState<WorkspaceId>('genel');
  const [activeTabId, setActiveTabId] = useState<string>(INITIAL_TABS[0].id);
  const [bookmarks, setBookmarks] = useState<BookmarkItem[]>(loadPersistedBookmarks);
  const [bookmarkFolders, setBookmarkFolders] = useState<string[]>(loadPersistedBookmarkFolders);
  const [downloads, setDownloads] = useState<DownloadEntry[]>([]);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [bookmarksOpen, setBookmarksOpen] = useState(false);
  const [downloadsOpen, setDownloadsOpen] = useState(false);
  const [mediaOpen, setMediaOpen] = useState(false);
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [addressDropdownOpen, setAddressDropdownOpen] = useState(false);
  const [shieldEnabled, setShieldEnabled] = useState(true);
  const [shieldPanelOpen, setShieldPanelOpen] = useState(false);
  const [disabledShieldSites, setDisabledShieldSites] = useState<Record<string, boolean>>({});
  const [blockedLogsByTab, setBlockedLogsByTab] = useState<Record<string, BlockedRequestLog[]>>({});
  const [findOpen, setFindOpen] = useState(false);
  const [findQuery, setFindQuery] = useState('');
  const [findMatch, setFindMatch] = useState({ active: 0, total: 0 });
  const [permissionRequest, setPermissionRequest] = useState<PermissionRequestItem | null>(null);
  const [windowState, setWindowState] = useState<WindowState>({
    isMaximized: false,
    isMinimized: false,
  });
  const [installedExtensions, setInstalledExtensions] = useState<InstalledExtension[]>([]);
  const [extensionError, setExtensionError] = useState<string | null>(null);
  const [crxInstalling, setCrxInstalling] = useState(false);
  const [crxStatus, setCrxStatus] = useState<{ type: 'success' | 'error'; message: string } | null>(
    null
  );
  const [webStoreByTab, setWebStoreByTab] = useState<Record<string, WebStoreDetectionEvent | null>>(
    {}
  );
  const [certificates, setCertificates] = useState<CertificateSummary | null>(null);
  const [notificationPermissions, setNotificationPermissions] = useState<
    NotificationPermissionEntry[]
  >([]);
  const [browsingDataClearedAt, setBrowsingDataClearedAt] = useState<number | null>(null);
  const [cookieImportResult, setCookieImportResult] = useState<{
    imported: number;
    skipped: number;
    error?: string;
    timestamp: number;
  } | null>(null);
  const [isDefaultBrowser, setIsDefaultBrowser] = useState<boolean>(true);
  const [defaultBrowserDismissed, setDefaultBrowserDismissed] = useState<boolean>(() => {
    try {
      return window.localStorage.getItem('vellum.defaultBrowserDismissed') === '1';
    } catch {
      return false;
    }
  });
  const viewportRef = useRef<HTMLElement | null>(null);
  const newTabHandlerRef = useRef<(url?: string, ws?: WorkspaceId) => void>(() => {});
  const { t } = useTranslation();
  const { settings, updateSettings } = useSettings();
  const { topSites, recordVisit, togglePinSite, removeSite } = useTopSites(8);
  const { history, addHistoryEntry, removeHistoryEntry, clearHistory } = useSearchHistory();

  useEffect(() => {
    setSidebarCollapsed(settings.compactSidebar);
  }, [settings.compactSidebar]);

  // Persist pinned tabs across restarts
  useEffect(() => {
    try {
      const pinned = tabs
        .filter((t) => t.pinned)
        .map((t) => ({ id: t.id, title: t.title, url: t.url }));
      window.localStorage.setItem(PINNED_TABS_KEY, JSON.stringify(pinned));
    } catch {
      // Ignore storage errors
    }
  }, [tabs]);

  // Persist bookmarks & folders across restarts
  useEffect(() => {
    try {
      window.localStorage.setItem(BOOKMARKS_KEY, JSON.stringify(bookmarks));
      window.localStorage.setItem(BOOKMARK_FOLDERS_KEY, JSON.stringify(bookmarkFolders));
    } catch {
      // Ignore storage errors
    }
  }, [bookmarks, bookmarkFolders]);

  const activeTab = useMemo(
    () => tabs.find((t) => t.id === activeTabId) ?? tabs[0],
    [tabs, activeTabId]
  );

  const activeSiteHost = useMemo(() => {
    if (!activeTab.url.startsWith('http://') && !activeTab.url.startsWith('https://')) {
      return '';
    }
    try {
      return new URL(activeTab.url).hostname.replace(/^www\./, '');
    } catch {
      return '';
    }
  }, [activeTab.url]);

  const activeTabBlockedLogs = useMemo(
    () => blockedLogsByTab[activeTab.id] ?? [],
    [blockedLogsByTab, activeTab.id]
  );

  const isActiveSiteShieldEnabled = activeSiteHost
    ? shieldEnabled && !disabledShieldSites[activeSiteHost]
    : shieldEnabled;

  // Listen to live host events from Electron (shield logs, context-menu new tab, extensions)
  useEffect(() => {
    vesperIpc.send({ domain: 'extension', payload: { action: 'list' } });
    vesperIpc.send({ domain: 'settings', payload: { action: 'checkDefaultBrowser' } });
    vesperIpc.send({ domain: 'settings', payload: { action: 'getNotificationPermissions' } });
    return vesperIpc.onUiEvent((ev) => {
      if (!ev) return;
      if (ev.type === 'shield-blocked' && ev.entry) {
        setBlockedLogsByTab((prev) => {
          const existing = prev[ev.tabId] ?? [];
          const next = [ev.entry, ...existing].slice(0, 100);
          return { ...prev, [ev.tabId]: next };
        });
      } else if (ev.type === 'open-url-new-tab' && ev.url) {
        newTabHandlerRef.current(ev.url);
      } else if (ev.type === 'extensions-updated' && Array.isArray(ev.extensions)) {
        setInstalledExtensions(ev.extensions);
        setExtensionError(null);
      } else if (ev.type === 'extension-error' && ev.message) {
        setExtensionError(ev.message);
      } else if (ev.type === 'certificates-data' && ev.data) {
        setCertificates(ev.data);
      } else if (ev.type === 'browsing-data-cleared') {
        setBrowsingDataClearedAt(ev.timestamp || Date.now());
      } else if (ev.type === 'cookies-imported') {
        setCookieImportResult({
          imported: ev.imported,
          skipped: ev.skipped,
          error: ev.error,
          timestamp: Date.now(),
        });
      } else if (ev.type === 'default-browser-status') {
        setIsDefaultBrowser(Boolean(ev.isDefault));
      } else if (ev.type === 'notification-permissions-data' && Array.isArray(ev.sites)) {
        setNotificationPermissions(ev.sites);
      } else if (ev.type === 'play-notification-sound') {
        playModernNotificationChime();
      }
    });
  }, []);

  // Automatically record real web page visits (link clicks, in-page navigation, title updates)
  useEffect(() => {
    return vesperIpc.onHistoryVisit((record) => {
      if (!record?.url) return;
      if (!record.url.startsWith('http://') && !record.url.startsWith('https://')) return;
      try {
        const parsed = new URL(record.url);
        const h = parsed.hostname.toLowerCase();
        const searchQuery =
          (h.includes('google.') ||
            h.includes('duckduckgo.') ||
            h.includes('search.brave.') ||
            h.includes('bing.')) &&
          parsed.searchParams.get('q')
            ? parsed.searchParams.get('q')!.trim()
            : '';
        if (searchQuery) {
          addHistoryEntry(searchQuery, searchQuery, 'search');
        }
      } catch {
        // Ignore malformed URL
      }
      addHistoryEntry(record.url, record.title, 'url');
      recordVisit(record.url, record.title);
      setTabs((prev) =>
        prev.map((t) => {
          if (t.id !== record.tabId) return t;
          if (!t.url.startsWith('http://') && !t.url.startsWith('https://')) return t;
          return {
            ...t,
            url: record.url,
            title: record.title || t.title,
            isSecure: record.url.startsWith('https://'),
          };
        })
      );
    });
  }, [addHistoryEntry, recordVisit]);

  // Listen to live downloads streamed from Electron `will-download` (`downloads-updated`)
  useEffect(() => {
    return vesperIpc.onDownloadsUpdated((list) => {
      if (!Array.isArray(list)) return;
      setDownloads(
        list.map((item) => ({
          id: item.id,
          filename: item.filename,
          url: item.url,
          savePath: item.savePath,
          receivedBytes: item.receivedBytes,
          totalBytes: item.totalBytes,
          speedBytesPerSec: item.speedBytesPerSec ?? 0,
          status: item.state,
        }))
      );
    });
  }, []);

  // Listen to Chrome Web Store extension page detection for one-click install banner
  useEffect(() => {
    return vesperIpc.onWebStoreDetected((info) => {
      if (!info?.tabId) return;
      setWebStoreByTab((prev) => ({
        ...prev,
        [info.tabId]: info.extensionId ? info : null,
      }));
    });
  }, []);

  const handleInstallCrx = useCallback(async (rawInput: string) => {
    const cleaned = rawInput.trim();
    if (!cleaned) return;
    setCrxInstalling(true);
    setCrxStatus(null);
    setExtensionError(null);
    try {
      const result = await vesperIpc.installCrxExtension(cleaned);
      if (result.ok) {
        setCrxStatus({
          type: 'success',
          message: `"${result.name || result.id}" eklentisi Vellum'a kuruldu (v${result.version || '1.0'}).`,
        });
      } else {
        setCrxStatus({
          type: 'error',
          message: result.error || 'Eklenti kurulamadı.',
        });
      }
    } catch {
      setCrxStatus({
        type: 'error',
        message: 'CRX kurulumu sırasında beklenmeyen bir hata oluştu.',
      });
    } finally {
      setCrxInstalling(false);
    }
  }, []);

  // Sync floating WebViewport bounds to Electron WebContentsView
  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;

    let timerId: number | null = null;
    let lastKey = '';

    const flushRect = () => {
      timerId = null;
      const rect = el.getBoundingClientRect();
      const x = Math.round(rect.left);
      const y = Math.round(rect.top);
      const width = Math.round(rect.width);
      const height = Math.round(rect.height);
      const key = `${x},${y},${width},${height}`;
      if (key === lastKey) return;
      lastKey = key;

      vesperIpc.send({
        domain: 'window',
        payload: {
          action: 'resizeViewport',
          rect: { x, y, width, height },
        },
      });
    };

    const scheduleRect = () => {
      if (timerId !== null) window.clearTimeout(timerId);
      timerId = window.setTimeout(flushRect, 50);
    };

    flushRect();
    const observer = new ResizeObserver(scheduleRect);
    observer.observe(el);
    window.addEventListener('resize', scheduleRect);
    return () => {
      if (timerId !== null) window.clearTimeout(timerId);
      observer.disconnect();
      window.removeEventListener('resize', scheduleRect);
    };
  }, [sidebarCollapsed]);

  // Transfer keyboard focus to UI overlay when any modal/panel is open (keep WebContentsView visible for Media & Downloads Popovers)
  useEffect(() => {
    const anyOverlayOpen =
      commandPaletteOpen ||
      addressDropdownOpen ||
      bookmarksOpen ||
      findOpen ||
      Boolean(permissionRequest);
    vesperIpc.send({
      domain: 'window',
      payload: { action: 'setOverlayFocus', focused: anyOverlayOpen },
    });
  }, [commandPaletteOpen, addressDropdownOpen, bookmarksOpen, findOpen, permissionRequest]);

  // Show floating transparent Media & Audio Engine overlay directly above WebContentsView without resizing/shifting the page
  useEffect(() => {
    vesperIpc.send({
      domain: 'window',
      payload: {
        action: 'setMediaPopover',
        open: mediaOpen,
        sidebarWidth: sidebarCollapsed ? 56 : 230,
        state: {
          tabId: activeTab.id,
          title: activeTab.title,
          volumePercent: activeTab.volumePercent ?? 100,
          bassBoost: Boolean(activeTab.bassBoost),
          audioOnly: Boolean(activeTab.audioOnly),
          isMuted: Boolean(activeTab.isMuted),
          labels: {
            title: t('mediaEngine'),
            playbackControl: t('playbackControl'),
            volumeBooster: t('volumeBooster'),
            reset: t('reset'),
            bassBoost: t('bassBoost'),
            audioOnly: t('audioOnly'),
            pipWindow: t('pipWindow'),
          },
        },
      },
    });
  }, [
    mediaOpen,
    sidebarCollapsed,
    activeTab.id,
    activeTab.title,
    activeTab.volumePercent,
    activeTab.bassBoost,
    activeTab.audioOnly,
    activeTab.isMuted,
    t,
  ]);

  // Show floating transparent Downloads overlay directly above WebContentsView without hiding/shifting the page
  useEffect(() => {
    vesperIpc.send({
      domain: 'window',
      payload: {
        action: 'setDownloadsPopover',
        open: downloadsOpen,
        sidebarWidth: sidebarCollapsed ? 56 : 230,
        labels: {
          title: t('downloads'),
          empty: t('noDownloadsYet'),
          completed: t('completed'),
          cancelled: t('cancelled'),
          paused: t('paused'),
        },
      },
    });
  }, [downloadsOpen, sidebarCollapsed, t]);

  // Sync React state when user closes floating native popovers via their own X/Esc button
  useEffect(() => {
    const onMediaClosed = () => setMediaOpen(false);
    const onDownloadsClosed = () => setDownloadsOpen(false);
    window.addEventListener('vellum-media-popover-closed', onMediaClosed);
    window.addEventListener('vellum-downloads-popover-closed', onDownloadsClosed);
    return () => {
      window.removeEventListener('vellum-media-popover-closed', onMediaClosed);
      window.removeEventListener('vellum-downloads-popover-closed', onDownloadsClosed);
    };
  }, []);

  const triggerLoadingAnimation = useCallback((tabId: string) => {
    setTabs((prev) =>
      prev.map((t) => (t.id === tabId ? { ...t, isLoading: true, loadProgress: 20 } : t))
    );
    window.setTimeout(() => {
      setTabs((prev) =>
        prev.map((t) => (t.id === tabId ? { ...t, loadProgress: 70 } : t))
      );
    }, 160);
    window.setTimeout(() => {
      setTabs((prev) =>
        prev.map((t) => (t.id === tabId ? { ...t, loadProgress: 100 } : t))
      );
    }, 420);
    window.setTimeout(() => {
      setTabs((prev) =>
        prev.map((t) => (t.id === tabId ? { ...t, isLoading: false, loadProgress: 100 } : t))
      );
    }, 640);
  }, []);

  const handleSelectTab = useCallback(
    (tabId: string) => {
      const target = tabs.find((t) => t.id === tabId);
      setActiveTabId(tabId);
      if (target) {
        setActiveWorkspace(target.workspace);
      }
      setTabs((prev) =>
        prev.map((t) => {
          if (t.id === tabId) return { ...t, lifecycle: 'active' };
          if (t.lifecycle === 'active') return { ...t, lifecycle: 'background' };
          return t;
        })
      );
      vesperIpc.send({
        domain: 'tab',
        payload: { action: 'activate', tab_id: tabId, url: target?.url },
      });
    },
    [tabs]
  );

  const handleNewTab = useCallback(
    (initialUrl = 'vesper://newtab', workspaceOverride?: WorkspaceId) => {
      const normalized = normalizeNavigationInput(initialUrl, settings.searchEngine);
      const id = `tab-${Date.now()}`;
      const mediaSite = isMediaPlatformUrl(normalized.url);
      const targetWs = workspaceOverride ?? activeWorkspace;
      const newTab: BrowserTab = {
        id,
        workspace: targetWs,
        title: normalized.title,
        url: normalized.url,
        lifecycle: 'active',
        estimatedRamMb: 96,
        isLoading: false,
        loadProgress: 100,
        isSecure: normalized.isSecure,
        isAudible: mediaSite,
        hasActiveVideo: mediaSite,
        history: [normalized.url],
        historyIndex: 0,
      };
      setTabs((prev) => [
        ...prev.map((t) =>
          t.lifecycle === 'active' ? { ...t, lifecycle: 'background' as const } : t
        ),
        newTab,
      ]);
      setActiveWorkspace(targetWs);
      setActiveTabId(id);
      vesperIpc.send({
        domain: 'tab',
        payload: { action: 'create', tab_id: id, url: normalized.url, activate: true },
      });
      if (normalized.url !== 'vesper://newtab') {
        if (normalized.kind === 'search') {
          addHistoryEntry(normalized.rawQuery, normalized.rawQuery, 'search');
        } else if (normalized.kind === 'url') {
          addHistoryEntry(normalized.url, normalized.title, 'url');
          recordVisit(normalized.url, normalized.title);
        }
        vesperIpc.send({
          domain: 'history',
          payload: { action: 'recordVisit', url: normalized.url, title: normalized.title },
        });
        triggerLoadingAnimation(id);
      }
    },
    [activeWorkspace, addHistoryEntry, recordVisit, settings.searchEngine, triggerLoadingAnimation]
  );

  useEffect(() => {
    newTabHandlerRef.current = handleNewTab;
  }, [handleNewTab]);

  const handleOpenInternalTab = useCallback(
    (targetUrl: 'vellum://settings' | 'vellum://history' | 'vellum://extensions', title: string) => {
      const legacyUrl = targetUrl.replace(/^vellum:\/\//, 'vesper://');
      const existing = tabs.find((t) => t.url === targetUrl || t.url === legacyUrl);
      if (existing) {
        handleSelectTab(existing.id);
        return;
      }

      const id = `tab-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
      const newTab: BrowserTab = {
        id,
        workspace: activeWorkspace,
        title,
        url: targetUrl,
        pinned: false,
        lifecycle: 'active',
        estimatedRamMb: 48,
        isLoading: false,
        loadProgress: 100,
        isSecure: true,
        history: [targetUrl],
        historyIndex: 0,
      };

      setTabs((prev) => [
        ...prev.map((t) =>
          t.lifecycle === 'active' ? { ...t, lifecycle: 'background' as const } : t
        ),
        newTab,
      ]);
      setActiveTabId(id);
      vesperIpc.send({
        domain: 'tab',
        payload: { action: 'create', tab_id: id, url: targetUrl, activate: true },
      });
    },
    [tabs, activeWorkspace, handleSelectTab]
  );

  const handleSelectWorkspace = useCallback(
    (ws: WorkspaceId) => {
      setActiveWorkspace(ws);
      const firstInWs = tabs.find((t) => t.workspace === ws);
      if (firstInWs) {
        handleSelectTab(firstInWs.id);
      } else {
        handleNewTab('vesper://newtab', ws);
      }
    },
    [tabs, handleSelectTab, handleNewTab]
  );

  const handleTogglePinTab = useCallback((tabId: string) => {
    setTabs((prev) =>
      prev.map((t) => (t.id === tabId ? { ...t, pinned: !t.pinned } : t))
    );
  }, []);

  const handleSaveBookmark = useCallback(
    (url: string, title: string, folder: string) => {
      const cleanFolder = folder.trim() || 'Genel';
      setBookmarkFolders((prev) =>
        prev.includes(cleanFolder) ? prev : [...prev, cleanFolder]
      );
      setBookmarks((prev) => {
        const exists = prev.find((b) => b.url === url);
        if (exists) {
          return prev.map((b) =>
            b.id === exists.id ? { ...b, title: title || b.title, folder: cleanFolder } : b
          );
        }
        return [
          {
            id: `bm-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
            title: title || url,
            url,
            folder: cleanFolder,
            addedAt: 'Bugün',
          },
          ...prev,
        ];
      });
    },
    []
  );

  const handleRemoveBookmarkByUrl = useCallback((url: string) => {
    setBookmarks((prev) => prev.filter((b) => b.url !== url));
  }, []);

  const handleCreateBookmarkFolder = useCallback((folderName: string) => {
    const clean = folderName.trim();
    if (!clean) return;
    setBookmarkFolders((prev) => (prev.includes(clean) ? prev : [...prev, clean]));
  }, []);

  const handleCloseTab = useCallback(
    (tabId: string) => {
      const targetTab = tabs.find((t) => t.id === tabId);
      if (targetTab?.pinned) {
        // Prevent accidental closing of pinned tabs
        return;
      }

      vesperIpc.send({ domain: 'tab', payload: { action: 'close', tab_id: tabId } });
      setBlockedLogsByTab((prev) => {
        if (!(tabId in prev)) return prev;
        const copy = { ...prev };
        delete copy[tabId];
        return copy;
      });

      // Atomic replacement when closing the last remaining tab -> guarantees exactly 1 "Yeni Sekme"
      if (tabs.length <= 1) {
        const freshTab = createFreshNewTab(activeWorkspace);
        setTabs([freshTab]);
        setActiveTabId(freshTab.id);
        setActiveWorkspace(freshTab.workspace);
        vesperIpc.send({
          domain: 'tab',
          payload: { action: 'activate', tab_id: freshTab.id, url: freshTab.url },
        });
        return;
      }

      const idx = tabs.findIndex((t) => t.id === tabId);
      const nextTabs = tabs.filter((t) => t.id !== tabId);

      if (tabId === activeTabId) {
        const sameWs = nextTabs.filter((t) => t.workspace === activeWorkspace);
        const fallback = sameWs[0] ?? nextTabs[Math.max(0, idx - 1)] ?? nextTabs[0];
        setTabs(
          nextTabs.map((t) => (t.id === fallback.id ? { ...t, lifecycle: 'active' } : t))
        );
        setActiveTabId(fallback.id);
        setActiveWorkspace(fallback.workspace);
        vesperIpc.send({
          domain: 'tab',
          payload: { action: 'activate', tab_id: fallback.id, url: fallback.url },
        });
      } else {
        setTabs(nextTabs);
      }
    },
    [tabs, activeTabId, activeWorkspace]
  );

  const handleReorderWorkspaceTabs = useCallback(
    (reorderedWsTabs: BrowserTab[]) => {
      setTabs((prev) => {
        const others = prev.filter((t) => t.workspace !== activeWorkspace);
        const next = [...others, ...reorderedWsTabs];
        vesperIpc.send({
          domain: 'tab',
          payload: { action: 'reorder', tab_ids: next.map((t) => t.id) },
        });
        return next;
      });
    },
    [activeWorkspace]
  );

  const handleNavigate = useCallback(
    (rawInput: string) => {
      const { url, title, isSecure, kind, rawQuery } = normalizeNavigationInput(
        rawInput,
        settings.searchEngine
      );
      const targetId = activeTab.id;
      const mediaSite = isMediaPlatformUrl(url);

      setTabs((prev) =>
        prev.map((t) => {
          if (t.id !== targetId) return t;
          const nextHistory = [...t.history.slice(0, t.historyIndex + 1), url];
          return {
            ...t,
            url,
            title,
            isSecure,
            isAudible: mediaSite,
            hasActiveVideo: mediaSite,
            lifecycle: 'active',
            history: nextHistory,
            historyIndex: nextHistory.length - 1,
          };
        })
      );

      vesperIpc.send({
        domain: 'tab',
        payload: { action: 'navigate', tab_id: targetId, url },
      });
      if (!url.startsWith('vesper://')) {
        setBlockedLogsByTab((prev) => ({ ...prev, [targetId]: [] }));
        if (kind === 'search') {
          addHistoryEntry(rawQuery, rawQuery, 'search');
        } else if (kind === 'url') {
          addHistoryEntry(url, title, 'url');
          recordVisit(url, title);
        }
        vesperIpc.send({
          domain: 'history',
          payload: { action: 'recordVisit', url, title },
        });
      }
      triggerLoadingAnimation(targetId);
    },
    [activeTab.id, addHistoryEntry, recordVisit, settings.searchEngine, triggerLoadingAnimation]
  );

  const handleBack = useCallback(() => {
    if (activeTab.historyIndex <= 0) return;
    const prevUrl = activeTab.history[activeTab.historyIndex - 1];
    const { title, isSecure } = normalizeNavigationInput(prevUrl);
    setTabs((prev) =>
      prev.map((t) =>
        t.id === activeTab.id
          ? { ...t, url: prevUrl, title, isSecure, historyIndex: t.historyIndex - 1 }
          : t
      )
    );
    vesperIpc.send({ domain: 'tab', payload: { action: 'goBack', tab_id: activeTab.id } });
    vesperIpc.send({
      domain: 'tab',
      payload: { action: 'navigate', tab_id: activeTab.id, url: prevUrl },
    });
    triggerLoadingAnimation(activeTab.id);
  }, [activeTab, triggerLoadingAnimation]);

  const handleForward = useCallback(() => {
    if (activeTab.historyIndex + 1 >= activeTab.history.length) return;
    const nextUrl = activeTab.history[activeTab.historyIndex + 1];
    const { title, isSecure } = normalizeNavigationInput(nextUrl);
    setTabs((prev) =>
      prev.map((t) =>
        t.id === activeTab.id
          ? { ...t, url: nextUrl, title, isSecure, historyIndex: t.historyIndex + 1 }
          : t
      )
    );
    vesperIpc.send({ domain: 'tab', payload: { action: 'goForward', tab_id: activeTab.id } });
    vesperIpc.send({
      domain: 'tab',
      payload: { action: 'navigate', tab_id: activeTab.id, url: nextUrl },
    });
    triggerLoadingAnimation(activeTab.id);
  }, [activeTab, triggerLoadingAnimation]);

  const handleReload = useCallback(() => {
    vesperIpc.send({
      domain: 'tab',
      payload: { action: 'reload', tab_id: activeTab.id, ignore_cache: false },
    });
    triggerLoadingAnimation(activeTab.id);
  }, [activeTab.id, triggerLoadingAnimation]);

  const handleToggleMuteTab = useCallback((tabId: string) => {
    setTabs((prev) =>
      prev.map((t) => {
        if (t.id !== tabId) return t;
        const nextMuted = !t.isMuted;
        vesperIpc.send({
          domain: 'media',
          payload: { action: 'setMuted', tab_id: tabId, muted: nextMuted },
        });
        return { ...t, isMuted: nextMuted };
      })
    );
  }, []);

  const handleSleepInactiveTabs = useCallback(() => {
    setTabs((prev) =>
      prev.map((t) => {
        if (
          t.id !== activeTabId &&
          !t.pinned &&
          !t.isAudible &&
          !t.hasActiveVideo &&
          t.lifecycle !== 'sleeping'
        ) {
          return { ...t, lifecycle: 'sleeping' };
        }
        return t;
      })
    );
    vesperIpc.send({ domain: 'tab', payload: { action: 'sleepInactive' } });
  }, [activeTabId]);

  const handleToggleShield = useCallback(() => {
    if (activeSiteHost) {
      setDisabledShieldSites((prev) => {
        const currentlyEnabled = shieldEnabled && !prev[activeSiteHost];
        const nextEnabled = !currentlyEnabled;
        if (nextEnabled && !shieldEnabled) {
          setShieldEnabled(true);
          vesperIpc.send({ domain: 'shield', payload: { action: 'setEnabled', enabled: true } });
        }
        vesperIpc.send({
          domain: 'shield',
          payload: { action: 'setSiteEnabled', site: activeSiteHost, enabled: nextEnabled },
        });
        return { ...prev, [activeSiteHost]: !nextEnabled };
      });
      return;
    }

    setShieldEnabled((prev) => {
      const next = !prev;
      vesperIpc.send({ domain: 'shield', payload: { action: 'setEnabled', enabled: next } });
      return next;
    });
  }, [activeSiteHost, shieldEnabled]);

  const handleToggleShieldPanel = useCallback(() => {
    if (sidebarCollapsed) {
      setSidebarCollapsed(false);
      setShieldPanelOpen(true);
      return;
    }
    setShieldPanelOpen((open) => !open);
  }, [sidebarCollapsed]);

  const handleFindQueryChange = useCallback(
    (q: string) => {
      setFindQuery(q);
      if (!q.trim()) {
        setFindMatch({ active: 0, total: 0 });
        vesperIpc.send({ domain: 'tab', payload: { action: 'stopFinding', tab_id: activeTab.id } });
        return;
      }
      vesperIpc.send({
        domain: 'tab',
        payload: {
          action: 'findInPage',
          tab_id: activeTab.id,
          query: q,
          forward: true,
          match_case: false,
          find_next: false,
        },
      });
      setFindMatch({ active: 1, total: 1 });
    },
    [activeTab.id]
  );

  const handleFindNext = useCallback(
    (forward: boolean) => {
      if (!findQuery.trim()) return;
      vesperIpc.send({
        domain: 'tab',
        payload: {
          action: 'findInPage',
          tab_id: activeTab.id,
          query: findQuery,
          forward,
          match_case: false,
          find_next: true,
        },
      });
    },
    [activeTab.id, findQuery]
  );

  // Global Keyboard Shortcuts (Ctrl+K, Ctrl+T, Ctrl+B, Ctrl+F, Ctrl+P, F12)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'F12') {
        e.preventDefault();
        vesperIpc.send({
          domain: 'tab',
          payload: { action: 'openDevTools', tab_id: activeTab.id },
        });
        return;
      }

      const mod = e.metaKey || e.ctrlKey;
      if (!mod) return;

      const key = e.key.toLowerCase();
      if (key === 'k') {
        e.preventDefault();
        setCommandPaletteOpen((open) => !open);
      } else if (key === 't') {
        e.preventDefault();
        handleNewTab();
      } else if (key === 'b') {
        e.preventDefault();
        setSidebarCollapsed((c) => !c);
      } else if (key === 'f') {
        e.preventDefault();
        setFindOpen(true);
      } else if (key === 'p') {
        e.preventDefault();
        vesperIpc.send({ domain: 'tab', payload: { action: 'print', tab_id: activeTab.id } });
        window.print();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [activeTab.id, handleNewTab]);

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-[var(--v-bg)] text-[var(--v-text)]">
      {/* Ultra-thin 36px Frameless Window Drag & Control Strip */}
      <header
        onMouseDown={(e) => {
          if (e.button !== 0) return;
          if ((e.target as HTMLElement).closest('.vesper-no-drag')) return;
          vesperIpc.send({ domain: 'window', payload: { action: 'startDrag' } });
        }}
        onDoubleClick={(e) => {
          if ((e.target as HTMLElement).closest('.vesper-no-drag')) return;
          setWindowState((s) => ({ ...s, isMaximized: !s.isMaximized }));
          vesperIpc.send({ domain: 'window', payload: { action: 'toggleMaximize' } });
        }}
        className="vesper-drag-region flex h-[36px] w-full shrink-0 items-center justify-between px-2.5"
      >
        <div className="vesper-no-drag flex items-center gap-2">
          <button
            type="button"
            onClick={() => {
              const next = !sidebarCollapsed;
              setSidebarCollapsed(next);
              updateSettings({ compactSidebar: next });
            }}
            title="Yan Paneli Daralt / Genişlet (Ctrl+B)"
            className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-white/[0.08] hover:text-[var(--v-text)]"
          >
            <PanelLeft className="h-4 w-4" />
          </button>
          <span className="font-serif text-xs font-semibold tracking-[0.28em] text-[var(--v-text)]/85">
            VELLUM
          </span>
        </div>

        {/* Right: Minimal OS Window Controls */}
        <div className="vesper-no-drag flex items-center gap-0.5">
          <button
            onClick={() => {
              setWindowState((s) => ({ ...s, isMinimized: true }));
              vesperIpc.send({ domain: 'window', payload: { action: 'minimize' } });
            }}
            aria-label="Küçült"
            className="flex h-7 w-8 items-center justify-center rounded-lg text-[#94A3B8] transition-colors hover:bg-white/[0.08] hover:text-[#F8FAFC]"
          >
            <Minus className="h-3.5 w-3.5" />
          </button>

          <button
            onClick={() => {
              setWindowState((s) => ({ ...s, isMaximized: !s.isMaximized }));
              vesperIpc.send({ domain: 'window', payload: { action: 'toggleMaximize' } });
            }}
            aria-label={windowState.isMaximized ? 'Önceki Boyut' : 'Ekranı Kapla'}
            className="flex h-7 w-8 items-center justify-center rounded-lg text-[#94A3B8] transition-colors hover:bg-white/[0.08] hover:text-[#F8FAFC]"
          >
            {windowState.isMaximized ? (
              <Copy className="h-3 w-3" />
            ) : (
              <Square className="h-3 w-3" />
            )}
          </button>

          <button
            onClick={() => {
              vesperIpc.send({ domain: 'window', payload: { action: 'close' } });
            }}
            aria-label="Kapat"
            className="flex h-7 w-8 items-center justify-center rounded-lg text-[#94A3B8] transition-colors hover:bg-[#FF5E5B] hover:text-white"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </header>

      {/* Zen Floating Workspace Frame */}
      <div
        className={`flex flex-1 min-h-0 overflow-hidden ${
          settings.floatingFramePadding ? 'gap-2 p-2 pt-0' : 'gap-0 p-0'
        }`}
      >
        <ZenSidebar
          collapsed={sidebarCollapsed}
          tabs={tabs}
          activeTab={activeTab}
          activeWorkspace={activeWorkspace}
          bookmarks={bookmarks}
          bookmarkFolders={bookmarkFolders}
          shieldEnabled={isActiveSiteShieldEnabled}
          shieldPanelOpen={shieldPanelOpen}
          activeSiteHost={activeSiteHost}
          blockedLogs={activeTabBlockedLogs}
          detectedWebStoreExt={webStoreByTab[activeTab.id] ?? null}
          installedExtensionIds={installedExtensions.map((e) => e.id)}
          crxInstalling={crxInstalling}
          onInstallWebStoreExt={(extId) => handleInstallCrx(extId)}
          showDefaultBrowserPrompt={!isDefaultBrowser && !defaultBrowserDismissed}
          onSetDefaultBrowser={() => {
            vesperIpc.send({ domain: 'settings', payload: { action: 'setDefaultBrowser' } });
          }}
          onDismissDefaultBrowser={() => {
            setDefaultBrowserDismissed(true);
            try {
              window.localStorage.setItem('vellum.defaultBrowserDismissed', '1');
            } catch {
              // Ignore
            }
          }}
          downloadsOpen={downloadsOpen}
          mediaOpen={mediaOpen}
          onSelectWorkspace={handleSelectWorkspace}
          onSelectTab={handleSelectTab}
          onCloseTab={handleCloseTab}
          onTogglePinTab={handleTogglePinTab}
          onNewTab={() => handleNewTab()}
          onSaveBookmark={handleSaveBookmark}
          onRenameBookmark={(id, newTitle) =>
            setBookmarks((prev) =>
              prev.map((b) => (b.id === id ? { ...b, title: newTitle } : b))
            )
          }
          onRemoveBookmark={(id) => setBookmarks((prev) => prev.filter((b) => b.id !== id))}
          onRemoveBookmarkByUrl={handleRemoveBookmarkByUrl}
          onCreateBookmarkFolder={handleCreateBookmarkFolder}
          onOpenBookmark={(url, inNewTab) => (inNewTab ? handleNewTab(url) : handleNavigate(url))}
          onToggleMuteTab={handleToggleMuteTab}
          onReorderWorkspaceTabs={handleReorderWorkspaceTabs}
          onBack={handleBack}
          onForward={handleForward}
          onReload={handleReload}
          onOpenUrlBar={() => setCommandPaletteOpen(true)}
          onToggleShield={handleToggleShield}
          onToggleShieldPanel={handleToggleShieldPanel}
          onCloseShieldPanel={() => setShieldPanelOpen(false)}
          onToggleDownloads={() => {
            setBookmarksOpen(false);
            setMediaOpen(false);
            setDownloadsOpen((v) => !v);
          }}
          onToggleMedia={() => {
            setBookmarksOpen(false);
            setDownloadsOpen(false);
            setMediaOpen((v) => !v);
          }}
          onOpenHistory={() => handleOpenInternalTab('vellum://history', t('history'))}
          onOpenExtensions={() => {
            vesperIpc.send({ domain: 'extension', payload: { action: 'list' } });
            handleOpenInternalTab('vellum://extensions', t('extensions'));
          }}
          onOpenSettings={() => handleOpenInternalTab('vellum://settings', t('settings'))}
          onOpenGithub={() => {
            if (activeTab.url === 'vesper://newtab') {
              handleNavigate('https://github.com');
            } else {
              handleNewTab('https://github.com');
            }
          }}
        />

        {/* Right Main Column: Animated Top Address Bar + Floating WebViewport */}
        <div className="flex flex-1 min-w-0 min-h-0 flex-col gap-1.5">
          <TopAddressBar
            activeTab={activeTab}
            isBookmarked={bookmarks.some((b) => b.url === activeTab.url)}
            history={history}
            topSites={topSites}
            onNavigate={handleNavigate}
            onToggleBookmark={() => {
              if (bookmarks.some((b) => b.url === activeTab.url)) {
                handleRemoveBookmarkByUrl(activeTab.url);
              } else {
                handleSaveBookmark(
                  activeTab.url,
                  activeTab.title || activeTab.url,
                  bookmarkFolders[0] || 'Genel'
                );
              }
            }}
            onRemoveHistoryEntry={removeHistoryEntry}
            onOpenCommandPalette={() => setCommandPaletteOpen(true)}
            onDropdownOpenChange={setAddressDropdownOpen}
          />

          <main
            ref={viewportRef}
            className={`relative flex-1 min-w-0 min-h-0 overflow-hidden bg-[var(--v-surface)] ${
              settings.floatingFramePadding
                ? 'rounded-2xl border border-white/10 shadow-2xl'
                : 'rounded-none border-l border-t border-white/10'
            }`}
          >
          <FindInPageBar
            isOpen={findOpen}
            query={findQuery}
            activeMatch={findMatch.active}
            totalMatches={findMatch.total}
            onQueryChange={handleFindQueryChange}
            onFindNext={handleFindNext}
            onClose={() => {
              setFindOpen(false);
              setFindQuery('');
              vesperIpc.send({
                domain: 'tab',
                payload: { action: 'stopFinding', tab_id: activeTab.id },
              });
            }}
          />

          <WebViewport
            activeTab={activeTab}
            topSites={topSites}
            history={history}
            installedExtensions={installedExtensions}
            extensionError={extensionError}
            crxInstalling={crxInstalling}
            crxStatus={crxStatus}
            settings={settings}
            isDefaultBrowser={isDefaultBrowser}
            certificates={certificates}
            notificationPermissions={notificationPermissions}
            browsingDataClearedAt={browsingDataClearedAt}
            cookieImportResult={cookieImportResult}
            onNavigate={handleNavigate}
            onSetDefaultBrowser={() => {
              vesperIpc.send({ domain: 'settings', payload: { action: 'setDefaultBrowser' } });
            }}
            onImportCookies={() => {
              vesperIpc.send({ domain: 'settings', payload: { action: 'importCookies' } });
            }}
            onRequestNotificationPermissions={() => {
              vesperIpc.send({
                domain: 'settings',
                payload: { action: 'getNotificationPermissions' },
              });
            }}
            onSetNotificationPermission={(origin, permission) => {
              vesperIpc.send({
                domain: 'settings',
                payload: { action: 'setNotificationPermission', origin, permission },
              });
            }}
            onRemoveNotificationPermission={(origin) => {
              vesperIpc.send({
                domain: 'settings',
                payload: { action: 'removeNotificationPermission', origin },
              });
            }}
            onTestNotification={() => {
              playModernNotificationChime();
              vesperIpc.send({ domain: 'settings', payload: { action: 'testNotification' } });
            }}
            onInstallCrx={handleInstallCrx}
            onOpenChromeWebStore={() => handleNewTab('https://chromewebstore.google.com')}
            onUpdateSettings={updateSettings}
            onRequestCertificates={() => {
              vesperIpc.send({ domain: 'settings', payload: { action: 'getCertificates' } });
            }}
            onClearBrowsingData={() => {
              clearHistory();
              vesperIpc.send({ domain: 'settings', payload: { action: 'clearBrowsingData' } });
              if (!vesperIpc.isNativeHost) {
                setBrowsingDataClearedAt(Date.now());
              }
            }}
            onOpenUserDataFolder={() => {
              vesperIpc.send({ domain: 'settings', payload: { action: 'openUserDataFolder' } });
            }}
            onOpenDeveloperGithub={() => handleNewTab('https://github.com/keqingexe')}
            onOpenDeveloperInstagram={() =>
              handleNewTab('https://www.instagram.com/kaiser.der_nacht/')
            }
            onRemoveHistoryEntry={removeHistoryEntry}
            onClearHistory={clearHistory}
            onLoadUnpackedExtension={() => {
              setExtensionError(null);
              vesperIpc.send({ domain: 'extension', payload: { action: 'loadUnpacked' } });
            }}
            onRemoveExtension={(extensionId) => {
              vesperIpc.removeCrxExtension(extensionId).catch(() => {});
            }}
            onOpenExtensionPopup={(extensionId) => {
              vesperIpc.send({
                domain: 'extension',
                payload: { action: 'openPopup', extension_id: extensionId },
              });
            }}
            onTogglePinSite={(id) => {
              togglePinSite(id);
              vesperIpc.send({
                domain: 'history',
                payload: { action: 'togglePinSite', site_id: id },
              });
            }}
            onRemoveSite={(id) => {
              removeSite(id);
              vesperIpc.send({
                domain: 'history',
                payload: { action: 'removeSite', site_id: id },
              });
            }}
          />
          </main>
        </div>
      </div>

      {/* Overlays & Popovers */}
      <BookmarkDrawer
        isOpen={bookmarksOpen}
        bookmarks={bookmarks}
        onClose={() => setBookmarksOpen(false)}
        onOpenBookmark={(url, inNewTab) => (inNewTab ? handleNewTab(url) : handleNavigate(url))}
        onRemoveBookmark={(id) => setBookmarks((prev) => prev.filter((b) => b.id !== id))}
      />

      <MediaControlPopover
        isOpen={mediaOpen && !vesperIpc.isNativeHost}
        sidebarCollapsed={sidebarCollapsed}
        tab={activeTab}
        onClose={() => setMediaOpen(false)}
        onVolumeChange={(percent, bassBoost) => {
          setTabs((prev) =>
            prev.map((t) =>
              t.id === activeTab.id
                ? { ...t, volumePercent: percent, bassBoost, isMuted: percent === 0 }
                : t
            )
          );
          vesperIpc.send({
            domain: 'media',
            payload: {
              action: 'setVolumeBoost',
              tab_id: activeTab.id,
              gain_percent: percent,
              bass_boost: bassBoost,
            },
          });
        }}
        onToggleMute={() => handleToggleMuteTab(activeTab.id)}
        onToggleAudioOnly={() => {
          const next = !activeTab.audioOnly;
          setTabs((prev) =>
            prev.map((t) => (t.id === activeTab.id ? { ...t, audioOnly: next } : t))
          );
          vesperIpc.send({
            domain: 'media',
            payload: { action: 'setAudioOnly', tab_id: activeTab.id, enabled: next },
          });
        }}
        onTogglePip={() => {
          vesperIpc.send({ domain: 'media', payload: { action: 'togglePip', tab_id: activeTab.id } });
        }}
        onTransport={(control) => {
          vesperIpc.send({
            domain: 'media',
            payload: { action: 'transport', tab_id: activeTab.id, control },
          });
        }}
      />

      <DownloadPanel
        isOpen={downloadsOpen && !vesperIpc.isNativeHost}
        downloads={downloads}
        onClose={() => setDownloadsOpen(false)}
        onTogglePause={(id) => {
          setDownloads((prev) =>
            prev.map((d) =>
              d.id === id ? { ...d, status: d.status === 'paused' ? 'inprogress' : 'paused' } : d
            )
          );
          vesperIpc.send({ domain: 'download', payload: { action: 'pause', download_id: id } });
        }}
        onCancel={(id) => {
          setDownloads((prev) =>
            prev.map((d) => (d.id === id ? { ...d, status: 'cancelled' } : d))
          );
          vesperIpc.send({ domain: 'download', payload: { action: 'cancel', download_id: id } });
        }}
        onRevealInFolder={(id) => {
          const target = downloads.find((d) => d.id === id);
          if (target?.savePath) {
            vesperIpc.showItemInFolder(target.savePath);
          } else {
            vesperIpc.send({
              domain: 'download',
              payload: { action: 'revealInFolder', download_id: id },
            });
          }
        }}
      />

      <PermissionBanner
        request={permissionRequest}
        onRespond={(requestId, allow, remember) => {
          vesperIpc.send({
            domain: 'permission',
            payload: { action: 'respond', request_id: requestId, allow, remember },
          });
          setPermissionRequest(null);
        }}
      />

      <CommandPalette
        isOpen={commandPaletteOpen}
        tabs={tabs}
        bookmarks={bookmarks}
        onClose={() => setCommandPaletteOpen(false)}
        onNavigate={handleNavigate}
        onSelectTab={handleSelectTab}
        onNewTab={() => handleNewTab()}
        onToggleSidebar={() => setSidebarCollapsed((c) => !c)}
        onToggleBookmarks={() => setBookmarksOpen((v) => !v)}
        onSleepInactiveTabs={handleSleepInactiveTabs}
      />
    </div>
  );
};
export default App;

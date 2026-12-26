import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { AppWindow, Copy, ExternalLink, Eye, Lock, Minus, PanelLeft, Sparkles, Square, X } from 'lucide-react';
import { WeaselSidebar } from './components/WeaselSidebar';
import { AiSidebar } from './components/AiSidebar';
import type { AiPageContext } from './components/AiSidebar';
import { BookmarkDrawer } from './components/BookmarkDrawer';
import { CommandPalette } from './components/CommandPalette';
import { DevicePickerModal } from './components/DevicePickerModal';
import { DownloadPanel } from './components/DownloadPanel';
import { FindInPageBar } from './components/FindInPageBar';
import { HidChooserPopover } from './components/HidChooserPopover';
import { MediaControlPopover } from './components/MediaControlPopover';
import { PermissionBanner } from './components/PermissionBanner';
import { WeaselLogo } from './components/WeaselLogo';
import { TaskManagerModal } from './components/TaskManagerModal';
import { TopAddressBar } from './components/TopAddressBar';
import { WebViewport } from './components/WebViewport';
import { INITIAL_BOOKMARKS, INITIAL_TABS } from './data/defaults';
import { useSearchHistory } from './hooks/useSearchHistory';
import { useSettings } from './hooks/useSettings';
import { useTopSites } from './hooks/useTopSites';
import { useTranslation } from './i18n/LanguageContext';
import { weaselIpc } from './ipc/weaselBridge';
import type {
  HardwareDeviceInfo,
  HidChooserOpenHostEvent,
  NotificationPermissionEntry,
  SiteSslCertInfo,
  UpdateProgressInfo,
  UpdateStatusInfo,
  WebStoreDetectionEvent,
} from './ipc/weaselBridge';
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
    url: 'weasel://newtab',
    pinned: false,
    lifecycle: 'active',
    estimatedRamMb: 64,
    isLoading: false,
    loadProgress: 100,
    isSecure: true,
    history: ['weasel://newtab'],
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
  if (trimmed.startsWith('weasel://') || trimmed.startsWith('weasel://') || trimmed.startsWith('weasel://')) {
    const normalized = trimmed.replace(/^weasel:\/\//, 'weasel://');
    const page = normalized.replace('weasel://', '');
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
      title: titleMap[page] ?? `Weasel · ${page}`,
      isSecure: true,
      kind: 'internal',
      rawQuery: trimmed,
    };
  }

  if (/^file:\/\//i.test(trimmed) || trimmed.startsWith('/') || /^[a-zA-Z]:[\\/]/.test(trimmed)) {
    const fileUrl = /^file:\/\//i.test(trimmed)
      ? `file://${trimmed.slice(7)}`
      : trimmed.startsWith('/')
        ? `file://${trimmed}`
        : `file:///${trimmed.replace(/\\/g, '/')}`;
    let fileTitle = 'Belge';
    try {
      const clean = fileUrl.split('?')[0].split('#')[0];
      fileTitle = decodeURIComponent(clean.split('/').pop() || 'Belge');
    } catch {
      fileTitle = fileUrl.split('/').pop() || 'Belge';
    }
    return {
      url: fileUrl,
      title: fileTitle,
      isSecure: true,
      kind: 'url',
      rawQuery: fileUrl,
    };
  }

  if (trimmed.startsWith('view-source:')) {
    const inner = trimmed.slice('view-source:'.length);
    const display = inner.replace(/^https?:\/\//i, '');
    return {
      url: trimmed,
      title: `Kaynak · ${display || inner}`,
      isSecure: /^https:\/\//i.test(inner) || /^file:\/\//i.test(inner),
      kind: 'url',
      rawQuery: trimmed,
    };
  }

  const hasProtocol = /^https?:\/\//i.test(trimmed);
  const isLocalHostOrIp =
    /^(localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\])(:\d+)?(\/.*)?$/i.test(trimmed) ||
    /^[^\s]+\.(localhost|local)(:\d+)?(\/.*)?$/i.test(trimmed) ||
    /^(192\.168\.\d{1,3}\.\d{1,3}|10\.\d{1,3}\.\d{1,3}\.\d{1,3}|172\.(1[6-9]|2\d|3[01])\.\d{1,3}\.\d{1,3})(:\d+)?(\/.*)?$/i.test(trimmed) ||
    /^[a-zA-Z0-9-]+:\d{2,5}(\/.*)?$/.test(trimmed);
  const looksLikeDomain = /^[^\s]+\.[^\s]{2,}$/.test(trimmed);

  if (hasProtocol || isLocalHostOrIp || looksLikeDomain) {
    const finalUrl = hasProtocol
      ? trimmed
      : isLocalHostOrIp
        ? `http://${trimmed}`
        : `https://${trimmed}`;
    try {
      const parsed = new URL(finalUrl);
      return {
        url: finalUrl,
        title: parsed.host || parsed.hostname.replace(/^www\./, ''),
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

let weaselAudioCtx: AudioContext | null = null;
let lastWeaselChimeAt = 0;

function playSoftWeaselChime(force = false) {
  const nowMs = Date.now();
  if (!force && nowMs - lastWeaselChimeAt < 2000) return;
  lastWeaselChimeAt = nowMs;
  try {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;
    if (!weaselAudioCtx || weaselAudioCtx.state === 'closed') {
      weaselAudioCtx = new AudioCtx();
    }
    if (weaselAudioCtx.state === 'suspended') {
      void weaselAudioCtx.resume();
    }
    const ctx = weaselAudioCtx;
    const t0 = ctx.currentTime;

    const playTone = (freq: number, startOffset: number, dur: number, peak: number) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(freq, t0 + startOffset);
      gain.gain.setValueAtTime(0.0001, t0 + startOffset);
      gain.gain.linearRampToValueAtTime(peak, t0 + startOffset + 0.018);
      gain.gain.exponentialRampToValueAtTime(0.0001, t0 + startOffset + dur);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(t0 + startOffset);
      osc.stop(t0 + startOffset + dur + 0.02);
    };

    // Soft, pleasant 2-note crystalline chime (never harsh, never overlapping)
    playTone(587.33, 0, 0.22, 0.075);
    playTone(880.0, 0.085, 0.32, 0.065);
  } catch {
    // Ignore audio context errors
  }
}

const PINNED_TABS_KEY = 'weasel.pinnedTabs.v1';
const SESSION_TABS_KEY = 'weasel.sessionTabs.v1';
const BOOKMARKS_KEY = 'weasel.bookmarks.v1';
const BOOKMARK_FOLDERS_KEY = 'weasel.bookmarkFolders.v1';
const DEFAULT_BOOKMARK_FOLDERS = ['Genel', 'Geliştirme', 'Koleksiyon'];
const VALID_WORKSPACES: WorkspaceId[] = ['genel', 'gelistirme', 'medya'];

function isIncognitoLaunch(): boolean {
  if (typeof window === 'undefined') return false;
  try {
    return new URLSearchParams(window.location.search).get('incognito') === '1';
  } catch {
    return false;
  }
}

function isSafeWorkspaceId(value: unknown): value is WorkspaceId {
  return typeof value === 'string' && VALID_WORKSPACES.includes(value as WorkspaceId);
}

interface InitialSessionState {
  tabs: BrowserTab[];
  activeTabId: string;
  activeWorkspace: WorkspaceId;
  restored: boolean;
}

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
        isSecure: p.url.startsWith('https://') || p.url.startsWith('weasel://'),
        history: [p.url],
        historyIndex: 0,
      }));
    return [...restored, ...INITIAL_TABS];
  } catch {
    return INITIAL_TABS;
  }
}

function loadInitialSession(): InitialSessionState {
  if (typeof window === 'undefined' || isIncognitoLaunch()) {
    return {
      tabs: INITIAL_TABS,
      activeTabId: INITIAL_TABS[0].id,
      activeWorkspace: 'genel',
      restored: false,
    };
  }
  try {
    const raw = window.localStorage.getItem(SESSION_TABS_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as {
        activeTabId?: unknown;
        activeWorkspace?: unknown;
        tabs?: unknown;
      };
      if (parsed && Array.isArray(parsed.tabs) && parsed.tabs.length > 0) {
        const seenIds = new Set<string>();
        const restoredTabs: BrowserTab[] = [];
        for (let i = 0; i < parsed.tabs.length; i += 1) {
          const item = parsed.tabs[i] as Record<string, unknown>;
          if (!item || typeof item.id !== 'string' || typeof item.url !== 'string') continue;
          const url = item.url.trim();
          if (!url) continue;
          const id = seenIds.has(item.id) ? `${item.id}-${i}` : item.id;
          seenIds.add(id);
          const historyRaw = Array.isArray(item.history)
            ? item.history.filter((h): h is string => typeof h === 'string' && h.length > 0)
            : [];
          const history = historyRaw.length > 0 ? historyRaw : [url];
          const rawIdx = typeof item.historyIndex === 'number' ? item.historyIndex : history.length - 1;
          const historyIndex = Math.min(Math.max(0, Math.floor(rawIdx)), history.length - 1);
          const workspace: WorkspaceId = isSafeWorkspaceId(item.workspace) ? item.workspace : 'genel';
          const title =
            typeof item.title === 'string' && item.title.trim().length > 0 ? item.title : url;
          restoredTabs.push({
            id,
            workspace,
            title,
            url,
            pinned: Boolean(item.pinned),
            lifecycle: 'background',
            estimatedRamMb: 64,
            isLoading: false,
            loadProgress: 100,
            isSecure:
              url.startsWith('https://') ||
              url.startsWith('weasel://') ||
              url.startsWith('file://') ||
              url.startsWith('view-source:https://') ||
              url.startsWith('view-source:file://'),
            history,
            historyIndex,
          });
        }
        if (restoredTabs.length > 0) {
          const wantedActiveId =
            typeof parsed.activeTabId === 'string' ? parsed.activeTabId : '';
          const activeTab =
            restoredTabs.find((t) => t.id === wantedActiveId) ?? restoredTabs[0];
          const finalTabs = restoredTabs.map((t) =>
            t.id === activeTab.id ? { ...t, lifecycle: 'active' as const } : t
          );
          return {
            tabs: finalTabs,
            activeTabId: activeTab.id,
            activeWorkspace: isSafeWorkspaceId(parsed.activeWorkspace)
              ? parsed.activeWorkspace
              : activeTab.workspace,
            restored: true,
          };
        }
      }
    }
  } catch {
    // Fall back to pinned tabs / default welcome tab
  }

  const fallbackTabs = loadInitialTabsWithPinned();
  const hasRestoredPinned = fallbackTabs.some((t) => t.pinned);
  return {
    tabs: fallbackTabs,
    activeTabId: INITIAL_TABS[0].id,
    activeWorkspace: 'genel',
    restored: hasRestoredPinned,
  };
}

const LEGACY_DEFAULT_BOOKMARK_IDS = new Set(['bm-1', 'bm-2', 'bm-3', 'bm-4']);

function isAutoImportFolder(folder: string): boolean {
  const f = folder.trim();
  return f.includes('İçe Aktarılan') || f === 'Imported';
}

function loadPersistedBookmarks(): BookmarkItem[] {
  if (typeof window === 'undefined') return INITIAL_BOOKMARKS;
  try {
    const raw = window.localStorage.getItem(BOOKMARKS_KEY);
    if (!raw) return INITIAL_BOOKMARKS;
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return INITIAL_BOOKMARKS;
    return parsed
      .filter((item) => item && !LEGACY_DEFAULT_BOOKMARK_IDS.has(item.id))
      .map((item) =>
        typeof item.folder === 'string' && isAutoImportFolder(item.folder)
          ? { ...item, folder: 'Genel' }
          : item
      );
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
    return Array.from(
      new Set([
        ...DEFAULT_BOOKMARK_FOLDERS,
        ...parsed.filter(
          (x): x is string => typeof x === 'string' && Boolean(x.trim()) && !isAutoImportFolder(x)
        ),
      ])
    );
  } catch {
    return DEFAULT_BOOKMARK_FOLDERS;
  }
}

export const App: React.FC = () => {
  const initialSessionRef = useRef<InitialSessionState | null>(null);
  if (initialSessionRef.current === null) {
    initialSessionRef.current = loadInitialSession();
  }
  const didHydrateSessionTabsRef = useRef(false);
  const lastSavedSessionJsonRef = useRef<string>('');
  const [tabs, setTabs] = useState<BrowserTab[]>(() => initialSessionRef.current!.tabs);
  const [activeWorkspace, setActiveWorkspace] = useState<WorkspaceId>(
    () => initialSessionRef.current!.activeWorkspace
  );
  const [activeTabId, setActiveTabId] = useState<string>(
    () => initialSessionRef.current!.activeTabId
  );
  const [bookmarks, setBookmarks] = useState<BookmarkItem[]>(loadPersistedBookmarks);
  const [bookmarkFolders, setBookmarkFolders] = useState<string[]>(loadPersistedBookmarkFolders);
  const [downloads, setDownloads] = useState<DownloadEntry[]>([]);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [bookmarksOpen, setBookmarksOpen] = useState(false);
  const [downloadsOpen, setDownloadsOpen] = useState(false);
  const [mediaOpen, setMediaOpen] = useState(false);
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [taskManagerOpen, setTaskManagerOpen] = useState(false);
  const [pausedShieldHosts, setPausedShieldHosts] = useState<string[]>(() => {
    try {
      const raw = localStorage.getItem('weasel_paused_shield_hosts');
      return raw ? (JSON.parse(raw) as string[]) : [];
    } catch {
      return [];
    }
  });
  const [forceDarkHosts, setForceDarkHosts] = useState<string[]>(() => {
    try {
      const raw = localStorage.getItem('weasel_force_dark_hosts');
      return raw ? (JSON.parse(raw) as string[]) : [];
    } catch {
      return [];
    }
  });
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
  const [glanceState, setGlanceState] = useState<{
    open: boolean;
    url: string;
    rect: { x: number; y: number; width: number; height: number };
  } | null>(null);
  const [aiOpen, setAiOpen] = useState(false);
  const [aiPageContext, setAiPageContext] = useState<AiPageContext | null>(null);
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
  const [updateStatus, setUpdateStatus] = useState<UpdateStatusInfo | null>(null);
  const [updateProgress, setUpdateProgress] = useState<UpdateProgressInfo | null>(null);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const checkUpdatesTimerRef = useRef<number | null>(null);
  const [devicePickerOpen, setDevicePickerOpen] = useState(false);
  const [hidChooserRequest, setHidChooserRequest] = useState<HidChooserOpenHostEvent | null>(null);
  const [hardwareDevices, setHardwareDevices] = useState<HardwareDeviceInfo[]>([]);
  const [siteSslModalCert, setSiteSslModalCert] = useState<SiteSslCertInfo | null>(null);
  const [extensionPopup, setExtensionPopup] = useState<{
    extensionId: string;
    popupUrl: string;
  } | null>(null);
  const [backupMessage, setBackupMessage] = useState<string | null>(null);
  const [browsingDataClearedAt, setBrowsingDataClearedAt] = useState<number | null>(null);
  const [cookieImportResult, setCookieImportResult] = useState<{
    imported: number;
    skipped: number;
    error?: string;
    timestamp: number;
  } | null>(null);
  const [isDefaultBrowser, setIsDefaultBrowser] = useState<boolean>(false);
  const [defaultBrowserChecked, setDefaultBrowserChecked] = useState<boolean>(false);
  const [defaultBrowserDismissed, setDefaultBrowserDismissed] = useState<boolean>(() => {
    try {
      return window.localStorage.getItem('weasel.defaultBrowserDismissed') === '1';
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

  // Drain any PDF/DOCX/URL passed via CLI or "Open With Weasel Browser" on cold startup
  useEffect(() => {
    const drain = () => {
      const token = (window as unknown as { __WEASEL_IPC_TOKEN__?: string }).__WEASEL_IPC_TOKEN__ || '';
      void fetch('/api/pending-open', {
        cache: 'no-store',
        headers: { 'X-Weasel-Token': token },
      })
        .then((r) => r.json())
        .then((d) => {
          if (Array.isArray(d?.urls)) {
            for (const u of d.urls) {
              if (typeof u === 'string' && u) newTabHandlerRef.current(u);
            }
          }
        })
        .catch(() => {});
    };
    const t = window.setTimeout(drain, 150);
    window.addEventListener('focus', drain);
    return () => {
      window.clearTimeout(t);
      window.removeEventListener('focus', drain);
    };
  }, []);

  // Dismiss floating Media / Downloads popover when clicking anywhere else in the browser UI
  useEffect(() => {
    if (!mediaOpen && !downloadsOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (target?.closest('[data-popover-trigger="true"]')) return;
      if (mediaOpen) setMediaOpen(false);
      if (downloadsOpen) setDownloadsOpen(false);
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        if (glanceState?.open) {
          setGlanceState(null);
          weaselIpc.send({ domain: 'window', payload: { action: 'closeGlance' } });
        }
        if (mediaOpen) setMediaOpen(false);
        if (downloadsOpen) setDownloadsOpen(false);
      }
    };
    window.addEventListener('mousedown', onPointerDown);
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('mousedown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [mediaOpen, downloadsOpen, glanceState]);

  // Hydrate and load all restored tabs (including background tabs) in the native CEF engine on startup
  useEffect(() => {
    if (didHydrateSessionTabsRef.current) return;
    didHydrateSessionTabsRef.current = true;
    const initial = initialSessionRef.current;
    if (!initial || !initial.restored) return;
    const inactiveTabs = initial.tabs.filter((t) => t.id !== initial.activeTabId);
    const activeTabOnBoot = initial.tabs.find((t) => t.id === initial.activeTabId);
    for (const tab of inactiveTabs) {
      weaselIpc.send({
        domain: 'tab',
        payload: { action: 'create', tab_id: tab.id, url: tab.url, activate: false },
      });
    }
    if (activeTabOnBoot) {
      weaselIpc.send({
        domain: 'tab',
        payload: {
          action: 'create',
          tab_id: activeTabOnBoot.id,
          url: activeTabOnBoot.url,
          activate: true,
        },
      });
    }
  }, []);

  // Persist pinned tabs and full open tab session across restarts
  useEffect(() => {
    if (isIncognitoLaunch()) return;
    try {
      const pinned = tabs
        .filter((t) => t.pinned)
        .map((t) => ({ id: t.id, title: t.title, url: t.url }));
      window.localStorage.setItem(PINNED_TABS_KEY, JSON.stringify(pinned));

      const sessionPayload = JSON.stringify({
        version: 1,
        activeTabId,
        activeWorkspace,
        tabs: tabs.map((t) => {
          const fullHistory =
            Array.isArray(t.history) && t.history.length > 0 ? t.history : [t.url];
          const trimStart = Math.max(0, fullHistory.length - 30);
          const trimmedHistory = fullHistory.slice(trimStart);
          const adjustedIdx = Math.min(
            Math.max(0, (t.historyIndex ?? fullHistory.length - 1) - trimStart),
            trimmedHistory.length - 1
          );
          return {
            id: t.id,
            workspace: t.workspace,
            title: t.title,
            url: t.url,
            pinned: Boolean(t.pinned),
            history: trimmedHistory,
            historyIndex: adjustedIdx,
          };
        }),
      });
      if (sessionPayload !== lastSavedSessionJsonRef.current) {
        lastSavedSessionJsonRef.current = sessionPayload;
        window.localStorage.setItem(SESSION_TABS_KEY, sessionPayload);
      }
    } catch {
      // Ignore storage errors
    }
  }, [tabs, activeTabId, activeWorkspace]);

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

  // Global Ctrl+ / Ctrl- / Ctrl+0 zoom for active web pages
  useEffect(() => {
    const onZoomKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey)) return;
      const isWeb =
        activeTab.url.startsWith('http://') ||
        activeTab.url.startsWith('https://') ||
        activeTab.url.startsWith('view-source:');
      if (!isWeb) return;
      if (e.key === '+' || e.key === '=' || e.code === 'NumpadAdd') {
        e.preventDefault();
        weaselIpc.send({ domain: 'tab', payload: { action: 'zoom', tab_id: activeTab.id, delta: 1 } });
      } else if (e.key === '-' || e.key === '_' || e.code === 'NumpadSubtract') {
        e.preventDefault();
        weaselIpc.send({ domain: 'tab', payload: { action: 'zoom', tab_id: activeTab.id, delta: -1 } });
      } else if (e.key === '0' || e.code === 'Numpad0') {
        e.preventDefault();
        weaselIpc.send({ domain: 'tab', payload: { action: 'zoom', tab_id: activeTab.id, delta: 0 } });
      }
    };
    window.addEventListener('keydown', onZoomKey);
    return () => window.removeEventListener('keydown', onZoomKey);
  }, [activeTab.id, activeTab.url]);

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

  // Re-check default browser status whenever window regains focus or tab becomes visible
  useEffect(() => {
    const recheckDefaultBrowser = () => {
      weaselIpc.send({ domain: 'settings', payload: { action: 'checkDefaultBrowser' } });
    };
    const handleVisibility = () => {
      if (document.visibilityState === 'visible') recheckDefaultBrowser();
    };
    window.addEventListener('focus', recheckDefaultBrowser);
    document.addEventListener('visibilitychange', handleVisibility);
    return () => {
      window.removeEventListener('focus', recheckDefaultBrowser);
      document.removeEventListener('visibilitychange', handleVisibility);
    };
  }, []);

  // Listen to live host events from Electron (shield logs, context-menu new tab, extensions)
  useEffect(() => {
    weaselIpc.send({ domain: 'extension', payload: { action: 'list' } });
    weaselIpc.send({ domain: 'settings', payload: { action: 'checkDefaultBrowser' } });
    weaselIpc.send({ domain: 'settings', payload: { action: 'getNotificationPermissions' } });
    return weaselIpc.onUiEvent((ev) => {
      if (!ev) return;
      if (ev.type === 'shield-blocked' && ev.entry) {
        setBlockedLogsByTab((prev) => {
          const existing = prev[ev.tabId] ?? [];
          const next = [ev.entry, ...existing].slice(0, 100);
          return { ...prev, [ev.tabId]: next };
        });
      } else if (ev.type === 'open-url-new-tab' && ev.url) {
        newTabHandlerRef.current(ev.url);
      } else if ((ev as { type?: string }).type === 'window-state') {
        const nextMax = Boolean((ev as { isMaximized?: boolean }).isMaximized);
        setWindowState((s) => (s.isMaximized === nextMax ? s : { ...s, isMaximized: nextMax }));
      } else if ((ev as { type?: string }).type === 'glance-state') {
        const g = ev as {
          open?: boolean;
          url?: string;
          rect?: { x: number; y: number; width: number; height: number };
        };
        if (g.open && g.url && g.rect) {
          setGlanceState({ open: true, url: g.url, rect: g.rect });
        } else {
          setGlanceState(null);
        }
      } else if ((ev as { type?: string }).type === 'page-context') {
        const ctx = ev as { title?: string; url?: string; text?: string };
        setAiPageContext({
          title: ctx.title || '',
          url: ctx.url || '',
          text: ctx.text || '',
        });
      } else if ((ev as { type?: string }).type === 'check-pending-open') {
        const token = (window as unknown as { __WEASEL_IPC_TOKEN__?: string }).__WEASEL_IPC_TOKEN__ || '';
        void fetch('/api/pending-open', {
          cache: 'no-store',
          headers: { 'X-Weasel-Token': token },
        })
          .then((r) => r.json())
          .then((d) => {
            if (Array.isArray(d?.urls)) {
              for (const u of d.urls) {
                if (typeof u === 'string' && u) newTabHandlerRef.current(u);
              }
            }
          })
          .catch(() => {});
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
        setDefaultBrowserChecked(true);
      } else if (ev.type === 'notification-permissions-data' && Array.isArray(ev.sites)) {
        setNotificationPermissions(ev.sites);
      } else if (ev.type === 'play-notification-sound') {
        playSoftWeaselChime();
      } else if (ev.type === 'hid-chooser-open') {
        setHidChooserRequest(ev);
      } else if (ev.type === 'tab-loading-state') {
        setTabs((prev) =>
          prev.map((tab) =>
            tab.id === ev.tabId
              ? {
                  ...tab,
                  isLoading: ev.isLoading,
                  loadProgress: ev.isLoading ? 65 : 100,
                  canGoBack: typeof ev.canGoBack === 'boolean' ? ev.canGoBack : tab.canGoBack,
                  canGoForward: typeof ev.canGoForward === 'boolean' ? ev.canGoForward : tab.canGoForward,
                }
              : tab
          )
        );
      } else if (ev.type === 'update-status' && ev.status) {
        if (checkUpdatesTimerRef.current !== null) {
          window.clearTimeout(checkUpdatesTimerRef.current);
          checkUpdatesTimerRef.current = null;
        }
        setCheckingUpdates(false);
        setUpdateStatus(ev.status);
      } else if (ev.type === 'update-progress' && ev.progress) {
        setUpdateProgress(ev.progress);
      } else if (ev.type === 'update-install-result') {
        setUpdateProgress(null);
      } else if (ev.type === 'hardware-devices-data' && Array.isArray(ev.devices)) {
        setHardwareDevices(ev.devices);
      } else if (ev.type === 'site-ssl-info' && ev.cert) {
        setSiteSslModalCert(ev.cert);
      } else if (ev.type === 'extension-popup-open' && ev.popupUrl) {
        setExtensionPopup({ extensionId: ev.extensionId, popupUrl: ev.popupUrl });
      } else if (ev.type === 'backup-result') {
        setBackupMessage(
          ev.ok ? t('backupCompleted') : ev.error || t('backupCanceled')
        );
      }
    });
  }, []);

  // Automatically record real web page visits (link clicks, in-page navigation, title updates)
  useEffect(() => {
    return weaselIpc.onHistoryVisit((record) => {
      if (!record?.url) return;
      const isViewSource = record.url.startsWith('view-source:');
      if (!isViewSource && !record.url.startsWith('http://') && !record.url.startsWith('https://')) {
        return;
      }
      if (!isViewSource) {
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
      }
      setTabs((prev) =>
        prev.map((t) => {
          if (t.id !== record.tabId) return t;
          if (
            !t.url.startsWith('http://') &&
            !t.url.startsWith('https://') &&
            !t.url.startsWith('view-source:')
          ) {
            return t;
          }
          return {
            ...t,
            url: record.url,
            title: record.title || t.title,
            isSecure:
              record.url.startsWith('https://') ||
              record.url.startsWith('view-source:https://') ||
              record.url.startsWith('view-source:file://'),
          };
        })
      );
    });
  }, [addHistoryEntry, recordVisit]);

  // Listen to live downloads streamed from Electron `will-download` (`downloads-updated`)
  useEffect(() => {
    return weaselIpc.onDownloadsUpdated((list) => {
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
    return weaselIpc.onWebStoreDetected((info) => {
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
      const result = await weaselIpc.installCrxExtension(cleaned);
      if (result.ok) {
        setCrxStatus({
          type: 'success',
          message: `"${result.name || result.id}" eklentisi Weasel'a kuruldu (v${result.version || '1.0'}).`,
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

    let rafId: number | null = null;
    let lastKey = '';

    const flushRect = () => {
      rafId = null;
      const rect = el.getBoundingClientRect();
      const x = Math.round(rect.left);
      const y = Math.round(rect.top);
      const width = Math.round(rect.width);
      const height = Math.round(rect.height);
      const key = `${x},${y},${width},${height}`;
      if (key === lastKey) return;
      lastKey = key;

      weaselIpc.send({
        domain: 'window',
        payload: {
          action: 'resizeViewport',
          rect: { x, y, width, height },
        },
      });
    };

    const scheduleRect = () => {
      if (rafId !== null) window.cancelAnimationFrame(rafId);
      rafId = window.requestAnimationFrame(flushRect);
    };

    flushRect();
    const observer = new ResizeObserver(scheduleRect);
    observer.observe(el);
    window.addEventListener('resize', scheduleRect);
    return () => {
      if (rafId !== null) window.cancelAnimationFrame(rafId);
      observer.disconnect();
      window.removeEventListener('resize', scheduleRect);
    };
  }, [sidebarCollapsed]);

  // Transfer keyboard focus to UI overlay when any modal/panel is open (keep WebContentsView visible for external popovers)
  const prevOverlayFocusRef = useRef<boolean | null>(null);
  useEffect(() => {
    const anyOverlayOpen =
      commandPaletteOpen ||
      taskManagerOpen ||
      bookmarksOpen ||
      findOpen ||
      devicePickerOpen ||
      Boolean(siteSslModalCert) ||
      Boolean(extensionPopup) ||
      Boolean(permissionRequest) ||
      (!weaselIpc.usesExternalPopovers && (addressDropdownOpen || mediaOpen || downloadsOpen || Boolean(hidChooserRequest)));
    if (prevOverlayFocusRef.current === anyOverlayOpen) return;
    prevOverlayFocusRef.current = anyOverlayOpen;
    weaselIpc.send({
      domain: 'window',
      payload: { action: 'setOverlayFocus', focused: anyOverlayOpen },
    });
  }, [
    commandPaletteOpen,
    taskManagerOpen,
    addressDropdownOpen,
    bookmarksOpen,
    findOpen,
    devicePickerOpen,
    hidChooserRequest,
    siteSslModalCert,
    extensionPopup,
    permissionRequest,
    mediaOpen,
    downloadsOpen,
  ]);

  // Show floating transparent Media & Audio Engine overlay directly above WebContentsView without resizing/shifting the page
  const prevMediaOpenRef = useRef<boolean>(false);
  useEffect(() => {
    if (!mediaOpen && !prevMediaOpenRef.current) return;
    prevMediaOpenRef.current = mediaOpen;
    weaselIpc.send({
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
  const prevDownloadsOpenRef = useRef<boolean>(false);
  useEffect(() => {
    if (!downloadsOpen && !prevDownloadsOpenRef.current) return;
    prevDownloadsOpenRef.current = downloadsOpen;
    weaselIpc.send({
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
    window.addEventListener('weasel-media-popover-closed', onMediaClosed);
    window.addEventListener('weasel-downloads-popover-closed', onDownloadsClosed);
    return () => {
      window.removeEventListener('weasel-media-popover-closed', onMediaClosed);
      window.removeEventListener('weasel-downloads-popover-closed', onDownloadsClosed);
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
      weaselIpc.send({
        domain: 'tab',
        payload: { action: 'activate', tab_id: tabId, url: target?.url },
      });
    },
    [tabs]
  );

  const handleNewTab = useCallback(
    (initialUrl = 'weasel://newtab', workspaceOverride?: WorkspaceId) => {
      const normalized = normalizeNavigationInput(initialUrl, settings.searchEngine);
      const id = `tab-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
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
      weaselIpc.send({
        domain: 'tab',
        payload: { action: 'create', tab_id: id, url: normalized.url, activate: true },
      });
      if (normalized.url !== 'weasel://newtab') {
        if (!normalized.url.startsWith('view-source:')) {
          if (normalized.kind === 'search') {
            addHistoryEntry(normalized.rawQuery, normalized.rawQuery, 'search');
          } else if (normalized.kind === 'url') {
            addHistoryEntry(normalized.url, normalized.title, 'url');
            recordVisit(normalized.url, normalized.title);
          }
          weaselIpc.send({
            domain: 'history',
            payload: { action: 'recordVisit', url: normalized.url, title: normalized.title },
          });
        }
        triggerLoadingAnimation(id);
      }
    },
    [activeWorkspace, addHistoryEntry, recordVisit, settings.searchEngine, triggerLoadingAnimation]
  );

  useEffect(() => {
    newTabHandlerRef.current = handleNewTab;
  }, [handleNewTab]);

  const handleOpenInternalTab = useCallback(
    (targetUrl: 'weasel://settings' | 'weasel://history' | 'weasel://extensions', title: string) => {
      const legacyUrl = targetUrl.replace(/^weasel:\/\//, 'weasel://');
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
      weaselIpc.send({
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
        handleNewTab('weasel://newtab', ws);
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
    (tabId: string, forceRemove = false) => {
      const target = tabs.find((t) => t.id === tabId);
      weaselIpc.send({ domain: 'tab', payload: { action: 'close', tab_id: tabId } });
      setBlockedLogsByTab((prev) => {
        if (!(tabId in prev)) return prev;
        const copy = { ...prev };
        delete copy[tabId];
        return copy;
      });

      // Pinned tabs stay intact unless explicitly removed via their × button / middle-click
      if (target?.pinned && !forceRemove) {
        const regularTabs = tabs.filter((t) => !t.pinned);
        if (regularTabs.length === 0) {
          const freshTab = createFreshNewTab(activeWorkspace);
          setTabs([...tabs.map((t) => (t.id === tabId ? { ...t, lifecycle: 'sleeping' as const } : t)), freshTab]);
          setActiveTabId(freshTab.id);
          setActiveWorkspace(freshTab.workspace);
          weaselIpc.send({
            domain: 'tab',
            payload: { action: 'create', tab_id: freshTab.id, url: freshTab.url, activate: true },
          });
          weaselIpc.send({
            domain: 'tab',
            payload: { action: 'activate', tab_id: freshTab.id, url: freshTab.url },
          });
        } else {
          const fallback =
            regularTabs.find((t) => t.workspace === activeWorkspace) ?? regularTabs[0];
          const closingActive = tabId === activeTabId;
          setTabs((prev) =>
            prev.map((t) => {
              if (t.id === tabId) return { ...t, lifecycle: 'sleeping' as const };
              if (closingActive && t.id === fallback.id) return { ...t, lifecycle: 'active' as const };
              return t;
            })
          );
          if (closingActive) {
            setActiveTabId(fallback.id);
            setActiveWorkspace(fallback.workspace);
            weaselIpc.send({
              domain: 'tab',
              payload: { action: 'activate', tab_id: fallback.id, url: fallback.url },
            });
          }
        }
        return;
      }

      const remaining = tabs.filter((t) => t.id !== tabId);
      const remainingRegular = remaining.filter((t) => !t.pinned);

      // Closing the last regular tab keeps ALL pinned tabs intact and creates 1 fresh "Yeni Sekme"
      if (remainingRegular.length === 0) {
        const freshTab = createFreshNewTab(activeWorkspace);
        setTabs([...remaining, freshTab]);
        setActiveTabId(freshTab.id);
        setActiveWorkspace(freshTab.workspace);
        weaselIpc.send({
          domain: 'tab',
          payload: { action: 'create', tab_id: freshTab.id, url: freshTab.url, activate: true },
        });
        weaselIpc.send({
          domain: 'tab',
          payload: { action: 'activate', tab_id: freshTab.id, url: freshTab.url },
        });
        return;
      }

      const idx = tabs.findIndex((t) => t.id === tabId);

      if (tabId === activeTabId) {
        const sameWsRegular = remainingRegular.filter((t) => t.workspace === activeWorkspace);
        const fallback =
          sameWsRegular[0] ?? remaining[Math.max(0, idx - 1)] ?? remainingRegular[0];
        setTabs(
          remaining.map((t) => (t.id === fallback.id ? { ...t, lifecycle: 'active' } : t))
        );
        setActiveTabId(fallback.id);
        setActiveWorkspace(fallback.workspace);
        weaselIpc.send({
          domain: 'tab',
          payload: { action: 'activate', tab_id: fallback.id, url: fallback.url },
        });
      } else {
        setTabs(remaining);
      }
    },
    [tabs, activeTabId, activeWorkspace]
  );

  const handleReorderWorkspaceTabs = useCallback(
    (reorderedWsTabs: BrowserTab[]) => {
      setTabs((prev) => {
        const others = prev.filter((t) => t.workspace !== activeWorkspace);
        const next = [...others, ...reorderedWsTabs];
        weaselIpc.send({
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

      weaselIpc.send({
        domain: 'tab',
        payload: { action: 'navigate', tab_id: targetId, url },
      });
      if (!url.startsWith('weasel://')) {
        setBlockedLogsByTab((prev) => ({ ...prev, [targetId]: [] }));
        if (kind === 'search') {
          addHistoryEntry(rawQuery, rawQuery, 'search');
        } else if (kind === 'url') {
          addHistoryEntry(url, title, 'url');
          recordVisit(url, title);
        }
        weaselIpc.send({
          domain: 'history',
          payload: { action: 'recordVisit', url, title },
        });
      }
      triggerLoadingAnimation(targetId);
    },
    [activeTab.id, addHistoryEntry, recordVisit, settings.searchEngine, triggerLoadingAnimation]
  );

  const handleBack = useCallback(() => {
    const isWeb =
      activeTab.url.startsWith('http://') ||
      activeTab.url.startsWith('https://') ||
      activeTab.url.startsWith('view-source:');
    if (isWeb && activeTab.canGoBack) {
      weaselIpc.send({ domain: 'tab', payload: { action: 'goBack', tab_id: activeTab.id } });
      triggerLoadingAnimation(activeTab.id);
      return;
    }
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
    weaselIpc.send({
      domain: 'tab',
      payload: { action: 'navigate', tab_id: activeTab.id, url: prevUrl },
    });
    triggerLoadingAnimation(activeTab.id);
  }, [activeTab, triggerLoadingAnimation]);

  const handleForward = useCallback(() => {
    const isWeb =
      activeTab.url.startsWith('http://') ||
      activeTab.url.startsWith('https://') ||
      activeTab.url.startsWith('view-source:');
    if (isWeb && activeTab.canGoForward) {
      weaselIpc.send({ domain: 'tab', payload: { action: 'goForward', tab_id: activeTab.id } });
      triggerLoadingAnimation(activeTab.id);
      return;
    }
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
    weaselIpc.send({
      domain: 'tab',
      payload: { action: 'navigate', tab_id: activeTab.id, url: nextUrl },
    });
    triggerLoadingAnimation(activeTab.id);
  }, [activeTab, triggerLoadingAnimation]);

  const handleReload = useCallback(() => {
    weaselIpc.send({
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
        weaselIpc.send({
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
    weaselIpc.send({ domain: 'tab', payload: { action: 'sleepInactive' } });
  }, [activeTabId]);

  const handleToggleShield = useCallback(() => {
    if (activeSiteHost) {
      setDisabledShieldSites((prev) => {
        const currentlyEnabled = shieldEnabled && !prev[activeSiteHost];
        const nextEnabled = !currentlyEnabled;
        if (nextEnabled && !shieldEnabled) {
          setShieldEnabled(true);
          weaselIpc.send({ domain: 'shield', payload: { action: 'setEnabled', enabled: true } });
        }
        weaselIpc.send({
          domain: 'shield',
          payload: { action: 'setSiteEnabled', site: activeSiteHost, enabled: nextEnabled },
        });
        return { ...prev, [activeSiteHost]: !nextEnabled };
      });
      return;
    }

    setShieldEnabled((prev) => {
      const next = !prev;
      weaselIpc.send({ domain: 'shield', payload: { action: 'setEnabled', enabled: next } });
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
        weaselIpc.send({ domain: 'tab', payload: { action: 'stopFinding', tab_id: activeTab.id } });
        return;
      }
      weaselIpc.send({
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
      weaselIpc.send({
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
        weaselIpc.send({
          domain: 'tab',
          payload: { action: 'openDevTools', tab_id: activeTab.id },
        });
        return;
      }

      if (e.shiftKey && e.key === 'Escape') {
        e.preventDefault();
        setTaskManagerOpen((open) => !open);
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
      } else if (key === 'n') {
        e.preventDefault();
        weaselIpc.send({
          domain: 'window',
          payload: { action: 'newWindow', incognito: e.shiftKey },
        });
      } else if (key === 'b') {
        e.preventDefault();
        setSidebarCollapsed((c) => !c);
      } else if (key === 'f') {
        const isViewer =
          activeTab.url.startsWith('weasel://pdf') ||
          activeTab.url.startsWith('weasel://docx') ||
          activeTab.url.startsWith('weasel://file');
        if (!isViewer) {
          e.preventDefault();
          setFindOpen(true);
        }
      } else if (key === 'p') {
        e.preventDefault();
        if (
          activeTab.url.startsWith('http://') ||
          activeTab.url.startsWith('https://') ||
          activeTab.url.startsWith('view-source:')
        ) {
          weaselIpc.send({ domain: 'tab', payload: { action: 'print', tab_id: activeTab.id } });
        } else {
          window.print();
        }
      } else if (key === 'u' && !e.shiftKey && !e.altKey) {
        if (activeTab.url.startsWith('http://') || activeTab.url.startsWith('https://')) {
          e.preventDefault();
          handleNewTab(`view-source:${activeTab.url}`);
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    const onOpenTm = () => setTaskManagerOpen(true);
    const onBookmarksImported = (ev: Event) => {
      const items = (ev as CustomEvent<Array<{ title: string; url: string; folder?: string }>>).detail;
      if (!Array.isArray(items) || items.length === 0) return;
      for (const item of items) {
        if (item.url && (item.url.startsWith('http://') || item.url.startsWith('https://'))) {
          handleSaveBookmark(item.url, item.title || item.url, 'Genel');
        }
      }
    };
    window.addEventListener('weasel-open-task-manager', onOpenTm);
    window.addEventListener('weasel-bookmarks-imported', onBookmarksImported);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('weasel-open-task-manager', onOpenTm);
      window.removeEventListener('weasel-bookmarks-imported', onBookmarksImported);
    };
  }, [activeTab.id, activeTab.url, handleNewTab, handleSaveBookmark]);

  // Sync persisted paused shield hosts to CEF on mount
  useEffect(() => {
    for (const host of pausedShieldHosts) {
      weaselIpc.send({
        domain: 'shield',
        payload: { action: 'setSiteEnabled', site: `https://${host}`, enabled: false },
      });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Re-apply Force Dark Mode when active tab finishes loading on a Force-Dark host
  const activeHost = useMemo(() => {
    try {
      const u = new URL(activeTab.url);
      return u.hostname.replace(/^www\./, '').toLowerCase();
    } catch {
      return '';
    }
  }, [activeTab.url]);

  useEffect(() => {
    if (!activeHost || activeTab.isLoading) return;
    if (forceDarkHosts.includes(activeHost)) {
      weaselIpc.send({
        domain: 'tab',
        payload: { action: 'toggleForceDark', tab_id: activeTab.id, enabled: true },
      });
    }
  }, [activeHost, activeTab.id, activeTab.isLoading, forceDarkHosts]);

  const handleInstallUpdate = useCallback(() => {
    if (updateProgress) return;
    if (updateStatus?.downloadUrl && updateStatus?.assetName) {
      setUpdateProgress({
        percent: 0,
        stage: 'downloading',
        downloadedBytes: 0,
        totalBytes: 0,
        speedBytesPerSec: 0,
      });
      weaselIpc.send({
        domain: 'settings',
        payload: {
          action: 'installUpdate',
          download_url: updateStatus.downloadUrl,
          asset_name: updateStatus.assetName,
        },
      });
    } else if (updateStatus?.releaseUrl) {
      handleNewTab(updateStatus.releaseUrl);
    }
  }, [handleNewTab, updateProgress, updateStatus]);

  const handleDeviceScan = useCallback((kind: string) => {
    weaselIpc.send({ domain: 'device', payload: { action: 'scan', kind } });
  }, []);

  const isIncognitoWindow =
    typeof window !== 'undefined' &&
    new URLSearchParams(window.location.search).get('incognito') === '1';

  return (
    <div className="weasel-chrome-bg flex h-screen w-screen flex-col overflow-hidden text-[var(--v-text)]">
      {/* Top Window Titlebar / Drag Bar (Firefox-style grab handle + OS window controls) */}
      <header
        onMouseDown={(e) => {
          if (e.button !== 0) return;
          if ((e.target as HTMLElement).closest('.weasel-no-drag')) return;
          weaselIpc.send({ domain: 'window', payload: { action: 'startDrag' } });
        }}
        onDoubleClick={(e) => {
          if ((e.target as HTMLElement).closest('.weasel-no-drag')) return;
          setWindowState((s) => ({ ...s, isMaximized: !s.isMaximized }));
          weaselIpc.send({ domain: 'window', payload: { action: 'toggleMaximize' } });
        }}
        className="weasel-drag-region group relative z-30 flex h-[38px] w-full shrink-0 select-none items-center justify-between border-b border-white/[0.06] bg-[var(--v-surface)]/45 px-2 backdrop-blur-md transition-colors duration-300"
      >
        {/* Left: Sidebar Toggle, New Window Button & Brand (brand itself remains draggable) */}
        <div className="flex shrink-0 items-center gap-1.5">
          <div className="weasel-no-drag flex items-center gap-1">
            <button
              type="button"
              onClick={() => {
                const next = !sidebarCollapsed;
                setSidebarCollapsed(next);
                updateSettings({ compactSidebar: next });
              }}
              title={t('toggleSidebar')}
              aria-label={t('toggleSidebar')}
              className="flex h-7 w-7 items-center justify-center rounded-md text-[var(--v-muted)] transition-colors hover:bg-white/[0.09] hover:text-[var(--v-text)]"
            >
              <PanelLeft className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={() => {
                weaselIpc.send({
                  domain: 'window',
                  payload: { action: 'newWindow', incognito: false },
                });
              }}
              title={`${t('newWindowBtn')} (Ctrl+N)`}
              aria-label={t('newWindowBtn')}
              className="flex h-7 w-7 items-center justify-center rounded-md text-[var(--v-muted)] transition-colors hover:bg-white/[0.09] hover:text-[var(--v-text)]"
            >
              <AppWindow className="h-3.5 w-3.5" />
            </button>
          </div>

          <div className="pointer-events-none ml-1 flex items-center gap-1.5">
            <WeaselLogo size={16} />
            <span className="font-serif text-[11px] font-semibold tracking-[0.26em] text-[var(--v-text)]/85">
              WEASEL
            </span>
            {isIncognitoWindow && (
              <span className="rounded bg-purple-500/20 px-1.5 py-0.5 text-[10px] font-medium text-purple-300">
                {t('incognitoWindowBtn')}
              </span>
            )}
          </div>
        </div>

        {/* Center: Wide Draggable Titlebar Area (grab anywhere to move/snap window) */}
        <div className="pointer-events-none mx-3 flex min-w-0 flex-1 items-center justify-center gap-2">
          <span className="h-1 w-6 rounded-full bg-white/[0.14] transition-colors group-hover:bg-white/[0.26]" />
          <span className="max-w-[420px] truncate text-xs font-medium text-[var(--v-muted)]">
            {activeTab?.url === 'weasel://settings'
              ? t('settings')
              : activeTab?.url === 'weasel://history'
                ? t('history')
                : activeTab?.url === 'weasel://extensions'
                  ? t('extensions')
                  : activeTab?.url === 'weasel://newtab'
                    ? t('newTab')
                    : activeTab?.url === 'weasel://about'
                      ? t('aboutTitle')
                      : activeTab?.title || 'Weasel Browser'}
          </span>
          <span className="h-1 w-6 rounded-full bg-white/[0.14] transition-colors group-hover:bg-white/[0.26]" />
        </div>

        {/* Right: Weasel AI Toggle + Minimize, Maximize/Restore & Close Controls */}
        <div className="weasel-no-drag flex shrink-0 items-center gap-1">
          <button
            type="button"
            onClick={() => setAiOpen((v) => !v)}
            title={t('aiToggleTooltip')}
            aria-label="Weasel AI"
            className={`mr-1 inline-flex h-7 items-center gap-1.5 rounded-md px-2 text-[11px] font-medium transition-colors ${
              aiOpen
                ? 'weasel-accent-gradient shadow-sm'
                : 'text-[var(--v-muted)] hover:bg-white/[0.10] hover:text-[var(--v-text)]'
            }`}
          >
            <Sparkles className="h-3.5 w-3.5" />
            <span>AI</span>
          </button>

          <button
            type="button"
            onClick={() => {
              setWindowState((s) => ({ ...s, isMinimized: true }));
              weaselIpc.send({ domain: 'window', payload: { action: 'minimize' } });
            }}
            title={t('minimize')}
            aria-label={t('minimize')}
            className="flex h-7 w-8 items-center justify-center rounded-md text-[var(--v-muted)] transition-colors hover:bg-white/[0.10] hover:text-[var(--v-text)]"
          >
            <Minus className="h-3.5 w-3.5" />
          </button>

          <button
            type="button"
            onClick={() => {
              setWindowState((s) => ({ ...s, isMaximized: !s.isMaximized }));
              weaselIpc.send({ domain: 'window', payload: { action: 'toggleMaximize' } });
            }}
            title={windowState.isMaximized ? t('restore') : t('maximize')}
            aria-label={windowState.isMaximized ? t('restore') : t('maximize')}
            className="flex h-7 w-8 items-center justify-center rounded-md text-[var(--v-muted)] transition-colors hover:bg-white/[0.10] hover:text-[var(--v-text)]"
          >
            {windowState.isMaximized ? (
              <Copy className="h-3 w-3" />
            ) : (
              <Square className="h-3 w-3" />
            )}
          </button>

          <button
            type="button"
            onClick={() => {
              weaselIpc.send({ domain: 'window', payload: { action: 'close' } });
            }}
            title={t('close')}
            aria-label={t('close')}
            className="flex h-7 w-8 items-center justify-center rounded-md text-[var(--v-muted)] transition-colors hover:bg-[#E81123] hover:text-white"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </header>

      {/* Floating Workspace Frame */}
      <div
        className={`flex flex-1 min-h-0 overflow-hidden ${
          settings.floatingFramePadding ? 'gap-2 p-2' : 'gap-0 p-0'
        }`}
      >
        <WeaselSidebar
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
          showDefaultBrowserPrompt={defaultBrowserChecked && !isDefaultBrowser && !defaultBrowserDismissed}
          updateStatus={updateStatus}
          updateProgress={updateProgress}
          onInstallUpdate={handleInstallUpdate}
          onSetDefaultBrowser={() => {
            weaselIpc.send({ domain: 'settings', payload: { action: 'setDefaultBrowser' } });
          }}
          onDismissDefaultBrowser={() => {
            setDefaultBrowserDismissed(true);
            try {
              window.localStorage.setItem('weasel.defaultBrowserDismissed', '1');
            } catch {
              // Ignore
            }
          }}
          downloadsOpen={downloadsOpen}
          activeDownloadCount={downloads.filter((d) => d.status === 'inprogress').length}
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
          onStopLoad={() => {
            weaselIpc.send({ domain: 'tab', payload: { action: 'stop', tab_id: activeTab.id } });
            setTabs((prev) =>
              prev.map((tab) =>
                tab.id === activeTab.id ? { ...tab, isLoading: false, loadProgress: 100 } : tab
              )
            );
          }}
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
          onOpenHistory={() => handleOpenInternalTab('weasel://history', t('history'))}
          onOpenExtensions={() => {
            weaselIpc.send({ domain: 'extension', payload: { action: 'list' } });
            handleOpenInternalTab('weasel://extensions', t('extensions'));
          }}
          onOpenSettings={() => handleOpenInternalTab('weasel://settings', t('settings'))}
          onOpenGithub={() => {
            if (activeTab.url === 'weasel://newtab') {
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
            updateStatus={updateStatus}
            updateProgress={updateProgress}
            onInstallUpdate={handleInstallUpdate}
            onNavigate={handleNavigate}
            onStopLoad={() => {
              weaselIpc.send({ domain: 'tab', payload: { action: 'stop', tab_id: activeTab.id } });
              setTabs((prev) =>
                prev.map((tab) =>
                  tab.id === activeTab.id ? { ...tab, isLoading: false, loadProgress: 100 } : tab
                )
              );
            }}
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
            onCreateDesktopShortcut={() => {
              if (!activeTab.url.startsWith('http://') && !activeTab.url.startsWith('https://')) {
                return;
              }
              weaselIpc.send({
                domain: 'settings',
                payload: {
                  action: 'createDesktopShortcut',
                  url: activeTab.url,
                  title: activeTab.title || activeTab.url,
                },
              });
            }}
            onRemoveHistoryEntry={removeHistoryEntry}
            onOpenCommandPalette={() => setCommandPaletteOpen(true)}
            onInspectSsl={() => {
              weaselIpc.send({
                domain: 'settings',
                payload: { action: 'inspectSiteSsl', url: activeTab.url },
              });
            }}
            onDropdownOpenChange={setAddressDropdownOpen}
            siteShieldPaused={Boolean(activeHost && pausedShieldHosts.includes(activeHost))}
            onToggleSiteShield={() => {
              if (!activeHost) return;
              const currentlyPaused = pausedShieldHosts.includes(activeHost);
              const nextList = currentlyPaused
                ? pausedShieldHosts.filter((h) => h !== activeHost)
                : [...pausedShieldHosts, activeHost];
              setPausedShieldHosts(nextList);
              try {
                localStorage.setItem('weasel_paused_shield_hosts', JSON.stringify(nextList));
              } catch {}
              weaselIpc.send({
                domain: 'shield',
                payload: {
                  action: 'setSiteEnabled',
                  site: activeTab.url,
                  enabled: currentlyPaused,
                },
              });
              weaselIpc.send({
                domain: 'tab',
                payload: { action: 'reload', tab_id: activeTab.id, ignore_cache: false },
              });
            }}
            forceDarkEnabled={Boolean(activeHost && forceDarkHosts.includes(activeHost))}
            onToggleForceDark={() => {
              if (!activeHost) return;
              const currentlyEnabled = forceDarkHosts.includes(activeHost);
              const nextEnabled = !currentlyEnabled;
              const nextList = nextEnabled
                ? [...forceDarkHosts, activeHost]
                : forceDarkHosts.filter((h) => h !== activeHost);
              setForceDarkHosts(nextList);
              try {
                localStorage.setItem('weasel_force_dark_hosts', JSON.stringify(nextList));
              } catch {}
              weaselIpc.send({
                domain: 'tab',
                payload: { action: 'toggleForceDark', tab_id: activeTab.id, enabled: nextEnabled },
              });
            }}
            onToggleReaderMode={() => {
              weaselIpc.send({
                domain: 'tab',
                payload: { action: 'toggleReaderMode', tab_id: activeTab.id },
              });
            }}
            onTogglePip={() => {
              weaselIpc.send({
                domain: 'media',
                payload: { action: 'togglePip', tab_id: activeTab.id },
              });
            }}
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
              weaselIpc.send({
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
              weaselIpc.send({ domain: 'settings', payload: { action: 'setDefaultBrowser' } });
            }}
            onImportCookies={() => {
              weaselIpc.send({ domain: 'settings', payload: { action: 'importCookies' } });
            }}
            onRequestNotificationPermissions={() => {
              weaselIpc.send({
                domain: 'settings',
                payload: { action: 'getNotificationPermissions' },
              });
            }}
            onSetNotificationPermission={(origin, permission) => {
              weaselIpc.send({
                domain: 'settings',
                payload: { action: 'setNotificationPermission', origin, permission },
              });
            }}
            onRemoveNotificationPermission={(origin) => {
              weaselIpc.send({
                domain: 'settings',
                payload: { action: 'removeNotificationPermission', origin },
              });
            }}
            onTestNotification={() => {
              playSoftWeaselChime(true);
              weaselIpc.send({ domain: 'settings', payload: { action: 'testNotification' } });
            }}
            onInstallCrx={handleInstallCrx}
            onOpenChromeWebStore={() => handleNewTab('https://chromewebstore.google.com')}
            onUpdateSettings={updateSettings}
            onRequestCertificates={() => {
              weaselIpc.send({ domain: 'settings', payload: { action: 'getCertificates' } });
            }}
            onClearBrowsingData={() => {
              clearHistory();
              weaselIpc.send({ domain: 'settings', payload: { action: 'clearBrowsingData' } });
              if (!weaselIpc.isNativeHost) {
                setBrowsingDataClearedAt(Date.now());
              }
            }}
            onOpenUserDataFolder={() => {
              weaselIpc.send({ domain: 'settings', payload: { action: 'openUserDataFolder' } });
            }}
            onOpenDeveloperGithub={() => handleNewTab('https://github.com/keqingexe')}
            onOpenDeveloperInstagram={() =>
              handleNewTab('https://www.instagram.com/kaiser.der_nacht/')
            }
            updateStatus={updateStatus}
            updateProgress={updateProgress}
            isCheckingUpdates={checkingUpdates}
            backupMessage={backupMessage}
            onExportBackup={(passphrase) => {
              setBackupMessage(null);
              weaselIpc.send({
                domain: 'settings',
                payload: { action: 'exportBackup', passphrase },
              });
            }}
            onImportBackup={(passphrase) => {
              setBackupMessage(null);
              weaselIpc.send({
                domain: 'settings',
                payload: { action: 'importBackup', passphrase },
              });
            }}
            onOpenDevicePicker={() => setDevicePickerOpen(true)}
            onCheckUpdates={() => {
              setCheckingUpdates(true);
              if (checkUpdatesTimerRef.current !== null) {
                window.clearTimeout(checkUpdatesTimerRef.current);
              }
              checkUpdatesTimerRef.current = window.setTimeout(() => {
                setCheckingUpdates(false);
                checkUpdatesTimerRef.current = null;
              }, 12000);
              weaselIpc.send({ domain: 'settings', payload: { action: 'checkUpdates' } });
            }}
            onInstallUpdate={handleInstallUpdate}
            onRemoveHistoryEntry={removeHistoryEntry}
            onClearHistory={clearHistory}
            onLoadUnpackedExtension={() => {
              setExtensionError(null);
              weaselIpc.send({ domain: 'extension', payload: { action: 'loadUnpacked' } });
            }}
            onRemoveExtension={(extensionId) => {
              weaselIpc.removeCrxExtension(extensionId).catch(() => {});
            }}
            onOpenExtensionPopup={(extensionId) => {
              const found = installedExtensions.find((e) => e.id === extensionId);
              if (found?.popupUrl) {
                setExtensionPopup({ extensionId, popupUrl: found.popupUrl });
              }
              weaselIpc.send({
                domain: 'extension',
                payload: { action: 'openPopup', extension_id: extensionId },
              });
            }}
            onTogglePinSite={(id) => {
              togglePinSite(id);
              weaselIpc.send({
                domain: 'history',
                payload: { action: 'togglePinSite', site_id: id },
              });
            }}
            onRemoveSite={(id) => {
              removeSite(id);
              weaselIpc.send({
                domain: 'history',
                payload: { action: 'removeSite', site_id: id },
              });
            }}
          />
          </main>
        </div>

        <AiSidebar
          isOpen={aiOpen}
          activeTabId={activeTab.id}
          activeTabTitle={activeTab.title}
          activeTabUrl={activeTab.url}
          pageContext={aiPageContext}
          onClose={() => setAiOpen(false)}
        />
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
        isOpen={mediaOpen && !weaselIpc.usesExternalPopovers}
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
          weaselIpc.send({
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
          weaselIpc.send({
            domain: 'media',
            payload: { action: 'setAudioOnly', tab_id: activeTab.id, enabled: next },
          });
        }}
        onTogglePip={() => {
          weaselIpc.send({ domain: 'media', payload: { action: 'togglePip', tab_id: activeTab.id } });
        }}
        onTransport={(control) => {
          weaselIpc.send({
            domain: 'media',
            payload: { action: 'transport', tab_id: activeTab.id, control },
          });
        }}
      />

      <HidChooserPopover
        request={weaselIpc.usesExternalPopovers ? null : hidChooserRequest}
        onSelect={(requestId, deviceId) => {
          setHidChooserRequest(null);
          weaselIpc.send({
            domain: 'device',
            payload: { action: 'select', request_id: requestId, device_id: deviceId },
          });
        }}
        onCancel={(requestId) => {
          setHidChooserRequest(null);
          weaselIpc.send({
            domain: 'device',
            payload: { action: 'cancel', request_id: requestId },
          });
        }}
      />

      <DownloadPanel
        isOpen={downloadsOpen && !weaselIpc.usesExternalPopovers}
        downloads={downloads}
        onClose={() => setDownloadsOpen(false)}
        onTogglePause={(id) => {
          const cur = downloads.find((d) => d.id === id);
          const resuming = cur?.status === 'paused';
          setDownloads((prev) =>
            prev.map((d) =>
              d.id === id ? { ...d, status: resuming ? 'inprogress' : 'paused' } : d
            )
          );
          weaselIpc.send(
            resuming
              ? { domain: 'download', payload: { action: 'resume', download_id: id } }
              : { domain: 'download', payload: { action: 'pause', download_id: id } }
          );
        }}
        onCancel={(id) => {
          setDownloads((prev) =>
            prev.map((d) => (d.id === id ? { ...d, status: 'cancelled' } : d))
          );
          weaselIpc.send({ domain: 'download', payload: { action: 'cancel', download_id: id } });
        }}
        onRevealInFolder={(id) => {
          const target = downloads.find((d) => d.id === id);
          if (target?.savePath) {
            weaselIpc.showItemInFolder(target.savePath);
          } else {
            weaselIpc.send({
              domain: 'download',
              payload: { action: 'revealInFolder', download_id: id },
            });
          }
        }}
      />

      <PermissionBanner
        request={permissionRequest}
        onRespond={(requestId, allow, remember) => {
          weaselIpc.send({
            domain: 'permission',
            payload: { action: 'respond', request_id: requestId, allow, remember },
          });
          setPermissionRequest(null);
        }}
      />

      <DevicePickerModal
        isOpen={devicePickerOpen}
        devices={hardwareDevices}
        onClose={() => setDevicePickerOpen(false)}
        onScan={handleDeviceScan}
        onConnect={(dev) => {
          weaselIpc.send({
            domain: 'device',
            payload: { action: 'select', request_id: 'manual', device_id: dev.device_id },
          });
        }}
      />

      {/* Active Site SSL Certificate Popover (triggered by Address Bar Lock icon) */}
      {siteSslModalCert && (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
          <div
            onClick={() => setSiteSslModalCert(null)}
            className="fixed inset-0 bg-black/65 backdrop-blur-sm"
          />
          <div className="relative z-10 w-full max-w-md rounded-2xl border border-white/15 bg-[var(--v-surface)]/95 p-5 text-[var(--v-text)] shadow-2xl backdrop-blur-xl">
            <div className="flex items-center justify-between border-b border-white/10 pb-3">
              <div>
                <div className="text-sm font-semibold text-[#34D399]">
                  {siteSslModalCert.protocol} · {t('secureConnection')}
                </div>
                <div className="font-mono text-xs text-[var(--v-muted)]">
                  {siteSslModalCert.host}
                </div>
              </div>
              <button
                type="button"
                onClick={() => setSiteSslModalCert(null)}
                className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <div className="mt-3.5 space-y-2 text-xs">
              <div>
                <span className="text-[var(--v-muted)]">{t('certSubject')} </span>
                <span className="font-mono break-all">{siteSslModalCert.subject}</span>
              </div>
              <div>
                <span className="text-[var(--v-muted)]">{t('certIssuer')} </span>
                <span className="font-mono break-all">{siteSslModalCert.issuer}</span>
              </div>
              <div className="grid grid-cols-2 gap-2 pt-1">
                <div className="rounded-xl border border-white/10 bg-white/[0.04] p-2.5">
                  <div className="text-[10px] text-[var(--v-muted)]">{t('certValidFrom')}</div>
                  <div className="mt-0.5 font-mono text-[11px]">{siteSslModalCert.valid_from}</div>
                </div>
                <div className="rounded-xl border border-white/10 bg-white/[0.04] p-2.5">
                  <div className="text-[10px] text-[var(--v-muted)]">{t('certValidTo')}</div>
                  <div className="mt-0.5 font-mono text-[11px]">{siteSslModalCert.valid_to}</div>
                </div>
              </div>
              <div className="rounded-xl border border-white/10 bg-white/[0.04] p-2.5">
                <div className="text-[10px] text-[var(--v-muted)]">{t('certFingerprint')}</div>
                <div className="mt-0.5 break-all font-mono text-[10.5px] text-[var(--v-accent-to)]">
                  {siteSslModalCert.fingerprint256}
                </div>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Chrome Extension Popup Overlay (Dark Reader etc.) */}
      {extensionPopup && (
        <div className="fixed inset-0 z-50 flex items-start justify-end p-14">
          <div
            onClick={() => setExtensionPopup(null)}
            className="fixed inset-0 bg-black/40"
          />
          <div className="relative z-10 flex h-[540px] w-[390px] flex-col overflow-hidden rounded-2xl border border-white/15 bg-[var(--v-surface)]/95 shadow-2xl backdrop-blur-xl">
            <div className="flex items-center justify-between border-b border-white/10 px-3.5 py-2.5">
              <span className="font-mono text-[11px] text-[var(--v-muted)]">
                {t('extensionUiTitle')} · {extensionPopup.extensionId}
              </span>
              <button
                type="button"
                onClick={() => setExtensionPopup(null)}
                className="flex h-6 w-6 items-center justify-center rounded-md text-[var(--v-muted)] hover:bg-white/10 hover:text-[var(--v-text)]"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
            <iframe
              title="Extension Popup"
              sandbox="allow-scripts allow-forms allow-popups"
              src={
                extensionPopup.popupUrl.startsWith('/ext/') ||
                extensionPopup.popupUrl.startsWith('https://') ||
                extensionPopup.popupUrl.startsWith('http://127.0.0.1:')
                  ? extensionPopup.popupUrl
                  : 'about:blank'
              }
              className="h-full w-full flex-1 border-0 bg-[#131620]"
            />
          </div>
        </div>
      )}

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

      <TaskManagerModal
        isOpen={taskManagerOpen}
        tabs={tabs}
        activeTabId={activeTab.id}
        onClose={() => setTaskManagerOpen(false)}
        onSelectTab={handleSelectTab}
        onToggleMuteTab={handleToggleMuteTab}
        onSleepTab={(tabId) => {
          weaselIpc.send({
            domain: 'tab',
            payload: { action: 'sleep', tab_id: tabId, thumbnail_data_url: null },
          });
          setTabs((prev) =>
            prev.map((tab) => (tab.id === tabId ? { ...tab, lifecycle: 'sleeping' } : tab))
          );
        }}
        onWakeTab={(tabId) => {
          weaselIpc.send({ domain: 'tab', payload: { action: 'wake', tab_id: tabId } });
          setTabs((prev) =>
            prev.map((tab) => (tab.id === tabId ? { ...tab, lifecycle: 'background' } : tab))
          );
        }}
        onCloseTab={handleCloseTab}
        onSleepInactive={handleSleepInactiveTabs}
      />

      {/* Glance Floating Link Preview Overlay (Alt+Click or Context Menu) */}
      {glanceState?.open && (
        <div
          onClick={() => {
            setGlanceState(null);
            weaselIpc.send({ domain: 'window', payload: { action: 'closeGlance' } });
          }}
          className="fixed inset-0 z-40 bg-black/60 backdrop-blur-sm"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            style={{
              left: glanceState.rect.x,
              top: glanceState.rect.y,
              width: glanceState.rect.width,
              height: glanceState.rect.height,
            }}
            className="fixed flex flex-col overflow-hidden rounded-2xl border border-white/15 bg-[var(--v-surface)]/95 shadow-[0_24px_80px_rgba(0,0,0,0.65)]"
          >
            <div className="flex h-[46px] shrink-0 items-center justify-between gap-3 border-b border-white/10 bg-[var(--v-surface)] px-3.5">
              <div className="flex min-w-0 flex-1 items-center gap-2">
                <span className="inline-flex shrink-0 items-center gap-1 rounded-md bg-[var(--v-accent-soft)] px-2 py-0.5 text-[11px] font-semibold text-[var(--v-accent-solid)]">
                  <Eye className="h-3 w-3" />
                  Glance
                </span>
                {glanceState.url.startsWith('https://') && (
                  <Lock className="h-3 w-3 shrink-0 text-emerald-400" />
                )}
                <span className="truncate font-mono text-xs text-[var(--v-muted)]" title={glanceState.url}>
                  {glanceState.url}
                </span>
              </div>
              <div className="flex shrink-0 items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => {
                    setGlanceState(null);
                    weaselIpc.send({ domain: 'window', payload: { action: 'promoteGlanceToTab' } });
                  }}
                  className="inline-flex h-7 items-center gap-1.5 rounded-lg bg-white/[0.08] px-2.5 text-xs font-medium text-[var(--v-text)] transition-colors hover:bg-[var(--v-accent-solid)] hover:text-[var(--v-accent-contrast)]"
                >
                  <ExternalLink className="h-3.5 w-3.5" />
                  <span>Tam Sekmede Aç</span>
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setGlanceState(null);
                    weaselIpc.send({ domain: 'window', payload: { action: 'closeGlance' } });
                  }}
                  title="Kapat (Esc)"
                  aria-label="Glance kapat"
                  className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--v-muted)] transition-colors hover:bg-[#E81123] hover:text-white"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
            {/* Native CEF glance_view renders directly over this inner container */}
            <div className="flex-1 bg-[#0b0c10]" />
          </div>
        </div>
      )}
    </div>
  );
};
export default App;

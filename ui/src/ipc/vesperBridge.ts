/**
 * VesperBrowser Rust <-> UI IPC Bridge
 *
 * Mirrors `crates/vesper-ipc/src/lib.rs` (serde tagged JSON).
 * Dispatches to:
 *  1. `window.__VESPER_IPC__` when injected natively by CEF
 *  2. `/api/ipc` when served from the embedded `vesper-app` Rust binary
 *  3. Quiet dev-mode telemetry fallback in standalone Vite dev mode
 */

export interface ViewportRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type IpcCommand =
  | { domain: 'window'; payload: { action: 'minimize' } }
  | { domain: 'window'; payload: { action: 'toggleMaximize' } }
  | { domain: 'window'; payload: { action: 'close' } }
  | { domain: 'window'; payload: { action: 'startDrag' } }
  | { domain: 'window'; payload: { action: 'resizeViewport'; rect: ViewportRect } }
  | { domain: 'window'; payload: { action: 'setOverlayFocus'; focused: boolean } }
  | {
      domain: 'window';
      payload: {
        action: 'setMediaPopover';
        open: boolean;
        sidebarWidth: number;
        state: {
          tabId: string;
          title: string;
          volumePercent: number;
          bassBoost: boolean;
          audioOnly: boolean;
          isMuted: boolean;
          labels?: {
            title: string;
            playbackControl: string;
            volumeBooster: string;
            reset: string;
            bassBoost: string;
            audioOnly: string;
            pipWindow: string;
          };
        };
      };
    }
  | { domain: 'window'; payload: { action: 'closeMediaPopover' } }
  | {
      domain: 'window';
      payload: {
        action: 'setDownloadsPopover';
        open: boolean;
        sidebarWidth: number;
        labels?: {
          title: string;
          empty: string;
          completed: string;
          cancelled: string;
          paused: string;
        };
      };
    }
  | { domain: 'window'; payload: { action: 'closeDownloadsPopover' } }
  | { domain: 'tab'; payload: { action: 'create'; tab_id?: string; url: string; activate: boolean } }
  | { domain: 'tab'; payload: { action: 'close'; tab_id: string } }
  | { domain: 'tab'; payload: { action: 'activate'; tab_id: string; url?: string } }
  | { domain: 'tab'; payload: { action: 'navigate'; tab_id: string; url: string } }
  | { domain: 'tab'; payload: { action: 'goBack'; tab_id: string } }
  | { domain: 'tab'; payload: { action: 'goForward'; tab_id: string } }
  | { domain: 'tab'; payload: { action: 'reload'; tab_id: string; ignore_cache: boolean } }
  | {
      domain: 'tab';
      payload: { action: 'sleep'; tab_id: string; thumbnail_data_url?: string | null };
    }
  | { domain: 'tab'; payload: { action: 'wake'; tab_id: string } }
  | { domain: 'tab'; payload: { action: 'sleepInactive' } }
  | { domain: 'tab'; payload: { action: 'reorder'; tab_ids: string[] } }
  | {
      domain: 'tab';
      payload: {
        action: 'findInPage';
        tab_id: string;
        query: string;
        forward: boolean;
        match_case: boolean;
        find_next: boolean;
      };
    }
  | { domain: 'tab'; payload: { action: 'stopFinding'; tab_id: string } }
  | { domain: 'tab'; payload: { action: 'openDevTools'; tab_id: string } }
  | { domain: 'tab'; payload: { action: 'print'; tab_id: string } }
  | { domain: 'history'; payload: { action: 'recordVisit'; url: string; title: string } }
  | { domain: 'history'; payload: { action: 'togglePinSite'; site_id: string } }
  | { domain: 'history'; payload: { action: 'removeSite'; site_id: string } }
  | { domain: 'download'; payload: { action: 'start'; url: string; filename: string } }
  | { domain: 'download'; payload: { action: 'pause'; download_id: string } }
  | { domain: 'download'; payload: { action: 'resume'; download_id: string } }
  | { domain: 'download'; payload: { action: 'cancel'; download_id: string } }
  | { domain: 'download'; payload: { action: 'revealInFolder'; download_id: string } }
  | {
      domain: 'permission';
      payload: { action: 'respond'; request_id: string; allow: boolean; remember: boolean };
    }
  | { domain: 'shield'; payload: { action: 'setEnabled'; enabled: boolean } }
  | { domain: 'shield'; payload: { action: 'setSiteEnabled'; site: string; enabled: boolean } }
  | { domain: 'shield'; payload: { action: 'setHttpsUpgrade'; enabled: boolean } }
  | { domain: 'extension'; payload: { action: 'list' } }
  | { domain: 'extension'; payload: { action: 'loadUnpacked' } }
  | { domain: 'extension'; payload: { action: 'remove'; extension_id: string } }
  | { domain: 'extension'; payload: { action: 'openPopup'; extension_id: string } }
  | {
      domain: 'settings';
      payload: {
        action: 'apply';
        httpsOnly: boolean;
        webrtcProtection: boolean;
        blockThirdPartyCookies: boolean;
      };
    }
  | { domain: 'settings'; payload: { action: 'clearBrowsingData' } }
  | { domain: 'settings'; payload: { action: 'openUserDataFolder' } }
  | { domain: 'settings'; payload: { action: 'getCertificates' } }
  | { domain: 'settings'; payload: { action: 'checkDefaultBrowser' } }
  | { domain: 'settings'; payload: { action: 'setDefaultBrowser' } }
  | { domain: 'settings'; payload: { action: 'importCookies' } }
  | { domain: 'settings'; payload: { action: 'getNotificationPermissions' } }
  | {
      domain: 'settings';
      payload: {
        action: 'setNotificationPermission';
        origin: string;
        permission: 'granted' | 'denied';
      };
    }
  | { domain: 'settings'; payload: { action: 'removeNotificationPermission'; origin: string } }
  | { domain: 'settings'; payload: { action: 'testNotification' } }
  | {
      domain: 'media';
      payload: {
        action: 'setVolumeBoost';
        tab_id: string;
        gain_percent: number;
        bass_boost: boolean;
      };
    }
  | { domain: 'media'; payload: { action: 'setMuted'; tab_id: string; muted: boolean } }
  | { domain: 'media'; payload: { action: 'setAudioOnly'; tab_id: string; enabled: boolean } }
  | { domain: 'media'; payload: { action: 'togglePip'; tab_id: string } }
  | {
      domain: 'media';
      payload: { action: 'transport'; tab_id: string; control: 'playPause' | 'next' | 'previous' };
    }
  | {
      domain: 'media';
      payload: {
        action: 'updateMediaUsage';
        tab_id: string;
        is_audible: boolean;
        has_video: boolean;
        uses_capture_device: boolean;
      };
    };

export interface ShieldBlockedHostEvent {
  type: 'shield-blocked';
  tabId: string;
  entry: {
    url: string;
    domain: string;
    category: 'İzleyici' | 'Reklam' | 'Telemetri';
    timestamp: number;
  };
}

export interface OpenUrlNewTabHostEvent {
  type: 'open-url-new-tab';
  url: string;
}

export interface ExtensionsUpdatedHostEvent {
  type: 'extensions-updated';
  extensions: Array<{
    id: string;
    name: string;
    version: string;
    description: string;
    path: string;
    iconDataUrl: string | null;
    popupUrl: string | null;
  }>;
}

export interface ExtensionErrorHostEvent {
  type: 'extension-error';
  message: string;
}

export interface BrowsingDataClearedHostEvent {
  type: 'browsing-data-cleared';
  timestamp: number;
}

export interface CertificatesDataHostEvent {
  type: 'certificates-data';
  data: {
    totalRootCount: number;
    activeSite: {
      host: string;
      protocol: string;
      secure: boolean;
    } | null;
    rootCertificates: Array<{
      subject: string;
      issuer: string;
      validFrom: string;
      validTo: string;
      fingerprint256: string;
    }>;
  };
}

export interface HistoryVisitHostRecord {
  tabId: string;
  url: string;
  title: string;
  timestamp: number;
}

export interface WebStoreDetectionEvent {
  tabId: string;
  extensionId: string | null;
  url: string;
  title: string;
}

export interface CrxInstallResult {
  ok: boolean;
  id?: string;
  name?: string;
  version?: string;
  error?: string;
}

export interface DefaultBrowserStatusHostEvent {
  type: 'default-browser-status';
  isDefault: boolean;
  openedSettings?: boolean;
}

export interface CookiesImportedHostEvent {
  type: 'cookies-imported';
  imported: number;
  skipped: number;
  error?: string;
}

export interface NotificationPermissionEntry {
  origin: string;
  permission: 'granted' | 'denied';
  updatedAt: number;
}

export interface NotificationPermissionsDataHostEvent {
  type: 'notification-permissions-data';
  sites: NotificationPermissionEntry[];
}

export interface PlayNotificationSoundHostEvent {
  type: 'play-notification-sound';
}

export type UiHostEvent =
  | ShieldBlockedHostEvent
  | OpenUrlNewTabHostEvent
  | ExtensionsUpdatedHostEvent
  | ExtensionErrorHostEvent
  | BrowsingDataClearedHostEvent
  | CertificatesDataHostEvent
  | DefaultBrowserStatusHostEvent
  | CookiesImportedHostEvent
  | NotificationPermissionsDataHostEvent
  | PlayNotificationSoundHostEvent;

export interface HostDownloadRecord {
  id: string;
  filename: string;
  url: string;
  totalBytes: number;
  receivedBytes: number;
  savePath: string;
  speedBytesPerSec?: number;
  state: 'inprogress' | 'paused' | 'completed' | 'cancelled';
}

declare global {
  interface Window {
    __VESPER_IPC__?: {
      postMessage: (payload: string) => void;
      onUiEvent?: (listener: (event: UiHostEvent) => void) => () => void;
      onDownloadsUpdated?: (listener: (downloads: HostDownloadRecord[]) => void) => () => void;
      onHistoryVisit?: (listener: (record: HistoryVisitHostRecord) => void) => () => void;
      onWebStoreDetected?: (listener: (info: WebStoreDetectionEvent) => void) => () => void;
      installCrxExtension?: (input: string) => Promise<CrxInstallResult>;
      removeCrxExtension?: (extensionId: string) => Promise<{ ok: boolean; error?: string }>;
      getSystemLocale?: () => string;
      showItemInFolder?: (filePath: string) => void;
    };
  }
}

class VesperIpcBridge {
  public readonly isNativeHost: boolean;

  constructor() {
    this.isNativeHost = typeof window !== 'undefined' && Boolean(window.__VESPER_IPC__);
  }

  public onUiEvent(listener: (event: UiHostEvent) => void): () => void {
    if (typeof window === 'undefined' || !window.__VESPER_IPC__?.onUiEvent) {
      return () => {};
    }
    return window.__VESPER_IPC__.onUiEvent(listener);
  }

  public onDownloadsUpdated(listener: (downloads: HostDownloadRecord[]) => void): () => void {
    if (typeof window === 'undefined' || !window.__VESPER_IPC__?.onDownloadsUpdated) {
      return () => {};
    }
    return window.__VESPER_IPC__.onDownloadsUpdated(listener);
  }

  public onHistoryVisit(listener: (record: HistoryVisitHostRecord) => void): () => void {
    if (typeof window === 'undefined' || !window.__VESPER_IPC__?.onHistoryVisit) {
      return () => {};
    }
    return window.__VESPER_IPC__.onHistoryVisit(listener);
  }

  public onWebStoreDetected(listener: (info: WebStoreDetectionEvent) => void): () => void {
    if (typeof window === 'undefined' || !window.__VESPER_IPC__?.onWebStoreDetected) {
      return () => {};
    }
    return window.__VESPER_IPC__.onWebStoreDetected(listener);
  }

  public async installCrxExtension(input: string): Promise<CrxInstallResult> {
    if (typeof window !== 'undefined' && window.__VESPER_IPC__?.installCrxExtension) {
      return window.__VESPER_IPC__.installCrxExtension(input);
    }
    try {
      const res = await fetch('/api/ipc', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          domain: 'extension',
          payload: { action: 'installFromStore', store_id: input, name: input },
        }),
      });
      const json = await res.json();
      return {
        ok: Boolean(json?.ok),
        id: input,
        name: input,
        error: json?.ok ? undefined : json?.error || 'Eklenti kurulamadı.',
      };
    } catch {
      return {
        ok: false,
        error: 'Eklenti kurulumu yalnızca Vellum Rust/CEF masaüstü çekirdeğinde desteklenir.',
      };
    }
  }

  public async removeCrxExtension(extensionId: string): Promise<{ ok: boolean; error?: string }> {
    if (typeof window !== 'undefined' && window.__VESPER_IPC__?.removeCrxExtension) {
      return window.__VESPER_IPC__.removeCrxExtension(extensionId);
    }
    this.send({ domain: 'extension', payload: { action: 'remove', extension_id: extensionId } });
    return { ok: true };
  }

  public getSystemLocale(): string {
    if (typeof window !== 'undefined' && window.__VESPER_IPC__?.getSystemLocale) {
      try {
        const locale = window.__VESPER_IPC__.getSystemLocale();
        if (typeof locale === 'string' && locale.trim()) return locale;
      } catch {
        // Fallback to navigator.language
      }
    }
    if (typeof navigator !== 'undefined' && navigator.language) {
      return navigator.language;
    }
    return 'en';
  }

  public showItemInFolder(filePath: string): void {
    if (typeof window === 'undefined' || !filePath) return;
    if (window.__VESPER_IPC__?.showItemInFolder) {
      window.__VESPER_IPC__.showItemInFolder(filePath);
      return;
    }
    this.send({ domain: 'download', payload: { action: 'revealInFolder', download_id: filePath } });
  }

  public send(command: IpcCommand): void {
    if (typeof window === 'undefined') return;

    if (window.__VESPER_IPC__) {
      window.__VESPER_IPC__.postMessage(JSON.stringify(command));
      return;
    }

    // Forward directly to the embedded Rust/CEF `vesper-app` JSON-RPC IPC endpoint
    if (!import.meta.env.DEV) {
      fetch('/api/ipc', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(command),
      }).catch(() => {
        // Ignore offline/embedded transport errors
      });
      return;
    }

    console.debug('[VesperIPC]', command);
  }
}

export const vesperIpc = new VesperIpcBridge();

/**
 * Weasel Browser Rust/CEF <-> React UI IPC Bridge
 *
 * Mirrors `crates/weasel-ipc/src/lib.rs` (serde tagged JSON).
 * Dispatches to:
 *  1. `window.__WEASEL_IPC__` injected natively by `weasel-app` (Rust + CEF host)
 *  2. `/api/ipc` served by the embedded `weasel-app` Rust binary
 *  3. Quiet dev-mode fallback in standalone Vite dev mode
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
        action: 'setOmniboxPopover';
        open: boolean;
        x?: number;
        y?: number;
        width?: number;
        height?: number;
        selectedIndex?: number;
        suggestions?: Array<{
          key: string;
          kind: 'topsite' | 'url' | 'search';
          title: string;
          value: string;
          displayUrl?: string;
          visitCount?: number;
          historyId?: string;
        }>;
      };
    }
  | { domain: 'window'; payload: { action: 'omniboxPopoverSelect'; value: string } }
  | { domain: 'window'; payload: { action: 'omniboxPopoverRemoveHistory'; id: string } }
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
  | { domain: 'window'; payload: { action: 'closePasswordPopover' } }
  | { domain: 'window'; payload: { action: 'newWindow'; incognito: boolean } }
  | { domain: 'window'; payload: { action: 'openGlance'; url: string } }
  | { domain: 'window'; payload: { action: 'closeGlance' } }
  | { domain: 'window'; payload: { action: 'promoteGlanceToTab' } }
  | { domain: 'settings'; payload: { action: 'checkWidevine' } }
  | { domain: 'settings'; payload: { action: 'installWidevine' } }
  | { domain: 'settings'; payload: { action: 'downloadWidevine' } }
  | { domain: 'password'; payload: { action: 'list' } }
  | { domain: 'password'; payload: { action: 'save'; origin: string; username: string; password: string } }
  | { domain: 'password'; payload: { action: 'delete'; id: string } }
  | { domain: 'password'; payload: { action: 'fill'; tab_id: string; username: string; password: string } }
  | { domain: 'tab'; payload: { action: 'create'; tab_id?: string; url: string; activate: boolean } }
  | { domain: 'tab'; payload: { action: 'close'; tab_id: string } }
  | { domain: 'tab'; payload: { action: 'activate'; tab_id: string; url?: string } }
  | { domain: 'tab'; payload: { action: 'navigate'; tab_id: string; url: string } }
  | { domain: 'tab'; payload: { action: 'goBack'; tab_id: string } }
  | { domain: 'tab'; payload: { action: 'goForward'; tab_id: string } }
  | { domain: 'tab'; payload: { action: 'reload'; tab_id: string; ignore_cache: boolean } }
  | { domain: 'tab'; payload: { action: 'stop'; tab_id: string } }
  | { domain: 'tab'; payload: { action: 'zoom'; tab_id: string; delta: number } }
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
  | { domain: 'tab'; payload: { action: 'toggleReaderMode'; tab_id: string } }
  | { domain: 'tab'; payload: { action: 'toggleForceDark'; tab_id: string; enabled: boolean } }
  | { domain: 'tab'; payload: { action: 'extractPageText'; tab_id: string } }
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
        theme?: string;
        httpsOnly: boolean;
        webrtcProtection: boolean;
        blockThirdPartyCookies: boolean;
      };
    }
  | { domain: 'settings'; payload: { action: 'clearBrowsingData' } }
  | { domain: 'settings'; payload: { action: 'openUserDataFolder' } }
  | { domain: 'settings'; payload: { action: 'getCertificates' } }
  | { domain: 'settings'; payload: { action: 'importCertificate' } }
  | { domain: 'settings'; payload: { action: 'removeCertificate'; id: string } }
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
  | { domain: 'settings'; payload: { action: 'exportBackup'; passphrase: string } }
  | { domain: 'settings'; payload: { action: 'importBackup'; passphrase: string } }
  | { domain: 'settings'; payload: { action: 'checkUpdates' } }
  | {
      domain: 'settings';
      payload: { action: 'installUpdate'; download_url: string; asset_name: string };
    }
  | { domain: 'settings'; payload: { action: 'inspectSiteSsl'; url: string } }
  | {
      domain: 'settings';
      payload: { action: 'createDesktopShortcut'; url: string; title: string };
    }
  | { domain: 'settings'; payload: { action: 'getSystemStats' } }
  | { domain: 'settings'; payload: { action: 'detectBrowsers' } }
  | { domain: 'settings'; payload: { action: 'importFromBrowser'; browser_id: string } }
  | { domain: 'settings'; payload: { action: 'clearCookies' } }
  | { domain: 'device'; payload: { action: 'scan'; kind: string } }
  | { domain: 'device'; payload: { action: 'select'; request_id: string; device_id: string } }
  | { domain: 'device'; payload: { action: 'cancel'; request_id: string } }
  | {
      domain: 'media';
      payload: {
        action: 'setVolumeBoost';
        tab_id: string;
        gain_percent: number;
        bass_boost: boolean;
      };
    }
  | {
      domain: 'media';
      payload: {
        action: 'setEqualizer';
        tab_id: string;
        bands: [number, number, number, number, number];
        preset?: string;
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

export interface UpdateStatusInfo {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  installKind: 'linuxAppImage' | 'linuxDeb' | 'windowsSetup' | 'portableOrSource';
  assetName: string | null;
  downloadUrl: string | null;
  releaseUrl: string;
  error?: string;
}

export interface HardwareDeviceInfo {
  device_id: string;
  kind: string;
  name: string;
  vendor_id: string;
  product_id: string;
  manufacturer: string;
}

export interface SiteSslCertInfo {
  host: string;
  protocol: string;
  secure: boolean;
  subject: string;
  issuer: string;
  valid_from: string;
  valid_to: string;
  fingerprint256: string;
}

export interface NativeHidDeviceRecord {
  id: string;
  devName: string;
  path: string;
  productName: string;
  vendorId: number;
  productId: number;
  accessible: boolean;
  collections: Array<{
    usagePage: number;
    usage: number;
    reportIds: number[];
  }>;
}

export interface HidChooserOpenHostEvent {
  type: 'hid-chooser-open';
  requestId: string;
  origin: string;
  filters: Array<{
    vendorId?: number;
    productId?: number;
    usagePage?: number;
    usage?: number;
  }>;
  devices: NativeHidDeviceRecord[];
}

export interface TabLoadingStateHostEvent {
  type: 'tab-loading-state';
  tabId: string;
  isLoading: boolean;
  canGoBack: boolean;
  canGoForward: boolean;
}

export interface UpdateProgressInfo {
  percent: number;
  stage: 'downloading' | 'installing';
  downloadedBytes: number;
  totalBytes: number;
  speedBytesPerSec: number;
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
  | PlayNotificationSoundHostEvent
  | HidChooserOpenHostEvent
  | TabLoadingStateHostEvent
  | { type: 'update-status'; status: UpdateStatusInfo }
  | { type: 'update-progress'; progress: UpdateProgressInfo }
  | { type: 'update-install-result'; ok: boolean; path?: string; error?: string }
  | { type: 'hardware-devices-data'; devices: HardwareDeviceInfo[] }
  | { type: 'site-ssl-info'; cert: SiteSslCertInfo }
  | { type: 'extension-popup-open'; extensionId: string; popupUrl: string }
  | { type: 'backup-result'; ok: boolean; data?: Record<string, unknown>; error?: string };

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

interface NativeWeaselIpcHost {
  usesExternalPopovers?: boolean;
  postMessage: (payload: string) => void;
  onUiEvent?: (listener: (event: UiHostEvent) => void) => () => void;
  onDownloadsUpdated?: (listener: (downloads: HostDownloadRecord[]) => void) => () => void;
  onHistoryVisit?: (listener: (record: HistoryVisitHostRecord) => void) => () => void;
  onWebStoreDetected?: (listener: (info: WebStoreDetectionEvent) => void) => () => void;
  installCrxExtension?: (input: string) => Promise<CrxInstallResult>;
  removeCrxExtension?: (extensionId: string) => Promise<{ ok: boolean; error?: string }>;
  getSystemLocale?: () => string;
  showItemInFolder?: (filePath: string) => void;
}

declare global {
  interface Window {
    __WEASEL_IPC__?: NativeWeaselIpcHost;
  }
}

class WeaselIpcBridge {
  public readonly isNativeHost: boolean;
  public readonly usesExternalPopovers: boolean;

  constructor() {
    const host =
      typeof window !== 'undefined' ? window.__WEASEL_IPC__ : undefined;
    this.isNativeHost = Boolean(host);
    this.usesExternalPopovers = Boolean(host?.usesExternalPopovers);
  }

  private get host(): NativeWeaselIpcHost | undefined {
    return typeof window !== 'undefined' ? window.__WEASEL_IPC__ : undefined;
  }

  public onUiEvent(listener: (event: UiHostEvent) => void): () => void {
    if (!this.host?.onUiEvent) return () => {};
    return this.host.onUiEvent(listener);
  }

  public onDownloadsUpdated(listener: (downloads: HostDownloadRecord[]) => void): () => void {
    if (!this.host?.onDownloadsUpdated) return () => {};
    return this.host.onDownloadsUpdated(listener);
  }

  public onHistoryVisit(listener: (record: HistoryVisitHostRecord) => void): () => void {
    if (!this.host?.onHistoryVisit) return () => {};
    return this.host.onHistoryVisit(listener);
  }

  public onWebStoreDetected(listener: (info: WebStoreDetectionEvent) => void): () => void {
    if (!this.host?.onWebStoreDetected) return () => {};
    return this.host.onWebStoreDetected(listener);
  }

  public async installCrxExtension(input: string): Promise<CrxInstallResult> {
    if (this.host?.installCrxExtension) {
      return this.host.installCrxExtension(input);
    }
    try {
      const token = (window as unknown as { __WEASEL_IPC_TOKEN__?: string }).__WEASEL_IPC_TOKEN__ || '';
      const res = await fetch('/api/ipc', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'X-Weasel-Token': token },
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
        error: 'Eklenti kurulumu yalnızca Weasel Rust/CEF masaüstü çekirdeğinde desteklenir.',
      };
    }
  }

  public async removeCrxExtension(extensionId: string): Promise<{ ok: boolean; error?: string }> {
    if (this.host?.removeCrxExtension) {
      return this.host.removeCrxExtension(extensionId);
    }
    this.send({ domain: 'extension', payload: { action: 'remove', extension_id: extensionId } });
    return { ok: true };
  }

  public getSystemLocale(): string {
    if (this.host?.getSystemLocale) {
      try {
        const locale = this.host.getSystemLocale();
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
    if (this.host?.showItemInFolder) {
      this.host.showItemInFolder(filePath);
      return;
    }
    this.send({ domain: 'download', payload: { action: 'revealInFolder', download_id: filePath } });
  }

  public send(command: IpcCommand): void {
    if (typeof window === 'undefined') return;

    if (this.host) {
      this.host.postMessage(JSON.stringify(command));
      return;
    }

    if (!import.meta.env.DEV) {
      const token = (window as unknown as { __WEASEL_IPC_TOKEN__?: string }).__WEASEL_IPC_TOKEN__ || '';
      fetch('/api/ipc', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'X-Weasel-Token': token },
        body: JSON.stringify(command),
      }).catch(() => {
        // Ignore offline/embedded transport errors
      });
    }
  }

  public async request<T = Record<string, unknown>>(command: IpcCommand): Promise<T | null> {
    if (typeof window === 'undefined' || import.meta.env.DEV) return null;
    try {
      const token = (window as unknown as { __WEASEL_IPC_TOKEN__?: string }).__WEASEL_IPC_TOKEN__ || '';
      const res = await fetch('/api/ipc', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'X-Weasel-Token': token },
        body: JSON.stringify(command),
      });
      if (!res.ok) return null;
      const json = (await res.json()) as { ok?: boolean; data?: T } & T;
      return (json && typeof json === 'object' && 'data' in json ? json.data : json) as T;
    } catch {
      return null;
    }
  }
}

export const weaselIpc = new WeaselIpcBridge();

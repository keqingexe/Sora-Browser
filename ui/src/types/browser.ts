export type TabLifecycle = 'active' | 'background' | 'sleeping';
export type WorkspaceId = 'genel' | 'gelistirme' | 'medya';

export interface BrowserTab {
  id: string;
  workspace: WorkspaceId;
  title: string;
  url: string;
  favicon?: string;
  pinned?: boolean;
  lifecycle: TabLifecycle;
  estimatedRamMb: number;
  isLoading: boolean;
  loadProgress: number;
  isSecure: boolean;
  isAudible?: boolean;
  isMuted?: boolean;
  hasActiveVideo?: boolean;
  volumePercent?: number;
  bassBoost?: boolean;
  audioOnly?: boolean;
  history: string[];
  historyIndex: number;
  canGoBack?: boolean;
  canGoForward?: boolean;
}

export interface BookmarkItem {
  id: string;
  title: string;
  url: string;
  folder: string;
  addedAt: string;
}

export interface TopSiteItem {
  id: string;
  url: string;
  hostname: string;
  title: string;
  visitCount: number;
  lastVisitedAt: number;
  pinned: boolean;
}

export type DownloadStatus = 'inprogress' | 'paused' | 'completed' | 'cancelled';

export interface DownloadEntry {
  id: string;
  filename: string;
  url: string;
  savePath: string;
  receivedBytes: number;
  totalBytes: number;
  speedBytesPerSec: number;
  status: DownloadStatus;
}

export type PermissionKind = 'camera' | 'microphone' | 'geolocation' | 'notifications';

export interface PermissionRequestItem {
  requestId: string;
  origin: string;
  kind: PermissionKind;
}

export interface WindowState {
  isMaximized: boolean;
  isMinimized: boolean;
}

export type BlockedCategory = 'İzleyici' | 'Reklam' | 'Telemetri';

export interface BlockedRequestLog {
  url: string;
  domain: string;
  category: BlockedCategory;
  timestamp: number;
}

export interface HistoryEntry {
  id: string;
  queryOrUrl: string;
  title: string;
  type: 'search' | 'url';
  timestamp: number;
}

export interface InstalledExtension {
  id: string;
  name: string;
  version: string;
  description: string;
  path: string;
  iconDataUrl: string | null;
  popupUrl: string | null;
}

export type ThemeId =
  | 'midnight-coral'
  | 'cyber-violet'
  | 'emerald-gold'
  | 'noir-cream'
  | 'crimson-ash'
  | 'rose-espresso'
  | 'ochre-onyx'
  | 'plum-dusk';
export type SearchEngineId = 'duckduckgo' | 'google' | 'brave' | 'startpage';
export type SleepTimeoutOption = '5' | '15' | '30' | 'off';

export interface WeaselSettings {
  theme: ThemeId;
  newTabBackground?: string | null;
  compactSidebar: boolean;
  floatingFramePadding: boolean;
  searchEngine: SearchEngineId;
  showQuickAccess: boolean;
  httpsOnly: boolean;
  webrtcProtection: boolean;
  blockThirdPartyCookies: boolean;
  memorySaverEnabled: boolean;
  memorySaverMinutes: SleepTimeoutOption;
}

export interface RootCertificateInfo {
  id?: string;
  subject: string;
  issuer: string;
  validFrom: string;
  validTo: string;
  fingerprint256: string;
  custom?: boolean;
}

export interface CertificateSummary {
  totalRootCount: number;
  activeSite: {
    host: string;
    protocol: string;
    secure: boolean;
  } | null;
  rootCertificates: RootCertificateInfo[];
}

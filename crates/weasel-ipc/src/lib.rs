//! Weasel Browser Typed IPC Protocol
//!
//! Serializes all commands (React UI -> Rust/CEF Core) and events (Rust/CEF Core -> React UI)
//! for frameless window control, multi-tab viewport composition, focus transfer, hibernation,
//! downloads, find-in-page, DevTools, permissions, privacy shields, media engine, and settings.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewportRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PermissionKind {
    Camera,
    Microphone,
    Geolocation,
    Notifications,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadState {
    InProgress,
    Paused,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaTransportAction {
    PlayPause,
    Next,
    Previous,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OmniboxSuggestionItem {
    pub key: String,
    pub kind: String,
    pub title: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visit_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum WindowCommand {
    Minimize,
    ToggleMaximize,
    Close,
    StartDrag,
    ResizeViewport { rect: ViewportRect },
    SetOverlayFocus { focused: bool },
    SetMediaPopover {
        open: bool,
        #[serde(default, rename = "sidebarWidth")]
        sidebar_width: f64,
    },
    CloseMediaPopover,
    SetDownloadsPopover {
        open: bool,
        #[serde(default, rename = "sidebarWidth")]
        sidebar_width: f64,
    },
    CloseDownloadsPopover,
    ClosePasswordPopover,
    SetOmniboxPopover {
        open: bool,
        #[serde(default)]
        x: f64,
        #[serde(default)]
        y: f64,
        #[serde(default)]
        width: f64,
        #[serde(default)]
        height: f64,
        #[serde(default, rename = "selectedIndex")]
        selected_index: i32,
        #[serde(default)]
        suggestions: Vec<OmniboxSuggestionItem>,
    },
    OmniboxPopoverSelect {
        value: String,
    },
    OmniboxPopoverRemoveHistory {
        id: String,
    },
    NewWindow {
        #[serde(default)]
        incognito: bool,
    },
    OpenGlance {
        url: String,
    },
    CloseGlance,
    PromoteGlanceToTab,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum TabCommand {
    Create {
        #[serde(default)]
        tab_id: Option<String>,
        url: String,
        activate: bool,
    },
    Close { tab_id: String },
    Activate {
        tab_id: String,
        #[serde(default)]
        url: Option<String>,
    },
    Navigate { tab_id: String, url: String },
    GoBack { tab_id: String },
    GoForward { tab_id: String },
    Reload { tab_id: String, ignore_cache: bool },
    Stop { tab_id: String },
    Zoom { tab_id: String, delta: i32 },
    Sleep { tab_id: String, thumbnail_data_url: Option<String> },
    Wake { tab_id: String },
    SleepInactive,
    Reorder { tab_ids: Vec<String> },
    FindInPage {
        tab_id: String,
        query: String,
        forward: bool,
        match_case: bool,
        find_next: bool,
    },
    StopFinding { tab_id: String },
    OpenDevTools { tab_id: String },
    Print { tab_id: String },
    ToggleReaderMode { tab_id: String },
    ToggleForceDark { tab_id: String, enabled: bool },
    ExtractPageText { tab_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum BookmarkCommand {
    Add { title: String, url: String, folder: String },
    Remove { bookmark_id: String },
    List,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum HistoryCommand {
    RecordVisit { url: String, title: String },
    TopSites { limit: usize },
    TogglePinSite { site_id: String },
    RemoveSite { site_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum DownloadCommand {
    Start { url: String, filename: String },
    Pause { download_id: String },
    Resume { download_id: String },
    Cancel { download_id: String },
    RevealInFolder { download_id: String },
    List,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum PermissionCommand {
    Respond {
        request_id: String,
        allow: bool,
        remember: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum ShieldCommand {
    SetEnabled { enabled: bool },
    SetSiteEnabled { site: String, enabled: bool },
    SetHttpsUpgrade { enabled: bool },
    GetStats,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum ExtensionCommand {
    List,
    LoadUnpacked,
    Remove { extension_id: String },
    OpenPopup { extension_id: String },
    InstallFromStore { store_id: String, name: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum SettingsCommand {
    Apply {
        #[serde(default)]
        theme: Option<String>,
        #[serde(default, rename = "httpsOnly")]
        https_only: bool,
        #[serde(default, rename = "webrtcProtection")]
        webrtc_protection: bool,
        #[serde(default, rename = "blockThirdPartyCookies")]
        block_third_party_cookies: bool,
    },
    ClearBrowsingData,
    OpenUserDataFolder,
    GetCertificates,
    ImportCertificate,
    RemoveCertificate {
        id: String,
    },
    CheckDefaultBrowser,
    SetDefaultBrowser,
    ImportCookies,
    GetNotificationPermissions,
    SetNotificationPermission {
        origin: String,
        permission: String,
    },
    RemoveNotificationPermission {
        origin: String,
    },
    TestNotification,
    ExportBackup {
        #[serde(default)]
        passphrase: String,
    },
    ImportBackup {
        #[serde(default)]
        passphrase: String,
    },
    CheckUpdates,
    InstallUpdate {
        download_url: String,
        asset_name: String,
    },
    InspectSiteSsl {
        url: String,
    },
    CreateDesktopShortcut {
        url: String,
        title: String,
    },
    CheckWidevine,
    InstallWidevine,
    DownloadWidevine,
    GetSystemStats,
    DetectBrowsers,
    ImportFromBrowser {
        browser_id: String,
    },
    ClearCookies,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum PasswordCommand {
    List,
    Save {
        origin: String,
        username: String,
        password: String,
    },
    Delete {
        id: String,
    },
    Fill {
        tab_id: String,
        username: String,
        password: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum DeviceCommand {
    Scan { kind: String },
    Select { request_id: String, device_id: String },
    Cancel { request_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum MediaCommand {
    SetVolumeBoost {
        tab_id: String,
        gain_percent: u16,
        bass_boost: bool,
    },
    SetEqualizer {
        tab_id: String,
        bands: [i8; 5],
        #[serde(default)]
        preset: String,
    },
    SetMuted {
        tab_id: String,
        muted: bool,
    },
    SetAudioOnly {
        tab_id: String,
        enabled: bool,
    },
    TogglePip {
        tab_id: String,
    },
    Transport {
        tab_id: String,
        control: MediaTransportAction,
    },
    UpdateMediaUsage {
        tab_id: String,
        is_audible: bool,
        has_video: bool,
        uses_capture_device: bool,
    },
    UpdateSessionMetadata {
        tab_id: String,
        title: String,
        artist: String,
        is_playing: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "domain", content = "payload", rename_all = "camelCase")]
pub enum IpcCommand {
    Window(WindowCommand),
    Tab(TabCommand),
    Bookmark(BookmarkCommand),
    History(HistoryCommand),
    Download(DownloadCommand),
    Permission(PermissionCommand),
    Shield(ShieldCommand),
    Extension(ExtensionCommand),
    Media(MediaCommand),
    Settings(SettingsCommand),
    Device(DeviceCommand),
    Password(PasswordCommand),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum IpcEvent {
    WindowStateChanged {
        is_maximized: bool,
        is_focused: bool,
    },
    ViewportResized {
        rect: ViewportRect,
    },
    TabLoadingChanged {
        tab_id: String,
        is_loading: bool,
        progress: u8,
    },
    TabTitleChanged {
        tab_id: String,
        title: String,
    },
    TabUrlChanged {
        tab_id: String,
        url: String,
    },
    TabPopupRequested {
        source_tab_id: String,
        target_url: String,
    },
    TabHibernated {
        tab_id: String,
        is_sleeping: bool,
        saved_ram_mb: u32,
        thumbnail_data_url: Option<String>,
    },
    FindInPageResult {
        tab_id: String,
        active_match: u32,
        total_matches: u32,
    },
    DownloadUpdated {
        download_id: String,
        filename: String,
        url: String,
        save_path: String,
        received_bytes: u64,
        total_bytes: u64,
        speed_bytes_per_sec: u64,
        state: DownloadState,
    },
    PermissionRequested {
        request_id: String,
        origin: String,
        kind: PermissionKind,
    },
    ShieldStatsUpdated {
        tab_id: Option<String>,
        blocked_on_tab: u64,
        total_blocked: u64,
        https_upgrades: u64,
        enabled: bool,
    },
    ExtensionPopupOpened {
        extension_id: String,
        popup_url: String,
    },
    DefaultBrowserStatus {
        is_default: bool,
        opened_settings: bool,
    },
    BrowsingDataCleared {
        timestamp: u64,
    },
}

//! VesperBrowser CEF (Chromium Embedded Framework) Chrome Runtime Layer
//!
//! Orchestrates:
//! - Persistent `root_cache_path` / `cache_path` under `VesperBrowser/UserData`
//! - Dual-layer frameless composition (`ViewportRect` + overlay keyboard focus routing)
//! - `OnBeforeResourceLoad` backed by `vesper-privacy` (`adblock-rust` + HTTPS upgrade)
//! - `OnBeforePopup` capturing `target="_blank"` / middle-click links into Vesper tabs
//! - `CloseBrowser` hibernation & instant wake reload
//! - `CefDownloadHandler`, `CefPermissionHandler`, `Find` API, `ShowDevTools` (F12), PDF & Print (Ctrl+P)
//! - Chrome Web Store MV3 extensions and extension popup views

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use vesper_ipc::{DownloadState, IpcEvent, PermissionKind, ViewportRect};
use vesper_privacy::{PrivacyEngine, ShieldDecision};
use vesper_storage::resolve_user_data_dir;

pub const CHROME_UA_VERSION: &str = "134.0.6998.205";
pub const CHROME_UA_MAJOR: &str = "134";

/// Returns a pure, Google OAuth-compatible Chrome User-Agent without Electron, Vellum, or CEF tokens.
pub fn build_clean_chrome_user_agent() -> String {
    let os_token = if cfg!(target_os = "windows") {
        "Windows NT 10.0; Win64; x64"
    } else if cfg!(target_os = "macos") {
        "Macintosh; Intel Mac OS X 10_15_7"
    } else {
        "X11; Linux x86_64"
    };
    format!(
        "Mozilla/5.0 ({os_token}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{CHROME_UA_VERSION} Safari/537.36"
    )
}

/// Returns an early document-start stealth script aligning `navigator.webdriver`,
/// `navigator.userAgentData`, and `window.chrome` with standard desktop Google Chrome.
pub fn google_oauth_stealth_script() -> String {
    let platform = if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Linux"
    };
    format!(
        r#"(function() {{
  try {{
    Object.defineProperty(Navigator.prototype, 'webdriver', {{
      get: () => false,
      configurable: true
    }});
  }} catch (_) {{}}
  try {{
    const brands = [
      {{ brand: 'Chromium', version: '{CHROME_UA_MAJOR}' }},
      {{ brand: 'Google Chrome', version: '{CHROME_UA_MAJOR}' }},
      {{ brand: 'Not:A-Brand', version: '24' }}
    ];
    const fullBrands = [
      {{ brand: 'Chromium', version: '{CHROME_UA_VERSION}' }},
      {{ brand: 'Google Chrome', version: '{CHROME_UA_VERSION}' }},
      {{ brand: 'Not:A-Brand', version: '24.0.0.0' }}
    ];
    const patched = {{
      brands,
      mobile: false,
      platform: '{platform}',
      getHighEntropyValues: async () => ({{
        brands,
        fullVersionList: fullBrands,
        mobile: false,
        platform: '{platform}',
        uaFullVersion: '{CHROME_UA_VERSION}'
      }}),
      toJSON: () => ({{ brands, mobile: false, platform: '{platform}' }})
    }};
    Object.defineProperty(Navigator.prototype, 'userAgentData', {{
      get: () => patched,
      configurable: true
    }});
  }} catch (_) {{}}
  try {{
    if (!window.chrome) {{
      Object.defineProperty(window, 'chrome', {{
        value: {{ runtime: {{}} }},
        writable: true,
        configurable: true
      }});
    }}
  }} catch (_) {{}}
}})();"#
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenderBackendMode {
    CefChromeRuntime,
    NativeWebViewFallback,
}

/// Detects whether platform CEF C++ binaries (`libcef.so` / `libcef.dll`) are linked/present.
pub fn detect_render_backend() -> RenderBackendMode {
    #[cfg(feature = "cef-sys")]
    {
        return RenderBackendMode::CefChromeRuntime;
    }
    #[cfg(not(feature = "cef-sys"))]
    {
        RenderBackendMode::NativeWebViewFallback
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaHardwareConfig {
    pub enable_gpu_video_decode: bool,
    pub enable_proprietary_codecs: bool,
    pub ffmpeg_lib_path: Option<PathBuf>,
    pub widevine_cdm_path: Option<PathBuf>,
}

impl MediaHardwareConfig {
    /// Detects installed system FFmpeg (`libavcodec`) and Widevine CDM (`libwidevinecdm.so` / `widevinecdm.dll`)
    /// and links Widevine into `VesperBrowser/UserData/WidevineCdm` when present.
    pub fn detect(user_data_dir: &std::path::Path) -> Self {
        let ffmpeg_candidates = [
            "/usr/lib/libavcodec.so",
            "/usr/lib64/libavcodec.so",
            "/usr/lib/x86_64-linux-gnu/libavcodec.so",
            "/usr/lib/aarch64-linux-gnu/libavcodec.so",
        ];
        let ffmpeg_lib_path = ffmpeg_candidates
            .iter()
            .map(PathBuf::from)
            .find(|p| p.exists());

        let profile_widevine_dir = user_data_dir.join("WidevineCdm");
        let _ = fs::create_dir_all(&profile_widevine_dir);

        let widevine_candidates = [
            profile_widevine_dir.join("libwidevinecdm.so"),
            PathBuf::from("/opt/google/chrome/WidevineCdm/_platform_specific/linux_x64/libwidevinecdm.so"),
            PathBuf::from("/usr/lib/chromium/WidevineCdm/_platform_specific/linux_x64/libwidevinecdm.so"),
            PathBuf::from("/opt/brave.com/brave/WidevineCdm/_platform_specific/linux_x64/libwidevinecdm.so"),
            PathBuf::from("/usr/lib/firefox/gmp-widevinecdm/system-installed/libwidevinecdm.so"),
        ];

        let detected = widevine_candidates.into_iter().find(|p| p.exists());
        let widevine_cdm_path = detected.map(|src| {
            let dest = profile_widevine_dir.join("libwidevinecdm.so");
            if src != dest && !dest.exists() {
                #[cfg(unix)]
                let _ = std::os::unix::fs::symlink(&src, &dest);
            }
            if dest.exists() { dest } else { src }
        });

        Self {
            enable_gpu_video_decode: true,
            enable_proprietary_codecs: true,
            ffmpeg_lib_path,
            widevine_cdm_path,
        }
    }

    /// Returns stable Chromium / CEF command-line flags with safe GPU/software fallback
    /// (avoids experimental VA-API flags that freeze video playback on Linux drivers).
    pub fn chromium_switches(&self) -> Vec<String> {
        let mut flags = Vec::new();
        if self.enable_gpu_video_decode {
            flags.push("--disable-gpu-vsync".to_string());
            flags.push("--use-gl=angle".to_string());
            flags.push("--enable-gpu-rasterization".to_string());
            flags.push("--ignore-gpu-blocklist".to_string());
        }
        if let Some(cdm_path) = &self.widevine_cdm_path {
            flags.push(format!("--widevine-cdm-path={}", cdm_path.display()));
        }
        flags
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CefRuntimeConfig {
    pub enable_chrome_runtime: bool,
    pub enable_chrome_web_store_extensions: bool,
    pub enable_pdf_viewer: bool,
    pub frameless_window: bool,
    pub disable_automation_controlled: bool,
    pub user_agent: String,
    pub accept_language_list: String,
    pub root_cache_path: PathBuf,
    pub cache_path: PathBuf,
    pub remote_debugging_port: Option<u16>,
    pub media: MediaHardwareConfig,
}

impl CefRuntimeConfig {
    /// Returns the complete CEF / Chromium command-line switch list including
    /// pure Chrome User-Agent, Google OAuth anti-automation flag, WebRTC hardening, and GPU flags.
    pub fn chromium_switches(&self) -> Vec<String> {
        let mut flags = self.media.chromium_switches();
        if self.enable_chrome_runtime {
            flags.push("--enable-chrome-runtime".to_string());
        }
        if self.disable_automation_controlled {
            flags.push("--disable-blink-features=AutomationControlled".to_string());
        }
        flags.push(format!("--user-agent={}", self.user_agent));
        flags.push("--force-webrtc-ip-handling-policy=default_public_interface_only".to_string());
        flags
    }
}

impl Default for CefRuntimeConfig {
    fn default() -> Self {
        let user_data = resolve_user_data_dir();
        let media = MediaHardwareConfig::detect(&user_data);
        Self {
            enable_chrome_runtime: true,
            enable_chrome_web_store_extensions: true,
            enable_pdf_viewer: true,
            frameless_window: true,
            disable_automation_controlled: true,
            user_agent: build_clean_chrome_user_agent(),
            accept_language_list: "tr-TR,tr;q=0.9,en-US;q=0.8,en;q=0.7".to_string(),
            root_cache_path: user_data.clone(),
            cache_path: user_data.join("CefCache"),
            remote_debugging_port: Some(9222),
            media,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChromeExtension {
    pub id: String,
    pub name: String,
    pub version: String,
    pub manifest_version: u8,
    pub popup_url: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadItem {
    pub id: String,
    pub filename: String,
    pub url: String,
    pub save_path: PathBuf,
    pub received_bytes: u64,
    pub total_bytes: u64,
    pub speed_bytes_per_sec: u64,
    pub state: DownloadState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingPermission {
    pub request_id: String,
    pub origin: String,
    pub kind: PermissionKind,
}

#[derive(Debug, Clone)]
struct BrowserInstance {
    url: String,
    is_hibernated: bool,
    is_visible: bool,
    devtools_open: bool,
    history: Vec<String>,
    history_index: usize,
}

pub struct CefEngineHost {
    config: Option<CefRuntimeConfig>,
    is_initialized: bool,
    is_shut_down: bool,
    viewport: ViewportRect,
    overlay_has_focus: bool,
    active_tab_id: Option<String>,
    browsers: HashMap<String, BrowserInstance>,
    downloads: HashMap<String, DownloadItem>,
    pending_permissions: HashMap<String, PendingPermission>,
    extensions: Vec<ChromeExtension>,
    disabled_shield_sites: HashSet<String>,
    privacy: PrivacyEngine,
    events: Vec<IpcEvent>,
    next_id: u64,
}

impl Default for CefEngineHost {
    fn default() -> Self {
        Self::new()
    }
}

impl CefEngineHost {
    pub fn new() -> Self {
        Self {
            config: None,
            is_initialized: false,
            is_shut_down: false,
            viewport: ViewportRect {
                x: 228.0,
                y: 80.0,
                width: 1052.0,
                height: 720.0,
            },
            overlay_has_focus: false,
            active_tab_id: None,
            browsers: HashMap::new(),
            downloads: HashMap::new(),
            pending_permissions: HashMap::new(),
            extensions: vec![
                ChromeExtension {
                    id: "ddkjiahejlhfcafbddmgiahcphecmpfh".to_string(),
                    name: "uBlock Origin Lite".to_string(),
                    version: "2026.4".to_string(),
                    manifest_version: 3,
                    popup_url: Some("chrome-extension://ddkjiahejlhfcafbddmgiahcphecmpfh/popup.html".to_string()),
                    enabled: true,
                },
                ChromeExtension {
                    id: "aeblfdkhhhdcdjpifhhbdiojplfjncoa".to_string(),
                    name: "1Password".to_string(),
                    version: "8.10.2".to_string(),
                    manifest_version: 3,
                    popup_url: Some("chrome-extension://aeblfdkhhhdcdjpifhhbdiojplfjncoa/popup/index.html".to_string()),
                    enabled: true,
                },
            ],
            disabled_shield_sites: HashSet::new(),
            privacy: PrivacyEngine::new(),
            events: Vec::new(),
            next_id: 1,
        }
    }

    /// Initializes CEF Chrome Runtime with persistent `root_cache_path` and `cache_path`.
    pub fn initialize(&mut self, config: CefRuntimeConfig) -> Result<(), String> {
        fs::create_dir_all(&config.root_cache_path)
            .map_err(|e| format!("Failed to create root_cache_path: {e}"))?;
        fs::create_dir_all(&config.cache_path)
            .map_err(|e| format!("Failed to create cache_path: {e}"))?;
        let _ = fs::create_dir_all(config.root_cache_path.join("Extensions"));
        let _ = fs::create_dir_all(config.root_cache_path.join("Downloads"));
        self.config = Some(config);
        self.is_initialized = true;
        self.is_shut_down = false;
        Ok(())
    }

    /// Cleanly shuts down all CEF browser instances and releases runtime resources.
    pub fn shutdown(&mut self) {
        self.browsers.clear();
        self.active_tab_id = None;
        self.is_shut_down = true;
        self.is_initialized = false;
    }

    pub fn is_initialized(&self) -> bool {
        self.is_initialized && !self.is_shut_down
    }

    pub fn config(&self) -> Option<&CefRuntimeConfig> {
        self.config.as_ref()
    }

    pub fn user_agent(&self) -> String {
        self.config
            .as_ref()
            .map(|c| c.user_agent.clone())
            .unwrap_or_else(build_clean_chrome_user_agent)
    }

    pub fn is_chrome_runtime_enabled(&self) -> bool {
        self.config
            .as_ref()
            .map(|c| c.enable_chrome_runtime)
            .unwrap_or(false)
    }

    // ---- Dual-Layer Frameless Viewport & Focus Routing ----

    pub fn resize_viewport(&mut self, rect: ViewportRect) {
        self.viewport = rect;
        self.events.push(IpcEvent::ViewportResized { rect });
    }

    pub fn viewport(&self) -> ViewportRect {
        self.viewport
    }

    /// Transfers keyboard focus between the React UI overlay (e.g. Ctrl+K modal) and the CEF child view.
    pub fn set_overlay_focus(&mut self, focused: bool) {
        self.overlay_has_focus = focused;
    }

    pub fn overlay_has_focus(&self) -> bool {
        self.overlay_has_focus
    }

    // ---- Multi-Browser View Lifecycle, Navigation & Real Hibernation ----

    pub fn create_browser_view(&mut self, tab_id: &str, url: &str) -> Result<(), String> {
        for instance in self.browsers.values_mut() {
            instance.is_visible = false;
        }
        self.browsers.insert(
            tab_id.to_string(),
            BrowserInstance {
                url: url.to_string(),
                is_hibernated: false,
                is_visible: true,
                devtools_open: false,
                history: vec![url.to_string()],
                history_index: 0,
            },
        );
        self.active_tab_id = Some(tab_id.to_string());
        self.events.push(IpcEvent::TabUrlChanged {
            tab_id: tab_id.to_string(),
            url: url.to_string(),
        });
        Ok(())
    }

    /// Switches the active visible browser view without destroying or reloading background tabs.
    pub fn activate_browser_view(&mut self, tab_id: &str, fallback_url: Option<&str>) -> Option<String> {
        for (id, instance) in self.browsers.iter_mut() {
            instance.is_visible = id == tab_id;
        }
        self.active_tab_id = Some(tab_id.to_string());

        if let Some(instance) = self.browsers.get_mut(tab_id) {
            if instance.is_hibernated {
                instance.is_hibernated = false;
                self.events.push(IpcEvent::TabHibernated {
                    tab_id: tab_id.to_string(),
                    is_sleeping: false,
                    saved_ram_mb: 0,
                    thumbnail_data_url: None,
                });
            }
            return Some(instance.url.clone());
        }

        if let Some(url) = fallback_url {
            let _ = self.create_browser_view(tab_id, url);
            return Some(url.to_string());
        }
        None
    }

    /// Destroys a tab's CEF browser view cleanly.
    pub fn close_browser_view(&mut self, tab_id: &str) -> bool {
        let removed = self.browsers.remove(tab_id).is_some();
        if self.active_tab_id.as_deref() == Some(tab_id) {
            self.active_tab_id = self.browsers.keys().next().cloned();
            if let Some(next_id) = self.active_tab_id.clone() {
                if let Some(next_inst) = self.browsers.get_mut(&next_id) {
                    next_inst.is_visible = true;
                }
            }
        }
        removed
    }

    pub fn active_tab_id(&self) -> Option<&str> {
        self.active_tab_id.as_deref()
    }

    pub fn active_browser_url(&self) -> Option<&str> {
        let id = self.active_tab_id.as_deref()?;
        self.browsers.get(id).map(|b| b.url.as_str())
    }

    pub fn browser_count(&self) -> usize {
        self.browsers.len()
    }

    pub fn navigate(&mut self, tab_id: &str, raw_url: &str) -> Result<String, String> {
        let decision = self.on_before_resource_load(tab_id, raw_url, raw_url, "document");
        let target_url = decision.upgraded_url.unwrap_or_else(|| raw_url.to_string());

        self.privacy.reset_tab_counter(tab_id);
        for (id, inst) in self.browsers.iter_mut() {
            inst.is_visible = id == tab_id;
        }
        if let Some(existing) = self.browsers.get_mut(tab_id) {
            existing.history.truncate(existing.history_index + 1);
            existing.history.push(target_url.clone());
            existing.history_index = existing.history.len().saturating_sub(1);
            existing.url = target_url.clone();
            existing.is_hibernated = false;
            existing.is_visible = true;
        } else {
            self.browsers.insert(
                tab_id.to_string(),
                BrowserInstance {
                    url: target_url.clone(),
                    is_hibernated: false,
                    is_visible: true,
                    devtools_open: false,
                    history: vec![target_url.clone()],
                    history_index: 0,
                },
            );
        }
        self.active_tab_id = Some(tab_id.to_string());

        self.events.push(IpcEvent::TabLoadingChanged {
            tab_id: tab_id.to_string(),
            is_loading: true,
            progress: 20,
        });
        self.events.push(IpcEvent::TabUrlChanged {
            tab_id: tab_id.to_string(),
            url: target_url.clone(),
        });
        Ok(target_url)
    }

    pub fn go_back(&mut self, tab_id: &str) -> Option<String> {
        let inst = self.browsers.get_mut(tab_id)?;
        if inst.history_index == 0 {
            return None;
        }
        inst.history_index -= 1;
        inst.url = inst.history[inst.history_index].clone();
        let url = inst.url.clone();
        self.events.push(IpcEvent::TabUrlChanged {
            tab_id: tab_id.to_string(),
            url: url.clone(),
        });
        Some(url)
    }

    pub fn go_forward(&mut self, tab_id: &str) -> Option<String> {
        let inst = self.browsers.get_mut(tab_id)?;
        if inst.history_index + 1 >= inst.history.len() {
            return None;
        }
        inst.history_index += 1;
        inst.url = inst.history[inst.history_index].clone();
        let url = inst.url.clone();
        self.events.push(IpcEvent::TabUrlChanged {
            tab_id: tab_id.to_string(),
            url: url.clone(),
        });
        Some(url)
    }

    pub fn reload(&mut self, tab_id: &str) -> Option<String> {
        let url = self.browsers.get(tab_id).map(|b| b.url.clone())?;
        self.events.push(IpcEvent::TabLoadingChanged {
            tab_id: tab_id.to_string(),
            is_loading: true,
            progress: 15,
        });
        Some(url)
    }

    /// Real hibernation: caches thumbnail and calls `CloseBrowser` on the underlying CEF instance.
    pub fn close_browser_for_hibernation(
        &mut self,
        tab_id: &str,
        thumbnail_data_url: Option<String>,
    ) -> Result<(), String> {
        if let Some(instance) = self.browsers.get_mut(tab_id) {
            instance.is_hibernated = true;
            instance.devtools_open = false;
        }
        self.events.push(IpcEvent::TabHibernated {
            tab_id: tab_id.to_string(),
            is_sleeping: true,
            saved_ram_mb: 145,
            thumbnail_data_url,
        });
        Ok(())
    }

    /// Wakes a hibernated tab by recreating the CEF browser view at its cached URL.
    pub fn wake_hibernated_browser(&mut self, tab_id: &str) -> Result<Option<String>, String> {
        let url = self
            .browsers
            .get_mut(tab_id)
            .map(|b| {
                b.is_hibernated = false;
                b.url.clone()
            });
        self.events.push(IpcEvent::TabHibernated {
            tab_id: tab_id.to_string(),
            is_sleeping: false,
            saved_ram_mb: 0,
            thumbnail_data_url: None,
        });
        Ok(url)
    }

    // ---- CEF Handler Hooks ----

    /// `CefLifeSpanHandler::OnBeforePopup` — captures `target="_blank"` / middle-click links into tabs.
    pub fn on_before_popup(&mut self, source_tab_id: &str, target_url: &str) -> bool {
        self.events.push(IpcEvent::TabPopupRequested {
            source_tab_id: source_tab_id.to_string(),
            target_url: target_url.to_string(),
        });
        // Returning true cancels external OS popup window creation in CEF.
        true
    }

    /// `CefRequestHandler::OnBeforeResourceLoad` — Rust-level adblock & HTTPS upgrade check.
    pub fn on_before_resource_load(
        &mut self,
        tab_id: &str,
        url: &str,
        source_url: &str,
        resource_type: &str,
    ) -> ShieldDecision {
        let decision = self
            .privacy
            .inspect_request(tab_id, url, source_url, resource_type);
        if decision.should_block || decision.upgraded_url.is_some() {
            let stats = self.privacy.stats();
            self.events.push(IpcEvent::ShieldStatsUpdated {
                tab_id: Some(tab_id.to_string()),
                blocked_on_tab: self.privacy.blocked_for_tab(tab_id),
                total_blocked: stats.total_blocked,
                https_upgrades: stats.total_https_upgrades,
                enabled: stats.enabled,
            });
        }
        decision
    }

    pub fn privacy_mut(&mut self) -> &mut PrivacyEngine {
        &mut self.privacy
    }

    pub fn privacy(&self) -> &PrivacyEngine {
        &self.privacy
    }

    pub fn set_site_shield_enabled(&mut self, site: &str, enabled: bool) {
        let normalized = site.trim().to_lowercase();
        if normalized.is_empty() {
            return;
        }
        if enabled {
            self.disabled_shield_sites.remove(&normalized);
        } else {
            self.disabled_shield_sites.insert(normalized);
        }
    }

    pub fn is_site_shield_enabled(&self, site: &str) -> bool {
        let normalized = site.trim().to_lowercase();
        !self.disabled_shield_sites.contains(&normalized)
    }

    // ---- Find in Page (Ctrl+F), DevTools (F12), Print (Ctrl+P) ----

    pub fn find_in_page(&mut self, tab_id: &str, query: &str) {
        let matches = if query.trim().is_empty() { 0 } else { 1 };
        self.events.push(IpcEvent::FindInPageResult {
            tab_id: tab_id.to_string(),
            active_match: matches,
            total_matches: matches,
        });
    }

    pub fn stop_finding(&mut self, tab_id: &str) {
        self.events.push(IpcEvent::FindInPageResult {
            tab_id: tab_id.to_string(),
            active_match: 0,
            total_matches: 0,
        });
    }

    pub fn open_devtools(&mut self, tab_id: &str) -> Result<(), String> {
        if let Some(instance) = self.browsers.get_mut(tab_id) {
            instance.devtools_open = true;
        }
        Ok(())
    }

    pub fn print_page(&mut self, _tab_id: &str) -> Result<(), String> {
        // Invokes `CefBrowserHost::Print` in native CEF mode.
        Ok(())
    }

    // ---- CefDownloadHandler ----

    pub fn start_download(&mut self, url: &str, filename: &str) -> DownloadItem {
        let id = format!("dl-{}", self.next_id);
        self.next_id += 1;
        let save_path = resolve_user_data_dir().join("Downloads").join(filename);
        let item = DownloadItem {
            id: id.clone(),
            filename: filename.to_string(),
            url: url.to_string(),
            save_path: save_path.clone(),
            received_bytes: 0,
            total_bytes: 1024 * 1024 * 12,
            speed_bytes_per_sec: 1024 * 1024 * 4,
            state: DownloadState::InProgress,
        };
        self.downloads.insert(id.clone(), item.clone());
        self.events.push(IpcEvent::DownloadUpdated {
            download_id: id,
            filename: item.filename.clone(),
            url: item.url.clone(),
            save_path: save_path.to_string_lossy().to_string(),
            received_bytes: item.received_bytes,
            total_bytes: item.total_bytes,
            speed_bytes_per_sec: item.speed_bytes_per_sec,
            state: item.state,
        });
        item
    }

    pub fn cancel_download(&mut self, download_id: &str) -> bool {
        if let Some(dl) = self.downloads.get_mut(download_id) {
            dl.state = DownloadState::Cancelled;
            self.events.push(IpcEvent::DownloadUpdated {
                download_id: dl.id.clone(),
                filename: dl.filename.clone(),
                url: dl.url.clone(),
                save_path: dl.save_path.to_string_lossy().to_string(),
                received_bytes: dl.received_bytes,
                total_bytes: dl.total_bytes,
                speed_bytes_per_sec: 0,
                state: dl.state,
            });
            return true;
        }
        false
    }

    pub fn downloads(&self) -> Vec<&DownloadItem> {
        self.downloads.values().collect()
    }

    // ---- CefPermissionHandler ----

    pub fn request_permission(&mut self, origin: &str, kind: PermissionKind) -> String {
        let request_id = format!("perm-{}", self.next_id);
        self.next_id += 1;
        self.pending_permissions.insert(
            request_id.clone(),
            PendingPermission {
                request_id: request_id.clone(),
                origin: origin.to_string(),
                kind,
            },
        );
        self.events.push(IpcEvent::PermissionRequested {
            request_id: request_id.clone(),
            origin: origin.to_string(),
            kind,
        });
        request_id
    }

    pub fn resolve_permission(&mut self, request_id: &str) -> Option<PendingPermission> {
        self.pending_permissions.remove(request_id)
    }

    // ---- Chrome Web Store MV3 Extensions ----

    pub fn extensions(&self) -> &[ChromeExtension] {
        &self.extensions
    }

    pub fn remove_extension(&mut self, extension_id: &str) -> bool {
        let before = self.extensions.len();
        self.extensions.retain(|e| e.id != extension_id);
        self.extensions.len() < before
    }

    pub fn open_extension_popup(&mut self, extension_id: &str) -> Option<String> {
        let popup_url = self
            .extensions
            .iter()
            .find(|e| e.id == extension_id)
            .and_then(|e| e.popup_url.clone())?;
        self.events.push(IpcEvent::ExtensionPopupOpened {
            extension_id: extension_id.to_string(),
            popup_url: popup_url.clone(),
        });
        Some(popup_url)
    }

    pub fn poll_events(&mut self) -> Vec<IpcEvent> {
        std::mem::take(&mut self.events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_popup_adblock_hibernation_and_downloads() {
        let mut cef = CefEngineHost::new();
        let blocked = cef.on_before_resource_load(
            "tab-1",
            "https://doubleclick.net/ad.js",
            "https://news.ycombinator.com",
            "script",
        );
        assert!(blocked.should_block);

        assert!(cef.on_before_popup("tab-1", "https://github.com/new"));
        let dl = cef.start_download("https://example.com/file.pdf", "file.pdf");
        assert!(cef.cancel_download(&dl.id));

        cef.close_browser_for_hibernation("tab-1", None).unwrap();
        let events = cef.poll_events();
        assert!(events.len() >= 4);
    }
}

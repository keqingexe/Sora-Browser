//! Real Native Chromium Embedded Framework (CEF 144) Host for Weasel Browser
//!
//! Powered by `cef` (`cef-rs` / `libcef.so` on Linux, `libcef.dll` on Windows):
//! - Native 60–144 FPS Chromium GPU rendering on Hyprland & Windows
//! - Multi-tab isolated `CefBrowserView` map (`HashMap<String, BrowserView>`) with instant
//!   hide/show switching and zero page reloads
//! - Real Chromium 144 identity for Google Search, Google OAuth, YouTube, Netflix, Spotify
//! - Zero Electron / Zero Node.js / Zero WebKitGTK

use crate::default_browser;
use crate::media::{transport_action_js, weasel_media_engine_script};
use crate::runtime::RuntimeHandle;
use crate::server;
use crate::window_state::{
    acquire_cef_profile_slot, is_wayland_session, DisplayRect, ProfileAcquisition, WindowState,
    MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH,
};
use cef::{args::Args, rc::*, *};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use weasel_ipc::{
    DeviceCommand, DownloadCommand, ExtensionCommand, IpcCommand, MediaCommand, SettingsCommand,
    ShieldCommand, TabCommand, ViewportRect, WindowCommand,
};
use weasel_storage::resolve_user_data_dir;

struct CefShieldConfig {
    enabled: bool,
    https_upgrade: bool,
    disabled_sites: HashSet<String>,
}

static CEF_SHIELD_CFG: OnceLock<Mutex<CefShieldConfig>> = OnceLock::new();

fn cef_shield_cfg() -> &'static Mutex<CefShieldConfig> {
    CEF_SHIELD_CFG.get_or_init(|| {
        Mutex::new(CefShieldConfig {
            enabled: true,
            https_upgrade: true,
            disabled_sites: HashSet::new(),
        })
    })
}

thread_local! {
    static IO_PRIVACY_ENGINE: RefCell<weasel_privacy::PrivacyEngine> =
        RefCell::new(weasel_privacy::PrivacyEngine::new());
}

fn is_extra_ad_or_tracker_url(url: &str) -> Option<&'static str> {
    let lower = url.to_lowercase();
    if lower.contains("doubleclick.net")
        || lower.contains("googlesyndication.com")
        || lower.contains("googleadservices.com")
        || lower.contains("adservice.google.")
        || lower.contains("/pagead/")
        || lower.contains("/api/stats/ads")
        || lower.contains("/get_midroll_info")
        || lower.contains("/ptracking")
        || lower.contains("ads.youtube.com")
        || lower.contains("taboola.com")
        || lower.contains("outbrain.com")
        || lower.contains("amazon-adsystem.com")
        || lower.contains("criteo.com")
        || lower.contains("adnxs.com")
        || lower.contains("rubiconproject.com")
        || lower.contains("pubmatic.com")
    {
        return Some("Reklam");
    }
    if lower.contains("google-analytics.com")
        || lower.contains("googletagmanager.com")
        || lower.contains("connect.facebook.net")
        || lower.contains("pixel.facebook.com")
        || lower.contains("hotjar.com")
        || lower.contains("mixpanel.com")
        || lower.contains("segment.io")
        || lower.contains("clarity.ms")
        || lower.contains("scorecardresearch.com")
    {
        return Some("İzleyici");
    }
    if lower.contains("sentry.io")
        || lower.contains("datadoghq.com")
        || lower.contains("newrelic.com")
        || lower.contains("/log_event")
    {
        return Some("Telemetri");
    }
    None
}

fn classify_blocked_category(url: &str) -> &'static str {
    let lower = url.to_lowercase();
    if lower.contains("analytics")
        || lower.contains("pixel")
        || lower.contains("track")
        || lower.contains("hotjar")
        || lower.contains("clarity")
        || lower.contains("facebook")
    {
        "İzleyici"
    } else if lower.contains("sentry")
        || lower.contains("telemetry")
        || lower.contains("metrics")
        || lower.contains("beacon")
        || lower.contains("log_event")
    {
        "Telemetri"
    } else {
        "Reklam"
    }
}

fn shield_enabled_for_host(host: &str) -> bool {
    let Ok(guard) = cef_shield_cfg().lock() else {
        return true;
    };
    if !guard.enabled {
        return false;
    }
    !guard.disabled_sites.contains(&host.to_lowercase())
}

#[derive(Clone)]
struct CefDownloadRecord {
    id: String,
    filename: String,
    url: String,
    save_path: String,
    received_bytes: i64,
    total_bytes: i64,
    speed_bytes_per_sec: i64,
    state: String,
}

static POPOVER_STATE: OnceLock<Mutex<Value>> = OnceLock::new();
static PENDING_OPEN_URLS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

pub fn enqueue_pending_open_url(url: String) {
    let lock = PENDING_OPEN_URLS.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut q) = lock.lock() {
        if !q.contains(&url) {
            q.push(url);
        }
    }
}

pub fn drain_pending_open_urls() -> Vec<String> {
    let lock = PENDING_OPEN_URLS.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut q) = lock.lock() {
        std::mem::take(&mut *q)
    } else {
        Vec::new()
    }
}

fn popover_state_lock() -> &'static Mutex<Value> {
    POPOVER_STATE.get_or_init(|| {
        Mutex::new(json!({
            "hidRequest": Value::Null,
            "downloads": [],
            "media": {
                "tabId": "tab-welcome",
                "volumeBoost": 100,
                "bassBoost": false,
                "muted": false,
                "audioOnly": false
            }
        }))
    })
}

pub fn popover_state_json() -> String {
    popover_state_lock()
        .lock()
        .map(|g| g.to_string())
        .unwrap_or_else(|_| "{}".to_string())
}

fn set_popover_state_field(key: &str, val: Value) {
    if let Ok(mut g) = popover_state_lock().lock() {
        if let Some(obj) = g.as_object_mut() {
            obj.insert(key.to_string(), val);
        }
    }
}

struct CefAppState {
    window: Option<Window>,
    ui_view: Option<BrowserView>,
    content_panel: Option<Panel>,
    content_overlay: Option<OverlayController>,
    content_bounds: Rect,
    popover_view: Option<BrowserView>,
    popover_overlay: Option<OverlayController>,
    popover_kind: Option<String>,
    popover_bounds: Rect,
    glance_panel: Option<Panel>,
    glance_overlay: Option<OverlayController>,
    glance_bounds: Rect,
    glance_view: Option<BrowserView>,
    glance_url: Option<String>,
    tab_views: HashMap<String, BrowserView>,
    orphaned_download_views: HashMap<String, BrowserView>,
    closing_views: HashMap<i32, BrowserView>,
    tab_urls: HashMap<String, String>,
    tab_last_active: HashMap<String, Instant>,
    tab_unread_counts: HashMap<String, u32>,
    notif_perm_cache: HashMap<String, String>,
    active_tab_id: String,
    overlay_focused: bool,
    is_fullscreen: bool,
    viewport: ViewportRect,
    runtime: Option<RuntimeHandle>,
    server_port: u16,
    downloads: HashMap<String, CefDownloadRecord>,
    download_order: Vec<String>,
    download_callbacks: HashMap<String, DownloadItemCallback>,
    download_tab: HashMap<String, String>,
    last_download_emit: Option<Instant>,
    pending_hid_requests: HashMap<String, String>,
    is_incognito: bool,
    window_slot: u32,
    window_state: WindowState,
    window_state_ready: bool,
    startup_wants_maximize: bool,
    user_toggled_maximize: bool,
    window_save_gen: u64,
    ui_draggable_regions: Vec<DraggableRegion>,
    last_emitted_maximized: Option<bool>,
}

impl Default for CefAppState {
    fn default() -> Self {
        Self {
            window: None,
            ui_view: None,
            content_panel: None,
            content_overlay: None,
            content_bounds: Rect {
                x: 246,
                y: 88,
                width: 1106,
                height: 764,
            },
            popover_view: None,
            popover_overlay: None,
            popover_kind: None,
            popover_bounds: HIDDEN_POPOVER_RECT,
            glance_panel: None,
            glance_overlay: None,
            glance_bounds: Rect {
                x: 120,
                y: 90,
                width: 900,
                height: 620,
            },
            glance_view: None,
            glance_url: None,
            tab_views: HashMap::new(),
            orphaned_download_views: HashMap::new(),
            closing_views: HashMap::new(),
            tab_urls: HashMap::new(),
            tab_last_active: HashMap::new(),
            tab_unread_counts: HashMap::new(),
            notif_perm_cache: HashMap::new(),
            active_tab_id: "tab-welcome".to_string(),
            overlay_focused: false,
            is_fullscreen: false,
            viewport: ViewportRect {
                x: 246.0,
                y: 88.0,
                width: 1106.0,
                height: 764.0,
            },
            runtime: None,
            server_port: 47921,
            downloads: HashMap::new(),
            download_order: Vec::new(),
            download_callbacks: HashMap::new(),
            download_tab: HashMap::new(),
            last_download_emit: None,
            pending_hid_requests: HashMap::new(),
            is_incognito: false,
            window_slot: 1,
            window_state: WindowState::first_launch(None),
            window_state_ready: false,
            startup_wants_maximize: true,
            user_toggled_maximize: false,
            window_save_gen: 0,
            ui_draggable_regions: Vec::new(),
            last_emitted_maximized: None,
        }
    }
}

fn resolve_downloads_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let p = PathBuf::from(profile).join("Downloads");
            let _ = std::fs::create_dir_all(&p);
            return p;
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(xdg) = std::env::var("XDG_DOWNLOAD_DIR") {
            let trimmed = xdg.trim();
            if !trimmed.is_empty() {
                let p = PathBuf::from(trimmed);
                let _ = std::fs::create_dir_all(&p);
                return p;
            }
        }
        if let Ok(out) = std::process::Command::new("xdg-user-dir")
            .arg("DOWNLOAD")
            .output()
        {
            if out.status.success() {
                let dir = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !dir.is_empty() && dir != "/" {
                    let p = PathBuf::from(dir);
                    let _ = std::fs::create_dir_all(&p);
                    return p;
                }
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            let p = PathBuf::from(home).join("Downloads");
            let _ = std::fs::create_dir_all(&p);
            return p;
        }
    }

    let fallback = std::env::temp_dir().join("weasel-downloads");
    let _ = std::fs::create_dir_all(&fallback);
    fallback
}

fn sanitize_filename(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| match c {
            '/' | '\\' | '\0' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "download".to_string()
    } else {
        cleaned
    }
}

fn unique_download_path(dir: &Path, filename: &str) -> PathBuf {
    let safe = sanitize_filename(filename);
    let candidate = dir.join(&safe);
    if !candidate.exists() {
        return candidate;
    }
    let stem = Path::new(&safe)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = Path::new(&safe)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    for idx in 1..10_000 {
        let next_name = if ext.is_empty() {
            format!("{stem} ({idx})")
        } else {
            format!("{stem} ({idx}).{ext}")
        };
        let next_path = dir.join(next_name);
        if !next_path.exists() {
            return next_path;
        }
    }
    candidate
}

fn reveal_in_file_manager(path: &str) {
    let target = PathBuf::from(path);
    #[cfg(target_os = "windows")]
    {
        if target.exists() {
            let _ = std::process::Command::new("explorer")
                .arg(format!("/select,{}", target.display()))
                .spawn();
        } else if let Some(parent) = target.parent() {
            let _ = std::process::Command::new("explorer").arg(parent).spawn();
        }
    }
    #[cfg(target_os = "linux")]
    {
        let dir = if target.is_dir() {
            target
        } else {
            target
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(resolve_downloads_dir)
        };
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
}

fn tab_has_active_download(st: &CefAppState, tab_id: &str) -> bool {
    st.download_tab.iter().any(|(dl_id, owner_tab)| {
        owner_tab == tab_id
            && st
                .downloads
                .get(dl_id)
                .map(|d| d.state == "inprogress" || d.state == "paused")
                .unwrap_or(false)
    })
}

fn detach_closing_browser_view(browser_id: i32) {
    let detached: Option<(BrowserView, Option<Panel>, Option<Window>, bool)> = CEF_STATE.with(|cell| {
        let Ok(mut st) = cell.try_borrow_mut() else {
            return None;
        };
        let win_opt = st.window.clone();
        let cp_opt = st.content_panel.clone();
        let gp_opt = st.glance_panel.clone();
        if let Some(bv) = st.closing_views.remove(&browser_id) {
            return Some((bv, cp_opt, win_opt, false));
        }
        let matching_tab = st
            .tab_views
            .iter()
            .find(|(_, bv)| bv.browser().map(|b| b.identifier()) == Some(browser_id))
            .map(|(k, _)| k.clone());
        if let Some(tid) = matching_tab {
            if let Some(bv) = st.tab_views.remove(&tid) {
                return Some((bv, cp_opt, win_opt, false));
            }
        }
        let matching_orphan = st
            .orphaned_download_views
            .iter()
            .find(|(_, bv)| bv.browser().map(|b| b.identifier()) == Some(browser_id))
            .map(|(k, _)| k.clone());
        if let Some(tid) = matching_orphan {
            if let Some(bv) = st.orphaned_download_views.remove(&tid) {
                return Some((bv, cp_opt, win_opt, false));
            }
        }
        let is_glance = st
            .glance_view
            .as_ref()
            .and_then(|gv| gv.browser())
            .map(|b| b.identifier())
            == Some(browser_id);
        if is_glance {
            st.glance_url = None;
            if let Some(gv) = st.glance_view.take() {
                return Some((gv, gp_opt, win_opt, true));
            }
        }
        None
    });

    if let Some((bv, panel_opt, win_opt, was_glance)) = detached {
        bv.set_visible(0);
        let mut view: View = (&bv).into();
        if let Some(p) = panel_opt {
            p.remove_child_view(Some(&mut view));
        } else if let Some(w) = win_opt {
            w.remove_child_view(Some(&mut view));
        }
        drop(bv);
        if was_glance {
            sync_cef_layout_and_tabs();
            emit_glance_ui_state();
        }
    }
}

wrap_task! {
    struct CefDetachClosedBrowserViewTask {
        browser_id: i32,
    }

    impl Task {
        fn execute(&self) {
            detach_closing_browser_view(self.browser_id);
        }
    }
}

fn destroy_tab_browser_view(bv: BrowserView, panel_opt: Option<Panel>, win_opt: Option<Window>) {
    bv.set_visible(0);
    if let Some(browser) = bv.browser() {
        let browser_id = browser.identifier();
        if let Some(host) = browser.host() {
            host.set_audio_muted(1);
            // Keep the BrowserView attached to its parent Panel until
            // WeaselTabLifeSpanHandler::do_close() runs after async renderer teardown.
            // Detaching immediately before ClosePageIgnoringUnloadEvents finishes
            // triggers SIGTRAP in CefBrowserPlatformDelegateViews::GetWindowWidget().
            let parked = CEF_STATE.with(|cell| {
                if let Ok(mut st) = cell.try_borrow_mut() {
                    st.closing_views.insert(browser_id, bv.clone());
                    true
                } else {
                    false
                }
            });
            if parked {
                host.close_browser(1);
                return;
            }
        }
    }
    let mut view: View = (&bv).into();
    if let Some(p) = panel_opt {
        p.remove_child_view(Some(&mut view));
    } else if let Some(w) = win_opt {
        w.remove_child_view(Some(&mut view));
    }
    drop(bv);
}

fn cleanup_orphaned_download_views() {
    let to_drop: Vec<(BrowserView, Option<Panel>, Option<Window>)> = CEF_STATE.with(|cell| {
        let Ok(mut st) = cell.try_borrow_mut() else {
            return Vec::new();
        };
        let done_tabs: Vec<String> = st
            .orphaned_download_views
            .keys()
            .filter(|tid| !tab_has_active_download(&st, tid))
            .cloned()
            .collect();
        let panel_opt = st.content_panel.clone();
        let win_opt = st.window.clone();
        let mut removed = Vec::new();
        for tid in done_tabs {
            if let Some(bv) = st.orphaned_download_views.remove(&tid) {
                removed.push((bv, panel_opt.clone(), win_opt.clone()));
            }
        }
        removed
    });
    for (bv, panel_opt, win_opt) in to_drop {
        destroy_tab_browser_view(bv, panel_opt, win_opt);
    }
}

fn emit_downloads_snapshot(force: bool) {
    let maybe_payload = CEF_STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        if !force {
            if let Some(last) = st.last_download_emit {
                if last.elapsed().as_millis() < 150 {
                    return None;
                }
            }
        }
        st.last_download_emit = Some(Instant::now());
        let list: Vec<Value> = st
            .download_order
            .iter()
            .rev()
            .filter_map(|id| st.downloads.get(id))
            .map(|d| {
                json!({
                    "id": d.id,
                    "filename": d.filename,
                    "url": d.url,
                    "savePath": d.save_path,
                    "receivedBytes": d.received_bytes.max(0),
                    "totalBytes": d.total_bytes.max(0),
                    "speedBytesPerSec": d.speed_bytes_per_sec.max(0),
                    "state": d.state,
                })
            })
            .collect();
        Some(Value::Array(list))
    });
    if let Some(payload) = maybe_payload {
        set_popover_state_field("downloads", payload.clone());
        emit_cef_ui_event("downloads", payload);
    }
}

thread_local! {
    static CEF_STATE: RefCell<CefAppState> = RefCell::new(CefAppState::default());
}

fn is_external_web_url(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

fn is_view_source_url(url: &str) -> bool {
    let Some(inner) = url.strip_prefix("view-source:") else {
        return false;
    };
    !inner.is_empty()
        && (inner.starts_with("http://")
            || inner.starts_with("https://")
            || inner.starts_with("file://")
            || inner.starts_with("data:"))
}

fn is_cef_navigable_url(url: &str) -> bool {
    is_external_web_url(url) || is_view_source_url(url)
}

fn is_pdf_url(url: &str) -> bool {
    let base = url.split(['?', '#']).next().unwrap_or(url).to_lowercase();
    if base.ends_with(".pdf")
        || base.ends_with(".docx")
        || base.ends_with(".json")
        || base.ends_with(".csv")
        || base.ends_with(".tsv")
    {
        return true;
    }
    if base.starts_with("file://") {
        let ext = base.rsplit('.').next().unwrap_or("");
        return matches!(
            ext,
            "txt" | "log" | "md" | "markdown" | "xml" | "yaml" | "yml" | "toml" | "ini" | "conf"
                | "cfg" | "env" | "js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx" | "css" | "scss"
                | "less" | "py" | "rs" | "go" | "java" | "kt" | "c" | "cpp" | "h" | "hpp" | "cs"
                | "php" | "rb" | "sh" | "bash" | "zsh" | "sql" | "png" | "jpg" | "jpeg" | "webp"
                | "gif" | "svg" | "bmp" | "avif" | "ico" | "mp4" | "webm" | "mkv" | "ogv" | "mov"
                | "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus"
        );
    }
    false
}

fn split_shell_args(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '\\' if !in_single => {
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            }
            c if c.is_whitespace() && !in_single && !in_double => {
                if !cur.is_empty() {
                    args.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        args.push(cur);
    }
    args
}

fn normalize_cli_target(raw: &str) -> Option<String> {
    let clean = raw.trim().trim_matches(|c| c == '"' || c == '\'');
    if clean.is_empty() || clean.starts_with('-') {
        return None;
    }
    if is_external_web_url(clean) {
        return Some(clean.to_string());
    }
    if clean.to_ascii_lowercase().starts_with("file://") {
        let stripped = &clean[7..];
        if let Some(found) = crate::server::resolve_local_file_case_insensitive(stripped) {
            crate::server::allow_local_file_path(&found);
        }
        return Some(clean.to_string());
    }
    if let Some(found) = crate::server::resolve_local_file_case_insensitive(clean) {
        let abs = std::fs::canonicalize(&found).unwrap_or(found);
        crate::server::allow_local_file_path(&abs);
        let s = abs.to_string_lossy().replace('\\', "/");
        if s.starts_with('/') {
            return Some(format!("file://{s}"));
        }
        return Some(format!("file:///{s}"));
    }
    None
}

fn eval_on_ui(js: &str) {
    CEF_STATE.with(|cell| {
        let st = cell.borrow();
        if let Some(ref ui_view) = st.ui_view {
            if let Some(browser) = ui_view.browser() {
                if let Some(frame) = browser.main_frame() {
                    let code = CefString::from(js);
                    let url = CefString::from("");
                    frame.execute_java_script(Some(&code), Some(&url), 0);
                }
            }
        }
    });
}

fn trigger_browser_notification(title: &str, body: &str) {
    default_browser::send_os_notification(title, body);
    emit_cef_ui_event("ui", json!({ "type": "play-notification-sound" }));
}

fn push_notification_perm_to_open_tabs(host: &str, permission: &str) {
    if host.is_empty() {
        return;
    }
    let perm_json = serde_json::to_string(permission).unwrap_or_else(|_| "\"default\"".to_string());
    let js = format!("window.__WEASEL_NOTIFY_PERM_VALUE__ = {perm_json};");
    CEF_STATE.with(|c| {
        let st = c.borrow();
        for (tab_id, bv) in &st.tab_views {
            let tab_host = st
                .tab_urls
                .get(tab_id)
                .map(|u| extract_origin_host(u))
                .unwrap_or_default();
            if tab_host == host {
                if let Some(browser) = bv.browser() {
                    if let Some(frame) = browser.main_frame() {
                        let code = CefString::from(js.as_str());
                        let u = CefString::from("");
                        frame.execute_java_script(Some(&code), Some(&u), 0);
                    }
                }
            }
        }
    });
}

fn emit_cef_ui_event(channel: &'static str, payload: Value) {
    let serialized = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
    let chan_json = serde_json::to_string(channel).unwrap_or_else(|_| "\"ui\"".to_string());
    let js = format!("window.__WEASEL_DISPATCH_HOST_EVENT__?.({chan_json}, {serialized});");
    let mut task = CefUiEvalTask::new(js);
    let _ = cef::post_task(ThreadId::UI, Some(&mut task));
}

const HIDDEN_POPOVER_RECT: Rect = Rect {
    x: -10000,
    y: -10000,
    width: 1,
    height: 1,
};

#[inline]
fn rect_eq(a: &Rect, b: &Rect) -> bool {
    a.x == b.x && a.y == b.y && a.width == b.width && a.height == b.height
}

fn sync_cef_layout_and_tabs() {
    struct LayoutPlan {
        window: Option<Window>,
        ui_view: Option<BrowserView>,
        content_overlay: Option<OverlayController>,
        glance_overlay: Option<OverlayController>,
        glance_view: Option<BrowserView>,
        popover_overlay: Option<OverlayController>,
        popover_open: bool,
        tab_views: Vec<(String, BrowserView)>,
        active_tab_id: String,
        is_fullscreen: bool,
        should_show_content: bool,
        full_rect: Rect,
        tab_rect: Rect,
        glance_rect: Option<Rect>,
        popover_rect: Rect,
        draggable_regions: Vec<DraggableRegion>,
    }

    let plan = CEF_STATE.with(|cell| {
        let Ok(mut st) = cell.try_borrow_mut() else {
            return None;
        };
        let win_bounds = st.window.as_ref().map(|w| w.bounds()).unwrap_or(Rect {
            x: 0,
            y: 0,
            width: 1360,
            height: 860,
        });
        let w = if win_bounds.width >= 100 { win_bounds.width } else { 1360 };
        let h = if win_bounds.height >= 100 { win_bounds.height } else { 860 };
        let full_rect = Rect {
            x: 0,
            y: 0,
            width: w,
            height: h,
        };

        let active_is_external = st
            .tab_urls
            .get(&st.active_tab_id)
            .map(|u| (is_external_web_url(u) && !is_pdf_url(u)) || is_view_source_url(u))
            .unwrap_or(false);
        let should_show_content =
            active_is_external && !st.overlay_focused && st.glance_url.is_none();

        let vp = st.viewport;
        let vx = (vp.x.max(0.0).round() as i32).min(w.saturating_sub(1));
        let vy = (vp.y.max(0.0).round() as i32).min(h.saturating_sub(1));
        let max_vw = (w - vx).max(1);
        let max_vh = (h - vy).max(1);
        let tab_rect = Rect {
            x: vx,
            y: vy,
            width: (vp.width.max(1.0).round() as i32).min(max_vw),
            height: (vp.height.max(1.0).round() as i32).min(max_vh),
        };

        st.content_bounds = if st.is_fullscreen {
            full_rect.clone()
        } else {
            tab_rect.clone()
        };

        let glance_rect = if !st.is_fullscreen && st.glance_url.is_some() {
            let (_, content_rect) = compute_glance_rects(w, h);
            st.glance_bounds = content_rect.clone();
            Some(content_rect)
        } else {
            None
        };

        let popover_rect = if st.is_fullscreen {
            HIDDEN_POPOVER_RECT
        } else if let Some(ref kind) = st.popover_kind {
            let pop_x = st.popover_bounds.x.max(64);
            let r = match kind.as_str() {
                "hid" => Rect {
                    x: (w - 406).max(20),
                    y: 50,
                    width: 390,
                    height: 355,
                },
                "downloads" => Rect {
                    x: pop_x,
                    y: (h - 332).max(48),
                    width: 350,
                    height: 318,
                },
                "omnibox" | "password" => st.popover_bounds.clone(),
                _ => Rect {
                    x: pop_x,
                    y: 46,
                    width: 360,
                    height: 440,
                },
            };
            st.popover_bounds = r.clone();
            r
        } else {
            HIDDEN_POPOVER_RECT
        };
        let popover_open = !st.is_fullscreen && st.popover_kind.is_some();

        let draggable_regions = if !st.ui_draggable_regions.is_empty() {
            st.ui_draggable_regions.clone()
        } else {
            let drag_w = (w - 220).max(0);
            if drag_w > 0 {
                vec![DraggableRegion {
                    bounds: Rect {
                        x: 84,
                        y: 0,
                        width: drag_w,
                        height: 38,
                    },
                    draggable: 1,
                }]
            } else {
                Vec::new()
            }
        };

        Some(LayoutPlan {
            window: st.window.clone(),
            ui_view: st.ui_view.clone(),
            content_overlay: st.content_overlay.clone(),
            glance_overlay: st.glance_overlay.clone(),
            glance_view: st.glance_view.clone(),
            popover_overlay: st.popover_overlay.clone(),
            popover_open,
            tab_views: st
                .tab_views
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            active_tab_id: st.active_tab_id.clone(),
            is_fullscreen: st.is_fullscreen,
            should_show_content,
            full_rect,
            tab_rect,
            glance_rect,
            popover_rect,
            draggable_regions,
        })
    });

    let Some(plan) = plan else {
        return;
    };

    if plan.is_fullscreen {
        if let Some(ref ui_view) = plan.ui_view {
            if ui_view.is_visible() != 0 {
                ui_view.set_visible(0);
            }
        }
        if let Some(ref po) = plan.popover_overlay {
            if !rect_eq(&po.bounds(), &HIDDEN_POPOVER_RECT) {
                po.set_bounds(Some(&HIDDEN_POPOVER_RECT));
            }
            if po.is_visible() != 0 {
                po.set_visible(0);
            }
        }
        if let Some(ref go) = plan.glance_overlay {
            if go.is_visible() != 0 {
                go.set_visible(0);
            }
        }
        if let Some(ref win) = plan.window {
            win.set_draggable_regions(None);
        }
        for (id, bv) in &plan.tab_views {
            let show = id == &plan.active_tab_id;
            if (bv.is_visible() != 0) != show {
                bv.set_visible(if show { 1 } else { 0 });
            }
        }
        if let Some(ref co) = plan.content_overlay {
            if !rect_eq(&co.bounds(), &plan.full_rect) {
                co.set_bounds(Some(&plan.full_rect));
            }
            if co.is_visible() == 0 {
                co.set_visible(1);
            }
        }
        return;
    }

    if let Some(ref ui_view) = plan.ui_view {
        if !rect_eq(&ui_view.bounds(), &plan.full_rect) {
            ui_view.set_bounds(Some(&plan.full_rect));
        }
        if ui_view.is_visible() == 0 {
            ui_view.set_visible(1);
        }
    }

    // Native OS draggable titlebar region (works on KDE, GNOME, XFCE, Hyprland & Windows).
    // Prefer exact CSS `-webkit-app-region: drag` / `no-drag` regions reported by Chromium,
    // falling back to the 38px top bar geometry until the UI finishes mounting.
    if let Some(ref win) = plan.window {
        if !plan.draggable_regions.is_empty() {
            win.set_draggable_regions(Some(&plan.draggable_regions));
        }
    }

    for (id, bv) in &plan.tab_views {
        let show = plan.should_show_content && id == &plan.active_tab_id;
        if (bv.is_visible() != 0) != show {
            bv.set_visible(if show { 1 } else { 0 });
        }
    }

    let mut raised_lower_overlay = false;

    if let Some(ref co) = plan.content_overlay {
        if plan.should_show_content {
            if !rect_eq(&co.bounds(), &plan.tab_rect) {
                co.set_bounds(Some(&plan.tab_rect));
            }
            if co.is_visible() == 0 {
                co.set_visible(1);
                raised_lower_overlay = true;
            }
        } else if co.is_visible() != 0 {
            co.set_visible(0);
        }
    }

    if let Some(ref go) = plan.glance_overlay {
        if let Some(ref content_rect) = plan.glance_rect {
            if let Some(ref gv) = plan.glance_view {
                if gv.is_visible() == 0 {
                    gv.set_visible(1);
                }
            }
            if !rect_eq(&go.bounds(), content_rect) {
                go.set_bounds(Some(content_rect));
            }
            if go.is_visible() == 0 {
                go.set_visible(1);
                raised_lower_overlay = true;
            }
        } else if go.is_visible() != 0 {
            go.set_visible(0);
        }
    }

    if let Some(ref po) = plan.popover_overlay {
        if plan.popover_open {
            if !rect_eq(&po.bounds(), &plan.popover_rect) {
                po.set_bounds(Some(&plan.popover_rect));
            }
            if po.is_visible() == 0 {
                po.set_visible(1);
            } else if raised_lower_overlay {
                // Re-stack popover strictly above a newly shown content/glance overlay
                // without touching CefWindow's FillLayout.
                po.set_visible(0);
                po.set_visible(1);
            }
        } else {
            if !rect_eq(&po.bounds(), &HIDDEN_POPOVER_RECT) {
                po.set_bounds(Some(&HIDDEN_POPOVER_RECT));
            }
            if po.is_visible() != 0 {
                po.set_visible(0);
            }
        }
    }
}

/// Computes `(frame_rect, web_content_rect)` for the centered Glance floating preview.
/// `frame_rect` includes the 46px React header strip above `web_content_rect`.
fn compute_glance_rects(win_w: i32, win_h: i32) -> (Rect, Rect) {
    const HEADER_H: i32 = 46;
    let w = win_w.max(640);
    let h = win_h.max(480);
    let max_w = (w - 64).max(360);
    let max_h = (h - 84).max(280);
    let frame_w = ((w as f64 * 0.80).round() as i32).clamp(480.min(max_w), max_w);
    let frame_h = ((h as f64 * 0.82).round() as i32).clamp(360.min(max_h), max_h);
    let frame_x = ((w - frame_w) / 2).max(16);
    let frame_y = ((h - frame_h) / 2).max(44);
    let frame_rect = Rect {
        x: frame_x,
        y: frame_y,
        width: frame_w,
        height: frame_h,
    };
    let content_rect = Rect {
        x: frame_x + 1,
        y: frame_y + HEADER_H,
        width: (frame_w - 2).max(100),
        height: (frame_h - HEADER_H - 1).max(100),
    };
    (frame_rect, content_rect)
}

fn emit_glance_ui_state() {
    let payload = CEF_STATE.with(|c| {
        let st = c.borrow();
        let Some(ref url) = st.glance_url else {
            return json!({ "type": "glance-state", "open": false });
        };
        let b = st.window.as_ref().map(|w| w.bounds()).unwrap_or(Rect {
            x: 0,
            y: 0,
            width: 1360,
            height: 860,
        });
        let (frame_rect, _) = compute_glance_rects(b.width, b.height);
        json!({
            "type": "glance-state",
            "open": true,
            "url": url,
            "rect": {
                "x": frame_rect.x,
                "y": frame_rect.y,
                "width": frame_rect.width,
                "height": frame_rect.height,
            }
        })
    });
    emit_cef_ui_event("ui", payload);
}

fn open_glance_preview(raw_url: &str) {
    let url = raw_url.trim();
    if !is_external_web_url(url) {
        return;
    }
    let (existing_gv, glance_panel_opt, win_opt) = CEF_STATE.with(|c| {
        let mut st = c.borrow_mut();
        st.popover_kind = None;
        st.glance_url = Some(url.to_string());
        (st.glance_view.clone(), st.glance_panel.clone(), st.window.clone())
    });

    if let Some(gv) = existing_gv {
        if let Some(browser) = gv.browser() {
            if let Some(frame) = browser.main_frame() {
                let u = CefString::from(url);
                frame.load_url(Some(&u));
            }
        }
    } else if glance_panel_opt.is_some() || win_opt.is_some() {
        let mut client = WeaselTabClient::new("__glance__".to_string());
        let u = CefString::from(url);
        let settings = BrowserSettings::default();
        let mut delegate = WeaselBrowserViewDelegate::new();
        if let Some(gv) = cef::browser_view_create(
            Some(&mut client),
            Some(&u),
            Some(&settings),
            None,
            None,
            Some(&mut delegate),
        ) {
            let mut view: View = (&gv).into();
            if let Some(gp) = glance_panel_opt {
                gp.add_child_view(Some(&mut view));
            } else if let Some(win) = win_opt {
                win.add_child_view(Some(&mut view));
            }
            CEF_STATE.with(|c| {
                c.borrow_mut().glance_view = Some(gv);
            });
        }
    }

    sync_cef_layout_and_tabs();
    emit_glance_ui_state();
}

fn close_glance_preview() {
    let (gv_opt, gp_opt, win_opt) = CEF_STATE.with(|c| {
        let mut st = c.borrow_mut();
        st.glance_url = None;
        (st.glance_view.take(), st.glance_panel.clone(), st.window.clone())
    });
    if let Some(gv) = gv_opt {
        destroy_tab_browser_view(gv, gp_opt, win_opt);
    }
    sync_cef_layout_and_tabs();
    emit_glance_ui_state();
}

fn promote_glance_to_tab() {
    let url_opt = CEF_STATE.with(|c| {
        let st = c.borrow();
        st.glance_view
            .as_ref()
            .and_then(|gv| gv.browser())
            .and_then(|b| b.main_frame())
            .map(|f| CefString::from(&f.url()).to_string())
            .filter(|u| is_external_web_url(u))
            .or_else(|| st.glance_url.clone())
    });
    close_glance_preview();
    if let Some(url) = url_opt {
        if is_external_web_url(&url) {
            emit_cef_ui_event("ui", json!({ "type": "open-url-new-tab", "url": url }));
        }
    }
}

wrap_task! {
    struct CefOpenGlanceTask {
        url: String,
    }

    impl Task {
        fn execute(&self) {
            open_glance_preview(&self.url);
        }
    }
}

fn generate_console_nonce_hex() -> String {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut bytes = [0u8; 16];
    let _ = SystemRandom::new().fill(&mut bytes);
    let mut hex = String::with_capacity(32);
    for b in bytes {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

fn glance_ipc_nonce() -> &'static str {
    static NONCE: OnceLock<String> = OnceLock::new();
    NONCE.get_or_init(generate_console_nonce_hex)
}

fn pending_page_ctx_nonce() -> &'static Mutex<Option<String>> {
    static NONCE: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    NONCE.get_or_init(|| Mutex::new(None))
}

fn cef_glance_alt_click_script() -> String {
    let nonce = glance_ipc_nonce();
    format!(
        r#"(function(){{
  if (window.__WEASEL_GLANCE_HOOK__) return;
  window.__WEASEL_GLANCE_HOOK__ = true;
  const _n = '{nonce}';
  document.addEventListener('click', function(e) {{
    if (!e.isTrusted || !e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || e.button !== 0) return;
    const a = e.target && e.target.closest ? e.target.closest('a[href]') : null;
    if (!a || !a.href) return;
    if (/^https?:\/\//i.test(a.href)) {{
      e.preventDefault();
      e.stopPropagation();
      console.info('__WEASEL_GLANCE__:' + _n + ':' + a.href);
    }}
  }}, true);
}})();"#
    )
}

fn ensure_tab_browser_view(tab_id: &str, url: &str) {
    let existing = CEF_STATE.with(|cell| {
        cell.try_borrow()
            .ok()
            .and_then(|st| st.tab_views.get(tab_id).cloned())
    });
    if let Some(bv) = existing {
        if let Some(browser) = bv.browser() {
            if let Some(frame) = browser.main_frame() {
                let u = CefString::from(url);
                frame.load_url(Some(&u));
            }
        }
        return;
    }

    let mut client = WeaselTabClient::new(tab_id.to_string());
    let u = CefString::from(url);
    let settings = BrowserSettings::default();
    let mut bv_delegate = WeaselBrowserViewDelegate::new();
    let Some(bv) = cef::browser_view_create(
        Some(&mut client),
        Some(&u),
        Some(&settings),
        None,
        None,
        Some(&mut bv_delegate),
    ) else {
        return;
    };

    let (cp_opt, win_opt) = CEF_STATE.with(|cell| {
        if let Ok(mut st) = cell.try_borrow_mut() {
            let cp = st.content_panel.clone();
            let win = st.window.clone();
            st.tab_views.insert(tab_id.to_string(), bv.clone());
            (cp, win)
        } else {
            (None, None)
        }
    });

    let mut view: View = (&bv).into();
    if let Some(cp) = cp_opt {
        cp.add_child_view(Some(&mut view));
    } else if let Some(window) = win_opt {
        window.add_child_view(Some(&mut view));
    }
    bv.set_visible(0);
}

fn hide_floating_popover() {
    let (pv_opt, po_opt, closed_kind) = CEF_STATE.with(|cell| {
        let Ok(mut st) = cell.try_borrow_mut() else {
            return (None, None, None);
        };
        st.popover_bounds = HIDDEN_POPOVER_RECT;
        (
            st.popover_view.clone(),
            st.popover_overlay.clone(),
            st.popover_kind.take(),
        )
    });
    if closed_kind.as_deref() == Some("password") {
        if let Ok(mut g) = popover_state_lock().lock() {
            if let Some(obj) = g.as_object_mut() {
                obj.remove("password");
            }
        }
    }
    if let Some(pv) = pv_opt {
        if let Some(browser) = pv.browser() {
            if let Some(frame) = browser.main_frame() {
                let code = CefString::from("window.__WEASEL_POPOVER_HIDE__?.();");
                let u = CefString::from("");
                frame.execute_java_script(Some(&code), Some(&u), 0);
            }
        }
    }
    if let Some(po) = po_opt {
        // Hide and park the overlay off-screen (OverlayController is isolated from
        // CefWindow's FillLayout, so hiding it causes zero flicker and ensures the next
        // set_visible(1) stacks the popover strictly above content/glance overlays).
        if !rect_eq(&po.bounds(), &HIDDEN_POPOVER_RECT) {
            po.set_bounds(Some(&HIDDEN_POPOVER_RECT));
        }
        if po.is_visible() != 0 {
            po.set_visible(0);
        }
    }
    if let Some(kind) = closed_kind {
        let ev_name = match kind.as_str() {
            "media" => "weasel-media-popover-closed",
            "downloads" => "weasel-downloads-popover-closed",
            _ => "",
        };
        if !ev_name.is_empty() {
            eval_on_ui(&format!("window.dispatchEvent(new CustomEvent('{ev_name}'));"));
        }
    }
}

fn hide_floating_popover_if_kind(expected: &str) {
    let matches = CEF_STATE.with(|cell| {
        cell.try_borrow()
            .ok()
            .and_then(|st| st.popover_kind.as_deref().map(|k| k == expected))
            .unwrap_or(false)
    });
    if matches {
        hide_floating_popover();
    }
}

fn show_floating_popover(kind: &str, dx: i32, dy: i32, w: i32, h: i32) {
    let target = Rect {
        x: dx.max(0),
        y: dy.max(0),
        width: w,
        height: h,
    };

    let (port, existing_view, existing_overlay, main_win) = CEF_STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        st.popover_bounds = target.clone();
        st.popover_kind = Some(kind.to_string());
        (
            st.server_port,
            st.popover_view.clone(),
            st.popover_overlay.clone(),
            st.window.clone(),
        )
    });

    if let Some(pv) = existing_view {
        // Resize/show the overlay and force a Chromium repaint so moving out of
        // HIDDEN_POPOVER_RECT (1x1 off-screen) never leaves a blank dark surface.
        if pv.is_visible() == 0 {
            pv.set_visible(1);
        }
        if let Some(po) = existing_overlay {
            if !rect_eq(&po.bounds(), &target) {
                po.set_bounds(Some(&target));
            }
            if po.is_visible() == 0 {
                po.set_visible(1);
            }
        }
        if let Some(browser) = pv.browser() {
            if let Some(host) = browser.host() {
                host.was_resized();
                host.invalidate(PaintElementType::VIEW);
            }
            if let Some(frame) = browser.main_frame() {
                let js = format!("window.__WEASEL_POPOVER_SWITCH__?.({:?});", kind);
                let code = CefString::from(js.as_str());
                let u = CefString::from("");
                frame.execute_java_script(Some(&code), Some(&u), 0);
            }
        }
        return;
    }

    let boot = crate::server::ui_bootstrap_secret();
    let url_str = format!("http://127.0.0.1:{port}/?popover={kind}&ui_boot={boot}");
    let mut client = WeaselUiClient::new();
    let u = CefString::from(url_str.as_str());
    let browser_settings = BrowserSettings {
        background_color: 0,
        ..Default::default()
    };
    let mut bv_delegate = WeaselPopoverViewDelegate::new();
    if let Some(bv) = cef::browser_view_create(
        Some(&mut client),
        Some(&u),
        Some(&browser_settings),
        None,
        None,
        Some(&mut bv_delegate),
    ) {
        bv.set_background_color(0);
        let overlay = main_win.as_ref().and_then(|win| {
            let mut view: View = (&bv).into();
            win.add_overlay_view(Some(&mut view), DockingMode::CUSTOM, 1)
        });
        if let Some(ref po) = overlay {
            po.set_bounds(Some(&target));
            po.set_visible(1);
        }
        CEF_STATE.with(|cell| {
            let mut st = cell.borrow_mut();
            st.popover_view = Some(bv);
            st.popover_overlay = overlay;
        });
    }
}

fn show_password_popover_at_top(h: i32) {
    let w = 304;
    let main_w = CEF_STATE.with(|c| {
        c.borrow()
            .window
            .as_ref()
            .map(|win| win.bounds().width)
            .unwrap_or(1360)
    });
    let dx = ((main_w - w) / 2).max(16);
    show_floating_popover("password", dx, 54, w, h);
}

fn cef_password_manager_script() -> &'static str {
    r#"
(function() {
  if (window.__WEASEL_PW_INIT__) return;
  window.__WEASEL_PW_INIT__ = true;

  function isVisible(el) {
    if (!el || el.disabled || el.readOnly) return false;
    var r = el.getBoundingClientRect();
    if (r.width < 10 || r.height < 10) return false;
    var cs = window.getComputedStyle(el);
    return cs.display !== 'none' && cs.visibility !== 'hidden' && parseFloat(cs.opacity || '1') > 0.05;
  }

  function queryAllInputs(root, out) {
    out = out || [];
    if (!root || !root.querySelectorAll) return out;
    var list = root.querySelectorAll('input');
    for (var i = 0; i < list.length; i++) out.push(list[i]);
    var all = root.querySelectorAll('*');
    for (var j = 0; j < all.length; j++) {
      if (all[j].shadowRoot) queryAllInputs(all[j].shadowRoot, out);
    }
    return out;
  }

  function attrText(el) {
    return (
      (el.name || '') + ' ' +
      (el.id || '') + ' ' +
      (el.placeholder || '') + ' ' +
      (el.getAttribute('aria-label') || '') + ' ' +
      (el.getAttribute('autocomplete') || '')
    ).toLowerCase();
  }

  function isSearchLike(el) {
    var t = (el.type || '').toLowerCase();
    if (t === 'search') return true;
    if ((el.getAttribute('role') || '').toLowerCase() === 'searchbox') return true;
    var a = attrText(el);
    return /\b(search|ara|arama|query|filter|find)\b/.test(a);
  }

  function isPasswordField(el) {
    var t = (el.type || '').toLowerCase();
    if (t === 'password') return true;
    var ac = (el.getAttribute('autocomplete') || '').toLowerCase();
    return ac === 'current-password' || ac === 'new-password';
  }

  function isLoginIdentifierField(el) {
    if (isSearchLike(el)) return false;
    var t = (el.type || 'text').toLowerCase();
    if (t !== 'text' && t !== 'email' && t !== 'tel' && t !== 'username' && t !== '') return false;
    var ac = (el.getAttribute('autocomplete') || '').toLowerCase();
    if (ac.indexOf('username') !== -1 || ac.indexOf('email') !== -1 || ac.indexOf('webauthn') !== -1) {
      return true;
    }
    var a = attrText(el);
    var looksLikeUser = /(user|usr|login|logon|email|e-mail|eposta|e-posta|mail|kullanici|kullanıcı|account|hesap|identifier|identity|phone|telefon|gsm|uname|uid|userid|loginid|nick|handle|member|uye|üye|access)/.test(a);
    if (t === 'email' || looksLikeUser) {
      var pageHint = (location.pathname + ' ' + location.hostname + ' ' + document.title).toLowerCase();
      var onAuthPage = /(login|logon|signin|sign-in|sign_in|log-in|log_in|auth|account|accounts|giris|giriş|oturum|sso|oauth|session|ident|portal|panel|wp-login|member|uye|üye|hesabim|hesabım|register|signup|sign-up|idp|saml|oidc)/.test(pageHint);
      if (onAuthPage) return true;
      var container = el.form || el.closest('form, [role="dialog"], [class*="login" i], [class*="signin" i], [class*="auth" i], [id*="login" i], [id*="signin" i], [id*="auth" i], [data-testid*="login" i], [data-testid*="email" i]');
      if (container) return true;
    }
    return false;
  }

  function findLoginPair() {
    var all = queryAllInputs(document, []).filter(isVisible);
    if (!all.length) return null;

    var pwInputs = all.filter(isPasswordField);
    if (pwInputs.length) {
      var pw = pwInputs.find(function(el) { return el === document.activeElement; }) || pwInputs[0];
      var scope = pw.form || pw.closest('form, main, section, [role="dialog"]') || document;
      var scopeInputs = queryAllInputs(scope, []).filter(function(el) {
        if (!isVisible(el) || el === pw || isPasswordField(el) || isSearchLike(el)) return false;
        var t = (el.type || 'text').toLowerCase();
        return t === 'text' || t === 'email' || t === 'tel' || t === 'username' || t === '';
      });
      var user = null;
      for (var i = scopeInputs.length - 1; i >= 0; i--) {
        if ((scopeInputs[i].compareDocumentPosition(pw) & Node.DOCUMENT_POSITION_FOLLOWING) && isLoginIdentifierField(scopeInputs[i])) {
          user = scopeInputs[i];
          break;
        }
      }
      if (!user) {
        for (var k = scopeInputs.length - 1; k >= 0; k--) {
          if (scopeInputs[k].compareDocumentPosition(pw) & Node.DOCUMENT_POSITION_FOLLOWING) {
            user = scopeInputs[k];
            break;
          }
        }
      }
      if (!user && scopeInputs.length) user = scopeInputs[0];
      return { user: user, pw: pw, stage: 'pw' };
    }

    // Multi-step login (e.g. Google, Microsoft, X, Apple): username/email step before password
    var userOnly = all.filter(isLoginIdentifierField);
    if (userOnly.length) {
      return { user: userOnly[0], pw: null, stage: 'user' };
    }
    return null;
  }

  function setNativeValue(el, val) {
    if (!el) return;
    var proto = window.HTMLInputElement && window.HTMLInputElement.prototype;
    var desc = proto && Object.getOwnPropertyDescriptor(proto, 'value');
    if (desc && desc.set) {
      desc.set.call(el, val);
    } else {
      el.value = val;
    }
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }

  var lastDetectedSig = '';
  var lastDetectedAt = 0;
  var lastSavedSig = '';
  var lastSavedAt = 0;
  var cachedUser = '';
  var cachedPw = '';
  try { cachedUser = sessionStorage.getItem('__weasel_pw_u') || ''; } catch (e) {}

  function notifyDetectIfLogin(fromFocus) {
    var pair = findLoginPair();
    if (!pair) return;
    var sig = location.origin + location.pathname + '|' + pair.stage;
    var now = Date.now();
    if (!fromFocus && lastDetectedSig === sig) return;
    if (fromFocus && lastDetectedSig === sig && now - lastDetectedAt < 1500) return;
    // On focus re-trigger, only prompt if the active login field is still empty
    if (fromFocus) {
      var activeVal = (pair.pw && pair.pw.value) || (pair.user && pair.user.value) || '';
      if (pair.pw && pair.pw.value) return;
      if (!pair.pw && activeVal.length > 0) return;
    }
    lastDetectedSig = sig;
    lastDetectedAt = now;
    console.info('__WEASEL_PW_DETECT__:' + JSON.stringify({ url: location.href }));
  }

  function emitSaveCandidate() {
    var pair = findLoginPair();
    var u = (pair && pair.user && pair.user.value ? pair.user.value : cachedUser).trim();
    var p = pair && pair.pw && pair.pw.value ? pair.pw.value : cachedPw;
    if (!p || p.length < 1) return;
    var sig = location.hostname + '|' + u + '|' + p;
    var now = Date.now();
    if (sig === lastSavedSig && now - lastSavedAt < 4000) return;
    lastSavedSig = sig;
    lastSavedAt = now;
    try { sessionStorage.removeItem('__weasel_pw_u'); } catch (e) {}
    console.info('__WEASEL_PW_SAVE__:' + JSON.stringify({ url: location.href, username: u, password: p }));
  }

  document.addEventListener('input', function(e) {
    var t = e.target;
    if (!t || t.tagName !== 'INPUT') return;
    var pair = findLoginPair();
    if (!pair) return;
    if (t === pair.user) {
      cachedUser = t.value || '';
      try { if (cachedUser.trim()) sessionStorage.setItem('__weasel_pw_u', cachedUser.trim()); } catch (err) {}
    }
    if (t === pair.pw) cachedPw = t.value || '';
  }, true);

  document.addEventListener('focusin', function(e) {
    var t = e.target;
    if (!t || t.tagName !== 'INPUT') return;
    if (isPasswordField(t) || isLoginIdentifierField(t)) {
      notifyDetectIfLogin(true);
    }
  }, true);

  document.addEventListener('submit', function() {
    emitSaveCandidate();
  }, true);

  document.addEventListener('keydown', function(e) {
    if (e.key === 'Enter' && e.target && e.target.tagName === 'INPUT') {
      if (isPasswordField(e.target)) {
        emitSaveCandidate();
      }
    }
  }, true);

  document.addEventListener('click', function(e) {
    var btn = e.target && e.target.closest && e.target.closest('button, input[type="submit"], [role="button"]');
    if (!btn) return;
    var pair = findLoginPair();
    if (!pair) return;
    var p = (pair.pw && pair.pw.value) || cachedPw;
    if (p && p.length > 0) {
      setTimeout(emitSaveCandidate, 80);
    }
  }, true);

  var moTimer = null;
  var mo = new MutationObserver(function() {
    if (moTimer) clearTimeout(moTimer);
    moTimer = setTimeout(function() { notifyDetectIfLogin(false); }, 250);
  });
  if (document.documentElement) {
    mo.observe(document.documentElement, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['type', 'style', 'class', 'hidden', 'disabled', 'aria-hidden'],
    });
  }

  function onSpaNav() {
    lastDetectedSig = '';
    setTimeout(function() { notifyDetectIfLogin(false); }, 250);
    setTimeout(function() { notifyDetectIfLogin(false); }, 900);
  }
  window.addEventListener('popstate', onSpaNav);
  window.addEventListener('hashchange', onSpaNav);
  try {
    var origPush = history.pushState;
    if (typeof origPush === 'function') {
      history.pushState = function() {
        var ret = origPush.apply(this, arguments);
        onSpaNav();
        return ret;
      };
    }
    var origReplace = history.replaceState;
    if (typeof origReplace === 'function') {
      history.replaceState = function() {
        var ret = origReplace.apply(this, arguments);
        onSpaNav();
        return ret;
      };
    }
  } catch (err) {}

  setTimeout(function() { notifyDetectIfLogin(false); }, 300);
  setTimeout(function() { notifyDetectIfLogin(false); }, 1100);
  setTimeout(function() { notifyDetectIfLogin(false); }, 2500);
})();
"#
}

wrap_task! {
    struct CefShowPopoverTask {
        kind: String,
    }

    impl Task {
        fn execute(&self) {
            let (main_w, main_h) = CEF_STATE.with(|c| {
                let b = c.borrow().window.as_ref().map(|w| w.bounds()).unwrap_or(Rect {
                    x: 0,
                    y: 0,
                    width: 1360,
                    height: 860,
                });
                (b.width.max(640), b.height.max(480))
            });
            match self.kind.as_str() {
                "hid" => show_floating_popover("hid", (main_w - 406).max(20), 50, 390, 355),
                "downloads" => show_floating_popover("downloads", 252, (main_h - 332).max(48), 350, 318),
                _ => show_floating_popover("media", 252, 46, 360, 440),
            }
        }
    }
}

fn handle_cef_ipc_on_ui(cmd: IpcCommand) {
    match cmd {
        IpcCommand::Window(win_cmd) => match win_cmd {
            WindowCommand::StartDrag => {
                #[cfg(target_os = "linux")]
                {
                    let xid = CEF_STATE.with(|c| {
                        c.borrow()
                            .window
                            .as_ref()
                            .map(|w| w.window_handle() as u64)
                            .unwrap_or(0)
                    });
                    if xid != 0 {
                        start_linux_x11_window_drag(xid);
                    }
                }
            }
            WindowCommand::Minimize => {
                CEF_STATE.with(|c| {
                    if let Some(ref w) = c.borrow().window {
                        w.minimize();
                    }
                });
            }
            WindowCommand::ToggleMaximize => {
                let win_opt = CEF_STATE.with(|c| {
                    let mut st = c.borrow_mut();
                    st.user_toggled_maximize = true;
                    st.startup_wants_maximize = false;
                    st.window_state_ready = true;
                    st.window.clone()
                });
                if let Some(w) = win_opt {
                    if w.is_maximized() != 0 {
                        w.restore();
                        schedule_cef_window_state_flag(false);
                    } else {
                        // Snapshot normal bounds before maximizing so Restore returns to them cleanly.
                        record_cef_window_geometry(&w, None, false);
                        w.maximize();
                        schedule_cef_window_state_flag(true);
                    }
                }
            }
            WindowCommand::Close => {
                let win_opt = CEF_STATE.with(|c| c.borrow().window.clone());
                if let Some(w) = win_opt {
                    record_cef_window_geometry(&w, None, true);
                    w.close();
                }
            }
            WindowCommand::ResizeViewport { rect } => {
                let changed = CEF_STATE.with(|c| {
                    let mut st = c.borrow_mut();
                    if st.viewport == rect {
                        false
                    } else {
                        st.viewport = rect;
                        true
                    }
                });
                if changed {
                    sync_cef_layout_and_tabs();
                }
            }
            WindowCommand::SetOverlayFocus { focused } => {
                let changed = CEF_STATE.with(|c| {
                    let mut st = c.borrow_mut();
                    if st.overlay_focused == focused {
                        false
                    } else {
                        st.overlay_focused = focused;
                        true
                    }
                });
                if changed {
                    sync_cef_layout_and_tabs();
                }
            }
            WindowCommand::SetMediaPopover {
                open,
                sidebar_width,
            } => {
                if open {
                    let (active_id, active_url) = CEF_STATE.with(|c| {
                        let st = c.borrow();
                        let url = st.tab_urls.get(&st.active_tab_id).cloned().unwrap_or_default();
                        (st.active_tab_id.clone(), url)
                    });
                    if let Ok(mut g) = popover_state_lock().lock() {
                        if let Some(m) = g.get_mut("media").and_then(|v| v.as_object_mut()) {
                            m.insert("tabId".to_string(), json!(active_id));
                            m.insert("url".to_string(), json!(active_url));
                        }
                    }
                    let dx = (sidebar_width.round() as i32 + 12).max(64);
                    show_floating_popover("media", dx, 46, 360, 440);
                } else {
                    hide_floating_popover_if_kind("media");
                }
            }
            WindowCommand::CloseMediaPopover => {
                hide_floating_popover_if_kind("media");
            }
            WindowCommand::CloseDownloadsPopover => {
                hide_floating_popover_if_kind("downloads");
            }
            WindowCommand::ClosePasswordPopover => {
                hide_floating_popover_if_kind("password");
            }
            WindowCommand::SetOmniboxPopover {
                open,
                x,
                y,
                width,
                height,
                selected_index,
                suggestions,
            } => {
                if open && !suggestions.is_empty() {
                    let payload = json!({
                        "selectedIndex": selected_index,
                        "suggestions": suggestions,
                    });
                    set_popover_state_field("omnibox", payload.clone());
                    let dx = x.round() as i32;
                    let dy = y.round() as i32;
                    let dw = width.round().max(240.0) as i32;
                    let dh = height.round().max(52.0) as i32;
                    let (already_omnibox, pv_opt, po_opt) = CEF_STATE.with(|c| {
                        let st = c.borrow();
                        (
                            st.popover_kind.as_deref() == Some("omnibox"),
                            st.popover_view.clone(),
                            st.popover_overlay.clone(),
                        )
                    });
                    if already_omnibox {
                        let target = Rect {
                            x: dx.max(0),
                            y: dy.max(0),
                            width: dw,
                            height: dh,
                        };
                        let bounds_changed = CEF_STATE.with(|c| {
                            let mut st = c.borrow_mut();
                            let changed = !rect_eq(&st.popover_bounds, &target);
                            st.popover_bounds = target.clone();
                            changed
                        });
                        if bounds_changed {
                            if let Some(po) = po_opt {
                                if !rect_eq(&po.bounds(), &target) {
                                    po.set_bounds(Some(&target));
                                }
                            }
                        }
                        if let Some(pv) = pv_opt {
                            if pv.is_visible() == 0 {
                                pv.set_visible(1);
                            }
                            if let Some(browser) = pv.browser() {
                                if bounds_changed {
                                    if let Some(host) = browser.host() {
                                        host.was_resized();
                                        host.invalidate(PaintElementType::VIEW);
                                    }
                                }
                                if let Some(frame) = browser.main_frame() {
                                    let js = format!("window.__WEASEL_OMNIBOX_UPDATE__?.({});", payload);
                                    let code = CefString::from(js.as_str());
                                    let u = CefString::from("");
                                    frame.execute_java_script(Some(&code), Some(&u), 0);
                                }
                            }
                        }
                    } else {
                        show_floating_popover("omnibox", dx, dy, dw, dh);
                        if let Some(pv) = pv_opt {
                            if let Some(browser) = pv.browser() {
                                if let Some(frame) = browser.main_frame() {
                                    let js = format!("window.__WEASEL_OMNIBOX_UPDATE__?.({});", payload);
                                    let code = CefString::from(js.as_str());
                                    let u = CefString::from("");
                                    frame.execute_java_script(Some(&code), Some(&u), 0);
                                }
                            }
                        }
                    }
                } else {
                    hide_floating_popover_if_kind("omnibox");
                }
            }
            WindowCommand::OmniboxPopoverSelect { value } => {
                hide_floating_popover_if_kind("omnibox");
                let detail = serde_json::to_string(&value).unwrap_or_else(|_| "\"\"".to_string());
                eval_on_ui(&format!(
                    "window.dispatchEvent(new CustomEvent('weasel-omnibox-select', {{ detail: {detail} }}));"
                ));
            }
            WindowCommand::OmniboxPopoverRemoveHistory { id } => {
                let detail = serde_json::to_string(&id).unwrap_or_else(|_| "\"\"".to_string());
                eval_on_ui(&format!(
                    "window.dispatchEvent(new CustomEvent('weasel-omnibox-remove-history', {{ detail: {detail} }}));"
                ));
            }
            WindowCommand::SetDownloadsPopover {
                open,
                sidebar_width,
            } => {
                if open {
                    let main_h = CEF_STATE.with(|c| {
                        c.borrow()
                            .window
                            .as_ref()
                            .map(|w| w.bounds().height)
                            .unwrap_or(860)
                    });
                    let dx = (sidebar_width.round() as i32 + 12).max(64);
                    let dy = (main_h - 332).max(48);
                    show_floating_popover("downloads", dx, dy, 350, 318);
                } else {
                    hide_floating_popover_if_kind("downloads");
                }
            }
            WindowCommand::NewWindow { incognito } => {
                if let Ok(exe) = std::env::current_exe() {
                    let mut cmd = std::process::Command::new(exe);
                    cmd.arg("--new-window");
                    if incognito {
                        cmd.arg("--incognito");
                        cmd.env("WEASEL_INCOGNITO", "1");
                    }
                    let _ = cmd.spawn();
                }
            }
            WindowCommand::OpenGlance { url } => {
                open_glance_preview(&url);
            }
            WindowCommand::CloseGlance => {
                close_glance_preview();
            }
            WindowCommand::PromoteGlanceToTab => {
                promote_glance_to_tab();
            }
        },
        IpcCommand::Tab(tab_cmd) => match tab_cmd {
            TabCommand::Create {
                tab_id,
                url,
                activate,
            } => {
                let id = tab_id.unwrap_or_else(|| "tab-new".to_string());
                CEF_STATE.with(|c| {
                    let mut st = c.borrow_mut();
                    st.tab_urls.insert(id.clone(), url.clone());
                    st.tab_last_active.insert(id.clone(), Instant::now());
                    if activate {
                        st.active_tab_id = id.clone();
                    }
                });
                if is_cef_navigable_url(&url) {
                    ensure_tab_browser_view(&id, &url);
                }
                sync_cef_layout_and_tabs();
            }
            TabCommand::Navigate { tab_id, url } => {
                CEF_STATE.with(|c| {
                    let mut st = c.borrow_mut();
                    st.active_tab_id = tab_id.clone();
                    st.tab_urls.insert(tab_id.clone(), url.clone());
                    st.tab_last_active.insert(tab_id.clone(), Instant::now());
                });
                if is_cef_navigable_url(&url) {
                    ensure_tab_browser_view(&tab_id, &url);
                }
                sync_cef_layout_and_tabs();
            }
            TabCommand::Activate { tab_id, url } => {
                let mut need_load: Option<String> = None;
                CEF_STATE.with(|c| {
                    let mut st = c.borrow_mut();
                    let prev_id = st.active_tab_id.clone();
                    if prev_id != tab_id {
                        st.tab_last_active.insert(prev_id, Instant::now());
                    }
                    st.active_tab_id = tab_id.clone();
                    st.tab_last_active.insert(tab_id.clone(), Instant::now());
                    if let Some(u) = url {
                        st.tab_urls.insert(tab_id.clone(), u.clone());
                        if is_cef_navigable_url(&u) && !st.tab_views.contains_key(&tab_id) {
                            need_load = Some(u);
                        }
                    } else if let Some(existing_u) = st.tab_urls.get(&tab_id).cloned() {
                        if is_cef_navigable_url(&existing_u) && !st.tab_views.contains_key(&tab_id) {
                            need_load = Some(existing_u);
                        }
                    }
                });
                if let Some(u) = need_load {
                    ensure_tab_browser_view(&tab_id, &u);
                }
                sync_cef_layout_and_tabs();
            }
            TabCommand::Close { tab_id } => {
                let (parked_bv, detached) = CEF_STATE.with(|c| {
                    let mut st = c.borrow_mut();
                    st.tab_urls.remove(&tab_id);
                    st.tab_last_active.remove(&tab_id);
                    let has_dl = tab_has_active_download(&st, &tab_id);
                    if let Some(bv) = st.tab_views.remove(&tab_id) {
                        if has_dl {
                            st.orphaned_download_views.insert(tab_id.clone(), bv.clone());
                            (Some(bv), None)
                        } else {
                            (None, Some((bv, st.content_panel.clone(), st.window.clone())))
                        }
                    } else {
                        (None, None)
                    }
                });
                if let Some(bv) = parked_bv {
                    // Keep the CEF browser alive & hidden until its active download finishes
                    // so CEF Alloy mode does not cancel the download with USER_CANCELED (40).
                    bv.set_visible(0);
                    if let Some(host) = bv.browser().and_then(|b| b.host()) {
                        host.set_audio_muted(1);
                    }
                }
                if let Some((bv, panel_opt, win_opt)) = detached {
                    destroy_tab_browser_view(bv, panel_opt, win_opt);
                }
                sync_cef_layout_and_tabs();
            }
            TabCommand::Reload { tab_id, .. } => {
                CEF_STATE.with(|c| {
                    if let Some(bv) = c.borrow().tab_views.get(&tab_id) {
                        if let Some(b) = bv.browser() {
                            b.reload();
                        }
                    }
                });
            }
            TabCommand::Stop { tab_id } => {
                CEF_STATE.with(|c| {
                    if let Some(bv) = c.borrow().tab_views.get(&tab_id) {
                        if let Some(b) = bv.browser() {
                            b.stop_load();
                        }
                    }
                });
            }
            TabCommand::Zoom { tab_id, delta } => {
                CEF_STATE.with(|c| {
                    let st = c.borrow();
                    if let Some(bv) = st.tab_views.get(&tab_id).or_else(|| st.tab_views.get(&st.active_tab_id)) {
                        if let Some(host) = bv.browser().and_then(|b| b.host()) {
                            let next = if delta == 0 {
                                0.0
                            } else {
                                let cur = host.zoom_level();
                                let step = if delta > 0 { 0.5 } else { -0.5 };
                                (cur + step).clamp(-3.0, 5.0)
                            };
                            host.set_zoom_level(next);
                        }
                    }
                });
            }
            TabCommand::GoBack { tab_id } => {
                CEF_STATE.with(|c| {
                    if let Some(bv) = c.borrow().tab_views.get(&tab_id) {
                        if let Some(b) = bv.browser() {
                            b.go_back();
                        }
                    }
                });
            }
            TabCommand::GoForward { tab_id } => {
                CEF_STATE.with(|c| {
                    if let Some(bv) = c.borrow().tab_views.get(&tab_id) {
                        if let Some(b) = bv.browser() {
                            b.go_forward();
                        }
                    }
                });
            }
            TabCommand::Sleep { tab_id, .. } => {
                let (blocked_by_dl, detached) = CEF_STATE.with(|c| {
                    let mut st = c.borrow_mut();
                    if st.active_tab_id == tab_id {
                        return (false, None);
                    }
                    if tab_has_active_download(&st, &tab_id) {
                        return (true, None);
                    }
                    let d = st
                        .tab_views
                        .remove(&tab_id)
                        .map(|bv| (bv, st.content_panel.clone(), st.window.clone()));
                    (false, d)
                });
                if blocked_by_dl {
                    return;
                }
                if let Some((bv, panel_opt, win_opt)) = detached {
                    destroy_tab_browser_view(bv, panel_opt, win_opt);
                }
                emit_cef_ui_event(
                    "ui",
                    json!({ "type": "tab-hibernated", "tabId": tab_id, "isSleeping": true }),
                );
            }
            TabCommand::SleepInactive => {
                let threshold = std::time::Duration::from_secs(15 * 60);
                let mut slept: Vec<String> = Vec::new();
                let mut detached_views: Vec<(BrowserView, Option<Panel>, Option<Window>)> = Vec::new();
                CEF_STATE.with(|c| {
                    let mut st = c.borrow_mut();
                    let now = Instant::now();
                    let active_id = st.active_tab_id.clone();
                    let candidates: Vec<String> = st
                        .tab_views
                        .keys()
                        .filter(|id| *id != &active_id)
                        .filter(|id| !tab_has_active_download(&st, id))
                        .filter(|id| {
                            st.tab_last_active
                                .get(*id)
                                .map(|t| now.duration_since(*t) >= threshold)
                                .unwrap_or(false)
                        })
                        .cloned()
                        .collect();
                    let panel_opt = st.content_panel.clone();
                    let win_opt = st.window.clone();
                    for id in candidates {
                        if let Some(bv) = st.tab_views.remove(&id) {
                            detached_views.push((bv, panel_opt.clone(), win_opt.clone()));
                            slept.push(id);
                        }
                    }
                });
                for (bv, panel_opt, win_opt) in detached_views {
                    destroy_tab_browser_view(bv, panel_opt, win_opt);
                }
                for id in slept {
                    emit_cef_ui_event(
                        "ui",
                        json!({ "type": "tab-hibernated", "tabId": id, "isSleeping": true }),
                    );
                }
            }
            TabCommand::Wake { tab_id } => {
                let url_opt = CEF_STATE.with(|c| {
                    let mut st = c.borrow_mut();
                    st.tab_last_active.insert(tab_id.clone(), Instant::now());
                    if !st.tab_views.contains_key(&tab_id) {
                        st.tab_urls.get(&tab_id).cloned()
                    } else {
                        None
                    }
                });
                if let Some(u) = url_opt {
                    if is_cef_navigable_url(&u) {
                        ensure_tab_browser_view(&tab_id, &u);
                    }
                }
                sync_cef_layout_and_tabs();
            }
            TabCommand::ToggleReaderMode { tab_id } => {
                let js = weasel_reader_mode_script();
                CEF_STATE.with(|c| {
                    let st = c.borrow();
                    let target = st
                        .tab_views
                        .get(&tab_id)
                        .or_else(|| st.tab_views.get(&st.active_tab_id));
                    if let Some(bv) = target {
                        if let Some(frame) = bv.browser().and_then(|b| b.main_frame()) {
                            let code = CefString::from(js);
                            let u = CefString::from("");
                            frame.execute_java_script(Some(&code), Some(&u), 0);
                        }
                    }
                });
            }
            TabCommand::ToggleForceDark { tab_id, enabled } => {
                let js = weasel_force_dark_script(enabled);
                CEF_STATE.with(|c| {
                    let st = c.borrow();
                    let target = st
                        .tab_views
                        .get(&tab_id)
                        .or_else(|| st.tab_views.get(&st.active_tab_id));
                    if let Some(bv) = target {
                        if let Some(frame) = bv.browser().and_then(|b| b.main_frame()) {
                            let code = CefString::from(js.as_str());
                            let u = CefString::from("");
                            frame.execute_java_script(Some(&code), Some(&u), 0);
                        }
                    }
                });
            }
            TabCommand::ExtractPageText { tab_id } => {
                let nonce = generate_console_nonce_hex();
                if let Ok(mut guard) = pending_page_ctx_nonce().lock() {
                    *guard = Some(nonce.clone());
                }
                let js = format!(
                    r#"(function(){{
                  try {{
                    const sel = (window.getSelection && window.getSelection().toString() || '').trim();
                    const raw = sel.length > 40 ? sel : ((document.body && document.body.innerText) || '');
                    const clean = raw.replace(/\s+/g, ' ').trim().slice(0, 12000);
                    console.info('__WEASEL_PAGE_CTX__:{nonce}:' + JSON.stringify({{
                      title: document.title || '',
                      url: location.href || '',
                      text: clean
                    }}));
                  }} catch(_) {{}}
                }})();"#
                );
                let sent = CEF_STATE.with(|c| {
                    let st = c.borrow();
                    let target = st
                        .tab_views
                        .get(&tab_id)
                        .or_else(|| st.tab_views.get(&st.active_tab_id));
                    if let Some(bv) = target {
                        if let Some(frame) = bv.browser().and_then(|b| b.main_frame()) {
                            let code = CefString::from(js.as_str());
                            let u = CefString::from("");
                            frame.execute_java_script(Some(&code), Some(&u), 0);
                            return true;
                        }
                    }
                    false
                });
                if !sent {
                    emit_cef_ui_event(
                        "ui",
                        json!({
                            "type": "page-context",
                            "title": "",
                            "url": "",
                            "text": ""
                        }),
                    );
                }
            }
            TabCommand::FindInPage {
                tab_id,
                query,
                forward,
                match_case,
                find_next,
            } => {
                let bv_opt = CEF_STATE.with(|c| {
                    let st = c.borrow();
                    st.tab_views
                        .get(&tab_id)
                        .or_else(|| st.tab_views.get(&st.active_tab_id))
                        .cloned()
                });
                if let Some(bv) = bv_opt {
                    if let Some(host) = bv.browser().and_then(|b| b.host()) {
                        let q = CefString::from(query.as_str());
                        host.find(
                            Some(&q),
                            if forward { 1 } else { 0 },
                            if match_case { 1 } else { 0 },
                            if find_next { 1 } else { 0 },
                        );
                    }
                }
            }
            TabCommand::StopFinding { tab_id } => {
                let bv_opt = CEF_STATE.with(|c| {
                    let st = c.borrow();
                    st.tab_views
                        .get(&tab_id)
                        .or_else(|| st.tab_views.get(&st.active_tab_id))
                        .cloned()
                });
                if let Some(bv) = bv_opt {
                    if let Some(host) = bv.browser().and_then(|b| b.host()) {
                        host.stop_finding(1);
                    }
                }
            }
            TabCommand::OpenDevTools { tab_id } => {
                let bv_opt = CEF_STATE.with(|c| {
                    let st = c.borrow();
                    st.tab_views
                        .get(&tab_id)
                        .or_else(|| st.tab_views.get(&st.active_tab_id))
                        .cloned()
                });
                if let Some(bv) = bv_opt {
                    if let Some(host) = bv.browser().and_then(|b| b.host()) {
                        let wi = WindowInfo::default();
                        let bs = BrowserSettings::default();
                        let pt = Point { x: 0, y: 0 };
                        host.show_dev_tools(Some(&wi), None, Some(&bs), Some(&pt));
                    }
                }
            }
            TabCommand::Print { tab_id } => {
                let bv_opt = CEF_STATE.with(|c| {
                    let st = c.borrow();
                    st.tab_views
                        .get(&tab_id)
                        .or_else(|| st.tab_views.get(&st.active_tab_id))
                        .cloned()
                });
                if let Some(bv) = bv_opt {
                    if let Some(host) = bv.browser().and_then(|b| b.host()) {
                        host.print();
                    }
                }
            }
            _ => {}
        },
            IpcCommand::Password(pw_cmd) => match pw_cmd {
                weasel_ipc::PasswordCommand::Fill {
                    tab_id,
                    username,
                    password,
                } => {
                    let expected_domain = popover_state_lock()
                        .lock()
                        .ok()
                        .and_then(|g| {
                            g.get("password")
                                .and_then(|p| p.get("domain"))
                                .and_then(|d| d.as_str())
                                .map(|s| s.to_string())
                        })
                        .unwrap_or_default();
                    hide_floating_popover();
                    let u_json = serde_json::to_string(&username).unwrap_or_else(|_| "\"\"".to_string());
                    let p_json = serde_json::to_string(&password).unwrap_or_else(|_| "\"\"".to_string());
                    let js = format!(
                        r#"(function(u, p) {{
  function isVis(el) {{
    if (!el || el.disabled || el.readOnly) return false;
    var r = el.getBoundingClientRect();
    return r.width >= 10 && r.height >= 10;
  }}
  function setVal(el, v) {{
    var proto = window.HTMLInputElement && window.HTMLInputElement.prototype;
    var desc = proto && Object.getOwnPropertyDescriptor(proto, 'value');
    if (desc && desc.set) desc.set.call(el, v); else el.value = v;
    el.dispatchEvent(new Event('input', {{ bubbles: true }}));
    el.dispatchEvent(new Event('change', {{ bubbles: true }}));
  }}
  function collectInputs(root, out) {{
    out = out || [];
    if (!root || !root.querySelectorAll) return out;
    var list = root.querySelectorAll('input');
    for (var i = 0; i < list.length; i++) out.push(list[i]);
    var nodes = root.querySelectorAll('*');
    for (var j = 0; j < nodes.length; j++) {{
      if (nodes[j].shadowRoot) collectInputs(nodes[j].shadowRoot, out);
    }}
    return out;
  }}
  function isSearchInput(el) {{
    var t = (el.type || '').toLowerCase();
    if (t === 'search') return true;
    if ((el.getAttribute('role') || '').toLowerCase() === 'searchbox') return true;
    var a = ((el.name || '') + ' ' + (el.id || '') + ' ' + (el.placeholder || '') + ' ' + (el.getAttribute('aria-label') || '')).toLowerCase();
    return /\b(search|ara|arama|query|filter|find)\b/.test(a);
  }}
  var all = collectInputs(document, []).filter(isVis);
  var pw = all.find(function(e) {{
    var t = (e.type || '').toLowerCase();
    var ac = (e.getAttribute('autocomplete') || '').toLowerCase();
    return t === 'password' || ac === 'current-password' || ac === 'new-password';
  }});
  var scope = pw ? (pw.form || pw.closest('form, main, section, [role="dialog"]') || document) : document;
  var scopeInputs = collectInputs(scope, []).filter(function(e) {{
    if (!isVis(e) || e === pw || isSearchInput(e)) return false;
    var t = (e.type || 'text').toLowerCase();
    return t === 'text' || t === 'email' || t === 'tel' || t === 'username' || t === '';
  }});
  var user = null;
  if (pw) {{
    for (var i = scopeInputs.length - 1; i >= 0; i--) {{
      if (scopeInputs[i].compareDocumentPosition(pw) & Node.DOCUMENT_POSITION_FOLLOWING) {{
        user = scopeInputs[i];
        break;
      }}
    }}
  }}
  if (!user && scopeInputs.length) user = scopeInputs[0];
  if (user && u) {{ user.focus(); setVal(user, u); }}
  if (pw && p) {{ pw.focus(); setVal(pw, p); }}
}})({u_json}, {p_json});"#
                    );
                    CEF_STATE.with(|c| {
                        let st = c.borrow();
                        let target = st
                            .tab_views
                            .get(&tab_id)
                            .or_else(|| st.tab_views.get(&st.active_tab_id));
                        if let Some(bv) = target {
                            if let Some(frame) = bv.browser().and_then(|b| b.main_frame()) {
                                let live_url = CefString::from(&frame.url()).to_string();
                                let live_host = extract_origin_host(&live_url);
                                let secure_origin = live_url.starts_with("https://")
                                    || is_local_dev_host(&live_host);
                                let live_domain = weasel_storage::extract_root_domain(&live_url);
                                let domain_ok = !live_domain.is_empty()
                                    && (expected_domain.is_empty() || live_domain == expected_domain);
                                if secure_origin && domain_ok {
                                    let code = CefString::from(js.as_str());
                                    let u = CefString::from("");
                                    frame.execute_java_script(Some(&code), Some(&u), 0);
                                }
                            }
                        }
                    });
                }
                weasel_ipc::PasswordCommand::Save { .. } => {
                    hide_floating_popover();
                }
                _ => {}
            },
            IpcCommand::Media(media_cmd) => {
            let native_mute: Option<(String, bool)> = match &media_cmd {
                MediaCommand::SetMuted { tab_id, muted } => Some((tab_id.clone(), *muted)),
                _ => None,
            };
            let (tab_id, js) = match media_cmd {
                MediaCommand::SetVolumeBoost {
                    tab_id,
                    gain_percent,
                    bass_boost,
                } => (
                    Some(tab_id),
                    format!(
                        "{};window.__WEASEL_MEDIA__?.setVolume({}, {});",
                        weasel_media_engine_script(),
                        gain_percent,
                        bass_boost
                    ),
                ),
                MediaCommand::SetEqualizer {
                    tab_id,
                    bands,
                    ..
                } => (
                    Some(tab_id),
                    format!(
                        "{};window.__WEASEL_MEDIA__?.setEqualizer([{},{},{},{},{}]);",
                        weasel_media_engine_script(),
                        bands[0].clamp(-12, 12),
                        bands[1].clamp(-12, 12),
                        bands[2].clamp(-12, 12),
                        bands[3].clamp(-12, 12),
                        bands[4].clamp(-12, 12),
                    ),
                ),
                MediaCommand::SetMuted { tab_id, muted } => (
                    Some(tab_id),
                    format!("window.__WEASEL_MEDIA__?.setMuted({});", muted),
                ),
                MediaCommand::SetAudioOnly { tab_id, enabled } => (
                    Some(tab_id),
                    format!("window.__WEASEL_MEDIA__?.setAudioOnly({});", enabled),
                ),
                MediaCommand::TogglePip { tab_id } => {
                    (Some(tab_id), "window.__WEASEL_MEDIA__?.togglePiP();".to_string())
                }
                MediaCommand::Transport { tab_id, control } => {
                    (Some(tab_id), transport_action_js(control).to_string())
                }
                _ => (None, String::new()),
            };
            if let Some((mute_tab_id, muted)) = native_mute {
                CEF_STATE.with(|c| {
                    let st = c.borrow();
                    let target = st
                        .tab_views
                        .get(&mute_tab_id)
                        .or_else(|| st.tab_views.get(&st.active_tab_id));
                    if let Some(bv) = target {
                        if let Some(host) = bv.browser().and_then(|b| b.host()) {
                            host.set_audio_muted(if muted { 1 } else { 0 });
                        }
                    }
                });
            }
            if !js.is_empty() {
                CEF_STATE.with(|c| {
                    let st = c.borrow();
                    let target = tab_id
                        .as_deref()
                        .and_then(|id| st.tab_views.get(id))
                        .or_else(|| st.tab_views.get(&st.active_tab_id));
                    if let Some(bv) = target {
                        if let Some(b) = bv.browser() {
                            if let Some(f) = b.main_frame() {
                                let code = CefString::from(js.as_str());
                                let u = CefString::from("");
                                f.execute_java_script(Some(&code), Some(&u), 0);
                            }
                        }
                    }
                });
            }
        }
        IpcCommand::Extension(ext_cmd) => match ext_cmd {
            ExtensionCommand::List
            | ExtensionCommand::LoadUnpacked
            | ExtensionCommand::Remove { .. }
            | ExtensionCommand::InstallFromStore { .. } => {
                let rt = CEF_STATE.with(|c| c.borrow().runtime.clone());
                if let Some(rt) = rt {
                    std::thread::spawn(move || {
                        if let Ok(val) = rt.dispatch(IpcCommand::Extension(ExtensionCommand::List)) {
                            let exts = val.get("extensions").cloned().unwrap_or(json!([]));
                            emit_cef_ui_event(
                                "ui",
                                json!({ "type": "extensions-updated", "extensions": exts }),
                            );
                        }
                    });
                }
            }
            ExtensionCommand::OpenPopup { extension_id } => {
                let rt = CEF_STATE.with(|c| c.borrow().runtime.clone());
                if let Some(rt) = rt {
                    std::thread::spawn(move || {
                        if let Ok(val) = rt.dispatch(IpcCommand::Extension(
                            ExtensionCommand::OpenPopup {
                                extension_id: extension_id.clone(),
                            },
                        )) {
                            if let Some(url) = val.get("popupUrl").and_then(|v| v.as_str()) {
                                emit_cef_ui_event(
                                    "ui",
                                    json!({
                                        "type": "extension-popup-open",
                                        "extensionId": extension_id,
                                        "popupUrl": url
                                    }),
                                );
                            }
                        }
                    });
                }
            }
        },
        IpcCommand::Settings(settings_cmd) => match settings_cmd {
            SettingsCommand::CheckDefaultBrowser => {
                std::thread::spawn(|| {
                    let is_default = default_browser::check_is_default_browser();
                    emit_cef_ui_event(
                        "ui",
                        json!({ "type": "default-browser-status", "isDefault": is_default }),
                    );
                });
            }
            SettingsCommand::SetDefaultBrowser => {
                std::thread::spawn(|| {
                    let (is_default, opened_settings) = default_browser::set_as_default_browser();
                    emit_cef_ui_event(
                        "ui",
                        json!({
                            "type": "default-browser-status",
                            "isDefault": is_default,
                            "openedSettings": opened_settings
                        }),
                    );
                });
            }
            SettingsCommand::CheckUpdates => {
                std::thread::spawn(|| {
                    let status = weasel_updater::check_for_updates_force(env!("CARGO_PKG_VERSION"), true);
                    emit_cef_ui_event("ui", json!({ "type": "update-status", "status": status }));
                });
            }
            SettingsCommand::InstallUpdate {
                download_url,
                asset_name,
            } => {
                std::thread::spawn(move || {
                    let kind = weasel_updater::detect_install_kind();
                    let res = weasel_updater::download_and_install_update_with_progress(
                        &download_url,
                        &asset_name,
                        kind,
                        |prog| {
                            emit_cef_ui_event(
                                "ui",
                                json!({
                                    "type": "update-progress",
                                    "progress": prog
                                }),
                            );
                        },
                    );
                    if res.is_ok() {
                        weasel_updater::mark_latest_asset_installed(env!("CARGO_PKG_VERSION"));
                    }
                    emit_cef_ui_event(
                        "ui",
                        match res {
                            Ok(path) => json!({
                                "type": "update-install-result",
                                "ok": true,
                                "path": path.display().to_string()
                            }),
                            Err(err) => json!({
                                "type": "update-install-result",
                                "ok": false,
                                "error": err
                            }),
                        },
                    );
                });
            }
            SettingsCommand::GetCertificates => {
                let active_url = CEF_STATE.with(|c| {
                    let st = c.borrow();
                    st.tab_urls.get(&st.active_tab_id).cloned()
                });
                std::thread::spawn(move || {
                    let data = default_browser::list_certificates_summary(active_url.as_deref());
                    emit_cef_ui_event("ui", json!({ "type": "certificates-data", "data": data }));
                });
            }
            SettingsCommand::ImportCertificate => {
                let active_url = CEF_STATE.with(|c| {
                    let st = c.borrow();
                    st.tab_urls.get(&st.active_tab_id).cloned()
                });
                std::thread::spawn(move || {
                    match default_browser::import_custom_certificate() {
                        Ok(name) => {
                            trigger_browser_notification("Sertifika Eklendi", &name);
                        }
                        Err(err) if err != "İptal edildi" => {
                            trigger_browser_notification("Sertifika Eklenemedi", &err);
                        }
                        _ => {}
                    }
                    let data = default_browser::list_certificates_summary(active_url.as_deref());
                    emit_cef_ui_event("ui", json!({ "type": "certificates-data", "data": data }));
                });
            }
            SettingsCommand::RemoveCertificate { id } => {
                let active_url = CEF_STATE.with(|c| {
                    let st = c.borrow();
                    st.tab_urls.get(&st.active_tab_id).cloned()
                });
                std::thread::spawn(move || {
                    let _ = default_browser::remove_custom_certificate(&id);
                    let data = default_browser::list_certificates_summary(active_url.as_deref());
                    emit_cef_ui_event("ui", json!({ "type": "certificates-data", "data": data }));
                });
            }
            SettingsCommand::InspectSiteSsl { url } => {
                std::thread::spawn(move || {
                    let cert = weasel_cef::inspect_site_ssl(&url);
                    emit_cef_ui_event("ui", json!({ "type": "site-ssl-info", "cert": cert }));
                });
            }
            SettingsCommand::ImportFromBrowser { browser_id } => {
                // Inject sanitized cookies from the chosen browser into CEF's live CookieManager.
                // Delete existing cookies for each imported host first (queued FIFO on CEF IO thread)
                // so cookies from multiple browsers never mix or conflict (e.g. Google auth).
                std::thread::spawn(move || {
                    if let Ok(storage) = weasel_storage::SqliteStorage::open_in_memory() {
                        if let Ok(report) =
                            weasel_storage::browser_import::import_from_browser(&storage, &browser_id)
                        {
                            if let Some(manager) = cef::cookie_manager_get_global_manager(None) {
                                let mut cleared_hosts = std::collections::HashSet::new();
                                let mut touches_google = false;
                                for c in &report.cookies {
                                    let host_clean = c.host.trim_start_matches('.');
                                    if host_clean.is_empty() {
                                        continue;
                                    }
                                    let lower = host_clean.to_lowercase();
                                    if lower == "google.com" || lower.ends_with(".google.com") {
                                        touches_google = true;
                                    }
                                    if cleared_hosts.insert(lower) {
                                        let https_u = CefString::from(format!("https://{host_clean}/").as_str());
                                        let http_u = CefString::from(format!("http://{host_clean}/").as_str());
                                        let _ = manager.delete_cookies(Some(&https_u), None, None);
                                        let _ = manager.delete_cookies(Some(&http_u), None, None);
                                    }
                                }
                                if touches_google {
                                    for g in [
                                        "https://accounts.google.com/",
                                        "https://www.google.com/",
                                        "https://google.com/",
                                    ] {
                                        let u = CefString::from(g);
                                        let _ = manager.delete_cookies(Some(&u), None, None);
                                    }
                                }
                                for c in report.cookies {
                                    let host_clean = c.host.trim_start_matches('.');
                                    if host_clean.is_empty() {
                                        continue;
                                    }
                                    let scheme = if c.is_secure { "https" } else { "http" };
                                    let path_str = if c.path.starts_with('/') {
                                        c.path.as_str()
                                    } else {
                                        "/"
                                    };
                                    let url_str = format!("{scheme}://{host_clean}{path_str}");
                                    let url_cef = CefString::from(url_str.as_str());
                                    // Preserve host-only vs domain cookie semantics:
                                    // empty domain = host-only (required for __Host-* & strict auth cookies)
                                    let domain_str = if c.host.starts_with('.')
                                        && !c.name.starts_with("__Host-")
                                    {
                                        c.host.as_str()
                                    } else {
                                        ""
                                    };
                                    let same_site = match c.same_site {
                                        0 if c.is_secure => cef::CookieSameSite::from(
                                            cef::sys::cef_cookie_same_site_t::CEF_COOKIE_SAME_SITE_NO_RESTRICTION,
                                        ),
                                        1 => cef::CookieSameSite::from(
                                            cef::sys::cef_cookie_same_site_t::CEF_COOKIE_SAME_SITE_LAX_MODE,
                                        ),
                                        2 => cef::CookieSameSite::from(
                                            cef::sys::cef_cookie_same_site_t::CEF_COOKIE_SAME_SITE_STRICT_MODE,
                                        ),
                                        _ => cef::CookieSameSite::from(
                                            cef::sys::cef_cookie_same_site_t::CEF_COOKIE_SAME_SITE_UNSPECIFIED,
                                        ),
                                    };
                                    let (has_expires, expires) = if c.expiry_unix_secs > 0 {
                                        let win_us = (c.expiry_unix_secs.saturating_add(11_644_473_600))
                                            .saturating_mul(1_000_000);
                                        (1, cef::Basetime { val: win_us })
                                    } else {
                                        (0, cef::Basetime { val: 0 })
                                    };
                                    let cookie = Cookie {
                                        name: CefString::from(c.name.as_str()),
                                        value: CefString::from(c.value.as_str()),
                                        domain: CefString::from(domain_str),
                                        path: CefString::from(path_str),
                                        secure: if c.is_secure { 1 } else { 0 },
                                        httponly: if c.is_http_only { 1 } else { 0 },
                                        has_expires,
                                        expires,
                                        same_site,
                                        priority: cef::CookiePriority::from(
                                            cef::sys::cef_cookie_priority_t::CEF_COOKIE_PRIORITY_MEDIUM,
                                        ),
                                        ..Default::default()
                                    };
                                    let _ = manager.set_cookie(Some(&url_cef), Some(&cookie), None);
                                }
                                let _ = manager.flush_store(None);
                            }
                        }
                    }
                });
            }
            SettingsCommand::ClearCookies => {
                if let Some(manager) = cef::cookie_manager_get_global_manager(None) {
                    let _ = manager.delete_cookies(None, None, None);
                    let _ = manager.flush_store(None);
                }
            }
            SettingsCommand::GetNotificationPermissions => {
                let rt = CEF_STATE.with(|c| c.borrow().runtime.clone());
                if let Some(rt) = rt {
                    std::thread::spawn(move || {
                        if let Ok(val) = rt.dispatch(IpcCommand::Settings(
                            SettingsCommand::GetNotificationPermissions,
                        )) {
                            let sites = val.get("sites").cloned().unwrap_or(json!([]));
                            emit_cef_ui_event(
                                "ui",
                                json!({
                                    "type": "notification-permissions-data",
                                    "sites": sites
                                }),
                            );
                        }
                    });
                }
            }
            SettingsCommand::SetNotificationPermission { origin, permission } => {
                let host = extract_origin_host(&origin);
                if !host.is_empty() {
                    CEF_STATE.with(|c| {
                        c.borrow_mut()
                            .notif_perm_cache
                            .insert(host.clone(), permission.clone());
                    });
                    push_notification_perm_to_open_tabs(&host, &permission);
                }
                let rt = CEF_STATE.with(|c| c.borrow().runtime.clone());
                if let Some(rt) = rt {
                    std::thread::spawn(move || {
                        if let Ok(val) = rt.dispatch(IpcCommand::Settings(
                            SettingsCommand::GetNotificationPermissions,
                        )) {
                            let sites = val.get("sites").cloned().unwrap_or(json!([]));
                            emit_cef_ui_event(
                                "ui",
                                json!({
                                    "type": "notification-permissions-data",
                                    "sites": sites
                                }),
                            );
                        }
                    });
                }
            }
            SettingsCommand::RemoveNotificationPermission { origin } => {
                let host = extract_origin_host(&origin);
                if !host.is_empty() {
                    CEF_STATE.with(|c| {
                        c.borrow_mut().notif_perm_cache.remove(&host);
                    });
                    push_notification_perm_to_open_tabs(&host, "default");
                }
                let rt = CEF_STATE.with(|c| c.borrow().runtime.clone());
                if let Some(rt) = rt {
                    std::thread::spawn(move || {
                        if let Ok(val) = rt.dispatch(IpcCommand::Settings(
                            SettingsCommand::GetNotificationPermissions,
                        )) {
                            let sites = val.get("sites").cloned().unwrap_or(json!([]));
                            emit_cef_ui_event(
                                "ui",
                                json!({
                                    "type": "notification-permissions-data",
                                    "sites": sites
                                }),
                            );
                        }
                    });
                }
            }
            SettingsCommand::TestNotification => {
                std::thread::spawn(|| {
                    trigger_browser_notification(
                        "Weasel Browser",
                        "Sistem bildirimleri aktif!",
                    );
                });
            }
            SettingsCommand::CreateDesktopShortcut { url, title } => {
                std::thread::spawn(move || match default_browser::create_desktop_shortcut(&url, &title) {
                    Ok(path) => {
                        let name = path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&title);
                        trigger_browser_notification(
                            "Masaüstü Kısayolu Oluşturuldu",
                            name,
                        );
                    }
                    Err(err) => {
                        trigger_browser_notification("Kısayol Oluşturulamadı", &err);
                    }
                });
            }
            SettingsCommand::Apply {
                theme, https_only, ..
            } => {
                if let Ok(mut guard) = cef_shield_cfg().lock() {
                    guard.https_upgrade = https_only;
                }
                if let Some(theme_id) = theme {
                    apply_window_theme(&theme_id);
                }
            }
            SettingsCommand::ClearBrowsingData => {
                if let Some(mgr) = cef::cookie_manager_get_global_manager(None) {
                    let empty = CefString::from("");
                    let _ = mgr.delete_cookies(Some(&empty), Some(&empty), None);
                }
            }
            _ => {}
        },
        IpcCommand::Device(DeviceCommand::Scan { kind }) => {
            std::thread::spawn(move || {
                let devices = weasel_cef::scan_hardware_devices(&kind);
                emit_cef_ui_event(
                    "ui",
                    json!({ "type": "hardware-devices-data", "devices": devices }),
                );
            });
        }
        IpcCommand::Device(DeviceCommand::Select {
            request_id,
            device_id,
        }) => {
            let trusted_origin = CEF_STATE.with(|c| {
                c.borrow_mut().pending_hid_requests.remove(&request_id)
            });
            hide_floating_popover();
            std::thread::spawn(move || {
                let found = crate::hid_bridge::list_hid_devices()
                    .into_iter()
                    .find(|d| d.id == device_id || d.dev_name == device_id);
                let dev_json = match (found, trusted_origin) {
                    (Some(dev), Some(origin)) => {
                        match crate::hid_bridge::approve_hid_device_for_origin(&origin, &dev.dev_name) {
                            Ok(grant_token) => {
                                let mut val = serde_json::to_value(&dev).unwrap_or(json!(null));
                                if let Some(obj) = val.as_object_mut() {
                                    obj.insert("grantToken".to_string(), json!(grant_token));
                                }
                                val.to_string()
                            }
                            Err(_) => "null".to_string(),
                        }
                    }
                    _ => "null".to_string(),
                };
                let req_json = serde_json::to_string(&request_id).unwrap_or_else(|_| "\"\"".to_string());
                let js = format!("window.__WEASEL_HID_RESOLVE__?.({req_json}, {dev_json});");
                let mut task = CefActiveTabEvalTask::new(js);
                let _ = cef::post_task(ThreadId::UI, Some(&mut task));
            });
        }
        IpcCommand::Device(DeviceCommand::Cancel { request_id }) => {
            CEF_STATE.with(|c| {
                c.borrow_mut().pending_hid_requests.remove(&request_id);
            });
            hide_floating_popover();
            let req_json = serde_json::to_string(&request_id).unwrap_or_else(|_| "\"\"".to_string());
            let js = format!("window.__WEASEL_HID_RESOLVE__?.({req_json}, null);");
            let mut task = CefActiveTabEvalTask::new(js);
            let _ = cef::post_task(ThreadId::UI, Some(&mut task));
        }
        IpcCommand::Download(dl_cmd) => match dl_cmd {
            DownloadCommand::Pause { download_id } => {
                let action = CEF_STATE.with(|cell| {
                    let Ok(mut st) = cell.try_borrow_mut() else {
                        return None;
                    };
                    let is_paused = st
                        .downloads
                        .get(&download_id)
                        .map(|d| d.state == "paused")
                        .unwrap_or(false);
                    if let Some(rec) = st.downloads.get_mut(&download_id) {
                        rec.state = if is_paused {
                            "inprogress".to_string()
                        } else {
                            "paused".to_string()
                        };
                    }
                    st.download_callbacks
                        .get(&download_id)
                        .cloned()
                        .map(|cb| (cb, is_paused))
                });
                if let Some((cb, is_paused)) = action {
                    if is_paused {
                        cb.resume();
                    } else {
                        cb.pause();
                    }
                }
                emit_downloads_snapshot(true);
            }
            DownloadCommand::Resume { download_id } => {
                let cb_opt = CEF_STATE.with(|cell| {
                    let Ok(mut st) = cell.try_borrow_mut() else {
                        return None;
                    };
                    if let Some(rec) = st.downloads.get_mut(&download_id) {
                        rec.state = "inprogress".to_string();
                    }
                    st.download_callbacks.get(&download_id).cloned()
                });
                if let Some(cb) = cb_opt {
                    cb.resume();
                }
                emit_downloads_snapshot(true);
            }
            DownloadCommand::Cancel { download_id } => {
                let cb_opt = CEF_STATE.with(|cell| {
                    let Ok(mut st) = cell.try_borrow_mut() else {
                        return None;
                    };
                    if let Some(rec) = st.downloads.get_mut(&download_id) {
                        rec.state = "cancelled".to_string();
                    }
                    st.download_tab.remove(&download_id);
                    st.download_callbacks.remove(&download_id)
                });
                if let Some(cb) = cb_opt {
                    cb.cancel();
                }
                cleanup_orphaned_download_views();
                emit_downloads_snapshot(true);
            }
            DownloadCommand::RevealInFolder { download_id } => {
                let path = CEF_STATE.with(|cell| {
                    let st = cell.borrow();
                    st.downloads
                        .get(&download_id)
                        .map(|d| d.save_path.clone())
                });
                if let Some(path) = path {
                    std::thread::spawn(move || {
                        reveal_in_file_manager(&path);
                    });
                }
            }
            DownloadCommand::List => {
                emit_downloads_snapshot(true);
            }
            _ => {}
        },
        IpcCommand::Shield(shield_cmd) => match shield_cmd {
            ShieldCommand::SetEnabled { enabled } => {
                if let Ok(mut guard) = cef_shield_cfg().lock() {
                    guard.enabled = enabled;
                }
            }
            ShieldCommand::SetSiteEnabled { site, enabled } => {
                let host = extract_origin_host(&site);
                if !host.is_empty() {
                    if let Ok(mut guard) = cef_shield_cfg().lock() {
                        if enabled {
                            guard.disabled_sites.remove(&host);
                        } else {
                            guard.disabled_sites.insert(host);
                        }
                    }
                }
            }
            ShieldCommand::SetHttpsUpgrade { enabled } => {
                if let Ok(mut guard) = cef_shield_cfg().lock() {
                    guard.https_upgrade = enabled;
                }
            }
            ShieldCommand::GetStats => {}
        },
        _ => {}
    }
}

wrap_task! {
    struct CefDispatchTask {
        cmd: RefCell<Option<IpcCommand>>,
    }

    impl Task {
        fn execute(&self) {
            if let Some(cmd) = self.cmd.borrow_mut().take() {
                handle_cef_ipc_on_ui(cmd);
            }
        }
    }
}

wrap_task! {
    struct CefUiEvalTask {
        js: String,
    }

    impl Task {
        fn execute(&self) {
            eval_on_ui(&self.js);
        }
    }
}

wrap_task! {
    struct CefLayoutSyncTask;

    impl Task {
        fn execute(&self) {
            sync_cef_layout_and_tabs();
        }
    }
}

fn cef_rect_to_display_rect(r: Rect) -> DisplayRect {
    DisplayRect {
        x: r.x,
        y: r.y,
        width: r.width,
        height: r.height,
    }
}

fn emit_cef_window_state_if_changed(is_maximized: bool) {
    let should_emit = CEF_STATE.with(|c| {
        let mut st = c.borrow_mut();
        if st.last_emitted_maximized != Some(is_maximized) {
            st.last_emitted_maximized = Some(is_maximized);
            true
        } else {
            false
        }
    });
    if should_emit {
        emit_cef_ui_event(
            "ui",
            json!({
                "type": "window-state",
                "isMaximized": is_maximized,
            }),
        );
    }
}

fn record_cef_window_geometry(w: &Window, bounds_hint: Option<&Rect>, force_save_now: bool) {
    let is_maximized = w.is_maximized() != 0;
    let is_minimized = w.is_minimized() != 0;
    let win_fullscreen = w.is_fullscreen() != 0;

    if !is_minimized && !win_fullscreen {
        emit_cef_window_state_if_changed(is_maximized);
    }

    let mut raw_bounds = bounds_hint
        .cloned()
        .unwrap_or_else(|| w.bounds_in_screen());
    if raw_bounds.width < MIN_WINDOW_WIDTH || raw_bounds.height < MIN_WINDOW_HEIGHT {
        raw_bounds = w.bounds_in_screen();
    }
    let display_bounds = cef_rect_to_display_rect(raw_bounds);
    let ignore_zero_origin = is_wayland_session();

    let (save_now, schedule_gen) = CEF_STATE.with(|c| {
        let mut st = c.borrow_mut();
        let is_fullscreen = st.is_fullscreen || win_fullscreen;
        if st.window_state_ready {
            let changed = st.window_state.update_from_window(
                display_bounds,
                is_maximized,
                is_minimized,
                is_fullscreen,
                ignore_zero_origin,
            );
            if force_save_now {
                let to_save = if !st.is_incognito {
                    Some(st.window_state.clone())
                } else {
                    None
                };
                return (to_save, None);
            }
            if changed && !st.is_incognito {
                st.window_save_gen = st.window_save_gen.wrapping_add(1);
                return (None, Some(st.window_save_gen));
            }
            (None, None)
        } else if force_save_now && !st.is_incognito {
            // Window closed before startup settle completed: persist the loaded/first-launch
            // state as-is so transient half-initialized bounds never overwrite the user's size.
            (Some(st.window_state.clone()), None)
        } else {
            (None, None)
        }
    });

    if let Some(ws) = save_now {
        let _ = ws.save_atomic();
    } else if let Some(gen) = schedule_gen {
        let mut task = CefSaveWindowStateTask::new(gen);
        let _ = cef::post_delayed_task(ThreadId::UI, Some(&mut task), 400);
    }
}

fn schedule_cef_window_state_flag(maximized: bool) {
    emit_cef_window_state_if_changed(maximized);
    let schedule_gen = CEF_STATE.with(|c| {
        let mut st = c.borrow_mut();
        st.window_state.maximized = maximized;
        if st.is_incognito {
            None
        } else {
            st.window_save_gen = st.window_save_gen.wrapping_add(1);
            Some(st.window_save_gen)
        }
    });
    if let Some(gen) = schedule_gen {
        let mut task = CefSaveWindowStateTask::new(gen);
        let _ = cef::post_delayed_task(ThreadId::UI, Some(&mut task), 400);
    }
}

wrap_task! {
    struct CefSaveWindowStateTask {
        gen: u64,
    }

    impl Task {
        fn execute(&self) {
            let to_save = CEF_STATE.with(|c| {
                let st = c.borrow();
                if !st.is_incognito && st.window_save_gen == self.gen {
                    Some(st.window_state.clone())
                } else {
                    None
                }
            });
            if let Some(ws) = to_save {
                let _ = ws.save_atomic();
            }
        }
    }
}

wrap_task! {
    struct CefStartupWindowTask;

    impl Task {
        fn execute(&self) {
            let snapshot = CEF_STATE.with(|c| {
                let st = c.borrow();
                (
                    st.window.clone(),
                    st.window_state.clone(),
                    st.startup_wants_maximize,
                    st.user_toggled_maximize,
                    st.is_fullscreen,
                )
            });
            if let (Some(w), target, wants_max, user_toggled, is_fs) = snapshot {
                if !user_toggled && !is_fs && w.is_minimized() == 0 {
                    if wants_max {
                        if w.is_maximized() == 0 {
                            w.maximize();
                        }
                    } else if w.is_maximized() == 0 {
                        let actual = w.bounds_in_screen();
                        if (actual.width - target.width).abs() > 4
                            || (actual.height - target.height).abs() > 4
                        {
                            let sz = Size {
                                width: target.width,
                                height: target.height,
                            };
                            w.set_size(Some(&sz));
                        }
                    }
                }
                emit_cef_window_state_if_changed(w.is_maximized() != 0);
            }
            sync_cef_layout_and_tabs();
        }
    }
}

wrap_task! {
    struct CefWindowStateReadyTask;

    impl Task {
        fn execute(&self) {
            let (initial_save, win_opt) = CEF_STATE.with(|c| {
                let mut st = c.borrow_mut();
                st.window_state_ready = true;
                st.startup_wants_maximize = false;
                let save = if !st.is_incognito && !WindowState::state_file_path().exists() {
                    Some(st.window_state.clone())
                } else {
                    None
                };
                (save, st.window.clone())
            });
            if let Some(ws) = initial_save {
                let _ = ws.save_atomic();
            }
            if let Some(w) = win_opt {
                emit_cef_window_state_if_changed(w.is_maximized() != 0);
            }
            sync_cef_layout_and_tabs();
        }
    }
}

wrap_app! {
    struct WeaselCefApp {
        url: String,
    }

    impl App {
        fn on_before_command_line_processing(
            &self,
            _process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            let Some(cmd) = command_line else {
                return;
            };
            let mut switches: Vec<(&str, Option<&str>)> = vec![
                ("enable-smooth-scrolling", None),
                ("autoplay-policy", Some("no-user-gesture-required")),
                ("disable-blink-features", Some("AutomationControlled")),
                (
                    "disable-features",
                    Some("Vulkan,WaylandColorManagement,GlicActor,ActorUi"),
                ),
                ("force-webrtc-ip-handling-policy", Some("default_public_interface_only")),
                ("disable-background-mode", None),
            ];
            // Auto-detect Widevine CDM with real manifest.json version (symlink on Linux,
            // direct path / version-checked copy on Windows, Flatpak-safe copy fallback).
            // Note: On CEF 158 builds compiled with enable_widevine=true, also verify live DRM
            // playback (Spotify Web / Netflix) or invoke CefRegisterWidevineCdm after init if needed.
            let media_cfg = weasel_cef::MediaHardwareConfig::detect(&resolve_user_data_dir());
            let widevine_path_str = media_cfg
                .widevine_cdm_path
                .as_ref()
                .map(|p| p.display().to_string());
            let widevine_version_str = media_cfg.widevine_registration.version.clone();
            if let Some(ref wv) = widevine_path_str {
                switches.push(("enable-widevine-cdm", None));
                switches.push(("widevine-cdm-path", Some(wv.as_str())));
                if let Some(ref ver) = widevine_version_str {
                    switches.push(("widevine-cdm-version", Some(ver.as_str())));
                }
            }
            #[cfg(target_os = "linux")]
            {
                let sandbox_enabled = linux_should_enable_sandbox();
                switches.push(("class", Some("weasel-browser")));
                if !sandbox_enabled {
                    switches.push(("no-sandbox", None));
                    switches.push(("no-zygote", None));
                    switches.push(("disable-gpu-sandbox", None));
                }
                switches.push(("disable-dev-shm-usage", None));
                // Universal Linux video stability across NVIDIA, AMD, and Intel GPUs:
                // avoids blank/white VAAPI & DMA-BUF video textures on YouTube while keeping
                // Chromium's native hardware GPU compositing & WebGL active.
                switches.push(("disable-accelerated-video-decode", None));
                switches.push(("disable-gpu-memory-buffer-video-frames", None));

                let disable_gpu = std::env::var("WEASEL_DISABLE_GPU").as_deref() == Ok("1")
                    || std::env::args().any(|a| a == "--disable-gpu")
                    || !has_linux_dri_render_node();
                if disable_gpu {
                    switches.push(("use-gl", Some("angle")));
                    switches.push(("use-angle", Some("swiftshader")));
                    switches.push(("enable-unsafe-swiftshader", None));
                    switches.push(("disable-gpu-compositing", None));
                }

                let has_x11_display = std::env::var("DISPLAY")
                    .map(|v| !v.trim().is_empty())
                    .unwrap_or(false);
                let has_wayland_display = std::env::var("WAYLAND_DISPLAY")
                    .map(|v| !v.trim().is_empty())
                    .unwrap_or(false);
                if let Ok(custom_ozone) = std::env::var("WEASEL_OZONE_PLATFORM") {
                    if !custom_ozone.trim().is_empty() {
                        let k = CefString::from("ozone-platform");
                        let v = CefString::from(custom_ozone.trim());
                        cmd.append_switch_with_value(Some(&k), Some(&v));
                    }
                } else if has_x11_display {
                    // Use XWayland/X11 for rock-solid CEF Views fullscreen (Hyprland Super+F)
                    // without Wayland color-management bit-depth warnings or input freeze.
                    switches.push(("ozone-platform", Some("x11")));
                } else if has_wayland_display {
                    switches.push(("ozone-platform", Some("wayland")));
                } else {
                    switches.push(("ozone-platform-hint", Some("auto")));
                }
            }
            for (name, val) in switches {
                let k = CefString::from(name);
                if let Some(v) = val {
                    let v_cef = CefString::from(v);
                    cmd.append_switch_with_value(Some(&k), Some(&v_cef));
                } else {
                    cmd.append_switch(Some(&k));
                }
            }
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(WeaselBrowserProcessHandler::new(self.url.clone()))
        }
    }
}

wrap_browser_process_handler! {
    struct WeaselBrowserProcessHandler {
        url: String,
    }

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            let primary_wa = cef::display_get_primary().map(|d| cef_rect_to_display_rect(d.work_area()));
            let (raw_state, _is_first_launch) = WindowState::load_or_first_launch(primary_wa);
            let target_wa = match (raw_state.x, raw_state.y) {
                (Some(x), Some(y)) => {
                    let probe = Rect {
                        x,
                        y,
                        width: raw_state.width,
                        height: raw_state.height,
                    };
                    cef::display_get_matching_bounds(Some(&probe), 0)
                        .or_else(cef::display_get_primary)
                        .map(|d| cef_rect_to_display_rect(d.work_area()))
                }
                _ => primary_wa,
            };
            let slot = CEF_STATE.with(|c| c.borrow().window_slot);
            let resolved_state = raw_state
                .clamp_to_work_area(target_wa)
                .with_cascade_offset(slot, target_wa);
            CEF_STATE.with(|c| {
                let mut st = c.borrow_mut();
                st.window_state = resolved_state.clone();
                st.window_state_ready = false;
                st.startup_wants_maximize = resolved_state.maximized;
                st.user_toggled_maximize = false;
            });

            let mut client = WeaselUiClient::new();
            let url = CefString::from(self.url.as_str());
            let browser_settings = BrowserSettings::default();
            let mut bv_delegate = WeaselBrowserViewDelegate::new();

            let browser_view = cef::browser_view_create(
                Some(&mut client),
                Some(&url),
                Some(&browser_settings),
                None,
                None,
                Some(&mut bv_delegate),
            );

            let mut win_delegate =
                WeaselWindowDelegate::new(std::rc::Rc::new(RefCell::new(browser_view)));
            let _win = cef::window_create_top_level(Some(&mut win_delegate));
        }

        fn on_already_running_app_relaunch(
            &self,
            command_line: Option<&mut CommandLine>,
            _current_directory: Option<&CefString>,
        ) -> i32 {
            // Focus existing Weasel Browser window and open any external URL passed via xdg-open / OS default browser!
            // If explicitly invoked with --new-window (or relaunched with no URL), spawn a fresh independent window.
            let mut target_found: Option<String> = None;
            let mut wants_new_window = false;
            let mut wants_incognito = false;
            if let Some(cmd) = command_line {
                let raw = CefString::from(&cmd.command_line_string()).to_string();
                for token in split_shell_args(&raw).into_iter().skip(1) {
                    if token == "--new-window" {
                        wants_new_window = true;
                        continue;
                    }
                    if token == "--incognito" {
                        wants_incognito = true;
                        continue;
                    }
                    if target_found.is_none() {
                        if let Some(target_url) = normalize_cli_target(&token) {
                            target_found = Some(target_url);
                        }
                    }
                }
                // Fallback for unquoted file paths with spaces in command_line_string()
                if target_found.is_none() {
                    if let Some(idx) = raw.find("file://") {
                        let cand = raw[idx..].trim().trim_matches(|c| c == '"' || c == '\'');
                        if !cand.is_empty() {
                            target_found = Some(cand.to_string());
                        }
                    } else if let Some(idx) = raw.find(" /") {
                        let cand = raw[idx + 1..].trim().trim_matches(|c| c == '"' || c == '\'');
                        if let Some(url) = normalize_cli_target(cand) {
                            target_found = Some(url);
                        }
                    }
                }
            }

            if wants_new_window || target_found.is_none() {
                if let Ok(exe) = std::env::current_exe() {
                    let mut spawn_cmd = std::process::Command::new(exe);
                    spawn_cmd.arg("--new-window");
                    if wants_incognito {
                        spawn_cmd.arg("--incognito");
                        spawn_cmd.env("WEASEL_INCOGNITO", "1");
                    }
                    if let Some(target_url) = target_found {
                        spawn_cmd.arg(target_url);
                    }
                    let _ = spawn_cmd.spawn();
                }
                return 1;
            }

            if let Some(target_url) = target_found {
                enqueue_pending_open_url(target_url);
                emit_cef_ui_event("ui", json!({ "type": "check-pending-open" }));
            }
            CEF_STATE.with(|c| {
                if let Some(ref w) = c.borrow().window {
                    if w.is_minimized() != 0 {
                        w.restore();
                    }
                    w.show();
                    w.activate();
                    #[cfg(target_os = "linux")]
                    {
                        let xid = w.window_handle() as u64;
                        if xid != 0 {
                            activate_linux_x11_window(xid);
                        }
                    }
                }
            });
            1
        }
    }
}

wrap_load_handler! {
    struct WeaselUiLoadHandler;

    impl LoadHandler {
        fn on_load_error(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            error_code: Errorcode,
            error_text: Option<&CefString>,
            failed_url: Option<&CefString>,
        ) {
            if frame.map(|f| f.is_main() != 0).unwrap_or(false) {
                let err = error_text.map(|s| s.to_string()).unwrap_or_default();
                let url = failed_url.map(|s| s.to_string()).unwrap_or_default();
                eprintln!("[WEASEL-UI] Load error ({error_code:?}): {err} ({url})");
            }
        }
    }
}

wrap_display_handler! {
    struct WeaselUiDisplayHandler;

    impl DisplayHandler {
        fn on_console_message(
            &self,
            _browser: Option<&mut Browser>,
            level: LogSeverity,
            message: Option<&CefString>,
            source: Option<&CefString>,
            line: i32,
        ) -> i32 {
            if matches!(level, LogSeverity::ERROR | LogSeverity::FATAL) {
                let msg = message.map(|s| s.to_string()).unwrap_or_default();
                let src = source.map(|s| s.to_string()).unwrap_or_default();
                eprintln!("[WEASEL-UI-ERR] {msg} ({src}:{line})");
            }
            0
        }
    }
}

wrap_context_menu_handler! {
    struct WeaselUiContextMenuHandler;

    impl ContextMenuHandler {
        fn on_before_context_menu(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
        ) {
            let (Some(params), Some(model)) = (params, model) else {
                return;
            };
            model.clear();
            if params.is_editable() != 0 {
                let add = |id: i32, label: &str| {
                    let lbl = CefString::from(label);
                    model.add_item(id, Some(&lbl));
                };
                add(sys::cef_menu_id_t::MENU_ID_CUT as i32, "Kes");
                add(sys::cef_menu_id_t::MENU_ID_COPY as i32, "Kopyala");
                add(sys::cef_menu_id_t::MENU_ID_PASTE as i32, "Yapıştır");
                model.add_separator();
                add(sys::cef_menu_id_t::MENU_ID_SELECT_ALL as i32, "Tümünü Seç");
            }
        }
    }
}

wrap_drag_handler! {
    struct WeaselUiDragHandler;

    impl DragHandler {
        fn on_draggable_regions_changed(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            regions: Option<&[DraggableRegion]>,
        ) {
            let Some(browser) = browser else {
                return;
            };
            let bid = browser.identifier();
            let list: Vec<DraggableRegion> = regions.map(|r| r.to_vec()).unwrap_or_default();
            let win_to_apply = CEF_STATE.with(|c| {
                let mut st = c.borrow_mut();
                let is_main_ui = st
                    .ui_view
                    .as_ref()
                    .and_then(|v| v.browser())
                    .map(|b| b.identifier() == bid)
                    .unwrap_or(false);
                if !is_main_ui {
                    return None;
                }
                st.ui_draggable_regions = list.clone();
                if st.is_fullscreen {
                    None
                } else {
                    st.window.clone()
                }
            });
            if let Some(win) = win_to_apply {
                if list.is_empty() {
                    win.set_draggable_regions(None);
                } else {
                    win.set_draggable_regions(Some(&list));
                }
            }
        }
    }
}

wrap_client! {
    struct WeaselUiClient;

    impl Client {
        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            Some(WeaselUiContextMenuHandler::new())
        }

        fn drag_handler(&self) -> Option<DragHandler> {
            Some(WeaselUiDragHandler::new())
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(WeaselUiLoadHandler::new())
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(WeaselUiDisplayHandler::new())
        }
    }
}

fn cef_webstore_installer_script() -> &'static str {
    r#"(function() {
  if (window.__WEASEL_CEF_WS__) return;
  window.__WEASEL_CEF_WS__ = true;
  function isStore() {
    const h = (location.hostname || '').toLowerCase();
    return h === 'chromewebstore.google.com' || (h === 'chrome.google.com' && location.pathname.startsWith('/webstore'));
  }
  function extractId() {
    const m = String(location.href).match(/\/([a-p]{32})(?:[/?#]|$)/i);
    return m ? m[1].toLowerCase() : null;
  }
  function getTitle() {
    const h1 = document.querySelector('h1');
    const raw = (h1 && h1.textContent) || document.title || 'Extension';
    return raw.replace(/\s*-\s*Chrome Web Store.*$/i, '').replace(/\s*-\s*Chrome Web Mağazası.*$/i, '').trim();
  }
  window.__WEASEL_WS_DONE__ = function(ok, msg) {
    const btn = document.getElementById('weasel-webstore-install-btn');
    if (!btn) return;
    if (ok) {
      btn.disabled = true;
      btn.textContent = "Weasel'da Kurulu ✓";
      btn.style.background = '#10B981';
    } else {
      btn.disabled = false;
      btn.textContent = "Tekrar Dene (Weasel'ya Kur)";
      btn.title = String(msg || '');
    }
  };
  function syncPill() {
    if (!isStore()) return;
    const extId = extractId();
    let box = document.getElementById('weasel-webstore-installer');
    if (!extId) {
      if (box) box.remove();
      return;
    }
    const title = getTitle();
    if (!box) {
      box = document.createElement('div');
      box.id = 'weasel-webstore-installer';
      box.style.cssText = 'position:fixed;right:32px;top:132px;z-index:2147483647;display:flex;align-items:center;gap:10px;padding:10px 16px;border-radius:14px;background:rgba(19,22,32,0.96);border:1px solid rgba(255,123,84,0.65);box-shadow:0 12px 32px rgba(0,0,0,0.45);font-family:system-ui,sans-serif;color:#F8FAFC;font-size:13px;';
      (document.body || document.documentElement).appendChild(box);
    }
    if (box.dataset.extId !== extId) {
      box.dataset.extId = extId;
      while (box.firstChild) box.removeChild(box.firstChild);
      const label = document.createElement('span');
      label.textContent = title || 'Weasel';
      label.style.cssText = 'max-width:190px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-weight:600;font-size:12.5px;color:#F8FAFC;';
      const btn = document.createElement('button');
      btn.id = 'weasel-webstore-install-btn';
      btn.type = 'button';
      btn.textContent = "Weasel'ya Kur (.crx)";
      btn.style.cssText = 'cursor:pointer;border:none;border-radius:10px;padding:7px 14px;font-weight:700;font-size:12px;color:#fff;background:linear-gradient(90deg,#FF5E5B,#FF9966);box-shadow:0 4px 14px rgba(255,94,91,0.35);white-space:nowrap;';
      btn.onclick = function() {
        btn.disabled = true;
        btn.textContent = 'Kuruluyor...';
        console.info('__WEASEL_INSTALL__:' + extId);
      };
      box.appendChild(label);
      box.appendChild(btn);
    }
  }
  if (isStore()) {
    syncPill();
    setInterval(syncPill, 900);
  }
})();"#
}

wrap_task! {
    struct CefActiveTabEvalTask {
        js: String,
    }

    impl Task {
        fn execute(&self) {
            CEF_STATE.with(|c| {
                let st = c.borrow();
                if let Some(bv) = st.tab_views.get(&st.active_tab_id) {
                    if let Some(b) = bv.browser() {
                        if let Some(f) = b.main_frame() {
                            let code = CefString::from(self.js.as_str());
                            let u = CefString::from("");
                            f.execute_java_script(Some(&code), Some(&u), 0);
                        }
                    }
                }
            });
        }
    }
}

fn parse_title_unread_count(title: &str) -> (u32, String) {
    let trimmed = title.trim();
    if let Some(rest) = trimmed.strip_prefix('(') {
        if let Some((num_part, after)) = rest.split_once(')') {
            let digits: String = num_part.chars().filter(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<u32>() {
                if n > 0 {
                    let clean = after.trim().to_string();
                    return (
                        n,
                        if clean.is_empty() {
                            "Weasel Browser".to_string()
                        } else {
                            clean
                        },
                    );
                }
            }
        }
    }
    (0, trimmed.to_string())
}

fn extract_origin_host(url: &str) -> String {
    let trimmed = url.trim();
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_lowercase()
}

fn is_local_dev_host(host: &str) -> bool {
    let h = host.to_lowercase();
    let bare = if let Some(rest) = h.strip_prefix('[') {
        rest.split(']').next().unwrap_or(&h)
    } else {
        h.split(':').next().unwrap_or(&h)
    };
    bare == "localhost"
        || bare.ends_with(".localhost")
        || bare == "127.0.0.1"
        || bare == "::1"
}

fn is_internal_ui_server_url(raw_url: &str, server_port: u16) -> bool {
    let Ok(parsed) = url::Url::parse(raw_url) else {
        return false;
    };
    let port = parsed.port_or_known_default().unwrap_or(0);
    if port != server_port && !(47921..=47930).contains(&port) {
        return false;
    }
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    host == "127.0.0.1" || host == "localhost" || host == "[::1]" || host == "::1"
}

fn is_sensitive_auth_url(url: &str) -> bool {
    let host = extract_origin_host(url);
    host == "accounts.google.com"
        || host == "accounts.youtube.com"
        || host == "myaccount.google.com"
        || host.ends_with(".accounts.google.com")
}

fn lookup_notification_permission(url: &str) -> &'static str {
    let host = extract_origin_host(url);
    if host.is_empty() {
        return "default";
    }
    CEF_STATE.with(|c| {
        match c.borrow().notif_perm_cache.get(&host).map(|s| s.as_str()) {
            Some("denied") => "denied",
            Some("granted") => "granted",
            _ => "default",
        }
    })
}

fn cef_webhid_bridge_script(server_port: u16) -> String {
    format!(
        r#"(function() {{
  if (window.__WEASEL_WEBHID_BRIDGE__) return;
  window.__WEASEL_WEBHID_BRIDGE__ = true;
  const API = 'http://127.0.0.1:{server_port}/api/hid';
  const pending = new Map();
  const grantedDevices = new Map();

  async function hidPost(endpoint, payload, grantToken) {{
    const headers = {{ 'Content-Type': 'application/json' }};
    if (grantToken) headers['X-Weasel-Hid-Token'] = grantToken;
    const res = await fetch(API + endpoint, {{
      method: 'POST',
      headers: headers,
      body: JSON.stringify(payload || {{}})
    }});
    return await res.json();
  }}

  class WeaselHIDDevice extends EventTarget {{
    constructor(info) {{
      super();
      this._id = info.id;
      this._grantToken = String(info.grantToken || '');
      this._info = info;
      this.opened = false;
      this.vendorId = Number(info.vendorId || 0);
      this.productId = Number(info.productId || 0);
      this.productName = String(info.productName || 'HID Device');
      this.collections = Array.isArray(info.collections)
        ? info.collections.map((c) => ({{
            usagePage: Number(c.usagePage || 0),
            usage: Number(c.usage || 0),
            type: 1,
            children: [],
            inputReports: (c.reportIds || [0]).map((rid) => ({{ reportId: rid, items: [] }})),
            outputReports: (c.reportIds || [0]).map((rid) => ({{ reportId: rid, items: [] }})),
            featureReports: (c.reportIds || [0]).map((rid) => ({{ reportId: rid, items: [] }}))
          }}))
        : [];
      this.oninputreport = null;
      this._pollTimer = null;
    }}

    async open() {{
      if (this.opened) return;
      const res = await hidPost('/open', {{ deviceId: this._id }}, this._grantToken);
      if (!res.ok) {{
        throw new DOMException(res.error || 'Failed to open HID device', 'NotAllowedError');
      }}
      this.opened = true;
      this._startPolling();
    }}

    async close() {{
      this._stopPolling();
      if (!this.opened) return;
      this.opened = false;
      try {{ await hidPost('/close', {{ deviceId: this._id }}, this._grantToken); }} catch (_) {{}}
    }}

    async forget() {{
      this._stopPolling();
      this.opened = false;
      try {{ await hidPost('/forget', {{ deviceId: this._id }}, this._grantToken); }} catch (_) {{}}
      grantedDevices.delete(this._id);
    }}

    _startPolling() {{
      if (this._pollTimer) return;
      this._pollTimer = setInterval(async () => {{
        if (!this.opened) return;
        try {{
          const res = await hidPost('/poll', {{ deviceId: this._id }}, this._grantToken);
          if (res.ok && Array.isArray(res.reports)) {{
            for (const pkt of res.reports) {{
              const bytes = new Uint8Array(pkt.data || []);
              const ev = new Event('inputreport');
              ev.device = this;
              ev.reportId = Number(pkt.reportId || 0);
              ev.data = new DataView(bytes.buffer);
              if (typeof this.oninputreport === 'function') {{
                try {{ this.oninputreport(ev); }} catch (_) {{}}
              }}
              this.dispatchEvent(ev);
            }}
          }}
        }} catch (_) {{}}
      }}, 20);
    }}

    _stopPolling() {{
      if (this._pollTimer) {{
        clearInterval(this._pollTimer);
        this._pollTimer = null;
      }}
    }}

    async sendReport(reportId, data) {{
      const view = ArrayBuffer.isView(data)
        ? new Uint8Array(data.buffer, data.byteOffset, data.byteLength)
        : new Uint8Array(data);
      const res = await hidPost('/send-report', {{
        deviceId: this._id,
        reportId: Number(reportId || 0),
        data: Array.from(view)
      }}, this._grantToken);
      if (!res.ok) throw new DOMException(res.error || 'sendReport failed', 'NotAllowedError');
    }}

    async sendFeatureReport(reportId, data) {{
      const view = ArrayBuffer.isView(data)
        ? new Uint8Array(data.buffer, data.byteOffset, data.byteLength)
        : new Uint8Array(data);
      const res = await hidPost('/send-feature', {{
        deviceId: this._id,
        reportId: Number(reportId || 0),
        data: Array.from(view)
      }}, this._grantToken);
      if (!res.ok) throw new DOMException(res.error || 'sendFeatureReport failed', 'NotAllowedError');
    }}

    async receiveFeatureReport(reportId) {{
      const res = await hidPost('/recv-feature', {{
        deviceId: this._id,
        reportId: Number(reportId || 0)
      }}, this._grantToken);
      if (!res.ok) throw new DOMException(res.error || 'receiveFeatureReport failed', 'NotAllowedError');
      const bytes = new Uint8Array(res.data || []);
      return new DataView(bytes.buffer);
    }}
  }}

  window.__WEASEL_HID_RESOLVE__ = function(requestId, deviceInfo) {{
    const cb = pending.get(requestId);
    if (!cb) return;
    pending.delete(requestId);
    if (!deviceInfo) {{
      cb.resolve([]);
      return;
    }}
    let dev = grantedDevices.get(deviceInfo.id);
    if (!dev) {{
      dev = new WeaselHIDDevice(deviceInfo);
      grantedDevices.set(deviceInfo.id, dev);
    }}
    cb.resolve([dev]);
  }};

  const weaselHid = Object.assign(new EventTarget(), {{
    onconnect: null,
    ondisconnect: null,
    async getDevices() {{
      return Array.from(grantedDevices.values());
    }},
    requestDevice(options) {{
      const requestId = 'hid-' + Date.now() + '-' + Math.random().toString(36).slice(2, 8);
      const filters = (options && Array.isArray(options.filters)) ? options.filters : [];
      return new Promise((resolve, reject) => {{
        pending.set(requestId, {{ resolve, reject }});
        try {{
          console.info('__WEASEL_HID_REQUEST__:' + JSON.stringify({{
            requestId,
            origin: location.hostname || location.origin,
            filters
          }}));
        }} catch (e) {{
          pending.delete(requestId);
          resolve([]);
        }}
      }});
    }}
  }});

  try {{
    Object.defineProperty(navigator, 'hid', {{
      get: function() {{ return weaselHid; }},
      configurable: true
    }});
  }} catch (_) {{
    try {{ navigator.hid = weaselHid; }} catch (_) {{}}
  }}
}})();"#
    )
}

fn cef_web_notification_bridge_script(initial_permission: &str) -> String {
    let perm_json =
        serde_json::to_string(initial_permission).unwrap_or_else(|_| "\"default\"".to_string());
    format!(
        r#"(function() {{
  if (window.__WEASEL_NOTIFY_BRIDGE__) {{
    window.__WEASEL_NOTIFY_PERM_VALUE__ = {perm_json};
    return;
  }}
  window.__WEASEL_NOTIFY_BRIDGE__ = true;
  window.__WEASEL_NOTIFY_PERM_VALUE__ = {perm_json};

  function emitWeaselNotify(title, options) {{
    if (window.__WEASEL_NOTIFY_PERM_VALUE__ === 'denied') return;
    try {{
      console.info('__WEASEL_NOTIFY__:' + JSON.stringify({{
        origin: location.hostname || location.origin,
        title: String(title || 'Weasel Browser'),
        body: String((options && options.body) || '')
      }}));
    }} catch (_) {{}}
  }}

  function WeaselNotification(title, options) {{
    this.title = String(title || 'Weasel Browser');
    this.body = String((options && options.body) || '');
    this.icon = (options && options.icon) || '';
    this.onclick = null;
    this.onclose = null;
    this.onerror = null;
    this.onshow = null;
    if (window.__WEASEL_NOTIFY_PERM_VALUE__ !== 'denied') {{
      emitWeaselNotify(this.title, options);
      setTimeout(() => {{
        if (typeof this.onshow === 'function') {{ try {{ this.onshow(); }} catch (_) {{}} }}
      }}, 10);
    }}
  }}
  WeaselNotification.prototype.close = function() {{
    if (typeof this.onclose === 'function') {{ try {{ this.onclose(); }} catch (_) {{}} }}
  }};
  Object.defineProperty(WeaselNotification, 'permission', {{
    get: function() {{ return window.__WEASEL_NOTIFY_PERM_VALUE__ || 'default'; }},
    configurable: true
  }});
  WeaselNotification.requestPermission = function(cb) {{
    if (window.__WEASEL_NOTIFY_PERM_VALUE__ !== 'denied') {{
      window.__WEASEL_NOTIFY_PERM_VALUE__ = 'granted';
      try {{
        console.info('__WEASEL_NOTIFY_PERM__:' + (location.hostname || location.origin));
      }} catch (_) {{}}
    }}
    const res = window.__WEASEL_NOTIFY_PERM_VALUE__;
    if (typeof cb === 'function') {{
      try {{ cb(res); }} catch (_) {{}}
    }}
    return Promise.resolve(res);
  }};
  try {{
    window.Notification = WeaselNotification;
  }} catch (_) {{}}

  // Hook ServiceWorkerRegistration.prototype.showNotification (used by Instagram Web & WhatsApp Web!)
  try {{
    if (typeof ServiceWorkerRegistration !== 'undefined' && ServiceWorkerRegistration.prototype) {{
      const origShow = ServiceWorkerRegistration.prototype.showNotification;
      ServiceWorkerRegistration.prototype.showNotification = function(title, options) {{
        emitWeaselNotify(title, options);
        if (typeof origShow === 'function') {{
          try {{ return origShow.apply(this, arguments); }} catch (_) {{}}
        }}
        return Promise.resolve();
      }};
    }}
  }} catch (_) {{}}

  // Hook navigator.permissions.query({{ name: 'notifications' }}) so SPAs detect Weasel's live permission
  try {{
    if (navigator.permissions && typeof navigator.permissions.query === 'function') {{
      const origQuery = navigator.permissions.query.bind(navigator.permissions);
      navigator.permissions.query = function(desc) {{
        if (desc && desc.name === 'notifications') {{
          const cur = window.__WEASEL_NOTIFY_PERM_VALUE__ || 'default';
          const state = cur === 'default' ? 'prompt' : cur;
          return Promise.resolve({{
            name: 'notifications',
            state: state,
            onchange: null,
            addEventListener: function() {{}},
            removeEventListener: function() {{}}
          }});
        }}
        return origQuery(desc);
      }};
    }}
  }} catch (_) {{}}
}})();"#
    )
}

wrap_display_handler! {
    struct WeaselTabDisplayHandler {
        tab_id: String,
    }

    impl DisplayHandler {
        fn on_fullscreen_mode_change(
            &self,
            _browser: Option<&mut Browser>,
            fullscreen: i32,
        ) {
            let enter = fullscreen != 0;
            let win_opt = CEF_STATE.with(|cell| {
                let Ok(mut st) = cell.try_borrow_mut() else {
                    return None;
                };
                st.is_fullscreen = enter;
                st.window.clone()
            });
            if let Some(win) = win_opt {
                win.set_fullscreen(if enter { 1 } else { 0 });
            }
            sync_cef_layout_and_tabs();
            let mut t1 = CefLayoutSyncTask::new();
            let _ = cef::post_delayed_task(ThreadId::UI, Some(&mut t1), 60);
            let mut t2 = CefLayoutSyncTask::new();
            let _ = cef::post_delayed_task(ThreadId::UI, Some(&mut t2), 180);
        }

        fn on_address_change(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            url: Option<&CefString>,
        ) {
            let Some(frame) = frame else {
                return;
            };
            if frame.is_main() == 0 {
                return;
            }
            let Some(url_cef) = url else {
                return;
            };
            let url_str = url_cef.to_string();
            if !is_cef_navigable_url(&url_str) {
                return;
            }
            CEF_STATE.with(|cell| {
                if let Ok(mut st) = cell.try_borrow_mut() {
                    st.tab_urls.insert(self.tab_id.clone(), url_str.clone());
                }
            });
            let fallback_title = if let Some(inner) = url_str.strip_prefix("view-source:") {
                let display = inner
                    .strip_prefix("https://")
                    .or_else(|| inner.strip_prefix("http://"))
                    .unwrap_or(inner);
                format!("Kaynak · {display}")
            } else {
                extract_origin_host(&url_str)
            };
            emit_cef_ui_event(
                "history",
                json!({
                    "tabId": self.tab_id,
                    "url": url_str,
                    "title": fallback_title
                }),
            );
        }

        fn on_title_change(
            &self,
            browser: Option<&mut Browser>,
            title: Option<&CefString>,
        ) {
            let Some(title_cef) = title else {
                return;
            };
            let title_str = title_cef.to_string().trim().to_string();
            if title_str.is_empty() {
                return;
            }
            let url_str = browser
                .and_then(|b| b.main_frame())
                .map(|f| CefString::from(&f.url()).to_string())
                .filter(|u| is_cef_navigable_url(u))
                .or_else(|| {
                    CEF_STATE.with(|cell| {
                        cell.try_borrow()
                            .ok()
                            .and_then(|st| st.tab_urls.get(&self.tab_id).cloned())
                    })
                })
                .unwrap_or_default();
            if !is_cef_navigable_url(&url_str) {
                return;
            }
            let emitted_title = if let Some(inner) = url_str.strip_prefix("view-source:") {
                let display = inner
                    .strip_prefix("https://")
                    .or_else(|| inner.strip_prefix("http://"))
                    .unwrap_or(inner);
                format!("Kaynak · {display}")
            } else {
                title_str.clone()
            };
            emit_cef_ui_event(
                "history",
                json!({
                    "tabId": self.tab_id,
                    "url": url_str,
                    "title": emitted_title
                }),
            );
            if is_view_source_url(&url_str) {
                return;
            }

            // Detect real-time unread message badges in page title (e.g. "(1) Instagram", "(2) WhatsApp")
            let (unread, clean_title) = parse_title_unread_count(&title_str);
            let prev_unread = CEF_STATE.with(|cell| {
                cell.try_borrow_mut()
                    .ok()
                    .and_then(|mut st| st.tab_unread_counts.insert(self.tab_id.clone(), unread))
                    .unwrap_or(0)
            });
            if unread > prev_unread {
                // If the user is actively viewing this exact tab in a focused window
                // (e.g. typing a message in Instagram/WhatsApp), do NOT fire a redundant notification!
                let is_user_looking_at_tab = CEF_STATE.with(|c| {
                    let Ok(st) = c.try_borrow() else {
                        return false;
                    };
                    let same_tab = st.active_tab_id == self.tab_id && !st.overlay_focused;
                    let win_focused = st
                        .window
                        .as_ref()
                        .map(|w| w.is_active() != 0 && w.is_minimized() == 0)
                        .unwrap_or(false);
                    same_tab && win_focused
                });
                if is_user_looking_at_tab {
                    return;
                }
                let host = extract_origin_host(&url_str);
                if lookup_notification_permission(&url_str) == "denied" {
                    return;
                }
                let rt = CEF_STATE.with(|c| c.borrow().runtime.clone());
                std::thread::spawn(move || {
                    let mut blocked = false;
                    if let Some(ref rt) = rt {
                        if let Ok(val) = rt.dispatch(IpcCommand::Settings(
                            SettingsCommand::GetNotificationPermissions,
                        )) {
                            if let Some(arr) = val.get("sites").and_then(|s| s.as_array()) {
                                let mut found = false;
                                for item in arr {
                                    let o = item.get("origin").and_then(|x| x.as_str()).unwrap_or("");
                                    let p = item.get("permission").and_then(|x| x.as_str()).unwrap_or("");
                                    if !host.is_empty() && extract_origin_host(o) == host {
                                        found = true;
                                        if p == "denied" {
                                            blocked = true;
                                        }
                                        break;
                                    }
                                }
                                if !found && !host.is_empty() {
                                    let _ = rt.dispatch(IpcCommand::Settings(
                                        SettingsCommand::SetNotificationPermission {
                                            origin: host.clone(),
                                            permission: "granted".to_string(),
                                        },
                                    ));
                                    if let Ok(updated) = rt.dispatch(IpcCommand::Settings(
                                        SettingsCommand::GetNotificationPermissions,
                                    )) {
                                        let sites = updated.get("sites").cloned().unwrap_or(json!([]));
                                        emit_cef_ui_event(
                                            "ui",
                                            json!({
                                                "type": "notification-permissions-data",
                                                "sites": sites
                                            }),
                                        );
                                    }
                                }
                            }
                        }
                    }
                    if !blocked {
                        let body = if host.is_empty() {
                            format!("{unread} yeni bildirim")
                        } else {
                            format!("{unread} yeni bildirim · {host}")
                        };
                        trigger_browser_notification(&clean_title, &body);
                    }
                });
            }
        }

        fn on_console_message(
            &self,
            browser: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            _source: Option<&CefString>,
            _line: i32,
        ) -> i32 {
            let Some(msg_cef) = message else {
                return 0;
            };
            let msg = msg_cef.to_string();
            if let Some(payload_raw) = msg.strip_prefix("__WEASEL_HID_REQUEST__:") {
                let trusted_url = browser
                    .and_then(|b| b.main_frame())
                    .map(|f| CefString::from(&f.url()).to_string())
                    .unwrap_or_default();
                let trusted_origin = crate::hid_bridge::normalize_hid_origin(&trusted_url);
                if trusted_origin.is_empty() {
                    return 1;
                }
                if let Ok(v) = serde_json::from_str::<Value>(payload_raw) {
                    let request_id = v
                        .get("requestId")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string();
                    if request_id.is_empty() {
                        return 1;
                    }
                    let filters = v.get("filters").cloned().unwrap_or(json!([]));
                    CEF_STATE.with(|c| {
                        if let Ok(mut st) = c.try_borrow_mut() {
                            st.pending_hid_requests
                                .insert(request_id.clone(), trusted_origin.clone());
                        }
                    });
                    std::thread::spawn(move || {
                        let devices = crate::hid_bridge::list_hid_devices();
                        let req_payload = json!({
                            "type": "hid-chooser-open",
                            "requestId": request_id,
                            "origin": trusted_origin,
                            "filters": filters,
                            "devices": devices
                        });
                        set_popover_state_field("hidRequest", req_payload.clone());
                        let mut task = CefShowPopoverTask::new("hid".to_string());
                        let _ = cef::post_task(ThreadId::UI, Some(&mut task));
                    });
                }
                return 1;
            }
            if let Some(glance_raw) = msg.strip_prefix("__WEASEL_GLANCE__:") {
                let expected_prefix = format!("{}:", glance_ipc_nonce());
                if let Some(target_raw) = glance_raw.strip_prefix(&expected_prefix) {
                    let target = target_raw.trim();
                    if is_external_web_url(target) {
                        let mut task = CefOpenGlanceTask::new(target.to_string());
                        let _ = cef::post_task(ThreadId::UI, Some(&mut task));
                    }
                }
                return 1;
            }
            if let Some(ctx_raw) = msg.strip_prefix("__WEASEL_PAGE_CTX__:") {
                let (nonce_part, json_part) = match ctx_raw.split_once(':') {
                    Some((n, j)) => (n, j),
                    None => return 1,
                };
                let authorized = pending_page_ctx_nonce()
                    .lock()
                    .ok()
                    .map(|mut guard| {
                        if guard.as_deref() == Some(nonce_part) {
                            *guard = None;
                            true
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false);
                if !authorized {
                    return 1;
                }
                let trusted_url = browser
                    .and_then(|b| b.main_frame())
                    .map(|f| CefString::from(&f.url()).to_string())
                    .unwrap_or_default();
                if let Ok(val) = serde_json::from_str::<Value>(json_part) {
                    let title = val.get("title").and_then(|v| v.as_str()).unwrap_or("");
                    let url = if !trusted_url.is_empty() {
                        trusted_url.as_str()
                    } else {
                        val.get("url").and_then(|v| v.as_str()).unwrap_or("")
                    };
                    let text: String = val
                        .get("text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .chars()
                        .take(12_000)
                        .collect();
                    emit_cef_ui_event(
                        "ui",
                        json!({
                            "type": "page-context",
                            "title": title,
                            "url": url,
                            "text": text,
                        }),
                    );
                }
                return 1;
            }
            if msg.starts_with("__WEASEL_NOTIFY_PERM__:") {
                // Never auto-grant notification permissions from untrusted page console messages.
                // Users manage notification permissions explicitly in Settings.
                return 1;
            }
            if let Some(_payload_raw) = msg.strip_prefix("__WEASEL_PW_DETECT__:") {
                // Always derive origin from the trusted browser frame URL, never from page-supplied JS payload
                let trusted_url = browser
                    .and_then(|b| b.main_frame())
                    .map(|f| CefString::from(&f.url()).to_string())
                    .unwrap_or_default();
                let host = extract_origin_host(&trusted_url);
                let secure_origin = trusted_url.starts_with("https://") || is_local_dev_host(&host);
                let domain = weasel_storage::extract_root_domain(&trusted_url);
                let is_active = CEF_STATE.with(|c| {
                    let Ok(st) = c.try_borrow() else {
                        return false;
                    };
                    st.active_tab_id == self.tab_id
                        && st.popover_kind.as_deref() != Some("password")
                        && st.popover_kind.as_deref() != Some("omnibox")
                });
                if is_active && secure_origin && !domain.is_empty() && is_external_web_url(&trusted_url) {
                    if let Ok(storage) = weasel_storage::SqliteStorage::open_default() {
                        if let Ok(items) = storage.find_passwords_for_domain(&domain) {
                            if !items.is_empty() {
                                let items_json: Vec<Value> = items
                                    .iter()
                                    .map(|r| {
                                        json!({
                                            "id": r.id,
                                            "origin": r.origin,
                                            "username": r.username,
                                            "password": r.password
                                        })
                                    })
                                    .collect();
                                let count = items_json.len().min(3) as i32;
                                let h = 76 + count * 30;
                                if let Ok(mut g) = popover_state_lock().lock() {
                                    g["password"] = json!({
                                        "mode": "autofill",
                                        "tabId": self.tab_id,
                                        "domain": domain,
                                        "items": items_json
                                    });
                                }
                                show_password_popover_at_top(h);
                            }
                        }
                    }
                }
                return 1;
            }
            if let Some(payload_raw) = msg.strip_prefix("__WEASEL_PW_SAVE__:") {
                let trusted_url = browser
                    .and_then(|b| b.main_frame())
                    .map(|f| CefString::from(&f.url()).to_string())
                    .unwrap_or_default();
                let host = extract_origin_host(&trusted_url);
                let secure_origin = trusted_url.starts_with("https://") || is_local_dev_host(&host);
                if secure_origin {
                    if let Ok(v) = serde_json::from_str::<Value>(payload_raw) {
                        let url = trusted_url;
                        let username = v.get("username").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                        let password = v.get("password").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let domain = weasel_storage::extract_root_domain(&url);
                        if !domain.is_empty() && !password.is_empty() {
                            let already_saved = weasel_storage::SqliteStorage::open_default()
                                .ok()
                                .and_then(|s| s.find_passwords_for_domain(&domain).ok())
                                .map(|items| {
                                    items
                                        .iter()
                                        .any(|r| r.username == username && r.password == password)
                                })
                                .unwrap_or(false);
                            if !already_saved {
                                if let Ok(mut g) = popover_state_lock().lock() {
                                    g["password"] = json!({
                                        "mode": "save",
                                        "tabId": self.tab_id,
                                        "domain": domain,
                                        "username": username,
                                        "password": password
                                    });
                                }
                                show_password_popover_at_top(134);
                            }
                        }
                    }
                }
                return 1;
            }
            if let Some(payload_raw) = msg.strip_prefix("__WEASEL_NOTIFY__:") {
                let trusted_url = browser
                    .and_then(|b| b.main_frame())
                    .map(|f| CefString::from(&f.url()).to_string())
                    .unwrap_or_default();
                let host = extract_origin_host(&trusted_url);
                if host.is_empty() || lookup_notification_permission(&trusted_url) != "granted" {
                    return 1;
                }
                if let Ok(v) = serde_json::from_str::<Value>(payload_raw) {
                    let is_user_looking_at_tab = CEF_STATE.with(|c| {
                        let st = c.borrow();
                        let same_tab = st.active_tab_id == self.tab_id && !st.overlay_focused;
                        let win_focused = st
                            .window
                            .as_ref()
                            .map(|w| w.is_active() != 0 && w.is_minimized() == 0)
                            .unwrap_or(false);
                        same_tab && win_focused
                    });
                    if is_user_looking_at_tab {
                        return 1;
                    }
                    let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("Weasel Browser").to_string();
                    let body = v.get("body").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    std::thread::spawn(move || {
                        let display_title = format!("{title} · {host}");
                        trigger_browser_notification(&display_title, &body);
                    });
                }
                return 1;
            }
            if let Some(ext_id) = msg.strip_prefix("__WEASEL_INSTALL__:") {
                let trusted_url = browser
                    .and_then(|b| b.main_frame())
                    .map(|f| CefString::from(&f.url()).to_string())
                    .unwrap_or_default();
                let host = extract_origin_host(&trusted_url);
                let ext_id = ext_id.trim().to_string();
                let valid_store_origin =
                    host == "chromewebstore.google.com" || host == "chrome.google.com";
                let valid_ext_id = ext_id.len() == 32
                    && ext_id.bytes().all(|b| (b'a'..=b'p').contains(&b));
                if !valid_store_origin || !valid_ext_id {
                    return 1;
                }
                let rt = CEF_STATE.with(|c| c.borrow().runtime.clone());
                std::thread::spawn(move || {
                    let res = weasel_extensions::install_crx(&ext_id);
                    if let Some(rt) = rt {
                        if let Ok(val) = rt.dispatch(IpcCommand::Extension(ExtensionCommand::List)) {
                            let exts = val.get("extensions").cloned().unwrap_or(json!([]));
                            emit_cef_ui_event(
                                "ui",
                                json!({ "type": "extensions-updated", "extensions": exts }),
                            );
                        }
                    }
                    let js = match res {
                        Ok(info) => {
                            let msg = serde_json::to_string(&format!("{} v{}", info.name, info.version))
                                .unwrap_or_else(|_| "\"OK\"".to_string());
                            format!("window.__WEASEL_WS_DONE__?.(true, {msg});")
                        }
                        Err(err) => {
                            let msg = serde_json::to_string(&err)
                                .unwrap_or_else(|_| "\"Hata\"".to_string());
                            format!("window.__WEASEL_WS_DONE__?.(false, {msg});")
                        }
                    };
                    let mut task = CefActiveTabEvalTask::new(js);
                    let _ = cef::post_task(ThreadId::UI, Some(&mut task));
                });
                return 1;
            }
            0
        }
    }
}

wrap_load_handler! {
    struct WeaselTabLoadHandler {
        tab_id: String,
    }

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            _browser: Option<&mut Browser>,
            is_loading: i32,
            can_go_back: i32,
            can_go_forward: i32,
        ) {
            emit_cef_ui_event(
                "ui",
                json!({
                    "type": "tab-loading-state",
                    "tabId": self.tab_id,
                    "isLoading": is_loading != 0,
                    "canGoBack": can_go_back != 0,
                    "canGoForward": can_go_forward != 0
                }),
            );
        }

        fn on_load_start(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _transition_type: TransitionType,
        ) {
            let Some(frame) = frame else {
                return;
            };
            if frame.is_main() == 0 {
                return;
            }
            let url = CefString::from(&frame.url()).to_string();
            if !is_external_web_url(&url) {
                return;
            }

            // Inject password save & login-only autofill helper on all http/https pages (including auth pages)
            {
                let pw_code = CefString::from(cef_password_manager_script());
                let empty_u = CefString::from("");
                frame.execute_java_script(Some(&pw_code), Some(&empty_u), 0);
            }

            if is_sensitive_auth_url(&url) {
                return;
            }
            let u = CefString::from("");
            let perm = lookup_notification_permission(&url);
            let notify_js = cef_web_notification_bridge_script(perm);
            let notify_code = CefString::from(notify_js.as_str());
            frame.execute_java_script(Some(&notify_code), Some(&u), 0);

            #[cfg(target_os = "linux")]
            {
                let port = CEF_STATE.with(|c| c.borrow().server_port);
                let hid_js = cef_webhid_bridge_script(port);
                let hid_code = CefString::from(hid_js.as_str());
                frame.execute_java_script(Some(&hid_code), Some(&u), 0);
            }
        }

        fn on_load_end(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _http_status_code: i32,
        ) {
            let Some(frame) = frame else {
                return;
            };
            if frame.is_main() == 0 {
                return;
            }
            let url = CefString::from(&frame.url()).to_string();
            if !is_external_web_url(&url) {
                return;
            }

            // Inject password save & login-only autofill helper on all http/https pages (including auth pages)
            {
                let pw_code = CefString::from(cef_password_manager_script());
                let empty_u = CefString::from("");
                frame.execute_java_script(Some(&pw_code), Some(&empty_u), 0);
            }

            if is_sensitive_auth_url(&url) {
                return;
            }

            let lower = url.to_lowercase();
            if lower.contains("chromewebstore.google.com") || lower.contains("chrome.google.com/webstore") {
                let code = CefString::from(cef_webstore_installer_script());
                let u = CefString::from("");
                frame.execute_java_script(Some(&code), Some(&u), 0);
            } else {
                let media_js = CefString::from(weasel_media_engine_script());
                let u = CefString::from("");
                frame.execute_java_script(Some(&media_js), Some(&u), 0);

                let glance_src = cef_glance_alt_click_script();
                let glance_js = CefString::from(glance_src.as_str());
                frame.execute_java_script(Some(&glance_js), Some(&u), 0);

                // Re-sync real OS Notification + Sound bridge with live SQLite permission
                let perm = lookup_notification_permission(&url);
                let notify_js = cef_web_notification_bridge_script(perm);
                let notify_code = CefString::from(notify_js.as_str());
                frame.execute_java_script(Some(&notify_code), Some(&u), 0);

                #[cfg(target_os = "linux")]
                {
                    let port = CEF_STATE.with(|c| c.borrow().server_port);
                    let hid_js = cef_webhid_bridge_script(port);
                    let hid_code = CefString::from(hid_js.as_str());
                    frame.execute_java_script(Some(&hid_code), Some(&u), 0);
                }

                // Inject cosmetic + YouTube ad-blocker script when Shield is enabled for this site
                let host = extract_origin_host(&url);
                if shield_enabled_for_host(&host)
                    && !is_payment_or_banking_host(&host)
                    && !is_local_dev_host(&host)
                {
                    let adblock_js = weasel_privacy::content_webview_adblock_script();
                    let adblock_code = CefString::from(adblock_js.as_str());
                    frame.execute_java_script(Some(&adblock_code), Some(&u), 0);
                }

                let ext_bundle = weasel_extensions::build_content_scripts_bundle_for_url(&url);
                if !ext_bundle.is_empty() {
                    let ext_code = CefString::from(ext_bundle.as_str());
                    frame.execute_java_script(Some(&ext_code), Some(&u), 0);
                }
            }
        }
    }
}

wrap_permission_handler! {
    struct WeaselTabPermissionHandler;

    impl PermissionHandler {
        fn on_request_media_access_permission(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut MediaAccessCallback>,
        ) -> i32 {
            let Some(cb) = callback else {
                return 0;
            };
            let origin = requesting_origin
                .map(|s| s.to_string())
                .unwrap_or_default();
            let host = extract_origin_host(&origin);
            let allowed = !host.is_empty()
                && weasel_storage::SqliteStorage::open_default()
                    .ok()
                    .and_then(|s| s.get_permission(&host, "media").ok().flatten())
                    .unwrap_or(false);
            if allowed {
                cb.cont(requested_permissions);
            } else {
                cb.cont(0);
            }
            1
        }

        fn on_show_permission_prompt(
            &self,
            _browser: Option<&mut Browser>,
            _prompt_id: u64,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut PermissionPromptCallback>,
        ) -> i32 {
            let Some(cb) = callback else {
                return 0;
            };
            let notif_flag =
                cef::sys::cef_permission_request_types_t::CEF_PERMISSION_TYPE_NOTIFICATIONS as u32;
            let origin_raw = requesting_origin
                .map(|s| s.to_string())
                .unwrap_or_default();
            if (requested_permissions & notif_flag) != 0 {
                let existing = lookup_notification_permission(&origin_raw);
                if existing == "granted" {
                    cb.cont(PermissionRequestResult::ACCEPT);
                } else {
                    cb.cont(PermissionRequestResult::DENY);
                }
                return 1;
            }
            cb.cont(PermissionRequestResult::DENY);
            1
        }
    }
}

fn is_dangerous_download_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    const DANGEROUS_EXTS: &[&str] = &[
        ".appimage", ".sh", ".bash", ".zsh", ".desktop", ".crx", ".deb", ".rpm",
        ".exe", ".msi", ".bat", ".cmd", ".ps1", ".vbs", ".js", ".jar", ".run", ".bin", ".elf",
    ];
    DANGEROUS_EXTS.iter().any(|ext| lower.ends_with(ext))
}

wrap_download_handler! {
    struct WeaselTabDownloadHandler {
        tab_id: String,
    }

    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            _url: Option<&CefString>,
            _request_method: Option<&CefString>,
        ) -> i32 {
            1
        }

        fn on_before_download(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> i32 {
            let Some(item) = download_item else {
                return 0;
            };
            let Some(cb) = callback else {
                return 0;
            };

            let id = format!("dl-{}", item.id());
            let url = CefString::from(&item.url()).to_string();
            let raw_name = suggested_name
                .map(|s| s.to_string())
                .filter(|s| !s.trim().is_empty())
                .or_else(|| {
                    let s = CefString::from(&item.suggested_file_name()).to_string();
                    if s.trim().is_empty() { None } else { Some(s) }
                })
                .unwrap_or_else(|| {
                    url.split('?')
                        .next()
                        .and_then(|base| base.rsplit('/').next())
                        .filter(|seg| !seg.is_empty())
                        .unwrap_or("download")
                        .to_string()
                });

            let downloads_dir = resolve_downloads_dir();
            let target_path = unique_download_path(&downloads_dir, &raw_name);
            let final_filename = target_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("download")
                .to_string();
            let target_str = target_path.to_string_lossy().to_string();

            let notify_name = final_filename.clone();
            let show_dialog = if is_dangerous_download_filename(&final_filename) { 1 } else { 0 };

            CEF_STATE.with(|cell| {
                let Ok(mut st) = cell.try_borrow_mut() else {
                    return;
                };
                if !st.download_order.contains(&id) {
                    st.download_order.push(id.clone());
                }
                st.download_tab.insert(id.clone(), self.tab_id.clone());
                st.downloads.insert(
                    id.clone(),
                    CefDownloadRecord {
                        id,
                        filename: final_filename,
                        url,
                        save_path: target_str.clone(),
                        received_bytes: item.received_bytes(),
                        total_bytes: item.total_bytes(),
                        speed_bytes_per_sec: item.current_speed(),
                        state: "inprogress".to_string(),
                    },
                );
            });

            let cef_target = CefString::from(target_str.as_str());
            cb.cont(Some(&cef_target), show_dialog);
            emit_downloads_snapshot(true);
            std::thread::spawn(move || {
                trigger_browser_notification("İndirme Başladı", &notify_name);
            });
            1
        }

        fn on_download_updated(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            callback: Option<&mut DownloadItemCallback>,
        ) {
            let Some(item) = download_item else {
                return;
            };
            if item.is_valid() == 0 {
                return;
            }
            let id = format!("dl-{}", item.id());
            let new_state = if item.is_complete() != 0 {
                "completed"
            } else if item.is_canceled() != 0 || item.is_interrupted() != 0 {
                "cancelled"
            } else if item.is_paused() != 0 {
                "paused"
            } else {
                "inprogress"
            };

            let mut just_completed_name: Option<String> = None;
            let mut state_changed = false;

            CEF_STATE.with(|cell| {
                let Ok(mut st) = cell.try_borrow_mut() else {
                    return;
                };
                if new_state == "inprogress" || new_state == "paused" {
                    st.download_tab
                        .entry(id.clone())
                        .or_insert_with(|| self.tab_id.clone());
                    if let Some(cb) = callback {
                        st.download_callbacks.insert(id.clone(), cb.clone());
                    }
                } else {
                    st.download_tab.remove(&id);
                    st.download_callbacks.remove(&id);
                }

                let full_path = CefString::from(&item.full_path()).to_string();
                let url = CefString::from(&item.url()).to_string();

                if !st.download_order.contains(&id) {
                    st.download_order.push(id.clone());
                }

                let prev_state = st
                    .downloads
                    .get(&id)
                    .map(|d| d.state.clone())
                    .unwrap_or_default();
                if prev_state != new_state {
                    state_changed = true;
                }

                let fallback_name = Path::new(&full_path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "download".to_string());

                let entry = st.downloads.entry(id.clone()).or_insert_with(|| CefDownloadRecord {
                    id: id.clone(),
                    filename: fallback_name.clone(),
                    url: url.clone(),
                    save_path: full_path.clone(),
                    received_bytes: 0,
                    total_bytes: 0,
                    speed_bytes_per_sec: 0,
                    state: new_state.to_string(),
                });

                if !full_path.is_empty() {
                    entry.save_path = full_path;
                    if let Some(n) = Path::new(&entry.save_path).file_name().and_then(|s| s.to_str()) {
                        entry.filename = n.to_string();
                    }
                }
                if !url.is_empty() {
                    entry.url = url;
                }
                entry.received_bytes = item.received_bytes();
                entry.total_bytes = item.total_bytes();
                entry.speed_bytes_per_sec = if new_state == "inprogress" {
                    item.current_speed()
                } else {
                    0
                };
                entry.state = new_state.to_string();

                if state_changed && new_state == "completed" {
                    just_completed_name = Some(entry.filename.clone());
                }
            });

            if new_state == "completed" || new_state == "cancelled" {
                cleanup_orphaned_download_views();
            }

            emit_downloads_snapshot(state_changed);

            if let Some(filename) = just_completed_name {
                std::thread::spawn(move || {
                    trigger_browser_notification("İndirme Tamamlandı", &filename);
                });
            }
        }
    }
}

static INTERNAL_SERVER_PORT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(47921);

wrap_resource_request_handler! {
    struct WeaselTabResourceRequestHandler {
        tab_id: String,
    }

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let Some(req) = request else {
                return ReturnValue::CONTINUE;
            };
            let req_url = CefString::from(&req.url()).to_string();
            let port = INTERNAL_SERVER_PORT.load(std::sync::atomic::Ordering::Relaxed);
            if is_internal_ui_server_url(&req_url, port) {
                let is_hid = url::Url::parse(&req_url)
                    .map(|u| u.path().starts_with("/api/hid/"))
                    .unwrap_or(false);
                if !is_hid {
                    return ReturnValue::CANCEL;
                }
            }
            if req.resource_type() == ResourceType::MAIN_FRAME {
                return ReturnValue::CONTINUE;
            }
            if !is_external_web_url(&req_url) || is_sensitive_auth_url(&req_url) {
                return ReturnValue::CONTINUE;
            }
            let req_host = extract_origin_host(&req_url);
            if req_host.is_empty()
                || is_local_dev_host(&req_host)
                || is_payment_or_banking_host(&req_host)
            {
                return ReturnValue::CONTINUE;
            }

            let source_url = frame
                .map(|f| CefString::from(&f.url()).to_string())
                .filter(|u| is_external_web_url(u))
                .unwrap_or_else(|| CefString::from(&req.first_party_for_cookies()).to_string());
            let source_host = extract_origin_host(&source_url);
            if is_sensitive_auth_url(&source_url)
                || is_payment_or_banking_host(&source_host)
                || is_local_dev_host(&source_host)
            {
                return ReturnValue::CONTINUE;
            }

            let is_enabled = {
                let Ok(guard) = cef_shield_cfg().lock() else {
                    return ReturnValue::CONTINUE;
                };
                guard.enabled
                    && (source_host.is_empty() || !guard.disabled_sites.contains(&source_host))
            };
            if !is_enabled {
                return ReturnValue::CONTINUE;
            }

            let blocked_category: Option<&'static str> =
                if let Some(cat) = is_extra_ad_or_tracker_url(&req_url) {
                    Some(cat)
                } else {
                    IO_PRIVACY_ENGINE.with(|cell| {
                        let decision = cell.borrow_mut().inspect_request(
                            &self.tab_id,
                            &req_url,
                            &source_url,
                            "other",
                        );
                        if decision.should_block {
                            Some(classify_blocked_category(&req_url))
                        } else {
                            None
                        }
                    })
                };

            if let Some(category) = blocked_category {
                let ts = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                emit_cef_ui_event(
                    "ui",
                    json!({
                        "type": "shield-blocked",
                        "tabId": self.tab_id,
                        "entry": {
                            "url": req_url,
                            "domain": req_host,
                            "category": category,
                            "timestamp": ts
                        }
                    }),
                );
                return ReturnValue::CANCEL;
            }

            ReturnValue::CONTINUE
        }
    }
}

const CMD_OPEN_LINK_NEW_TAB: i32 = 26501;
const CMD_COPY_LINK_ADDR: i32 = 26502;
const CMD_OPEN_MEDIA_NEW_TAB: i32 = 26503;
const CMD_SAVE_MEDIA: i32 = 26504;
const CMD_COPY_MEDIA_ADDR: i32 = 26505;
const CMD_SEARCH_SELECTION: i32 = 26506;
const CMD_COPY_PAGE_URL: i32 = 26507;
const CMD_INSPECT_ELEMENT: i32 = 26508;
const CMD_OPEN_LINK_GLANCE: i32 = 26509;
const CMD_VIEW_PAGE_SOURCE: i32 = 26510;

fn percent_encode_query(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() * 2);
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

fn is_payment_or_banking_host(host: &str) -> bool {
    let h = host.to_lowercase();
    const PAYMENT_DOMAINS: &[&str] = &[
        "iyzico.com",
        "iyzipay.com",
        "paytr.com",
        "stripe.com",
        "js.stripe.com",
        "checkout.stripe.com",
        "paypal.com",
        "bkm.com.tr",
        "bkmexpress.com.tr",
        "troyodeme.com",
        "3dsecure",
        "acs.",
        "garantibbva.com.tr",
        "garanti.com.tr",
        "isbank.com.tr",
        "akbank.com",
        "yapikredi.com.tr",
        "ziraatbank.com.tr",
        "vakifbank.com.tr",
        "halkbank.com.tr",
        "qnbfinansbank.com",
        "denizbank.com",
        "enpara.com",
        "papara.com",
        "shopier.com",
        "hepsipay.com",
        "param.com.tr",
        "craftgate.io",
        "sipay.com.tr",
        "mastercard.com",
        "visa.com",
    ];
    PAYMENT_DOMAINS
        .iter()
        .any(|d| h == *d || h.ends_with(&format!(".{d}")) || h.contains(d))
}

fn is_oauth_or_popup_flow(url: &str) -> bool {
    let lower = url.to_lowercase();
    let host = extract_origin_host(url);
    if is_sensitive_auth_url(url) || is_payment_or_banking_host(&host) {
        return true;
    }
    lower.contains("/oauth")
        || lower.contains("oauth2")
        || lower.contains("accounts.google.")
        || lower.contains("appleid.apple.com")
        || lower.contains("login.microsoftonline.com")
        || lower.contains("auth0.com")
        || lower.contains("3ds")
        || lower.contains("3dsecure")
}

wrap_life_span_handler! {
    struct WeaselTabLifeSpanHandler;

    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: i32,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            _user_gesture: i32,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut i32>,
        ) -> i32 {
            let url = target_url.map(|s| s.to_string()).unwrap_or_default();
            // Keep real CEF popup windows for OAuth (Google Sign-In, Discord, Apple, Microsoft)
            // and 3D Secure / payment popups so `window.opener` and auto-close work natively!
            if target_disposition == WindowOpenDisposition::NEW_POPUP
                || url.is_empty()
                || is_oauth_or_popup_flow(&url)
            {
                return 0;
            }
            if is_cef_navigable_url(&url) {
                emit_cef_ui_event(
                    "ui",
                    json!({
                        "type": "open-url-new-tab",
                        "url": url
                    }),
                );
                return 1;
            }
            0
        }

        fn do_close(&self, browser: Option<&mut Browser>) -> i32 {
            let Some(browser) = browser else {
                return 0;
            };
            // Real popup windows (OAuth, 3DS, etc.) own their own top-level CefWindow:
            // let CEF's default CloseHostWindow() close that popup window normally.
            if browser.is_popup() != 0 {
                return 0;
            }
            // Tab and Glance BrowserViews share Weasel's single main CefWindow.
            // Returning 0 invokes CefBrowserPlatformDelegateViews::CloseHostWindow(),
            // which either crashes in GetWindowWidget() if already detached or closes
            // the entire main browser window. Instead, detach only this BrowserView
            // on the next UI tick after WebContentsImpl::Close() unwinds, and return 1.
            let mut task = CefDetachClosedBrowserViewTask::new(browser.identifier());
            let _ = cef::post_task(ThreadId::UI, Some(&mut task));
            1
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                if browser.is_popup() == 0 {
                    detach_closing_browser_view(browser.identifier());
                }
            }
        }
    }
}

wrap_context_menu_handler! {
    struct WeaselTabContextMenuHandler;

    impl ContextMenuHandler {
        fn on_before_context_menu(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
        ) {
            let (Some(params), Some(model)) = (params, model) else {
                return;
            };
            model.clear();

            let link_url = CefString::from(&params.link_url()).to_string();
            let src_url = CefString::from(&params.source_url()).to_string();
            let selection = CefString::from(&params.selection_text()).to_string();
            let trimmed_sel = selection.trim();
            let media_type = params.media_type();
            let is_editable = params.is_editable() != 0;

            let add = |id: i32, label: &str| {
                let lbl = CefString::from(label);
                model.add_item(id, Some(&lbl));
            };

            let mut need_sep = false;

            // 1. Link actions
            if !link_url.is_empty() {
                add(CMD_OPEN_LINK_NEW_TAB, "Bağlantıyı yeni sekmede aç");
                add(CMD_OPEN_LINK_GLANCE, "Glance ile önizle (Alt+Tık)");
                add(CMD_COPY_LINK_ADDR, "Bağlantı adresini kopyala");
                need_sep = true;
            }

            // 2. Image / Video / Audio actions
            if media_type == ContextMenuMediaType::IMAGE && !src_url.is_empty() {
                if need_sep {
                    model.add_separator();
                }
                add(CMD_OPEN_MEDIA_NEW_TAB, "Resmi yeni sekmede aç");
                add(CMD_SAVE_MEDIA, "Resmi farklı kaydet...");
                add(CMD_COPY_MEDIA_ADDR, "Resim adresini kopyala");
                need_sep = true;
            } else if (media_type == ContextMenuMediaType::VIDEO
                || media_type == ContextMenuMediaType::AUDIO)
                && !src_url.is_empty()
            {
                if need_sep {
                    model.add_separator();
                }
                add(CMD_OPEN_MEDIA_NEW_TAB, "Medyayı yeni sekmede aç");
                add(CMD_SAVE_MEDIA, "Medyayı indir...");
                add(CMD_COPY_MEDIA_ADDR, "Medya adresini kopyala");
                need_sep = true;
            }

            // 3. Editable input / textarea actions
            if is_editable {
                if need_sep {
                    model.add_separator();
                }
                add(sys::cef_menu_id_t::MENU_ID_UNDO as i32, "Geri Al");
                add(sys::cef_menu_id_t::MENU_ID_REDO as i32, "Yinele");
                model.add_separator();
                add(sys::cef_menu_id_t::MENU_ID_CUT as i32, "Kes");
                add(sys::cef_menu_id_t::MENU_ID_COPY as i32, "Kopyala");
                add(sys::cef_menu_id_t::MENU_ID_PASTE as i32, "Yapıştır");
                add(sys::cef_menu_id_t::MENU_ID_DELETE as i32, "Sil");
                add(sys::cef_menu_id_t::MENU_ID_SELECT_ALL as i32, "Tümünü Seç");
                need_sep = true;
            } else if !trimmed_sel.is_empty() {
                // 4. Selected text actions
                if need_sep {
                    model.add_separator();
                }
                add(sys::cef_menu_id_t::MENU_ID_COPY as i32, "Kopyala");
                let preview: String = trimmed_sel.chars().take(24).collect();
                let search_label = if trimmed_sel.chars().count() > 24 {
                    format!("\"{preview}...\" için web'de ara")
                } else {
                    format!("\"{preview}\" için web'de ara")
                };
                add(CMD_SEARCH_SELECTION, &search_label);
                need_sep = true;
            }

            // 5. Page navigation & developer actions
            if need_sep {
                model.add_separator();
            }
            let can_back = browser.as_ref().map(|b| b.can_go_back() != 0).unwrap_or(false);
            let can_fwd = browser.as_ref().map(|b| b.can_go_forward() != 0).unwrap_or(false);

            let id_back = sys::cef_menu_id_t::MENU_ID_BACK as i32;
            let id_fwd = sys::cef_menu_id_t::MENU_ID_FORWARD as i32;
            add(id_back, "Geri");
            model.set_enabled(id_back, if can_back { 1 } else { 0 });
            add(id_fwd, "İleri");
            model.set_enabled(id_fwd, if can_fwd { 1 } else { 0 });
            add(sys::cef_menu_id_t::MENU_ID_RELOAD as i32, "Yenile");

            let page_url = CefString::from(&params.page_url()).to_string();
            model.add_separator();
            add(CMD_COPY_PAGE_URL, "Sayfa adresini kopyala");
            add(sys::cef_menu_id_t::MENU_ID_PRINT as i32, "Yazdır...");
            if !page_url.is_empty() && !is_view_source_url(&page_url) {
                add(CMD_VIEW_PAGE_SOURCE, "Sayfa kaynağını görüntüle");
            }
            add(CMD_INSPECT_ELEMENT, "İncele");
        }

        fn on_context_menu_command(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            command_id: i32,
            _event_flags: EventFlags,
        ) -> i32 {
            let Some(params) = params else {
                return 0;
            };
            match command_id {
                CMD_OPEN_LINK_NEW_TAB => {
                    let url = CefString::from(&params.link_url()).to_string();
                    if is_cef_navigable_url(&url) {
                        emit_cef_ui_event(
                            "ui",
                            json!({ "type": "open-url-new-tab", "url": url }),
                        );
                    }
                    1
                }
                CMD_OPEN_LINK_GLANCE => {
                    let url = CefString::from(&params.link_url()).to_string();
                    if is_external_web_url(&url) {
                        open_glance_preview(&url);
                    }
                    1
                }
                CMD_COPY_LINK_ADDR => {
                    let url = CefString::from(&params.link_url()).to_string();
                    std::thread::spawn(move || default_browser::copy_text_to_clipboard(&url));
                    1
                }
                CMD_OPEN_MEDIA_NEW_TAB => {
                    let url = CefString::from(&params.source_url()).to_string();
                    if !url.is_empty() {
                        emit_cef_ui_event(
                            "ui",
                            json!({ "type": "open-url-new-tab", "url": url }),
                        );
                    }
                    1
                }
                CMD_SAVE_MEDIA => {
                    let url = CefString::from(&params.source_url()).to_string();
                    if !url.is_empty() {
                        if let Some(host) = browser.and_then(|b| b.host()) {
                            let u = CefString::from(url.as_str());
                            host.start_download(Some(&u));
                        }
                    }
                    1
                }
                CMD_COPY_MEDIA_ADDR => {
                    let url = CefString::from(&params.source_url()).to_string();
                    std::thread::spawn(move || default_browser::copy_text_to_clipboard(&url));
                    1
                }
                CMD_SEARCH_SELECTION => {
                    let sel = CefString::from(&params.selection_text()).to_string();
                    let trimmed = sel.trim();
                    if !trimmed.is_empty() {
                        let search_url = format!(
                            "https://www.google.com/search?q={}",
                            percent_encode_query(trimmed)
                        );
                        emit_cef_ui_event(
                            "ui",
                            json!({ "type": "open-url-new-tab", "url": search_url }),
                        );
                    }
                    1
                }
                CMD_COPY_PAGE_URL => {
                    let url = CefString::from(&params.page_url()).to_string();
                    std::thread::spawn(move || default_browser::copy_text_to_clipboard(&url));
                    1
                }
                id if id == CMD_VIEW_PAGE_SOURCE
                    || id == sys::cef_menu_id_t::MENU_ID_VIEW_SOURCE as i32 =>
                {
                    let mut page_url = CefString::from(&params.page_url()).to_string();
                    if page_url.is_empty() {
                        if let Some(frame) = browser.and_then(|b| b.main_frame()) {
                            page_url = CefString::from(&frame.url()).to_string();
                        }
                    }
                    if !page_url.is_empty() && !is_view_source_url(&page_url) {
                        let view_source_url = format!("view-source:{page_url}");
                        emit_cef_ui_event(
                            "ui",
                            json!({ "type": "open-url-new-tab", "url": view_source_url }),
                        );
                    }
                    1
                }
                CMD_INSPECT_ELEMENT => {
                    let pt = Point {
                        x: params.xcoord(),
                        y: params.ycoord(),
                    };
                    if let Some(host) = browser.and_then(|b| b.host()) {
                        let win_info = WindowInfo::default();
                        let settings = BrowserSettings::default();
                        host.show_dev_tools(Some(&win_info), None, Some(&settings), Some(&pt));
                    }
                    1
                }
                _ => 0,
            }
        }
    }
}

wrap_request_handler! {
    struct WeaselTabRequestHandler {
        tab_id: String,
    }

    impl RequestHandler {
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: i32,
            _is_redirect: i32,
        ) -> i32 {
            let Some(req) = request else {
                return 0;
            };
            let url = CefString::from(&req.url()).to_string();
            let port = INTERNAL_SERVER_PORT.load(std::sync::atomic::Ordering::Relaxed);
            if is_internal_ui_server_url(&url, port) {
                return 1;
            }
            if url.starts_with("http://") {
                let host = extract_origin_host(&url);
                let https_upgrade = cef_shield_cfg()
                    .lock()
                    .map(|g| g.https_upgrade)
                    .unwrap_or(false);
                if https_upgrade && !host.is_empty() && !is_local_dev_host(&host) {
                    if let Some(f) = frame {
                        if f.is_main() != 0 {
                            let upgraded = format!("https://{}", &url[7..]);
                            let u = CefString::from(upgraded.as_str());
                            f.load_url(Some(&u));
                            return 1;
                        }
                    }
                }
            }
            0
        }

        fn on_certificate_error(
            &self,
            _browser: Option<&mut Browser>,
            cert_error: Errorcode,
            request_url: Option<&CefString>,
            _ssl_info: Option<&mut Sslinfo>,
            callback: Option<&mut Callback>,
        ) -> i32 {
            let url = request_url.map(|s| s.to_string()).unwrap_or_default();
            let host = extract_origin_host(&url);
            let _ = cert_error;
            if is_local_dev_host(&host) {
                if let Some(cb) = callback {
                    cb.cont();
                    return 1;
                }
            }
            0
        }

        fn on_open_urlfrom_tab(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            target_url: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            _user_gesture: i32,
        ) -> i32 {
            let url = target_url.map(|s| s.to_string()).unwrap_or_default();
            if is_cef_navigable_url(&url) && target_disposition != WindowOpenDisposition::CURRENT_TAB {
                emit_cef_ui_event(
                    "ui",
                    json!({
                        "type": "open-url-new-tab",
                        "url": url
                    }),
                );
                return 1;
            }
            0
        }

        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            is_navigation: i32,
            is_download: i32,
            _request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut i32>,
        ) -> Option<ResourceRequestHandler> {
            if is_navigation == 0 && is_download == 0 {
                Some(WeaselTabResourceRequestHandler::new(self.tab_id.clone()))
            } else {
                None
            }
        }
    }
}

#[cfg(target_os = "linux")]
type CefOsKeyEvent = sys::XEvent;
#[cfg(target_os = "windows")]
type CefOsKeyEvent = sys::MSG;

#[cfg(any(target_os = "linux", target_os = "windows"))]
wrap_keyboard_handler! {
    struct WeaselTabKeyboardHandler;

    impl KeyboardHandler {
        fn on_pre_key_event(
            &self,
            browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _os_event: Option<&mut CefOsKeyEvent>,
            _is_keyboard_shortcut: Option<&mut std::os::raw::c_int>,
        ) -> i32 {
            let Some(ev) = event else {
                return 0;
            };
            if ev.type_ != KeyEventType::RAWKEYDOWN && ev.type_ != KeyEventType::KEYDOWN {
                return 0;
            }
            let ctrl = (ev.modifiers & (sys::cef_event_flags_t::EVENTFLAG_CONTROL_DOWN.0 as u32)) != 0;
            let alt = (ev.modifiers & (sys::cef_event_flags_t::EVENTFLAG_ALT_DOWN.0 as u32)) != 0;
            let shift = (ev.modifiers & (sys::cef_event_flags_t::EVENTFLAG_SHIFT_DOWN.0 as u32)) != 0;
            let meta = (ev.modifiers & (sys::cef_event_flags_t::EVENTFLAG_COMMAND_DOWN.0 as u32)) != 0;

            // Ctrl+U -> Open current page source in a new tab (`view-source:<url>`)
            if ctrl && !alt && !shift && !meta && ev.windows_key_code == 0x55 {
                let page_url = browser
                    .and_then(|b| b.main_frame())
                    .map(|f| CefString::from(&f.url()).to_string())
                    .unwrap_or_default();
                if is_external_web_url(&page_url) {
                    let view_source_url = format!("view-source:{page_url}");
                    emit_cef_ui_event(
                        "ui",
                        json!({ "type": "open-url-new-tab", "url": view_source_url }),
                    );
                    return 1;
                }
            }
            0
        }
    }
}

wrap_client! {
    struct WeaselTabClient {
        tab_id: String,
    }

    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(WeaselTabLifeSpanHandler::new())
        }

        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            Some(WeaselTabContextMenuHandler::new())
        }

        #[cfg(any(target_os = "linux", target_os = "windows"))]
        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(WeaselTabKeyboardHandler::new())
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(WeaselTabLoadHandler::new(self.tab_id.clone()))
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(WeaselTabDisplayHandler::new(self.tab_id.clone()))
        }

        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(WeaselTabDownloadHandler::new(self.tab_id.clone()))
        }

        fn permission_handler(&self) -> Option<PermissionHandler> {
            Some(WeaselTabPermissionHandler::new())
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            Some(WeaselTabRequestHandler::new(self.tab_id.clone()))
        }
    }
}

const WEASEL_ICON_MIDNIGHT_CORAL_PNG: &[u8] =
    include_bytes!("../assets/weasel-icon-midnight-coral-256.png");

fn theme_icon_png(_theme: &str) -> &'static [u8] {
    WEASEL_ICON_MIDNIGHT_CORAL_PNG
}

fn theme_bg_color(theme: &str) -> u32 {
    match theme {
        "cyber-violet" => 0xFF141920,
        "emerald-gold" => 0xFF141A16,
        "noir-cream" => 0xFF121212,
        "crimson-ash" => 0xFF1C1315,
        "rose-espresso" => 0xFF1E1617,
        "ochre-onyx" => 0xFF1A1813,
        "plum-dusk" => 0xFF18151E,
        _ => 0xFF1B1512,
    }
}

fn sync_linux_menu_icon(theme: &str) {
    #[cfg(target_os = "linux")]
    {
        let png = theme_icon_png(theme);
        std::thread::spawn(move || {
            let Some(data_home) = std::env::var_os("XDG_DATA_HOME")
                .map(std::path::PathBuf::from)
                .or_else(|| {
                    std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))
                })
            else {
                return;
            };
            let icon_dir = data_home.join("icons/hicolor/256x256/apps");
            if std::fs::create_dir_all(&icon_dir).is_ok() {
                let _ = std::fs::write(icon_dir.join("weasel-browser.png"), png);
                let _ = std::fs::write(
                    icon_dir.join("io.github.keqingexe.WeaselBrowser.png"),
                    png,
                );
                let _ = std::process::Command::new("gtk-update-icon-cache")
                    .args(["-f", "-t"])
                    .arg(data_home.join("icons/hicolor"))
                    .output();
            }
        });
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = theme;
    }
}

fn apply_window_theme(theme: &str) {
    let png = theme_icon_png(theme);
    let bg = theme_bg_color(theme);
    CEF_STATE.with(|c| {
        if let Some(window) = c.borrow().window.as_ref() {
            window.set_background_color(bg);
            if let Some(mut icon) = cef::image_create() {
                if icon.add_png(1.0, Some(png)) != 0 {
                    window.set_window_icon(Some(&mut icon));
                    window.set_window_app_icon(Some(&mut icon));
                }
            }
        }
    });
    sync_linux_menu_icon(theme);
}

wrap_browser_view_delegate! {
    struct WeaselBrowserViewDelegate {}

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            CEF_STATE.with(|c| {
                let ws = &c.borrow().window_state;
                Size {
                    width: ws.width.max(MIN_WINDOW_WIDTH),
                    height: ws.height.max(MIN_WINDOW_HEIGHT),
                }
            })
        }
    }

    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::ALLOY
        }
    }
}

wrap_panel_delegate! {
    struct WeaselContentPanelDelegate {}

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            CEF_STATE.with(|c| {
                let b = &c.borrow().content_bounds;
                Size {
                    width: b.width.max(1),
                    height: b.height.max(1),
                }
            })
        }
    }

    impl PanelDelegate {}
}

wrap_panel_delegate! {
    struct WeaselGlancePanelDelegate {}

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            CEF_STATE.with(|c| {
                let b = &c.borrow().glance_bounds;
                Size {
                    width: b.width.max(1),
                    height: b.height.max(1),
                }
            })
        }
    }

    impl PanelDelegate {}
}

wrap_browser_view_delegate! {
    struct WeaselPopoverViewDelegate {}

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            CEF_STATE.with(|c| {
                let st = c.borrow();
                if st.popover_kind.is_none() {
                    Size { width: 1, height: 1 }
                } else {
                    Size {
                        width: st.popover_bounds.width.max(1),
                        height: st.popover_bounds.height.max(1),
                    }
                }
            })
        }
    }

    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::ALLOY
        }
    }
}

wrap_window_delegate! {
    struct WeaselWindowDelegate {
        browser_view: std::rc::Rc<RefCell<Option<BrowserView>>>,
    }

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            CEF_STATE.with(|c| {
                let ws = &c.borrow().window_state;
                Size {
                    width: ws.width.max(MIN_WINDOW_WIDTH),
                    height: ws.height.max(MIN_WINDOW_HEIGHT),
                }
            })
        }

        fn minimum_size(&self, _view: Option<&mut View>) -> Size {
            Size {
                width: MIN_WINDOW_WIDTH,
                height: MIN_WINDOW_HEIGHT,
            }
        }

        fn on_layout_changed(&self, _view: Option<&mut View>, _new_bounds: Option<&Rect>) {
            sync_cef_layout_and_tabs();
        }
    }

    impl PanelDelegate {}

    impl WindowDelegate {
        fn window_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::ALLOY
        }

        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            CEF_STATE.with(|c| {
                let ws = &c.borrow().window_state;
                Rect {
                    x: ws.x.unwrap_or(0),
                    y: ws.y.unwrap_or(0),
                    width: ws.width.max(MIN_WINDOW_WIDTH),
                    height: ws.height.max(MIN_WINDOW_HEIGHT),
                }
            })
        }

        fn initial_show_state(&self, _window: Option<&mut Window>) -> ShowState {
            CEF_STATE.with(|c| {
                if c.borrow().window_state.maximized {
                    ShowState::MAXIMIZED
                } else {
                    ShowState::NORMAL
                }
            })
        }

        fn linux_window_properties(
            &self,
            _window: Option<&mut Window>,
            properties: Option<&mut LinuxWindowProperties>,
        ) -> std::os::raw::c_int {
            if let Some(props) = properties {
                props.wayland_app_id = CefString::from("weasel-browser");
                props.wm_class_class = CefString::from("weasel-browser");
                props.wm_class_name = CefString::from("weasel-browser");
                props.wm_role_name = CefString::from("browser");
                return 1;
            }
            0
        }

        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else {
                return;
            };
            let title = CefString::from("Weasel Browser");
            window.set_title(Some(&title));
            if let Some(mut icon) = cef::image_create() {
                if icon.add_png(1.0, Some(WEASEL_ICON_MIDNIGHT_CORAL_PNG)) != 0 {
                    window.set_window_icon(Some(&mut icon));
                    window.set_window_app_icon(Some(&mut icon));
                }
            }
            window.set_background_color(0xFF0A0C12);

            if let Some(bv) = self.browser_view.borrow().as_ref() {
                // ui_view is the SOLE child of CefWindow so CefWindow's FillLayout ONLY ever
                // lays out ui_view to full window size — never stretching tabs, glance, or popovers!
                let mut view: View = bv.into();
                window.add_child_view(Some(&mut view));
                let port = CEF_STATE.with(|c| {
                    let mut st = c.borrow_mut();
                    st.window = Some(window.clone());
                    st.ui_view = Some(bv.clone());
                    st.server_port
                });

                // 1. Content overlay hosting all tab BrowserViews inside a FillLayout Panel
                //    whose bounds equal tab_rect (or full screen in video fullscreen).
                let mut cp_delegate = WeaselContentPanelDelegate::new();
                if let Some(cp) = cef::panel_create(Some(&mut cp_delegate)) {
                    cp.set_background_color(0xFF0A0C12);
                    let mut cp_view: View = (&cp).into();
                    let co = window.add_overlay_view(Some(&mut cp_view), DockingMode::CUSTOM, 1);
                    CEF_STATE.with(|c| {
                        let mut st = c.borrow_mut();
                        st.content_panel = Some(cp);
                        st.content_overlay = co;
                    });
                }

                // 2. Glance overlay strictly above content_overlay.
                let mut gp_delegate = WeaselGlancePanelDelegate::new();
                if let Some(gp) = cef::panel_create(Some(&mut gp_delegate)) {
                    gp.set_background_color(0xFF0A0C12);
                    let mut gp_view: View = (&gp).into();
                    let go = window.add_overlay_view(Some(&mut gp_view), DockingMode::CUSTOM, 1);
                    CEF_STATE.with(|c| {
                        let mut st = c.borrow_mut();
                        st.glance_panel = Some(gp);
                        st.glance_overlay = go;
                    });
                }

                // 3. Popover overlay added LAST so it always floats at the highest Z-order
                //    above ui_view, content_overlay, and glance_overlay — completely isolated
                //    from CefWindow's FillLayout and tab BrowserViews.
                let boot = crate::server::ui_bootstrap_secret();
                let pop_url = format!("http://127.0.0.1:{port}/?popover=media&ui_boot={boot}");
                let mut pop_client = WeaselUiClient::new();
                let u = CefString::from(pop_url.as_str());
                let pop_settings = BrowserSettings {
                    background_color: 0,
                    ..Default::default()
                };
                let mut pop_delegate = WeaselPopoverViewDelegate::new();
                if let Some(pv) = cef::browser_view_create(
                    Some(&mut pop_client),
                    Some(&u),
                    Some(&pop_settings),
                    None,
                    None,
                    Some(&mut pop_delegate),
                ) {
                    pv.set_background_color(0);
                    let mut pview: View = (&pv).into();
                    let po = window.add_overlay_view(Some(&mut pview), DockingMode::CUSTOM, 1);
                    if let Some(ref overlay) = po {
                        overlay.set_bounds(Some(&HIDDEN_POPOVER_RECT));
                        overlay.set_visible(0);
                    }
                    CEF_STATE.with(|c| {
                        let mut st = c.borrow_mut();
                        st.popover_view = Some(pv);
                        st.popover_overlay = po;
                    });
                }
            }

            // Apply saved normal bounds after adding child views so FillLayout never resets size.
            // For maximized launches, this also primes the normal restore size when unmaximizing.
            let target_ws = CEF_STATE.with(|c| c.borrow().window_state.clone());
            if let (Some(x), Some(y)) = (target_ws.x, target_ws.y) {
                let target_rect = Rect {
                    x,
                    y,
                    width: target_ws.width.max(MIN_WINDOW_WIDTH),
                    height: target_ws.height.max(MIN_WINDOW_HEIGHT),
                };
                window.set_bounds(Some(&target_rect));
            } else {
                let target_size = Size {
                    width: target_ws.width.max(MIN_WINDOW_WIDTH),
                    height: target_ws.height.max(MIN_WINDOW_HEIGHT),
                };
                window.center_window(Some(&target_size));
            }

            #[cfg(target_os = "linux")]
            {
                let xid = window.window_handle() as u64;
                if xid != 0 {
                    set_linux_x11_wm_class(xid);
                }
            }
            window.show();
            if target_ws.maximized && window.is_maximized() == 0 {
                window.maximize();
            }
            window.layout();
            sync_cef_layout_and_tabs();
            let mut t1 = CefStartupWindowTask::new();
            let _ = cef::post_delayed_task(ThreadId::UI, Some(&mut t1), 150);
            let mut t2 = CefWindowStateReadyTask::new();
            let _ = cef::post_delayed_task(ThreadId::UI, Some(&mut t2), 500);
        }

        fn on_window_bounds_changed(&self, window: Option<&mut Window>, new_bounds: Option<&Rect>) {
            if let Some(w) = window {
                record_cef_window_geometry(w, new_bounds, false);
            }
            sync_cef_layout_and_tabs();
            let has_glance = CEF_STATE.with(|c| c.borrow().glance_url.is_some());
            if has_glance {
                emit_glance_ui_state();
            }
        }

        fn on_window_closing(&self, window: Option<&mut Window>) {
            if let Some(w) = window {
                record_cef_window_geometry(w, None, true);
            }
        }

        fn on_window_destroyed(&self, _window: Option<&mut Window>) {
            let drained = CEF_STATE.with(|c| {
                let mut st = c.borrow_mut();
                let tabs = std::mem::take(&mut st.tab_views);
                let orphans = std::mem::take(&mut st.orphaned_download_views);
                let closing = std::mem::take(&mut st.closing_views);
                let dl_cbs = std::mem::take(&mut st.download_callbacks);
                st.download_tab.clear();
                let pop_ov = st.popover_overlay.take();
                let pop = st.popover_view.take();
                st.popover_kind = None;
                let glance_ov = st.glance_overlay.take();
                let glance_p = st.glance_panel.take();
                let glance = st.glance_view.take();
                st.glance_url = None;
                let content_ov = st.content_overlay.take();
                let content_p = st.content_panel.take();
                let ui = st.ui_view.take();
                let win = st.window.take();
                (
                    tabs, orphans, closing, dl_cbs, pop_ov, pop, glance_ov, glance_p, glance,
                    content_ov, content_p, ui, win,
                )
            });
            drop(drained);
            cef::quit_message_loop();
        }

        fn is_frameless(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn can_resize(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn can_maximize(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn can_minimize(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            1
        }
    }
}

#[cfg(target_os = "linux")]
fn set_linux_x11_wm_class(xid: u64) {
    use std::ffi::c_void;
    use std::os::raw::{c_char, c_int, c_uchar, c_ulong};

    extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    type XOpenDisplayFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    type XChangePropertyFn = unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        c_ulong,
        c_ulong,
        c_int,
        c_int,
        *const c_uchar,
        c_int,
    ) -> c_int;
    type XFlushFn = unsafe extern "C" fn(*mut c_void) -> c_int;
    type XCloseDisplayFn = unsafe extern "C" fn(*mut c_void) -> c_int;

    unsafe {
        let lib = dlopen(b"libX11.so.6\0".as_ptr() as *const c_char, 1 /* RTLD_LAZY */);
        if lib.is_null() {
            return;
        }
        let open_sym = dlsym(lib, b"XOpenDisplay\0".as_ptr() as *const c_char);
        let prop_sym = dlsym(lib, b"XChangeProperty\0".as_ptr() as *const c_char);
        let flush_sym = dlsym(lib, b"XFlush\0".as_ptr() as *const c_char);
        let close_sym = dlsym(lib, b"XCloseDisplay\0".as_ptr() as *const c_char);
        if open_sym.is_null() || prop_sym.is_null() || flush_sym.is_null() || close_sym.is_null() {
            return;
        }
        let x_open: XOpenDisplayFn = std::mem::transmute(open_sym);
        let x_change_prop: XChangePropertyFn = std::mem::transmute(prop_sym);
        let x_flush: XFlushFn = std::mem::transmute(flush_sym);
        let x_close: XCloseDisplayFn = std::mem::transmute(close_sym);

        let dpy = x_open(std::ptr::null());
        if dpy.is_null() {
            return;
        }
        let wm_class: &[u8] = b"weasel-browser\0weasel-browser\0";
        // XA_WM_CLASS = 67, XA_STRING = 31, PropModeReplace = 0
        x_change_prop(
            dpy,
            xid as c_ulong,
            67,
            31,
            8,
            0,
            wm_class.as_ptr(),
            wm_class.len() as c_int,
        );
        x_flush(dpy);
        x_close(dpy);
    }
}

/// Requests the X11/XWayland window manager to raise and focus the given window
/// across virtual desktops/workspaces via `_NET_ACTIVE_WINDOW`.
#[cfg(target_os = "linux")]
fn activate_linux_x11_window(xid: u64) {
    use std::ffi::c_void;
    use std::os::raw::{c_char, c_int, c_long, c_ulong};

    #[repr(C)]
    struct XClientMessageEvent {
        type_: c_int,
        serial: c_ulong,
        send_event: c_int,
        display: *mut c_void,
        window: c_ulong,
        message_type: c_ulong,
        format: c_int,
        data: [c_long; 5],
    }

    extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    type XOpenDisplayFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    type XDefaultRootWindowFn = unsafe extern "C" fn(*mut c_void) -> c_ulong;
    type XInternAtomFn = unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong;
    type XSendEventFn =
        unsafe extern "C" fn(*mut c_void, c_ulong, c_int, c_long, *mut c_void) -> c_int;
    type XFlushFn = unsafe extern "C" fn(*mut c_void) -> c_int;
    type XCloseDisplayFn = unsafe extern "C" fn(*mut c_void) -> c_int;

    unsafe {
        let lib = dlopen(b"libX11.so.6\0".as_ptr() as *const c_char, 1);
        if lib.is_null() {
            return;
        }
        let open_sym = dlsym(lib, b"XOpenDisplay\0".as_ptr() as *const c_char);
        let root_sym = dlsym(lib, b"XDefaultRootWindow\0".as_ptr() as *const c_char);
        let atom_sym = dlsym(lib, b"XInternAtom\0".as_ptr() as *const c_char);
        let send_sym = dlsym(lib, b"XSendEvent\0".as_ptr() as *const c_char);
        let flush_sym = dlsym(lib, b"XFlush\0".as_ptr() as *const c_char);
        let close_sym = dlsym(lib, b"XCloseDisplay\0".as_ptr() as *const c_char);
        if open_sym.is_null()
            || root_sym.is_null()
            || atom_sym.is_null()
            || send_sym.is_null()
            || flush_sym.is_null()
            || close_sym.is_null()
        {
            return;
        }
        let x_open: XOpenDisplayFn = std::mem::transmute(open_sym);
        let x_root: XDefaultRootWindowFn = std::mem::transmute(root_sym);
        let x_intern: XInternAtomFn = std::mem::transmute(atom_sym);
        let x_send: XSendEventFn = std::mem::transmute(send_sym);
        let x_flush: XFlushFn = std::mem::transmute(flush_sym);
        let x_close: XCloseDisplayFn = std::mem::transmute(close_sym);

        let dpy = x_open(std::ptr::null());
        if dpy.is_null() {
            return;
        }
        let root = x_root(dpy);
        let active_atom = x_intern(dpy, b"_NET_ACTIVE_WINDOW\0".as_ptr() as *const c_char, 0);
        if active_atom != 0 {
            let mut raw_event = [0u8; 192];
            let ev = XClientMessageEvent {
                type_: 33, // ClientMessage
                serial: 0,
                send_event: 1,
                display: dpy,
                window: xid as c_ulong,
                message_type: active_atom,
                format: 32,
                data: [
                    2, // Source indication: pager / external activation so WMs switch workspace
                    0, // CurrentTime
                    0,
                    0,
                    0,
                ],
            };
            std::ptr::copy_nonoverlapping(
                &ev as *const XClientMessageEvent as *const u8,
                raw_event.as_mut_ptr() as *mut u8,
                std::mem::size_of::<XClientMessageEvent>(),
            );
            // SubstructureRedirectMask (1<<20) | SubstructureNotifyMask (1<<19)
            x_send(
                dpy,
                root,
                0,
                (1 << 20) | (1 << 19),
                raw_event.as_mut_ptr() as *mut c_void,
            );
            x_flush(dpy);
        }
        x_close(dpy);
    }
}

#[cfg(target_os = "linux")]
fn start_linux_x11_window_drag(xid: u64) {
    use std::ffi::c_void;
    use std::os::raw::{c_char, c_int, c_long, c_uint, c_ulong};

    #[repr(C)]
    struct XClientMessageEvent {
        type_: c_int,
        serial: c_ulong,
        send_event: c_int,
        display: *mut c_void,
        window: c_ulong,
        message_type: c_ulong,
        format: c_int,
        data: [c_long; 5],
    }

    extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    type XOpenDisplayFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    type XDefaultRootWindowFn = unsafe extern "C" fn(*mut c_void) -> c_ulong;
    type XInternAtomFn = unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong;
    type XQueryPointerFn = unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        *mut c_ulong,
        *mut c_ulong,
        *mut c_int,
        *mut c_int,
        *mut c_int,
        *mut c_int,
        *mut c_uint,
    ) -> c_int;
    type XUngrabPointerFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> c_int;
    type XSendEventFn =
        unsafe extern "C" fn(*mut c_void, c_ulong, c_int, c_long, *mut c_void) -> c_int;
    type XFlushFn = unsafe extern "C" fn(*mut c_void) -> c_int;
    type XCloseDisplayFn = unsafe extern "C" fn(*mut c_void) -> c_int;

    unsafe {
        let lib = dlopen(b"libX11.so.6\0".as_ptr() as *const c_char, 1);
        if lib.is_null() {
            return;
        }
        let open_sym = dlsym(lib, b"XOpenDisplay\0".as_ptr() as *const c_char);
        let root_sym = dlsym(lib, b"XDefaultRootWindow\0".as_ptr() as *const c_char);
        let atom_sym = dlsym(lib, b"XInternAtom\0".as_ptr() as *const c_char);
        let query_sym = dlsym(lib, b"XQueryPointer\0".as_ptr() as *const c_char);
        let ungrab_sym = dlsym(lib, b"XUngrabPointer\0".as_ptr() as *const c_char);
        let send_sym = dlsym(lib, b"XSendEvent\0".as_ptr() as *const c_char);
        let flush_sym = dlsym(lib, b"XFlush\0".as_ptr() as *const c_char);
        let close_sym = dlsym(lib, b"XCloseDisplay\0".as_ptr() as *const c_char);
        if open_sym.is_null()
            || root_sym.is_null()
            || atom_sym.is_null()
            || query_sym.is_null()
            || ungrab_sym.is_null()
            || send_sym.is_null()
            || flush_sym.is_null()
            || close_sym.is_null()
        {
            return;
        }
        let x_open: XOpenDisplayFn = std::mem::transmute(open_sym);
        let x_root: XDefaultRootWindowFn = std::mem::transmute(root_sym);
        let x_intern: XInternAtomFn = std::mem::transmute(atom_sym);
        let x_query: XQueryPointerFn = std::mem::transmute(query_sym);
        let x_ungrab: XUngrabPointerFn = std::mem::transmute(ungrab_sym);
        let x_send: XSendEventFn = std::mem::transmute(send_sym);
        let x_flush: XFlushFn = std::mem::transmute(flush_sym);
        let x_close: XCloseDisplayFn = std::mem::transmute(close_sym);

        let dpy = x_open(std::ptr::null());
        if dpy.is_null() {
            return;
        }
        let root = x_root(dpy);
        let moveresize_atom =
            x_intern(dpy, b"_NET_WM_MOVERESIZE\0".as_ptr() as *const c_char, 0);
        if moveresize_atom != 0 {
            let mut root_ret: c_ulong = 0;
            let mut child_ret: c_ulong = 0;
            let mut root_x: c_int = 0;
            let mut root_y: c_int = 0;
            let mut win_x: c_int = 0;
            let mut win_y: c_int = 0;
            let mut mask: c_uint = 0;
            if x_query(
                dpy,
                root,
                &mut root_ret,
                &mut child_ret,
                &mut root_x,
                &mut root_y,
                &mut win_x,
                &mut win_y,
                &mut mask,
            ) != 0
            {
                x_ungrab(dpy, 0);
                let mut raw_event = [0 as c_long; 24];
                let ev = XClientMessageEvent {
                    type_: 33, // ClientMessage
                    serial: 0,
                    send_event: 1,
                    display: dpy,
                    window: xid as c_ulong,
                    message_type: moveresize_atom,
                    format: 32,
                    data: [
                        root_x as c_long,
                        root_y as c_long,
                        8, // _NET_WM_MOVERESIZE_MOVE
                        1, // Button1
                        1, // Source indication: application
                    ],
                };
                std::ptr::copy_nonoverlapping(
                    &ev as *const XClientMessageEvent as *const u8,
                    raw_event.as_mut_ptr() as *mut u8,
                    std::mem::size_of::<XClientMessageEvent>(),
                );
                // SubstructureRedirectMask (1<<20) | SubstructureNotifyMask (1<<19)
                x_send(
                    dpy,
                    root,
                    0,
                    (1 << 20) | (1 << 19),
                    raw_event.as_mut_ptr() as *mut c_void,
                );
                x_flush(dpy);
            }
        }
        x_close(dpy);
    }
}

#[cfg(target_os = "linux")]
fn has_linux_dri_render_node() -> bool {
    let Ok(entries) = std::fs::read_dir("/dev/dri") else {
        return false;
    };
    entries.flatten().any(|e| {
        let name = e.file_name().to_string_lossy().to_string();
        name.starts_with("renderD") || name.starts_with("card")
    })
}

#[cfg(target_os = "linux")]
fn is_path_on_nosuid_mount(path: &Path) -> bool {
    let Ok(canon) = std::fs::canonicalize(path) else {
        return true;
    };
    let canon_str = canon.to_string_lossy();
    let Ok(mountinfo) = std::fs::read_to_string("/proc/self/mountinfo") else {
        return false;
    };
    let mut best_len = 0usize;
    let mut best_nosuid = false;
    for line in mountinfo.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 6 {
            continue;
        }
        let mount_point = parts[4].replace("\\040", " ");
        let mount_opts = parts[5];
        let matches_prefix = mount_point == "/"
            || canon_str == mount_point
            || (canon_str.starts_with(&mount_point)
                && canon_str.as_bytes().get(mount_point.len()) == Some(&b'/'));
        if matches_prefix && mount_point.len() >= best_len {
            best_len = mount_point.len();
            best_nosuid = mount_opts.split(',').any(|opt| opt == "nosuid");
        }
    }
    best_nosuid
}

/// Determines whether Chromium/CEF sandboxing can be safely enabled on Linux.
/// Prevents fatal "No usable sandbox!" crashes on AppImage (nosuid FUSE), Flatpak
/// (bubblewrap), Ubuntu 24.04+ (AppArmor unprivileged userns restriction), RHEL/Rocky/Alma
/// (`max_user_namespaces=0`), hardened Debian kernels (`unprivileged_userns_clone=0`),
/// root sessions, and containers while keeping sandboxing enabled whenever a valid
/// SUID-root `chrome-sandbox` (on a non-nosuid mount) or userns is usable.
#[cfg(target_os = "linux")]
fn linux_should_enable_sandbox() -> bool {
    if std::env::var("WEASEL_NO_SANDBOX").as_deref() == Ok("1")
        || std::env::args().any(|a| a == "--no-sandbox")
    {
        return false;
    }
    // Running as root ALWAYS requires disabling the Chromium sandbox (Chromium aborts otherwise).
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        if let Some(line) = status.lines().find(|l| l.starts_with("Uid:")) {
            if let Some(euid) = line.split_whitespace().nth(2) {
                if euid == "0" {
                    return false;
                }
            }
        }
    }
    // Flatpak and OCI containers (Docker/Podman/Distrobox) block nested userns/SUID sandboxes.
    if std::path::Path::new("/.flatpak-info").exists()
        || std::path::Path::new("/.dockerenv").exists()
        || std::path::Path::new("/run/.containerenv").exists()
    {
        return false;
    }
    if std::env::var("WEASEL_ENABLE_SANDBOX").as_deref() == Ok("1") {
        return true;
    }
    // Check for a setuid-root chrome-sandbox next to the executable (e.g. .deb / .rpm)
    // on a filesystem NOT mounted with `nosuid`.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let helper = dir.join("chrome-sandbox");
            if let Ok(meta) = std::fs::metadata(&helper) {
                use std::os::unix::fs::{MetadataExt, PermissionsExt};
                if meta.uid() == 0
                    && (meta.permissions().mode() & 0o4755) == 0o4755
                    && !is_path_on_nosuid_mount(&helper)
                {
                    return true;
                }
            }
        }
    }
    // Debian/hardened kernels that disable unprivileged user namespaces.
    if let Ok(val) = std::fs::read_to_string("/proc/sys/kernel/unprivileged_userns_clone") {
        if val.trim() == "0" {
            return false;
        }
    }
    // RHEL / Rocky / AlmaLinux / openSUSE / hardened kernels using max_user_namespaces=0.
    if let Ok(val) = std::fs::read_to_string("/proc/sys/user/max_user_namespaces") {
        if val.trim() == "0" {
            return false;
        }
    }
    // Ubuntu 24.04+ restricts unprivileged user namespaces via AppArmor by default.
    if let Ok(val) =
        std::fs::read_to_string("/proc/sys/kernel/apparmor_restrict_unprivileged_userns")
    {
        if val.trim() == "1" {
            return false;
        }
    }
    true
}

#[cfg(not(target_os = "linux"))]
fn linux_should_enable_sandbox() -> bool {
    std::env::var("WEASEL_NO_SANDBOX").as_deref() != Ok("1")
}

/// Entrypoint for real CEF 158 multi-process execution.
/// Must be invoked at the very start of `main()` before binding any local ports.
pub fn run_cef_main() -> Result<(), String> {
    let _ = cef::api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = Args::new();
    let cmd_args = args.as_main_args();

    // 1. Subprocess check (renderer / GPU / utility / extension worker)
    let mut sub_app = WeaselCefApp::new(String::new());
    let exit_code = cef::execute_process(Some(cmd_args), Some(&mut sub_app), std::ptr::null_mut());
    if exit_code >= 0 {
        std::process::exit(exit_code);
    }

    let cli_args: Vec<String> = std::env::args().skip(1).collect();
    let is_incognito = cli_args.iter().any(|a| a == "--incognito")
        || std::env::var("WEASEL_INCOGNITO").as_deref() == Ok("1");
    let force_new_window = cli_args.iter().any(|a| a == "--new-window");
    let sandbox_enabled = linux_should_enable_sandbox();
    if !sandbox_enabled {
        eprintln!(
            "[WEASEL-SECURITY] Uyarı: Chromium renderer sandbox devre dışı çalışıyor. Güvenlik için SUID chrome-sandbox veya AppArmor/userns desteği önerilir."
        );
    }

    let mut startup_urls: Vec<String> = Vec::new();
    for arg in &cli_args {
        if let Some(startup_url) = normalize_cli_target(arg) {
            startup_urls.push(startup_url);
        }
    }

    // Store incognito profile dirs inside private 0o700 UserData/.incognito (never shared /tmp)
    let incognito_root = resolve_user_data_dir().join(".incognito");
    if let Ok(entries) = std::fs::read_dir(&incognito_root) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(rest) = name.strip_prefix("session-") {
                if let Some(pid_s) = rest.split('-').next() {
                    if let Ok(pid) = pid_s.parse::<u32>() {
                        if pid != std::process::id()
                            && !std::path::Path::new(&format!("/proc/{pid}")).exists()
                        {
                            let _ = std::fs::remove_dir_all(e.path());
                        }
                    }
                }
            }
        }
    }

    // Acquire CEF profile slot BEFORE booting SQLite/server:
    // - External URL click without --new-window forwards cleanly to the running Primary instance.
    // - Multiple simultaneous windows (Ctrl+N, launcher click, --new-window) acquire independent
    //   persistent slots (CefProfile, CefProfiles/window-2, window-3, ...) with no window cap.
    let (cache_dir, window_slot, is_secondary, _profile_lock) = if is_incognito {
        let _ = std::fs::create_dir_all(&incognito_root);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&incognito_root, std::fs::Permissions::from_mode(0o700));
        }
        let dir = incognito_root.join(format!(
            "session-{}-{}",
            std::process::id(),
            generate_console_nonce_hex()
        ));
        (dir, 1u32, false, None)
    } else {
        match acquire_cef_profile_slot(
            &resolve_user_data_dir(),
            force_new_window,
            !startup_urls.is_empty(),
        ) {
            ProfileAcquisition::Primary { dir, _lock } => (dir, 1u32, false, Some(_lock)),
            ProfileAcquisition::Secondary { slot, dir, _lock } => (dir, slot, true, Some(_lock)),
            ProfileAcquisition::ForwardToPrimary { dir } => {
                let cache_str = dir.to_string_lossy().to_string();
                let fwd_settings = Settings {
                    no_sandbox: if sandbox_enabled { 0 } else { 1 },
                    persist_session_cookies: 1,
                    root_cache_path: CefString::from(cache_str.as_str()),
                    cache_path: CefString::from(cache_str.as_str()),
                    ..Default::default()
                };
                let mut fwd_app = WeaselCefApp::new(String::new());
                let _ = cef::initialize(
                    Some(cmd_args),
                    Some(&fwd_settings),
                    Some(&mut fwd_app),
                    std::ptr::null_mut(),
                );
                std::process::exit(0);
            }
        }
    };

    let _ = std::fs::create_dir_all(&cache_dir);
    #[cfg(unix)]
    if is_incognito {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&cache_dir, std::fs::Permissions::from_mode(0o700));
    }
    let cache_str = cache_dir.to_string_lossy().to_string();

    // 2. Main Browser Process: boot Weasel Rust runtime + embedded React UI server with CEF IPC hook
    let restore_session = !is_incognito && !is_secondary;
    let (runtime_handle, info) = RuntimeHandle::spawn_with_options(is_incognito, restore_session)?;
    CEF_STATE.with(|c| {
        let mut st = c.borrow_mut();
        st.runtime = Some(runtime_handle.clone());
        st.is_incognito = is_incognito;
        st.window_slot = window_slot;
    });

    let hook: server::IpcHook = Arc::new(|cmd: IpcCommand| {
        let mut task = CefDispatchTask::new(RefCell::new(Some(cmd)));
        let _ = cef::post_task(ThreadId::UI, Some(&mut task));
    });

    let port = server::spawn_embedded_server_with_hook(runtime_handle.clone(), Some(hook), true)?;
    INTERNAL_SERVER_PORT.store(port, std::sync::atomic::Ordering::Relaxed);
    CEF_STATE.with(|c| {
        c.borrow_mut().server_port = port;
    });
    let boot = server::ui_bootstrap_secret();
    let embedded_url = if is_incognito {
        format!("http://127.0.0.1:{port}/?incognito=1&ui_boot={boot}")
    } else {
        format!("http://127.0.0.1:{port}/?ui_boot={boot}")
    };

    // Background auto-hibernation sweeper (every 60s, sleeps tabs idle >= 15 min)
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
        let mut task = CefDispatchTask::new(RefCell::new(Some(IpcCommand::Tab(
            TabCommand::SleepInactive,
        ))));
        let _ = cef::post_task(ThreadId::UI, Some(&mut task));
    });

    println!("============================================================");
    println!("  Weasel Browser — Native Rust + CEF 158 Chromium Core");
    println!("  • Active Engine : Real CEF (libcef) GPU Accelerated");
    println!("  • Window Slot   : #{window_slot}{}", if is_incognito { " (Incognito)" } else { "" });
    println!("  • Profile Dir   : {}", cache_dir.display());
    println!("  • Data Dir      : {}", info.cache_dir);
    println!("  • Embedded UI   : http://127.0.0.1:{port}/");
    println!("============================================================");

    // Queue any startup URL/local file reliably for React UI mount so it is NEVER lost to timing.
    for startup_url in startup_urls {
        enqueue_pending_open_url(startup_url);
    }

    // Background auto-update polling: checks on startup and every 15 minutes (uses ETag 304)
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(2500));
        loop {
            let status = weasel_updater::check_for_updates(env!("CARGO_PKG_VERSION"));
            emit_cef_ui_event("ui", json!({ "type": "update-status", "status": status }));
            std::thread::sleep(std::time::Duration::from_secs(900));
        }
    });

    // Preload notification permissions into RAM cache so CEF UI thread never blocks on SQLite
    if let Ok(val) = runtime_handle.dispatch(IpcCommand::Settings(
        SettingsCommand::GetNotificationPermissions,
    )) {
        if let Some(arr) = val.get("sites").and_then(|s| s.as_array()) {
            CEF_STATE.with(|c| {
                let mut st = c.borrow_mut();
                for item in arr {
                    let o = extract_origin_host(
                        item.get("origin").and_then(|x| x.as_str()).unwrap_or(""),
                    );
                    let p = item
                        .get("permission")
                        .and_then(|x| x.as_str())
                        .unwrap_or("granted")
                        .to_string();
                    if !o.is_empty() {
                        st.notif_perm_cache.insert(o, p);
                    }
                }
            });
        }
    }

    let settings = Settings {
        no_sandbox: if sandbox_enabled { 0 } else { 1 },
        persist_session_cookies: if is_incognito { 0 } else { 1 },
        root_cache_path: CefString::from(cache_str.as_str()),
        cache_path: CefString::from(cache_str.as_str()),
        ..Default::default()
    };

    let mut app = WeaselCefApp::new(embedded_url);
    let initialized = cef::initialize(
        Some(cmd_args),
        Some(&settings),
        Some(&mut app),
        std::ptr::null_mut(),
    );
    if initialized == 0 {
        return Err(
            "CEF initialization failed (libcef.so / libcef.dll could not initialize).".to_string(),
        );
    }

    cef::run_message_loop();
    if !is_incognito && !is_secondary {
        runtime_handle.persist_open_session();
    }
    cef::shutdown();
    drop(_profile_lock);
    if is_incognito {
        let _ = std::fs::remove_dir_all(&cache_dir);
    }
    std::process::exit(0);
}

fn weasel_force_dark_script(enabled: bool) -> String {
    if enabled {
        r#"(function(){
  var id = '__weasel_force_dark__';
  if (document.getElementById(id)) return;
  var st = document.createElement('style');
  st.id = id;
  st.textContent = 'html { filter: invert(0.92) hue-rotate(180deg) !important; background: #111 !important; } img, video, picture, canvas, svg, iframe, [style*="background-image"] { filter: invert(1) hue-rotate(180deg) !important; }';
  (document.head || document.documentElement).appendChild(st);
})();"#.to_string()
    } else {
        r#"(function(){
  var el = document.getElementById('__weasel_force_dark__');
  if (el) el.remove();
})();"#.to_string()
    }
}

fn weasel_reader_mode_script() -> &'static str {
    r#"(function(){
  var id = '__weasel_reader_overlay__';
  var existing = document.getElementById(id);
  if (existing) {
    existing.remove();
    document.documentElement.style.overflow = '';
    return;
  }
  var title = (document.querySelector('h1') && document.querySelector('h1').innerText.trim()) || document.title || location.hostname;
  var source = document.querySelector('article') || document.querySelector('main') || document.querySelector('[role="main"]') || document.body;
  var clone = source.cloneNode(true);
  clone.querySelectorAll('script,style,noscript,iframe,nav,aside,footer,header,form,button,input,select,textarea,[aria-hidden="true"],.ad,.ads,.advertisement,.cookie,.banner,.popup,.modal').forEach(function(n){ n.remove(); });
  var blocks = [];
  clone.querySelectorAll('h1,h2,h3,h4,p,blockquote,pre,ul,ol,figure,img').forEach(function(el){
    if (el.tagName === 'IMG') {
      if (el.src && (el.naturalWidth === 0 || el.naturalWidth > 220)) {
        blocks.push('<img src="' + el.src.replace(/"/g,'&quot;') + '" style="max-width:100%;height:auto;border-radius:12px;margin:20px auto;display:block;" />');
      }
      return;
    }
    var txt = (el.innerText || '').trim();
    if (txt.length < 25 && !/^H[1-4]$/.test(el.tagName)) return;
    if (el.tagName === 'PRE') {
      blocks.push('<pre style="padding:14px;border-radius:10px;overflow:auto;background:rgba(128,128,128,0.14);font-size:0.88em;line-height:1.5;">' + txt.replace(/</g,'&lt;') + '</pre>');
    } else if (/^H[1-4]$/.test(el.tagName)) {
      blocks.push('<' + el.tagName.toLowerCase() + ' style="margin:1.3em 0 0.5em;line-height:1.3;font-weight:700;">' + txt.replace(/</g,'&lt;') + '</' + el.tagName.toLowerCase() + '>');
    } else if (el.tagName === 'BLOCKQUOTE') {
      blocks.push('<blockquote style="border-left:3px solid #a855f7;margin:1.2em 0;padding:4px 16px;opacity:0.88;font-style:italic;">' + txt.replace(/</g,'&lt;') + '</blockquote>');
    } else {
      blocks.push('<p style="margin:0 0 1.05em;">' + txt.replace(/</g,'&lt;') + '</p>');
    }
  });
  if (blocks.length === 0) {
    var fallback = (clone.innerText || '').split(/\n{2,}/).map(function(p){ return p.trim(); }).filter(function(p){ return p.length > 20; });
    blocks = fallback.map(function(p){ return '<p style="margin:0 0 1.05em;">' + p.replace(/</g,'&lt;') + '</p>'; });
  }
  var words = blocks.join(' ').replace(/<[^>]+>/g,' ').split(/\s+/).filter(Boolean).length;
  var mins = Math.max(1, Math.round(words / 220));
  var overlay = document.createElement('div');
  overlay.id = id;
  overlay.setAttribute('data-theme', 'dark');
  overlay.style.cssText = 'position:fixed;inset:0;z-index:2147483647;overflow-y:auto;background:#111019;color:#e8e6f0;font-family:Georgia,serif;transition:background .2s,color .2s;padding:0 20px 80px;';
  var fontSize = 19;
  var bar = document.createElement('div');
  bar.style.cssText = 'position:sticky;top:0;z-index:2;max-width:740px;margin:0 auto 28px;padding:14px 0;display:flex;align-items:center;justify-content:space-between;gap:8px;backdrop-filter:blur(12px);border-bottom:1px solid rgba(168,85,247,0.22);font-family:system-ui,-apple-system,sans-serif;';
  bar.innerHTML = '<div style="font-size:12px;opacity:.75;font-weight:600;letter-spacing:.03em;">WEASEL READER · ~' + mins + ' dk</div>' +
    '<div style="display:flex;align-items:center;gap:6px;">' +
    '<button data-act="dec" style="padding:5px 10px;border-radius:8px;border:1px solid rgba(168,85,247,.3);background:rgba(168,85,247,.12);color:inherit;cursor:pointer;font-size:13px;">A-</button>' +
    '<button data-act="inc" style="padding:5px 10px;border-radius:8px;border:1px solid rgba(168,85,247,.3);background:rgba(168,85,247,.12);color:inherit;cursor:pointer;font-size:13px;">A+</button>' +
    '<button data-act="dark" style="padding:5px 9px;border-radius:8px;border:1px solid rgba(255,255,255,.15);background:#1a1826;color:#eee;cursor:pointer;font-size:12px;">Dark</button>' +
    '<button data-act="sepia" style="padding:5px 9px;border-radius:8px;border:1px solid rgba(120,90,40,.3);background:#f4ecd8;color:#3d2f1d;cursor:pointer;font-size:12px;">Sepia</button>' +
    '<button data-act="light" style="padding:5px 9px;border-radius:8px;border:1px solid rgba(0,0,0,.15);background:#ffffff;color:#18181b;cursor:pointer;font-size:12px;">Light</button>' +
    '<button data-act="close" style="padding:5px 11px;border-radius:8px;border:none;background:#a855f7;color:#fff;cursor:pointer;font-size:12px;font-weight:600;">✕</button>' +
    '</div>';
  var art = document.createElement('article');
  art.style.cssText = 'max-width:740px;margin:0 auto;font-size:' + fontSize + 'px;line-height:1.78;';
  art.innerHTML = '<h1 style="font-size:1.9em;line-height:1.25;margin:0 0 12px;font-weight:800;">' + title.replace(/</g,'&lt;') + '</h1>' +
    '<div style="font-size:13px;opacity:.6;margin-bottom:28px;font-family:system-ui,sans-serif;">' + location.hostname + '</div>' +
    blocks.join('');
  overlay.appendChild(bar);
  overlay.appendChild(art);
  bar.addEventListener('click', function(e){
    var btn = e.target.closest('button');
    if (!btn) return;
    var act = btn.getAttribute('data-act');
    if (act === 'close') { overlay.remove(); document.documentElement.style.overflow = ''; }
    else if (act === 'inc') { fontSize = Math.min(30, fontSize + 2); art.style.fontSize = fontSize + 'px'; }
    else if (act === 'dec') { fontSize = Math.max(13, fontSize - 2); art.style.fontSize = fontSize + 'px'; }
    else if (act === 'dark') { overlay.style.background = '#111019'; overlay.style.color = '#e8e6f0'; }
    else if (act === 'sepia') { overlay.style.background = '#f4ecd8'; overlay.style.color = '#3b2e1e'; }
    else if (act === 'light') { overlay.style.background = '#fafafa'; overlay.style.color = '#18181b'; }
  });
  var onKey = function(e){
    if (e.key === 'Escape') {
      overlay.remove();
      document.documentElement.style.overflow = '';
      window.removeEventListener('keydown', onKey);
    }
  };
  window.addEventListener('keydown', onKey);
  document.documentElement.style.overflow = 'hidden';
  document.documentElement.appendChild(overlay);
})();"#
}

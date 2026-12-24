//! Weasel Browser Core Runtime Orchestrator
//!
//! Connects CEF Chrome Runtime (`weasel-cef`), SQLite persistence (`weasel-storage`),
//! Rust ad-blocking (`weasel-privacy`), and Tab Hibernation (`weasel-tabs`) into one IPC actor.

use crate::default_browser;
use crate::media::MediaSessionState;
use serde_json::{json, Value};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use weasel_cef::{CefEngineHost, CefSettings};
use weasel_ipc::{
    BookmarkCommand, DeviceCommand, DownloadCommand, ExtensionCommand, HistoryCommand, IpcCommand,
    MediaCommand, PermissionCommand, SettingsCommand, ShieldCommand, TabCommand, WindowCommand,
};
use weasel_storage::{resolve_user_data_dir, SessionTabRecord, SqliteStorage};
use weasel_tabs::{TabLifecycle, TabManager};

pub struct RuntimeBootInfo {
    pub chrome_enabled: bool,
    pub cache_dir: String,
    pub user_agent: String,
    pub db_path: String,
    pub tab_count: usize,
    pub gpu_flags: Vec<String>,
    pub ffmpeg_path: Option<String>,
    pub widevine_path: Option<String>,
}

enum RuntimeMessage {
    Dispatch {
        command: IpcCommand,
        reply: mpsc::Sender<Result<Value, String>>,
    },
    #[allow(dead_code)]
    DispatchAsync {
        command: IpcCommand,
    },
    PersistSession,
}

#[derive(Clone)]
pub struct RuntimeHandle {
    tx: mpsc::Sender<RuntimeMessage>,
}

impl RuntimeHandle {
    pub fn spawn(in_memory: bool) -> Result<(Self, RuntimeBootInfo), String> {
        Self::spawn_with_options(in_memory, !in_memory)
    }

    pub fn spawn_with_options(
        in_memory: bool,
        restore_session: bool,
    ) -> Result<(Self, RuntimeBootInfo), String> {
        let (boot_tx, boot_rx) = mpsc::channel::<Result<RuntimeBootInfo, String>>();
        let (tx, rx) = mpsc::channel::<RuntimeMessage>();

        thread::spawn(move || {
            let mut runtime = match WeaselRuntime::boot_with_options(in_memory, restore_session) {
                Ok(rt) => {
                    let info = RuntimeBootInfo {
                        chrome_enabled: rt.engine.is_chrome_runtime_enabled(),
                        cache_dir: rt
                            .engine
                            .config()
                            .map(|c| c.cache_path.display().to_string())
                            .unwrap_or_default(),
                        user_agent: rt.engine.user_agent(),
                        db_path: rt
                            .storage
                            .db_path()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| ":memory:".to_string()),
                        tab_count: rt.tabs.tab_count(),
                        gpu_flags: rt
                            .engine
                            .config()
                            .map(|c| c.chromium_switches())
                            .unwrap_or_default(),
                        ffmpeg_path: rt
                            .engine
                            .config()
                            .and_then(|c| c.media.ffmpeg_lib_path.as_ref())
                            .map(|p| p.display().to_string()),
                        widevine_path: rt
                            .engine
                            .config()
                            .and_then(|c| c.media.widevine_cdm_path.as_ref())
                            .map(|p| p.display().to_string()),
                    };
                    let _ = boot_tx.send(Ok(info));
                    rt
                }
                Err(err) => {
                    let _ = boot_tx.send(Err(err));
                    return;
                }
            };

            while let Ok(msg) = rx.recv() {
                match msg {
                    RuntimeMessage::Dispatch { command, reply } => {
                        let _ = reply.send(runtime.dispatch(command));
                    }
                    RuntimeMessage::DispatchAsync { command } => {
                        let _ = runtime.dispatch(command);
                    }
                    RuntimeMessage::PersistSession => {
                        runtime.persist_open_session();
                    }
                }
            }
        });

        let boot_info = boot_rx
            .recv()
            .map_err(|_| "Runtime actor terminated during boot".to_string())??;
        Ok((Self { tx }, boot_info))
    }

    pub fn dispatch(&self, command: IpcCommand) -> Result<Value, String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx
            .send(RuntimeMessage::Dispatch {
                command,
                reply: reply_tx,
            })
            .map_err(|_| "Runtime actor channel closed".to_string())?;
        reply_rx
            .recv()
            .map_err(|_| "Runtime actor failed to reply".to_string())?
    }

    #[allow(dead_code)]
    pub fn dispatch_async(&self, command: IpcCommand) {
        let _ = self.tx.send(RuntimeMessage::DispatchAsync { command });
    }

    pub fn persist_open_session(&self) {
        let _ = self.tx.send(RuntimeMessage::PersistSession);
    }
}

pub struct WeaselRuntime {
    pub engine: CefEngineHost,
    pub tabs: TabManager,
    pub storage: SqliteStorage,
    pub media_session: MediaSessionState,
    pub is_maximized: bool,
}

impl WeaselRuntime {
    #[allow(dead_code)]
    pub fn boot(in_memory: bool) -> Result<Self, String> {
        Self::boot_with_options(in_memory, !in_memory)
    }

    pub fn boot_with_options(in_memory: bool, restore_session: bool) -> Result<Self, String> {
        let mut engine = CefEngineHost::new();
        engine.initialize(CefSettings::default())?;

        let storage = if in_memory {
            SqliteStorage::open_in_memory()
        } else {
            SqliteStorage::open_default()
        }
        .map_err(|e| format!("SQLite initialization failed: {e}"))?;

        let mut tabs = TabManager::new(Duration::from_secs(600));
        let restored = if restore_session {
            storage.restore_session().unwrap_or_default()
        } else {
            Vec::new()
        };
        if restored.is_empty() {
            let initial_tab = tabs.create_tab("weasel://newtab", "Yeni Sekme", true);
            engine.create_browser_view(&initial_tab, "weasel://newtab")?;
        } else {
            for (idx, item) in restored.iter().enumerate() {
                let id = tabs.create_tab(item.url.clone(), item.title.clone(), idx == 0);
                if item.is_sleeping && idx != 0 {
                    tabs.hibernate_tab(&id, item.thumbnail_data_url.clone());
                } else {
                    engine.create_browser_view(&id, &item.url)?;
                }
            }
        }

        Ok(Self {
            engine,
            tabs,
            storage,
            media_session: MediaSessionState::new(),
            is_maximized: false,
        })
    }

    pub fn persist_open_session(&mut self) {
        let records: Vec<SessionTabRecord> = self
            .tabs
            .ordered_tabs()
            .into_iter()
            .enumerate()
            .map(|(position, tab)| SessionTabRecord {
                tab_id: tab.id.clone(),
                url: tab.url.clone(),
                title: tab.title.clone(),
                position,
                pinned: tab.pinned,
                is_sleeping: tab.lifecycle == TabLifecycle::Sleeping,
                thumbnail_data_url: tab.thumbnail_data_url.clone(),
            })
            .collect();
        let _ = self.storage.save_session(&records);
    }

    fn serialize_notification_permissions(&self) -> Value {
        let list = self
            .storage
            .list_permissions("notifications")
            .unwrap_or_default();
        let mapped: Vec<Value> = list
            .into_iter()
            .map(|p| {
                json!({
                    "origin": p.origin,
                    "permission": if p.allowed { "granted" } else { "denied" },
                    "updatedAt": p.updated_at,
                })
            })
            .collect();
        json!(mapped)
    }

    pub fn dispatch(&mut self, command: IpcCommand) -> Result<Value, String> {
        match command {
            IpcCommand::Window(win_cmd) => match win_cmd {
                WindowCommand::ToggleMaximize => {
                    self.is_maximized = !self.is_maximized;
                    Ok(json!({ "isMaximized": self.is_maximized }))
                }
                WindowCommand::ResizeViewport { rect } => {
                    self.engine.resize_viewport(rect);
                    Ok(json!({ "viewport": rect }))
                }
                WindowCommand::SetOverlayFocus { focused } => {
                    self.engine.set_overlay_focus(focused);
                    Ok(json!({ "overlayFocused": focused }))
                }
                WindowCommand::Minimize | WindowCommand::Close | WindowCommand::StartDrag => {
                    self.persist_open_session();
                    if matches!(win_cmd, WindowCommand::Close) {
                        self.engine.shutdown();
                    }
                    Ok(json!({ "ok": true }))
                }
                WindowCommand::SetMediaPopover { .. }
                | WindowCommand::CloseMediaPopover
                | WindowCommand::SetDownloadsPopover { .. }
                | WindowCommand::CloseDownloadsPopover
                | WindowCommand::ClosePasswordPopover
                | WindowCommand::SetOmniboxPopover { .. }
                | WindowCommand::OmniboxPopoverSelect { .. }
                | WindowCommand::OmniboxPopoverRemoveHistory { .. }
                | WindowCommand::NewWindow { .. }
                | WindowCommand::OpenGlance { .. }
                | WindowCommand::CloseGlance
                | WindowCommand::PromoteGlanceToTab => Ok(json!({ "ok": true })),
            },

            IpcCommand::Tab(tab_cmd) => match tab_cmd {
                TabCommand::Create {
                    tab_id,
                    url,
                    activate,
                } => {
                    let id = match tab_id {
                        Some(explicit_id) => {
                            self.tabs.create_tab_with_id(
                                explicit_id.clone(),
                                url.clone(),
                                "Yeni Sekme",
                                activate,
                            );
                            explicit_id
                        }
                        None => self.tabs.create_tab(url.clone(), "Yeni Sekme", activate),
                    };
                    self.engine.create_browser_view(&id, &url)?;
                    self.persist_open_session();
                    Ok(json!({ "tabId": id }))
                }
                TabCommand::Close { tab_id } => {
                    self.tabs.close_tab(&tab_id);
                    self.engine.privacy_mut().remove_tab_counter(&tab_id);
                    self.engine.close_browser_view(&tab_id);
                    self.persist_open_session();
                    Ok(json!({ "closed": tab_id }))
                }
                TabCommand::Activate { tab_id, url } => {
                    if let Some(woke) = self.tabs.activate_tab(&tab_id) {
                        if woke {
                            let _ = self.engine.wake_hibernated_browser(&tab_id);
                        }
                    }
                    let active_url = self.engine.activate_browser_view(&tab_id, url.as_deref());
                    Ok(json!({ "activeTabId": tab_id, "url": active_url }))
                }
                TabCommand::Navigate { tab_id, url } => {
                    let final_url = self.engine.navigate(&tab_id, &url)?;
                    let _ = self.engine.on_load_end(&tab_id, &final_url);
                    if let Some(host) = extract_hostname(&final_url) {
                        let _ = self.storage.record_visit(&final_url, &host, &host);
                    }
                    self.persist_open_session();
                    Ok(json!({ "url": final_url }))
                }
                TabCommand::Sleep {
                    tab_id,
                    thumbnail_data_url,
                } => {
                    if self.tabs.hibernate_tab(&tab_id, thumbnail_data_url.clone()) {
                        self.engine
                            .close_browser_for_hibernation(&tab_id, thumbnail_data_url)?;
                        self.persist_open_session();
                    }
                    Ok(json!({ "savedRamMb": self.tabs.total_saved_ram_mb() }))
                }
                TabCommand::Wake { tab_id } => {
                    self.tabs.activate_tab(&tab_id);
                    let url = self.engine.wake_hibernated_browser(&tab_id)?;
                    Ok(json!({ "url": url }))
                }
                TabCommand::SleepInactive => {
                    let suspended = self.tabs.sweep_idle_tabs();
                    for id in &suspended {
                        let _ = self.engine.close_browser_for_hibernation(id, None);
                    }
                    self.persist_open_session();
                    Ok(json!({ "suspended": suspended }))
                }
                TabCommand::Reorder { tab_ids } => {
                    self.tabs.reorder(&tab_ids);
                    self.persist_open_session();
                    Ok(json!({ "reordered": true }))
                }
                TabCommand::FindInPage { tab_id, query, .. } => {
                    self.engine.find_in_page(&tab_id, &query);
                    Ok(json!({ "events": self.engine.poll_events() }))
                }
                TabCommand::StopFinding { tab_id } => {
                    self.engine.stop_finding(&tab_id);
                    Ok(json!({ "ok": true }))
                }
                TabCommand::OpenDevTools { tab_id } => {
                    self.engine.open_devtools(&tab_id)?;
                    Ok(json!({ "devtools": true }))
                }
                TabCommand::Print { tab_id } => {
                    self.engine.print_page(&tab_id)?;
                    Ok(json!({ "printing": true }))
                }
                TabCommand::GoBack { tab_id } => {
                    let url = self.engine.go_back(&tab_id);
                    Ok(json!({ "ok": true, "url": url }))
                }
                TabCommand::GoForward { tab_id } => {
                    let url = self.engine.go_forward(&tab_id);
                    Ok(json!({ "ok": true, "url": url }))
                }
                TabCommand::Reload { tab_id, .. } => {
                    let url = self.engine.reload(&tab_id);
                    Ok(json!({ "ok": true, "url": url }))
                }
                TabCommand::Stop { .. } => Ok(json!({ "ok": true })),
                TabCommand::Zoom { .. } => Ok(json!({ "ok": true })),
                TabCommand::ToggleReaderMode { .. } => Ok(json!({ "ok": true })),
                TabCommand::ToggleForceDark { .. } | TabCommand::ExtractPageText { .. } => {
                    Ok(json!({ "ok": true }))
                }
            },

            IpcCommand::Bookmark(bm_cmd) => match bm_cmd {
                BookmarkCommand::Add { title, url, folder } => {
                    let ts = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_nanos())
                        .unwrap_or(0);
                    let mut h: u64 = 0xcbf29ce484222325;
                    for b in url.as_bytes() {
                        h = (h ^ (*b as u64)).wrapping_mul(0x100000001b3);
                    }
                    let id = format!("bm-{h:016x}-{ts}");
                    self.storage
                        .add_bookmark(&id, &title, &url, &folder)
                        .map_err(|e| e.to_string())?;
                    Ok(json!({ "id": id }))
                }
                BookmarkCommand::Remove { bookmark_id } => {
                    let removed = self
                        .storage
                        .remove_bookmark(&bookmark_id)
                        .map_err(|e| e.to_string())?;
                    Ok(json!({ "removed": removed }))
                }
                BookmarkCommand::List => {
                    let list = self.storage.list_bookmarks().map_err(|e| e.to_string())?;
                    Ok(json!({ "bookmarks": list }))
                }
            },

            IpcCommand::History(hist_cmd) => match hist_cmd {
                HistoryCommand::RecordVisit { url, title } => {
                    if let Some(host) = extract_hostname(&url) {
                        self.storage
                            .record_visit(&url, &host, &title)
                            .map_err(|e| e.to_string())?;
                    }
                    Ok(json!({ "ok": true }))
                }
                HistoryCommand::TopSites { limit } => {
                    let sites = self
                        .storage
                        .top_sites(limit)
                        .map_err(|e| e.to_string())?;
                    Ok(json!({ "topSites": sites }))
                }
                HistoryCommand::TogglePinSite { site_id } => {
                    let updated = self
                        .storage
                        .toggle_pin_site(&site_id)
                        .map_err(|e| e.to_string())?;
                    Ok(json!({ "updated": updated }))
                }
                HistoryCommand::RemoveSite { site_id } => {
                    let removed = self
                        .storage
                        .remove_site(&site_id)
                        .map_err(|e| e.to_string())?;
                    Ok(json!({ "removed": removed }))
                }
            },

            IpcCommand::Download(dl_cmd) => match dl_cmd {
                DownloadCommand::Start { url, filename } => {
                    let item = self.engine.start_download(&url, &filename);
                    Ok(json!({ "download": item }))
                }
                DownloadCommand::Cancel { download_id } => {
                    let cancelled = self.engine.cancel_download(&download_id);
                    Ok(json!({ "cancelled": cancelled }))
                }
                DownloadCommand::List => Ok(json!({ "downloads": self.engine.downloads() })),
                DownloadCommand::Pause { .. }
                | DownloadCommand::Resume { .. }
                | DownloadCommand::RevealInFolder { .. } => Ok(json!({ "ok": true })),
            },

            IpcCommand::Permission(PermissionCommand::Respond {
                request_id,
                allow,
                remember,
            }) => {
                if let Some(pending) = self.engine.resolve_permission(&request_id) {
                    if remember {
                        let kind_str = format!("{:?}", pending.kind).to_lowercase();
                        let _ = self
                            .storage
                            .save_permission(&pending.origin, &kind_str, allow);
                    }
                }
                Ok(json!({ "resolved": request_id, "allowed": allow }))
            }

            IpcCommand::Shield(shield_cmd) => match shield_cmd {
                ShieldCommand::SetEnabled { enabled } => {
                    self.engine.privacy_mut().set_enabled(enabled);
                    Ok(json!({ "stats": self.engine.privacy().stats() }))
                }
                ShieldCommand::SetSiteEnabled { site, enabled } => {
                    self.engine.set_site_shield_enabled(&site, enabled);
                    Ok(json!({ "site": site, "enabled": enabled }))
                }
                ShieldCommand::SetHttpsUpgrade { enabled } => {
                    self.engine.privacy_mut().set_https_upgrade_enabled(enabled);
                    Ok(json!({ "stats": self.engine.privacy().stats() }))
                }
                ShieldCommand::GetStats => Ok(json!({ "stats": self.engine.privacy().stats() })),
            },

            IpcCommand::Extension(ext_cmd) => match ext_cmd {
                ExtensionCommand::List => {
                    let list: Vec<Value> = weasel_extensions::list_installed_extensions()
                        .into_iter()
                        .map(|ext| {
                            let popup_url = ext
                                .popup_rel_path
                                .as_ref()
                                .map(|p| format!("/ext/{}/{}", ext.id, p));
                            let icon_url = ext
                                .icon_rel_path
                                .as_ref()
                                .map(|p| format!("/ext/{}/{}", ext.id, p));
                            json!({
                                "id": ext.id,
                                "name": ext.name,
                                "version": ext.version,
                                "description": ext.description,
                                "path": ext.path,
                                "iconDataUrl": icon_url,
                                "popupUrl": popup_url,
                            })
                        })
                        .collect();
                    Ok(json!({ "extensions": list }))
                }
                ExtensionCommand::LoadUnpacked => {
                    if let Some(file_path) =
                        default_browser::pick_open_file("Yerel .crx Eklenti Dosyası Seç")
                    {
                        match weasel_extensions::install_local_crx(&file_path) {
                            Ok(info) => Ok(json!({ "ok": true, "extension": info })),
                            Err(err) => Err(err),
                        }
                    } else {
                        Ok(json!({ "ok": false, "canceled": true }))
                    }
                }
                ExtensionCommand::Remove { extension_id } => {
                    let removed = weasel_extensions::remove_extension(&extension_id);
                    Ok(json!({ "ok": removed, "extensionId": extension_id }))
                }
                ExtensionCommand::OpenPopup { extension_id } => {
                    let popup = weasel_extensions::list_installed_extensions()
                        .into_iter()
                        .find(|e| e.id == extension_id)
                        .and_then(|e| {
                            e.popup_rel_path
                                .map(|p| format!("/ext/{}/{}", e.id, p))
                        });
                    Ok(json!({ "popupUrl": popup }))
                }
                ExtensionCommand::InstallFromStore { store_id, .. } => {
                    match weasel_extensions::install_crx(&store_id) {
                        Ok(info) => Ok(json!({
                            "ok": true,
                            "id": info.id,
                            "name": info.name,
                            "version": info.version
                        })),
                        Err(err) => Err(err),
                    }
                }
            },

            IpcCommand::Device(dev_cmd) => match dev_cmd {
                DeviceCommand::Scan { kind } => {
                    let devices = weasel_cef::scan_hardware_devices(&kind);
                    Ok(json!({ "devices": devices }))
                }
                DeviceCommand::Select {
                    request_id,
                    device_id,
                } => Ok(json!({ "requestId": request_id, "deviceId": device_id, "connected": true })),
                DeviceCommand::Cancel { request_id } => {
                    Ok(json!({ "requestId": request_id, "canceled": true }))
                }
            },

            IpcCommand::Settings(settings_cmd) => match settings_cmd {
                SettingsCommand::Apply { https_only, .. } => {
                    self.engine.privacy_mut().set_https_upgrade_enabled(https_only);
                    Ok(json!({ "ok": true }))
                }
                SettingsCommand::ClearBrowsingData => {
                    let _ = self.storage.clear_browsing_data();
                    let ts = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0);
                    Ok(json!({ "cleared": true, "timestamp": ts }))
                }
                SettingsCommand::OpenUserDataFolder => {
                    default_browser::open_path_in_os(&resolve_user_data_dir());
                    Ok(json!({ "ok": true }))
                }
                SettingsCommand::GetCertificates => Ok(default_browser::list_certificates_summary(None)),
                SettingsCommand::ImportCertificate => Ok(json!({ "ok": true })),
                SettingsCommand::RemoveCertificate { .. } => Ok(json!({ "ok": true })),
                SettingsCommand::CheckDefaultBrowser => {
                    let is_default = default_browser::check_is_default_browser();
                    Ok(json!({ "isDefault": is_default }))
                }
                SettingsCommand::SetDefaultBrowser => {
                    let (is_default, opened_settings) = default_browser::set_as_default_browser();
                    Ok(json!({ "isDefault": is_default, "openedSettings": opened_settings }))
                }
                SettingsCommand::ImportCookies => Ok(json!({ "ok": true })),
                SettingsCommand::GetNotificationPermissions => {
                    Ok(json!({ "sites": self.serialize_notification_permissions() }))
                }
                SettingsCommand::SetNotificationPermission { origin, permission } => {
                    let normalized = normalize_origin(&origin);
                    if !normalized.is_empty() {
                        let allowed = permission == "granted";
                        let _ = self
                            .storage
                            .save_permission(&normalized, "notifications", allowed);
                    }
                    Ok(json!({ "sites": self.serialize_notification_permissions() }))
                }
                SettingsCommand::RemoveNotificationPermission { origin } => {
                    let normalized = normalize_origin(&origin);
                    if !normalized.is_empty() {
                        let _ = self
                            .storage
                            .remove_permission(&normalized, "notifications");
                    }
                    Ok(json!({ "sites": self.serialize_notification_permissions() }))
                }
                SettingsCommand::TestNotification => {
                    default_browser::send_os_notification(
                        "Weasel Browser",
                        "Modern bildirim sistemi ve sesi aktif!",
                    );
                    Ok(json!({ "ok": true }))
                }
                SettingsCommand::CreateDesktopShortcut { .. } => Ok(json!({ "ok": true })),
                SettingsCommand::ExportBackup { passphrase } => {
                    let data = self.storage.export_encrypted_backup(&passphrase)?;
                    if let Some(save_path) = default_browser::pick_save_file(
                        "Weasel Yedek Dosyasını Kaydet",
                        "weasel-backup.vlsync",
                    ) {
                        std::fs::write(&save_path, data)
                            .map_err(|e| format!("Yedek yazılamadı: {e}"))?;
                        Ok(json!({
                            "ok": true,
                            "path": save_path.display().to_string()
                        }))
                    } else {
                        Ok(json!({ "ok": false, "canceled": true }))
                    }
                }
                SettingsCommand::ImportBackup { passphrase } => {
                    if let Some(open_path) =
                        default_browser::pick_open_file("Weasel Yedek Dosyası Seç")
                    {
                        let raw = std::fs::read_to_string(&open_path)
                            .map_err(|e| format!("Yedek okunamadı: {e}"))?;
                        let (bookmarks, history) =
                            self.storage.import_backup_data(&raw, &passphrase)?;
                        Ok(json!({
                            "ok": true,
                            "bookmarks": bookmarks,
                            "history": history
                        }))
                    } else {
                        Ok(json!({ "ok": false, "canceled": true }))
                    }
                }
                SettingsCommand::CheckUpdates => {
                    let info = weasel_updater::check_for_updates_force(env!("CARGO_PKG_VERSION"), true);
                    Ok(json!(info))
                }
                SettingsCommand::InstallUpdate {
                    download_url,
                    asset_name,
                } => {
                    let kind = weasel_updater::detect_install_kind();
                    let path = weasel_updater::download_and_install_update(
                        &download_url,
                        &asset_name,
                        kind,
                    )?;
                    Ok(json!({ "ok": true, "path": path.display().to_string() }))
                }
                SettingsCommand::InspectSiteSsl { url } => {
                    let cert = weasel_cef::inspect_site_ssl(&url);
                    Ok(json!(cert))
                }
                SettingsCommand::CheckWidevine => Ok(check_widevine_status()),
                SettingsCommand::InstallWidevine => Ok(install_widevine_from_system()),
                SettingsCommand::DownloadWidevine => Ok(download_widevine_from_google()),
                SettingsCommand::GetSystemStats => Ok(collect_system_memory_stats()),
                SettingsCommand::DetectBrowsers => Ok(json!({
                    "browsers": weasel_storage::browser_import::detect_installed_browsers()
                })),
                SettingsCommand::ImportFromBrowser { browser_id } => {
                    match weasel_storage::browser_import::import_from_browser(&self.storage, &browser_id) {
                        Ok(report) => Ok(json!(report)),
                        Err(err) => Err(err),
                    }
                }
                SettingsCommand::ClearCookies => Ok(json!({ "cleared": true })),
            },

            IpcCommand::Password(pw_cmd) => match pw_cmd {
                weasel_ipc::PasswordCommand::List => {
                    let items = self.storage.list_passwords().unwrap_or_default();
                    Ok(json!({ "passwords": items }))
                }
                weasel_ipc::PasswordCommand::Save {
                    origin,
                    username,
                    password,
                } => {
                    let saved = self
                        .storage
                        .save_password(&origin, &username, &password)
                        .map_err(|e| format!("Şifre kaydedilemedi: {e}"))?;
                    let items = self.storage.list_passwords().unwrap_or_default();
                    Ok(json!({ "ok": true, "saved": saved, "passwords": items }))
                }
                weasel_ipc::PasswordCommand::Delete { id } => {
                    let _ = self.storage.delete_password(&id);
                    let items = self.storage.list_passwords().unwrap_or_default();
                    Ok(json!({ "ok": true, "passwords": items }))
                }
                weasel_ipc::PasswordCommand::Fill { .. } => Ok(json!({ "ok": true })),
            },

            IpcCommand::Media(media_cmd) => match media_cmd {
                MediaCommand::SetVolumeBoost {
                    tab_id,
                    gain_percent,
                    bass_boost,
                } => {
                    self.media_session.tab_id = Some(tab_id);
                    self.media_session.volume_percent = gain_percent.min(400);
                    self.media_session.bass_boost = bass_boost;
                    Ok(json!({ "media": self.media_session }))
                }
                MediaCommand::SetEqualizer {
                    tab_id,
                    bands,
                    preset,
                } => {
                    self.media_session.tab_id = Some(tab_id);
                    self.media_session.eq_bands = bands.map(|b| b.clamp(-12, 12));
                    if !preset.is_empty() {
                        self.media_session.eq_preset = preset;
                    }
                    Ok(json!({ "media": self.media_session }))
                }
                MediaCommand::SetMuted { tab_id, muted } => {
                    self.tabs.set_muted(&tab_id, muted);
                    self.media_session.muted = muted;
                    Ok(json!({ "muted": muted }))
                }
                MediaCommand::SetAudioOnly { tab_id, enabled } => {
                    self.media_session.tab_id = Some(tab_id);
                    self.media_session.audio_only = enabled;
                    Ok(json!({ "audioOnly": enabled }))
                }
                MediaCommand::TogglePip { .. } | MediaCommand::Transport { .. } => {
                    Ok(json!({ "ok": true }))
                }
                MediaCommand::UpdateMediaUsage {
                    tab_id,
                    is_audible,
                    has_video,
                    uses_capture_device,
                } => {
                    self.tabs
                        .set_media_usage(&tab_id, is_audible, has_video, uses_capture_device);
                    Ok(json!({ "protected": is_audible || has_video || uses_capture_device }))
                }
                MediaCommand::UpdateSessionMetadata {
                    tab_id,
                    title,
                    artist,
                    is_playing,
                } => {
                    self.media_session.tab_id = Some(tab_id);
                    self.media_session.title = title;
                    self.media_session.artist = artist;
                    self.media_session.is_playing = is_playing;
                    Ok(json!({ "media": self.media_session }))
                }
            },
        }
    }
}

fn normalize_origin(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let with_scheme = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let parts: Vec<&str> = with_scheme.splitn(4, '/').collect();
    if parts.len() >= 3 {
        format!("{}//{}", parts[0], parts[2].to_lowercase())
    } else {
        with_scheme.to_lowercase()
    }
}

fn extract_hostname(url: &str) -> Option<String> {
    let without_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let host = without_scheme
        .split('/')
        .next()?
        .split(':')
        .next()?
        .trim_start_matches("www.")
        .to_lowercase();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

fn find_system_widevine_dir() -> Option<std::path::PathBuf> {
    let candidates: Vec<std::path::PathBuf> = if cfg!(target_os = "windows") {
        vec![
            std::path::PathBuf::from(r"C:\Program Files\Google\Chrome\Application"),
            std::path::PathBuf::from(r"C:\Program Files (x86)\Google\Chrome\Application"),
            std::path::PathBuf::from(r"C:\Program Files\BraveSoftware\Brave-Browser\Application"),
            std::path::PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application"),
        ]
    } else {
        vec![
            std::path::PathBuf::from("/opt/google/chrome/WidevineCdm"),
            std::path::PathBuf::from("/opt/brave.com/brave/WidevineCdm"),
            std::path::PathBuf::from("/opt/vivaldi/WidevineCdm"),
            std::path::PathBuf::from("/usr/lib/chromium/WidevineCdm"),
            std::path::PathBuf::from("/usr/lib/chromium-browser/WidevineCdm"),
            std::path::PathBuf::from("/usr/lib64/chromium-browser/WidevineCdm"),
        ]
    };

    for path in candidates {
        if path.join("manifest.json").exists() {
            return Some(path);
        }
        if let Ok(entries) = std::fs::read_dir(&path) {
            for entry in entries.flatten() {
                let sub = entry.path().join("WidevineCdm");
                if sub.join("manifest.json").exists() {
                    return Some(sub);
                }
            }
        }
    }
    None
}

fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let target = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn widevine_platform_key() -> Option<&'static str> {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("linux-x64")
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some("linux-arm64")
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("win-x64")
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        Some("win-arm64")
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some("mac-x64")
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("mac-arm64")
    } else {
        None
    }
}

fn read_local_widevine_version(dir: &std::path::Path) -> Option<String> {
    weasel_cef::read_widevine_manifest_version(&dir.join("manifest.json"))
}

fn check_widevine_status() -> Value {
    let user_data_dir = resolve_user_data_dir();
    let target_dir = user_data_dir.join("WidevineCdm");
    let local_manifest = target_dir.join("manifest.json");
    let local_exists = local_manifest.exists();
    let local_version = weasel_cef::read_widevine_manifest_version(&local_manifest);
    let is_flatpak = std::env::var_os("FLATPAK_ID").is_some();

    let system_source = find_system_widevine_dir();
    let system_source_name = system_source
        .as_deref()
        .map(|p| weasel_cef::detect_widevine_source_name(p).to_string());
    let system_version = system_source
        .as_deref()
        .and_then(read_local_widevine_version);

    let update_available = match (&system_version, &local_version) {
        (Some(sv), Some(lv)) => weasel_cef::compare_widevine_versions(sv, lv).is_gt(),
        _ => false,
    };

    let (installed, status, source, version) = if local_exists {
        let is_symlink = std::fs::symlink_metadata(&local_manifest)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
            || std::fs::symlink_metadata(target_dir.join(if cfg!(target_os = "windows") {
                "widevinecdm.dll"
            } else {
                "libwidevinecdm.so"
            }))
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);
        let source_marker = std::fs::read_to_string(target_dir.join(".weasel-source"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if is_symlink {
            let src_name = source_marker
                .or_else(|| system_source_name.clone())
                .unwrap_or_else(|| "Sistem Tarayıcısı".to_string());
            (true, "linked", Some(src_name), local_version)
        } else if let Some(src_name) = source_marker {
            (true, "local", Some(src_name), local_version)
        } else {
            (true, "manual", Some("Elle Kuruldu".to_string()), local_version)
        }
    } else if let Some(ref src_name) = system_source_name {
        (false, "available", Some(src_name.clone()), system_version.clone())
    } else {
        (false, "missing", None, None)
    };

    json!({
        "installed": installed,
        "status": status,
        "source": source,
        "version": version,
        "targetDir": target_dir.display().to_string(),
        "systemAvailable": system_source.is_some(),
        "systemSource": system_source_name,
        "systemVersion": system_version,
        "updateAvailable": update_available,
        "isFlatpak": is_flatpak,
    })
}

fn install_widevine_from_system() -> Value {
    let target_dir = resolve_user_data_dir().join("WidevineCdm");
    let local_manifest = target_dir.join("manifest.json");
    let local_version = weasel_cef::read_widevine_manifest_version(&local_manifest);
    let is_flatpak = std::env::var_os("FLATPAK_ID").is_some();

    if let Some(src) = find_system_widevine_dir() {
        let src_name = weasel_cef::detect_widevine_source_name(&src).to_string();
        let src_version = read_local_widevine_version(&src);

        let needs_update = !local_manifest.exists()
            || match (&src_version, &local_version) {
                (Some(sv), Some(lv)) => weasel_cef::compare_widevine_versions(sv, lv).is_gt(),
                (Some(_), None) => true,
                _ => false,
            };

        if !needs_update {
            let mut resp = check_widevine_status();
            if let Some(obj) = resp.as_object_mut() {
                obj.insert("ok".to_string(), json!(true));
                obj.insert(
                    "message".to_string(),
                    json!(format!(
                        "Widevine CDM güncel ({src_name}{}).",
                        local_version
                            .as_deref()
                            .map(|v| format!(" · v{v}"))
                            .unwrap_or_default()
                    )),
                );
            }
            return resp;
        }

        let _ = std::fs::create_dir_all(&target_dir);
        let result: Result<&str, String> = (|| {
            #[cfg(unix)]
            if !is_flatpak {
                let bin_name = "libwidevinecdm.so";
                let src_bin_flat = src.join(bin_name);
                let src_bin_nested = src.join("_platform_specific/linux_x64").join(bin_name);
                let src_bin = if src_bin_nested.exists() {
                    src_bin_nested
                } else {
                    src_bin_flat
                };
                if src_bin.exists() {
                    let dst_bin = target_dir.join(bin_name);
                    let _ = std::fs::remove_file(&dst_bin);
                    let _ = std::fs::remove_file(&local_manifest);
                    if std::os::unix::fs::symlink(&src_bin, &dst_bin).is_ok()
                        && std::os::unix::fs::symlink(src.join("manifest.json"), &local_manifest)
                            .is_ok()
                    {
                        let _ = std::fs::write(target_dir.join(".weasel-source"), &src_name);
                        return Ok("bağlandı");
                    }
                }
            }
            copy_dir_recursive(&src, &target_dir).map_err(|e| e.to_string())?;
            let _ = std::fs::write(target_dir.join(".weasel-source"), &src_name);
            Ok("kopyalandı")
        })();

        return match result {
            Ok(method) => {
                let mut resp = check_widevine_status();
                if let Some(obj) = resp.as_object_mut() {
                    obj.insert("ok".to_string(), json!(true));
                    obj.insert(
                        "message".to_string(),
                        json!(format!(
                            "Widevine CDM {src_name} üzerinden {method}{}. Aktif olması için Weasel Browser'ı yeniden başlatın.",
                            src_version
                                .as_deref()
                                .map(|v| format!(" (v{v})"))
                                .unwrap_or_default()
                        )),
                    );
                }
                resp
            }
            Err(e) => json!({
                "ok": false,
                "installed": false,
                "message": format!("Widevine eşleştirilemedi: {e}")
            }),
        };
    }

    let _ = std::fs::create_dir_all(&target_dir);
    default_browser::open_path_in_os(&target_dir);
    json!({
        "ok": false,
        "installed": false,
        "status": "missing",
        "message": "Sistemde Chrome/Brave/Chromium WidevineCdm bulunamadı. 'Widevine İndir ve Etkinleştir' ile Google'dan indirebilir veya açılan klasöre dosyaları elle bırakabilirsiniz."
    })
}

/// Optional user-triggered download from Google's official Widevine CDM host (Brave/Vivaldi model).
/// Never bundled in the repo or installer — requires explicit user action.
fn download_widevine_from_google() -> Value {
    let Some(platform) = widevine_platform_key() else {
        return json!({
            "ok": false,
            "installed": false,
            "message": "Bu platform/mimari için otomatik Widevine indirme desteklenmiyor."
        });
    };

    let target_dir = resolve_user_data_dir().join("WidevineCdm");
    let _ = std::fs::create_dir_all(&target_dir);

    // 1. Fetch latest version list from Google's official Widevine CDN
    let versions_out = std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "15", "https://dl.google.com/widevine-cdm/versions.txt"])
        .output();

    let latest_version = match versions_out {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            text.lines()
                .map(|l| l.trim())
                .filter(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_digit() || c == '.'))
                .max_by(|a, b| weasel_cef::compare_widevine_versions(a, b))
                .map(|s| s.to_string())
        }
        Ok(out) => {
            return json!({
                "ok": false,
                "installed": false,
                "message": format!(
                    "Google Widevine sürüm listesi alınamadı (kod {:?}). İnternet bağlantınızı kontrol edin.",
                    out.status.code()
                )
            });
        }
        Err(e) => {
            return json!({
                "ok": false,
                "installed": false,
                "message": format!("curl başlatılamadı: {e}")
            });
        }
    };

    let Some(version) = latest_version else {
        return json!({
            "ok": false,
            "installed": false,
            "message": "Geçerli bir Widevine sürüm numarası alınamadı."
        });
    };

    // 2. Download the official platform zip archive
    let zip_url = format!("https://dl.google.com/widevine-cdm/{version}-{platform}.zip");
    let temp_zip = std::env::temp_dir().join(format!("weasel-widevine-{version}-{platform}.zip"));
    let dl_status = std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "120", "-o"])
        .arg(&temp_zip)
        .arg(&zip_url)
        .status();

    match dl_status {
        Ok(st) if st.success() => {}
        Ok(st) => {
            let _ = std::fs::remove_file(&temp_zip);
            return json!({
                "ok": false,
                "installed": false,
                "message": format!("Widevine paketi indirilemedi (v{version}, HTTP/curl kod {:?}).", st.code())
            });
        }
        Err(e) => {
            let _ = std::fs::remove_file(&temp_zip);
            return json!({
                "ok": false,
                "installed": false,
                "message": format!("İndirme başlatılamadı: {e}")
            });
        }
    }

    // 3. Extract archive into UserData/WidevineCdm
    #[cfg(target_os = "windows")]
    let extract_res = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!(
                "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                temp_zip.display().to_string().replace('\'', "''"),
                target_dir.display().to_string().replace('\'', "''")
            ),
        ])
        .status();

    #[cfg(not(target_os = "windows"))]
    let extract_res = std::process::Command::new("unzip")
        .args(["-o"])
        .arg(&temp_zip)
        .arg("-d")
        .arg(&target_dir)
        .status();

    let _ = std::fs::remove_file(&temp_zip);

    match extract_res {
        Ok(st) if st.success() => {
            let manifest_ver = weasel_cef::read_widevine_manifest_version(&target_dir.join("manifest.json"))
                .unwrap_or(version);
            let _ = std::fs::write(target_dir.join(".weasel-source"), "Google Widevine");
            let mut resp = check_widevine_status();
            if let Some(obj) = resp.as_object_mut() {
                obj.insert("ok".to_string(), json!(true));
                obj.insert(
                    "message".to_string(),
                    json!(format!(
                        "Widevine CDM v{manifest_ver} Google sunucularından indirildi ve kuruldu! Aktif olması için Weasel Browser'ı yeniden başlatın."
                    )),
                );
            }
            resp
        }
        Ok(st) => json!({
            "ok": false,
            "installed": false,
            "message": format!("Widevine arşivi açılamadı (kod {:?}). 'unzip' aracının kurulu olduğundan emin olun.", st.code())
        }),
        Err(e) => json!({
            "ok": false,
            "installed": false,
            "message": format!("Arşiv açma komutu çalıştırılamadı: {e}")
        }),
    }
}

fn collect_system_memory_stats() -> Value {
    #[cfg(target_os = "linux")]
    {
        let mut total_pss_kb: u64 = 0;
        let mut total_rss_kb: u64 = 0;
        let mut renderer_pss_kb: u64 = 0;
        let mut renderer_count: u64 = 0;
        let mut process_count: u64 = 0;
        let mut processes: Vec<Value> = Vec::new();
        if let Ok(entries) = std::fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let pid_str = name.to_string_lossy();
                if !pid_str.chars().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                let comm_path = entry.path().join("comm");
                let Ok(comm) = std::fs::read_to_string(&comm_path) else {
                    continue;
                };
                if comm.trim() != "weasel-app" {
                    continue;
                }
                process_count += 1;
                let cmdline = std::fs::read(entry.path().join("cmdline"))
                    .map(|b| String::from_utf8_lossy(&b).replace('\0', " "))
                    .unwrap_or_default();
                let kind = if cmdline.contains("--type=renderer") {
                    renderer_count += 1;
                    "renderer"
                } else if cmdline.contains("--type=gpu-process") {
                    "gpu"
                } else if cmdline.contains("--type=utility") {
                    "utility"
                } else {
                    "browser"
                };
                let mut proc_pss_kb: u64 = 0;
                let mut proc_rss_kb: u64 = 0;
                if let Ok(rollup) = std::fs::read_to_string(entry.path().join("smaps_rollup")) {
                    for line in rollup.lines() {
                        if let Some(rest) = line.strip_prefix("Pss:") {
                            if let Some(val) = rest.split_whitespace().next().and_then(|v| v.parse::<u64>().ok()) {
                                proc_pss_kb = val;
                            }
                        } else if let Some(rest) = line.strip_prefix("Rss:") {
                            if let Some(val) = rest.split_whitespace().next().and_then(|v| v.parse::<u64>().ok()) {
                                proc_rss_kb = val;
                            }
                        }
                    }
                }
                total_pss_kb += proc_pss_kb;
                total_rss_kb += proc_rss_kb;
                if kind == "renderer" {
                    renderer_pss_kb += proc_pss_kb;
                }
                let proc_pss_mb = (proc_pss_kb as f64 / 1024.0 * 10.0).round() / 10.0;
                processes.push(json!({
                    "pid": pid_str.parse::<u32>().unwrap_or(0),
                    "kind": kind,
                    "pssMb": proc_pss_mb
                }));
            }
        }
        processes.sort_by(|a, b| {
            let pa = a.get("pssMb").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let pb = b.get("pssMb").and_then(|v| v.as_f64()).unwrap_or(0.0);
            pb.partial_cmp(&pa).unwrap_or(std::cmp::Ordering::Equal)
        });
        let pss_mb = (total_pss_kb as f64 / 1024.0 * 10.0).round() / 10.0;
        let rss_mb = (total_rss_kb as f64 / 1024.0 * 10.0).round() / 10.0;
        let renderer_pss_mb = (renderer_pss_kb as f64 / 1024.0 * 10.0).round() / 10.0;
        json!({
            "ok": true,
            "pssMb": pss_mb,
            "rssMb": rss_mb,
            "rendererPssMb": renderer_pss_mb,
            "rendererCount": renderer_count,
            "processCount": process_count,
            "processes": processes,
            "platform": "linux"
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        json!({
            "ok": true,
            "pssMb": 0.0,
            "rssMb": 0.0,
            "rendererPssMb": 0.0,
            "rendererCount": 1,
            "processCount": 1,
            "processes": [],
            "platform": std::env::consts::OS
        })
    }
}

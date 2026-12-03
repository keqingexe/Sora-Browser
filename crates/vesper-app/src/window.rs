//! Native Frameless OS Window (`tao`) + Multi-Browser View (`wry` / CEF Host)
//!
//! Renders:
//! 1. Base Layer: Vellum/Vesper React UI (`http://127.0.0.1:<port>`) filling the frameless window
//! 2. Content Layer: Isolated per-tab WebView map (`HashMap<String, WebView>`) positioned at exact
//!    `WebViewport` bounds (`ResizeViewport`) with pure Chrome User-Agent, Google OAuth stealth,
//!    GTK3 `Fixed::move_` + `set_size_request` HiDPI scaling, and `adblock-rust` protection.

use crate::default_browser;
use crate::media::{transport_action_js, vesper_media_engine_script};
use crate::runtime::RuntimeHandle;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Window, WindowBuilder};
use vesper_cef::{build_clean_chrome_user_agent, google_oauth_stealth_script};
use vesper_ipc::{
    IpcCommand, MediaCommand, SettingsCommand, ShieldCommand, TabCommand, ViewportRect,
    WindowCommand,
};
use vesper_privacy::{content_webview_adblock_script, PrivacyEngine};
use vesper_storage::resolve_user_data_dir;
use wry::{Rect, WebContext, WebView, WebViewBuilder};

#[cfg(target_os = "linux")]
use gtk::prelude::*;
#[cfg(target_os = "linux")]
use tao::platform::unix::WindowExtUnix;
#[cfg(target_os = "linux")]
use wry::{WebViewBuilderExtUnix, WebViewExtUnix};

fn build_ui_ipc_bridge_script(locale: &str) -> String {
    let escaped_locale = serde_json::to_string(locale).unwrap_or_else(|_| "\"en-US\"".to_string());
    format!(
        r#"
(function() {{
  const uiListeners = new Set();
  const downloadListeners = new Set();
  const historyListeners = new Set();
  const webstoreListeners = new Set();

  window.__VESPER_DISPATCH_HOST_EVENT__ = function(channel, payload) {{
    const set =
      channel === 'downloads' ? downloadListeners :
      channel === 'history' ? historyListeners :
      channel === 'webstore' ? webstoreListeners :
      uiListeners;
    set.forEach(function(fn) {{
      try {{ fn(payload); }} catch (_) {{}}
    }});
  }};

  window.__VESPER_IPC__ = {{
    postMessage: function(payload) {{
      if (window.ipc && typeof window.ipc.postMessage === 'function') {{
        window.ipc.postMessage(typeof payload === 'string' ? payload : JSON.stringify(payload));
      }}
    }},
    onUiEvent: function(listener) {{
      if (typeof listener !== 'function') return function() {{}};
      uiListeners.add(listener);
      return function() {{ uiListeners.delete(listener); }};
    }},
    onDownloadsUpdated: function(listener) {{
      if (typeof listener !== 'function') return function() {{}};
      downloadListeners.add(listener);
      return function() {{ downloadListeners.delete(listener); }};
    }},
    onHistoryVisit: function(listener) {{
      if (typeof listener !== 'function') return function() {{}};
      historyListeners.add(listener);
      return function() {{ historyListeners.delete(listener); }};
    }},
    onWebStoreDetected: function(listener) {{
      if (typeof listener !== 'function') return function() {{}};
      webstoreListeners.add(listener);
      return function() {{ webstoreListeners.delete(listener); }};
    }},
    installCrxExtension: async function(input) {{
      try {{
        const res = await fetch('/api/ipc', {{
          method: 'POST',
          headers: {{ 'Content-Type': 'application/json' }},
          body: JSON.stringify({{
            domain: 'extension',
            payload: {{ action: 'installFromStore', store_id: String(input || ''), name: String(input || '') }}
          }})
        }});
        const json = await res.json();
        return {{ ok: Boolean(json && json.ok), id: String(input || ''), name: String(input || '') }};
      }} catch (err) {{
        return {{ ok: false, error: String(err && err.message || 'Kurulum başarısız') }};
      }}
    }},
    removeCrxExtension: async function(extensionId) {{
      try {{
        const res = await fetch('/api/ipc', {{
          method: 'POST',
          headers: {{ 'Content-Type': 'application/json' }},
          body: JSON.stringify({{
            domain: 'extension',
            payload: {{ action: 'remove', extension_id: String(extensionId || '') }}
          }})
        }});
        const json = await res.json();
        return {{ ok: Boolean(json && json.ok) }};
      }} catch (err) {{
        return {{ ok: false, error: String(err && err.message || 'Kaldırma başarısız') }};
      }}
    }},
    getSystemLocale: function() {{
      return {escaped_locale};
    }},
    showItemInFolder: function(filePath) {{
      if (!filePath) return;
      if (window.ipc && typeof window.ipc.postMessage === 'function') {{
        window.ipc.postMessage(JSON.stringify({{
          domain: 'download',
          payload: {{ action: 'revealInFolder', download_id: String(filePath) }}
        }}));
      }}
    }}
  }};
}})();
"#
    )
}

#[derive(Debug)]
enum AppUserEvent {
    Ipc(String),
    HostEvent { channel: &'static str, payload: Value },
}

fn to_wry_rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(width.max(1.0), height.max(1.0)).into(),
    }
}

fn is_external_web_url(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

fn is_google_auth_url(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.contains("accounts.google.com")
        || lower.contains("accounts.youtube.com")
        || lower.contains("gstatic.com")
        || lower.contains("googleusercontent.com")
}

fn emit_host_event(ui_webview: &WebView, channel: &str, payload: &Value) {
    if let Ok(serialized) = serde_json::to_string(payload) {
        let js = format!(
            "window.__VESPER_DISPATCH_HOST_EVENT__?.({}, {});",
            serde_json::to_string(channel).unwrap_or_else(|_| "\"ui\"".to_string()),
            serialized
        );
        let _ = ui_webview.evaluate_script(&js);
    }
}

/// Applies exact logical pixel bounds to a Content WebView, fixing GTK3 `gtk::Fixed`
/// child sizing on HiDPI/Wayland displays so the web page fills 100% of `WebViewport`.
fn apply_content_bounds(
    content_webview: &WebView,
    #[cfg(target_os = "linux")] content_fixed: &gtk::Fixed,
    rect: ViewportRect,
    window: &Window,
) {
    let scale = window.scale_factor();
    let win_logical = window.inner_size().to_logical::<f64>(scale);

    let x = rect.x.max(0.0).round();
    let y = rect.y.max(0.0).round();
    let max_w = (win_logical.width - x).max(1.0);
    let max_h = (win_logical.height - y).max(1.0);

    let width = if rect.width > 1.0 {
        rect.width.min(max_w).round()
    } else {
        max_w.round()
    };
    let height = if rect.height > 1.0 {
        rect.height.min(max_h).round()
    } else {
        max_h.round()
    };

    #[cfg(target_os = "linux")]
    {
        let wv_widget = content_webview.webview();
        content_fixed.move_(&wv_widget, x as i32, y as i32);
        wv_widget.set_size_request(width as i32, height as i32);
        wv_widget.queue_resize();
    }

    let _ = content_webview.set_bounds(to_wry_rect(x, y, width, height));
}

#[allow(clippy::too_many_arguments)]
fn create_tab_webview(
    web_context: &mut WebContext,
    #[cfg(target_os = "linux")] content_container: &gtk::Fixed,
    #[cfg(not(target_os = "linux"))] window: &Window,
    initial_rect: ViewportRect,
    chrome_ua: &str,
    adblock_init_script: &str,
    media_init_script: &str,
    stealth_init_script: &str,
    nav_privacy: Rc<RefCell<PrivacyEngine>>,
    event_proxy: tao::event_loop::EventLoopProxy<AppUserEvent>,
) -> Result<WebView, String> {
    let builder = WebViewBuilder::with_web_context(web_context)
        .with_url("about:blank")
        .with_user_agent(chrome_ua)
        .with_bounds(to_wry_rect(
            initial_rect.x,
            initial_rect.y,
            initial_rect.width,
            initial_rect.height,
        ))
        .with_visible(false)
        .with_devtools(true)
        .with_autoplay(true)
        .with_initialization_script(stealth_init_script)
        .with_initialization_script(adblock_init_script)
        .with_initialization_script(media_init_script)
        .with_navigation_handler(move |target_url| {
            if is_google_auth_url(&target_url) {
                return true;
            }
            let mut engine = nav_privacy.borrow_mut();
            let decision = engine.inspect_request("active", &target_url, &target_url, "document");
            !decision.should_block
        })
        .with_new_window_req_handler(move |popup_url| {
            if is_external_web_url(&popup_url) {
                let _ = event_proxy.send_event(AppUserEvent::HostEvent {
                    channel: "ui",
                    payload: json!({
                        "type": "open-url-new-tab",
                        "url": popup_url
                    }),
                });
            }
            false
        })
        .with_background_color((11, 12, 16, 255));

    #[cfg(target_os = "linux")]
    {
        builder
            .build_gtk(content_container)
            .map_err(|e| format!("Failed to build Tab WebView on GTK: {e}"))
    }

    #[cfg(not(target_os = "linux"))]
    {
        builder
            .build_as_child(window)
            .map_err(|e| format!("Failed to build Tab WebView: {e}"))
    }
}

fn sync_visible_tab_view(
    tab_views: &HashMap<String, WebView>,
    tab_urls: &HashMap<String, String>,
    active_tab_id: &str,
    overlay_focused: bool,
    current_viewport: ViewportRect,
    window: &Window,
    #[cfg(target_os = "linux")] content_container: &gtk::Fixed,
) {
    let active_is_external = tab_urls
        .get(active_tab_id)
        .map(|u| is_external_web_url(u))
        .unwrap_or(false);
    let should_show_container = active_is_external && !overlay_focused;

    for (id, view) in tab_views {
        let show_this = should_show_container && id == active_tab_id;
        if show_this {
            apply_content_bounds(
                view,
                #[cfg(target_os = "linux")]
                content_container,
                current_viewport,
                window,
            );
        }
        let _ = view.set_visible(show_this);
        #[cfg(target_os = "linux")]
        {
            if show_this {
                view.webview().show();
            } else {
                view.webview().hide();
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        if should_show_container {
            content_container.show();
        } else {
            content_container.hide();
        }
    }
}

pub fn run_frameless_window(
    runtime: RuntimeHandle,
    embedded_url: String,
) -> Result<(), String> {
    let event_loop = EventLoopBuilder::<AppUserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Vellum Browser")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(1360.0, 860.0))
        .with_min_inner_size(LogicalSize::new(900.0, 600.0))
        .build(&event_loop)
        .map_err(|e| format!("Failed to create frameless OS window: {e}"))?;

    let user_data_dir: PathBuf = resolve_user_data_dir().join("WebViewProfile");
    let _ = std::fs::create_dir_all(&user_data_dir);
    let mut content_web_context = WebContext::new(Some(user_data_dir));

    let chrome_ua = build_clean_chrome_user_agent();
    let adblock_init_script = content_webview_adblock_script();
    let media_init_script = vesper_media_engine_script().to_string();
    let stealth_init_script = google_oauth_stealth_script();
    let ui_ipc_script = build_ui_ipc_bridge_script(&default_browser::system_locale());

    let nav_privacy = Rc::new(RefCell::new(PrivacyEngine::new()));

    let ipc_proxy = proxy.clone();
    let ui_builder = WebViewBuilder::new()
        .with_url(&embedded_url)
        .with_initialization_script(&ui_ipc_script)
        .with_devtools(true)
        .with_background_color((11, 12, 16, 255))
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(AppUserEvent::Ipc(req.body().to_string()));
        });

    let initial_rect = ViewportRect {
        x: 246.0,
        y: 44.0,
        width: 1106.0,
        height: 808.0,
    };

    #[cfg(target_os = "linux")]
    let (ui_webview, content_container) = {
        let vbox = window
            .default_vbox()
            .ok_or_else(|| "GTK default_vbox unavailable on Linux window".to_string())?;

        let overlay = gtk::Overlay::new();
        let ui_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let content_fixed = gtk::Fixed::new();

        overlay.add(&ui_box);
        overlay.add_overlay(&content_fixed);
        overlay.set_overlay_pass_through(&content_fixed, true);
        vbox.pack_start(&overlay, true, true, 0);

        let ui_wv = ui_builder
            .build_gtk(&ui_box)
            .map_err(|e| format!("Failed to build UI WebView on GTK: {e}"))?;

        overlay.show_all();
        content_fixed.hide();
        (ui_wv, content_fixed)
    };

    #[cfg(not(target_os = "linux"))]
    let ui_webview = ui_builder
        .build(&window)
        .map_err(|e| format!("Failed to build UI WebView: {e}"))?;

    println!("  • Frameless Multi-Browser View Window mapped (UI: {embedded_url})");

    let mut current_viewport = initial_rect;
    let mut tab_views: HashMap<String, WebView> = HashMap::new();
    let mut tab_urls: HashMap<String, String> = HashMap::new();
    let mut active_tab_id = String::from("tab-welcome");
    let mut overlay_focused = false;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        let _keep_ui_alive = &ui_webview;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                runtime.persist_open_session();
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(AppUserEvent::HostEvent { channel, payload }) => {
                emit_host_event(&ui_webview, channel, &payload);
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(new_size),
                ..
            } => {
                let scale = window.scale_factor();
                let logical = new_size.to_logical::<f64>(scale);
                let _ = ui_webview.set_bounds(to_wry_rect(0.0, 0.0, logical.width, logical.height));
                #[cfg(target_os = "linux")]
                {
                    let ui_widget = ui_webview.webview();
                    ui_widget.set_size_request(
                        logical.width.max(1.0).round() as i32,
                        logical.height.max(1.0).round() as i32,
                    );
                    ui_widget.queue_resize();
                }
                current_viewport.width = (logical.width - current_viewport.x).max(1.0);
                current_viewport.height = (logical.height - current_viewport.y).max(1.0);
                sync_visible_tab_view(
                    &tab_views,
                    &tab_urls,
                    &active_tab_id,
                    overlay_focused,
                    current_viewport,
                    &window,
                    #[cfg(target_os = "linux")]
                    &content_container,
                );
            }
            Event::WindowEvent {
                event:
                    WindowEvent::ScaleFactorChanged {
                        scale_factor,
                        new_inner_size,
                    },
                ..
            } => {
                let logical = new_inner_size.to_logical::<f64>(scale_factor);
                let _ = ui_webview.set_bounds(to_wry_rect(0.0, 0.0, logical.width, logical.height));
                #[cfg(target_os = "linux")]
                {
                    let ui_widget = ui_webview.webview();
                    ui_widget.set_size_request(
                        logical.width.max(1.0).round() as i32,
                        logical.height.max(1.0).round() as i32,
                    );
                    ui_widget.queue_resize();
                }
                current_viewport.width = (logical.width - current_viewport.x).max(1.0);
                current_viewport.height = (logical.height - current_viewport.y).max(1.0);
                sync_visible_tab_view(
                    &tab_views,
                    &tab_urls,
                    &active_tab_id,
                    overlay_focused,
                    current_viewport,
                    &window,
                    #[cfg(target_os = "linux")]
                    &content_container,
                );
            }
            Event::UserEvent(AppUserEvent::Ipc(raw_json)) => {
                if let Ok(cmd) = serde_json::from_str::<IpcCommand>(&raw_json) {
                    match &cmd {
                        IpcCommand::Window(WindowCommand::StartDrag) => {
                            let _ = window.drag_window();
                        }
                        IpcCommand::Window(WindowCommand::Minimize) => {
                            window.set_minimized(true);
                        }
                        IpcCommand::Window(WindowCommand::ToggleMaximize) => {
                            window.set_maximized(!window.is_maximized());
                        }
                        IpcCommand::Window(WindowCommand::Close) => {
                            runtime.persist_open_session();
                            *control_flow = ControlFlow::Exit;
                            return;
                        }
                        IpcCommand::Window(WindowCommand::ResizeViewport { rect }) => {
                            if *rect != current_viewport {
                                current_viewport = *rect;
                                sync_visible_tab_view(
                                    &tab_views,
                                    &tab_urls,
                                    &active_tab_id,
                                    overlay_focused,
                                    current_viewport,
                                    &window,
                                    #[cfg(target_os = "linux")]
                                    &content_container,
                                );
                            }
                        }
                        IpcCommand::Window(WindowCommand::SetOverlayFocus { focused }) => {
                            overlay_focused = *focused;
                            sync_visible_tab_view(
                                &tab_views,
                                &tab_urls,
                                &active_tab_id,
                                overlay_focused,
                                current_viewport,
                                &window,
                                #[cfg(target_os = "linux")]
                                &content_container,
                            );
                        }
                        IpcCommand::Shield(ShieldCommand::SetEnabled { enabled }) => {
                            nav_privacy.borrow_mut().set_enabled(*enabled);
                        }
                        IpcCommand::Shield(ShieldCommand::SetHttpsUpgrade { enabled }) => {
                            nav_privacy.borrow_mut().set_https_upgrade_enabled(*enabled);
                        }
                        IpcCommand::Tab(TabCommand::Create {
                            tab_id,
                            url,
                            activate,
                        }) => {
                            let id = tab_id
                                .clone()
                                .unwrap_or_else(|| format!("tab-{}", tab_views.len() + 1));
                            tab_urls.insert(id.clone(), url.clone());
                            if *activate {
                                active_tab_id = id.clone();
                            }
                            if is_external_web_url(url) {
                                if !tab_views.contains_key(&id) {
                                    if let Ok(view) = create_tab_webview(
                                        &mut content_web_context,
                                        #[cfg(target_os = "linux")]
                                        &content_container,
                                        #[cfg(not(target_os = "linux"))]
                                        &window,
                                        current_viewport,
                                        &chrome_ua,
                                        &adblock_init_script,
                                        &media_init_script,
                                        &stealth_init_script,
                                        Rc::clone(&nav_privacy),
                                        proxy.clone(),
                                    ) {
                                        let _ = view.load_url(url);
                                        tab_views.insert(id.clone(), view);
                                    }
                                } else if let Some(view) = tab_views.get(&id) {
                                    let _ = view.load_url(url);
                                }
                            }
                            sync_visible_tab_view(
                                &tab_views,
                                &tab_urls,
                                &active_tab_id,
                                overlay_focused,
                                current_viewport,
                                &window,
                                #[cfg(target_os = "linux")]
                                &content_container,
                            );
                        }
                        IpcCommand::Tab(TabCommand::Activate { tab_id, url }) => {
                            active_tab_id = tab_id.clone();
                            if let Some(u) = url {
                                tab_urls.insert(tab_id.clone(), u.clone());
                                if is_external_web_url(u) && !tab_views.contains_key(tab_id) {
                                    if let Ok(view) = create_tab_webview(
                                        &mut content_web_context,
                                        #[cfg(target_os = "linux")]
                                        &content_container,
                                        #[cfg(not(target_os = "linux"))]
                                        &window,
                                        current_viewport,
                                        &chrome_ua,
                                        &adblock_init_script,
                                        &media_init_script,
                                        &stealth_init_script,
                                        Rc::clone(&nav_privacy),
                                        proxy.clone(),
                                    ) {
                                        let _ = view.load_url(u);
                                        tab_views.insert(tab_id.clone(), view);
                                    }
                                }
                            }
                            sync_visible_tab_view(
                                &tab_views,
                                &tab_urls,
                                &active_tab_id,
                                overlay_focused,
                                current_viewport,
                                &window,
                                #[cfg(target_os = "linux")]
                                &content_container,
                            );
                        }
                        IpcCommand::Tab(TabCommand::Close { tab_id }) => {
                            if let Some(view) = tab_views.remove(tab_id) {
                                let _ = view.set_visible(false);
                                #[cfg(target_os = "linux")]
                                {
                                    content_container.remove(&view.webview());
                                }
                            }
                            tab_urls.remove(tab_id);
                            sync_visible_tab_view(
                                &tab_views,
                                &tab_urls,
                                &active_tab_id,
                                overlay_focused,
                                current_viewport,
                                &window,
                                #[cfg(target_os = "linux")]
                                &content_container,
                            );
                        }
                        IpcCommand::Tab(TabCommand::Navigate { tab_id, url }) => {
                            active_tab_id = tab_id.clone();
                            if is_external_web_url(url) {
                                let final_url = if is_google_auth_url(url) {
                                    url.clone()
                                } else {
                                    let engine = nav_privacy.borrow();
                                    engine
                                        .maybe_upgrade_https(url)
                                        .unwrap_or_else(|| url.clone())
                                };
                                tab_urls.insert(tab_id.clone(), final_url.clone());
                                if !tab_views.contains_key(tab_id) {
                                    if let Ok(view) = create_tab_webview(
                                        &mut content_web_context,
                                        #[cfg(target_os = "linux")]
                                        &content_container,
                                        #[cfg(not(target_os = "linux"))]
                                        &window,
                                        current_viewport,
                                        &chrome_ua,
                                        &adblock_init_script,
                                        &media_init_script,
                                        &stealth_init_script,
                                        Rc::clone(&nav_privacy),
                                        proxy.clone(),
                                    ) {
                                        tab_views.insert(tab_id.clone(), view);
                                    }
                                }
                                if let Some(view) = tab_views.get(tab_id) {
                                    let _ = view.load_url(&final_url);
                                }
                            } else {
                                tab_urls.insert(tab_id.clone(), url.clone());
                            }
                            sync_visible_tab_view(
                                &tab_views,
                                &tab_urls,
                                &active_tab_id,
                                overlay_focused,
                                current_viewport,
                                &window,
                                #[cfg(target_os = "linux")]
                                &content_container,
                            );
                        }
                        IpcCommand::Tab(TabCommand::Reload { tab_id, .. }) => {
                            if let Some(view) = tab_views.get(tab_id) {
                                let _ = view.evaluate_script("window.location.reload()");
                            }
                        }
                        IpcCommand::Tab(TabCommand::GoBack { tab_id }) => {
                            if let Some(view) = tab_views.get(tab_id) {
                                let _ = view.evaluate_script("window.history.back()");
                            }
                        }
                        IpcCommand::Tab(TabCommand::GoForward { tab_id }) => {
                            if let Some(view) = tab_views.get(tab_id) {
                                let _ = view.evaluate_script("window.history.forward()");
                            }
                        }
                        IpcCommand::Tab(TabCommand::OpenDevTools { tab_id }) => {
                            if let Some(view) = tab_views.get(tab_id) {
                                view.open_devtools();
                            } else {
                                ui_webview.open_devtools();
                            }
                        }
                        IpcCommand::Tab(TabCommand::Print { tab_id }) => {
                            if let Some(view) = tab_views.get(tab_id) {
                                let _ = view.print();
                            } else {
                                let _ = ui_webview.print();
                            }
                        }
                        IpcCommand::Settings(settings_cmd) => match settings_cmd {
                            SettingsCommand::CheckDefaultBrowser => {
                                let p = proxy.clone();
                                std::thread::spawn(move || {
                                    let is_default = default_browser::check_is_default_browser();
                                    let _ = p.send_event(AppUserEvent::HostEvent {
                                        channel: "ui",
                                        payload: json!({
                                            "type": "default-browser-status",
                                            "isDefault": is_default
                                        }),
                                    });
                                });
                            }
                            SettingsCommand::SetDefaultBrowser => {
                                let p = proxy.clone();
                                std::thread::spawn(move || {
                                    let (is_default, opened_settings) =
                                        default_browser::set_as_default_browser();
                                    let _ = p.send_event(AppUserEvent::HostEvent {
                                        channel: "ui",
                                        payload: json!({
                                            "type": "default-browser-status",
                                            "isDefault": is_default,
                                            "openedSettings": opened_settings
                                        }),
                                    });
                                });
                            }
                            SettingsCommand::ClearBrowsingData => {
                                let ts = SystemTime::now()
                                    .duration_since(UNIX_EPOCH)
                                    .map(|d| d.as_millis() as u64)
                                    .unwrap_or(0);
                                emit_host_event(
                                    &ui_webview,
                                    "ui",
                                    &json!({
                                        "type": "browsing-data-cleared",
                                        "timestamp": ts
                                    }),
                                );
                            }
                            SettingsCommand::GetCertificates => {
                                let active_url = tab_urls.get(&active_tab_id).cloned();
                                let active_site = active_url.and_then(|u| {
                                    if u.starts_with("https://") || u.starts_with("http://") {
                                        let secure = u.starts_with("https://");
                                        let host = u
                                            .split("://")
                                            .nth(1)
                                            .unwrap_or("")
                                            .split('/')
                                            .next()
                                            .unwrap_or("")
                                            .to_string();
                                        Some(json!({
                                            "host": host,
                                            "protocol": if secure { "HTTPS" } else { "HTTP" },
                                            "secure": secure
                                        }))
                                    } else {
                                        None
                                    }
                                });
                                emit_host_event(
                                    &ui_webview,
                                    "ui",
                                    &json!({
                                        "type": "certificates-data",
                                        "data": {
                                            "totalRootCount": 0,
                                            "activeSite": active_site,
                                            "rootCertificates": []
                                        }
                                    }),
                                );
                            }
                            _ => {}
                        },
                        IpcCommand::Media(media_cmd) => {
                            let target_view = match media_cmd {
                                MediaCommand::SetVolumeBoost { tab_id, .. }
                                | MediaCommand::SetMuted { tab_id, .. }
                                | MediaCommand::SetAudioOnly { tab_id, .. }
                                | MediaCommand::TogglePip { tab_id }
                                | MediaCommand::Transport { tab_id, .. } => {
                                    tab_views.get(tab_id).or_else(|| tab_views.get(&active_tab_id))
                                }
                                _ => tab_views.get(&active_tab_id),
                            };
                            if let Some(view) = target_view {
                                match media_cmd {
                                    MediaCommand::SetVolumeBoost {
                                        gain_percent,
                                        bass_boost,
                                        ..
                                    } => {
                                        let js = format!(
                                            "window.__VESPER_MEDIA__?.setVolume({}, {})",
                                            gain_percent, bass_boost
                                        );
                                        let _ = view.evaluate_script(&js);
                                    }
                                    MediaCommand::SetMuted { muted, .. } => {
                                        let js =
                                            format!("window.__VESPER_MEDIA__?.setMuted({})", muted);
                                        let _ = view.evaluate_script(&js);
                                    }
                                    MediaCommand::SetAudioOnly { enabled, .. } => {
                                        let js = format!(
                                            "window.__VESPER_MEDIA__?.setAudioOnly({})",
                                            enabled
                                        );
                                        let _ = view.evaluate_script(&js);
                                    }
                                    MediaCommand::TogglePip { .. } => {
                                        let _ = view
                                            .evaluate_script("window.__VESPER_MEDIA__?.togglePiP()");
                                    }
                                    MediaCommand::Transport { control, .. } => {
                                        let _ = view.evaluate_script(transport_action_js(*control));
                                    }
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }

                    // Non-blocking async dispatch to Rust Core Runtime (never blocks GTK/Wayland event_loop)
                    runtime.dispatch_async(cmd);
                }
            }
            _ => {}
        }
    });
}

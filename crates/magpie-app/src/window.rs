//! Native Frameless OS Window (`tao`) + Isolated Multi-Tab Views (`wry` / `magpie-cef`)
//!
//! Renders:
//! 1. Base Layer: Magpie Browser React UI (`http://127.0.0.1:<port>`) filling the frameless window
//! 2. Content Layer: Isolated per-tab WebView map (`HashMap<String, WebView>`) positioned at exact
//!    `WebViewport` bounds (`ResizeViewport`), instant show/hide without reloading background tabs,
//!    pure Chrome User-Agent + Google OAuth stealth, built-in Web Audio Volume Booster (0%–300%
//!    `GainNode` + 150Hz `BiquadFilterNode`), and `magpie-privacy` ad/tracker protection.

use crate::default_browser;
use crate::media::{transport_action_js, magpie_media_engine_script};
use crate::runtime::RuntimeHandle;
use crate::window_state::{
    is_wayland_session, DisplayRect, WindowState, MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH,
};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Window, WindowBuilder};
use magpie_cef::{build_clean_chrome_user_agent, google_oauth_stealth_script};
use magpie_ipc::{
    DeviceCommand, ExtensionCommand, IpcCommand, MediaCommand, SettingsCommand, ShieldCommand,
    TabCommand, ViewportRect, WindowCommand,
};
use magpie_privacy::{content_webview_adblock_script, PrivacyEngine};
use magpie_storage::resolve_user_data_dir;
use wry::{PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder};

#[cfg(target_os = "linux")]
use gtk::prelude::*;
#[cfg(target_os = "linux")]
use tao::platform::unix::WindowExtUnix;
#[cfg(target_os = "linux")]
use wry::{WebViewBuilderExtUnix, WebViewExtUnix};

fn build_ui_ipc_bridge_script(locale: &str) -> String {
    let escaped_locale = serde_json::to_string(locale).unwrap_or_else(|_| "\"en-US\"".to_string());
    let escaped_token = serde_json::to_string(crate::server::ipc_session_token())
        .unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"
(function() {{
  window.__MAGPIE_IPC_TOKEN__ = {escaped_token};
  const uiListeners = new Set();
  const downloadListeners = new Set();
  const historyListeners = new Set();
  const webstoreListeners = new Set();

  window.__MAGPIE_DISPATCH_HOST_EVENT__ = function(channel, payload) {{
    const set =
      channel === 'downloads' ? downloadListeners :
      channel === 'history' ? historyListeners :
      channel === 'webstore' ? webstoreListeners :
      uiListeners;
    set.forEach(function(fn) {{
      try {{ fn(payload); }} catch (_) {{}}
    }});
  }};

  window.__MAGPIE_IPC__ = {{
    usesExternalPopovers: false,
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
          headers: {{ 'Content-Type': 'application/json', 'X-Magpie-Token': window.__MAGPIE_IPC_TOKEN__ || '' }},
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
          headers: {{ 'Content-Type': 'application/json', 'X-Magpie-Token': window.__MAGPIE_IPC_TOKEN__ || '' }},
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
    ContentTabIpc { tab_id: String, raw: String },
    InjectExtensions { tab_id: String, url: String },
    EvalTabScript { tab_id: String, script: String },
    WebStoreInstallFeedback { tab_id: String, ok: bool, message: String },
}

fn chrome_webstore_bridge_script() -> &'static str {
    r#"(function() {
  if (window.__MAGPIE_WEBSTORE_BRIDGE__) return;
  window.__MAGPIE_WEBSTORE_BRIDGE__ = true;

  function isWebStore() {
    const h = (location.hostname || '').toLowerCase();
    return h === 'chromewebstore.google.com' || (h === 'chrome.google.com' && location.pathname.startsWith('/webstore'));
  }

  function extractExtId(href) {
    const m = String(href || location.href).match(/\/([a-p]{32})(?:[/?#]|$)/i);
    return m ? m[1].toLowerCase() : null;
  }

  function getExtTitle() {
    const h1 = document.querySelector('h1');
    const raw = (h1 && h1.textContent) || document.title || 'Extension';
    return raw.replace(/\s*-\s*Chrome Web Store.*$/i, '').replace(/\s*-\s*Chrome Web Mağazası.*$/i, '').trim();
  }

  let lastKey = '';
  let currentExtId = null;

  function postToMagpie(obj) {
    try {
      if (window.ipc && typeof window.ipc.postMessage === 'function') {
        window.ipc.postMessage(JSON.stringify(obj));
      }
    } catch (_) {}
  }

  function ensureInstallPill(extId, title) {
    let box = document.getElementById('magpie-webstore-installer');
    if (!extId) {
      if (box) box.remove();
      return;
    }
    if (!box) {
      box = document.createElement('div');
      box.id = 'magpie-webstore-installer';
      box.style.cssText = [
        'position:fixed',
        'right:32px',
        'top:132px',
        'z-index:2147483647',
        'display:flex',
        'align-items:center',
        'gap:10px',
        'padding:10px 16px',
        'border-radius:14px',
        'background:rgba(19,22,32,0.96)',
        'border:1px solid rgba(255,123,84,0.65)',
        'box-shadow:0 12px 32px rgba(0,0,0,0.45)',
        'backdrop-filter:blur(14px)',
        'font-family:system-ui,-apple-system,sans-serif',
        'color:#F8FAFC',
        'font-size:13px'
      ].join(';');
      (document.body || document.documentElement).appendChild(box);
    }
    if (box.dataset.extId !== extId) {
      box.dataset.extId = extId;
      while (box.firstChild) {
        box.removeChild(box.firstChild);
      }
      const label = document.createElement('span');
      label.textContent = title || 'Magpie';
      label.style.cssText = 'max-width:190px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-weight:600;font-size:12.5px;color:#F8FAFC;';
      const btn = document.createElement('button');
      btn.id = 'magpie-webstore-install-btn';
      btn.type = 'button';
      btn.textContent = "Magpie'ya Kur (.crx)";
      btn.style.cssText = 'cursor:pointer;border:none;border-radius:10px;padding:7px 14px;font-weight:700;font-size:12px;color:#fff;background:linear-gradient(90deg,#FF5E5B,#FF9966);box-shadow:0 4px 14px rgba(255,94,91,0.35);white-space:nowrap;';
      btn.onclick = function() {
        btn.disabled = true;
        btn.textContent = 'Kuruluyor...';
        postToMagpie({ type: 'webstore-install', extensionId: extId, title: title });
      };
      box.appendChild(label);
      box.appendChild(btn);
    }
  }

  window.__MAGPIE_WEBSTORE_RESULT__ = function(ok, msg) {
    const btn = document.getElementById('magpie-webstore-install-btn');
    if (!btn) return;
    if (ok) {
      btn.disabled = true;
      btn.textContent = "Magpie'da Kurulu ✓";
      btn.style.background = '#10B981';
    } else {
      btn.disabled = false;
      btn.textContent = "Tekrar Dene (Magpie'ya Kur)";
      btn.title = String(msg || '');
    }
  };

  function syncStoreState() {
    if (!isWebStore()) return;
    const extId = extractExtId(location.href);
    const title = extId ? getExtTitle() : '';
    currentExtId = extId;
    ensureInstallPill(extId, title);
    const key = (extId || '') + '|' + title + '|' + location.href;
    if (key !== lastKey) {
      lastKey = key;
      postToMagpie({
        type: 'webstore-detect',
        extensionId: extId,
        url: location.href,
        title: title
      });
    }
  }

  if (isWebStore()) {
    const origPush = history.pushState;
    history.pushState = function() {
      const r = origPush.apply(this, arguments);
      setTimeout(syncStoreState, 150);
      return r;
    };
    const origReplace = history.replaceState;
    history.replaceState = function() {
      const r = origReplace.apply(this, arguments);
      setTimeout(syncStoreState, 150);
      return r;
    };
    window.addEventListener('popstate', () => setTimeout(syncStoreState, 150));
    window.addEventListener('DOMContentLoaded', () => setTimeout(syncStoreState, 250));
    setInterval(syncStoreState, 1200);

    document.addEventListener('click', function(e) {
      if (!currentExtId) return;
      const btn = e.target && e.target.closest ? e.target.closest('button') : null;
      if (!btn || btn.id === 'magpie-webstore-install-btn') return;
      const txt = (btn.textContent || '').trim().toLowerCase();
      if (txt.includes('chrome') && (txt.includes('ekle') || txt.includes('add') || txt.includes('hinzufügen') || txt.includes('ajouter') || txt.includes('añadir'))) {
        e.preventDefault();
        e.stopPropagation();
        const vBtn = document.getElementById('magpie-webstore-install-btn');
        if (vBtn) vBtn.click();
        else postToMagpie({ type: 'webstore-install', extensionId: currentExtId, title: getExtTitle() });
      }
    }, true);
  }
})();"#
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
            "window.__MAGPIE_DISPATCH_HOST_EVENT__?.({}, {});",
            serde_json::to_string(channel).unwrap_or_else(|_| "\"ui\"".to_string()),
            serialized
        );
        let _ = ui_webview.evaluate_script(&js);
    }
}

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
    }

    let _ = content_webview.set_bounds(to_wry_rect(x, y, width, height));
}

#[allow(clippy::too_many_arguments)]
fn create_tab_webview(
    tab_id: String,
    web_context: &mut WebContext,
    #[cfg(target_os = "linux")] content_container: &gtk::Fixed,
    #[cfg(not(target_os = "linux"))] window: &Window,
    initial_rect: ViewportRect,
    chrome_ua: &str,
    adblock_init_script: &str,
    media_init_script: &str,
    stealth_init_script: &str,
    nav_privacy: Rc<RefCell<PrivacyEngine>>,
    event_proxy: EventLoopProxy<AppUserEvent>,
) -> Result<WebView, String> {
    let ipc_proxy = event_proxy.clone();
    let ipc_tab_id = tab_id.clone();
    let load_proxy = event_proxy.clone();
    let load_tab_id = tab_id;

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
        .with_initialization_script(chrome_webstore_bridge_script())
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(AppUserEvent::ContentTabIpc {
                tab_id: ipc_tab_id.clone(),
                raw: req.body().to_string(),
            });
        })
        .with_on_page_load_handler(move |event, url| {
            if matches!(event, PageLoadEvent::Started | PageLoadEvent::Finished)
                && is_external_web_url(&url)
            {
                let _ = load_proxy.send_event(AppUserEvent::InjectExtensions {
                    tab_id: load_tab_id.clone(),
                    url,
                });
            }
        })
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
                view.webview().set_size_request(1, 1);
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
    #[cfg(target_os = "linux")]
    {
        gtk::glib::set_prgname(Some("magpie-browser"));
        gtk::glib::set_application_name("Magpie Browser");
    }

    let event_loop = EventLoopBuilder::<AppUserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let primary_wa = event_loop.primary_monitor().map(|m| {
        let sf = m.scale_factor();
        let pos = m.position().to_logical::<f64>(sf);
        let sz = m.size().to_logical::<f64>(sf);
        DisplayRect {
            x: pos.x.round() as i32,
            y: pos.y.round() as i32,
            width: sz.width.round() as i32,
            height: sz.height.round() as i32,
        }
    });
    let (raw_ws, is_first_launch) = WindowState::load_or_first_launch(primary_wa);
    let mut persisted_ws = raw_ws.clamp_to_work_area(primary_wa);
    if is_first_launch {
        let _ = persisted_ws.save_atomic();
    }

    let mut builder = WindowBuilder::new()
        .with_title("Magpie Browser")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(
            persisted_ws.width as f64,
            persisted_ws.height as f64,
        ))
        .with_min_inner_size(LogicalSize::new(
            MIN_WINDOW_WIDTH as f64,
            MIN_WINDOW_HEIGHT as f64,
        ))
        .with_maximized(persisted_ws.maximized);
    if let (Some(x), Some(y)) = (persisted_ws.x, persisted_ws.y) {
        builder = builder.with_position(LogicalPosition::new(x as f64, y as f64));
    }

    let window = builder
        .build(&event_loop)
        .map_err(|e| format!("Failed to create frameless OS window: {e}"))?;
    let window_booted_at = Instant::now();

    let user_data_dir: PathBuf = resolve_user_data_dir().join("WebViewProfile");
    let _ = std::fs::create_dir_all(&user_data_dir);
    let mut content_web_context = WebContext::new(Some(user_data_dir));

    let ui_data_dir: PathBuf = resolve_user_data_dir().join("UiProfile");
    let _ = std::fs::create_dir_all(&ui_data_dir);
    let mut ui_web_context = WebContext::new(Some(ui_data_dir));

    let chrome_ua = build_clean_chrome_user_agent();
    let adblock_init_script = content_webview_adblock_script();
    let media_init_script = magpie_media_engine_script().to_string();
    let stealth_init_script = google_oauth_stealth_script();
    let ui_ipc_script = build_ui_ipc_bridge_script(&default_browser::system_locale());

    let nav_privacy = Rc::new(RefCell::new(PrivacyEngine::new()));

    let ipc_proxy = proxy.clone();
    let ui_builder = WebViewBuilder::with_web_context(&mut ui_web_context)
        .with_url(&embedded_url)
        .with_initialization_script(&ui_ipc_script)
        .with_devtools(true)
        .with_background_color((11, 12, 16, 255))
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(AppUserEvent::Ipc(req.body().to_string()));
        });

    let initial_rect = ViewportRect {
        x: 246.0,
        y: 88.0,
        width: 1106.0,
        height: 764.0,
    };

    #[cfg(target_os = "linux")]
    let (ui_webview, content_container) = {
        let vbox = window
            .default_vbox()
            .ok_or_else(|| "GTK default_vbox unavailable on Linux window".to_string())?;

        let overlay = gtk::Overlay::new();
        let ui_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let content_fixed = gtk::Fixed::new();
        ui_box.set_size_request(1, 1);
        content_fixed.set_size_request(1, 1);

        overlay.add(&ui_box);
        overlay.add_overlay(&content_fixed);
        overlay.set_overlay_pass_through(&content_fixed, true);
        vbox.pack_start(&overlay, true, true, 0);

        let ui_wv = ui_builder
            .build_gtk(&ui_box)
            .map_err(|e| format!("Failed to build UI WebView on GTK: {e}"))?;
        let ui_widget = ui_wv.webview();
        ui_widget.set_size_request(1, 1);
        ui_widget.set_hexpand(true);
        ui_widget.set_vexpand(true);

        overlay.show_all();
        content_fixed.hide();
        (ui_wv, content_fixed)
    };

    #[cfg(not(target_os = "linux"))]
    let ui_webview = ui_builder
        .build(&window)
        .map_err(|e| format!("Failed to build UI WebView: {e}"))?;

    println!("  • Frameless Multi-Tab Window mapped (UI: {embedded_url})");

    // Background GitHub Auto-Updater polling: on launch + every 10 minutes (600s)
    {
        let update_proxy = proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(1200));
            loop {
                let status = magpie_updater::check_for_updates(env!("CARGO_PKG_VERSION"));
                let _ = update_proxy.send_event(AppUserEvent::HostEvent {
                    channel: "ui",
                    payload: json!({
                        "type": "update-status",
                        "status": status
                    }),
                });
                std::thread::sleep(std::time::Duration::from_secs(600));
            }
        });
    }

    let mut current_viewport = initial_rect;
    let mut tab_views: HashMap<String, WebView> = HashMap::new();
    let mut tab_urls: HashMap<String, String> = HashMap::new();
    let mut active_tab_id = String::from("tab-welcome");
    let mut overlay_focused = false;
    let ignore_zero_origin = is_wayland_session();

    let capture_window_state = move |win: &Window, ws: &mut WindowState, force_save: bool| {
        let ready = window_booted_at.elapsed().as_millis() >= 500;
        if ready {
            let scale = win.scale_factor();
            let sz = win.inner_size().to_logical::<f64>(scale);
            let pos = win
                .outer_position()
                .ok()
                .map(|p| p.to_logical::<f64>(scale));
            let bounds = DisplayRect {
                x: pos.map(|p| p.x.round() as i32).unwrap_or(0),
                y: pos.map(|p| p.y.round() as i32).unwrap_or(0),
                width: sz.width.round() as i32,
                height: sz.height.round() as i32,
            };
            let changed = ws.update_from_window(
                bounds,
                win.is_maximized(),
                win.is_minimized(),
                win.fullscreen().is_some(),
                ignore_zero_origin,
            );
            if force_save || changed {
                let _ = ws.save_atomic();
            }
        } else if force_save {
            let _ = ws.save_atomic();
        }
    };

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        let _keep_ui_alive = &ui_webview;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                capture_window_state(&window, &mut persisted_ws, true);
                runtime.persist_open_session();
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(AppUserEvent::HostEvent { channel, payload }) => {
                emit_host_event(&ui_webview, channel, &payload);
            }
            Event::UserEvent(AppUserEvent::InjectExtensions { tab_id, url }) => {
                let p = proxy.clone();
                std::thread::spawn(move || {
                    let bundle = magpie_extensions::build_content_scripts_bundle_for_url(&url);
                    if !bundle.is_empty() {
                        let _ = p.send_event(AppUserEvent::EvalTabScript {
                            tab_id,
                            script: bundle,
                        });
                    }
                });
            }
            Event::UserEvent(AppUserEvent::EvalTabScript { tab_id, script }) => {
                if let Some(view) = tab_views.get(&tab_id) {
                    let _ = view.evaluate_script(&script);
                }
            }
            Event::UserEvent(AppUserEvent::WebStoreInstallFeedback {
                tab_id,
                ok,
                message,
            }) => {
                if let Some(view) = tab_views.get(&tab_id) {
                    let msg_json = serde_json::to_string(&message).unwrap_or_else(|_| "\"\"".to_string());
                    let js = format!("window.__MAGPIE_WEBSTORE_RESULT__?.({ok}, {msg_json});");
                    let _ = view.evaluate_script(&js);
                }
            }
            Event::UserEvent(AppUserEvent::ContentTabIpc { tab_id, raw }) => {
                if let Ok(msg) = serde_json::from_str::<Value>(&raw) {
                    let kind = msg.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    match kind {
                        "webstore-detect" => {
                            emit_host_event(
                                &ui_webview,
                                "webstore",
                                &json!({
                                    "tabId": tab_id,
                                    "extensionId": msg.get("extensionId").cloned().unwrap_or(Value::Null),
                                    "url": msg.get("url").and_then(|v| v.as_str()).unwrap_or(""),
                                    "title": msg.get("title").and_then(|v| v.as_str()).unwrap_or("")
                                }),
                            );
                        }
                        "webstore-install" => {
                            if let Some(ext_id) = msg.get("extensionId").and_then(|v| v.as_str()) {
                                let ext_id = ext_id.to_string();
                                let rt = runtime.clone();
                                let p = proxy.clone();
                                let tid = tab_id.clone();
                                std::thread::spawn(move || {
                                    let res = magpie_extensions::install_crx(&ext_id);
                                    if let Ok(val) = rt.dispatch(IpcCommand::Extension(ExtensionCommand::List)) {
                                        let exts = val.get("extensions").cloned().unwrap_or(json!([]));
                                        let _ = p.send_event(AppUserEvent::HostEvent {
                                            channel: "ui",
                                            payload: json!({
                                                "type": "extensions-updated",
                                                "extensions": exts
                                            }),
                                        });
                                    }
                                    match res {
                                        Ok(info) => {
                                            let _ = p.send_event(AppUserEvent::WebStoreInstallFeedback {
                                                tab_id: tid,
                                                ok: true,
                                                message: format!("{} v{}", info.name, info.version),
                                            });
                                        }
                                        Err(err) => {
                                            let _ = p.send_event(AppUserEvent::WebStoreInstallFeedback {
                                                tab_id: tid,
                                                ok: false,
                                                message: err,
                                            });
                                        }
                                    }
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(new_size),
                ..
            } => {
                let scale = window.scale_factor();
                let logical = new_size.to_logical::<f64>(scale);
                #[cfg(not(target_os = "linux"))]
                let _ = ui_webview.set_bounds(to_wry_rect(0.0, 0.0, logical.width, logical.height));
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
                capture_window_state(&window, &mut persisted_ws, false);
            }
            Event::WindowEvent {
                event: WindowEvent::Moved(_),
                ..
            } => {
                capture_window_state(&window, &mut persisted_ws, false);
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
                #[cfg(not(target_os = "linux"))]
                let _ = ui_webview.set_bounds(to_wry_rect(0.0, 0.0, logical.width, logical.height));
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
                            let next_max = !window.is_maximized();
                            if next_max {
                                capture_window_state(&window, &mut persisted_ws, false);
                            }
                            window.set_maximized(next_max);
                            persisted_ws.maximized = next_max;
                            let _ = persisted_ws.save_atomic();
                        }
                        IpcCommand::Window(WindowCommand::Close) => {
                            capture_window_state(&window, &mut persisted_ws, true);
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
                                        id.clone(),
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
                                        tab_id.clone(),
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
                                        tab_id.clone(),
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
                            SettingsCommand::GetNotificationPermissions
                            | SettingsCommand::SetNotificationPermission { .. }
                            | SettingsCommand::RemoveNotificationPermission { .. } => {
                                let rt = runtime.clone();
                                let p = proxy.clone();
                                let cmd_clone = cmd.clone();
                                std::thread::spawn(move || {
                                    if let Ok(val) = rt.dispatch(cmd_clone) {
                                        let sites = val.get("sites").cloned().unwrap_or(json!([]));
                                        let _ = p.send_event(AppUserEvent::HostEvent {
                                            channel: "ui",
                                            payload: json!({
                                                "type": "notification-permissions-data",
                                                "sites": sites
                                            }),
                                        });
                                    }
                                });
                                return;
                            }
                            SettingsCommand::CheckUpdates => {
                                let p = proxy.clone();
                                std::thread::spawn(move || {
                                    let status =
                                        magpie_updater::check_for_updates_force(env!("CARGO_PKG_VERSION"), true);
                                    let _ = p.send_event(AppUserEvent::HostEvent {
                                        channel: "ui",
                                        payload: json!({
                                            "type": "update-status",
                                            "status": status
                                        }),
                                    });
                                });
                                return;
                            }
                            SettingsCommand::InstallUpdate {
                                download_url,
                                asset_name,
                            } => {
                                let p = proxy.clone();
                                let dl_url = download_url.clone();
                                let name = asset_name.clone();
                                std::thread::spawn(move || {
                                    let kind = magpie_updater::detect_install_kind();
                                    let res = magpie_updater::download_and_install_update(
                                        &dl_url, &name, kind,
                                    );
                                    let _ = p.send_event(AppUserEvent::HostEvent {
                                        channel: "ui",
                                        payload: match res {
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
                                    });
                                });
                                return;
                            }
                            SettingsCommand::InspectSiteSsl { url } => {
                                let p = proxy.clone();
                                let target_url = url.clone();
                                std::thread::spawn(move || {
                                    let cert = magpie_cef::inspect_site_ssl(&target_url);
                                    let _ = p.send_event(AppUserEvent::HostEvent {
                                        channel: "ui",
                                        payload: json!({
                                            "type": "site-ssl-info",
                                            "cert": cert
                                        }),
                                    });
                                });
                                return;
                            }
                            SettingsCommand::ExportBackup { .. }
                            | SettingsCommand::ImportBackup { .. } => {
                                let rt = runtime.clone();
                                let p = proxy.clone();
                                let cmd_clone = cmd.clone();
                                std::thread::spawn(move || {
                                    let res = rt.dispatch(cmd_clone);
                                    let _ = p.send_event(AppUserEvent::HostEvent {
                                        channel: "ui",
                                        payload: match res {
                                            Ok(val) => json!({
                                                "type": "backup-result",
                                                "ok": val.get("ok").and_then(|v| v.as_bool()).unwrap_or(true),
                                                "data": val
                                            }),
                                            Err(err) => json!({
                                                "type": "backup-result",
                                                "ok": false,
                                                "error": err
                                            }),
                                        },
                                    });
                                });
                                return;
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
                        IpcCommand::Extension(ext_cmd) => match ext_cmd {
                            ExtensionCommand::List
                            | ExtensionCommand::LoadUnpacked
                            | ExtensionCommand::Remove { .. } => {
                                let rt = runtime.clone();
                                let p = proxy.clone();
                                let cmd_clone = cmd.clone();
                                std::thread::spawn(move || {
                                    let _ = rt.dispatch(cmd_clone);
                                    if let Ok(val) =
                                        rt.dispatch(IpcCommand::Extension(ExtensionCommand::List))
                                    {
                                        let exts =
                                            val.get("extensions").cloned().unwrap_or(json!([]));
                                        let _ = p.send_event(AppUserEvent::HostEvent {
                                            channel: "ui",
                                            payload: json!({
                                                "type": "extensions-updated",
                                                "extensions": exts
                                            }),
                                        });
                                    }
                                });
                                return;
                            }
                            ExtensionCommand::OpenPopup { extension_id } => {
                                let rt = runtime.clone();
                                let p = proxy.clone();
                                let id = extension_id.clone();
                                std::thread::spawn(move || {
                                    if let Ok(val) = rt.dispatch(IpcCommand::Extension(
                                        ExtensionCommand::OpenPopup {
                                            extension_id: id.clone(),
                                        },
                                    )) {
                                        if let Some(url) =
                                            val.get("popupUrl").and_then(|v| v.as_str())
                                        {
                                            let _ = p.send_event(AppUserEvent::HostEvent {
                                                channel: "ui",
                                                payload: json!({
                                                    "type": "extension-popup-open",
                                                    "extensionId": id,
                                                    "popupUrl": url
                                                }),
                                            });
                                        }
                                    }
                                });
                                return;
                            }
                            _ => {}
                        },
                        IpcCommand::Device(dev_cmd) => match dev_cmd {
                            DeviceCommand::Scan { kind } => {
                                let p = proxy.clone();
                                let k = kind.clone();
                                std::thread::spawn(move || {
                                    let devices = magpie_cef::scan_hardware_devices(&k);
                                    let _ = p.send_event(AppUserEvent::HostEvent {
                                        channel: "ui",
                                        payload: json!({
                                            "type": "hardware-devices-data",
                                            "devices": devices
                                        }),
                                    });
                                });
                                return;
                            }
                            _ => {}
                        },
                        IpcCommand::Media(media_cmd) => {
                            let target_view = match media_cmd {
                                MediaCommand::SetVolumeBoost { tab_id, .. }
                                | MediaCommand::SetEqualizer { tab_id, .. }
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
                                            "window.__MAGPIE_MEDIA__?.setVolume({}, {})",
                                            gain_percent, bass_boost
                                        );
                                        let _ = view.evaluate_script(&js);
                                    }
                                    MediaCommand::SetEqualizer { bands, .. } => {
                                        let js = format!(
                                            "window.__MAGPIE_MEDIA__?.setEqualizer([{},{},{},{},{}])",
                                            bands[0].clamp(-12, 12),
                                            bands[1].clamp(-12, 12),
                                            bands[2].clamp(-12, 12),
                                            bands[3].clamp(-12, 12),
                                            bands[4].clamp(-12, 12),
                                        );
                                        let _ = view.evaluate_script(&js);
                                    }
                                    MediaCommand::SetMuted { muted, .. } => {
                                        let js =
                                            format!("window.__MAGPIE_MEDIA__?.setMuted({})", muted);
                                        let _ = view.evaluate_script(&js);
                                    }
                                    MediaCommand::SetAudioOnly { enabled, .. } => {
                                        let js = format!(
                                            "window.__MAGPIE_MEDIA__?.setAudioOnly({})",
                                            enabled
                                        );
                                        let _ = view.evaluate_script(&js);
                                    }
                                    MediaCommand::TogglePip { .. } => {
                                        let _ = view
                                            .evaluate_script("window.__MAGPIE_MEDIA__?.togglePiP()");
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

                    runtime.dispatch_async(cmd);
                }
            }
            _ => {}
        }
    });
}

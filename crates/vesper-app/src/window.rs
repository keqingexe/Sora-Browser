//! Native Frameless OS Window (`tao`) + Dual-Layer Native WebView (`wry`)
//!
//! Renders:
//! 1. Base Layer: VesperBrowser React UI (`http://127.0.0.1:<port>`) filling the frameless window
//! 2. Content Layer: Persistent WebView positioned at exact `WebViewport` bounds (`ResizeViewport`)
//!    with proper GTK3 `Fixed::move_` + `set_size_request` HiDPI scaling and real `adblock-rust`
//!    navigation & resource blocking.

use crate::media::{transport_action_js, vesper_media_engine_script};
use crate::runtime::RuntimeHandle;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Window, WindowBuilder};
use vesper_ipc::{IpcCommand, MediaCommand, TabCommand, ViewportRect, WindowCommand};
use vesper_privacy::{content_webview_adblock_script, PrivacyEngine};
use vesper_storage::resolve_user_data_dir;
use wry::{Rect, WebContext, WebView, WebViewBuilder};

#[cfg(target_os = "linux")]
use gtk::prelude::*;
#[cfg(target_os = "linux")]
use tao::platform::unix::WindowExtUnix;
#[cfg(target_os = "linux")]
use wry::{WebViewBuilderExtUnix, WebViewExtUnix};

const IPC_BRIDGE_INIT_SCRIPT: &str = r#"
window.__VESPER_IPC__ = {
  postMessage: function(payload) {
    if (window.ipc && typeof window.ipc.postMessage === 'function') {
      window.ipc.postMessage(payload);
    }
  }
};
"#;

#[derive(Debug)]
enum AppUserEvent {
    Ipc(String),
}

fn to_wry_rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(width.max(1.0), height.max(1.0)).into(),
    }
}

/// Applies exact logical pixel bounds to the Content WebView, fixing GTK3 `gtk::Fixed`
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

    // Fill 100% of the remaining viewport width/height up to window logical edges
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

pub fn run_frameless_window(
    runtime: RuntimeHandle,
    embedded_url: String,
) -> Result<(), String> {
    let event_loop = EventLoopBuilder::<AppUserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("VesperBrowser")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(1360.0, 860.0))
        .with_min_inner_size(LogicalSize::new(900.0, 600.0))
        .build(&event_loop)
        .map_err(|e| format!("Failed to create frameless OS window: {e}"))?;

    let user_data_dir: PathBuf = resolve_user_data_dir().join("WebViewProfile");
    let _ = std::fs::create_dir_all(&user_data_dir);
    let mut content_web_context = WebContext::new(Some(user_data_dir));

    // Local `adblock-rust` engine wired directly into the Content WebView navigation handler
    let nav_privacy = Rc::new(RefCell::new(PrivacyEngine::new()));
    let nav_privacy_for_cb = Rc::clone(&nav_privacy);

    let ipc_proxy = proxy.clone();
    let ui_builder = WebViewBuilder::new()
        .with_url(&embedded_url)
        .with_initialization_script(IPC_BRIDGE_INIT_SCRIPT)
        .with_devtools(true)
        .with_background_color((17, 15, 14, 255))
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(AppUserEvent::Ipc(req.body().to_string()));
        });

    let initial_rect = ViewportRect {
        x: 0.0,
        y: 100.0,
        width: 1360.0,
        height: 760.0,
    };

    let adblock_init_script = content_webview_adblock_script();
    let media_init_script = vesper_media_engine_script();
    let content_builder = WebViewBuilder::with_web_context(&mut content_web_context)
        .with_url("about:blank")
        .with_bounds(to_wry_rect(
            initial_rect.x,
            initial_rect.y,
            initial_rect.width,
            initial_rect.height,
        ))
        .with_visible(false)
        .with_devtools(true)
        .with_autoplay(true)
        .with_initialization_script(&adblock_init_script)
        .with_initialization_script(media_init_script)
        .with_navigation_handler(move |target_url| {
            let mut engine = nav_privacy_for_cb.borrow_mut();
            let decision = engine.inspect_request("active", &target_url, &target_url, "document");
            !decision.should_block
        })
        .with_background_color((17, 15, 14, 255));

    #[cfg(target_os = "linux")]
    let (ui_webview, content_webview, content_container) = {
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
        let content_wv = content_builder
            .build_gtk(&content_fixed)
            .map_err(|e| format!("Failed to build Content WebView on GTK: {e}"))?;

        overlay.show_all();
        content_fixed.hide();
        (ui_wv, content_wv, content_fixed)
    };

    #[cfg(not(target_os = "linux"))]
    let (ui_webview, content_webview) = {
        let ui_wv = ui_builder
            .build(&window)
            .map_err(|e| format!("Failed to build UI WebView: {e}"))?;
        let content_wv = content_builder
            .build_as_child(&window)
            .map_err(|e| format!("Failed to build Content WebView: {e}"))?;
        (ui_wv, content_wv)
    };

    println!("  • Frameless Native WebView Window mapped (UI: {embedded_url})");

    let mut current_viewport = initial_rect;
    let mut active_external_url: Option<String> = None;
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
                apply_content_bounds(
                    &content_webview,
                    #[cfg(target_os = "linux")]
                    &content_container,
                    current_viewport,
                    &window,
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
                apply_content_bounds(
                    &content_webview,
                    #[cfg(target_os = "linux")]
                    &content_container,
                    current_viewport,
                    &window,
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
                                apply_content_bounds(
                                    &content_webview,
                                    #[cfg(target_os = "linux")]
                                    &content_container,
                                    current_viewport,
                                    &window,
                                );
                            }
                        }
                        IpcCommand::Window(WindowCommand::SetOverlayFocus { focused }) => {
                            overlay_focused = *focused;
                            let should_show = active_external_url.is_some() && !overlay_focused;
                            if should_show {
                                apply_content_bounds(
                                    &content_webview,
                                    #[cfg(target_os = "linux")]
                                    &content_container,
                                    current_viewport,
                                    &window,
                                );
                            }
                            let _ = content_webview.set_visible(should_show);
                            #[cfg(target_os = "linux")]
                            {
                                if should_show {
                                    content_container.show();
                                } else {
                                    content_container.hide();
                                }
                            }
                        }
                        IpcCommand::Shield(vesper_ipc::ShieldCommand::SetEnabled { enabled }) => {
                            nav_privacy.borrow_mut().set_enabled(*enabled);
                        }
                        IpcCommand::Tab(TabCommand::Navigate { url, .. }) => {
                            if url.starts_with("http://") || url.starts_with("https://") {
                                let final_url = {
                                    let engine = nav_privacy.borrow();
                                    engine
                                        .maybe_upgrade_https(url)
                                        .unwrap_or_else(|| url.clone())
                                };
                                active_external_url = Some(final_url.clone());
                                apply_content_bounds(
                                    &content_webview,
                                    #[cfg(target_os = "linux")]
                                    &content_container,
                                    current_viewport,
                                    &window,
                                );
                                let _ = content_webview.load_url(&final_url);
                                let should_show = !overlay_focused;
                                let _ = content_webview.set_visible(should_show);
                                #[cfg(target_os = "linux")]
                                {
                                    if should_show {
                                        content_container.show();
                                    } else {
                                        content_container.hide();
                                    }
                                }
                            } else {
                                active_external_url = None;
                                let _ = content_webview.set_visible(false);
                                #[cfg(target_os = "linux")]
                                content_container.hide();
                            }
                        }
                        IpcCommand::Tab(TabCommand::Create { url, activate }) if *activate => {
                            if url.starts_with("http://") || url.starts_with("https://") {
                                active_external_url = Some(url.clone());
                                apply_content_bounds(
                                    &content_webview,
                                    #[cfg(target_os = "linux")]
                                    &content_container,
                                    current_viewport,
                                    &window,
                                );
                                let _ = content_webview.load_url(url);
                                let should_show = !overlay_focused;
                                let _ = content_webview.set_visible(should_show);
                                #[cfg(target_os = "linux")]
                                {
                                    if should_show {
                                        content_container.show();
                                    } else {
                                        content_container.hide();
                                    }
                                }
                            } else {
                                active_external_url = None;
                                let _ = content_webview.set_visible(false);
                                #[cfg(target_os = "linux")]
                                content_container.hide();
                            }
                        }
                        IpcCommand::Tab(TabCommand::Reload { .. }) => {
                            if active_external_url.is_some() {
                                let _ = content_webview.evaluate_script("window.location.reload()");
                            }
                        }
                        IpcCommand::Tab(TabCommand::OpenDevTools { .. }) => {
                            if active_external_url.is_some() {
                                content_webview.open_devtools();
                            } else {
                                ui_webview.open_devtools();
                            }
                        }
                        IpcCommand::Tab(TabCommand::Print { .. }) => {
                            if active_external_url.is_some() {
                                let _ = content_webview.print();
                            } else {
                                let _ = ui_webview.print();
                            }
                        }
                        IpcCommand::Media(media_cmd) => match media_cmd {
                            MediaCommand::SetVolumeBoost {
                                gain_percent,
                                bass_boost,
                                ..
                            } => {
                                let js = format!(
                                    "window.__VESPER_MEDIA__?.setVolume({}, {})",
                                    gain_percent, bass_boost
                                );
                                let _ = content_webview.evaluate_script(&js);
                            }
                            MediaCommand::SetMuted { muted, .. } => {
                                let js = format!("window.__VESPER_MEDIA__?.setMuted({})", muted);
                                let _ = content_webview.evaluate_script(&js);
                            }
                            MediaCommand::SetAudioOnly { enabled, .. } => {
                                let js =
                                    format!("window.__VESPER_MEDIA__?.setAudioOnly({})", enabled);
                                let _ = content_webview.evaluate_script(&js);
                            }
                            MediaCommand::TogglePip { .. } => {
                                let _ = content_webview
                                    .evaluate_script("window.__VESPER_MEDIA__?.togglePiP()");
                            }
                            MediaCommand::Transport { control, .. } => {
                                let _ =
                                    content_webview.evaluate_script(transport_action_js(*control));
                            }
                            _ => {}
                        },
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

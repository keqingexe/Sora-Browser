//! Embedded Asset & Local IPC Bridge Server for Sora Browser
//!
//! Serves `rust-embed` UI bundles on `127.0.0.1` with zero external dev server
//! and exposes `/api/ipc` for live JSON-RPC communication between React UI and Rust/CEF Core.

use crate::assets::{mime_type_for, EmbeddedUiAssets};
use crate::default_browser;
use crate::runtime::RuntimeHandle;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use sora_ipc::IpcCommand;

pub type IpcHook = Arc<dyn Fn(IpcCommand) + Send + Sync>;

pub fn spawn_embedded_server(runtime: RuntimeHandle) -> Result<u16, String> {
    spawn_embedded_server_with_hook(runtime, None, false)
}

pub fn spawn_embedded_server_with_hook(
    runtime: RuntimeHandle,
    ipc_hook: Option<IpcHook>,
    inject_cef_bridge: bool,
) -> Result<u16, String> {
    // Use a fixed localhost port so WebView localStorage (theme, language, settings,
    // bookmarks, history) persists on the exact same origin across restarts.
    let listener = (47921..=47930)
        .find_map(|port| TcpListener::bind(("127.0.0.1", port)).ok())
        .or_else(|| TcpListener::bind("127.0.0.1:0").ok())
        .ok_or_else(|| "Failed to bind local embedded server".to_string())?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Failed to inspect local server port: {e}"))?
        .port();

    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let rt = runtime.clone();
            let hook = ipc_hook.clone();
            thread::spawn(move || handle_connection(stream, rt, hook, inject_cef_bridge));
        }
    });

    Ok(port)
}

pub fn ipc_session_token() -> &'static str {
    static TOKEN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TOKEN.get_or_init(|| {
        let mut bytes = [0u8; 32];
        let mut filled = false;
        #[cfg(unix)]
        if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
            use std::io::Read as _;
            if f.read_exact(&mut bytes).is_ok() {
                filled = true;
            }
        }
        if !filled {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let pid = std::process::id() as u128;
            let mut state = nanos ^ (pid.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            for b in &mut bytes {
                state ^= state >> 30;
                state = state.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                state ^= state >> 27;
                *b = (state & 0xFF) as u8;
            }
        }
        let mut hex = String::with_capacity(64);
        for b in bytes {
            hex.push_str(&format!("{b:02x}"));
        }
        hex
    })
}

fn has_valid_ipc_token(request: &str) -> bool {
    let expected = ipc_session_token().as_bytes();
    let header_block = request.split("\r\n\r\n").next().unwrap_or("");
    for line in header_block.lines().skip(1) {
        if let Some((name, val)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("x-sora-token") {
                let got = val.trim().as_bytes();
                if got.len() == expected.len() {
                    let mut diff = 0u8;
                    for (a, b) in got.iter().zip(expected.iter()) {
                        diff |= a ^ b;
                    }
                    return diff == 0;
                }
            }
        }
    }
    false
}

fn cef_ui_bridge_script(system_locale: &str) -> String {
    let escaped_locale = serde_json::to_string(system_locale).unwrap_or_else(|_| "\"en\"".to_string());
    let escaped_token = serde_json::to_string(ipc_session_token()).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"<script>(function(){{
  const SORA_TOKEN = {escaped_token};
  window.__SORA_IPC_TOKEN__ = SORA_TOKEN;
  if (window.__SORA_IPC__) return;
  const uiListeners = new Set();
  const downloadListeners = new Set();
  const historyListeners = new Set();
  const webstoreListeners = new Set();
  window.__SORA_DISPATCH_HOST_EVENT__ = function(channel, payload) {{
    const set = channel === 'downloads' ? downloadListeners
      : channel === 'history' ? historyListeners
      : channel === 'webstore' ? webstoreListeners
      : uiListeners;
    set.forEach(function(fn) {{ try {{ fn(payload); }} catch (_) {{}} }});
  }};
  const postIpc = function(payload) {{
    const body = typeof payload === 'string' ? payload : JSON.stringify(payload);
    fetch('/api/ipc', {{
      method: 'POST',
      headers: {{ 'Content-Type': 'application/json', 'X-Sora-Token': SORA_TOKEN }},
      body: body
    }}).catch(function(){{}});
  }};
  window.__SORA_IPC__ = {{
    usesExternalPopovers: true,
    postMessage: postIpc,
    onUiEvent: function(fn) {{ uiListeners.add(fn); return function() {{ uiListeners.delete(fn); }}; }},
    onDownloadsUpdated: function(fn) {{ downloadListeners.add(fn); return function() {{ downloadListeners.delete(fn); }}; }},
    onHistoryVisit: function(fn) {{ historyListeners.add(fn); return function() {{ historyListeners.delete(fn); }}; }},
    onWebStoreDetected: function(fn) {{ webstoreListeners.add(fn); return function() {{ webstoreListeners.delete(fn); }}; }},
    installCrxExtension: async function(input) {{
      try {{
        const res = await fetch('/api/ipc', {{
          method: 'POST',
          headers: {{ 'Content-Type': 'application/json', 'X-Sora-Token': SORA_TOKEN }},
          body: JSON.stringify({{ domain: 'extension', payload: {{ action: 'installFromStore', store_id: String(input || ''), name: String(input || '') }} }})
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
          headers: {{ 'Content-Type': 'application/json', 'X-Sora-Token': SORA_TOKEN }},
          body: JSON.stringify({{ domain: 'extension', payload: {{ action: 'remove', extension_id: String(extensionId || '') }} }})
        }});
        const json = await res.json();
        return {{ ok: Boolean(json && json.ok) }};
      }} catch (err) {{
        return {{ ok: false, error: String(err && err.message || 'Kaldırma başarısız') }};
      }}
    }},
    getSystemLocale: function() {{ return {escaped_locale}; }},
    showItemInFolder: function(filePath) {{
      if (filePath) postIpc({{ domain: 'download', payload: {{ action: 'revealInFolder', download_id: String(filePath) }} }});
    }}
  }};
}})();</script>"#
    )
}

fn read_http_request(stream: &mut TcpStream) -> Option<String> {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(5)));
    let mut data: Vec<u8> = Vec::with_capacity(8192);
    let mut chunk = [0u8; 8192];
    let mut header_end: Option<usize> = None;
    let mut content_length: usize = 0;
    const MAX_REQ_BYTES: usize = 4 * 1024 * 1024;

    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                data.extend_from_slice(&chunk[..n]);
                if header_end.is_none() {
                    if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        let end = pos + 4;
                        header_end = Some(end);
                        let hdr = String::from_utf8_lossy(&data[..pos]);
                        for line in hdr.lines().skip(1) {
                            if let Some((k, v)) = line.split_once(':') {
                                if k.trim().eq_ignore_ascii_case("content-length") {
                                    content_length = v.trim().parse::<usize>().unwrap_or(0).min(MAX_REQ_BYTES);
                                }
                            }
                        }
                    }
                }
                if let Some(end) = header_end {
                    if data.len() >= end + content_length {
                        break;
                    }
                }
                if data.len() >= MAX_REQ_BYTES {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    if data.is_empty() {
        None
    } else {
        Some(String::from_utf8_lossy(&data).into_owned())
    }
}

fn send_forbidden(stream: &mut TcpStream, msg: &str) {
    let body = serde_json::json!({ "ok": false, "error": msg }).to_string();
    let header = format!(
        "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body.as_bytes());
}

fn is_ssrf_blocked_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or("");
    let auth = rest.split('/').next().unwrap_or("");
    let host = if let Some(b) = auth.strip_prefix('[') {
        b.split(']').next().unwrap_or("")
    } else {
        auth.split(':').next().unwrap_or("")
    };
    host.is_empty()
        || host == "localhost"
        || host == "::1"
        || host == "0.0.0.0"
        || host.ends_with(".local")
        || host.starts_with("127.")
        || host.starts_with("10.")
        || host.starts_with("169.254.")
        || host.starts_with("192.168.")
        || (host.starts_with("172.")
            && host
                .split('.')
                .nth(1)
                .and_then(|o| o.parse::<u8>().ok())
                .map(|o| (16..=31).contains(&o))
                .unwrap_or(false))
}

fn is_sensitive_local_path(p: &std::path::Path) -> bool {
    let s = p.to_string_lossy().to_ascii_lowercase();
    s.starts_with("/etc/")
        || s.starts_with("/proc/")
        || s.starts_with("/sys/")
        || s.starts_with("/dev/")
        || s.contains("/.ssh/")
        || s.contains("/.gnupg/")
        || s.ends_with("/.vault.key")
        || s.ends_with("/sora_data.db")
}

fn handle_connection(
    mut stream: TcpStream,
    runtime: RuntimeHandle,
    ipc_hook: Option<IpcHook>,
    inject_cef_bridge: bool,
) {
    let Some(request) = read_http_request(&mut stream) else {
        return;
    };
    let first_line = request.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let path = parts.next().unwrap_or("/");

    if method == "OPTIONS" {
        if path.starts_with("/api/hid/") {
            let resp = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Private-Network: true\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\n\r\n";
            let _ = stream.write_all(resp.as_bytes());
        } else {
            let resp = "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n";
            let _ = stream.write_all(resp.as_bytes());
        }
        return;
    }

    if method == "GET" && path == "/api/popover-state" {
        if !has_valid_ipc_token(&request) {
            send_forbidden(&mut stream, "Forbidden: missing or invalid X-Sora-Token");
            return;
        }
        #[cfg(feature = "cef-native")]
        let body = crate::cef_window::popover_state_json();
        #[cfg(not(feature = "cef-native"))]
        let body = "{}".to_string();
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body.as_bytes());
        return;
    }

    // Reliable startup/relaunch file & URL queue for React UI mount (`/api/pending-open`)
    if path == "/api/pending-open" {
        if !has_valid_ipc_token(&request) {
            send_forbidden(&mut stream, "Forbidden: missing or invalid X-Sora-Token");
            return;
        }
        #[cfg(feature = "cef-native")]
        let urls = crate::cef_window::drain_pending_open_urls();
        #[cfg(not(feature = "cef-native"))]
        let urls: Vec<String> = Vec::new();
        let body = serde_json::json!({ "urls": urls }).to_string();
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body.as_bytes());
        return;
    }

    // Native PDF Reader endpoints (`/api/pdf?src=...` and `/api/pdf/pick`)
    if path == "/api/pdf/pick" {
        if !has_valid_ipc_token(&request) {
            send_forbidden(&mut stream, "Forbidden: missing or invalid X-Sora-Token");
            return;
        }
        let picked = crate::default_browser::pick_open_file("PDF Dosyası Seç (.pdf)");
        let body = match picked {
            Some(p) => {
                let p_str = p.to_string_lossy().to_string();
                let url = if p_str.starts_with('/') {
                    format!("file://{p_str}")
                } else {
                    format!("file:///{}", p_str.replace('\\', "/"))
                };
                serde_json::json!({ "ok": true, "url": url, "path": p_str }).to_string()
            }
            None => serde_json::json!({ "ok": false }).to_string(),
        };
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body.as_bytes());
        return;
    }

    if path.starts_with("/api/pdf?") {
        if !has_valid_ipc_token(&request) {
            send_forbidden(&mut stream, "Forbidden: missing or invalid X-Sora-Token");
            return;
        }
        let query = path.split_once('?').map(|(_, q)| q).unwrap_or("");
        let mut raw_src = String::new();
        for pair in query.split('&') {
            if let Some(val) = pair.strip_prefix("src=") {
                raw_src = percent_decode_url(val);
                break;
            }
        }

        let raw_src_lower = raw_src.to_ascii_lowercase();
        let pdf_bytes: Result<Vec<u8>, String> = if raw_src_lower.starts_with("http://")
            || raw_src_lower.starts_with("https://")
        {
            if is_ssrf_blocked_url(&raw_src) {
                Err("Yerel/özel ağ adreslerine erişim engellendi.".to_string())
            } else {
                std::process::Command::new("curl")
                    .args([
                        "-fsSL",
                        "--max-time",
                        "25",
                        "-A",
                        "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/158.0.0.0 Safari/537.36",
                        "--",
                        &raw_src,
                    ])
                    .output()
                    .map_err(|e| format!("Belge indirilemedi: {e}"))
                    .and_then(|o| {
                        if o.status.success() {
                            Ok(o.stdout)
                        } else {
                            Err("Uzak belge sunucusu yanıt vermedi.".to_string())
                        }
                    })
            }
        } else {
            let stripped = if raw_src_lower.starts_with("file://") {
                raw_src[7..].to_string()
            } else {
                raw_src.clone()
            };
            #[cfg(target_os = "windows")]
            let stripped = stripped.strip_prefix('/').unwrap_or(&stripped).to_string();
            let decoded = percent_decode_url(&stripped);
            if let Some(resolved) = resolve_local_file_case_insensitive(&decoded)
                .or_else(|| resolve_local_file_case_insensitive(&stripped))
            {
                let canon = std::fs::canonicalize(&resolved).unwrap_or(resolved);
                if is_sensitive_local_path(&canon) {
                    Err("Güvenlik: hassas sistem dosyası okunamaz.".to_string())
                } else {
                    std::fs::read(&canon)
                        .map_err(|e| format!("Yerel belge okunamadı ({}): {e}", canon.display()))
                }
            } else {
                Err(format!("Dosya bulunamadı: {decoded}"))
            }
        };

        let clean_lower = raw_src_lower
            .split(['?', '#'])
            .next()
            .unwrap_or(&raw_src_lower);
        let content_type = if clean_lower.ends_with(".docx") {
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        } else if clean_lower.ends_with(".pdf") {
            "application/pdf"
        } else if clean_lower.ends_with(".json") {
            "application/json; charset=utf-8"
        } else if clean_lower.ends_with(".svg") {
            "image/svg+xml"
        } else if clean_lower.ends_with(".png") {
            "image/png"
        } else if clean_lower.ends_with(".jpg") || clean_lower.ends_with(".jpeg") {
            "image/jpeg"
        } else if clean_lower.ends_with(".webp") {
            "image/webp"
        } else if clean_lower.ends_with(".gif") {
            "image/gif"
        } else if clean_lower.ends_with(".mp4") {
            "video/mp4"
        } else if clean_lower.ends_with(".webm") {
            "video/webm"
        } else if clean_lower.ends_with(".mp3") {
            "audio/mpeg"
        } else if clean_lower.ends_with(".wav") {
            "audio/wav"
        } else if clean_lower.ends_with(".ogg") {
            "audio/ogg"
        } else {
            "text/plain; charset=utf-8"
        };

        match pdf_bytes {
            Ok(bytes) => {
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: sandbox\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
                    bytes.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&bytes);
            }
            Err(err) => {
                let body = serde_json::json!({ "error": err }).to_string();
                let header = format!(
                    "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(body.as_bytes());
            }
        }
        return;
    }

    // Native WebHID Bridge endpoints (`/api/hid/*`) for ATK Hub, VGN, Wooting, VIA, QMK, etc.
    if path.starts_with("/api/hid/") {
        let body = request.split("\r\n\r\n").nth(1).unwrap_or("").trim();
        let req_val: serde_json::Value = serde_json::from_str(body).unwrap_or(serde_json::json!({}));
        let device_id = req_val
            .get("deviceId")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let report_id = req_val
            .get("reportId")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u8;
        let data_bytes: Vec<u8> = req_val
            .get("data")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_u64().map(|n| n as u8))
                    .collect()
            })
            .unwrap_or_default();

        let response_json = match path {
            "/api/hid/devices" => serde_json::json!({
                "ok": true,
                "devices": crate::hid_bridge::list_hid_devices()
            })
            .to_string(),
            "/api/hid/open" => match crate::hid_bridge::open_device(device_id) {
                Ok(()) => serde_json::json!({ "ok": true }).to_string(),
                Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
            },
            "/api/hid/close" => match crate::hid_bridge::close_device(device_id) {
                Ok(()) => serde_json::json!({ "ok": true }).to_string(),
                Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
            },
            "/api/hid/send-report" => {
                match crate::hid_bridge::send_report(device_id, report_id, &data_bytes) {
                    Ok(()) => serde_json::json!({ "ok": true }).to_string(),
                    Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
                }
            }
            "/api/hid/send-feature" => {
                match crate::hid_bridge::send_feature_report(device_id, report_id, &data_bytes) {
                    Ok(()) => serde_json::json!({ "ok": true }).to_string(),
                    Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
                }
            }
            "/api/hid/recv-feature" => {
                match crate::hid_bridge::receive_feature_report(device_id, report_id) {
                    Ok(bytes) => serde_json::json!({ "ok": true, "data": bytes }).to_string(),
                    Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
                }
            }
            "/api/hid/poll" => serde_json::json!({
                "ok": true,
                "reports": crate::hid_bridge::poll_input_reports(device_id)
            })
            .to_string(),
            _ => serde_json::json!({ "ok": false, "error": "Unknown HID endpoint" }).to_string(),
        };

        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Private-Network: true\r\nContent-Length: {}\r\n\r\n",
            response_json.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(response_json.as_bytes());
        return;
    }

    if method == "POST" && path == "/api/ipc" {
        if !has_valid_ipc_token(&request) {
            let body = r#"{"ok":false,"error":"Forbidden: missing or invalid X-Sora-Token"}"#;
            let header = format!(
                "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(body.as_bytes());
            return;
        }
        let body = request.split("\r\n\r\n").nth(1).unwrap_or("").trim();
        let response_json = match serde_json::from_str::<IpcCommand>(body) {
            Ok(cmd) => {
                let is_post_dispatch = matches!(
                    cmd,
                    IpcCommand::Extension(_)
                        | IpcCommand::Settings(
                            sora_ipc::SettingsCommand::SetNotificationPermission { .. }
                                | sora_ipc::SettingsCommand::RemoveNotificationPermission { .. }
                        )
                );
                let cef_handled_exclusively = ipc_hook.is_some()
                    && matches!(
                        cmd,
                        IpcCommand::Settings(
                            sora_ipc::SettingsCommand::InstallUpdate { .. }
                                | sora_ipc::SettingsCommand::CheckUpdates
                                | sora_ipc::SettingsCommand::CheckDefaultBrowser
                                | sora_ipc::SettingsCommand::SetDefaultBrowser
                                | sora_ipc::SettingsCommand::TestNotification
                                | sora_ipc::SettingsCommand::InspectSiteSsl { .. }
                        ) | IpcCommand::Device(sora_ipc::DeviceCommand::Scan { .. })
                    );
                if !is_post_dispatch {
                    if let Some(ref hook) = ipc_hook {
                        hook(cmd.clone());
                    }
                }
                let res = if cef_handled_exclusively {
                    serde_json::json!({ "ok": true, "data": { "handledByCef": true } }).to_string()
                } else {
                    match runtime.dispatch(cmd.clone()) {
                        Ok(val) => serde_json::json!({ "ok": true, "data": val }).to_string(),
                        Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
                    }
                };
                if is_post_dispatch {
                    if let Some(ref hook) = ipc_hook {
                        hook(cmd);
                    }
                }
                res
            }
            Err(err) => {
                serde_json::json!({ "ok": false, "error": format!("Invalid IPC payload: {err}") })
                    .to_string()
            }
        };

        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
            response_json.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(response_json.as_bytes());
        return;
    }

    // Serve installed Chrome Extension files (`/ext/<ext_id>/<rel_path>`) for React popup overlays
    if let Some(rest) = path.strip_prefix("/ext/") {
        let mut segs = rest.splitn(2, '/');
        let ext_id = segs.next().unwrap_or("");
        let rel = segs
            .next()
            .unwrap_or("popup.html")
            .split('?')
            .next()
            .unwrap_or("popup.html")
            .trim_start_matches("./")
            .trim_start_matches('/');
        if !ext_id.is_empty()
            && ext_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            && !rel.contains("..")
            && !std::path::Path::new(rel).is_absolute()
        {
            let ext_root = sora_extensions::extensions_root_dir().join(ext_id);
            if let (Ok(canon_root), Ok(canon_target)) =
                (std::fs::canonicalize(&ext_root), std::fs::canonicalize(ext_root.join(rel)))
            {
                if canon_target.starts_with(&canon_root) {
                    if let Ok(mut bytes) = std::fs::read(&canon_target) {
                        let mime = mime_type_for(rel);
                        if rel.ends_with(".html") || rel.ends_with(".htm") {
                            let safe_shim = sora_extensions::chrome_extension_api_shim(ext_id)
                                .replace("</", "<\\/");
                            let shim = format!("<script>{safe_shim}</script>");
                            let mut html = String::from_utf8_lossy(&bytes).to_string();
                            let lower = html.to_ascii_lowercase();
                            if let Some(pos) = lower.find("<head") {
                                if let Some(end_rel) = lower[pos..].find('>') {
                                    html.insert_str(pos + end_rel + 1, &shim);
                                } else {
                                    html = format!("{shim}{html}");
                                }
                            } else {
                                html = format!("{shim}{html}");
                            }
                            bytes = html.into_bytes();
                        }
                        let header = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
                            bytes.len()
                        );
                        let _ = stream.write_all(header.as_bytes());
                        let _ = stream.write_all(&bytes);
                        return;
                    }
                }
            }
        }
        let body = "Extension asset not found";
        let header = format!(
            "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body.as_bytes());
        return;
    }

    let clean_path = path.split('?').next().unwrap_or("/");
    let asset_path = if clean_path == "/" || clean_path.is_empty() {
        "index.html"
    } else {
        clean_path.trim_start_matches('/')
    };

    let file = EmbeddedUiAssets::get(asset_path).or_else(|| EmbeddedUiAssets::get("index.html"));
    if let Some(content) = file {
        let mime = mime_type_for(asset_path);
        let bytes: Vec<u8> = if inject_cef_bridge && (asset_path == "index.html" || mime.starts_with("text/html")) {
            let mut html = String::from_utf8_lossy(&content.data).to_string();
            let bridge = cef_ui_bridge_script(&default_browser::system_locale());
            if let Some(pos) = html.find("<head>") {
                html.insert_str(pos + 6, &bridge);
            } else {
                html = format!("{bridge}{html}");
            }
            html.into_bytes()
        } else {
            content.data.to_vec()
        };
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(&bytes);
    } else {
        let body = "Sora Browser UI bundle not found. Run `npm run build` inside `ui/` first.";
        let header = format!(
            "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body.as_bytes());
    }
}

fn fold_case_tr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'İ' | 'I' | 'ı' | 'i' => out.push('i'),
            '\u{0307}' => {}
            _ => {
                for lc in ch.to_lowercase() {
                    if lc != '\u{0307}' {
                        out.push(lc);
                    }
                }
            }
        }
    }
    out
}

pub fn resolve_local_file_case_insensitive(raw_path: &str) -> Option<std::path::PathBuf> {
    let p = std::path::Path::new(raw_path);
    if p.exists() && p.is_file() {
        return Some(p.to_path_buf());
    }
    let mut current = std::path::PathBuf::new();
    for comp in p.components() {
        match comp {
            std::path::Component::Prefix(prefix) => current.push(prefix.as_os_str()),
            std::path::Component::RootDir => current.push(comp.as_os_str()),
            std::path::Component::CurDir => {
                if current.as_os_str().is_empty() {
                    current.push(".");
                }
            }
            std::path::Component::ParentDir => current.push(".."),
            std::path::Component::Normal(seg) => {
                let exact = current.join(seg);
                if exact.exists() {
                    current = exact;
                    continue;
                }
                let search_dir = if current.as_os_str().is_empty() {
                    std::path::Path::new(".")
                } else {
                    current.as_path()
                };
                let seg_str = seg.to_string_lossy();
                let target_lc = seg_str.to_lowercase();
                let target_tr = fold_case_tr(&seg_str);
                let mut matched: Option<std::path::PathBuf> = None;
                let mut tr_fallback: Option<std::path::PathBuf> = None;
                if let Ok(entries) = std::fs::read_dir(search_dir) {
                    for entry in entries.flatten() {
                        let name = entry.file_name().to_string_lossy().into_owned();
                        if name.to_lowercase() == target_lc {
                            matched = Some(entry.path());
                            break;
                        }
                        if tr_fallback.is_none() && fold_case_tr(&name) == target_tr {
                            tr_fallback = Some(entry.path());
                        }
                    }
                }
                current = matched.or(tr_fallback)?;
            }
        }
    }
    if current.exists() && current.is_file() {
        Some(current)
    } else {
        None
    }
}

fn percent_decode_url(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(b) = u8::from_str_radix(hex, 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

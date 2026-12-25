//! Embedded Asset & Local IPC Bridge Server for Weasel Browser
//!
//! Serves `rust-embed` UI bundles on `127.0.0.1` with zero external dev server
//! and exposes `/api/ipc` for live JSON-RPC communication between React UI and Rust/CEF Core.

use crate::assets::{mime_type_for, EmbeddedUiAssets};
use crate::default_browser;
use crate::runtime::RuntimeHandle;
use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use weasel_ipc::IpcCommand;

pub type IpcHook = Arc<dyn Fn(IpcCommand) + Send + Sync>;

const MAX_CONCURRENT_CONNECTIONS: usize = 64;
static ACTIVE_CONNECTIONS: AtomicUsize = AtomicUsize::new(0);
static ALLOWED_LOCAL_FILES: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
static UI_STATE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

const SHARED_UI_STATE_KEYS: &[&str] = &[
    "weasel.settings.v1",
    "weasel.bookmarks.v1",
    "weasel.bookmarkFolders.v1",
    "weasel.pinnedTabs.v1",
    "weasel.sessionTabs.v1",
    "weasel.topSites.v1",
    "weasel.searchHistory.v1",
    "weasel.lang",
    "weasel_paused_shield_hosts",
];

fn is_shared_ui_state_key(key: &str) -> bool {
    SHARED_UI_STATE_KEYS.contains(&key)
}

fn ui_state_file_path() -> PathBuf {
    weasel_storage::resolve_user_data_dir().join("ui_state.json")
}

fn read_shared_ui_state() -> serde_json::Map<String, serde_json::Value> {
    let lock = UI_STATE_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let path = ui_state_file_path();
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return serde_json::Map::new();
    };
    match serde_json::from_str::<serde_json::Value>(&raw) {
        Ok(serde_json::Value::Object(map)) => map
            .into_iter()
            .filter(|(k, v)| is_shared_ui_state_key(k) && v.is_string())
            .collect(),
        _ => serde_json::Map::new(),
    }
}

fn update_shared_ui_state(updates: &[(String, Option<String>)]) -> Result<(), String> {
    let lock = UI_STATE_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let path = ui_state_file_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut map: serde_json::Map<String, serde_json::Value> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| match v {
            serde_json::Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default();

    let mut changed = false;
    for (k, val) in updates {
        if !is_shared_ui_state_key(k) {
            continue;
        }
        match val {
            Some(s) => {
                let next = serde_json::Value::String(s.clone());
                if map.get(k) != Some(&next) {
                    map.insert(k.clone(), next);
                    changed = true;
                }
            }
            None => {
                if map.remove(k).is_some() {
                    changed = true;
                }
            }
        }
    }
    if !changed {
        return Ok(());
    }
    let payload = serde_json::to_string(&serde_json::Value::Object(map))
        .map_err(|e| format!("Failed to serialize ui_state.json: {e}"))?;
    let tmp_path = path.with_file_name(format!(".ui_state.json.tmp.{}", std::process::id()));
    std::fs::write(&tmp_path, payload.as_bytes())
        .map_err(|e| format!("Failed to write temp ui_state.json: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o600));
    }
    if let Err(rename_err) = std::fs::rename(&tmp_path, &path) {
        let _ = std::fs::remove_file(&tmp_path);
        std::fs::write(&path, payload.as_bytes()).map_err(|write_err| {
            format!("Failed to save ui_state.json (rename: {rename_err}, write: {write_err})")
        })?;
    }
    Ok(())
}

pub fn allow_local_file_path(path: &Path) {
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if !is_sensitive_local_path(&canon) {
        if let Ok(mut set) = ALLOWED_LOCAL_FILES
            .get_or_init(|| Mutex::new(HashSet::new()))
            .lock()
        {
            set.insert(canon);
        }
    }
}

fn is_local_file_allowed(canon: &Path) -> bool {
    ALLOWED_LOCAL_FILES
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .map(|set| set.contains(canon))
        .unwrap_or(false)
}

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
            let prev = ACTIVE_CONNECTIONS.fetch_add(1, Ordering::AcqRel);
            if prev >= MAX_CONCURRENT_CONNECTIONS {
                ACTIVE_CONNECTIONS.fetch_sub(1, Ordering::AcqRel);
                drop(stream);
                continue;
            }
            let rt = runtime.clone();
            let hook = ipc_hook.clone();
            thread::spawn(move || {
                handle_connection(stream, port, rt, hook, inject_cef_bridge);
                ACTIVE_CONNECTIONS.fetch_sub(1, Ordering::AcqRel);
            });
        }
    });

    Ok(port)
}

fn generate_csprng_hex_32() -> String {
    use ring::rand::{SecureRandom, SystemRandom};
    let rng = SystemRandom::new();
    let mut bytes = [0u8; 32];
    rng.fill(&mut bytes)
        .expect("OS CSPRNG unavailable for Weasel session token");
    let mut hex = String::with_capacity(64);
    for b in bytes {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

pub fn ipc_session_token() -> &'static str {
    static TOKEN: OnceLock<String> = OnceLock::new();
    TOKEN.get_or_init(generate_csprng_hex_32)
}

pub fn ui_bootstrap_secret() -> &'static str {
    static BOOT: OnceLock<String> = OnceLock::new();
    BOOT.get_or_init(generate_csprng_hex_32)
}

fn extract_header<'a>(request: &'a str, target_name: &str) -> Option<&'a str> {
    let header_block = request.split("\r\n\r\n").next().unwrap_or("");
    for line in header_block.lines().skip(1) {
        if let Some((name, val)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case(target_name) {
                return Some(val.trim());
            }
        }
    }
    None
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    std::hint::black_box(diff) == 0
}

fn has_valid_ipc_token(request: &str) -> bool {
    let expected = ipc_session_token().as_bytes();
    let Some(val) = extract_header(request, "x-weasel-token") else {
        return false;
    };
    constant_time_eq(val.as_bytes(), expected)
}

fn has_valid_loopback_host(request: &str, expected_port: u16) -> bool {
    let Some(host) = extract_header(request, "host") else {
        return false;
    };
    let lower = host.to_ascii_lowercase();
    lower == format!("127.0.0.1:{expected_port}")
        || lower == format!("localhost:{expected_port}")
        || lower == format!("[::1]:{expected_port}")
}

fn has_valid_ui_bootstrap(path: &str) -> bool {
    let Some((_, query)) = path.split_once('?') else {
        return false;
    };
    let expected = ui_bootstrap_secret().as_bytes();
    for pair in query.split('&') {
        if let Some(val) = pair.strip_prefix("ui_boot=") {
            if constant_time_eq(val.as_bytes(), expected) {
                return true;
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
  try {{
    const u = new URL(window.location.href);
    if (u.searchParams.has('ui_boot')) {{
      u.searchParams.delete('ui_boot');
      window.history.replaceState(null, '', u.pathname + (u.search ? u.search : '') + u.hash);
    }}
  }} catch (_) {{}}
  const WEASEL_TOKEN = {escaped_token};
  window.__WEASEL_IPC_TOKEN__ = WEASEL_TOKEN;
  // Sync shared UI state (wallpaper, theme, bookmarks, pinned tabs, top sites, history, language)
  // across all Weasel Browser window processes regardless of loopback port or CEF profile slot.
  try {{
    const SHARED_KEYS = [
      'weasel.settings.v1',
      'weasel.bookmarks.v1',
      'weasel.bookmarkFolders.v1',
      'weasel.pinnedTabs.v1',
      'weasel.sessionTabs.v1',
      'weasel.topSites.v1',
      'weasel.searchHistory.v1',
      'weasel.lang',
      'weasel_paused_shield_hosts'
    ];
    const sharedSet = new Set(SHARED_KEYS);
    const isIncognito = new URLSearchParams(window.location.search).get('incognito') === '1';
    const isPopover = new URLSearchParams(window.location.search).has('popover');
    const origSetItem = Storage.prototype.setItem;
    const origRemoveItem = Storage.prototype.removeItem;
    const persistKey = function(key, value) {{
      if (isIncognito || isPopover || !sharedSet.has(key)) return;
      fetch('/api/ui-state', {{
        method: 'POST',
        headers: {{ 'Content-Type': 'application/json', 'X-Weasel-Token': WEASEL_TOKEN }},
        body: JSON.stringify({{ key: key, value: value }})
      }}).catch(function(){{}});
    }};
    const syncFromDisk = function(emitEvents) {{
      const applyState = function(serverState) {{
        if (!serverState || typeof serverState !== 'object') return;
        const seedBatch = {{}};
        let hasSeed = false;
        for (const k of SHARED_KEYS) {{
          if (isIncognito && k !== 'weasel.settings.v1' && k !== 'weasel.lang') continue;
          const serverVal = serverState[k];
          const localVal = window.localStorage.getItem(k);
          if (typeof serverVal === 'string') {{
            if (localVal !== serverVal) {{
              origSetItem.call(window.localStorage, k, serverVal);
              if (emitEvents) {{
                try {{
                  window.dispatchEvent(new StorageEvent('storage', {{ key: k, oldValue: localVal, newValue: serverVal, storageArea: window.localStorage }}));
                }} catch (_) {{}}
              }}
            }}
          }} else if (!emitEvents && !isIncognito && !isPopover && localVal !== null) {{
            seedBatch[k] = localVal;
            hasSeed = true;
          }}
        }}
        if (hasSeed) {{
          fetch('/api/ui-state', {{
            method: 'POST',
            headers: {{ 'Content-Type': 'application/json', 'X-Weasel-Token': WEASEL_TOKEN }},
            body: JSON.stringify({{ batch: seedBatch }})
          }}).catch(function(){{}});
        }}
      }};
      if (!emitEvents) {{
        const xhr = new XMLHttpRequest();
        xhr.open('GET', '/api/ui-state', false);
        xhr.setRequestHeader('X-Weasel-Token', WEASEL_TOKEN);
        xhr.send(null);
        if (xhr.status === 200 && xhr.responseText) {{
          const data = JSON.parse(xhr.responseText);
          if (data && data.ok) applyState(data.state);
        }}
      }} else {{
        fetch('/api/ui-state', {{
          cache: 'no-store',
          headers: {{ 'X-Weasel-Token': WEASEL_TOKEN }}
        }}).then(function(r) {{ return r.json(); }}).then(function(data) {{
          if (data && data.ok) applyState(data.state);
        }}).catch(function(){{}});
      }}
    }};
    syncFromDisk(false);
    if (!window.__WEASEL_STORAGE_HOOKED__) {{
      window.__WEASEL_STORAGE_HOOKED__ = true;
      Storage.prototype.setItem = function(key, value) {{
        const k = String(key);
        const v = String(value);
        const prev = this === window.localStorage ? window.localStorage.getItem(k) : null;
        origSetItem.call(this, k, v);
        if (this === window.localStorage && sharedSet.has(k) && prev !== v) {{
          persistKey(k, v);
        }}
      }};
      Storage.prototype.removeItem = function(key) {{
        const k = String(key);
        const had = this === window.localStorage ? window.localStorage.getItem(k) !== null : false;
        origRemoveItem.call(this, k);
        if (this === window.localStorage && sharedSet.has(k) && had) {{
          persistKey(k, null);
        }}
      }};
      window.addEventListener('focus', function() {{ syncFromDisk(true); }});
      document.addEventListener('visibilitychange', function() {{
        if (!document.hidden) syncFromDisk(true);
      }});
    }}
  }} catch (_) {{}}
  if (window.__WEASEL_IPC__) return;
  const uiListeners = new Set();
  const downloadListeners = new Set();
  const historyListeners = new Set();
  const webstoreListeners = new Set();
  window.__WEASEL_DISPATCH_HOST_EVENT__ = function(channel, payload) {{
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
      headers: {{ 'Content-Type': 'application/json', 'X-Weasel-Token': WEASEL_TOKEN }},
      body: body
    }}).catch(function(){{}});
  }};
  window.__WEASEL_IPC__ = {{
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
          headers: {{ 'Content-Type': 'application/json', 'X-Weasel-Token': WEASEL_TOKEN }},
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
          headers: {{ 'Content-Type': 'application/json', 'X-Weasel-Token': WEASEL_TOKEN }},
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
    const MAX_REQ_BYTES: usize = 12 * 1024 * 1024;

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

fn is_non_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || o[0] == 0
                || o[0] >= 240 // Reserved 240.0.0.0/4
                || (o[0] == 100 && (64..=127).contains(&o[1])) // CGNAT 100.64.0.0/10
                || (o[0] == 192 && o[1] == 0 && o[2] == 0)
                || (o[0] == 198 && (o[1] == 18 || o[1] == 19)) // Benchmarking
        }
        IpAddr::V6(v6) => {
            if let Some(mapped_v4) = v6.to_ipv4_mapped() {
                return is_non_public_ip(IpAddr::V4(mapped_v4));
            }
            let segs = v6.segments();
            // NAT64 well-known prefix 64:ff9b::/96 -> extract embedded IPv4
            if segs[0] == 0x0064 && segs[1] == 0xff9b && segs[2] == 0 && segs[3] == 0 && segs[4] == 0 && segs[5] == 0 {
                let embedded = std::net::Ipv4Addr::new(
                    (segs[6] >> 8) as u8,
                    (segs[6] & 0xff) as u8,
                    (segs[7] >> 8) as u8,
                    (segs[7] & 0xff) as u8,
                );
                return is_non_public_ip(IpAddr::V4(embedded));
            }
            let seg0 = segs[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg0 & 0xfe00) == 0xfc00 // Unique local fc00::/7
                || (seg0 & 0xffc0) == 0xfe80 // Link-local fe80::/10
        }
    }
}

/// Validates that `raw_url` uses an allowed scheme (`http`/`https`, or `https` only when
/// `https_only` is true), has no embedded credentials, does not target local/internal hostnames,
/// and resolves exclusively to public IP addresses. Returns `(host, port, pinned_ip)` so `curl`
/// can pin the validated IP via `--resolve` to prevent DNS rebinding (TOCTOU).
fn resolve_and_validate_public_url(raw_url: &str, https_only: bool) -> Result<(String, u16, IpAddr), String> {
    let parsed = url::Url::parse(raw_url)
        .map_err(|_| "Geçersiz URL.".to_string())?;
    let scheme_ok = if https_only {
        parsed.scheme() == "https"
    } else {
        matches!(parsed.scheme(), "http" | "https")
    };
    if !scheme_ok {
        return Err("İzin verilmeyen URL şeması.".to_string());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URL içinde kimlik bilgisine izin verilmez.".to_string());
    }
    let host_str = parsed
        .host_str()
        .ok_or_else(|| "URL ana bilgisayar adı eksik.".to_string())?;
    let lower = host_str.to_ascii_lowercase();
    if lower.is_empty()
        || lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
    {
        return Err("Yerel/özel ağ adreslerine erişim engellendi.".to_string());
    }
    let port = parsed.port_or_known_default().unwrap_or(443);
    if let Ok(ip) = host_str.trim_matches(['[', ']']).parse::<IpAddr>() {
        if is_non_public_ip(ip) {
            return Err("Yerel/özel IP adreslerine erişim engellendi.".to_string());
        }
        return Ok((host_str.trim_matches(['[', ']']).to_string(), port, ip));
    }
    let addrs = (host_str, port)
        .to_socket_addrs()
        .map_err(|_| "Alan adı çözümlenemedi.".to_string())?;
    let mut first_public: Option<IpAddr> = None;
    for addr in addrs {
        if is_non_public_ip(addr.ip()) {
            return Err("Yerel/özel ağ adreslerine erişim engellendi.".to_string());
        }
        if first_public.is_none() {
            first_public = Some(addr.ip());
        }
    }
    let pinned_ip = first_public.ok_or_else(|| "Alan adı genel IP döndürmedi.".to_string())?;
    Ok((host_str.to_string(), port, pinned_ip))
}

fn format_curl_resolve_arg(host: &str, port: u16, ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(v4) => format!("{host}:{port}:{v4}"),
        IpAddr::V6(v6) => format!("{host}:{port}:[{v6}]"),
    }
}

fn is_ssrf_blocked_url(raw_url: &str) -> bool {
    resolve_and_validate_public_url(raw_url, false).is_err()
}

fn is_sensitive_local_path(p: &std::path::Path) -> bool {
    let normalized = p.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
    let s = normalized.strip_prefix("//?/").unwrap_or(&normalized);
    s.starts_with("/etc/")
        || s.starts_with("/proc/")
        || s.starts_with("/sys/")
        || s.starts_with("/dev/")
        || s.contains("/windows/system32/config/")
        || s.contains("/appdata/local/google/chrome/")
        || s.contains("/appdata/roaming/mozilla/")
        || s.contains("/.ssh/")
        || s.contains("/.gnupg/")
        || s.contains("/.aws/")
        || s.contains("/.kube/")
        || s.contains("/.config/google-chrome/")
        || s.contains("/.mozilla/")
        || s.ends_with("/.vault.key")
        || s.ends_with("/weasel_data.db")
        || s.ends_with("/weasel_data.db-wal")
        || s.ends_with("/weasel_data.db-shm")
        || s.ends_with("/ai_config.json")
        || s.ends_with("/ui_state.json")
        || s.ends_with("/.netrc")
        || s.ends_with("/.env")
}

fn is_allowed_hid_cors_origin(origin: &str) -> Option<String> {
    let norm = crate::hid_bridge::normalize_hid_origin(origin);
    if norm.is_empty() {
        return None;
    }
    let parsed = url::Url::parse(&norm).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    match parsed.scheme() {
        "https" if !host.is_empty() => Some(norm),
        "http" if host == "localhost" || host == "127.0.0.1" || host == "[::1]" || host == "::1" => {
            Some(norm)
        }
        _ => None,
    }
}

fn handle_connection(
    mut stream: TcpStream,
    server_port: u16,
    runtime: RuntimeHandle,
    ipc_hook: Option<IpcHook>,
    inject_cef_bridge: bool,
) {
    let Some(request) = read_http_request(&mut stream) else {
        return;
    };
    if !has_valid_loopback_host(&request, server_port) {
        send_forbidden(&mut stream, "Forbidden: invalid Host header");
        return;
    }
    let first_line = request.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let path = parts.next().unwrap_or("/");

    if method == "OPTIONS" {
        if path.starts_with("/api/hid/") {
            if let Some(origin) = extract_header(&request, "origin") {
                if let Some(allowed_origin) = is_allowed_hid_cors_origin(origin) {
                    let resp = format!(
                        "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: {allowed_origin}\r\nVary: Origin\r\nAccess-Control-Allow-Private-Network: true\r\nAccess-Control-Allow-Headers: Content-Type, X-Weasel-Hid-Token\r\nAccess-Control-Allow-Methods: POST, OPTIONS\r\n\r\n"
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    return;
                }
            }
        }
        let resp = "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n";
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    if method == "GET" && path == "/api/popover-state" {
        if !has_valid_ipc_token(&request) {
            send_forbidden(&mut stream, "Forbidden: missing or invalid X-Weasel-Token");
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

    // Local Ollama & BYOK AI Sidebar endpoints (token-protected loopback only)
    if path == "/api/ai/config" {
        if !has_valid_ipc_token(&request) {
            send_forbidden(&mut stream, "Forbidden: missing or invalid X-Weasel-Token");
            return;
        }
        let body = if method == "POST" {
            let body_str = request.split("\r\n\r\n").nth(1).unwrap_or("");
            match serde_json::from_str::<crate::ai::AiConfigUpdate>(body_str) {
                Ok(upd) => {
                    let mut cfg = crate::ai::AiConfig::load();
                    cfg.apply_update(upd);
                    match cfg.save() {
                        Ok(()) => serde_json::json!({ "ok": true, "config": cfg.to_public() }).to_string(),
                        Err(e) => serde_json::json!({ "ok": false, "error": e }).to_string(),
                    }
                }
                Err(e) => serde_json::json!({ "ok": false, "error": format!("Geçersiz ayar verisi: {e}") }).to_string(),
            }
        } else {
            let cfg = crate::ai::AiConfig::load();
            serde_json::json!({ "ok": true, "config": cfg.to_public() }).to_string()
        };
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body.as_bytes());
        return;
    }

    if method == "GET" && path == "/api/ai/ollama-models" {
        if !has_valid_ipc_token(&request) {
            send_forbidden(&mut stream, "Forbidden: missing or invalid X-Weasel-Token");
            return;
        }
        let cfg = crate::ai::AiConfig::load();
        let body = match crate::ai::list_ollama_models(&cfg.ollama_url) {
            Ok(models) => serde_json::json!({ "ok": true, "models": models }).to_string(),
            Err(e) => serde_json::json!({ "ok": false, "models": [], "error": e }).to_string(),
        };
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body.as_bytes());
        return;
    }

    if method == "POST" && path == "/api/ai/chat" {
        if !has_valid_ipc_token(&request) {
            send_forbidden(&mut stream, "Forbidden: missing or invalid X-Weasel-Token");
            return;
        }
        let body_str = request.split("\r\n\r\n").nth(1).unwrap_or("");
        let body = match serde_json::from_str::<crate::ai::AiChatRequest>(body_str) {
            Ok(chat_req) => {
                let cfg = crate::ai::AiConfig::load();
                match crate::ai::run_chat_completion(&cfg, &chat_req) {
                    Ok(reply) => serde_json::json!({ "ok": true, "reply": reply }).to_string(),
                    Err(e) => serde_json::json!({ "ok": false, "error": e }).to_string(),
                }
            }
            Err(e) => serde_json::json!({ "ok": false, "error": format!("Geçersiz sohbet isteği: {e}") }).to_string(),
        };
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body.as_bytes());
        return;
    }

    // Shared UI state sync across all window processes (wallpaper, theme, bookmarks, shortcuts, history, lang)
    if path == "/api/ui-state" {
        if !has_valid_ipc_token(&request) {
            send_forbidden(&mut stream, "Forbidden: missing or invalid X-Weasel-Token");
            return;
        }
        let body = if method == "POST" {
            let body_str = request.split("\r\n\r\n").nth(1).unwrap_or("");
            match serde_json::from_str::<serde_json::Value>(body_str) {
                Ok(val) => {
                    let mut updates: Vec<(String, Option<String>)> = Vec::new();
                    if let Some(batch) = val.get("batch").and_then(|v| v.as_object()) {
                        for (k, v) in batch {
                            if is_shared_ui_state_key(k) {
                                updates.push((k.clone(), v.as_str().map(|s| s.to_string())));
                            }
                        }
                    } else if let Some(key) = val.get("key").and_then(|v| v.as_str()) {
                        if is_shared_ui_state_key(key) {
                            let v = val.get("value").and_then(|x| x.as_str()).map(|s| s.to_string());
                            updates.push((key.to_string(), v));
                        }
                    }
                    match update_shared_ui_state(&updates) {
                        Ok(()) => serde_json::json!({ "ok": true }).to_string(),
                        Err(e) => serde_json::json!({ "ok": false, "error": e }).to_string(),
                    }
                }
                Err(e) => serde_json::json!({ "ok": false, "error": format!("Invalid JSON: {e}") }).to_string(),
            }
        } else {
            let state = read_shared_ui_state();
            serde_json::json!({ "ok": true, "state": state }).to_string()
        };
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
            send_forbidden(&mut stream, "Forbidden: missing or invalid X-Weasel-Token");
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
            send_forbidden(&mut stream, "Forbidden: missing or invalid X-Weasel-Token");
            return;
        }
        let picked = crate::default_browser::pick_open_file("PDF Dosyası Seç (.pdf)");
        let body = match picked {
            Some(p) => {
                allow_local_file_path(&p);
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

    // Privacy-preserving same-origin favicon proxy & disk cache (`/api/favicon?host=...`)
    // Avoids third-party favicon leaks (e.g. Google S2) while keeping strict `img-src 'self'`.
    if method == "GET" && path.starts_with("/api/favicon?") {
        if let Some(dest) = extract_header(&request, "sec-fetch-dest") {
            let d = dest.to_ascii_lowercase();
            if matches!(
                d.as_str(),
                "document" | "iframe" | "frame" | "object" | "embed" | "worker" | "sharedworker" | "serviceworker"
            ) {
                send_forbidden(&mut stream, "Forbidden: favicon endpoint is image-only");
                return;
            }
        }
        let query = path.split_once('?').map(|(_, q)| q).unwrap_or("");
        let mut raw_host = String::new();
        for pair in query.split('&') {
            if let Some(val) = pair.strip_prefix("host=") {
                raw_host = percent_decode_url(val);
                break;
            }
        }
        let host = raw_host
            .trim()
            .to_ascii_lowercase()
            .trim_start_matches("http://")
            .trim_start_matches("https://")
            .split('/')
            .next()
            .unwrap_or("")
            .trim_end_matches('.')
            .to_string();

        let is_valid_host = !host.is_empty()
            && host.len() <= 253
            && host.contains('.')
            && host != "localhost"
            && !host.ends_with(".localhost")
            && !host.ends_with(".local")
            && host.parse::<IpAddr>().is_err()
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
            && !is_ssrf_blocked_url(&format!("https://{host}/favicon.ico"));

        if !is_valid_host {
            let resp = "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n";
            let _ = stream.write_all(resp.as_bytes());
            return;
        }

        match fetch_or_load_favicon(&host) {
            Some((mime, bytes)) => {
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: sandbox; default-src 'none'; style-src 'unsafe-inline'\r\nCache-Control: public, max-age=86400\r\nContent-Length: {}\r\n\r\n",
                    bytes.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&bytes);
            }
            None => {
                let resp = "HTTP/1.1 404 Not Found\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nCache-Control: max-age=600\r\nContent-Length: 0\r\n\r\n";
                let _ = stream.write_all(resp.as_bytes());
            }
        }
        return;
    }

    if path.starts_with("/api/pdf?") {
        if !has_valid_ipc_token(&request) {
            send_forbidden(&mut stream, "Forbidden: missing or invalid X-Weasel-Token");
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
            match resolve_and_validate_public_url(&raw_src, false) {
                Err(_) => Err("Yerel/özel ağ adreslerine erişim engellendi.".to_string()),
                Ok((host, port, pinned_ip)) => {
                    let resolve_arg = format_curl_resolve_arg(&host, port, pinned_ip);
                    std::process::Command::new("curl")
                        .args([
                            "-fsS",
                            "--proto",
                            "=http,https",
                            "--resolve",
                            &resolve_arg,
                            "--max-filesize",
                            "52428800",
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
                                Err("Uzak belge sunucusu yanıt vermedi veya yönlendirme/boyut sınırı aşıldı.".to_string())
                            }
                        })
                }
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
                if is_sensitive_local_path(&canon) || !is_local_file_allowed(&canon) {
                    Err("Güvenlik: yalnızca kullanıcı tarafından açılan yerel dosyalara erişilebilir.".to_string())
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
        if path == "/api/hid/devices" {
            if !has_valid_ipc_token(&request) {
                send_forbidden(&mut stream, "Forbidden: HID enumeration requires Weasel UI token");
                return;
            }
            let response_json = serde_json::json!({
                "ok": true,
                "devices": crate::hid_bridge::list_hid_devices()
            })
            .to_string();
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
                response_json.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(response_json.as_bytes());
            return;
        }

        let origin = extract_header(&request, "origin").unwrap_or("");
        let hid_token = extract_header(&request, "x-weasel-hid-token").unwrap_or("");
        let Some(allowed_origin) = is_allowed_hid_cors_origin(origin) else {
            send_forbidden(&mut stream, "Forbidden: invalid WebHID Origin");
            return;
        };

        let body = request.split("\r\n\r\n").nth(1).unwrap_or("").trim();
        let req_val: serde_json::Value = serde_json::from_str(body).unwrap_or(serde_json::json!({}));
        let device_id = req_val
            .get("deviceId")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        if let Err(err) = crate::hid_bridge::verify_hid_grant(&allowed_origin, device_id, hid_token) {
            let err_json = serde_json::json!({ "ok": false, "error": err }).to_string();
            let header = format!(
                "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: {allowed_origin}\r\nVary: Origin\r\nAccess-Control-Allow-Private-Network: true\r\nContent-Length: {}\r\n\r\n",
                err_json.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(err_json.as_bytes());
            return;
        }

        let report_id = req_val
            .get("reportId")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u8;
        let data_bytes: Vec<u8> = req_val
            .get("data")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .take(4097)
                    .filter_map(|x| x.as_u64().map(|n| n as u8))
                    .collect()
            })
            .unwrap_or_default();

        let response_json = match path {
            "/api/hid/open" => match crate::hid_bridge::open_device(device_id) {
                Ok(()) => serde_json::json!({ "ok": true }).to_string(),
                Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
            },
            "/api/hid/close" => match crate::hid_bridge::close_device(device_id) {
                Ok(()) => serde_json::json!({ "ok": true }).to_string(),
                Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
            },
            "/api/hid/forget" => {
                let _ = crate::hid_bridge::close_device(device_id);
                crate::hid_bridge::revoke_hid_device_for_origin(&allowed_origin, device_id);
                serde_json::json!({ "ok": true }).to_string()
            }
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
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: {allowed_origin}\r\nVary: Origin\r\nAccess-Control-Allow-Private-Network: true\r\nContent-Length: {}\r\n\r\n",
            response_json.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(response_json.as_bytes());
        return;
    }

    if method == "POST" && path == "/api/ipc" {
        if !has_valid_ipc_token(&request) {
            let body = r#"{"ok":false,"error":"Forbidden: missing or invalid X-Weasel-Token"}"#;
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
                            weasel_ipc::SettingsCommand::SetNotificationPermission { .. }
                                | weasel_ipc::SettingsCommand::RemoveNotificationPermission { .. }
                        )
                );
                let cef_handled_exclusively = ipc_hook.is_some()
                    && matches!(
                        cmd,
                        IpcCommand::Settings(
                            weasel_ipc::SettingsCommand::InstallUpdate { .. }
                                | weasel_ipc::SettingsCommand::CheckUpdates
                                | weasel_ipc::SettingsCommand::CheckDefaultBrowser
                                | weasel_ipc::SettingsCommand::SetDefaultBrowser
                                | weasel_ipc::SettingsCommand::TestNotification
                                | weasel_ipc::SettingsCommand::InspectSiteSsl { .. }
                        ) | IpcCommand::Device(weasel_ipc::DeviceCommand::Scan { .. })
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
        if let Some(dest) = extract_header(&request, "sec-fetch-dest") {
            let d = dest.to_ascii_lowercase();
            if matches!(d.as_str(), "serviceworker" | "worker" | "sharedworker") {
                send_forbidden(&mut stream, "Forbidden: workers cannot be loaded from /ext/");
                return;
            }
        }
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
            let ext_root = weasel_extensions::extensions_root_dir().join(ext_id);
            if let (Ok(canon_root), Ok(canon_target)) =
                (std::fs::canonicalize(&ext_root), std::fs::canonicalize(ext_root.join(rel)))
            {
                if canon_target.starts_with(&canon_root) {
                    if let Ok(mut bytes) = std::fs::read(&canon_target) {
                        let rel_lower = rel.to_ascii_lowercase();
                        let mime = mime_type_for(&rel_lower);
                        let is_html = rel_lower.ends_with(".html") || rel_lower.ends_with(".htm");
                        if is_html {
                            let safe_shim = weasel_extensions::chrome_extension_api_shim(ext_id)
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
                        let extra_csp = if is_html {
                            "Content-Security-Policy: sandbox allow-scripts allow-forms\r\nX-Frame-Options: SAMEORIGIN\r\nCross-Origin-Resource-Policy: same-origin\r\n"
                        } else {
                            "Content-Security-Policy: sandbox\r\nX-Frame-Options: SAMEORIGIN\r\nCross-Origin-Resource-Policy: same-origin\r\n"
                        };
                        let header = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\n{extra_csp}X-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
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

    let exact_file = EmbeddedUiAssets::get(asset_path);
    let is_html_doc = exact_file.is_none() || asset_path == "index.html" || mime_type_for(asset_path).starts_with("text/html");
    let file = exact_file.or_else(|| EmbeddedUiAssets::get("index.html"));
    if let Some(content) = file {
        let mime = if is_html_doc { "text/html; charset=utf-8" } else { mime_type_for(asset_path) };
        if inject_cef_bridge && is_html_doc && !has_valid_ui_bootstrap(path) {
            send_forbidden(&mut stream, "Forbidden: missing or invalid UI bootstrap secret");
            return;
        }
        let bytes: Vec<u8> = if inject_cef_bridge && is_html_doc {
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
        let security_headers = if is_html_doc {
            "X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self'; script-src 'self' 'unsafe-inline' blob:; worker-src 'self' blob:; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; font-src 'self' data:; connect-src 'self'; frame-src 'self' blob:; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'\r\n"
        } else {
            "X-Content-Type-Options: nosniff\r\n"
        };
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\n{security_headers}Cache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(&bytes);
    } else {
        let body = "Weasel Browser UI bundle not found. Run `npm run build` inside `ui/` first.";
        let header = format!(
            "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body.as_bytes());
    }
}

fn is_safe_svg_favicon(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes).to_ascii_lowercase();
    const FORBIDDEN_PATTERNS: &[&str] = &[
        "<script",
        "<foreignobject",
        "<iframe",
        "<object",
        "<embed",
        "javascript:",
        "vbscript:",
        "data:text/html",
        "onload",
        "onerror",
        "onclick",
        "onmouseover",
        "onfocus",
        "onbegin",
        "onanimation",
        "xlink:href=\"javascript:",
        "xlink:href='javascript:",
    ];
    if FORBIDDEN_PATTERNS.iter().any(|p| text.contains(p)) {
        return false;
    }
    // Reject any generic `on<event>=` attribute inside tags
    let b = text.as_bytes();
    let mut i = 0;
    while i + 3 < b.len() {
        if (b[i].is_ascii_whitespace() || b[i] == b'/' || b[i] == b'<')
            && b[i + 1] == b'o'
            && b[i + 2] == b'n'
            && b[i + 3].is_ascii_alphabetic()
        {
            let mut j = i + 3;
            while j < b.len() && b[j].is_ascii_alphabetic() {
                j += 1;
            }
            while j < b.len() && b[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < b.len() && b[j] == b'=' {
                return false;
            }
        }
        i += 1;
    }
    true
}

fn detect_favicon_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() < 4 {
        return None;
    }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some("image/png");
    }
    if bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]) || bytes.starts_with(&[0x00, 0x00, 0x02, 0x00]) {
        return Some("image/x-icon");
    }
    if bytes.starts_with(b"GIF8") {
        return Some("image/gif");
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("image/jpeg");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(256)]).to_ascii_lowercase();
    if head.contains("<svg") && is_safe_svg_favicon(bytes) {
        return Some("image/svg+xml");
    }
    None
}

/// Fetches an HTTPS URL via `curl` WITHOUT `-L`, validating every redirect hop against
/// `resolve_and_validate_public_url` and pinning the validated IP via `--resolve` to prevent
/// both redirect-based SSRF and DNS rebinding (TOCTOU).
fn curl_get_safe_https(
    start_url: &str,
    max_body_bytes: usize,
    max_redirs: usize,
    accept_header: Option<&str>,
) -> Option<Vec<u8>> {
    use std::io::Read;
    use std::process::{Command, Stdio};

    let mut current_url = start_url.to_string();
    for _hop in 0..=max_redirs {
        let (host, port, pinned_ip) = resolve_and_validate_public_url(&current_url, true).ok()?;
        let resolve_arg = format_curl_resolve_arg(&host, port, pinned_ip);
        let mut cmd = Command::new("curl");
        cmd.args([
            "-sS",
            "-i",
            "--proto",
            "=https",
            "--resolve",
            &resolve_arg,
            "--max-time",
            "5",
            "-A",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/158.0.0.0 Safari/537.36",
        ]);
        if let Some(acc) = accept_header {
            cmd.args(["-H", acc]);
        }
        cmd.args(["--", &current_url]);

        let mut child = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;

        // Allow up to 16 KiB for HTTP response headers + `max_body_bytes` for the payload.
        let read_cap = max_body_bytes.saturating_add(16_384);
        let mut raw = Vec::with_capacity(read_cap.min(65_536));
        if let Some(mut stdout) = child.stdout.take() {
            let _ = stdout.by_ref().take(read_cap as u64).read_to_end(&mut raw);
        }
        let _ = child.kill();
        let _ = child.wait();

        let header_end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
        let header_str = String::from_utf8_lossy(&raw[..header_end]);
        let body = &raw[header_end + 4..];

        let status_code: u16 = header_str
            .lines()
            .next()?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()?;

        if matches!(status_code, 301 | 302 | 303 | 307 | 308) {
            let location = header_str.lines().skip(1).find_map(|line| {
                let (k, v) = line.split_once(':')?;
                if k.trim().eq_ignore_ascii_case("location") {
                    Some(v.trim().to_string())
                } else {
                    None
                }
            })?;
            let base = url::Url::parse(&current_url).ok()?;
            let next = base.join(&location).ok()?;
            if next.scheme() != "https" {
                return None;
            }
            current_url = next.to_string();
            continue;
        }

        if (200..300).contains(&status_code) && !body.is_empty() && body.len() <= max_body_bytes {
            return Some(body.to_vec());
        }
        return None;
    }
    None
}

fn fetch_favicon_bytes(url: &str) -> Option<(&'static str, Vec<u8>)> {
    let bytes = curl_get_safe_https(url, 524_288, 4, None)?;
    let mime = detect_favicon_mime(&bytes)?;
    Some((mime, bytes))
}

fn fetch_html_head_snippet(url: &str, max_bytes: usize) -> Option<String> {
    let bytes = curl_get_safe_https(
        url,
        max_bytes,
        4,
        Some("Accept: text/html,application/xhtml+xml;q=0.9,*/*;q=0.1"),
    )?;
    if bytes.is_empty() {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn floor_char_boundary(s: &str, max_byte: usize) -> usize {
    let mut idx = max_byte.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn extract_html_attr(tag: &str, attr_name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let needle = attr_name.as_bytes();
    let mut i = 0;
    while i + needle.len() < bytes.len() {
        if bytes[i..].starts_with(needle) {
            let prev_ok = i == 0 || bytes[i - 1].is_ascii_whitespace() || bytes[i - 1] == b'<';
            let mut j = i + needle.len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if prev_ok && j < bytes.len() && bytes[j] == b'=' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j >= bytes.len() {
                    return None;
                }
                let raw = tag.as_bytes();
                let value = if raw[j] == b'"' || raw[j] == b'\'' {
                    let quote = raw[j];
                    let start = j + 1;
                    let end = raw[start..].iter().position(|&b| b == quote).map(|p| start + p)?;
                    &tag[start..end]
                } else {
                    let start = j;
                    let end = raw[start..]
                        .iter()
                        .position(|&b| b.is_ascii_whitespace() || b == b'>' || b == b'/')
                        .map(|p| start + p)
                        .unwrap_or(raw.len());
                    &tag[start..end]
                };
                return Some(value.replace("&amp;", "&").trim().to_string());
            }
        }
        i += 1;
    }
    None
}

fn extract_favicon_urls_from_html(html: &str, base_url: &str) -> Vec<String> {
    let Ok(base) = url::Url::parse(base_url) else {
        return Vec::new();
    };
    // Only scan up to </head> (or the first 128 KB) to stay fast.
    let lower = html.to_ascii_lowercase();
    let raw_limit = lower
        .find("</head>")
        .map(|idx| idx + 7)
        .unwrap_or_else(|| html.len().min(131_072));
    let limit = floor_char_boundary(html, raw_limit);
    let lower_limit = floor_char_boundary(&lower, limit);
    let slice = &html[..limit];
    let slice_lower = &lower[..lower_limit];

    let mut ranked: Vec<(u8, String)> = Vec::new();
    let mut pos = 0;
    while let Some(rel_start) = slice_lower[pos..].find("<link") {
        let start = pos + rel_start;
        let after = start + 5;
        if after < slice_lower.len() {
            let next_b = slice_lower.as_bytes()[after];
            if !next_b.is_ascii_whitespace() && next_b != b'>' && next_b != b'/' {
                pos = after;
                continue;
            }
        }
        let Some(rel_end) = slice[start..].find('>') else {
            break;
        };
        let tag = &slice[start..=start + rel_end];
        pos = start + rel_end + 1;

        let Some(rel_val) = extract_html_attr(tag, "rel") else {
            continue;
        };
        let rel_lower = rel_val.to_ascii_lowercase();
        let tokens: Vec<&str> = rel_lower.split_whitespace().collect();
        let is_standard_icon = tokens.contains(&"icon");
        let is_apple_icon = tokens.contains(&"apple-touch-icon")
            || tokens.contains(&"apple-touch-icon-precomposed");
        if !is_standard_icon && !is_apple_icon {
            continue;
        }
        let Some(href) = extract_html_attr(tag, "href") else {
            continue;
        };
        if href.is_empty() || href.starts_with("data:") {
            continue;
        }
        let Ok(resolved) = base.join(&href) else {
            continue;
        };
        if resolved.scheme() != "https" {
            continue;
        }
        let url_str = resolved.to_string();
        let rank = if is_standard_icon { 0 } else { 1 };
        if !ranked.iter().any(|(_, u)| u == &url_str) {
            ranked.push((rank, url_str));
        }
    }

    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().take(6).map(|(_, u)| u).collect()
}

fn fetch_or_load_favicon(host: &str) -> Option<(&'static str, Vec<u8>)> {
    use std::collections::HashMap;
    use std::time::{Duration, Instant, SystemTime};

    static MISS_CACHE: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    let miss_map = MISS_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(map) = miss_map.lock() {
        if let Some(at) = map.get(host) {
            if at.elapsed() < Duration::from_secs(600) {
                return None;
            }
        }
    }

    let safe_key: String = host
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    let cache_dir = weasel_storage::resolve_user_data_dir().join("Favicons");
    let cache_file = cache_dir.join(format!("{safe_key}.ico"));

    if let Ok(meta) = std::fs::metadata(&cache_file) {
        let fresh = meta
            .modified()
            .ok()
            .and_then(|m| SystemTime::now().duration_since(m).ok())
            .map(|age| age < Duration::from_secs(7 * 86_400))
            .unwrap_or(false);
        if fresh {
            if let Ok(bytes) = std::fs::read(&cache_file) {
                if let Some(mime) = detect_favicon_mime(&bytes) {
                    return Some((mime, bytes));
                }
            }
        }
    }

    let save_and_return = |mime: &'static str, bytes: Vec<u8>| -> Option<(&'static str, Vec<u8>)> {
        let _ = std::fs::create_dir_all(&cache_dir);
        let _ = std::fs::write(&cache_file, &bytes);
        Some((mime, bytes))
    };

    // 1. Fast direct `/favicon.ico` probe (handles the majority of sites in one request).
    let direct_ico = format!("https://{host}/favicon.ico");
    if let Some((mime, bytes)) = fetch_favicon_bytes(&direct_ico) {
        return save_and_return(mime, bytes);
    }

    // 2. Discover icons declared via HTML `<link rel="icon" ...>` / `apple-touch-icon`
    //    (handles sites like Instagram, Gemini, Google Search, Google Support).
    let mut html_origins = vec![format!("https://{host}/")];
    if !host.starts_with("www.") {
        html_origins.push(format!("https://www.{host}/"));
    }
    for page_url in html_origins {
        if let Some(html) = fetch_html_head_snippet(&page_url, 131_072) {
            for icon_url in extract_favicon_urls_from_html(&html, &page_url) {
                if let Some((mime, bytes)) = fetch_favicon_bytes(&icon_url) {
                    return save_and_return(mime, bytes);
                }
            }
            break;
        }
    }

    // 3. Common fallback icon paths when HTML didn't yield a usable icon.
    let mut fallbacks = vec![
        format!("https://{host}/favicon.png"),
        format!("https://{host}/favicon.svg"),
        format!("https://{host}/apple-touch-icon.png"),
    ];
    if !host.starts_with("www.") {
        fallbacks.push(format!("https://www.{host}/favicon.ico"));
    }
    for url in fallbacks {
        if let Some((mime, bytes)) = fetch_favicon_bytes(&url) {
            return save_and_return(mime, bytes);
        }
    }

    if let Ok(mut map) = miss_map.lock() {
        if map.len() > 512 {
            map.clear();
        }
        map.insert(host.to_string(), Instant::now());
    }
    None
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_active_svg_favicons_and_allows_static_svg() {
        assert!(is_safe_svg_favicon(b"<svg xmlns='http://www.w3.org/2000/svg'><circle r='10'/></svg>"));
        assert!(!is_safe_svg_favicon(b"<svg><script>alert(1)</script></svg>"));
        assert!(!is_safe_svg_favicon(b"<svg onload='alert(1)'></svg>"));
        assert!(!is_safe_svg_favicon(b"<svg><foreignObject></foreignObject></svg>"));
    }

    #[test]
    fn sensitive_local_path_blocks_unix_and_windows_paths() {
        assert!(is_sensitive_local_path(Path::new("/home/u/.ssh/id_rsa")));
        assert!(is_sensitive_local_path(Path::new(r"\\?\C:\Users\alice\.ssh\id_rsa")));
        assert!(is_sensitive_local_path(Path::new(r"C:\Users\alice\AppData\Local\WeaselBrowser\UserData\weasel_data.db")));
        assert!(is_sensitive_local_path(Path::new(r"C:\Users\alice\AppData\Local\WeaselBrowser\UserData\ai_config.json")));
        assert!(is_sensitive_local_path(Path::new(r"C:\Users\alice\AppData\Local\WeaselBrowser\UserData\.vault.key")));
        assert!(!is_sensitive_local_path(Path::new(r"C:\Users\alice\Documents\report.pdf")));
    }

    #[test]
    fn hid_cors_origin_rejects_spoofed_localhost_domains() {
        assert_eq!(is_allowed_hid_cors_origin("https://hub.atk.pro").as_deref(), Some("https://hub.atk.pro"));
        assert_eq!(is_allowed_hid_cors_origin("http://localhost:3000").as_deref(), Some("http://localhost:3000"));
        assert_eq!(is_allowed_hid_cors_origin("http://127.0.0.1:8080").as_deref(), Some("http://127.0.0.1:8080"));
        assert!(is_allowed_hid_cors_origin("http://localhost.evil.com").is_none());
        assert!(is_allowed_hid_cors_origin("http://127.0.0.1.evil.com").is_none());
        assert!(is_allowed_hid_cors_origin("http://example.com").is_none());
    }

    #[test]
    fn floor_char_boundary_handles_multibyte_utf8_without_panic() {
        let s = "Türkçe başlıklı örnek belge ğüşıöç";
        for i in 0..=s.len() + 5 {
            let b = floor_char_boundary(s, i);
            assert!(s.is_char_boundary(b));
        }
    }
}

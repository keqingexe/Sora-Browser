//! Sora Browser Chrome Web Store & CRX3 Extension Engine
//!
//! - Downloads `.crx` (CRX3/CRX2) packages directly from Chrome Web Store or installs local `.crx` / unpacked folders
//! - Strips CRX3 header (`Cr24`), extracts ZIP payload into `SoraBrowser/UserData/Extensions/<id>`
//! - Parses `manifest.json` (`content_scripts`, CSS, `action.default_popup`, `icons`, `_locales`)
//! - Generates lightweight `chrome.storage`, `chrome.runtime`, and `chrome.i18n` JS shims
//! - Builds per-URL content script & CSS injection bundles for CEF/WebView tabs

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use sora_storage::resolve_user_data_dir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentScriptRule {
    pub matches: Vec<String>,
    pub js: Vec<String>,
    pub css: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledExtensionInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub path: String,
    pub icon_rel_path: Option<String>,
    pub popup_rel_path: Option<String>,
    pub content_scripts: Vec<ContentScriptRule>,
}

pub fn extensions_root_dir() -> PathBuf {
    let dir = resolve_user_data_dir().join("Extensions");
    let _ = fs::create_dir_all(&dir);
    dir
}

/// Extracts a 32-character Chrome Web Store extension ID (`[a-p]{32}`) from a URL or raw ID.
pub fn extract_extension_id(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    if bytes.len() < 32 {
        return None;
    }
    for i in 0..=bytes.len() - 32 {
        let slice = &bytes[i..i + 32];
        if slice.iter().all(|b| (b'a'..=b'p').contains(&b.to_ascii_lowercase())) {
            let prev_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let next_ok = i + 32 == bytes.len() || !bytes[i + 32].is_ascii_alphanumeric();
            if prev_ok && next_ok {
                return Some(String::from_utf8_lossy(slice).to_ascii_lowercase());
            }
        }
    }
    None
}

/// Strips the CRX2/CRX3 binary header (`Cr24...`) to locate the embedded ZIP archive (`PK\x03\x04`).
pub fn strip_crx_header(raw: &[u8]) -> Result<&[u8], String> {
    if raw.len() >= 4 && &raw[0..4] == b"PK\x03\x04" {
        return Ok(raw);
    }
    if raw.len() < 16 || &raw[0..4] != b"Cr24" {
        return Err("Geçersiz CRX dosyası (Cr24 başlığı bulunamadı).".to_string());
    }
    let version = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
    let zip_offset = if version == 3 {
        let header_len = u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]) as usize;
        12 + header_len
    } else if version == 2 {
        let pub_len = u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]) as usize;
        let sig_len = u32::from_le_bytes([raw[12], raw[13], raw[14], raw[15]]) as usize;
        16 + pub_len + sig_len
    } else {
        raw.windows(4)
            .position(|w| w == b"PK\x03\x04")
            .ok_or_else(|| "CRX içinde ZIP arşivi bulunamadı.".to_string())?
    };

    if zip_offset >= raw.len() {
        return Err("CRX başlık uzunluğu dosya boyutunu aşıyor.".to_string());
    }
    Ok(&raw[zip_offset..])
}

fn extract_zip_bytes(zip_bytes: &[u8], dest_dir: &Path) -> Result<(), String> {
    let _ = fs::remove_dir_all(dest_dir);
    fs::create_dir_all(dest_dir).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;

    let tmp_zip = dest_dir.with_extension("zip");
    fs::write(&tmp_zip, zip_bytes).map_err(|e| format!("Geçici ZIP yazılamadı: {e}"))?;

    // Inspect archive listing first to reject Zip Slip (`..` or absolute paths)
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(list_out) = Command::new("unzip")
            .args(["-Z1", &tmp_zip.to_string_lossy()])
            .output()
        {
            if list_out.status.success() {
                let listing = String::from_utf8_lossy(&list_out.stdout);
                for entry in listing.lines() {
                    let p = Path::new(entry);
                    if entry.starts_with('/')
                        || entry.starts_with('\\')
                        || p.components().any(|c| matches!(c, std::path::Component::ParentDir))
                    {
                        let _ = fs::remove_file(&tmp_zip);
                        let _ = fs::remove_dir_all(dest_dir);
                        return Err("Güvenlik hatası: Arşivde geçersiz yol (Zip Slip) tespit edildi.".to_string());
                    }
                }
            }
        }
    }

    let status = if cfg!(target_os = "windows") {
        Command::new("tar")
            .args(["-xf", &tmp_zip.to_string_lossy(), "-C", &dest_dir.to_string_lossy()])
            .status()
    } else {
        Command::new("unzip")
            .args(["-oq", &tmp_zip.to_string_lossy(), "-d", &dest_dir.to_string_lossy()])
            .status()
            .or_else(|_| {
                Command::new("bsdtar")
                    .args(["-xf", &tmp_zip.to_string_lossy(), "-C", &dest_dir.to_string_lossy()])
                    .status()
            })
    };

    let _ = fs::remove_file(&tmp_zip);

    // Strip any symlinks extracted inside the extension directory
    #[cfg(unix)]
    fn strip_symlinks(dir: &Path) {
        if let Ok(entries) = fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                if let Ok(meta) = fs::symlink_metadata(&p) {
                    if meta.file_type().is_symlink() {
                        let _ = fs::remove_file(&p);
                    } else if meta.is_dir() {
                        strip_symlinks(&p);
                    }
                }
            }
        }
    }
    #[cfg(unix)]
    strip_symlinks(dest_dir);

    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("Eklenti arşivi çıkarılamadı (çıkış kodu: {s}).")),
        Err(e) => Err(format!("ZIP çıkarıcı (unzip/tar) çalıştırılamadı: {e}")),
    }
}

fn resolve_localized_string(ext_dir: &Path, raw: &str, default_locale: &str) -> String {
    if !raw.starts_with("__MSG_") || !raw.ends_with("__") {
        return raw.to_string();
    }
    let key = &raw[6..raw.len() - 2];
    let candidates = [default_locale, "en", "en_US", "tr"];
    for loc in candidates {
        let msg_path = ext_dir.join("_locales").join(loc).join("messages.json");
        if let Ok(text) = fs::read_to_string(msg_path) {
            if let Ok(json) = serde_json::from_str::<Value>(&text) {
                if let Some(msg) = json
                    .get(key)
                    .and_then(|v| v.get("message"))
                    .and_then(|v| v.as_str())
                {
                    return msg.to_string();
                }
            }
        }
    }
    raw.to_string()
}

pub fn read_extension_manifest(ext_id: &str, ext_dir: &Path) -> Result<InstalledExtensionInfo, String> {
    let manifest_path = ext_dir.join("manifest.json");
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("manifest.json okunamadı: {e}"))?;
    let json: Value = serde_json::from_str(&raw)
        .map_err(|e| format!("manifest.json ayrıştırılamadı: {e}"))?;

    let default_locale = json
        .get("default_locale")
        .and_then(|v| v.as_str())
        .unwrap_or("en");

    let raw_name = json.get("name").and_then(|v| v.as_str()).unwrap_or(ext_id);
    let raw_desc = json.get("description").and_then(|v| v.as_str()).unwrap_or("");
    let version = json
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("1.0.0")
        .to_string();

    let popup_rel_path = json
        .get("action")
        .and_then(|a| a.get("default_popup"))
        .and_then(|v| v.as_str())
        .or_else(|| {
            json.get("browser_action")
                .and_then(|a| a.get("default_popup"))
                .and_then(|v| v.as_str())
        })
        .or_else(|| {
            json.get("options_ui")
                .and_then(|a| a.get("page"))
                .and_then(|v| v.as_str())
        })
        .or_else(|| json.get("options_page").and_then(|v| v.as_str()))
        .map(|s| s.trim_start_matches("./").trim_start_matches('/').to_string());

    let icon_rel_path = json.get("icons").and_then(|icons| {
        ["128", "64", "48", "32", "16"]
            .iter()
            .find_map(|sz| icons.get(*sz).and_then(|v| v.as_str()))
            .map(|s| s.trim_start_matches("./").trim_start_matches('/').to_string())
    });

    let mut content_scripts = Vec::new();
    if let Some(arr) = json.get("content_scripts").and_then(|v| v.as_array()) {
        for rule in arr {
            let matches = rule
                .get("matches")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let js = rule
                .get("js")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let css = rule
                .get("css")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            content_scripts.push(ContentScriptRule { matches, js, css });
        }
    }

    Ok(InstalledExtensionInfo {
        id: ext_id.to_string(),
        name: resolve_localized_string(ext_dir, raw_name, default_locale),
        version,
        description: resolve_localized_string(ext_dir, raw_desc, default_locale),
        path: ext_dir.display().to_string(),
        icon_rel_path,
        popup_rel_path,
        content_scripts,
    })
}

/// Downloads a `.crx` (CRX3) from Chrome Web Store or installs a local `.crx` file path.
pub fn install_crx(input: &str) -> Result<InstalledExtensionInfo, String> {
    let trimmed = input.trim();
    let local_path = Path::new(trimmed);

    if local_path.exists() && local_path.is_file() {
        let raw = fs::read(local_path).map_err(|e| format!("Yerel CRX okunamadı: {e}"))?;
        let zip_bytes = strip_crx_header(&raw)?;
        let raw_stem = local_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("local-ext")
            .to_lowercase();
        let sanitized: String = raw_stem
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(48)
            .collect();
        let safe_stem = if sanitized.is_empty() { "local-ext".to_string() } else { sanitized };
        let ext_id = extract_extension_id(&safe_stem).unwrap_or(safe_stem);
        let dest = extensions_root_dir().join(&ext_id);
        extract_zip_bytes(zip_bytes, &dest)?;
        return read_extension_manifest(&ext_id, &dest);
    }

    let ext_id = extract_extension_id(trimmed)
        .ok_or_else(|| "Geçerli bir Chrome Web Store URL'si veya 32 karakterli Eklenti ID'si girin.".to_string())?;

    let (os_param, os_arch_param) = if cfg!(target_os = "windows") {
        ("win", "x86_64")
    } else if cfg!(target_os = "macos") {
        ("mac", "x86_64")
    } else {
        ("linux", "x86_64")
    };
    let url = format!(
        "https://clients2.google.com/service/update2/crx?response=redirect&os={os_param}&arch=x64&os_arch={os_arch_param}&nacl_arch=x86-64&prod=chromecrx&prodchannel=stable&prodversion=134.0.6998.205&acceptformat=crx2,crx3&x=id%3D{ext_id}%26uc"
    );
    let tmp_crx = extensions_root_dir().join(format!("{ext_id}.crx"));

    let status = Command::new("curl")
        .args([
            "-fsSL",
            "-A",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.6998.205 Safari/537.36",
            "-o",
            &tmp_crx.to_string_lossy(),
            &url,
        ])
        .status()
        .map_err(|e| format!("CRX indirilemedi (curl): {e}"))?;

    if !status.success() {
        let _ = fs::remove_file(&tmp_crx);
        return Err("Chrome Web Store üzerinden CRX paketi indirilemedi.".to_string());
    }

    let raw = fs::read(&tmp_crx).map_err(|e| format!("İndirilen CRX okunamadı: {e}"))?;
    let _ = fs::remove_file(&tmp_crx);

    let zip_bytes = strip_crx_header(&raw)?;
    let dest = extensions_root_dir().join(&ext_id);
    extract_zip_bytes(zip_bytes, &dest)?;
    read_extension_manifest(&ext_id, &dest)
}

pub fn list_installed_extensions() -> Vec<InstalledExtensionInfo> {
    let root = extensions_root_dir();
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() && p.join("manifest.json").exists() {
                let id = entry.file_name().to_string_lossy().to_string();
                if let Ok(info) = read_extension_manifest(&id, &p) {
                    out.push(info);
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn remove_extension(ext_id: &str) -> bool {
    if ext_id.contains("..") || ext_id.contains('/') || ext_id.contains('\\') {
        return false;
    }
    let dir = extensions_root_dir().join(ext_id);
    if dir.exists() {
        fs::remove_dir_all(dir).is_ok()
    } else {
        false
    }
}

fn load_extension_messages_json(ext_dir: &Path) -> String {
    for loc in ["tr", "en", "en_US"] {
        let p = ext_dir.join("_locales").join(loc).join("messages.json");
        if let Ok(text) = fs::read_to_string(p) {
            if serde_json::from_str::<Value>(&text).is_ok() {
                return text;
            }
        }
    }
    "{}".to_string()
}

fn load_extension_manifest_json(ext_dir: &Path, ext_id: &str) -> String {
    let p = ext_dir.join("manifest.json");
    if let Ok(text) = fs::read_to_string(p) {
        if serde_json::from_str::<Value>(&text).is_ok() {
            return text;
        }
    }
    serde_json::json!({ "name": ext_id, "version": "1.0.0", "manifest_version": 3 }).to_string()
}

/// Generates a rich `chrome.*` / `browser.*` WebExtension API shim (`runtime`, `tabs`,
/// `storage`, `i18n`, `permissions`, `commands`, `action`) for content scripts and popup UIs
/// (including Dark Reader's `chrome.runtime.connect` UI protocol).
pub fn chrome_extension_api_shim(ext_id: &str) -> String {
    let ext_dir = extensions_root_dir().join(ext_id);
    let id_json = serde_json::to_string(ext_id).unwrap_or_else(|_| "\"sora-ext\"".to_string());
    let messages_json = load_extension_messages_json(&ext_dir);
    let manifest_json = load_extension_manifest_json(&ext_dir, ext_id);
    format!(
        r#"(function() {{
  window.chrome = window.chrome || {{}};
  const extId = {id_json};
  const prefix = 'sora.ext.' + extId + '.';
  const i18nMessages = {messages_json};
  const manifestObj = {manifest_json};

  const makeEvent = () => {{
    const set = new Set();
    return {{
      addListener: (fn) => {{ if (typeof fn === 'function') set.add(fn); }},
      removeListener: (fn) => {{ set.delete(fn); }},
      hasListener: (fn) => set.has(fn),
      _emit: (...args) => {{ set.forEach((fn) => {{ try {{ fn(...args); }} catch (_) {{}} }}); }}
    }};
  }};

  const defaultDrState = () => {{
    let saved = null;
    try {{ saved = JSON.parse(localStorage.getItem(prefix + 'dr_state') || 'null'); }} catch (_) {{}}
    return Object.assign({{
      isEnabled: true,
      isReady: true,
      isAllowedFileSchemeAccess: true,
      settings: {{
        enabled: true,
        fetchNews: false,
        theme: {{
          mode: 1,
          brightness: 100,
          contrast: 100,
          grayscale: 0,
          sepia: 0,
          useFont: false,
          fontFamily: 'Open Sans',
          textStroke: 0,
          engine: 'dynamicTheme',
          stylesheet: '',
          darkSchemeBackgroundColor: '#181a1b',
          darkSchemeTextColor: '#e8e6e3',
          lightSchemeBackgroundColor: '#dcdad7',
          lightSchemeTextColor: '#181a1b',
          scrollbarColor: 'auto',
          selectionColor: 'auto',
          styleSystemControls: true,
          lightColorScheme: 'Default',
          darkColorScheme: 'Default',
          immediateModify: false
        }},
        presets: [],
        customThemes: [],
        siteList: [],
        siteListEnabled: [],
        enabledByDefault: true,
        enabledFor: [],
        disabledFor: [],
        applyToListedOnly: false,
        changeBrowserTheme: false,
        syncSettings: true,
        syncSitesFixes: false,
        automation: {{ enabled: false, mode: '', behavior: 'OnOff' }},
        time: {{ activation: '18:00', deactivation: '9:00' }},
        location: {{ latitude: null, longitude: null }},
        previewNewDesign: false,
        enableForPDF: true,
        enableForProtectedPages: false,
        enableContextMenus: false,
        detectDarkTheme: false
      }},
      activeTab: {{
        id: 1,
        url: 'https://sora.browser',
        isProtected: false,
        isInDarkList: false,
        isInjected: true,
        isDarkThemeDetected: false
      }},
      fonts: ['Open Sans', 'Inter', 'Roboto', 'Segoe UI', 'Arial', 'Georgia'],
      news: [],
      shortcuts: {{}},
      uiHighlights: [],
      forcedScheme: null,
      colorScheme: {{ isDark: true }},
      devtools: {{ dynamicFixesText: '', filterFixesText: '', staticThemesText: '', hasCustomDynamicFixes: false, hasCustomFilterFixes: false, hasCustomStaticThemes: false }}
    }}, saved || {{}});
  }};

  let drState = defaultDrState();
  const persistDrState = () => {{
    try {{ localStorage.setItem(prefix + 'dr_state', JSON.stringify(drState)); }} catch (_) {{}}
  }};

  const onMessageEv = makeEvent();
  const onConnectEv = makeEvent();

  const emitDrChanges = () => {{
    setTimeout(() => onMessageEv._emit({{ type: 'bg-ui-changes', data: drState }}), 5);
  }};

  const handleExtMessage = (msg, sendBack) => {{
    if (!msg || typeof msg !== 'object') {{
      sendBack({{ data: drState }});
      return;
    }}
    const t = msg.type || '';
    if (t === 'ui-bg-get-data' || t === 'ui-get-data' || t === 'get-data') {{
      sendBack({{ id: msg.id, data: drState }});
    }} else if (t === 'ui-bg-get-devtools-data') {{
      sendBack({{ id: msg.id, data: drState.devtools }});
    }} else if (t === 'ui-bg-subscribe-to-changes') {{
      sendBack({{ id: msg.id, data: drState }});
      emitDrChanges();
    }} else if (t === 'ui-bg-change-settings' || t === 'ui-change-settings' || t === 'change-settings') {{
      drState.settings = Object.assign({{}}, drState.settings, msg.data || {{}});
      if (typeof drState.settings.enabled === 'boolean') drState.isEnabled = drState.settings.enabled;
      persistDrState();
      sendBack({{ id: msg.id, type: 'bg-ui-changes', data: drState }});
      emitDrChanges();
    }} else if (t === 'ui-bg-set-theme' || t === 'ui-set-theme' || t === 'set-theme') {{
      drState.settings.theme = Object.assign({{}}, drState.settings.theme, msg.data || {{}});
      persistDrState();
      sendBack({{ id: msg.id, type: 'bg-ui-changes', data: drState }});
      emitDrChanges();
    }} else if (t === 'ui-bg-toggle-active-tab' || t === 'ui-toggle-active-tab' || t === 'toggle-active-tab') {{
      drState.isEnabled = !drState.isEnabled;
      drState.settings.enabled = drState.isEnabled;
      persistDrState();
      sendBack({{ id: msg.id, type: 'bg-ui-changes', data: drState }});
      emitDrChanges();
    }} else {{
      sendBack({{ id: msg.id, data: drState }});
    }}
  }};

  window.chrome.runtime = Object.assign(window.chrome.runtime || {{}}, {{
    id: extId,
    lastError: null,
    getURL: (p) => '/ext/' + extId + '/' + String(p || '').replace(/^\.?\//, ''),
    getManifest: () => manifestObj,
    getPlatformInfo: (cb) => {{
      const info = {{ os: navigator.platform.toLowerCase().includes('win') ? 'win' : 'linux', arch: 'x86-64' }};
      if (typeof cb === 'function') cb(info);
      return Promise.resolve(info);
    }},
    connect: (connectInfo) => {{
      const portMsg = makeEvent();
      const portDisc = makeEvent();
      const port = {{
        name: (connectInfo && connectInfo.name) || 'sora',
        onMessage: portMsg,
        onDisconnect: portDisc,
        disconnect: () => {{ portDisc._emit(port); }},
        postMessage: (msg) => {{
          setTimeout(() => handleExtMessage(msg, (reply) => portMsg._emit(reply)), 10);
        }}
      }};
      setTimeout(() => portMsg._emit({{ type: 'bg-ui-changes', data: drState }}), 20);
      return port;
    }},
    sendMessage: (msgOrId, maybeMsg, maybeCb) => {{
      let msg = msgOrId;
      let cb = typeof maybeMsg === 'function' ? maybeMsg : maybeCb;
      if (typeof msgOrId === 'string') msg = maybeMsg;
      return new Promise((resolve) => {{
        handleExtMessage(msg, (reply) => {{
          if (typeof cb === 'function') cb(reply);
          resolve(reply);
        }});
      }});
    }},
    onMessage: onMessageEv,
    onConnect: onConnectEv
  }});

  window.chrome.i18n = {{
    getUILanguage: () => (navigator.language || 'en').replace('_', '-'),
    getMessage: (key, subs) => {{
      const entry = i18nMessages && i18nMessages[key];
      let text = entry && typeof entry.message === 'string' ? entry.message : String(key || '');
      if (subs) {{
        const arr = Array.isArray(subs) ? subs : [subs];
        arr.forEach((v, idx) => {{ text = text.replace(new RegExp('\\$' + (idx + 1), 'g'), String(v)); }});
      }}
      return text;
    }}
  }};

  const makeArea = () => ({{
    get: (keys, cb) => {{
      const res = {{}};
      if (keys == null) {{
        for (let i = 0; i < localStorage.length; i++) {{
          const k = localStorage.key(i);
          if (k && k.startsWith(prefix)) {{
            try {{ res[k.slice(prefix.length)] = JSON.parse(localStorage.getItem(k)); }} catch (_) {{}}
          }}
        }}
      }} else {{
        const list = Array.isArray(keys) ? keys : (typeof keys === 'string' ? [keys] : Object.keys(keys || {{}}));
        for (const k of list) {{
          try {{
            const raw = localStorage.getItem(prefix + k);
            if (raw !== null) res[k] = JSON.parse(raw);
            else if (keys && typeof keys === 'object' && !Array.isArray(keys) && k in keys) res[k] = keys[k];
          }} catch (_) {{}}
        }}
      }}
      if (typeof cb === 'function') cb(res);
      return Promise.resolve(res);
    }},
    set: (items, cb) => {{
      for (const [k, v] of Object.entries(items || {{}})) {{
        try {{ localStorage.setItem(prefix + k, JSON.stringify(v)); }} catch (_) {{}}
      }}
      if (typeof cb === 'function') cb();
      return Promise.resolve();
    }},
    remove: (keys, cb) => {{
      const list = Array.isArray(keys) ? keys : [keys];
      for (const k of list) {{
        try {{ localStorage.removeItem(prefix + k); }} catch (_) {{}}
      }}
      if (typeof cb === 'function') cb();
      return Promise.resolve();
    }},
    clear: (cb) => {{
      if (typeof cb === 'function') cb();
      return Promise.resolve();
    }}
  }});

  window.chrome.storage = {{
    local: makeArea(),
    sync: makeArea(),
    managed: makeArea(),
    onChanged: makeEvent()
  }};

  window.chrome.tabs = window.chrome.tabs || {{
    query: (_q, cb) => {{
      const tabs = [{{ id: 1, active: true, currentWindow: true, url: 'https://sora.browser', title: 'Sora' }}];
      if (typeof cb === 'function') cb(tabs);
      return Promise.resolve(tabs);
    }},
    get: (id, cb) => {{
      const tab = {{ id: id || 1, active: true, url: 'https://sora.browser', title: 'Sora' }};
      if (typeof cb === 'function') cb(tab);
      return Promise.resolve(tab);
    }},
    create: (props, cb) => {{
      if (props && props.url) window.open(props.url, '_blank');
      const tab = {{ id: 2, url: (props && props.url) || '' }};
      if (typeof cb === 'function') cb(tab);
      return Promise.resolve(tab);
    }},
    sendMessage: (_tabId, _msg, cb) => {{
      if (typeof cb === 'function') cb({{}});
      return Promise.resolve({{}});
    }},
    onUpdated: makeEvent(),
    onActivated: makeEvent()
  }};

  window.chrome.permissions = window.chrome.permissions || {{
    contains: (_p, cb) => {{ if (typeof cb === 'function') cb(true); return Promise.resolve(true); }},
    request: (_p, cb) => {{ if (typeof cb === 'function') cb(true); return Promise.resolve(true); }},
    remove: (_p, cb) => {{ if (typeof cb === 'function') cb(true); return Promise.resolve(true); }},
    getAll: (cb) => {{ const r = {{ permissions: [], origins: ['<all_urls>'] }}; if (typeof cb === 'function') cb(r); return Promise.resolve(r); }}
  }};

  window.chrome.commands = window.chrome.commands || {{
    getAll: (cb) => {{ if (typeof cb === 'function') cb([]); return Promise.resolve([]); }}
  }};

  window.chrome.extension = window.chrome.extension || {{
    isAllowedFileSchemeAccess: (cb) => {{ if (typeof cb === 'function') cb(true); return Promise.resolve(true); }},
    getURL: window.chrome.runtime.getURL
  }};

  window.chrome.action = window.chrome.action || {{
    setIcon: () => Promise.resolve(),
    setBadgeText: () => Promise.resolve(),
    setBadgeBackgroundColor: () => Promise.resolve()
  }};
  window.chrome.browserAction = window.chrome.browserAction || window.chrome.action;
  window.browser = window.browser || window.chrome;
}})();"#
    )
}

fn url_matches_pattern(url: &str, pattern: &str) -> bool {
    let url_lower = url.to_lowercase();
    if !url_lower.starts_with("http://") && !url_lower.starts_with("https://") {
        return false;
    }
    if pattern == "<all_urls>" || pattern == "*://*/*" {
        return true;
    }
    if pattern == "https://*/*" {
        return url_lower.starts_with("https://");
    }
    if pattern == "http://*/*" {
        return url_lower.starts_with("http://");
    }
    if pattern.starts_with("https://") && !url_lower.starts_with("https://") {
        return false;
    }
    if pattern.starts_with("http://") && !url_lower.starts_with("http://") {
        return false;
    }
    let url_host = url_lower
        .split("://")
        .nth(1)
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    let clean = pattern
        .trim_start_matches("*://")
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let host_pat = clean.split('/').next().unwrap_or("").to_lowercase();
    if host_pat.is_empty() || url_host.is_empty() {
        return false;
    }
    if host_pat == "*" {
        return true;
    }
    if let Some(suffix) = host_pat.strip_prefix("*.") {
        url_host == suffix || url_host.ends_with(&format!(".{suffix}"))
    } else {
        url_host == host_pat
    }
}

/// Builds a combined JS + CSS injection payload for all installed extensions matching `url`.
pub fn build_content_scripts_bundle_for_url(url: &str) -> String {
    let mut bundle = String::new();
    for ext in list_installed_extensions() {
        let ext_dir = PathBuf::from(&ext.path);
        let Ok(canon_root) = fs::canonicalize(&ext_dir) else {
            continue;
        };
        for rule in &ext.content_scripts {
            if !rule.matches.iter().any(|m| url_matches_pattern(url, m)) {
                continue;
            }
            bundle.push_str(&chrome_extension_api_shim(&ext.id));
            bundle.push('\n');
            for css_rel in &rule.css {
                if Path::new(css_rel).is_absolute() {
                    continue;
                }
                if let Ok(canon_file) = fs::canonicalize(ext_dir.join(css_rel)) {
                    if canon_file.starts_with(&canon_root) {
                        if let Ok(css) = fs::read_to_string(&canon_file) {
                            let css_json = serde_json::to_string(&css).unwrap_or_default();
                            bundle.push_str(&format!(
                                "(function(){{const s=document.createElement('style');s.textContent={css_json};(document.head||document.documentElement).appendChild(s);}})();\n"
                            ));
                        }
                    }
                }
            }
            for js_rel in &rule.js {
                if Path::new(js_rel).is_absolute() {
                    continue;
                }
                if let Ok(canon_file) = fs::canonicalize(ext_dir.join(js_rel)) {
                    if canon_file.starts_with(&canon_root) {
                        if let Ok(js) = fs::read_to_string(&canon_file) {
                            bundle.push_str("try {\n");
                            bundle.push_str(&js);
                            bundle.push_str("\n} catch (_) {}\n");
                        }
                    }
                }
            }
        }
    }
    bundle
}

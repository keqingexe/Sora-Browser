//! 1-Click Cross-Browser Profile Importer (Chrome, Brave, Firefox, Zen, Edge, Chromium, Vivaldi, Opera)
//!
//! Safely copies SQLite files to a temp path before reading so importing works even while
//! the source browser is currently open.

use crate::SqliteStorage;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedBrowser {
    pub id: String,
    pub name: String,
    pub kind: String, // "chromium" | "firefox"
    pub profile_path: String,
    pub has_bookmarks: bool,
    pub has_history: bool,
    pub has_cookies: bool,
    pub has_passwords: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedBookmark {
    pub title: String,
    pub url: String,
    pub folder: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedCookie {
    pub host: String,
    pub name: String,
    pub value: String,
    pub path: String,
    pub is_secure: bool,
    pub is_http_only: bool,
    /// -1 = unspecified, 0 = none (no_restriction), 1 = lax, 2 = strict
    #[serde(default = "default_same_site")]
    pub same_site: i32,
    /// Unix timestamp in seconds; 0 = session cookie
    #[serde(default)]
    pub expiry_unix_secs: i64,
}

fn default_same_site() -> i32 {
    -1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserImportReport {
    pub browser_name: String,
    pub bookmarks_imported: usize,
    pub history_imported: usize,
    pub cookies_imported: usize,
    pub passwords_imported: usize,
    pub bookmarks: Vec<ImportedBookmark>,
    pub cookies: Vec<ImportedCookie>,
}

fn find_firefox_default_profile(profiles_root: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(profiles_root).ok()?;
    let mut best: Option<PathBuf> = None;
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() || !p.join("places.sqlite").exists() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.contains("default-release")
            || name.contains("default-default")
            || name.contains("default (release)")
        {
            return Some(p);
        }
        if name.contains("default") || best.is_none() {
            best = Some(p);
        }
    }
    best
}

fn chromium_cookies_path(profile: &Path) -> Option<PathBuf> {
    let p1 = profile.join("Cookies");
    if p1.exists() {
        return Some(p1);
    }
    let p2 = profile.join("Network").join("Cookies");
    if p2.exists() {
        return Some(p2);
    }
    None
}

#[cfg(target_os = "linux")]
fn is_browser_installed_linux(bins: &[&str], desktop_files: &[&str], flatpak_id: Option<&str>) -> bool {
    // 1. Check PATH & common binary locations
    let path_env = std::env::var("PATH").unwrap_or_default();
    for bin in bins {
        if bin.starts_with('/') {
            if Path::new(bin).is_file() {
                return true;
            }
            continue;
        }
        for dir in path_env.split(':').filter(|d| !d.is_empty()) {
            if Path::new(dir).join(bin).is_file() {
                return true;
            }
        }
    }
    // 2. Check .desktop entries (system, user, Flatpak exports)
    let home = std::env::var("HOME").unwrap_or_default();
    let app_dirs = [
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        PathBuf::from(&home).join(".local/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        PathBuf::from(&home).join(".local/share/flatpak/exports/share/applications"),
    ];
    for dir in &app_dirs {
        for df in desktop_files {
            if dir.join(df).is_file() {
                return true;
            }
        }
        if let Some(fp) = flatpak_id {
            if dir.join(format!("{fp}.desktop")).is_file() {
                return true;
            }
        }
    }
    // 3. Check Flatpak installation directory directly
    if let Some(fp) = flatpak_id {
        if Path::new("/var/lib/flatpak/app").join(fp).is_dir()
            || PathBuf::from(&home).join(".local/share/flatpak/app").join(fp).is_dir()
        {
            return true;
        }
    }
    false
}

pub fn detect_installed_browsers() -> Vec<DetectedBrowser> {
    let mut out = Vec::new();
    let mut candidates: Vec<(&str, &str, &str, PathBuf)> = Vec::new();

    #[cfg(target_os = "linux")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let h = PathBuf::from(&home);
            let cfg = h.join(".config");
            let fp_root = h.join(".var/app");

            // Chromium-family browsers: (id, name, bins, desktop_files, flatpak_id, profile_paths)
            let chromium_specs: &[(&str, &str, &[&str], &[&str], Option<&str>, Vec<PathBuf>)] = &[
                (
                    "chrome",
                    "Google Chrome",
                    &["google-chrome", "google-chrome-stable", "/opt/google/chrome/chrome"],
                    &["google-chrome.desktop"],
                    Some("com.google.Chrome"),
                    vec![
                        cfg.join("google-chrome/Default"),
                        fp_root.join("com.google.Chrome/config/google-chrome/Default"),
                    ],
                ),
                (
                    "chrome-beta",
                    "Google Chrome Beta",
                    &["google-chrome-beta"],
                    &["google-chrome-beta.desktop"],
                    None,
                    vec![cfg.join("google-chrome-beta/Default")],
                ),
                (
                    "brave",
                    "Brave Browser",
                    &["brave", "brave-browser", "brave-bin", "/opt/brave.com/brave/brave"],
                    &["brave-browser.desktop", "brave-bin.desktop"],
                    Some("com.brave.Browser"),
                    vec![
                        cfg.join("BraveSoftware/Brave-Browser/Default"),
                        fp_root.join("com.brave.Browser/config/BraveSoftware/Brave-Browser/Default"),
                    ],
                ),
                (
                    "chromium",
                    "Chromium",
                    &["chromium", "chromium-browser"],
                    &["chromium.desktop", "chromium-browser.desktop"],
                    Some("org.chromium.Chromium"),
                    vec![
                        cfg.join("chromium/Default"),
                        fp_root.join("org.chromium.Chromium/config/chromium/Default"),
                    ],
                ),
                (
                    "edge",
                    "Microsoft Edge",
                    &["microsoft-edge", "microsoft-edge-stable", "/opt/microsoft/msedge/msedge"],
                    &["microsoft-edge.desktop"],
                    Some("com.microsoft.Edge"),
                    vec![
                        cfg.join("microsoft-edge/Default"),
                        fp_root.join("com.microsoft.Edge/config/microsoft-edge/Default"),
                    ],
                ),
                (
                    "vivaldi",
                    "Vivaldi",
                    &["vivaldi", "vivaldi-stable", "/opt/vivaldi/vivaldi"],
                    &["vivaldi-stable.desktop", "vivaldi.desktop"],
                    Some("com.vivaldi.Vivaldi"),
                    vec![
                        cfg.join("vivaldi/Default"),
                        fp_root.join("com.vivaldi.Vivaldi/config/vivaldi/Default"),
                    ],
                ),
                (
                    "opera",
                    "Opera",
                    &["opera", "/usr/lib/opera/opera"],
                    &["opera.desktop"],
                    Some("com.opera.Opera"),
                    vec![
                        cfg.join("opera"),
                        fp_root.join("com.opera.Opera/config/opera"),
                    ],
                ),
                (
                    "thorium",
                    "Thorium Browser",
                    &["thorium-browser", "thorium"],
                    &["thorium-browser.desktop"],
                    None,
                    vec![cfg.join("thorium/Default")],
                ),
                (
                    "helium",
                    "Helium Browser",
                    &["helium", "helium-browser"],
                    &["helium.desktop", "helium-browser.desktop"],
                    None,
                    vec![cfg.join("helium/Default"), cfg.join("net.imput.helium/Default")],
                ),
            ];

            for (id, name, bins, desktops, fp, paths) in chromium_specs {
                if !is_browser_installed_linux(bins, desktops, *fp) {
                    continue;
                }
                if let Some(p) = paths.iter().find(|p| p.is_dir()) {
                    candidates.push((id, name, "chromium", p.clone()));
                }
            }

            // Gecko / Firefox-family browsers
            let gecko_specs: &[(&str, &str, &[&str], &[&str], Option<&str>, Vec<PathBuf>)] = &[
                (
                    "firefox",
                    "Mozilla Firefox",
                    &["firefox", "firefox-esr", "/usr/lib/firefox/firefox"],
                    &["firefox.desktop", "firefox-esr.desktop"],
                    Some("org.mozilla.firefox"),
                    vec![
                        cfg.join("mozilla/firefox"),
                        h.join(".mozilla/firefox"),
                        fp_root.join("org.mozilla.firefox/.mozilla/firefox"),
                    ],
                ),
                (
                    "zen",
                    "Zen Browser",
                    &["zen-browser", "zen", "/opt/zen-browser-bin/zen-bin"],
                    &["zen.desktop", "zen-browser.desktop"],
                    Some("app.zen_browser.zen"),
                    vec![
                        cfg.join("zen"),
                        h.join(".zen"),
                        fp_root.join("app.zen_browser.zen/.zen"),
                    ],
                ),
                (
                    "librewolf",
                    "LibreWolf",
                    &["librewolf"],
                    &["librewolf.desktop"],
                    Some("io.gitlab.librewolf-community"),
                    vec![
                        h.join(".librewolf"),
                        cfg.join("librewolf"),
                        fp_root.join("io.gitlab.librewolf-community/.librewolf"),
                    ],
                ),
                (
                    "floorp",
                    "Floorp",
                    &["floorp"],
                    &["floorp.desktop"],
                    Some("one.ablaze.floorp"),
                    vec![
                        h.join(".floorp"),
                        cfg.join("floorp"),
                        fp_root.join("one.ablaze.floorp/.floorp"),
                    ],
                ),
                (
                    "waterfox",
                    "Waterfox",
                    &["waterfox", "waterfox-g", "waterfox-current"],
                    &["waterfox.desktop", "waterfox-g.desktop"],
                    Some("net.waterfox.waterfox"),
                    vec![
                        h.join(".waterfox"),
                        cfg.join("waterfox"),
                        fp_root.join("net.waterfox.waterfox/.waterfox"),
                    ],
                ),
                (
                    "mullvad",
                    "Mullvad Browser",
                    &["mullvad-browser"],
                    &["mullvad-browser.desktop"],
                    None,
                    vec![h.join(".mullvad-browser"), cfg.join("mullvad-browser")],
                ),
            ];

            for (id, name, bins, desktops, fp, roots) in gecko_specs {
                if !is_browser_installed_linux(bins, desktops, *fp) {
                    continue;
                }
                if let Some(prof) = roots.iter().find_map(|r| find_firefox_default_profile(r)) {
                    candidates.push((id, name, "firefox", prof));
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let l = PathBuf::from(local);
            candidates.push(("chrome", "Google Chrome", "chromium", l.join("Google\\Chrome\\User Data\\Default")));
            candidates.push(("brave", "Brave Browser", "chromium", l.join("BraveSoftware\\Brave-Browser\\User Data\\Default")));
            candidates.push(("edge", "Microsoft Edge", "chromium", l.join("Microsoft\\Edge\\User Data\\Default")));
            candidates.push(("chromium", "Chromium", "chromium", l.join("Chromium\\User Data\\Default")));
            candidates.push(("vivaldi", "Vivaldi", "chromium", l.join("Vivaldi\\User Data\\Default")));
        }
        if let Ok(roaming) = std::env::var("APPDATA") {
            let r = PathBuf::from(roaming);
            candidates.push(("opera", "Opera", "chromium", r.join("Opera Software\\Opera Stable")));
            if let Some(ff) = find_firefox_default_profile(&r.join("Mozilla\\Firefox\\Profiles")) {
                candidates.push(("firefox", "Mozilla Firefox", "firefox", ff));
            }
            if let Some(zen) = find_firefox_default_profile(&r.join("zen\\Profiles")) {
                candidates.push(("zen", "Zen Browser", "firefox", zen));
            }
        }
    }

    for (id, name, kind, path) in candidates {
        if !path.is_dir() {
            continue;
        }
        let (has_bookmarks, has_history, has_cookies, has_passwords) = if kind == "firefox" {
            (
                path.join("places.sqlite").exists(),
                path.join("places.sqlite").exists(),
                path.join("cookies.sqlite").exists(),
                path.join("logins.json").exists(),
            )
        } else {
            (
                path.join("Bookmarks").exists(),
                path.join("History").exists(),
                chromium_cookies_path(&path).is_some(),
                path.join("Login Data").exists(),
            )
        };
        if has_bookmarks || has_history || has_cookies || has_passwords {
            out.push(DetectedBrowser {
                id: id.to_string(),
                name: name.to_string(),
                kind: kind.to_string(),
                profile_path: path.display().to_string(),
                has_bookmarks,
                has_history,
                has_cookies,
                has_passwords,
            });
        }
    }
    out
}

fn copy_sqlite_temp(src: &Path, tag: &str) -> Option<PathBuf> {
    if !src.exists() {
        return None;
    }
    let tmp_dir = crate::resolve_user_data_dir().join(".import_tmp");
    let _ = fs::create_dir_all(&tmp_dir);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp_dir, fs::Permissions::from_mode(0o700));
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dst = tmp_dir.join(format!("magpie_imp_{tag}_{ts}.sqlite"));
    fs::copy(src, &dst).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dst, fs::Permissions::from_mode(0o600));
    }
    // Also copy SQLite WAL/SHM sidecars if present so recent data isn't lost
    for ext in ["-wal", "-shm"] {
        let sidecar_src = PathBuf::from(format!("{}{ext}", src.display()));
        if sidecar_src.exists() {
            let sidecar_dst = PathBuf::from(format!("{}{ext}", dst.display()));
            if fs::copy(&sidecar_src, &sidecar_dst).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&sidecar_dst, fs::Permissions::from_mode(0o600));
                }
            }
        }
    }
    Some(dst)
}

fn remove_sqlite_temp(tmp: &Path) {
    let _ = fs::remove_file(tmp);
    for ext in ["-wal", "-shm"] {
        let sidecar = PathBuf::from(format!("{}{ext}", tmp.display()));
        let _ = fs::remove_file(sidecar);
    }
}

fn extract_host(url: &str) -> String {
    let trimmed = url
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let host = trimmed
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    host.trim_start_matches("www.").to_lowercase()
}

fn collect_chromium_bookmarks(node: &Value, folder: &str, out: &mut Vec<ImportedBookmark>) {
    let Some(obj) = node.as_object() else { return };
    let node_type = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let name = obj.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
    if node_type == "url" {
        if let Some(url) = obj.get("url").and_then(|v| v.as_str()) {
            if url.starts_with("http://") || url.starts_with("https://") {
                out.push(ImportedBookmark {
                    title: if name.is_empty() { url.to_string() } else { name.to_string() },
                    url: url.to_string(),
                    folder: folder.to_string(),
                });
            }
        }
    } else if let Some(children) = obj.get("children").and_then(|v| v.as_array()) {
        for child in children {
            collect_chromium_bookmarks(child, folder, out);
        }
    }
}

/// Validates and normalizes an imported cookie so CEF accepts it cleanly without
/// corrupting strict sites like Google (`__Host-`, `__Secure-`, `SameSite=None`).
fn sanitize_cookie(mut c: ImportedCookie, now_unix: i64) -> Option<ImportedCookie> {
    c.host = c.host.trim().to_string();
    c.name = c.name.trim().to_string();
    if c.host.is_empty() || c.name.is_empty() || c.value.is_empty() {
        return None;
    }
    if c.path.trim().is_empty() {
        c.path = "/".to_string();
    }
    // Skip already-expired persistent cookies (prevents poisoning active sessions)
    if c.expiry_unix_secs > 0 && c.expiry_unix_secs <= now_unix {
        return None;
    }
    // RFC 6265bis cookie prefix invariants
    if c.name.starts_with("__Secure-") && !c.is_secure {
        return None;
    }
    if c.name.starts_with("__Host-") {
        if !c.is_secure || c.path != "/" {
            return None;
        }
        // __Host- cookies MUST be host-only (no leading dot)
        c.host = c.host.trim_start_matches('.').to_string();
    }
    // Skip cross-engine browser-bound auth state cookies on accounts.google.com
    // that trigger Google's `CookieMismatch` error when imported from Gecko into Chromium.
    let host_lower = c.host.trim_start_matches('.').to_ascii_lowercase();
    if host_lower == "accounts.google.com"
        && matches!(
            c.name.as_str(),
            "GAPS" | "__Host-GAPS" | "LSID" | "__Host-1PLSID" | "__Host-3PLSID"
        )
    {
        return None;
    }
    // Modern Chromium rejects SameSite=None without Secure
    if c.same_site == 0 && !c.is_secure {
        c.same_site = -1;
    }
    Some(c)
}

/// Decrypts Firefox / Zen Browser `logins.json` using an isolated child process calling
/// system `libnss3.so` (`NSS_Init` + `PK11SDR_Decrypt`) on a 0700 temp copy of the profile.
/// Running in a child process guarantees zero interference with CEF's in-process NSS state.
#[cfg(target_os = "linux")]
fn decrypt_firefox_logins(profile: &Path) -> Vec<(String, String, String)> {
    let logins_src = profile.join("logins.json");
    let key4_src = profile.join("key4.db");
    if !logins_src.exists() || !key4_src.exists() {
        return Vec::new();
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp_dir = crate::resolve_user_data_dir()
        .join(".import_tmp")
        .join(format!("ff_nss_{ts}"));
    if fs::create_dir_all(&tmp_dir).is_err() {
        return Vec::new();
    }
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp_dir, fs::Permissions::from_mode(0o700));
    }
    for fname in ["logins.json", "key4.db", "key4.db-wal", "key4.db-shm", "cert9.db", "pkcs11.txt"] {
        let src = profile.join(fname);
        if src.exists() {
            let _ = fs::copy(&src, tmp_dir.join(fname));
        }
    }

    const PY_SCRIPT: &str = r#"
import base64, ctypes, json, os, sys

prof = sys.argv[1]
class SECItem(ctypes.Structure):
    _fields_ = [("type", ctypes.c_uint), ("data", ctypes.c_void_p), ("len", ctypes.c_uint)]

nss = None
for lib in ("libnss3.so", "/usr/lib/libnss3.so", "/usr/lib/x86_64-linux-gnu/libnss3.so", "/usr/lib64/libnss3.so"):
    try:
        nss = ctypes.CDLL(lib)
        break
    except OSError:
        continue
if nss is None:
    print("[]")
    sys.exit(0)

nss.NSS_Init.argtypes = [ctypes.c_char_p]
nss.NSS_Init.restype = ctypes.c_int
nss.PK11_GetInternalKeySlot.restype = ctypes.c_void_p
nss.PK11_Authenticate.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p]
nss.PK11_Authenticate.restype = ctypes.c_int
nss.PK11SDR_Decrypt.argtypes = [ctypes.POINTER(SECItem), ctypes.POINTER(SECItem), ctypes.c_void_p]
nss.PK11SDR_Decrypt.restype = ctypes.c_int
nss.SECITEM_ZfreeItem.argtypes = [ctypes.POINTER(SECItem), ctypes.c_int]
nss.NSS_Shutdown.restype = ctypes.c_int

if nss.NSS_Init(("sql:" + prof).encode("utf-8")) != 0:
    print("[]")
    sys.exit(0)

slot = nss.PK11_GetInternalKeySlot()
if slot:
    nss.PK11_Authenticate(slot, 1, None)

def decrypt_b64(b64_str):
    if not b64_str:
        return ""
    raw = base64.b64decode(b64_str)
    buf = ctypes.create_string_buffer(raw, len(raw))
    inp = SECItem(0, ctypes.cast(buf, ctypes.c_void_p), len(raw))
    out = SECItem(0, None, 0)
    if nss.PK11SDR_Decrypt(ctypes.byref(inp), ctypes.byref(out), None) != 0:
        return ""
    try:
        data = ctypes.string_at(out.data, out.len)
        return data.decode("utf-8", errors="ignore")
    finally:
        nss.SECITEM_ZfreeItem(ctypes.byref(out), 0)

results = []
try:
    with open(os.path.join(prof, "logins.json"), "r", encoding="utf-8") as f:
        doc = json.load(f)
    for item in doc.get("logins", []):
        origin = item.get("hostname") or item.get("origin") or ""
        u = decrypt_b64(item.get("encryptedUsername", ""))
        p = decrypt_b64(item.get("encryptedPassword", ""))
        if origin and p:
            results.append({"origin": origin, "username": u, "password": p})
except Exception:
    pass

nss.NSS_Shutdown()
print(json.dumps(results))
"#;

    let mut out = Vec::new();
    if let Ok(output) = std::process::Command::new("python3")
        .args(["-c", PY_SCRIPT, &tmp_dir.to_string_lossy()])
        .output()
    {
        if output.status.success() {
            if let Ok(arr) = serde_json::from_slice::<Vec<Value>>(&output.stdout) {
                for item in arr {
                    let origin = item.get("origin").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    let user = item.get("username").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    let pass = item.get("password").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    if !origin.is_empty() && !pass.is_empty() {
                        out.push((origin, user, pass));
                    }
                }
            }
        }
    }
    let _ = fs::remove_dir_all(&tmp_dir);
    out
}

/// Decrypts Chromium Linux `v10` ("peanuts") / `v11` (libsecret) password blobs in-process
/// via `libcrypto.so` (`EVP_aes_128_cbc`) so keys NEVER appear in `/proc/<pid>/cmdline`.
#[cfg(target_os = "linux")]
fn decrypt_chromium_linux_logins(db_path: &Path, browser_id: &str) -> Vec<(String, String, String)> {
    const PY_SCRIPT: &str = r#"
import ctypes, hashlib, json, sqlite3, subprocess, sys

db_path, browser_id = sys.argv[1], sys.argv[2]

def get_keyring_secret(bid):
    apps = {
        "chrome": ["chrome"],
        "brave": ["brave"],
        "chromium": ["chromium"],
        "edge": ["microsoft-edge", "edge"],
        "vivaldi": ["vivaldi"],
        "opera": ["opera"],
    }.get(bid, [bid])
    for app in apps:
        try:
            r = subprocess.run(
                ["secret-tool", "lookup", "application", app],
                capture_output=True, text=True, timeout=2
            )
            if r.returncode == 0 and r.stdout.strip():
                return r.stdout.strip().encode("utf-8")
        except Exception:
            pass
    return None

libcrypto = None
for lib in ("libcrypto.so.3", "libcrypto.so.1.1", "libcrypto.so", "/usr/lib/x86_64-linux-gnu/libcrypto.so.3", "/usr/lib64/libcrypto.so.3"):
    try:
        libcrypto = ctypes.CDLL(lib)
        break
    except OSError:
        continue

if libcrypto is not None:
    libcrypto.EVP_CIPHER_CTX_new.restype = ctypes.c_void_p
    libcrypto.EVP_CIPHER_CTX_free.argtypes = [ctypes.c_void_p]
    libcrypto.EVP_aes_128_cbc.restype = ctypes.c_void_p
    libcrypto.EVP_DecryptInit_ex.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_char_p, ctypes.c_char_p]
    libcrypto.EVP_DecryptInit_ex.restype = ctypes.c_int
    libcrypto.EVP_DecryptUpdate.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.POINTER(ctypes.c_int), ctypes.c_char_p, ctypes.c_int]
    libcrypto.EVP_DecryptUpdate.restype = ctypes.c_int
    libcrypto.EVP_DecryptFinal_ex.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.POINTER(ctypes.c_int)]
    libcrypto.EVP_DecryptFinal_ex.restype = ctypes.c_int

key_v10 = hashlib.pbkdf2_hmac("sha1", b"peanuts", b"saltysalt", 1, 16)
sec_v11 = get_keyring_secret(browser_id)
key_v11 = hashlib.pbkdf2_hmac("sha1", sec_v11, b"saltysalt", 1, 16) if sec_v11 else None
iv = b" " * 16

def dec_aes_cbc(blob, key):
    if libcrypto is None or not key or len(blob) <= 3:
        return ""
    ct = blob[3:]
    ctx = libcrypto.EVP_CIPHER_CTX_new()
    if not ctx:
        return ""
    try:
        if libcrypto.EVP_DecryptInit_ex(ctx, libcrypto.EVP_aes_128_cbc(), None, key, iv) != 1:
            return ""
        out_buf = ctypes.create_string_buffer(len(ct) + 32)
        out_len1 = ctypes.c_int(0)
        if libcrypto.EVP_DecryptUpdate(ctx, out_buf, ctypes.byref(out_len1), ct, len(ct)) != 1:
            return ""
        out_len2 = ctypes.c_int(0)
        tail_ptr = ctypes.cast(ctypes.addressof(out_buf) + out_len1.value, ctypes.c_char_p)
        if libcrypto.EVP_DecryptFinal_ex(ctx, tail_ptr, ctypes.byref(out_len2)) != 1:
            return ""
        raw_pt = out_buf.raw[:out_len1.value + out_len2.value]
        s = raw_pt.decode("utf-8", errors="ignore")
        if s and all(ord(c) >= 32 or c in "\t" for c in s):
            return s
    except Exception:
        pass
    finally:
        libcrypto.EVP_CIPHER_CTX_free(ctx)
    return ""

results = []
try:
    conn = sqlite3.connect(db_path)
    cur = conn.execute("SELECT origin_url, username_value, password_value FROM logins WHERE origin_url != '' LIMIT 500")
    for origin, user, pw in cur.fetchall():
        if not pw:
            continue
        if isinstance(pw, str):
            pw_str = pw
        elif pw.startswith(b"v10"):
            pw_str = dec_aes_cbc(pw, key_v10)
        elif pw.startswith(b"v11"):
            pw_str = dec_aes_cbc(pw, key_v11)
        elif pw.startswith(b"v20"):
            pw_str = ""
        else:
            pw_str = pw.decode("utf-8", errors="ignore")
        if pw_str and all(ord(c) >= 32 for c in pw_str):
            results.append({"origin": origin, "username": user or "", "password": pw_str})
    conn.close()
except Exception:
    pass

print(json.dumps(results))
"#;

    let mut out = Vec::new();
    if let Ok(output) = std::process::Command::new("python3")
        .args(["-c", PY_SCRIPT, &db_path.to_string_lossy(), browser_id])
        .output()
    {
        if output.status.success() {
            if let Ok(arr) = serde_json::from_slice::<Vec<Value>>(&output.stdout) {
                for item in arr {
                    let origin = item.get("origin").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    let user = item.get("username").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    let pass = item.get("password").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    if !origin.is_empty() && !pass.is_empty() {
                        out.push((origin, user, pass));
                    }
                }
            }
        }
    }
    out
}

pub fn import_from_browser(
    storage: &SqliteStorage,
    browser_id: &str,
) -> Result<BrowserImportReport, String> {
    let browsers = detect_installed_browsers();
    let target = browsers
        .into_iter()
        .find(|b| b.id == browser_id)
        .ok_or_else(|| format!("Tarayıcı profili bulunamadı: {browser_id}"))?;

    let profile = PathBuf::from(&target.profile_path);
    let mut bookmarks_out: Vec<ImportedBookmark> = Vec::new();
    let mut cookies_out: Vec<ImportedCookie> = Vec::new();
    let mut seen_cookies: std::collections::HashSet<(String, String, String)> =
        std::collections::HashSet::new();
    let mut history_imported = 0usize;
    let mut passwords_imported = 0usize;
    let folder_default = "Genel".to_string();
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    if target.kind == "chromium" {
        // 1. Bookmarks JSON
        let bm_path = profile.join("Bookmarks");
        if let Ok(raw) = fs::read_to_string(&bm_path) {
            if let Ok(json) = serde_json::from_str::<Value>(&raw) {
                if let Some(roots) = json.get("roots").and_then(|v| v.as_object()) {
                    for (_k, root_node) in roots {
                        collect_chromium_bookmarks(root_node, &folder_default, &mut bookmarks_out);
                    }
                }
            }
        }

        // 2. History SQLite
        if let Some(tmp) = copy_sqlite_temp(&profile.join("History"), "chr_hist") {
            if let Ok(conn) = Connection::open(&tmp) {
                if let Ok(mut stmt) = conn.prepare(
                    "SELECT url, title FROM urls WHERE url LIKE 'http%' ORDER BY last_visit_time DESC LIMIT 250",
                ) {
                    if let Ok(rows) = stmt.query_map([], |row| {
                        Ok((
                            row.get::<_, String>(0).unwrap_or_default(),
                            row.get::<_, String>(1).unwrap_or_default(),
                        ))
                    }) {
                        for row in rows.flatten() {
                            let host = extract_host(&row.0);
                            if !host.is_empty() && storage.record_visit(&row.0, &host, &row.1).is_ok() {
                                history_imported += 1;
                            }
                        }
                    }
                }
            }
            remove_sqlite_temp(&tmp);
        }

        // 3. Plaintext Cookies SQLite (non-OS-keychain entries)
        if let Some(c_src) = chromium_cookies_path(&profile) {
            if let Some(tmp) = copy_sqlite_temp(&c_src, "chr_cook") {
                if let Ok(conn) = Connection::open(&tmp) {
                    if let Ok(mut stmt) = conn.prepare(
                        "SELECT host_key, name, value, path, is_secure, is_httponly, COALESCE(samesite, -1), COALESCE(expires_utc, 0) FROM cookies WHERE value != '' ORDER BY last_access_utc DESC LIMIT 5000",
                    ) {
                        if let Ok(rows) = stmt.query_map([], |row| {
                            let expires_utc = row.get::<_, i64>(7).unwrap_or(0);
                            let expiry_unix_secs = if expires_utc > 0 {
                                (expires_utc / 1_000_000) - 11_644_473_600
                            } else {
                                0
                            };
                            Ok(ImportedCookie {
                                host: row.get::<_, String>(0).unwrap_or_default(),
                                name: row.get::<_, String>(1).unwrap_or_default(),
                                value: row.get::<_, String>(2).unwrap_or_default(),
                                path: row.get::<_, String>(3).unwrap_or_else(|_| "/".to_string()),
                                is_secure: row.get::<_, i64>(4).unwrap_or(0) != 0,
                                is_http_only: row.get::<_, i64>(5).unwrap_or(0) != 0,
                                same_site: row.get::<_, i32>(6).unwrap_or(-1),
                                expiry_unix_secs,
                            })
                        }) {
                            for c in rows.flatten() {
                                if let Some(clean) = sanitize_cookie(c, now_unix) {
                                    let key = (clean.host.clone(), clean.path.clone(), clean.name.clone());
                                    if seen_cookies.insert(key) {
                                        cookies_out.push(clean);
                                    }
                                }
                            }
                        }
                    }
                }
                remove_sqlite_temp(&tmp);
            }
        }

        // 4. Login Data entries (plaintext + Linux v10/v11 decryption)
        if let Some(tmp) = copy_sqlite_temp(&profile.join("Login Data"), "chr_pw") {
            #[cfg(target_os = "linux")]
            {
                let decrypted = decrypt_chromium_linux_logins(&tmp, &target.id);
                for (origin, user, pw_str) in decrypted {
                    let domain = crate::extract_root_domain(&origin);
                    let save_origin = if domain.is_empty() { origin } else { domain };
                    if storage.save_password(&save_origin, &user, &pw_str).is_ok() {
                        passwords_imported += 1;
                    }
                }
            }
            if passwords_imported == 0 {
                if let Ok(conn) = Connection::open(&tmp) {
                    if let Ok(mut stmt) = conn.prepare(
                        "SELECT origin_url, username_value, password_value FROM logins WHERE origin_url != '' AND username_value != '' LIMIT 300",
                    ) {
                        if let Ok(rows) = stmt.query_map([], |row| {
                            let origin = row.get::<_, String>(0).unwrap_or_default();
                            let user = row.get::<_, String>(1).unwrap_or_default();
                            let pw_bytes = row.get::<_, Vec<u8>>(2).unwrap_or_default();
                            Ok((origin, user, pw_bytes))
                        }) {
                            for (origin, user, pw_bytes) in rows.flatten() {
                                if pw_bytes.is_empty()
                                    || pw_bytes.starts_with(b"v10")
                                    || pw_bytes.starts_with(b"v11")
                                    || pw_bytes.starts_with(b"v20")
                                {
                                    continue;
                                }
                                if let Ok(pw_str) = String::from_utf8(pw_bytes) {
                                    if !pw_str.trim().is_empty()
                                        && pw_str.chars().all(|c| !c.is_control())
                                    {
                                        let domain = crate::extract_root_domain(&origin);
                                        let save_origin = if domain.is_empty() { origin } else { domain };
                                        if storage.save_password(&save_origin, &user, &pw_str).is_ok() {
                                            passwords_imported += 1;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            remove_sqlite_temp(&tmp);
        }
    } else {
        // Firefox / Zen Browser
        if let Some(tmp) = copy_sqlite_temp(&profile.join("places.sqlite"), "ff_places") {
            if let Ok(conn) = Connection::open(&tmp) {
                // 1. Bookmarks
                if let Ok(mut stmt) = conn.prepare(
                    "SELECT COALESCE(b.title, p.title, p.url), p.url FROM moz_bookmarks b JOIN moz_places p ON b.fk = p.id WHERE b.type = 1 AND p.url LIKE 'http%' LIMIT 500",
                ) {
                    if let Ok(rows) = stmt.query_map([], |row| {
                        Ok(ImportedBookmark {
                            title: row.get::<_, String>(0).unwrap_or_default(),
                            url: row.get::<_, String>(1).unwrap_or_default(),
                            folder: folder_default.clone(),
                        })
                    }) {
                        for bm in rows.flatten() {
                            if !bm.url.is_empty() {
                                bookmarks_out.push(bm);
                            }
                        }
                    }
                }
                // 2. History
                if let Ok(mut stmt) = conn.prepare(
                    "SELECT url, COALESCE(title, url) FROM moz_places WHERE visit_count > 0 AND url LIKE 'http%' ORDER BY last_visit_date DESC LIMIT 250",
                ) {
                    if let Ok(rows) = stmt.query_map([], |row| {
                        Ok((
                            row.get::<_, String>(0).unwrap_or_default(),
                            row.get::<_, String>(1).unwrap_or_default(),
                        ))
                    }) {
                        for (url, title) in rows.flatten() {
                            let host = extract_host(&url);
                            if !host.is_empty() && storage.record_visit(&url, &host, &title).is_ok() {
                                history_imported += 1;
                            }
                        }
                    }
                }
            }
            remove_sqlite_temp(&tmp);
        }

        // 3. Firefox Cookies (unencrypted SQLite, unpartitioned only + SameSite + Expiry + deduplication)
        if let Some(tmp) = copy_sqlite_temp(&profile.join("cookies.sqlite"), "ff_cook") {
            if let Ok(conn) = Connection::open(&tmp) {
                let query = "SELECT host, name, value, path, isSecure, isHttpOnly, COALESCE(sameSite, 256), COALESCE(expiry, 0) FROM moz_cookies WHERE value != '' AND (originAttributes IS NULL OR originAttributes = '') ORDER BY lastAccessed DESC LIMIT 5000";
                let fallback_query = "SELECT host, name, value, path, isSecure, isHttpOnly, COALESCE(sameSite, 256), COALESCE(expiry, 0) FROM moz_cookies WHERE value != '' ORDER BY lastAccessed DESC LIMIT 5000";
                let stmt_res = conn.prepare(query).or_else(|_| conn.prepare(fallback_query));
                if let Ok(mut stmt) = stmt_res {
                    if let Ok(rows) = stmt.query_map([], |row| {
                        let raw_ss = row.get::<_, i32>(6).unwrap_or(256);
                        let same_site = match raw_ss {
                            0..=2 => raw_ss,
                            _ => -1, // Firefox 256 = SAMESITE_UNSET -> UNSPECIFIED
                        };
                        Ok(ImportedCookie {
                            host: row.get::<_, String>(0).unwrap_or_default(),
                            name: row.get::<_, String>(1).unwrap_or_default(),
                            value: row.get::<_, String>(2).unwrap_or_default(),
                            path: row.get::<_, String>(3).unwrap_or_else(|_| "/".to_string()),
                            is_secure: row.get::<_, i64>(4).unwrap_or(0) != 0,
                            is_http_only: row.get::<_, i64>(5).unwrap_or(0) != 0,
                            same_site,
                            expiry_unix_secs: row.get::<_, i64>(7).unwrap_or(0),
                        })
                    }) {
                        for c in rows.flatten() {
                            if let Some(clean) = sanitize_cookie(c, now_unix) {
                                let key = (clean.host.clone(), clean.path.clone(), clean.name.clone());
                                if seen_cookies.insert(key) {
                                    cookies_out.push(clean);
                                }
                            }
                        }
                    }
                }
            }
            remove_sqlite_temp(&tmp);
        }

        // 4. Firefox / Zen Passwords (logins.json + key4.db via isolated libnss3.so)
        #[cfg(target_os = "linux")]
        {
            let decrypted = decrypt_firefox_logins(&profile);
            for (origin, user, pw_str) in decrypted {
                let domain = crate::extract_root_domain(&origin);
                let save_origin = if domain.is_empty() { origin } else { domain };
                if storage.save_password(&save_origin, &user, &pw_str).is_ok() {
                    passwords_imported += 1;
                }
            }
        }
    }

    // Save imported bookmarks into Magpie SQLite storage
    let mut bookmarks_imported = 0usize;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    for (idx, bm) in bookmarks_out.iter().enumerate() {
        let id = format!("imp-{ts}-{idx}");
        if storage
            .add_bookmark(&id, &bm.title, &bm.url, &bm.folder)
            .is_ok()
        {
            bookmarks_imported += 1;
        }
    }

    let cookies_imported = cookies_out.len();
    Ok(BrowserImportReport {
        browser_name: target.name,
        bookmarks_imported,
        history_imported,
        cookies_imported,
        passwords_imported,
        bookmarks: bookmarks_out,
        cookies: cookies_out,
    })
}

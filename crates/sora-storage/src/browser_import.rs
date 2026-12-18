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

pub fn detect_installed_browsers() -> Vec<DetectedBrowser> {
    let mut out = Vec::new();
    let mut candidates: Vec<(&str, &str, &str, PathBuf)> = Vec::new();

    #[cfg(target_os = "linux")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let h = PathBuf::from(home);
            let cfg = h.join(".config");
            candidates.push(("chrome", "Google Chrome", "chromium", cfg.join("google-chrome/Default")));
            candidates.push(("brave", "Brave Browser", "chromium", cfg.join("BraveSoftware/Brave-Browser/Default")));
            candidates.push(("chromium", "Chromium", "chromium", cfg.join("chromium/Default")));
            candidates.push(("edge", "Microsoft Edge", "chromium", cfg.join("microsoft-edge/Default")));
            candidates.push(("vivaldi", "Vivaldi", "chromium", cfg.join("vivaldi/Default")));
            candidates.push(("opera", "Opera", "chromium", cfg.join("opera")));
            if let Some(ff) = find_firefox_default_profile(&cfg.join("mozilla/firefox"))
                .or_else(|| find_firefox_default_profile(&h.join(".mozilla/firefox")))
            {
                candidates.push(("firefox", "Mozilla Firefox", "firefox", ff));
            }
            if let Some(zen) = find_firefox_default_profile(&cfg.join("zen"))
                .or_else(|| find_firefox_default_profile(&h.join(".zen")))
            {
                candidates.push(("zen", "Zen Browser", "firefox", zen));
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
    let dst = tmp_dir.join(format!("sora_imp_{tag}_{ts}.sqlite"));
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
            let _ = fs::copy(&sidecar_src, &sidecar_dst);
        }
    }
    Some(dst)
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
        let next_folder = if !name.is_empty() && name != "Bookmarks bar" && name != "Other bookmarks" {
            name
        } else {
            folder
        };
        for child in children {
            collect_chromium_bookmarks(child, next_folder, out);
        }
    }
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
    let mut history_imported = 0usize;
    let mut passwords_imported = 0usize;
    let folder_default = format!("{} İçe Aktarılan", target.name);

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
            let _ = fs::remove_file(&tmp);
        }

        // 3. Plaintext Cookies SQLite (non-OS-keychain entries)
        if let Some(c_src) = chromium_cookies_path(&profile) {
            if let Some(tmp) = copy_sqlite_temp(&c_src, "chr_cook") {
                if let Ok(conn) = Connection::open(&tmp) {
                    if let Ok(mut stmt) = conn.prepare(
                        "SELECT host_key, name, value, path, is_secure, is_httponly FROM cookies WHERE value != '' LIMIT 500",
                    ) {
                        if let Ok(rows) = stmt.query_map([], |row| {
                            Ok(ImportedCookie {
                                host: row.get::<_, String>(0).unwrap_or_default(),
                                name: row.get::<_, String>(1).unwrap_or_default(),
                                value: row.get::<_, String>(2).unwrap_or_default(),
                                path: row.get::<_, String>(3).unwrap_or_else(|_| "/".to_string()),
                                is_secure: row.get::<_, i64>(4).unwrap_or(0) != 0,
                                is_http_only: row.get::<_, i64>(5).unwrap_or(0) != 0,
                            })
                        }) {
                            for c in rows.flatten() {
                                if !c.host.is_empty() && !c.name.is_empty() && !c.value.is_empty() {
                                    cookies_out.push(c);
                                }
                            }
                        }
                    }
                }
                let _ = fs::remove_file(&tmp);
            }
        }

        // 4. Readable Login Data entries
        if let Some(tmp) = copy_sqlite_temp(&profile.join("Login Data"), "chr_pw") {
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
                                    && storage.save_password(&origin, &user, &pw_str).is_ok()
                                {
                                    passwords_imported += 1;
                                }
                            }
                        }
                    }
                }
            }
            let _ = fs::remove_file(&tmp);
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
            let _ = fs::remove_file(&tmp);
        }

        // 3. Firefox Cookies (unencrypted SQLite!)
        if let Some(tmp) = copy_sqlite_temp(&profile.join("cookies.sqlite"), "ff_cook") {
            if let Ok(conn) = Connection::open(&tmp) {
                if let Ok(mut stmt) = conn.prepare(
                    "SELECT host, name, value, path, isSecure, isHttpOnly FROM moz_cookies WHERE value != '' LIMIT 500",
                ) {
                    if let Ok(rows) = stmt.query_map([], |row| {
                        Ok(ImportedCookie {
                            host: row.get::<_, String>(0).unwrap_or_default(),
                            name: row.get::<_, String>(1).unwrap_or_default(),
                            value: row.get::<_, String>(2).unwrap_or_default(),
                            path: row.get::<_, String>(3).unwrap_or_else(|_| "/".to_string()),
                            is_secure: row.get::<_, i64>(4).unwrap_or(0) != 0,
                            is_http_only: row.get::<_, i64>(5).unwrap_or(0) != 0,
                        })
                    }) {
                        for c in rows.flatten() {
                            if !c.host.is_empty() && !c.name.is_empty() && !c.value.is_empty() {
                                cookies_out.push(c);
                            }
                        }
                    }
                }
            }
            let _ = fs::remove_file(&tmp);
        }
    }

    // Save imported bookmarks into Sora SQLite storage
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

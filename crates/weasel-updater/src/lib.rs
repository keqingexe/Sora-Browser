//! Weasel Browser Smart GitHub Auto-Updater
//!
//! - Checks `https://api.github.com/repos/keqingexe/WeaselBrowser/releases/latest` in background
//! - Compares against `CARGO_PKG_VERSION`
//! - Auto-detects install type:
//!   * Linux `APPIMAGE` env var -> `.AppImage`
//!   * Linux system install (`/usr/bin/weasel-browser` or `/opt/Weasel Browser`) -> `.deb`
//!   * Windows -> `Setup.exe`
//! - Downloads and launches/applies the matching asset cleanly

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/keqingexe/WeaselBrowser/releases/latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct InstalledAssetMarker {
    version: String,
    asset_id: u64,
    updated_at: String,
}

struct UpdaterEtagCache {
    etag: Option<String>,
    last_result: Option<UpdateCheckResult>,
    last_remote_version: Option<String>,
    last_remote_asset_id: Option<u64>,
    last_remote_updated_at: Option<String>,
    last_remote_sha256: Option<String>,
    last_verified_download_url: Option<String>,
}

static UPDATER_CACHE: OnceLock<Mutex<UpdaterEtagCache>> = OnceLock::new();

fn updater_cache() -> &'static Mutex<UpdaterEtagCache> {
    UPDATER_CACHE.get_or_init(|| {
        Mutex::new(UpdaterEtagCache {
            etag: None,
            last_result: None,
            last_remote_version: None,
            last_remote_asset_id: None,
            last_remote_updated_at: None,
            last_remote_sha256: None,
            last_verified_download_url: None,
        })
    })
}

fn installed_marker_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    let base = env::var("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("WeaselBrowser").join("UserData"))
        .unwrap_or_else(|_| env::temp_dir().join("weaselbrowser"));
    #[cfg(not(target_os = "windows"))]
    let base = env::var("HOME")
        .map(|h| {
            PathBuf::from(h)
                .join(".local")
                .join("share")
                .join("weaselbrowser")
                .join("UserData")
        })
        .unwrap_or_else(|_| env::temp_dir().join("weaselbrowser"));
    let _ = fs::create_dir_all(&base);
    base.join("installed_asset.json")
}

fn load_installed_marker() -> Option<InstalledAssetMarker> {
    let raw = fs::read_to_string(installed_marker_path()).ok()?;
    serde_json::from_str(&raw).ok()
}

fn save_installed_marker(version: &str, asset_id: u64, updated_at: &str) {
    let marker = InstalledAssetMarker {
        version: version.to_string(),
        asset_id,
        updated_at: updated_at.to_string(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&marker) {
        let _ = fs::write(installed_marker_path(), json);
    }
}

fn utc_timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + 3 * 3600; // Türkiye saati (UTC+3)
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if mo <= 2 { 1 } else { 0 };
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02}:{s:02}")
}

/// Path of the human-readable updater log (`~/.local/share/weaselbrowser/UserData/updater.log`).
pub fn updater_log_path() -> PathBuf {
    installed_marker_path().with_file_name("updater.log")
}

/// Appends a line to `updater.log` and mirrors it to stderr (`[WEASEL-UPDATER] ...`).
pub fn updater_log(msg: &str) {
    let line = format!("[{}] {msg}\n", utc_timestamp());
    eprint!("[WEASEL-UPDATER] {line}");
    let path = updater_log_path();
    if fs::metadata(&path).map(|m| m.len() > 512 * 1024).unwrap_or(false) {
        let _ = fs::rename(&path, path.with_extension("log.old"));
    }
    use std::io::Write;
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// Extracts `1.2.0` from asset names like `Weasel-Browser-1.2.0-linux-amd64.deb`.
fn version_from_asset_name(name: &str) -> Option<String> {
    let bytes: Vec<char> = name.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
            let mut j = i;
            let mut dots = 0;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == '.') {
                if bytes[j] == '.' {
                    dots += 1;
                }
                j += 1;
            }
            let cand: String = bytes[i..j].iter().collect::<String>().trim_end_matches('.').to_string();
            if dots >= 2 && cand.split('.').all(|p| !p.is_empty()) {
                return Some(cand);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    None
}

pub fn mark_latest_asset_installed(fallback_version: &str) {
    if let Ok(cache) = updater_cache().lock() {
        if let Some(id) = cache.last_remote_asset_id {
            let ver = cache
                .last_remote_version
                .as_deref()
                .unwrap_or(fallback_version);
            let upd = cache.last_remote_updated_at.clone().unwrap_or_default();
            save_installed_marker(ver, id, &upd);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallKind {
    LinuxAppImage,
    LinuxDeb,
    LinuxRpm,
    LinuxLocalOpt,
    WindowsSetup,
    PortableOrSource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub install_kind: InstallKind,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    pub release_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub fn detect_install_kind() -> InstallKind {
    #[cfg(target_os = "windows")]
    {
        InstallKind::WindowsSetup
    }
    #[cfg(target_os = "linux")]
    {
        if env::var("APPIMAGE")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
        {
            return InstallKind::LinuxAppImage;
        }
        if Path::new("/usr/bin/weasel-browser").exists()
            || Path::new("/opt/weasel-browser").exists()
        {
            let is_rpm = Command::new("rpm")
                .args(["-q", "weasel-browser"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if is_rpm {
                return InstallKind::LinuxRpm;
            }
            let is_deb = Command::new("dpkg-query")
                .args(["-W", "-f=${Status}", "weasel-browser"])
                .output()
                .map(|o| {
                    o.status.success()
                        && String::from_utf8_lossy(&o.stdout).contains("install ok installed")
                })
                .unwrap_or(false);
            if is_deb {
                return InstallKind::LinuxDeb;
            }
            return InstallKind::PortableOrSource;
        }
        if let Ok(exe) = env::current_exe() {
            if let Some(parent) = exe.parent() {
                if parent.ends_with(".local/opt/weasel-browser") {
                    return InstallKind::LinuxLocalOpt;
                }
            }
        }
        InstallKind::PortableOrSource
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        InstallKind::PortableOrSource
    }
}

fn parse_semver(tag: &str) -> (u64, u64, u64) {
    let clean = tag.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = clean.split('.');
    let major = parts
        .next()
        .and_then(|p| p.split('-').next())
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    let minor = parts
        .next()
        .and_then(|p| p.split('-').next())
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    let patch = parts
        .next()
        .and_then(|p| p.split('-').next())
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    (major, minor, patch)
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

fn asset_matches_kind(name: &str, kind: InstallKind) -> bool {
    let lower = name.to_lowercase();
    match kind {
        InstallKind::LinuxAppImage => lower.ends_with(".appimage"),
        InstallKind::LinuxDeb => lower.ends_with(".deb"),
        InstallKind::LinuxRpm => lower.ends_with(".rpm"),
        InstallKind::LinuxLocalOpt => lower.ends_with(".tar.gz"),
        InstallKind::WindowsSetup => lower.contains("setup") && lower.ends_with(".exe"),
        InstallKind::PortableOrSource => {
            if cfg!(target_os = "windows") {
                lower.ends_with(".exe")
            } else {
                lower.ends_with(".appimage") || lower.ends_with(".tar.gz")
            }
        }
    }
}

/// Evaluates whether an update should be offered given current version, remote version,
/// remote asset metadata, and the previously saved `installed_asset.json` marker.
/// Returns `(is_newer, asset_replaced, should_sync_marker)`.
fn evaluate_update_state(
    current_version: &str,
    remote_version: &str,
    remote_id: Option<u64>,
    asset_updated_at: &str,
    marker: Option<&InstalledAssetMarker>,
) -> (bool, bool, bool) {
    let cur = parse_semver(current_version);
    let rem = parse_semver(remote_version);
    if rem > cur {
        return (true, false, false);
    }
    if cur > rem {
        // Running a local/dev build newer than GitHub's latest release
        return (false, false, false);
    }
    // Same semver (cur == rem): only treat as "rebuilt asset" if the marker was
    // recorded for THIS exact version. If the marker is missing or from an older
    // version (e.g. upgraded locally or via package manager), sync the marker cleanly.
    let Some(rid) = remote_id else {
        return (false, false, false);
    };
    match marker {
        Some(m) if parse_semver(&m.version) == cur => {
            let replaced = m.asset_id != rid
                || (!asset_updated_at.is_empty() && m.updated_at != asset_updated_at);
            (false, replaced, false)
        }
        _ => (false, false, true),
    }
}

pub const GITHUB_LATEST_RELEASE_WEB: &str =
    "https://github.com/keqingexe/WeaselBrowser/releases/latest";

fn parse_raw_tag_from_release_location(location: &str) -> Option<String> {
    let trimmed = location.trim().trim_end_matches('/');
    let (_, tag) = trimmed.rsplit_once("/releases/tag/")?;
    let clean = tag.trim();
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_string())
    }
}

fn parse_tag_from_release_location(location: &str) -> Option<String> {
    let raw = parse_raw_tag_from_release_location(location)?;
    let clean = raw.trim_start_matches(['v', 'V']);
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_string())
    }
}

fn expected_asset_name_for_kind(version: &str, install_kind: InstallKind) -> Option<String> {
    match install_kind {
        InstallKind::LinuxAppImage => Some(format!("Weasel-Browser-{version}-x86_64.AppImage")),
        InstallKind::LinuxDeb => Some(format!("Weasel-Browser-{version}-linux-amd64.deb")),
        InstallKind::LinuxRpm => Some(format!("Weasel-Browser-{version}-linux-x86_64.rpm")),
        InstallKind::LinuxLocalOpt => Some(format!("Weasel-Browser-{version}-linux-x86_64.tar.gz")),
        InstallKind::WindowsSetup => Some(format!("Weasel-Browser-{version}-win-x64-Setup.exe")),
        InstallKind::PortableOrSource => None,
    }
}

fn fallback_check_via_release_redirect(
    current_version: &str,
    install_kind: InstallKind,
) -> Option<UpdateCheckResult> {
    let out = Command::new("curl")
        .args([
            "-sSI",
            "--proto",
            "=https",
            "--max-time",
            "8",
            "-H",
            "User-Agent: WeaselBrowser-Updater",
            GITHUB_LATEST_RELEASE_WEB,
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let headers = String::from_utf8_lossy(&out.stdout);
    let location = headers.lines().find_map(|l| {
        let lower = l.to_ascii_lowercase();
        if lower.starts_with("location:") {
            Some(l[9..].trim().to_string())
        } else {
            None
        }
    })?;
    let raw_tag = parse_raw_tag_from_release_location(&location)?;
    let remote_version = parse_tag_from_release_location(&location)?;
    let is_newer = is_newer_version(current_version, &remote_version);

    let mut asset_name = None;
    let mut download_url = None;
    let mut asset_sha256 = None;
    if is_newer {
        if let Some(expected_name) = expected_asset_name_for_kind(&remote_version, install_kind) {
            let candidate_url = format!(
                "https://github.com/keqingexe/WeaselBrowser/releases/download/{raw_tag}/{expected_name}"
            );
            let sums_url = format!(
                "https://github.com/keqingexe/WeaselBrowser/releases/download/{raw_tag}/SHA256SUMS.txt"
            );
            if validate_update_download_url(&candidate_url).is_ok() {
                // Verify asset exists and get SHA-256 directly from release assets (bypasses API rate limit)
                if validate_update_download_url(&sums_url).is_ok() {
                    asset_sha256 = fetch_expected_sha256_from_sums(&sums_url, &expected_name);
                }
                if asset_sha256.is_some() || fetch_remote_content_length(&candidate_url) > 0 {
                    asset_name = Some(expected_name);
                    download_url = Some(candidate_url);
                }
            }
        }
    }

    if let Ok(mut cache) = updater_cache().lock() {
        cache.last_remote_version = Some(remote_version.clone());
        cache.last_remote_sha256 = asset_sha256;
        cache.last_verified_download_url = download_url.clone();
    }

    updater_log(&format!(
        "Yedek kontrol (web redirect): kurulu={current_version} | uzak={remote_version} | dosya={} => GÜNCELLEME={}",
        asset_name.as_deref().unwrap_or("-"),
        if is_newer { "VAR" } else { "YOK" }
    ));
    Some(UpdateCheckResult {
        current_version: current_version.to_string(),
        latest_version: remote_version,
        update_available: is_newer,
        install_kind,
        asset_name,
        download_url,
        release_url: location,
        error: None,
    })
}

pub fn check_for_updates(current_version: &str) -> UpdateCheckResult {
    check_for_updates_force(current_version, false)
}

pub fn check_for_updates_force(current_version: &str, force: bool) -> UpdateCheckResult {
    let install_kind = detect_install_kind();
    let fallback = UpdateCheckResult {
        current_version: current_version.to_string(),
        latest_version: current_version.to_string(),
        update_available: false,
        install_kind,
        asset_name: None,
        download_url: None,
        release_url: "https://github.com/keqingexe/WeaselBrowser/releases".to_string(),
        error: None,
    };

    let cached_etag = if force {
        None
    } else {
        updater_cache()
            .lock()
            .ok()
            .and_then(|c| c.etag.clone())
    };

    let updates_dir = weasel_storage::resolve_user_data_dir().join("Updates");
    let _ = fs::create_dir_all(&updates_dir);
    let header_dump = updates_dir.join("weasel-updater-headers.txt");
    let _ = fs::remove_file(&header_dump);
    let mut cmd = Command::new("curl");
    cmd.args([
        "-sSL",
        "--max-time",
        "10",
        "-D",
        &header_dump.to_string_lossy(),
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "User-Agent: WeaselBrowser-Updater",
    ]);
    if let Some(ref etag) = cached_etag {
        cmd.args(["-H", &format!("If-None-Match: {etag}")]);
    }
    cmd.arg(GITHUB_LATEST_RELEASE_API);

    let output = match cmd.output() {
        Ok(o) if o.status.success() => o,
        other => {
            let reason = match other {
                Ok(o) => String::from_utf8_lossy(&o.stderr).trim().to_string(),
                Err(e) => e.to_string(),
            };
            updater_log(&format!("HATA: GitHub'a ulaşılamadı ({reason})"));
            if !force {
                if let Some(prev) = updater_cache()
                    .lock()
                    .ok()
                    .and_then(|c| c.last_result.clone())
                {
                    return prev;
                }
            }
            let mut err_res = fallback;
            err_res.error = Some(if reason.is_empty() {
                "GitHub API bağlantısı kurulamadı.".to_string()
            } else {
                format!("GitHub'a ulaşılamadı: {reason}")
            });
            return err_res;
        }
    };

    let headers_raw = fs::read_to_string(&header_dump).unwrap_or_default();
    let http_status: Option<u16> = headers_raw
        .lines()
        .filter(|l| l.starts_with("HTTP/"))
        .last()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok());
    let is_304 = !force && http_status == Some(304);
    if is_304 {
        if let Some(prev) = updater_cache()
            .lock()
            .ok()
            .and_then(|c| c.last_result.clone())
        {
            updater_log(&format!(
                "Kontrol: değişiklik yok (304) | kurulu={} uzak={} güncelleme={}",
                prev.current_version, prev.latest_version, prev.update_available
            ));
            return prev;
        }
    }

    if let Some(code) = http_status {
        if code == 403 || code == 429 {
            updater_log(&format!(
                "UYARI: GitHub API rate-limit (HTTP {code}), web redirect ile yedek kontrol yapılıyor..."
            ));
            if let Some(redirect_res) = fallback_check_via_release_redirect(current_version, install_kind) {
                if let Ok(mut cache) = updater_cache().lock() {
                    cache.last_result = Some(redirect_res.clone());
                }
                return redirect_res;
            }
        }
        if code != 200 && code != 304 {
            updater_log(&format!("HATA: GitHub API HTTP {code} döndürdü."));
            let mut err_res = fallback;
            err_res.error = Some(if code == 403 || code == 429 {
                "GitHub API istek limiti doldu (HTTP 403). Lütfen biraz sonra tekrar deneyin.".to_string()
            } else {
                format!("GitHub API hatası (HTTP {code}).")
            });
            return err_res;
        }
    }

    let new_etag = headers_raw.lines().find_map(|l| {
        let lower = l.to_lowercase();
        if lower.starts_with("etag:") {
            Some(l[5..].trim().to_string())
        } else {
            None
        }
    });

    let Ok(json) = serde_json::from_slice::<Value>(&output.stdout) else {
        if !force {
            if let Some(prev) = updater_cache()
                .lock()
                .ok()
                .and_then(|c| c.last_result.clone())
            {
                return prev;
            }
        }
        let mut err_res = fallback;
        err_res.error = Some("GitHub yanıtı çözümlenemedi.".to_string());
        return err_res;
    };

    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or(current_version)
        .to_string();
    let release_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/keqingexe/WeaselBrowser/releases")
        .to_string();

    let mut asset_name = None;
    let mut download_url = None;
    let mut asset_id: Option<u64> = None;
    let mut asset_updated_at = String::new();
    let mut asset_sha256: Option<String> = None;
    let mut sha256sums_url: Option<String> = None;
    if let Some(assets) = json.get("assets").and_then(|v| v.as_array()) {
        for asset in assets {
            let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let url = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if name.eq_ignore_ascii_case("SHA256SUMS.txt")
                && validate_update_download_url(url).is_ok()
            {
                sha256sums_url = Some(url.to_string());
            }
            if asset_name.is_none()
                && !name.is_empty()
                && !url.is_empty()
                && asset_matches_kind(name, install_kind)
                && validate_update_download_url(url).is_ok()
            {
                asset_name = Some(name.to_string());
                download_url = Some(url.to_string());
                asset_id = asset.get("id").and_then(|v| v.as_u64());
                asset_updated_at = asset
                    .get("updated_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if let Some(d) = asset.get("digest").and_then(|v| v.as_str()) {
                    if let Some(hex) = d.strip_prefix("sha256:") {
                        let clean = hex.trim().to_ascii_lowercase();
                        if clean.len() == 64 && clean.chars().all(|c| c.is_ascii_hexdigit()) {
                            asset_sha256 = Some(clean);
                        }
                    }
                }
            }
        }
    }
    if asset_sha256.is_none() {
        if let (Some(sums_url), Some(target_name)) = (sha256sums_url.as_deref(), asset_name.as_deref()) {
            asset_sha256 = fetch_expected_sha256_from_sums(sums_url, target_name);
        }
    }

    // The real version lives in the asset filename (e.g. Weasel-Browser-1.2.0-linux-amd64.deb);
    // the release tag on the public repo may be stale (e.g. v0.4.0), so prefer the filename.
    let remote_version = asset_name
        .as_deref()
        .and_then(version_from_asset_name)
        .unwrap_or_else(|| tag.trim_start_matches(['v', 'V']).to_string());

    let loaded_marker = load_installed_marker();
    let marker_desc = match &loaded_marker {
        Some(m) => format!("v={} id={} tarih={}", m.version, m.asset_id, m.updated_at),
        None => "yok (ilk çalıştırma)".to_string(),
    };
    let (is_newer, asset_replaced, should_sync_marker) = evaluate_update_state(
        current_version,
        &remote_version,
        asset_id,
        &asset_updated_at,
        loaded_marker.as_ref(),
    );
    if should_sync_marker {
        if let Some(remote_id) = asset_id {
            save_installed_marker(current_version, remote_id, &asset_updated_at);
        }
    }

    let update_available = is_newer || (asset_replaced && download_url.is_some());

    updater_log(&format!(
        "Kontrol: kurulu={} | uzak={} (tag={}) | dosya={} id={} tarih={} | kayıtlı={} | yeniSürüm={} dosyaDeğişti={} => GÜNCELLEME={}",
        current_version,
        remote_version,
        tag,
        asset_name.as_deref().unwrap_or("-"),
        asset_id.map(|i| i.to_string()).unwrap_or_else(|| "-".into()),
        if asset_updated_at.is_empty() { "-" } else { &asset_updated_at },
        marker_desc,
        is_newer,
        asset_replaced,
        if update_available { "VAR" } else { "YOK" }
    ));

    let display_version = if !is_newer && asset_replaced {
        format!("{remote_version} yeni derleme")
    } else {
        remote_version.clone()
    };

    let result = UpdateCheckResult {
        current_version: current_version.to_string(),
        latest_version: display_version,
        update_available,
        install_kind,
        asset_name,
        download_url: download_url.clone(),
        release_url,
        error: None,
    };

    if let Ok(mut cache) = updater_cache().lock() {
        if let Some(et) = new_etag {
            cache.etag = Some(et);
        }
        cache.last_remote_version = Some(remote_version);
        cache.last_remote_asset_id = asset_id;
        cache.last_remote_updated_at = Some(asset_updated_at);
        cache.last_remote_sha256 = asset_sha256;
        cache.last_verified_download_url = download_url;
        cache.last_result = Some(result.clone());
    }

    result
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub percent: u8,
    pub stage: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_bytes_per_sec: u64,
}

fn fetch_remote_content_length(url: &str) -> u64 {
    let Ok(out) = Command::new("curl")
        .args([
            "-fsSLI",
            "--max-time",
            "8",
            "-H",
            "User-Agent: WeaselBrowser-Updater",
            url,
        ])
        .output()
    else {
        return 0;
    };
    if !out.status.success() {
        return 0;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut len = 0u64;
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("content-length:") {
            if let Ok(v) = rest.trim().parse::<u64>() {
                if v > 0 {
                    len = v;
                }
            }
        }
    }
    len
}

pub fn validate_update_download_url(raw_url: &str) -> Result<(), String> {
    if raw_url.is_empty()
        || raw_url.chars().any(|c| c.is_control() || c.is_whitespace())
        || raw_url.contains('\\')
        || raw_url.contains("..")
        || raw_url.to_ascii_lowercase().contains("%2e")
    {
        return Err("Güvenilmeyen güncelleme adresi reddedildi.".to_string());
    }
    let parsed = url::Url::parse(raw_url)
        .map_err(|_| "Geçersiz güncelleme URL'si.".to_string())?;
    if parsed.scheme() != "https" {
        return Err("Güncelleme yalnızca HTTPS üzerinden indirilebilir.".to_string());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Güncelleme URL'sinde kimlik bilgisi bulunamaz.".to_string());
    }
    if parsed.port().is_some() || parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("Güncelleme URL'sinde beklenmeyen port/sorgu bulundu.".to_string());
    }
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    if host != "github.com" {
        return Err("Güncelleme yalnızca github.com üzerinden indirilebilir.".to_string());
    }
    let path = parsed.path();
    let expected_prefix = "/keqingexe/WeaselBrowser/releases/download/";
    if !path.starts_with(expected_prefix) {
        return Err("Güncelleme URL'si resmi WeaselBrowser deposuna ait değil.".to_string());
    }
    let tail = &path[expected_prefix.len()..];
    let segs: Vec<&str> = tail.split('/').collect();
    if segs.len() != 2 || segs.iter().any(|s| s.is_empty() || *s == "." || *s == "..") {
        return Err("Güncelleme URL yolu geçersiz.".to_string());
    }
    Ok(())
}

fn fetch_expected_sha256_from_sums(sums_url: &str, target_asset_name: &str) -> Option<String> {
    validate_update_download_url(sums_url).ok()?;
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--max-time",
            "10",
            "-H",
            "User-Agent: WeaselBrowser-Updater",
            "--",
            sums_url,
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(fname) = parts.next() else { continue };
        let clean_name = fname.trim_start_matches('*');
        if clean_name == target_asset_name
            && hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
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

fn compute_file_sha256(path: &Path) -> Result<String, String> {
    use ring::digest::{Context, SHA256};
    use std::io::Read as _;
    let mut f = fs::File::open(path).map_err(|e| format!("Dosya açılamadı: {e}"))?;
    let mut ctx = Context::new(&SHA256);
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("Dosya okunamadı: {e}"))?;
        if n == 0 {
            break;
        }
        ctx.update(&buf[..n]);
    }
    let digest = ctx.finish();
    let mut hex = String::with_capacity(64);
    for b in digest.as_ref() {
        hex.push_str(&format!("{b:02x}"));
    }
    Ok(hex)
}

#[cfg(target_os = "linux")]
fn verify_tar_archive_safe(archive: &Path) -> Result<(), String> {
    let out = Command::new("tar")
        .args(["-tvzf", &archive.to_string_lossy()])
        .output()
        .map_err(|e| format!("tar listesi alınamadı: {e}"))?;
    if !out.status.success() {
        return Err("Geçersiz tar.gz güncelleme arşivi.".to_string());
    }
    let listing = String::from_utf8_lossy(&out.stdout);
    for line in listing.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // First character in `tar -tvzf` indicates entry type: '-' regular file, 'd' directory,
        // 'l' symlink, 'h' hardlink, 'b'/'c'/'p' device/FIFO. Allow ONLY regular files and directories.
        let entry_type = trimmed.chars().next().unwrap_or('?');
        if !matches!(entry_type, '-' | 'd') {
            return Err("Güvenlik hatası: Güncelleme arşivinde izin verilmeyen sembolik bağ veya özel dosya tespit edildi.".to_string());
        }
        // Extract path field (6th whitespace-separated column onward in GNU/BSD tar -tv output)
        let mut cols = trimmed.splitn(6, char::is_whitespace);
        let mut path_col = "";
        for _ in 0..6 {
            if let Some(tok) = cols.next() {
                path_col = tok.trim_start();
            }
        }
        let p = Path::new(path_col);
        if path_col.is_empty()
            || path_col.starts_with('/')
            || path_col.starts_with('\\')
            || p.components().any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err("Güvenlik hatası: Güncelleme arşivinde yol geçişi (Tar Slip) tespit edildi.".to_string());
        }
    }
    Ok(())
}

/// Downloads the target release binary for the detected installation kind and starts the update.
pub fn download_and_install_update(
    download_url: &str,
    asset_name: &str,
    install_kind: InstallKind,
) -> Result<PathBuf, String> {
    download_and_install_update_with_progress(download_url, asset_name, install_kind, |_| {})
}

/// Downloads the target release binary while streaming real byte-level `%` progress.
pub fn download_and_install_update_with_progress<F>(
    download_url: &str,
    asset_name: &str,
    install_kind: InstallKind,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(UpdateProgress),
{
    validate_update_download_url(download_url)?;

    // Require that the download URL matches the last verified GitHub Releases API check
    // so IPC callers cannot redirect the updater to an unverified asset.
    let (verified_url, expected_sha256) = {
        let cache = updater_cache()
            .lock()
            .map_err(|_| "Updater cache lock poisoned".to_string())?;
        (
            cache.last_verified_download_url.clone(),
            cache.last_remote_sha256.clone(),
        )
    };
    let Some(cached_url) = verified_url else {
        return Err("Önce güncelleme kontrolü yapılmalıdır.".to_string());
    };
    if cached_url != download_url {
        return Err("Güncelleme URL'si doğrulanmış son sürümle eşleşmiyor.".to_string());
    }

    let updates_dir = weasel_storage::resolve_user_data_dir().join("Updates");
    fs::create_dir_all(&updates_dir).map_err(|e| format!("Güncelleme klasörü oluşturulamadı: {e}"))?;
    let safe_name = Path::new(asset_name)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && *s != "." && *s != "..")
        .unwrap_or("weasel-update");
    let dest_path = updates_dir.join(safe_name);
    let _ = fs::remove_file(&dest_path);

    let total_bytes = fetch_remote_content_length(download_url);
    updater_log(&format!(
        "İndirme başladı: {asset_name} ({:.1} MB) -> {download_url}",
        total_bytes as f64 / 1_048_576.0
    ));
    on_progress(UpdateProgress {
        percent: 0,
        stage: "downloading".to_string(),
        downloaded_bytes: 0,
        total_bytes,
        speed_bytes_per_sec: 0,
    });

    let mut child = Command::new("curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "-H",
            "User-Agent: WeaselBrowser-Updater",
            "-o",
            &dest_path.to_string_lossy(),
            "--",
            download_url,
        ])
        .spawn()
        .map_err(|e| format!("Güncelleme indirilemedi: {e}"))?;

    let started = std::time::Instant::now();
    let mut prev_bytes = 0u64;
    let mut prev_time = started;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                std::thread::sleep(std::time::Duration::from_millis(220));
                let cur_bytes = fs::metadata(&dest_path).map(|m| m.len()).unwrap_or(0);
                let now = std::time::Instant::now();
                let dt = now.duration_since(prev_time).as_secs_f64();
                let speed = if dt > 0.05 {
                    ((cur_bytes.saturating_sub(prev_bytes)) as f64 / dt) as u64
                } else {
                    0
                };
                prev_bytes = cur_bytes;
                prev_time = now;

                let pct = if total_bytes > 0 {
                    ((cur_bytes.saturating_mul(100)) / total_bytes).min(99) as u8
                } else {
                    0
                };
                on_progress(UpdateProgress {
                    percent: pct,
                    stage: "downloading".to_string(),
                    downloaded_bytes: cur_bytes,
                    total_bytes,
                    speed_bytes_per_sec: speed,
                });
            }
            Err(e) => return Err(format!("Güncelleme işlemi izlenemedi: {e}")),
        }
    };

    if !status.success() {
        let _ = fs::remove_file(&dest_path);
        updater_log("HATA: GitHub Release dosyası indirilemedi.");
        return Err("GitHub Release dosyası indirilemedi.".to_string());
    }

    // Verify SHA-256 integrity before executing or installing the downloaded artifact
    let actual_sha256 = compute_file_sha256(&dest_path)?;
    match expected_sha256 {
        Some(expected) => {
            if !constant_time_eq(actual_sha256.as_bytes(), expected.as_bytes()) {
                let _ = fs::remove_file(&dest_path);
                updater_log(&format!(
                    "GÜVENLİK HATASI: SHA-256 uyuşmazlığı! beklenen={expected} bulunan={actual_sha256}"
                ));
                return Err("Güvenlik hatası: İndirilen güncelleme dosyasının SHA-256 özeti doğrulanamadı.".to_string());
            }
            updater_log(&format!("SHA-256 doğrulandı: {actual_sha256}"));
        }
        None => {
            let _ = fs::remove_file(&dest_path);
            updater_log("GÜVENLİK HATASI: Sürüm için SHA-256 özeti bulunamadı, kurulum reddedildi.");
            return Err("Güvenlik hatası: Sürümde doğrulanabilir SHA-256 özeti bulunamadığı için kurulum iptal edildi.".to_string());
        }
    }

    let size = fs::metadata(&dest_path).map(|m| m.len()).unwrap_or(total_bytes);
    on_progress(UpdateProgress {
        percent: 100,
        stage: "installing".to_string(),
        downloaded_bytes: size,
        total_bytes: total_bytes.max(size),
        speed_bytes_per_sec: 0,
    });
    updater_log(&format!(
        "İndirme tamam: {} ({:.1} MB) -> kurulum türü {:?}",
        dest_path.display(),
        size as f64 / 1_048_576.0,
        install_kind
    ));
    // Record the installed asset BEFORE the installer restarts the app (process::exit below),
    // otherwise the same build would be offered again forever.
    mark_latest_asset_installed(env!("CARGO_PKG_VERSION"));

    match install_kind {
        InstallKind::LinuxAppImage => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&dest_path, fs::Permissions::from_mode(0o755));
                if let Ok(current_appimage) = env::var("APPIMAGE") {
                    let target = PathBuf::from(current_appimage);
                    let tmp_target = target.with_extension("AppImage.new");
                    if fs::copy(&dest_path, &tmp_target).is_ok() {
                        let _ = fs::set_permissions(&tmp_target, fs::Permissions::from_mode(0o755));
                        if fs::rename(&tmp_target, &target).is_ok() {
                            let _ = Command::new(&target).spawn();
                            std::thread::sleep(std::time::Duration::from_millis(300));
                            std::process::exit(0);
                        }
                    }
                }
                let _ = Command::new(&dest_path).spawn();
                std::thread::sleep(std::time::Duration::from_millis(300));
                std::process::exit(0);
            }
        }
        InstallKind::LinuxDeb => {
            #[cfg(target_os = "linux")]
            {
                let installed = Command::new("pkexec")
                    .args(["apt-get", "install", "-y", &dest_path.to_string_lossy()])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                updater_log(&format!("apt-get install sonucu: {}", if installed { "BAŞARILI" } else { "BAŞARISIZ (dosya açılıyor)" }));
                if installed {
                    let _ = Command::new("weasel-browser").spawn();
                    std::process::exit(0);
                } else {
                    let _ = Command::new("xdg-open").arg(&dest_path).spawn();
                }
            }
        }
        InstallKind::LinuxRpm => {
            #[cfg(target_os = "linux")]
            {
                let path_str = dest_path.to_string_lossy().to_string();
                let installed = Command::new("pkexec")
                    .args(["dnf", "install", "-y", &path_str])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
                    || Command::new("pkexec")
                        .args(["zypper", "--non-interactive", "install", "--allow-unsigned-rpm", &path_str])
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false)
                    || Command::new("pkexec")
                        .args(["rpm", "-Uvh", &path_str])
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false);
                updater_log(&format!(
                    "rpm/dnf install sonucu: {}",
                    if installed { "BAŞARILI" } else { "BAŞARISIZ (dosya açılıyor)" }
                ));
                if installed {
                    let _ = Command::new("weasel-browser").spawn();
                    std::process::exit(0);
                } else {
                    let _ = Command::new("xdg-open").arg(&dest_path).spawn();
                }
            }
        }
        InstallKind::LinuxLocalOpt => {
            #[cfg(target_os = "linux")]
            {
                use std::os::unix::fs::PermissionsExt;
                verify_tar_archive_safe(&dest_path)?;
                let install_dir = env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                    .unwrap_or_else(|| {
                        PathBuf::from(env::var("HOME").unwrap_or_default())
                            .join(".local/opt/weasel-browser")
                    });
                let staging = updates_dir.join("staging_local_opt");
                let _ = fs::remove_dir_all(&staging);
                let _ = fs::create_dir_all(&staging);
                let extracted = Command::new("tar")
                    .args([
                        "--no-same-owner",
                        "-xzf",
                        &dest_path.to_string_lossy(),
                        "-C",
                        &staging.to_string_lossy(),
                    ])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                let mut src_root: Option<PathBuf> = None;
                if extracted {
                    if staging.join("weasel-app").is_file()
                        && !fs::symlink_metadata(staging.join("weasel-app"))
                            .map(|m| m.file_type().is_symlink())
                            .unwrap_or(true)
                    {
                        src_root = Some(staging.clone());
                    } else if let Ok(entries) = fs::read_dir(&staging) {
                        for entry in entries.flatten() {
                            let p = entry.path();
                            let candidate = p.join("weasel-app");
                            if p.is_dir()
                                && candidate.is_file()
                                && !fs::symlink_metadata(&candidate)
                                    .map(|m| m.file_type().is_symlink())
                                    .unwrap_or(true)
                            {
                                src_root = Some(p);
                                break;
                            }
                        }
                    }
                }
                if let Some(root) = src_root {
                    let new_bin = root.join("weasel-app");
                    let tmp_bin = install_dir.join("weasel-app.new");
                    let target_bin = install_dir.join("weasel-app");
                    if fs::copy(&new_bin, &tmp_bin).is_ok() {
                        let _ = fs::set_permissions(&tmp_bin, fs::Permissions::from_mode(0o755));
                        if fs::rename(&tmp_bin, &target_bin).is_ok() {
                            updater_log(&format!(
                                "LinuxLocalOpt güncellemesi başarılı: {}",
                                target_bin.display()
                            ));
                            let _ = fs::remove_dir_all(&staging);
                            let _ = Command::new(&target_bin).spawn();
                            std::thread::sleep(std::time::Duration::from_millis(300));
                            std::process::exit(0);
                        }
                    }
                }
                updater_log("LinuxLocalOpt güncellemesi tamamlanamadı; güncelleme klasörü açılıyor.");
                let _ = fs::remove_dir_all(&staging);
                let _ = Command::new("xdg-open").arg(&updates_dir).spawn();
            }
        }
        InstallKind::WindowsSetup => {
            #[cfg(target_os = "windows")]
            {
                let _ = Command::new(&dest_path).spawn();
                std::thread::sleep(std::time::Duration::from_millis(300));
                std::process::exit(0);
            }
        }
        InstallKind::PortableOrSource => {
            #[cfg(target_os = "linux")]
            {
                let mut opened = false;
                for fm in ["dolphin", "thunar", "nautilus", "nemo", "pcmanfm", "pcmanfm-qt", "caja"] {
                    if Command::new(fm).arg(&updates_dir).spawn().is_ok() {
                        opened = true;
                        break;
                    }
                }
                if !opened {
                    let _ = Command::new("xdg-open").arg(&updates_dir).spawn();
                }
            }
        }
    }

    Ok(dest_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_marker_from_older_version_syncs_instead_of_prompting() {
        let stale = InstalledAssetMarker {
            version: "2.1.3".to_string(),
            asset_id: 866977640,
            updated_at: "2026-12-11T19:49:15Z".to_string(),
        };
        let (is_newer, asset_replaced, should_sync) = evaluate_update_state(
            "2.2.6",
            "2.2.6",
            Some(914557152),
            "2026-12-21T07:20:56Z",
            Some(&stale),
        );
        assert!(!is_newer);
        assert!(!asset_replaced);
        assert!(should_sync);
    }

    #[test]
    fn local_newer_build_never_prompts_for_older_release() {
        let marker = InstalledAssetMarker {
            version: "2.2.6".to_string(),
            asset_id: 914557152,
            updated_at: "2026-12-21T07:20:56Z".to_string(),
        };
        let (is_newer, asset_replaced, should_sync) = evaluate_update_state(
            "2.2.7",
            "2.2.6",
            Some(914557152),
            "2026-12-21T07:20:56Z",
            Some(&marker),
        );
        assert!(!is_newer);
        assert!(!asset_replaced);
        assert!(!should_sync);
    }

    #[test]
    fn newer_remote_version_triggers_update() {
        let marker = InstalledAssetMarker {
            version: "2.2.6".to_string(),
            asset_id: 914557152,
            updated_at: "2026-12-21T07:20:56Z".to_string(),
        };
        let (is_newer, asset_replaced, should_sync) = evaluate_update_state(
            "2.2.6",
            "2.2.7",
            Some(999999999),
            "2026-12-23T10:00:00Z",
            Some(&marker),
        );
        assert!(is_newer);
        assert!(!asset_replaced);
        assert!(!should_sync);
    }

    #[test]
    fn rebuilt_same_version_asset_triggers_update_when_marker_matches_version() {
        let marker = InstalledAssetMarker {
            version: "2.2.6".to_string(),
            asset_id: 914557152,
            updated_at: "2026-12-21T07:20:56Z".to_string(),
        };
        let (is_newer, asset_replaced, should_sync) = evaluate_update_state(
            "2.2.6",
            "2.2.6",
            Some(914559999),
            "2026-12-22T12:00:00Z",
            Some(&marker),
        );
        assert!(!is_newer);
        assert!(asset_replaced);
        assert!(!should_sync);
    }

    #[test]
    fn local_opt_matches_tar_gz_asset() {
        assert!(asset_matches_kind(
            "Weasel-Browser-2.2.6-linux-x86_64.tar.gz",
            InstallKind::LinuxLocalOpt
        ));
        assert!(!asset_matches_kind(
            "Weasel-Browser-2.2.6-linux-amd64.deb",
            InstallKind::LinuxLocalOpt
        ));
    }

    #[test]
    fn parses_version_from_release_redirect_location() {
        assert_eq!(
            parse_tag_from_release_location(
                "https://github.com/keqingexe/WeaselBrowser/releases/tag/v2.5.0"
            )
            .as_deref(),
            Some("2.5.0")
        );
        assert_eq!(
            parse_tag_from_release_location(
                "https://github.com/keqingexe/WeaselBrowser/releases/tag/2.5.1/"
            )
            .as_deref(),
            Some("2.5.1")
        );
        assert!(parse_tag_from_release_location("https://github.com/keqingexe/WeaselBrowser/releases").is_none());
    }

    #[test]
    fn rejects_traversal_and_untrusted_update_urls() {
        assert!(validate_update_download_url(
            "https://github.com/keqingexe/WeaselBrowser/releases/download/v2.2.7/Weasel-Browser-2.2.7-linux-amd64.deb"
        ).is_ok());
        assert!(validate_update_download_url(
            "https://github.com/keqingexe/WeaselBrowser/releases/download/../../../../attacker/repo/releases/download/v1/evil.deb"
        ).is_err());
        assert!(validate_update_download_url(
            "https://github.com/keqingexe/WeaselBrowser/releases/download/%2e%2e/evil.deb"
        ).is_err());
        assert!(validate_update_download_url(
            "http://github.com/keqingexe/WeaselBrowser/releases/download/v2.2.7/a.deb"
        ).is_err());
        assert!(validate_update_download_url(
            "https://evil.com/keqingexe/WeaselBrowser/releases/download/v2.2.7/a.deb"
        ).is_err());
    }
}

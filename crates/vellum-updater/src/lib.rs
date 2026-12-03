//! Vellum Browser Smart GitHub Auto-Updater
//!
//! - Checks `https://api.github.com/repos/keqingexe/VellumBrowser/releases/latest` in background
//! - Compares against `CARGO_PKG_VERSION`
//! - Auto-detects install type:
//!   * Linux `APPIMAGE` env var -> `.AppImage`
//!   * Linux system install (`/usr/bin/vellum-browser` or `/opt/Vellum Browser`) -> `.deb`
//!   * Windows -> `Setup.exe`
//! - Downloads and launches/applies the matching asset cleanly

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/keqingexe/Vellum-Browser/releases/latest";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallKind {
    LinuxAppImage,
    LinuxDeb,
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
        if Path::new("/usr/bin/sora-browser").exists()
            || Path::new("/opt/Sora Browser").exists()
            || Path::new("/usr/bin/vellum-browser").exists()
            || Path::new("/opt/Vellum Browser").exists()
        {
            return InstallKind::LinuxDeb;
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
        InstallKind::WindowsSetup => lower.contains("setup") && lower.ends_with(".exe"),
        InstallKind::PortableOrSource => {
            if cfg!(target_os = "windows") {
                lower.ends_with(".exe")
            } else {
                lower.ends_with(".appimage") || lower.ends_with(".deb")
            }
        }
    }
}

pub fn check_for_updates(current_version: &str) -> UpdateCheckResult {
    let install_kind = detect_install_kind();
    let fallback = UpdateCheckResult {
        current_version: current_version.to_string(),
        latest_version: current_version.to_string(),
        update_available: false,
        install_kind,
        asset_name: None,
        download_url: None,
        release_url: "https://github.com/keqingexe/Vellum-Browser/releases".to_string(),
    };

    let output = match Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "8",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: SoraBrowser-Updater",
            GITHUB_LATEST_RELEASE_API,
        ])
        .output()
    {
        Ok(o) if o.status.success() => o,
        _ => return fallback,
    };

    let Ok(json) = serde_json::from_slice::<Value>(&output.stdout) else {
        return fallback;
    };

    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or(current_version)
        .to_string();
    let release_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/keqingexe/Vellum-Browser/releases")
        .to_string();

    let mut asset_name = None;
    let mut download_url = None;
    if let Some(assets) = json.get("assets").and_then(|v| v.as_array()) {
        for asset in assets {
            let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let url = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if !name.is_empty() && !url.is_empty() && asset_matches_kind(name, install_kind) {
                asset_name = Some(name.to_string());
                download_url = Some(url.to_string());
                break;
            }
        }
    }

    let update_available = is_newer_version(current_version, &tag) && download_url.is_some();

    UpdateCheckResult {
        current_version: current_version.to_string(),
        latest_version: tag,
        update_available,
        install_kind,
        asset_name,
        download_url,
        release_url,
    }
}

/// Downloads the target release binary for the detected installation kind and starts the update.
pub fn download_and_install_update(
    download_url: &str,
    asset_name: &str,
    install_kind: InstallKind,
) -> Result<PathBuf, String> {
    let updates_dir = vellum_storage::resolve_user_data_dir().join("Updates");
    fs::create_dir_all(&updates_dir).map_err(|e| format!("Güncelleme klasörü oluşturulamadı: {e}"))?;
    let safe_name = Path::new(asset_name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("vellum-update");
    let dest_path = updates_dir.join(safe_name);

    let status = Command::new("curl")
        .args([
            "-fsSL",
            "-H",
            "User-Agent: VellumBrowser-Updater",
            "-o",
            &dest_path.to_string_lossy(),
            download_url,
        ])
        .status()
        .map_err(|e| format!("Güncelleme indirilemedi: {e}"))?;

    if !status.success() {
        return Err("GitHub Release dosyası indirilemedi.".to_string());
    }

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
                if installed {
                    let _ = Command::new("sora-browser").spawn();
                    std::process::exit(0);
                } else {
                    let _ = Command::new("xdg-open").arg(&dest_path).spawn();
                }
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
                let _ = Command::new("xdg-open").arg(&updates_dir).spawn();
            }
        }
    }

    Ok(dest_path)
}

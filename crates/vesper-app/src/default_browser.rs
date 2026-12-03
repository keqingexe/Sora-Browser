//! OS Default Browser Integration & System Helpers
//!
//! Linux: `xdg-settings`, `xdg-mime`, `~/.local/share/applications/vellum-browser.desktop`
//!        (with AppImage support), and `~/.config/mimeapps.list` fallback.
//! Windows: `ms-settings:defaultapps`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "linux")]
const DESKTOP_FILE_NAME: &str = "vellum-browser.desktop";

#[cfg(target_os = "linux")]
fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(target_os = "linux")]
fn run_cmd_stdout(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn update_mimeapps_list(desktop_file: &str) {
    let config_dir = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config"));
    let _ = fs::create_dir_all(&config_dir);
    let mimeapps_path = config_dir.join("mimeapps.list");
    let existing = fs::read_to_string(&mimeapps_path).unwrap_or_default();
    let mut lines: Vec<String> = existing.lines().map(|l| l.to_string()).collect();

    let target_mimes = [
        "x-scheme-handler/http",
        "x-scheme-handler/https",
        "text/html",
        "application/xhtml+xml",
    ];

    let section_start = match lines.iter().position(|l| l.trim() == "[Default Applications]") {
        Some(idx) => idx,
        None => {
            if !lines.is_empty() && !lines.last().map(|l| l.trim().is_empty()).unwrap_or(true) {
                lines.push(String::new());
            }
            lines.push("[Default Applications]".to_string());
            lines.len() - 1
        }
    };

    let mut section_end = lines.len();
    for (idx, line) in lines.iter().enumerate().skip(section_start + 1) {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section_end = idx;
            break;
        }
    }

    let mut updated_keys = std::collections::HashSet::new();
    let mut next_section: Vec<String> = lines[section_start + 1..section_end]
        .iter()
        .map(|line| {
            if let Some((key, _)) = line.split_once('=') {
                let k = key.trim();
                if target_mimes.contains(&k) {
                    updated_keys.insert(k.to_string());
                    return format!("{k}={desktop_file}");
                }
            }
            line.clone()
        })
        .collect();

    for mime in target_mimes {
        if !updated_keys.contains(mime) {
            next_section.push(format!("{mime}={desktop_file}"));
        }
    }

    let mut final_lines = Vec::with_capacity(lines.len() + target_mimes.len());
    final_lines.extend_from_slice(&lines[..=section_start]);
    final_lines.extend(next_section);
    final_lines.extend_from_slice(&lines[section_end..]);

    let mut content = final_lines.join("\n");
    if !content.ends_with('\n') {
        content.push('\n');
    }
    let _ = fs::write(mimeapps_path, content);
}

#[cfg(target_os = "linux")]
fn check_mimeapps_default() -> bool {
    let config_dir = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config"));
    let mimeapps_path = config_dir.join("mimeapps.list");
    let Ok(raw) = fs::read_to_string(mimeapps_path) else {
        return false;
    };
    raw.lines().any(|line| {
        if let Some((k, v)) = line.split_once('=') {
            k.trim() == "x-scheme-handler/http" && v.to_lowercase().contains("vellum")
        } else {
            false
        }
    })
}

/// Checks whether Vellum Browser is currently registered as the OS default web browser.
pub fn check_is_default_browser() -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Some(out) = run_cmd_stdout("xdg-settings", &["get", "default-web-browser"]) {
            if !out.is_empty() {
                return out.to_lowercase().contains("vellum");
            }
        }
        if let Some(out) =
            run_cmd_stdout("xdg-mime", &["query", "default", "x-scheme-handler/http"])
        {
            if !out.is_empty() {
                return out.to_lowercase().contains("vellum");
            }
        }
        return check_mimeapps_default();
    }

    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Registers Vellum Browser as the OS default web browser.
/// Returns `(is_default, opened_system_settings)`.
pub fn set_as_default_browser() -> (bool, bool) {
    #[cfg(target_os = "linux")]
    {
        let apps_dir = home_dir().join(".local").join("share").join("applications");
        let _ = fs::create_dir_all(&apps_dir);
        let desktop_path = apps_dir.join(DESKTOP_FILE_NAME);

        let exec_cmd = if let Ok(appimage) = env::var("APPIMAGE") {
            if !appimage.trim().is_empty() {
                format!("\"{}\" %U", appimage.trim())
            } else {
                let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("vellum-browser"));
                format!("\"{}\" %U", exe.display())
            }
        } else {
            let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("vellum-browser"));
            format!("\"{}\" %U", exe.display())
        };

        let desktop_entry = format!(
            "[Desktop Entry]\n\
             Version=1.0\n\
             Type=Application\n\
             Name=Vellum Browser\n\
             GenericName=Web Browser\n\
             Comment=Privacy-focused Zen desktop web browser\n\
             Exec={exec_cmd}\n\
             Icon=vellum-browser\n\
             Terminal=false\n\
             Categories=Network;WebBrowser;\n\
             MimeType=text/html;text/xml;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;\n\
             StartupWMClass=vellum-browser\n"
        );

        let _ = fs::write(&desktop_path, desktop_entry);
        let _ = Command::new("update-desktop-database")
            .arg(&apps_dir)
            .status();
        let _ = Command::new("xdg-settings")
            .args(["set", "default-web-browser", DESKTOP_FILE_NAME])
            .status();
        let _ = Command::new("xdg-mime")
            .args([
                "default",
                DESKTOP_FILE_NAME,
                "x-scheme-handler/http",
                "x-scheme-handler/https",
            ])
            .status();
        let _ = Command::new("xdg-mime")
            .args([
                "default",
                DESKTOP_FILE_NAME,
                "text/html",
                "application/xhtml+xml",
            ])
            .status();
        let _ = Command::new("gio")
            .args(["mime", "x-scheme-handler/http", DESKTOP_FILE_NAME])
            .status();
        let _ = Command::new("gio")
            .args(["mime", "x-scheme-handler/https", DESKTOP_FILE_NAME])
            .status();
        let _ = Command::new("kwriteconfig6")
            .args([
                "--file",
                "kdeglobals",
                "--group",
                "General",
                "--key",
                "BrowserApplication",
                DESKTOP_FILE_NAME,
            ])
            .status();

        update_mimeapps_list(DESKTOP_FILE_NAME);
        return (check_is_default_browser(), false);
    }

    #[cfg(target_os = "windows")]
    {
        let exe = env::current_exe()
            .unwrap_or_else(|_| PathBuf::from("vellum-browser.exe"))
            .display()
            .to_string();
        let open_cmd = format!("\"{exe}\" \"%1\"");
        let icon_val = format!("{exe},0");
        let exe_quoted = format!("\"{exe}\"");
        let reg_ops: &[&[&str]] = &[
            &["add", r"HKCU\Software\Clients\StartMenuInternet\VellumBrowser", "/ve", "/d", "Vellum Browser", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\VellumBrowser\DefaultIcon", "/ve", "/d", &icon_val, "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\VellumBrowser\shell\open\command", "/ve", "/d", &exe_quoted, "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\VellumBrowser\Capabilities", "/v", "ApplicationName", "/d", "Vellum Browser", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\VellumBrowser\Capabilities", "/v", "ApplicationDescription", "/d", "Privacy-first Zen desktop web browser", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\VellumBrowser\Capabilities", "/v", "ApplicationIcon", "/d", &icon_val, "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\VellumBrowser\Capabilities\URLAssociations", "/v", "http", "/d", "VellumBrowserURL", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\VellumBrowser\Capabilities\URLAssociations", "/v", "https", "/d", "VellumBrowserURL", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\VellumBrowser\Capabilities\FileAssociations", "/v", ".htm", "/d", "VellumBrowserHTML", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\VellumBrowser\Capabilities\FileAssociations", "/v", ".html", "/d", "VellumBrowserHTML", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\VellumBrowser\Capabilities\FileAssociations", "/v", ".xhtml", "/d", "VellumBrowserHTML", "/f"],
            &["add", r"HKCU\Software\RegisteredApplications", "/v", "Vellum Browser", "/d", r"Software\Clients\StartMenuInternet\VellumBrowser\Capabilities", "/f"],
            &["add", r"HKCU\Software\Classes\VellumBrowserURL", "/ve", "/d", "Vellum Browser URL", "/f"],
            &["add", r"HKCU\Software\Classes\VellumBrowserURL", "/v", "URL Protocol", "/d", "", "/f"],
            &["add", r"HKCU\Software\Classes\VellumBrowserURL\DefaultIcon", "/ve", "/d", &icon_val, "/f"],
            &["add", r"HKCU\Software\Classes\VellumBrowserURL\shell\open\command", "/ve", "/d", &open_cmd, "/f"],
            &["add", r"HKCU\Software\Classes\VellumBrowserHTML", "/ve", "/d", "Vellum Browser HTML Document", "/f"],
            &["add", r"HKCU\Software\Classes\VellumBrowserHTML\DefaultIcon", "/ve", "/d", &icon_val, "/f"],
            &["add", r"HKCU\Software\Classes\VellumBrowserHTML\shell\open\command", "/ve", "/d", &open_cmd, "/f"],
        ];
        for args in reg_ops {
            let _ = Command::new("reg.exe").args(*args).status();
        }
        let _ = Command::new("cmd")
            .args(["/C", "start", "", "ms-settings:defaultapps"])
            .spawn();
        return (false, true);
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        (true, false)
    }
}

/// Opens a local folder or file in the OS file manager.
pub fn open_path_in_os(path: &Path) {
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("explorer").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(path).spawn();
    }
}

/// Detects the current OS locale (e.g. `tr-TR`, `en-US`).
pub fn system_locale() -> String {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && trimmed != "C" && trimmed != "POSIX" {
                let base = trimmed.split('.').next().unwrap_or(trimmed);
                return base.replace('_', "-");
            }
        }
    }
    "en-US".to_string()
}

//! OS Default Browser Integration & System Helpers for Sora Browser
//!
//! Linux: `xdg-settings`, `xdg-mime`, `gio mime`, `kwriteconfig6`,
//!        `~/.local/share/applications/sora-browser.desktop` (with AppImage support),
//!        and `~/.config/mimeapps.list` fallback.
//! Windows: `HKCU\Software\RegisteredApplications` + `StartMenuInternet` + `ms-settings:defaultapps`.

use std::env;
#[cfg(target_os = "linux")]
use std::fs;
use std::path::Path;
#[cfg(any(target_os = "linux", target_os = "windows"))]
use std::path::PathBuf;
use std::process::Command;

#[cfg(target_os = "linux")]
const DESKTOP_FILE_NAME: &str = "sora-browser.desktop";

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
            k.trim() == "x-scheme-handler/http" && v.to_lowercase().contains("sora")
        } else {
            false
        }
    })
}

pub fn check_is_default_browser() -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Some(out) = run_cmd_stdout("xdg-settings", &["get", "default-web-browser"]) {
            if !out.is_empty() {
                return out.to_lowercase().contains("sora");
            }
        }
        if let Some(out) =
            run_cmd_stdout("xdg-mime", &["query", "default", "x-scheme-handler/http"])
        {
            if !out.is_empty() {
                return out.to_lowercase().contains("sora");
            }
        }
        return check_mimeapps_default();
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(out) = Command::new("reg.exe")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice",
                "/v",
                "ProgId",
            ])
            .output()
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
                return text.contains("sorabrowser") || text.contains("sora");
            }
        }
        false
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        false
    }
}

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
                let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("sora-app"));
                format!("\"{}\" %U", exe.display())
            }
        } else {
            let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("sora-app"));
            format!("\"{}\" %U", exe.display())
        };

        let desktop_entry = format!(
            "[Desktop Entry]\n\
             Version=1.0\n\
             Type=Application\n\
             Name=Sora Browser\n\
             GenericName=Web Browser\n\
             Comment=Privacy-focused Zen desktop web browser\n\
             Exec={exec_cmd}\n\
             Icon=sora-browser\n\
             Terminal=false\n\
             Categories=Network;WebBrowser;\n\
             MimeType=text/html;text/xml;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;\n\
             StartupWMClass=sora-browser\n"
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
            .unwrap_or_else(|_| PathBuf::from("sora-app.exe"))
            .display()
            .to_string();
        let open_cmd = format!("\"{exe}\" \"%1\"");
        let icon_val = format!("{exe},0");
        let exe_quoted = format!("\"{exe}\"");
        let reg_ops: &[&[&str]] = &[
            &["add", r"HKCU\Software\Clients\StartMenuInternet\SoraBrowser", "/ve", "/d", "Sora Browser", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\SoraBrowser\DefaultIcon", "/ve", "/d", &icon_val, "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\SoraBrowser\shell\open\command", "/ve", "/d", &exe_quoted, "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\SoraBrowser\Capabilities", "/v", "ApplicationName", "/d", "Sora Browser", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\SoraBrowser\Capabilities", "/v", "ApplicationDescription", "/d", "Privacy-first Zen desktop web browser", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\SoraBrowser\Capabilities", "/v", "ApplicationIcon", "/d", &icon_val, "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\SoraBrowser\Capabilities\URLAssociations", "/v", "http", "/d", "SoraBrowserURL", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\SoraBrowser\Capabilities\URLAssociations", "/v", "https", "/d", "SoraBrowserURL", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\SoraBrowser\Capabilities\FileAssociations", "/v", ".htm", "/d", "SoraBrowserHTML", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\SoraBrowser\Capabilities\FileAssociations", "/v", ".html", "/d", "SoraBrowserHTML", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\SoraBrowser\Capabilities\FileAssociations", "/v", ".xhtml", "/d", "SoraBrowserHTML", "/f"],
            &["add", r"HKCU\Software\RegisteredApplications", "/v", "Sora Browser", "/d", r"Software\Clients\StartMenuInternet\SoraBrowser\Capabilities", "/f"],
            &["add", r"HKCU\Software\Classes\SoraBrowserURL", "/ve", "/d", "Sora Browser URL", "/f"],
            &["add", r"HKCU\Software\Classes\SoraBrowserURL", "/v", "URL Protocol", "/d", "", "/f"],
            &["add", r"HKCU\Software\Classes\SoraBrowserURL\DefaultIcon", "/ve", "/d", &icon_val, "/f"],
            &["add", r"HKCU\Software\Classes\SoraBrowserURL\shell\open\command", "/ve", "/d", &open_cmd, "/f"],
            &["add", r"HKCU\Software\Classes\SoraBrowserHTML", "/ve", "/d", "Sora Browser HTML Document", "/f"],
            &["add", r"HKCU\Software\Classes\SoraBrowserHTML\DefaultIcon", "/ve", "/d", &icon_val, "/f"],
            &["add", r"HKCU\Software\Classes\SoraBrowserHTML\shell\open\command", "/ve", "/d", &open_cmd, "/f"],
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

pub fn play_os_notification_sound() {
    #[cfg(target_os = "linux")]
    {
        let sound_paths = [
            "/usr/share/sounds/freedesktop/stereo/message-new-instant.oga",
            "/usr/share/sounds/freedesktop/stereo/message.oga",
            "/usr/share/sounds/freedesktop/stereo/bell.oga",
        ];
        if let Some(sound) = sound_paths.iter().find(|p| Path::new(p).exists()) {
            if Command::new("pw-play").arg(sound).spawn().is_ok() {
                return;
            }
            if Command::new("paplay").arg(sound).spawn().is_ok() {
                return;
            }
        }
        let _ = Command::new("canberra-gtk-play")
            .args(["-i", "message-new-instant"])
            .spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("powershell")
            .args([
                "-NoProfile",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "[System.Media.SystemSounds]::Asterisk.Play()",
            ])
            .spawn();
    }
}

pub fn send_os_notification(title: &str, body: &str) {
    play_os_notification_sound();
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("notify-send")
            .args([
                "-a",
                "Sora Browser",
                "-i",
                "sora-browser",
                "-u",
                "normal",
                title,
                body,
            ])
            .spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let safe_title = title.replace('\'', " ");
        let safe_body = body.replace('\'', " ");
        let ps = format!(
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null; \
             $template = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
             $texts = $template.GetElementsByTagName('text'); \
             $texts.Item(0).AppendChild($template.CreateTextNode('{safe_title}')) > $null; \
             $texts.Item(1).AppendChild($template.CreateTextNode('{safe_body}')) > $null; \
             $toast = [Windows.UI.Notifications.ToastNotification]::new($template); \
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Sora Browser').Show($toast)"
        );
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .spawn();
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (title, body);
    }
}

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

/// Opens a native OS file-open dialog (`zenity`/`kdialog` on Linux, PowerShell on Windows).
pub fn pick_open_file(title: &str) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        if let Some(p) = run_cmd_stdout("zenity", &["--file-selection", "--title", title]) {
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
        if let Some(p) = run_cmd_stdout("kdialog", &["--getopenfilename", ".", "--title", title]) {
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
        None
    }
    #[cfg(target_os = "windows")]
    {
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = '{}'; if ($d.ShowDialog() -eq 'OK') {{ $d.FileName }}",
            title.replace('\'', "")
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps])
            .output()
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if s.is_empty() { None } else { Some(PathBuf::from(s)) }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = title;
        None
    }
}

/// Opens a native OS file-save dialog (`zenity`/`kdialog` on Linux, PowerShell on Windows).
pub fn pick_save_file(title: &str, default_name: &str) -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        if let Some(p) = run_cmd_stdout(
            "zenity",
            &[
                "--file-selection",
                "--save",
                "--confirm-overwrite",
                "--title",
                title,
                "--filename",
                default_name,
            ],
        ) {
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
        if let Some(p) = run_cmd_stdout("kdialog", &["--getsavefilename", default_name, "--title", title]) {
            if !p.is_empty() {
                return Some(PathBuf::from(p));
            }
        }
        None
    }
    #[cfg(target_os = "windows")]
    {
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.SaveFileDialog; $d.Title = '{}'; $d.FileName = '{}'; if ($d.ShowDialog() -eq 'OK') {{ $d.FileName }}",
            title.replace('\'', ""),
            default_name.replace('\'', "")
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps])
            .output()
            .ok()?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if s.is_empty() { None } else { Some(PathBuf::from(s)) }
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (title, default_name);
        None
    }
}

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

//! OS Default Browser Integration & System Helpers for Sora Browser
//!
//! Linux: `xdg-settings`, `xdg-mime`, `gio mime`, `kwriteconfig6`,
//!        `~/.local/share/applications/sora-browser.desktop` (with AppImage support),
//!        and `~/.config/mimeapps.list` fallback.
//! Windows: `HKCU\Software\RegisteredApplications` + `StartMenuInternet` + `ms-settings:defaultapps`.

use std::env;
use std::fs;
use std::path::Path;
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
             MimeType=text/html;text/xml;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;application/pdf;application/vnd.openxmlformats-officedocument.wordprocessingml.document;application/json;text/csv;text/markdown;text/plain;image/png;image/jpeg;image/webp;image/svg+xml;\n\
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
            &["add", r"HKCU\Software\Clients\StartMenuInternet\SoraBrowser\Capabilities\FileAssociations", "/v", ".pdf", "/d", "SoraBrowserHTML", "/f"],
            &["add", r"HKCU\Software\Clients\StartMenuInternet\SoraBrowser\Capabilities\FileAssociations", "/v", ".docx", "/d", "SoraBrowserHTML", "/f"],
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

#[allow(dead_code)]
static LAST_NOTIF_SOUND: std::sync::OnceLock<std::sync::Mutex<Option<std::time::Instant>>> =
    std::sync::OnceLock::new();

#[allow(dead_code)]
pub fn play_os_notification_sound() {
    let lock = LAST_NOTIF_SOUND.get_or_init(|| std::sync::Mutex::new(None));
    if let Ok(mut guard) = lock.lock() {
        let now = std::time::Instant::now();
        if let Some(prev) = *guard {
            if now.duration_since(prev) < std::time::Duration::from_millis(2000) {
                return;
            }
        }
        *guard = Some(now);
    }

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
    // Notification sound is handled exclusively by Sora Browser's soft Web Audio chime
    // (never play the harsh freedesktop/OS alert beep here).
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
                "-h",
                "boolean:suppress-sound:true",
                "--",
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
        if path.is_dir() {
            for fm in ["dolphin", "thunar", "nautilus", "nemo", "pcmanfm", "pcmanfm-qt", "caja"] {
                if Command::new(fm).arg(path).spawn().is_ok() {
                    return;
                }
            }
        }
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

/// Creates a native OS Desktop shortcut (`.desktop` on Linux, `.lnk` on Windows)
/// that launches the given URL directly inside Sora Browser.
pub fn create_desktop_shortcut(url: &str, title: &str) -> Result<PathBuf, String> {
    let trimmed_url = url.trim();
    if !trimmed_url.starts_with("http://") && !trimmed_url.starts_with("https://") {
        return Err("Only http/https websites can be added as desktop shortcuts.".to_string());
    }

    let host = trimmed_url
        .strip_prefix("https://")
        .or_else(|| trimmed_url.strip_prefix("http://"))
        .unwrap_or(trimmed_url)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("website")
        .to_lowercase();

    let clean_title = title.trim();
    let display_name = if clean_title.is_empty() {
        host.clone()
    } else {
        clean_title.to_string()
    };

    let safe_file_stem: String = display_name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' | '\n' | '\r' => ' ',
            _ => c,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let safe_file_stem = if safe_file_stem.is_empty() {
        "Sora Web App".to_string()
    } else {
        safe_file_stem.chars().take(60).collect()
    };

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;

        let desktop_dir = run_cmd_stdout("xdg-user-dir", &["DESKTOP"])
            .filter(|s| !s.is_empty() && s != "/")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let d1 = home_dir().join("Desktop");
                if d1.exists() {
                    d1
                } else {
                    let d2 = home_dir().join("Masaüstü");
                    if d2.exists() { d2 } else { d1 }
                }
            });
        let _ = fs::create_dir_all(&desktop_dir);

        let launcher = {
            let local_bin = home_dir().join(".local/bin/sora-browser");
            if local_bin.exists() {
                local_bin.to_string_lossy().to_string()
            } else if let Ok(appimage) = env::var("APPIMAGE") {
                if !appimage.trim().is_empty() {
                    appimage
                } else {
                    env::current_exe()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_else(|_| "sora-browser".to_string())
                }
            } else {
                env::current_exe()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|_| "sora-browser".to_string())
            }
        };

        // Best-effort site favicon download so the desktop shortcut has the real website icon
        let mut icon_value = "sora-browser".to_string();
        if !host.is_empty() {
            let icon_slug: String = host
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            let icons_dir = home_dir().join(".local/share/icons/hicolor/128x128/apps");
            let _ = fs::create_dir_all(&icons_dir);
            let icon_path = icons_dir.join(format!("sora-site-{icon_slug}.png"));
            let favicon_url = format!("https://www.google.com/s2/favicons?domain={host}&sz=128");
            if let Ok(status) = Command::new("curl")
                .args([
                    "-fsSL",
                    "--max-time",
                    "5",
                    "-o",
                    &icon_path.to_string_lossy(),
                    &favicon_url,
                ])
                .status()
            {
                if status.success()
                    && fs::metadata(&icon_path).map(|m| m.len() > 100).unwrap_or(false)
                {
                    icon_value = icon_path.to_string_lossy().to_string();
                }
            }
        }

        let shortcut_path = desktop_dir.join(format!("{safe_file_stem}.desktop"));
        let safe_display: String = display_name
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        let safe_url: String = trimmed_url
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        let escaped_url = safe_url
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('`', "\\`")
            .replace('$', "\\$")
            .replace('%', "%%");
        let desktop_content = format!(
            "[Desktop Entry]\n\
             Version=1.0\n\
             Type=Application\n\
             Name={safe_display}\n\
             Comment={safe_display} (Sora Browser)\n\
             Exec=\"{launcher}\" \"{escaped_url}\"\n\
             Icon={icon_value}\n\
             Terminal=false\n\
             StartupNotify=true\n\
             Categories=Network;WebBrowser;\n"
        );
        fs::write(&shortcut_path, desktop_content)
            .map_err(|e| format!("Failed to write desktop shortcut: {e}"))?;
        let _ = fs::set_permissions(&shortcut_path, fs::Permissions::from_mode(0o755));
        Ok(shortcut_path)
    }

    #[cfg(target_os = "windows")]
    {
        let desktop_dir = env::var("USERPROFILE")
            .map(|p| PathBuf::from(p).join("Desktop"))
            .unwrap_or_else(|_| PathBuf::from("."));
        let shortcut_path = desktop_dir.join(format!("{safe_file_stem}.lnk"));
        let exe_path = env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "sora-app.exe".to_string());
        let ps_lnk = shortcut_path.to_string_lossy().replace('\'', "''");
        let ps_exe = exe_path.replace('\'', "''");
        let ps_url = trimmed_url
            .chars()
            .filter(|c| !c.is_control() && *c != '"')
            .collect::<String>()
            .replace('\'', "''");
        let ps_desc = display_name
            .chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .replace('\'', "''");
        let ps = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $s = $ws.CreateShortcut('{ps_lnk}'); \
             $s.TargetPath = '{ps_exe}'; \
             $s.Arguments = '\"{ps_url}\"'; \
             $s.Description = '{ps_desc} - Sora Browser'; \
             $s.Save()"
        );
        let status = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
            .status()
            .map_err(|e| format!("Failed to run PowerShell: {e}"))?;
        if status.success() {
            Ok(shortcut_path)
        } else {
            Err("PowerShell shortcut creation failed.".to_string())
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Err("Desktop shortcuts are only supported on Linux and Windows.".to_string())
    }
}

pub fn copy_text_to_clipboard(text: &str) {
    if text.is_empty() {
        return;
    }
    #[cfg(target_os = "linux")]
    {
        use std::io::Write;
        use std::process::Stdio;
        let candidates: &[(&str, &[&str])] = &[
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
        ];
        for (bin, args) in candidates {
            if let Ok(mut child) = Command::new(bin)
                .args(*args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                let _ = child.wait();
                return;
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        use std::io::Write;
        use std::process::Stdio;
        if let Ok(mut child) = Command::new("clip.exe")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
        }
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

pub fn custom_certs_dir() -> PathBuf {
    let dir = sora_storage::resolve_user_data_dir().join("Certificates");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn has_custom_certificates() -> bool {
    let dir = custom_certs_dir();
    fs::read_dir(&dir)
        .map(|it| {
            it.flatten().any(|e| {
                e.path()
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|ext| matches!(ext.to_lowercase().as_str(), "crt" | "cer" | "pem" | "der"))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

fn inspect_cert_file(path: &Path, custom: bool) -> Option<serde_json::Value> {
    let fname = path.file_name()?.to_string_lossy().to_string();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&fname)
        .to_string();

    let mut subject = stem.clone();
    let mut valid_from = String::from("—");
    let mut valid_to = String::from("—");
    let mut fp = String::from("—");

    let out = Command::new("openssl")
        .args([
            "x509",
            "-in",
            &path.to_string_lossy(),
            "-noout",
            "-subject",
            "-dates",
            "-fingerprint",
            "-sha256",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .or_else(|| {
            Command::new("openssl")
                .args([
                    "x509",
                    "-inform",
                    "DER",
                    "-in",
                    &path.to_string_lossy(),
                    "-noout",
                    "-subject",
                    "-dates",
                    "-fingerprint",
                    "-sha256",
                ])
                .output()
                .ok()
                .filter(|o| o.status.success())
        });

    if let Some(o) = out {
        let text = String::from_utf8_lossy(&o.stdout);
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("subject=") {
                // Extract CN= if present for a cleaner display name
                let cn = v
                    .split(',')
                    .map(|p| p.trim())
                    .find_map(|p| p.strip_prefix("CN=").or_else(|| p.strip_prefix("CN = ")))
                    .map(|s| s.trim().to_string());
                subject = cn.filter(|s| !s.is_empty()).unwrap_or_else(|| v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("notBefore=") {
                valid_from = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("notAfter=") {
                valid_to = v.trim().to_string();
            } else if let Some((_, v)) = line.split_once("Fingerprint=") {
                fp = v.trim().to_string();
            }
        }
    }

    Some(serde_json::json!({
        "id": fname,
        "subject": subject,
        "issuer": if custom { "Sora Custom CA" } else { "System Root CA" },
        "validFrom": valid_from,
        "validTo": valid_to,
        "fingerprint256": fp,
        "custom": custom
    }))
}

pub fn list_certificates_summary(active_url: Option<&str>) -> serde_json::Value {
    let mut certs: Vec<serde_json::Value> = Vec::new();

    // 1. User-imported custom certificates (e.g. MEB, corporate CA) — always shown first!
    let custom_dir = custom_certs_dir();
    if let Ok(entries) = fs::read_dir(&custom_dir) {
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            if p.is_file() {
                if let Some(val) = inspect_cert_file(&p, true) {
                    certs.push(val);
                }
            }
        }
    }

    // 2. System trusted root certificates (Linux /etc/ssl/certs)
    #[cfg(target_os = "linux")]
    {
        let sys_dir = Path::new("/etc/ssl/certs");
        if let Ok(entries) = fs::read_dir(sys_dir) {
            let mut seen = std::collections::HashSet::new();
            for entry in entries.flatten() {
                let p = entry.path();
                let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
                if ext != "pem" && ext != "crt" {
                    continue;
                }
                let name = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .replace('_', " ");
                if name.is_empty() || !seen.insert(name.clone()) {
                    continue;
                }
                certs.push(serde_json::json!({
                    "id": p.file_name().and_then(|s| s.to_str()).unwrap_or(""),
                    "subject": name,
                    "issuer": "System Root CA",
                    "validFrom": "System Store",
                    "validTo": "Trusted",
                    "fingerprint256": p.to_string_lossy().to_string(),
                    "custom": false
                }));
                if certs.len() >= 160 {
                    break;
                }
            }
        }
    }

    let active_site = active_url.and_then(|u| {
        if u.starts_with("https://") || u.starts_with("http://") {
            let secure = u.starts_with("https://");
            let host = u
                .strip_prefix("https://")
                .or_else(|| u.strip_prefix("http://"))
                .unwrap_or(u)
                .split(['/', '?', '#'])
                .next()
                .unwrap_or(u);
            Some(serde_json::json!({
                "host": host,
                "protocol": if secure { "HTTPS (TLS 1.3)" } else { "HTTP" },
                "secure": secure
            }))
        } else {
            None
        }
    });

    serde_json::json!({
        "totalRootCount": certs.len(),
        "activeSite": active_site,
        "rootCertificates": certs
    })
}

pub fn import_custom_certificate() -> Result<String, String> {
    let Some(picked) = pick_open_file("Sertifika Seç (.crt, .cer, .pem, .der)") else {
        return Err("İptal edildi".to_string());
    };
    let raw = fs::read(&picked).map_err(|e| format!("Dosya okunamadı: {e}"))?;
    if raw.is_empty() {
        return Err("Seçilen dosya boş.".to_string());
    }

    let stem = picked
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom-ca")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>();
    let safe_stem = if stem.is_empty() {
        "custom-ca".to_string()
    } else {
        stem
    };
    let dest = custom_certs_dir().join(format!("{safe_stem}.crt"));

    // Convert DER (.cer) to PEM automatically if needed so NSS / OpenSSL / Chromium read it cleanly
    let is_pem = String::from_utf8_lossy(&raw).contains("BEGIN CERTIFICATE");
    if is_pem {
        fs::write(&dest, &raw).map_err(|e| format!("Sertifika kaydedilemedi: {e}"))?;
    } else {
        let conv = Command::new("openssl")
            .args([
                "x509",
                "-inform",
                "DER",
                "-in",
                &picked.to_string_lossy(),
                "-outform",
                "PEM",
                "-out",
                &dest.to_string_lossy(),
            ])
            .status();
        if !conv.map(|s| s.success()).unwrap_or(false) {
            // Fallback: store raw bytes so CEF cert error handler still knows a custom cert exists
            fs::write(&dest, &raw).map_err(|e| format!("Sertifika kaydedilemedi: {e}"))?;
        }
    }

    #[cfg(target_os = "linux")]
    let nick = format!("Sora-{safe_stem}");

    #[cfg(target_os = "linux")]
    {
        let nssdb = home_dir().join(".pki").join("nssdb");
        let _ = fs::create_dir_all(&nssdb);
        let db_arg = format!("sql:{}", nssdb.display());
        if !nssdb.join("cert9.db").exists() {
            let _ = Command::new("certutil")
                .args(["-d", &db_arg, "-N", "--empty-password"])
                .status();
        }
        let _ = Command::new("certutil")
            .args(["-d", &db_arg, "-D", "-n", &nick])
            .status();
        let _ = Command::new("certutil")
            .args([
                "-d",
                &db_arg,
                "-A",
                "-t",
                "C,,",
                "-n",
                &nick,
                "-i",
                &dest.to_string_lossy(),
            ])
            .status();
    }

    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("certutil")
            .args(["-user", "-addstore", "Root", &dest.to_string_lossy()])
            .status();
    }

    Ok(format!("{safe_stem}.crt"))
}

pub fn remove_custom_certificate(id: &str) -> Result<(), String> {
    let safe_name = Path::new(id)
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "Geçersiz sertifika adı".to_string())?;
    let path = custom_certs_dir().join(safe_name);
    let stem = Path::new(safe_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(safe_name);
    #[cfg(target_os = "linux")]
    let nick = format!("Sora-{stem}");

    #[cfg(target_os = "linux")]
    {
        let nssdb = home_dir().join(".pki").join("nssdb");
        let db_arg = format!("sql:{}", nssdb.display());
        let _ = Command::new("certutil")
            .args(["-d", &db_arg, "-D", "-n", &nick])
            .status();
    }

    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("Sertifika silinemedi: {e}"))?;
    }
    Ok(())
}

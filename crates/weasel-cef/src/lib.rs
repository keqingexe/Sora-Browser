//! Weasel Browser CEF (Chromium Embedded Framework) Chrome Runtime Layer
//!
//! Orchestrates:
//! - Persistent `root_cache_path` / `cache_path` under `WeaselBrowser/UserData`
//! - Multi-browser view isolation with instant show/hide tab switching
//! - Pure Chrome `User-Agent` & Google OAuth stealth (`--disable-blink-features=AutomationControlled`)
//! - `on_before_resource_load` backed by `weasel-privacy` (`adblock-rust` + HTTPS upgrade)
//! - `on_load_end` injecting the built-in Web Audio API Volume Booster (0%–300% `GainNode` + 150Hz `BiquadFilterNode`)
//! - `on_before_popup` capturing `target="_blank"` / OAuth popups into Weasel tabs

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use weasel_ipc::{DownloadState, IpcEvent, PermissionKind, ViewportRect};
use weasel_privacy::{PrivacyEngine, ShieldDecision};
use weasel_storage::resolve_user_data_dir;

pub const CHROME_UA_VERSION: &str = "134.0.6998.205";
pub const CHROME_UA_MAJOR: &str = "134";

/// Returns a pure, Google OAuth-compatible Chrome User-Agent without Electron, Weasel, or CEF tokens.
pub fn build_clean_chrome_user_agent() -> String {
    let os_token = if cfg!(target_os = "windows") {
        "Windows NT 10.0; Win64; x64"
    } else if cfg!(target_os = "macos") {
        "Macintosh; Intel Mac OS X 10_15_7"
    } else {
        "X11; Linux x86_64"
    };
    format!(
        "Mozilla/5.0 ({os_token}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{CHROME_UA_VERSION} Safari/537.36"
    )
}

/// Returns a document-start stealth script aligning `navigator.webdriver`,
/// `navigator.userAgentData`, and `window.chrome` with standard desktop Google Chrome.
pub fn google_oauth_stealth_script() -> String {
    let platform = if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Linux"
    };
    format!(
        r#"(function() {{
  try {{
    Object.defineProperty(Navigator.prototype, 'webdriver', {{
      get: () => false,
      configurable: true
    }});
  }} catch (_) {{}}
  try {{
    const brands = [
      {{ brand: 'Chromium', version: '{CHROME_UA_MAJOR}' }},
      {{ brand: 'Google Chrome', version: '{CHROME_UA_MAJOR}' }},
      {{ brand: 'Not:A-Brand', version: '24' }}
    ];
    const fullBrands = [
      {{ brand: 'Chromium', version: '{CHROME_UA_VERSION}' }},
      {{ brand: 'Google Chrome', version: '{CHROME_UA_VERSION}' }},
      {{ brand: 'Not:A-Brand', version: '24.0.0.0' }}
    ];
    const patched = {{
      brands,
      mobile: false,
      platform: '{platform}',
      getHighEntropyValues: async () => ({{
        brands,
        fullVersionList: fullBrands,
        mobile: false,
        platform: '{platform}',
        uaFullVersion: '{CHROME_UA_VERSION}'
      }}),
      toJSON: () => ({{ brands, mobile: false, platform: '{platform}' }})
    }};
    Object.defineProperty(Navigator.prototype, 'userAgentData', {{
      get: () => patched,
      configurable: true
    }});
  }} catch (_) {{}}
  try {{
    if (!window.chrome) {{
      Object.defineProperty(window, 'chrome', {{
        value: {{ runtime: {{}} }},
        writable: true,
        configurable: true
      }});
    }}
  }} catch (_) {{}}
}})();"#
    )
}

/// Built-in Web Audio API Volume Booster (`GainNode` 0%–300%) + 150Hz `BiquadFilterNode` Bass Boost,
/// Audio-Only mode, Picture-in-Picture, and media transport controller injected via `on_load_end`.
pub fn weasel_audio_engine_script() -> &'static str {
    r#"(function() {
  if (window.__WEASEL_MEDIA__) return;

  let audioCtx = null;
  let gainNode = null;
  let bassNode = null;
  let eqNodes = [];
  const EQ_FREQS = [60, 230, 910, 3600, 14000];
  let currentEq = [0, 0, 0, 0, 0];
  const hookedElements = new WeakSet();
  let currentGain = 1.0;
  let currentBass = false;
  let currentMuted = false;
  let audioOnlyEnabled = false;

  function ensureAudioGraph() {
    if (!audioCtx) {
      const Ctx = window.AudioContext || window.webkitAudioContext;
      if (!Ctx) return null;
      audioCtx = new Ctx();
      bassNode = audioCtx.createBiquadFilter();
      bassNode.type = 'lowshelf';
      bassNode.frequency.value = 150;
      bassNode.gain.value = currentBass ? 9 : 0;

      eqNodes = EQ_FREQS.map((freq, idx) => {
        const node = audioCtx.createBiquadFilter();
        node.type = idx === 0 ? 'lowshelf' : idx === EQ_FREQS.length - 1 ? 'highshelf' : 'peaking';
        node.frequency.value = freq;
        if (node.type === 'peaking') node.Q.value = 1.1;
        node.gain.value = currentEq[idx] || 0;
        return node;
      });

      gainNode = audioCtx.createGain();
      gainNode.gain.value = currentGain;

      let prev = bassNode;
      for (const n of eqNodes) {
        prev.connect(n);
        prev = n;
      }
      prev.connect(gainNode);
      gainNode.connect(audioCtx.destination);
    }
    if (audioCtx.state === 'suspended') {
      audioCtx.resume().catch(() => {});
    }
    return audioCtx;
  }

  function attachElement(el) {
    if (hookedElements.has(el)) return;
    try {
      const ctx = ensureAudioGraph();
      if (!ctx || !bassNode) return;
      const src = ctx.createMediaElementSource(el);
      src.connect(bassNode);
      hookedElements.add(el);
    } catch (_) {}
  }

  function allMediaElements() {
    return Array.from(document.querySelectorAll('video, audio'));
  }

  function applyAudioOnlyCss(enabled) {
    let style = document.getElementById('weasel-audio-only-style');
    if (enabled) {
      if (!style) {
        style = document.createElement('style');
        style.id = 'weasel-audio-only-style';
        style.textContent = `
          video {
            opacity: 0.01 !important;
            filter: brightness(0) !important;
            pointer-events: none !important;
          }
          .html5-video-container::after {
            content: 'Weasel Saf Ses Modu Aktif';
            position: absolute;
            inset: 0;
            display: flex;
            align-items: center;
            justify-content: center;
            background: #0B0C10;
            color: #FF9966;
            font-family: Georgia, serif;
            font-size: 15px;
            letter-spacing: 0.04em;
            z-index: 9999;
          }
        `;
        (document.head || document.documentElement).appendChild(style);
      }
    } else if (style) {
      style.remove();
    }
  }

  const controller = {
    setVolume(percent, bassBoost) {
      currentGain = Math.max(0, Math.min(400, Number(percent) || 100)) / 100;
      currentBass = Boolean(bassBoost);
      const media = allMediaElements();
      if (currentGain !== 1.0 || currentBass || currentEq.some((v) => v !== 0)) {
        media.forEach(attachElement);
      }
      if (gainNode) gainNode.gain.value = currentGain;
      if (bassNode) bassNode.gain.value = currentBass ? 9 : 0;
      media.forEach((el) => {
        if (!hookedElements.has(el)) {
          el.volume = Math.min(1, currentGain);
        }
      });
    },
    setEqualizer(bands) {
      if (!Array.isArray(bands) || bands.length !== 5) return;
      currentEq = bands.map((v) => Math.max(-12, Math.min(12, Number(v) || 0)));
      const media = allMediaElements();
      if (currentEq.some((v) => v !== 0) || currentGain !== 1.0 || currentBass) {
        media.forEach(attachElement);
      }
      if (eqNodes.length === 5) {
        eqNodes.forEach((node, idx) => {
          node.gain.value = currentEq[idx];
        });
      }
    },
    setMuted(muted) {
      currentMuted = Boolean(muted);
      allMediaElements().forEach((el) => {
        el.muted = currentMuted;
      });
    },
    setAudioOnly(enabled) {
      audioOnlyEnabled = Boolean(enabled);
      applyAudioOnlyCss(audioOnlyEnabled);
    },
    togglePiP() {
      if (document.pictureInPictureElement) {
        document.exitPictureInPicture().catch(() => {});
        return;
      }
      const videos = Array.from(document.querySelectorAll('video'));
      const target = videos.find((v) => !v.paused && v.readyState >= 2) || videos[0];
      if (target && typeof target.requestPictureInPicture === 'function') {
        target.requestPictureInPicture().catch(() => {});
      }
    },
    transport(action) {
      const media = allMediaElements();
      const active = media.find((m) => !m.paused) || media[0];
      if (action === 'playPause') {
        if (active) {
          if (active.paused) active.play().catch(() => {});
          else active.pause();
        }
      } else if (action === 'next') {
        const nextBtn = document.querySelector('.ytp-next-button, [data-testid="control-button-skip-forward"]');
        if (nextBtn) nextBtn.click();
      } else if (action === 'previous') {
        const prevBtn = document.querySelector('.ytp-prev-button, [data-testid="control-button-skip-back"]');
        if (prevBtn) prevBtn.click();
      }
    }
  };

  window.__WEASEL_MEDIA__ = controller;
})();"#
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenderBackendMode {
    CefChromeRuntime,
    NativeWebViewFallback,
}

pub fn detect_render_backend() -> RenderBackendMode {
    #[cfg(feature = "cef-sys")]
    {
        return RenderBackendMode::CefChromeRuntime;
    }
    #[cfg(not(feature = "cef-sys"))]
    {
        RenderBackendMode::NativeWebViewFallback
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidevineRegistration {
    pub registered: bool,
    pub cdm_path: Option<PathBuf>,
    pub manifest_path: Option<PathBuf>,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareDeviceInfo {
    pub device_id: String,
    pub kind: String,
    pub name: String,
    pub vendor_id: String,
    pub product_id: String,
    pub manufacturer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SslCertificateInfo {
    pub host: String,
    pub protocol: String,
    pub secure: bool,
    pub subject: String,
    pub issuer: String,
    pub valid_from: String,
    pub valid_to: String,
    pub fingerprint256: String,
}

/// Scans connected WebHID / WebUSB / WebBluetooth devices on the host OS (VID/PID + product name).
pub fn scan_hardware_devices(kind: &str) -> Vec<HardwareDeviceInfo> {
    let mut devices = Vec::new();
    #[cfg(target_os = "linux")]
    {
        if kind == "hid" || kind == "all" {
            if let Ok(entries) = fs::read_dir("/sys/class/hidraw") {
                for entry in entries.flatten() {
                    let dev_name = entry.file_name().to_string_lossy().to_string();
                    let uevent_path = entry.path().join("device").join("uevent");
                    if let Ok(raw) = fs::read_to_string(uevent_path) {
                        let mut name = format!("HID Device ({dev_name})");
                        let mut vid = "0000".to_string();
                        let mut pid = "0000".to_string();
                        for line in raw.lines() {
                            if let Some(val) = line.strip_prefix("HID_NAME=") {
                                name = val.trim().to_string();
                            } else if let Some(val) = line.strip_prefix("HID_ID=") {
                                let parts: Vec<&str> = val.split(':').collect();
                                if parts.len() == 3 {
                                    vid = parts[1].trim_start_matches('0').to_string();
                                    pid = parts[2].trim_start_matches('0').to_string();
                                    if vid.is_empty() { vid = "0000".to_string(); }
                                    if pid.is_empty() { pid = "0000".to_string(); }
                                }
                            }
                        }
                        devices.push(HardwareDeviceInfo {
                            device_id: format!("hid:{dev_name}"),
                            kind: "hid".to_string(),
                            name,
                            vendor_id: format!("0x{}", vid.to_uppercase()),
                            product_id: format!("0x{}", pid.to_uppercase()),
                            manufacturer: "HID Peripheral".to_string(),
                        });
                    }
                }
            }
        }
        if kind == "usb" || kind == "all" {
            if let Ok(entries) = fs::read_dir("/sys/bus/usb/devices") {
                for entry in entries.flatten() {
                    let base = entry.path();
                    let Ok(vid) = fs::read_to_string(base.join("idVendor")) else {
                        continue;
                    };
                    let Ok(pid) = fs::read_to_string(base.join("idProduct")) else {
                        continue;
                    };
                    let product = fs::read_to_string(base.join("product"))
                        .map(|s| s.trim().to_string())
                        .unwrap_or_else(|_| "USB Device".to_string());
                    let manufacturer = fs::read_to_string(base.join("manufacturer"))
                        .map(|s| s.trim().to_string())
                        .unwrap_or_else(|_| "USB Vendor".to_string());
                    let dev_id = entry.file_name().to_string_lossy().to_string();
                    devices.push(HardwareDeviceInfo {
                        device_id: format!("usb:{dev_id}"),
                        kind: "usb".to_string(),
                        name: product,
                        vendor_id: format!("0x{}", vid.trim().to_uppercase()),
                        product_id: format!("0x{}", pid.trim().to_uppercase()),
                        manufacturer,
                    });
                }
            }
        }
    }
    let _ = kind;
    devices
}

/// Inspects live X.509 SSL/TLS certificate details for an HTTPS URL.
pub fn inspect_site_ssl(raw_url: &str) -> SslCertificateInfo {
    let is_https = raw_url.starts_with("https://");
    let host = raw_url
        .split("://")
        .nth(1)
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_lowercase();

    let mut info = SslCertificateInfo {
        host: host.clone(),
        protocol: if is_https { "HTTPS".to_string() } else { "HTTP".to_string() },
        secure: false,
        subject: if host.is_empty() { "Unknown".to_string() } else { format!("CN={host}") },
        issuer: if is_https { "Doğrulanamadı".to_string() } else { "Şifresiz HTTP".to_string() },
        valid_from: "-".to_string(),
        valid_to: "-".to_string(),
        fingerprint256: "-".to_string(),
    };

    let is_local_or_private = host == "localhost"
        || host == "::1"
        || host == "0.0.0.0"
        || host.ends_with(".local")
        || host.starts_with("127.")
        || host.starts_with("10.")
        || host.starts_with("169.254.")
        || host.starts_with("192.168.");

    if !is_https
        || host.is_empty()
        || is_local_or_private
        || host.starts_with('-')
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return info;
    }

    #[cfg(unix)]
    {
        use std::process::{Command, Stdio};
        let connect_arg = format!("{host}:443");
        if let Ok(s_client) = Command::new("timeout")
            .args([
                "6",
                "openssl",
                "s_client",
                "-verify_return_error",
                "-servername",
                &host,
                "-connect",
                &connect_arg,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Ok(output) = s_client.wait_with_output() {
                let verify_ok = output.status.success();
                if let Ok(mut x509) = Command::new("openssl")
                    .args([
                        "x509",
                        "-noout",
                        "-subject",
                        "-issuer",
                        "-dates",
                        "-fingerprint",
                        "-sha256",
                    ])
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    if let Some(mut stdin) = x509.stdin.take() {
                        use std::io::Write;
                        let _ = stdin.write_all(&output.stdout);
                    }
                    if let Ok(parsed) = x509.wait_with_output() {
                        if parsed.status.success() {
                            let text = String::from_utf8_lossy(&parsed.stdout);
                            for line in text.lines() {
                                if let Some(v) = line.strip_prefix("subject=") {
                                    info.subject = v.trim().to_string();
                                } else if let Some(v) = line.strip_prefix("issuer=") {
                                    info.issuer = v.trim().to_string();
                                } else if let Some(v) = line.strip_prefix("notBefore=") {
                                    info.valid_from = v.trim().to_string();
                                } else if let Some(v) = line.strip_prefix("notAfter=") {
                                    info.valid_to = v.trim().to_string();
                                } else if let Some(v) = line.strip_prefix("sha256 Fingerprint=") {
                                    info.fingerprint256 = v.trim().to_string();
                                }
                            }
                            info.secure = verify_ok && info.fingerprint256 != "-";
                            if info.secure {
                                info.protocol = "HTTPS (Doğrulanmış TLS)".to_string();
                            }
                        }
                    }
                }
            }
        }
    }

    info
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaHardwareConfig {
    pub enable_gpu_video_decode: bool,
    pub enable_proprietary_codecs: bool,
    pub enable_eme_drm: bool,
    pub ffmpeg_lib_path: Option<PathBuf>,
    pub widevine_cdm_path: Option<PathBuf>,
    pub widevine_registration: WidevineRegistration,
}

impl MediaHardwareConfig {
    pub fn detect(user_data_dir: &std::path::Path) -> Self {
        let ffmpeg_candidates = [
            "/usr/lib/libavcodec.so",
            "/usr/lib64/libavcodec.so",
            "/usr/lib/x86_64-linux-gnu/libavcodec.so",
            "/usr/lib/aarch64-linux-gnu/libavcodec.so",
        ];
        let ffmpeg_lib_path = ffmpeg_candidates
            .iter()
            .map(PathBuf::from)
            .find(|p| p.exists());

        let profile_widevine_dir = user_data_dir.join("WidevineCdm");
        let _ = fs::create_dir_all(&profile_widevine_dir);

        let app_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));

        #[cfg(target_os = "windows")]
        let widevine_candidates = [
            profile_widevine_dir.join("widevinecdm.dll"),
            app_dir.join("WidevineCdm").join("widevinecdm.dll"),
            PathBuf::from(r"C:\Program Files\Google\Chrome\Application\WidevineCdm\_platform_specific\win_x64\widevinecdm.dll"),
            PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\WidevineCdm\_platform_specific\win_x64\widevinecdm.dll"),
            PathBuf::from(r"C:\Program Files\BraveSoftware\Brave-Browser\Application\WidevineCdm\_platform_specific\win_x64\widevinecdm.dll"),
        ];

        #[cfg(not(target_os = "windows"))]
        let widevine_candidates = [
            profile_widevine_dir.join("libwidevinecdm.so"),
            app_dir.join("WidevineCdm").join("libwidevinecdm.so"),
            PathBuf::from("/opt/google/chrome/WidevineCdm/_platform_specific/linux_x64/libwidevinecdm.so"),
            PathBuf::from("/usr/lib/chromium/WidevineCdm/_platform_specific/linux_x64/libwidevinecdm.so"),
            PathBuf::from("/opt/brave.com/brave/WidevineCdm/_platform_specific/linux_x64/libwidevinecdm.so"),
            PathBuf::from("/usr/lib/firefox/gmp-widevinecdm/system-installed/libwidevinecdm.so"),
        ];

        let detected = widevine_candidates.into_iter().find(|p| p.exists());
        let widevine_cdm_path = detected.map(|src| {
            let file_name = if cfg!(target_os = "windows") {
                "widevinecdm.dll"
            } else {
                "libwidevinecdm.so"
            };
            let dest = profile_widevine_dir.join(file_name);
            if src != dest && !dest.exists() {
                #[cfg(unix)]
                let _ = std::os::unix::fs::symlink(&src, &dest);
                #[cfg(windows)]
                let _ = fs::copy(&src, &dest);
            }
            if dest.exists() { dest } else { src }
        });

        // Generate Widevine manifest.json for CefRegisterWidevineCdm when CDM binary is found
        let manifest_path = profile_widevine_dir.join("manifest.json");
        let registered = if let Some(ref cdm) = widevine_cdm_path {
            if !manifest_path.exists() {
                let manifest = r#"{"name":"WidevineCdm","version":"4.10.2830.0","x-cdm-module-versions":"4","x-cdm-interface-versions":"10","x-cdm-host-versions":"10","x-cdm-codecs":"vp8,vp9,av01,avc1"}"#;
                let _ = fs::write(&manifest_path, manifest);
            }
            cdm.exists()
        } else {
            false
        };

        let widevine_registration = WidevineRegistration {
            registered,
            cdm_path: widevine_cdm_path.clone(),
            manifest_path: if registered { Some(manifest_path) } else { None },
            version: "4.10.2830.0".to_string(),
        };

        Self {
            enable_gpu_video_decode: true,
            enable_proprietary_codecs: true,
            enable_eme_drm: true,
            ffmpeg_lib_path,
            widevine_cdm_path,
            widevine_registration,
        }
    }

    pub fn chromium_switches(&self) -> Vec<String> {
        let mut flags = Vec::new();
        if self.enable_gpu_video_decode {
            flags.push("--disable-gpu-vsync".to_string());
            flags.push("--use-gl=angle".to_string());
            flags.push("--enable-gpu-rasterization".to_string());
            flags.push("--ignore-gpu-blocklist".to_string());
            flags.push("--enable-accelerated-video-decode".to_string());
        }
        if self.enable_eme_drm {
            flags.push("--autoplay-policy=no-user-gesture-required".to_string());
            flags.push("--enable-features=PlatformHEVCDecoderSupport,EncryptedMediaHdcpPolicyCheck".to_string());
            flags.push("--enable-widevine-cdm".to_string());
        }
        if let Some(cdm_path) = &self.widevine_cdm_path {
            flags.push(format!("--widevine-cdm-path={}", cdm_path.display()));
            flags.push(format!(
                "--widevine-cdm-version={}",
                self.widevine_registration.version
            ));
        }
        flags
    }
}

/// CEF `CefSettings` configuration for Weasel Browser.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CefSettings {
    pub enable_chrome_runtime: bool,
    pub enable_chrome_web_store_extensions: bool,
    pub enable_pdf_viewer: bool,
    pub frameless_window: bool,
    pub disable_automation_controlled: bool,
    pub user_agent: String,
    pub accept_language_list: String,
    pub root_cache_path: PathBuf,
    pub cache_path: PathBuf,
    pub remote_debugging_port: Option<u16>,
    pub media: MediaHardwareConfig,
}

pub type CefRuntimeConfig = CefSettings;

impl CefSettings {
    pub fn chromium_switches(&self) -> Vec<String> {
        let mut flags = self.media.chromium_switches();
        if self.enable_chrome_runtime {
            flags.push("--enable-chrome-runtime".to_string());
        }
        if self.disable_automation_controlled {
            flags.push("--disable-blink-features=AutomationControlled".to_string());
        }
        flags.push(format!("--user-agent={}", self.user_agent));
        flags.push("--force-webrtc-ip-handling-policy=default_public_interface_only".to_string());
        flags
    }
}

impl Default for CefSettings {
    fn default() -> Self {
        let user_data = resolve_user_data_dir();
        let media = MediaHardwareConfig::detect(&user_data);
        Self {
            enable_chrome_runtime: true,
            enable_chrome_web_store_extensions: true,
            enable_pdf_viewer: true,
            frameless_window: true,
            disable_automation_controlled: true,
            user_agent: build_clean_chrome_user_agent(),
            accept_language_list: "tr-TR,tr;q=0.9,en-US;q=0.8,en;q=0.7".to_string(),
            root_cache_path: user_data.clone(),
            cache_path: user_data.join("CefCache"),
            remote_debugging_port: None,
            media,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChromeExtension {
    pub id: String,
    pub name: String,
    pub version: String,
    pub manifest_version: u8,
    pub popup_url: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadItem {
    pub id: String,
    pub filename: String,
    pub url: String,
    pub save_path: PathBuf,
    pub received_bytes: u64,
    pub total_bytes: u64,
    pub speed_bytes_per_sec: u64,
    pub state: DownloadState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingPermission {
    pub request_id: String,
    pub origin: String,
    pub kind: PermissionKind,
}

#[derive(Debug, Clone)]
struct BrowserInstance {
    url: String,
    is_hibernated: bool,
    is_visible: bool,
    devtools_open: bool,
    history: Vec<String>,
    history_index: usize,
}

pub struct CefEngineHost {
    config: Option<CefSettings>,
    is_initialized: bool,
    is_shut_down: bool,
    viewport: ViewportRect,
    overlay_has_focus: bool,
    active_tab_id: Option<String>,
    browsers: HashMap<String, BrowserInstance>,
    downloads: HashMap<String, DownloadItem>,
    pending_permissions: HashMap<String, PendingPermission>,
    extensions: Vec<ChromeExtension>,
    disabled_shield_sites: HashSet<String>,
    privacy: PrivacyEngine,
    events: Vec<IpcEvent>,
    next_id: u64,
}

impl Default for CefEngineHost {
    fn default() -> Self {
        Self::new()
    }
}

impl CefEngineHost {
    pub fn new() -> Self {
        Self {
            config: None,
            is_initialized: false,
            is_shut_down: false,
            viewport: ViewportRect {
                x: 246.0,
                y: 88.0,
                width: 1106.0,
                height: 764.0,
            },
            overlay_has_focus: false,
            active_tab_id: None,
            browsers: HashMap::new(),
            downloads: HashMap::new(),
            pending_permissions: HashMap::new(),
            extensions: Vec::new(),
            disabled_shield_sites: HashSet::new(),
            privacy: PrivacyEngine::new(),
            events: Vec::new(),
            next_id: 1,
        }
    }

    pub fn initialize(&mut self, config: CefSettings) -> Result<(), String> {
        fs::create_dir_all(&config.root_cache_path)
            .map_err(|e| format!("Failed to create root_cache_path: {e}"))?;
        fs::create_dir_all(&config.cache_path)
            .map_err(|e| format!("Failed to create cache_path: {e}"))?;
        let _ = fs::create_dir_all(config.root_cache_path.join("Extensions"));
        let _ = fs::create_dir_all(config.root_cache_path.join("Downloads"));
        self.config = Some(config);
        self.is_initialized = true;
        self.is_shut_down = false;
        Ok(())
    }

    pub fn shutdown(&mut self) {
        self.browsers.clear();
        self.active_tab_id = None;
        self.is_shut_down = true;
        self.is_initialized = false;
    }

    pub fn is_initialized(&self) -> bool {
        self.is_initialized && !self.is_shut_down
    }

    pub fn config(&self) -> Option<&CefSettings> {
        self.config.as_ref()
    }

    pub fn user_agent(&self) -> String {
        self.config
            .as_ref()
            .map(|c| c.user_agent.clone())
            .unwrap_or_else(build_clean_chrome_user_agent)
    }

    pub fn is_chrome_runtime_enabled(&self) -> bool {
        self.config
            .as_ref()
            .map(|c| c.enable_chrome_runtime)
            .unwrap_or(false)
    }

    pub fn resize_viewport(&mut self, rect: ViewportRect) {
        self.viewport = rect;
        self.events.push(IpcEvent::ViewportResized { rect });
    }

    pub fn viewport(&self) -> ViewportRect {
        self.viewport
    }

    pub fn set_overlay_focus(&mut self, focused: bool) {
        self.overlay_has_focus = focused;
    }

    pub fn overlay_has_focus(&self) -> bool {
        self.overlay_has_focus
    }

    pub fn create_browser_view(&mut self, tab_id: &str, url: &str) -> Result<(), String> {
        for instance in self.browsers.values_mut() {
            instance.is_visible = false;
        }
        self.browsers.insert(
            tab_id.to_string(),
            BrowserInstance {
                url: url.to_string(),
                is_hibernated: false,
                is_visible: true,
                devtools_open: false,
                history: vec![url.to_string()],
                history_index: 0,
            },
        );
        self.active_tab_id = Some(tab_id.to_string());
        self.events.push(IpcEvent::TabUrlChanged {
            tab_id: tab_id.to_string(),
            url: url.to_string(),
        });
        Ok(())
    }

    pub fn activate_browser_view(&mut self, tab_id: &str, fallback_url: Option<&str>) -> Option<String> {
        for (id, instance) in self.browsers.iter_mut() {
            instance.is_visible = id == tab_id;
        }
        self.active_tab_id = Some(tab_id.to_string());

        if let Some(instance) = self.browsers.get_mut(tab_id) {
            if instance.is_hibernated {
                instance.is_hibernated = false;
                self.events.push(IpcEvent::TabHibernated {
                    tab_id: tab_id.to_string(),
                    is_sleeping: false,
                    saved_ram_mb: 0,
                    thumbnail_data_url: None,
                });
            }
            return Some(instance.url.clone());
        }

        if let Some(url) = fallback_url {
            let _ = self.create_browser_view(tab_id, url);
            return Some(url.to_string());
        }
        None
    }

    pub fn close_browser_view(&mut self, tab_id: &str) -> bool {
        let removed = self.browsers.remove(tab_id).is_some();
        if self.active_tab_id.as_deref() == Some(tab_id) {
            self.active_tab_id = self.browsers.keys().next().cloned();
            if let Some(next_id) = self.active_tab_id.clone() {
                if let Some(next_inst) = self.browsers.get_mut(&next_id) {
                    next_inst.is_visible = true;
                }
            }
        }
        removed
    }

    pub fn navigate(&mut self, tab_id: &str, raw_url: &str) -> Result<String, String> {
        let decision = self.on_before_resource_load(tab_id, raw_url, raw_url, "document");
        let target_url = decision.upgraded_url.unwrap_or_else(|| raw_url.to_string());

        self.privacy.reset_tab_counter(tab_id);
        for (id, inst) in self.browsers.iter_mut() {
            inst.is_visible = id == tab_id;
        }
        if let Some(existing) = self.browsers.get_mut(tab_id) {
            existing.history.truncate(existing.history_index + 1);
            existing.history.push(target_url.clone());
            existing.history_index = existing.history.len().saturating_sub(1);
            existing.url = target_url.clone();
            existing.is_hibernated = false;
            existing.is_visible = true;
        } else {
            self.browsers.insert(
                tab_id.to_string(),
                BrowserInstance {
                    url: target_url.clone(),
                    is_hibernated: false,
                    is_visible: true,
                    devtools_open: false,
                    history: vec![target_url.clone()],
                    history_index: 0,
                },
            );
        }
        self.active_tab_id = Some(tab_id.to_string());

        self.events.push(IpcEvent::TabLoadingChanged {
            tab_id: tab_id.to_string(),
            is_loading: true,
            progress: 20,
        });
        self.events.push(IpcEvent::TabUrlChanged {
            tab_id: tab_id.to_string(),
            url: target_url.clone(),
        });
        Ok(target_url)
    }

    /// CEF `CefLoadHandler::OnLoadEnd` hook: marks tab load complete and returns
    /// the Web Audio Volume Booster (0%–300% `GainNode` + 150Hz `BiquadFilterNode`) script to inject.
    pub fn on_load_end(&mut self, tab_id: &str, _url: &str) -> &'static str {
        self.events.push(IpcEvent::TabLoadingChanged {
            tab_id: tab_id.to_string(),
            is_loading: false,
            progress: 100,
        });
        weasel_audio_engine_script()
    }

    pub fn go_back(&mut self, tab_id: &str) -> Option<String> {
        let inst = self.browsers.get_mut(tab_id)?;
        if inst.history_index == 0 {
            return None;
        }
        inst.history_index -= 1;
        inst.url = inst.history[inst.history_index].clone();
        let url = inst.url.clone();
        self.events.push(IpcEvent::TabUrlChanged {
            tab_id: tab_id.to_string(),
            url: url.clone(),
        });
        Some(url)
    }

    pub fn go_forward(&mut self, tab_id: &str) -> Option<String> {
        let inst = self.browsers.get_mut(tab_id)?;
        if inst.history_index + 1 >= inst.history.len() {
            return None;
        }
        inst.history_index += 1;
        inst.url = inst.history[inst.history_index].clone();
        let url = inst.url.clone();
        self.events.push(IpcEvent::TabUrlChanged {
            tab_id: tab_id.to_string(),
            url: url.clone(),
        });
        Some(url)
    }

    pub fn reload(&mut self, tab_id: &str) -> Option<String> {
        let url = self.browsers.get(tab_id).map(|b| b.url.clone())?;
        self.events.push(IpcEvent::TabLoadingChanged {
            tab_id: tab_id.to_string(),
            is_loading: true,
            progress: 15,
        });
        Some(url)
    }

    pub fn close_browser_for_hibernation(
        &mut self,
        tab_id: &str,
        thumbnail_data_url: Option<String>,
    ) -> Result<(), String> {
        if let Some(instance) = self.browsers.get_mut(tab_id) {
            instance.is_hibernated = true;
            instance.devtools_open = false;
        }
        self.events.push(IpcEvent::TabHibernated {
            tab_id: tab_id.to_string(),
            is_sleeping: true,
            saved_ram_mb: 145,
            thumbnail_data_url,
        });
        Ok(())
    }

    pub fn wake_hibernated_browser(&mut self, tab_id: &str) -> Result<Option<String>, String> {
        let url = self.browsers.get_mut(tab_id).map(|b| {
            b.is_hibernated = false;
            b.url.clone()
        });
        self.events.push(IpcEvent::TabHibernated {
            tab_id: tab_id.to_string(),
            is_sleeping: false,
            saved_ram_mb: 0,
            thumbnail_data_url: None,
        });
        Ok(url)
    }

    pub fn on_before_popup(&mut self, source_tab_id: &str, target_url: &str) -> bool {
        self.events.push(IpcEvent::TabPopupRequested {
            source_tab_id: source_tab_id.to_string(),
            target_url: target_url.to_string(),
        });
        true
    }

    pub fn on_before_resource_load(
        &mut self,
        tab_id: &str,
        url: &str,
        source_url: &str,
        resource_type: &str,
    ) -> ShieldDecision {
        let src_host = source_url
            .split("://")
            .nth(1)
            .unwrap_or("")
            .split('/')
            .next()
            .unwrap_or("")
            .split(':')
            .next()
            .unwrap_or("")
            .to_lowercase();
        if !src_host.is_empty() && self.disabled_shield_sites.contains(&src_host) {
            return ShieldDecision {
                should_block: false,
                upgraded_url: None,
                matched_filter: None,
            };
        }
        let decision = self
            .privacy
            .inspect_request(tab_id, url, source_url, resource_type);
        if decision.should_block || decision.upgraded_url.is_some() {
            let stats = self.privacy.stats();
            self.events.push(IpcEvent::ShieldStatsUpdated {
                tab_id: Some(tab_id.to_string()),
                blocked_on_tab: self.privacy.blocked_for_tab(tab_id),
                total_blocked: stats.total_blocked,
                https_upgrades: stats.total_https_upgrades,
                enabled: stats.enabled,
            });
        }
        decision
    }

    pub fn privacy_mut(&mut self) -> &mut PrivacyEngine {
        &mut self.privacy
    }

    pub fn privacy(&self) -> &PrivacyEngine {
        &self.privacy
    }

    pub fn set_site_shield_enabled(&mut self, site: &str, enabled: bool) {
        let normalized = site.trim().to_lowercase();
        if normalized.is_empty() {
            return;
        }
        if enabled {
            self.disabled_shield_sites.remove(&normalized);
        } else {
            self.disabled_shield_sites.insert(normalized);
        }
    }

    pub fn find_in_page(&mut self, tab_id: &str, query: &str) {
        let matches = if query.trim().is_empty() { 0 } else { 1 };
        self.events.push(IpcEvent::FindInPageResult {
            tab_id: tab_id.to_string(),
            active_match: matches,
            total_matches: matches,
        });
    }

    pub fn stop_finding(&mut self, tab_id: &str) {
        self.events.push(IpcEvent::FindInPageResult {
            tab_id: tab_id.to_string(),
            active_match: 0,
            total_matches: 0,
        });
    }

    pub fn open_devtools(&mut self, tab_id: &str) -> Result<(), String> {
        if let Some(instance) = self.browsers.get_mut(tab_id) {
            instance.devtools_open = true;
        }
        Ok(())
    }

    pub fn print_page(&mut self, _tab_id: &str) -> Result<(), String> {
        Ok(())
    }

    pub fn start_download(&mut self, url: &str, filename: &str) -> DownloadItem {
        let id = format!("dl-{}", self.next_id);
        self.next_id += 1;
        let safe_filename = std::path::Path::new(filename)
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("download.bin");
        let save_path = resolve_user_data_dir().join("Downloads").join(safe_filename);
        let item = DownloadItem {
            id: id.clone(),
            filename: filename.to_string(),
            url: url.to_string(),
            save_path: save_path.clone(),
            received_bytes: 0,
            total_bytes: 0,
            speed_bytes_per_sec: 0,
            state: DownloadState::InProgress,
        };
        self.downloads.insert(id.clone(), item.clone());
        self.events.push(IpcEvent::DownloadUpdated {
            download_id: id,
            filename: item.filename.clone(),
            url: item.url.clone(),
            save_path: save_path.to_string_lossy().to_string(),
            received_bytes: item.received_bytes,
            total_bytes: item.total_bytes,
            speed_bytes_per_sec: item.speed_bytes_per_sec,
            state: item.state,
        });
        item
    }

    pub fn cancel_download(&mut self, download_id: &str) -> bool {
        if let Some(dl) = self.downloads.get_mut(download_id) {
            dl.state = DownloadState::Cancelled;
            self.events.push(IpcEvent::DownloadUpdated {
                download_id: dl.id.clone(),
                filename: dl.filename.clone(),
                url: dl.url.clone(),
                save_path: dl.save_path.to_string_lossy().to_string(),
                received_bytes: dl.received_bytes,
                total_bytes: dl.total_bytes,
                speed_bytes_per_sec: 0,
                state: dl.state,
            });
            return true;
        }
        false
    }

    pub fn downloads(&self) -> Vec<&DownloadItem> {
        self.downloads.values().collect()
    }

    pub fn resolve_permission(&mut self, request_id: &str) -> Option<PendingPermission> {
        self.pending_permissions.remove(request_id)
    }

    pub fn extensions(&self) -> &[ChromeExtension] {
        &self.extensions
    }

    pub fn remove_extension(&mut self, extension_id: &str) -> bool {
        let before = self.extensions.len();
        self.extensions.retain(|e| e.id != extension_id);
        self.extensions.len() < before
    }

    pub fn open_extension_popup(&mut self, extension_id: &str) -> Option<String> {
        let popup_url = self
            .extensions
            .iter()
            .find(|e| e.id == extension_id)
            .and_then(|e| e.popup_url.clone())?;
        self.events.push(IpcEvent::ExtensionPopupOpened {
            extension_id: extension_id.to_string(),
            popup_url: popup_url.clone(),
        });
        Some(popup_url)
    }

    pub fn poll_events(&mut self) -> Vec<IpcEvent> {
        std::mem::take(&mut self.events)
    }
}

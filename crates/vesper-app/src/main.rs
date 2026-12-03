//! VesperBrowser Desktop Host Entrypoint
//!
//! Boots:
//! 1. Persistent SQLite database (`VesperBrowser/UserData/vesper_data.db`)
//! 2. CEF Chrome Runtime (`cache_path` & `root_cache_path` persistent profile)
//! 3. `adblock-rust` privacy & automatic HTTPS upgrade engine
//! 4. `rust-embed` UI asset + JSON-RPC IPC loopback server
//! 5. Frameless native OS window (`winit`, or `--headless` for CLI verification)

mod assets;
mod default_browser;
mod media;
mod runtime;
mod server;
mod window;

use runtime::RuntimeHandle;
use std::env;

fn configure_linux_video_rendering_env() {
    #[cfg(target_os = "linux")]
    {
        // Keep GPU DMABuf acceleration enabled by default for smooth 60fps rendering.
        // Only fall back to software/non-DMABuf compositing when explicitly requested.
        if env::var("VESPER_SAFE_COMPOSITING").as_deref() == Ok("1") {
            if env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
                env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
            }
            if env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_none() {
                env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
            }
        }
    }
}

fn main() {
    configure_linux_video_rendering_env();
    let headless = env::args().any(|a| a == "--headless" || a == "--check");

    let (runtime_handle, info) = match RuntimeHandle::spawn(false) {
        Ok(res) => res,
        Err(err) => {
            eprintln!("Failed to boot VesperBrowser Core: {err}");
            std::process::exit(1);
        }
    };

    let port = match server::spawn_embedded_server(runtime_handle.clone()) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    };
    let embedded_url = format!("http://127.0.0.1:{port}");

    println!("VesperBrowser v0.2.0 initialized.");
    let backend = vesper_cef::detect_render_backend();
    println!(
        "  • Active Render Backend: {}",
        match backend {
            vesper_cef::RenderBackendMode::CefChromeRuntime => "CEF (Chromium Embedded Framework)",
            vesper_cef::RenderBackendMode::NativeWebViewFallback =>
                "WebKitGTK (wry native Linux WebView)",
        }
    );
    #[cfg(target_os = "linux")]
    println!(
        "  • Linux Video Safety: WEBKIT_DISABLE_DMABUF_RENDERER={} (Compositing Fallback: {})",
        env::var("WEBKIT_DISABLE_DMABUF_RENDERER").unwrap_or_else(|_| "0".to_string()),
        env::var("WEBKIT_DISABLE_COMPOSITING_MODE").unwrap_or_else(|_| "0".to_string()),
    );
    println!(
        "  • CEF Chrome Runtime Config: {}",
        if info.chrome_enabled {
            "Enabled (MV3 Extensions & PDF Ready)"
        } else {
            "Disabled"
        }
    );
    println!("  • Persistent Profile Cache: {}", info.cache_dir);
    println!("  • Pure Chrome User-Agent: {}", info.user_agent);
    println!("  • SQLite Database: {}", info.db_path);
    println!("  • Privacy Engine: adblock-rust + Auto HTTPS Upgrade");
    println!("  • GPU Video Flags: {}", info.gpu_flags.join(" "));
    println!(
        "  • Proprietary Codecs (FFmpeg): {}",
        info.ffmpeg_path.as_deref().unwrap_or("System GStreamer/FFmpeg pipeline")
    );
    println!(
        "  • Widevine CDM (DRM): {}",
        info.widevine_path
            .as_deref()
            .unwrap_or("Auto-detect ready (place libwidevinecdm.so in UserData/WidevineCdm)")
    );
    println!("  • Embedded UI & IPC Server: {embedded_url}");
    println!("  • Restored Tabs: {}", info.tab_count);

    if headless {
        return;
    }

    if let Err(err) = window::run_frameless_window(runtime_handle, embedded_url) {
        eprintln!("Window host error: {err}");
        std::process::exit(1);
    }
}

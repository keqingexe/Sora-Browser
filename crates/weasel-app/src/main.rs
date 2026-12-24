#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

//! Weasel Browser Desktop Host Entrypoint (Rust + CEF Core)
//!
//! Boots:
//! 1. Persistent SQLite database (`WeaselBrowser/UserData/weasel_data.db`)
//! 2. CEF Chrome Runtime (`CefSettings` with pure Chrome User-Agent & GPU flags)
//! 3. `weasel-privacy` (`adblock-rust` + automatic HTTPS upgrade)
//! 4. `rust-embed` UI asset + `weasel-ipc` JSON-RPC loopback server
//! 5. Frameless native OS window with isolated multi-tab views (`--headless` for CLI checks)

mod ai;
mod assets;
#[cfg(feature = "cef-native")]
mod cef_window;
mod default_browser;
mod hid_bridge;
mod media;
mod runtime;
mod server;
#[cfg(feature = "webview-fallback")]
mod window;
mod window_state;

use runtime::RuntimeHandle;
use std::env;

fn configure_linux_rendering_env() {
    #[cfg(target_os = "linux")]
    {
        // Keep GPU DMABuf acceleration enabled by default for fluid 60fps rendering.
        // Only disable when explicitly requested via WEASEL_SAFE_COMPOSITING=1.
        if env::var("WEASEL_SAFE_COMPOSITING").as_deref() == Ok("1") {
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
    #[cfg(feature = "cef-native")]
    {
        if !env::args().any(|a| a == "--headless" || a == "--check") {
            if let Err(err) = cef_window::run_cef_main() {
                let msg = format!("Weasel Browser Native CEF failed: {err}\n");
                eprint!("{msg}");
                let log_dir = weasel_storage::resolve_user_data_dir();
                let _ = std::fs::create_dir_all(&log_dir);
                let _ = std::fs::write(log_dir.join("startup.log"), &msg);
                std::process::exit(1);
            }
            return;
        }
    }

    configure_linux_rendering_env();
    let headless = env::args().any(|a| a == "--headless" || a == "--check");

    let (runtime_handle, info) = match RuntimeHandle::spawn(false) {
        Ok(res) => res,
        Err(err) => {
            eprintln!("Failed to boot Weasel Browser Core: {err}");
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

    println!("Weasel Browser v{} (Rust + CEF Core) initialized.", env!("CARGO_PKG_VERSION"));
    let backend = weasel_cef::detect_render_backend();
    println!(
        "  • Active Render Backend: {}",
        match backend {
            weasel_cef::RenderBackendMode::CefChromeRuntime => "CEF (Chromium Embedded Framework)",
            weasel_cef::RenderBackendMode::NativeWebViewFallback =>
                "Native WebView Host (CEF Chrome Runtime Ready)",
        }
    );
    println!(
        "  • CEF Chrome Runtime Config: {}",
        if info.chrome_enabled {
            "Enabled (Pure Chrome Identity + Built-in Audio Engine)"
        } else {
            "Disabled"
        }
    );
    println!("  • Persistent Profile Cache: {}", info.cache_dir);
    println!("  • Pure Chrome User-Agent: {}", info.user_agent);
    println!("  • SQLite Database: {}", info.db_path);
    println!("  • Privacy Engine: weasel-privacy (adblock-rust + Auto HTTPS Upgrade)");
    println!("  • GPU & CEF Flags: {}", info.gpu_flags.join(" "));
    println!(
        "  • Proprietary Codecs (FFmpeg): {}",
        info.ffmpeg_path.as_deref().unwrap_or("System pipeline")
    );
    println!(
        "  • Widevine CDM (DRM): {}",
        info.widevine_path
            .as_deref()
            .unwrap_or("Auto-detect ready (UserData/WidevineCdm)")
    );
    println!("  • Embedded UI & IPC Server: {embedded_url}");
    println!("  • Restored Tabs: {}", info.tab_count);

    if headless {
        return;
    }

    #[cfg(feature = "webview-fallback")]
    if let Err(err) = window::run_frameless_window(runtime_handle, embedded_url) {
        eprintln!("Window host error: {err}");
        std::process::exit(1);
    }

    #[cfg(not(feature = "webview-fallback"))]
    {
        let _ = (runtime_handle, embedded_url);
        eprintln!("Built without webview-fallback; run without --headless to launch Native CEF.");
        std::process::exit(1);
    }
}

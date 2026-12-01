//! Embedded Asset & Local IPC Bridge Server
//!
//! Serves `rust-embed` UI bundles on `127.0.0.1` with zero external dev server
//! and exposes `/api/ipc` for live JSON-RPC communication between React UI and Rust Core.

use crate::assets::{mime_type_for, EmbeddedUiAssets};
use crate::runtime::RuntimeHandle;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use vesper_ipc::IpcCommand;

pub fn spawn_embedded_server(runtime: RuntimeHandle) -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Failed to bind local embedded server: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Failed to inspect local server port: {e}"))?
        .port();

    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let rt = runtime.clone();
            thread::spawn(move || handle_connection(stream, rt));
        }
    });

    Ok(port)
}

fn handle_connection(mut stream: TcpStream, runtime: RuntimeHandle) {
    let mut buffer = vec![0u8; 32 * 1024];
    let bytes_read = match stream.read(&mut buffer) {
        Ok(n) if n > 0 => n,
        _ => return,
    };

    let request = String::from_utf8_lossy(&buffer[..bytes_read]);
    let first_line = request.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let path = parts.next().unwrap_or("/");

    if method == "OPTIONS" {
        let resp = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\n\r\n";
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    if method == "POST" && path == "/api/ipc" {
        let body = request.split("\r\n\r\n").nth(1).unwrap_or("").trim();
        let response_json = match serde_json::from_str::<IpcCommand>(body) {
            Ok(cmd) => match runtime.dispatch(cmd) {
                Ok(val) => serde_json::json!({ "ok": true, "data": val }).to_string(),
                Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
            },
            Err(err) => {
                serde_json::json!({ "ok": false, "error": format!("Invalid IPC payload: {err}") })
                    .to_string()
            }
        };

        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n",
            response_json.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(response_json.as_bytes());
        return;
    }

    // Serve embedded UI files from `ui/dist`
    let asset_path = if path == "/" || path.is_empty() {
        "index.html"
    } else {
        path.trim_start_matches('/')
    };

    let file = EmbeddedUiAssets::get(asset_path).or_else(|| EmbeddedUiAssets::get("index.html"));
    if let Some(content) = file {
        let mime = mime_type_for(asset_path);
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n\r\n",
            content.data.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(&content.data);
    } else {
        let body = "VesperBrowser UI bundle not found. Run `npm run build` inside `ui/` first.";
        let header = format!(
            "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(body.as_bytes());
    }
}

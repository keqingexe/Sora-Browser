//! Vellum Browser Persistent SQLite Storage (`rusqlite`)
//!
//! Manages `VellumBrowser/UserData/vellum_data.db` for:
//! - Bookmarks
//! - Browsing history & visit frequency (Top Sites)
//! - Open tab session restoration (including hibernation thumbnails)
//! - Per-origin site permission decisions (Camera, Microphone, Geolocation, Notifications)

use directories::ProjectDirs;
use rusqlite::{params, Connection, Result as SqlResult};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SCHEMA_SQL: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;

CREATE TABLE IF NOT EXISTS bookmarks (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    url TEXT NOT NULL,
    folder TEXT NOT NULL DEFAULT 'Koleksiyon',
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS history (
    id TEXT PRIMARY KEY,
    url TEXT NOT NULL,
    hostname TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    visit_count INTEGER NOT NULL DEFAULT 1,
    last_visited_at INTEGER NOT NULL,
    pinned INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS sessions (
    tab_id TEXT PRIMARY KEY,
    url TEXT NOT NULL,
    title TEXT NOT NULL,
    position INTEGER NOT NULL,
    pinned INTEGER NOT NULL DEFAULT 0,
    is_sleeping INTEGER NOT NULL DEFAULT 0,
    thumbnail_data_url TEXT,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS permissions (
    origin TEXT NOT NULL,
    permission_kind TEXT NOT NULL,
    allowed INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (origin, permission_kind)
);

CREATE INDEX IF NOT EXISTS idx_history_frecency
    ON history(pinned DESC, visit_count DESC, last_visited_at DESC);
CREATE INDEX IF NOT EXISTS idx_bookmarks_folder
    ON bookmarks(folder);
"#;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookmarkRecord {
    pub id: String,
    pub title: String,
    pub url: String,
    pub folder: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryRecord {
    pub id: String,
    pub url: String,
    pub hostname: String,
    pub title: String,
    pub visit_count: u32,
    pub last_visited_at: i64,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionTabRecord {
    pub tab_id: String,
    pub url: String,
    pub title: String,
    pub position: usize,
    pub pinned: bool,
    pub is_sleeping: bool,
    pub thumbnail_data_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionRecord {
    pub origin: String,
    pub permission_kind: String,
    pub allowed: bool,
    pub updated_at: i64,
}

fn unix_timestamp_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Resolves the persistent user data directory: `<OS Data Dir>/SoraBrowser/UserData`.
pub fn resolve_user_data_dir() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("dev", "SoraBrowser", "SoraBrowser") {
        proj.data_local_dir().join("UserData")
    } else {
        PathBuf::from("./SoraBrowser/UserData")
    }
}

pub struct SqliteStorage {
    conn: Connection,
    db_path: Option<PathBuf>,
}

impl SqliteStorage {
    /// Opens or creates `vellum_data.db` inside `VellumBrowser/UserData`.
    pub fn open_default() -> SqlResult<Self> {
        let user_data_dir = resolve_user_data_dir();
        let _ = fs::create_dir_all(&user_data_dir);
        let db_path = user_data_dir.join("vellum_data.db");
        Self::open_path(&db_path)
    }

    pub fn open_path(path: &Path) -> SqlResult<Self> {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(SCHEMA_SQL)?;
        Ok(Self {
            conn,
            db_path: Some(path.to_path_buf()),
        })
    }

    pub fn open_in_memory() -> SqlResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(SCHEMA_SQL)?;
        Ok(Self {
            conn,
            db_path: None,
        })
    }

    pub fn db_path(&self) -> Option<&Path> {
        self.db_path.as_deref()
    }

    pub fn add_bookmark(&self, id: &str, title: &str, url: &str, folder: &str) -> SqlResult<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO bookmarks (id, title, url, folder, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, title, url, folder, unix_timestamp_ms()],
        )?;
        Ok(())
    }

    pub fn remove_bookmark(&self, id: &str) -> SqlResult<bool> {
        let affected = self.conn.execute("DELETE FROM bookmarks WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    pub fn list_bookmarks(&self) -> SqlResult<Vec<BookmarkRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, url, folder, created_at FROM bookmarks ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(BookmarkRecord {
                id: row.get(0)?,
                title: row.get(1)?,
                url: row.get(2)?,
                folder: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;
        rows.collect()
    }

    pub fn record_visit(&self, url: &str, hostname: &str, title: &str) -> SqlResult<()> {
        let now = unix_timestamp_ms();
        let clean_host = hostname.trim().to_lowercase();
        let id = format!("site-{clean_host}");

        self.conn.execute(
            r#"
            INSERT INTO history (id, url, hostname, title, visit_count, last_visited_at, pinned)
            VALUES (?1, ?2, ?3, ?4, 1, ?5, 0)
            ON CONFLICT(hostname) DO UPDATE SET
                url = excluded.url,
                title = excluded.title,
                visit_count = history.visit_count + 1,
                last_visited_at = excluded.last_visited_at
            "#,
            params![id, url, clean_host, title, now],
        )?;
        Ok(())
    }

    pub fn top_sites(&self, limit: usize) -> SqlResult<Vec<HistoryRecord>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT id, url, hostname, title, visit_count, last_visited_at, pinned
            FROM history
            ORDER BY pinned DESC, visit_count DESC, last_visited_at DESC
            LIMIT ?1
            "#,
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(HistoryRecord {
                id: row.get(0)?,
                url: row.get(1)?,
                hostname: row.get(2)?,
                title: row.get(3)?,
                visit_count: row.get(4)?,
                last_visited_at: row.get(5)?,
                pinned: row.get::<_, i64>(6)? != 0,
            })
        })?;
        rows.collect()
    }

    pub fn toggle_pin_site(&self, site_id: &str) -> SqlResult<bool> {
        let affected = self.conn.execute(
            "UPDATE history SET pinned = CASE WHEN pinned = 0 THEN 1 ELSE 0 END WHERE id = ?1",
            params![site_id],
        )?;
        Ok(affected > 0)
    }

    pub fn remove_site(&self, site_id: &str) -> SqlResult<bool> {
        let affected = self.conn.execute("DELETE FROM history WHERE id = ?1", params![site_id])?;
        Ok(affected > 0)
    }

    pub fn save_session(&mut self, tabs: &[SessionTabRecord]) -> SqlResult<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM sessions", [])?;
        let now = unix_timestamp_ms();
        for tab in tabs {
            tx.execute(
                r#"
                INSERT INTO sessions (tab_id, url, title, position, pinned, is_sleeping, thumbnail_data_url, updated_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                "#,
                params![
                    tab.tab_id,
                    tab.url,
                    tab.title,
                    tab.position as i64,
                    if tab.pinned { 1 } else { 0 },
                    if tab.is_sleeping { 1 } else { 0 },
                    tab.thumbnail_data_url,
                    now
                ],
            )?;
        }
        tx.commit()
    }

    pub fn restore_session(&self) -> SqlResult<Vec<SessionTabRecord>> {
        let mut stmt = self.conn.prepare(
            r#"
            SELECT tab_id, url, title, position, pinned, is_sleeping, thumbnail_data_url
            FROM sessions
            ORDER BY position ASC
            "#,
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(SessionTabRecord {
                tab_id: row.get(0)?,
                url: row.get(1)?,
                title: row.get(2)?,
                position: row.get::<_, i64>(3)? as usize,
                pinned: row.get::<_, i64>(4)? != 0,
                is_sleeping: row.get::<_, i64>(5)? != 0,
                thumbnail_data_url: row.get(6)?,
            })
        })?;
        rows.collect()
    }

    pub fn save_permission(&self, origin: &str, permission_kind: &str, allowed: bool) -> SqlResult<()> {
        self.conn.execute(
            r#"
            INSERT OR REPLACE INTO permissions (origin, permission_kind, allowed, updated_at)
            VALUES (?1, ?2, ?3, ?4)
            "#,
            params![origin, permission_kind, if allowed { 1 } else { 0 }, unix_timestamp_ms()],
        )?;
        Ok(())
    }

    pub fn remove_permission(&self, origin: &str, permission_kind: &str) -> SqlResult<bool> {
        let affected = self.conn.execute(
            "DELETE FROM permissions WHERE origin = ?1 AND permission_kind = ?2",
            params![origin, permission_kind],
        )?;
        Ok(affected > 0)
    }

    pub fn list_permissions(&self, permission_kind: &str) -> SqlResult<Vec<PermissionRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT origin, permission_kind, allowed, updated_at FROM permissions WHERE permission_kind = ?1 ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map(params![permission_kind], |row| {
            Ok(PermissionRecord {
                origin: row.get(0)?,
                permission_kind: row.get(1)?,
                allowed: row.get::<_, i64>(2)? != 0,
                updated_at: row.get(3)?,
            })
        })?;
        rows.collect()
    }

    pub fn get_permission(&self, origin: &str, permission_kind: &str) -> SqlResult<Option<bool>> {
        let mut stmt = self.conn.prepare(
            "SELECT allowed FROM permissions WHERE origin = ?1 AND permission_kind = ?2",
        )?;
        let mut rows = stmt.query(params![origin, permission_kind])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get::<_, i64>(0)? != 0))
        } else {
            Ok(None)
        }
    }

    // ---- Encrypted Bookmarks & History Backup / Sync ----

    pub fn export_backup_json(&self) -> Result<String, String> {
        let bookmarks = self.list_bookmarks().map_err(|e| e.to_string())?;
        let history = self.top_sites(1000).map_err(|e| e.to_string())?;
        let notifications = self
            .list_permissions("notifications")
            .map_err(|e| e.to_string())?;
        let bundle = BackupBundle {
            version: 1,
            exported_at: unix_timestamp_ms(),
            bookmarks,
            history,
            notifications,
        };
        serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())
    }

    pub fn export_encrypted_backup(&self, passphrase: &str) -> Result<String, String> {
        let plain = self.export_backup_json()?;
        if passphrase.trim().is_empty() {
            return Ok(plain);
        }
        let sealed = xor_stream_seal(plain.as_bytes(), passphrase.as_bytes());
        Ok(format!("VELLUM-SYNC-V1:{}", hex_encode(&sealed)))
    }

    pub fn import_backup_data(
        &mut self,
        raw: &str,
        passphrase: &str,
    ) -> Result<(usize, usize), String> {
        let trimmed = raw.trim();
        let json_str = if let Some(hex_body) = trimmed.strip_prefix("VELLUM-SYNC-V1:") {
            let bytes = hex_decode(hex_body.trim())?;
            let plain = xor_stream_open(&bytes, passphrase.as_bytes())?;
            String::from_utf8(plain).map_err(|_| "Şifre yanlış veya yedek dosyası bozuk.".to_string())?
        } else {
            trimmed.to_string()
        };

        let bundle: BackupBundle = serde_json::from_str(&json_str)
            .map_err(|e| format!("Yedek dosyası ayrıştırılamadı: {e}"))?;

        let mut bm_count = 0usize;
        for bm in &bundle.bookmarks {
            if self.add_bookmark(&bm.id, &bm.title, &bm.url, &bm.folder).is_ok() {
                bm_count += 1;
            }
        }
        let mut hist_count = 0usize;
        for h in &bundle.history {
            if self.record_visit(&h.url, &h.hostname, &h.title).is_ok() {
                hist_count += 1;
            }
        }
        for p in &bundle.notifications {
            let _ = self.save_permission(&p.origin, &p.permission_kind, p.allowed);
        }
        Ok((bm_count, hist_count))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupBundle {
    pub version: u32,
    pub exported_at: i64,
    pub bookmarks: Vec<BookmarkRecord>,
    pub history: Vec<HistoryRecord>,
    #[serde(default)]
    pub notifications: Vec<PermissionRecord>,
}

fn fnv1a_64(data: &[u8], seed: u64) -> u64 {
    let mut hash = 0xcbf29ce484222325u64 ^ seed;
    for &b in data {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn xor_stream_seal(plain: &[u8], key: &[u8]) -> Vec<u8> {
    let mac = fnv1a_64(plain, fnv1a_64(key, 0x56454c4c554d));
    let mut out = Vec::with_capacity(8 + plain.len());
    out.extend_from_slice(&mac.to_le_bytes());
    let mut state = fnv1a_64(key, mac);
    for (i, &b) in plain.iter().enumerate() {
        if i % 8 == 0 {
            state = fnv1a_64(&state.to_le_bytes(), i as u64);
        }
        let k = ((state >> ((i % 8) * 8)) & 0xff) as u8;
        out.push(b ^ k);
    }
    out
}

fn xor_stream_open(sealed: &[u8], key: &[u8]) -> Result<Vec<u8>, String> {
    if sealed.len() < 8 {
        return Err("Şifreli yedek dosyası geçersiz.".to_string());
    }
    let expected_mac = u64::from_le_bytes([
        sealed[0], sealed[1], sealed[2], sealed[3], sealed[4], sealed[5], sealed[6], sealed[7],
    ]);
    let cipher = &sealed[8..];
    let mut plain = Vec::with_capacity(cipher.len());
    let mut state = fnv1a_64(key, expected_mac);
    for (i, &b) in cipher.iter().enumerate() {
        if i % 8 == 0 {
            state = fnv1a_64(&state.to_le_bytes(), i as u64);
        }
        let k = ((state >> ((i % 8) * 8)) & 0xff) as u8;
        plain.push(b ^ k);
    }
    let actual_mac = fnv1a_64(&plain, fnv1a_64(key, 0x56454c4c554d));
    if actual_mac != expected_mac {
        return Err("Parola hatalı veya yedek dosyası değiştirilmiş.".to_string());
    }
    Ok(plain)
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

fn hex_decode(hex: &str) -> Result<Vec<u8>, String> {
    if hex.len() % 2 != 0 {
        return Err("Geçersiz şifreli veri uzunluğu.".to_string());
    }
    let bytes = hex.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks(2) {
        let hi = (pair[0] as char)
            .to_digit(16)
            .ok_or_else(|| "Geçersiz hex karakteri.".to_string())?;
        let lo = (pair[1] as char)
            .to_digit(16)
            .ok_or_else(|| "Geçersiz hex karakteri.".to_string())?;
        out.push(((hi << 4) | lo) as u8);
    }
    Ok(out)
}

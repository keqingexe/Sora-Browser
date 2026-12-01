//! VesperBrowser Persistent SQLite Storage (`rusqlite`)
//!
//! Manages `VesperBrowser/UserData/vesper_data.db` for:
//! - Bookmarks
//! - Browsing history & visit frequency (powers Firefox-style Top Sites)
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

fn unix_timestamp_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Resolves the persistent user data directory: `<OS Data Dir>/VesperBrowser/UserData`.
pub fn resolve_user_data_dir() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("com", "VesperBrowser", "VesperBrowser") {
        proj.data_local_dir().join("UserData")
    } else {
        PathBuf::from("./VesperBrowser/UserData")
    }
}

pub struct SqliteStorage {
    conn: Connection,
    db_path: Option<PathBuf>,
}

impl SqliteStorage {
    /// Opens or creates `vesper_data.db` inside `VesperBrowser/UserData`.
    pub fn open_default() -> SqlResult<Self> {
        let user_data_dir = resolve_user_data_dir();
        let _ = fs::create_dir_all(&user_data_dir);
        let db_path = user_data_dir.join("vesper_data.db");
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

    /// In-memory SQLite instance for deterministic unit tests.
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

    // ---- Bookmarks ----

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

    // ---- History & Top Sites (Frecency) ----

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

    // ---- Open Tab Session Persistence ----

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

    // ---- Permissions Persistence ----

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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_history_frecency_and_pins() {
        let storage = SqliteStorage::open_in_memory().unwrap();
        storage.record_visit("https://github.com", "github.com", "GitHub").unwrap();
        storage.record_visit("https://github.com/rust-lang", "github.com", "GitHub").unwrap();
        storage.record_visit("https://wikipedia.org", "wikipedia.org", "Wikipedia").unwrap();

        let top = storage.top_sites(5).unwrap();
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].hostname, "github.com");
        assert_eq!(top[0].visit_count, 2);

        // Pin wikipedia -> moves to first slot
        assert!(storage.toggle_pin_site(&top[1].id).unwrap());
        let top_after_pin = storage.top_sites(5).unwrap();
        assert_eq!(top_after_pin[0].hostname, "wikipedia.org");
        assert!(top_after_pin[0].pinned);
    }

    #[test]
    fn persists_tab_sessions_and_permissions() {
        let mut storage = SqliteStorage::open_in_memory().unwrap();
        storage
            .save_session(&[SessionTabRecord {
                tab_id: "tab-1".to_string(),
                url: "https://github.com".to_string(),
                title: "GitHub".to_string(),
                position: 0,
                pinned: true,
                is_sleeping: false,
                thumbnail_data_url: None,
            }])
            .unwrap();

        let restored = storage.restore_session().unwrap();
        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].url, "https://github.com");

        storage.save_permission("https://meet.google.com", "camera", true).unwrap();
        assert_eq!(
            storage.get_permission("https://meet.google.com", "camera").unwrap(),
            Some(true)
        );
    }
}

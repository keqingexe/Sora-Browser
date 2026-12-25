//! Weasel Browser Persistent SQLite Storage (`rusqlite`)
//!
//! Manages `WeaselBrowser/UserData/weasel_data.db` for:
//! - Bookmarks
//! - Browsing history & visit frequency (Top Sites)
//! - Open tab session restoration (including hibernation thumbnails)
//! - Per-origin site permission decisions (Camera, Microphone, Geolocation, Notifications)

pub mod browser_import;

use directories::ProjectDirs;
use rusqlite::{params, Connection, Result as SqlResult};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SCHEMA_SQL: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA busy_timeout = 5000;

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

CREATE TABLE IF NOT EXISTS passwords (
    id TEXT PRIMARY KEY,
    origin TEXT NOT NULL,
    username TEXT NOT NULL,
    password_enc TEXT NOT NULL,
    updated_at INTEGER NOT NULL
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PasswordRecord {
    pub id: String,
    pub origin: String,
    pub username: String,
    pub password: String,
    pub updated_at: i64,
}

pub fn extract_root_domain(raw: &str) -> String {
    let trimmed = raw.trim().to_lowercase();
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(&trimmed);
    let host = without_scheme
        .split('/')
        .next()
        .unwrap_or("")
        .split('?')
        .next()
        .unwrap_or("")
        .split('#')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .trim_start_matches("www.");

    if host.is_empty() || host == "localhost" || host.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return host.to_string();
    }

    if let Some(domain) = psl::domain(host.as_bytes()) {
        if let Ok(s) = std::str::from_utf8(domain.as_bytes()) {
            return s.to_string();
        }
    }
    host.to_string()
}

pub fn vault_keystream_byte(seed: u64, idx: usize) -> u8 {
    let mut x = seed ^ ((idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x & 0xFF) as u8
}

fn vault_machine_seed() -> u64 {
    let mut h: u64 = 0x5052_4156_4155_4C54; // "WEASEL_VAULT"
    for s in [
        std::env::var("USER").unwrap_or_default(),
        std::env::var("USERNAME").unwrap_or_default(),
        resolve_user_data_dir().to_string_lossy().to_string(),
    ] {
        for b in s.as_bytes() {
            h = h.wrapping_mul(0x100000001b3) ^ (*b as u64);
        }
    }
    h
}

fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a); h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c); h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e); h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g); h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    std::hint::black_box(diff) == 0
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256_bytes(key);
        k_block[..32].copy_from_slice(&hashed);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = Vec::with_capacity(64 + data.len());
    let mut opad = Vec::with_capacity(64 + 32);
    for b in k_block {
        ipad.push(b ^ 0x36);
        opad.push(b ^ 0x5c);
    }
    ipad.extend_from_slice(data);
    let inner = sha256_bytes(&ipad);
    opad.extend_from_slice(&inner);
    sha256_bytes(&opad)
}

fn random_bytes(buf: &mut [u8]) {
    use ring::rand::{SecureRandom, SystemRandom};
    SystemRandom::new()
        .fill(buf)
        .expect("OS CSPRNG unavailable for cryptographic randomness");
}

#[cfg(target_os = "linux")]
fn try_load_keyring_master_key() -> Option<zeroize::Zeroizing<[u8; 32]>> {
    let out = std::process::Command::new("secret-tool")
        .args(["lookup", "application", "weasel-browser", "key", "vault-master-v3"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let hex_str = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let bytes = hex_decode(&hex_str).ok()?;
    if bytes.len() == 32 {
        let mut key = zeroize::Zeroizing::new([0u8; 32]);
        key.copy_from_slice(&bytes);
        return Some(key);
    }
    None
}

#[cfg(target_os = "linux")]
fn try_store_keyring_master_key(key: &[u8; 32]) -> bool {
    use std::io::Write as _;
    use std::process::{Command, Stdio};
    let hex_key = zeroize::Zeroizing::new(hex_encode(key));
    let Ok(mut child) = Command::new("secret-tool")
        .args([
            "store",
            "--label=Weasel Browser Vault Master Key",
            "application",
            "weasel-browser",
            "key",
            "vault-master-v3",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        if stdin.write_all(hex_key.as_bytes()).is_err() {
            return false;
        }
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}

#[cfg(target_os = "windows")]
mod win_dpapi {
    use std::ptr;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut std::ffi::c_void,
            p_prompt_struct: *mut std::ffi::c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut std::ffi::c_void,
            p_prompt_struct: *mut std::ffi::c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    pub fn protect(plain: &[u8]) -> Option<Vec<u8>> {
        let mut input = DataBlob {
            cb_data: plain.len() as u32,
            pb_data: plain.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &mut input,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pb_data.is_null() {
            return None;
        }
        let res = unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize).to_vec() };
        unsafe { LocalFree(output.pb_data as *mut std::ffi::c_void) };
        Some(res)
    }

    pub fn unprotect(cipher: &[u8]) -> Option<Vec<u8>> {
        let mut input = DataBlob {
            cb_data: cipher.len() as u32,
            pb_data: cipher.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &mut input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pb_data.is_null() {
            return None;
        }
        let res = unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize).to_vec() };
        unsafe { LocalFree(output.pb_data as *mut std::ffi::c_void) };
        Some(res)
    }
}

fn load_or_create_vault_master_key() -> zeroize::Zeroizing<[u8; 32]> {
    let dir = resolve_user_data_dir();
    let _ = fs::create_dir_all(&dir);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    let key_path = dir.join(".vault.key");

    // 1. Prefer OS keyring on Linux when available
    #[cfg(target_os = "linux")]
    if let Some(k) = try_load_keyring_master_key() {
        // Ensure any previously migrated disk key is removed once keyring holds it
        if key_path.exists() {
            let _ = fs::remove_file(&key_path);
        }
        return k;
    }

    // 1b. Prefer DPAPI-protected key file on Windows
    #[cfg(target_os = "windows")]
    {
        let dpapi_path = dir.join(".vault.key.dpapi");
        if let Ok(enc) = fs::read(&dpapi_path) {
            if let Some(dec) = win_dpapi::unprotect(&enc) {
                if dec.len() == 32 {
                    let mut key = zeroize::Zeroizing::new([0u8; 32]);
                    key.copy_from_slice(&dec);
                    if key_path.exists() {
                        let _ = fs::remove_file(&key_path);
                    }
                    return key;
                }
            }
        }
    }

    // 2. Existing local 0600 key file (migrates into OS keyring / DPAPI and deletes plaintext file)
    if let Ok(bytes) = fs::read(&key_path) {
        if bytes.len() == 32 {
            let mut key = zeroize::Zeroizing::new([0u8; 32]);
            key.copy_from_slice(&bytes);
            #[cfg(target_os = "linux")]
            if try_store_keyring_master_key(&key) {
                let _ = fs::remove_file(&key_path);
            }
            #[cfg(target_os = "windows")]
            if let Some(enc) = win_dpapi::protect(&*key) {
                if fs::write(dir.join(".vault.key.dpapi"), enc).is_ok() {
                    let _ = fs::remove_file(&key_path);
                }
            }
            return key;
        }
    }

    let mut key = zeroize::Zeroizing::new([0u8; 32]);
    random_bytes(&mut *key);

    #[cfg(target_os = "linux")]
    if try_store_keyring_master_key(&key) {
        return key;
    }

    #[cfg(target_os = "windows")]
    if let Some(enc) = win_dpapi::protect(&*key) {
        if fs::write(dir.join(".vault.key.dpapi"), enc).is_ok() {
            return key;
        }
    }

    #[cfg(unix)]
    {
        use std::io::Write as _;
        use std::os::unix::fs::OpenOptionsExt;
        if let Ok(mut f) = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&key_path)
        {
            let _ = f.write_all(&*key);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = fs::write(&key_path, &*key);
    }
    key
}

/// Public helper for encrypting application secrets (e.g. AI API keys) using the Weasel AES-256-GCM vault.
pub fn encrypt_secret_for_storage(plain: &str) -> String {
    if plain.is_empty() {
        return String::new();
    }
    encrypt_vault_secret(plain)
}

/// Public helper for decrypting application secrets stored via `encrypt_secret_for_storage`.
pub fn decrypt_secret_from_storage(stored: &str) -> String {
    if stored.is_empty() {
        return String::new();
    }
    decrypt_vault_secret(stored)
}

fn encrypt_vault_secret(plain: &str) -> String {
    use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
    let master = load_or_create_vault_master_key();
    let enc_key_bytes = zeroize::Zeroizing::new(hmac_sha256(&*master, b"weasel-vault-v3-aes256gcm"));
    let unbound = UnboundKey::new(&AES_256_GCM, &*enc_key_bytes)
        .expect("AES-256-GCM key length is 32 bytes");
    let aead_key = LessSafeKey::new(unbound);

    let mut nonce_bytes = [0u8; 12];
    random_bytes(&mut nonce_bytes);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);

    let mut in_out = plain.as_bytes().to_vec();
    aead_key
        .seal_in_place_append_tag(nonce, Aad::from(b"weasel-vault-v3"), &mut in_out)
        .expect("AES-256-GCM seal failed");
    format!("v3:{}:{}", hex_encode(&nonce_bytes), hex_encode(&in_out))
}

fn decrypt_vault_secret(stored: &str) -> String {
    if let Some(rest) = stored.strip_prefix("v3:") {
        use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
        let Some((nonce_hex, ct_hex)) = rest.split_once(':') else {
            return String::new();
        };
        let (Ok(nonce_vec), Ok(mut ct)) = (hex_decode(nonce_hex), hex_decode(ct_hex)) else {
            return String::new();
        };
        if nonce_vec.len() != 12 || ct.len() < 16 {
            return String::new();
        }
        let mut nonce_arr = [0u8; 12];
        nonce_arr.copy_from_slice(&nonce_vec);
        let master = load_or_create_vault_master_key();
        let enc_key_bytes = zeroize::Zeroizing::new(hmac_sha256(&*master, b"weasel-vault-v3-aes256gcm"));
        let Ok(unbound) = UnboundKey::new(&AES_256_GCM, &*enc_key_bytes) else {
            return String::new();
        };
        let aead_key = LessSafeKey::new(unbound);
        let Ok(pt) = aead_key.open_in_place(
            Nonce::assume_unique_for_key(nonce_arr),
            Aad::from(b"weasel-vault-v3"),
            &mut ct,
        ) else {
            return String::new();
        };
        return String::from_utf8(pt.to_vec()).unwrap_or_default();
    }

    if let Some(rest) = stored.strip_prefix("v2:") {
        let mut parts = rest.splitn(3, ':');
        let (Some(nonce_hex), Some(tag_hex), Some(ct_hex)) =
            (parts.next(), parts.next(), parts.next())
        else {
            return String::new();
        };
        let (Ok(nonce), Ok(tag), Ok(ct)) =
            (hex_decode(nonce_hex), hex_decode(tag_hex), hex_decode(ct_hex))
        else {
            return String::new();
        };
        if nonce.len() != 16 || tag.len() != 32 {
            return String::new();
        }
        let master = load_or_create_vault_master_key();
        let enc_key = zeroize::Zeroizing::new(hmac_sha256(&*master, b"weasel-vault-v2-enc"));
        let mac_key = zeroize::Zeroizing::new(hmac_sha256(&*master, b"weasel-vault-v2-mac"));

        let mut mac_in = Vec::with_capacity(16 + ct.len());
        mac_in.extend_from_slice(&nonce);
        mac_in.extend_from_slice(&ct);
        let expected_tag = hmac_sha256(&*mac_key, &mac_in);
        if !constant_time_eq(&tag, &expected_tag) {
            return String::new();
        }

        let mut pt = Vec::with_capacity(ct.len());
        let mut block_idx: u32 = 0;
        let mut offset = 0;
        while offset < ct.len() {
            let mut ctr_in = Vec::with_capacity(16 + 4);
            ctr_in.extend_from_slice(&nonce);
            ctr_in.extend_from_slice(&block_idx.to_be_bytes());
            let ks = hmac_sha256(&*enc_key, &ctr_in);
            for k in ks {
                if offset >= ct.len() {
                    break;
                }
                pt.push(ct[offset] ^ k);
                offset += 1;
            }
            block_idx = block_idx.wrapping_add(1);
        }
        return String::from_utf8(pt).unwrap_or_default();
    }

    // Legacy v1 backwards-compatibility
    let Some(hex) = stored.strip_prefix("v1:") else {
        return stored.to_string();
    };
    let seed = vault_machine_seed();
    let bytes = hex.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i + 1 < bytes.len() {
        let pair = &hex[i..i + 2];
        if let Ok(b) = u8::from_str_radix(pair, 16) {
            out.push(b ^ vault_keystream_byte(seed, i / 2));
        }
        i += 2;
    }
    String::from_utf8(out).unwrap_or_default()
}

fn unix_timestamp_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Resolves the persistent user data directory: `<OS Data Dir>/WeaselBrowser/UserData`.
pub fn resolve_user_data_dir() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("dev", "WeaselBrowser", "WeaselBrowser") {
        proj.data_local_dir().join("UserData")
    } else {
        PathBuf::from("./WeaselBrowser/UserData")
    }
}

pub struct SqliteStorage {
    conn: Connection,
    db_path: Option<PathBuf>,
}

impl SqliteStorage {
    /// Opens or creates `weasel_data.db` inside `WeaselBrowser/UserData`.
    pub fn open_default() -> SqlResult<Self> {
        let user_data_dir = resolve_user_data_dir();
        let _ = fs::create_dir_all(&user_data_dir);
        let db_path = user_data_dir.join("weasel_data.db");
        Self::open_path(&db_path)
    }

    pub fn open_path(path: &Path) -> SqlResult<Self> {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
            }
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(SCHEMA_SQL)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
            for suffix in ["-wal", "-shm"] {
                let sidecar = PathBuf::from(format!("{}{suffix}", path.display()));
                if sidecar.exists() {
                    let _ = fs::set_permissions(&sidecar, fs::Permissions::from_mode(0o600));
                }
            }
        }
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

    pub fn clear_browsing_data(&self) -> SqlResult<()> {
        let _ = self.conn.execute("DELETE FROM history", []);
        let _ = self.conn.execute("DELETE FROM sessions", []);
        Ok(())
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
        use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
        use ring::pbkdf2;
        use std::num::NonZeroU32;

        let plain = self.export_backup_json()?;
        if passphrase.trim().is_empty() {
            return Ok(plain);
        }
        let mut salt = [0u8; 16];
        random_bytes(&mut salt);
        let mut dk = zeroize::Zeroizing::new([0u8; 32]);
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA256,
            NonZeroU32::new(600_000).unwrap(),
            &salt,
            passphrase.as_bytes(),
            &mut *dk,
        );
        let unbound = UnboundKey::new(&AES_256_GCM, &*dk)
            .map_err(|_| "Yedek şifreleme anahtarı oluşturulamadı.".to_string())?;
        let aead_key = LessSafeKey::new(unbound);
        let mut nonce_bytes = [0u8; 12];
        random_bytes(&mut nonce_bytes);
        let mut in_out = plain.as_bytes().to_vec();
        aead_key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce_bytes),
                Aad::from(&salt[..]),
                &mut in_out,
            )
            .map_err(|_| "Yedek şifreleme başarısız.".to_string())?;
        Ok(format!(
            "WEASEL-SYNC-V3:{}:{}:{}",
            hex_encode(&salt),
            hex_encode(&nonce_bytes),
            hex_encode(&in_out)
        ))
    }

    pub fn import_backup_data(
        &mut self,
        raw: &str,
        passphrase: &str,
    ) -> Result<(usize, usize), String> {
        let trimmed = raw.trim();
        let json_str = if let Some(body) = trimmed.strip_prefix("WEASEL-SYNC-V3:") {
            use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
            use ring::pbkdf2;
            use std::num::NonZeroU32;

            let mut parts = body.trim().splitn(3, ':');
            let (Some(salt_h), Some(nonce_h), Some(ct_h)) =
                (parts.next(), parts.next(), parts.next())
            else {
                return Err("Geçersiz V3 yedek formatı.".to_string());
            };
            let salt = hex_decode(salt_h)?;
            let nonce_vec = hex_decode(nonce_h)?;
            let mut ct = hex_decode(ct_h)?;
            if salt.len() != 16 || nonce_vec.len() != 12 || ct.len() < 16 {
                return Err("Bozuk V3 yedek başlığı.".to_string());
            }
            let mut nonce_arr = [0u8; 12];
            nonce_arr.copy_from_slice(&nonce_vec);
            let mut dk = zeroize::Zeroizing::new([0u8; 32]);
            pbkdf2::derive(
                pbkdf2::PBKDF2_HMAC_SHA256,
                NonZeroU32::new(600_000).unwrap(),
                &salt,
                passphrase.as_bytes(),
                &mut *dk,
            );
            let unbound = UnboundKey::new(&AES_256_GCM, &*dk)
                .map_err(|_| "Şifre yanlış veya yedek dosyası bozuk.".to_string())?;
            let aead_key = LessSafeKey::new(unbound);
            let pt = aead_key
                .open_in_place(
                    Nonce::assume_unique_for_key(nonce_arr),
                    Aad::from(&salt[..]),
                    &mut ct,
                )
                .map_err(|_| "Şifre yanlış veya yedek dosyası bozuk.".to_string())?;
            String::from_utf8(pt.to_vec())
                .map_err(|_| "Şifre yanlış veya yedek dosyası bozuk.".to_string())?
        } else if let Some(body) = trimmed.strip_prefix("WEASEL-SYNC-V2:") {
            let mut parts = body.trim().splitn(4, ':');
            let (Some(salt_h), Some(nonce_h), Some(tag_h), Some(ct_h)) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                return Err("Geçersiz V2 yedek formatı.".to_string());
            };
            let salt = hex_decode(salt_h)?;
            let nonce = hex_decode(nonce_h)?;
            let tag = hex_decode(tag_h)?;
            let ct = hex_decode(ct_h)?;
            if salt.len() != 16 || nonce.len() != 16 || tag.len() != 32 {
                return Err("Bozuk V2 yedek başlığı.".to_string());
            }
            let mut dk = hmac_sha256(passphrase.as_bytes(), &salt);
            for round in 0u32..10_000 {
                let mut buf = [0u8; 36];
                buf[..32].copy_from_slice(&dk);
                buf[32..].copy_from_slice(&round.to_be_bytes());
                dk = hmac_sha256(passphrase.as_bytes(), &buf);
            }
            let enc_key = hmac_sha256(&dk, b"weasel-sync-v2-enc");
            let mac_key = hmac_sha256(&dk, b"weasel-sync-v2-mac");
            let mut mac_in = Vec::with_capacity(32 + ct.len());
            mac_in.extend_from_slice(&salt);
            mac_in.extend_from_slice(&nonce);
            mac_in.extend_from_slice(&ct);
            let expected = hmac_sha256(&mac_key, &mac_in);
            let mut diff = 0u8;
            for (a, b) in tag.iter().zip(expected.iter()) {
                diff |= a ^ b;
            }
            if diff != 0 {
                return Err("Şifre yanlış veya yedek dosyası bozuk.".to_string());
            }
            let mut pt = Vec::with_capacity(ct.len());
            let mut block_idx: u32 = 0;
            let mut offset = 0;
            while offset < ct.len() {
                let mut ctr_in = [0u8; 20];
                ctr_in[..16].copy_from_slice(&nonce);
                ctr_in[16..].copy_from_slice(&block_idx.to_be_bytes());
                let ks = hmac_sha256(&enc_key, &ctr_in);
                for k in ks {
                    if offset >= ct.len() {
                        break;
                    }
                    pt.push(ct[offset] ^ k);
                    offset += 1;
                }
                block_idx = block_idx.wrapping_add(1);
            }
            String::from_utf8(pt).map_err(|_| "Şifre yanlış veya yedek dosyası bozuk.".to_string())?
        } else if let Some(hex_body) = trimmed.strip_prefix("WEASEL-SYNC-V1:") {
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

    pub fn list_passwords(&self) -> SqlResult<Vec<PasswordRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, origin, username, password_enc, updated_at FROM passwords ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let enc: String = row.get(3)?;
            Ok(PasswordRecord {
                id: row.get(0)?,
                origin: row.get(1)?,
                username: row.get(2)?,
                password: decrypt_vault_secret(&enc),
                updated_at: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn save_password(
        &self,
        origin: &str,
        username: &str,
        password: &str,
    ) -> SqlResult<PasswordRecord> {
        let now = unix_timestamp_ms();
        let root = extract_root_domain(origin);
        let clean_origin = if root.is_empty() {
            origin.trim().to_string()
        } else {
            root
        };
        let clean_user = username.trim().to_string();
        let id = format!(
            "pw-{:x}",
            fnv1a_64(format!("{clean_origin}|{clean_user}").as_bytes(), 0x534F5241)
        );
        let enc = encrypt_vault_secret(password);
        self.conn.execute(
            "INSERT INTO passwords (id, origin, username, password_enc, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET password_enc = excluded.password_enc, updated_at = excluded.updated_at",
            params![id, clean_origin, clean_user, enc, now],
        )?;
        Ok(PasswordRecord {
            id,
            origin: clean_origin,
            username: clean_user,
            password: password.to_string(),
            updated_at: now,
        })
    }

    pub fn find_passwords_for_domain(&self, raw_url_or_domain: &str) -> SqlResult<Vec<PasswordRecord>> {
        let target = extract_root_domain(raw_url_or_domain);
        if target.is_empty() {
            return Ok(Vec::new());
        }
        let all = self.list_passwords()?;
        Ok(all
            .into_iter()
            .filter(|r| extract_root_domain(&r.origin) == target)
            .collect())
    }

    pub fn delete_password(&self, id: &str) -> SqlResult<usize> {
        self.conn
            .execute("DELETE FROM passwords WHERE id = ?1", params![id])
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

#[allow(dead_code)]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_v3_roundtrip_and_tamper_detection() {
        let secret = "Weasel!Pass#2026_üğişçö";
        let enc1 = encrypt_vault_secret(secret);
        let enc2 = encrypt_vault_secret(secret);
        assert!(enc1.starts_with("v3:"));
        assert_ne!(enc1, enc2, "random nonce must produce distinct ciphertexts");
        assert_eq!(decrypt_vault_secret(&enc1), secret);
        assert_eq!(decrypt_vault_secret(&enc2), secret);

        // Tampering with ciphertext must fail AEAD authentication and return empty string
        let mut tampered = enc1.clone();
        let last = tampered.pop().unwrap();
        tampered.push(if last == '0' { '1' } else { '0' });
        assert_eq!(decrypt_vault_secret(&tampered), "");
    }

    #[test]
    fn root_domain_normalization_respects_psl() {
        assert_eq!(extract_root_domain("https://accounts.instagram.com/login"), "instagram.com");
        assert_eq!(extract_root_domain("https://www.mediamarkt.com.tr/"), "mediamarkt.com.tr");
        // Multi-tenant public suffixes MUST remain distinct
        assert_eq!(extract_root_domain("https://alice.github.io/login"), "alice.github.io");
        assert_eq!(extract_root_domain("https://bob.github.io/login"), "bob.github.io");
        assert_ne!(
            extract_root_domain("https://alice.github.io"),
            extract_root_domain("https://bob.github.io")
        );
    }

    #[test]
    fn backup_v3_roundtrip_and_wrong_passphrase() {
        let mut storage = SqliteStorage::open_in_memory().unwrap();
        storage
            .add_bookmark("bm-1", "Example", "https://example.com", "Genel")
            .unwrap();
        let sealed = storage.export_encrypted_backup("StrongPass!2026").unwrap();
        assert!(sealed.starts_with("WEASEL-SYNC-V3:"));

        let mut target = SqliteStorage::open_in_memory().unwrap();
        assert!(target.import_backup_data(&sealed, "WrongPass").is_err());
        let (bms, _) = target.import_backup_data(&sealed, "StrongPass!2026").unwrap();
        assert_eq!(bms, 1);
    }
}

//! Weasel Browser Chrome Web Store & CRX3 Extension Engine
//!
//! - Downloads `.crx` (CRX3/CRX2) packages directly from Chrome Web Store or installs local `.crx` / unpacked folders
//! - Strips CRX3 header (`Cr24`), extracts ZIP payload into `WeaselBrowser/UserData/Extensions/<id>`
//! - Parses `manifest.json` (`content_scripts`, CSS, `action.default_popup`, `icons`, `_locales`)
//! - Generates lightweight `chrome.storage`, `chrome.runtime`, and `chrome.i18n` JS shims
//! - Builds per-URL content script & CSS injection bundles for CEF/WebView tabs

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use weasel_storage::resolve_user_data_dir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentScriptRule {
    pub matches: Vec<String>,
    pub js: Vec<String>,
    pub css: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledExtensionInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub path: String,
    pub icon_rel_path: Option<String>,
    pub popup_rel_path: Option<String>,
    pub content_scripts: Vec<ContentScriptRule>,
}

pub fn extensions_root_dir() -> PathBuf {
    let dir = resolve_user_data_dir().join("Extensions");
    let _ = fs::create_dir_all(&dir);
    dir
}

/// Extracts a 32-character Chrome Web Store extension ID (`[a-p]{32}`) from a URL or raw ID.
pub fn extract_extension_id(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    if bytes.len() < 32 {
        return None;
    }
    for i in 0..=bytes.len() - 32 {
        let slice = &bytes[i..i + 32];
        if slice.iter().all(|b| (b'a'..=b'p').contains(&b.to_ascii_lowercase())) {
            let prev_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let next_ok = i + 32 == bytes.len() || !bytes[i + 32].is_ascii_alphanumeric();
            if prev_ok && next_ok {
                return Some(String::from_utf8_lossy(slice).to_ascii_lowercase());
            }
        }
    }
    None
}

fn read_proto_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut val = 0u64;
    let mut shift = 0u32;
    while *pos < buf.len() && shift < 64 {
        let b = buf[*pos];
        *pos += 1;
        val |= ((b & 0x7F) as u64) << shift;
        if (b & 0x80) == 0 {
            return Some(val);
        }
        shift += 7;
    }
    None
}

fn parse_proto_fields(buf: &[u8]) -> Vec<(u32, &[u8])> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < buf.len() {
        let Some(tag) = read_proto_varint(buf, &mut pos) else { break };
        let field_num = (tag >> 3) as u32;
        let wire_type = (tag & 0x07) as u8;
        match wire_type {
            0 => {
                if read_proto_varint(buf, &mut pos).is_none() {
                    break;
                }
            }
            1 => {
                if pos + 8 > buf.len() { break; }
                pos += 8;
            }
            2 => {
                let Some(len) = read_proto_varint(buf, &mut pos) else { break };
                let len = len as usize;
                if pos.checked_add(len).map(|e| e > buf.len()).unwrap_or(true) {
                    break;
                }
                out.push((field_num, &buf[pos..pos + len]));
                pos += len;
            }
            5 => {
                if pos + 4 > buf.len() { break; }
                pos += 4;
            }
            _ => break,
        }
    }
    out
}

fn encode_crx_id_from_16(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(32);
    for &b in bytes.iter().take(16) {
        s.push((b'a' + (b >> 4)) as char);
        s.push((b'a' + (b & 0x0F)) as char);
    }
    s
}

/// Extracts the inner BIT STRING payload from a DER-encoded SubjectPublicKeyInfo (SPKI).
fn extract_spki_bitstring(spki: &[u8]) -> Option<&[u8]> {
    fn read_der_tlv(data: &[u8]) -> Option<(u8, &[u8], &[u8])> {
        let &tag = data.first()?;
        let &len_b = data.get(1)?;
        let (len, hdr_len) = if (len_b & 0x80) == 0 {
            (len_b as usize, 2usize)
        } else {
            let nbytes = (len_b & 0x7F) as usize;
            if nbytes == 0 || nbytes > 4 || data.len() < 2 + nbytes {
                return None;
            }
            let mut l = 0usize;
            for &b in &data[2..2 + nbytes] {
                l = (l << 8) | (b as usize);
            }
            (l, 2 + nbytes)
        };
        if data.len() < hdr_len + len {
            return None;
        }
        Some((tag, &data[hdr_len..hdr_len + len], &data[hdr_len + len..]))
    }
    let (seq_tag, seq_val, _) = read_der_tlv(spki)?;
    if seq_tag != 0x30 {
        return None;
    }
    let (_alg_tag, _alg_val, rest) = read_der_tlv(seq_val)?;
    let (bit_tag, bit_val, _) = read_der_tlv(rest)?;
    if bit_tag != 0x03 || bit_val.is_empty() || bit_val[0] != 0 {
        return None;
    }
    Some(&bit_val[1..])
}

/// Verifies a CRX3 cryptographic signature (RSA-PKCS1-SHA256 or ECDSA-P256-SHA256)
/// and checks that the signing public key derives `expected_ext_id` (when provided).
fn verify_crx3_header(
    header_bytes: &[u8],
    zip_bytes: &[u8],
    expected_ext_id: Option<&str>,
) -> Result<(), String> {
    let fields = parse_proto_fields(header_bytes);
    let signed_header_data = fields
        .iter()
        .find(|(num, _)| *num == 10000)
        .map(|(_, data)| *data)
        .ok_or_else(|| "CRX3 imzalı başlık verisi (signed_header_data) eksik.".to_string())?;

    let signed_fields = parse_proto_fields(signed_header_data);
    let crx_id_bytes = signed_fields
        .iter()
        .find(|(num, _)| *num == 1)
        .map(|(_, data)| *data)
        .filter(|d| d.len() == 16)
        .ok_or_else(|| "CRX3 crx_id alanı geçersiz.".to_string())?;
    let header_ext_id = encode_crx_id_from_16(crx_id_bytes);

    if let Some(expected) = expected_ext_id {
        if header_ext_id != expected.to_ascii_lowercase() {
            return Err("Güvenlik hatası: CRX3 paket kimliği istenen eklenti ID'si ile eşleşmiyor.".to_string());
        }
    }

    let mut signed_payload = Vec::with_capacity(16 + 4 + signed_header_data.len() + zip_bytes.len());
    signed_payload.extend_from_slice(b"CRX3 SignedData\x00");
    signed_payload.extend_from_slice(&(signed_header_data.len() as u32).to_le_bytes());
    signed_payload.extend_from_slice(signed_header_data);
    signed_payload.extend_from_slice(zip_bytes);

    let mut verified_matching_key = false;
    for (num, proof_bytes) in &fields {
        if *num != 2 && *num != 3 {
            continue;
        }
        let proof_fields = parse_proto_fields(proof_bytes);
        let pubkey = proof_fields.iter().find(|(n, _)| *n == 1).map(|(_, d)| *d);
        let sig = proof_fields.iter().find(|(n, _)| *n == 2).map(|(_, d)| *d);
        let (Some(pubkey), Some(sig)) = (pubkey, sig) else {
            continue;
        };
        let key_digest = ring::digest::digest(&ring::digest::SHA256, pubkey);
        let key_ext_id = encode_crx_id_from_16(&key_digest.as_ref()[..16]);
        if key_ext_id != header_ext_id {
            continue;
        }
        let Some(raw_key) = extract_spki_bitstring(pubkey) else {
            continue;
        };
        let alg: &'static dyn ring::signature::VerificationAlgorithm = if *num == 2 {
            &ring::signature::RSA_PKCS1_2048_8192_SHA256
        } else {
            &ring::signature::ECDSA_P256_SHA256_ASN1
        };
        if ring::signature::UnparsedPublicKey::new(alg, raw_key)
            .verify(&signed_payload, sig)
            .is_ok()
        {
            verified_matching_key = true;
            break;
        }
    }

    if !verified_matching_key {
        return Err("Güvenlik hatası: CRX3 kriptografik imzası doğrulanamadı.".to_string());
    }
    Ok(())
}

/// Strips the CRX2/CRX3 binary header (`Cr24...`) to locate the embedded ZIP archive (`PK\x03\x04`).
/// For CRX3 packages, cryptographically verifies the signature and extension ID.
pub fn verify_and_strip_crx<'a>(raw: &'a [u8], expected_ext_id: Option<&str>) -> Result<&'a [u8], String> {
    if raw.len() < 16 || &raw[0..4] != b"Cr24" {
        if expected_ext_id.is_none() && raw.len() >= 4 && &raw[0..4] == b"PK\x03\x04" {
            return Ok(raw);
        }
        return Err("Geçersiz CRX dosyası (Cr24 başlığı bulunamadı).".to_string());
    }
    let version = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
    if version == 3 {
        let header_len = u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]) as usize;
        let zip_offset = 12usize
            .checked_add(header_len)
            .ok_or_else(|| "CRX3 başlık uzunluğu taşması.".to_string())?;
        if zip_offset >= raw.len() {
            return Err("CRX başlık uzunluğu dosya boyutunu aşıyor.".to_string());
        }
        let header_bytes = &raw[12..zip_offset];
        let zip_bytes = &raw[zip_offset..];
        verify_crx3_header(header_bytes, zip_bytes, expected_ext_id)?;
        return Ok(zip_bytes);
    }
    if expected_ext_id.is_some() {
        return Err("Güvenlik hatası: Chrome Web Store eklentileri geçerli CRX3 imzası gerektirir.".to_string());
    }
    if version == 2 {
        let pub_len = u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]) as usize;
        let sig_len = u32::from_le_bytes([raw[12], raw[13], raw[14], raw[15]]) as usize;
        let zip_offset = 16usize
            .checked_add(pub_len)
            .and_then(|v| v.checked_add(sig_len))
            .ok_or_else(|| "CRX2 başlık uzunluğu taşması.".to_string())?;
        if zip_offset >= raw.len() {
            return Err("CRX başlık uzunluğu dosya boyutunu aşıyor.".to_string());
        }
        return Ok(&raw[zip_offset..]);
    }
    Err("Desteklenmeyen CRX sürümü.".to_string())
}

pub fn strip_crx_header(raw: &[u8]) -> Result<&[u8], String> {
    verify_and_strip_crx(raw, None)
}

const MAX_EXT_FILES: usize = 4096;
const MAX_EXT_TOTAL_BYTES: u64 = 100 * 1024 * 1024;

fn extract_zip_bytes(zip_bytes: &[u8], dest_dir: &Path) -> Result<(), String> {
    use std::io::Read as _;
    let cursor = std::io::Cursor::new(zip_bytes);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|e| format!("Geçersiz eklenti ZIP arşivi: {e}"))?;

    if archive.len() > MAX_EXT_FILES {
        return Err("Güvenlik hatası: Eklenti arşivi izin verilen dosya sayısını aşıyor.".to_string());
    }

    // First pass: validate EVERY entry before writing a single byte to disk
    let mut total_uncompressed: u64 = 0;
    for i in 0..archive.len() {
        let file = archive
            .by_index(i)
            .map_err(|e| format!("ZIP girişi okunamadı: {e}"))?;
        if file.enclosed_name().is_none() {
            return Err("Güvenlik hatası: Arşivde geçersiz yol (Zip Slip) tespit edildi.".to_string());
        }
        if let Some(mode) = file.unix_mode() {
            if (mode & 0o170000) == 0o120000 {
                return Err("Güvenlik hatası: Eklenti arşivinde sembolik bağ (symlink) reddedildi.".to_string());
            }
        }
        total_uncompressed = total_uncompressed.saturating_add(file.size());
        if total_uncompressed > MAX_EXT_TOTAL_BYTES {
            return Err("Güvenlik hatası: Eklenti arşivi maksimum boyut sınırını aşıyor.".to_string());
        }
    }

    let _ = fs::remove_dir_all(dest_dir);
    fs::create_dir_all(dest_dir).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;

    let mut written_total: u64 = 0;
    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| format!("ZIP girişi açılamadı: {e}"))?;
        let Some(rel_path) = file.enclosed_name() else {
            let _ = fs::remove_dir_all(dest_dir);
            return Err("Güvenlik hatası: Arşivde geçersiz yol (Zip Slip) tespit edildi.".to_string());
        };
        let out_path = dest_dir.join(rel_path);
        if file.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Alt klasör oluşturulamadı: {e}"))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Üst klasör oluşturulamadı: {e}"))?;
            }
            let mut out_file = fs::File::create(&out_path)
                .map_err(|e| format!("Dosya yazılamadı: {e}"))?;
            let mut buf = [0u8; 16384];
            loop {
                let n = file
                    .read(&mut buf)
                    .map_err(|e| format!("ZIP verisi okunamadı: {e}"))?;
                if n == 0 {
                    break;
                }
                written_total = written_total.saturating_add(n as u64);
                if written_total > MAX_EXT_TOTAL_BYTES {
                    drop(out_file);
                    let _ = fs::remove_dir_all(dest_dir);
                    return Err("Güvenlik hatası: Eklenti çıkarma boyutu sınırı aşıldı.".to_string());
                }
                std::io::Write::write_all(&mut out_file, &buf[..n])
                    .map_err(|e| format!("Dosya yazma hatası: {e}"))?;
            }
        }
    }
    Ok(())
}

/// Public safe ZIP extraction helper enforcing Zip-Slip, symlink, file-count, and size limits.
pub fn extract_zip_safely_to_dir(zip_bytes: &[u8], dest_dir: &Path) -> Result<(), String> {
    extract_zip_bytes(zip_bytes, dest_dir)
}

fn is_safe_locale_segment(loc: &str) -> bool {
    !loc.is_empty()
        && loc.len() <= 32
        && loc
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn resolve_localized_string(ext_dir: &Path, raw: &str, default_locale: &str) -> String {
    if !raw.starts_with("__MSG_") || !raw.ends_with("__") {
        return raw.to_string();
    }
    let key = &raw[6..raw.len() - 2];
    let safe_default = if is_safe_locale_segment(default_locale) {
        default_locale
    } else {
        "en"
    };
    let candidates = [safe_default, "en", "en_US", "tr"];
    for loc in candidates {
        let msg_path = ext_dir.join("_locales").join(loc).join("messages.json");
        if let Ok(text) = fs::read_to_string(msg_path) {
            if let Ok(json) = serde_json::from_str::<Value>(&text) {
                if let Some(msg) = json
                    .get(key)
                    .and_then(|v| v.get("message"))
                    .and_then(|v| v.as_str())
                {
                    return msg.to_string();
                }
            }
        }
    }
    raw.to_string()
}

pub fn read_extension_manifest(ext_id: &str, ext_dir: &Path) -> Result<InstalledExtensionInfo, String> {
    let manifest_path = ext_dir.join("manifest.json");
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("manifest.json okunamadı: {e}"))?;
    let json: Value = serde_json::from_str(&raw)
        .map_err(|e| format!("manifest.json ayrıştırılamadı: {e}"))?;

    let default_locale = json
        .get("default_locale")
        .and_then(|v| v.as_str())
        .unwrap_or("en");

    let raw_name = json.get("name").and_then(|v| v.as_str()).unwrap_or(ext_id);
    let raw_desc = json.get("description").and_then(|v| v.as_str()).unwrap_or("");
    let version = json
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("1.0.0")
        .to_string();

    let popup_rel_path = json
        .get("action")
        .and_then(|a| a.get("default_popup"))
        .and_then(|v| v.as_str())
        .or_else(|| {
            json.get("browser_action")
                .and_then(|a| a.get("default_popup"))
                .and_then(|v| v.as_str())
        })
        .or_else(|| {
            json.get("options_ui")
                .and_then(|a| a.get("page"))
                .and_then(|v| v.as_str())
        })
        .or_else(|| json.get("options_page").and_then(|v| v.as_str()))
        .map(|s| s.trim_start_matches("./").trim_start_matches('/').to_string());

    let icon_rel_path = json.get("icons").and_then(|icons| {
        ["128", "64", "48", "32", "16"]
            .iter()
            .find_map(|sz| icons.get(*sz).and_then(|v| v.as_str()))
            .map(|s| s.trim_start_matches("./").trim_start_matches('/').to_string())
    });

    let mut content_scripts = Vec::new();
    if let Some(arr) = json.get("content_scripts").and_then(|v| v.as_array()) {
        for rule in arr {
            let matches = rule
                .get("matches")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let js = rule
                .get("js")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let css = rule
                .get("css")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            content_scripts.push(ContentScriptRule { matches, js, css });
        }
    }

    Ok(InstalledExtensionInfo {
        id: ext_id.to_string(),
        name: resolve_localized_string(ext_dir, raw_name, default_locale),
        version,
        description: resolve_localized_string(ext_dir, raw_desc, default_locale),
        path: ext_dir.display().to_string(),
        icon_rel_path,
        popup_rel_path,
        content_scripts,
    })
}

/// Installs a local `.crx` file explicitly selected by the user via OS file picker.
pub fn install_local_crx(local_path: &Path) -> Result<InstalledExtensionInfo, String> {
    if !local_path.exists() || !local_path.is_file() {
        return Err("Yerel CRX dosyası bulunamadı.".to_string());
    }
    let raw = fs::read(local_path).map_err(|e| format!("Yerel CRX okunamadı: {e}"))?;
    let zip_bytes = verify_and_strip_crx(&raw, None)?;
    let raw_stem = local_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("local-ext")
        .to_lowercase();
    let sanitized: String = raw_stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(48)
        .collect();
    let safe_stem = if sanitized.is_empty() { "local-ext".to_string() } else { sanitized };
    let ext_id = extract_extension_id(&safe_stem).unwrap_or(safe_stem);
    let dest = extensions_root_dir().join(&ext_id);
    extract_zip_bytes(zip_bytes, &dest)?;
    read_extension_manifest(&ext_id, &dest)
}

/// Downloads and cryptographically verifies a `.crx` (CRX3) from Chrome Web Store.
/// Never reads local filesystem paths (use `install_local_crx` for user-picked local files).
pub fn install_crx(input: &str) -> Result<InstalledExtensionInfo, String> {
    let trimmed = input.trim();
    let ext_id = extract_extension_id(trimmed)
        .ok_or_else(|| "Geçerli bir Chrome Web Store URL'si veya 32 karakterli Eklenti ID'si girin.".to_string())?;

    let (os_param, os_arch_param) = if cfg!(target_os = "windows") {
        ("win", "x86_64")
    } else if cfg!(target_os = "macos") {
        ("mac", "x86_64")
    } else {
        ("linux", "x86_64")
    };
    let url = format!(
        "https://clients2.google.com/service/update2/crx?response=redirect&os={os_param}&arch=x64&os_arch={os_arch_param}&nacl_arch=x86-64&prod=chromecrx&prodchannel=stable&prodversion=134.0.6998.205&acceptformat=crx3&x=id%3D{ext_id}%26uc"
    );
    let tmp_crx = extensions_root_dir().join(format!("{ext_id}.crx"));

    let status = Command::new("curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--max-filesize",
            "104857600",
            "-A",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.6998.205 Safari/537.36",
            "-o",
            &tmp_crx.to_string_lossy(),
            "--",
            &url,
        ])
        .status()
        .map_err(|e| format!("CRX indirilemedi (curl): {e}"))?;

    if !status.success() {
        let _ = fs::remove_file(&tmp_crx);
        return Err("Chrome Web Store üzerinden CRX paketi indirilemedi.".to_string());
    }

    let raw = fs::read(&tmp_crx).map_err(|e| format!("İndirilen CRX okunamadı: {e}"))?;
    let _ = fs::remove_file(&tmp_crx);

    let zip_bytes = verify_and_strip_crx(&raw, Some(&ext_id))?;
    let dest = extensions_root_dir().join(&ext_id);
    extract_zip_bytes(zip_bytes, &dest)?;
    read_extension_manifest(&ext_id, &dest)
}

pub fn list_installed_extensions() -> Vec<InstalledExtensionInfo> {
    let root = extensions_root_dir();
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() && p.join("manifest.json").exists() {
                let id = entry.file_name().to_string_lossy().to_string();
                if let Ok(info) = read_extension_manifest(&id, &p) {
                    out.push(info);
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn remove_extension(ext_id: &str) -> bool {
    if ext_id.contains("..") || ext_id.contains('/') || ext_id.contains('\\') {
        return false;
    }
    let dir = extensions_root_dir().join(ext_id);
    if dir.exists() {
        fs::remove_dir_all(dir).is_ok()
    } else {
        false
    }
}

fn load_extension_messages_json(ext_dir: &Path) -> String {
    for loc in ["tr", "en", "en_US"] {
        let p = ext_dir.join("_locales").join(loc).join("messages.json");
        if let Ok(text) = fs::read_to_string(p) {
            if serde_json::from_str::<Value>(&text).is_ok() {
                return text;
            }
        }
    }
    "{}".to_string()
}

fn load_extension_manifest_json(ext_dir: &Path, ext_id: &str) -> String {
    let p = ext_dir.join("manifest.json");
    if let Ok(text) = fs::read_to_string(p) {
        if serde_json::from_str::<Value>(&text).is_ok() {
            return text;
        }
    }
    serde_json::json!({ "name": ext_id, "version": "1.0.0", "manifest_version": 3 }).to_string()
}

/// Generates a rich `chrome.*` / `browser.*` WebExtension API shim (`runtime`, `tabs`,
/// `storage`, `i18n`, `permissions`, `commands`, `action`) for content scripts and popup UIs
/// (including Dark Reader's `chrome.runtime.connect` UI protocol).
pub fn chrome_extension_api_shim(ext_id: &str) -> String {
    let ext_dir = extensions_root_dir().join(ext_id);
    let id_json = serde_json::to_string(ext_id).unwrap_or_else(|_| "\"weasel-ext\"".to_string());
    let messages_json = load_extension_messages_json(&ext_dir);
    let manifest_json = load_extension_manifest_json(&ext_dir, ext_id);
    format!(
        r#"(function() {{
  window.chrome = window.chrome || {{}};
  const extId = {id_json};
  const prefix = 'weasel.ext.' + extId + '.';
  const i18nMessages = {messages_json};
  const manifestObj = {manifest_json};

  const makeEvent = () => {{
    const set = new Set();
    return {{
      addListener: (fn) => {{ if (typeof fn === 'function') set.add(fn); }},
      removeListener: (fn) => {{ set.delete(fn); }},
      hasListener: (fn) => set.has(fn),
      _emit: (...args) => {{ set.forEach((fn) => {{ try {{ fn(...args); }} catch (_) {{}} }}); }}
    }};
  }};

  const defaultDrState = () => {{
    let saved = null;
    try {{ saved = JSON.parse(localStorage.getItem(prefix + 'dr_state') || 'null'); }} catch (_) {{}}
    return Object.assign({{
      isEnabled: true,
      isReady: true,
      isAllowedFileSchemeAccess: true,
      settings: {{
        enabled: true,
        fetchNews: false,
        theme: {{
          mode: 1,
          brightness: 100,
          contrast: 100,
          grayscale: 0,
          sepia: 0,
          useFont: false,
          fontFamily: 'Open Sans',
          textStroke: 0,
          engine: 'dynamicTheme',
          stylesheet: '',
          darkSchemeBackgroundColor: '#181a1b',
          darkSchemeTextColor: '#e8e6e3',
          lightSchemeBackgroundColor: '#dcdad7',
          lightSchemeTextColor: '#181a1b',
          scrollbarColor: 'auto',
          selectionColor: 'auto',
          styleSystemControls: true,
          lightColorScheme: 'Default',
          darkColorScheme: 'Default',
          immediateModify: false
        }},
        presets: [],
        customThemes: [],
        siteList: [],
        siteListEnabled: [],
        enabledByDefault: true,
        enabledFor: [],
        disabledFor: [],
        applyToListedOnly: false,
        changeBrowserTheme: false,
        syncSettings: true,
        syncSitesFixes: false,
        automation: {{ enabled: false, mode: '', behavior: 'OnOff' }},
        time: {{ activation: '18:00', deactivation: '9:00' }},
        location: {{ latitude: null, longitude: null }},
        previewNewDesign: false,
        enableForPDF: true,
        enableForProtectedPages: false,
        enableContextMenus: false,
        detectDarkTheme: false
      }},
      activeTab: {{
        id: 1,
        url: 'https://weasel.browser',
        isProtected: false,
        isInDarkList: false,
        isInjected: true,
        isDarkThemeDetected: false
      }},
      fonts: ['Open Sans', 'Inter', 'Roboto', 'Segoe UI', 'Arial', 'Georgia'],
      news: [],
      shortcuts: {{}},
      uiHighlights: [],
      forcedScheme: null,
      colorScheme: {{ isDark: true }},
      devtools: {{ dynamicFixesText: '', filterFixesText: '', staticThemesText: '', hasCustomDynamicFixes: false, hasCustomFilterFixes: false, hasCustomStaticThemes: false }}
    }}, saved || {{}});
  }};

  let drState = defaultDrState();
  const persistDrState = () => {{
    try {{ localStorage.setItem(prefix + 'dr_state', JSON.stringify(drState)); }} catch (_) {{}}
  }};

  const onMessageEv = makeEvent();
  const onConnectEv = makeEvent();

  const emitDrChanges = () => {{
    setTimeout(() => onMessageEv._emit({{ type: 'bg-ui-changes', data: drState }}), 5);
  }};

  const handleExtMessage = (msg, sendBack) => {{
    if (!msg || typeof msg !== 'object') {{
      sendBack({{ data: drState }});
      return;
    }}
    const t = msg.type || '';
    if (t === 'ui-bg-get-data' || t === 'ui-get-data' || t === 'get-data') {{
      sendBack({{ id: msg.id, data: drState }});
    }} else if (t === 'ui-bg-get-devtools-data') {{
      sendBack({{ id: msg.id, data: drState.devtools }});
    }} else if (t === 'ui-bg-subscribe-to-changes') {{
      sendBack({{ id: msg.id, data: drState }});
      emitDrChanges();
    }} else if (t === 'ui-bg-change-settings' || t === 'ui-change-settings' || t === 'change-settings') {{
      drState.settings = Object.assign({{}}, drState.settings, msg.data || {{}});
      if (typeof drState.settings.enabled === 'boolean') drState.isEnabled = drState.settings.enabled;
      persistDrState();
      sendBack({{ id: msg.id, type: 'bg-ui-changes', data: drState }});
      emitDrChanges();
    }} else if (t === 'ui-bg-set-theme' || t === 'ui-set-theme' || t === 'set-theme') {{
      drState.settings.theme = Object.assign({{}}, drState.settings.theme, msg.data || {{}});
      persistDrState();
      sendBack({{ id: msg.id, type: 'bg-ui-changes', data: drState }});
      emitDrChanges();
    }} else if (t === 'ui-bg-toggle-active-tab' || t === 'ui-toggle-active-tab' || t === 'toggle-active-tab') {{
      drState.isEnabled = !drState.isEnabled;
      drState.settings.enabled = drState.isEnabled;
      persistDrState();
      sendBack({{ id: msg.id, type: 'bg-ui-changes', data: drState }});
      emitDrChanges();
    }} else {{
      sendBack({{ id: msg.id, data: drState }});
    }}
  }};

  window.chrome.runtime = Object.assign(window.chrome.runtime || {{}}, {{
    id: extId,
    lastError: null,
    getURL: (p) => '/ext/' + extId + '/' + String(p || '').replace(/^\.?\//, ''),
    getManifest: () => manifestObj,
    getPlatformInfo: (cb) => {{
      const info = {{ os: navigator.platform.toLowerCase().includes('win') ? 'win' : 'linux', arch: 'x86-64' }};
      if (typeof cb === 'function') cb(info);
      return Promise.resolve(info);
    }},
    connect: (connectInfo) => {{
      const portMsg = makeEvent();
      const portDisc = makeEvent();
      const port = {{
        name: (connectInfo && connectInfo.name) || 'weasel',
        onMessage: portMsg,
        onDisconnect: portDisc,
        disconnect: () => {{ portDisc._emit(port); }},
        postMessage: (msg) => {{
          setTimeout(() => handleExtMessage(msg, (reply) => portMsg._emit(reply)), 10);
        }}
      }};
      setTimeout(() => portMsg._emit({{ type: 'bg-ui-changes', data: drState }}), 20);
      return port;
    }},
    sendMessage: (msgOrId, maybeMsg, maybeCb) => {{
      let msg = msgOrId;
      let cb = typeof maybeMsg === 'function' ? maybeMsg : maybeCb;
      if (typeof msgOrId === 'string') msg = maybeMsg;
      return new Promise((resolve) => {{
        handleExtMessage(msg, (reply) => {{
          if (typeof cb === 'function') cb(reply);
          resolve(reply);
        }});
      }});
    }},
    onMessage: onMessageEv,
    onConnect: onConnectEv
  }});

  window.chrome.i18n = {{
    getUILanguage: () => (navigator.language || 'en').replace('_', '-'),
    getMessage: (key, subs) => {{
      const entry = i18nMessages && i18nMessages[key];
      let text = entry && typeof entry.message === 'string' ? entry.message : String(key || '');
      if (subs) {{
        const arr = Array.isArray(subs) ? subs : [subs];
        arr.forEach((v, idx) => {{ text = text.replace(new RegExp('\\$' + (idx + 1), 'g'), String(v)); }});
      }}
      return text;
    }}
  }};

  const makeArea = () => ({{
    get: (keys, cb) => {{
      const res = {{}};
      if (keys == null) {{
        for (let i = 0; i < localStorage.length; i++) {{
          const k = localStorage.key(i);
          if (k && k.startsWith(prefix)) {{
            try {{ res[k.slice(prefix.length)] = JSON.parse(localStorage.getItem(k)); }} catch (_) {{}}
          }}
        }}
      }} else {{
        const list = Array.isArray(keys) ? keys : (typeof keys === 'string' ? [keys] : Object.keys(keys || {{}}));
        for (const k of list) {{
          try {{
            const raw = localStorage.getItem(prefix + k);
            if (raw !== null) res[k] = JSON.parse(raw);
            else if (keys && typeof keys === 'object' && !Array.isArray(keys) && k in keys) res[k] = keys[k];
          }} catch (_) {{}}
        }}
      }}
      if (typeof cb === 'function') cb(res);
      return Promise.resolve(res);
    }},
    set: (items, cb) => {{
      for (const [k, v] of Object.entries(items || {{}})) {{
        try {{ localStorage.setItem(prefix + k, JSON.stringify(v)); }} catch (_) {{}}
      }}
      if (typeof cb === 'function') cb();
      return Promise.resolve();
    }},
    remove: (keys, cb) => {{
      const list = Array.isArray(keys) ? keys : [keys];
      for (const k of list) {{
        try {{ localStorage.removeItem(prefix + k); }} catch (_) {{}}
      }}
      if (typeof cb === 'function') cb();
      return Promise.resolve();
    }},
    clear: (cb) => {{
      if (typeof cb === 'function') cb();
      return Promise.resolve();
    }}
  }});

  window.chrome.storage = {{
    local: makeArea(),
    sync: makeArea(),
    managed: makeArea(),
    onChanged: makeEvent()
  }};

  window.chrome.tabs = window.chrome.tabs || {{
    query: (_q, cb) => {{
      const tabs = [{{ id: 1, active: true, currentWindow: true, url: 'https://weasel.browser', title: 'Weasel' }}];
      if (typeof cb === 'function') cb(tabs);
      return Promise.resolve(tabs);
    }},
    get: (id, cb) => {{
      const tab = {{ id: id || 1, active: true, url: 'https://weasel.browser', title: 'Weasel' }};
      if (typeof cb === 'function') cb(tab);
      return Promise.resolve(tab);
    }},
    create: (props, cb) => {{
      if (props && props.url) window.open(props.url, '_blank');
      const tab = {{ id: 2, url: (props && props.url) || '' }};
      if (typeof cb === 'function') cb(tab);
      return Promise.resolve(tab);
    }},
    sendMessage: (_tabId, _msg, cb) => {{
      if (typeof cb === 'function') cb({{}});
      return Promise.resolve({{}});
    }},
    onUpdated: makeEvent(),
    onActivated: makeEvent()
  }};

  window.chrome.permissions = window.chrome.permissions || {{
    contains: (_p, cb) => {{ if (typeof cb === 'function') cb(true); return Promise.resolve(true); }},
    request: (_p, cb) => {{ if (typeof cb === 'function') cb(true); return Promise.resolve(true); }},
    remove: (_p, cb) => {{ if (typeof cb === 'function') cb(true); return Promise.resolve(true); }},
    getAll: (cb) => {{ const r = {{ permissions: [], origins: ['<all_urls>'] }}; if (typeof cb === 'function') cb(r); return Promise.resolve(r); }}
  }};

  window.chrome.commands = window.chrome.commands || {{
    getAll: (cb) => {{ if (typeof cb === 'function') cb([]); return Promise.resolve([]); }}
  }};

  window.chrome.extension = window.chrome.extension || {{
    isAllowedFileSchemeAccess: (cb) => {{ if (typeof cb === 'function') cb(true); return Promise.resolve(true); }},
    getURL: window.chrome.runtime.getURL
  }};

  window.chrome.action = window.chrome.action || {{
    setIcon: () => Promise.resolve(),
    setBadgeText: () => Promise.resolve(),
    setBadgeBackgroundColor: () => Promise.resolve()
  }};
  window.chrome.browserAction = window.chrome.browserAction || window.chrome.action;
  window.browser = window.browser || window.chrome;
}})();"#
    )
}

fn url_matches_pattern(url: &str, pattern: &str) -> bool {
    let url_lower = url.to_lowercase();
    if !url_lower.starts_with("http://") && !url_lower.starts_with("https://") {
        return false;
    }
    if pattern == "<all_urls>" || pattern == "*://*/*" {
        return true;
    }
    if pattern == "https://*/*" {
        return url_lower.starts_with("https://");
    }
    if pattern == "http://*/*" {
        return url_lower.starts_with("http://");
    }
    if pattern.starts_with("https://") && !url_lower.starts_with("https://") {
        return false;
    }
    if pattern.starts_with("http://") && !url_lower.starts_with("http://") {
        return false;
    }
    let url_host = url_lower
        .split("://")
        .nth(1)
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    let clean = pattern
        .trim_start_matches("*://")
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let host_pat = clean.split('/').next().unwrap_or("").to_lowercase();
    if host_pat.is_empty() || url_host.is_empty() {
        return false;
    }
    if host_pat == "*" {
        return true;
    }
    if let Some(suffix) = host_pat.strip_prefix("*.") {
        url_host == suffix || url_host.ends_with(&format!(".{suffix}"))
    } else {
        url_host == host_pat
    }
}

/// Builds a combined JS + CSS injection payload for all installed extensions matching `url`.
pub fn build_content_scripts_bundle_for_url(url: &str) -> String {
    let mut bundle = String::new();
    for ext in list_installed_extensions() {
        let ext_dir = PathBuf::from(&ext.path);
        let Ok(canon_root) = fs::canonicalize(&ext_dir) else {
            continue;
        };
        for rule in &ext.content_scripts {
            if !rule.matches.iter().any(|m| url_matches_pattern(url, m)) {
                continue;
            }
            bundle.push_str(&chrome_extension_api_shim(&ext.id));
            bundle.push('\n');
            for css_rel in &rule.css {
                if Path::new(css_rel).is_absolute() {
                    continue;
                }
                if let Ok(canon_file) = fs::canonicalize(ext_dir.join(css_rel)) {
                    if canon_file.starts_with(&canon_root) {
                        if let Ok(css) = fs::read_to_string(&canon_file) {
                            let css_json = serde_json::to_string(&css).unwrap_or_default();
                            bundle.push_str(&format!(
                                "(function(){{const s=document.createElement('style');s.textContent={css_json};(document.head||document.documentElement).appendChild(s);}})();\n"
                            ));
                        }
                    }
                }
            }
            for js_rel in &rule.js {
                if Path::new(js_rel).is_absolute() {
                    continue;
                }
                if let Ok(canon_file) = fs::canonicalize(ext_dir.join(js_rel)) {
                    if canon_file.starts_with(&canon_root) {
                        if let Ok(js) = fs::read_to_string(&canon_file) {
                            bundle.push_str("try {\n");
                            bundle.push_str(&js);
                            bundle.push_str("\n} catch (_) {}\n");
                        }
                    }
                }
            }
        }
    }
    bundle
}

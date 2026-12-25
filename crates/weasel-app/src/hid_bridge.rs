//! Native OS HID I/O Bridge for WebHID (`navigator.hid`) in Weasel Browser
//!
//! Enables real mouse & keyboard web drivers (ATK Hub, VGN Hub, Wooting, Lamzu,
//! Keychron, VIA, QMK, etc.) inside CEF 144 Alloy mode by bridging WebHID calls
//! directly to Linux `/dev/hidraw*` (with report descriptor parsing + HIDIOCSFEATURE /
//! HIDIOCGFEATURE ioctls + background inputreport streaming).

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HidCollectionInfo {
    pub usage_page: u16,
    pub usage: u16,
    pub report_ids: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeHidDeviceInfo {
    pub id: String,
    pub dev_name: String,
    pub path: String,
    pub product_name: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub accessible: bool,
    pub collections: Vec<HidCollectionInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HidInputPacket {
    pub report_id: u8,
    pub data: Vec<u8>,
}

#[cfg(target_os = "linux")]
struct OpenHidDevice {
    fd: std::os::unix::io::RawFd,
    running: Arc<AtomicBool>,
    inbox: Arc<Mutex<VecDeque<HidInputPacket>>>,
    uses_report_ids: bool,
    reader: Option<std::thread::JoinHandle<()>>,
}

#[cfg(target_os = "linux")]
static OPEN_HID_DEVICES: OnceLock<Mutex<HashMap<String, OpenHidDevice>>> = OnceLock::new();

static APPROVED_HID_GRANTS: OnceLock<Mutex<HashMap<(String, String), String>>> = OnceLock::new();

const MAX_HID_REPORT_BYTES: usize = 4096;

fn approved_hid_grants() -> &'static Mutex<HashMap<(String, String), String>> {
    APPROVED_HID_GRANTS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn normalize_hid_origin(raw: &str) -> String {
    let trimmed = raw.trim().to_ascii_lowercase();
    if let Ok(parsed) = url::Url::parse(&trimmed) {
        if matches!(parsed.scheme(), "https" | "http") {
            if let Some(host) = parsed.host_str() {
                return match parsed.port() {
                    Some(p) => format!("{}://{}:{}", parsed.scheme(), host, p),
                    None => format!("{}://{}", parsed.scheme(), host),
                };
            }
        }
    }
    String::new()
}

pub fn normalize_hid_dev_name(device_id: &str) -> Result<String, String> {
    let dev_name = device_id.strip_prefix("hid:").unwrap_or(device_id).trim();
    let Some(num) = dev_name.strip_prefix("hidraw") else {
        return Err("Invalid HID device name (must be hidraw[0-9]+)".to_string());
    };
    if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit()) {
        return Err("Invalid HID device name (must be hidraw[0-9]+)".to_string());
    }
    Ok(dev_name.to_string())
}

fn generate_hid_grant_token() -> String {
    use ring::rand::{SecureRandom, SystemRandom};
    let rng = SystemRandom::new();
    let mut bytes = [0u8; 32];
    rng.fill(&mut bytes)
        .expect("OS CSPRNG unavailable for HID grant token");
    let mut hex = String::with_capacity(64);
    for b in bytes {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

pub fn approve_hid_device_for_origin(origin: &str, device_id: &str) -> Result<String, String> {
    let norm_origin = normalize_hid_origin(origin);
    if norm_origin.is_empty() {
        return Err("Invalid WebHID origin".to_string());
    }
    let dev_name = normalize_hid_dev_name(device_id)?;
    let token = generate_hid_grant_token();
    let mut map = approved_hid_grants()
        .lock()
        .map_err(|_| "HID grant lock poisoned".to_string())?;
    map.insert((norm_origin, dev_name), token.clone());
    Ok(token)
}

pub fn revoke_hid_device_for_origin(origin: &str, device_id: &str) {
    let norm_origin = normalize_hid_origin(origin);
    if let Ok(dev_name) = normalize_hid_dev_name(device_id) {
        if let Ok(mut map) = approved_hid_grants().lock() {
            map.remove(&(norm_origin, dev_name));
        }
    }
}

pub fn verify_hid_grant(origin: &str, device_id: &str, token: &str) -> Result<String, String> {
    let norm_origin = normalize_hid_origin(origin);
    if norm_origin.is_empty() || token.is_empty() {
        return Err("Forbidden: missing WebHID origin or grant token".to_string());
    }
    let dev_name = normalize_hid_dev_name(device_id)?;
    let map = approved_hid_grants()
        .lock()
        .map_err(|_| "HID grant lock poisoned".to_string())?;
    let Some(expected) = map.get(&(norm_origin, dev_name.clone())) else {
        return Err("HID device not approved for this origin".to_string());
    };
    if !constant_time_eq(expected.as_bytes(), token.as_bytes()) {
        return Err("Forbidden: invalid WebHID grant token".to_string());
    }
    Ok(dev_name)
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

pub fn is_hid_device_approved(device_id: &str) -> bool {
    let Ok(dev_name) = normalize_hid_dev_name(device_id) else {
        return false;
    };
    approved_hid_grants()
        .lock()
        .map(|m| m.keys().any(|(_, d)| d == &dev_name))
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn open_hid_map() -> &'static Mutex<HashMap<String, OpenHidDevice>> {
    OPEN_HID_DEVICES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Parses top-level Usage Page, Usage, and Report IDs from a raw USB HID report descriptor.
#[cfg(target_os = "linux")]
fn parse_hid_report_descriptor(desc: &[u8]) -> Vec<HidCollectionInfo> {
    let mut collections = Vec::new();
    let mut current_usage_page: u16 = 0;
    let mut current_usage: u16 = 0;
    let mut report_ids: Vec<u8> = Vec::new();
    let mut depth: i32 = 0;

    let mut i = 0;
    while i < desc.len() {
        let prefix = desc[i];
        i += 1;
        if prefix == 0xFE {
            // Long item
            if i + 1 < desc.len() {
                let len = desc[i] as usize;
                i = (i + 2 + len).min(desc.len());
            } else {
                break;
            }
            continue;
        }
        let size_code = prefix & 0x03;
        let data_len = match size_code {
            0 => 0,
            1 => 1,
            2 => 2,
            3 => 4,
            _ => 0,
        };
        if i + data_len > desc.len() {
            break;
        }
        let mut val: u32 = 0;
        for b in 0..data_len {
            val |= (desc[i + b] as u32) << (8 * b);
        }
        i += data_len;

        let item_type = (prefix >> 2) & 0x03;
        let item_tag = (prefix >> 4) & 0x0F;

        match (item_type, item_tag) {
            // Global: Usage Page (0x00)
            (1, 0) => {
                current_usage_page = val as u16;
            }
            // Global: Report ID (0x08)
            (1, 8) => {
                let rid = val as u8;
                if rid > 0 && !report_ids.contains(&rid) {
                    report_ids.push(rid);
                }
            }
            // Local: Usage (0x00)
            (2, 0) => {
                if depth == 0 {
                    current_usage = val as u16;
                }
            }
            // Main: Collection (0x0A)
            (0, 10) => {
                if depth == 0 {
                    collections.push(HidCollectionInfo {
                        usage_page: current_usage_page,
                        usage: current_usage,
                        report_ids: Vec::new(),
                    });
                }
                depth += 1;
            }
            // Main: End Collection (0x0C)
            (0, 12) => {
                depth = (depth - 1).max(0);
                if depth == 0 {
                    if let Some(last) = collections.last_mut() {
                        last.report_ids = report_ids.clone();
                    }
                    report_ids.clear();
                }
            }
            _ => {}
        }
    }

    if collections.is_empty() {
        collections.push(HidCollectionInfo {
            usage_page: if current_usage_page != 0 {
                current_usage_page
            } else {
                0xFF00
            },
            usage: if current_usage != 0 {
                current_usage
            } else {
                0x0001
            },
            report_ids,
        });
    }
    collections
}

/// W3C WebHID / Chromium protected usage-page blocklist.
/// Blocks FIDO/WebAuthn security keys and standard keyboard/mouse/pointer interfaces
/// so web pages cannot perform keylogging or hijack hardware authenticators.
pub fn is_protected_hid_collection(usage_page: u16, usage: u16) -> bool {
    match usage_page {
        // FIDO Alliance (U2F / FIDO2 / CTAP)
        0xF1D0 => true,
        // Keyboard / Keypad page
        0x0007 => true,
        // Generic Desktop: Pointer (0x01), Mouse (0x02), Keyboard (0x06), Keypad (0x07), System Control (0x80)
        0x0001 if matches!(usage, 0x0001 | 0x0002 | 0x0006 | 0x0007 | 0x0080) => true,
        _ => false,
    }
}

/// Returns true if a HID device should be blocked from WebHID access:
/// - Any device exposing a FIDO/WebAuthn collection (`0xF1D0`) is always blocked.
/// - Any device whose collections are ALL protected (e.g. standard keyboard/mouse hidraw node)
///   is blocked, while vendor-defined configuration interfaces (`0xFF00..=0xFFFF`) remain usable.
pub fn is_protected_hid_device(collections: &[HidCollectionInfo]) -> bool {
    if collections.is_empty() {
        return true;
    }
    if collections.iter().any(|c| c.usage_page == 0xF1D0) {
        return true;
    }
    collections
        .iter()
        .all(|c| is_protected_hid_collection(c.usage_page, c.usage))
}

pub fn list_hid_devices() -> Vec<NativeHidDeviceInfo> {
    let mut out = Vec::new();
    #[cfg(target_os = "linux")]
    {
        use std::fs;
        if let Ok(entries) = fs::read_dir("/sys/class/hidraw") {
            let mut items: Vec<_> = entries.flatten().collect();
            items.sort_by_key(|e| e.file_name());
            for entry in items {
                let dev_name = entry.file_name().to_string_lossy().to_string();
                let uevent_path = entry.path().join("device").join("uevent");
                let Ok(raw) = fs::read_to_string(&uevent_path) else {
                    continue;
                };
                let mut product_name = format!("HID Device ({dev_name})");
                let mut vendor_id: u16 = 0;
                let mut product_id: u16 = 0;
                for line in raw.lines() {
                    if let Some(val) = line.strip_prefix("HID_NAME=") {
                        let t = val.trim();
                        if !t.is_empty() {
                            product_name = t.to_string();
                        }
                    } else if let Some(val) = line.strip_prefix("HID_ID=") {
                        let parts: Vec<&str> = val.split(':').collect();
                        if parts.len() == 3 {
                            vendor_id = u16::from_str_radix(parts[1].trim(), 16).unwrap_or(0);
                            product_id = u16::from_str_radix(parts[2].trim(), 16).unwrap_or(0);
                        }
                    }
                }
                let rdesc_path = entry.path().join("device").join("report_descriptor");
                let collections = fs::read(&rdesc_path)
                    .map(|bytes| parse_hid_report_descriptor(&bytes))
                    .unwrap_or_else(|_| {
                        vec![HidCollectionInfo {
                            usage_page: 0xFF00,
                            usage: 1,
                            report_ids: Vec::new(),
                        }]
                    });
                if is_protected_hid_device(&collections) {
                    continue;
                }
                let dev_path = format!("/dev/{dev_name}");
                let accessible = fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(&dev_path)
                    .is_ok();
                out.push(NativeHidDeviceInfo {
                    id: format!("hid:{dev_name}"),
                    dev_name,
                    path: dev_path,
                    product_name,
                    vendor_id,
                    product_id,
                    accessible,
                    collections,
                });
            }
        }
    }
    out
}

#[cfg(target_os = "linux")]
extern "C" {
    fn open(
        pathname: *const std::os::raw::c_char,
        flags: std::os::raw::c_int,
        ...
    ) -> std::os::raw::c_int;
    fn close(fd: std::os::raw::c_int) -> std::os::raw::c_int;
    fn read(
        fd: std::os::raw::c_int,
        buf: *mut std::os::raw::c_void,
        count: usize,
    ) -> isize;
    fn write(
        fd: std::os::raw::c_int,
        buf: *const std::os::raw::c_void,
        count: usize,
    ) -> isize;
    fn ioctl(
        fd: std::os::raw::c_int,
        request: std::os::raw::c_ulong,
        ...
    ) -> std::os::raw::c_int;
}

#[cfg(target_os = "linux")]
const O_RDWR: std::os::raw::c_int = 2;
#[cfg(target_os = "linux")]
const O_NONBLOCK: std::os::raw::c_int = 0o4000;

#[cfg(target_os = "linux")]
fn hid_ioc_sfeature(len: usize) -> std::os::raw::c_ulong {
    // _IOWR('H', 0x06, len)
    (3u64 << 30) | ((len as u64 & 0x3FFF) << 16) | ((b'H' as u64) << 8) | 0x06
}

#[cfg(target_os = "linux")]
fn hid_ioc_gfeature(len: usize) -> std::os::raw::c_ulong {
    // _IOWR('H', 0x07, len)
    (3u64 << 30) | ((len as u64 & 0x3FFF) << 16) | ((b'H' as u64) << 8) | 0x07
}

pub fn open_device(device_id: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let dev_name = normalize_hid_dev_name(device_id)?;
        if !is_hid_device_approved(&dev_name) {
            return Err("HID device not approved by user".to_string());
        }
        let mut map = open_hid_map()
            .lock()
            .map_err(|_| "HID lock poisoned".to_string())?;
        if map.contains_key(&dev_name) {
            return Ok(());
        }

        let dev_info = list_hid_devices()
            .into_iter()
            .find(|d| d.dev_name == dev_name)
            .ok_or_else(|| "HID device not found or blocked by WebHID security policy".to_string())?;
        let uses_report_ids = dev_info
            .collections
            .iter()
            .any(|c| !c.report_ids.is_empty());

        let path = format!("/dev/{dev_name}");
        let c_path = std::ffi::CString::new(path.clone()).map_err(|e| e.to_string())?;
        let fd = unsafe { open(c_path.as_ptr(), O_RDWR | O_NONBLOCK) };
        if fd < 0 {
            return Err(format!(
                "Cannot open {path} (udev permission required). Configure a udev rule with TAG+=\"uaccess\" for your device."
            ));
        }

        let running = Arc::new(AtomicBool::new(true));
        let inbox = Arc::new(Mutex::new(VecDeque::new()));
        let r_flag = running.clone();
        let r_inbox = inbox.clone();

        let reader = std::thread::spawn(move || {
            let mut buf = [0u8; 256];
            while r_flag.load(Ordering::Relaxed) {
                let n = unsafe { read(fd, buf.as_mut_ptr() as *mut _, buf.len()) };
                if n > 0 {
                    let slice = &buf[..n as usize];
                    let (report_id, payload) = if uses_report_ids && !slice.is_empty() {
                        (slice[0], slice[1..].to_vec())
                    } else {
                        (0u8, slice.to_vec())
                    };
                    if let Ok(mut q) = r_inbox.lock() {
                        if q.len() > 256 {
                            q.pop_front();
                        }
                        q.push_back(HidInputPacket {
                            report_id,
                            data: payload,
                        });
                    }
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(8));
                }
            }
        });

        map.insert(
            dev_name,
            OpenHidDevice {
                fd,
                running,
                inbox,
                uses_report_ids,
                reader: Some(reader),
            },
        );
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = device_id;
        Err("Native hidraw bridge is currently Linux-only".to_string())
    }
}

pub fn close_device(device_id: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let dev_name = normalize_hid_dev_name(device_id)?;
        let removed = {
            let mut map = open_hid_map()
                .lock()
                .map_err(|_| "HID lock poisoned".to_string())?;
            map.remove(&dev_name)
        };
        if let Some(mut dev) = removed {
            dev.running.store(false, Ordering::Relaxed);
            if let Some(handle) = dev.reader.take() {
                let _ = handle.join();
            }
            unsafe {
                close(dev.fd);
            }
        }
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = device_id;
        Ok(())
    }
}

pub fn send_report(device_id: &str, report_id: u8, data: &[u8]) -> Result<(), String> {
    if data.len() > MAX_HID_REPORT_BYTES {
        return Err("HID report payload exceeds maximum allowed size".to_string());
    }
    #[cfg(target_os = "linux")]
    {
        let dev_name = normalize_hid_dev_name(device_id)?;
        let map = open_hid_map()
            .lock()
            .map_err(|_| "HID lock poisoned".to_string())?;
        let dev = map
            .get(&dev_name)
            .ok_or_else(|| "HID device is not open".to_string())?;
        let mut buf = Vec::with_capacity(data.len() + 1);
        buf.push(report_id);
        buf.extend_from_slice(data);
        let written = unsafe { write(dev.fd, buf.as_ptr() as *const _, buf.len()) };
        if written < 0 {
            return Err("HID sendReport write failed".to_string());
        }
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (device_id, report_id, data);
        Err("Unsupported platform".to_string())
    }
}

pub fn send_feature_report(device_id: &str, report_id: u8, data: &[u8]) -> Result<(), String> {
    if data.len() > MAX_HID_REPORT_BYTES {
        return Err("HID feature report payload exceeds maximum allowed size".to_string());
    }
    #[cfg(target_os = "linux")]
    {
        let dev_name = normalize_hid_dev_name(device_id)?;
        let map = open_hid_map()
            .lock()
            .map_err(|_| "HID lock poisoned".to_string())?;
        let dev = map
            .get(&dev_name)
            .ok_or_else(|| "HID device is not open".to_string())?;
        let mut buf = Vec::with_capacity(data.len() + 1);
        buf.push(report_id);
        buf.extend_from_slice(data);
        let req = hid_ioc_sfeature(buf.len());
        let rc = unsafe { ioctl(dev.fd, req, buf.as_mut_ptr()) };
        if rc < 0 {
            return Err("HID sendFeatureReport ioctl failed".to_string());
        }
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (device_id, report_id, data);
        Err("Unsupported platform".to_string())
    }
}

pub fn receive_feature_report(device_id: &str, report_id: u8) -> Result<Vec<u8>, String> {
    #[cfg(target_os = "linux")]
    {
        let dev_name = normalize_hid_dev_name(device_id)?;
        let map = open_hid_map()
            .lock()
            .map_err(|_| "HID lock poisoned".to_string())?;
        let dev = map
            .get(&dev_name)
            .ok_or_else(|| "HID device is not open".to_string())?;
        let mut buf = [0u8; 65];
        buf[0] = report_id;
        let req = hid_ioc_gfeature(buf.len());
        let rc = unsafe { ioctl(dev.fd, req, buf.as_mut_ptr()) };
        if rc < 0 {
            return Err("HID receiveFeatureReport ioctl failed".to_string());
        }
        let len = (rc as usize).min(buf.len());
        if dev.uses_report_ids && len > 0 {
            Ok(buf[1..len].to_vec())
        } else {
            Ok(buf[..len].to_vec())
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (device_id, report_id);
        Err("Unsupported platform".to_string())
    }
}

pub fn poll_input_reports(device_id: &str) -> Vec<HidInputPacket> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(dev_name) = normalize_hid_dev_name(device_id) {
            if let Ok(map) = open_hid_map().lock() {
                if let Some(dev) = map.get(&dev_name) {
                    if let Ok(mut q) = dev.inbox.lock() {
                        return q.drain(..).collect();
                    }
                }
            }
        }
    }
    let _ = device_id;
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webhid_blocklist_blocks_fido_keyboards_and_mice_but_allows_vendor_interfaces() {
        let keyboard = vec![HidCollectionInfo {
            usage_page: 0x0001,
            usage: 0x0006,
            report_ids: vec![],
        }];
        let mouse = vec![HidCollectionInfo {
            usage_page: 0x0001,
            usage: 0x0002,
            report_ids: vec![],
        }];
        let fido_composite = vec![
            HidCollectionInfo { usage_page: 0xF1D0, usage: 0x0001, report_ids: vec![] },
            HidCollectionInfo { usage_page: 0xFF00, usage: 0x0001, report_ids: vec![] },
        ];
        let vendor_driver = vec![HidCollectionInfo {
            usage_page: 0xFF00,
            usage: 0x0001,
            report_ids: vec![1],
        }];

        assert!(is_protected_hid_device(&keyboard));
        assert!(is_protected_hid_device(&mouse));
        assert!(is_protected_hid_device(&fido_composite));
        assert!(!is_protected_hid_device(&vendor_driver));
    }
}

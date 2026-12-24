//! Persistent window geometry & maximized state for Weasel Browser.
//!
//! Behavior:
//! - First launch (no `window_state.json` yet): opens maximized (`maximized: true`)
//!   with a clean centered restore size (~85% of the primary display work area).
//! - Subsequent launches: restores the exact last size, position (on X11/Windows),
//!   and maximized state the user left the browser in, safely clamped to active displays.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use weasel_storage::resolve_user_data_dir;

pub const MIN_WINDOW_WIDTH: i32 = 640;
pub const MIN_WINDOW_HEIGHT: i32 = 480;
pub const MAX_WINDOW_DIMENSION: i32 = 16_384;
pub const DEFAULT_FALLBACK_WIDTH: i32 = 1360;
pub const DEFAULT_FALLBACK_HEIGHT: i32 = 860;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl DisplayRect {
    pub fn is_valid(self) -> bool {
        self.width >= MIN_WINDOW_WIDTH
            && self.height >= MIN_WINDOW_HEIGHT
            && self.width <= MAX_WINDOW_DIMENSION
            && self.height <= MAX_WINDOW_DIMENSION
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowState {
    /// Normal (unmaximized) window X coordinate in DIP screen coordinates.
    pub x: Option<i32>,
    /// Normal (unmaximized) window Y coordinate in DIP screen coordinates.
    pub y: Option<i32>,
    /// Normal (unmaximized) window width in DIP.
    pub width: i32,
    /// Normal (unmaximized) window height in DIP.
    pub height: i32,
    /// Whether the window was left maximized (defaults to `true` on first launch).
    pub maximized: bool,
}

impl WindowState {
    /// Location of the persisted window state file inside the user data directory.
    pub fn state_file_path() -> PathBuf {
        resolve_user_data_dir().join("window_state.json")
    }

    /// Default state for the very first launch: opens maximized, with a sensible
    /// centered restore geometry if the user later clicks Unmaximize / Restore.
    pub fn first_launch(primary_work_area: Option<DisplayRect>) -> Self {
        if let Some(wa) = primary_work_area.filter(|r| r.is_valid()) {
            let width = ((wa.width as f64 * 0.85).round() as i32)
                .clamp(900, 1440)
                .min(wa.width)
                .max(MIN_WINDOW_WIDTH);
            let height = ((wa.height as f64 * 0.85).round() as i32)
                .clamp(600, 920)
                .min(wa.height)
                .max(MIN_WINDOW_HEIGHT);
            let x = wa.x + (wa.width - width) / 2;
            let y = wa.y + (wa.height - height) / 2;
            Self {
                x: Some(x),
                y: Some(y),
                width,
                height,
                maximized: true,
            }
        } else {
            Self {
                x: None,
                y: None,
                width: DEFAULT_FALLBACK_WIDTH,
                height: DEFAULT_FALLBACK_HEIGHT,
                maximized: true,
            }
        }
    }

    /// Loads saved window state from disk, or returns the first-launch maximized state.
    /// Returns `(state, is_first_launch)`.
    pub fn load_or_first_launch(primary_work_area: Option<DisplayRect>) -> (Self, bool) {
        Self::load_or_first_launch_from(&Self::state_file_path(), primary_work_area)
    }

    pub fn load_or_first_launch_from(
        path: &Path,
        primary_work_area: Option<DisplayRect>,
    ) -> (Self, bool) {
        if let Some(loaded) = Self::load_from_path(path) {
            (loaded, false)
        } else {
            (Self::first_launch(primary_work_area), true)
        }
    }

    pub fn load_from_path(path: &Path) -> Option<Self> {
        let raw = std::fs::read_to_string(path).ok()?;
        let parsed: Self = serde_json::from_str(&raw).ok()?;
        if parsed.width < MIN_WINDOW_WIDTH
            || parsed.height < MIN_WINDOW_HEIGHT
            || parsed.width > MAX_WINDOW_DIMENSION
            || parsed.height > MAX_WINDOW_DIMENSION
        {
            return None;
        }
        Some(parsed)
    }

    /// Validates and clamps the saved window bounds against the active display work area
    /// so disconnecting a secondary monitor never leaves the browser off-screen.
    pub fn clamp_to_work_area(&self, work_area: Option<DisplayRect>) -> Self {
        let mut width = self.width.clamp(MIN_WINDOW_WIDTH, MAX_WINDOW_DIMENSION);
        let mut height = self.height.clamp(MIN_WINDOW_HEIGHT, MAX_WINDOW_DIMENSION);

        let Some(wa) = work_area.filter(|r| r.is_valid()) else {
            return Self {
                x: self.x,
                y: self.y,
                width,
                height,
                maximized: self.maximized,
            };
        };

        width = width.min(wa.width).max(MIN_WINDOW_WIDTH.min(wa.width));
        height = height.min(wa.height).max(MIN_WINDOW_HEIGHT.min(wa.height));

        let (x, y) = match (self.x, self.y) {
            (Some(sx), Some(sy)) => {
                // Reject minimized/offscreen sentinel coordinates (e.g. -32000 on Windows).
                let overlap_x = (sx + width).min(wa.x + wa.width) - sx.max(wa.x);
                let overlap_y = (sy + height).min(wa.y + wa.height) - sy.max(wa.y);
                let min_vis_w = 120.min(width);
                let min_vis_h = 80.min(height);
                let titlebar_reachable = sy >= wa.y - 16 && sy <= wa.y + wa.height - 48;

                if overlap_x >= min_vis_w && overlap_y >= min_vis_h && titlebar_reachable {
                    (Some(sx), Some(sy))
                } else if overlap_x <= 0 || overlap_y <= 0 {
                    // Completely off-screen (e.g., monitor unplugged): center on active display.
                    (
                        Some(wa.x + (wa.width - width) / 2),
                        Some(wa.y + (wa.height - height) / 2),
                    )
                } else {
                    // Partially off-screen: pull back into the work area.
                    let max_x = wa.x + (wa.width - width).max(0);
                    let max_y = wa.y + (wa.height - height).max(0);
                    (Some(sx.clamp(wa.x, max_x)), Some(sy.clamp(wa.y, max_y)))
                }
            }
            _ => (
                Some(wa.x + (wa.width - width) / 2),
                Some(wa.y + (wa.height - height) / 2),
            ),
        };

        Self {
            x,
            y,
            width,
            height,
            maximized: self.maximized,
        }
    }

    /// Updates state from live window metrics.
    ///
    /// - Minimized and fullscreen states are ignored so transient geometry never
    ///   corrupts the user's normal bounds or maximized preference.
    /// - When maximized, only `maximized = true` is updated so the previous normal
    ///   unmaximized bounds are preserved for Restore.
    /// - Returns `true` if any field changed.
    pub fn update_from_window(
        &mut self,
        bounds: DisplayRect,
        is_maximized: bool,
        is_minimized: bool,
        is_fullscreen: bool,
        ignore_zero_origin: bool,
    ) -> bool {
        if is_minimized || is_fullscreen {
            return false;
        }

        let prev = self.clone();

        if is_maximized {
            self.maximized = true;
            return *self != prev;
        }

        self.maximized = false;

        // Ignore invalid/transient bounds or Windows minimized sentinel coords.
        if bounds.is_valid() && bounds.x > -16_000 && bounds.y > -16_000 {
            self.width = bounds.width;
            self.height = bounds.height;
            if !(ignore_zero_origin && bounds.x == 0 && bounds.y == 0) {
                self.x = Some(bounds.x);
                self.y = Some(bounds.y);
            }
        }

        *self != prev
    }

    /// Atomically persists the window state to `window_state.json`.
    pub fn save_atomic(&self) -> Result<(), String> {
        self.save_to_path(&Self::state_file_path())
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create window state dir: {e}"))?;
        }
        let payload = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize window state: {e}"))?;
        let tmp_name = format!(
            ".{}.tmp.{}",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("window_state.json"),
            std::process::id()
        );
        let tmp_path = path.with_file_name(tmp_name);
        std::fs::write(&tmp_path, payload.as_bytes())
            .map_err(|e| format!("Failed to write temp window state: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o600));
        }
        if let Err(rename_err) = std::fs::rename(&tmp_path, path) {
            let _ = std::fs::remove_file(&tmp_path);
            std::fs::write(path, payload.as_bytes()).map_err(|write_err| {
                format!("Failed to save window state (rename: {rename_err}, write: {write_err})")
            })?;
        }
        Ok(())
    }

    /// Applies a slight cascade offset for secondary normal windows so multiple
    /// windows opened simultaneously don't stack invisibly pixel-for-pixel on top of one another.
    pub fn with_cascade_offset(&self, slot: u32, work_area: Option<DisplayRect>) -> Self {
        if slot <= 1 || self.maximized {
            return self.clone();
        }
        let step = ((slot - 1) % 8) as i32 * 28;
        let mut next = self.clone();
        if let (Some(x), Some(y)) = (next.x, next.y) {
            next.x = Some(x + step);
            next.y = Some(y + step);
        }
        next.clamp_to_work_area(work_area)
    }
}

/// Kernel-managed advisory file lock for a CEF profile directory.
/// Automatically released by the OS when dropped or if the process crashes/is killed.
pub struct InstanceProfileLock {
    _file: std::fs::File,
}

impl InstanceProfileLock {
    pub fn try_acquire(profile_dir: &Path) -> Option<Self> {
        std::fs::create_dir_all(profile_dir).ok()?;
        let lock_path = profile_dir.join(".weasel_instance.lock");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            use std::os::unix::io::AsRawFd;
            extern "C" {
                fn flock(
                    fd: std::os::raw::c_int,
                    operation: std::os::raw::c_int,
                ) -> std::os::raw::c_int;
            }
            const LOCK_EX: std::os::raw::c_int = 2;
            const LOCK_NB: std::os::raw::c_int = 4;

            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(&lock_path)
                .ok()?;
            let _ = std::fs::set_permissions(&lock_path, std::fs::Permissions::from_mode(0o600));
            let rc = unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) };
            if rc == 0 {
                Some(Self { _file: file })
            } else {
                None
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .share_mode(0)
                .open(&lock_path)
                .ok()?;
            Some(Self { _file: file })
        }
        #[cfg(not(any(unix, windows)))]
        {
            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .open(&lock_path)
                .ok()?;
            Some(Self { _file: file })
        }
    }
}

pub enum ProfileAcquisition {
    /// Primary instance using the main `CefProfile`.
    Primary {
        dir: PathBuf,
        _lock: InstanceProfileLock,
    },
    /// Additional simultaneous window using a dedicated profile slot (`CefProfiles/window-N`)
    /// so unlimited Weasel Browser windows can run side-by-side without CEF SingletonLock conflicts.
    Secondary {
        slot: u32,
        dir: PathBuf,
        _lock: InstanceProfileLock,
    },
    /// Primary instance is already running and an external URL/file was passed without `--new-window`:
    /// let CEF forward the URL to the running primary window via `on_already_running_app_relaunch`.
    ForwardToPrimary { dir: PathBuf },
}

/// Acquires a CEF profile slot for this process:
/// - First normal launch acquires `CefProfile` (`Primary`).
/// - Subsequent launches with an external URL/file and without `--new-window` forward to `Primary`.
/// - Any launch with `--new-window` OR with no URL/file (e.g., opening a 2nd, 3rd, 4th... window
///   from the launcher/dock or pressing Ctrl+N for split-screen) automatically acquires the next
///   available secondary slot (`CefProfiles/window-2`, `window-3`, ...).
pub fn acquire_cef_profile_slot(
    user_data_dir: &Path,
    force_new_window: bool,
    has_cli_url: bool,
) -> ProfileAcquisition {
    let primary_dir = user_data_dir.join("CefProfile");
    if let Some(lock) = InstanceProfileLock::try_acquire(&primary_dir) {
        return ProfileAcquisition::Primary {
            dir: primary_dir,
            _lock: lock,
        };
    }

    if !force_new_window && has_cli_url {
        return ProfileAcquisition::ForwardToPrimary { dir: primary_dir };
    }

    let profiles_root = user_data_dir.join("CefProfiles");
    for slot in 2..=u32::MAX {
        let candidate = profiles_root.join(format!("window-{slot}"));
        if let Some(lock) = InstanceProfileLock::try_acquire(&candidate) {
            return ProfileAcquisition::Secondary {
                slot,
                dir: candidate,
                _lock: lock,
            };
        }
    }

    let fallback = std::env::temp_dir().join(format!("weasel-window-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&fallback);
    if let Some(lock) = InstanceProfileLock::try_acquire(&fallback) {
        return ProfileAcquisition::Secondary {
            slot: 1025,
            dir: fallback,
            _lock: lock,
        };
    }
    ProfileAcquisition::ForwardToPrimary { dir: primary_dir }
}

/// Returns `true` when running under a Linux Wayland session where top-level windows
/// do not receive global screen `(x, y)` coordinates (compositor reports `0, 0`).
pub fn is_wayland_session() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var("XDG_SESSION_TYPE")
                .map(|v| v.eq_ignore_ascii_case("wayland"))
                .unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_state_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "weasel-window-state-test-{}-{}",
            std::process::id(),
            name
        ));
        let _ = std::fs::create_dir_all(&dir);
        dir.join("window_state.json")
    }

    #[test]
    fn first_launch_opens_maximized_with_centered_restore_bounds() {
        let path = temp_state_path("first_launch");
        let _ = std::fs::remove_file(&path);
        let wa = DisplayRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let (ws, is_first) = WindowState::load_or_first_launch_from(&path, Some(wa));
        assert!(is_first);
        assert!(ws.maximized);
        assert!(ws.width >= 900 && ws.width <= 1440);
        assert!(ws.height >= 600 && ws.height <= 920);
        assert_eq!(ws.x, Some((1920 - ws.width) / 2));
        assert_eq!(ws.y, Some((1040 - ws.height) / 2));
    }

    #[test]
    fn roundtrip_save_and_restore_custom_size() {
        let path = temp_state_path("roundtrip");
        let _ = std::fs::remove_file(&path);
        let saved = WindowState {
            x: Some(180),
            y: Some(95),
            width: 1120,
            height: 740,
            maximized: false,
        };
        saved.save_to_path(&path).expect("save should succeed");

        let wa = DisplayRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let (loaded, is_first) = WindowState::load_or_first_launch_from(&path, Some(wa));
        assert!(!is_first);
        assert_eq!(loaded, saved);
        assert_eq!(loaded.clamp_to_work_area(Some(wa)), saved);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn maximizing_preserves_last_normal_bounds() {
        let mut ws = WindowState {
            x: Some(200),
            y: Some(120),
            width: 1100,
            height: 700,
            maximized: false,
        };
        let changed = ws.update_from_window(
            DisplayRect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1040,
            },
            true,
            false,
            false,
            false,
        );
        assert!(changed);
        assert!(ws.maximized);
        assert_eq!(ws.width, 1100);
        assert_eq!(ws.height, 700);
        assert_eq!(ws.x, Some(200));
        assert_eq!(ws.y, Some(120));
    }

    #[test]
    fn minimized_and_fullscreen_do_not_corrupt_saved_state() {
        let mut ws = WindowState {
            x: Some(150),
            y: Some(80),
            width: 1200,
            height: 800,
            maximized: false,
        };
        assert!(!ws.update_from_window(
            DisplayRect {
                x: -32000,
                y: -32000,
                width: 160,
                height: 28,
            },
            false,
            true,
            false,
            false,
        ));
        assert!(!ws.update_from_window(
            DisplayRect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            false,
            false,
            true,
            false,
        ));
        assert_eq!(ws.width, 1200);
        assert_eq!(ws.height, 800);
        assert_eq!(ws.x, Some(150));
        assert_eq!(ws.y, Some(80));
        assert!(!ws.maximized);
    }

    #[test]
    fn unplugged_monitor_recenters_on_primary_display() {
        let saved = WindowState {
            x: Some(2500),
            y: Some(200),
            width: 1280,
            height: 800,
            maximized: false,
        };
        let primary = DisplayRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let clamped = saved.clamp_to_work_area(Some(primary));
        assert_eq!(clamped.width, 1280);
        assert_eq!(clamped.height, 800);
        assert_eq!(clamped.x, Some((1920 - 1280) / 2));
        assert_eq!(clamped.y, Some((1040 - 800) / 2));
    }

    #[test]
    fn wayland_zero_origin_does_not_overwrite_saved_position() {
        let mut ws = WindowState {
            x: Some(240),
            y: Some(100),
            width: 1200,
            height: 780,
            maximized: false,
        };
        let changed = ws.update_from_window(
            DisplayRect {
                x: 0,
                y: 0,
                width: 1050,
                height: 700,
            },
            false,
            false,
            false,
            true,
        );
        assert!(changed);
        assert_eq!(ws.width, 1050);
        assert_eq!(ws.height, 700);
        assert_eq!(ws.x, Some(240));
        assert_eq!(ws.y, Some(100));
    }

    #[test]
    fn corrupt_json_falls_back_to_first_launch_maximized() {
        let path = temp_state_path("corrupt");
        std::fs::write(&path, "{not-valid-json").unwrap();
        let (ws, is_first) = WindowState::load_or_first_launch_from(&path, None);
        assert!(is_first);
        assert!(ws.maximized);
        assert_eq!(ws.width, DEFAULT_FALLBACK_WIDTH);
        assert_eq!(ws.height, DEFAULT_FALLBACK_HEIGHT);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn unlimited_simultaneous_windows_acquire_distinct_slots_and_reuse_freed_slots() {
        let root = std::env::temp_dir().join(format!(
            "weasel-multiwin-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let p1 = acquire_cef_profile_slot(&root, false, false);
        assert!(matches!(p1, ProfileAcquisition::Primary { .. }));

        // Opening an external URL without --new-window forwards to primary.
        let fwd = acquire_cef_profile_slot(&root, false, true);
        assert!(matches!(fwd, ProfileAcquisition::ForwardToPrimary { .. }));

        // Opening 4 more simultaneous windows (total 5) works cleanly!
        let p2 = acquire_cef_profile_slot(&root, false, false);
        let p3 = acquire_cef_profile_slot(&root, true, false);
        let p4 = acquire_cef_profile_slot(&root, true, true);
        let p5 = acquire_cef_profile_slot(&root, false, false);

        assert!(matches!(p2, ProfileAcquisition::Secondary { slot: 2, .. }));
        assert!(matches!(p3, ProfileAcquisition::Secondary { slot: 3, .. }));
        assert!(matches!(p4, ProfileAcquisition::Secondary { slot: 4, .. }));
        assert!(matches!(p5, ProfileAcquisition::Secondary { slot: 5, .. }));

        // Closing window #3 frees slot 3 for immediate reuse.
        drop(p3);
        let p3_reused = acquire_cef_profile_slot(&root, false, false);
        assert!(matches!(p3_reused, ProfileAcquisition::Secondary { slot: 3, .. }));

        drop((p1, p2, p4, p5, p3_reused));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn secondary_window_cascade_offset_shifts_normal_bounds_within_display() {
        let wa = DisplayRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let base = WindowState {
            x: Some(120),
            y: Some(80),
            width: 1100,
            height: 700,
            maximized: false,
        };
        let shifted = base.with_cascade_offset(2, Some(wa));
        assert_eq!(shifted.x, Some(148));
        assert_eq!(shifted.y, Some(108));
        assert_eq!(shifted.width, 1100);
        assert_eq!(shifted.height, 700);
    }
}

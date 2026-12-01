//! VesperBrowser Tab Manager, Popup Capture & Real Hibernation
//!
//! Manages isolated Chromium renderer tabs, drag-and-drop ordering,
//! `OnBeforePopup` child tab creation, and real browser hibernation
//! (caching last thumbnail and closing the underlying CEF browser instance).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TabLifecycle {
    Active,
    Background,
    Sleeping,
}

#[derive(Debug, Clone)]
pub struct Tab {
    pub id: String,
    pub title: String,
    pub url: String,
    pub pinned: bool,
    pub is_audible: bool,
    pub is_muted: bool,
    pub has_active_video: bool,
    pub uses_capture_device: bool,
    pub lifecycle: TabLifecycle,
    pub estimated_ram_mb: u32,
    pub last_active: Instant,
    pub history_stack: Vec<String>,
    pub history_index: usize,
    pub thumbnail_data_url: Option<String>,
}

impl Tab {
    pub fn new(id: impl Into<String>, url: impl Into<String>, title: impl Into<String>) -> Self {
        let url_str = url.into();
        Self {
            id: id.into(),
            title: title.into(),
            url: url_str.clone(),
            pinned: false,
            is_audible: false,
            is_muted: false,
            has_active_video: false,
            uses_capture_device: false,
            lifecycle: TabLifecycle::Active,
            estimated_ram_mb: 145,
            last_active: Instant::now(),
            history_stack: vec![url_str],
            history_index: 0,
            thumbnail_data_url: None,
        }
    }

    /// Tabs playing audio, active video, or capturing camera/mic are never hibernated.
    pub fn is_protected_from_hibernation(&self) -> bool {
        self.pinned || self.is_audible || self.has_active_video || self.uses_capture_device
    }

    pub fn can_go_back(&self) -> bool {
        self.history_index > 0
    }

    pub fn can_go_forward(&self) -> bool {
        self.history_index + 1 < self.history_stack.len()
    }
}

pub struct TabManager {
    tabs: HashMap<String, Tab>,
    order: Vec<String>,
    active_tab_id: Option<String>,
    sleep_threshold: Duration,
    next_seq: u64,
}

impl TabManager {
    pub fn new(sleep_threshold: Duration) -> Self {
        Self {
            tabs: HashMap::new(),
            order: Vec::new(),
            active_tab_id: None,
            sleep_threshold,
            next_seq: 1,
        }
    }

    pub fn create_tab(
        &mut self,
        url: impl Into<String>,
        title: impl Into<String>,
        activate: bool,
    ) -> String {
        let id = format!("tab-{}", self.next_seq);
        self.next_seq += 1;

        let mut tab = Tab::new(id.clone(), url, title);
        if !activate {
            tab.lifecycle = TabLifecycle::Background;
        }

        self.tabs.insert(id.clone(), tab);
        self.order.push(id.clone());

        if activate || self.active_tab_id.is_none() {
            self.activate_tab(&id);
        }

        id
    }

    /// Opens a popup (`target="_blank"` or middle-click) right next to its parent tab.
    pub fn open_popup_tab(&mut self, source_tab_id: &str, target_url: impl Into<String>) -> String {
        let id = format!("tab-{}", self.next_seq);
        self.next_seq += 1;

        let url_str = target_url.into();
        let tab = Tab::new(id.clone(), url_str.clone(), url_str);
        self.tabs.insert(id.clone(), tab);

        if let Some(pos) = self.order.iter().position(|t| t == source_tab_id) {
            self.order.insert(pos + 1, id.clone());
        } else {
            self.order.push(id.clone());
        }

        self.activate_tab(&id);
        id
    }

    pub fn close_tab(&mut self, tab_id: &str) -> bool {
        if self.tabs.remove(tab_id).is_none() {
            return false;
        }
        let prev_idx = self.order.iter().position(|id| id == tab_id).unwrap_or(0);
        self.order.retain(|id| id != tab_id);

        if self.active_tab_id.as_deref() == Some(tab_id) {
            let next_id = self
                .order
                .get(prev_idx.saturating_sub(1))
                .or_else(|| self.order.first())
                .cloned();
            self.active_tab_id = next_id.clone();
            if let Some(id) = next_id {
                if let Some(tab) = self.tabs.get_mut(&id) {
                    tab.lifecycle = TabLifecycle::Active;
                    tab.last_active = Instant::now();
                }
            }
        }
        true
    }

    /// Reorders tabs to match the user's drag-and-drop sequence from the Sidebar.
    pub fn reorder(&mut self, new_order: &[String]) {
        let mut next: Vec<String> = new_order
            .iter()
            .filter(|id| self.tabs.contains_key(*id))
            .cloned()
            .collect();

        for existing in &self.order {
            if !next.contains(existing) {
                next.push(existing.clone());
            }
        }
        self.order = next;
    }

    pub fn activate_tab(&mut self, tab_id: &str) -> Option<bool> {
        if !self.tabs.contains_key(tab_id) {
            return None;
        }

        if let Some(prev_id) = self.active_tab_id.as_deref() {
            if prev_id != tab_id {
                if let Some(prev) = self.tabs.get_mut(prev_id) {
                    if prev.lifecycle == TabLifecycle::Active {
                        prev.lifecycle = TabLifecycle::Background;
                        prev.last_active = Instant::now();
                    }
                }
            }
        }

        let mut woke_from_sleep = false;
        if let Some(tab) = self.tabs.get_mut(tab_id) {
            if tab.lifecycle == TabLifecycle::Sleeping {
                woke_from_sleep = true;
            }
            tab.lifecycle = TabLifecycle::Active;
            tab.last_active = Instant::now();
        }
        self.active_tab_id = Some(tab_id.to_string());
        Some(woke_from_sleep)
    }

    pub fn set_media_usage(
        &mut self,
        tab_id: &str,
        is_audible: bool,
        has_active_video: bool,
        uses_capture_device: bool,
    ) {
        if let Some(tab) = self.tabs.get_mut(tab_id) {
            tab.is_audible = is_audible;
            tab.has_active_video = has_active_video;
            tab.uses_capture_device = uses_capture_device;
        }
    }

    pub fn set_muted(&mut self, tab_id: &str, muted: bool) {
        if let Some(tab) = self.tabs.get_mut(tab_id) {
            tab.is_muted = muted;
        }
    }

    /// Hibernates a background tab, caching its thumbnail so the CEF browser instance can be closed.
    /// Audible, active-video, capture-device, and pinned tabs are strictly protected.
    pub fn hibernate_tab(&mut self, tab_id: &str, thumbnail_data_url: Option<String>) -> bool {
        if self.active_tab_id.as_deref() == Some(tab_id) {
            return false;
        }
        if let Some(tab) = self.tabs.get_mut(tab_id) {
            if !tab.is_protected_from_hibernation() && tab.lifecycle != TabLifecycle::Sleeping {
                tab.lifecycle = TabLifecycle::Sleeping;
                if thumbnail_data_url.is_some() {
                    tab.thumbnail_data_url = thumbnail_data_url;
                }
                return true;
            }
        }
        false
    }

    pub fn sweep_idle_tabs(&mut self) -> Vec<String> {
        let now = Instant::now();
        let active_id = self.active_tab_id.clone();
        let mut suspended = Vec::new();

        for (id, tab) in self.tabs.iter_mut() {
            if Some(id.as_str()) == active_id.as_deref() || tab.is_protected_from_hibernation() {
                continue;
            }
            if tab.lifecycle == TabLifecycle::Background
                && now.duration_since(tab.last_active) >= self.sleep_threshold
            {
                tab.lifecycle = TabLifecycle::Sleeping;
                suspended.push(id.clone());
            }
        }
        suspended
    }

    pub fn total_saved_ram_mb(&self) -> u32 {
        self.tabs
            .values()
            .filter(|t| t.lifecycle == TabLifecycle::Sleeping)
            .map(|t| t.estimated_ram_mb)
            .sum()
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.active_tab_id.as_deref().and_then(|id| self.tabs.get(id))
    }

    pub fn ordered_tabs(&self) -> Vec<&Tab> {
        self.order
            .iter()
            .filter_map(|id| self.tabs.get(id))
            .collect()
    }

    pub fn tab_count(&self) -> usize {
        self.order.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hibernates_reorders_and_captures_popups() {
        let mut mgr = TabManager::new(Duration::from_secs(300));
        let t1 = mgr.create_tab("vesper://newtab", "Yeni Sekme", true);
        let t2 = mgr.create_tab("https://github.com", "GitHub", true);
        let popup = mgr.open_popup_tab(&t2, "https://github.com/trending");

        assert_eq!(mgr.active_tab().unwrap().id, popup);
        assert!(mgr.hibernate_tab(&t1, Some("data:image/png;base64,abc".to_string())));
        assert_eq!(mgr.total_saved_ram_mb(), 145);

        mgr.reorder(&[popup.clone(), t1.clone(), t2.clone()]);
        let ids: Vec<&str> = mgr.ordered_tabs().iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, vec![popup.as_str(), t1.as_str(), t2.as_str()]);

        // Waking hibernated tab returns Some(true)
        assert_eq!(mgr.activate_tab(&t1), Some(true));
    }

    #[test]
    fn protects_audible_and_media_tabs_from_hibernation() {
        let mut mgr = TabManager::new(Duration::from_secs(0));
        let music = mgr.create_tab("https://open.spotify.com", "Spotify", true);
        let meet = mgr.create_tab("https://meet.google.com", "Meet", true);
        let _active = mgr.create_tab("vesper://newtab", "Yeni Sekme", true);

        mgr.set_media_usage(&music, true, false, false);
        mgr.set_media_usage(&meet, false, true, true);

        assert!(!mgr.hibernate_tab(&music, None));
        assert!(!mgr.hibernate_tab(&meet, None));
        assert!(mgr.sweep_idle_tabs().is_empty());
    }
}

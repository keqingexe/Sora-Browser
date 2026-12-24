//! Magpie Browser Media & Web Audio Engine Controller
//!
//! Delegates the 0%–300% `GainNode` + 150Hz `BiquadFilterNode` script to `magpie-cef`
//! (`magpie_audio_engine_script`) and tracks active tab media session state.

use serde::{Deserialize, Serialize};
use magpie_cef::magpie_audio_engine_script;
use magpie_ipc::MediaTransportAction;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MediaSessionState {
    pub tab_id: Option<String>,
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
    pub volume_percent: u16,
    pub bass_boost: bool,
    pub eq_bands: [i8; 5],
    pub eq_preset: String,
    pub audio_only: bool,
    pub muted: bool,
}

impl MediaSessionState {
    pub fn new() -> Self {
        Self {
            tab_id: None,
            title: String::new(),
            artist: String::new(),
            is_playing: false,
            volume_percent: 100,
            bass_boost: false,
            eq_bands: [0, 0, 0, 0, 0],
            eq_preset: "flat".to_string(),
            audio_only: false,
            muted: false,
        }
    }
}

pub fn magpie_media_engine_script() -> &'static str {
    magpie_audio_engine_script()
}

pub fn transport_action_js(action: MediaTransportAction) -> &'static str {
    match action {
        MediaTransportAction::PlayPause => "window.__MAGPIE_MEDIA__?.transport('playPause')",
        MediaTransportAction::Next => "window.__MAGPIE_MEDIA__?.transport('next')",
        MediaTransportAction::Previous => "window.__MAGPIE_MEDIA__?.transport('previous')",
    }
}

//! Sora Browser Media & Web Audio Engine Controller
//!
//! Delegates the 0%–300% `GainNode` + 150Hz `BiquadFilterNode` script to `sora-cef`
//! (`sora_audio_engine_script`) and tracks active tab media session state.

use serde::{Deserialize, Serialize};
use sora_cef::sora_audio_engine_script;
use sora_ipc::MediaTransportAction;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MediaSessionState {
    pub tab_id: Option<String>,
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
    pub volume_percent: u16,
    pub bass_boost: bool,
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
            audio_only: false,
            muted: false,
        }
    }
}

pub fn sora_media_engine_script() -> &'static str {
    sora_audio_engine_script()
}

pub fn transport_action_js(action: MediaTransportAction) -> &'static str {
    match action {
        MediaTransportAction::PlayPause => "window.__SORA_MEDIA__?.transport('playPause')",
        MediaTransportAction::Next => "window.__SORA_MEDIA__?.transport('next')",
        MediaTransportAction::Previous => "window.__SORA_MEDIA__?.transport('previous')",
    }
}

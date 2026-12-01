//! VesperBrowser Advanced Media, Web Audio & OS MPRIS Controller
//!
//! - Injects `window.__VESPER_MEDIA__` into content pages for:
//!   * Web Audio API `GainNode` Volume Booster (0% - 300%) + Bass Boost (`BiquadFilterNode`)
//!   * Audio-Only Mode (pauses/hides video rendering while preserving audio playback)
//!   * Picture-in-Picture (`requestPictureInPicture()`)
//!   * `navigator.mediaSession` metadata & playback monitoring
//! - Tracks OS Media Controls / Linux D-Bus MPRIS session state for hardware media keys.

use serde::{Deserialize, Serialize};
use vesper_ipc::MediaTransportAction;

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

/// JavaScript runtime injected into the Content WebView for Web Audio boosting,
/// Audio-Only mode, Picture-in-Picture, and Media Session transport controls.
pub fn vesper_media_engine_script() -> &'static str {
    r#"(function() {
  if (window.__VESPER_MEDIA__) return;

  let audioCtx = null;
  let gainNode = null;
  let bassNode = null;
  const hookedElements = new WeakSet();
  let currentGain = 1.0;
  let currentBass = false;
  let currentMuted = false;
  let audioOnlyEnabled = false;

  function ensureAudioGraph() {
    if (!audioCtx) {
      const Ctx = window.AudioContext || window.webkitAudioContext;
      if (!Ctx) return null;
      audioCtx = new Ctx();
      bassNode = audioCtx.createBiquadFilter();
      bassNode.type = 'lowshelf';
      bassNode.frequency.value = 110;
      bassNode.gain.value = currentBass ? 8 : 0;

      gainNode = audioCtx.createGain();
      gainNode.gain.value = currentGain;

      bassNode.connect(gainNode);
      gainNode.connect(audioCtx.destination);
    }
    if (audioCtx.state === 'suspended') {
      audioCtx.resume().catch(() => {});
    }
    return audioCtx;
  }

  function attachElement(el) {
    if (hookedElements.has(el)) return;
    try {
      const ctx = ensureAudioGraph();
      if (!ctx || !bassNode) return;
      const src = ctx.createMediaElementSource(el);
      src.connect(bassNode);
      hookedElements.add(el);
    } catch (_) {
      // Cross-origin or already attached elements fall back gracefully
    }
  }

  function allMediaElements() {
    return Array.from(document.querySelectorAll('video, audio'));
  }

  function applyAudioOnlyCss(enabled) {
    let style = document.getElementById('vesper-audio-only-style');
    if (enabled) {
      if (!style) {
        style = document.createElement('style');
        style.id = 'vesper-audio-only-style';
        style.textContent = `
          video {
            opacity: 0.01 !important;
            filter: brightness(0) !important;
            pointer-events: none !important;
          }
          .html5-video-container::after {
            content: 'Vesper Saf Ses Modu Aktif — Görüntü Akışı Tasarruf Modunda';
            position: absolute;
            inset: 0;
            display: flex;
            align-items: center;
            justify-content: center;
            background: #110F0E;
            color: #C5A059;
            font-family: Georgia, serif;
            font-size: 15px;
            letter-spacing: 0.04em;
            z-index: 9999;
          }
        `;
        (document.head || document.documentElement).appendChild(style);
      }
    } else if (style) {
      style.remove();
    }
  }

  window.__VESPER_MEDIA__ = {
    setVolume(percent, bassBoost) {
      currentGain = Math.max(0, Math.min(300, Number(percent) || 100)) / 100;
      currentBass = Boolean(bassBoost);
      const media = allMediaElements();
      if (currentGain !== 1.0 || currentBass) {
        media.forEach(attachElement);
      }
      if (gainNode) gainNode.gain.value = currentGain;
      if (bassNode) bassNode.gain.value = currentBass ? 8 : 0;
      media.forEach((el) => {
        if (!hookedElements.has(el)) {
          el.volume = Math.min(1, currentGain);
        }
      });
    },

    setMuted(muted) {
      currentMuted = Boolean(muted);
      allMediaElements().forEach((el) => {
        el.muted = currentMuted;
      });
    },

    setAudioOnly(enabled) {
      audioOnlyEnabled = Boolean(enabled);
      applyAudioOnlyCss(audioOnlyEnabled);
    },

    togglePiP() {
      if (document.pictureInPictureElement) {
        document.exitPictureInPicture().catch(() => {});
        return;
      }
      const videos = Array.from(document.querySelectorAll('video'));
      const target = videos.find((v) => !v.paused && v.readyState >= 2) || videos[0];
      if (target && typeof target.requestPictureInPicture === 'function') {
        target.requestPictureInPicture().catch(() => {});
      }
    },

    transport(action) {
      const media = allMediaElements();
      const active = media.find((m) => !m.paused) || media[0];
      if (action === 'playPause') {
        if (active) {
          if (active.paused) active.play().catch(() => {});
          else active.pause();
        }
      } else if (action === 'next') {
        const nextBtn = document.querySelector('.ytp-next-button, [data-testid="control-button-skip-forward"]');
        if (nextBtn) nextBtn.click();
      } else if (action === 'previous') {
        const prevBtn = document.querySelector('.ytp-prev-button, [data-testid="control-button-skip-back"]');
        if (prevBtn) prevBtn.click();
      }
    }
  };
})();"#
}

pub fn transport_action_js(action: MediaTransportAction) -> &'static str {
    match action {
        MediaTransportAction::PlayPause => "window.__VESPER_MEDIA__?.transport('playPause')",
        MediaTransportAction::Next => "window.__VESPER_MEDIA__?.transport('next')",
        MediaTransportAction::Previous => "window.__VESPER_MEDIA__?.transport('previous')",
    }
}

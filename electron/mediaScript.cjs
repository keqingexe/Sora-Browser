'use strict';

/**
 * Injected into Chromium `WebContentsView` pages for:
 * - Web Audio API `GainNode` Volume Booster (0.0 - 3.0) + Bass Boost (`BiquadFilterNode` lowshelf 150Hz)
 * - Audio-Only Mode (YouTube/video visual suppression for RAM/CPU savings)
 * - Picture-in-Picture (`requestPictureInPicture()`)
 * - Media Session transport controls (`play`/`pause` + MediaPlayPause / MediaTrackNext / MediaTrackPrevious)
 */
const VESPER_CONTENT_MEDIA_SCRIPT = `
(function() {
  if (window.__VESPER_MEDIA__) return;

  let audioCtx = null;
  let gainNode = null;
  let bassNode = null;
  const hooked = new WeakSet();
  let currentGain = 1.0;
  let currentBass = false;

  function ensureGraph() {
    if (!audioCtx) {
      const Ctx = window.AudioContext || window.webkitAudioContext;
      if (!Ctx) return null;
      audioCtx = new Ctx();
      bassNode = audioCtx.createBiquadFilter();
      bassNode.type = 'lowshelf';
      bassNode.frequency.value = 150;
      bassNode.gain.value = currentBass ? 10 : 0;
      gainNode = audioCtx.createGain();
      gainNode.gain.value = currentGain;
      bassNode.connect(gainNode);
      gainNode.connect(audioCtx.destination);
    }
    if (audioCtx.state === 'suspended') audioCtx.resume().catch(() => {});
    return audioCtx;
  }

  function attach(el) {
    if (!el || hooked.has(el)) return;
    try {
      const ctx = ensureGraph();
      if (!ctx || !bassNode) return;
      const src = ctx.createMediaElementSource(el);
      src.connect(bassNode);
      hooked.add(el);
    } catch (_) {}
  }

  function allMedia() {
    return Array.from(document.querySelectorAll('video, audio'));
  }

  function dispatchMediaKey(keyName) {
    try {
      const ev = new KeyboardEvent('keydown', {
        key: keyName,
        code: keyName,
        bubbles: true,
        cancelable: true,
      });
      document.dispatchEvent(ev);
      window.dispatchEvent(ev);
    } catch (_) {}
  }

  window.__VESPER_MEDIA__ = {
    setVolume(percent, bassBoost) {
      const parsed = Number.isFinite(Number(percent)) ? Number(percent) : 100;
      currentGain = Math.max(0, Math.min(300, parsed)) / 100;
      currentBass = Boolean(bassBoost);
      const media = allMedia();
      if (currentGain !== 1.0 || currentBass) {
        ensureGraph();
        media.forEach(attach);
      }
      if (gainNode) gainNode.gain.value = currentGain;
      if (bassNode) bassNode.gain.value = currentBass ? 10 : 0;
      if (audioCtx && audioCtx.state === 'suspended') {
        audioCtx.resume().catch(() => {});
      }
    },
    setAudioOnly(enabled) {
      let style = document.getElementById('vesper-audio-only-style');
      if (enabled) {
        if (!style) {
          style = document.createElement('style');
          style.id = 'vesper-audio-only-style';
          style.textContent = 'video { opacity: 0.01 !important; filter: brightness(0) !important; }';
          (document.head || document.documentElement).appendChild(style);
        }
      } else if (style) {
        style.remove();
      }
    },
    togglePiP() {
      if (document.pictureInPictureElement) {
        document.exitPictureInPicture().catch(() => {});
        return;
      }
      const videos = Array.from(document.querySelectorAll('video'));
      const target = videos.find((v) => !v.paused && v.readyState >= 2) || videos[0];
      if (target && typeof target.requestPictureInPicture === 'function') {
        try {
          target.disablePictureInPicture = false;
        } catch (_) {}
        target.requestPictureInPicture().catch(() => {});
      }
    },
    transport(action) {
      const media = allMedia();
      const active = media.find((m) => !m.paused) || media[0];
      if (action === 'playPause') {
        dispatchMediaKey('MediaPlayPause');
        if (active) {
          if (active.paused) active.play().catch(() => {});
          else active.pause();
        }
      } else if (action === 'next') {
        dispatchMediaKey('MediaTrackNext');
        const btn = document.querySelector(
          '.ytp-next-button, [data-testid="control-button-skip-forward"], [aria-label*="Next" i], [aria-label*="Sonraki" i]'
        );
        if (btn && typeof btn.click === 'function') {
          btn.click();
        } else if (active && Number.isFinite(active.duration)) {
          active.currentTime = Math.min(active.duration, active.currentTime + 10);
        }
      } else if (action === 'previous') {
        dispatchMediaKey('MediaTrackPrevious');
        const btn = document.querySelector(
          '.ytp-prev-button, [data-testid="control-button-skip-back"], [aria-label*="Previous" i], [aria-label*="Önceki" i]'
        );
        if (btn && typeof btn.click === 'function') {
          btn.click();
        } else if (active) {
          active.currentTime = Math.max(0, active.currentTime - 10);
        }
      }
    }
  };

  // Subtle cosmetic ad-slot hiding (never touches video playback streams)
  const cosmetic = document.createElement('style');
  cosmetic.textContent = \`
    .ytp-ad-overlay-container,
    .ytp-ad-text-overlay,
    ytd-ad-slot-renderer,
    ytd-promoted-sparkles-web-renderer,
    ytd-display-ad-renderer,
    ytd-in-feed-ad-layout-renderer,
    #masthead-ad,
    #player-ads,
    ins.adsbygoogle {
      display: none !important;
    }
  \`;
  (document.head || document.documentElement).appendChild(cosmetic);
})();
`;

module.exports = { VESPER_CONTENT_MEDIA_SCRIPT };

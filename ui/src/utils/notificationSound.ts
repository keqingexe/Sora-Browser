/**
 * Synthesizes a modern, warm crystal-chime notification sound using the Web Audio API.
 * Two-note ascending harmonic bell (D5 -> A5 + gentle shimmer), zero external audio files required.
 */
let sharedAudioCtx: AudioContext | null = null;

export function playModernNotificationChime(): void {
  if (typeof window === 'undefined') return;
  try {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;

    if (!sharedAudioCtx) {
      sharedAudioCtx = new AudioCtx();
    }
    if (sharedAudioCtx.state === 'suspended') {
      sharedAudioCtx.resume().catch(() => {});
    }

    const ctx = sharedAudioCtx;
    const now = ctx.currentTime;

    const masterGain = ctx.createGain();
    masterGain.gain.setValueAtTime(0.22, now);
    masterGain.connect(ctx.destination);

    // Subtle low-pass filter for a smooth, glassy modern tone
    const filter = ctx.createBiquadFilter();
    filter.type = 'lowpass';
    filter.frequency.setValueAtTime(3400, now);
    filter.connect(masterGain);

    const playTone = (freq: number, startOffset: number, duration: number, peakGain: number) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(freq, now + startOffset);

      gain.gain.setValueAtTime(0.0001, now + startOffset);
      gain.gain.exponentialRampToValueAtTime(peakGain, now + startOffset + 0.015);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + startOffset + duration);

      osc.connect(gain);
      gain.connect(filter);

      osc.start(now + startOffset);
      osc.stop(now + startOffset + duration + 0.02);
    };

    // Note 1: D5 (587.33 Hz) + soft octave overtone
    playTone(587.33, 0.0, 0.28, 0.55);
    playTone(1174.66, 0.0, 0.18, 0.14);

    // Note 2: A5 (880.00 Hz) + crystalline shimmer
    playTone(880.0, 0.095, 0.36, 0.65);
    playTone(1760.0, 0.095, 0.24, 0.15);
  } catch {
    // Ignore audio context restriction errors
  }
}

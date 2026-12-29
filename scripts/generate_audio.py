#!/usr/bin/env python3
"""Generate compact offline 22050 Hz mono 16-bit PCM WAV assets for Exiled Forge."""

from __future__ import annotations

import math
import random
import struct
import wave
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
SAMPLE_RATE = 22050


def write_wav(path: Path, samples: list[float]) -> None:
    pcm = bytearray()
    for s in samples:
        clamped = max(-1.0, min(1.0, s))
        pcm.extend(struct.pack("<h", int(clamped * 32767)))
    with wave.open(str(path), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(SAMPLE_RATE)
        wf.writeframes(pcm)


def synth_loop_pad(freqs: list[float], secs: float, amp: float, lfo_hz: float) -> list[float]:
    n = int(SAMPLE_RATE * secs)
    out = [0.0] * n
    for i in range(n):
        t = i / SAMPLE_RATE
        # Smooth loop envelope prevents click on wrap.
        env = 0.5 + 0.5 * math.sin(2.0 * math.pi * lfo_hz * t)
        val = 0.0
        for idx, f in enumerate(freqs):
            phase = 2.0 * math.pi * f * t + idx * 0.4
            val += math.sin(phase) + 0.25 * math.sin(phase * 2.0)
        out[i] = (val / (len(freqs) * 1.25)) * amp * (0.65 + 0.35 * env)
    return out


def synth_noise(secs: float, amp: float, alpha: float, seed: int) -> list[float]:
    rng = random.Random(seed)
    n = int(SAMPLE_RATE * secs)
    out = [0.0] * n
    state = 0.0
    for i in range(n):
        raw = rng.uniform(-1.0, 1.0)
        state = alpha * state + (1.0 - alpha) * raw
        out[i] = state * amp * 2.2
    return out


def synth_sfx(freq_start: float, freq_end: float, secs: float, amp: float, noise_mix: float, seed: int) -> list[float]:
    rng = random.Random(seed)
    n = int(SAMPLE_RATE * secs)
    out = [0.0] * n
    phase = 0.0
    for i in range(n):
        u = i / max(1, n - 1)
        freq = freq_start + (freq_end - freq_start) * u
        phase += 2.0 * math.pi * freq / SAMPLE_RATE
        env = (1.0 - u) ** 2
        tone = math.sin(phase) * (1.0 - noise_mix)
        nz = rng.uniform(-1.0, 1.0) * noise_mix
        out[i] = (tone + nz) * env * amp
    return out


def main() -> None:
    audio_dir = REPO_ROOT / "assets" / "audio"
    audio_dir.mkdir(parents=True, exist_ok=True)

    # Compact BGM loops (2.0s seamless drones/chords)
    write_wav(audio_dir / "bgm_day.wav", synth_loop_pad([220.0, 277.18, 329.63, 440.0], 2.0, 0.22, 0.5))
    write_wav(audio_dir / "bgm_night.wav", synth_loop_pad([146.83, 174.61, 220.0], 2.0, 0.20, 0.5))
    write_wav(audio_dir / "bgm_dungeon.wav", synth_loop_pad([98.0, 116.54, 146.83], 2.0, 0.24, 0.5))

    # Weather ambience loops
    write_wav(audio_dir / "ambience_rain.wav", synth_noise(2.0, 0.18, 0.45, 101))
    write_wav(audio_dir / "ambience_fog.wav", synth_noise(2.0, 0.12, 0.88, 202))

    # Combat & action SFX
    write_wav(audio_dir / "sfx_swing.wav", synth_sfx(420.0, 140.0, 0.14, 0.35, 0.45, 1))
    write_wav(audio_dir / "sfx_hit.wav", synth_sfx(180.0, 58.0, 0.16, 0.48, 0.35, 2))
    write_wav(audio_dir / "sfx_dodge.wav", synth_sfx(260.0, 95.0, 0.18, 0.26, 0.65, 3))
    write_wav(audio_dir / "sfx_parry.wav", synth_sfx(980.0, 620.0, 0.22, 0.42, 0.10, 4))
    write_wav(audio_dir / "sfx_spell.wav", synth_sfx(520.0, 880.0, 0.26, 0.32, 0.15, 5))
    write_wav(audio_dir / "sfx_heal.wav", synth_sfx(392.0, 784.0, 0.32, 0.30, 0.05, 6))

    print(f"Generated 11 WAV files in {audio_dir}")


if __name__ == "__main__":
    main()

# Phase 9.1 — Audio Foundation Contracts and Kira Adapter

**Status:** Kira desktop backend and static-voice API implemented; cross-platform CI passed; physical-device acceptance pending.  
**Date:** 2026-12-24  
**Branch:** `main`

## Scope implemented

The `zyne-audio` workspace crate now owns the ZYNE-facing audio contracts and the initial Kira 0.12.6 desktop adapter.

Backend-independent contracts:

- `AudioEngineConfig`: validated linear master gain and maximum simultaneous voice budget.
- `AudioPosition3`: finite world-space position using ZYNE's X/Y/Z coordinate ordering.
- `AudioVoiceId`: opaque, non-zero voice identifier.
- `AudioPlaybackState`: backend-independent playback lifecycle states.
- `AudioError`: stable errors for configuration, device, asset, playback, voice-budget, and voice-identity failures.

Kira adapter:

- Exact-pinned Kira 0.12.6 with CPAL desktop output and explicitly selected MP3, OGG/Vorbis, FLAC, WAV/PCM decoding features.
- Explicit, fallible audio device initialization; no fake headless-success path.
- Decoded static audio clips for short and frequently reused sound effects.
- Voice creation with a ZYNE-owned identifier and configured active-voice budget.
- Per-voice and master linear gain controls mapped to Kira decibels.
- Pause, resume, stop, state mapping, and finished-voice reclamation.
- Kira manager and voice handles remain private to `zyne-audio`.

The runtime facade depends on `zyne-audio` and re-exports its public contracts and initial `AudioClip`/`AudioEngine` API. The audio crate does not depend on runtime, scene, graphics, or platform crates.

Unit tests cover gain validation/conversion and Kira-to-ZYNE playback-state mapping without opening an audio device.

## Explicitly not implemented

This is the first desktop playback slice, not the complete audio system. The following remain open:

- Streaming background music.
- Listener/emitter spatial playback and runtime transform/lifecycle synchronization.
- Audio asset import/cache and scene persistence.
- Audio mixer groups, crossfades, and advanced effect routing.
- Integrated audio/VFX showcase and physical-device acceptance.

No real audio output is claimed until the user validates playback on a machine with an output device.

## Platform build prerequisite

CPAL's default Linux desktop backend uses ALSA. The Ubuntu CI validation job installs `libasound2-dev`; Debian/Ubuntu development machines need the corresponding ALSA development package. Windows uses the default WASAPI backend.

## Physical-device smoke test

A self-contained example generates a short 440 Hz PCM WAV file in the operating system's temporary directory, loads it through the public API, and exercises output initialization, playback, pause, resume, per-voice volume, stop, finished-voice reclamation, and temporary-file cleanup.

Run from the workspace root on a machine with an available audio output:

```bash
cargo run -p zyne-audio --example audio_smoke
```

Expected behavior: the terminal reports each operation and a steady tone is audible during the playback portions. The example does not run in CI because CI workers are not expected to expose a physical audio output device. On Debian/Ubuntu, install ALSA development headers before compiling if they are not already present:

```bash
sudo apt install libasound2-dev
```

A successful process exit alone is not sufficient for physical acceptance: confirm that sound is audible, pause/resume changes playback as reported, volume changes are perceptible, and the example exits cleanly. If device initialization fails, record the full error and OS/audio backend details; do not treat that as a successful playback test.

## Next step

Complete the physical-device smoke test on the user's local machine. After the audible playback and lifecycle checks are confirmed, proceed to Phase 9.2 listener/emitter spatial playback and runtime integration.

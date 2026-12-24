# Phase 9.1 — Audio Foundation Contracts and Kira Adapter

**Status:** ACCEPTED — Kira desktop backend, static-voice API, cross-platform CI, local automated validation, and audible physical-device smoke test passed.  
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
- Integrated audio/VFX showcase (Phase 9.7).

Physical-device acceptance is now confirmed by the user: the 440 Hz tone was audible, and the smoke example completed playback, pause/resume, volume, stop, voice reclamation, and cleanup.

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

Phase 9.1 is ACCEPTED. Continue with [Phase 9.2 — Audio Scene Integration, Spatial Playback & Asset Pipeline](PHASE-9-2-AUDIO-SCENE-INTEGRATION-DESIGN.md).


## Final acceptance — 2026-12-24

- **Phase 9.1 ACCEPTED.** The latest code head `f0b2c38fe72ce59d6ed2a69ec41363d1686ccf04` passed CI #1664 on Ubuntu, Windows, and Mesa lavapipe ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51523837528)).
- User-local validation passed `cargo fmt --all -- --check`, strict locked workspace Clippy, `cargo test --locked --workspace` (**535 passed, 0 failed, 3 ignored**), `cargo check --locked --workspace`, and `git diff --check`.
- The user ran `cargo run -p zyne-audio --example audio_smoke` successfully and explicitly confirmed hearing the generated 440 Hz tone. The example also completed pause, resume, volume adjustment, stop, finished-voice reclamation (0 active voices), and temporary-file cleanup.
- The physical test confirms audible output on the user's local device. CI remains device-independent and is not represented as physical playback evidence.
- **Next:** Phase 9.2 scene listener/emitter integration, spatial playback, and audio asset resolution.

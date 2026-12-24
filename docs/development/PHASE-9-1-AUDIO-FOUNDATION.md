# Phase 9.1 — Audio Foundation Contracts and Kira Adapter

**Status:** Kira desktop backend and static-voice API implemented; CI and local device acceptance pending.  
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

## Next step

Validate the adapter on Ubuntu and Windows CI, then run the local device smoke test: initialize output, load and play a short clip, exercise pause/resume/stop and volume controls, and confirm clean shutdown. After acceptance, proceed to Phase 9.2 listener/emitter spatial playback and runtime integration.

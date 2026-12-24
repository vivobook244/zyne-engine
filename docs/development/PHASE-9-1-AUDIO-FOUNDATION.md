# Phase 9.1 — Audio Foundation Contracts

**Status:** Initial contract slice implemented; Kira backend adapter pending.  
**Date:** 2026-12-24  
**Branch:** `main`

## Scope implemented

A new `zyne-audio` workspace crate establishes backend-independent audio value types:

- `AudioEngineConfig`: validated linear master gain and maximum simultaneous voice budget.
- `AudioPosition3`: finite world-space position using ZYNE's X/Y/Z coordinate ordering.
- `AudioVoiceId`: opaque, non-zero voice identifier.
- `AudioPlaybackState`: backend-independent playback lifecycle states.
- `AudioError`: stable errors for configuration, device, asset, playback, and voice-budget failures.

The runtime facade depends on `zyne-audio` and re-exports these public contracts. The audio crate has no dependency on runtime, scene, graphics, or platform crates.

Unit tests cover configuration defaults and validation boundaries, non-finite spatial coordinates, coordinate ordering, and voice identifier validity. These tests do not open an audio device.

## Explicitly not implemented

This is not yet a playable audio backend. Kira 0.12.6 remains the selected backend, but the following work is still open:

- Kira dependency and adapter integration.
- Audio device initialization and error mapping.
- Static sound loading and playback handles.
- Voice controls (pause, resume, stop, volume).
- Streaming background music.
- Listener/emitter spatial playback and runtime lifecycle synchronization.
- Audio asset import/cache and scene persistence.

No audio output or runtime showcase is claimed.

## Next step

Implement the Kira 0.12.6 adapter behind the public ZYNE contracts, then add device-independent adapter tests and the required Linux ALSA development package to CI. Keep backend handles private to `zyne-audio`.

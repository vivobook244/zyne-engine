# Phase 9.1 — Audio Architecture Decision

**Date:** 2026-12-24  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Decision status:** BACKEND SELECTED — Kira 0.12.6. Backend crate implementation and platform CI validation remain the next 9.1 checkpoint.

## 1. Decision summary

Select **Kira 0.12.6** as ZYNE's initial game-audio backend, using its CPAL desktop output backend and Symphonia decoding. Keep Kira behind a new `zyne-audio` public subsystem crate. Game code and `zyne-runtime` must consume ZYNE-owned audio contracts rather than depend directly on Kira types.

This is a backend choice for the initial Windows/Linux desktop target. It is not a promise that Kira is permanently irreplaceable; the ZYNE-facing API must keep backend-specific types private so a future backend change does not propagate into scenes or game code.

## 2. Requirements used for the decision

- Native Windows and Linux desktop output.
- 2D playback for music and UI sounds.
- 3D positional playback with a listener, emitter positions, distance attenuation, and stereo spatialization.
- Multiple simultaneous voices, playback controls, volume changes, and clean resource lifecycle.
- Static decoded clips for short/reused SFX and streaming for long-form music.
- Common initial formats: WAV/PCM, OGG/Vorbis, MP3, and FLAC.
- A game-oriented mixer/effect model without requiring ZYNE to build an audio mixer or spatializer from low-level samples.
- Compatibility with the workspace's Rust 2024 / MSRV 1.85 target must be verified in the implementation CI matrix; the selected package uses edition 2024 but does not publish an explicit `rust-version` field.

## 3. Candidate comparison

| Candidate | Strengths | Gaps for ZYNE | Decision |
|---|---|---|---|
| **Kira 0.12.6** | Game-oriented API; mixer tracks and effects; tweens; static and streaming sounds; 2D/3D spatial tracks and listeners; CPAL output; Symphonia decoding | Less mature/less widely used than some lower-level audio libraries; desktop-first; no Doppler effect in its current stated roadmap | **Selected** |
| Rodio | Convenient playback and decoding; uses CPAL for device output; supports common audio formats | Primarily a playback/source abstraction; no equivalent first-class game listener/emitter spatial-track model, so ZYNE would need to build spatialization and more game-audio policy itself; upstream README currently warns that its core engine is being rewritten | Not selected |
| CPAL directly | Cross-platform device/stream abstraction; device enumeration and stream configuration | Low-level I/O only; ZYNE would own mixing, voices, decoding, spatialization, scheduling, and playback controls | Not selected |

The comparison is based on the libraries' published documentation and project README as checked on 2026-12-24. See the references at the end of this document.

## 4. Selected dependency and feature policy

Target dependency declaration for the upcoming crate implementation:

```toml
kira = { version = "=0.12.6", default-features = false, features = [
    "cpal",
    "mp3",
    "ogg",
    "vorbis",
    "flac",
    "wav",
    "pcm",
] }
```

- Pin the exact Kira version for reproducible engine builds; upgrades require an explicit compatibility review.
- Disable Kira's default feature set and opt in to the desktop backend and required codecs.
- Do not enable Kira's `cpal-realtime` or `cpal-realtime-dbus` features in the initial foundation. Real-time thread priority is an optimization to evaluate separately, not a prerequisite for correct playback; avoiding it also avoids the additional Linux D-Bus development dependency.
- Linux builds still require ALSA development headers because CPAL's Linux backend uses ALSA. Ubuntu CI must install `libasound2-dev`; Debian/Ubuntu developer machines need the same package.
- CPAL uses WASAPI on Windows and ALSA by default on Linux. Optional CPAL backends exist, but the initial Kira integration will validate the default desktop path first.
- Kira and CPAL are dual-licensed MIT OR Apache-2.0, compatible with ZYNE's MIT licensing approach.

## 5. Capability fit

Kira supplies the game-audio primitives that match the first milestone:

- Static sounds are suitable for short effects and frequently reused clips; streaming sounds are suitable for longer music and reduce whole-file memory residency.
- Spatial tracks can be associated with a listener and positioned in 3D. Kira documents distance attenuation and left/right spatialization as built-in spatial-track behavior.
- Mixer tracks support shared volume control, pause/resume, effects, and send routing.
- Tweens allow smooth parameter changes instead of abrupt volume changes.

Doppler shift, advanced acoustic occlusion, and a full audio authoring/middleware editor remain deferred. Kira's current README lists Doppler as a desired future spatial feature, so ZYNE must not claim native Doppler support in this phase.

## 6. ZYNE ownership and dependency boundaries

Planned crate boundary:

- **`zyne-audio`** owns the Kira adapter, output-device/audio-manager lifetime, ZYNE playback handles, audio listener/emitter runtime operations, and translation of backend errors into ZYNE-owned errors.
- **`zyne-runtime`** owns when audio starts/stops, active-listener selection, per-frame transform synchronization, scene unload cleanup, and shutdown ordering. It may depend on `zyne-audio`; audio must not depend on runtime.
- **`zyne-scene`** owns serializable audio configuration only: resource references, emitter settings, listener markers, and stable defaults. It must never serialize Kira handles, device objects, thread state, or backend-specific types.
- **`zyne-assets`** owns CPU-side audio source import/metadata and resource identity/cache policy. The audio backend consumes prepared resources; it must not become a second general asset registry.
- **`zyne-core`** remains independent of audio and OS audio devices.
- **`zyne-graphics`** has no dependency on audio.

The initial `zyne-audio` crate should depend on Kira and only the smallest shared ZYNE contracts it needs. Avoid adding a direct CPAL dependency unless a concrete requirement cannot be met through Kira.

## 7. Device and failure policy

- Audio device initialization is explicit and fallible. No panic or silent fake success when no output device is available.
- Runtime integration must report initialization/playback failures through the existing ZYNE error boundary.
- Dropping the owning audio engine must release the backend/device resources. Runtime shutdown must drop audio after scene emitters and playback owners have been detached.
- Unit tests must not require a physical audio device. Test pure validation, state mapping, and resource contracts without opening CPAL. Keep actual device output as a manual showcase/acceptance check.
- Headless GPU CI must not initialize audio devices as a side effect.

## 8. Implementation slices and acceptance

The backend decision is recorded, but Phase 9.1 is not fully accepted until the implementation foundation is validated.

1. Add the pinned Kira dependency with the explicit feature policy above and regenerate `Cargo.lock`.
2. Add `zyne-audio` as a workspace crate with a backend-private manager, ZYNE-owned error types, a minimal static-clip/playback wrapper, and deterministic unit tests that do not open a device.
3. Add the Linux ALSA development package to the Ubuntu validation job.
4. Run formatting, strict Clippy, workspace tests, workspace check, and `git diff --check`; confirm Ubuntu and Windows CI both build the new crate.
5. Verify on a machine with an output device that initialization succeeds, a short test clip plays, pause/resume/stop work, and shutdown releases the audio backend.
6. Only after this foundation is stable, integrate scene listener/emitter contracts and spatial playback in Phase 9.2.

## 9. References checked on 2026-12-24

- Kira 0.12.6 overview, mixer, effects, clocks, and spatial audio: https://docs.rs/kira/0.12.6/kira/
- Kira 0.12.6 README, desktop platform notes, and MIT OR Apache-2.0 license: https://docs.rs/crate/kira/0.12.6/source/README.md
- Kira spatial tracks and listeners: https://docs.rs/kira/0.12.6/kira/track/
- Kira static/streaming sound guidance: https://docs.rs/kira/0.12.6/kira/sound/
- Rodio playback model and decoder documentation: https://docs.rs/rodio/latest/rodio/
- Rodio project README (includes its current core-rewrite notice): https://github.com/RustAudio/rodio
- CPAL platform backends, MSRV, Linux ALSA build requirement, and optional features: https://github.com/RustAudio/cpal

## 10. Decision

**Kira 0.12.6 is selected.** This closes the backend-comparison decision only. No dependency, lockfile, runtime behavior, scene schema, or audio device initialization has been changed by this decision record. The next checkpoint is the `zyne-audio` backend foundation implementation.

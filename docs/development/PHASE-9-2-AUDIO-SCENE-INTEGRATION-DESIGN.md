# Phase 9.2 — Audio Scene Integration, Spatial Playback & Asset Pipeline

**Status:** 9.2.1–9.2.3 ACCEPTED. Audio asset integration and the physical spatial-audio showcase remain deferred to the integrated Phase 9.7 acceptance; they do not block the independent CPU VFX work in Phase 9.3.  
**Date:** 2026-12-24  
**Branch:** `main`  
**Design baseline:** `f0b2c38fe72ce59d6ed2a69ec41363d1686ccf04`  
**Prerequisite:** Phase 9.1 Audio Foundation accepted after CI and user-confirmed physical playback.

## 1. Goal

Turn the Phase 9.1 static-clip playback primitive into a scene-aware game-audio system. A game should be able to assign an audio source to an entity, position it from the entity's world transform, choose a listener deterministically, and have runtime-owned playback stop/release correctly when the entity or scene is removed.

Keep the API ZYNE-owned. Kira types, device handles, spatial tracks, and voice handles must remain private to `zyne-audio`.

## 2. Findings from the current source

- `zyne-scene` owns persistent entity IDs, ECS entities, local transforms, parent relationships, RON documents, and deterministic entity creation order.
- `Scene::entity_world_transform` already composes the full parent chain into a column-major matrix. Audio synchronization must use this rather than local translation so parented emitters follow their actual world position.
- `SceneEntityDocument` uses serde defaults for optional component data; this provides a backwards-compatible path to add optional audio listener/emitter configuration without changing the current schema version, provided the new fields deserialize as absent/default for older RON documents.
- `zyne-assets` already has `ResourceKind::Audio`, a persistent `AssetRegistry`, and generic CPU-side `AssetCache<T>`. The audio resource category therefore needs no new enum variant; the remaining work is typed audio cache integration and reference/status validation without making the asset crate depend on Kira or `zyne-audio`.
- `zyne-runtime` owns the application loop and shutdown callback. Existing scene runtime integration is opt-in through traits and dedicated `Application::run_scene_*` entry points; audio must follow that pattern so non-audio applications do not initialize an audio device.
- Phase 9.1 currently loads decoded static clips from a filesystem path. There is no scene binding, spatial voice API, audio resource kind, or runtime synchronization yet.

## 3. Ownership decisions

| Concern | Owner | Contract |
|---|---|---|
| Serializable listener/emitter settings | `zyne-scene` | Plain validated data and stable `ResourceId` references only; no backend types |
| Audio source metadata and generic cache residency | `zyne-assets` | Add an audio resource kind; keep the generic cache backend-agnostic |
| Spatial tracks, listener state, voices and device | `zyne-audio` | Kira adapter; expose ZYNE value types and operations only |
| Active listener choice, transform sync, scene/entity cleanup, shutdown | `zyne-runtime` | Opt-in audio scene runtime integration |
| Game-specific playback policy | Game engine | Decides when to trigger one-shots and gameplay sounds |

No dependency cycle: `zyne-assets` and `zyne-scene` must not depend on `zyne-audio`; runtime may depend on all three.

## 4. Scene data model

Add optional serializable components to `SceneEntityDocument` and corresponding ECS storage/accessors:

- `AudioEmitter`: audio clip `ResourceId`, enabled flag, linear gain, looping flag, spatial mode (2D or 3D), reference distance, maximum distance, and attenuation/rolloff setting supported by the selected backend.
- `AudioListener`: enabled flag and integer priority.
- Existing entities without either component remain unchanged and silent.
- Validate finite gains/distances and valid ranges at construction/deserialization boundaries. Defaults must be safe and documented.
- Listener selection: highest priority wins; ties resolve to the earliest live entity in scene creation order. If no enabled listener exists, the audio scene runs without a listener and must not panic or select an arbitrary ECS entity.
- Scene component values reference audio assets by `ResourceId`; paths and decoded clips are not embedded in scene documents.

The first implementation should keep one active listener per scene. Multiple simultaneous listeners and split-screen listener mixing are deferred.

## 5. Spatial transform contract

- Use `Scene::entity_world_transform` for both listener and emitter transforms, not the local transform.
- Extract translation from the world matrix's final column.
- Derive listener forward/up vectors from the composed world basis, normalize them, and handle degenerate basis vectors with a reported runtime diagnostic rather than passing invalid values to the backend.
- Emitter position updates are synchronized once per variable frame after successful game update and before render submission.
- 2D emitters bypass spatial attenuation/panning; 3D emitters use Kira spatial playback with listener-relative attenuation and stereo positioning.
- The initial milestone does not promise Doppler shift, occlusion, reverb, or acoustic ray tracing.

## 6. Runtime lifecycle and playback policy

- Audio initialization is opt-in through a dedicated scene-audio application entry point. Existing `run`, `run_scene`, physics, and animation entry points must not initialize an audio device.
- Runtime owns the audio engine and a map keyed by persistent `SceneEntityId`; the game owns intent and supplies/assigns clip references.
- A looping emitter starts once when it becomes enabled and its clip is resident. Per-frame synchronization updates transform/gain; it must not restart the voice every frame.
- When an emitter is disabled, removed, changes clip, or its entity is despawned, stop the associated voice and release it after backend completion.
- One-shot playback is an explicit runtime/game request and is not implicitly retriggered by transform synchronization.
- On scene replacement/unload, stop all scene-owned voices and clear listener/emitter bindings before the audio engine/device is dropped.
- On application shutdown, engine shutdown callback completes before audio backend destruction, matching the existing runtime shutdown ordering.
- Device/backend errors are returned through the established `ZyneError::Subsystem` boundary; no panic or silent fallback.

## 7. Asset pipeline

- Reuse the existing `ResourceKind::Audio` registry category; do not add a duplicate variant or change existing resource identities/cache behavior.
- Reuse generic `AssetCache<T>`; do not create a second audio-specific registry.
- The audio runtime resolves a scene's audio `ResourceId` against the registry and a typed loaded cache. Missing, wrong-kind, unloaded, or failed resources produce explicit diagnostics and do not crash scene loading.
- Keep decoded backend data owned by `zyne-audio`; asset metadata/cache ownership remains CPU-side and backend-neutral.
- The first asset slice may continue to use decoded static clips for SFX. Streaming long-form music is a separate follow-up because it has different lifetime and memory behavior.

## 8. Implementation sequence

1. **9.2.1 — Scene audio contracts:** add validated serializable listener/emitter data, ECS attach/query APIs, document round-trip and old-RON compatibility tests.
2. **9.2.2 — Spatial backend API:** add ZYNE-owned listener/emitter values and Kira spatial voice creation/update/stop behind `zyne-audio`; add device-independent mapping/validation tests.
3. **9.2.3 — Runtime synchronization:** add opt-in audio scene trait/entry point, deterministic listener selection, world-transform synchronization, no-restart behavior, and entity/scene/shutdown cleanup tests.
4. **9.2.4 — Audio asset integration:** add `ResourceKind::Audio`, typed cache use, reference validation, and missing/unloaded/wrong-kind diagnostics.
5. **9.2.5 — Integration showcase:** add a small spatial audio scene with a moving emitter and listener, then user-local physical output review.

Each slice must pass formatting, strict Clippy, workspace tests/check, diff check, and cross-platform CI before the next slice. Physical-device acceptance is required for the final showcase, not for every pure contract change.

## 9. Acceptance criteria

- [ ] Old scene RON documents without audio data still load unchanged.
- [ ] Listener/emitter data validates and round-trips through RON.
- [ ] Parented emitters/listeners use world rather than local transforms.
- [ ] Listener selection is deterministic and handles no-listener/multiple-listener cases.
- [ ] 3D playback changes position relative to the active listener; 2D playback remains non-spatial.
- [ ] Looping emitters do not restart on each frame.
- [ ] Disable, clip change, entity despawn, scene unload, and application shutdown release voices.
- [ ] Missing/unloaded/wrong-kind audio resources are reported safely.
- [ ] Existing non-audio application entry points remain device-independent.
- [ ] CI passes Ubuntu, Windows, and Mesa jobs; user confirms the integrated spatial showcase is audible and behaves correctly.

## 10. Explicit non-goals

Streaming music, Doppler, acoustic occlusion, reverb, audio middleware/editor, split-screen multi-listener mixing, dynamic audio graph authoring, and advanced audio effects are not required to complete this milestone. They may be evaluated after the initial scene integration is stable.

**Current status:** 9.2.1–9.2.3 are accepted and documented. The next active implementation is Phase 9.3 VFX contracts and CPU particle simulation. The remaining audio asset-resolution and physical spatial-audio showcase work is intentionally deferred to the integrated Phase 9.7 milestone; it is not silently marked complete.


## 9.2.1 implementation checkpoint — 2026-12-24

The first implementation slice is committed:

- `crates/zyne-scene/src/audio.rs`: backend-neutral `AudioEmitter`, `AudioListener`, `AudioSpatialMode`, and emitter settings validation.
- `SceneEntityDocument`: optional audio components use Serde defaults; document validation rejects invalid emitter numeric settings.
- `Scene`: ECS-backed audio component attach/query/remove methods and persistence through `to_document` / `from_document` / RON.
- Regression tests cover RON round-trip, legacy entity documents without audio fields, invalid serialized emitter values, ECS access/removal, and full scene-world round-trip.

Commits: `53d1091`, `2a117e3`, `c73d085`.

**Status:** source implementation committed; automated and user-local validation pending. 9.2.1 is not accepted until all gates pass.


## 9.2.1 CI validation update — 2026-12-24

- Latest implementation/style commit: `e52b63424123c9b14a40edb33389d68f9dd93dd4`.
- CI #1685 passed Ubuntu, Windows, and Mesa lavapipe ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51543349136)).
- Earlier CI attempts exposed formatting and test-fixture/import issues; these were corrected before the successful run.
- User-local validation on 2026-12-24: formatting, strict locked Clippy, workspace tests (535 passed, 0 failed, 3 ignored), workspace check, and diff check all passed.
- **Status: ACCEPTED.** The user confirmed all five local gates passed after pulling `a44bcca52827b0b701a4100de0a5054779f10e5a`.


## 9.2.2 spatial backend implementation checkpoint — 2026-12-24

The first backend slice is now pushed to main:

- Added validated ZYNE-owned `AudioListenerPose` and `AudioSpatialSettings` value types. Listener quaternions are finite, non-zero, and normalized; attenuation distances are finite, positive, and strictly ordered.
- Added a persistent single Kira listener owned by `AudioEngine`. Runtime listener selection can update this listener's world pose without recreating spatial tracks or restarting voices.
- Added spatial playback using a Kira spatial sub-track per 3D voice. Each voice retains both the sound handle and its spatial track so position can be updated and the track can be released with the voice.
- Kept 2D playback on the existing non-spatial manager path. A 2D voice rejects spatial-position updates with a typed error.
- Configured Kira listener and sub-track capacities from the ZYNE voice budget.
- Re-exported the new public contracts through `zyne-runtime`; Kira types remain private to `zyne-audio`.

Implementation commits:
- `e35d653` — workspace glam dependency.
- `158eea8` — audio crate dependency.
- `23efb1d` — lockfile update.
- `6399fc0` — listener and spatial settings contracts.
- `cecf444` — Kira spatial voice backend.
- `4dbcb0e` — runtime public re-exports.
- `1d62156` — spatial contract test imports.

**Status:** ACCEPTED after CI #1702 passed Ubuntu, Windows, and Mesa lavapipe. Device-independent tests cover listener quaternion normalization/rejection and spatial distance validation. Physical spatial playback remains part of the later integrated showcase.

**Next:** user pulls the latest `main` head and completes the five local validation gates. Do not start 9.2.3 until that local validation is confirmed.


## 9.2.2 CI acceptance update — 2026-12-24

- Latest implementation head: `e32d9ce1a95ee5c7fca35538d188cf779be9b3e7`.
- CI #1702 passed all three jobs: Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51551971204)). The workflow included formatting, strict Clippy, workspace tests/check, and headless lifecycle smoke on both desktop platforms.
- The final CI fixes included mutable spatial-track playback, boxing the Kira spatial track to keep the voice enum compact, and documentation formatting corrections.
- **Status: 9.2.2 ACCEPTED at the CI gate. User-local validation of this exact head remains pending.** Physical 3D positioning/listener behavior still requires the integrated spatial showcase in a later slice.


## 9.2.2 user-local final acceptance — 2026-12-24

- User confirmed all five local validation gates passed after pulling the latest `main`: formatting, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check`.
- Workspace tests reported **535 passed, 0 failed, 3 ignored**. The ignored tests require a headless GPU adapter; CI #1703 passed the Mesa lavapipe GPU regression job.
- CI #1703 passed Ubuntu, Windows, and Mesa lavapipe ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51553181769)).
- **9.2.2 is fully ACCEPTED.** This confirms local code validation, not yet the physical listening/behavior review of moving 3D emitters; that remains in 9.2.5 integrated showcase acceptance.
- **Next:** 9.2.3 runtime synchronization.

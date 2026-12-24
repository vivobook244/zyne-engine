# Phase 9.2.3 — Runtime Audio Synchronization

## Scope

This increment connects the backend-neutral audio components stored in `zyne-scene` to the audio runtime without making scene or asset crates depend on Kira or device handles.

## Ownership and API

- The game/application owns the initialized `AudioEngine`, `AssetRegistry`, and decoded `AssetCache<AudioClip>`.
- `SceneAudioData` provides a short-lived borrowed view of the active `Scene`, registry, decoded clip cache, and mutable audio engine.
- `SceneAudioSynchronizer` owns only the mapping from scene entity IDs to audio voice IDs and the last synchronized emitter configuration.
- `SceneAudioEngine` is an opt-in extension of `SceneEngine`; existing applications do not need to initialize an audio device.
- `Application::run_scene_with_audio` installs the scene-audio update hook. Existing application entry points remain unchanged.

## Synchronization behavior

- The listener with the highest enabled priority is selected. Equal priorities retain the first entity in scene iteration/creation order. With no valid listener, the backend receives its default pose.
- Listener and emitter positions are resolved from world transforms, including parent transforms.
- 2D and 3D emitters are supported, with both looping and one-shot playback.
- A decoded clip must be resident in the supplied typed audio cache and registered as `ResourceKind::Audio`. Missing, unloaded, or mismatched resources stop any previous voice and are retried on later updates.
- Clip, loop mode, spatial mode, attenuation settings, or asset revision changes restart the voice. Gain changes update the active voice volume without restarting it.
- A completed one-shot is not automatically replayed every frame. A configuration or asset revision change creates a new playback.
- Disabled, removed, or otherwise stale emitters are stopped. Switching scenes clears voices tracked for the previous scene.

## Lifecycle boundary

The synchronizer exposes `stop_all` for explicit cleanup. Applications should call it when they need deterministic voice cleanup before releasing or replacing the audio engine. The opt-in application hook performs synchronization during the frame update; applications still own audio device initialization, decoded asset loading, and engine shutdown policy.

## Validation boundary

CI verifies formatting, strict Clippy, workspace tests/check, the headless audio lifecycle example, and existing Mesa GPU regressions. The runtime synchronization increment does not itself prove physical 3D spatial playback or acoustic quality; those are reserved for the integrated audio/VFX showcase and user listening validation.

## Status

**Status: ACCEPTED — 2026-12-25.** CI #1724 passed on Ubuntu, Windows, and Mesa lavapipe. The user confirmed all five local validation gates passed on Kali Linux: formatting, strict locked workspace Clippy, locked workspace tests (**535 passed, 0 failed, 3 ignored**), locked workspace check, and `git diff --check`. The two workspace metadata warnings (`authors` and `repository`) are non-fatal. Physical 3D spatial playback and acoustic quality remain deferred to the integrated audio/VFX showcase.

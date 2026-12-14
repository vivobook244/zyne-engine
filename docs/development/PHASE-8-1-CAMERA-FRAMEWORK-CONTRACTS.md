# Phase 8.1 — Camera Framework Contracts

**Date:** 2026-12-14  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Source audit head:** `38760d021ff01dd7541790d48d4be72db5ef9df0`  
**Status:** DESIGN COMPLETE — EXISTING CONTRACTS RETAINED; NO NEW CAMERA ABSTRACTION.

## Decision

The current ownership model is sufficient for the Phase 8 camera foundation:

- Game code owns its controller state and decides when/how to update it.
- A controller produces a validated renderer-neutral `zyne_math::Camera3d`.
- The game exposes the current viewport camera through `Engine::camera(context, aspect_ratio)`.
- The runtime supplies the current surface aspect ratio and consumes the returned camera for rendering.

Do not add a camera entity, handle, registry, active-camera collection, rig trait, or generic controller abstraction in 8.1. There is no demonstrated lifecycle or multi-camera requirement that justifies those APIs. Camera selection remains the responsibility of the game implementation; a game can select which existing controller's camera value to return.

## Source findings

### Camera value — `crates/zyne-math/src/camera.rs`

- `Camera3d` is a validated value containing position, target, up direction, vertical FOV, aspect ratio, and near/far clip planes.
- Construction rejects non-finite values, invalid FOV/aspect/clip planes, and degenerate view/up directions.
- `set_aspect_ratio` validates before mutating, so invalid resize values do not corrupt the stored camera.
- View, projection, and view-projection matrices are derived from the validated value.

### Controller ownership — `crates/zyne-runtime/src/camera_controller.rs` and `third_person_camera.rs`

- `OrbitCameraController` and `ThirdPersonCameraController` own their own state and return `Camera3d` values.
- Both expose aspect-ratio-aware camera construction; the third-person controller also supports an explicit viewport ratio without mutating its stored ratio.
- Both are renderer-neutral and exported from `zyne-runtime`.
- Their existing public APIs are sufficient for the current single-active-camera game callback. They do not need a shared trait merely to return the same value type.

### Runtime integration — `crates/zyne-core/src/engine.rs` and `crates/zyne-runtime/src/application.rs`

- `Engine::camera` is optional and has a default implementation returning `None`, preserving existing engine implementations.
- The runtime computes the current surface aspect ratio and calls `engine.camera(context, aspect_ratio)` for the frame's render camera.
- If the surface height is zero, camera construction is skipped for that frame.
- `on_pre_fixed_update_with_input` remains the appropriate once-per-frame hook for synchronizing frame-sampled camera input before zero or more fixed ticks. No callback ordering change is required for 8.1.

## Existing regression coverage

- `zyne-math` camera tests cover projection validity, degenerate bases, near/far depth mapping, view/projection matrices, aspect-ratio scaling, and transactional aspect-ratio updates.
- Orbit-controller tests cover camera construction, orbit, zoom limits, invalid-input rollback, and pan.
- Third-person tests cover moving targets and target offset, pitch limits, look input, zoom limits, horizontal movement basis, invalid target/aspect behavior, configuration validation, and wrapped camera errors.
- The runtime call site directly confirms per-frame viewport aspect-ratio delivery and the zero-height guard.
- The default `Engine::camera` implementation preserves source compatibility for engines that do not provide a camera.

No additional API or test was warranted by this contract review. The identified missing behavior—temporal follow smoothing and camera obstruction—is a separate 8.2 capability gap and must be addressed there with dedicated deterministic tests and a suitable physics spatial query.

## Contract retained for later subphases

1. Game code owns camera-controller state.
2. Controllers produce validated `Camera3d` values.
3. `Engine::camera` is the single runtime presentation seam for the current viewport.
4. The runtime supplies the current aspect ratio; controllers must not depend on renderer/window types.
5. Frame-sampled camera input is synchronized before fixed simulation when gameplay movement consumes its basis.
6. No camera registry, rig hierarchy, active-camera API, or forced controller unification without a concrete multi-camera/lifecycle requirement.

## Acceptance and next step

**8.1 DESIGN COMPLETE.** This is a source/test contract decision, not a code implementation or a claim that Phase 8 is complete. Existing APIs and regression coverage are retained unchanged.

**Next: 8.2 — Third-Person Follow & Obstruction.** Design the deterministic follow time-step semantics and the smallest physics spatial query needed for camera-to-target obstruction. Do not approximate obstruction with overlap events. Add unit tests before visual integration; physical-GPU acceptance remains required for visible camera behavior.

# Phase 8 — Camera & Gameplay Framework Architecture Audit

**Audit date:** 2026-12-14  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Audited source head:** `048d9a5c4d17257467fb77c074a6c6a0645a1086`  
**Status:** Architecture audit reconciled 2026-12-23; Phase 8.1 design complete; Phases 8.2–8.4 accepted; Phase 8.5 integrated regression and acceptance in progress. See [Phase 8.5 regression plan](PHASE-8-5-INTEGRATED-REGRESSION-DESIGN.md).

## 1. Purpose and scope

Phase 8 establishes reusable, renderer-neutral camera and gameplay foundations for multiple game genres (for example action, adventure, and RPG). It must not become a one-off extension of the controllable-character showcase.

The audit reuses existing runtime contracts wherever possible. It does not authorize speculative camera hierarchies, a general gameplay framework, or a physics-engine rewrite. Each implementation slice must be justified by a concrete capability gap and a regression test.

## 2. Existing architecture

### 2.1 Camera math

- `zyne_math::Camera3d` is a validated perspective-camera value containing position, target, up, vertical field of view, aspect ratio, and clip planes.
- It provides view, projection, and view-projection matrices and validates finite parameters, aspect ratio, clip planes, and degenerate view/up directions.
- It is renderer-neutral and currently represents one perspective camera configuration; it is not a camera entity, persistent camera rig, or active-camera registry.

Source: `crates/zyne-math/src/camera.rs`.

### 2.2 Runtime camera controllers

- `OrbitCameraController` supports right-drag orbit, middle-drag pan, scroll zoom, aspect-ratio updates, and transactional state updates after camera validation.
- `ThirdPersonCameraController` supports a moving world-space target, configurable target offset, right-drag look, scroll zoom, pitch/distance limits, and horizontal movement basis vectors.
- Both controllers are renderer-neutral and exported by `zyne-runtime`.
- The third-person controller currently computes a direct target-follow camera. It has no temporal follow smoothing, collision/obstruction correction, shoulder/aim offset mode, or transition/blending contract.
- Camera input is consumed from `InputState`; the controllers do not own the platform event loop or viewport lifecycle.

Sources: `crates/zyne-runtime/src/camera_controller.rs`, `crates/zyne-runtime/src/third_person_camera.rs`.

### 2.3 Runtime ownership and lifecycle

- `Engine::camera(context, aspect_ratio)` returns an optional `Camera3d` for the current viewport. The runtime supplies the current aspect ratio; `None` retains the renderer's built-in default camera.
- Camera controller state remains owned by the game/engine implementation. The runtime does not currently expose a camera handle, camera entity, active-camera collection, or camera-rig lifecycle.
- `Engine::on_pre_fixed_update_with_input` runs once per frame before zero or more fixed updates. It exists specifically to synchronize frame-sampled input before fixed simulation consumes derived state.
- `on_fixed_update_with_input` and `on_update_with_input` provide input at fixed and variable rates respectively.
- The controllable-character integration can use the runtime-owned `PhysicsWorld` during its fixed update and receives overlap events after the physics step.

Sources: `crates/zyne-core/src/engine.rs`, `crates/zyne-runtime/src/application.rs`, `crates/zyne-runtime/src/scene_physics.rs`.

### 2.4 Character movement integration

- `CharacterMovementFrame` accepts a horizontal forward/right basis, input, and fixed delta time.
- `ThirdPersonCameraController` exposes `movement_forward()` and `movement_right()`, so camera-relative movement can be composed without a second camera math implementation.
- Phase 7.7.5 synchronized camera input before the fixed-update catch-up loop. The documented timing trade-off remains: fixed movement uses the latest frame-sampled camera yaw, so it does not reconstruct sub-frame camera yaw history.
- The current integration is sufficient for the accepted showcase. A broader camera/gameplay contract should not change this ordering without tests for zero fixed ticks, multiple fixed ticks, focus loss, and direction changes.

Sources: `crates/zyne-runtime/src/character_movement.rs`, `crates/zyne-runtime/examples/controllable_character_showcase.rs`, `crates/zyne-core/src/engine.rs`, Phase 7.7.5 checkpoint.

### 2.5 Physics and interaction extension points

- `zyne-physics` currently provides deterministic AABB overlap/trigger detection and bounded axis-separated kinematic movement against solid AABBs.
- `PhysicsWorld` exposes overlap events and kinematic movement; the audited public API does not expose a raycast, shape cast, or general spatial query suitable for camera obstruction or arbitrary target picking.
- `ScenePhysicsEngine` receives overlap transitions after each physics step. This is a useful event extension point, but overlap events alone do not define an interaction target-selection or action-execution contract.
- Phase 8.4 now provides a reusable proximity interaction interface in `zyne-runtime`: game-owned candidate availability, persistent entity identity, composed world-position selection, deterministic UUID tie-breaking, and stale-target-safe game-owned dispatch. See [Phase 8.4 implementation](PHASE-8-4-GAMEPLAY-INTERACTION-DESIGN.md).

Sources: `crates/zyne-physics/src/lib.rs`, `crates/zyne-runtime/src/scene_physics.rs`, `crates/zyne-runtime/src/scene_renderer.rs`.

## 3. Concrete gaps

1. **Camera temporal behavior:** third-person follow is immediate. There is no configurable damping/smoothing contract or regression coverage for stable follow under target movement.
2. **Camera obstruction:** no public ray/shape query is available to keep a third-person camera from clipping through solid geometry. AABB overlap alone does not provide the required camera-to-target sweep semantics.
3. **Camera modes and transitions:** there is no reusable active-mode/transition contract for switching between gameplay follow, aim/shoulder, and inspection/orbit views.
4. **Gameplay interaction:** the minimal proximity target-selection and dispatch contract is implemented in Phase 8.4. Raycast/line-of-sight and screen-center picking remain unsupported and explicitly out of scope.
5. **Acceptance coverage:** current camera unit tests cover controller math/input/configuration, and Phase 7 showcase tests cover camera-relative movement ordering. They do not yet cover obstruction, temporal follow behavior, mode transitions, or gameplay interaction.

These are capability gaps, not claims that the existing controllers are defective.

## 4. Proposed minimal implementation sequence

The following is the agreed planning scope. Subphases remain planned until their individual designs and acceptance criteria are reviewed before implementation.

### 8.1 — Camera Framework Contracts

- Define the smallest renderer-neutral contract needed to represent camera controller state and produce a validated `Camera3d` for a viewport.
- Clarify ownership: game code owns camera state; runtime consumes the resulting camera value. Do not introduce a camera entity/registry unless a concrete use case requires it.
- Preserve `Engine::camera`, `OrbitCameraController`, and `ThirdPersonCameraController` compatibility.
- Tests: aspect-ratio/resize behavior, invalid camera rollback, active camera selection if and only if selection is introduced, and compatibility with existing runtime callbacks.

### 8.2 — Third-Person Follow & Obstruction

- Add configurable temporal follow behavior with deterministic time-step semantics.
- First design and test the minimal physics spatial query required for camera obstruction; do not approximate it using overlap events.
- Resolve camera placement against solid geometry while preserving a valid look-at target and safe minimum distance.
- Tests: stationary and moving targets, large/small delta behavior, wall approach/retreat, corners, no-hit path, invalid query input, and deterministic results.
- Acceptance: physical-GPU showcase with the character moving beside walls and around corners; verify no visible camera clipping or unstable snapping.

### 8.3 — Camera Modes & Aim

- Add a small, explicit mode/transition contract only after 8.1 and 8.2 establish the state and update semantics.
- Initial target modes: third-person follow and aim/shoulder view. Keep orbit/inspection behavior available through the existing orbit controller.
- Tests: mode changes, transition interruption/reversal, input ownership, and stable camera-relative movement during aim transitions.
- Acceptance: physical-GPU mode switching and aim movement showcase.

### 8.4 — Gameplay Interaction — ACCEPTED (2026-12-23)

- Accepted renderer-neutral proximity selection and game-owned dispatch in `zyne-runtime`; see [Phase 8.4 acceptance tracker](PHASE-8-4-GAMEPLAY-INTERACTION-DESIGN.md).
- Candidate availability remains game-owned; runtime validates persistent identity, world position, range, nearest-target selection, deterministic UUID tie-breaking, and liveness immediately before dispatch.
- Ten runtime unit tests, two public-API integration tests, and two showcase regression tests are present. Latest-head user-local validation passed (523 passed, 0 failed, 3 ignored), and CI #51256729744 passed Ubuntu, Windows, and Mesa lavapipe.
- The user confirmed physical-GPU showcase acceptance. Raycast/line-of-sight and screen-center picking remain out of scope.

### 8.5 — Integrated Regression & Acceptance — IN PROGRESS

- Audit and reuse the existing callback-order, zero/multiple fixed-tick, focus-loss, perspective-handoff, mode-transition, obstruction/recovery, movement-basis, and entity-lifecycle regressions.
- Add cross-system integration tests that compose camera-relative movement, follow-camera updates, proximity selection, game-owned dispatch, and despawn; also compose Third Person/OTS Aim obstruction and recovery.
- Preserve Phase 7 movement/animation ownership and the Phase 8.1–8.4 public contracts.
- Complete the physical-GPU integrated showcase matrix in [Phase 8.5 regression plan](PHASE-8-5-INTEGRATED-REGRESSION-DESIGN.md).

## 5. Explicit non-goals

- No full rigid-body physics solver, gravity/impulse simulation, mesh collision, or general-purpose physics rewrite.
- No camera editor, cinematic sequencer, split-screen system, network replication, or multiplayer camera authority.
- No full gameplay framework for inventory, dialogue, quests, abilities, or UI.
- No forced unification or replacement of the existing orbit and third-person controllers.
- No camera entity/registry or generic plugin architecture without a concrete requirement.
- No changes to Phase 7's accepted character movement/animation contracts as part of this audit.

## 6. Collaboration and acceptance gates

- Work on `main`; do not create a branch unless explicitly requested.
- Preserve the user's local uncommitted `Cargo.lock`, Vuena Knight GLB, and audit text files. Repository documentation work must not ask the user to discard or overwrite them.
- Check the latest GitHub Actions run before starting the next implementation slice. If CI is running, wait; if red, fix it before unrelated work.
- After each code slice, require CI success and user-reported local gates: `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace`, `cargo check --locked --workspace`, and `git diff --check`.
- Require physical-GPU validation for visible camera behavior changes. Do not claim local validation until the user reports it.
- Phase 8 remains in progress until each subphase's tests and applicable visual acceptance are recorded.

## 7. Phase 8 progress and immediate next task

**8.1 — Camera Framework Contracts: DESIGN COMPLETE (2026-12-14).** The existing game-owned controller state, validated `Camera3d`, and `Engine::camera(context, aspect_ratio)` contract are retained. No new camera entity, registry, rig, handle, or generic controller abstraction is justified. See [Phase 8.1 contract decision](PHASE-8-1-CAMERA-FRAMEWORK-CONTRACTS.md).

**8.2 — Third-Person Follow & Obstruction: ACCEPTED (2026-12-16).** Final code head `ff2e6092f11d4a986795a16a48b18a4d25c39580`; CI #1398 succeeded on Ubuntu, Windows, and Mesa lavapipe. User-local validation passed (474 passed, 0 failed, 2 ignored; formatting, strict Clippy, workspace check, and diff check also passed). The user confirmed all six physical-GPU checks for orbit repositioning, obstacle avoidance, smooth recovery, and zoom while obstructed. See [Phase 8.2 acceptance](PHASE-8-2-THIRD-PERSON-FOLLOW-OBSTRUCTION-DESIGN.md).

**8.3 — Camera Modes & Aim: ACCEPTED (2026-12-23).** The user confirmed the full three-perspective physical-GPU showcase matrix. See [Phase 8.3 tracker](PHASE-8-3-CAMERA-MODES-AIM.md) and [perspective architecture decision](PHASE-8-3-CAMERA-PERSPECTIVES-DESIGN.md).

**8.4 — Gameplay Interaction: ACCEPTED (2026-12-23).** The user confirmed the physical-GPU interaction showcase passed. Latest-head local validation reported 523 passed, 0 failed, and 3 ignored; CI and documentation closure commits passed Ubuntu, Windows, and Mesa lavapipe.

**8.5 — Integrated Regression & Acceptance: IN PROGRESS.** The existing regression inventory and acceptance matrix are recorded in [the Phase 8.5 plan](PHASE-8-5-INTEGRATED-REGRESSION-DESIGN.md). Cross-system public-API integration tests are complete at code head `048d9a5`; both tests passed. CI #51262205521 passed Ubuntu, Windows, and Mesa lavapipe. Next: user-local five-gate validation, then the physical-GPU integrated showcase matrix. Phase 8 remains in progress.

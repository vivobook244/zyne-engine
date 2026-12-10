# Phase 7.6 — Controllable Character Showcase

**Status:** PHASE 7.6 ACCEPTED — 7.6.1–7.6.5 complete (2026-12-10).  
**Branch:** `main`  
**Baseline:** `15b405d7ff2eeba004e96465798948e1cd051192`  
**Started:** 2026-12-09

## Goal

Deliver one runnable, visually reviewable engine example in which a third-person character is controlled by keyboard input, moves through the existing collision system, and plays animation states driven by measured movement facts.

The showcase must exercise the public runtime API. It must not duplicate the input system, physics world, imported-model animation controller, or character animation state machine.

## Existing capabilities to reuse

- `InputState`: held and edge-triggered keyboard state, including focus-loss reset.
- `PhysicsWorld::resolve_kinematic_motion`: swept axis-separated movement against stationary solid AABB colliders; trigger colliders do not block.
- `ScenePhysicsEngine`: fixed-tick scene physics callback and overlap events.
- `SceneCharacterAnimationEngine`: variable-tick animation state selection and playback from caller-owned `CharacterMovementSnapshot` values.
- `SceneAnimatedModelEngine`: imported model binding, asset, pose, material, and rendering integration.
- `OrbitCameraController`: existing orbit behavior; it is not a substitute for a character-follow camera.
- `Transform3d`: validated transform updates.

## Scope and implementation slices

### 7.6.1 — Character movement controller

Implement a reusable, renderer-neutral character movement controller in `zyne-runtime`.

Responsibilities:
- Consume held movement input on the fixed simulation tick.
- Produce normalized horizontal movement so diagonal input does not increase speed.
- Support configurable walk/run speeds and a configurable jump impulse and gravity.
- Integrate vertical velocity using the fixed delta.
- Resolve requested displacement through the existing `PhysicsWorld::resolve_kinematic_motion` API.
- Detect grounded state using collision-resolved downward contact probing; do not infer grounded from vertical velocity alone.
- Permit jumping only when grounded; use edge-triggered jump input to avoid repeated jumps while Space is held.
- Return an immutable `CharacterMovementSnapshot` containing horizontal speed, grounded state, vertical velocity, and jump request for the existing animation state machine.
- Validate configuration and delta-time inputs; reject non-finite values without partially mutating controller or scene state.
- Keep movement and physics independent from animation playback and rendering.

Initial control contract:
- `W/A/S/D`: horizontal movement.
- `Left Shift`: run modifier.
- `Space`: jump (edge-triggered).
- Movement direction is supplied in world space by the caller; camera-relative direction calculation remains a camera/controller responsibility.

Non-goals:
- Rigid-body dynamics, impulses, slopes, step climbing, capsule/mesh collision, moving-platform carry, root motion, networking, and character-controller editor tooling.
- Do not change existing `PhysicsWorld` collision semantics merely to simplify the character controller.

### 7.6.2 — Third-person follow camera

Add a camera controller that follows a target position with configurable offset/distance, mouse-look, zoom, pitch limits, and stable aspect-ratio updates. It must not require a physics or renderer dependency.

### 7.6.3 — Combined physics and animated-model runtime

Provide one coherent application entry point or equivalent public integration that preserves fixed-tick movement/physics ordering and variable-tick animation updates while rendering imported animated models with materials and textures.

The implementation uses a combined `SceneControllableCharacterEngine` contract, composed from the existing `ScenePhysicsEngine` and `SceneCharacterAnimationEngine` contracts, plus `Application::run_scene_with_controllable_characters`.

The combined lifecycle must:
1. Consume input and update character movement during fixed updates through the engine callback.
2. Apply collision-resolved transforms and establish ground contact before returning from that callback.
3. Step overlap detection and deliver physics events immediately after the callback.
4. Keep the engine-owned movement snapshots aligned with the fixed-tick transforms; the animation integration consumes them after variable update.
5. Advance character state selection and animation playback after the variable update.
6. Render imported animated models with materials, textures, and the engine's current camera.

Preserve existing entry points and their behavior. The combined contract does not own or duplicate per-character movement controllers; the game engine owns those controllers and snapshot storage.

### 7.6.4 — Controllable character showcase

Add a runnable example with a character asset containing explicitly mapped Idle, Walk, Run, Jump, and Fall clips; a ground plane; solid obstacles; a third-person follow camera; and on-screen or logged controls.

The showcase asset must have a clear license/redistribution basis documented in the repository. Do not map absent clips silently or claim Jump/Fall visual acceptance using another animation.

### 7.6.5 — Regression and acceptance

CPU tests must cover:
- Walk/run speed selection and diagonal normalization.
- Jump edge-triggering, held-key behavior, and landing/re-jump.
- Gravity, falling, grounded detection, and vertical collision resolution.
- Wall blocking and wall sliding through the existing physics API.
- Invalid delta/configuration rollback.
- Independent controller instances and despawn cleanup.
- Movement snapshots selecting the correct animation states.
- Runtime ordering and failure behavior for the combined lifecycle.

Visual acceptance on a real GPU must verify:
- Character visibly responds to movement input.
- Walk/run animation matches movement speed.
- Jump/Fall animation plays at the correct time and returns to locomotion on landing.
- Character remains grounded on the floor and cannot pass through solid obstacles.
- Camera follows and orbits without losing the character.
- Resize and focus-loss behavior remain stable.

## Design constraints

- Keep the runtime modular; no monorepo or Docker changes.
- Reuse existing public APIs where possible; add narrowly scoped APIs only where the integration contract requires them.
- Movement/physics owns movement facts. The Phase 7.5 animation state machine only selects and plays clips.
- Do not add cross-fade until a mathematically safe pose blending contract exists.
- No new Git branch unless explicitly requested.
- A slice is complete only after CI is green and the user confirms the required local validation. Visual slices additionally require user visual acceptance.

## Current checkpoint

- [x] Repository baseline and existing subsystem audit.
- [x] User approved using a new five-clip character asset.
- [x] Record Phase 7.6 architecture and acceptance contract.
- [x] Implement 7.6.1 character movement controller; CI and user-confirmed local validation accepted at `b3974ec`.
- [x] Implement 7.6.2 third-person follow camera; CI #1193 and user-confirmed local validation accepted at `83f30ea`.
- [x] Implement 7.6.3 combined runtime integration; CI #1199 and user-confirmed local validation accepted at `e1bd46c`.
- [x] Complete 7.6.4 controllable character showcase; implementation commits currently include `193740a`, `414d8f8`, `68b5f01`, `3375ac0`, `979f41f`, `91e4e2a`, `c170b74`, `cc208b4`, `e0d21da`, `a17d520`, `79e0e70`, `a2b0c21`, `77abbce`, `ac64e6d`, `8bfe51a`, `8dbfc4a`, `52f66e3`, `570c959`, `85b278d`, and `fbc200b`.
- [x] Complete 7.6.5 regression and acceptance; CI #1267 and user-confirmed local validation passed.

### 7.6.4 implementation checkpoint — 2026-12-10

The showcase example is now authored at `crates/zyne-runtime/examples/controllable_character_showcase.rs`. It composes the existing movement controller, the third-person follow camera, the combined physics/animation lifecycle, an imported animated character, a generated arena, solid obstacle colliders, and explicit five-state clip lookup. Startup rejects missing or ambiguous clips.

The selected asset is the Vuena Knight from `Vuena/free-low-poly-characters-cc0`, pinned by the setup script to `GLB/blocky_03_knight.glb`. The upstream repository documents a 22-bone Mixamo-named skeleton and ten clips, including exact `idle`, `walk`, `run`, `jump`, and `fall` names, under CC0 1.0. Source: https://github.com/Vuena/free-low-poly-characters-cc0. The binary is not checked into the repository. `scripts/download_controllable_character_asset.sh` downloads the raw GitHub GLB and checks its GLB magic header.

A runtime integration gap was closed to let the movement callback borrow the same `PhysicsWorld` instance that the application steps immediately afterward. `ScenePhysicsEngine::on_fixed_update_with_scene_and_physics` defaults to the previous callback for compatibility, and both physics-enabled application entry points now invoke it.

Character state transitions now set explicit playback loop modes: Idle/Walk/Run/Jump loop, while Fall is a one-shot. A regression test covers those mode changes.

**Validation state:** the user reported workspace tests and `cargo check` pass (graphics 69 passed / 2 ignored; runtime 162 passed; all other suites and doctests passed), but local `cargo fmt` found one remaining formatting change and Clippy found one redundant closure. Both are corrected in `8dbfc4a`. The first asset URL returned HTTP 404; the setup now uses the verified raw GitHub path for Vuena Knight (`fbc200b`). CI #1232 is running. User-local validation against these latest commits and physical-GPU visual review are still pending. Do not mark 7.6.4 complete until the five clip names are confirmed by the actual imported asset, all workspace gates pass, and the user reviews movement, collisions, animation, camera, resize, and focus-loss behavior.



## 7.6.4 — Movement-feel follow-up (2026-12-10)

- Implementation commit: `c7ba7dbfdc481891e986fe726a71134715c7fedd`.
- Falling acceleration now uses a configurable `fall_gravity_multiplier` (default `2.0`), applied only when vertical velocity is non-positive. Ascending gravity and jump impulse remain unchanged.
- Character facing updates in the variable-frame `on_update_with_input` callback, after camera input is processed. The fixed-tick callback remains responsible for movement, collision, and movement snapshots; rotation no longer advances only at the fixed physics cadence.
- Added regression tests for distinct ascent/descent acceleration and rejection of invalid multiplier values.
- CI #1247 was queued at checkpoint time. User-local validation and physical-GPU review are pending; do not mark Phase 7.6.4 accepted from implementation presence alone.
- Next: verify green CI, then user pulls the exact head and runs local formatting, strict Clippy, workspace tests/check, and diff check. Re-test the showcase jump/fall and continuous direction changes before adjusting tuning values or closing 7.6.4.


### 7.6.4 — Movement-feel follow-up: CI result (2026-12-10)

The implementation and subsequent corrections are now validated by GitHub Actions on the exact current `main` head, `9a53a3028ebca9947ab00907fd77f05cda5daace` (`9a53a30`). The correction commits are `76b8adb`, `b3e4751`, and `9a53a30`; they fix the config initializer placement, Rustfmt import order, and an obsolete fixed-tick facing calculation respectively.

- GitHub Actions Rust CI #1251: **SUCCESS** on Ubuntu, Windows, and Mesa lavapipe GPU pixel regression jobs. [View run #1251](https://github.com/vivobook244/zyne-engine/actions/runs/48508099801).
- This supersedes the earlier pending/failed CI references (#1247 and #1249) for the movement-feel implementation.
- User-local validation on this exact head is still pending. Physical-GPU visual acceptance of falling speed and continuous turning is also pending.
- **Next:** user pulls `main` using `git pull --ff-only`, runs formatting, strict locked Clippy, locked workspace tests/check, and `git diff --check`; after those pass, re-test jump/fall and direction changes in the showcase. Do not mark Phase 7.6.4 accepted until local gates and visual acceptance are confirmed.


## 7.6.4 — User acceptance (2026-12-10)

The user confirmed the latest local workspace validation passed and visually accepted the showcase movement-feel corrections: falling after a jump is now appropriately responsive, and facing rotation while walking and changing direction is smooth.

- GitHub Actions CI #1253 passed on the documented implementation head across Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions.
- The user pulled the latest documentation/code head and reported successful local formatting, strict locked Clippy, locked workspace tests, locked workspace check, and `git diff --check`.
- The user explicitly confirmed the physical-GPU showcase now feels smooth.
- **7.6.4 ACCEPTED.** This acceptance covers the showcase movement-feel review; the broader 7.6.5 regression checklist remains in progress.

## 7.6.5 — Regression audit (2026-12-10)

The first regression expansion is implemented at `b540859c0f7ef44022b7ca1912e5563b2c46f410` (`b540859`). Formatting-only follow-ups (`20b3ced`, `1ebcf60`, `4aa8d1f`) corrected the initial Rustfmt failures. Controller-level coverage now includes:
- Configured walk and run speeds, including actual scene displacement.
- A complete jump, collision-grounded landing, key release, and subsequent re-jump.
- Solid-wall blocking and diagonal movement sliding along the wall.
- Independent grounded/jump state for two controllers in one scene.
- Safe rejection of updates targeting a despawned character without mutating controller state.

Existing tests continue to cover normalized diagonal movement, edge-triggered jump while held, gravity ascent/descent, invalid configuration, and invalid delta rollback. GitHub Actions run #1261 has passed Ubuntu and Windows workspace validation, including strict Clippy, workspace tests, workspace check, and runtime smoke validation. The Mesa lavapipe GPU regression job is still running. User-local validation and combined runtime ordering/failure coverage remain pending; do not accept 7.6.5 yet.


## 7.6.5 — Combined runtime ordering and failure regressions (2026-12-10)

A second regression batch adds tests in `crates/zyne-runtime/src/application.rs`:
- `controllable_character_callbacks_preserve_fixed_physics_and_animation_order`: verifies each fixed movement callback is followed by the physics step and overlap-event delivery, then variable update precedes character animation.
- `fixed_movement_failure_skips_physics_events_and_character_animation`: verifies a failed movement callback prevents the physics/event and animation stages from running.
- `character_animation_failure_prevents_render_extraction`: verifies render extraction does not run after character animation update fails.

Implementation commit: `6ece4973615dcfdb4c16833bf6cb8506f9250655`; Clippy/type correction: `70e1cd717c64e5f645685098b5b924fa286555f8`. GitHub Actions #1267 has passed Ubuntu validation; Windows validation and Mesa lavapipe GPU regressions are still in progress. User-local validation remains pending.


## 7.6.5 — Final regression and acceptance record (2026-12-10)

The final combined-runtime regression batch is implemented and accepted.

- Added tests in `crates/zyne-runtime/src/application.rs` for fixed movement → physics step → overlap events → variable update → character animation ordering, movement-failure short-circuiting, and animation-failure prevention of render extraction.
- Implementation and correction commits include `6ece497`, `50c7e4b`, `e4d3172`, and `70e1cd7`.
- CI #1267 passed all three jobs: Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48517382328)).
- User pulled the documentation/code head `db591dd` and confirmed all local gates passed: formatting, strict locked Clippy, locked workspace tests (439 passed, 0 failed, 3 ignored), locked workspace check, and `git diff --check`.
- The user reported the showcase was safe/working. CI's software-GPU regression suite also passed.
- **7.6.5 ACCEPTED; PHASE 7.6 ACCEPTED.** No claim is made that unrelated character-controller capabilities outside the 7.6 contract are implemented.

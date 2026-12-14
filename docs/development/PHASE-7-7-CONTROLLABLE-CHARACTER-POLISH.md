# Phase 7.7 — Controllable Character Showcase Polish & Architecture Audit

**Status:** COMPLETED — 7.7.1–7.7.5 accepted (2026-12-14).  
**Branch:** `main`  
**Started:** 2026-12-10  
**Prerequisite:** Phase 7.6 accepted at `db591dd50db7ae61ed5f1cb7eacbac6603322275`.

## Goal

Audit the accepted controllable-character showcase and its public runtime APIs for first-frame lifecycle edge cases, predictable controller initialization, and clean separation of movement, physics, camera, and animation responsibilities. Fix only evidence-backed defects and add focused regressions. Do not expand this phase into a general-purpose character controller or editor framework.

## Working rules

- Keep all work on `main`; do not create branches unless explicitly requested.
- Check the current branch, working tree, and latest CI before every implementation slice.
- Preserve user-local modifications; never stage, reset, or discard unrelated changes.
- GitHub CI must be fully green on Ubuntu, Windows, and Mesa lavapipe before asking the user to pull.
- The user then runs the local gates:
  ```bash
  cargo fmt --all -- --check
  cargo clippy --locked --workspace --all-targets -- -D warnings
  cargo test --locked --workspace
  cargo check --locked --workspace
  git diff --check
  ```
- Do not claim visual acceptance from CI alone. If a slice changes visible behavior, request physical-GPU review and record the user's result.
- Update this tracker and `PHASE-CHECKPOINTS.md` at every accepted checkpoint.

## 7.7.1 — First-update grounded-state bootstrap

### Audit finding

A newly constructed `CharacterMovementController` starts without grounded history. Previously, its first update evaluated the edge-triggered Space input using the stored `grounded` flag before performing the downward contact probe. A jump edge received on the first update could therefore be ignored even if the entity spawned directly on a solid floor.

### Implementation

- Before consuming the first jump edge, when the controller has no grounded history and its vertical velocity is zero, perform a downward kinematic ground probe using the configured `ground_probe_distance`.
- Use the probe result to determine whether the first update may request a jump.
- Preserve airborne behavior: a character spawned above the floor must not jump merely because Space is pressed; gravity should begin acting normally.
- Keep the movement controller renderer-neutral and preserve the existing physics API and normal fixed-tick lifecycle.

### Regression coverage

- `jump_on_first_update_works_when_character_spawns_grounded`
- `first_update_does_not_allow_jump_when_character_spawns_airborne`

### Implementation and CI record

- Initial implementation: `7c19801b9df179d9cfc5cb5d4ba5f5fc65f44292`.
- Rustfmt correction: `80e550eb1740df6b69f5673e508b077758d6f480`.
- Final code commit: `fd03054317d9a91da36b24a98c9f95dfad48531f` (`fd03054`).
- GitHub Actions Rust CI #1272: **SUCCESS** on Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48523172390)).
- **Current gate:** user-local validation of the exact code/docs head is pending.
- **7.7.1 is not accepted** until local validation is confirmed.

## 7.7.2 — Controller/entity lifecycle isolation

### Audit finding

`CharacterMovementController` owns mutable per-character movement state (including vertical velocity and grounded history), while `update()` receives the target `SceneEntityId` on every call. Without an identity binding, accidentally reusing one controller for another live entity could carry the first character's movement state into the second character.

### Implementation

- Bind the controller to the entity on its first successful update.
- Reject subsequent updates targeting a different entity with `CharacterMovementError::ControllerEntityMismatch`, reporting the expected and actual entity IDs.
- Check the binding before scene mutation. A rejected cross-entity update leaves both controller state and the target entity transform unchanged.
- Keep controller ownership explicit: the controller remains a caller-owned per-character value; this change does not add a global registry or automatic entity-despawn subscription.
- Existing despawn handling remains covered by `despawned_character_is_rejected_without_mutating_controller_state`.

### Regression coverage

- `controller_rejects_a_different_entity_without_leaking_movement_state`
- Existing despawn regression: `despawned_character_is_rejected_without_mutating_controller_state`

### Implementation and CI record

- Initial implementation: `ce6eb8bf971548bf1941aeac8d333875ffdbd051` (CI caught a borrowed-frame lifetime issue).
- Borrowed-frame lifetime correction: `288ace7599d76913d484f2d4edc07cdfd0b4ad3d` (CI caught a Rustfmt layout difference).
- Final formatting correction: `415bb4e858bc5b0a14da5e32838f1ed121a22747` (`415bb4e`).
- GitHub Actions Rust CI #1278: **SUCCESS** on Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48698553739)).
- User-confirmed local validation at cb36b1e: fmt, strict locked Clippy, locked workspace tests (440 passed, 0 failed, 3 ignored), locked workspace check, and git diff --check all passed. The two workspace manifest metadata warnings (authors, repository) remain non-failing.
- **7.7.2 ACCEPTED.**

## 7.7.3 — Ground contact semantics

### Audit findings

- The configured ground probe defaults to 0.025 world units. The controller previously treated any downward probe result shorter than that distance as grounded and zeroed vertical velocity, but did not apply the probe's safe downward displacement. A character starting or landing within the probe tolerance could therefore remain suspended above a floor indefinitely.
- The physics resolver already defines the correct support contract: only compatible Solid colliders block kinematic movement; Trigger colliders and mutually incompatible collision filters are ignored. Ground probing uses this same resolver, so these are not independent support sources.
- Ground support is based on strict horizontal overlap during the vertical sweep. Partial overlap with a platform supports the character; after horizontal movement removes all overlap, the next ground probe reports airborne. Edge/corner-only touching does not provide a vertical support interval.

### Implementation

- When the post-movement probe confirms grounded state while returning a negative safe displacement, apply that displacement to the character transform. This settles the character at the physics resolver's existing contact skin instead of leaving it hovering within the probe tolerance.
- Preserve the existing KINEMATIC_CONTACT_SKIN, solid/trigger behavior, mutual collision-filter rules, and axis-separated movement resolver. No physics API or collision semantics are changed.
- If constructing or committing the snapped transform fails, restore the pre-update transform and return the existing typed error; controller state is committed only after the operation succeeds.

### Regression coverage

- ground_probe_snaps_a_nearby_character_down_to_contact_skin
- trigger_colliders_do_not_support_the_character
- incompatible_collision_filter_does_not_support_the_character
- walking_fully_off_a_platform_transitions_to_airborne

### Implementation and CI record

- Ground-contact correction: `bcd776c`.
- Platform fixture correction: `e63f890`.
- Rustfmt correction: `492bd21`.
- Clippy-driven helper extraction: `35190bb` (final code head).
- GitHub Actions #1286: **SUCCESS** on Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48702833463)).
- User-confirmed local validation passed all five gates (446 passed, 0 failed, 3 ignored), and physical-GPU review confirmed the character settles on the box, falls after leaving its edge, and lands on the lower floor.
- **7.7.3 ACCEPTED.**
## 7.7.4 — Input timing and focus-loss semantics

### Audit finding

Input reset on window focus loss previously released held keys and mouse buttons but retained pending press edges and accumulated scroll delta. A press queued immediately before focus loss could therefore remain visible as a fresh press to a later fixed update. Separately, jump input must remain edge-triggered when the runtime performs multiple fixed updates to catch up within one rendered frame.

### Implementation

- `InputState::reset()` now clears pending key-press edges, mouse-press edges, and scroll delta before converting held keys/buttons into release edges.
- Held inputs still become released on reset; the change does not alter ordinary press/release processing or the runtime frame lifecycle.
- Added a runtime regression that queues Space press followed by focus loss before fixed update and verifies the fixed update sees no press/held state and does see release.
- Added a controller regression proving one Space press launches only once across repeated fixed-update catch-up ticks.

### Regression coverage

- `reset_cancels_pending_press_edges_and_releases_held_inputs`
- `focus_loss_cancels_pending_press_before_fixed_update`
- `jump_edge_only_launches_once_across_fixed_update_catch_up`

### Implementation and CI record

- Input reset correction: `e3e200b`.
- Runtime focus-loss regression: `bf7adf4`.
- Fixed-update catch-up regression: `5eef21a`.
- Formatting corrections: `efc9dc7` and final `a5cea62`.
- GitHub Actions Rust CI #1293: **SUCCESS** on Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48715022146)).
- User-confirmed local validation at docs/code head `d806420`: all five gates passed (447 passed, 0 failed, 3 ignored); existing `Cargo.lock` and untracked Vuena Knight GLB were preserved.

**7.7.4 ACCEPTED.**

## Further audit queue

With 7.7.3 and 7.7.4 accepted, continue with a source-and-test audit before assigning another implementation slice:

1. Ground contact semantics — 7.7.3 accepted.
2. Input timing — 7.7.4 accepted.
3. Camera/character update ordering: camera-relative movement basis, facing smoothing, and frame/fixed-tick responsibilities; current showcase samples camera yaw on the preceding variable update for fixed movement, a one-frame timing trade-off not changed in this slice.
4. Animation snapshot consistency: source audit found movement facts use collision-resolved horizontal displacement and final grounded/jump state; no defect confirmed.
5. Public API ergonomics and error contracts: 7.7.5 found and fixed non-transactional orbit-camera state mutation on invalid camera construction; broader API audit remains open.

Each finding must include source evidence, an observable failure mode, and a minimal regression proposal. Do not implement speculative abstractions.

## Acceptance criteria

- All discovered defects in the agreed 7.7 scope have focused regressions.
- `cargo fmt`, strict locked Clippy, locked workspace tests/check, and `git diff --check` pass locally.
- CI is green on Ubuntu, Windows, and Mesa lavapipe.
- Any visible behavior change receives explicit user physical-GPU review.
- Detailed tracker and phase checkpoint index record exact commits, CI run, local evidence, and deferred items.

## Explicit non-goals

- Slopes, step climbing, capsule/mesh collision, moving-platform carry, root motion, networking, IK, retargeting, cross-fade, character-controller editor tooling, and a general-purpose gameplay framework.
- No external physics dependency or rigid-body solver.
- No changes to the existing collision semantics merely to simplify showcase behavior.

## 7.7.5 — Runtime consistency audit: ACCEPTED (2026-12-14)

### Final implementation scope

- Orbit-camera updates stage input-driven state and commit only after the candidate camera validates, preserving controller state on invalid input.
- Added `Engine::on_pre_fixed_update_with_input`, a default no-op callback invoked once before the fixed-update catch-up loop. The controllable-character showcase synchronizes its camera input and camera-relative movement basis through this callback, removing the stale camera-yaw timing observed when rotating and moving simultaneously.
- The callback runs once even when a rendered frame has no fixed tick, and runs before multiple fixed ticks when catch-up is required. Camera mouse delta and scroll are therefore consumed once per rendered frame, not once per fixed tick.
- No fixed timestep, physics algorithm, input edge semantics, facing interpolation, or transform interpolation behavior was changed by this synchronization slice.

### Regression coverage

- `invalid_orbit_drag_preserves_controller_state`
- `invalid_pan_preserves_controller_state`
- `pre_fixed_update_runs_once_when_frame_has_no_fixed_ticks`
- `pre_fixed_update_runs_once_before_multiple_fixed_ticks`

### Final evidence

- Camera transaction correction: `2d5634adc9c6b30c950c81cdf9c17cd18a3514c4`.
- Camera/movement pre-fixed synchronization and regressions: final code head `c7caf7364110508789e799e0efa704b1aa4d2a7b`; formatting-only follow-up `d768bc747339d93c3c3e4d05601f3fc6816eb46e`.
- GitHub Actions Rust CI #1326: **SUCCESS** on Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/49213079382)).
- User-confirmed local validation at `d768bc7`: formatting, strict locked Clippy, locked workspace tests, locked workspace check, and `git diff --check` passed. Test summary: **462 passed, 0 failed, 3 ignored**. The three ignored tests are GPU-dependent and were covered by the Mesa CI job.
- User-confirmed physical-GPU showcase checks all passed: walking while rotating the camera; running while rotating; jumping while changing camera direction; and landing then immediately walking in a new direction.

**7.7.5 ACCEPTED. Phase 7.7 COMPLETED.**

## Deferred scope

The Phase 7.7 audit did not introduce a general-purpose character controller, slopes/step climbing, moving-platform carry, root motion, networking, IK, retargeting, cross-fade, or editor tooling. These remain separate future design decisions.

## Next phase

Proceed to Phase 8 — Camera & Gameplay Framework with an architecture audit first. Inspect existing camera controllers, camera state ownership, input timing, character integration, and interaction/runtime extension points before defining implementation subphases. Do not duplicate the existing orbit and third-person camera APIs or introduce speculative abstractions.

## 7.7.5 — Runtime consistency audit (initial slice)

### Audit finding

OrbitCameraController::update() previously mutated yaw, pitch, pan target, zoom distance, and cursor history before validating the resulting Camera3d. Extremely large but finite cursor coordinates can overflow when converted to the controller's f32 calculations. In that case, update() returned an error after corrupting controller state.

### Implementation

- Stage all input-driven changes on a cloned controller.
- Build and validate the candidate camera before committing the staged controller state.
- On failure, preserve the prior controller state and return the existing CameraError.
- Keep the public API and valid-input behavior unchanged.

### Regression coverage

- invalid_orbit_drag_preserves_controller_state
- invalid_pan_preserves_controller_state

### Implementation and CI record

- Initial transactional implementation: c81129b.
- Rustfmt follow-ups: 3d24d99 and final 2d5634a.
- GitHub Actions #1298: SUCCESS on Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions (https://github.com/vivobook244/zyne-engine/actions/runs/48727794575).
- The first two CI attempts failed only on Rustfmt differences; the final CI-green head is 2d5634adc9c6b30c950c81cdf9c17cd18a3514c4.
- Local validation of this new head is pending. No physical-GPU visual acceptance is required for this internal error-path correction.

**Status: IMPLEMENTED; CI GREEN; LOCAL VALIDATION PENDING.**

## Current next step

User pulls the CI-green code and documentation commits on main, runs the five local gates, and reports the result. Preserve the pre-existing local Cargo.lock modification and the downloaded Vuena Knight asset; do not stage or discard them. After local validation, continue the remaining audit of camera/character update ordering and broader public API contracts; animation snapshot consistency has not shown a defect in the current source audit.

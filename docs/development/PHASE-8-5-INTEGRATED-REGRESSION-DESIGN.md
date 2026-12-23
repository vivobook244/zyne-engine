# Phase 8.5 — Integrated Regression & Acceptance

**Date:** 2026-12-23  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Status:** IN PROGRESS — EXISTING REGRESSION AUDIT COMPLETE; CROSS-SYSTEM INTEGRATION TESTS ADDED; CI GREEN; USER-LOCAL AND PHYSICAL-GPU ACCEPTANCE PENDING.

## Goal

Validate that the accepted Phase 8.1–8.4 camera and gameplay contracts remain coherent when used together. This is an integration and acceptance phase, not a new feature phase.

The work must preserve the existing ownership boundaries:
- Game code owns camera controller state, perspective selection, character facing, and gameplay policy.
- Camera controllers remain renderer-neutral and produce validated `Camera3d` values.
- Character movement remains fixed-tick and receives an explicit world-space movement basis.
- Runtime physics ordering remains fixed update → physics step → overlap events, with animation after variable update.
- Interaction candidate eligibility and action meaning remain game-owned; runtime dispatch revalidates persistent entity liveness.
- No new camera registry, global interactable registry, or generic gameplay framework.

## Audit: existing regression coverage

The following focused regression coverage already exists and should be reused rather than duplicated.

| Area | Existing coverage | Current status |
|---|---|---|
| Zero fixed ticks | `application::pre_fixed_update_runs_once_when_frame_has_no_fixed_ticks` | Covered |
| Multiple fixed ticks | `application::pre_fixed_update_runs_once_before_multiple_fixed_ticks` | Covered |
| Focus loss | `application::focus_loss_cancels_pending_press_before_fixed_update` | Covered |
| Fixed input edge retention | `application::fixed_press_edge_survives_a_render_frame_without_fixed_update` | Covered |
| Fixed/physics/overlap/animation order | `application::controllable_character_callbacks_preserve_fixed_physics_and_animation_order` | Covered |
| Perspective handoffs | `controllable_character_showcase` tests for V/C transitions and heading transfer | Covered |
| OTS Aim/Follow and shoulder | camera mode and showcase E/Q shortcut tests | Covered |
| OTS obstruction and recovery | `over_shoulder_camera::obstruction_retracts_camera_and_recovers_smoothly` | Covered |
| Third-person obstruction and recovery | `third_person_camera` wall reposition, aim obstruction, and recovery tests | Covered |
| Camera-relative movement and facing | `character_movement` and showcase facing/movement-basis tests | Covered |
| Interaction lifecycle | interaction unit/integration tests and showcase nearest-target despawn tests | Covered |
| Despawned movement entity | `character_movement::despawned_character_is_rejected_without_mutating_controller_state` | Covered |

## Cross-system integration coverage

Added `crates/zyne-runtime/tests/phase_8_camera_gameplay_integration.rs` to verify the seams that were previously tested mostly in isolation.

### 1. Camera-relative movement → follow camera → interaction lifecycle

- Drive a live character using the First Person controller's horizontal movement basis.
- Confirm the scene world position changes in the expected direction.
- Update a Third Person follow/obstruction controller from that same world position.
- Select a nearby game-owned interaction candidate using that position and the inclusive 3.0 m query.
- Dispatch the selected action, despawn the target, and verify it is no longer live or selectable.

### 2. Third Person and OTS Aim obstruction in one scene

- Resolve a Third Person camera boom against a solid wall.
- Remove the obstruction and verify smooth distance recovery begins.
- Switch the OTS controller to Aim mode in the same scene.
- Resolve its camera boom against a separate wall and verify the returned camera remains finite and the resolved boom is shorter than the requested distance.
- Remove the wall and verify recovery begins without an outward snap.

These tests intentionally compose public runtime APIs. They do not duplicate the example's private input-routing tests or the application loop's callback-order tests.


## Implementation and CI checkpoint — 2026-12-23

Added `crates/zyne-runtime/tests/phase_8_camera_gameplay_integration.rs` at code head `048d9a5c4d17257467fb77c074a6c6a0645a1086`.

- `camera_relative_movement_follow_and_interaction_share_live_world_position` composes First Person movement basis, fixed-tick character movement, Third Person follow/obstruction update, proximity target selection, game-owned despawn dispatch, and post-despawn selection.
- `third_person_and_ots_aim_keep_obstruction_recovery_in_the_same_scene` composes Third Person obstruction/recovery and OTS Aim obstruction/recovery against live scene geometry.
- Both new integration tests passed in CI.
- [GitHub Actions #51262205521](https://github.com/vivobook244/zyne-engine/actions/runs/51262205521) passed Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions. Formatting, strict Clippy, workspace tests/check, lifecycle smoke, and GPU jobs passed.

**Current status:** cross-system integration tests and CI are green. User-local five-gate validation on the latest head and the physical-GPU integrated showcase matrix remain required. Phase 8.5 is not yet accepted.

## Integrated physical-GPU acceptance matrix

After CI and local gates pass, run the controllable-character showcase on the physical GPU and verify:

1. Enter and leave First Person; mouse-look and WASD stay aligned with the character.
2. Switch Third Person Free ↔ OTS using the existing controls; handoffs preserve the latest character heading and camera framing.
3. In OTS Follow, orbit/look, release input, and verify idle recentering remains stable.
4. Enter OTS Aim, move and turn; verify the character follows the aim direction without the movement basis drifting with camera orbit.
5. Switch shoulders during movement and Aim; verify smooth camera movement and no wall clipping.
6. Move beside walls and around corners in Third Person and OTS; verify obstruction retracts the camera and clearance recovery is smooth.
7. Use First Person, Free, and OTS perspectives after moving/turning; verify camera and character positions/headings remain coherent.
8. Interact with nearby obstacles using F; only the nearest eligible target is removed, out-of-range targets remain, and removed targets are never selected again.
9. Exercise focus loss/regain with movement/look input; no stuck movement or unintended repeated interaction should occur.
10. Resize the window during camera transitions and after obstruction recovery; the active camera remains valid.

Do not interpret the physical-GPU checklist as requiring a new screenshot artifact. User-reported visual acceptance is recorded as such.

## Required automated gates

- `cargo fmt --all -- --check`
- `cargo clippy --locked --workspace --all-targets -- -D warnings`
- `cargo test --locked --workspace`
- `cargo check --locked --workspace`
- `git diff --check`
- GitHub Actions Ubuntu and Windows validation plus Mesa lavapipe GPU pixel regressions.

The user must report local gate results; CI does not substitute for local validation. The physical-GPU matrix must be confirmed by the user before Phase 8.5 is accepted.

## Explicit non-goals

- No new camera mode, perspective, controller abstraction, or camera registry.
- No change to Phase 7 movement/animation ownership or accepted fixed-update ordering.
- No raycast/line-of-sight interaction, inventory, dialogue, quest, UI prompt, or global gameplay registry.
- No broad physics or rendering refactor.
- No new feature work unless an integration regression demonstrates a concrete blocker.

## Acceptance and next step

Phase 8.5 is accepted only when:
1. Existing and new integration regressions pass.
2. CI passes on Ubuntu, Windows, and Mesa lavapipe.
3. User-local five-gate validation passes on the latest main head.
4. The user confirms the integrated physical-GPU matrix.

**Phase 8 remains IN PROGRESS** until all four gates are recorded. Phase 9 must not start before Phase 8.5 is accepted.


## Final acceptance — 2026-12-23

<badge>ACCEPTED</badge>

The user confirmed that the controllable-character showcase ran as planned and that all eight visual checks agreed in the acceptance review passed:

1. First Person ↔ Third Person ↔ OTS transitions.
2. Mouse-look, WASD movement, and character-facing alignment.
3. OTS Follow and Aim.
4. Shoulder switching while moving.
5. Camera obstruction and recovery.
6. F interaction and obstacle despawn.
7. Focus loss and regain.
8. Window resize during camera transition.

Latest user-local automated validation reported all five gates passing, with **525 tests passed, 0 failed, and 3 ignored**. Both cross-system integration tests passed. The three ignored tests are GPU-specific/headless-GPU tests; this does not indicate test failures.

**Phase 8.5 is ACCEPTED. Phase 8 — Camera & Gameplay Framework is CLOSED (2026-12-23).** This user-confirmed final result supersedes the earlier in-progress status and the acceptance-pending statement above.

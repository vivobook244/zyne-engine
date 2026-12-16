# Phase 8.3 — Camera Modes & Aim

**Date:** 2026-12-16  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Source baseline:** `ff2e6092f11d4a986795a16a48b18a4d25c39580`  
**Status:** 8.3.1 ACCEPTED; 8.3.2 baseline IMPLEMENTED, CI GREEN, and user-local gates passed at `723840c`; stronger Aim framing refinement committed at `af585f2`, with latest-head validation and physical-GPU acceptance pending.

## 1. Purpose

Add a small renderer-neutral mode contract to the existing game-owned third-person camera. The initial supported gameplay modes are:

- **Follow:** existing third-person follow framing.
- **Aim:** shoulder-offset framing suitable for precision aiming.

Inspection/orbit remains the responsibility of the existing `OrbitCameraController`; it is not added as a third gameplay mode. First-person camera, camera registry/rig, cinematic camera, and split-screen remain out of scope.

## 2. Compatibility constraints

- Preserve `Engine::camera(context, aspect_ratio)` and the game-owned camera-state model from Phase 8.1.
- Preserve existing `ThirdPersonCameraConfig` fields and existing `ThirdPersonCameraController` APIs.
- Add mode-specific settings through a separate validated type or wrapper; do not add required public fields to existing public config structs.
- Keep input sampling in `on_pre_fixed_update_with_input`, before fixed simulation consumes camera-relative movement basis.
- Keep obstruction resolution from Phase 8.2 active in both Follow and Aim modes.
- Camera mode transitions must not mutate the camera's requested user zoom distance or destabilize the yaw-based movement basis.

## 3. Proposed mode contract

Introduce an explicit mode value with Follow and Aim variants and separate validated mode settings.

The mode settings should describe only the differences from the existing follow camera:
- Shoulder horizontal offset (world-space camera framing offset, not character translation).
- Aim camera distance target or multiplier, bounded by the existing safe distance range.
- Aim vertical field-of-view target, validated against the camera's supported FOV range.
- Transition response/duration, finite and non-negative.

Follow mode uses neutral shoulder offset and the existing follow framing. Aim mode applies the configured shoulder offset and aim framing. The exact default values must be selected conservatively and remain configurable; no renderer-specific state belongs in this contract.

## 4. Transition semantics

- Switching modes starts a time-based transition from the currently resolved mode parameters to the new target parameters.
- Transition progress is deterministic for a given elapsed time and must not depend on frame partitioning for a fixed destination.
- A new mode request during a transition starts from the currently interpolated parameters, avoiding a snap back to the previous endpoint.
- Re-requesting the current target mode is idempotent.
- Zero delta does not advance the transition; large delta converges without overshoot.
- Invalid mode settings or delta time leave the previous mode/transition state unchanged.
- Obstruction remains authoritative: the final camera placement must still pass through the Phase 8.2 collision resolver, not bypass it for an aim offset.
- Character movement continues to use the same horizontal yaw basis throughout the transition. Shoulder offset and FOV must not rotate or translate the character.

## 5. Input ownership

- Existing right-mouse orbit/look input remains owned by the third-person camera controller.
- Aim activation is an explicit gameplay input decision made by the game/example; the camera mode contract must not hard-code platform key bindings.
- The mode controller does not read raw platform events and does not own cursor capture.
- The showcase may bind a key/button to Aim mode for physical-GPU acceptance, while the runtime API remains input-device agnostic.

## 6. Required regression tests

- Follow is the initial/default mode.
- Switching Follow -> Aim and Aim -> Follow changes the resolved framing continuously.
- Transition interpolation is monotonic and does not overshoot.
- Equivalent elapsed time split into different frame partitions yields equivalent mode parameters.
- Zero and large delta behavior is stable.
- Reversing/interruption during a transition starts from the current interpolated state without snapping.
- Repeating the same target mode is idempotent.
- Invalid settings and invalid delta preserve state.
- Camera-relative movement forward/right remain unchanged by mode changes and transitions.
- Obstruction resolution remains active while aiming; no camera placement may bypass Phase 8.2.
- Existing third-person camera, obstruction, zoom, and callback-order tests remain green.

## 7. Physical-GPU showcase acceptance

Extend the controllable-character showcase with an explicit Aim toggle and demonstrate:
1. Default Follow framing while idle, walking, running, and jumping.
2. Entering Aim smoothly shifts to the configured shoulder framing.
3. Leaving Aim smoothly restores Follow framing.
4. Reversing the mode during a transition does not snap.
5. Character movement remains camera-yaw-relative and responsive while aiming.
6. Orbit/look input remains coherent while aiming.
7. Wall/corner obstruction and zoom safety continue to work in both modes.
8. Resize and focus-loss behavior remain stable.

Do not claim visual acceptance until the user confirms the physical-GPU review.

## 8. Implementation order

1. ~~Implement and test the renderer-neutral mode settings/state and deterministic transition semantics.~~ **Completed in 8.3.1.**
2. Integrate the mode-resolved framing with `ThirdPersonCameraController` without changing existing public config layouts or bypassing obstruction. **Implementation committed; CI #1433 and #1434 passed on Ubuntu, Windows, and Mesa lavapipe.**
3. Add an explicit Aim control to the controllable-character showcase. **E-key toggle implemented; visual review pending.**
4. Run CI, then require the user's full local validation suite.
5. Perform physical-GPU Follow/Aim/transition/obstruction review.
6. Update the roadmap and checkpoint index with the exact accepted commit and evidence.

## 9. Explicit non-goals

- First-person camera.
- Camera registry, camera entity, rig hierarchy, or generic controller trait.
- Cinematic sequencing, split-screen, network camera authority.
- Weapon, reticle, recoil, inventory, or aiming/weapon gameplay systems.
- Changes to Phase 7 character movement or animation ownership.

## 10. Implementation checkpoint — 2026-12-16

- Added `ThirdPersonCameraMode::{Follow, Aim}`, validated `CameraModeConfig`, interpolated `CameraModeParameters`, and `CameraModeState` in the renderer-neutral runtime API. The state transition is deterministic, interruptible from the current interpolated parameters, and preserves state on invalid input.
- Integrated mode transitions into `ThirdPersonCameraController` through additive `request_mode` and `mode_state` methods. The existing public camera configuration layout, camera APIs, requested zoom, and yaw-based movement basis remain unchanged.
- Aim framing applies a configurable shoulder offset, distance multiplier, and vertical FOV. The initial defaults were intentionally conservative; the follow-up refinement below makes the shoulder framing and zoom more pronounced. The existing swept-AABB obstruction path remains active during mode changes and while Aim is active.
- The controllable-character showcase now toggles Follow/Aim with **E**; it requests the mode before the fixed-update movement path and continues to use the existing camera-relative yaw basis.
- Added controller regressions for Aim transition framing, requested zoom/movement-basis preservation, and obstruction while aiming. The standalone mode-state tests cover default mode, deterministic interpolation, interruption, idempotence, invalid inputs, and delta-time boundaries.
- Commits: `d47a644` (controller integration), `7b17427` (Follow compatibility correction), `526827b` (apply active mode to camera construction), `e8bccb4` (rustfmt correction).
- CI runs on the preceding integration heads failed only at the formatting gate; the latest formatting correction is committed at `e8bccb4`, and its CI result must be checked before local validation.
- The five user-local gates passed at the pre-refinement baseline `723840c` (492 passed, 0 failed, 3 ignored); these results do not validate the later Aim framing refinement. Latest-head CI/local validation and physical-GPU review are still required. Do not mark Phase 8.3 accepted until all gates pass.

Phase 8.3 remains in progress until automated, user-local, and physical-GPU acceptance are recorded.


## 8.3.1 — Follow/Aim mode state and transition contract (2026-12-16)

- Added renderer-neutral Follow/Aim mode types, validated framing settings, and deterministic, interruptible transition state.
- Eight mode-state regression tests cover defaults, continuity, frame-partition independence, interruption, idempotency, zero/large delta, invalid input, and immediate switching.
- Final code head: `ad99db18db91665f7e94283bd5dc230d5f27c513` (`ad99db1`); CI #1409 succeeded.
- User-confirmed local validation passed all five gates: fmt, strict locked Clippy, locked workspace tests (474 passed, 0 failed, 2 ignored), workspace check, and `git diff --check`.
- **8.3.1 ACCEPTED.**

## 8.3.2 — Third-person controller and showcase integration (2026-12-16)

- Added `ThirdPersonCameraController::request_mode` and `mode_state`; existing `ThirdPersonCameraConfig` fields and existing public constructor/update APIs remain unchanged.
- The obstruction-aware update now advances the mode transition and applies interpolated shoulder offset, distance multiplier, and vertical FOV before camera placement. Camera boom sweeps and collision-resolved placement remain active in Aim.
- The non-obstructed `update_follow` path also advances mode transitions; camera construction and input updates honor the active mode. The legacy `update(input, target)` signature remains unchanged.
- Requested user zoom and yaw-based movement forward/right are not modified by mode changes.
- The controllable-character showcase now toggles Follow/Aim with **E**; the toggle is sampled in the existing pre-fixed-update input callback. Right-mouse orbit and scroll zoom remain available.
- Added controller regressions for smooth framing progression, preserved zoom/movement basis, and obstruction while aiming.
- Implementation commits: `d47a644`, `7b17427`, `526827b`, `d2d4383`, `470c384`.
- **Status: IMPLEMENTED; CI GREEN (#1433 code, #1434 documentation); user-local validation and physical-GPU review pending.** Do not mark 8.3.2 or Phase 8.3 accepted yet.
- Physical-GPU review must verify Follow/Aim transitions, reversing mid-transition, movement/orbit responsiveness, wall/corner obstruction in both modes, zoom, and resize/focus behavior.

## CI result update — 2026-12-16

The final implementation head `078edd265217805b932eed1b439c16cf8751dbc5` passed GitHub Actions #1433 across Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions. The checkpoint documentation head `3d165df23f1102112c76e707fb5ce84128965fff` passed CI #1434 across the same three jobs. Automated CI is green. User-local formatting, strict Clippy, workspace tests, workspace check, diff check, and physical-GPU Follow/Aim/obstruction review are still required before acceptance.


## Aim framing refinement — 2026-12-16

The initial Aim defaults were too subtle for a clear over-the-shoulder composition. The user reviewed the physical showcase and reported that the visible effect read mostly as a lateral shoulder shift, without enough zoom. The default Aim framing was therefore strengthened at code commit `af585f2f18da2d5c3f2ee45ab6eabdb3ce470aff`:

- Shoulder offset changed from `[0.6, 0.0]` to `[0.78, 0.08]` world units (right shoulder plus a small vertical framing lift).
- Distance multiplier changed from `0.85` to `0.68` (32% closer than the requested Follow distance, subject to the existing minimum-distance and obstruction safety limits).
- Vertical FOV changed from `48°` to `42°` for a tighter composition.
- Follow framing, existing public camera configuration/API, requested user zoom, movement yaw basis, 0.22-second transition, and swept-AABB obstruction path remain unchanged.
- Added a regression asserting that the default Aim framing is materially tighter than Follow.

The previous baseline's user-local validation passed all five gates (492 passed, 0 failed, 3 ignored) at `723840c`. The refinement commit has not yet received a confirmed CI result or user-local validation. Physical-GPU review must specifically check that the character sits correctly in frame, the camera is genuinely behind/right of the shoulder, and close walls/corners still pull the camera in safely. **Do not accept 8.3.2 or Phase 8.3 yet.**


## Aim framing refinement regression correction — 2026-12-16

- CI #1438 exposed two stale assumptions in the pre-existing third-person camera tests after the Aim defaults changed. Ubuntu and Windows both reported the same two failures; formatting and Clippy passed on both platforms, and the Mesa GPU pixel regression job passed.
- Updated the halfway-transition expectations to match the new default Aim interpolation: shoulder offset X `0.39` and distance multiplier `0.84`.
- Updated the Aim obstruction regression to accept either safe boom shortening or a collision-free orbit adjustment. With the tighter shoulder camera, the deterministic obstruction resolver may preserve the full Aim boom by selecting a clear orbit; requiring distance shortening alone was too strict and did not reflect the resolver's intended behavior.
- Test correction committed at `ec34b48589d33d6515e412098eca7a3ce68a529e`. Latest CI and user-local validation are pending. Do not accept 8.3.2 or Phase 8.3 until they pass and the physical-GPU review is complete.

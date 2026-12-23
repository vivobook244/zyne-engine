# Phase 8.3 — Camera Modes & Aim

**Date:** 2026-12-16  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Source baseline:** `ff2e6092f11d4a986795a16a48b18a4d25c39580`  
**Status:** Follow/Aim foundation and physical-GPU visual acceptance COMPLETE. User confirmed all five target visual checks passed on 2026-12-16; user-local five-gate validation also passed (492 passed, 0 failed, 3 ignored). The broader three-perspective architecture is agreed as a design extension; implementation has not started.

## 1. Purpose

The original Follow/Aim slice established renderer-neutral transition and framing foundations for the existing third-person controller. The agreed target for Phase 8.3 is now three selectable gameplay perspectives: **First Person**, **Third Person Free**, and **Third Person Fixed Over-the-Shoulder**. The detailed decision is recorded in [Phase 8.3 — Camera Perspective Architecture Decision](PHASE-8-3-CAMERA-PERSPECTIVES-DESIGN.md).

Follow is the existing third-person trailing behavior; free orbit is the DMC-style perspective; fixed over-the-shoulder is the RE4 Remake-style perspective with constrained mouse look and shoulder switching. Aim is a perspective-local behavior within Over-the-Shoulder, not a fourth perspective or a peer of the three perspective choices.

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

- Camera look/orbit input is translated by game-owned input handling; runtime camera contracts must not hard-code platform key bindings.
- Aim activation is an explicit gameplay behavior decision and is available within Over-the-Shoulder; it is not itself a perspective selection.
- Perspective controllers do not read raw platform events and do not own cursor capture.
- The showcase may bind keys/buttons to perspective selection, shoulder switching, and Aim behavior while the runtime API remains input-device agnostic.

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

Visual acceptance may be recorded only after the user confirms the physical-GPU review.

## 8. Implementation order

1. ~~Implement and test the renderer-neutral mode settings/state and deterministic transition semantics.~~ **Completed in 8.3.1.**
2. Integrate the mode-resolved framing with `ThirdPersonCameraController` without changing existing public config layouts or bypassing obstruction. **Implementation committed; CI #1433 and #1434 passed on Ubuntu, Windows, and Mesa lavapipe.**
3. Add an explicit Aim control to the controllable-character showcase. **E-key toggle implemented; visual review pending.**
4. Run CI, then require the user's full local validation suite.
5. Perform physical-GPU Follow/Aim/transition/obstruction review.
6. Update the roadmap and checkpoint index with the exact accepted commit and evidence.

## 9. Explicit non-goals

- Camera registry, camera entity, rig hierarchy, or generic controller trait without a demonstrated need.
- Cinematic sequencing, split-screen, network camera authority.
- Weapon, reticle, recoil, inventory, targeting, or combat gameplay systems.
- First-person hand/weapon rendering and animation polish as a prerequisite for the initial First Person controller.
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

## Three-perspective architecture decision — 2026-12-16

- User-approved perspective set: **First Person** (Call of Duty reference), **Third Person Free** (DMC 4/5 reference), and **Third Person Fixed Over-the-Shoulder** (RE4 Remake / RE5 / RE6 reference).
- Over-the-Shoulder remains composed behind a configurable shoulder. Mouse look may adjust yaw/pitch within controlled limits; it is not unrestricted free orbit. Right/left shoulder switching is part of its settings/actions.
- **Aim is a behavior inside Over-the-Shoulder**, not a fourth perspective and not the name of that perspective.
- Keep shared transition, obstruction, input, and settings infrastructure; retain perspective-specific controller behavior. Continue game-owned controller-state ownership from Phase 8.1; do not create a registry/entity/rig abstraction without demonstrated need.
- Design record: [Phase 8.3 — Camera Perspective Architecture Decision](PHASE-8-3-CAMERA-PERSPECTIVES-DESIGN.md).
- The stronger Aim framing code (af585f2) and regression correction (ec34b48) are validated by CI #1442 on Ubuntu, Windows, and Mesa lavapipe. User-confirmed local validation at ddef6fb passed all five gates: **492 passed, 0 failed, 3 ignored**. Physical-GPU visual review is still pending, so the existing 8.3 visual checkpoint is not accepted.
- **Next:** finish physical-GPU review of the current third-person Follow/Aim foundation. Then implement the three perspectives in deliberate slices; do not claim the newly agreed perspectives are implemented by this design update.


## Aim character-orientation correction — 2026-12-16

The user identified that the existing Aim mode still felt like a zoomed Follow camera: changing the camera direction did not make the character turn to face the aim direction. Audit confirmed that the showcase's `update_facing()` only used WASD movement direction, while the camera's Aim mode already supplied shoulder-relative framing.

- The controllable-character showcase now uses the camera's horizontal forward direction as the character-facing target whenever Aim is active, including when the character is stationary.
- Follow mode retains the previous movement-driven facing behavior.
- Existing shortest-path angular smoothing remains responsible for turning; camera-relative WASD movement remains intact, so Aim movement can strafe around the facing direction.
- Regression tests cover Aim-facing with no movement input and the unchanged Follow idle behavior.
- Implementation commits: `a8b778d` and `dbadd93`.
- User confirmed all five target physical-GPU checks passed on 2026-12-16: Aim yaw/character-facing coupling, fixed shoulder composition while turning, pitch-only view adjustment with upright character, camera-relative strafing, smooth return to Follow, and the tested obstruction behavior.
- User-local validation on the pulled head `c309059` passed formatting, strict locked Clippy, locked workspace tests (**492 passed, 0 failed, 3 ignored**), workspace check, and `git diff --check`.
- **Status: CHARACTER-ORIENTATION CORRECTION ACCEPTED; physical-GPU review and five local gates confirmed.**


## Phase 8.3 acceptance update — 2026-12-16

- User-confirmed physical-GPU review: **all five target visual checks passed**.
- The confirmed behavior includes character yaw tracking the horizontal camera/aim direction while stationary, fixed over-the-shoulder composition during turning, pitch changing the view without tilting the character, camera-relative WASD strafing, and smooth return to Follow. The user also confirmed the planned obstruction test passed.
- User-local validation at pulled head `c309059`: formatting, strict locked Clippy, locked workspace tests (**492 passed, 0 failed, 3 ignored**), workspace check, and `git diff --check` all passed.
- **Follow/Aim foundation and current Aim visual acceptance: ACCEPTED.**
- Scope boundary: the accepted work is the existing third-person Follow/Aim foundation. The separately agreed First Person, Third Person Free, and Third Person Fixed Over-the-Shoulder perspectives are a future implementation scope; they are not claimed complete by this acceptance.


## Phase 8.3 — First Person handoff visual acceptance (2026-12-22)

- Latest implementation head reviewed: `48300d1205e2f2eab2bb3e90b954f2c67e175544`.
- CI #1542 passed all three jobs: Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions ([CI #1542](https://github.com/vivobook244/zyne-engine/actions/runs/50776111152)).
- User-confirmed physical-GPU review: the First Person view faces forward; WASD follows the view direction; returning to Third Person places the camera behind the character; and switching perspective without movement input does not rotate the character unexpectedly.
- The yaw handoff correction is covered by commits `09d3726`, `78b6ae3`, and `48300d1`.
- **First Person perspective handoff visual check: ACCEPTED.**
- Scope boundary: this acceptance covers the reported First Person forward-view and V-key handoff behavior. It does not independently certify every remaining Phase 8.3 item or the full Phase 8 integration acceptance.
- Latest-head user-local five-gate validation has not yet been explicitly confirmed after the yaw corrections; do not claim it passed.

## Phase 8.3 — latest-head user-local validation (2026-12-22)

- User pulled `main` from `48300d1` to documentation head `22a2022` and ran all five required gates.
- `cargo fmt --all -- --check`: PASS.
- `cargo clippy --locked --workspace --all-targets -- -D warnings`: PASS.
- `cargo test --locked --workspace`: PASS — **511 passed, 0 failed, 3 ignored**. The ignored tests require a headless GPU adapter.
- `cargo check --locked --workspace`: PASS.
- `git diff --check`: PASS.
- **Latest-head user-local five-gate validation: ACCEPTED.**
- Scope boundary: this confirms the local Rust/diff gates only. It does not by itself complete the remaining physical-GPU showcase checklist or accept the full three-perspective feature / Phase 8 integration.
- Next: continue the remaining Phase 8.3 physical-GPU showcase acceptance checks; record each visual result before declaring the broader feature complete.

## Phase 8.3 — Third Person Free to First Person heading handoff fix (2026-12-22)

- User visual review found that entering First Person while the character had turned independently of the stationary Third Person Free camera inherited the camera orbit heading instead of the character's actual forward heading.
- Updated `crates/zyne-runtime/examples/controllable_character_showcase.rs` so Free-to-FP handoff derives the FP yaw from `facing_yaw` using the existing character/orbit convention. OTS-to-FP handoff remains based on the OTS character heading plus its yaw offset.
- Updated the regression test to deliberately set different character and free-camera headings and assert that First Person inherits the character heading.
- Fix commit: `119f48dd7df55408090017039f81cc8df9adb76a`.
- Automated CI and user-local validation are pending. Recheck FP entry from Free mode, FP-to-TP handoff, and OTS-to-FP behavior before accepting the camera handoff.


## Phase 8.3 — OTS movement basis and First Person mouse-look correction (2026-12-22)

User feedback identified two control issues in the controllable-character showcase:

1. OTS Follow and OTS Aim were deriving WASD movement from the camera yaw offset, so orbiting the camera could skew movement independently of the character's heading.
2. First Person mouse-look was gated behind holding the right mouse button, even though First Person should use direct mouse look.

Corrections committed:

- OTS Follow and OTS Aim now build their WASD movement basis from the character's current heading only. The camera yaw offset is excluded from the movement basis.
- OTS Aim continues to derive character facing from the camera's aim direction. This preserves aim-facing behavior while keeping the movement basis character-relative.
- First Person camera input now applies cursor deltas without requiring a mouse button. The first cursor sample establishes the baseline; subsequent cursor movement changes yaw and pitch.
- Regression tests were updated for character-relative OTS movement in both modes and First Person mouse-look without right-click.

**Scope:** Third Person Free input behavior is unchanged. Third-person orbit/Aim mouse input remains right-mouse controlled; the no-button mouse-look change applies to First Person.

**Status:** Code and regression tests committed; CI, user-local five-gate validation, and physical-GPU visual verification are pending. Recheck OTS Follow and Aim while orbiting the camera, OTS Aim facing, and First Person mouse-look/WASD alignment before accepting this correction.


### CI correction — First Person mouse-look test fixture (2026-12-22)

- Initial CI run #1553 caught one stale unit-test fixture that still synthesized a right-mouse press in the `set_yaw` pitch-preservation test after the controller no longer required mouse buttons.
- Removed the obsolete button event; the test now exercises cursor movement directly. Fix: `478633d`.
- CI #1556 is running against the corrected code. User-local validation and physical-GPU review remain pending.


### CI follow-up — cursor sample test correction (2026-12-22)

- CI #1556 completed with GPU regressions passing, formatting passing, and Clippy passing on Ubuntu and Windows. Workspace tests failed on both platforms in `cursor_motion_without_right_mouse_changes_view` because the test sent two cursor events in one frame; `InputState` exposes the final cursor position for that frame, so the controller correctly treated it as the initial baseline rather than a delta.
- Corrected the test to submit the initial cursor position, begin a new input frame, and then submit the moved cursor position. Commit: `e06f4db`.
- CI #1559 is queued for this corrected test. User-local validation and visual verification remain pending.

## OTS Follow — automatic camera recenter while moving (2026-12-22)
- CI #1562 initially failed on both Ubuntu and Windows at `cargo fmt --all -- --check` only: rustfmt requested a one-line condition layout in the new OTS recenter branch. The same formatting correction was committed as `8cac914dc95524e0cbe3b38faa6d52782e2f61b5`; no compiler, Clippy, or test failure was reported before the formatting gate stopped those jobs. A fresh CI run is pending for the formatting-fix commit.


- User approved automatic recentering for **OTS Follow only**. When any WASD movement key is held, the camera's horizontal yaw offset smoothly converges toward zero, returning the view behind the character.
- Recenter uses frame-time-based exponential smoothing; it does not snap. It is inactive while stationary and is not applied in OTS Aim, Third Person Free, or First Person.
- Existing OTS Follow/Aim movement basis and Aim-facing behavior are preserved. Right-mouse camera input remains available; the recenter runs alongside normal OTS obstruction-safe camera updates.
- Added regression tests for gradual convergence, no overshoot, invalid/zero delta handling, and activation by each WASD key.
- Code commit: `36814bdf3b77f6ad488a7db51cc8de1adcec6475`.
- **Status: implementation committed; CI, latest-head local validation, and physical-GPU visual review pending.** Verify that moving with W/A/S/D returns OTS Follow behind the character smoothly, stationary camera orbit remains user-controlled, OTS Aim does not recenter, and Third Person Free / First Person remain unchanged.


## OTS Follow — recenter after camera-look input becomes idle (2026-12-22)

The user confirmed the previous OTS Follow recenter-on-WASD behavior worked, then requested a more flexible camera rule: keep looking around the character while moving in any direction, and return to the default behind-character view when camera-look input stops.

- Replaced the previous WASD-triggered recenter with mouse-look-idle recentering in the controllable-character showcase.
- OTS Follow continues to accept right-mouse + cursor movement while the character moves forward, backward, or sideways. Camera input resets the idle timer.
- After 0.65 seconds without active right-mouse cursor movement, the camera smoothly converges its yaw offset toward zero (default behind-character framing).
- Recenter remains restricted to OTS Follow. OTS Aim, Third Person Free, and First Person are unchanged. WASD movement remains character-heading-relative.
- Added regression coverage for active mouse-look detection and the idle transition; existing exponential recenter smoothing/no-overshoot tests remain applicable.
- Implementation commit: `2f4f6dbe718b237ee80c158307fadf8fddeec5a8`.
- **Status: implementation committed; CI, user-local five-gate validation, and physical-GPU visual verification pending.** Verify camera orbit while moving in all WASD directions, pause mouse-look while still moving and while stationary, confirm smooth return behind the character, and ensure OTS Aim does not recenter.


### OTS Follow idle-recenter formatting correction — 2026-12-22

- CI run `51004387588` caught a formatting-only failure in the OTS Follow idle-recenter branch; the formatter requested the opening brace on its own line. No compiler, Clippy, or test failure was reached in the Ubuntu job.
- Applied the exact rustfmt layout in commit `84f6b3d25d18001bfb093278f807c0f4bf6b75bb`. Fresh CI is required before validation can be considered green.


### OTS Follow idle-recenter Clippy correction (2026-12-22)

- CI runs `51004512426` and `51004545684` reached workspace Clippy and failed on two issues: strict floating-point cursor-position comparisons, and the showcase update method exceeding the `too_many_lines` threshold after the new logic.
- Replaced strict float equality with bitwise cursor-coordinate change detection (cursor movement is an event/sample comparison, not numeric measurement), and extracted OTS Follow recenter timing into `update_ots_follow_recenter` to keep the scene update method focused.
- Fix commit: `bb88108f105ae1890b18e99be00fc05f54fe26cc`. CI and local validation are pending.


### OTS Follow mouse-idle recenter formatting follow-up

- CI run `51010033422` and the code-fix run `51010001653` both stopped at `cargo fmt --all -- --check`; Clippy/tests were skipped, while the GPU pixel-regression job passed.
- Corrected the long `to_bits()` cursor-movement match arm formatting in `controllable_character_showcase.rs` (commit `d08600a`). Await fresh CI before pulling or accepting this feature.


### OTS Follow recenter rustfmt follow-up (second correction)

- CI runs `51010974033`, `51010994798`, and `51011009290` failed at `cargo fmt --all -- --check`; GPU regression jobs were still running at inspection time.
- Rustfmt requires the closing brace of the cursor-position match arm to align without the extra indentation. Corrected in code commit `32ce0d0`; fresh CI is required before pulling.


### OTS Follow idle-recenter — final CI correction and result (2026-12-22)

- CI runs through `51012925129` exposed repeated rustfmt layout mismatches in the cursor-activity helper and then required grouping the related OTS look fields into `OtsFollowLookState`.
- Final rustfmt correction: `6f9c057c4c5a0b77354046c239183759223ef90f` (`6f9c057`).
- GitHub Actions run `51014113498` passed all three jobs: Windows workspace validation, Ubuntu workspace validation, and Mesa lavapipe GPU pixel regressions. Both platform jobs passed formatting, strict Clippy, workspace tests, workspace check, and the headless lifecycle smoke example.
- **Automated CI: GREEN.** User-local five-gate validation and physical-GPU visual verification are still pending. Do not mark the feature visually accepted until the user confirms it.


## OTS Follow — camera look-around and idle recenter acceptance (2026-12-23)

The user confirmed the showcase terminal validation and physical-GPU visual checklist passed. This supersedes the earlier pending status for this OTS Follow behavior only.

- **Visual acceptance: PASS.** OTS Follow supports camera look-around while moving; after camera-look input stops, the camera smoothly returns behind the character after the 0.65-second idle threshold. Stationary behavior and OTS Aim isolation were included in the user's confirmation.
- **User-local five-gate validation: PASS.** Formatting, strict workspace Clippy, workspace tests, workspace check, and git diff check all passed on the latest pulled head. Reported test groups: assets 67, core 26, graphics 69 (2 ignored), math 24, physics 31, platform 4, runtime 236, scene 47, plus showcase/animation integration tests; doc tests passed. Three GPU-required tests were ignored locally.
- **Automated CI: GREEN.** Code CI #51014113498 passed Ubuntu, Windows, and Mesa lavapipe GPU regression jobs. Documentation CI #51022651934 and #51022667381 passed all jobs.
- Implementation commit: 6f9c057c4c5a0b77354046c239183759223ef90f.
- **OTS Follow free look + idle recenter: ACCEPTED.** This does not close all Phase 8.3 camera-perspective integration or Phase 8.

Next: continue the remaining Phase 8.3 physical-GPU showcase acceptance matrix. The smooth, interruptible First Person / Third Person pose transition and live third-person controller synchronization while First Person is active are already implemented at 922c7b16b25616f1915a2557b1ae14513a8194d0; they still need explicit user visual confirmation on the current showcase. Also verify OTS Aim framing/facing and obstruction, First Person mouse-look/WASD, V/C/Q perspective and shoulder handoffs, model visibility restoration, and Third Person Free orbit/obstruction. Keep this validation separate from the accepted OTS idle-recenter behavior.


## Phase 8.3 — Three-perspective showcase visual acceptance (2026-12-23)

The user confirmed that all remaining controllable-character showcase tests work correctly on the physical-GPU run. This closes the outstanding Phase 8.3 visual review matrix.

- **First Person handoff: PASS.** Entry/exit transitions are smooth; returning to Third Person follows the character's current position and heading after movement/rotation in First Person.
- **First Person controls: PASS.** Mouse-look and WASD alignment work; character model visibility is correctly hidden/restored across perspective changes.
- **Third Person Free: PASS.** Camera orbit and obstruction behavior work as expected.
- **Over-the-Shoulder: PASS.** Follow free-look and idle recenter work; Aim framing/facing and obstruction work; shoulder switching works.
- **Perspective transitions: PASS.** V/C/Q handoffs and model visibility restoration work without reported regressions.
- **User-local automated gates: PASS** on the latest code head per the user's previously supplied validation output: rustfmt, strict locked workspace Clippy, locked workspace tests, locked workspace check, and git diff check. The reported test groups and ignored GPU-only tests are recorded in the OTS acceptance checkpoint in [PHASE-CHECKPOINTS.md](PHASE-CHECKPOINTS.md).
- **Code CI: GREEN.** CI #51014113498 passed Ubuntu, Windows, and Mesa lavapipe GPU regression jobs. Documentation CI for the preceding acceptance/checkpoint updates passed runs #51223757297, #51223784915, #51223975055, and #51223984379.
- **Phase 8.3: ACCEPTED.** This closes camera modes, three-perspective showcase integration, and the current visual review matrix. It does not close Phase 8 as a whole; gameplay interaction (8.4) and integrated regression/acceptance (8.5) remain.

Next: proceed to Phase 8.4 — Gameplay Interaction, beginning with a narrow requirements/source audit and testable interaction contract. Keep Phase 8.5 as the final integrated regression and physical-GPU acceptance gate.

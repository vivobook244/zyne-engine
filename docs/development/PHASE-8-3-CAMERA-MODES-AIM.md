# Phase 8.3 — Camera Modes & Aim

**Date:** 2026-12-16  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Source baseline:** `ff2e6092f11d4a986795a16a48b18a4d25c39580`  
**Status:** DESIGN IN PROGRESS — implementation not started.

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

1. Implement and test the renderer-neutral mode settings/state and deterministic transition semantics.
2. Integrate the mode-resolved framing with `ThirdPersonCameraController` without changing existing public config layouts or bypassing obstruction.
3. Add an explicit Aim control to the controllable-character showcase.
4. Run CI, then require the user's full local validation suite.
5. Perform physical-GPU Follow/Aim/transition/obstruction review.
6. Update the roadmap and checkpoint index with the exact accepted commit and evidence.

## 9. Explicit non-goals

- First-person camera.
- Camera registry, camera entity, rig hierarchy, or generic controller trait.
- Cinematic sequencing, split-screen, network camera authority.
- Weapon, reticle, recoil, inventory, or aiming/weapon gameplay systems.
- Changes to Phase 7 character movement or animation ownership.

Phase 8.3 remains in progress until automated, user-local, and physical-GPU acceptance are recorded.

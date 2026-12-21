# Phase 8.3 — Camera Perspective Architecture Decision

**Date:** 2026-12-16  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Status:** THIRD-PERSON FREE REUSED; FIXED OVER-THE-SHOULDER CONTROLLER IMPLEMENTED; VALIDATION PENDING

## 1. Decision

ZYNE will provide three selectable gameplay camera perspectives:

1. **First Person** — first-person view from the character's eye/head viewpoint; reference: Call of Duty.
2. **Third Person Free** — full character framing with freely orbitable follow camera; reference: Devil May Cry 4/5.
3. **Third Person Fixed Over-the-Shoulder** — camera remains composed behind one shoulder while mouse input adjusts the view within controlled limits; reference: Resident Evil 4 Remake (also informed by RE5/RE6).

These are three camera perspectives, not three distance/FOV presets.

## 2. Perspective behavior

### 2.1 First Person

- Camera origin follows a configured eye/head anchor on the controlled character.
- View direction is driven by look input; character body orientation and movement policy remain explicit gameplay decisions.
- Camera must not expose unintended third-person orbit behavior.
- Character mesh visibility, first-person arms/weapons, head hiding, head bob, recoil, and weapon presentation are separate follow-up features; they are not prerequisites for the initial perspective controller.

### 2.2 Third Person Free

- Character remains visible with a trailing follow camera.
- Mouse input can orbit around the character within configured pitch limits.
- Character facing and movement-relative-to-camera remain governed by the existing gameplay movement contract.
- This perspective retains the current third-person follow/orbit foundation.

### 2.3 Third Person Fixed Over-the-Shoulder

- Camera stays behind the character and is framed to a configurable shoulder (right by default).
- Mouse input adjusts look yaw/pitch while the camera remains in the over-the-shoulder composition; it is not an unrestricted orbit camera.
- Shoulder switching (right/left) is supported as a camera setting/action.
- Camera follows character motion smoothly and retains collision/obstruction safety.
- Aiming is a behavior available within this perspective, not a fourth perspective and not the identity of the perspective itself.

## 3. Aim is not a perspective

The existing Follow/Aim implementation is a useful transition/framing foundation, but the long-term public model must distinguish:
- **Perspective selection:** FirstPerson, ThirdPersonFree, or ThirdPersonOverShoulder.
- **Perspective-local behavior:** for example, Aim enabled/disabled while using ThirdPersonOverShoulder.

Aim may change framing and gameplay look behavior, but it must not be represented as a peer of the three perspective choices.

## 4. Shared architecture

Keep one shared camera framework and reuse the already validated infrastructure where appropriate:

- **Camera perspective state:** selected perspective and its validated settings.
- **Perspective-specific controller logic:** first-person, free third-person, and over-shoulder behavior.
- **Camera input:** translate game input into perspective-specific look/orbit/shoulder actions; do not hard-code platform key bindings in the runtime camera contract.
- **Camera transition:** deterministic, interruptible transitions when switching perspective or changing shoulder.
- **Camera collision:** shared obstruction resolution where applicable; no perspective may bypass safety checks.
- **Camera settings:** per-perspective sensitivity, pitch bounds, follow response, offsets, and zoom policy.

Conceptual structure:

```text
CameraSystem
├── PerspectiveState
│   ├── FirstPerson
│   ├── ThirdPersonFree
│   └── ThirdPersonOverShoulder
├── PerspectiveControllers
│   ├── FirstPersonController
│   ├── ThirdPersonFreeController
│   └── OverShoulderController
├── CameraInput
├── CameraTransition
├── CameraCollision
└── CameraSettings
```

This is a logical separation, not an instruction to create a generic trait hierarchy, camera registry, camera entity, or rig framework immediately. Continue the existing game-owned controller-state ownership from Phase 8.1. Introduce abstractions only when implementation demonstrates a concrete need.

## 5. Compatibility and invariants

- Preserve `Engine::camera(context, aspect_ratio)` and the existing game-owned camera-state model.
- Preserve existing public `ThirdPersonCameraConfig` fields and legacy controller APIs unless a separately reviewed additive migration is justified.
- Reuse Phase 8.2 swept-AABB obstruction and safe-placement behavior for third-person perspectives.
- Preserve Phase 7 camera-relative movement ordering and avoid perspective changes silently changing movement basis.
- Keep camera math renderer-neutral and input-device agnostic.
- Do not conflate camera perspective with weapons, reticles, recoil, inventory, targeting, or character animation systems.

## 6. Implementation sequence

Implementation status has since advanced beyond this original plan; see §6.3 below. The stronger Aim framing physical-GPU review is still open and remains part of Phase 8.3 acceptance. CI or source presence alone does not close the feature.

The remaining sequence is: (1) user-local latest-head validation; (2) physical-GPU review of First Person visibility/look/movement and V/C perspective handoffs, plus Follow/Aim and OTS shoulder/obstruction behavior; (3) fix any reported visual defects; (4) update acceptance only after the user confirms the review. The three perspective contracts remain distinct.

## 6.1. Source audit — Third Person Free reuse (2026-12-16)

The existing ThirdPersonCameraController is the implementation to reuse for **Third Person Free**; a duplicate controller is not warranted. It already provides:

- right-mouse free orbit with yaw and bounded pitch;
- configurable scroll zoom and distance limits;
- smoothed world-space target following;
- swept-AABB camera obstruction, immediate pull-in, safe orbit candidate selection, and damped recovery;
- viewport aspect-ratio updates;
- camera-relative horizontal movement basis;
- backward-compatible Follow/Aim framing state, which remains a separate behavior concern.

The runtime facade already exports the controller and its configuration/options. The general OrbitCameraController remains a separate scene-inspection tool and is not the gameplay Third Person Free controller.

**Decision:** Third Person Free is source-implemented by the existing controller. Preserve its API and regression coverage; do not add a redundant alias, wrapper, or replacement. Its remaining acceptance is covered by the existing follow/orbit/obstruction tests plus the three-perspective showcase matrix. Next implementation slice: a dedicated fixed Over-the-Shoulder controller.

## 7. Acceptance matrix

| Perspective | Core visual acceptance |
|---|---|
| First Person | Eye-level view; stable look; no unintended body/mesh obstruction; movement/look policy behaves consistently |
| Third Person Free | Character remains visible; free orbit works; follow smoothing and obstruction remain stable |
| Third Person Fixed Over-the-Shoulder | Shoulder composition remains anchored; mouse look is constrained; shoulder swap works; Aim behavior is optional; obstruction remains safe |
| Switching | Smooth, interruptible transitions; no camera snap; movement basis and character transform remain valid |
| Shared behavior | Resize, focus loss, zoom policy, and collision safety remain deterministic |

## 8. Explicit non-goals for this design decision

- Camera registry/entity/handle or generic camera-rig framework.
- Cinematic camera sequencing and split-screen.
- Weapon, reticle, recoil, inventory, target lock, and combat implementation.
- First-person hand/weapon rendering and animation polish.
- Automatic assumptions that all three perspectives must share identical input or movement rules.
- Claiming any of the three perspectives as implemented or visually accepted before the corresponding code and validation exist.


## 6.2. Fixed Over-the-Shoulder controller implementation (2026-12-16)

- Added renderer-neutral `OverShoulderCameraController` in `crates/zyne-runtime/src/over_shoulder_camera.rs`, exported through the runtime facade.
- This is a separate persistent perspective, not an alias of the free-orbit controller.
- Camera yaw is bounded relative to the character heading supplied by the game; pitch is clamped to configured limits. Mouse look does not implicitly rotate the character.
- Right/left shoulder selection is explicit and blends toward the selected side over time.
- Follow smoothing, zoom limits, viewport aspect ratio, and optional Follow/Aim framing are provided.
- Added an obstruction-aware update path using swept-AABB camera clearance and immediate pull-in with smoothed recovery. The followed entity is excluded from the sweep.
- Added initial unit tests for default shoulder, yaw-limit validation, shoulder selection, Aim mode ownership, and target following.
- **Historical status note:** this controller was initially committed before validation. The later three-perspective reconciliation in §6.3 supersedes that interim status: CI #1524 is green, while latest-head user-local validation and physical-GPU visual acceptance remain pending.


Formatting and public API documentation corrections are recorded in the Phase Checkpoints tracker. Runtime validation remains pending.


## 6.3. Three-perspective implementation reconciliation (2026-12-21)

The source implementation is now present on `main` at [`de5dfa8d403ea9ce4923f73dd3e3f66d93ad2ea0`](https://github.com/vivobook244/zyne-engine/commit/de5dfa8d403ea9ce4923f73dd3e3f66d93ad2ea0):

- **Third Person Free:** implemented by the existing `ThirdPersonCameraController` and its follow/orbit/obstruction behavior; no duplicate controller is needed.
- **Third Person Fixed Over-the-Shoulder:** implemented by `OverShoulderCameraController` as a separate persistent perspective, with constrained character-relative yaw, pitch limits, shoulder switching/blending, optional Follow/Aim framing, and obstruction-aware placement.
- **First Person:** implemented by `FirstPersonCameraController`, with configurable eye anchor, mouse look, bounded pitch, and yaw-based movement/facing orientation in the controllable-character showcase.
- **Perspective handoff:** entering First Person inherits the current free/OTS world heading; leaving First Person transfers its heading back to the third-person controller to avoid a direction snap.
- **Character model visibility:** `SceneAnimatedModelEngine` exposes per-entity visibility policy; the showcase hides its own imported character model in First Person; the application loop applies hidden imported entities to `SceneMeshRenderer` before rendering. The model is restored when leaving First Person.
- **Showcase controls:** `V` toggles First Person/Third Person; `C` toggles Free/Over-the-Shoulder; `Q` switches OTS shoulder; `E` toggles Follow/Aim where supported.

**CI:** [#1524](https://github.com/vivobook244/zyne-engine/actions/runs/50740164390) passed Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions.

**Status: IMPLEMENTED; ACCEPTANCE PENDING.** Latest-head user-local validation and physical-GPU review are not yet recorded. Visual acceptance must verify no body/head obstruction in First Person, stable mouse look, movement/facing alignment, model restoration, and seamless perspective transitions. Also retain the pending physical-GPU review of the stronger Aim framing and OTS behavior. Do not mark Phase 8.3 or Phase 8 complete until these gates are confirmed.


## 6.4. User visual review — First Person handoff defects (2026-12-21)

The user tested the showcase on a physical GPU and reported that Third Person → First Person switches correctly but is not smooth, and that returning to Third Person restores the old camera placement rather than staying behind the character after the character has moved in First Person.

Source audit identifies both causes:

- `update_camera_perspective_input()` flips `use_first_person_camera` immediately; the camera callback immediately switches camera sources. There is no interpolated camera-pose transition between the two perspectives.
- `on_update_with_input()` exits early in First Person before updating either third-person controller. Their target/orbit/follow state therefore becomes stale while the character moves and turns. The switch back simply exposes the stale controller state.

**Required implementation:** add a smooth, interruptible camera-pose handoff; keep the relevant Third Person controller's target, heading, and obstruction-resolved placement current during First Person; and ensure return placement is derived from the character's current world position and heading. The OTS path must preserve its own constrained heading/shoulder behavior while staying synchronized.

**Status: USER VISUAL REVIEW FOUND DEFECTS; FIX PENDING.** The previous CI result does not validate these newly observed runtime behaviors. Re-run CI and user-local validation after the correction, then repeat the physical-GPU perspective-switch checklist.

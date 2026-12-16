# Phase 8.3 — Camera Perspective Architecture Decision

**Date:** 2026-12-16  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Status:** DESIGN AGREED; IMPLEMENTATION NOT STARTED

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

The current physical-GPU review of the stronger Aim framing remains a prerequisite to closing the existing Phase 8.3 validation checkpoint. Do not mark Phase 8.3 accepted based on documentation or CI alone.

After that review:

1. Close or correct the current Follow/Aim visual validation based on user feedback.
2. Refactor the public camera state concept so perspective selection is distinct from perspective-local Aim behavior, while preserving compatibility.
3. Formalize ThirdPersonFree as the DMC-style free-orbit follow perspective.
4. Implement ThirdPersonFixedOverShoulder as a persistent perspective with constrained mouse look and shoulder switching; migrate existing Aim framing into an optional behavior within it.
5. Implement FirstPerson using a character eye/head anchor and explicit look/movement orientation rules.
6. Add transition, obstruction, movement-basis, resize, focus-loss, and showcase regression coverage for all three.
7. Validate in CI, then on the user's local machine, then with physical-GPU visual review.

The implementation order may be adjusted if a source audit reveals a safer dependency order, but the three perspective contracts must remain distinct.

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

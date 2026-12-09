# Phase 7 — Character & Animation Architecture Audit

**Status:** ARCHITECTURE AUDIT COMPLETE — SCENE HIERARCHY CORE IMPLEMENTED; PHASE 7 IN PROGRESS  
**Date:** 2026-12-04  
**Repository:** `vivobook244/zyne-engine` · **Branch:** `main`  
**Original audit baseline:** `1cb2833ac0c528e7fdca7c5810c512333050128d`  
**Current validation head:** `9c7378a46cd85e82b426c8a6d3458b8a5e869b0d`  
**Latest CI:** Rust CI #894 — SUCCESS on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47245721271)).

This document preserves the original architecture findings below as historical baseline. The current checkpoint section records subsequent scene-hierarchy and skeletal-import implementation. It is not evidence that animation playback or GPU skinning is implemented.

## 1. Roadmap acceptance

Phase 7 acceptance: idle, walk, run, and jump/fall transitions work. Meeting it requires a scene hierarchy, animation-ready imported asset data, deterministic pose evaluation, and renderer-facing skinning.

## 2. Verified current architecture

### Scene and transforms
- `zyne-scene::Scene` owns a Bevy ECS `World`, maps persistent `SceneEntityId` values to ECS handles, and preserves entity creation order.
- Entities currently store local `Transform3d`; there is no parent relationship or world-transform propagation. Phase 3 explicitly deferred hierarchy.
- `Transform3d` validates finite translation/rotation/scale, normalizes quaternions, and produces a column-major local matrix using `T * R * S`.
- Scene documents use RON schema version 1 and preserve persistent entity IDs and local transforms.

### Asset import and resource resolution
- `zyne-assets::ImportedAsset` currently contains mesh primitives and decoded images.
- `ImportedPrimitive` exposes positions, optional normals/UV0, and triangle indices; no joint indices or weights.
- The glTF importer does not expose node graphs, skins, inverse-bind matrices, or animation clips.
- `ResourceId` is persistent; typed `Handle<T>` values are runtime-only generational handles.
- Scene documents already persist entity asset/material references. Runtime rendering resolves mesh/material/texture data through registry and typed caches.
- Missing/wrong-kind material and texture references have explicit errors. Mesh collection filters references by registry kind, so a mesh reference missing from the registry can be silently omitted. This is a concrete remaining Phase 4.5 gap.
- Phase 4.4 validation is now evidenced by user-reported local locked checks and CI #827. Phase 4.5 is partially implemented, not empty.

### Runtime and renderer
- Runtime has fixed and variable update stages and physics integration after successful fixed updates.
- Scene rendering extracts renderer-neutral data and synchronizes CPU asset revisions to GPU resources.
- Current graphics mesh vertices/pipeline do not contain joint influences or a skeletal joint palette. Pose evaluation should remain CPU/runtime-side and renderer-neutral before GPU skinning.

## 3. Prerequisite status

| Area | Verified status | Phase 7 impact |
|---|---|---|
| Phase 1.5 lifecycle | Core implementation exists; desktop smoke validation on Windows/Linux remains unchecked in its tracker | Not a blocker for hierarchy/import architecture; reconcile before final desktop showcase acceptance. |
| Phase 3 scene/ECS | Complete; hierarchy intentionally deferred | Hierarchy is a required Phase 7 foundation. |
| Phase 4.4 asset cache | Implementation and validation complete from user-reported local gates and CI #827 | Usable foundation. |
| Phase 4.5 scene references | Persistent IDs and most registry/cache resolution exist; missing mesh references are not reported explicitly | Close this narrow error-reporting gap before attaching animation assets to scenes. |
| Phase 6 physics | Complete within documented collision/trigger scope | No rigid-body solver is assumed or required. |

Do not reopen unrelated Phase 1 work as a blanket blocker. Track desktop lifecycle evidence separately.

## 4. Proposed architecture contracts

### 4.1 Scene hierarchy
- Parent links use persistent `SceneEntityId`, never Bevy ECS handles.
- Each entity has at most one parent; roots have no parent.
- Parent assignment validates existence, rejects self-parenting, and rejects cycles.
- Reparenting is explicit. Initial behavior should use **KeepLocal**; do not silently rewrite local transforms.
- Parent despawn must not leave dangling children. Recommended initial policy: despawn the subtree; test it explicitly.
- Traversal and propagation are deterministic; sibling ordering follows scene creation order.
- Persist parent IDs, never ECS handles. Add backward-compatible loading/migration tests for existing schema-version-1 scenes.

### 4.2 Local and world transforms
- Keep `Transform3d` as validated local TRS.
- Compose parent-first: `world(parent) * local(child)`.
- World transforms should be matrices, not forced back into TRS: rotated children beneath non-uniformly scaled parents can produce shear that TRS cannot represent exactly.
- Match `Transform3d::to_matrix` conventions: column-major storage, column vectors, local `T * R * S`.
- Start with deterministic full traversal and correct invalidation; optimize only after profiling.
- Test deep chains, multiple roots, parent movement, rotation, non-uniform/negative scale, reparenting, cycle rejection, and deterministic output.

### 4.3 Imported scene graph and skeletal data
Keep public imported data owned and renderer-neutral; do not expose glTF parser types, ECS handles, or GPU resources.
Preserve source identity and hierarchy for:
- glTF node transforms/parent-child relationships and mesh instances;
- skins, ordered joint-node references, and inverse-bind matrices;
- per-vertex joint indices and weights;
- animation samplers/channels, target node indices, key times, and values.

Reject invalid node references, cyclic graphs, malformed accessor counts, non-finite values, invalid joint indices, and invalid weights with contextual errors. Normalize valid weights deterministically and define zero-total behavior. Preserve source-node mapping. Unsupported interpolation/accessor forms must fail explicitly, never be silently discarded. Static meshes must remain unchanged.

### 4.4 Animation runtime
- Clips/channels are immutable asset data; playback time, speed, looping, and blending belong to runtime animator state.
- Channels target stable imported node identities, not ECS handles or renderer objects.
- Evaluate translation, rotation, and scale independently. Quaternion interpolation needs a documented shortest-path and normalization policy.
- Define duration, boundary sampling, looping, speed policy, and duplicate/unsorted key-time behavior.
- Produce renderer-neutral local poses and a derived joint palette; test without window/GPU.
- Start with deterministic two-clip cross-fade, not a general animation graph.

### 4.5 GPU skinning
- Add joint attributes only after CPU import and pose evaluation are validated.
- Build a per-skin joint palette from evaluated pose and inverse-bind matrices.
- Define palette limits and explicit error/fallback behavior before shader work.
- Preserve unskinned rendering and existing vertex behavior.
- Validate with CPU reference tests and physical-GPU visual acceptance.

## 5. Proposed Phase 7 breakdown

1. **7.1 Architecture & Scene Hierarchy** — persistent parent links, cycle-safe APIs, world-matrix propagation, scene serialization compatibility.
2. **7.2 Skeletal Asset Import** — glTF node graph, skins/joints, inverse-bind matrices, vertex influences, animation clip import.
3. **7.3 Animation Runtime** — clip sampling, pose evaluation, deterministic playback, CPU tests.
4. **7.4 GPU Skeletal Skinning** — joint palette, vertex attributes, shader skinning, GPU regressions.
5. **7.5 Character Animation State Machine** — idle/walk/run/jump/fall and bounded cross-fades.
6. **7.6 Character Animation Showcase** — controllable animated character, visual/runtime acceptance, resize/lifecycle checks.

Each subphase needs its own CI, local validation, and relevant runtime/GPU evidence before completion.

## 6. Initial non-goals
- Full animation graph/editor, motion matching, inverse kinematics, ragdolls, physics-driven secondary motion.
- Arbitrary skeleton retargeting, GPU compute animation, crowd optimization.
- Prefabs, editor hierarchy UI, hot reload, general-purpose physics/character controller.

## 7. Next task (historical audit recommendation)
The original recommendation to start 7.1 predates the hierarchy implementation recorded in Section 8. The current next task is 7.2.7 Animation Clip Import. The earlier Phase 4.5 missing-reference concern must be checked against current `validate_scene_asset_registry_references` behavior before being reopened. Stay on `main`; do not create a branch unless requested.


## 8. Current implementation checkpoint — 2026-12-04

The original audit's hierarchy baseline is stale: scene hierarchy was subsequently implemented on `main`.

### 8.1 Scene hierarchy core (Phase 7.1)
- Persistent `SceneEntityId` parent links are stored in the scene document. `#[serde(default)]` preserves compatibility with older documents that do not contain a parent field.
- `Scene::set_entity_parent` supports `KeepLocal`, rejects missing parents and cycles, and preserves local transforms.
- `entity_parent` and `entity_children` expose parent/child relationships with deterministic child ordering.
- Despawning an entity removes its subtree without removing unrelated siblings/entities.
- `entity_world_transform` composes parent-first column-major matrices and preserves shear.
- Tests cover parent validation, cycle rejection, child ordering, subtree despawn, RON persistence, ancestor transform propagation, shear preservation, and missing entities.
- Scene hierarchy implementation commits include `7ac097b` and `62caf7f`; final validation head `91f03ad` passed CI #873 on Ubuntu and Windows. User-confirmed Kali validation passed with 304 tests passed, 0 failed, 2 ignored, plus formatting, strict Clippy, workspace check, and diff check.

Scope limitation: runtime scene-renderer extraction still consumes local `Transform3d` values rather than the derived world matrix. This checkpoint closes the scene hierarchy/data contract, not hierarchy-aware visual rendering. Add renderer integration before a hierarchy-dependent visual showcase.

### 8.2 Skeletal asset import status (Phase 7.2)
- 7.2.1–7.2.6 are implemented and accepted; the detailed tracker records import contracts and validation evidence.
- 7.2.6 final implementation/style commit: `f0e38f7`; final documentation/validation head `91f03ad` passed CI #873 and user local validation (304 passed, 0 failed, 2 ignored).
- Next: 7.2.7 Animation Clip Import. Preserve source clip/sampler/channel identity, interpolation, key times/values, target nodes and paths; reject malformed or unsupported data explicitly.

### 8.3 Accepted task — 7.2.7 Animation Clip Import
Phase 7.2.7 is accepted at validation head `9c7378a46cd85e82b426c8a6d3458b8a5e869b0d`.

- CI #894 passed on Ubuntu and Windows.
- User-confirmed Kali validation passed formatting, strict locked workspace Clippy, locked workspace tests (**307 passed, 0 failed, 2 ignored**), locked workspace check, and `git diff --check`; the working tree was clean and synchronized with `origin/main`.
- The importer provides immutable, renderer-neutral animation clips/channels for translation, rotation, and scale with LINEAR, STEP, and CUBICSPLINE interpolation, preserving source identities and cubic tangents.
- Unsupported morph-weight channels and malformed keyframe/accessor data fail explicitly.

Deferred: runtime playback, pose evaluation, blending, joint-palette evaluation, skinning, GPU rendering, and hierarchy-aware scene-renderer extraction.

### 8.4 Next task — Phase 7.3 Animation Runtime
Design deterministic CPU-side clip sampling and pose evaluation. Define boundary sampling, looping, playback speed/state, shortest-path quaternion interpolation and normalization, and behavior for invalid or unsupported tracks. Produce renderer-neutral local poses first and cover sampling/evaluation without a window or GPU. Keep joint-palette evaluation and GPU skinning as later integration steps. Stay on `main`; do not create a branch unless requested.


## 9. Phase 7 continuation audit — reconciled 2026-12-09

This section supersedes the historical “Next task” recommendations above. Those recommendations describe earlier checkpoints and remain in the document as history.

### 9.1 Accepted implementation boundary

- **7.1:** scene hierarchy core accepted.
- **7.2.1–7.2.7:** skeletal asset import, including animation clip import, accepted.
- **7.3.1–7.3.3:** deterministic sampling, playback state, and local pose evaluation accepted.
- **7.4.1–7.4.5 and 7.4.4.1–7.4.4.4:** GPU skinning, hierarchy-aware imported-model renderer integration, pose semantics, and physical-GPU Fox showcase accepted. The 2026-12-09 physical Intel UHD 770/Vulkan visual acceptance is recorded in `PHASE-7-4-GPU-SKELETAL-SKINNING.md`.

### 9.2 7.5 — Character Animation State Machine: 7.5.1 IMPLEMENTED; VALIDATION PENDING

Source audit of `ImportedModelAnimationController`, `ImportedModelAnimationRegistry`, `ImportedModelPose`, and `animated_model_showcase.rs` found single-clip playback and explicit clip selection, not a character state machine. No state graph, transition-condition model, cross-fade evaluator, or transition interruption policy was found. This matches the explicit 7.4.5 scope exclusion for blending and state machines.

The original Phase 7 acceptance target remains idle, walk, run, and jump/fall transitions. Before implementation, define state inputs, transition priority, deterministic update order, clip ownership, cross-fade duration and interruption semantics, and transactional pose behavior. The bundled Fox provides Survey, Walk, and Run only; Jump/Fall animation data is not present in that asset. Do not mark those states visually validated without an appropriate clip source.

### 9.3 7.6 — Character Animation Showcase: PARTIALLY PRESENT, NOT ACCEPTED

`crates/zyne-runtime/examples/animated_model_showcase.rs` demonstrates imported Fox rendering, Survey/Walk/Run selection, pause/seek/step, and orbit camera. It is evidence for 7.4.4.4, not yet a gameplay-controllable character showcase driven by movement and a state machine. Phase 6 kinematic AABB movement is not a full character controller and does not provide general gravity/jump behavior.

7.6 remains open until the character's input/movement state drives 7.5, the integrated character renders correctly with skinning and shadows, and runtime/lifecycle/resize plus physical-GPU acceptance evidence is recorded.

### 9.4 Next action

Prepare the 7.5 design contract and deterministic CPU test plan against the existing runtime APIs. Keep the existing single-clip controller usable; do not prematurely add an editor, IK, retargeting, motion matching, or a general-purpose physics character controller. Stay on `main` and preserve CI-green-before-next-slice workflow.


## Phase 7.5 design contract — 2026-12-09

The implementation contract and deterministic CPU test matrix are now recorded in [PHASE-7-5-CHARACTER-ANIMATION-STATE-MACHINE.md](PHASE-7-5-CHARACTER-ANIMATION-STATE-MACHINE.md). The design preserves the existing per-entity animation controller and pose APIs, defines Idle/Walk/Run/Jump/Fall resolution from caller-owned movement snapshots, and explicitly defers cross-fade and movement/physics ownership.

**Current status: design only; implementation not started and Phase 7.5 is not accepted.** Next: 7.5.1 pure state model, validated configuration, and deterministic CPU tests.


## Phase 7.5.1 implementation audit — 2026-12-09

The first implementation slice now exists in `crates/zyne-runtime/src/character_animation_state.rs` and is exported by `lib.rs`.

- The state model contains Idle, Walk, Run, Jump, and Fall.
- Movement input is a copied immutable snapshot supplied by the caller; the resolver owns no movement or physics behavior.
- Walk/run thresholds are configurable and validated; defaults are 0.1 and 3.0 world units/second.
- Invalid numeric values return typed errors.
- The resolver is pure and deterministic and follows the design contract's airborne / grounded-jump / grounded-locomotion priority.
- CPU tests cover configuration validation, input validation, exact boundaries, state priority, and deterministic sequences.
- No per-entity registry, controller switching, pose evaluation, cross-fade, renderer, or GPU integration was introduced.

Implementation commits: `ee9b105`, `29d818f`. CI #1134 was queued when this record was written. 7.5.1 remains unaccepted until CI and user-local validation pass. Next: 7.5.2 per-entity registry.

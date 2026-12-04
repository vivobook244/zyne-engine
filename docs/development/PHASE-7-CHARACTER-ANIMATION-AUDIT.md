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

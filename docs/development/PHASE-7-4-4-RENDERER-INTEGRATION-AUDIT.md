# Phase 7.4.4 — Hierarchy-aware Renderer Integration Audit

**Date:** 2026-12-05  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Status:** Audit complete; implementation design required before renderer changes  
**Phase 7.4.3 accepted at:** `203eaa2ab7829212a09fdd3271b919c0664e4190`

## Scope

Trace the current path from imported glTF node/skin/animation data and scene hierarchy to runtime render extraction and GPU draw submission. This audit records existing source contracts; it does not claim animated scene rendering is implemented.

## Findings

### 1. Scene hierarchy already exposes world matrices

`crates/zyne-scene/src/world.rs` provides:

- `Scene::entity_parent` and `Scene::entity_children`.
- `Scene::entity_transform` for local `Transform3d`.
- `Scene::entity_world_transform` for root-to-leaf, column-major world matrices.
- The world-transform result deliberately remains a matrix so composed transforms can preserve shear.

Source: [world.rs](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-scene/src/world.rs#L229-L340).

### 2. Runtime renderer still submits local transforms

`crates/zyne-runtime/src/scene_renderer.rs` currently:

- Calls `scene.entity_transform(entity_id)` while collecting mesh instances.
- Groups instances by mesh/material/texture only.
- Builds `MeshRenderBatch` from `&[Transform3d]`.
- Calls the ordinary lit renderer without a joint palette.

The material and non-material render entry points both follow this local-transform path.

Sources:
- [scene_renderer.rs — render submission](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-runtime/src/scene_renderer.rs#L334-L428)
- [scene_renderer.rs — mesh extraction and grouping](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-runtime/src/scene_renderer.rs#L702-L798)

### 3. GPU batch API supports one palette per batch, not per instance

`MeshRenderBatch::with_joint_palette` attaches a single palette shared by every transform in that batch. The API explicitly requires separate batches for instances with different poses.

Source: [mesh.rs — MeshRenderBatch](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-graphics/src/mesh.rs#L143-L253).

The instance upload path currently converts `Transform3d` to model/normal matrices. A renderer integration that consumes `Scene::entity_world_transform` must preserve matrix-valued world transforms; decomposing them back into TRS could lose shear.

Source: [pipeline.rs — instance conversion](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-graphics/src/pipeline.rs#L1000-L1049).

### 4. glTF import data is renderer-neutral but has no demonstrated runtime scene binding

`ImportedAsset` owns arrays of imported meshes, nodes, skins, and animations. `ImportedNode` identifies its source index, parent, local transform, mesh index, and skin index. Animation channels target source-node indices.

Source: [gltf_import.rs](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-assets/src/gltf_import.rs#L1-L120).

The current runtime exports local-pose evaluation and joint-palette evaluation as separate functions. Pose evaluation consumes base transforms and channels; joint-palette evaluation consumes imported nodes, a source-node-ordered matrix pose, a skin, and the mesh-node index. Neither function by itself associates an imported model instance with a scene entity's draw submission.

Sources:
- [animation_pose.rs](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-runtime/src/animation_pose.rs#L55-L135)
- [joint_palette.rs](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-runtime/src/joint_palette.rs#L55-L150)

### 5. Scene asset references are currently generic resource IDs

The scene stores generic asset references and one material reference per entity. Current renderer extraction filters those references to `ResourceKind::Mesh`; it does not carry imported model identity, source node index, skin index, animation clip, or a per-instance pose binding through to the draw list.

Source: [scene_renderer.rs](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-runtime/src/scene_renderer.rs#L702-L798), [world.rs](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-scene/src/world.rs#L343-L429).

## Architectural requirements before implementation

1. Define a renderer-neutral model/skin instance binding that preserves imported-asset identity and source node/mesh/skin indices. Do not infer these relationships from mesh resource IDs or names.
2. Define how imported model data and converted GPU mesh resources are retained and resolved together at runtime. Avoid adding wgpu types to `zyne-assets` or `zyne-scene`.
3. Extract each scene entity's world matrix and compose it with the imported model-node hierarchy exactly once. Preserve affine matrices/shear end-to-end.
4. Evaluate animation channels against the imported source-node-ordered base pose, propagate imported node hierarchy, then evaluate the skin palette using the correct mesh node.
5. Give each skinned draw instance an unambiguous palette owner. Instances with different poses/skins must never be grouped into a batch sharing the wrong palette.
6. Keep unskinned meshes on the existing behavior and avoid regressions to material/texture grouping and shadow rendering.
7. Add deterministic tests for source-node mapping, hierarchy composition, multiple instances with different poses, multiple mesh nodes/skins, and missing/invalid bindings before GPU visual acceptance.

## Recommended implementation order

- **7.4.4.1 — Matrix-preserving world-transform render extraction:** introduce a renderer-facing instance matrix path and verify nested scene parents render at the composed world transform without losing shear.
- **7.4.4.2 — Imported model instance binding:** establish explicit renderer-neutral association between scene instances, imported node/mesh/skin metadata, and converted mesh resources.
- **7.4.4.3 — Per-instance pose and joint-palette submission:** evaluate each instance pose, compute the correct mesh-local palette, and submit isolated palette batches.
- **7.4.4.4 — Multi-instance GPU and visual acceptance:** prove different poses remain isolated and geometry/shadows agree on a physical GPU.

These are proposed implementation slices, not accepted subphases. Confirm exact public API and ownership after reviewing existing asset-loading/application entry points.

## Explicit non-claims

- No hierarchy-aware animated scene rendering is currently wired into `SceneMeshRenderer`.
- No per-entity imported model/skin instance binding is currently carried by the scene draw extraction.
- No multi-instance animation palette isolation or animated character showcase is accepted.
- Phase 7.4.3 GPU vertex deformation remains accepted independently; this audit does not reopen it.

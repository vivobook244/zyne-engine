# Phase 7.4.4 — Hierarchy-aware Renderer Integration Audit

**Date:** 2026-12-05  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Status:** 7.4.4.1 and 7.4.4.2 accepted; 7.4.4.3 per-instance pose/palette submission is next  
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

### 2. Runtime renderer now submits hierarchy world matrices

The accepted 7.4.4.1 implementation in `crates/zyne-runtime/src/scene_renderer.rs`:

- Calls `scene.entity_world_transform(entity_id)` for mesh draw extraction.
- Groups column-major affine matrices by mesh/material/texture.
- Uses matrix-backed `MeshRenderBatch` constructors while preserving the original `Transform3d` constructors for legacy callers.
- Still submits without an evaluated per-instance joint palette.

Both material and non-material render entry points use the hierarchy world-matrix path. This is hierarchy-aware transform submission, not yet imported-model/animation binding or accepted animated character rendering.

Sources:
- [scene_renderer.rs — render submission](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-runtime/src/scene_renderer.rs#L334-L428)
- [scene_renderer.rs — mesh extraction and grouping](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-runtime/src/scene_renderer.rs#L702-L798)

### 3. GPU batch API supports one palette per batch, not per instance

`MeshRenderBatch::with_joint_palette` attaches a single palette shared by every transform in that batch. The API explicitly requires separate batches for instances with different poses.

Source: [mesh.rs — MeshRenderBatch](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-graphics/src/mesh.rs#L143-L253).

The accepted 7.4.4.1 path uploads matrix-backed instances without TRS decomposition, computes inverse-transpose normal matrices for non-singular affine bases, and calculates shadow bounds from transformed AABB corners. Transform-only batches retain their legacy normal-matrix path.

Source: [pipeline.rs — instance conversion](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-graphics/src/pipeline.rs#L1000-L1049), [context.rs — scene passes](https://github.com/vivobook244/zyne-engine/blob/main/crates/zyne-graphics/src/context.rs#L647-L724).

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

1. **7.4.4.2 accepted:** `ImportedModelInstanceBinding` and `ImportedModelBindingRegistry` now preserve model resource identity, `SceneEntityId`, source node/mesh/skin indices, and converted primitive mesh resource IDs. Validation rejects missing/mismatched source and resource references; no relationships are inferred from names or mesh IDs.
2. The accepted registry is a runtime association layer. Actual resolution from that registry into renderer draw submission remains required; avoid adding wgpu types to `zyne-assets` or `zyne-scene`.
3. **7.4.4.1 accepted:** scene entity world matrices reach GPU instance upload without TRS decomposition; affine shear is preserved. Still required: compose the scene entity transform with imported model-node hierarchy exactly once.
4. Evaluate animation channels against the imported source-node-ordered base pose, propagate imported node hierarchy, then evaluate the skin palette using the correct mesh node.
5. Give each skinned draw instance an unambiguous palette owner. Instances with different poses/skins must never be grouped into a batch sharing the wrong palette.
6. Keep unskinned meshes on the existing behavior and avoid regressions to material/texture grouping and shadow rendering.
7. Add deterministic tests for hierarchy composition, multiple instances with different poses, multiple mesh nodes/skins, and missing/invalid draw bindings before GPU visual acceptance.

## Recommended implementation order

- **7.4.4.1 — Matrix-preserving world-transform render extraction: ACCEPTED.** Matrix-backed batches, world-matrix scene extraction, affine bounds, inverse-transpose normals, and regression tests are implemented.
- **7.4.4.2 — Imported model instance binding: ACCEPTED.** Explicit runtime registry maps scene entity identity to model resource identity, source node/mesh/skin metadata, and converted primitive mesh resource IDs.
- **7.4.4.3 — Per-instance pose and joint-palette submission:** resolve the accepted binding into renderer draw submissions, evaluate each instance pose, compute the correct mesh-local palette, and submit isolated palette batches.
- **7.4.4.4 — Multi-instance GPU and visual acceptance:** prove different poses remain isolated and geometry/shadows agree on a physical GPU.

7.4.4.1 is accepted; 7.4.4.2–7.4.4.4 remain planned implementation slices. Confirm exact public API and ownership after reviewing existing asset-loading/application entry points.

## 7.4.4.1 implementation and validation checkpoint

- Accepted code validation head: `049dac8b25fffaa4bcdada81d94fa95596bcfef1`.
- CI #997 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47471801646)); formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke passed on both platforms.
- Regression tests cover a nested parent/child transform whose composed basis contains shear, affine AABB bounds, and inverse-transpose normals.
- 7.4.4.1 is accepted; complete 7.4.4 remains in progress.

## Explicit non-claims

- Imported model identity, source node/mesh/skin binding is not yet carried from asset registration into scene draw submission.
- No evaluated per-instance animation pose or joint palette is currently attached to each entity draw.
- Different animated poses/skins are not yet isolated through draw submission; no animated character showcase or physical-GPU animated visual acceptance is claimed.
- Phase 7.4.3 GPU vertex deformation remains accepted independently; this work does not reopen it.


## 7.4.4.2 implementation and validation checkpoint

- Accepted code validation head: `8650d8c392788bbf2fc27064fd52b06f4d42b82b`.
- CI #1006 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47475351003)); both platforms passed workspace metadata validation, formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke.
- Runtime exports explicit model-instance and node-binding types plus a registry keyed by `SceneEntityId`.
- Validation covers model/mesh resource kinds, source node/mesh/skin consistency, primitive count, missing resources, duplicate entity registration, and multiple entities referencing one model.
- The binding registry is not yet consumed by `SceneMeshRenderer`; pose evaluation, joint-palette attachment, palette isolation, and geometry/shadow visual acceptance remain open for 7.4.4.3–7.4.4.4.
- **7.4.4.2 ACCEPTED.** Next: **7.4.4.3 — Per-instance Pose and Joint-palette Submission**.


## 7.4.4.3 implementation audit — in progress (2026-12-05)

The first implementation pass re-checked the exact runtime, asset, scene, and graphics contracts at the 7.4.4.2 accepted head. The following integration gaps must be addressed explicitly rather than inferred:

1. **The current draw extractor cannot resolve imported models.** `SceneMeshRenderer` only sees generic entity `ResourceId` references, filters them to `ResourceKind::Mesh`, and groups by mesh/material/texture. It does not accept or query `ImportedModelBindingRegistry`, imported model data, or per-entity animation state.
2. **The binding is sufficient to resolve source primitive identity, but not sufficient to evaluate a pose by itself.** The renderer integration must receive the corresponding `ImportedAsset` data and a pose owned by the exact `SceneEntityId`. The model `ResourceId` must remain explicit; do not infer it from converted primitive mesh IDs.
3. **There is a representation mismatch in the existing pose APIs.** `ImportedNode` preserves a column-major `local_transform` matrix, while `evaluate_local_pose` consumes `Transform3d` base poses. No matrix-to-TRS conversion API exists in `zyne-math`. The integration must not silently decompose arbitrary affine matrices and lose shear. A matrix-preserving pose snapshot/evaluation path is required; any TRS decomposition should be limited to nodes proven to have a decomposable TRS basis and must return a typed error for unsupported shear.
4. **Palette evaluation is already matrix-based.** `evaluate_joint_palette` accepts the complete source-node-ordered local matrix pose and returns a mesh-local palette in skin joint order. Its documented model-transform contract is `inverse(global_mesh) * global_joint * inverse_bind`; callers apply the mesh node's global transform separately. Compose the scene entity world matrix with the imported mesh-node global matrix exactly once.
5. **Graphics has palette attachment but lacks a matrix-plus-palette convenience constructor.** `MeshRenderBatch::with_joint_palette` is palette-isolated only when a batch is isolated; existing matrix-backed constructors start without a palette. Add compatible matrix/material/texture-plus-palette construction or an equivalent builder without changing legacy constructors.
6. **Material identity remains entity-level.** Current scene data supplies one material reference per entity, while imported primitives carry source material indices. This phase must preserve current entity-level material behavior unless an explicit primitive-material resource mapping is introduced; do not treat source material indices as `ResourceId` values.

### Required 7.4.4.3 implementation sequence

- Add a renderer-neutral per-instance pose snapshot keyed by `SceneEntityId`, retaining source-node order and complete affine local matrices. The bind pose must be constructible directly from `ImportedAsset::nodes` without TRS conversion.
- Add deterministic hierarchy-global evaluation for imported nodes and compose each model node with its owning scene entity world matrix exactly once.
- Resolve each `ImportedModelNodeBinding` into primitive mesh draw records; validate the binding against the explicit model asset and registry before draw extraction.
- For skinned nodes, evaluate the palette from that instance's exact pose and source skin, then emit an isolated matrix-backed draw batch carrying that palette. Do not merge different instance/skin palettes.
- Keep unskinned nodes on the current matrix-backed path and preserve entity material/texture resolution.
- Add CPU tests first for bind-pose extraction, nested imported hierarchy, scene/model transform composition, two entities with different poses, multiple mesh nodes/skins, and invalid/missing bindings. Then add GPU geometry/shadow submission coverage.

This audit is a design checkpoint only. It does not mark any 7.4.4.3 implementation item accepted and does not claim animated model rendering.

## 7.4.4.3 renderer palette-isolation audit — 2026-12-07

- CI #1054 passed on Ubuntu and Windows at code head `355a7151bc74cb208161d136e676377e108bad9f` ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47738857876)).
- Source audit confirms `CubePipeline::update_joint_palettes` writes one aligned storage-buffer slot for every submitted batch index and returns the matching dynamic offset. Empty/unskinned batches receive an empty palette slot, preserving index-to-batch correspondence.
- `encode_scene_passes` builds `batch_ranges` with that batch-indexed offset. Both the directional shadow pass and HDR geometry pass bind the exact same offset for each corresponding range before drawing.
- The WGSL `vs_shadow` and `vs_main` paths both call the shared `skin_vertex` function before applying the model matrix. This confirms implementation parity by source inspection.
- The GPU pixel regression `headless_scene_pass_isolates_joint_skinning_palettes_per_batch` exercises two distinct palettes in one frame and verifies both geometry outputs. It does **not** yet read back the shadow map for both skinned batches.
- **Not accepted as complete visual parity:** add a focused GPU shadow readback regression for independently posed skinned casters, then perform physical-GPU review. CI headless lifecycle smoke is not evidence that ignored GPU pixel tests ran.



## 7.4.4.3 independently skinned shadow regression — 2026-12-07

- Added `headless_scene_pass_casts_independently_skinned_directional_shadows_into_pixel_output` in `crates/zyne-graphics/src/context.rs`.
- The regression submits two casters sharing geometry but using distinct joint palettes with opposite X translations. It samples the receiver at the two expected shadow positions and a separate lit position.
- CI #1059 stopped at formatting on both platforms; the formatting-only correction was committed as `264543f`.
- CI #1060 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47743019944)). This confirms formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke for the commit.
- The pixel regression is explicitly ignored in normal CI because it requires a headless GPU adapter. CI #1060 therefore does **not** establish that this new GPU pixel test executed or passed on a physical GPU.
- Shadow palette behavior now has a targeted GPU readback regression available for explicit execution on a GPU host; actual execution and physical-GPU visual review remain pending.

**Next: 7.4.4.4 — GPU and visual acceptance.** Run the new ignored shadow test on a GPU-capable host, investigate any pixel mismatch, then review a real animated imported model through geometry and shadow passes. Keep 7.4.4.3 implementation accepted only at code/CI level; do not mark full 7.4.4 complete yet.

## 7.4.4.4 Mesa GPU regression execution — 2026-12-07

- Added a dedicated gpu-pixel-regressions GitHub Actions job using Mesa lavapipe through Vulkan in .github/workflows/rust.yml.
- CI #1065 succeeded at 068928bc9b30e24f2155b64e74424142c87b7121 on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47747559864)).
- The software-GPU job explicitly ran both ignored pixel regressions: headless_scene_pass_isolates_joint_skinning_palettes_per_batch (1 passed) and headless_scene_pass_casts_independently_skinned_directional_shadows_into_pixel_output (1 passed).
- Workspace metadata, formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke also passed on Ubuntu and Windows.
- This is actual GPU API execution and pixel readback on a Vulkan software adapter; it is not a substitute for physical-GPU driver coverage or visual review of a real animated imported model.

Next: physical-GPU animated-model acceptance. Capture geometry and directional-shadow output for a real imported animated model on a GPU-capable host. Keep full Phase 7.4.4 open until that evidence is recorded.


## 7.4.4.4 physical GPU regression validation — 2026-12-07

- Added temporary adapter diagnostics to both explicit GPU pixel regressions in commit `ff306d4970d918164f4c7f56694560bbbc62ba1d`.
- CI #1070 succeeded on Ubuntu, Windows, and the Mesa lavapipe GPU pixel regression job ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47758272335)). All three jobs passed.
- User-confirmed Kali execution of `headless_scene_pass_isolates_joint_skinning_palettes_per_batch`: 1 passed, 0 failed. wgpu reported `Intel(R) UHD Graphics 770 (ADL-S GT1)`, `IntegratedGpu`, Vulkan, Intel open-source Mesa driver 26.0.8-1.
- User-confirmed Kali execution of `headless_scene_pass_casts_independently_skinned_directional_shadows_into_pixel_output`: 1 passed, 0 failed, with the same physical Intel UHD 770 adapter.
- This closes physical-GPU execution for both targeted palette-isolation and independently skinned directional-shadow pixel regressions. It does **not** yet constitute visual acceptance of a real imported animated glTF model.

**Next: real imported animated glTF visual acceptance.** Add or use a reproducible animated glTF sample and a runtime showcase path that loads it, advances an animation clip, and presents its skinned geometry and directional shadows on the physical GPU. Record model/license provenance and inspect at least multiple animation poses. Full Phase 7.4.4 remains open until this visual review is captured and accepted.

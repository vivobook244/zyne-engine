# Phase 7.4 — GPU Skeletal Skinning

**Status:** 7.4.1–7.4.5 and complete 7.4.4 accepted (2026-12-09)

Phase 7.4.4 source/data-flow findings are recorded in [Renderer Integration Audit](PHASE-7-4-4-RENDERER-INTEGRATION-AUDIT.md).  
**Checkpoint date:** 2026-12-04  
**Branch:** `main`

## Objective

Connect the imported glTF skin data and evaluated CPU animation pose to the renderer's GPU vertex path. Preserve the existing unskinned rendering behavior. Do not claim animated character rendering until hierarchy-aware transforms, GPU deformation, shadow consistency, and physical-GPU visual validation are complete.

## Subphase plan

| Subphase | Scope | Status |
|---|---|---|
| 7.4.1 | CPU joint-palette evaluation | **ACCEPTED** |
| 7.4.2 | Preserve joint influences through mesh conversion and GPU vertex layout | **ACCEPTED** |
| 7.4.3 | GPU vertex skinning | **ACCEPTED — 2026-12-05** |
| 7.4.4 | Hierarchy-aware animated renderer integration and visual validation | **ACCEPTED — 2026-12-09** |

## 7.4.1 — CPU Joint-Palette Evaluation

**Status: ACCEPTED — 2026-12-04**

Implemented in `crates/zyne-runtime/src/joint_palette.rs`:
- Public `JointPaletteEvaluationError` and `evaluate_joint_palette`.
- Evaluates global transforms in imported node hierarchy order from a complete source-node-ordered local pose.
- Produces mesh-local joint matrices in skin joint order using `inverse(global_mesh) * global_joint * inverse_bind`.
- Keeps matrix-valued transforms to preserve affine data and shear.
- Validates node indices, parent references/cycles, skin joints, inverse-bind counts, finite matrices/results, and singular mesh transforms; returns no partial palette.

Validation:
- CI #929 succeeded on Ubuntu and Windows.
- User-confirmed Kali validation passed formatting, strict locked workspace Clippy, locked workspace tests (**337 passed, 0 failed, 2 ignored**), locked workspace check, and `git diff --check`.
- Working tree was clean and synchronized at acceptance.
- No animated GPU rendering is claimed by this subphase.

## 7.4.2 — Preserve Joint Influences Through Mesh Conversion and GPU Vertex Layout

**Status: ACCEPTED — 2026-12-04**

Implemented:
- `MeshVertex` carries eight joint indices (`[u16; 8]`) and eight weights (`[f32; 8]`).
- Mesh construction validates finite, non-negative weights and retains all eight influences.
- Runtime mesh conversion copies the complete influence arrays and rejects incomplete pairs or mismatched attribute lengths.
- GPU vertex input exposes two four-wide joint-index groups and two four-wide weight groups at shader locations 11–14.
- Existing mesh locations 0–3 and instance locations 4–10 remain unchanged.
- Unskinned/cube vertices initialize influence data to zero.

Validation:
- Final code head: `e60511da19ad219d2b2be5bdeb66a18d19d8d215`.
- CI #938 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47293510049)).
- User-confirmed Kali validation at `e60511d`: formatting, strict locked workspace Clippy, locked workspace tests (**343 passed, 0 failed, 2 ignored**), locked workspace check, and `git diff --check` all passed.
- Final `git status --short --branch` reported `## main...origin/main`; working tree clean and synchronized.
- Non-fatal Cargo workspace warnings remain for unused `authors` and `repository` package metadata; strict Clippy passed.
- Two ignored graphics tests require a headless GPU adapter. They are not failures and are not evidence of skinning shader behavior.

Explicit scope limits:
- Vertex influence data is available to the GPU input layout, but the shader does not yet consume it.
- No GPU joint palette buffer/bind group or vertex deformation is implemented.
- No hierarchy-aware renderer extraction or animated visual acceptance is claimed.

## 7.4.3 — GPU Vertex Skinning

**Status: ACCEPTED — 2026-12-05**

Implemented:
- Added public JointPalette / JointPaletteError in crates/zyne-graphics/src/skinning.rs.
- Palette capacity is explicitly bounded to **128 joints**. Construction rejects empty/oversized palettes, non-finite matrices, and singular linear transforms.
- Precomputes inverse-transpose normal matrices per joint so non-uniform joint scale does not distort lighting.
- Added a fixed WGSL-compatible storage layout (16-byte count header; 112 bytes per joint) and per-batch storage-buffer slots. Dynamic offsets honor the device's min_storage_buffer_offset_alignment; buffer growth checks device buffer/binding limits.
- Added MeshRenderBatch::with_joint_palette. A palette is shared by all transforms in that batch; batches requiring different poses must be submitted separately.
- basic_3d.wgsl consumes both four-wide influence sets (locations 11–14). It skips non-positive weights and out-of-range joint indices, renormalizes valid weights, and falls back to the original vertex when no valid influence remains.
- Lit and shadow vertex entry points call the same skinning function, so their deformed positions follow the same palette.
- Added CPU palette validation/layout tests and changed the ignored headless pixel-readback regression to verify a known translation using influences from both four-wide groups.

Validation:
- CI #961 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47310285326)).
- Follow-up Clippy correction: commit `203eaa2ab7829212a09fdd3271b919c0664e4190`; CI #963 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47464460088)).
- User-confirmed Kali validation at `203eaa2`: formatting, strict locked workspace Clippy, workspace tests (**347 passed, 0 failed, 2 ignored**), workspace check, and `git diff --check` all passed.
- User explicitly ran the ignored headless GPU regression `headless_scene_pass_applies_joint_skinning_to_pixel_output`; result: **1 passed, 0 failed**. The readback verified the expected translated pixel and absence at the original position.
- The default ignored status remains intentional because this regression requires a headless GPU adapter; it was separately executed successfully on the user's GPU-capable Kali host.

Acceptance: all 7.4.3 implementation, CI, local validation, and explicit GPU readback gates are satisfied. **7.4.3 is ACCEPTED (2026-12-05).**

Explicit scope limits:
- Runtime scene extraction does not yet supply a distinct evaluated palette for each entity/skin instance.
- All transforms inside one MeshRenderBatch share its palette.
- No hierarchy-aware animated scene rendering or physical-GPU character showcase is claimed. Those remain 7.4.4 work.
- Do not add animation blending, state machines, IK, retargeting, or editor UI to this subphase.

## 7.4.4 — Hierarchy-aware Animated Renderer Integration

**Status: ACCEPTED — 2026-12-09**

Objective: connect imported scene hierarchy, evaluated animation poses, skin bindings, mesh-node transforms, and per-instance joint palettes to actual draw submission.

Completed foundations:
- Scene hierarchy/world-transform audit and matrix-preserving renderer extraction are accepted in 7.4.4.1.
- Explicit imported model instance binding between `SceneEntityId`, model resource identity, source node/mesh/skin indices, and converted primitive mesh resource IDs is accepted in 7.4.4.2.

Remaining required work:
- Carry imported model/node/mesh/skin identity and the validated binding into actual scene draw submission; the current registry is a runtime association layer, not yet renderer integration.
- Define per-entity/per-skin palette ownership so separate animated instances cannot share an incorrect palette; preserve batching for compatible instances where safe.
- Evaluate the pose for the correct imported node set, compute the mesh-local joint palette, and attach it to the corresponding draw batch.
- Ensure model/world transform composition is correct and avoid applying the mesh-node transform twice.
- Verify lit and shadow passes use the same animated deformation.
- Add deterministic CPU/runtime tests for hierarchy transforms, multiple instances/skins, missing bindings, and palette isolation, plus GPU readback or showcase coverage where practical.
- Preserve the existing unskinned rendering path and renderer-neutral asset/animation types.

Acceptance:
- A hierarchy-driven animated mesh renders at the expected world transform.
- Two instances with different poses/skins render independently without palette leakage.
- Geometry and shadows follow the same pose.
- Existing unskinned rendering regressions remain green.
- CI and user local validation pass; physical-GPU visual review is recorded before claiming animated character rendering.

## 7.4.4.1 — Matrix-preserving World-transform Render Extraction

**Status: ACCEPTED — 2026-12-05**

Implemented on `main`:
- Added matrix-backed `MeshRenderBatch` constructors alongside the existing `Transform3d` API; legacy callers retain their original path.
- `SceneMeshRenderer` now extracts `Scene::entity_world_transform` for mesh draw submission and groups the resulting column-major matrices without decomposing them into TRS.
- The graphics frame path uploads affine model matrices directly, calculates inverse-transpose normal matrices for non-singular 3x3 bases, and uses a finite identity fallback for singular bases.
- Shadow bounds now transform all eight local AABB corners by the affine matrix; batch ranges count either representation correctly.
- Legacy transform-only batches retain their existing normal-matrix path.
- Added regression tests for shear-preserving hierarchy extraction, affine bounds, and inverse-transpose normals.

Validation:
- Code validation head: `049dac8b25fffaa4bcdada81d94fa95596bcfef1`.
- CI #997 succeeded on `ubuntu-latest` and `windows-latest` ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47471801646)). Both platforms passed workspace metadata validation, formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke.
- This validates matrix extraction and rendering data submission, not a physical-GPU visual review of a hierarchy-driven character.

Acceptance: **7.4.4.1 is ACCEPTED.** The complete 7.4.4 phase remains in progress.

Explicit scope limits:
- Imported glTF model/node/mesh/skin identity is not yet bound to scene instances.
- No evaluated per-instance animation pose or joint palette is submitted by `SceneMeshRenderer` yet.
- Different animated poses/skins are not yet isolated through draw submission; animated geometry/shadow visual acceptance remains open.

## 7.4.4.2 — Imported Model Instance Binding

**Status: ACCEPTED — 2026-12-05**

Implemented on `main`:
- Added `ImportedModelNodeBinding` to preserve source node index, source mesh index, optional source skin index, and converted primitive mesh resource IDs in source primitive order.
- Added `ImportedModelInstanceBinding` to associate one `SceneEntityId` with an explicit model resource ID and its node bindings.
- Added `ImportedModelBindingRegistry`, keyed by scene entity identity. Distinct entities can reference the same imported model independently; duplicate entity registration is rejected without replacing the existing binding.
- Registration validates the model resource kind, source node/mesh/skin references, primitive count, and each converted primitive resource kind. Missing or mismatched references return typed errors.
- Exported the binding API from `zyne-runtime`; no wgpu types were introduced into asset or scene crates.

Validation:
- Code validation head: `8650d8c392788bbf2fc27064fd52b06f4d42b82b`.
- CI #1006 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47475351003)). Both platforms passed workspace metadata validation, formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke.
- Added tests for explicit source mapping, multiple entities referencing one model, duplicate registration, skin/primitive mismatch, wrong resource kinds, and unknown source indices.

Acceptance: **7.4.4.2 is ACCEPTED.** This is the explicit runtime binding foundation; it does not yet attach evaluated poses or joint palettes to renderer draw submissions.

## 7.4.4.4 and complete 7.4.4 — Physical-GPU visual acceptance: ACCEPTED (2026-12-09)

The checked-in Fox showcase has been run by the user on physical Intel UHD Graphics 770 (ADL-S GT1) through Vulkan. The user directly confirmed that Survey, Walk, and Run all played. Supplied screenshots show distinct animated poses, skinned mesh deformation, textured geometry, and directional ground shadows.

Validation evidence:
- Repository head: `9f93369ab5df46d5428e1e9066890ad2f507ea03`, branch `main`.
- User-confirmed local workspace gates passed at this head: formatting, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check`.
- CI #1126 passed on Ubuntu, Windows, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48027902633)).
- Showcase selected Intel UHD 770, Vulkan IntegratedGpu, Intel open-source Mesa driver; application startup, window creation, runtime, and shutdown succeeded.

Caveats: `VK_LAYER_KHRONOS_validation` was unavailable, so Vulkan validation-layer diagnostics were not active. Fixed-update catch-up warnings appeared but were non-fatal in the supplied run. The user visually reviewed all three clips; the two uploaded screenshots are supporting examples, not a complete frame-by-frame archive.

Acceptance: **7.4.4.4 ACCEPTED; full 7.4.4 ACCEPTED (2026-12-09).** Animation blending, state machines, IK, retargeting, motion matching, and editor UI remain outside this accepted scope.


## 7.4.4.3 — Renderer Palette Isolation Audit (2026-12-07)

CI #1054 passed on Ubuntu and Windows at `355a7151bc74cb208161d136e676377e108bad9f`.

Source inspection confirms the renderer creates one aligned joint-palette storage slot per batch index, including empty slots for unskinned batches. The resulting batch-specific dynamic offset is carried into `batch_ranges` and bound for both the directional shadow draw and HDR geometry draw. Both WGSL vertex entry points use the shared `skin_vertex` function.

The two-palette headless geometry pixel regression verifies independent geometry deformation in one frame. It does not yet read back shadow-map pixels for multiple independently posed skinned casters. Therefore shadow parity is **source-audited but not yet GPU-readback validated**. Physical-GPU animated character review also remains pending.

Next: add a shadow-map readback regression with at least two skinned batches using distinct palettes; keep 7.4.4.3/7.4.4 incomplete until that test and physical-GPU review are recorded.




## 7.4.4.3 shadow regression and validation checkpoint (2026-12-07)

Added a focused ignored GPU pixel regression, `headless_scene_pass_casts_independently_skinned_directional_shadows_into_pixel_output`. Two caster batches share one mesh but carry distinct joint palettes translated in opposite X directions; the test checks both expected receiver shadow positions and an unoccluded control pixel.

The first CI run (#1059) failed only because three chained vertex-influence calls needed rustfmt formatting. Commit `264543f` corrected formatting. CI #1060 then succeeded on both Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47743019944)). Normal CI skips this ignored GPU test, so this result does not claim the pixel assertions ran.

**Next: 7.4.4.4 — GPU and visual acceptance.** Explicitly run the ignored regression on a GPU-capable host and review a real animated imported model through both geometry and shadow passes. Full 7.4.4 remains incomplete until this evidence is recorded.

## 7.4.4.4 — Mesa GPU pixel regression execution (2026-12-07)

A dedicated GitHub Actions job now installs Mesa Vulkan software drivers and explicitly runs the two previously ignored GPU pixel regressions. CI #1065 passed on Ubuntu and Windows at 068928bc9b30e24f2155b64e74424142c87b7121 ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47747559864)).

- headless_scene_pass_isolates_joint_skinning_palettes_per_batch: 1 passed.
- headless_scene_pass_casts_independently_skinned_directional_shadows_into_pixel_output: 1 passed.
- Both tests ran explicitly with the Vulkan backend on Mesa lavapipe; their pixel assertions were not skipped.
- Ubuntu and Windows workspace validation also passed, including formatting, strict Clippy, tests, check, and headless lifecycle smoke.

This closes the software-GPU regression gap for palette isolation and independently skinned directional shadows. It does not establish compatibility on physical GPU drivers or visual correctness for a real imported animated model. Next: physical-GPU animated-model acceptance; full 7.4.4 remains open.


## 7.4.4.4 — Physical GPU regression validation (2026-12-07)

The two explicit ignored GPU pixel regressions were run locally on the user's Kali host after adding adapter diagnostics in commit `ff306d4970d918164f4c7f56694560bbbc62ba1d`.

- `headless_scene_pass_isolates_joint_skinning_palettes_per_batch`: 1 passed, 0 failed.
- `headless_scene_pass_casts_independently_skinned_directional_shadows_into_pixel_output`: 1 passed, 0 failed.
- Both runs reported wgpu adapter `Intel(R) UHD Graphics 770 (ADL-S GT1)`, device type `IntegratedGpu`, backend Vulkan, Intel open-source Mesa driver 26.0.8-1. This is physical-GPU execution, not llvmpipe/lavapipe.
- CI #1070 passed all three jobs: Ubuntu workspace, Windows workspace, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47758272335)).

The targeted geometry palette-isolation and skinned directional-shadow pixel regressions now have both software-Vulkan CI coverage and physical Intel GPU execution evidence.

**Status at the time of this 2026-12-07 checkpoint:** no checked-in sample asset or showcase path existed yet. This was superseded by the 2026-12-08 Animated Fox showcase checkpoint below. Physical-GPU visual review is still required before accepting full Phase 7.4.4.


## 7.4.5 — Animation Pose Semantics (2026-12-08)

**Status: ACCEPTED — 2026-12-08.**

This subphase was audited against the existing runtime implementation at `f68c3d1a6b31421530ac36bc5e3138329e5e98ba`. No duplicate implementation was added: the required semantics and regression coverage already exist.

### 7.4.5.1 — Current-pose and bind-pose evaluation contract

Implemented in `crates/zyne-runtime/src/imported_model_pose.rs`:
- `ImportedModelPose::evaluate()` evaluates channels over the snapshot's current local pose. Properties not targeted by the clip retain their current-pose values.
- `ImportedModelPose::evaluate_from_bind_pose()` explicitly starts from the imported asset's exact bind pose. Untargeted nodes retain their imported matrices, including shear.
- Untargeted matrices remain matrix-preserving; TRS animation targeting a sheared base matrix returns `AnimatedShearUnsupported` rather than silently decomposing or losing affine data.
- Target-node and pose-shape errors are reported; evaluation produces a new snapshot and does not mutate its source.

### 7.4.5.2 — Hierarchy and instance regression coverage

Existing tests cover:
- Parent/child local pose evaluation followed by hierarchy global-transform evaluation.
- Preservation of untargeted node matrices, including shear.
- Two scene entities referencing the same imported asset while retaining independent pose snapshots.
- Transactional registry behavior: a failed evaluation leaves the previous pose unchanged and does not affect another entity.

### 7.4.5.3 — Clip-switch and playback validation

Existing runtime/controller behavior and tests cover:
- Explicit bind-pose evaluation prevents properties from a previous clip leaking into a new clip.
- `ImportedModelAnimationRegistry::switch_clip()` evaluates the new clip from bind pose at time zero and commits the new controller only after pose evaluation succeeds.
- Controller `seek()` and `update()` evaluate the selected clip from bind pose at the requested/current playback time, avoiding frame-to-frame accumulation.
- Failed playback or pose evaluation does not commit staged playback state or a partial pose.

Validation:
- Source audit: `ImportedModelPose::evaluate`, `evaluate_from_bind_pose`, `ImportedModelPoseRegistry::evaluate`, `evaluate_from_bind_pose`, and `ImportedModelAnimationRegistry::{register, seek, switch_clip, update}`.
- CI #1118 succeeded at `f68c3d1` on Ubuntu, Windows, and the Mesa lavapipe GPU pixel-regression job ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48014713824)).
- User-confirmed Kali validation at `37c2faf` passed formatting, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check`; the working tree was clean.
- CI #1119 succeeded on Ubuntu, Windows, and Mesa lavapipe GPU regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48022787661)).

Acceptance: **7.4.5 ACCEPTED.**

Explicit scope limits:
- No animation blending, state machine, IK, retargeting, motion matching, or editor UI.
- This subphase does not close 7.4.4.4. The Fox sample and reproducible showcase are now implemented; physical-GPU visual review at multiple poses through geometry and directional-shadow passes remains required for 7.4.4 visual acceptance.


## 7.4.4.4 — Animated Fox showcase implementation checkpoint (2026-12-08)

**Status: IMPLEMENTED; CI verified; user local execution and physical-GPU visual review pending.**

- Added the Khronos glTF Sample Asset Fox at `assets/showcase/fox/Fox.glb`, pinned to upstream revision `e124e8d8d7330a5372bc2b4d00d39a4a9d7997ea`. Its Git blob SHA-1 `1ef5c0d05658caea339680fe581aa2c8302b3365` matches the upstream binary. Attribution and CC0 / CC BY 4.0 contributions are documented alongside the asset.
- Added `Application::run_scene_with_animated_models` to update imported animation controllers before material/texture synchronization, imported mesh extraction, and draw submission. Imported-model rendering uses the same per-instance joint palettes for lit geometry and directional shadows.
- Added runnable example `crates/zyne-runtime/examples/animated_model_showcase.rs`: textured Fox, procedural imported-model ground receiver, directional key light, fill light, orbit camera, and controls for Survey / Walk / Run plus initial/middle/final pose inspection.
- Added `crates/zyne-runtime/tests/animated_fox_asset.rs`; the bundled GLB import test verifies the three clips, skin, image, retained joint influences, and finite/different initial, middle, and final evaluated poses for each clip.
- Runtime integration commit: `c70ae119d992c3d730a7e930cfbb08c6d07b0181`.
- Showcase and asset acceptance commit: `b9c233929a7fbfa12e121de8938df0672d0cc8e4`; formatting correction `cf9abe32efa556f6329638aa7af542dfb7def064`; Clippy example-length annotation `494d869f44dc55d583c6efdafad6cb862a7f5ec7`.
- CI #1124 succeeded on Ubuntu and Windows workspace validation and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48026894570)). The bundled Fox importer/pose integration test passed on Ubuntu.
- User local validation and physical Intel UHD Graphics 770 visual review are still required. Inspect initial, middle, and final samples for all three clips; verify deformation, grounding, texture, and directional shadow coherence.
- Do not mark 7.4.4.4 or full 7.4.4 accepted until the physical-GPU visual review is recorded.


## Phase 7.4.4.4 — Physical-GPU animated Fox visual acceptance: ACCEPTED (2026-12-09)

- User-confirmed physical-GPU showcase run on Intel UHD Graphics 770 (ADL-S GT1), Vulkan IntegratedGpu, Intel open-source Mesa driver. Adapter selection was Intel UHD 770, not llvmpipe; application initialized, created its window, ran, and shut down successfully.
- User directly observed all three clips: Survey, Walk, and Run. Two screenshots show distinct poses, visible skeletal deformation, textured Fox geometry, and coherent directional shadows on the ground.
- User-confirmed local workspace validation at `9f93369` passed formatting, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check`.
- CI #1126 passed Ubuntu, Windows, and Mesa lavapipe GPU regression jobs ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48027902633)).
- Caveats: Vulkan validation layer was unavailable; fixed-update catch-up warnings were present but non-fatal. No claim that every sample time was captured separately.
- **7.4.4.4 ACCEPTED; complete 7.4.4 ACCEPTED (2026-12-09).**


## Phase 7.4 current status reconciliation — 2026-12-09

**Current status: 7.4.1–7.4.5 ACCEPTED; complete 7.4.4 ACCEPTED.** The physical-GPU animated Fox acceptance below supersedes earlier historical entries in this document that described visual review as pending. Those entries are retained as dated history and are not the current status.

The accepted 7.4.4.4 evidence is the user's physical Intel UHD Graphics 770 (ADL-S GT1) Vulkan run and visual review of Survey, Walk, and Run, with two supplied screenshots showing distinct skinned poses, textured geometry, and coherent directional ground shadows. CI #1126 passed Ubuntu, Windows, and Mesa lavapipe GPU regression jobs; user-confirmed local workspace validation passed at `9f93369`. Caveats remain: Vulkan validation layer was unavailable; non-fatal fixed-update catch-up warnings appeared; not every clip sample was separately archived.

**Out of scope for Phase 7.4:** animation blending and state machine (planned Phase 7.5), IK, retargeting, motion matching, and editor UI. Phase 7 overall remains partial until its remaining acceptance scope is completed.

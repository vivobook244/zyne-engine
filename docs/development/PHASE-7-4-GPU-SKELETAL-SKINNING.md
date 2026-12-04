# Phase 7.4 — GPU Skeletal Skinning

**Status:** 7.4.1 and 7.4.2 accepted; 7.4.3 next; 7.4.4 open  
**Checkpoint date:** 2026-12-04  
**Branch:** `main`

## Objective

Connect the imported glTF skin data and evaluated CPU animation pose to the renderer's GPU vertex path. Preserve the existing unskinned rendering behavior. Do not claim animated character rendering until hierarchy-aware transforms, GPU deformation, shadow consistency, and physical-GPU visual validation are complete.

## Subphase plan

| Subphase | Scope | Status |
|---|---|---|
| 7.4.1 | CPU joint-palette evaluation | **ACCEPTED** |
| 7.4.2 | Preserve joint influences through mesh conversion and GPU vertex layout | **ACCEPTED** |
| 7.4.3 | GPU vertex skinning | **NEXT — NOT STARTED** |
| 7.4.4 | Hierarchy-aware animated renderer integration and visual validation | **OPEN** |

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

**Status: NEXT — NOT STARTED**

Design and implementation requirements:
1. Inspect device limits and existing bind-group/pipeline layout conventions before choosing a palette transport.
2. Define an explicit, bounded joint-palette capacity and deterministic behavior for out-of-range joint indices; do not silently read invalid palette entries.
3. Upload per-skinned-instance palette data without breaking existing unskinned draw paths or material/lighting bindings.
4. Apply weighted skin matrices to vertex positions and correctly transform normals. Define and test behavior for zero total weights, zero influences, and malformed/non-finite palette data.
5. Keep the shadow vertex path consistent with the deformed position so animated characters cast matching shadows.
6. Add CPU-side packing/layout tests and WGSL validation. Add headless GPU pixel/readback tests where the existing test harness supports them.
7. Preserve all existing non-skinned rendering behavior and keep GPU resource ownership/lifetimes explicit.

Acceptance:
- Shader consumes both four-wide influence sets (up to eight influences).
- Joint palette upload and binding are validated against the declared capacity.
- A deterministic known-pose fixture proves expected vertex deformation; malformed/out-of-range data cannot cause undefined indexing.
- Main and shadow passes use equivalent skinned positions.
- Existing unskinned renderer tests and showcases remain unchanged.
- CI passes on Ubuntu and Windows; user runs the full Kali validation suite.
- Physical-GPU visual review is required before claiming this alone completes animated rendering.

Do not add animation blending, state machines, IK, retargeting, or editor UI to this subphase.

## 7.4.4 — Hierarchy-aware Animated Renderer Integration

**Status: OPEN — DEPENDS ON 7.4.3**

- Extract the correct world transform from scene hierarchy for mesh instances.
- Connect evaluated local pose, joint palette, mesh-node transform, and per-instance skin resources to draw submission.
- Handle multiple mesh instances/skin bindings without sharing the wrong palette.
- Verify animated geometry and matching shadows in a physical-GPU showcase.
- Keep renderer-neutral animation and asset data independent from wgpu-specific implementation where practical.

## Next action

Begin 7.4.3 with a focused audit of the current render pipeline, bind-group layouts, draw batching, and shadow pass. Make the palette transport/capacity decision before changing shader interfaces.

# Phase 7.4 — GPU Skeletal Skinning

**Status:** 7.4.1 and 7.4.2 accepted; 7.4.3 implemented pending local/GPU validation; 7.4.4 open  
**Checkpoint date:** 2026-12-04  
**Branch:** `main`

## Objective

Connect the imported glTF skin data and evaluated CPU animation pose to the renderer's GPU vertex path. Preserve the existing unskinned rendering behavior. Do not claim animated character rendering until hierarchy-aware transforms, GPU deformation, shadow consistency, and physical-GPU visual validation are complete.

## Subphase plan

| Subphase | Scope | Status |
|---|---|---|
| 7.4.1 | CPU joint-palette evaluation | **ACCEPTED** |
| 7.4.2 | Preserve joint influences through mesh conversion and GPU vertex layout | **ACCEPTED** |
| 7.4.3 | GPU vertex skinning | **IMPLEMENTED — PENDING ACCEPTANCE** |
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

**Status: IMPLEMENTED — PENDING ACCEPTANCE (2026-12-04)**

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
- Both CI platforms passed formatting, strict Clippy, workspace tests (**347 passed, 0 failed, 2 ignored**), workspace check, and headless lifecycle smoke.
- The GPU pixel-readback regression remains ignored by default because it requires a headless GPU adapter; CI success does not mean this GPU test executed.
- User-confirmed Kali validation and explicit GPU readback are still pending.

Acceptance still required:
- Pull the current main and run the complete local validation suite.
- Run the GPU regression explicitly on a GPU-capable host:
  cargo test -p zyne-graphics headless_scene_pass_applies_joint_skinning_to_pixel_output -- --ignored --nocapture
- Confirm the translated pixel appears at the expected readback location and the original center is no longer covered.
- Keep the unskinned path and existing renderer regressions passing.

Explicit scope limits:
- Runtime scene extraction does not yet supply a distinct evaluated palette for each entity/skin instance.
- All transforms inside one MeshRenderBatch share its palette.
- No hierarchy-aware animated scene rendering or physical-GPU character showcase is claimed. Those remain 7.4.4 work.
- Do not add animation blending, state machines, IK, retargeting, or editor UI to this subphase.

## 7.4.4 — Hierarchy-aware Animated Renderer Integration

**Status: OPEN — DEPENDS ON 7.4.3**

- Extract the correct world transform from scene hierarchy for mesh instances.
- Connect evaluated local pose, joint palette, mesh-node transform, and per-instance skin resources to draw submission.
- Handle multiple mesh instances/skin bindings without sharing the wrong palette.
- Verify animated geometry and matching shadows in a physical-GPU showcase.
- Keep renderer-neutral animation and asset data independent from wgpu-specific implementation where practical.

## Next action

After 7.4.3 CI and local/GPU validation are accepted, begin 7.4.4 by connecting hierarchy-aware scene transforms and evaluated per-instance palettes to renderer submission.

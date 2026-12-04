# Phase 7.2 — Skeletal Asset Import

Status: **7.2.1–7.2.7 accepted — animation clip import complete**  
Latest validation head: `9c7378a46cd85e82b426c8a6d3458b8a5e869b0d`  
Last updated: 2026-12-04

## Objective

Import the CPU-side glTF data needed to represent skeletal assets while preserving source indices and validating malformed references and vertex data. This phase imports data only; runtime skinning, GPU skinning, animation playback, and joint-palette evaluation are separate work.

## Subphase history

### 7.2.1 — Node Hierarchy Import

Status: **complete**

- Imported node indices, names, parent/child relationships, mesh references, and local transforms.
- Validated finite transforms and invalid multiple-parent hierarchy references.
- Exported imported nodes through the asset crate API.
- CI #844 passed on Ubuntu and Windows; user confirmed local validation.

### 7.2.2 — Skin Definitions

Status: **complete**

- Added `ImportedSkin` with source index, optional name, joint node references, and optional skeleton root.
- Added node-to-skin references.
- Preserved source-document ordering.
- CI #847 passed on Ubuntu and Windows; user confirmed local validation.

### 7.2.3 — Inverse Bind Matrix Import

Status: **complete**

- Imported inverse-bind matrices in joint order and column-major layout.
- Missing accessor defaults to one identity matrix per joint.
- Validated accessor count, readable data, and finite matrix values.
- Final implementation/style commit: `e72219297b3da5adc1f721ec6463bd3b8d918583`.
- CI #849 passed on Ubuntu and Windows; user confirmed local validation.

### 7.2.4 — Skin Data Validation

Status: **complete**

- Rejected empty joint lists and duplicate joint node references.
- Validated joint node references, optional skeleton root references, and node skin references.
- Final implementation commit: `821f68c32f22e4f4cc5b056c53bebf17714bcad1`.
- CI #852 passed on Ubuntu and Windows.
- User-confirmed Kali validation: formatting, strict Clippy, workspace tests, workspace check, and diff check passed; 295 passed, 0 failed, 0 ignored. Working tree clean and synchronized with `origin/main`.

### 7.2.5 — Vertex Joint Influences

Status: **complete**

Final documentation checkpoint: `23e3a9bb13881c5e449e86615901f24c2c3fd068`.

Implemented:

- Added optional `joint_indices` and `joint_weights` to `ImportedPrimitive`, each storing eight values per vertex.
- Read glTF `JOINTS_0` / `WEIGHTS_0` and optional `JOINTS_1` / `WEIGHTS_1`.
- Combined the two sets in source order: set 0 occupies slots 0–3 and set 1 occupies slots 4–7.
- Rejected incomplete attribute pairs and set 1 without set 0.
- Validated each present attribute's element count against the primitive vertex count.
- Rejected negative and non-finite weights.
- Normalized positive per-vertex weight totals deterministically using an f64 accumulator.
- Preserved an all-zero weight vector when its total is zero.
- Added regression tests for eight influences, normalization, zero totals, incomplete pairs, invalid weights, and count mismatches.
- Updated runtime test fixtures for the expanded public `ImportedPrimitive` shape.

Validation evidence:

- CI #862 succeeded on Ubuntu and Windows at implementation commit `8f1b48a`; CI #864 succeeded on the final documentation head `23e3a9b`.
- CI validation included formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke.
- Ubuntu CI test total: 300 passed, 0 failed, 2 ignored.
- User-confirmed Kali validation at `23e3a9b`: `cargo fmt --all -- --check`, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check` all passed.
- User local test total: 300 passed, 0 failed, 2 ignored. Working tree clean and synchronized with `origin/main`.

Deferred to a later binding/runtime subphase:

- Validate each imported joint index against the joint count of the skin bound to a node. This cannot be decided at primitive-import time because a mesh may be instanced by nodes using different skins.
- Build joint palettes, evaluate inverse-bind transforms, CPU/GPU skinning, and animation playback.

## 7.2.5 acceptance record

The 7.2.5 acceptance gate is closed. CI #864 succeeded on Ubuntu and Windows at `23e3a9bb13881c5e449e86615901f24c2c3fd068`; the user then fast-forward pulled that exact head and confirmed all local validation commands passed with 300 passed, 0 failed, and 2 ignored. The working tree is clean and synchronized with `origin/main`.

### 7.2.6 — Skin Binding & Joint Index Validation

Status: **complete — CI and user local validation passed**

Final implementation/style commit: `f0e38f7401c0839edec42cf6c405f362b69c94d5`.

Implemented:
- Validates each node's mesh primitives against the joint count of that node's bound skin.
- Keeps validation at the node/mesh binding level so a mesh reused by nodes with different skins is checked independently for each binding.
- Checks all eight imported influence slots, including slots whose corresponding weight is zero.
- Reports node, mesh, skin, primitive, vertex, influence-slot, offending joint index, and bound skin joint count in the validation error.
- Adds regression coverage for valid bindings, out-of-range indices in zero-weight slots, shared meshes bound to skins with different joint counts, and unskinned nodes.

Validation evidence:
- CI #870 succeeded on `ubuntu-latest` and `windows-latest` at `f0e38f7401c0839edec42cf6c405f362b69c94d5`.
- Both runners passed workspace metadata validation, formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke.
- User-confirmed Kali validation at `91f03ad`: formatting, strict locked workspace Clippy, locked workspace tests (304 passed, 0 failed, 2 ignored), locked workspace check, and `git diff --check` all passed. Local `main` is clean and synchronized with `origin/main`.

Runtime skinning, joint-palette evaluation, GPU skinning, and animation playback remain out of scope.

## 7.2.6 acceptance gate

Acceptance gate CLOSED on 2026-12-04. CI #873 succeeded on Ubuntu and Windows at `91f03ad`; user-confirmed Kali validation passed all required commands with 304 passed, 0 failed, and 2 ignored. Working tree clean and synchronized with `origin/main`.



### 7.2.7 — Animation Clip Import

Status: **complete — CI and user local validation passed**

Implementation history includes `56012a6` (animation data model and importer), `27dc5fb` (import regression tests), `ea9d216` (importer insertion correction), `c7c9bfd` (public exports), `fec2d94` (formatting), `7957e82` (API documentation), `cb60341` (scale channel regression), and `9c7378a` (strict-Clippy refactor and final implementation head).

Implemented so far:
- Adds immutable, renderer-neutral imported animation clips and ordered channels.
- Preserves animation index/name, channel index, sampler index, target node index, target path, interpolation, input key times, and typed output values.
- Imports translation, rotation, and scale channels with LINEAR, STEP, and CUBICSPLINE interpolation.
- Preserves cubic-spline in/out tangents in source order.
- Rejects unsupported morph-target weight channels, unreadable accessors, non-finite or non-increasing key times, invalid output counts, and non-finite output values with animation/channel context.
- Regression tests cover translation, rotation, scale, cubic-spline tangents, invalid key times, output-count mismatch, and non-finite output values.

Validation evidence:
- CI #894 succeeded on `ubuntu-latest` and `windows-latest` at `9c7378a46cd85e82b426c8a6d3458b8a5e869b0d` ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47245721271)). Both platform jobs passed.
- User-confirmed Kali validation at `9c7378a`: `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace`, `cargo check --locked --workspace`, and `git diff --check` all passed.
- User local workspace test total: **307 passed, 0 failed, 2 ignored**. The two ignored tests require a headless GPU adapter. Working tree was clean and synchronized with `origin/main`.
- Cargo emitted only the existing workspace metadata warnings for unused `authors` and `repository` fields; strict Clippy and all validation commands succeeded.

Deferred: animation playback, pose evaluation, interpolation execution, blending, joint-palette evaluation, skinning, and GPU rendering.

## 7.2.7 acceptance gate — CLOSED

Acceptance gate closed on 2026-12-04. CI #894 and user-confirmed Kali validation both passed at `9c7378a46cd85e82b426c8a6d3458b8a5e869b0d`; local tests reported 307 passed, 0 failed, and 2 ignored. The implementation imports glTF animation clip data as immutable, renderer-neutral asset data. Preserve source animation order/name, sampler interpolation, input key times, output values, target source-node indices, and channel target paths. Validate accessor counts, finite values, valid target node references, and supported interpolation/output shapes. Unsupported interpolation or malformed animation data must fail explicitly rather than being silently dropped. Keep playback state, pose evaluation, blending, joint-palette evaluation, and GPU skinning out of this import subphase.

## Historical next acceptance gate — 7.2.6

Begin **Skin Binding & Joint Index Validation**. Validate joint indices against the joint list of each node's bound skin at the node/mesh binding level, not during primitive import, because one mesh can be instanced by nodes using different skins. Preserve node/mesh/primitive/vertex/influence context in errors and add regression tests for valid bindings, out-of-range indices, and mesh reuse across skins. Runtime skinning and animation playback remain out of scope.


## Next task

Proceed to the Phase 7.3 Animation Runtime design/implementation work: deterministic clip sampling and pose evaluation on the CPU, with explicit boundary, looping, quaternion interpolation, and invalid-data policies. Keep playback state and pose evaluation separate from immutable imported clip data. GPU skinning remains a later phase; do not claim animated rendering until runtime evaluation and renderer integration are implemented and validated.

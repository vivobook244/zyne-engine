# Phase 7.2 — Skeletal Asset Import

Status: **in progress**  
Current implementation head: `8f1b48a6271ff6dcb49279df2ebdb431bb7ffbca`  
Last updated: 2026-12-03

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

Status: **implementation and CI complete; local validation pending**

Implementation head: `8f1b48a6271ff6dcb49279df2ebdb431bb7ffbca`.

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

- CI #862 succeeded on Ubuntu and Windows: formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke all passed.
- Ubuntu CI test total: 300 passed, 0 failed, 2 ignored.
- User local pull and validation have not yet been reported.

Deferred to a later binding/runtime subphase:

- Validate each imported joint index against the joint count of the skin bound to a node. This cannot be decided at primitive-import time because a mesh may be instanced by nodes using different skins.
- Build joint palettes, evaluate inverse-bind transforms, CPU/GPU skinning, and animation playback.

## Next acceptance gate

The user should fast-forward pull the current `main` head, run the standard local validation suite, and confirm a clean working tree. Do not mark 7.2.5 complete until that local validation is confirmed.

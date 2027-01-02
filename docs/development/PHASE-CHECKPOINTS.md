# ZYNE Engine — Phase Checkpoints

**Checkpoint date:** 2026-12-24  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Phase 5 closure record:** `32377d75d2def777a9c64882ce354cb4d317b10d` — Phase 5 visual acceptance and lighting/shadow regression closure.  
**Phase 6 audit record:** `8650caa1ebc4ef178e56b84c622ba366eacdc127` — initial Physics & Collision architecture audit.  
**Phase 6 collision hardening audit:** `4e04a85606f848dd9b7cbbea8b3591827a1d31b2` — collision filtering and sweep-and-prune design.  
**Latest pre-closure validation CI:** GitHub Actions #735 — SUCCESS on Ubuntu and Windows at `4422c96623c36418d0630d6bea3e998ffe15fa49` ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46601834796)).

This file is the compact historical index for tracing project progress across every roadmap phase. It does not replace detailed phase trackers. Statuses distinguish completed acceptance from implemented-but-unverified work and planned work. Update this file whenever a phase checkpoint changes; include the exact commit, CI run, validation evidence, unresolved items, and next step.

## Status legend

- **COMPLETED** — phase acceptance is documented as satisfied.
- **PARTIAL / IN PROGRESS** — implementation exists, but one or more required validation or acceptance items remain open.
- **PLANNED** — implementation has not started.
- **AUDIT REQUIRED** — historical implementation exists, but the current tracker/source/tests need reconciliation before formal closure.

## Master checkpoint index

| Phase | Focus | Checkpoint status | Evidence / tracker | Remaining work |
|---|---|---|---|---|
| 0 | Project Foundation | **COMPLETED** | [Completion record](PHASE-0-COMPLETION.md); completion date 2026-11-04; baseline record [CI](https://github.com/vivobook244/zyne-engine/actions/runs/41787834539), commit `fd24ad5` | No Phase 0 blocker. Later subsystem tests belong to their respective phases. |
| 1 | Platform & Application Core | **PARTIAL — formal closure required** | Trackers: [1.1 review](PHASE-1-1-REVIEW.md), [1.2 window](PHASE-1-2-WINDOW-MANAGEMENT.md), [1.3 events](PHASE-1-3-EVENT-SYSTEM.md), [1.4 input](PHASE-1-4-INPUT-ABSTRACTION.md), [1.5 lifecycle](PHASE-1-5-APPLICATION-LIFECYCLE.md) | Phase 1.5 tracker explicitly says implementation in progress and local validation pending. Reconcile all 1.x acceptance, run desktop lifecycle validation, and close only with evidence. |
| 2 | Rendering Foundation | **COMPLETED at roadmap acceptance level** | [Phase 2.6 tracker](PHASE-2-6-TEXTURES-CAMERA-CONTROL.md); textured 3D model, public camera controls, resize/focus behavior and local GPU validation recorded | Preserve Phase 2 acceptance while later renderer changes evolve. |
| 3 | World, ECS & Scene | **COMPLETED** | [Phase 3 tracker](PHASE-3-WORLD-ECS-SCENE.md); final implementation commit `c92b2cc`; CI #276 and local GPU validation recorded | Parent/child hierarchy, prefabs, hot reload and editor workflows remain intentionally deferred. |
| 4 | Asset & Resource Pipeline | **PARTIAL — 4.1–4.4 complete; 4.5 partial** | [Phase 4 tracker](PHASE-4-ASSETS-RESOURCES.md) | 4.4 validation is recorded complete from user-reported local gates and CI #827. 4.5 persistence and most registry/cache resolution exist; explicit missing-mesh-reference reporting remains open. |
| 5 | Materials, Lighting & Environment | **COMPLETED — 2026-12-01** | [Phase 5.5.1 HDR](PHASE-5-5-1-HDR-FOUNDATION.md), [5.5.2 tone mapping](PHASE-5-5-2-TONE-MAPPING.md), [5.5.3 exposure](PHASE-5-5-3-EXPOSURE-CONTROL.md), [5.5.4 material textures](PHASE-5-5-4-MATERIAL-TEXTURE-INTEGRATION.md), [lighting/shadow closure](PHASE-5-LIGHTING-SHADOW-REGRESSION.md) | No remaining Phase 5 acceptance item reported open. User confirmed physical-GPU visual review passed for lighting balance, shadow placement/quality, HDR/ACES highlights, and resize stability. |
| 6 | Physics & Collision | **COMPLETED — 2026-12-02** | [Phase 6 tracker](PHASE-6-PHYSICS-COLLISION.md); [collision hardening audit](PHASE-6-COLLISION-HARDENING-AUDIT.md) | Roadmap acceptance (collision and trigger detection) passed CI #826 and user-reported local validation/showcase review. Rigid-body dynamics and other documented non-goals remain deferred. |
| 7 | Character & Animation | **COMPLETED — 2026-12-14** | [Phase 7 architecture audit](PHASE-7-CHARACTER-ANIMATION-AUDIT.md); [Phase 7.5 tracker](PHASE-7-5-CHARACTER-ANIMATION-STATE-MACHINE.md); [Phase 7.6 tracker](PHASE-7-6-CONTROLLABLE-CHARACTER-SHOWCASE.md); [Phase 7.7 tracker](PHASE-7-7-CONTROLLABLE-CHARACTER-POLISH.md) | 7.1–7.6 accepted. 7.7.1–7.7.4 accepted; 7.7.5 runtime consistency audit accepted at `d768bc7`. CI #1326 passed Ubuntu, Windows, and Mesa lavapipe. User-confirmed local gates passed (462 passed, 0 failed, 3 ignored), and four physical-GPU movement/camera scenarios passed. Phase 7 is closed; future character-controller extensions remain separate scope. |
| 8 | Camera & Gameplay Framework | **COMPLETED — 2026-12-23** | [8.5 integrated regression](PHASE-8-5-INTEGRATED-REGRESSION-DESIGN.md); final closure commit `6fd8e6e` | All eight agreed visual checks passed; five local validation gates passed (525 passed, 0 failed, 3 ignored); both cross-system integration tests passed; CI passed Ubuntu, Windows, and Mesa lavapipe. Phase 8 is closed. |
| 9 | Audio & Visual Effects | **IN PROGRESS — 9.0–9.3 ACCEPTED; 9.4.2.2 TEXTURED PARTICLE RENDERING IN PROGRESS** | [9.0 audit](PHASE-9-0-BASELINE-ARCHITECTURE-AUDIT.md); [9.1 decision](PHASE-9-1-AUDIO-ARCHITECTURE-DECISION.md); [9.1 foundation](PHASE-9-1-AUDIO-FOUNDATION.md); [9.2 design](PHASE-9-2-AUDIO-SCENE-INTEGRATION-DESIGN.md); [9.3 VFX design](PHASE-9-3-VFX-CONTRACTS-CPU-PARTICLE-SIMULATION.md); [9.4 GPU particle rendering design](PHASE-9-4-GPU-PARTICLE-RENDERING-DESIGN.md) | 9.3.1–9.3.5 accepted. 9.4 design recorded. 9.4.2.2 has a source-compatible `TexturedParticleRenderInstance` input contract (commits `952e038` and `0ecc618`) plus `HeadlessGraphicsContext::create_texture` groundwork (2026-12-29); GPU sampling pipeline, frame APIs, pixel regressions, CI, and local validation remain open. Depth sampling/soft particles, additive blend, trails/beams, bloom, runtime/scene integration, and showcase remain separately scoped. Physical spatial-audio acceptance and integrated showcase remain Phase 9.7. |
| 10 | ZYNE Studio | **PLANNED** | [Roadmap](../ROADMAP.md) | Not started. |
| 11 | Build, Optimization & Release | **PLANNED** | [Roadmap](../ROADMAP.md) | Not started. |

## Phase 5 final acceptance record

Phase 5 closed on 2026-12-01 after the user confirmed the physical-GPU `material_showcase` review:
- Ambient/direct lighting balance — passed.
- Directional shadow placement and quality — passed.
- HDR/ACES highlight behavior — passed.
- Resize stability — passed.
- Runtime interaction checks (mouse orbit/zoom, lighting on three objects, ground shadows, exposure up/down, reset to 0 EV, resize) — passed.
- Directional lighting and directional shadow GPU pixel regressions — passed on the user's Kali environment (each explicit ignored test: 1 passed).
- CI #735 succeeded on Ubuntu and Windows at pre-closure commit `4422c96623c36418d0630d6bea3e998ffe15fa49` ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46601834796)).

The visual acceptance evidence is user-reported. No screenshot is claimed as archived. Detailed record: [Phase 5 Lighting & Shadow Regression](PHASE-5-LIGHTING-SHADOW-REGRESSION.md).

## Phase 6 kickoff — Physics & Collision

The roadmap's Phase 6 acceptance remains the target: collision and trigger detection work. The first task is an audit, not an assumed physics-engine implementation:
1. Inventory math primitives and coordinate conventions.
2. Inspect entity transforms, scene ownership, and runtime update/tick order.
3. Search for existing collider, bounds, overlap, ray, or event abstractions.
4. Identify ownership/lifetime constraints and deterministic test locations.
5. Propose a minimal collision/trigger vertical slice that fits current architecture before adding solver features.

Do not introduce an external physics dependency, rigid-body solver, or numbered subphase without evidence and an explicit design decision.

## Phase 6 — Physics & Collision implementation checkpoint

The initial audit and first implementation slice are recorded in [Phase 6 — Physics & Collision](PHASE-6-PHYSICS-COLLISION.md). Implemented scope:
- `zyne-math`: validated `Aabb3`, inclusive boundary intersection, and transformed world bounds supporting rotation, non-uniform scale, and negative scale (commit `e21a701`).
- `zyne-scene`: persistent `Solid`/`Trigger` colliders, deterministic snapshots, and RON persistence (final style commit `e3b361a`).
- `zyne-physics`: deterministic pair identity and `Enter`/`Stay`/`Exit` overlap transitions (CI-green implementation commit `3cb2974`).
- `zyne-runtime`: `ScenePhysicsEngine` contract and `Application::run_scene_with_physics`; physics runs after each successful fixed update and before variable update/render. Runtime integration code (including formatting/import and strict-Clippy corrections) is at `6cacefe`; the tracker and roadmap updates follow in the same work sequence.

Runtime regression coverage verifies that the physics hook executes after each fixed update and remains subject to the existing catch-up cap. The complete initial slice was validated at baseline commit `55287870ec87c683cf8b8408d3030be9910730cd`: CI #776 succeeded on Ubuntu and Windows, and the user reported local Kali gates passing with 261 tests passed, 0 failed, and 2 ignored. Existing non-physics engine entry points remain unchanged.

Deferred: rigid-body solver, response/impulses, continuous collision detection, mesh collision, character controller, spatial broadphase optimization, and combined material/texture rendering entry points.

Next: implement backward-compatible collision layers/masks, then deterministic sweep-and-prune; validate each independently before a practical collision/trigger showcase. See [Collision Hardening Audit](PHASE-6-COLLISION-HARDENING-AUDIT.md). No numbered Phase 6 subphases assigned.
## Phase 6 validation checkpoint — 2026-12-02

Baseline commit: `55287870ec87c683cf8b8408d3030be9910730cd`.

- CI #776: SUCCESS on `ubuntu-latest` and `windows-latest` ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46788883521)).
- User-reported Kali validation: `cargo fmt --check`, strict workspace Clippy, `cargo test --workspace` (261 passed, 0 failed, 2 ignored), `cargo check --workspace`, and `git diff --check` all passed.
- The two ignored workspace tests are headless GPU regressions; the user separately reported running both successfully on Kali.
- Working tree was confirmed clean and local `main` matched `origin/main` before the documentation checkpoint.

## Phase 6 collision hardening audit checkpoint — 2026-12-02

The audit document is [Phase 6 — Collision Hardening Audit](PHASE-6-COLLISION-HARDENING-AUDIT.md), created at commit `4e04a85606f848dd9b7cbbea8b3591827a1d31b2`. It records:
- Current all-pairs overlap detection is quadratic and has no collision layer/mask filtering.
- Proposed backward-compatible `layers: u32` and `mask: u32` collider filter with symmetric pair eligibility.
- Proposed deterministic X-axis sweep-and-prune with persistent UUID tie-breaking and existing inclusive AABB semantics.
- Required brute-force parity, transition, persistence, determinism, and sparse-scene regression tests.
- Rigid-body dynamics, CCD, mesh collision, and external physics dependencies remain out of scope.

## Validation baseline and CI policy

Latest pre-closure code-validation result: **CI #735 succeeded** on both Ubuntu and Windows at commit `4422c96623c36418d0630d6bea3e998ffe15fa49`. This CI result predates the documentation-only Phase 5 closure commits; run CI on the new documentation checkpoint before treating it as green. The earlier code-validation baseline at CI #732 also passed formatting, Clippy, workspace tests, workspace check, and headless lifecycle smoke. User-confirmed ignored GPU regressions passed separately on Kali.

Required collaboration gate:
1. Check the latest `main` workflow before starting a new implementation slice.
2. If running, wait for completion.
3. If successful, continue to the next planned task.
4. If failed, diagnose and fix the failure before adding unrelated work.
5. After each meaningful phase/subphase transition, update its detailed tracker and this checkpoint index with commit and validation evidence.

## Checkpoint update template

Append or revise a phase row and its detailed tracker with:

- Date and exact commit SHA.
- Phase/subphase and scope completed.
- Tests executed and pass/fail counts where available.
- CI run number, conclusion, and platforms.
- Physical GPU/runtime validation when relevant.
- Explicitly open acceptance criteria and deferred non-goals.
- Next task and prerequisites.

Never infer completion from code presence alone. A phase is complete only when its stated acceptance evidence is satisfied.



## Phase 6 collision filtering implementation checkpoint — 2026-12-02

- Implementation commit: `e2e14c7b313b934951b22fde9ce957ba91be9b3f`.
- CI #788: SUCCESS on `ubuntu-latest` and `windows-latest` ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46798691186)).
- CI workspace tests: 266 passed, 0 failed, 2 ignored; formatting, strict Clippy, workspace check, and headless smoke passed.
- Added persistent `CollisionFilter` (`layers` / `mask`) to `Collider3d`, preserving the original constructor and default interaction behavior.
- Legacy RON documents without filter fields deserialize with compatibility defaults; explicit filter values round-trip.
- Physics applies symmetric mask checks and emits `Exit` / `Enter` as filtering changes.
- Sweep-and-prune implementation commit: `142537a702870d6c8ebe106351c84742a8311289`.
- CI #794: SUCCESS on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46806358505)).
- User-reported Kali validation: `cargo fmt --check`, strict locked Clippy, locked workspace tests (272 passed, 0 failed, 2 ignored), locked workspace check, and `git diff --check` all passed.
- Deterministic X-axis sweep-and-prune uses persistent UUID tie-breaking, symmetric collision filters, inclusive interval checks, and the existing full 3D AABB test.
- Regression coverage verifies generated-scene parity against brute force, deterministic ordering, touching boundaries, empty/separated scenes, and reduced narrow-phase checks in sparse scenes.
- Worst-case broad-phase work remains quadratic; rigid-body simulation and other explicit non-goals remain deferred.
- The collision-hardening design acceptance is validated; broader Phase 6 work remains in progress.


## Phase 6 kinematic solid-movement resolution checkpoint — 2026-12-02

- Final implementation/test correction commit: `80fceddc1885146735779daccf48a7cf0c8680ad`.
- CI #817: SUCCESS on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46815010705)).
- CI passed formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke on both platforms; Ubuntu reported 277 passed, 0 failed, 2 ignored.
- Added `PhysicsWorld::resolve_kinematic_motion`: a stateless axis-separated AABB movement query against compatible solid colliders. It blocks movement before contact, permits wall sliding, and ignores triggers.
- Showcase now includes a floor collider and vertical controls (Space / left Shift) to exercise floor blocking; arrow keys continue to move on X/Z.
- Regression tests cover wall blocking, wall sliding, floor blocking, trigger pass-through, incompatible filters, missing collider, and invalid displacement.
- Limitations: stationary solid obstacles, enclosing AABBs for rotated shapes, no rigid-body dynamics/gravity/impulses. This is not a full character controller or general physics solver.
- User confirmed all six local acceptance checks passed on Kali. The supplied `physics_collision_showcase` log records normal startup/shutdown, solid-contact `Enter`/`Exit` transitions, trigger `Enter`/`Exit` transitions, and successful window resize handling from 1280×720 to 1916×1000. The user also confirmed the six movement/collision showcase checks passed; no numerical local test count was supplied.

## 10. Phase 6 final acceptance — 2026-12-02

- Final implementation commit under test: `12c2c55f8c7cfd708c61102b0b0c428b9b8b53c8`.
- CI #826: SUCCESS on the current `main` head, covering the corrected camera-relative movement implementation ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46824078132)).
- User confirmed all six local acceptance checks passed. The showcase log demonstrates runtime startup/shutdown, solid collision contact transitions, trigger overlap transitions, and resize handling. The user-reported visual checks include camera-relative movement and the kinematic collision showcase scenarios; no screenshot or local test-count artifact is claimed as archived.
- Roadmap acceptance — collision and trigger detection work — is satisfied. Phase 6 is therefore **COMPLETED** as scoped by the roadmap.
- Explicitly deferred: rigid-body dynamics, force/velocity integration, gravity, impulse response, friction/restitution, joints, mesh collision, general dynamic-body CCD, and a full character controller. These are not required for this phase's accepted collision/trigger milestone.
- Next roadmap phase: Phase 7 — Character & Animation. Do not silently expand Phase 6 into a general-purpose physics solver.


## Phase 7.2 skeletal asset import checkpoint — 2026-12-03

Detailed tracker: [Phase 7.2 — Skeletal Asset Import](PHASE-7-2-SKELETAL-ASSET-IMPORT.md).

- Phase 7.2.1 Node Hierarchy Import: complete; CI #844 and user local validation passed.
- Phase 7.2.2 Skin Definitions: complete; CI #847 and user local validation passed.
- Phase 7.2.3 Inverse Bind Matrix Import: complete at `e72219297b3da5adc1f721ec6463bd3b8d918583`; CI #849 and user local validation passed.
- Phase 7.2.4 Skin Data Validation: complete at `821f68c32f22e4f4cc5b056c53bebf17714bcad1`; CI #852 passed Ubuntu and Windows. User local validation passed with 295 tests passed, 0 failed, 0 ignored, plus formatting, strict Clippy, workspace check, and diff check.
- Phase 7.2.5 Vertex Joint Influences: complete at final documentation head `23e3a9bb13881c5e449e86615901f24c2c3fd068`; implementation `8f1b48a`. CI #862 and docs-head CI #864 passed Ubuntu and Windows. User-confirmed Kali validation passed formatting, strict Clippy, workspace tests (300 passed, 0 failed, 2 ignored), workspace check, and diff check; working tree clean.
- 7.2.5 imports and combines up to eight glTF joint influences per vertex, validates paired attributes and vertex counts, rejects negative/non-finite weights, normalizes positive totals deterministically, and preserves zero-total weights as zero.
- Joint-index validation against the bound skin's joint count remains deferred to the node/skin binding stage because a mesh may be instanced with different skins.
- Next: Phase 7.2.6 — Skin Binding & Joint Index Validation. Validate each mesh primitive's joint indices against the skin bound to each node instance; one mesh may be reused with different skins. Keep runtime skinning and animation playback deferred.


## Phase 7.2.6 implementation checkpoint — 2026-12-03

- Final implementation/style commit: `f0e38f7401c0839edec42cf6c405f362b69c94d5`.
- CI #870: SUCCESS on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47084661410)).
- Both runners passed workspace metadata validation, formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke.
- Added node/skin binding-aware validation of all imported joint index slots against the bound skin's joint count. Shared meshes are validated independently for each node binding.
- Error context includes node, mesh, skin, primitive, vertex, influence slot, offending joint index, and skin joint count.
- Regression tests cover valid bindings, out-of-range zero-weight slots, shared meshes with different skin sizes, and unskinned nodes.
- User local validation remains pending. Do not treat the subphase acceptance gate as closed until local validation and clean synchronized working tree are confirmed.
- Next: user pulls the CI-green commit and runs the established local validation suite. After confirmation, close 7.2.6 and inspect the roadmap/tracker for 7.2.7.


## Phase 7.1 scene hierarchy implementation checkpoint — 2026-12-04

- Implemented on `main` in scene commits `7ac097b` (runtime entity hierarchy management) and `62caf7f` (hierarchical world-transform propagation), followed by formatting/documentation lint corrections.
- Persistent `SceneEntityId` parent links are stored in scene documents; legacy documents default missing parent fields to `None`.
- Runtime APIs support parent assignment/removal with `KeepLocal`, missing-parent and cycle rejection, deterministic child enumeration, subtree despawn, RON persistence, and parent-first column-major world-matrix composition.
- World transforms remain matrices to preserve shear from composed rotation and non-uniform scale.
- Regression coverage includes missing/self/cyclic parents, stable child ordering, subtree despawn, RON round-trip, ancestor translation propagation, shear preservation, and missing entities.
- CI #873 succeeded on Ubuntu and Windows at final checkpoint head `91f03ad`.
- User-confirmed Kali workspace validation at `91f03ad`: 304 passed, 0 failed, 2 ignored; formatting, strict Clippy, workspace check, and diff check passed. Working tree clean and synchronized with `origin/main`.
- Scope note: this checkpoint records the scene hierarchy/world-matrix API and persistence contract. Runtime scene-renderer extraction still reads local transforms; hierarchy-aware visual rendering is not claimed by this checkpoint and must be addressed before a hierarchy-dependent visual showcase.

## Phase 7.2.6 final acceptance — 2026-12-04

- Implementation/style commit: `f0e38f7401c0839edec42cf6c405f362b69c94d5`.
- Final documentation/validation head: `91f03ad1e00548fd3e3b801ec1e1e0a7c9df7c1d`; CI #873 succeeded on Ubuntu and Windows.
- User-confirmed Kali validation: 304 passed, 0 failed, 2 ignored; `cargo fmt --all -- --check`, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check` all passed.
- Working tree clean and synchronized with `origin/main`; 7.2.6 acceptance gate closed.
- Next skeletal import task: 7.2.7 Animation Clip Import. Runtime playback and skinning remain deferred.


## Phase 7.2.7 implementation checkpoint — 2026-12-04

- Current main implementation head: cb60341b7541e7750ef37810497d31c3b4776796.
- Added renderer-neutral glTF animation clip/channel data and imports for translation, rotation, and scale targets.
- Preserves LINEAR, STEP, and CUBICSPLINE modes, source channel/sampler/node indices, input times, output values, and cubic tangents.
- Rejects unsupported morph-target weight channels, malformed key times/output counts, unreadable accessors, and non-finite output values with contextual import errors.
- Regression coverage added for translation, rotation, scale, cubic tangents, invalid times, output count, and non-finite values.
- CI has not run on this head and user local validation is pending. Do not close or ask the user to treat this as accepted until the workflow and local checks pass.
- Deferred: playback, pose evaluation, blending, joint palettes, skinning, and GPU rendering.


## Phase 7.2.7 final acceptance — 2026-12-04

- Animation clip import is accepted at validation head `9c7378a46cd85e82b426c8a6d3458b8a5e869b0d`.
- CI #894 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47245721271)).
- User-confirmed Kali validation passed formatting, strict locked workspace Clippy, locked workspace tests (**307 passed, 0 failed, 2 ignored**), locked workspace check, and `git diff --check`.
- Local `main` was synchronized with `origin/main`; final working tree was clean.
- Scope accepted: renderer-neutral glTF animation clip/channel import for translation, rotation, and scale with LINEAR, STEP, and CUBICSPLINE data, preserving source identity and cubic tangents; malformed data and unsupported morph-weight channels fail explicitly.
- Deferred: runtime clip sampling/playback, pose evaluation, blending, joint-palette evaluation, skinning, GPU rendering, and hierarchy-aware scene-renderer extraction.

Next: design and implement Phase 7.3 Animation Runtime as a separate CPU-side capability, with deterministic sampling and pose-evaluation tests.


## Phase 7.3 Animation Runtime — final acceptance (2026-12-04)

- Detailed tracker: [Phase 7.3 — Animation Runtime](PHASE-7-3-ANIMATION-RUNTIME.md).
- Final validation head: `6b5b71a56bd555d07f2c7ffb9307e8a3f4a1ee14`.
- CI #918 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47277305793)).
- User-confirmed Kali validation passed formatting, strict locked workspace Clippy, locked workspace tests (**330 passed, 0 failed, 2 ignored**), locked workspace check, and `git diff --check`; working tree clean and synchronized with `origin/main`.
- Accepted scope: 7.3.1 deterministic channel sampling (STEP/LINEAR/CUBICSPLINE), 7.3.2 independent playback state, and 7.3.3 sparse local pose evaluation over source-node-ordered base poses.
- Explicitly deferred: hierarchy-aware renderer extraction, joint-palette evaluation, CPU/GPU skinning, animation blending/state machine, and animated visual showcase.
- Next: Phase 7.4 — begin with joint-palette design/evaluation and audit renderer transform extraction/vertex layout before GPU shader integration. Preserve unskinned rendering and require physical-GPU visual validation before claiming animated rendering.


## Phase 7.4 — GPU Skeletal Skinning checkpoint (2026-12-04)

Detailed tracker: [Phase 7.4 — GPU Skeletal Skinning](PHASE-7-4-GPU-SKELETAL-SKINNING.md).

### 7.4.1 — CPU Joint-Palette Evaluation: ACCEPTED

- Implemented evaluate_joint_palette in crates/zyne-runtime/src/joint_palette.rs.
- Builds hierarchy-aware global transforms from the evaluated source-node-ordered local pose and returns mesh-local joint matrices in skin order: inverse(global_mesh) * global_joint * inverse_bind.
- Preserves affine matrices/shear and validates node hierarchy, skin references, inverse-bind counts, finite matrices/results, and singular mesh transforms.
- CI #929 succeeded on Ubuntu and Windows.
- User-confirmed Kali validation passed with 337 tests passed, 0 failed, 2 ignored, plus formatting, strict Clippy, workspace check, and diff check.

### 7.4.2 — Preserve Joint Influences Through Mesh Conversion and GPU Vertex Layout: ACCEPTED

- Final code validation head: e60511da19ad219d2b2be5bdeb66a18d19d8d215.
- CI #938 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47293510049)).
- User-confirmed Kali validation passed with 343 tests passed, 0 failed, 2 ignored, plus formatting, strict locked workspace Clippy, workspace check, and diff check.
- Eight joint influences survive runtime mesh conversion and are represented in the GPU vertex layout at locations 11–14; existing mesh and instance locations remain stable.
- Explicitly not implemented in 7.4.2: GPU palette upload/binding, shader vertex deformation, hierarchy-aware animated renderer extraction, and animated visual acceptance.

### 7.4.3 — GPU Vertex Skinning: ACCEPTED — 2026-12-05

- Final validation head: `203eaa2ab7829212a09fdd3271b919c0664e4190`.
- CI #963 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47464460088)).
- User-confirmed Kali validation passed formatting, strict locked workspace Clippy, locked workspace tests (**347 passed, 0 failed, 2 ignored**), locked workspace check, and `git diff --check`.
- The explicit ignored GPU regression `headless_scene_pass_applies_joint_skinning_to_pixel_output` passed on the user's GPU-capable Kali host (**1 passed, 0 failed**), confirming the expected translated pixel readback.
- Implementation includes a bounded 128-joint palette, inverse-transpose normal matrices, aligned per-batch storage slots, eight-influence WGSL deformation, invalid-index/weight handling, unskinned fallback, and shared lit/shadow deformation.
- Scope limit: runtime scene extraction does not yet provide a distinct evaluated palette per entity/skin instance. All transforms in one `MeshRenderBatch` share its palette. This is explicitly deferred to 7.4.4; no complete animated scene rendering is claimed.

### 7.4.4 — Hierarchy-aware Animated Renderer Integration: IN PROGRESS — AUDIT / DESIGN

- Source/data-flow audit: [Phase 7.4.4 Renderer Integration Audit](PHASE-7-4-4-RENDERER-INTEGRATION-AUDIT.md), commit `9957045e1d1113a838baef1e6641e520b9a90a43`.
- Audit confirms `Scene::entity_world_transform` exists, but `SceneMeshRenderer` still extracts local `Transform3d` values and groups batches without skin/palette identity.
- The GPU batch currently shares one palette across all transforms in a batch; instance upload currently consumes `Transform3d`, so matrix-valued hierarchy transforms/shear need an explicit path.
- Imported glTF source-node/mesh/skin/animation identities are available in `ImportedAsset`, but no per-scene-instance binding is currently carried into renderer submission.
- Proposed implementation slices: 7.4.4.1 matrix-preserving world-transform extraction; 7.4.4.2 imported model instance binding; 7.4.4.3 per-instance pose/palette submission; 7.4.4.4 multi-instance GPU and visual acceptance.
- Audit the source-node identity path from imported glTF data through asset/scene entity assignment and runtime pose evaluation.
- Establish authoritative hierarchy world transforms for render extraction; avoid applying mesh-node transforms twice.
- Connect evaluated local poses and mesh-local joint palettes to the correct entity draw submission.
- Guarantee per-instance palette ownership/isolation, including two instances with different skins or poses.
- Preserve unskinned rendering and verify matching lit/shadow deformation.
- Add focused CPU/runtime regressions, then GPU/readback and physical-GPU showcase validation.
- Do not claim animated character rendering until the complete 7.4.4 acceptance is met.


## Phase 7.4.4.1 — Matrix-preserving World-transform Render Extraction (2026-12-05)

- Detailed tracker: [Phase 7.4 — GPU Skeletal Skinning](PHASE-7-4-GPU-SKELETAL-SKINNING.md); implementation audit: [Phase 7.4.4 Renderer Integration Audit](PHASE-7-4-4-RENDERER-INTEGRATION-AUDIT.md).
- Accepted code validation head: `049dac8b25fffaa4bcdada81d94fa95596bcfef1`.
- CI #997 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47471801646)); both platforms passed formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke.
- Added matrix-backed mesh batches and routed `SceneMeshRenderer` through `Scene::entity_world_transform`; matrices remain intact through instance upload, normal-matrix generation, and shadow bounds.
- Legacy `Transform3d` batch constructors and transform-only normal handling remain available.
- Added tests for hierarchy composition with shear, affine transformed bounds, and inverse-transpose normal matrices.
- **7.4.4.1 ACCEPTED.** No physical-GPU animated-character visual acceptance is claimed; no animation pose/palette is yet bound to each scene entity draw.
- **7.4.4.2 Imported Model Instance Binding: ACCEPTED — 2026-12-05.** Code validation head `8650d8c392788bbf2fc27064fd52b06f4d42b82b`; CI #1006 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47475351003)).
- Added explicit runtime binding types for model resource identity, scene entity identity, source node/mesh/skin indices, and converted primitive mesh resource IDs. Registry validation covers source/resource mismatches, primitive count, duplicate entities, and independent instances sharing one model.
- Scope limit: the registry is not yet consumed by `SceneMeshRenderer`; evaluated poses, joint-palette draw submission/isolation, and physical-GPU animated visual acceptance remain open.
- **Next: 7.4.4.3 Per-instance Pose and Joint-palette Submission.** Resolve each registered entity/model binding into the correct evaluated pose and mesh-local palette, then submit palette-isolated batches.


## Phase 7.4.4.2 — Imported Model Instance Binding (2026-12-05)

- Detailed tracker: [Phase 7.4 — GPU Skeletal Skinning](PHASE-7-4-GPU-SKELETAL-SKINNING.md); renderer integration audit: [Phase 7.4.4 Renderer Integration Audit](PHASE-7-4-4-RENDERER-INTEGRATION-AUDIT.md).
- Accepted code validation head: `8650d8c392788bbf2fc27064fd52b06f4d42b82b`.
- CI #1006 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47475351003)); both platforms passed workspace metadata validation, formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke.
- Runtime now provides explicit `ImportedModelInstanceBinding`, `ImportedModelNodeBinding`, and `ImportedModelBindingRegistry` APIs. Bindings preserve scene entity/model identity, imported source node/mesh/skin indices, and converted primitive mesh resource IDs.
- Tests cover explicit source mapping, two entities referencing one model, duplicate registration, skin and primitive mismatch, wrong resource kinds, and unknown source indices.
- **7.4.4.2 ACCEPTED.** The registry is not yet wired into `SceneMeshRenderer`; no per-instance pose/palette submission or animated-character visual acceptance is claimed. Next: **7.4.4.3 — Per-instance Pose and Joint-palette Submission**.


### 7.4.4.3 — Per-instance Pose and Joint-palette Submission: IMPLEMENTED; shadow GPU validation pending (2026-12-07)

- CI #1054 succeeded on Ubuntu and Windows at code head `355a7151bc74cb208161d136e676377e108bad9f` ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47738857876)).
- Runtime resolves imported model bindings and per-entity poses into primitive draw records, composes scene entity world and imported node global matrices once, and attaches an isolated palette to each skinned primitive batch.
- Imported primitive mesh synchronization is revision-aware, deduplicated, staged before cache commit, and retains unrelated ordinary scene mesh allocations.
- GPU regression `headless_scene_pass_isolates_joint_skinning_palettes_per_batch` verifies two distinct palette deformations in the same geometry frame.
- Source audit confirms the same batch dynamic palette offset is bound in both shadow and HDR geometry passes, and both WGSL vertex entry points call shared `skin_vertex`.
- Remaining: direct shadow-map readback for multiple skinned batches and physical-GPU visual review. Do not mark 7.4.4.3 or 7.4.4 complete yet.




## 7.4.4.3 — Skinned Shadow Palette Regression (2026-12-07)

- Added `headless_scene_pass_casts_independently_skinned_directional_shadows_into_pixel_output`, exercising two skinned casters with distinct opposing joint palettes and checking two shadowed receiver pixels plus a lit control pixel.
- Formatting correction: CI #1059 failed only at `cargo fmt --all -- --check` on Ubuntu and Windows; commit `264543f` fixed the three formatting differences.
- CI #1060 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47743019944)).
- The new pixel test remains ignored by normal CI because it requires a headless GPU adapter. Its actual GPU execution and physical-GPU visual review remain pending.
- **Next: 7.4.4.4 — GPU and visual acceptance.** Do not mark full 7.4.4 complete until explicit GPU execution and animated-model review are recorded.

## 7.4.4.4 — Mesa GPU pixel regressions (2026-12-07)

- Added a dedicated Mesa lavapipe/Vulkan CI job to explicitly execute both ignored GPU pixel regressions.
- CI #1065 passed on Ubuntu and Windows at 068928bc9b30e24f2155b64e74424142c87b7121 ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47747559864)).
- Per-batch joint-palette geometry isolation: 1 passed.
- Independently skinned directional shadow pixel regression: 1 passed.
- Workspace formatting, strict Clippy, tests, check, and headless lifecycle smoke passed on both platforms.
- Software Vulkan pixel validation is now recorded; physical-GPU driver validation and review of a real animated imported model remain outstanding. Full Phase 7.4.4 is not yet accepted.


## Phase 7.4.5 — Animation Pose Semantics implementation audit (2026-12-08)

- Existing implementation audited at `f68c3d1a6b31421530ac36bc5e3138329e5e98ba`; no duplicate feature implementation was needed.
- `ImportedModelPose::evaluate()` retains current-pose semantics; `evaluate_from_bind_pose()` provides explicit clip-replacement semantics while preserving exact untargeted imported matrices.
- Existing regressions cover parent/child hierarchy evaluation, untargeted shear preservation, independent entity poses over one shared asset, transactional failure behavior, and preventing previous-clip properties from leaking into a new bind-pose evaluation.
- `ImportedModelAnimationRegistry` uses bind-pose evaluation for register, seek, switch, and update; controller/playback changes are staged and committed only after successful pose evaluation.
- CI #1118 succeeded on Ubuntu, Windows, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48014713824)).
- **7.4.5 ACCEPTED — 2026-12-08.** User-confirmed Kali validation passed at `37c2faf`; CI #1119 succeeded on Ubuntu, Windows, and Mesa lavapipe ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48022787661)).
- Explicitly excluded: blending, state machines, IK, retargeting, motion matching, and editor UI.
- 7.4.4.4 now has a checked-in, attributed Fox GLB and reproducible showcase; physical-GPU review of multiple poses through geometry and directional-shadow passes remains pending.


## Phase 7.4.4.4 — Animated Fox showcase implementation (2026-12-08)

- Checked in Khronos Fox GLB, pinned to source revision `e124e8d8d7330a5372bc2b4d00d39a4a9d7997ea`; upstream Git blob SHA-1 matches exactly. Per-contribution attribution and license information are in `assets/showcase/fox/README.md` and `LICENSE.md`.
- Added `Application::run_scene_with_animated_models` and runnable `animated_model_showcase` example, including Survey / Walk / Run selection, playback control, pose scrubbing, orbit camera, a ground receiver, and directional lighting.
- Added a bundled-asset integration test; CI #1124 passed Ubuntu and Windows workspace validation plus Mesa lavapipe GPU regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48026894570)). The new Fox GLB import/pose test passed on Ubuntu.
- **Status: implementation and CI complete; user local validation and physical-GPU visual review pending.** Run the example on Intel UHD Graphics 770 and record the initial, middle, and final poses for all three clips, including geometry deformation and directional-shadow output.
- Full Phase 7.4.4 remains open until that visual evidence is reviewed.


## Phase 7.4.4.4 — Physical-GPU animated Fox visual acceptance: ACCEPTED (2026-12-09)

- Reviewed repository head: `9f93369ab5df46d5428e1e9066890ad2f507ea03`, branch `main`; CI #1126 passed on Ubuntu, Windows, and Mesa lavapipe GPU regression jobs ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48027902633)).
- User-confirmed local workspace gates passed at this head: `cargo fmt --all -- --check`, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check`.
- User ran the `animated_model_showcase` example on physical Intel UHD Graphics 770 (ADL-S GT1), Vulkan IntegratedGpu, Intel open-source Mesa driver. The selected adapter was Intel UHD 770, not llvmpipe; application startup, window creation, runtime, and shutdown succeeded.
- User directly confirmed Survey, Walk, and Run all played. Two screenshots provide visual evidence of different poses, mesh deformation, Fox material/texture, and directional ground shadows.
- Caveats retained: Vulkan validation layer was unavailable; fixed-update catch-up warnings appeared but were non-fatal in the supplied run. No claim that every animation sample was separately captured.
- **7.4.4.4 ACCEPTED; complete 7.4.4 ACCEPTED (2026-12-09).** Phase 7 overall remains partial; no later Phase 7 implementation slice is currently defined in the roadmap.


## Phase 7 status reconciliation — 2026-12-09

- Repository baseline: `3c743a0a51d1e5a70439879c166462b98de2fadc` on `main`; CI #1127 succeeded ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48201869077)).
- Accepted scope remains: Phase 7.1 hierarchy core; 7.2.1–7.2.7 skeletal asset import; 7.3.1–7.3.3 animation runtime; 7.4.1–7.4.5 and 7.4.4.1–7.4.4.4, including physical-GPU Fox showcase acceptance.
- The 7.4.4.4 physical-GPU review is **accepted**, not pending. The user's Intel UHD 770/Vulkan run and visual review are recorded in the 7.4 tracker and roadmap. Historical entries that said pending describe earlier checkpoints and are superseded by the dated acceptance record; they are retained as history.
- **7.5 Character Animation State Machine: NOT IMPLEMENTED / NOT ACCEPTED.** Current runtime provides per-entity single-clip playback controls and pose evaluation; no state graph, transition model, or cross-fade implementation was found in the source audit.
- **7.6 Character Animation Showcase: PARTIALLY PRESENT / NOT ACCEPTED.** `animated_model_showcase` demonstrates imported Fox Survey/Walk/Run clip playback, pause/seek, and orbit camera. It does not yet demonstrate a gameplay-controllable character driven by a character state machine.
- Next: define and implement 7.5 against the existing animation controller and pose APIs. Preserve the existing controller API where practical; do not expand Phase 6 into a full character controller. Resolve the missing Jump/Fall animation asset requirement before claiming those states are visually validated.


## Phase 7.5 — Character Animation State Machine design contract (2026-12-09)

- Design contract: [Phase 7.5 — Character Animation State Machine](PHASE-7-5-CHARACTER-ANIMATION-STATE-MACHINE.md).
- Repository baseline before design: `17d9b8dce4d96ffe7698c4669f6155c4695900be` on `main`; CI #1128 succeeded on Ubuntu, Windows, and Mesa lavapipe GPU regression jobs.
- Source audit confirmed the existing `ImportedModelAnimationController` / registry already provide per-entity single-clip playback, pause/resume, speed, looping, seek, update, and transactional clip switching; `ImportedModelPose` provides current-pose and bind-pose evaluation.
- Contract defines `Idle`, `Walk`, `Run`, `Jump`, and `Fall`; explicit source animation indices; immutable caller-supplied movement snapshots; deterministic priority; validated default thresholds (walk 0.1, run 3.0 world units/second); transactional state/controller/pose updates; entity isolation and cleanup.
- The state machine does not own movement, gravity, collision, or ground detection. Cross-fade is deferred pending a matrix-safe two-pose blending contract.
- Fox contains Survey, Walk, and Run only; Jump/Fall visual acceptance requires a suitable additional attributed asset.
- **Status: DESIGN RECORDED; NO STATE-MACHINE CODE IMPLEMENTED; NOT ACCEPTED.**
- Next implementation slice: **7.5.1 — State model and validated configuration**, beginning with pure CPU transition resolution and deterministic tests. CI must remain green before proceeding to 7.5.2.


## Phase 7.5.1 implementation checkpoint — 2026-12-09

- Implemented the five-state enum, caller-owned movement snapshot, validated threshold configuration (defaults 0.1 / 3.0), typed errors, and pure deterministic resolver in `zyne-runtime`.
- Added CPU tests for threshold boundaries, custom/invalid configuration, invalid movement inputs, airborne priority, grounded jump requests, decreasing locomotion, and deterministic repeated sequences.
- Commits: `ee9b105` (implementation/tests) and `29d818f` (public exports).
- CI #1134 was queued at checkpoint time; do not mark 7.5.1 accepted until CI and user-local validation pass.
- No controller/pose integration, per-entity registry, physics, or renderer changes in this slice.
- Next: verify CI #1134; if green, proceed to 7.5.2.


## Phase 7.5.1–7.5.4 — Character Animation State Machine: ACCEPTED (2026-12-09)

- Final validated head: `cbc30f9bd14c20f4a984d4c17904d28460630f7b` (`cbc30f9`).
- 7.5.1 state model/resolver, 7.5.2 per-entity registry, 7.5.3 controller integration, and 7.5.4 scene runtime integration are accepted.
- Runtime integration is frame-transactional: state, controller, and pose registries are staged and committed together only after all entity state transitions and playback updates succeed. Regression tests cover rollback when a later entity fails and when playback advancement fails.
- Controller integration starts playback on state transitions, preserves playback time on repeated states, and preserves an explicit pause on repeated same-state updates.
- CI #1164 succeeded on Ubuntu, Windows, and Mesa lavapipe GPU regression jobs.
- User-confirmed Kali validation at `cbc30f9`: fmt, strict locked Clippy, locked workspace tests, locked workspace check, and diff check passed; working tree clean.
- Test summary: assets 67; core 25; graphics 69 passed / 2 ignored; math 23; physics 21; platform 4; runtime 152; Fox asset integration 1; animated glTF acceptance 1 passed / 1 ignored; runtime smoke 1; scene animation integration 3; scene 47; doctests passed.
- Existing unused workspace `authors` and `repository` manifest warnings remain non-failing.
- Scope exclusions: movement/physics ownership, cross-fade, IK, retargeting, motion matching, and editor UI. Fox supplies Survey/Walk/Run only; Jump/Fall visual acceptance remains pending a suitable attributed asset.
- **Next: 7.5.5 — Regression & Acceptance.** Perform a final contract/source/test audit and record the remaining Jump/Fall visual limitation without claiming full five-state visual acceptance.


## Phase 7.5 — Character Animation State Machine: ACCEPTED (2026-12-09)

- Final validated head: `dc6f28818f022866b1134879f5a45031a2ce8588` (`dc6f288`), branch `main`.
- 7.5.1 state model/resolver, 7.5.2 per-entity state registry, 7.5.3 controller integration, 7.5.4 transactional scene runtime integration, and 7.5.5 regression/acceptance audit are accepted.
- Final audit added `scene_character_animation_update_prunes_despawned_state_and_preserves_live_entities`, proving despawn cleanup does not disturb remaining live entities. Multi-entity frame rollback remains covered.
- CI #1170 succeeded on Ubuntu, Windows, and Mesa lavapipe GPU regression jobs ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48283932188)).
- User-confirmed Kali validation at `dc6f288`: formatting, strict locked Clippy, locked workspace tests, locked workspace check, and `git diff --check` passed; working tree clean at `main...origin/main`.
- Local test summary: assets 67; core 25; graphics 69 passed / 2 ignored; math 23; physics 21; platform 4; runtime 152; Fox asset integration 1; animated glTF acceptance 1 passed / 1 ignored; runtime smoke 1; scene animation integration 4; scene 47. **415 passed, 0 failed, 3 ignored**; doc tests passed.
- Fox contains Survey/Walk/Run only. Jump/Fall state logic and explicit clip selection are covered by tests, but Jump/Fall visual acceptance awaits a suitable attributed asset. Cross-fade remains deferred; the state machine does not own movement or physics.
- **Phase 7.5 ACCEPTED. Next: Phase 7.6 — Controllable Character Showcase.**


## Phase 7.6.4 implementation checkpoint — 2026-12-10

- Accepted prerequisites: 7.6.1 movement controller at `b3974ec`; 7.6.2 third-person follow camera at `83f30ea`; 7.6.3 combined physics + animated-model runtime at `e1bd46c`.
- Implementation code head: `fbc200b9b94680a88788e0ea38444fdeb0094253`.
- Added a backward-compatible fixed-update callback that exposes the runtime-owned `PhysicsWorld` to character movement; the runtime steps that same world after the callback.
- Added explicit animation playback loop-mode selection and regression coverage: Idle/Walk/Run/Jump loop; Fall is one-shot.
- Added `crates/zyne-runtime/examples/controllable_character_showcase.rs`, generated arena geometry and solid obstacle colliders, third-person follow controls, and explicit five-state clip-name validation.
- Selected Vuena Knight from `Vuena/free-low-poly-characters-cc0` (CC0 1.0), with the required `idle`, `walk`, `run`, `jump`, and `fall` clips and a 22-bone Mixamo-named skeleton. The setup script downloads the exact public raw GLB file and checks its signature; the binary is not checked in.
- User-reported local validation: workspace tests and `cargo check` passed; `cargo fmt` found one formatting difference and Clippy found one redundant closure. Both are fixed at `8dbfc4a`. The first EvonX URL returned 404; the script now points to the verified Vuena repository asset at `fbc200b`. CI #1232 is running. Latest-head local validation and physical-GPU visual acceptance are pending.
- **Status: 7.6.4 IN PROGRESS / NOT ACCEPTED.** Next: verify asset download and imported clip names, obtain green CI, have the user run all local gates, then visually review movement, collisions, five animation states, camera, resize, and focus loss.



## Phase 7.6 — Character movement feel checkpoint (2026-12-10)

- Implementation commit: `c7ba7dbfdc481891e986fe726a71134715c7fedd` — [fall gravity and variable-frame character turning](https://github.com/vivobook244/zyne-engine/commit/c7ba7dbfdc481891e986fe726a71134715c7fedd).
- `CharacterMovementConfig` now supports a validated `fall_gravity_multiplier`, defaulting to `2.0`. Gravity remains normal while ascending and is multiplied during descent; the jump impulse and apex height behavior are otherwise unchanged.
- Controllable showcase facing is now updated from the variable-frame callback after camera input, rather than the fixed-tick movement callback. Shortest-angle exponential smoothing is retained, but now advances at render-frame cadence.
- Added CPU regressions for ascent/descent gravity values and invalid fall multiplier values.
- GitHub Actions Rust CI #1247 was queued for the implementation commit when this checkpoint was recorded. Do not treat it as validated until the workflow succeeds on Ubuntu, Windows, and Mesa lavapipe GPU regressions.
- User-local validation and physical-GPU showcase review are pending. The user explicitly follows the sequence: GitHub CI green first, then pull to the local PC, then run local validation as the final gate.
- **Status: IMPLEMENTED; CI AND LOCAL VALIDATION PENDING.** Next: wait for CI; if green, user pulls `main` and runs the established local gates, then re-evaluates fall speed and turning smoothness in the showcase. Tune the multiplier/turn response only from observed results.


## Phase 7.6 — Movement-feel CI correction checkpoint (2026-12-10)

- Final implementation/correction head: `9a53a3028ebca9947ab00907fd77f05cda5daace` (`9a53a30`), branch `main`.
- Follow-up commits after the initial implementation: `76b8adb` (correct config initialization), `b3e4751` (Rustfmt import ordering), and `9a53a30` (remove obsolete fixed-tick facing calculation). These resolve the initial CI failures observed on #1247 and #1249.
- GitHub Actions Rust CI #1251 succeeded on all three jobs: Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48508099801)). The workflow completed with conclusion `success` for head `9a53a30`.
- User-local validation against this head and physical-GPU showcase review remain pending. Do not mark Phase 7.6.4 accepted yet.
- **Status: IMPLEMENTATION + GITHUB CI GREEN; LOCAL VALIDATION AND VISUAL ACCEPTANCE PENDING.** Next: user pulls `main` with `git pull --ff-only`, runs the established local gates, then tests jump/fall speed and smooth direction changes in the showcase. Tune only from observed results.


## Phase 7.6 — Showcase acceptance and regression audit (2026-12-10)

- User-confirmed local validation passed at the pulled documentation/code head: `cargo fmt --all -- --check`, strict locked Clippy, locked workspace tests, locked workspace check, and `git diff --check`.
- User physically tested the controllable-character showcase and confirmed jump/fall and direction-change turning now feel smooth. **Phase 7.6.4 is accepted.**
- CI #1253 succeeded on Ubuntu, Windows, and Mesa lavapipe GPU pixel regression jobs for the corresponding documentation/code head.
- Regression audit 7.6.5 adds controller-level tests for walk/run displacement, jump/landing/re-jump, wall blocking/sliding, independent controllers, and safe behavior after character despawn.
- **Current audit code head:** `b540859c0f7ef44022b7ca1912e5563b2c46f410` (`b540859`); formatting follow-ups: `20b3ced`, `1ebcf60`, `4aa8d1f`, and `b540859`.
- GitHub Actions #1261: Ubuntu and Windows workspace validation passed, including Clippy, tests, workspace check, and runtime smoke. Mesa lavapipe GPU pixel regressions are still in progress. User-local validation remains pending; do not treat 7.6.5 as accepted.
- Next: wait for CI on the regression commit, then user pulls `main` and runs the established local gates. Continue with combined runtime ordering/failure coverage only after this test batch is green.


## Phase 7.6.5 — Combined runtime regression checkpoint (2026-12-10)

- Added application lifecycle tests for fixed movement → physics step → overlap events → variable update → character animation ordering, plus movement-stage and animation-stage failure short-circuit behavior.
- Implementation: `6ece4973615dcfdb4c16833bf6cb8506f9250655`; Clippy/type correction: `70e1cd717c64e5f645685098b5b924fa286555f8`.
- GitHub Actions #1267: Ubuntu workspace validation passed, including fmt, strict Clippy, tests, workspace check, and runtime smoke. Windows and Mesa lavapipe GPU regression jobs remain in progress.
- **Status: 7.6.5 IN PROGRESS.** Wait for all CI jobs to pass before asking the user to pull and run local validation.


## Phase 7.6 — Controllable Character Showcase: ACCEPTED (2026-12-10)

- Final regression/code documentation head before Phase 7.7: `db591dd50db7ae61ed5f1cb7eacbac6603322275`.
- 7.6.1 movement controller, 7.6.2 third-person follow camera, 7.6.3 combined physics/animation runtime, 7.6.4 showcase and movement-feel corrections, and 7.6.5 controller/runtime regression expansion are accepted.
- CI #1267 succeeded on Ubuntu, Windows, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48517382328)).
- User-confirmed local gates passed after pulling `db591dd`: `cargo fmt --all -- --check`, strict locked workspace Clippy, locked workspace tests (439 passed, 0 failed, 3 ignored), locked workspace check, and `git diff --check`.
- The local workspace retained unrelated/pre-existing user changes to `Cargo.lock` and untracked `assets/showcase/controllable-character/vuena-knight.glb`; these were not staged, modified, or discarded.
- The user confirmed the showcase was safe/working after the local acceptance checks. Existing CI Mesa GPU pixel regressions also passed.
- **Phase 7.6 ACCEPTED.** This closes the controllable-character showcase scope; general character-controller features such as slopes, step climbing, moving platforms, root motion, and networking remain explicit non-goals.

## Phase 7.7 — Controllable Character Showcase Polish & Architecture Audit (2026-12-11)

- Detailed tracker: [Phase 7.7 — Controllable Character Showcase Polish & Architecture Audit](PHASE-7-7-CONTROLLABLE-CHARACTER-POLISH.md).

### 7.7.1 — First-update grounded-state bootstrap

- Final code commit: `fd03054317d9a91da36b24a98c9f95dfad48531f` (`fd03054`); tracker/checkpoint docs were committed at `13640db`.
- The controller now probes ground contact before consuming the first jump edge when it has no grounded history and zero vertical velocity.
- Regressions cover first-update jump while spawned grounded and rejection of first-update jump while spawned airborne.
- CI #1272: **SUCCESS** on Ubuntu, Windows, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48523172390)).
- User-confirmed local validation at `13640db`: fmt, strict locked Clippy, locked workspace tests (**441 passed, 0 failed, 3 ignored**), locked workspace check, and `git diff --check` all passed. The two manifest metadata warnings (`authors`, `repository`) remain non-failing.
- **7.7.1 ACCEPTED.**

### 7.7.2 — Controller/entity lifecycle isolation

- Audit found that `CharacterMovementController` held per-character mutable state while accepting an arbitrary entity ID on each update. Reusing one controller with a second live entity could leak vertical velocity and grounded history across characters.
- Controller now binds to the entity on its first successful update and returns `ControllerEntityMismatch { expected, actual }` for another entity. The mismatch is checked before scene mutation; regression verifies controller state and target transform remain unchanged.
- Added `controller_rejects_a_different_entity_without_leaking_movement_state`; existing `despawned_character_is_rejected_without_mutating_controller_state` continues to cover despawn behavior.
- Final code commit: `415bb4e858bc5b0a14da5e32838f1ed121a22747` (`415bb4e`). Earlier implementation/lifetime/formatting attempts: `ce6eb8b`, `288ace7`.
- CI #1278: **SUCCESS** on Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48698553739)).
- User-local validation of the 7.7.2 code/docs head is pending; **do not mark 7.7.2 accepted** until all five local gates pass.
- **Status: IMPLEMENTED; CI GREEN; LOCAL VALIDATION PENDING.**

Next: user pulls the CI-green code and documentation commits on `main`, runs the five local gates, and reports the result. Preserve the existing local `Cargo.lock` modification and untracked Vuena Knight GLB; do not stage, reset, or discard either. After local validation, continue the remaining 7.7 audit queue (ground contact semantics, input timing, camera/character ordering, animation snapshot consistency, and public API contracts).

## Phase 7.7.3 — Ground contact semantics checkpoint (2026-12-11)

- Audit found that the character controller marked a character grounded when the floor was merely within the 0.025-unit probe distance, then zeroed vertical velocity without applying the probe displacement. This could leave the character hovering indefinitely.
- The controller now consumes the resolver's safe downward probe displacement when grounded, settling at the existing kinematic contact skin. The existing solid-only and mutual collision-filter behavior is unchanged.
- Added regressions for snap-down from a small floor gap, trigger floors not supporting characters, incompatible filters not supporting characters, and walking fully off a partially supporting platform.
- Code commits: `bcd776c` (snap-down and tests), `e63f890` (platform fixture correction), `492bd21` (Rustfmt correction).
- CI #1283 is pending on final code head `492bd21`; require Ubuntu, Windows, and Mesa lavapipe success. User-local gates and physical-GPU ground-contact review remain pending.
- **Status: IMPLEMENTED; NOT ACCEPTED.**

## Phase 7.7.3 — Ground contact semantics checkpoint (2026-12-11)

- Audit found that the character controller marked a character grounded when the floor was merely within the 0.025-unit probe distance, then zeroed vertical velocity without applying the probe displacement. This could leave the character hovering indefinitely.
- The controller now consumes the resolver's safe downward probe displacement when grounded, settling at the existing kinematic contact skin. The existing solid-only and mutual collision-filter behavior is unchanged.
- Added regressions for snap-down from a small floor gap, trigger floors not supporting characters, incompatible filters not supporting characters, and walking fully off a partially supporting platform.
- Code commits: `bcd776c` (snap-down and tests), `e63f890` (platform fixture correction), `492bd21` (Rustfmt correction), `35190bb` (Clippy-driven helper extraction; final code head).
- CI #1286 succeeded on Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48702833463)).
- User-local gates and physical-GPU ground-contact review remain pending.
- **Status: IMPLEMENTED; CI GREEN; NOT ACCEPTED.**

## Phase 7.7.5 — Runtime consistency audit (2026-12-11)

- Audit found OrbitCameraController::update() mutated its live state before validating the resulting camera. Large finite cursor deltas could overflow f32 calculations, return an error, and leave the controller corrupted.
- The controller now stages orbit, pan, zoom, and cursor-history changes on a clone, validates the candidate camera, and commits only on success.
- Added invalid_orbit_drag_preserves_controller_state and invalid_pan_preserves_controller_state.
- Commits: c81129b (transactional update and tests), 3d24d99 and 2d5634a (Rustfmt corrections; final code head).
- GitHub Actions #1298 succeeded on Ubuntu, Windows, and Mesa lavapipe GPU regression jobs (https://github.com/vivobook244/zyne-engine/actions/runs/48727794575).
- Camera/character ordering audit notes a one-variable-frame camera-yaw sampling delay for fixed movement; this is documented as a timing trade-off, not changed without a broader callback-contract decision. Animation snapshot audit found current movement facts are based on collision-resolved displacement and final grounded/jump state. Broader API/error-contract review remains open.
- User-local validation of the new code/docs head is pending.
- **Status: IMPLEMENTED; CI GREEN; LOCAL VALIDATION PENDING.**


## Phase 7.7.5 final acceptance — 2026-12-14

- Final code head: `d768bc747339d93c3c3e4d05601f3fc6816eb46e` (formatting-only follow-up to `c7caf7364110508789e799e0efa704b1aa4d2a7b`).
- CI #1326 succeeded on Ubuntu, Windows, and Mesa lavapipe ([run](https://github.com/vivobook244/zyne-engine/actions/runs/49213079382)).
- User-confirmed local validation passed formatting, strict locked Clippy, locked workspace tests, locked workspace check, and `git diff --check`: **462 passed, 0 failed, 3 ignored**.
- User confirmed all four physical-GPU checks passed: walk + camera orbit, run + camera orbit, jump + camera direction change, and land + immediate movement in a new direction.
- The new pre-fixed-update callback synchronizes camera-relative movement once per rendered frame and is covered by zero-fixed-tick and multi-fixed-tick regressions.
- **Phase 7.7.5 ACCEPTED; Phase 7 COMPLETED.**

## Phase 8 architecture audit — Camera & Gameplay Framework (2026-12-14)

The source-and-test audit is recorded in [Phase 8 — Camera & Gameplay Framework Architecture Audit](PHASE-8-CAMERA-GAMEPLAY-AUDIT.md), audited at `01e006b`.

- Existing `Camera3d`, `OrbitCameraController`, and `ThirdPersonCameraController` provide validated renderer-neutral camera math and input-driven controls. Existing game-owned controller state plus `Engine::camera` is a viable ownership baseline; a new camera registry/entity is not justified yet.
- `Engine::on_pre_fixed_update_with_input` provides a frame-sampled input synchronization point before zero or more fixed updates. Phase 7.7.5 already covers the critical camera-relative movement ordering.
- Third-person follow is immediate and has no temporal smoothing or obstruction correction.
- Physics exposes AABB overlap and bounded kinematic movement but no audited public ray/shape query suitable for camera obstruction or general target picking.
- Overlap events are available, but there is no reusable target-selection and interaction-dispatch contract.

Agreed planning sequence:
1. **8.1 Camera Framework Contracts** — confirm ownership/update semantics and preserve current API compatibility; add no abstraction unless a concrete requirement proves it necessary.
2. **8.2 Third-Person Follow & Obstruction** — deterministic smoothing and a properly tested spatial query/camera obstruction path.
3. **8.3 Camera Modes & Aim** — explicit follow/aim transition semantics while retaining the orbit controller.
4. **8.4 Gameplay Interaction** — renderer-neutral target eligibility, deterministic selection, and interaction dispatch.
5. **8.5 Camera & Gameplay Integration Acceptance** — regression matrix and physical-GPU showcase.

Phase 8 scope is agreed, but **implementation has not started**. The immediate next task is the narrow 8.1 source/test design pass. The detailed audit defines test cases, visual acceptance, and non-goals. Do not create camera registries, generic gameplay frameworks, or physics features without demonstrated need.


## Phase 8.1 — Camera Framework Contracts (2026-12-14)

- Source review completed against `main` head `38760d021ff01dd7541790d48d4be72db5ef9df0`.
- Decision record: [Phase 8.1 — Camera Framework Contracts](PHASE-8-1-CAMERA-FRAMEWORK-CONTRACTS.md).
- Existing ownership is retained: game code owns controller state, controllers produce validated `Camera3d`, and `Engine::camera(context, aspect_ratio)` supplies the current viewport camera to the runtime.
- Runtime source confirms the current surface aspect ratio is supplied per rendered frame and camera construction is skipped when surface height is zero. The default `Engine::camera` implementation remains backward-compatible.
- Existing math/controller tests already cover projection validity, resize/aspect-ratio behavior, transactional invalid-input handling, orbit/follow controls, zoom, and movement basis.
- No new camera entity, registry, handle, rig trait, active-camera API, or forced controller unification was justified. No source API or test changes were needed for this design-only subphase.
- **8.1 DESIGN COMPLETE.** This is not code implementation and does not claim Phase 8 acceptance.
- **Next: 8.2 — Third-Person Follow & Obstruction.** Define deterministic temporal smoothing and a proper physics spatial query; overlap events are not a substitute for camera obstruction sweeps.


## Phase 8.2 — Third-Person Follow & Obstruction design checkpoint (2026-12-14)

- Source-grounded design: [Phase 8.2 design](PHASE-8-2-THIRD-PERSON-FOLLOW-OBSTRUCTION-DESIGN.md).
- Confirmed gaps: third-person target following is immediate; the physics crate has no ray/shape cast; scene collider snapshots already provide deterministic IDs, transforms, collider kinds, and filters.
- Proposed additive path: delta-time exponential follow smoothing, a stateless swept-AABB query against compatible solid world-space AABBs, immediate camera pull-in before an obstruction, and damped recovery after the path clears.
- Existing public ThirdPersonCameraConfig field layout and Engine callback ordering are to remain compatible. Camera input stays synchronized in the pre-fixed callback; frame-delta follow/obstruction work occurs in the variable update.
- **Status: IMPLEMENTED IN CODE — CI AND USER-LOCAL VALIDATION PENDING.** Swept-AABB query, follow smoothing, immediate obstruction pull-in, and damped distance recovery are implemented; physical-GPU acceptance remains open.
- Follow smoothing adds `ThirdPersonFollowOptions`, `update_input`, and `update_follow`; obstruction adds `ThirdPersonObstructionOptions`, `set_obstruction_options`, `update_follow_with_obstruction`, and `resolved_distance`. The legacy `ThirdPersonCameraConfig` field layout and existing `update(input, target)` / `camera(target)` APIs remain compatible.
- Obstruction uses a configurable camera AABB sweep against compatible solid colliders, excludes the followed entity, ignores triggers, applies a safety margin, and preserves requested zoom independently from resolved camera distance. Recovery remains damped across frames after a hit clears or moves farther away.
- Added controller regressions for pull-in, multi-frame recovery, followed-entity/trigger exclusion, zoom preservation, invalid options, and no-valid-placement transactional failure. The showcase now uses the scene-aware obstruction update.
- **Next:** CI green, then user-local gates, then physical-GPU wall/corner/recovery/zoom review. Do not mark 8.2 accepted until those gates pass.


## Phase 8.2 — Obstruction integration checkpoint (2026-12-14)

- Implementation head: `ca1b8aac4851168f3034077075184749cb35dafd`.
- Added configurable swept-AABB obstruction resolution to `ThirdPersonCameraController`; the camera pulls inward immediately on collision and recovers exponentially without overwriting requested zoom.
- The controllable-character showcase now supplies its scene and followed entity to the obstruction-aware update.
- Regression tests cover pull-in, smooth multi-frame recovery, trigger/followed-entity exclusion, zoom preservation, invalid options, and transactional rejection when no valid minimum-distance placement exists.
- **Status: IMPLEMENTED; CI, user-local validation, and physical-GPU acceptance PENDING.**

## Phase 8.2 acceptance — 2026-12-16

- Code validation head: `ff2e6092f11d4a986795a16a48b18a4d25c39580`.
- GitHub Actions #1398 succeeded on Ubuntu, Windows, and GPU pixel regressions (Mesa lavapipe): https://github.com/vivobook244/zyne-engine/actions/runs/49508673760.
- User-confirmed local validation: formatting, strict locked Clippy, workspace tests (474 passed, 0 failed, 2 ignored), workspace check, and diff check all passed.
- User-confirmed physical-GPU checklist: camera orbit facing character; approach wall/obstacle; alternate orbit avoids clipping; retreat from obstacle; smooth return to normal orbit; zoom while avoiding obstacle. All six marked done by the user.
- Phase 8.2 — Third-Person Follow & Obstruction: **ACCEPTED**.
- Remaining Phase 8 work: 8.3 Camera Modes & Aim, 8.4 Gameplay Interaction, and 8.5 Integration Acceptance.

## Phase 8.3 kickoff — 2026-12-16

- Design record created at `791aee80768a3c1adabc52898d3d511a7c60b0d0`: [Phase 8.3 — Camera Modes & Aim](PHASE-8-3-CAMERA-MODES-AIM.md).
- Initial modes are limited to Third-person Follow and Aim/Shoulder. Existing OrbitCameraController remains the inspection/orbit path; first-person, camera registry/rig, cinematic sequencing, and split-screen are explicitly out of scope.
- Compatibility requirements: preserve `ThirdPersonCameraConfig`, existing controller APIs, `Engine::camera`, Phase 8.2 obstruction, and Phase 7 camera-relative movement/input ordering.
- Next implementation slice: add validated mode settings/state with deterministic, interruptible transitions and regression tests. Then integrate aim framing into the third-person controller and showcase.
- No implementation or CI/user-local/physical-GPU acceptance is claimed for 8.3 yet.

## Phase 8.3.1 — Follow/Aim mode state and transition contract (2026-12-16)

- Added renderer-neutral Follow/Aim modes, validated framing configuration, and deterministic interruptible transition state.
- Eight regression tests cover defaults, continuity, partition independence, interruption, idempotency, zero/large delta, invalid input, and immediate switching.
- Final code head: `ad99db18db91665f7e94283bd5dc230d5f27c513` (`ad99db1`); CI #1409 succeeded.
- User-confirmed local validation: fmt, strict Clippy, workspace tests (474 passed, 0 failed, 2 ignored), workspace check, and diff check all passed.
- **8.3.1 ACCEPTED.**

## Phase 8.3.2 — Third-person controller and showcase integration (2026-12-16)

- Added controller mode requests and integrated interpolated shoulder framing, aim distance multiplier, and FOV into obstruction-aware camera placement.
- Phase 8.2 obstruction sweeps remain active in Aim. Requested zoom and camera-relative movement basis remain independent of mode state.
- Controllable-character showcase adds **E** to toggle Follow/Aim.
- Added regressions for transition progression, zoom/movement-basis preservation, and Aim obstruction.
- Implementation commits: `d47a644`, `7b17427`, `526827b`, `d2d4383`, `470c384`.
- **Status: IMPLEMENTED; CI, user-local validation, and physical-GPU review PENDING.**
- Next: resolve CI findings, then user runs all five local gates, then physical-GPU Follow/Aim and obstruction checklist. Do not accept 8.3.2 before all three gates pass.

## Phase 8.3.2 — Follow/Aim controller integration (2026-12-16)

- Integrated the validated Follow/Aim mode state with `ThirdPersonCameraController` using additive `request_mode` and `mode_state` APIs; existing public configuration fields and legacy camera APIs remain compatible.
- Aim mode applies shoulder framing, a configurable distance multiplier, and FOV transition. Phase 8.2 swept-AABB obstruction remains active during Aim and transitions.
- Requested zoom and yaw-based movement forward/right are preserved across the mode transition. The showcase toggles Follow/Aim with **E** and requests mode changes in `on_pre_fixed_update_with_input` before fixed movement consumes the camera basis.
- Controller tests cover Aim transition framing, zoom/movement-basis preservation, and obstruction during Aim; the standalone mode-state suite covers deterministic and interruptible transition semantics.
- Implementation commits: `d47a644`, `7b17427`, `526827b`; formatting correction: `e8bccb4`.
- CI on the first integration attempts failed at `cargo fmt --all -- --check` on `third_person_camera.rs`; the formatting-only correction is now committed. Latest CI status must be green before asking the user to pull.
- **Status: IMPLEMENTED; CI PENDING; USER-LOCAL VALIDATION PENDING; PHYSICAL-GPU ACCEPTANCE PENDING.**


### Phase 8.3.2 follow-up corrections — current code head 078edd2

- Follow-up audit corrected mode progression in the non-obstructed `update_follow` path, aligned `resolved_distance` with the active mode multiplier, and preserved the configured Follow FOV across Aim transitions.
- Controller initialization now derives its initial Follow parameters from the existing `ThirdPersonCameraConfig` FOV; a regression covers configured Follow state.
- Camera-mode transition errors are represented by `ThirdPersonCameraError::CameraMode` instead of being hidden behind unrelated errors. The no-valid-camera-placement path retains the last committed safe mode framing.
- Strict CI exposed and corrected formatting, an unused helper, and a mutable-scene test fixture. These corrections are included through `078edd2`.
- Latest code head: `078edd265217805b932eed1b439c16cf8751dbc5`. GitHub Actions #1433 passed on Ubuntu, Windows, and Mesa lavapipe; documentation-only head `3d165df` also passed CI #1434. User-local validation and physical-GPU review remain pending.
- **Current status: IMPLEMENTATION IN PROGRESS; DO NOT PULL FOR ACCEPTANCE UNTIL CI IS GREEN.**


### Phase 8.3.2 CI acceptance update — 2026-12-16

- **Code head:** `078edd265217805b932eed1b439c16cf8751dbc5`.
- **CI #1433:** passed all three jobs — Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions. [Workflow #1433](https://github.com/vivobook244/zyne-engine/actions/runs/49715189170).
- **Documentation head:** `3d165df23f1102112c76e707fb5ce84128965fff`; CI #1434 also passed all three jobs. [Workflow #1434](https://github.com/vivobook244/zyne-engine/actions/runs/49715265392).
- **Status:** implementation and CI accepted; user-local five-gate validation and physical-GPU Follow/Aim/obstruction review remain pending. Phase 8.3.2 and Phase 8.3 are not yet fully accepted.


## Phase 8.3 Aim framing refinement — 2026-12-16

- User visual feedback: the first Aim implementation appeared to shift the camera sideways but did not feel close enough to be a convincing over-the-shoulder view.
- Updated `CameraModeParameters::aim_default` at code commit `af585f2f18da2d5c3f2ee45ab6eabdb3ce470aff`: shoulder offset `[0.78, 0.08]`, distance multiplier `0.68`, and vertical FOV `42°`. Transition duration remains 0.22 seconds.
- Added a regression requiring Aim defaults to use tighter distance/FOV and a meaningful shoulder offset.
- The five local gates passed on the immediately preceding baseline `723840c` (492 passed, 0 failed, 3 ignored). This does not validate the new refinement commit. Latest-head CI and local gates are pending; physical-GPU framing/obstruction review is also pending.
- Preserve Follow behavior, requested zoom, yaw-relative movement, and swept-AABB obstruction. Do not mark 8.3.2 or Phase 8 accepted yet.


## Phase 8.3 Aim framing CI regression correction — 2026-12-16

- CI #1438 for the stronger Aim framing passed formatting and Clippy on Ubuntu/Windows and the Mesa GPU pixel regression job, but failed two runtime camera tests on both operating systems.
- Root causes were stale expected halfway values (still based on the old 0.6 shoulder offset / 0.85 distance multiplier) and an overly strict obstruction assertion that required boom shortening even when the resolver could preserve distance by choosing a collision-free orbit.
- Corrected the halfway expectations to shoulder X `0.39` and distance multiplier `0.84`. The obstruction regression now accepts either safe distance pull-in or a collision-free orbit adjustment.
- Test fix committed at `ec34b48589d33d6515e412098eca7a3ce68a529e`. CI and local validation of this correction are pending. Phase 8.3 remains in progress.


## Phase 8.3 — latest Aim validation and three-perspective decision (2026-12-16)

- Latest code/test correction head: `ec34b48589d33d6515e412098eca7a3ce68a529e`; documentation checkpoint head before this record: `ddef6fba26d8161bd909cf0a8e41c4676d141819`.
- CI #1442 passed all three jobs: Ubuntu workspace, Windows workspace, and Mesa lavapipe GPU pixel regressions ([workflow #1442](https://github.com/vivobook244/zyne-engine/actions/runs/49735110580)).
- User-confirmed local validation after pulling `ddef6fb`: formatting, strict locked Clippy, locked workspace tests, workspace check, and `git diff --check` all passed. Test total: **492 passed, 0 failed, 3 ignored**.
- Physical-GPU visual review of the refined Follow/Aim framing and obstruction behavior remains pending. Do not mark Phase 8.3 accepted until the user confirms that review.
- User approved the three-perspective target: **First Person** (Call of Duty-style), **Third Person Free** (DMC 4/5-style), and **Third Person Fixed Over-the-Shoulder** (RE4 Remake / RE5 / RE6-style). Over-the-Shoulder stays behind a configurable shoulder while mouse look is constrained; shoulder switching is supported.
- **Aim is a behavior within Third Person Fixed Over-the-Shoulder, not a fourth perspective.**
- Design-only architecture record: [Phase 8.3 — Camera Perspective Architecture Decision](PHASE-8-3-CAMERA-PERSPECTIVES-DESIGN.md). The roadmap and Phase 8.3 tracker were updated to reflect this target.
- No three-perspective implementation is claimed by this checkpoint. Next: finish current physical-GPU review, then implement the three perspective controllers in separate, testable slices while reusing shared transition and obstruction infrastructure.


## Phase 8.3 Aim orientation coupling correction — 2026-12-16

- User-reported defect: Aim looked like ordinary zoom rather than a true over-the-shoulder aiming mode because turning the camera did not rotate the character toward the aim direction.
- Audit root cause: the camera already applied shoulder-relative Aim framing, but showcase `update_facing()` only derived character facing from WASD movement. With no movement input, mouse-look yaw never became the character's facing target.
- Fix: while Aim is active (including its transition target), character facing now follows the camera's horizontal forward direction. Follow mode still derives facing from movement input. Existing smooth shortest-angle turning is retained; camera-relative movement and obstruction handling are unchanged.
- Added regression tests for Aim facing while stationary and Follow remaining stationary without movement input.
- Code commits: `a8b778d9bd7c37a209763bafc5fe89ddf6197bd7` and `dbadd933dfea63f45683ce1d93fc84a382d56406`.
- **Status: CODE COMMITTED; CI and user-local validation pending.** Physical-GPU validation must confirm that mouse yaw turns both the view and character, the shoulder framing remains composed during turns, pitch affects the view without tilting the character, movement strafes relative to aim, transitions remain smooth, and collision recovery still works. Do not mark Phase 8.3 accepted yet.


- Follow-up formatting-only correction: `c92278bfd95f4ada7d52d76b3de5fb3f459963e3`. CI #1450 caught one rustfmt line-wrap mismatch in the new test; this was corrected without changing behavior. CI #1453 is running against the corrected code head.


## Phase 8.3 — Follow/Aim visual acceptance (2026-12-16)

- User-confirmed physical-GPU review: **5/5 target checks passed**.
- Confirmed: Aim character yaw follows horizontal camera direction even while stationary; the camera maintains fixed over-the-shoulder composition while turning; pitch affects view only and leaves the character upright; WASD strafes relative to camera while preserving aim-facing; switching back to Follow is smooth. The user also confirmed the planned obstruction test passed.
- User-local validation at pulled head `c309059`: `cargo fmt --all -- --check`, strict locked workspace Clippy, locked workspace tests (**492 passed, 0 failed, 3 ignored**), locked workspace check, and `git diff --check` all passed.
- **Phase 8.3 Follow/Aim foundation ACCEPTED.**
- Scope boundary: this acceptance covers the implemented Follow/Aim foundation only. The separately approved First Person, Third Person Free, and Third Person Fixed Over-the-Shoulder perspective controllers remain future work.
- Detailed evidence: [Phase 8.3 Camera Modes & Aim tracker](development/PHASE-8-3-CAMERA-MODES-AIM.md).


## Phase 8.3 — Three-perspective implementation source audit (2026-12-16)

- Audited the runtime facade, ThirdPersonCameraController, CameraModeState, and the controllable-character showcase on main.
- **Third Person Free is already implemented by the existing ThirdPersonCameraController.** It provides free yaw orbit, bounded pitch, zoom limits, smoothed follow, swept-AABB obstruction with safe orbit recovery, viewport aspect-ratio support, and camera-relative movement basis.
- OrbitCameraController is a separate scene-inspection controller; it is not the gameplay Third Person Free path.
- Decision: preserve ThirdPersonCameraController and its legacy APIs; do not create a duplicate Free controller, alias, or wrapper. Keep Follow/Aim as behavior/framing state rather than treating Aim as a perspective.
- Architecture decision updated in PHASE-8-3-CAMERA-PERSPECTIVES-DESIGN.md.
- **Next implementation slice: dedicated Third Person Fixed Over-the-Shoulder controller** with constrained mouse look, persistent shoulder composition, left/right shoulder switching, and safe obstruction handling.
- This is a source audit/design checkpoint only. No new camera controller code or new CI/local validation is claimed by this update.


## Phase 8.3 — Fixed Over-the-Shoulder controller implementation (2026-12-16)

- Added `OverShoulderCameraController`, `OverShoulderCameraConfig`, `OverShoulderCameraError`, and `CameraShoulder` in the runtime crate; public exports are available from `zyne-runtime`.
- The controller is a separate persistent perspective. Horizontal mouse look is clamped relative to the supplied character heading; vertical look is clamped independently. It does not rotate the character or change the game's movement policy.
- Right/left shoulder selection blends toward the requested side. Follow smoothing, zoom bounds, aspect-ratio updates, and Follow/Aim framing are included.
- Added `update_with_obstruction` using swept-AABB clearance, excluding the followed entity; camera pull-in is immediate and recovery is smoothed.
- Added initial unit tests covering default shoulder, invalid yaw limits, shoulder selection, Aim as a local behavior, and follow updates.
- Commits: `7fe4ec7` controller implementation; `95812d5` runtime facade exports.
- **Validation pending:** no claim is made yet for rustfmt, strict Clippy, workspace tests/check, or visual acceptance. Next: run the user's full local validation sequence, fix any failures, then integrate the controller into the controllable-character showcase for visual testing.

- CI formatting follow-up: the initial run exposed rustfmt differences in the new controller and runtime facade exports. Both were corrected in subsequent commits (`55f1462`, `1c16f4e`); public API documentation was then expanded in `5a3f377`. The post-correction CI run is pending; no test or Clippy success is claimed yet.

- Strict Clippy on CI identified intentional cursor/scroll `f64`→`f32` conversions, a documentation backtick, and a test-only default-field reassignment. All four findings were corrected in `d10fd25`. The latest CI run for this correction has not yet been reported; continue to treat the implementation as unvalidated until the full workflow is green.


## Phase 8.3 three-perspective implementation checkpoint — 2026-12-21

Repository: `vivobook244/zyne-engine`, branch `main`. Implementation head: [`de5dfa8d403ea9ce4923f73dd3e3f66d93ad2ea0`](https://github.com/vivobook244/zyne-engine/commit/de5dfa8d403ea9ce4923f73dd3e3f66d93ad2ea0).

The three-perspective source implementation is now reconciled with the design:

- **Third Person Free:** uses the existing `ThirdPersonCameraController`; no duplicate free-orbit controller is introduced.
- **Third Person Fixed Over-the-Shoulder:** uses the separate `OverShoulderCameraController`, with character-relative yaw limits, bounded pitch, explicit shoulder selection/blending, optional Follow/Aim framing, and obstruction-aware placement.
- **First Person:** uses `FirstPersonCameraController`; the controllable-character showcase synchronizes character heading with first-person yaw and transfers heading when entering/leaving First Person. The renderer visibility policy hides the controlled character's imported model only while First Person is active and restores it on exit.
- **Showcase input:** `V` switches First Person / Third Person; `C` switches Free / Over-the-Shoulder; `Q` switches OTS shoulder. `E` remains the Follow/Aim behavior toggle where applicable.
- **Regression coverage:** source tests cover perspective heading handoff and transition behavior; render-loop visibility is applied before imported mesh rendering.

**Validation evidence:** CI #1524 passed all three jobs: Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions (joint-palette isolation, animated glTF instance output, and independently skinned directional shadows). [CI #1524](https://github.com/vivobook244/zyne-engine/actions/runs/50740164390).

**Status:** perspective implementation is present and CI is green. Do not mark the three-perspective feature or Phase 8 accepted yet. User-local latest-head gates and physical-GPU visual review remain pending, especially First Person body/mesh obstruction, mouse look, movement alignment, and seamless V/C transitions. The prior Aim framing physical-GPU review also remains open. Next: user pulls `main`, runs the five Rust/diff gates, then reviews the showcase on the physical GPU and reports any visual defects.


## Phase 8.3 — First Person visual feedback and transition defects (2026-12-21)

User-confirmed physical-GPU visual review found two defects in the First Person perspective handoff:

1. **Third Person → First Person transition is abrupt, not smooth.** The perspective flag switches immediately and `Engine::camera()` begins returning the First Person camera directly; there is no cross-perspective pose interpolation.
2. **First Person → Third Person restores stale third-person placement.** Source audit confirms `on_update_with_input()` returns early while First Person is active, so the inactive Third Person controller is not following the character or synchronizing its yaw. On exit, `Engine::camera()` resumes rendering that controller's old target/orbit state.

**Required correction:** introduce a deterministic, interruptible camera-pose transition for perspective changes (interpolate camera position and view target, preserving valid projection/aspect parameters); continue updating the inactive third-person controller while First Person is active so its follow target and yaw remain synchronized with the moving/turning character. On exit, Third Person must be behind the character using the character's current position and heading, not its pre-First-Person snapshot. Apply the same state-coherence rule to OTS if the active third-person subtype is OTS; retain obstruction-safe placement.

**Status:** visual test completed; two defects confirmed and traced to source. Fix and regression tests are pending. Do not mark First Person handoff or the three-perspective showcase accepted. Next implementation slice: smooth perspective pose transitions plus live third-person follow/yaw synchronization during First Person, then CI, user-local gates, and repeat physical-GPU review.


## Phase 8.3 — First Person handoff visual acceptance (2026-12-22)

- Latest implementation head: `48300d1205e2f2eab2bb3e90b954f2c67e175544`; camera handoff corrections are in `09d3726`, `78b6ae3`, and `48300d1`.
- CI #1542 passed Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions ([workflow #1542](https://github.com/vivobook244/zyne-engine/actions/runs/50776111152)).
- User-confirmed physical-GPU checks: First Person faces forward; WASD follows the view; exiting with V restores a rear third-person view; and V toggling without movement does not cause unintended character rotation.
- **First Person handoff visual check: ACCEPTED.**
- Latest-head user-local five-gate validation after these yaw corrections is not yet confirmed. Do not mark the full Phase 8.3 or Phase 8 integration accepted on this evidence alone.
- Next: confirm the five local gates on the latest main head, then continue the remaining Phase 8.3 showcase acceptance checklist and update the checkpoint with its exact evidence.

## Phase 8.3 — latest-head user-local validation (2026-12-22)

- User pulled `main` to documentation head `22a2022` and confirmed all five local gates passed:
  - `cargo fmt --all -- --check` — PASS.
  - `cargo clippy --locked --workspace --all-targets -- -D warnings` — PASS.
  - `cargo test --locked --workspace` — **511 passed, 0 failed, 3 ignored**.
  - `cargo check --locked --workspace` — PASS.
  - `git diff --check` — PASS.
- The three ignored tests require a headless GPU adapter; they are not failures.
- **Latest-head user-local five-gate validation: ACCEPTED.**
- Scope boundary: this confirms automated local validation only. It does not independently accept the remaining physical-GPU showcase checklist, the complete three-perspective feature, or Phase 8 integration.
- Next: continue the remaining Phase 8.3 physical-GPU showcase acceptance checks and record the user's results.

## Phase 8.3 — Third Person Free to First Person heading handoff fix (2026-12-22)

- User visual review found that entering First Person while the character had turned independently of the stationary Third Person Free camera inherited the camera orbit heading instead of the character's actual forward heading.
- Updated `crates/zyne-runtime/examples/controllable_character_showcase.rs` so Free-to-FP handoff derives FP yaw from `facing_yaw` using the existing character/orbit convention. OTS-to-FP handoff remains based on the OTS character heading plus its yaw offset.
- Updated the regression test to deliberately set different character and free-camera headings and assert that First Person inherits the character heading.
- Fix commit: `119f48dd7df55408090017039f81cc8df9adb76a`.
- Automated CI and user-local validation are pending. Recheck FP entry from Free mode, FP-to-TP handoff, and OTS-to-FP behavior before accepting the camera handoff.


## Phase 8.3 — OTS movement basis and First Person mouse-look correction (2026-12-22)

- User confirmed the OTS movement rule applies to **both Follow and Aim**: WASD must use the character's heading, not an additional camera-orbit yaw offset.
- Updated `ots_movement_basis` to use character yaw only. OTS Aim still uses its camera aim direction to turn the character; that aim-facing calculation is kept separate from the WASD movement basis.
- Updated `FirstPersonCameraController` so cursor movement changes FP yaw/pitch without holding the right mouse button. The first cursor sample is a baseline; subsequent samples apply look deltas.
- Regression coverage updated for OTS Follow/Aim character-relative movement and FP mouse look without right-click.
- Third Person Free controls and third-person right-mouse orbit behavior are unchanged.
- Code commits: `cb288a8` (FP mouse look), `9f84c70` and `5fac38c` (OTS movement/facing separation). Documentation commit: `8cdcec1`.
- **Status:** CI and latest-head user-local validation pending. Physical-GPU review must confirm OTS Follow/Aim movement remains aligned with character heading while the camera is orbited, Aim still turns the character toward the aim direction, and FP mouse look plus WASD work without right-click. Do not mark the broader Phase 8.3 integration accepted yet.


### Phase 8.3 CI follow-up — First Person mouse-look fixture (2026-12-22)

- CI #1553 caught a stale right-mouse event in the `set_yaw` pitch-preservation test; this was test-fixture-only, not a controller logic failure.
- Removed that event in `478633d`. CI #1556 is running against the corrected code. No green CI or local validation is claimed yet.


### Phase 8.3 CI follow-up — cursor sample test correction (2026-12-22)

- CI #1556: GPU pixel regressions passed; formatting and Clippy passed on Ubuntu/Windows. Workspace tests failed on both platforms because `cursor_motion_without_right_mouse_changes_view` supplied two cursor positions in the same input frame. The controller samples cursor position once per frame, so the first sample was a baseline and no delta was expected yet.
- Corrected the regression test to use two separate input frames in commit `e06f4db`. CI #1559 is queued. Do not claim the camera-control fix green until CI #1559 passes.

## OTS Follow — automatic camera recenter while moving (2026-12-22)
- CI #1562 initially failed on both Ubuntu and Windows at `cargo fmt --all -- --check` only: rustfmt requested a one-line condition layout in the new OTS recenter branch. The same formatting correction was committed as `8cac914dc95524e0cbe3b38faa6d52782e2f61b5`; no compiler, Clippy, or test failure was reported before the formatting gate stopped those jobs. A fresh CI run is pending for the formatting-fix commit.


- User approved automatic recentering for **OTS Follow only**. When any WASD movement key is held, the camera's horizontal yaw offset smoothly converges toward zero, returning the view behind the character.
- Recenter uses frame-time-based exponential smoothing; it does not snap. It is inactive while stationary and is not applied in OTS Aim, Third Person Free, or First Person.
- Existing OTS Follow/Aim movement basis and Aim-facing behavior are preserved. Right-mouse camera input remains available; the recenter runs alongside normal OTS obstruction-safe camera updates.
- Added regression tests for gradual convergence, no overshoot, invalid/zero delta handling, and activation by each WASD key.
- Code commit: `36814bdf3b77f6ad488a7db51cc8de1adcec6475`.
- **Status: implementation committed; CI, latest-head local validation, and physical-GPU visual review pending.** Verify that moving with W/A/S/D returns OTS Follow behind the character smoothly, stationary camera orbit remains user-controlled, OTS Aim does not recenter, and Third Person Free / First Person remain unchanged.


## OTS Follow — camera look-around and idle recenter (2026-12-22)

- Follow-up to the accepted visual result for WASD-triggered OTS Follow recentering: user requested that camera look-around remain available while the character moves in any direction, with recentering triggered by camera-look inactivity instead of movement input.
- Replaced WASD-based recenter activation with right-mouse cursor-activity tracking. Cursor movement while right mouse is held resets the idle timer, including while WASD movement is active.
- After 0.65 seconds without active camera-look input, OTS Follow smoothly returns its yaw offset toward zero (default rear camera position) using the existing exponential smoothing response.
- OTS Aim, Third Person Free, First Person, and character-relative WASD movement are unchanged.
- Regression test covers active mouse-look detection and idle detection; recenter convergence/no-overshoot tests remain in place.
- Code commit: `2f4f6dbe718b237ee80c158307fadf8fddeec5a8`.
- **Status: code/docs committed; CI and user-local validation pending.** Physical-GPU review must verify free camera look-around during W/A/S/D movement, recenter after mouse-look stops, and no recenter in OTS Aim.


### OTS Follow idle-recenter CI formatting correction (2026-12-22)

- CI run `51004387588` failed only at the Ubuntu formatting gate because rustfmt wanted the OTS Follow mode condition's opening brace on the next line. Compiler, Clippy, and tests were not reached in that job.
- Formatting-only correction committed as `84f6b3d25d18001bfb093278f807c0f4bf6b75bb`; fresh CI and user-local validation remain pending.


### OTS Follow idle-recenter Clippy correction (2026-12-22)

- CI runs `51004512426` and `51004545684` reached workspace Clippy and failed on two issues: strict floating-point cursor-position comparisons, and the showcase update method exceeding the `too_many_lines` threshold after the new logic.
- Replaced strict float equality with bitwise cursor-coordinate change detection (cursor movement is an event/sample comparison, not numeric measurement), and extracted OTS Follow recenter timing into `update_ots_follow_recenter` to keep the scene update method focused.
- Fix commit: `bb88108f105ae1890b18e99be00fc05f54fe26cc`. CI and local validation are pending.


### OTS Follow mouse-idle recenter formatting follow-up

- CI run `51010033422` and the code-fix run `51010001653` both stopped at `cargo fmt --all -- --check`; Clippy/tests were skipped, while the GPU pixel-regression job passed.
- Corrected the long `to_bits()` cursor-movement match arm formatting in `controllable_character_showcase.rs` (commit `d08600a`). Await fresh CI before pulling or accepting this feature.


### OTS Follow recenter rustfmt follow-up (second correction)

- CI runs `51010974033`, `51010994798`, and `51011009290` failed at `cargo fmt --all -- --check`; GPU regression jobs were still running at inspection time.
- Rustfmt requires the closing brace of the cursor-position match arm to align without the extra indentation. Corrected in code commit `32ce0d0`; fresh CI is required before pulling.


### OTS Follow camera look-around and idle recenter — CI result (2026-12-22)

- Final code commit: `6f9c057c4c5a0b77354046c239183759223ef90f` (`6f9c057`).
- GitHub Actions run `51014113498` passed Windows validation, Ubuntu validation, and Mesa lavapipe GPU pixel regressions. Formatting, strict Clippy, workspace tests, workspace check, headless lifecycle smoke test, and GPU regression checks all passed.
- **Automated CI: GREEN.** Latest-head user-local five-gate validation and physical-GPU visual review remain pending; visual acceptance is not claimed.


## Phase 8.3 — OTS Follow free look + idle recenter accepted (2026-12-23)

The user confirmed both the terminal validation and physical-GPU showcase review for the OTS Follow camera-look idle-recenter behavior.

- **Visual acceptance: PASS.** Camera look-around remains available while the character moves; when camera-look input stops, OTS Follow smoothly returns behind the character after the 0.65-second idle threshold. The user confirmed the stationary case and that OTS Aim does not inherit this recenter behavior.
- **User-local validation: PASS.** All five gates passed on the latest pulled main head: rustfmt check, strict locked workspace Clippy, locked workspace tests, locked workspace check, and git diff check. Reported groups: assets 67, core 26, graphics 69 (2 ignored), math 24, physics 31, platform 4, runtime 236, scene 47, and the listed showcase/animation integration tests; doc tests passed. Three GPU-required tests were ignored locally.
- **Code CI #51014113498: SUCCESS** on Ubuntu, Windows, and Mesa lavapipe GPU pixel regressions. Documentation CI #51022651934 and #51022667381 also succeeded.
- Implementation commit: 6f9c057c4c5a0b77354046c239183759223ef90f. Acceptance documentation commit: d82606df74278106ba9c15cfa7ee1e92a5095558.
- **Scope:** this accepts the OTS Follow free-look/idle-recenter behavior only. It does not close Phase 8.3's remaining three-perspective handoff work or Phase 8 as a whole.
- **Next acceptance task:** complete the remaining Phase 8.3 physical-GPU showcase matrix. The smooth, interruptible First Person / Third Person pose transition and live third-person controller synchronization while First Person is active are already implemented at 922c7b16b25616f1915a2557b1ae14513a8194d0, but still need explicit visual confirmation on the current showcase. Verify OTS Aim framing/facing and obstruction, First Person mouse-look/WASD, V/C/Q perspective and shoulder handoffs, model visibility restoration, and Third Person Free orbit/obstruction. Preserve separate controller behavior and obstruction safety.


## Phase 8.3 — Three-perspective camera showcase: ACCEPTED (2026-12-23)

The user confirmed that all remaining physical-GPU showcase tests work correctly. The Phase 8.3 visual acceptance matrix is closed.

- First Person entry/exit handoffs are smooth; return to Third Person follows the character's latest position and heading after First Person movement/rotation.
- First Person mouse-look/WASD alignment and character model hide/restore behavior pass.
- Third Person Free orbit and obstruction behavior pass.
- OTS Follow free-look/idle recenter, OTS Aim framing/facing and obstruction, and shoulder switching pass.
- V/C/Q perspective and shoulder handoffs pass without reported regressions.
- User-local five-gate validation was previously confirmed on the current code head: rustfmt, strict locked Clippy, locked workspace tests, locked workspace check, and git diff check. Detailed test counts are recorded in the OTS acceptance entry above.
- Code CI #51014113498 passed Ubuntu, Windows, and Mesa lavapipe GPU regression jobs. Documentation CI #51223757297, #51223784915, #51223975055, and #51223984379 succeeded.
- **Phase 8.3 ACCEPTED.** Scope is camera modes, three-perspective controller integration, and the controllable-character showcase review. Phase 8.4 gameplay interaction and Phase 8.5 integrated regression/acceptance remain open.
- **Next: Phase 8.4 — Gameplay Interaction.** Start with a focused requirements/source audit and define a narrow interaction contract with deterministic tests. Keep Phase 8.5 as the final integrated regression and physical-GPU acceptance gate.


## Phase 8.4 — Gameplay Interaction design checkpoint (2026-12-23)

- Latest documentation CI runs for Phase 8.3 closure are all green: #51231815955 (`bdedaa9`), #51231839690 (`2541ad6`), and #51231868956 (`1dd9d3c`). Each passed Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU regressions.
- Source audit reconfirmed that `SceneEntityId`, `Scene::contains_entity`, `Scene::entity_world_transform`, `Scene::despawn_entity`, and physics overlap events provide reusable foundations. No raycast/line-of-sight query exists in the current public physics API.
- Added [Phase 8.4 interaction contract](development/PHASE-8-4-GAMEPLAY-INTERACTION-DESIGN.md) at commit `69f22dd`. The design starts with proximity selection, game-owned candidate eligibility, live-entity checks, nearest-distance selection, UUID tie-breaking, and a separate dispatch boundary that rejects stale targets.
- Raycast, screen-center picking, automatic collider-based eligibility, UI prompts, inventory, dialogue, quests, and a global interaction registry are explicitly out of scope.
- **Phase 8.3 remains ACCEPTED. Phase 8.4 is DESIGN RECORDED; implementation has not started.** Phase 8.5 remains planned.
- **Next:** implement the validated interaction query/candidate selection API and the deterministic regression matrix in small slices.


## Phase 8.4 — Gameplay Interaction implementation checkpoint (2026-12-23)

- **Implementation head:** `d01717dd39719808d48c5b044e8d357eac623dfb` (`d01717d`). The focused runtime module `crates/zyne-runtime/src/interaction.rs` is exported from the public runtime facade.
- **API:** validated `InteractionQuery`; game-owned `InteractionCandidate`; `InteractionTarget`; typed query/dispatch errors; deterministic `select_interaction_target`; stale-target-safe `dispatch_interaction`.
- **Selection semantics:** availability and live-entity checks; composed world position; finite input validation; inclusive Euclidean range; nearest target; UUID-byte tie-break independent of candidate order; f64 distance.
- **Coverage:** 10 unit tests and 2 public-API integration tests, including range boundary, stale/despawned targets, no-mutation selection, and dispatch behavior.
- **CI #51243984853: SUCCESS** on Ubuntu and Windows workspace validation plus Mesa lavapipe GPU regressions. Formatting, strict Clippy, workspace tests/check, lifecycle smoke, and all GPU pixel tests passed.
- **Status:** Phase 8.4 implementation is present and automated CI is green. User-local five-gate validation is not yet reported; do not claim local acceptance. Phase 8.5 remains planned.
- **Next:** user pulls `d01717d` and runs the five local gates; after a green report, proceed to a small showcase/integration slice if still useful.


## Phase 8.4 — User-local validation checkpoint (2026-12-23)

- User pulled `main` from `c69a367` to `77a3bdc6` with a fast-forward update.
- All five user-reported local gates passed: formatting, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check`.
- Workspace test result: **523 passed, 0 failed, 3 ignored**. The ignored tests require a headless GPU adapter. The two new interaction public-API integration tests passed locally.
- CI #51248364237 passed Ubuntu, Windows, and Mesa lavapipe GPU regression jobs at `77a3bdc6`.
- **Phase 8.4 runtime contract implementation and code validation: GREEN.** The showcase has not yet consumed the new interaction API; a small, focused showcase integration is the next task. Phase 8.4 visual/showcase acceptance and Phase 8.5 integrated regression remain open. Phase 8 overall remains IN PROGRESS.


## Phase 8.4 — Showcase interaction integration checkpoint (2026-12-23)

- **Implementation head:** a5f45d8d771290c1666e1b70578a7315aed3a64f (a5f45d8).
- The controllable-character showcase now consumes the Phase 8.4 proximity API. Existing arena obstacles are game-owned candidates; the nearest live obstacle within **3.0 m** is selected from the character's world position.
- Press **F** to dispatch the game-owned interaction action. The selected obstacle is despawned and its persistent ID is removed from the candidate list. Stale and out-of-range candidates are ignored.
- Two showcase regression tests cover nearest-target removal/candidate consumption and stale/out-of-range candidate handling.
- **CI #51253368039: SUCCESS** on Ubuntu, Windows, and Mesa lavapipe ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51253368039)). Formatting, strict Clippy, workspace tests/check, lifecycle smoke, and GPU pixel regressions all passed. The initial 35ce198 commit had a rustfmt-only failure; correction is included in the green a5f45d8 head.
- The earlier user-local five-gate result (**523 passed, 0 failed, 3 ignored**) applies to the runtime interaction contract before showcase integration, not this latest head.
- **Remaining:** user pulls the latest head and reports all five local gates; then physically verifies target selection, F interaction, nearest-obstacle-only removal, range behavior, and that removed objects cannot be selected again.
- **Status:** runtime contract and showcase integration implemented; CI green; latest local validation and physical-GPU showcase acceptance pending. Do not close Phase 8.4 yet. Phase 8.5 integrated regression/acceptance remains planned.


## Phase 8.4 — Final acceptance checkpoint (2026-12-23)

- **Phase 8.4 ACCEPTED.** The user confirmed the physical-GPU showcase interaction review passed as planned.
- The accepted showcase behavior is nearest eligible obstacle selection from the character's world position, **F** dispatch, nearest-obstacle-only despawn, inclusive **3.0 m** proximity behavior, and exclusion of removed obstacles from future selection.
- Latest-head user-local validation passed all five gates: `cargo fmt --all -- --check`, strict locked workspace Clippy, `cargo test --locked --workspace` (**523 passed, 0 failed, 3 ignored**), `cargo check --locked --workspace`, and `git diff --check`.
- CI #51256729744 passed Ubuntu, Windows, and Mesa lavapipe GPU regression jobs ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51256729744)).
- The three ignored local tests require a headless GPU adapter; the Mesa lavapipe CI jobs passed.
- **Next: Phase 8.5 — Integrated Regression & Acceptance.** Audit and run the combined Phase 8 camera-perspective, transition, obstruction, movement/look handoff, and gameplay-interaction regression matrix, then complete the final physical-GPU acceptance review. Do not mark Phase 8 complete until the integrated gates pass.


## Phase 8.5 — Integrated regression kickoff (2026-12-23)

- Existing regression audit is complete. The suite already covers zero/multiple fixed ticks, focus-loss input cancellation, fixed/physics/overlap/animation callback order, perspective handoffs, OTS Follow/Aim and shoulder controls, Third Person/OTS obstruction and recovery, camera-relative movement, and entity despawn lifecycle.
- Added `crates/zyne-runtime/tests/phase_8_camera_gameplay_integration.rs` at code head `048d9a5c4d17257467fb77c074a6c6a0645a1086`.
- Two cross-system integration tests passed: First Person camera-relative movement → Third Person follow update → proximity selection/dispatch/despawn; and Third Person plus OTS Aim obstruction/recovery in a shared scene.
- CI #51262205521 passed Ubuntu, Windows, and Mesa lavapipe ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51262205521)).
- **Remaining:** user-local five-gate validation on latest main, then user-confirmed physical-GPU integrated showcase matrix. Phase 8.5 remains OPEN and Phase 8 remains IN PROGRESS.


## Phase 8.5 — Final integrated acceptance (2026-12-23)

- **Status: ACCEPTED. Phase 8 is CLOSED.** This final checkpoint supersedes the preceding Phase 8.5 kickoff entry, which recorded acceptance as pending.
- The user confirmed the controllable-character showcase executed as planned and all eight agreed visual checks passed: (1) First Person/Third Person/OTS transitions; (2) mouse-look + WASD + character facing; (3) OTS Follow/Aim; (4) shoulder switching while moving; (5) obstruction/recovery; (6) F interaction and obstacle despawn; (7) focus loss/regain; and (8) window resize during camera transition.
- Latest user-local validation: all five gates passed — `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace`, `cargo check --locked --workspace`, and `git diff --check`.
- Workspace tests: **525 passed, 0 failed, 3 ignored**. The three ignored tests are GPU-specific/headless-GPU tests.
- Both cross-system integration tests passed: `camera_relative_movement_follow_and_interaction_share_live_world_position` and `third_person_and_ots_aim_keep_obstruction_recovery_in_the_same_scene`.
- **Final decision:** Phase 8.5 ACCEPTED; Phase 8 CLOSED on 2026-12-23. No new Phase 8 feature work is needed. Preserve any uncommitted local files; this documentation-only checkpoint must not overwrite or discard local working-tree changes.


## Phase 9.0 — Baseline & Architecture Audit (2026-12-24)

- **Audit baseline:** `6fd8e6e04d95556823a83bdc6671266acb37b54d`; audit record added at commit `5b2192d`.
- Confirmed the eight-crate Rust workspace and ownership boundaries across assets, scene, graphics, runtime, and core.
- No audio backend, audio playback/runtime integration, audio scene components, particle simulation, VFX subsystem, or bloom implementation was found in the inspected source tree/manifests. Kira remains a planned building block in architecture documentation, not an adopted dependency.
- Existing renderer foundations: wgpu 26, WGSL, HDR `Rgba16Float` scene target, `Depth32Float` depth texture, ACES presentation, no optional GPU features requested, downlevel default limits.
- Scene documents use RON schema version 1. Assets owns CPU-side import/registry/cache; scene owns serializable ECS data; graphics owns GPU resources; runtime owns lifecycle and orchestration.
- Audit recorded the target capability reference (2005–2013 games), candidate crate ownership, open design questions, initial scope, deferred features, and recommended Phase 9.1–9.8 sequence.
- **Status:** 9.0 baseline audit recorded. Architecture decisions, backend selection, subsystem contracts, and implementation acceptance criteria remain open. No source code or dependency changes were made.


## Phase 9.1 — Audio backend decision (2026-12-24)

- Compared Kira, Rodio, and CPAL against ZYNE's initial Windows/Linux desktop target, 2D/3D spatial audio, mixer/playback requirements, decoder formats, platform support, license, and workspace MSRV.
- **Selected Kira 0.12.6** as the initial game-audio backend. Its documented feature set includes spatial tracks/listeners, distance attenuation and stereo spatialization, mixer/effect routing, tweens, and static/streaming sound playback.
- Dependency policy: exact-pin Kira, disable defaults, and explicitly enable CPAL plus MP3, OGG/Vorbis, FLAC, WAV/PCM. Defer realtime thread-priority and D-Bus features.
- CPAL uses WASAPI on Windows and ALSA by default on Linux; Linux builds require ALSA development headers.
- Planned boundary: new `zyne-audio` hides Kira; runtime owns lifecycle/listener selection; scene stores serializable configuration only; assets owns CPU-side audio resources. No Kira/device handles are serialized.
- Decision record: [Phase 9.1 Audio Architecture Decision](PHASE-9-1-AUDIO-ARCHITECTURE-DECISION.md), commit `80fda6c5d8fb4c3b953d7e6ba0de2621cc121c8f`.
- **Status: backend decision RECORDED.** The dependency, `zyne-audio` crate, Cargo.lock update, Ubuntu ALSA build prerequisite, and Windows/Linux CI validation remain pending. This does not claim that audio playback is implemented.


## Phase 9.1 — Kira desktop backend foundation (2026-12-24)

- Implemented the initial Kira 0.12.6 adapter in `zyne-audio`; the adapter owns the Kira manager, output device, static sound handles, and voice bookkeeping.
- Added explicit device initialization and stable ZYNE error mapping, decoded static clips, configured voice limits, ZYNE-owned voice IDs, per-voice/master gain, pause/resume/stop, playback-state mapping, and finished-voice reclamation.
- Kira remains hidden behind `zyne-audio`; the public runtime facade exposes only ZYNE-owned types.
- Added the Linux ALSA development package to the Ubuntu CI path. The initial lockfile resolution is performed by the push workflow so Cargo's generated dependency graph can be committed rather than hand-edited.
- Device-independent tests cover gain validation/conversion and all Kira playback-state mappings. No physical audio device is opened by unit tests.
- **Not included:** streaming music, spatial listener/emitter integration, scene persistence, asset pipeline integration, advanced mixer routing, or an integrated showcase.
- **Status:** implementation committed; automated CI pending. Physical output, pause/resume/stop, volume, and shutdown still require user-local device validation.
- **Next:** resolve/commit the Kira lockfile, pass Ubuntu/Windows CI, then perform the local audio-device smoke test before starting Phase 9.2.


## Phase 9.1 — Cross-platform CI and physical-device smoke example (2026-12-24)

- Kira 0.12.6 static-voice backend and public runtime facade passed CI #1658 on Ubuntu, Windows, and Mesa lavapipe. Ubuntu and Windows each reported **535 passed, 0 failed, 3 ignored** at the CI validation head.
- Added `crates/zyne-audio/examples/audio_smoke.rs`. The example synthesizes a temporary 440 Hz PCM WAV and exercises output initialization, playback, pause/resume, master/per-voice volume, stop, finished-voice reclamation, and temporary-file cleanup.
- Run with `cargo run -p zyne-audio --example audio_smoke` on a machine with a physical audio output. Debian/Ubuntu may require `libasound2-dev`.
- CI green does not prove physical audio output. Audible playback and lifecycle acceptance remain pending user validation.
- **Next:** run the local audio smoke example and report whether sound is audible and controls behave as expected; then proceed to Phase 9.2.


## Phase 9.1 final acceptance — 2026-12-24

- **Phase 9.1 Audio Foundation: ACCEPTED.** Code head: `f0b2c38fe72ce59d6ed2a69ec41363d1686ccf04`; CI #1664 passed Ubuntu, Windows, and Mesa lavapipe ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51523837528)).
- User-local validation passed formatting, strict Clippy, workspace tests (**535 passed, 0 failed, 3 ignored**), workspace check, and diff check.
- User ran the physical audio smoke example and confirmed the 440 Hz tone was audible. Playback, pause/resume, volume adjustment, stop, voice reclamation, and cleanup completed successfully.
- Phase 9.1 does not include spatial listener/emitter integration, streaming music, scene persistence, or audio asset resolution; these remain Phase 9.2 scope.

## Phase 9.2 kickoff — Audio Scene Integration, Spatial Playback & Asset Pipeline (2026-12-24)

- Latest starting head: `f0b2c38fe72ce59d6ed2a69ec41363d1686ccf04`; latest CI #1664 is SUCCESS on Ubuntu, Windows, and Mesa lavapipe.
- Source audit confirmed scene-owned persistent entity IDs, parent hierarchy, local transforms, RON persistence, and `Scene::entity_world_transform`; runtime owns the app loop and shutdown; asset registry/cache are backend-neutral.
- Architecture/design record added: [Phase 9.2 Audio Scene Integration](PHASE-9-2-AUDIO-SCENE-INTEGRATION-DESIGN.md), commit `1d7775c`.
- Ownership: scene stores serializable listener/emitter configuration and `ResourceId`; assets owns audio metadata/cache residency; `zyne-audio` owns Kira spatial playback; runtime owns listener selection, transform synchronization, and voice cleanup. Non-audio application entry points remain device-independent.
- **Status: 9.2 design RECORDED; implementation not yet started.**
- **Next:** 9.2.1 — add validated scene listener/emitter contracts and backward-compatible RON persistence tests.


## Phase 9.2.1 — Scene audio contracts (2026-12-24)

- **Implementation commits:** `53d1091` (audio scene value types), `2a117e3` (document persistence and validation), and `c73d085` (ECS entity access and world round-trip).
- Added backend-neutral `AudioEmitter`, `AudioListener`, and `AudioSpatialMode` in `zyne-scene`. The emitter references an audio `ResourceId` and stores enabled, gain, looping, 2D/3D mode, reference distance, and max distance. Kira types and device handles are not exposed.
- Emitter numeric values are validated at construction and again by `SceneDocument::validate`, protecting the load path from invalid serialized values. Listener carries enabled state and deterministic-selection priority.
- `SceneEntityDocument` stores optional audio components with Serde defaults, preserving compatibility with older RON documents that omit those fields.
- `Scene` exposes set/get/remove accessors backed by ECS components; scene-to-document and document-to-scene paths preserve both audio components.
- Added unit coverage for component RON round-trip, legacy entity RON compatibility, invalid emitter rejection, ECS component access/removal, and complete scene-world RON round-trip.
- **Code status:** implementation committed on `main`; latest formatting correction is `e52b63424123c9b14a40edb33389d68f9dd93dd4`.
- CI #1685: **SUCCESS** on Ubuntu, Windows, and Mesa lavapipe ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51543349136)).
- CI validates the source head; user-local five-gate validation remains pending. Do not mark 9.2.1 accepted until the user confirms local validation.
- **Next:** user pulls `main` and runs formatting, strict Clippy, workspace tests, workspace check, and diff check. After acceptance, proceed to 9.2.2 spatial playback API.


### 9.2.1 validation correction — 2026-12-24

- CI #1672, #1677, #1679, and #1684 exposed rustfmt differences and test-fixture/import issues; fixes were applied incrementally.
- Latest implementation head: `e52b63424123c9b14a40edb33389d68f9dd93dd4`.
- CI #1685 is **SUCCESS** on Ubuntu, Windows, and Mesa lavapipe.
- **Current status: IMPLEMENTED / CI GREEN / USER LOCAL VALIDATION PENDING.** The user-local validation gate remains open; 9.2.1 is not yet accepted.


## Phase 9.2.1 acceptance and 9.2.2 implementation — 2026-12-24

- 9.2.1 scene audio contracts: **ACCEPTED** after CI #1687 succeeded on Ubuntu, Windows, and Mesa lavapipe and the user confirmed all five local validation gates passed (535 passed, 0 failed, 3 ignored).
- 9.2.2 spatial backend API: implementation pushed to main through `1d62156`; documentation checkpoint `eefdfa8`.
- 9.2.2 currently exposes validated listener pose/spatial settings, a persistent Kira listener, 2D and 3D voice paths, spatial voice position updates, and voice-owned spatial track lifetime.
- **Current status:** 9.2.2 implementation complete; CI validation pending. Do not begin 9.2.3 until CI and user-local validation pass.


## Phase 9.2.2 — Spatial backend CI acceptance (2026-12-24)

- **Latest implementation head:** `e32d9ce1a95ee5c7fca35538d188cf779be9b3e7`.
- **CI #1702: SUCCESS** on Ubuntu, Windows, and Mesa lavapipe ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51551971204)). Both desktop jobs passed formatting, strict Clippy, workspace tests/check, and the headless lifecycle smoke example; the Mesa GPU regression job also passed.
- The Kira spatial backend now owns a persistent listener, creates and updates 3D spatial voices, keeps 2D voices non-spatial, and retains spatial-track lifetime with its voice. Kira types remain private to `zyne-audio`.
- **Status: 9.2.2 ACCEPTED at CI gate; user-local five-gate validation pending.** Do not start 9.2.3 until the user confirms local validation on this exact head.


## Phase 9.2.2 final acceptance — 2026-12-24

- **9.2.2 Spatial Backend API: ACCEPTED.** User pulled the documented `main` head and confirmed all five local gates passed: `cargo fmt --all -- --check`, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check`.
- User-local workspace tests: **535 passed, 0 failed, 3 ignored**. Formatting, strict Clippy, workspace check, and diff check completed successfully.
- The ignored tests are GPU-adapter-dependent tests; the corresponding CI Mesa lavapipe GPU regression job passed in CI #1703. This local run does not claim a separate physical spatial-audio listening test.
- CI #1703: SUCCESS on Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51553181769)).
- **Next:** 9.2.3 — runtime synchronization: deterministic active-listener selection, parent-aware world-transform synchronization, emitter voice lifecycle, and cleanup on disable/removal/despawn/scene unload/shutdown. Physical 3D spatial playback remains for the integrated showcase.


## Phase 9.2.3 — Runtime audio synchronization (2026-12-25)

- Implementation commit: `19461ae` added `SceneAudioSynchronizer`, borrowed `SceneAudioData`, the opt-in `SceneAudioEngine` contract, and `Application::run_scene_with_audio`. Follow-up commit `1e38798` resolved strict Clippy float-comparison findings by comparing exact `f32` bit representations for emitter gain and attenuation configuration.
- Runtime synchronization selects the highest-priority enabled listener (first entity wins ties), resolves listener/emitter world transforms, and synchronizes 2D/3D one-shot and looping voices with the typed audio asset cache.
- Gain changes update the active voice without restarting it. Playback configuration or asset revision changes restart playback; completed one-shots do not restart each frame. Disabled, stale, removed, and previous-scene voices are stopped.
- The application integration is opt-in; existing scene application entry points remain independent of audio device initialization. The game still owns the audio engine, decoded cache, and shutdown policy; `SceneAudioSynchronizer::stop_all` is available for explicit cleanup.
- Design/usage details: [Phase 9.2 Audio Runtime Synchronization](PHASE-9-2-AUDIO-RUNTIME-SYNCHRONIZATION.md).
- CI #1724: **SUCCESS** on Ubuntu, Windows, and Mesa lavapipe ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51631313165)). Formatting, strict Clippy, workspace tests/check, headless audio lifecycle smoke example, and GPU regressions passed.
- **Status: ACCEPTED — 2026-12-25.** User confirmed all five local validation gates passed on Kali Linux: formatting, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check`.
- User-local workspace tests: **535 passed, 0 failed, 3 ignored**. The ignored tests are GPU-adapter-dependent; CI #1724 passed the Mesa lavapipe GPU regression job.
- The two workspace metadata warnings for `authors` and `repository` are non-fatal and did not affect any validation gate.
- CI #1724: **SUCCESS** on Ubuntu, Windows, and Mesa lavapipe ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51631313165)).
- Physical 3D spatial playback and acoustic quality remain unverified and are deferred to the integrated audio/VFX showcase.
- **Next:** Phase 9.3 — VFX contracts and deterministic CPU particle simulation.


## Phase 9.3 — VFX contracts and deterministic CPU particle simulation (2026-12-25)

- Design contract: [Phase 9.3 VFX Contracts & CPU Particle Simulation](PHASE-9-3-VFX-CONTRACTS-CPU-PARTICLE-SIMULATION.md), recorded at `4315011`.
- Repository audit at baseline `9f8144e` confirmed that no VFX crate or particle simulation existed. The renderer is a forward opaque scene path with HDR `Rgba16Float`, `Depth32Float`, and ACES presentation; it has no transparent particle pass or depth-sampling path. The CPU VFX subsystem must remain renderer-independent.
- **9.3.1 implementation:** added the dependency-free `zyne-vfx` crate, workspace membership, validated `ParticleEmitterSettings` / `ParticleEmitterConfig`, ordered `VfxEffectDefinition`, typed `VfxError`, and focused unit tests for numeric validation, capacity bounds, empty effects, and stable authored order.
- Implementation commits: `3c8dfb8` (crate scaffold), `deb5c63` (public contracts and tests), `5ce8ee6` (workspace membership), `cefd413` (strict-lint cleanup), `d9b29df` (Windows rustfmt correction).
- **Status: IMPLEMENTED / CI PENDING / USER-LOCAL VALIDATION PENDING.** Do not mark 9.3.1 accepted until Ubuntu, Windows, and Mesa CI pass and the user confirms all five local validation gates.
- No particle simulation, scene/ECS integration, asset pipeline, GPU rendering, transparency, bloom, or visual showcase is included in 9.3.1.
- **Next:** complete CI and user-local validation, then proceed to 9.3.2 effect/emitter ownership and lifecycle.


## Phase 9.3 final acceptance — 2026-12-26

- **Phase 9.3 — VFX Contracts & Deterministic CPU Particle Simulation: ACCEPTED.** Latest implementation/validation head: `d1bbeeccb7dbe6ee45fcebf7672451c6f02c7295` (`test(vfx): use exact lifetime boundary delta`).
- All five user-local gates passed on Kali Linux: `cargo fmt --all -- --check`, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check`. The VFX test group reported **31 passed, 0 failed**. Workspace tests completed successfully; GPU-dependent tests were ignored locally as expected.
- GitHub Actions run [#51728173646](https://github.com/vivobook244/zyne-engine/actions/runs/51728173646) passed **3/3 jobs**: Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions.
- The final correction changed the particle lifetime-boundary test to use the exact remaining delta (0.5 after a prior 0.1 step), avoiding a floating-point boundary mismatch. This was a test precision correction, not a simulation behavior change.
- Accepted implementation includes validated effect/emitter contracts, explicit lifecycle, deterministic per-emitter spawning, bounded capacity/drop policy, transactional semi-implicit Euler integration, stable expiry, interpolated color/size, and immutable ordered snapshots.
- Two non-fatal workspace metadata warnings for unused `authors` and `repository` manifest fields remain; they do not fail any gate and are intentionally not part of this phase.
- **Scope boundary:** no GPU particle renderer, transparent pass, depth sampling/soft particles, scene/ECS persistence, VFX asset pipeline, trails/beams, bloom, or visual showcase is accepted by Phase 9.3.
- **Next:** Phase 9.4 — GPU Particle Rendering & Transparent/Depth Integration. Begin with renderer contract/design and capability review; do not begin implementation until render ordering, depth policy, blend mode, sorting, buffer ownership, and headless regression strategy are explicit.

## Phase 9.4 kickoff — GPU particle rendering design (2026-12-26)

- Roadmap scope: GPU particle rendering and integration with the existing transparent/depth path.
- Source audit on `main` confirms `zyne-graphics` owns the forward renderer, HDR `Rgba16Float` target, `Depth32Float` depth attachment, and ACES presentation. The current opaque scene pass clears/writes depth; presentation follows it. The depth texture currently has `RENDER_ATTACHMENT` usage only, so it is not yet exposed as a sampled depth resource.
- The existing opaque pipeline uses depth compare `Less`, depth writes enabled, and replacement blending. A particle pass must therefore be a distinct pipeline/pass, preserve opaque depth, and avoid writing particle depth.
- **Decision for first implementation slice:** camera-facing, untextured colored quads rendered into the existing HDR target using standard alpha blending; depth-test against opaque geometry with depth writes disabled; CPU back-to-front sorting for deterministic transparency; per-frame instance upload with explicit bounded capacity. No depth sampling, soft particles, texture atlas, additive blending, trails, beams, compute simulation, or bloom in the first slice.
- **Architecture boundary:** `zyne-vfx` remains renderer-independent. Runtime maps immutable particle snapshots into a graphics-owned render input type; `zyne-graphics` owns GPU buffers, billboard pipeline, sorting contract, and pass encoding. Do not add a `zyne-vfx` dependency to the graphics crate unless a later audit proves it necessary.
- Detailed design and acceptance: [Phase 9.4 GPU Particle Rendering Design](PHASE-9-4-GPU-PARTICLE-RENDERING-DESIGN.md), committed at `4b6b848`.
- **Status:** design kickoff recorded; no source code or dependency changes. Next: review/accept the design, then implement 9.4.1 billboard pipeline and headless pixel regressions.


## Phase 9.4.1 implementation checkpoint — 2026-12-26

- **Status:** IMPLEMENTED ON `main`; CI and user-local validation pending. This is not an acceptance claim.
- Added `ParticleRenderInstance` as a graphics-owned validated input (world center, positive diameter, linear RGBA, stable sort key). The graphics crate does not depend on `zyne-vfx`.
- Added a camera-facing billboard shader and alpha-blended pipeline targeting the current scene color target. The particle pass loads the opaque color/depth contents, depth-tests with `LessEqual`, and disables depth writes.
- Added deterministic CPU back-to-front sorting by view depth, with the caller's stable sort key as a tie-breaker. GPU instance upload is batched, capacity-reused, and checked against the device's maximum buffer size.
- Added `GraphicsContext::render_frame_with_particles` and a headless pixel-readback path. Added tests for particle input validation, stable ordering, WGSL validation, alpha composition, and depth-buffer occlusion. GPU pixel tests are ignored by default and are explicitly enabled on GPU CI/host.
- Source changes: `particles.rs`, `shaders/particles.wgsl`, `context.rs`, `headless.rs`, `error.rs`, and `lib.rs`.
- Latest code commit: `c196b7f60a3902e9f0fc16dcbe05d05b8eeb0741`. GitHub Actions run [#1799](https://github.com/vivobook244/zyne-engine/actions/runs/51899077470) passed **3/3 jobs**: Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions. The GPU job explicitly passed both new particle alpha-blending and opaque-depth-occlusion tests. Earlier compile/format/Clippy failures were corrected before this run. **Still pending:** all five user-local gates and physical-GPU visual review; do not mark 9.4.1 accepted before those checks.
- Known scope boundary: no depth sampling/soft particles, sprite textures/atlases, additive blend, trails/beams, compute simulation, or bloom.


## Phase 9.4.1 physical-GPU showcase — 2026-12-28

- Added `crates/zyne-runtime/examples/particle_gpu_showcase.rs`, a standalone physical-window showcase using the existing public `WindowRunner` and `GraphicsContext` APIs. No custom runtime render hook or public runtime API change was introduced.
- The showcase renders a lit opaque center cube and a field of camera-facing particles with varied sizes, RGB colors, and alpha values. A slowly orbiting camera exercises billboard orientation; a pair of particles aligned through the cube provides a visible front/behind depth-occlusion check.
- Window resize, suspend/resume, redraw scheduling, and adapter identity logging are handled by the example. It does not require the Vuena Knight GLB or any downloaded asset.
- Run from the repository root: `cargo run --locked -p zyne-runtime --example particle_gpu_showcase`.
- Implementation commits: `40e79890554d72714a0eebc833ad524277af19b6` (showcase) and `b1e23ad89138e8b4ea15745b12054048cc7ab6c7` (checked numeric conversions).
- **Status: SHOWCASE IMPLEMENTED; CI and post-showcase local validation pending; physical-GPU visual review pending.** The five local gates reported before this example was added do not validate this new example. Do not mark Phase 9.4.1 accepted until the new head passes CI and the user confirms local gates plus visual behavior.
- Scope remains limited to the first billboard pipeline: no depth sampling/soft particles, sprite textures/atlases, additive blend, trails/beams, compute simulation, or bloom.
- **Next:** validate the new example, then run it on the user's physical GPU and inspect billboard orientation, transparency, and front/behind depth occlusion.

- **CI correction note (2026-12-28):** run #1810 and the docs-triggered run #1811 both passed formatting and all five Mesa GPU pixel regression checks, but Clippy failed on the showcase example: `similar_names` (`side`/`size`), ambiguous `TryFrom` error inference, and two mutable/immutable borrow conflicts in `draw()`. Fixed these in commit `02dc8bf0e0da894b28a3298f444d9f3029cff2f3` by clarifying the numeric conversion error type, renaming the radial/particle-size bindings, and ending the immutable graphics borrow before taking the mutable borrow. **Current state:** fix pushed to `main`; CI for this commit has not yet appeared in the workflow-run listing. Do not accept until CI is green, the user repeats all five local gates, and physical-GPU visual review passes.

- **CI #1812 follow-up (2026-12-28):** Clippy/compile fixes were not reached because rustfmt still required wrapping the checked `u8::try_from(index)` expression. Applied rustfmt's exact multiline layout in commit `eeacf2cc592cb2db5bc46c3802244bbf023d4f65`. Mesa GPU pixel regressions passed in #1812; Ubuntu and Windows stopped at formatting. Awaiting CI for this formatting-only correction; no acceptance claim.


## Phase 9.4.1 validation update and 9.4.2 kickoff — 2026-12-28

- Latest repository head before this documentation update: `3fe9c68035a65904afbdcf2c8bf06263d8187058` on `main`; no branch change.
- GitHub Actions run [#1814](https://github.com/vivobook244/zyne-engine/actions/runs/52235557475) passed **3/3 jobs**: Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions. The GPU job explicitly passed particle alpha-blending and opaque-depth-occlusion pixel checks. Ubuntu and Windows passed formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke.
- User supplied local validation output for the latest showcase code: all five gates passed (`cargo fmt --all -- --check`, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check`). The reported workspace tests had no failures; graphics had four GPU-dependent tests ignored locally.
- User ran `particle_gpu_showcase` and supplied a screenshot showing the center cube and varied colored billboard quads. The image confirms the showcase renders. The screenshot alone does not establish that camera orbit/billboard orientation was observed over time; physical visual review is therefore **partially confirmed, not fully accepted**. Do not mark Phase 9.4.1 ACCEPTED until the user confirms camera movement keeps the billboards facing the camera (or explicitly reports the visual check passed).
- The originally planned 9.4.2 sorting/edge-case slice is already present in 9.4.1 source: stable camera-depth sorting, input validation, bounded/reused upload buffer, and GPU pixel regressions for alpha and opaque-depth occlusion. Avoid duplicating that work.
- **9.4.2 scope is now defined as Textured Particle Sprites.** The design addendum is in `docs/development/PHASE-9-4-GPU-PARTICLE-RENDERING-DESIGN.md` (commit `8e7f3a6c1724057385b1ef562b9c88954e5e60ba`). It calls for a source-compatible textured batch using sampled RGBA sprites, UV validation, tint/opacity, sRGB/linear correctness, alpha/depth GPU pixel tests, and preservation of the existing untextured API.
- **Current status:** 9.4.1 CI and local gates pass; screenshot received; final camera-motion visual confirmation pending. 9.4.2 design/scope recorded; no 9.4.2 renderer source changes have been made yet.
- **Next implementation action:** audit the existing `GpuTexture` bind-group layout and headless renderer API, then implement one-texture-per-particle-batch rendering without breaking the existing untextured entry points. Keep atlas animation, soft particles, additive blending, trails, beams, and bloom out of this slice.


## Phase 9.4.2.1 — Textured sprite UV contract — 2026-12-28

- Added public graphics-owned `ParticleSpriteRegion` with validated normalized UV bounds, documented top-left origin, and a full-texture constructor. Invalid, non-finite, out-of-range, and zero-area rectangles are rejected.
- Exported the type from `zyne-graphics`. Existing `ParticleRenderInstance` and untextured render entry points remain unchanged.
- Added unit coverage for valid subregions, full-texture UVs, invalid bounds, zero-area rectangles, and non-finite coordinates.
- **Scope note:** this is input-contract groundwork only. Textured GPU sampling, tint/opacity application, window/headless render entry points, and GPU pixel regressions remain pending. Do not mark 9.4.2 complete.
- **Next:** add a separate textured particle pipeline and instance payload, reuse the existing sampled-texture bind-group contract, then expose source-compatible window/headless render methods and GPU pixel tests.


- **CI correction (2026-12-28):** first CI run for the UV-contract commits failed only at `cargo fmt --all -- --check` on Ubuntu and Windows. The Mesa GPU regression job passed all five pixel tests. Applied rustfmt's exact requested layout; rerun CI before considering this contract slice validated.

- **CI #1820 correction (2026-12-28):** the first rustfmt correction removed the earlier formatting differences but left one extra blank line before the new UV-contract test module. Ubuntu and Windows therefore still failed `cargo fmt --all -- --check`; Mesa lavapipe passed all five GPU pixel regressions. Removed the remaining blank line in `97f62687dae28c69c85888e5cfac759213758214`. Await CI for this exact head; no acceptance claim.

- **CI #1821 — SUCCESS (2026-12-28):** run [#52256356339](https://github.com/vivobook244/zyne-engine/actions/runs/52256356339) passed **3/3 jobs** on the formatting-correction commit `97f62687dae28c69c85888e5cfac759213758214`: Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions. Both desktop jobs passed formatting, strict Clippy, workspace tests/check, and the headless lifecycle smoke example; all five GPU pixel regression steps passed. The UV-contract slice is CI-green; user-local five-gate validation is still pending, so do not mark it accepted yet.


### Phase 9.4.2.2 update — headless texture upload groundwork (2026-12-29)

- Added `HeadlessGraphicsContext::create_texture(width, height, color_space, pixels)`, using the shared production RGBA8 uploader and the same sampled-texture bind-group layout as mesh materials.
- This enables headless GPU tests to create `GpuTexture` resources without duplicating upload logic. It does not yet render textured particles.
- **Current head:** `818f7535dc5a73d7d25c5e83187029a966f8a324` (`feat(graphics): add headless texture upload support`). GitHub Actions run [#1833](https://github.com/vivobook244/zyne-engine/actions/runs/52425691888) passed 3/3 jobs: Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU regressions. User-local five-gate validation remains pending. Textured billboard pipeline, render APIs, UV sampling, tint/opacity, and textured pixel regressions remain open.
- **Next:** implement the separate textured billboard pipeline, then integrate it into windowed/headless render paths and add Mesa pixel regressions. Preserve the existing untextured pipeline and API.

### Phase 9.4.2.2 update — textured billboard GPU path (2026-12-29)

- Added `shaders/textured_particles.wgsl` with normalized top-left UV mapping, texture sampling, linear RGB tint multiplication, and sampled-alpha × tint-alpha × opacity composition.
- Added a distinct `TexturedParticlePipeline` using the existing sampled-texture bind-group layout, batched reusable instance storage, stable back-to-front ordering, standard alpha blending, `LessEqual` depth testing, and disabled depth writes. The original flat-color particle pipeline remains unchanged.
- Added windowed `GraphicsContext::render_frame_with_textured_particles` and headless `HeadlessGraphicsContext::render_textured_particles_and_read_pixels` APIs. Each call intentionally uses one shared texture for the batch; multi-texture batching and atlas animation remain out of scope.
- Added ignored headless GPU pixel regressions for sampled red output with tint/opacity and fully transparent texels. They are intended for the Mesa lavapipe GPU CI job.
- Commits: `fd6e2a5` (WGSL shader), `aec6cd9` (GPU pipeline), `2acd87b` (headless API), `f5ef2df` (windowed integration), `d08d8eb` (pixel regression tests).
- **Status:** implementation slice is on `main`; CI for the current head `d08d8eb63d1bcbf761b609d86fa51890128107cc` is pending. No local validation or phase acceptance is claimed. Review CI output and fix all compile/format/lint/test issues before adding atlas-edge/depth-occlusion regressions and a visual showcase.


## Phase 9.4 — GPU particle rendering acceptance — 2026-12-30

**Phase 9.4 GPU Particle Rendering: ACCEPTED.** The user confirmed that the rebuilt elemental GPU particle showcase runs smoothly on local hardware and explicitly waived screenshot submission. Treat the local runtime/showcase review as accepted based on this direct confirmation; no screenshot is required.

- Latest implementation head: `d48c8ed2302e5c3c11c558bed4c79af4fbdc9509` on `main`.
- GitHub Actions run [#1876](https://github.com/vivobook244/zyne-engine/actions/runs/52689270361) passed **3/3 jobs**: Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions.
- CI passed formatting, strict Clippy, workspace tests/check, headless lifecycle smoke, and the existing GPU pixel regressions, including particle alpha blending and opaque-depth occlusion.
- User confirmed the latest local pull, five validation gates, and showcase execution all completed successfully. No screenshot was requested or required.
- The final showcase presents five separated elemental particle groups: sparks, fire, smoke, water, and stones. It exercises the textured billboard path and atlas-region rendering.
- Scope decision reaffirmed: Phase 9.4 is about GPU particle rendering capability. Do not expand this phase into photorealistic VFX, complex particle physics, a VFX editor, or particle asset-authoring workflows.

**Status: ACCEPTED.** This closes the current GPU particle rendering phase. More advanced simulation, material realism, authoring, or asset workflows must be separately scoped rather than treated as outstanding 9.4 acceptance work.


## Phase 9.5 kickoff — Foundational Effects — 2026-12-30

- Phase 9.4 GPU Particle Rendering is ACCEPTED/CLOSED; see the final acceptance entries above.
- Phase 9.5 follows the Phase 9.0 roadmap sequence: foundational trails, beams, projectile visuals, emissive materials, and bloom.
- **Status: KICKED OFF; source audit and design pending.** No Phase 9.5 implementation work is claimed or authorized by this checkpoint.
- First step is a source/test audit of existing renderer, material, post-processing, geometry, particle, scene, and runtime capabilities. Reuse existing systems where possible and identify only genuine gaps.
- Then create a design/acceptance record and split implementation into small validated slices. Do not bundle all effects into one large implementation.
- Scope remains aligned with the engine's 2005–2013 capability target. No photorealism mandate, volumetric simulation, or general-purpose VFX editor.
- **Next:** inspect the current main source and tests, then document the Phase 9.5 capability matrix and recommended implementation order before modifying source code.


## Phase 9.5 source audit and design — 2026-12-30

- Current source audit recorded in [Phase 9.5 Foundational Effects Design](PHASE-9-5-FOUNDATIONAL-EFFECTS-DESIGN.md).
- Confirmed reusable foundation: linear HDR `Rgba16Float` target, ACES presentation, depth-tested forward rendering, and accepted flat/textured GPU particle pipelines.
- Confirmed gaps in inspected graphics source: no emissive field in `MaterialData`/`MaterialUniform`, no bloom post-process chain, and no dedicated reusable trail/beam renderer. No projectile visual integration was surfaced by repository code search.
- Device baseline remains `Features::empty()` with `Limits::downlevel_defaults()`; retain this unless a specific feature is capability-queried and explicitly negotiated.
- Design order: 9.5.1 emissive material contribution; 9.5.2 optional pre-ACES bloom; 9.5.3 beam primitive; 9.5.4 trail primitive; 9.5.5 projectile visual composition using existing runtime/scene movement and effect renderers.
- **Status:** source audit/design recorded; 9.5.1 implementation has since been completed and accepted (see the 9.5.1 acceptance checkpoint below).
- **Next:** 9.5.2 optional pre-ACES bloom; dedicated design/acceptance record required before renderer implementation.


## Phase 9.5.1 — Emissive Material Contribution acceptance — 2026-12-30

**Status: ACCEPTED / CLOSED.** Implementation is present on `main` at `23c5ed30a24bb77fd06d38be8479e973e3b9f4a2`. The slice adds validated linear-RGB emissive material data while preserving the existing material constructor/default behavior, propagates emissive values through runtime material resolution and GPU uniforms, and adds the emissive contribution in the basic 3D shader independently of scene lighting.

- Backward compatibility: legacy material RON documents without the emissive field deserialize with zero emissive.
- Regression coverage: valid/invalid emissive values, legacy RON compatibility, runtime propagation, uniform upload/layout, and WGSL validation.
- GitHub Actions [#1899](https://github.com/vivobook244/zyne-engine/actions/runs/52714392985): SUCCESS, 3/3 jobs — Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions.
- User-local validation (reported after pulling this exact head): all five required gates passed — formatting, strict locked Clippy, locked workspace tests, locked workspace check, and `git diff --check`.
- Workspace tests: **630 passed, 0 failed, 11 ignored**.
- No bloom, beam, trail, projectile integration, or general-purpose VFX editor was included in this slice.

**Next:** Phase 9.5.2 — optional minimal bloom as a separate pre-ACES post-process stage. Design and acceptance criteria are recorded in [Phase 9.5.2 Bloom Design](PHASE-9-5-2-BLOOM-DESIGN.md).


## Phase 9.5.2 — Optional Pre-ACES Bloom implementation checkpoint — 2026-12-31

**Status: IMPLEMENTATION IN PROGRESS; NOT ACCEPTED.** Bloom is integrated into GraphicsContext as an optional pre-ACES stage and remains disabled by default. The existing presentation path is retained when disabled.

- Shader WGSL validation and the three GPU passes (bright extraction/downsample, separable blur, linear-HDR composite) are implemented.
- GPU HDR pixel regression is wired into Mesa lavapipe CI and passed in CI #1927: bright spread, dark rejection, values above 1.0 preserved before ACES, and intensity monotonicity.
- Current expansion adds GPU execution at **1x1, 3x5, 17x9, and 64x48** plus a direct unit regression that disabled Bloom selects the original HDR presentation binding.
- GraphicsContext resize recreates HDR, depth, bloom targets, and both presentation bind groups on size changes/recovery. The expanded GPU checks validate fresh target construction at different extents; they are not a substitute for a full windowed resize interaction test.
- **Visual local test timing:** after the expanded CI is green, user pulls the resulting main head, runs the five local gates, then launches the Bloom showcase on physical GPU. That is the first point at which visual local review is requested; no need to wait for later Phase 9.5 slices.
- **Next:** finish CI checks for odd/small extents and disabled-path parity; then request local validation and physical-GPU visual review. Keep this phase open until user confirms both.


## Phase 9.5.2 Bloom showcase asset correction — 2027-01-02

- Replaced the procedural octahedron crystal and sphere flame as luminous showcase subjects with imported CC0 GLB geometry: `crystal-cluster.glb` and `campfire.glb`.
- Reuses the existing `zyne_assets::import_gltf` importer and `imported_primitive_to_mesh_data` conversion path; no new importer or rendering subsystem was introduced.
- Crystal-cluster primitives receive the blue HDR emissive material. Campfire primitives are classified by source node/node/mesh name (`fire`, `flame`, `ember`, `glow`); only those parts receive amber HDR emission, while other parts remain dark wood. Startup fails explicitly if no separately named luminous submesh exists, rather than incorrectly making the entire campfire/wood emissive. Stone/wood environment controls and pedestal remain non-emissive.
- Asset setup: `bash scripts/download_bloom_showcase_assets.sh` downloads the two CC0 1.0 Universal models to `assets/showcase/bloom/`. The example now reports this exact setup command when a required asset is missing.
- Bloom renderer, shaders, settings/default-off behavior, and `material_showcase` are unchanged. No Phase 9.5.2 acceptance is claimed.
- Commits: `eee3a25` (import actual luminous models), `e4df0ad` (strict Clippy cleanup for showcase layout), `939ae2b` (require a distinct emissive campfire submesh), `47ae706` (include glTF node names when classifying luminous parts).
- **Current status:** source and documentation updated; CI for the latest head, user-local five gates, and physical-GPU visual review remain pending. Specifically inspect that the imported campfire asset separates its flame geometry by mesh name; if it does not, adjust the material assignment based on the actual imported part structure before acceptance.


### CI update — 2027-01-02 (Rust CI #1973)

- CI #1973 on `c9f1c270` failed on `cargo fmt --all -- --check` for `crates/zyne-runtime/examples/bloom_showcase.rs` (import ordering and one long `tracing::info!` invocation). Both Ubuntu and Windows reported the same formatting-only failure; Clippy, workspace tests, and workspace check were skipped as downstream steps. GPU pixel regressions passed, including HDR Bloom output and small/odd/resized extents.
- Applied the rustfmt-equivalent changes and pushed `7f3496e` (`fix(runtime): apply rustfmt to bloom showcase`).
- Latest head `7f3496e` CI is pending/not yet reported at the time of this checkpoint update. Do not claim CI green until a new run completes.


### CI follow-up — 2027-01-02 (Rust CI #1974–#1976)

- CI #1974 (`7f3496e`) and #1975 (`119b8dd`) both passed formatting and GPU pixel regressions, but Ubuntu and Windows Clippy failed on `build_assets()` in `bloom_showcase.rs`: 104 lines exceeded Clippy's 100-line limit. The GPU regression job passed in both runs.
- Refactored campfire mesh classification and its emissive-part guard into `classify_campfire_parts()`, preserving the safety behavior that refuses to make the entire campfire wood emissive. This reduces the responsibility and line count of `build_assets()` without suppressing the lint.
- Fix pushed as `2588f31` (`refactor(runtime): isolate bloom campfire classification`). Rust CI #1976 is now running. No green result or local runtime/visual acceptance is claimed yet.



### Phase 9.5.2 — visual feedback correction (2027-01-02)

- User's first physical-GPU review found the crypt room too bright and the emissive crystal/campfire did not visibly read as light sources. This feedback is treated as a failed visual check, not accepted.
- Updated `bloom_showcase.rs` only: reduced warm/cool directional light intensities (2.6 -> 0.55; 1.0 -> 0.18), increased crystal HDR emission ([0.7, 1.8, 4.0] -> [1.8, 4.5, 10.0]), increased flame HDR emission ([5.5, 1.7, 0.25] -> [12.0, 4.5, 0.6]), lowered Bloom threshold (1.0 -> 0.8), raised Bloom intensity (0.65 -> 1.15), and set initial exposure to -0.5 EV.
- Campfire wood remains non-emissive. Renderer defaults, Bloom default-off behavior, and the general material showcase are unchanged.
- Implementation commit: `6dff3299ac0642730b816c56b4ebf09ca54793ff`; visual-tuning design note: `6a8db7eb1f72e86b637604c589afc85e0489f19f`.
- **Status: VISUAL TUNING UPDATED; NOT ACCEPTED.** Await CI, user-local five-gate validation, and repeat physical-GPU visual review. Judge whether the room is clearly darker and whether both objects produce visible localized halos without washing out nearby geometry.

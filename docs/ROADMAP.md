# ZYNE Development Roadmap

**Last reconciled:** 2026-12-26  
**Repository:** `vivobook244/zyne-engine`  
**Active branch:** `main`  
**Documentation update:** Phase 8 remains CLOSED. Phase 9.3 VFX Contracts & Deterministic CPU Particle Simulation was accepted at `d1bbeeccb7dbe6ee45fcebf7672451c6f02c7295` after all five user-local gates and CI run [#51728173646](https://github.com/vivobook244/zyne-engine/actions/runs/51728173646) passed. Phase 9.4.1 billboard pipeline and HDR alpha pass is implemented at `c196b7f60a3902e9f0fc16dcbe05d05b8eeb0741`; CI run [#1799](https://github.com/vivobook244/zyne-engine/actions/runs/51899077470) passed 3/3 jobs. A standalone physical-GPU showcase was added at `b1e23ad89138e8b4ea15745b12054048cc7ab6c7`; its CI, post-showcase local validation, and physical-GPU visual review remain pending.

This is the master roadmap and status index for Phases 0–11. Whenever a phase or subphase is passed, record the transition in its tracker or the latest active-work Markdown file, including date, commit, validation evidence, and remaining limitations. The consolidated historical index is [docs/development/PHASE-CHECKPOINTS.md](development/PHASE-CHECKPOINTS.md); update it alongside the detailed tracker so phase history can be traced from one place.

## Current work

**Phase 5 — Materials, Lighting & Environment: COMPLETED (2026-12-01).**

Phase 5.5.4 material texture integration was completed, including CPU RGBA8 texture data and validation, 8-bit glTF image normalization, runtime diffuse texture resolution, GPU texture upload/cache/draw binding, showcase integration, runtime cache lifecycle reconciliation, and headless production scene-pass pixel readback.

The subsequent directional lighting and directional shadow pixel regressions passed. The user then confirmed the physical-GPU `material_showcase` visual review passed for:
- Ambient/direct lighting balance.
- Directional shadow placement and quality.
- HDR/ACES highlight behavior.
- Resize stability.

Runtime checks also passed for mouse orbit/zoom, lighting on the three showcase objects, ground shadows, exposure increase/decrease, exposure reset to 0 EV, and window resizing. The user-reported visual acceptance is documented in [Phase 5 Lighting & Shadow Regression](development/PHASE-5-LIGHTING-SHADOW-REGRESSION.md). No screenshot artifact is claimed as archived.

**Phase 6 — Physics & Collision: COMPLETED (2026-12-02).**

The initial architecture audit and first collision/trigger slice are recorded in [Phase 6 — Physics & Collision](development/PHASE-6-PHYSICS-COLLISION.md). Baseline commit `5528787` passed CI #776 on Ubuntu and Windows; the user also reported all local Kali gates passing (261 tests passed, 0 failed, 2 ignored). Collision filtering and deterministic sweep-and-prune were subsequently validated. The completed scope includes validated AABB geometry, persistent solid/trigger colliders, deterministic overlap transitions, fixed-tick runtime integration, backward-compatible collision filtering, deterministic X-axis sweep-and-prune, and bounded kinematic solid movement. CI #826 succeeded on Ubuntu and Windows at `12c2c55`; the user confirmed all six local acceptance checks and supplied showcase logs demonstrating solid-contact and trigger Enter/Exit transitions, normal shutdown, and resize handling. Camera-relative movement and the collision showcase scenarios were also user-validated. Rigid-body dynamics, gravity, impulse response, mesh collision, general dynamic-body CCD, and a full character controller remain deferred rather than being implied by this phase's completion. The next active phase is Phase 7 — Character & Animation. The Phase 7.1 hierarchy core, Phase 7.2 skeletal import, Phase 7.3 animation runtime, Phase 7.4 GPU skinning, and 7.4.4.1 matrix-preserving renderer extraction have since been implemented; see the current checkpoints below.

## Phase status index

| Phase | Focus | Status | Completion / transition record |
|---|---|---|---|
| 0 | Project Foundation | COMPLETED | Foundation completion record; see Phase 0 development documentation |
| 1 | Platform & Application Core | IMPLEMENTED; formal closure audit required | Phase 1.5 lifecycle tracker still contains pending acceptance/validation notes |
| 2 | Rendering Foundation | FOUNDATION COMPLETE; audit record required | Phase 2.6 texture/camera tracker and local GPU validation |
| 3 | World, ECS & Scene | COMPLETED | [Phase 3 tracker](development/PHASE-3-WORLD-ECS-SCENE.md) |
| 4 | Asset & Resource Pipeline | PARTIAL — 4.1–4.4 complete; 4.5 partial | [Phase 4 tracker](development/PHASE-4-ASSETS-RESOURCES.md); explicit missing-mesh-reference reporting remains open |
| 5 | Materials, Lighting & Environment | **COMPLETED — 2026-12-01** | [Phase 5.5.4 tracker](development/PHASE-5-5-4-MATERIAL-TEXTURE-INTEGRATION.md); [Phase 5 lighting/shadow closure](development/PHASE-5-LIGHTING-SHADOW-REGRESSION.md) |
| 6 | Physics & Collision | **COMPLETED — 2026-12-02** | [Phase 6 tracker](development/PHASE-6-PHYSICS-COLLISION.md); [collision hardening audit](development/PHASE-6-COLLISION-HARDENING-AUDIT.md); CI #826 and user-reported Kali validation/showcase acceptance |
| 7 | Character & Animation | **COMPLETED — 2026-12-14** | [Phase 7 architecture audit](development/PHASE-7-CHARACTER-ANIMATION-AUDIT.md); [Phase 7.2 tracker](development/PHASE-7-2-SKELETAL-ASSET-IMPORT.md); [Phase 7.3 tracker](development/PHASE-7-3-ANIMATION-RUNTIME.md); [Phase 7.4 tracker](development/PHASE-7-4-GPU-SKELETAL-SKINNING.md); [Phase 7.5 tracker](development/PHASE-7-5-CHARACTER-ANIMATION-STATE-MACHINE.md); [Phase 7.6 tracker](development/PHASE-7-6-CONTROLLABLE-CHARACTER-SHOWCASE.md); [Phase 7.7 tracker](development/PHASE-7-7-CONTROLLABLE-CHARACTER-POLISH.md) | 7.1–7.7 accepted. Final 7.7.5 head `d768bc7`; CI #1326 green on Ubuntu, Windows, and Mesa. User-local gates passed (462 passed, 0 failed, 3 ignored), and four physical-GPU camera/movement scenarios passed. |
| 8 | Camera & Gameplay Framework | **COMPLETED — 2026-12-23** | [Phase 8.5 integrated regression](development/PHASE-8-5-INTEGRATED-REGRESSION-DESIGN.md); final acceptance and all eight user-confirmed visual checks recorded in [Phase Checkpoints](development/PHASE-CHECKPOINTS.md) at `6fd8e6e` |
| 9 | Audio & Visual Effects | **IN PROGRESS — 9.0–9.4 ACCEPTED; 9.5 DESIGN RECORDED / IMPLEMENTATION NOT STARTED** | [Phase 9.0 audit](development/PHASE-9-0-BASELINE-ARCHITECTURE-AUDIT.md); [Phase 9.1 audio architecture decision](development/PHASE-9-1-AUDIO-ARCHITECTURE-DECISION.md); [Phase 9.1 audio foundation](development/PHASE-9-1-AUDIO-FOUNDATION.md); [Phase 9.2 design](development/PHASE-9-2-AUDIO-SCENE-INTEGRATION-DESIGN.md); [Phase 9.3 VFX design](development/PHASE-9-3-VFX-CONTRACTS-CPU-PARTICLE-SIMULATION.md); [Phase 9.4 GPU particle rendering design](development/PHASE-9-4-GPU-PARTICLE-RENDERING-DESIGN.md); [Phase 9.5 foundational effects design](development/PHASE-9-5-FOUNDATIONAL-EFFECTS-DESIGN.md) |
| 10 | ZYNE Studio | PLANNED | Not started |
| 11 | Build, Optimization & Release | PLANNED | Not started |

## Phase sequence and acceptance

| Phase | Focus | Estimate | High-level acceptance |
|---|---|---:|---|
| 0 | Project foundation | 3–5 days | Workspace checks; architecture and conventions documented |
| 1 | Platform & application core | 1 week | Stable Windows window, input, resize, timing, shutdown |
| 2 | Rendering foundation | 2–3 weeks | Textured 3D model with controllable camera |
| 3 | World, ECS & scene | 1–2 weeks | Multi-entity scene saves/reloads with transforms |
| 4 | Asset & resource pipeline | 1–2 weeks | Textured GLB imports with stable references |
| 5 | Materials, lighting & environment | 2–3 weeks | Multiple materials/lights and directional shadows |
| 6 | Physics & collision | 1–2 weeks | Collision and trigger detection work |
| 7 | Character & animation | 2–3 weeks | Idle/walk/run/jump/fall transitions work |
| 8 | Camera & gameplay framework | 2 weeks | Third-person character, aim mode, interactions |
| 9 | Audio & visual effects | To be estimated after architecture decisions | Integrated audio and reusable VFX at the 2005–2013 game-generation capability reference, with stable rendering and documented performance budgets |
| 10 | ZYNE Studio | 4–6 weeks | Create, edit, save, and run a simple level |
| 11 | Build, optimization & release | 3–5 weeks | Sample project builds/runs without Studio |

Estimates are planning ranges, not guarantees. A tightly scoped first release is roughly 5–8 months depending on integration and debugging.

## Phase implementation sequence

- **Phase 1:** 1.1 Architecture Review & Decisions; 1.2 Window Management; 1.3 Event System; 1.4 Input Abstraction; 1.5 Application Lifecycle.
- **Phase 2:** 2.1 GPU Initialization; 2.2 Surface Resize/Suspension; 2.3 Frame Acquisition/Presentation; 2.4 Shader Pipeline; 2.5 Depth-tested 3D Foundation; 2.6 Textures & Controllable Camera. See [Phase 2.6](development/PHASE-2-6-TEXTURES-CAMERA-CONTROL.md).
- **Phase 3:** See [Phase 3 — World, ECS & Scene](development/PHASE-3-WORLD-ECS-SCENE.md).
- **Phase 4:** See [Phase 4 — Assets & Resources](development/PHASE-4-ASSETS-RESOURCES.md).
- **Phase 5:** Material and lighting foundation; 5.5.1 HDR; 5.5.2 Tone Mapping; 5.5.3 Exposure Control; 5.5.4 Material Texture Integration; directional lighting/shadow GPU pixel regressions and physical-GPU visual acceptance. Phase 5 closed 2026-12-01.
- **Phase 6:** Physics and collision — **COMPLETED 2026-12-02**. The roadmap acceptance (collision and trigger detection work) passed CI #826 on Ubuntu and Windows and user-reported local/showcase validation. Scope includes AABB math, persistent scene colliders, deterministic overlap transitions, fixed-tick runtime integration, backward-compatible collision layers/masks, deterministic X-axis sweep-and-prune, and bounded axis-separated kinematic movement with solid blocking, wall sliding, and trigger pass-through. This does not claim rigid-body dynamics or a full character controller; those remain deferred. See [Phase 6 tracker](development/PHASE-6-PHYSICS-COLLISION.md) and [Collision Hardening Audit](development/PHASE-6-COLLISION-HARDENING-AUDIT.md).
- **Phase 9:** Audio & Visual Effects — **IN PROGRESS**. Phase 9.1 and 9.2.1–9.2.3 are accepted; 9.3.1 now provides the renderer-independent VFX crate and validated effect/emitter contracts. The CPU simulation remains open. Physical spatial-audio review and the integrated audio/VFX showcase are deferred to 9.7. See [Phase 9.3 design](development/PHASE-9-3-VFX-CONTRACTS-CPU-PARTICLE-SIMULATION.md) and [Phase Checkpoints](development/PHASE-CHECKPOINTS.md).\n- **Phase 8:** Camera & Gameplay Framework — **COMPLETED 2026-12-23**. All eight agreed visual checks passed, including three-perspective transitions, mouse-look/WASD alignment, OTS Follow/Aim, shoulder switching, obstruction/recovery, interaction/despawn, focus loss/regain, and resize during transition. The five local validation gates passed with 525 tests passed, 0 failed, and 3 ignored. The two cross-system integration tests passed, and CI passed Ubuntu, Windows, and Mesa lavapipe. The final closure is recorded at `6fd8e6e` in [Phase Checkpoints](development/PHASE-CHECKPOINTS.md).

## Milestones

- M1 First 3D Render: window, mesh, texture, camera.
- M2 3D World: scene, ECS, transforms, assets.
- M3 Visual Quality: materials, lighting, shadows, fog, environment.
- M4 Playable Character: physics, skeleton, animation.
- M5 Gameplay Runtime: interaction, audio, playable environment.
- M6 ZYNE Studio: essential scene editing workflow.
- M7 ZYNE 0.1: standalone build, packaging, documentation.

## Initial scope

Windows first, Linux second; 60 FPS target; 1280×720 baseline and output up to 1080p, hardware dependent.

Out of initial scope: network multiplayer, ray tracing, PBR-first rendering, visual scripting, node shader editor, advanced terrain, plugin marketplace, and console platforms.

## Development recordkeeping rule

Whenever a phase or subphase is passed, update its tracker or the latest active-work Markdown file in the same work sequence. Record:
1. Date and exact commit.
2. Scope completed and explicit non-goals.
3. Automated test results.
4. CI platform results.
5. Physical GPU/runtime validation when relevant.
6. Acceptance criteria checked and remaining unchecked items.
7. Next milestone and its prerequisites.

Never mark a phase COMPLETED while required acceptance items remain unchecked. Keep this roadmap as the index; detailed implementation evidence belongs in phase trackers.


## Phase 7 kickoff — architecture audit (2026-12-02)

The Phase 7 architecture audit is recorded in [Phase 7 — Character & Animation Architecture Audit](development/PHASE-7-CHARACTER-ANIMATION-AUDIT.md). The current scene has persistent entity IDs and local transforms but no parent-child hierarchy or world-transform propagation. The glTF importer exposes mesh primitives and images only; skeletons, joint influences, and animation clips are not imported. The audit proposes a renderer-neutral asset/pose pipeline and matrix-valued world transforms to preserve shear from composed transforms. Phase 4.4 validation is recorded complete from user-reported local gates and CI #827. Phase 4.5 has persistent resource references and most registry/cache resolution, but missing mesh registry references still need explicit errors. Phase 1.5 desktop smoke evidence remains separately pending and is not a blocker for architecture work.


## Phase 7 current implementation checkpoint — 2026-12-04

### 7.1 — Architecture & Scene Hierarchy core

The scene hierarchy data/API foundation is implemented on `main`:
- Persistent parent IDs in scene documents, with backward-compatible defaults for older documents.
- KeepLocal parent assignment, missing-parent and cycle validation, deterministic child enumeration, and subtree despawn.
- Parent-first world-matrix composition using column-major matrices, preserving shear from composed transforms.
- Regression tests cover persistence, hierarchy validity, subtree lifecycle, ancestor transform propagation, and shear.
- Implementation commits include `7ac097b` and `62caf7f`. Final validation head `91f03ad` passed CI #873 on Ubuntu and Windows; user-confirmed Kali validation passed with 304 passed, 0 failed, 2 ignored, plus formatting, strict Clippy, workspace check, and diff check.

Scope note (updated 2026-12-05): 7.4.4.1 now submits hierarchy world matrices through matrix-backed GPU batches without losing shear. Imported model/skin binding and per-instance animation palettes remain open; no animated-character showcase is claimed.

### 7.2 — Skeletal Asset Import

Subphases 7.2.1–7.2.6 are complete. Phase 7.2.6 Skin Binding & Joint Index Validation passed CI #870 and final-head CI #873; user-confirmed local validation at `91f03ad` passed with 304 tests passed, 0 failed, 2 ignored. See [Phase 7.2 tracker](development/PHASE-7-2-SKELETAL-ASSET-IMPORT.md).

**Accepted checkpoint (2026-12-04):** Phase 7.2.7 — Animation Clip Import is complete at validation head `9c7378a46cd85e82b426c8a6d3458b8a5e869b0d`. CI #894 passed on Ubuntu and Windows; user-confirmed Kali validation passed with 307 tests passed, 0 failed, and 2 ignored, alongside formatting, strict Clippy, workspace check, and diff check. The importer preserves renderer-neutral translation, rotation, and scale channels with LINEAR, STEP, and CUBICSPLINE interpolation, including cubic tangents and source identities. Runtime playback, pose evaluation, blending, skinning, and GPU work remain deferred.

**Accepted (2026-12-04): Phase 7.3 — Animation Runtime.** Subphases 7.3.1 deterministic channel sampling, 7.3.2 playback state, and 7.3.3 local pose evaluation are complete at validation head `6b5b71a56bd555d07f2c7ffb9307e8a3f4a1ee14`. CI #918 succeeded on Ubuntu and Windows; user-confirmed Kali validation passed with 330 tests passed, 0 failed, and 2 ignored, plus formatting, strict Clippy, workspace check, and diff check. See [Phase 7.3 tracker](development/PHASE-7-3-ANIMATION-RUNTIME.md). Hierarchy-aware renderer extraction, joint-palette evaluation, skinning, blending/state machine, and animated visual acceptance remain open.

**Accepted (2026-12-05): Phase 7.4.3 GPU Vertex Skinning.** Final validation head `203eaa2ab7829212a09fdd3271b919c0664e4190`; CI #963 succeeded on Ubuntu and Windows. User-confirmed Kali validation passed formatting, strict locked Clippy, workspace tests (347 passed, 0 failed, 2 ignored), workspace check, and diff check. The explicit ignored headless GPU pixel-readback regression also passed (1 passed, 0 failed). See [Phase 7.4 tracker](development/PHASE-7-4-GPU-SKELETAL-SKINNING.md). **Current:** Phase 7.4.4.1–7.4.4.4 are accepted. The Fox GLB showcase has passed user-confirmed local validation and physical Intel UHD 770 visual review; see the 2026-12-09 acceptance record below.


## Phase 7.4 checkpoint — GPU Skeletal Skinning (2026-12-04)

The detailed tracker is [Phase 7.4 — GPU Skeletal Skinning](development/PHASE-7-4-GPU-SKELETAL-SKINNING.md).

- **7.4.1 CPU Joint-Palette Evaluation: ACCEPTED.** CI #929 passed on Ubuntu and Windows; user-confirmed Kali validation passed with 337 tests passed, 0 failed, 2 ignored, plus formatting, strict Clippy, workspace check, and diff check.
- **7.4.2 Preserve Joint Influences Through Mesh Conversion and GPU Vertex Layout: ACCEPTED.** Final code validation head e60511da19ad219d2b2be5bdeb66a18d19d8d215; CI #938 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47293510049)). User-confirmed Kali validation passed with 343 tests passed, 0 failed, 2 ignored, plus all other local gates.
- **7.4.3 GPU Vertex Skinning: ACCEPTED — 2026-12-05.** Validation head `203eaa2ab7829212a09fdd3271b919c0664e4190`; CI #963 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47464460088)). User-confirmed Kali validation passed formatting, strict locked Clippy, workspace tests (**347 passed, 0 failed, 2 ignored**), workspace check, and diff check. The explicit ignored headless GPU pixel-readback regression passed separately (**1 passed, 0 failed**).
- 7.4.3 provides a validated 128-joint palette API, inverse-transpose normal transforms, aligned per-batch storage-buffer slots, eight-influence WGSL skinning, and shared deformation logic for lit and shadow vertex paths.
- **Current: 7.4.4 hierarchy-aware animated renderer integration — implementation in progress.** 7.4.4.1 and 7.4.4.2 are accepted; per-instance palette ownership and physical-GPU animated-character visual validation remain open. No complete animated-character rendering is claimed.


### 7.4.4.1 — Matrix-preserving World-transform Render Extraction: ACCEPTED (2026-12-05)

- Code validation head: `049dac8b25fffaa4bcdada81d94fa95596bcfef1`.
- CI #997 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47471801646)); formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke passed on both platforms.
- Scene mesh extraction now uses hierarchy world matrices; matrix-backed batches preserve affine shear through GPU instance upload, normal-matrix generation, and shadow-bound calculation.
- Regression coverage verifies hierarchy composition with shear, affine bounds, and inverse-transpose normals. Legacy transform-only batches remain supported.
- 7.4.4.1 is accepted. 7.4.4.2 imported model instance binding is also accepted at code validation head `8650d8c392788bbf2fc27064fd52b06f4d42b82b`; CI #1006 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47475351003)). Runtime binding explicitly connects model and scene entity identity to source node/mesh/skin metadata and converted primitive mesh resources.
- The binding registry is not yet consumed by `SceneMeshRenderer`; per-instance pose/palette submission, palette isolation, and physical-GPU animated-character visual acceptance remain open. Next: 7.4.4.3.


### 7.4.4.2 — Imported Model Instance Binding: ACCEPTED (2026-12-05)

- Code validation head: `8650d8c392788bbf2fc27064fd52b06f4d42b82b`.
- CI #1006 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47475351003)); both platforms passed workspace metadata validation, formatting, strict Clippy, workspace tests, workspace check, and headless lifecycle smoke.
- Added explicit runtime bindings from `SceneEntityId` to imported model resource identity, source node/mesh/skin indices, and converted primitive mesh resource IDs. Registry validation rejects invalid source/resource relationships and duplicate entity bindings while allowing independent entities to reference one model.
- Scope limit: the registry is not yet consumed by `SceneMeshRenderer`; evaluated per-instance poses, joint-palette submission/isolation, and physical-GPU animated-character visual acceptance remain open.
- **Next: 7.4.4.3 — Per-instance Pose and Joint-palette Submission.**


### 7.4.4.3 — Per-instance Pose and Joint-palette Submission: IMPLEMENTED; visual validation pending (2026-12-07)

- CI #1054 succeeded on Ubuntu and Windows at `355a7151bc74cb208161d136e676377e108bad9f`.
- Imported model binding, per-entity matrix-preserving pose evaluation, hierarchy globals, primitive draw resolution, isolated joint palettes, imported GPU mesh synchronization, and combined sync/render entry point are implemented.
- A headless GPU regression checks two distinct palettes in the same geometry frame. Source audit confirms the same per-batch dynamic offset is bound by both shadow and HDR geometry passes, using shared WGSL skin deformation.
- Direct shadow-map readback for multiple skinned batches and physical-GPU visual review remain outstanding. Phase 7.4.4 is not complete.



## Phase 7.4.4.3 shadow regression checkpoint — 2026-12-07

The independent skinned-caster shadow pixel regression is now implemented. CI #1060 succeeded on Ubuntu and Windows at `264543faebe9b6a654f8406eb7cbd42f8c745fd4` ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47743019944)). The test uses two distinct joint palettes and checks their separate shadow positions on the receiver. Because this GPU pixel test is ignored in normal CI, the green CI result does not prove it executed. Explicit GPU execution and physical-GPU animated-model review remain pending.

**Next: Phase 7.4.4.4 — GPU and visual acceptance.** Full Phase 7.4.4 remains incomplete until geometry/shadow behavior is reviewed on a GPU-capable host.

## Phase 7.4.4.4 software-GPU validation checkpoint — 2026-12-07

CI #1065 passed at 068928bc9b30e24f2155b64e74424142c87b7121 on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47747559864)). A dedicated Mesa lavapipe/Vulkan job explicitly executed both ignored pixel regressions: per-batch joint-palette geometry isolation (1 passed) and independently skinned directional-shadow output (1 passed). Standard workspace validation also passed on both platforms.

This closes the software-GPU regression checkpoint. Next: physical-GPU animated imported-model acceptance, including geometry deformation and directional shadows. Software rendering does not replace real GPU driver/visual validation; full Phase 7.4.4 remains open.


## Phase 7.4.5 — Animation Pose Semantics audit checkpoint (2026-12-08)

The source audit found the planned pose semantics already implemented at `f68c3d1`; no redundant code changes were made. Current-pose evaluation, explicit bind-pose evaluation for clip replacement, preservation of untargeted affine matrices, hierarchy/instance regressions, transactional pose updates, and controller clip-switch behavior are covered by existing runtime code and tests. CI #1118 passed on Ubuntu, Windows, and Mesa lavapipe GPU regressions. User-confirmed Kali validation is pending before 7.4.5 can be marked accepted.

**Remaining Phase 7.4.4.4 gate:** the attributed Fox GLB and reproducible showcase are now checked in; record physical-GPU review of initial, middle, and final animation poses through geometry and directional-shadow passes. 7.4.5 does not replace or waive this visual acceptance requirement.


## Phase 7.4.4.4 — Animated Fox showcase implementation (2026-12-08)

- Added the Khronos Fox animated GLB, pinned to upstream revision `e124e8d8d7330a5372bc2b4d00d39a4a9d7997ea`; upstream binary blob SHA-1 verified identical. Attribution and CC0 / CC BY 4.0 terms are recorded beside the asset.
- Added `Application::run_scene_with_animated_models`, a runnable `animated_model_showcase` example, and an integration test that imports the bundled model and evaluates initial, middle, and final poses for Survey, Walk, and Run.
- CI #1124 succeeded on Ubuntu and Windows plus Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48026894570)).
- **Remaining:** user local validation at the current head and physical-GPU visual review on Intel UHD Graphics 770. Verify geometry deformation, texture, grounding, and directional-shadow coherence across the three clips. Full 7.4.4 remains open until this review is recorded.

## Phase 7.4.5 — Animation Pose Semantics: ACCEPTED (2026-12-08)

The existing current-pose / bind-pose contracts, hierarchy and instance regressions, transactional failure behavior, and clip-switch semantics were source-audited. User-confirmed Kali validation passed at `37c2faf`; CI #1119 succeeded on Ubuntu, Windows, and Mesa lavapipe ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48022787661)). Blending, state machines, IK, retargeting, motion matching, and editor UI remain out of scope.


## Phase 7.4.4.4 — Physical-GPU animated Fox visual acceptance: ACCEPTED (2026-12-09)

- Repository head reviewed: `9f93369ab5df46d5428e1e9066890ad2f507ea03`; branch `main`.
- User-confirmed local workspace validation at this head passed formatting, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check`.
- Rust CI #1126 succeeded on Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48027902633)).
- User ran `cargo run --locked -p zyne-runtime --example animated_model_showcase` on the physical Intel(R) UHD Graphics 770 (ADL-S GT1), Vulkan, IntegratedGpu, Intel open-source Mesa driver. The application initialized, created its window, ran, and shut down successfully; the log selected Intel UHD 770 rather than llvmpipe.
- User directly observed all three imported clips — Survey, Walk, and Run — running. Two supplied screenshots show distinct poses, visible skinned deformation, textured Fox geometry, ground contact/airborne pose variation, and coherent directional shadows.
- Runtime log caveats: `VK_LAYER_KHRONOS_validation` was unavailable, so the Vulkan validation layer was not active during this run. Fixed-update catch-up warnings appeared; they were non-fatal in the supplied run and are not recorded as a demonstrated animation failure.
- Visual review is user-confirmed; no claim is made that every clip/time sample was archived as a separate screenshot.

Acceptance: physical-GPU execution and visual review gates for 7.4.4.4 are satisfied. **7.4.4.4 ACCEPTED; full 7.4.4 ACCEPTED (2026-12-09).**

Phase 7 as a whole remains partial. The roadmap does not yet define a subsequent Phase 7 implementation slice after these accepted items; do not invent a new subphase or jump to Phase 8 without reconciling the Phase 7 acceptance target and next scope.


## Phase 7 continuation — state machine and controllable showcase (reconciled 2026-12-09)

### Accepted foundation

Phase 7.1 hierarchy core, 7.2.1–7.2.7 skeletal asset import, 7.3.1–7.3.3 CPU animation runtime, and the recorded 7.4 GPU skinning/renderer integration checkpoints are accepted. The Fox showcase physical-GPU acceptance is recorded at 7.4.4.4: the user confirmed Survey, Walk, and Run playback on Intel UHD Graphics 770 through Vulkan and reviewed distinct skinned poses, texture, and directional ground shadows. See [Phase 7.4 tracker](development/PHASE-7-4-GPU-SKELETAL-SKINNING.md).

### 7.5 — Character Animation State Machine: ACCEPTED (2026-12-09)

All five implementation slices (7.5.1–7.5.5) are accepted at validation head `dc6f28818f022866b1134879f5a45031a2ce8588`. The renderer-neutral state resolver covers Idle, Walk, Run, Jump, and Fall; explicit clip mappings are validated per entity; controller and pose updates are transactional; runtime frame updates roll back across entities on failure; and despawn cleanup is covered by integration tests.

CI #1170 passed Ubuntu, Windows, and Mesa lavapipe GPU regression jobs. User-confirmed Kali validation passed formatting, strict locked Clippy, locked workspace tests, locked workspace check, and `git diff --check`; the working tree was clean. Local tests: **415 passed, 0 failed, 3 ignored** (GPU-only tests separately covered by the Mesa CI job).

The bundled Fox provides Survey, Walk, and Run only. Jump/Fall logic and explicit clip selection are tested, but visual acceptance of those two animations remains pending a suitable attributed asset. Cross-fade is deferred until a safe pose-blending contract exists. The state machine does not own movement, gravity, collision, or ground detection. See the [Phase 7.5 tracker](development/PHASE-7-5-CHARACTER-ANIMATION-STATE-MACHINE.md).

### 7.6 — Character Animation Showcase: PARTIALLY PRESENT, NOT ACCEPTED

`crates/zyne-runtime/examples/animated_model_showcase.rs` is a real imported-model rendering showcase with keyboard clip selection, pause/seek/step controls, and orbit camera. It proves the accepted 7.4.4.4 visual path, but is not yet a controllable gameplay character driven by movement state and the 7.5 state machine. Phase 6's `resolve_kinematic_motion` is bounded axis-separated AABB movement, not a full character controller; do not imply gravity, jumping physics, or general character locomotion exists.

Acceptance for 7.6 should require a runtime-controlled character whose input/movement state drives the animation state machine, correct grounded/airborne state behavior within the implemented movement model, stable hierarchy/skinning/shadow rendering, and documented runtime/lifecycle/resize checks. Physical-GPU review is required for the integrated showcase.

**Current task:** finish 7.6.4 — Controllable Character Showcase, then perform 7.6.5 regression and physical-GPU acceptance. Do not start Phase 8 or mark Phase 7 complete until 7.6 acceptance is satisfied.


## Phase 7.5 runtime integration acceptance — 2026-12-09

Phase 7.5.1–7.5.4 are accepted at `cbc30f9bd14c20f4a984d4c17904d28460630f7b`. CI #1164 passed Ubuntu, Windows, and Mesa lavapipe GPU regression jobs. User-confirmed Kali validation passed formatting, strict locked Clippy, locked workspace tests, locked workspace check, and diff check; the working tree was clean.

The accepted runtime includes deterministic five-state resolution, validated explicit per-entity clip mappings, transactional controller/pose integration, automatic playback start on state changes, preservation of repeated-state playback and explicit pauses, and frame-level rollback across entities and playback failures. Test totals at this head include 152 runtime unit tests and 3 scene animation integration tests; all workspace tests passed, with 2 graphics GPU tests and 1 animated glTF GPU test intentionally ignored in the local run and GPU regressions separately covered by CI.

**Next: 7.5.5 — Regression & Acceptance.** Audit the complete contract and regression matrix. The bundled Fox contains Survey/Walk/Run only; Jump/Fall visual acceptance requires a suitable attributed asset. Cross-fade and movement/physics ownership remain out of scope. Phase 7.6 remains the controllable character showcase and is not accepted.


## Phase 7.5 final acceptance checkpoint — 2026-12-09

- Final validated commit: `dc6f28818f022866b1134879f5a45031a2ce8588` (`dc6f288`).
- CI #1170 succeeded on Ubuntu, Windows, and Mesa lavapipe GPU regression jobs ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48283932188)).
- User-confirmed Kali validation passed `cargo fmt --all -- --check`, strict locked Clippy, locked workspace tests, locked workspace check, and `git diff --check`; repository status was clean at `main...origin/main`.
- Local test summary: **415 passed, 0 failed, 3 ignored**; all doc tests passed. The ignored tests require GPU access and corresponding GPU regressions ran in CI.
- The final regression covers pruning despawned character animation state/controller/pose while preserving live entities. Multi-entity rollback on later-entity failure is also covered.
- **Phase 7.5 ACCEPTED.** Phase 7 remains partial until 7.6 Controllable Character Showcase is accepted.


## Phase 7.6.4 implementation checkpoint — 2026-12-10

The combined runtime now exposes its own `PhysicsWorld` to the fixed-update scene callback through a backward-compatible default method, allowing the character movement controller to use the same world that the runtime steps for overlap events. Character state transitions configure looping explicitly: Idle, Walk, Run, and Jump loop; Fall is one-shot.

A new `controllable_character_showcase` example composes the existing movement, camera, physics, animation-state, imported-model, and rendering APIs. Its arena and solid obstacle meshes are generated in code. The example uses the Vuena Knight CC0 GLB with explicit `idle`, `walk`, `run`, `jump`, and `fall` clip mapping and fails fast if a required clip is absent or ambiguous. The repository contains a setup script and asset-source/license note; the binary itself is not committed.

Implementation code head: `fbc200b`. The setup script downloads the verified Vuena Knight GLB from `Vuena/free-low-poly-characters-cc0` and checks its signature. The user-reported run found one rustfmt issue, one Clippy issue, and a 404 from the initial EvonX URL; Rust fixes are committed at `8dbfc4a` and the asset URL correction at `fbc200b`. CI #1232 is running. Latest-head local validation and physical-GPU review remain pending. Phase 7.6.4 remains open.


## Phase 7 closure and Phase 8 transition — 2026-12-14

**Phase 7 — Character & Animation is COMPLETED.** The final Phase 7.7.5 code head is `d768bc747339d93c3c3e4d05601f3fc6816eb46e`; CI #1326 passed on Ubuntu, Windows, and Mesa lavapipe. The user confirmed local formatting, strict locked Clippy, locked workspace tests, locked workspace check, and `git diff --check` passed with 462 tests passed, 0 failed, and 3 ignored. Four physical-GPU scenarios also passed: walking while orbiting the camera, running while orbiting, jumping while changing camera direction, and landing followed by immediate movement in a new direction. The checkpoint index contains the detailed acceptance record.

**Phase 8 — Camera & Gameplay Framework is in progress.** The architecture audit is recorded in [Phase 8 audit](development/PHASE-8-CAMERA-GAMEPLAY-AUDIT.md). **8.1 Camera Framework Contracts is DESIGN COMPLETE** at [the 8.1 decision record](development/PHASE-8-1-CAMERA-FRAMEWORK-CONTRACTS.md): existing game-owned controller state, validated `Camera3d`, and `Engine::camera(context, aspect_ratio)` are retained; no new abstraction or code change was warranted. **8.2 Third-Person Follow & Obstruction is implemented in code, awaiting CI and user-local validation.** It now includes the stateless swept-AABB query, delta-time follow smoothing, configurable camera-volume obstruction detection, immediate pull-in, and damped distance recovery while preserving requested zoom. The controllable-character showcase uses the scene-aware camera update. Physical-GPU acceptance remains pending. See [8.2 design/checkpoint](development/PHASE-8-2-THIRD-PERSON-FOLLOW-OBSTRUCTION-DESIGN.md). Next: pass CI and user-local gates, then perform physical-GPU wall/corner/recovery/zoom review. Remaining: 8.3 camera modes/aim, 8.4 gameplay interaction, and 8.5 integrated regression/physical-GPU acceptance. Phase 8 is not complete.


## Phase 8.3 — Camera Modes & Aim (2026-12-16)

The Follow/Aim mode state and controller integration are implemented on `main` at `e8bccb4` (full SHA: `e8bccb44842bd5185f7372f56ff3c7a61fc46658`). The runtime controller preserves the existing public configuration/API, requested zoom, camera-relative movement basis, and Phase 8.2 obstruction behavior. The controllable-character showcase now toggles Aim/Follow with **E**. Regression coverage includes mode-state transitions, Aim framing, zoom/movement-basis preservation, and obstruction while aiming. CI #1433 passed on Ubuntu, Windows, and Mesa lavapipe; documentation CI #1434 also passed. User-local validation and physical-GPU acceptance remain required. **Phase 8.3 is not yet accepted.** Next: confirm CI green, run the five local gates, then perform physical-GPU Follow/Aim/obstruction review. See [Phase 8.3 design and implementation tracker](development/PHASE-8-3-CAMERA-MODES-AIM.md).


**Phase 8.3 Aim framing refinement (2026-12-16):** The initial Aim mode felt like a lateral shoulder shift rather than a convincing over-the-shoulder camera. Defaults now use a 0.68 distance multiplier, 42° vertical FOV, and `[0.78, 0.08]` shoulder offset at `af585f2`. Follow behavior, requested zoom, movement yaw basis, transition timing, and obstruction handling are retained. The previous baseline's local gates passed at `723840c`; the refinement still needs latest-head CI/local validation and physical-GPU review. Phase 8.3 remains open.


**Phase 8.3.2 CI update (2026-12-16):** Implementation head `078edd265217805b932eed1b439c16cf8751dbc5` passed [CI #1433](https://github.com/vivobook244/zyne-engine/actions/runs/49715189170) across Ubuntu, Windows, and Mesa lavapipe. Documentation head `3d165df23f1102112c76e707fb5ce84128965fff` passed [CI #1434](https://github.com/vivobook244/zyne-engine/actions/runs/49715265392). User-local validation and physical-GPU Follow/Aim/obstruction review remain open; Phase 8.3 is not yet accepted.


## Phase 8.3 camera perspective decision — 2026-12-16

The target camera perspective set is now explicitly three modes: **First Person** (Call of Duty-style), **Third Person Free** (DMC 4/5-style), and **Third Person Fixed Over-the-Shoulder** (RE4 Remake / RE5 / RE6-style). Over-the-Shoulder remains anchored behind a configurable shoulder while mouse look adjusts the view within controlled limits. Aim is a behavior within Over-the-Shoulder, not a separate perspective. Shared collision, transition, input, and settings infrastructure should be reused; perspective-specific controller behavior remains distinct. See [Phase 8.3 Camera Perspective Architecture Decision](development/PHASE-8-3-CAMERA-PERSPECTIVES-DESIGN.md).

The stronger Aim framing correction has passed CI #1442 on Ubuntu, Windows, and Mesa lavapipe, and user-local gates passed at `ddef6fb` (492 passed, 0 failed, 3 ignored). Physical-GPU visual acceptance is still pending. The three-perspective design decision does not claim implementation or acceptance.


## Phase 8.3 — Three camera perspectives implementation update (2026-12-21)

The three target perspectives are now source-implemented on `main` at [`de5dfa8d403ea9ce4923f73dd3e3f66d93ad2ea0`](https://github.com/vivobook244/zyne-engine/commit/de5dfa8d403ea9ce4923f73dd3e3f66d93ad2ea0):

- **Third Person Free:** existing `ThirdPersonCameraController` provides free orbit, follow, zoom, and obstruction behavior.
- **Third Person Fixed Over-the-Shoulder:** separate `OverShoulderCameraController` provides constrained character-relative look, shoulder selection/blending, optional Follow/Aim framing, and obstruction-aware placement.
- **First Person:** `FirstPersonCameraController` provides eye-anchored look and bounded pitch; the controllable-character showcase synchronizes facing/movement with camera yaw and transfers heading across perspective switches.
- **First Person model visibility:** the controlled character's imported model is hidden only in First Person and restored when returning to Third Person; the application render loop applies this per-entity policy before mesh rendering.
- **Showcase controls:** `V` switches First Person/Third Person, `C` switches Free/Over-the-Shoulder, and `Q` switches OTS shoulder. `E` remains the Follow/Aim toggle where applicable.

CI #1524 passed Ubuntu, Windows, and Mesa lavapipe GPU regression jobs ([run](https://github.com/vivobook244/zyne-engine/actions/runs/50740164390)). This confirms CI validation, not physical-GPU visual acceptance.

**Status: implementation present; acceptance pending.** User-local latest-head formatting, strict Clippy, workspace tests/check, and diff check have not yet been reported. Physical-GPU review remains open for First Person body/head visibility, mouse look, movement/facing alignment, model restoration, V/C handoffs, OTS shoulder/obstruction, and the stronger Aim framing. Phase 8 remains in progress.


### Phase 8.3 — First Person handoff visual defects (2026-12-21)

The user's physical-GPU review confirmed two remaining defects: Third Person → First Person switches abruptly rather than transitioning smoothly, and First Person → Third Person resumes the stale third-person camera placement instead of following behind the character's current position/heading. Source audit traced these to immediate perspective-source switching without pose interpolation and early return from the update loop while First Person is active, which leaves the inactive third-person controller stale. Next: implement interruptible camera-pose blending and keep the relevant third-person follow/orbit state synchronized during First Person; add regressions, rerun CI/local gates, and repeat visual review. First Person handoff and Phase 8.3 remain unaccepted.


## Phase 8 reconciliation — 2026-12-23

The current Phase 8 status supersedes earlier historical notes in this roadmap that described Phase 8.3 as pending. The user has confirmed the complete three-perspective physical-GPU showcase matrix, including smooth First Person handoffs, movement/look alignment, model visibility restoration, Third Person Free orbit/obstruction, OTS Follow/Aim, shoulder switching, and V/C/Q transitions. **Phase 8.3 is ACCEPTED.**

Documentation closure commits `bdedaa9`, `2541ad6`, and `1dd9d3c` all passed Ubuntu, Windows, and Mesa lavapipe CI jobs (runs #51231815955, #51231839690, and #51231868956).

**Phase 8.4 — Gameplay Interaction: ACCEPTED (2026-12-23).** The proximity runtime contract and controllable-character showcase integration are complete. The user confirmed the physical-GPU review passed: nearest eligible obstacle selection, **F** interaction, nearest-only removal, **3.0 m** range behavior, and no reselection of despawned obstacles. Latest-head user-local validation passed all five gates (**523 passed, 0 failed, 3 ignored**). CI #51256729744 passed Ubuntu, Windows, and Mesa lavapipe GPU regression jobs ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51256729744)). See the [Phase 8.4 acceptance tracker](development/PHASE-8-4-GAMEPLAY-INTERACTION-DESIGN.md).

**Phase 8.5 — Integrated Regression & Acceptance is IN PROGRESS.** The existing regression inventory has been audited and two cross-system integration tests passed at `048d9a5`. CI #51262205521 passed Ubuntu, Windows, and Mesa lavapipe. Next: user-local five-gate validation on the latest main head, then the integrated physical-GPU showcase matrix. See the [Phase 8.5 regression plan](development/PHASE-8-5-INTEGRATED-REGRESSION-DESIGN.md). Phase 8 overall remains IN PROGRESS until 8.5 is accepted.


## Phase 8 final acceptance — 2026-12-23

**Phase 8.5 — Integrated Regression & Acceptance: ACCEPTED. Phase 8 — Camera & Gameplay Framework: CLOSED.** This final reconciliation supersedes earlier roadmap status text that still described Phase 8.5 or Phase 8 as in progress.

- User-local validation passed all five gates: `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace`, `cargo check --locked --workspace`, and `git diff --check`.
- Workspace tests: **525 passed, 0 failed, 3 ignored**. The ignored tests require GPU-specific/headless GPU support.
- Both Phase 8 camera/gameplay cross-system integration tests passed: `camera_relative_movement_follow_and_interaction_share_live_world_position` and `third_person_and_ots_aim_keep_obstruction_recovery_in_the_same_scene`.
- User confirmed the controllable-character showcase ran as planned and all eight agreed visual checks passed: perspective switching; mouse-look/WASD/facing; OTS Follow/Aim; shoulder switching while moving; obstruction/recovery; F interaction/despawn; focus loss/regain; and window resize during camera transition.
- No further Phase 8 feature work is required for acceptance. Phase 9 planning may proceed separately; do not infer a Phase 9 implementation scope from this closure entry.


## Phase 9 kickoff — baseline and architecture audit (2026-12-24)

Phase 9.0 is recorded in [Phase 9.0 — Baseline & Architecture Audit](development/PHASE-9-0-BASELINE-ARCHITECTURE-AUDIT.md) at commit `5b2192d`. The audit confirmed that the workspace had no audio backend/runtime, no particle/VFX subsystem, and no bloom implementation. Existing foundations include a modular Rust workspace, CPU-side asset registry/cache, serializable RON scenes, runtime lifecycle orchestration, a wgpu forward renderer, HDR `Rgba16Float` scene target, `Depth32Float` depth, and ACES presentation. Phase 9.1 selected Kira 0.12.6 behind a planned `zyne-audio` adapter at commit `80fda6c`; no dependency or source code has been added yet. Next: implement and validate the audio backend foundation, then define scene/resource integration and continue the CPU particle, GPU transparency/depth, bloom, and performance-budget designs.


## Phase 9.1 — Audio backend decision (2026-12-24)

- Compared Kira, Rodio, and CPAL against ZYNE's Windows/Linux desktop target, game-oriented mixer and playback controls, 2D/3D spatial audio, decoder formats, license, and workspace MSRV.
- **Decision: Kira 0.12.6 selected** as the initial backend. It provides spatial tracks/listeners, attenuation and stereo spatialization, mixer/effect routing, tweens, static and streaming sound types, and CPAL output.
- The intended dependency is exact-pinned with default features disabled; enable CPAL and the selected MP3, OGG/Vorbis, FLAC, WAV/PCM decoder features. Do not enable CPAL realtime/D-Bus priority features until separately justified.
- Linux CPAL builds require ALSA development headers; Ubuntu CI must install `libasound2-dev`. Windows uses the WASAPI backend.
- Planned ownership: `zyne-audio` encapsulates Kira; runtime owns lifecycle and listener selection; scene stores serializable configuration only; assets owns CPU-side audio resources. No backend handles enter scene documents.
- Decision record: [Phase 9.1 Audio Architecture Decision](development/PHASE-9-1-AUDIO-ARCHITECTURE-DECISION.md), commit `80fda6c`.
- **Status: backend decision RECORDED; Phase 9.1 foundation implementation and Windows/Linux validation remain pending.** Next: add the Kira dependency, `zyne-audio` adapter crate, lockfile update, and Linux CI build prerequisite.


## Phase 9.1 — Cross-platform CI and physical-device smoke example (2026-12-24)

- Kira 0.12.6 static-voice backend and public runtime facade passed CI #1658 on Ubuntu, Windows, and Mesa lavapipe. Ubuntu and Windows each reported **535 passed, 0 failed, 3 ignored** at the CI validation head.
- Added `crates/zyne-audio/examples/audio_smoke.rs`. It generates a temporary 440 Hz PCM WAV, initializes the default output device, exercises playback, pause/resume, master/per-voice gain, stop, finished-voice reclamation, and removes the temporary file.
- Run locally with `cargo run -p zyne-audio --example audio_smoke` on a machine with an available audio output. Debian/Ubuntu may require `libasound2-dev`.
- CI success validates compilation and device-independent tests only. **Physical audible output is not yet accepted**; the user must confirm sound and lifecycle behavior on local hardware.
- Next: user pulls the smoke example and reports the audible-output result. Then proceed to Phase 9.2 spatial listener/emitter and runtime integration.


## Phase 9.1 final acceptance — 2026-12-24

**Phase 9.1 — Audio Foundation: ACCEPTED.** The Kira 0.12.6 static-voice adapter and runtime facade passed CI #1664 on Ubuntu, Windows, and Mesa lavapipe at `f0b2c38fe72ce59d6ed2a69ec41363d1686ccf04` ([run](https://github.com/vivobook244/zyne-engine/actions/runs/51523837528)). User-local formatting, strict Clippy, workspace tests (**535 passed, 0 failed, 3 ignored**), workspace check, and diff check passed. The user also ran the physical smoke example and confirmed that the 440 Hz tone was audible; playback, pause/resume, volume adjustment, stop, voice reclamation, and cleanup completed. This supersedes earlier Phase 9.1 notes that recorded physical acceptance as pending.

## Phase 9.2 kickoff — Audio Scene Integration, Spatial Playback & Asset Pipeline (2026-12-24)

The starting head is `f0b2c38`, with CI #1664 green on Ubuntu, Windows, and Mesa lavapipe. Source inspection confirms that scene entities already expose persistent IDs, parent relationships, local transforms, and a composed world-transform matrix; runtime owns application update/shutdown orchestration; and assets provides a backend-neutral registry plus generic CPU cache.

The design record is [Phase 9.2 — Audio Scene Integration, Spatial Playback & Asset Pipeline](development/PHASE-9-2-AUDIO-SCENE-INTEGRATION-DESIGN.md), committed at `1d7775c`. The selected ownership boundary is: serializable listener/emitter settings in `zyne-scene`; audio resource metadata and cache residency in `zyne-assets`; Kira spatial voices hidden in `zyne-audio`; and listener selection, world-transform synchronization, and entity/scene/shutdown cleanup in `zyne-runtime`. Audio initialization remains opt-in so existing non-audio applications do not require an output device.

**Status: Phase 9.2 design recorded; implementation not yet started.** Next: 9.2.1 scene listener/emitter contracts and backward-compatible RON persistence tests. See the detailed design record for implementation slices and acceptance criteria.


## Phase 9.3 acceptance and Phase 9.4 kickoff — 2026-12-26

Phase 9.3 is accepted at `d1bbeeccb7dbe6ee45fcebf7672451c6f02c7295`. User-local formatting, strict locked Clippy, workspace tests, workspace check, and diff check passed. VFX tests reported 31 passed, 0 failed. GitHub Actions run [#51728173646](https://github.com/vivobook244/zyne-engine/actions/runs/51728173646) passed Ubuntu, Windows, and Mesa lavapipe jobs. The two non-fatal workspace metadata warnings for `authors` and `repository` remain unchanged.

Phase 9.4 began with a design-first checkpoint: GPU billboards, alpha-blended transparent rendering into HDR, opaque-depth testing without particle depth writes, deterministic back-to-front ordering, bounded per-frame instance upload, and headless GPU pixel regressions. The standalone physical-GPU showcase now lives at `crates/zyne-runtime/examples/particle_gpu_showcase.rs` and can be run with `cargo run --locked -p zyne-runtime --example particle_gpu_showcase`. The first slice deliberately excludes depth sampling/soft particles, texture atlases, additive blending, trails/beams, compute simulation, bloom, and VFX asset/editor workflows. See [Phase 9.4 design](development/PHASE-9-4-GPU-PARTICLE-RENDERING-DESIGN.md). The showcase's CI, post-addition local gates, and physical-GPU visual review remain open.


## Phase 9.4.1 CI checkpoint — 2026-12-26

- Latest source commit: `c196b7f60a3902e9f0fc16dcbe05d05b8eeb0741`.
- GitHub Actions run [#1799](https://github.com/vivobook244/zyne-engine/actions/runs/51899077470) passed **3/3 jobs**: Ubuntu, Windows, and Mesa lavapipe GPU pixel regressions.
- Mesa passed both new particle pixel checks: alpha blending into the scene target and opaque-depth occlusion. Existing GPU regressions also passed.
- **Status remains IMPLEMENTED / CI GREEN, not ACCEPTED.** Await the user's five local validation gates and physical-GPU visual review before closing 9.4.1.


## Phase 9.4 final acceptance — 2026-12-30

**Phase 9.4 — GPU Particle Rendering: ACCEPTED.** The latest implementation at `d48c8ed2302e5c3c11c558bed4c79af4fbdc9509` passed GitHub Actions run [#1876](https://github.com/vivobook244/zyne-engine/actions/runs/52689270361), with Ubuntu, Windows, and Mesa lavapipe jobs all green (3/3). The user confirmed that the latest local validation gates and the rebuilt physical-GPU elemental showcase all ran successfully; no screenshot is required.

The showcase exercises textured GPU billboards with five elemental groups: sparks, fire, smoke, water, and stones. Rendering acceptance covers textured sampling/UV regions, tint and opacity, alpha blending, stable depth-aware ordering, and opaque-depth occlusion. The original flat-color particle path remains intact.

**Scope boundary:** the goal of Phase 9.4 is a working real-time GPU particle rendering capability, not photorealistic effects or a complete VFX authoring product. Complex simulation, advanced material realism, particle editors, and reusable VFX asset workflows are not prerequisites for this phase and require separate planning if pursued.

**Phase 9.4 is CLOSED.**


## Phase 9.5 kickoff — Foundational Effects — 2026-12-30

**Status: KICKED OFF — design and capability audit pending; no implementation scope has been approved yet.** Phase 9.4 GPU Particle Rendering is closed. Per the Phase 9.0 recommended sequence, Phase 9.5 evaluates foundational non-particle effects and emissive post-processing: trails, beams, projectile visuals, emissive materials, and bloom.

Work begins with a source-level capability audit of the existing renderer, material system, scene/runtime contracts, and current particle interfaces. Then record a design decision and split the work into small independently testable slices. Do not assume all five items need new systems: reuse existing capabilities where appropriate, avoid duplicate abstractions, and define measurable acceptance criteria before implementation. Preserve the established 2005–2013 capability target; photorealism and a general-purpose VFX editor are not goals.

**Next action:** inspect current source and tests for emissive/material support, post-processing/render-target lifecycle, line/beam or mesh primitives, projectile integration points, and particle trail support. Record gaps and dependencies in a Phase 9.5 design document before changing source code.


## Phase 9.5 source audit and design — 2026-12-30

The Phase 9.5 source audit and implementation order are recorded in [Phase 9.5 Foundational Effects Design](development/PHASE-9-5-FOUNDATIONAL-EFFECTS-DESIGN.md). The existing HDR target, ACES presentation, depth attachment, and GPU particle pipelines are reusable. Emissive material parameters, bloom, and dedicated trail/beam primitives are not present in the inspected renderer source. Projectile visuals should compose existing runtime movement and renderer primitives rather than introduce a physics or weapon subsystem.

**Status:** 9.5.1 Emissive Material Contribution is **ACCEPTED / CLOSED** at `23c5ed30a24bb77fd06d38be8479e973e3b9f4a2`; CI [#1899](https://github.com/vivobook244/zyne-engine/actions/runs/52714392985) passed Ubuntu, Windows, and Mesa lavapipe (3/3). User-reported local validation passed all five required gates; workspace tests reported **630 passed, 0 failed, 11 ignored**.

**Phase 9.5.2 — Optional Pre-ACES Bloom is IMPLEMENTATION IN PROGRESS, NOT ACCEPTED.** The optional pre-ACES HDR bloom stage is integrated and disabled by default. CI #1927 passed Ubuntu, Windows, and Mesa lavapipe; its Bloom-specific pixel test verifies bright spread, dark rejection, HDR preservation, and intensity monotonicity. The current CI expansion adds odd/small extents (1x1, 3x5, 17x9, 64x48) and disabled-presentation-path parity. Window resize recreates Bloom resources and presentation bindings. After expanded CI is green, the user will run the five local validation gates and perform the first physical-GPU visual Bloom showcase review. See [Phase 9.5.2 Bloom Design](development/PHASE-9-5-2-BLOOM-DESIGN.md).


## Phase 9.5.2 Bloom showcase asset correction — 2027-01-02

The dedicated Bloom showcase now uses imported CC0 crystal-cluster and campfire GLB geometry instead of a procedural octahedron crystal and sphere flame. It reuses the existing glTF importer and primitive-to-render-mesh conversion. Crystal geometry receives blue HDR emission; campfire submeshes are classified by source names so fire-like parts receive amber emission while the rest remains wood; startup rejects the asset if it has no separately named luminous submesh. Environment controls remain non-emissive. Run `bash scripts/download_bloom_showcase_assets.sh` before launching the example. This is a showcase asset correction only; Phase 9.5.2 remains unaccepted pending latest-head CI, user-local validation, and physical-GPU visual review.
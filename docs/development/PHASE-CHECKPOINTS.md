# ZYNE Engine — Phase Checkpoints

**Checkpoint date:** 2026-12-01  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Phase 5 closure record:** `32377d75d2def777a9c64882ce354cb4d317b10d` — Phase 5 visual acceptance and lighting/shadow regression closure.  
**Phase 6 audit record:** `8650caa1ebc4ef178e56b84c622ba366eacdc127` — initial Physics & Collision architecture audit.  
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
| 4 | Asset & Resource Pipeline | **PARTIAL — 4.1–4.3 complete; 4.4 validation and 4.5 open** | [Phase 4 tracker](PHASE-4-ASSETS-RESOURCES.md) | Tracker marks 4.4 implementation complete but its validation checklist is still unchecked; 4.5 scene resource references are not implemented. Run/record locked checks, strict Clippy and CI for the current state; then implement 4.5. |
| 5 | Materials, Lighting & Environment | **COMPLETED — 2026-12-01** | [Phase 5.5.1 HDR](PHASE-5-5-1-HDR-FOUNDATION.md), [5.5.2 tone mapping](PHASE-5-5-2-TONE-MAPPING.md), [5.5.3 exposure](PHASE-5-5-3-EXPOSURE-CONTROL.md), [5.5.4 material textures](PHASE-5-5-4-MATERIAL-TEXTURE-INTEGRATION.md), [lighting/shadow closure](PHASE-5-LIGHTING-SHADOW-REGRESSION.md) | No remaining Phase 5 acceptance item reported open. User confirmed physical-GPU visual review passed for lighting balance, shadow placement/quality, HDR/ACES highlights, and resize stability. |
| 6 | Physics & Collision | **IN PROGRESS — collision slice implemented; CI green, local validation pending (2026-12-02)** | [Phase 6 tracker](PHASE-6-PHYSICS-COLLISION.md) | AABB math, persistent scene colliders, deterministic overlap transitions, and `ScenePhysicsEngine` fixed-tick integration are implemented. Validate CI and local gates before practical acceptance. No Phase 6 subphase numbers assigned. |
| 7 | Character & Animation | **PLANNED** | [Roadmap](../ROADMAP.md) | Not started. |
| 8 | Camera & Gameplay Framework | **PLANNED** | [Roadmap](../ROADMAP.md) | Not started. |
| 9 | Audio & Visual Effects | **PLANNED** | [Roadmap](../ROADMAP.md) | Not started. |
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

Runtime regression coverage verifies that the physics hook executes after each fixed update and remains subject to the existing catch-up cap. The runtime integration has not yet passed the current CI/local validation gate; do not mark it complete. Existing non-physics engine entry points remain unchanged.

Deferred: rigid-body solver, response/impulses, continuous collision detection, mesh collision, character controller, spatial broadphase optimization, and combined material/texture rendering entry points.

Next: validate the current main branch locally on Kali, then add a practical collision/trigger showcase and review runtime event-delivery acceptance. No numbered Phase 6 subphases assigned.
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

# ZYNE Engine — Phase Checkpoints

**Checkpoint date:** 2026-12-01  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Checkpoint baseline:** `7642063` — directional shadow pixel regression added; CI #727 failed at formatting  
**Latest code-validation CI:** GitHub Actions #727 — failure at `cargo fmt --check` on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46591737982)). The documentation-only reconciliation commits are tracked separately; do not treat them as code-validation evidence.

This file is the compact historical index for tracing project progress across every roadmap phase. It does not replace detailed phase trackers. Statuses below distinguish completed acceptance from implemented-but-unverified work and planned work. Update this file whenever a phase checkpoint changes; include the exact commit, CI run, validation evidence, unresolved items, and next step.

## Status legend

- **COMPLETED** — phase acceptance is documented as satisfied.
- **PARTIAL / IN PROGRESS** — implementation exists, but one or more required acceptance or validation items remain open.
- **PLANNED** — implementation has not started.
- **AUDIT REQUIRED** — historical implementation exists, but the current tracker/source/tests need reconciliation before formal closure.

## Master checkpoint index

| Phase | Focus | Checkpoint status | Evidence / tracker | Remaining work |
|---|---|---|---|---|
| 0 | Project Foundation | **COMPLETED** | [Completion record](PHASE-0-COMPLETION.md); completion date 2026-11-04; CI run [#? baseline record](https://github.com/vivobook244/zyne-engine/actions/runs/41787834539), commit `fd24ad5` | No Phase 0 blocker. Later subsystem tests belong to their respective phases. |
| 1 | Platform & Application Core | **PARTIAL — formal closure required** | Trackers: [1.1 review](PHASE-1-1-REVIEW.md), [1.2 window](PHASE-1-2-WINDOW-MANAGEMENT.md), [1.3 events](PHASE-1-3-EVENT-SYSTEM.md), [1.4 input](PHASE-1-4-INPUT-ABSTRACTION.md), [1.5 lifecycle](PHASE-1-5-APPLICATION-LIFECYCLE.md) | Phase 1.5 tracker explicitly says implementation in progress and local validation pending. Reconcile all 1.x acceptance, run desktop lifecycle validation, and close only with evidence. |
| 2 | Rendering Foundation | **COMPLETED at roadmap acceptance level** | [Phase 2.6 tracker](PHASE-2-6-TEXTURES-CAMERA-CONTROL.md); textured 3D model, public camera controls, resize/focus behavior and local GPU validation recorded | Preserve Phase 2 acceptance while later renderer changes evolve. |
| 3 | World, ECS & Scene | **COMPLETED** | [Phase 3 tracker](PHASE-3-WORLD-ECS-SCENE.md); final implementation commit `c92b2cc`; CI #276 and local GPU validation recorded | Parent/child hierarchy, prefabs, hot reload and editor workflows remain intentionally deferred. |
| 4 | Asset & Resource Pipeline | **PARTIAL — 4.1–4.3 complete; 4.4 validation and 4.5 open** | [Phase 4 tracker](PHASE-4-ASSETS-RESOURCES.md) | Tracker marks 4.4 implementation complete but its validation checklist is still unchecked; 4.5 scene resource references are not implemented. Run/record locked checks, strict Clippy and CI for the current state; then implement 4.5. |
| 5 | Materials, Lighting & Environment | **IN PROGRESS — 5.5.1–5.5.4 delivered; lighting regression validated; shadow regression blocked at formatting gate** | [5.5.1 HDR](PHASE-5-5-1-HDR-FOUNDATION.md), [5.5.2 tone mapping](PHASE-5-5-2-TONE-MAPPING.md), [5.5.3 exposure](PHASE-5-5-3-EXPOSURE-CONTROL.md), [5.5.4 material textures](PHASE-5-5-4-MATERIAL-TEXTURE-INTEGRATION.md), [Phase 5 lighting/shadow follow-up](PHASE-5-LIGHTING-SHADOW-REGRESSION.md) | Directional-light pixel regression: commit `66f91a4`, CI #726 success, user-confirmed Kali GPU test pass. Directional-shadow pixel regression: commit `7642063`, CI #727 fails at `cargo fmt --check` on Ubuntu and Windows; later checks were skipped. Fix formatting, rerun full gates, then run the explicit GPU test. Afterward complete physical-GPU lighting/shadow visual review. Do not reopen 5.5.4 texture acceptance. |
| 6 | Physics & Collision | **PLANNED** | [Roadmap](../ROADMAP.md) | Not started. |
| 7 | Character & Animation | **PLANNED** | [Roadmap](../ROADMAP.md) | Not started. |
| 8 | Camera & Gameplay Framework | **PLANNED** | [Roadmap](../ROADMAP.md) | Not started. |
| 9 | Audio & Visual Effects | **PLANNED** | [Roadmap](../ROADMAP.md) | Not started. |
| 10 | ZYNE Studio | **PLANNED** | [Roadmap](../ROADMAP.md) | Not started. |
| 11 | Build, Optimization & Release | **PLANNED** | [Roadmap](../ROADMAP.md) | Not started. |

## Detailed Phase 5 subphase checkpoints

| Subphase | Focus | Status at this checkpoint | Validation / trace |
|---|---|---|---|
| 5.1–5.4 | Material and lighting foundation | Implemented foundation; Phase 5 remains open | Architecture guide: [Lighting](../architecture/LIGHTING.md). Lighting/shadow visual acceptance remains part of active Phase 5 follow-up. |
| 5.5.1 | HDR foundation | Implemented; integrated validation evidence exists, tracker reconciliation needed | HDR `Rgba16Float` scene target and fullscreen presentation path; original tracker lists physical showcase confirmation as open. |
| 5.5.2 | Tone mapping | Implemented; integrated validation evidence exists, tracker reconciliation needed | Fitted ACES presentation curve; later presentation GPU readback validates SDR output. |
| 5.5.3 | Exposure control | **COMPLETED** | Commit `57062b12`; showcase commit `fde31713`; CI #577/#578; user confirmed physical-GPU exposure controls and resize persistence. |
| 5.5.4 | Material texture integration | **COMPLETED — 2026-12-01** | Completion commit `fe54e78`; CI #719/#720/#721/#722; Intel UHD 770 showcase visually confirmed blue ceramic, amber diffuse texture, checker fallback and scene rendering. See dedicated tracker. |
| Follow-up A | Directional lighting pixel regression | **COMPLETED / VALIDATED** | Commit `66f91a4ecee55ee076c412d7bdcd3012d2e8eec6`; CI #726 success ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46586557299)); user-confirmed Kali headless GPU test passed (1 passed, 0 failed). |
| Follow-up B | Directional shadow pixel regression | **IMPLEMENTED; BLOCKED BY FORMATTING GATE** | Commit `7642063de254d7e5b484e5b4018682280797627a`; CI #727 failed at `cargo fmt --check` on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46591737982)). Clippy/tests/check were skipped. Next: run `cargo fmt`, inspect diff, execute standard gates, push correction, wait for green CI, then run explicit GPU test. Detailed tracker: [Lighting & Shadow Regression](PHASE-5-LIGHTING-SHADOW-REGRESSION.md). |

## Validation baseline and CI policy

Latest relevant code-validation result: **#727 failed** on both Ubuntu and Windows at `cargo fmt --check`; Clippy, tests, workspace check, and lifecycle smoke steps did not run. The preceding directional-lighting regression CI **#726 succeeded** on both platforms. Documentation reconciliation commits do not establish code-validation success. Always inspect the newest workflow run before proceeding.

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
- Physical GPU/runtime environment and observed result, when relevant.
- Explicitly open acceptance criteria and deferred non-goals.
- Next task and prerequisites.

Never infer completion from code presence alone. A phase is complete only when its stated acceptance evidence is satisfied.

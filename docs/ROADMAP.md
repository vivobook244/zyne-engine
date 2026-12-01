# ZYNE Development Roadmap

**Last reconciled:** 2026-12-01  
**Repository:** `vivobook244/zyne-engine`  
**Active branch:** `main`  
**Documentation update:** Phase 5.5.4 sign-off and subsequent Phase 5 lighting/shadow regression work reconciled on 2026-12-01.

This is the master roadmap and status index for Phases 0–11. Whenever a phase or subphase is passed, record the transition in its tracker or the latest active-work Markdown file, including date, commit, validation evidence, and remaining limitations. The consolidated historical index is [docs/development/PHASE-CHECKPOINTS.md](development/PHASE-CHECKPOINTS.md); update it alongside the detailed tracker so phase history can be traced from one place.

## Current work

**Phase 5.5.4 — Material Texture Integration: COMPLETED (2026-12-01).**

Implemented: CPU RGBA8 texture data and validation, 8-bit glTF image normalization, runtime diffuse texture resolution, GPU texture upload/cache/draw binding, showcase integration, runtime cache lifecycle reconciliation, and headless production scene-pass pixel readback. Physical-GPU showcase on Intel UHD Graphics 770 (Vulkan / Intel Mesa) confirms blue ceramic and amber diffuse textures, checker fallback, and rendered scene geometry. See [Phase 5.5.4 tracker](development/PHASE-5-5-4-MATERIAL-TEXTURE-INTEGRATION.md).

**Active Phase 5 follow-ups (not assigned 5.5.5 / 5.5.6 numbering):**
- Directional lighting pixel regression: completed and validated at commit `66f91a4`; CI #726 passed on Ubuntu and Windows; user confirmed the explicit headless GPU test passed on Kali.
- Directional shadow pixel regression: completed and validated. Implementation commit `7642063`; formatting-only correction `7dc8436`; CI #732 passed on Ubuntu and Windows; user confirmed the explicit headless GPU test passed on Kali (1 passed, 0 failed).

The two pixel regressions are validated. Remaining Phase 5 physical-GPU visual review covers lighting balance, directional shadow placement/quality, HDR/ACES highlights, and resize stability. Follow-up progress is tracked in [Phase 5 Lighting & Shadow Regression](development/PHASE-5-LIGHTING-SHADOW-REGRESSION.md), separately from the completed 5.5.4 acceptance.

## Phase status index

| Phase | Focus | Status | Completion / transition record |
|---|---|---|---|
| 0 | Project Foundation | COMPLETED | Foundation completion record; see Phase 0 development documentation |
| 1 | Platform & Application Core | IMPLEMENTED; formal closure audit required | Phase 1.5 lifecycle tracker still contains pending acceptance/validation notes |
| 2 | Rendering Foundation | FOUNDATION COMPLETE; audit record required | Phase 2.6 texture/camera tracker and local GPU validation |
| 3 | World, ECS & Scene | COMPLETED | [Phase 3 tracker](development/PHASE-3-WORLD-ECS-SCENE.md) |
| 4 | Asset & Resource Pipeline | IMPLEMENTATION ADVANCED; formal closure audit required | [Phase 4 tracker](development/PHASE-4-ASSETS-RESOURCES.md) has stale open items |
| 5 | Materials, Lighting & Environment | IN PROGRESS — 5.5.4 complete; directional lighting and shadow pixel regressions validated | [Phase 5.5.4 tracker](development/PHASE-5-5-4-MATERIAL-TEXTURE-INTEGRATION.md); [Phase 5 lighting/shadow follow-up](development/PHASE-5-LIGHTING-SHADOW-REGRESSION.md) |
| 6 | Physics & Collision | PLANNED | Not started |
| 7 | Character & Animation | PLANNED | Not started |
| 8 | Camera & Gameplay Framework | PLANNED | Not started |
| 9 | Audio & Visual Effects | PLANNED | Not started |
| 10 | ZYNE Studio | PLANNED | Not started |
| 11 | Build, Optimization & Release | PLANNED | Not started |

Phases 1, 2, and 4 are not marked fully closed until their older trackers and current source/tests have been reconciled. Status labels distinguish implementation from verified completion.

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
| 9 | Audio & visual effects | 1–2 weeks | Audio and basic effects without renderer instability |
| 10 | ZYNE Studio | 4–6 weeks | Create, edit, save, and run a simple level |
| 11 | Build, optimization & release | 3–5 weeks | Sample project builds/runs without Studio |

Estimates are planning ranges, not guarantees. A tightly scoped first release is roughly 5–8 months depending on integration and debugging.

## Phase implementation sequence

- **Phase 1:** 1.1 Architecture Review & Decisions; 1.2 Window Management; 1.3 Event System; 1.4 Input Abstraction; 1.5 Application Lifecycle.
- **Phase 2:** 2.1 GPU Initialization; 2.2 Surface Resize/Suspension; 2.3 Frame Acquisition/Presentation; 2.4 Shader Pipeline; 2.5 Depth-tested 3D Foundation; 2.6 Textures & Controllable Camera. See [Phase 2.6](development/PHASE-2-6-TEXTURES-CAMERA-CONTROL.md).
- **Phase 3:** See [Phase 3 — World, ECS & Scene](development/PHASE-3-WORLD-ECS-SCENE.md).
- **Phase 4:** See [Phase 4 — Assets & Resources](development/PHASE-4-ASSETS-RESOURCES.md).
- **Phase 5:** Material and lighting foundation; 5.5.1 HDR; 5.5.2 Tone Mapping; 5.5.3 Exposure Control; 5.5.4 Material Texture Integration. Additional lighting/shadow pixel regressions remain unnumbered Phase 5 follow-ups until the roadmap formally assigns subphase numbers.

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

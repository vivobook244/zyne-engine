# Phase 9.0 — Baseline & Architecture Audit

**Date:** 2026-12-24  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Audit baseline:** `6fd8e6e04d95556823a83bdc6671266acb37b54d`  
**Status:** AUDIT RECORDED — architecture decisions and implementation contracts remain to be designed.

## 1. Purpose and target

Phase 9 adds Audio and Visual Effects to ZYNE. The quality reference is the broad capability range of 3D games from approximately 2005–2013, using Crysis 2 for environment effects, DmC: Devil May Cry (2013) for combat effects, and Dynasty Warriors 8 for large-scale effects.

This is a capability reference, not a promise to reproduce those games' assets, exact appearance, performance, or internal technology. The goal is a practical, reusable engine subsystem that can produce fire, smoke, dust, sparks, explosions, debris, trails, beams, projectiles, slash/impact effects, atmospheric particles, and positional sound in an integrated playable scene.

## 2. Repository baseline

- Latest `main` commit at audit time: `6fd8e6e` (`docs: close Phase 8 in checkpoint ledger`).
- Workspace is a single Rust Cargo workspace with eight crates: `zyne-core`, `zyne-math`, `zyne-platform`, `zyne-graphics`, `zyne-runtime`, `zyne-scene`, `zyne-assets`, and `zyne-physics`.
- Workspace edition is Rust 2024, declared MSRV 1.85.
- Renderer uses `wgpu 26.0.1` and WGSL. The graphics device currently requests empty optional features and downlevel default limits; new effects must not silently assume optional GPU features.
- Audio is listed as a planned building block in `docs/architecture/OVERVIEW.md` (Kira), but no audio crate or audio dependency is present in the inspected workspace manifests.
- The asset crate owns CPU-side import/metadata/cache responsibilities and does not depend on ECS or graphics. The graphics crate owns GPU resources and pipelines. The scene crate owns ECS and serializable scene documents. Runtime composes these systems and owns lifecycle/update orchestration.

## 3. Existing subsystem findings

### Audio

- No audio backend, playback API, listener/emitter component, audio asset importer, or audio runtime integration was found in the inspected source tree and manifests.
- Kira is documented as a planned building block only. It has not been selected or added as a dependency.
- Backend selection must evaluate Windows and Linux support, device lifecycle, spatial audio, decoder/format support, thread model, error behavior, licensing, and compatibility with the workspace MSRV.

### Visual effects and post-processing

- No particle simulation, particle emitter, VFX composition, trail/beam system, or GPU particle renderer was found in the inspected source tree.
- No bloom or fog post-process implementation was found in the inspected source tree.
- The renderer already has an HDR `Rgba16Float` scene target, a `Depth32Float` depth texture, and an ACES presentation/tone-mapping pass. This is useful groundwork for emissive effects and bloom, but it is not itself a bloom implementation.
- Current device initialization requests `Features::empty()` and `Limits::downlevel_defaults()`. The first particle renderer should therefore use capabilities available under this baseline or explicitly negotiate and validate any additional requirement.
- The current renderer is a forward renderer. Transparent particle rendering, depth sampling, render ordering, and post-process resource ownership need explicit design before implementation.

### Scene, runtime, and assets

- Scene documents are serialized as RON and currently use scene schema version 1.
- Scene owns ECS entities, persistent entity IDs, transforms, and serializable components. It must not own GPU allocations or backend device objects.
- Runtime owns the application loop, fixed-update scheduling, scene/render orchestration, and subsystem lifecycle.
- Assets owns CPU-side import and typed resource cache/registry contracts. It must not allocate GPU objects or query ECS.
- Existing resource metadata uses typed `ResourceKind`; audio clips and VFX resources will need explicit resource identity and validation decisions.
- The existing asset cache is intentionally synchronous and documents a future asynchronous foundation; Phase 9 should not introduce asynchronous loading without a concrete lifecycle and cancellation requirement.

## 4. Proposed ownership boundaries (design direction, not yet implementation decisions)

| Concern | Candidate owner | Boundary |
|---|---|---|
| Audio backend and playback | New `zyne-audio` crate | Device/backend ownership, voices, playback, listener/emitter runtime data, spatial calculations |
| VFX authoring/runtime data and CPU simulation | New `zyne-vfx` crate | Validated effect definitions, emitter state, deterministic CPU simulation, renderer-neutral particle snapshots |
| GPU particle and post-process rendering | `zyne-graphics` | GPU buffers, particle pipelines, transparency/depth handling, bloom passes |
| Persistent scene configuration | `zyne-scene` plus stable subsystem data contracts | Serializable references/configuration only; never backend or GPU handles |
| Lifecycle and orchestration | `zyne-runtime` | Update ordering, entity binding, listener selection, resource resolution, dispatch and shutdown |
| Source import and metadata | `zyne-assets` | CPU-side decoded/validated audio and VFX source data, registry/cache integration |

The final crate graph and location of serializable scene component types are open decisions for the Phase 9 architecture design. Avoid circular dependencies. In particular, graphics must not depend on scene, runtime, assets, or gameplay policy.

## 5. Architecture questions to resolve before implementation

1. **Audio backend:** compare Kira with viable alternatives against the actual target platforms and required spatial features. Select one backend only after a documented comparison and a minimal compatibility spike if needed.
2. **Audio asset pipeline:** decide supported initial formats, decoding ownership, metadata, streaming versus fully decoded clips, and cache lifecycle.
3. **Scene contracts:** decide whether serializable listener/emitter and VFX emitter configuration types live in subsystem crates or in scene-owned neutral data contracts. Preserve old scene documents and define schema migration/default behavior.
4. **VFX data model:** define effect → emitter → particle ownership, deterministic simulation clock, spawn/burst semantics, random seed policy, and lifecycle on pause/despawn/scene unload.
5. **GPU path:** define particle vertex/buffer layout, batching, sorting strategy, blend modes, depth sampling, transparent pass ordering, and adapter capability fallback.
6. **Bloom:** define HDR extraction, downsample/blur/upsample passes, resize lifecycle, quality settings, and how emissive particle materials contribute.
7. **Performance policy:** define configurable budgets and graceful degradation. Set numeric budgets only after measuring the actual adapter and baseline scene.
8. **Showcase and regression:** establish reproducible scenes and measurable criteria for correctness, visual quality, stability, and performance.

## 6. Recommended implementation sequence

The following sequence is the proposed Phase 9 plan; detailed contracts and acceptance criteria will be written before coding each subsystem.

- **9.0** Baseline & Architecture Audit — this document.
- **9.1** Audio architecture decision and backend foundation.
- **9.2** Audio scene integration, spatial playback, and asset pipeline.
- **9.3** VFX contracts and deterministic CPU particle simulation.
- **9.4** GPU particle rendering and transparent/depth integration.
- **9.5** Foundational effects: trails, beams, projectiles, emissive and bloom.
- **9.6** Environment and combat effect library.
- **9.7** Integrated audio/VFX showcase.
- **9.8** Integrated regression, performance review, and acceptance.

This sequence is subject to revision if the architecture spike reveals a dependency or renderer prerequisite.

## 7. Initial scope and explicit non-goals

### In scope

- 2D and 3D positional audio; play/pause/resume/stop; volume and playback control; listener/emitter lifecycle.
- CPU particle simulation with emitter rate/burst, lifetime, velocity, gravity, color/size evolution, deterministic tests.
- GPU particle rendering, billboards, trails, beams, projectile visuals, alpha blending, depth-aware/soft particles where supported.
- Fire, smoke, dust, sparks, explosions, simple debris, slash/impact, energy effects, and atmospheric particles.
- Emissive effects and a practical bloom implementation.
- Particle/audio budgets, lifecycle tests, and integrated showcases.

### Deferred

- Audio middleware/editor, visual audio graph, advanced reverb and acoustic occlusion.
- GPU compute particle simulation, fluid simulation, volumetric smoke, complex destruction physics, and node-based VFX editor.
- General-purpose VFX authoring UI; this belongs with a later ZYNE Studio workflow.

## 8. Audit acceptance

- [x] Confirm current branch baseline and workspace crate inventory.
- [x] Inspect workspace manifests and subsystem crate boundaries.
- [x] Inspect renderer target, depth, device feature/limit baseline, and presentation path.
- [x] Inspect scene persistence, runtime orchestration, and asset ownership.
- [x] Record absence of existing audio and VFX implementations in the inspected source tree.
- [x] Record architecture questions, proposed boundaries, scope, and non-goals.
- [ ] Complete architecture decisions and write 9.1/9.3 implementation contracts.
- [ ] Validate any selected backend/dependency against Windows/Linux and workspace MSRV.

**Decision:** Phase 9.0 baseline audit is recorded. This does not mean Phase 9 implementation has started. No source code, dependency, scene schema, or renderer behavior was changed by this audit.

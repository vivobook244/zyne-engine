# Phase 9.5 — Foundational Effects: Capability Audit & Design

**Date:** 2026-12-30  
**Branch:** `main`  
**Status:** DESIGN RECORDED — implementation not started

## Goal

Add a small, reusable set of foundational visual effects that builds on the accepted GPU particle renderer. Target practical 2005–2013-era game capability, not photorealism or a general-purpose VFX editor.

## Source audit (current main)

Inspected:
- `crates/zyne-graphics/src/material.rs`
- `crates/zyne-graphics/src/presentation.rs`
- `crates/zyne-graphics/src/context.rs`
- `crates/zyne-graphics/src/pipeline.rs`
- `crates/zyne-graphics/src/particles.rs`
- `crates/zyne-runtime/examples/particle_gpu_showcase.rs`
- `docs/development/PHASE-9-4-GPU-PARTICLE-RENDERING-DESIGN.md`

### Capability matrix

| Capability | Existing evidence | Gap / decision |
|---|---|---|
| HDR scene composition | `Rgba16Float` HDR target, render-attachment + texture-binding usage | Reuse; do not add a second scene target without need |
| Tone mapping | ACES presentation pipeline samples HDR scene | Preserve as final presentation stage |
| Depth | `Depth32Float` depth attachment; current depth resource is not exposed as a sampled texture in the reviewed frame path | Trail/beam depth test can reuse attachment; bloom does not need depth |
| GPU particles | Flat and textured billboard pipelines, sorting, alpha blending, reusable batch upload | Reuse for particle-shaped projectile/trail accents where appropriate |
| Material emissive | `MaterialData` exposes ambient, diffuse, specular, shininess; `MaterialUniform` has no emissive field | Genuine missing capability |
| Bloom | No bloom/downsample/blur/upsample pass found in inspected graphics source | Genuine missing capability; separate optional post-process chain |
| Trails | No trail-specific renderer/API found by repository code search | Missing; define a bounded ribbon/strip representation, not a particle simulation duplicate |
| Beams | No beam-specific renderer/API found by repository code search | Missing; start with a camera-facing or world-oriented bounded strip |
| Projectile visuals | No reusable projectile visual integration found by repository code search | Treat projectile as a composition/use case of existing mesh/particle/trail primitives, not a new physics system |
| GPU baseline | Device requests `Features::empty()` and `Limits::downlevel_defaults()` | Keep baseline; avoid optional features unless explicitly negotiated and tested |

Search for `trail`, `beam`, `projectile`, `emissive`, `bloom`, and `LineList` did not surface an existing reusable implementation. This is a source-level audit, not a claim that no related concept exists anywhere in external dependencies.

## Design decisions

1. **Emissive first, bloom second.** Emissive is a material/lighting data capability. Bloom is a separate image-space effect that consumes bright HDR pixels. Keep the two independently testable; bloom must be disableable.
2. **Keep HDR presentation order explicit.** Scene geometry and effects render into the existing linear HDR target; bloom extraction/blur/composite occurs before the existing ACES presentation pass.
3. **Trails and beams are geometry effects, not another particle simulator.** Use bounded vertex/instance data and a dedicated render path only if existing mesh/particle APIs cannot express the needed shape cleanly.
4. **Projectile is an integration recipe, not a physics feature.** Reuse existing scene/runtime movement ownership and compose a visible mesh/sprite with optional trail/impact particles. Do not add homing, ballistics, collision response, or weapon gameplay here.
5. **No broad renderer rewrite.** Preserve public entry points where practical and add narrowly scoped APIs with headless pixel regressions.
6. **No optional GPU features by default.** Preserve `Features::empty()` and downlevel limits. Query format/filter support for any new render targets and provide a clear unsupported path.

## Proposed implementation sequence

### 9.5.1 — Emissive material contribution
- Add validated, documented linear-RGB emissive color and intensity to renderer-facing material data and GPU uniform/shader.
- Preserve existing material defaults and existing constructors where possible; audit all call sites before choosing compatibility strategy.
- Headless GPU pixel test proves emissive contribution is visible without a light and values above display range survive into HDR before ACES.
- Do not implement bloom in this slice.

### 9.5.2 — Minimal bloom post-process
- Add bright-pass extraction, small downsample/blur chain, and composite into HDR before ACES presentation.
- Own targets and bind groups in graphics context; recreate them on resize/surface lifecycle changes.
- Bloom disabled by default or with zero contribution; bounded quality/resolution setting.
- Headless pixel tests prove bright regions spread, dark regions do not create glow, disabled mode matches baseline, and resize/recreation remains valid.
- Use format capabilities and linear filtering support checks; no optional device features without negotiation.

### 9.5.3 — Beam primitive
- Define validated endpoints/width/color/lifetime only if lifetime belongs in existing VFX/runtime ownership; renderer input remains a snapshot.
- Render a simple camera-facing or explicitly oriented strip with depth test and no depth writes.
- Tests: invalid/degenerate input, stable ordering/blending, opaque occlusion, and GPU pixel coverage.

### 9.5.4 — Trail primitive
- Define bounded ordered samples with width/color progression and deterministic handling of insufficient/degenerate samples.
- Generate a ribbon/strip with stable tangent/side construction; avoid unbounded per-frame allocations.
- Tests: sample validation, cap behavior, camera orientation, depth occlusion, and headless pixel coverage.

### 9.5.5 — Projectile visual integration
- Demonstrate a moving projectile visual using existing runtime/scene movement plus the new beam/trail and existing particle renderer.
- No projectile physics, weapon system, or combat framework is included.
- Showcase proves stable movement, trail continuity, depth interaction, and clean shutdown/resize.

## Acceptance criteria

- Emissive material data is validated, documented, backward-conscious, and GPU-tested.
- Bloom is a distinct optional pre-tone-map stage; resize and disabled behavior are regression-tested.
- Beam and trail inputs are bounded and validated; their depth/blend behavior is covered by headless GPU pixel tests.
- Projectile showcase composes existing capabilities without introducing a physics/weapon subsystem.
- CI passes Ubuntu, Windows, and Mesa lavapipe; user-local five validation gates pass.
- User confirms the showcase works on physical GPU.
- Phase remains IN PROGRESS until each accepted slice and final integration evidence is recorded.

## Non-goals

Photorealistic glow, volumetric effects, fluid simulation, destruction physics, general-purpose effect editor, visual scripting, GPU compute simulation, weapon/combat framework, and broad renderer redesign.

## Current status and next action

Phase 9.5.1 emissive material contribution is ACCEPTED/CLOSED at `23c5ed30a24bb77fd06d38be8479e973e3b9f4a2`; see the Phase Checkpoints acceptance entry. Next is **9.5.2 optional pre-ACES bloom**, governed by the dedicated [Phase 9.5.2 Bloom Design](PHASE-9-5-2-BLOOM-DESIGN.md). Keep each subsequent slice isolated; do not bundle bloom with beams, trails, or projectile integration.

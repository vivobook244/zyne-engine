# Phase 9.4 — GPU Particle Rendering & Transparent/Depth Integration

**Date:** 2026-12-26  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Status:** DESIGN ACCEPTED; 9.4.1 IMPLEMENTED ON `main` — CI and user-local validation pending.  
**Prerequisite:** Phase 9.3 CPU particle simulation accepted at `d1bbeeccb7dbe6ee45fcebf7672451c6f02c7295`.  
**Architecture reference:** [Phase 9.0 baseline audit](PHASE-9-0-BASELINE-ARCHITECTURE-AUDIT.md) and [Phase 9.3 VFX contracts](PHASE-9-3-VFX-CONTRACTS-CPU-PARTICLE-SIMULATION.md).

## 1. Goal

Render immutable CPU particle snapshots from `zyne-vfx` as camera-facing GPU billboards in the existing forward renderer. The first increment must prove a correct transparent particle pass that composes with opaque scene geometry and the existing HDR/ACES presentation path, without changing the CPU simulation contract or requiring optional GPU features.

This is a rendering foundation, not the complete VFX library or a showcase of fire/smoke/explosions. It creates the stable GPU path that later slices can extend with depth-aware soft particles, textured particles, additive effects, trails/beams, and bloom.

## 2. Source audit on main

The following facts were confirmed by reading the current source on `main`:

- `zyne-graphics` owns the wgpu device, forward scene pipeline, HDR target, depth texture, and presentation pipeline. Its public surface is re-exported from `crates/zyne-graphics/src/lib.rs`.
- `GraphicsContext` owns `HdrRenderTarget`, `PresentationPipeline`, and a `Depth32Float` depth texture/view. The HDR target is `Rgba16Float` and has render-attachment plus texture-binding usage; the depth texture currently has render-attachment usage only.
- The opaque scene pass renders into the HDR target and uses the depth attachment with clear-to-1, `CompareFunction::Less`, and depth writes enabled. The HDR presentation pass follows the scene pass and samples the HDR target for tone mapping/transfer to the surface.
- The existing opaque material pipeline uses replacement blending. It is not suitable as-is for translucent particles.
- Device creation requests empty optional features and downlevel default limits. The first particle pipeline must not assume optional features or unsupported storage-buffer limits.
- `zyne-graphics` currently depends on `zyne-core`, `zyne-math`, and `zyne-platform`; it does not depend on `zyne-vfx`, `zyne-runtime`, `zyne-scene`, or `zyne-assets`.
- `zyne-vfx` is renderer-independent and exposes immutable ordered snapshots. Keep this boundary: runtime (or a future orchestration layer) maps snapshots to a graphics-owned render input; graphics does not own simulation, emitter lifecycle, scene entities, or effect authoring.

## 3. First-slice rendering contract

### 3.1 Geometry and camera

- Render one camera-facing quad per particle using two triangles (six generated vertices or an equivalent instanced quad implementation).
- The particle center is world-space; size is the current scalar world-space size from the snapshot. The initial quad is square and camera-facing. Aspect-ratio controls, rotation, texture UVs, and stretch modes are deferred.
- Billboard orientation must use the active camera's right/up basis, not world-up alone, so first-person, third-person, and arbitrary camera roll remain coherent.
- Use a renderer-owned POD instance representation. Do not upload Rust `VfxParticleSnapshot` directly as a GPU layout; convert explicitly and validate finite position, size, and color before upload.

### 3.2 Transparency and depth

- Render particles after the opaque scene pass and before HDR presentation, into the same `Rgba16Float` HDR target.
- Use standard non-premultiplied alpha blending for the first slice. Particle RGB is linear color; alpha is the snapshot's linear alpha channel. The blend operation must be explicit in the pipeline descriptor, not inherited from opaque materials.
- Attach the existing opaque depth view and load its contents. Enable depth testing (initially `LessEqual` after confirming the renderer's depth convention) and **disable depth writes** for particles so translucent quads do not occlude later particles.
- Do not sample the depth texture in 9.4.1. It currently lacks `TEXTURE_BINDING` usage. Soft-particle intersection fading requires a separate depth-resource/capability design and regression; do not silently add sampled-depth assumptions in the first pass.
- Alpha-blended particles are sorted back-to-front in view space on the CPU for the first slice. Use stable deterministic tie-breaking based on snapshot identity (effect, emitter, particle ID). Document that intersecting translucent quads remain an approximation; no per-pixel order-independent transparency is claimed.

### 3.3 Batching and resource lifetime

- Use one bounded per-frame particle instance stream and a single draw for the first pipeline where practical. Avoid one draw call or one GPU allocation per particle.
- GPU buffers and pipeline objects are owned by `zyne-graphics`; they are created with the graphics context and released with it. Reuse capacity across frames and grow only through checked, fallible allocation within the adapter's reported buffer limits.
- Empty input skips the particle draw. Oversized input returns a typed graphics error or deterministic explicit truncation according to a documented caller policy; never overflow a byte count, draw range, or device limit.
- Do not add a hard-coded global particle performance promise in this design. The initial maximum is a safety limit derived from explicit configuration and actual device limits; performance budgets are established later by profiling on target hardware.

### 3.4 Public boundary

- Add a graphics-owned render input type (for example, `ParticleRenderInstance`) containing only the data needed to draw: world center, size, and linear RGBA.
- The renderer API accepts a slice/batch of those inputs alongside existing scene render data. It must not require a `zyne-vfx` type or import `zyne-vfx`.
- Runtime conversion preserves snapshot identity for sorting. If the public graphics input cannot carry identity, runtime supplies an already stable-sorted sequence and the contract states that ordering is required.
- Keep existing `render_frame*` entry points source-compatible where feasible; add an explicit particle-aware entry point or frame input object rather than silently changing old call semantics.

## 4. Implementation slices

1. **9.4.1 — Billboard pipeline and HDR alpha pass:** add graphics-owned particle input/instance data, camera-facing quad pipeline, alpha blend, opaque depth test with depth writes off, bounded reusable upload buffer, and a headless pixel regression proving alpha composition and opaque-depth occlusion. No depth sampling or textures.
2. **9.4.2 — Stable transparency ordering and edge cases:** complete deterministic back-to-front sorting/tie-breaking, camera movement ordering tests, invalid input rejection, empty/oversized batch behavior, resize/lifecycle handling, and regression coverage for particles in front of/behind opaque geometry.
3. **9.4.3 — Depth-resource capability design and soft-particle feasibility spike:** inspect depth format usages/features on supported adapters, add sampled-depth support only when validated, define linearization/reconstruction against the actual projection convention, and implement intersection fading only if capability and precision tests pass. If unsupported on baseline, retain hard depth-tested particles as fallback and record the limitation.
4. **9.4.4 — Cross-platform regression and acceptance:** full local five-gate validation, Ubuntu/Windows/Mesa CI, headless GPU pixel regressions, and user physical-GPU review of transparency, depth occlusion, resize, camera motion, and visual stability.

Each slice must pass formatting, strict locked Clippy, workspace tests/check, `git diff --check`, and CI before the next slice. User-local validation remains required for acceptance.

## 5. Explicit non-goals

- Textured particle sprites, texture atlases, animation sheets, soft-particle fading (until the separate capability spike passes), additive/screen blending, distortion/refraction, lit particles, shadows cast by particles, and GPU compute simulation.
- Trails, beams, projectile paths, decals, mesh particles, collision, sub-emitter chains, volumetric smoke, fluids, destruction physics, and bloom.
- Scene/ECS persistence, VFX asset import/registry/cache, editor authoring, gameplay triggers, audio synchronization, or a VFX showcase.
- Order-independent transparency or a guarantee that intersecting transparent quads sort perfectly.
- Numeric FPS/particle-count claims before target-hardware profiling.

## 6. Acceptance criteria

- [ ] Graphics-owned particle input is renderer-neutral and does not couple `zyne-graphics` to `zyne-vfx`.
- [ ] Camera-facing billboards render into the HDR target before tone mapping.
- [ ] Alpha blending is explicit and visually correct in linear HDR space.
- [ ] Opaque geometry occludes particles; particles do not write depth.
- [ ] Back-to-front ordering is deterministic, including stable tie-breaking.
- [ ] GPU upload is batched, bounded, checked, and reused across frames.
- [ ] Empty input and invalid/oversized input have defined safe behavior.
- [ ] Resize, suspension, and graphics-context lifecycle do not retain stale particle resources.
- [ ] Headless GPU pixel tests cover alpha composition and opaque-depth occlusion.
- [ ] Ubuntu, Windows, Mesa lavapipe CI and all five user-local validation gates pass.
- [ ] Physical-GPU visual review confirms transparency, depth occlusion, camera movement, and resize stability.

## 7. Current checkpoint

**9.4 design kickoff:** recorded on 2026-12-26. No source code, dependency, shader, pipeline, render target, or depth-resource behavior has changed.

**Next action:** implement 9.4.1 only after the design is reviewed. Preserve the CPU VFX API and the renderer's existing HDR/opaque pipeline behavior.


## 8. Phase 9.4.1 implementation checkpoint — 2026-12-26

**Status:** implementation is committed to `main`; CI and user-local validation are pending. This is not acceptance.

Implemented first-slice contracts:

- Renderer-owned `ParticleRenderInstance` with validated world center, positive size, linear RGBA, and stable sort key; no dependency from graphics to `zyne-vfx`.
- Camera-facing quad billboard shader using the active camera right/up basis.
- Explicit standard alpha blending into the current scene target; opaque depth is loaded and tested with `LessEqual`; particle depth writes are disabled.
- CPU back-to-front view-depth sort with deterministic sort-key tie breaking.
- Batched per-frame instance upload with reusable GPU capacity and checked growth against `max_buffer_size`.
- Windowed frame API and headless readback API; tests cover input validation, sorting, WGSL semantic validation, alpha composition, and depth-buffer occlusion.

**Latest code commit:** `c196b7f60a3902e9f0fc16dcbe05d05b8eeb0741`. GPU pixel tests are ignored by default; the dedicated GPU CI path explicitly runs both particle alpha-blending and opaque-depth-occlusion regressions. GitHub Actions run [#1799](https://github.com/vivobook244/zyne-engine/actions/runs/51899077470) passed **3/3 jobs**: Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions. The GPU job passed both particle alpha-blending and opaque-depth-occlusion tests. **Still pending:** all five user-local validation gates and user confirmation of physical-GPU visuals. 9.4.1 is not yet accepted.


## 9.4.2 — Textured particle sprites (scope correction, 2026-12-28)

The original 9.4.2 entry above (sorting and edge-case completion) is already implemented in the 9.4.1 renderer: camera-depth back-to-front sorting with stable sort-key ties, finite-input validation, empty-batch handling, checked buffer growth, and front/behind depth pixel regressions. Do not duplicate that work under a new phase. The physical-window example also exercises camera motion, resize, and lifecycle handling.

**Next implementation slice: replace flat-color-only billboards with sampled RGBA sprite textures while preserving the current renderer contract.**

### Goals
- Extend each particle instance with validated UV rectangle data and a documented tint/opacity contract.
- Sample a renderer-owned GpuTexture in the particle fragment shader; retain the current camera-facing quad, HDR target, alpha blend, depth test, disabled depth writes, and stable back-to-front ordering.
- Support transparent RGBA sprite images with linear filtering and a clear color-space rule. Alpha remains linear; RGB uses the texture's declared sRGB/linear interpretation.
- Keep texture upload and ownership in zyne-graphics; keep authored/imported texture data renderer-independent in zyne-assets. Do not introduce a zyne-graphics dependency on zyne-vfx or runtime.
- Preserve a flat-color fallback or equivalent compatibility path so existing callers and tests are not broken.
- Avoid one texture bind group/draw per particle: batch particles by texture/material, with deterministic ordering constraints documented. For this first slice, one texture per particle batch is sufficient; do not claim arbitrary multi-texture batching.
- Validate malformed UV rectangles, empty batches, texture dimension limits, and alpha handling. Add headless GPU pixel regressions for a transparent texel, a colored texel, tint/opacity, and opaque-depth occlusion with a textured sprite.

### API/design decisions to settle before source changes
1. Decide whether ParticleRenderInstance gains UVs and is submitted with one GpuTexture, or whether a separate textured instance/batch type is added. Prefer a separate type if it keeps existing public API source-compatible.
2. Use a single explicit particle texture bind-group layout compatible with the existing sampled GpuTexture layout; do not expose raw wgpu handles publicly.
3. Define UV origin/orientation and clamp behavior. The first slice uses a normalized UV rectangle and no atlas animation.
4. Preserve standard alpha blending. Additive blending is not part of 9.4.2.
5. Keep sorting stable within the single-texture batch. Multi-texture global sorting requires a later batching strategy; do not silently reorder translucent particles by texture.

### Acceptance
- Existing untextured particle API and showcase remain source-compatible.
- Textured sprites display sampled RGBA pixels with correct transparent regions and tint/opacity.
- The texture is sampled in linear HDR composition with correct sRGB handling.
- Opaque geometry continues to occlude sprites; sprites do not write depth.
- Invalid UV/texture input returns typed errors rather than panicking.
- Headless pixel tests and all five local gates pass; Ubuntu, Windows, and Mesa GPU CI pass.
- User confirms the new sprite showcase visually renders recognizable non-square-mask silhouettes rather than colored solid squares.

### Explicit non-goals
Sprite-sheet frame animation, texture-atlas animation, soft-particle depth fading, additive blending, trails, beams, compute simulation, and bloom remain deferred to later slices.

**Status:** IN PROGRESS — textured particle input contract and headless texture upload groundwork are implemented on `main`. Commit `818f7535dc5a73d7d25c5e83187029a966f8a324` passed GitHub Actions run [#1833](https://github.com/vivobook244/zyne-engine/actions/runs/52425691888), 3/3 jobs (Ubuntu, Windows, Mesa lavapipe). User-local five-gate validation remains pending. The textured GPU pipeline, render entry points, UV sampling, tint/opacity composition, and textured pixel regressions remain open.

**Contract implementation commits:** `952e0384bf1ceba9b3a24f0dbfe6878250e3330d` adds `TexturedParticleRenderInstance` with validated center/size/tint/opacity, UV region, and stable sort key; `0ecc6186ce41b165406c1b441f5773ec352abda4` exports the type. The existing `ParticleRenderInstance` API remains unchanged. This is only the public input contract; it does not yet render textures.


## 9.4.2.2 implementation checkpoint — headless texture upload groundwork (2026-12-29)

- Added `HeadlessGraphicsContext::create_texture`, mirroring the production window context texture-upload contract. It reuses the existing cube/material sampled-texture bind-group layout and the common RGBA8 upload validator; no duplicate texture implementation or public wgpu handles were introduced.
- The returned `GpuTexture` is now constructible through both windowed and headless graphics contexts, allowing upcoming Mesa pixel regressions to exercise the same uploaded-texture resource contract as production.
- This is an enabling API slice only: textured particle shader/pipeline, textured render entry points, UV sampling, tint/opacity composition, and textured particle pixel tests are still **NOT IMPLEMENTED**. Existing untextured particle APIs and behavior are unchanged.
- **Next:** implement a distinct textured billboard GPU pipeline that consumes the existing `GpuTexture` bind group, with per-instance UV rectangle/tint/opacity and the same camera/depth/blend/sort policy. Then expose windowed and headless render methods and add Mesa pixel regressions.
- **Validation:** pending CI and user-local five-gate validation. Do not mark 9.4.2.2 accepted.

## 9.4.2.2 implementation progress — textured billboard GPU path (2026-12-29)

Implemented on `main`: separate textured-particle WGSL and GPU pipeline, one-texture-per-batch render APIs for windowed and headless contexts, normalized top-left sprite UV interpolation, sampled RGB × tint RGB, sampled alpha × tint alpha × opacity, back-to-front stable sorting, alpha blending, and read-only depth testing. The flat-color particle path is unchanged.

Headless GPU pixel tests cover sampled texture output with tint/opacity and fully transparent texels. The tests are ignored in ordinary workspace runs and must be explicitly executed by the Mesa lavapipe GPU CI job.

**Current status:** IN PROGRESS. CI and user-local five-gate validation are pending. Still required: verify/extend GPU pixel tests for atlas-region selection and opaque-depth occlusion, inspect edge sampling/clamp behavior, add a recognizable non-square sprite showcase, and obtain user physical-GPU visual confirmation. Do not mark accepted.


## Phase 9.4 final reconciliation — 2026-12-30

The earlier implementation checkpoints above are historical and are superseded by this final acceptance record.

**Status: ACCEPTED / CLOSED.** Final implementation head: `d48c8ed2302e5c3c11c558bed4c79af4fbdc9509`. GitHub Actions run [#1876](https://github.com/vivobook244/zyne-engine/actions/runs/52689270361) passed Ubuntu, Windows, and Mesa lavapipe (3/3). The user confirmed all five local validation gates and successful execution of the rebuilt physical-GPU showcase. Screenshot submission was explicitly waived by the user.

The accepted showcase exercises textured GPU particle rendering with sparks, fire, smoke, water, and stones. Phase 9.4's objective is renderer capability, not photorealism. Advanced simulation, VFX authoring/editor workflows, and reusable particle asset pipelines are outside this phase and must be separately scoped if needed.

# Phase 9.5.2 — Optional Bloom Post-Process Design

**Date:** 2026-12-30 (implementation checkpoint updated 2026-12-31)  
**Branch:** `main`  
**Status:** IMPLEMENTATION COMPLETE — environment-style Bloom showcase revised; awaiting CI and physical-GPU visual acceptance  
**Prerequisite:** Phase 9.5.1 Emissive Material Contribution ACCEPTED at `23c5ed30a24bb77fd06d38be8479e973e3b9f4a2`.

## Goal

Add a small, optional bloom stage that spreads only high-intensity linear HDR scene values before the existing ACES presentation pass. This demonstrates emissive materials clearly while keeping the renderer practical for the established 2005–2013 capability target.

Bloom is a post-process, not a material feature or a particle effect. It must not change the scene render path when disabled.

## Current source facts

- `presentation.rs` owns the `Rgba16Float` HDR scene target and the ACES/exposure presentation pipeline.
- The HDR scene texture is render-attachment + texture-binding capable and is currently sampled by the presentation shader.
- `GraphicsContext` owns the HDR target, presentation pipeline, and presentation bind group. The current surface resize/reconfiguration path recreates size-dependent HDR/depth resources and the presentation binding.
- The production graphics context requests `Features::empty()` and `Limits::downlevel_defaults()`.
- `HeadlessGraphicsContext` currently renders into an `Rgba8Unorm` offscreen target for readback; it does not reproduce the production HDR + ACES chain as a single public operation.
- The current presentation bind-group texture is declared non-filterable. Do not silently assume linear-filter support for a new intermediate format.

## Design decisions

1. **Order:** scene geometry/particles -> bloom extraction/downsample -> blur -> HDR composite -> existing exposure/ACES presentation.
2. **Separate optional stage:** bloom is disabled by default. Disabled rendering must use the original HDR scene view directly and preserve the existing presentation output path.
3. **Bounded low-resolution processing:** begin at half resolution, rounded up for odd dimensions, with a small fixed separable blur kernel. No mip-chain framework or quality editor in this slice.
4. **HDR preservation:** intermediate bloom and composite targets use `Rgba16Float` when adapter format capabilities permit the required render-attachment and texture-binding usages.
5. **No hidden filtering dependency:** prefer explicit texel-load sampling and a fixed small kernel for extraction/downsample and blur. If implementation chooses a filtered sampler instead, it must query `TextureFormatFeatureFlags::FILTERABLE` and provide a tested fallback or a clear unsupported result.
6. **Composite in linear HDR:** add a bounded bloom contribution to the original HDR scene before exposure and ACES. Never bloom the already tone-mapped display image.
7. **Resource ownership:** size-dependent bloom textures/views and bind groups belong to `GraphicsContext`; rebuild them atomically with HDR resources on resize or surface restoration. Avoid stale bind groups referencing replaced views.
8. **API restraint:** expose only a small settings value (enabled + finite bounded intensity/threshold if needed) and preserve existing render entry points/default behavior. No per-material bloom flags or scene serialization in this slice.
9. **Headless testability:** provide a narrow test/render path that exercises the same bloom passes and pre-ACES composite on a headless GPU. Do not use RGBA8 scene input as evidence that HDR values above 1.0 survive.

## Proposed pass structure

- **Bright extraction + downsample:** read a 2x2 source footprint per output pixel, compute a luminance-based bright contribution above a documented threshold, and write to half-resolution HDR target. Handle odd source dimensions without out-of-bounds loads.
- **Horizontal blur:** fixed small symmetric kernel into a second half-resolution HDR target.
- **Vertical blur:** same kernel into the first target (ping-pong, no read/write aliasing).
- **Composite:** sample/load the blurred half-resolution bloom and add scaled contribution to the full-resolution HDR scene into a distinct full-resolution HDR target. The scene target remains unchanged and can still be used directly when bloom is disabled.
- **Presentation:** existing ACES/exposure pipeline receives either the original scene view (disabled) or composite view (enabled).

## Acceptance tests

1. **Bright spread:** an isolated HDR pixel/patch above threshold produces measurable nonzero energy in neighboring pixels after bloom.
2. **Dark rejection:** a scene whose values remain below threshold produces no measurable bloom contribution.
3. **HDR correctness:** extraction/composite preserve values above display range until ACES; no early clamp to [0, 1].
4. **Disabled parity:** disabled mode follows the existing presentation bind path and pixel output matches the pre-bloom baseline within exact or documented format tolerance.
5. **Strength monotonicity:** increasing bloom intensity increases the neighboring halo contribution without changing source scene pixels.
6. **Odd-size safety:** dimensions such as 1x1, 3x5, and a normal showcase size do not issue invalid texel loads or zero-sized targets.
7. **Resize/lifecycle:** resize and surface restoration recreate every bloom target/view/bind group; render after resize succeeds and no stale resource is used.
8. **WGSL validation:** all new shaders parse and pass Naga validation.
9. **CI:** Ubuntu and Windows workspace validation plus Mesa lavapipe GPU pixel regressions pass.
10. **Local acceptance:** user runs the five required gates and confirms the bloom showcase/physical-GPU output works.

## Non-goals

Photorealistic glow, lens dirt, chromatic aberration, temporal bloom, auto exposure, HDR format redesign, user-facing bloom editor, multiple quality presets, GPU compute, and any beam/trail/projectile implementation.

## Implementation sequence

1. Implement and test the bloom shader/pipeline and pure settings validation.
2. Integrate optional bloom resources and presentation source selection into windowed context.
3. Add shared headless GPU pixel regressions for bright spread, dark rejection, HDR preservation, intensity, and disabled parity.
4. Add resize/recreation regression coverage and a minimal physical-GPU showcase toggle only if an existing showcase can exercise it without broadening scope.
5. Run CI on Ubuntu, Windows, and Mesa lavapipe; fix failures before asking for local five-gate validation.
6. Expose a per-application Bloom override and keep all other applications disabled by default. A dedicated `bloom_showcase` example is used for visual acceptance; the general `material_showcase` remains independent.

## Current checkpoint

Bloom settings, WGSL extraction/blur/composite passes, GPU pipeline integration, and a headless HDR pixel regression are implemented. CI #1927 passed Ubuntu, Windows, and Mesa lavapipe. The HDR pixel regression covers bright spread, dark rejection, HDR preservation, and intensity monotonicity. Odd/small extent GPU coverage (1x1, 3x5, 17x9, 64x48) and a unit regression proving disabled Bloom selects the original HDR presentation binding are included. Resize resource recreation is implemented in `GraphicsContext::resize`. A per-application `Application::with_bloom_settings` override now applies settings when the window graphics context is created; `bloom_showcase` explicitly enables Bloom at threshold 1.0 and intensity 0.65, while the general `material_showcase` and all other applications retain the disabled default. User-local five gates and GPU pixel regressions have passed; CI for the runtime/showcase integration is running. Physical-GPU visual acceptance remains pending. Do not mark 9.5.2 accepted until CI and visual showcase review pass.


## Dedicated visual acceptance showcase

Example: `cargo run -p zyne-runtime --example bloom_showcase`

The Bloom-specific scene is intentionally separate from the general material showcase. It is an environment-style mini scene rather than a row of primitive test boxes:
- A faceted blue emissive energy crystal on a stone pedestal, for moderate colored halo spread.
- An amber emissive flame above a wooden torch, with linear HDR emission above 1.0, for a stronger warm halo.
- Non-emissive stone and wood crates, debris, floor, columns, and ruined-crypt framing as ordinary-material controls.
- Warm key and cool fill directional lighting keep the environment readable without using Bloom as scene illumination.
- The scene uses procedural sphere, octahedron, cylinder, and cube meshes; the general `material_showcase` remains untouched.

Controls:
- Right mouse drag: orbit camera.
- Mouse wheel: zoom.
- Arrow Up/Down: adjust presentation exposure by 0.5 EV.
- Digit0: reset exposure to 0 EV.

Bloom is enabled at the existing default showcase values (threshold 1.0, intensity 0.65). This first dedicated scene is a focused visual acceptance target, not a runtime Bloom editor; ON/OFF parity, intensity monotonicity, odd extents, and pixel-level correctness remain covered by automated GPU regressions. Resize behavior must still be visually checked on the user's physical GPU.

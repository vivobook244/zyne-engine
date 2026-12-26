# Phase 9.3 — VFX Contracts & Deterministic CPU Particle Simulation

**Status:** ACCEPTED — 2026-12-26 (9.3.1–9.3.5).  
**Date:** 2026-12-25  
**Branch:** `main`  
**Design baseline:** `9f8144ee671bf684ccf04247331ed63fa3da2c28`  
**Prerequisite:** Phase 9.2.3 Runtime Audio Synchronization accepted.  
**Architecture reference:** [Phase 9.0 Baseline & Architecture Audit](PHASE-9-0-BASELINE-ARCHITECTURE-AUDIT.md).

## 1. Goal

Establish a renderer-independent VFX contract and deterministic CPU particle simulation that later phases can feed into GPU rendering.

This phase is deliberately not a visual-effects showcase. It must deliver validated effect/emitter configuration, reproducible particle spawning and evolution, bounded memory use, stable snapshots, and lifecycle behavior that can be tested without a window, GPU adapter, scene, or audio device.

The first useful particle vocabulary should be sufficient for later fire, smoke, dust, sparks, explosions, debris, and slash/impact effects without baking any one effect's gameplay policy into the engine.

## 2. Current repository findings

The design was checked against the current `main` source at `9f8144e`:

- The workspace currently contains `zyne-core`, `zyne-math`, `zyne-platform`, `zyne-graphics`, `zyne-runtime`, `zyne-scene`, `zyne-assets`, `zyne-audio`, and `zyne-physics`. There is no `zyne-vfx` crate or particle implementation.
- `zyne-graphics` owns wgpu resources and the forward scene pipeline. It currently renders opaque scene geometry into an HDR `Rgba16Float` target with a `Depth32Float` attachment, then presents/tone maps the HDR result. The existing scene pass clears and writes depth; a separate transparent particle pass and depth-sampling policy do not exist yet.
- Device creation requests `Features::empty()` and `Limits::downlevel_defaults()`. The CPU simulation must not require optional GPU features; later GPU work must explicitly negotiate any feature or limit it needs.
- `zyne-runtime` owns application lifecycle and update orchestration. Fixed updates are currently used by the physics scene path; animation and audio hooks have their own opt-in update contracts. The VFX crate must not depend on runtime or assume a particular event loop.
- `zyne-scene` owns ECS and RON persistence. `zyne-assets` owns resource metadata and typed CPU caches. Neither should depend on GPU types or on the VFX simulation implementation in this phase.
- `glam` is already a workspace dependency and is used by runtime-facing systems. The VFX crate may use its value math types but must not depend on `zyne-scene`, `zyne-runtime`, `zyne-graphics`, `zyne-assets`, or `zyne-audio`.

## 3. Crate and dependency boundary

Add a new workspace crate:

- Package: `zyne-vfx`
- Path: `crates/zyne-vfx`
- Public API: validated definitions, simulation/system operations, stable particle snapshots, and typed validation/update errors.
- Initial dependency: `glam.workspace = true` only if the implementation uses its vector types; otherwise keep the crate dependency-free.
- No wgpu, ECS, serialization, asset registry, audio backend, filesystem, wall clock, thread, or random-number-generator dependency.

Allowed dependency direction:

```text
zyne-core / zyne-math
       (no VFX dependency required)
              |
          zyne-vfx
              |
       consumed later by
          zyne-runtime
              |
      extracts snapshots for
        zyne-graphics
```

The diagram describes later consumption, not a dependency from `zyne-vfx` to those crates. In particular, `zyne-vfx` must not know about scene entities, GPU buffers, materials, render passes, or gameplay.

## 4. Data model and ownership

Use three explicit levels:

1. **Effect definition** — immutable validated composition containing an ordered list of emitter definitions.
2. **Emitter instance** — mutable simulation state for one emitter in one spawned effect instance; owns its spawn clock, deterministic RNG state, pending burst count, particle IDs, and live particles.
3. **Particle** — CPU simulation state owned by exactly one emitter instance.

The proposed public concepts are:

- `VfxEffectDefinition`: one or more `ParticleEmitterConfig` values in stable authored order.
- `ParticleEmitterConfig`: spawn rate, lifetime range, per-emitter capacity, initial velocity range, constant acceleration, start/end linear RGBA color, and start/end world-space size.
- `VfxSystem`: owns active effect instances and advances them only when explicitly stepped.
- `VfxInstanceId`: stable runtime identity allocated monotonically by the system; it is not a persistent scene entity ID.
- `ParticleSnapshot`: renderer-neutral, read-only output containing effect/emitter/particle identity, position, normalized age, current linear color, and current size.
- Typed errors for invalid definitions, invalid time steps, exhausted IDs, and capacity/configuration violations.

An effect instance owns its emitter instances. An emitter instance owns its particles. Snapshot extraction must preserve effect insertion order, emitter definition order, and particle spawn order; do not expose hash-map iteration order as rendering order.

Definitions are plain Rust values in this increment. Serialization, scene components, asset import, and stable project resource IDs are deferred until their ownership and migration requirements are designed for a later phase.

## 5. Validation contract

Reject invalid configuration before it enters a live simulation:

- Every floating-point input must be finite.
- Spawn rate must be non-negative.
- Minimum lifetime must be greater than zero and no greater than maximum lifetime.
- Each component of minimum initial velocity must be no greater than its corresponding maximum.
- Acceleration, colors, and sizes must be finite.
- Color channels are linear RGBA and constrained to the documented normalized range `[0, 1]`.
- Sizes are non-negative world-space units; zero is allowed for a fully collapsed endpoint.
- Per-emitter capacity must be in `1..=65_536`. This is a defensive API bound, not a performance target.
- Burst requests must use checked arithmetic and must not wrap pending spawn counts.

A failed validation must leave the previous valid definition/state unchanged. No NaN or infinity may enter a particle snapshot.

## 6. Deterministic simulation contract

Determinism is defined for the same build, validated definition, initial seed, operation sequence, and supplied time-step sequence. This phase does not promise bit-identical floating-point results across different CPU architectures, compiler versions, or floating-point implementations.

- The caller supplies the simulation delta explicitly. No wall-clock reads or hidden timers are allowed.
- The simulation API accepts finite, positive time steps only. A zero-time no-op may be supported, but negative, NaN, and infinite deltas must return a typed error.
- Runtime integration should advance the VFX system from a fixed-step hook. Until that integration exists, tests call the simulation with an explicit repeatable step sequence.
- Use a small, documented, deterministic integer PRNG owned by each emitter instance. A zero seed must be normalized to a non-zero internal state. Do not use `rand::thread_rng` or global randomness.
- Derive each emitter's initial seed deterministically from the effect seed and its definition index, so adding one emitter does not consume another emitter's random stream.
- Rate spawning uses an explicit fractional spawn accumulator. Burst and rate spawn requests are resolved in a documented order.
- Existing particles are advanced and expired particles are removed in stable order before newly requested particles are admitted. New particles are born at the emitter's current origin and begin their age on the next simulation step; sub-frame spawn-time interpolation is deferred.
- Particle integration uses a documented semi-implicit Euler step: update velocity from constant acceleration, then position from the updated velocity, then age. Particles with age greater than or equal to lifetime are removed.
- Particle normalized age is clamped to `[0, 1]`; current color and size are linearly interpolated between their configured endpoints.
- Particle IDs are monotonically increasing within an emitter instance and never reused. Overflow is reported rather than wrapping.

Capacity policy: when a spawn request exceeds available slots, retain existing live particles and drop the newest excess spawn requests. This keeps memory bounded and makes overflow behavior deterministic. Expose enough counters to test/report requested, spawned, and capacity-dropped particles without adding a logging dependency.

## 7. Lifecycle and API behavior

- Spawning an effect validates its complete definition before allocating a live instance.
- Each emitter starts at the supplied effect origin. The owner may update an emitter origin explicitly; the simulation itself does not read scene transforms.
- A burst request is queued and consumed on the next step. Multiple requests use checked accumulation.
- Stopping/removing an effect removes all its emitters and particles. Clearing the system leaves it empty and does not reset the monotonic effect ID counter.
- Pausing is represented by the caller not advancing the system; no hidden pause clock is needed.
- No automatic scene unload, entity despawn, or application shutdown integration is included yet. Those belong to a later runtime integration slice.
- Snapshot access is immutable and must not permit callers to mutate internal simulation state.

## 8. Explicit non-goals

This phase does not implement:

- GPU buffers, compute shaders, particle billboards, transparent rendering, sorting, depth sampling, soft particles, bloom, or post-processing.
- Scene/ECS components, RON persistence, VFX asset import, registry/cache integration, or editor authoring.
- Trails, beams, projectiles, decals, mesh particles, collision, sub-emitter chains, fluids, volumetric smoke, or destruction physics.
- Audio triggers or audio/VFX synchronization.
- A particle showcase or any claim of physical-GPU visual acceptance.
- Numeric global performance budgets. The per-emitter capacity bound is defensive only; measured budgets belong to later profiling/acceptance.

## 9. Implementation slices

Implement in small, independently testable increments on `main`:

1. **9.3.1 — Crate scaffold and public contracts:** add `zyne-vfx` to the workspace; define public validated configuration/value types and typed errors. No simulation loop yet.
2. **9.3.2 — Effect/emitter ownership and lifecycle:** implement validated effect instances, monotonic IDs, origin updates, burst requests, removal, and clear behavior.
3. **9.3.3 — Deterministic spawning:** implement per-emitter seeded PRNG, rate accumulator, burst ordering, stable IDs, and deterministic capacity handling.
4. **9.3.4 — CPU particle integration and snapshots:** implemented semi-implicit Euler advancement, stable expiration, color/size evolution, and immutable ordered snapshots.
5. **9.3.5 — Regression and acceptance:** complete edge-case tests, API documentation, workspace integration, and CI validation.

Each slice must pass formatting, strict locked Clippy, workspace tests/check, diff check, and CI before the next slice. User-local validation remains required before marking the final slice accepted.

## 10. Acceptance criteria

- [x] `zyne-vfx` is a workspace crate with no graphics/runtime/scene/assets/audio dependency.
- [x] Effect definitions validate atomically and have stable emitter order.
- [x] Effect/emitter/particle ownership and lifecycle are explicit and tested.
- [x] Seeded spawning is reproducible for identical input sequences.
- [x] Rate and burst spawning have documented deterministic ordering.
- [x] Capacity is bounded and overflow drops newest requests deterministically.
- [x] Particle IDs do not wrap or get reused.
- [x] Fixed-step integration, expiration, normalized age, color, and size evolution are tested.
- [x] Invalid configuration/time input is rejected without corrupting prior valid state.
- [x] Snapshots are immutable and stable-ordered.
- [x] No GPU, device, window, filesystem, wall-clock, or audio dependency is required to run tests.
- [x] All five local validation gates and Ubuntu, Windows, and Mesa CI pass.

## 11. Current implementation checkpoint

**9.3.1 — Contracts and crate scaffold:** implemented.  
**9.3.2 — Effect/emitter ownership and lifecycle:** implemented.  
**9.3.3 — Deterministic spawning:** implemented.  
**9.3.4 — CPU integration and snapshots:** ACCEPTED.  
**9.3.5 — Regression and acceptance:** ACCEPTED — 2026-12-26.

The public `VfxSystem::step(delta_seconds)` operation is transactional. It integrates existing particles using semi-implicit Euler (velocity, position, age), removes particles whose age reaches lifetime, then admits burst requests before rate requests. If integration or spawning fails, the original system remains unchanged.

New particles are admitted after integration and begin at age zero. Expired particles release capacity before spawning. `VfxSystem::snapshots()` returns immutable values in effect insertion order, authored emitter order, and particle spawn order. Each snapshot includes identity, position, velocity, age/lifetime, normalized age, interpolated linear RGBA color, and interpolated size.

No renderer, GPU, scene, runtime, assets, or audio integration is introduced. **Phase 9.3 is ACCEPTED.** Next: Phase 9.4 — GPU particle rendering and transparent/depth integration; see [Phase 9.4 design](PHASE-9-4-GPU-PARTICLE-RENDERING-DESIGN.md).

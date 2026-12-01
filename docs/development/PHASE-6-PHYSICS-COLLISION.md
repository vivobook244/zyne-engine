# Phase 6 — Physics & Collision

**Status:** IN PROGRESS — initial architecture audit recorded  
**Audit date:** 2026-12-01  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Roadmap acceptance:** Collision and trigger detection work.

This tracker begins Phase 6 without assigning subphase numbers. The first step is to understand the existing engine boundaries and simulation lifecycle before selecting collision APIs or implementing physics behavior.

## 1. Architecture audit

### Workspace and crate boundaries

The workspace currently contains:
- `zyne-core`
- `zyne-math`
- `zyne-platform`
- `zyne-graphics`
- `zyne-runtime`
- `zyne-scene`
- `zyne-assets`

There is no dedicated physics crate in the workspace manifest. No physics library is declared as a workspace dependency. The inspected math, scene, core, and runtime source files do not expose a dedicated collider, overlap, or trigger API.

### Math and coordinate conventions

- `zyne-math` currently exports `Camera3d` and `Transform3d`.
- `Transform3d` stores translation `[f32; 3]`, normalized quaternion rotation in `[x, y, z, w]` order, and scale `[f32; 3]`.
- Transform matrices are column-major and compose as `T * R * S` for column vectors.
- Transform values are checked for finiteness; the quaternion must be non-degenerate. Scale is not currently constrained to positive values.
- Camera documentation establishes a right-handed view convention and engine camera-forward along local +Z. Collision math must document its own world-space assumptions and remain consistent with these conventions.
- No general-purpose public vector or bounding-volume type is currently exported by `zyne-math`.

### Scene and ECS ownership

- `zyne-scene::Scene` owns a private `bevy_ecs::World`.
- Persistent scene entity IDs map to ECS entity handles; a separate creation-order vector preserves deterministic entity iteration and serialization.
- The current scene entity components include persistent ID, name, local transform, asset references, and material reference. The scene document also stores light data.
- Scene APIs expose local transform read/write operations, but the ECS world and its components remain private.
- The inspected scene model has no parent/child transform hierarchy. Do not assume local transforms are already world transforms.
- Scene serialization is document-based; runtime-only physics state should not be persisted accidentally without an explicit schema decision.

### Runtime simulation lifecycle

- `zyne_core::Engine` defines `on_fixed_update` and `on_fixed_update_with_input` callbacks.
- `zyne-runtime::application::update_runtime` executes fixed updates before variable update and rendering.
- The default fixed timestep is 60 Hz, subject to `EngineConfig`.
- Runtime catch-up is capped at 8 fixed updates per rendered frame; excess accumulated simulation time is dropped with a warning.
- The engine callback currently receives time and input, not a scene or physics-world reference. Scene/physics integration therefore needs an explicit ownership and access design rather than silently coupling core to scene internals.

## 2. Design constraints

1. Keep `zyne-core` independent from gameplay, scene, and renderer implementation details.
2. Keep collision math renderer-neutral and deterministic.
3. Make world-space versus local-space semantics explicit.
4. Preserve stable scene entity identity and deterministic pair/event ordering.
5. Validate non-finite and degenerate geometry at API boundaries.
6. Keep simulation work on the fixed-update path; do not couple collision detection to rendering frequency.
7. Separate collision contacts from trigger overlap semantics, even if the first implementation shares geometric tests.
8. Do not persist transient contact caches or runtime event queues in scene documents by default.
9. Do not add an external physics dependency or a rigid-body solver before the minimal collision requirements are proven.

## 3. Candidate first vertical slice — not yet committed as API

A deliberately small first slice to evaluate:
- A validated axis-aligned bounding box primitive in `zyne-math`.
- Deterministic overlap/intersection queries with explicit boundary semantics (touching edges must have a documented result).
- A scene-level static collider representation attached to persistent scene entities.
- Fixed-tick overlap-pair detection with stable pair ordering.
- Trigger classification and enter/stay/exit transition tests, if the ownership model supports them cleanly.

This is a candidate, not an approved API contract. The design step must first resolve rotated/scaled transforms, collider local bounds, ownership, event delivery, and whether scene runtime should own the collision pass or a dedicated `zyne-physics` crate should.

## 4. Explicit non-goals for the first slice

- Rigid-body integration and force accumulation.
- Impulse solver, friction, restitution, joints, or constraints.
- Continuous collision detection.
- Complex convex/concave mesh collision.
- Character controller or gameplay movement.
- GPU collision or renderer coupling.
- Scene transform hierarchy.

These may be considered later only if required by the roadmap and supported by a separate design decision.

## 5. Next task

Complete a focused design decision for the first collision/trigger vertical slice:
1. Choose the home for collision primitives and runtime detection (`zyne-math`, `zyne-scene`, and/or a new `zyne-physics` crate).
2. Define collider local-space bounds and their conversion to world-space bounds, including rotation, non-uniform scale, and negative scale.
3. Define deterministic pair identity and enter/stay/exit event semantics.
4. Define scene/runtime ownership and how fixed updates access the physics state without violating crate boundaries.
5. Write focused acceptance tests before implementing the vertical slice.

Do not assign subphase numbers until this design is reviewed and accepted.

# Phase 6 — Physics & Collision

**Status:** COMPLETED — 2026-12-02; collision/trigger roadmap acceptance and user-side showcase validation passed  
**Audit date:** 2026-12-01  
**Runtime integration update:** 2026-12-02  
**Kinematic movement update:** 2026-12-02  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Roadmap acceptance:** Collision and trigger detection work.

This tracker records Phase 6 without assigning subphase numbers. The initial collision slice, runtime integration, backward-compatible collision filtering, deterministic X-axis sweep-and-prune, and a bounded kinematic movement-resolution query are implemented and CI validated. The user confirmed all six local acceptance checks and the interactive showcase review passed on Kali. The supplied runtime log records solid-contact and trigger Enter/Exit transitions, normal application shutdown, and successful window resize handling. The showcase's arrow-key controls use camera-relative horizontal movement. The hardening design and evidence are recorded in [Collision Hardening Audit](PHASE-6-COLLISION-HARDENING-AUDIT.md).

## 1. Initial architecture audit (historical baseline)

> The observations in this section describe the repository before the Phase 6 implementation began. They are historical baseline findings, not a description of the current workspace; the implementation checkpoints below record the changes that followed.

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

## 3. Implemented collision and trigger slice

The initial implementation now provides:
- A validated axis-aligned bounding box primitive in `zyne-math`, including world-bound conversion for rotation, non-uniform scale, and negative scale.
- Deterministic overlap/intersection queries; touching AABB boundaries count as overlap.
- Scene-level `Solid` and `Trigger` collider definitions attached to persistent scene entities and serialized with scene documents.
- A dedicated `zyne-physics` crate with stable pair ordering and `Enter`, `Stay`, and `Exit` transitions.
- Trigger classification and regression tests for pair transitions, removed entities, deterministic ordering, and failed-step state preservation.
- A stateless kinematic movement query that sweeps one world axis at a time against compatible solid AABBs, blocks movement before contact, and permits wall sliding while ignoring triggers.

The first slice is implemented. The dedicated physics crate owns transient overlap state; scene owns persistent collider definitions; math owns validated AABB geometry.

## 4. Explicit non-goals for the first slice

- Rigid-body integration and force accumulation.
- Impulse solver, friction, restitution, joints, or constraints.
- General-purpose continuous collision detection for dynamic bodies beyond the bounded kinematic axis sweep.
- Complex convex/concave mesh collision.
- Full character controller, dynamic-body gameplay movement, and gravity integration.
- GPU collision or renderer coupling.
- Scene transform hierarchy.

These may be considered later only if required by the roadmap and supported by a separate design decision.

## 5. Runtime integration contract

The runtime integration is implemented in `zyne-runtime`. CI #776 passed on Ubuntu and Windows for baseline commit `55287870ec87c683cf8b8408d3030be9910730cd`; the user also completed the local validation gate on Kali:
- `ScenePhysicsEngine` extends `SceneEngine` without adding scene or physics dependencies to `zyne-core`.
- The game engine retains ownership of its `Scene` and exposes mutable access through `scene_mut()`.
- `Application::run_scene_with_physics` owns a transient `PhysicsWorld` for the application run.
- Every fixed tick calls `on_fixed_update_with_scene`, evaluates `PhysicsWorld::step` against the updated scene, then delivers the current transition slice through `on_physics_events`.
- Physics runs before variable update and rendering, so collision frequency is tied to the fixed timestep rather than rendered FPS.
- Event-handler scene mutations are observed by the following physics tick.
- Existing `Engine` and `SceneEngine` entry points retain their existing behavior.
- The first runtime entry point uses the standard scene mesh renderer; combining physics with material/texture-specific render entry points remains a follow-up API decision.

The runtime regression test verifies that the fixed-update hook runs after each fixed callback and remains bounded by the existing eight-step catch-up limit.

Local validation on Kali at baseline commit `5528787` passed: `cargo fmt --check`, strict workspace Clippy, `cargo test --workspace` (261 passed, 0 failed, 2 ignored), `cargo check --workspace`, and `git diff --check`. The two ignored tests are headless GPU regressions previously run successfully by the user as explicit tests. The user confirmed the working tree was clean and `main` matched `origin/main` before this documentation update.

## 6. Collision hardening audit

The follow-up audit is recorded in [Phase 6 — Collision Hardening Audit](PHASE-6-COLLISION-HARDENING-AUDIT.md) (audit document commit `4e04a85606f848dd9b7cbbea8b3591827a1d31b2`). It confirms that the current detector compares every collider pair and that colliders have no layer/mask filtering.

Approved design direction:
- Add backward-compatible persistent collision membership layers and masks to `Collider3d`.
- Preserve current all-interacting behavior for existing constructors and old scene documents.
- Apply symmetric mask checks before the full 3D AABB overlap test.
- Replace all-pairs candidate generation with deterministic X-axis sweep-and-prune, retaining UUID tie-breaking and inclusive touching semantics.
- Keep the existing pair map, event transitions, runtime integration, and error-state guarantees.
- Verify broad-phase parity against a brute-force reference and demonstrate reduced narrow-phase checks in a sparse-scene regression.

The design does not authorize rigid-body dynamics, CCD, mesh collision, or external physics dependencies.

## 7. Validation checkpoint — 2026-12-02

- Baseline: commit `55287870ec87c683cf8b8408d3030be9910730cd`.
- CI #776: SUCCESS on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46788883521)).
- Local Kali validation: formatting, strict Clippy, workspace tests (261 passed, 0 failed, 2 ignored), workspace check, and diff check all passed.
- Working tree was confirmed clean and `main` matched `origin/main` before this documentation checkpoint.
- Collision filtering is implemented at commit `e2e14c7` and CI #788 passed on Ubuntu and Windows.
- Deterministic sweep-and-prune is implemented at `142537a` and CI #794 passed on Ubuntu and Windows. User-reported Kali validation also passed all local gates.

## 8. Collision filtering implementation checkpoint — 2026-12-02

- Implementation commit: `e2e14c7b313b934951b22fde9ce957ba91be9b3f`.
- CI #788: SUCCESS on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46798691186)).
- CI workspace tests: 266 passed, 0 failed, 2 ignored; formatting, strict Clippy, workspace check, and headless smoke also passed.
- `CollisionFilter` persists on `Collider3d`, with backward-compatible defaults and serde support for legacy RON.
- Physics applies symmetric layer/mask eligibility; active pairs emit `Exit` when filtering becomes incompatible and `Enter` when compatibility returns.
- Regression coverage includes legacy deserialization, explicit filter round-trip, default behavior, symmetric/multi-bit filtering, zero layer/mask, and transitions.
- Sweep-and-prune implementation commit: `142537a702870d6c8ebe106351c84742a8311289`.
- CI #794: SUCCESS on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46806358505)).
- User-reported Kali validation: formatting, strict locked Clippy, workspace tests (272 passed, 0 failed, 2 ignored), workspace check, and diff check all passed.
- Broad-phase candidate generation uses deterministic X-axis sweep-and-prune with UUID tie-breaking, symmetric collision filtering, and inclusive X-interval comparisons before full 3D AABB intersection.
- Regression tests establish parity with brute force, stable behavior across creation orders, inclusive face/edge/corner touching, and reduced narrow-phase checks for a sparse scene.
- Existing overlap transitions, removal/despawn exits, and failed-step guarantees remain covered by the workspace test suite.
- Worst-case complexity remains quadratic when many intervals overlap along X; no stronger complexity guarantee is claimed.

The collision-hardening design acceptance is now satisfied. Continue Phase 6 only with the next separately scoped roadmap task; do not assign Phase 6 subphase numbers without an explicit decision.


## 9. Kinematic solid-movement resolution checkpoint — 2026-12-02

- Implementation is on `main`; final implementation/test correction commit: `80fceddc1885146735779daccf48a7cf0c8680ad`.
- CI #817: SUCCESS on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46815010705)).
- CI validation passed formatting, strict Clippy, workspace tests, workspace check, and the headless lifecycle smoke example on both platforms. Ubuntu workspace tests reported 277 passed, 0 failed, and 2 ignored.
- `PhysicsWorld::resolve_kinematic_motion(scene, entity_id, desired_displacement)` returns a resolved displacement without mutating the scene. The caller applies that displacement to the entity transform.
- Resolution sweeps X, then Y, then Z against other compatible `Solid` collider world AABBs. It stops before a solid boundary and permits movement along the remaining axes, supporting basic wall sliding.
- `Trigger` colliders do not block movement. Mutual collision layer/mask compatibility is respected.
- The query treats other solid colliders as stationary, and rotated collider geometry is represented by its enclosing world-space AABB.
- The interactive `physics_collision_showcase` includes a solid ground collider and a solid target. Arrow keys move relative to the camera's horizontal facing (including after orbit rotation); Space and left Shift move vertically so the floor can be tested. Diagonal input is normalized with the combined movement vector. Trigger overlap remains non-blocking.
- Regression coverage includes wall blocking, wall sliding, floor blocking, trigger pass-through, incompatible-filter pass-through, missing collider, and non-finite displacement.
- This is kinematic movement resolution, not a rigid-body solver: no mass, velocity integration, gravity, impulses, restitution, friction, or general-purpose dynamic-body response is implemented.
- CI #826: SUCCESS on the final tested `main` head `12c2c55f8c7cfd708c61102b0b0c428b9b8b53c8` ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46824078132)).
- User confirmed all six local acceptance checks passed. The runtime log supplied on 2026-12-02 shows normal startup and shutdown, solid collision `Enter`/`Exit`, trigger overlap `Enter`/`Exit`, and resize from 1280×720 to 1916×1000. User also confirmed the visual movement/collision checks passed; no exact local test count or screenshot is archived.

## 10. Phase 6 final acceptance — 2026-12-02

The roadmap acceptance criterion is **collision and trigger detection work**. It is satisfied by the automated regression suite, CI #826 on Ubuntu and Windows, and the user's local validation and showcase confirmation. Phase 6 is **COMPLETED** as scoped.

The completed scope includes validated AABB geometry, persistent solid/trigger colliders, deterministic overlap transitions, fixed-tick runtime integration, collision layer/mask filtering, deterministic X-axis sweep-and-prune, and bounded kinematic solid movement with wall blocking/sliding and trigger pass-through. Camera-relative horizontal showcase movement and vertical floor testing were also user-validated.

The completion does not claim a general-purpose physics engine. Rigid-body dynamics, forces, gravity/velocity integration, impulse solving, friction/restitution, joints, complex mesh collision, general dynamic-body CCD, and a full character controller remain explicitly deferred. They may be designed as separate future work if required.

**Next:** proceed to Phase 7 — Character & Animation, following its own architecture and acceptance review.

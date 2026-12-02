# Phase 6 — Collision Filtering & Broad-Phase Audit

**Audit date:** 2026-12-02  
**Baseline commit:** `55287870ec87c683cf8b8408d3030be9910730cd`  
**Branch:** `main`  
**Repository:** `vivobook244/zyne-engine`  
**Status:** IMPLEMENTED AND VALIDATED — collision filtering and deterministic sweep-and-prune; Phase 6 hardening slice accepted.

This document records the collision-hardening design and its validated implementation following the initial AABB collision/trigger implementation. The implementation preserves the existing event/state contract while adding persistent filtering and deterministic broad-phase candidate generation.

## 1. Verified baseline

- CI #776 succeeded on `ubuntu-latest` and `windows-latest` for baseline commit `5528787`.
- User-reported Kali validation passed:
  - `cargo fmt --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`: 261 passed, 0 failed, 2 ignored.
  - `cargo check --workspace`
  - `git diff --check`
- The two ignored workspace tests are explicit headless GPU regressions; the user had separately run both successfully on Kali.
- The working tree was confirmed clean and `main` matched `origin/main` before this documentation checkpoint.

## 2. Current implementation findings

### Collider data

- `zyne-scene::Collider3d` stores a validated local `Aabb3` and `ColliderKind` (`Solid` or `Trigger`).
- Collider definitions are persisted through scene documents and reconstructed into the ECS world.
- There is no collision category, layer, or mask field today.
- The existing constructor is `Collider3d::new(local_bounds, kind)`; preserve its default behavior when adding filtering so existing code and scenes continue to interact as before.

### Pair detection

- `zyne-physics::PhysicsWorld::step` transforms each scene collider into a world-space AABB.
- It then uses nested index loops to test every unordered pair with `Aabb3::intersects`.
- This performs up to `n * (n - 1) / 2` AABB tests per step: quadratic work as collider count grows.
- Current pair state is stored in a `BTreeMap<ColliderPair, OverlapKind>`; events are sorted by stable persistent entity-pair identity.
- `Enter`, `Stay`, and `Exit` transitions already handle separation, collider removal, and despawn.
- A failed bounds transform preserves the previous active-pair state and event list.

### Runtime boundary

- `Application::run_scene_with_physics` owns the transient `PhysicsWorld`.
- Each fixed tick invokes gameplay fixed update, runs physics against the mutated scene, then delivers overlap events.
- Collision filtering and broad-phase work can remain inside `zyne-physics`; no runtime or `zyne-core` API change is required for this slice.

## 3. Design proposal

### 3.1 Collision layers and masks

Store a compact filter on each persistent `Collider3d`:

- `layers: u32` — membership bitset; a collider may belong to one or more layers.
- `mask: u32` — membership bits this collider accepts.
- A pair is eligible only when both directions agree:

```text
(a.layers & b.mask) != 0
&&
(b.layers & a.mask) != 0
```

Recommended defaults:

- `layers = 0b0001`
- `mask = u32::MAX`

This preserves today's all-colliders-interact behavior for existing callers and old serialized collider documents. A zero layer or zero mask disables pair interaction. The filter is persistent scene data; active pairs and events remain transient physics state.

API direction:

- Keep `Collider3d::new(local_bounds, kind)` and make it use the compatibility default.
- Add a small public `CollisionFilter` value type with a `Default` implementation and read accessors.
- Add a constructor or builder path to create a collider with an explicit filter.
- Add serde defaults for the new fields so older RON scene documents continue to load.
- Changing a filter so an existing pair is no longer eligible must produce the existing `Exit` transition on the next successful physics step.

### 3.2 Sweep-and-prune broad phase

Replace the all-pairs candidate loop with a deterministic one-axis sweep:

1. Transform collider bounds to world AABBs as today.
2. Sort entries by world-space minimum X, then persistent entity UUID as a stable tie-breaker.
3. For each sorted entry, inspect later entries only while their minimum X is less than or equal to the current maximum X. The strict break condition must preserve inclusive touching-boundary semantics.
4. Apply the symmetric collision-filter test.
5. Run the existing full 3D `Aabb3::intersects` test on eligible candidates.
6. Insert confirmed overlaps into the existing ordered pair map; retain the existing transition generation and stable event ordering.

This gives sorting plus work proportional to X-axis interval candidates in typical sparse scenes. Worst-case complexity remains quadratic when many intervals overlap on the sweep axis; do not claim a guaranteed sub-quadratic bound. A more advanced spatial structure or adaptive sweep-axis selection should be considered only after measurements justify it.

No new external dependency is required. The first version should favor simple deterministic behavior over premature data-structure complexity.

## 4. Required regression coverage

### Filtering

- Default filter preserves current all-to-all collision behavior.
- Compatible and incompatible layer/mask pairs.
- Symmetric filtering: one side rejecting the other prevents the pair.
- Multi-bit membership and masks.
- Zero layer and zero mask disable interactions.
- Filter changes while overlapping emit `Exit`; re-enabling interaction emits `Enter`.
- Old serialized collider documents without filter fields still deserialize to compatibility defaults.
- Scene RON round-trip preserves explicit filter values.

### Broad phase

- Results match a simple brute-force reference implementation across deterministic generated scenes.
- Empty, one-collider, and no-overlap scenes.
- Touching faces, edges, and corners retain inclusive overlap behavior.
- Equal minimum-X values use stable entity-ID tie-breaking.
- Results remain deterministic regardless of entity creation order.
- Sparse-scene regression demonstrates fewer narrow-phase AABB tests than the brute-force pair count.
- Existing `Enter` / `Stay` / `Exit`, despawn, and failed-step state-preservation tests remain green.

## 5. Implementation sequence

1. Implement persistent collision filtering in `zyne-scene` and apply it in `zyne-physics`; preserve backward compatibility.
2. Implement deterministic sweep-and-prune candidate generation in `zyne-physics`.
3. Add parity, determinism, touching-boundary, transition, and sparse-scene regression tests.
4. Update this tracker, `PHASE-CHECKPOINTS.md`, and `ROADMAP.md` at each meaningful checkpoint.
5. Run strict local gates and require green CI on Ubuntu and Windows before proceeding.

Keep each implementation checkpoint small enough to diagnose independently. Do not introduce numbered Phase 6 subphases until the acceptance boundaries are agreed.

## 6. Explicit non-goals

- Rigid-body dynamics, forces, gravity, impulses, friction, or restitution.
- Continuous collision detection.
- Convex/concave mesh collision.
- Character controllers.
- GPU collision.
- Scene hierarchy or transform propagation.
- Spatial hashing, BVH, octree, or external physics dependencies.
- Runtime API redesign or physics/material/texture renderer combinations.

## 7. Acceptance boundary

This hardening slice is accepted when collision filtering is backward-compatible and covered by persistence/transition tests; sweep-and-prune produces the same overlap results as the brute-force reference; deterministic ordering and existing event semantics remain intact; and the full local/CI gates pass.


## 8. Implementation checkpoint — Collision Filtering (2026-12-02)

**Implementation commit:** `e2e14c7b313b934951b22fde9ce957ba91be9b3f`  
**CI:** #788 — SUCCESS on `ubuntu-latest` and `windows-latest` ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46798691186)).

Implemented:
- Public `CollisionFilter` with `layers: u32`, `mask: u32`, accessors, mutual-compatibility evaluation, and defaults `layers = 0b0001`, `mask = u32::MAX`.
- `Collider3d::new(local_bounds, kind)` retains its original signature and compatibility behavior; `Collider3d::with_filter(...)` adds explicit filter configuration.
- Collider filter is persistent scene data and has a serde default, so legacy collider RON without the field remains loadable.
- `zyne-physics` rejects a pair unless both filters accept one another. A filter change that invalidates an active pair naturally emits the existing `Exit`; restoring compatibility emits `Enter`.
- Regression tests cover default behavior, legacy RON compatibility, explicit filter persistence, mutual rejection, multi-bit masks, zero layer/mask, and filter-driven transitions.

CI #788 passed formatting, strict Clippy, workspace tests, workspace check, and headless smoke on both platforms. Ubuntu workspace tests reported 266 passed, 0 failed, and 2 ignored. The two ignored tests remain the existing headless GPU regressions; no new ignored tests were added.

**Sweep-and-prune implementation checkpoint — 2026-12-02**

- Implementation/fix commits: `16524e2`, `8d886bd`, `1dd59f4`, `a7dc526`, and final strict-Clippy fix `142537a702870d6c8ebe106351c84742a8311289`.
- CI #794: SUCCESS on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/46806358505)).
- User-reported Kali validation at `142537a`: `cargo fmt --check`, strict locked Clippy, locked workspace tests (272 passed, 0 failed, 2 ignored), locked workspace check, and `git diff --check` all passed.
- `zyne-physics` now sorts world colliders by minimum X and persistent UUID, scans only subsequent intervals whose minimum X is within the current maximum X, applies symmetric filters, then performs the full 3D AABB test.
- The existing ordered pair map, stable event sorting, inclusive touching behavior, `Enter` / `Stay` / `Exit`, despawn/removal handling, and failed-step state preservation remain in place.
- Regression coverage includes deterministic brute-force parity over generated scenes, empty/singleton/separated scenes, face/edge/corner touching, equal-min-X UUID tie-breaking, creation-order independence, and reduced narrow-phase checks in a sparse scene.
- No new dependency was added. Complexity remains worst-case quadratic when many X intervals overlap; this is a broad-phase optimization for typical sparse scenes, not a guaranteed sub-quadratic algorithm.

The collision-hardening acceptance criteria in this audit are implemented and validated. The wider Phase 6 roadmap remains in progress; rigid-body dynamics, CCD, mesh collision, and other explicit non-goals remain deferred.

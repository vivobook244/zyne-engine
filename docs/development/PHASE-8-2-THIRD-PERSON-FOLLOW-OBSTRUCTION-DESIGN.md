# Phase 8.2 — Third-Person Follow & Obstruction Design

**Date:** 2026-12-14  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Source baseline:** `6a005c5560d4344bf2b12d4f334a268717fa3be1`  
**Implementation head:** `ca1b8aac4851168f3034077075184749cb35dafd`  
**Status:** ACCEPTED — CI, USER-LOCAL VALIDATION, AND PHYSICAL-GPU REVIEW PASSED (2026-12-16).

## Implementation checkpoint (2026-12-14)

- Stateless swept-AABB query implemented in `zyne-physics` with deterministic nearest-hit selection, solid/filter semantics, ignored-entity support, and focused regression tests. See `crates/zyne-physics/src/sweep.rs`.
- Third-person follow smoothing implemented in `ThirdPersonCameraController` through separate `ThirdPersonFollowOptions`, `update_input`, `update_follow`, and `camera_at_follow_target` APIs. Existing `ThirdPersonCameraConfig` fields and legacy `update(input, target)` behavior remain intact.
- Follow smoothing uses exponential delta-time convergence, preserves state on invalid inputs, and has tests for monotonic convergence, frame-partition equivalence, zero/large delta, invalid input, and input-only update.
- The controllable-character showcase now processes orbit/zoom input in the pre-fixed callback and advances follow smoothing in the variable update.
- Camera obstruction integration is now implemented through `ThirdPersonObstructionOptions` and `update_follow_with_obstruction`: the controller sweeps a configurable AABB from look-at to requested boom, ignores the followed entity, and uses the existing solid/filter semantics.
- Obstruction hits pull the resolved camera distance inward immediately with a safety margin. When the obstacle moves farther away or clears, distance recovery is exponentially damped across frames; the requested zoom distance remains separate and is not overwritten.
- Invalid options, sweep failures, and obstructions inside the configured minimum distance return typed errors before follow/obstruction state is committed. The legacy `ThirdPersonCameraConfig` field layout and existing controller APIs remain unchanged.
- Regression coverage now includes immediate pull-in, multi-frame smooth recovery, followed-entity and trigger exclusion, zoom preservation, invalid options, and transactional failure for an obstruction too close.
- The controllable-character showcase now uses the scene-aware obstruction update. CI, user-local validation, and physical-GPU acceptance are still pending; no acceptance is claimed.

## 1. Confirmed source baseline

- `ThirdPersonCameraController` currently computes camera position directly from the supplied target, yaw, pitch, and distance. It has no stored follow target, temporal damping, or obstruction response.
- `ThirdPersonCameraConfig` is a public struct. Adding required public fields would break callers that construct it exhaustively; 8.2 should preserve its current field layout and add optional behavior through a separate configuration/builder API.
- `PhysicsWorld` currently exposes stateful overlap stepping and a stateless-in-practice kinematic AABB movement query. It has no ray/shape cast.
- `Scene::collider_snapshots` provides collider, transform, persistent entity ID, and deterministic scene creation order. Collider world bounds are transformed AABBs.
- `ColliderKind::Solid` and `CollisionFilter::is_compatible_with` already provide the intended solid-only and layer/mask filtering semantics.
- `Engine::on_pre_fixed_update_with_input` runs once before zero or more fixed updates and has no delta-time parameter. The controllable-character example currently samples camera input there; fixed movement consumes the resulting camera-relative basis. `on_update_with_input` has frame delta time, and `Engine::camera` later consumes the current camera value.
- `SceneEngine::scene()` is available to the game implementation. The camera callback can query scene geometry without exposing renderer or ECS internals.

## 2. Design decisions

### 2.1 Preserve camera input ordering and existing APIs

Keep the existing `update(input, target)` and `camera(target)` behavior source-compatible.

Add an additive input-only update for the pre-fixed callback. It applies right-drag look and scroll zoom using the existing cursor/input semantics and validates the resulting camera against the controller's current follow target. It must not require frame delta time, so camera yaw remains synchronized before fixed simulation reads `movement_forward()` / `movement_right()`.

Add a separate frame-delta follow/obstruction update for `on_update_with_input`. This is where temporal target damping and obstruction correction run. The camera callback then returns the already-updated camera state with the current viewport aspect ratio. No new engine lifecycle callback or fixed-update ordering change is needed.

### 2.2 Deterministic follow smoothing

- Store the current smoothed world-space follow target in the controller.
- Use exponential damping with response rate `k`: `alpha = 1 - exp(-k * delta_seconds)`, then `current += (target - current) * alpha`.
- The update is monotonic and does not overshoot for finite non-negative delta time. Zero delta leaves state unchanged; large delta converges without unstable integration.
- Reject negative or non-finite delta time and non-finite target values transactionally.
- Keep target offset applied to the smoothed target when building the look-at point.
- Put new follow-response settings in a separate validated options type or builder method; do not add fields to the existing public `ThirdPersonCameraConfig`.

### 2.3 Minimal physics query: swept AABB

Add a stateless swept-AABB query to `zyne-physics`:

- Query inputs: world-space starting center, non-negative half extents, finite displacement, collision filter, and optional ignored entity ID.
- Transform scene collider bounds to world AABBs using the existing `Aabb3::transformed` path.
- Consider only `Solid` colliders, skip the ignored followed-character entity, and require mutual collision-filter compatibility. Triggers never obstruct the camera.
- Expand each obstacle AABB by the query half extents (Minkowski expansion), then perform a segment-vs-expanded-AABB slab test for the moving query center.
- Return the nearest hit fraction in `[0, 1]`, hit entity ID, center position at impact, and a deterministic contact normal. Equal-fraction hits are resolved by persistent entity UUID order, not incidental iteration order.
- Invalid finite/extent inputs and collider-transform overflow return explicit errors. No scene or physics state is mutated.
- Document that this is a conservative axis-aligned camera-volume approximation, not mesh collision or an exact spherical/frustum cast.

This is the smallest useful shape query for camera clearance and is reusable by later gameplay queries. It is not implemented by reusing overlap events or the kinematic character movement solver.

### 2.4 Camera obstruction and recovery

- Compute the desired camera boom endpoint from the smoothed look-at point, yaw, pitch, and user-requested zoom distance.
- Sweep a small configurable camera AABB from the look-at point to that endpoint, ignoring the followed character.
- When a solid is hit, shorten the resolved camera distance immediately to the hit distance minus a configurable safety margin. This prevents the camera from lagging through a wall when approaching it.
- When the path becomes clear, recover toward the user-requested distance using exponential damping. This avoids a sudden zoom-out when retreating from walls.
- Keep requested zoom distance separate from collision-resolved distance so obstruction never overwrites the user's zoom setting.
- Preserve the look-at target and validate the final `Camera3d` before committing controller state. If there is no valid camera placement between the target and the obstruction safety boundary, return a typed error and leave controller state unchanged rather than silently placing the camera inside geometry.
- Add new collision half-extents, safety margin, and recovery response through a separate validated obstruction-options type/builder; preserve existing public config fields.

## 3. Required regression tests

### Physics swept-AABB query

- No-hit path and zero displacement.
- Direct wall hit with expected fraction, center position, and normal.
- Thin wall and large displacement (no tunnelling).
- Query volume expansion prevents near-corner clipping.
- Trigger ignored; solid considered.
- Ignored followed-character entity is skipped.
- Incompatible collision filters are skipped; compatible filters hit.
- Nearest hit wins; equal-fraction tie uses stable UUID order.
- Starting overlap and boundary movement behavior is explicit and deterministic.
- Negative/non-finite half extents, non-finite origin/displacement, and transformed-bound overflow fail without mutation.

### Third-person follow and obstruction

- Stationary target remains stable.
- Moving target converges monotonically; zero delta does not move; large delta converges without overshoot.
- Equivalent elapsed time with different frame partitions yields equivalent convergence within tolerance for a stationary destination.
- Invalid target/delta leaves controller state unchanged.
- Camera pulls inward immediately before a wall and does not cross the safe boundary.
- Camera recovers smoothly after the wall is cleared.
- Corners and near-side obstacles use the camera volume, not only a center ray.
- No-hit path preserves requested zoom distance.
- Target collider is ignored; triggers do not obstruct.
- Obstruction too close to produce a valid camera returns an explicit error without committing partial state.
- Existing direct-follow, orbit input, zoom, movement-basis, aspect-ratio, and Phase 7 callback-order tests remain green.

## 4. Showcase acceptance

Update the controllable-character showcase to exercise:
1. Walking toward and parallel to a solid wall.
2. Running toward a wall at a shallow angle.
3. Moving around an outside corner and an inside corner.
4. Moving away from a wall and observing smooth camera-distance recovery.
5. Zooming while obstructed and confirming the requested zoom is retained.
6. Resize, focus loss, and normal movement/camera-relative controls.

Run the showcase on the user's physical GPU. Verify no camera clipping through solid walls, no oscillation/jitter at corners, no abrupt recovery zoom, and no loss of camera-relative movement behavior.

## 5. Explicit limits

- No mesh/triangle collision, rigid-body solver, general frustum collision, camera editor, or camera registry.
- Swept-AABB is intentionally conservative; rotated obstacles continue to use their enclosing world AABBs.
- The query is stateless and does not replace fixed-step overlap detection.
- 8.2 does not introduce aim/shoulder modes; those remain 8.3.
- The swept-AABB query, follow smoothing, and scene-aware obstruction/recovery path are implemented in code. Full 8.2 runtime acceptance remains pending CI, user-local validation, and physical-GPU review.

## 6. Next implementation order

1. Run CI for the complete swept-AABB, follow, and obstruction implementation; fix any red checks before further scope.
2. Require the user's full local validation suite on the CI-green head.
3. Run the controllable-character showcase on the physical GPU and review wall/obstacle approach, corner movement, smooth recovery, zoom while obstructed, resize, and focus loss.
4. Record visual acceptance before closing 8.2; then proceed to 8.3.


## Final acceptance — 2026-12-16

- Final code head: `ff2e6092f11d4a986795a16a48b18a4d25c39580`.
- CI #1398 succeeded on Ubuntu, Windows, and Mesa lavapipe GPU pixel regressions: https://github.com/vivobook244/zyne-engine/actions/runs/49508673760.
- User-confirmed local validation passed: `cargo fmt --all -- --check`, strict locked workspace Clippy, locked workspace tests (474 passed, 0 failed, 2 ignored), locked workspace check, and `git diff --check`.
- User-confirmed physical-GPU review passed all six checks: orbit camera facing the character, approach obstacle, alternate orbit avoiding clipping, retreat, smooth recovery to normal orbit, and zoom while avoiding the obstacle.
- **Phase 8.2 is ACCEPTED.** No claim is made about untested obstacle geometry beyond the user's reported checklist.
- Next: Phase 8.3 Camera Modes & Aim; see [8.3 design](PHASE-8-3-CAMERA-MODES-AIM.md).

# Phase 8.4 — Gameplay Interaction Contract

**Date:** 2026-12-23  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Status:** DESIGN RECORDED — IMPLEMENTATION NOT STARTED.

## Goal

Add a small renderer-neutral foundation for selecting and dispatching an interaction with a scene entity. The contract must be reusable by game code and must not depend on renderer, window, input-device, UI, or showcase types.

This phase begins with **proximity interaction**. It does not promise line-of-sight or screen-center picking.

## Current source contracts reused

- `SceneEntityId` is a persistent identity for a scene entity.
- `Scene::contains_entity` checks whether an entity is currently live.
- `Scene::entity_world_transform` provides the composed world transform; its translation column supplies the world-space target position.
- `Scene::entity_ids` provides stable scene creation order, but selection must not depend on creation order.
- `Scene::despawn_entity` removes an entity and its descendants.
- `ScenePhysicsEngine::on_physics_events` receives overlap transitions after a physics step. These events can support game-owned candidate tracking, but do not themselves define eligibility or action dispatch.
- `PhysicsWorld` currently exposes overlap transitions, kinematic movement, and swept-AABB queries. It does not expose raycast/line-of-sight queries.

## Minimal contract

### 1. Candidate ownership and eligibility

Game code owns the set of entities that are interactable. It supplies candidate identities and their current availability to the selection operation. The runtime must not infer interactability merely because an entity has a collider or trigger.

A candidate is eligible only when:
- its availability flag is true;
- its `SceneEntityId` still resolves to a live entity in the supplied scene; and
- its world position can be resolved safely.

Missing/despawned candidates are ignored, not selected. The caller is responsible for refreshing availability and candidate membership as gameplay state changes.

### 2. Query and selection

The query contains a finite world-space origin and a finite, non-negative maximum interaction distance.

Selection is proximity-based:
- calculate world-space Euclidean distance from the query origin to each eligible candidate's world position;
- exclude candidates beyond the inclusive maximum distance;
- select the nearest candidate;
- when distances compare equal, break ties by persistent entity UUID order, never hash-map iteration or scene creation order;
- return no target when there are no eligible in-range candidates.

Invalid query values must return a typed error and must not mutate scene or candidate state.

### 3. Dispatch boundary

Target selection and action execution are separate operations. The runtime identifies a target; game code decides what interacting with that target means and owns the resulting gameplay mutations.

The dispatch contract must receive a persistent `SceneEntityId`, revalidate that the entity is still live immediately before execution, and report a missing/despawned target rather than dispatching against stale identity. It must not prescribe inventory, dialogue, quests, UI prompts, input bindings, or animation behavior.

### 4. Determinism and lifecycle

- Selection results are independent of candidate input order.
- Equal-distance selection uses UUID ordering.
- A candidate despawned before selection is ignored.
- A selected target despawned before dispatch is rejected.
- Reusing an identity is not assumed; entity IDs are persistent UUID-backed values.

## Regression matrix

Required tests before implementation acceptance:

1. Empty candidate set returns no target.
2. No eligible candidate returns no target.
3. One available in-range candidate is selected.
4. Multiple candidates select the nearest.
5. Equal-distance candidates use UUID tie-breaking.
6. Candidate ordering does not change the result.
7. Candidate beyond maximum distance is excluded; exact boundary is included.
8. Unavailable candidate is excluded even when nearest.
9. Despawned candidate is ignored during selection.
10. Missing target is rejected at dispatch time.
11. Non-finite origin and invalid distance return typed errors.
12. Selection and failed dispatch do not mutate scene state.

## Explicit non-goals

- Raycast, line-of-sight, screen-center picking, shape casts, or physics-query expansion.
- Inventory, dialogue, quests, abilities, pickups, UI prompts, or input mapping.
- A global interactable registry, event bus, plugin system, or generic gameplay framework.
- Automatic candidate discovery from every collider or trigger.
- Renderer, window, or platform dependencies.

If later gameplay requires visibility/occlusion-based picking, that must be proposed as a separate capability with its own physics-query design and regression cases.

## Implementation sequence

1. Implement the validated query, candidate snapshot, deterministic selection result, and typed errors in a focused runtime module.
2. Add unit tests for the complete selection matrix, including stale entity and invalid-input behavior.
3. Define a minimal dispatch helper/boundary that revalidates entity liveness immediately before game-owned action execution.
4. Export only the required public types/functions from `zyne-runtime`.
5. Add an integration test proving the contract works with a real `Scene`.
6. Run CI; then require user-local formatting, strict Clippy, workspace tests/check, and diff check.
7. Add a small showcase interaction only after the reusable contract and tests are accepted.

## Acceptance gates

- Deterministic selection and typed invalid-input behavior are covered by tests.
- Despawn between selection and dispatch cannot invoke a stale target.
- Runtime API remains renderer/input/UI agnostic.
- CI is green on Ubuntu, Windows, and Mesa lavapipe.
- User-local validation is reported by the user; do not infer it from CI.
- Physical-GPU visual acceptance is required only if a visible showcase interaction is added.

**Next:** implement step 1 and the selection regression tests. Phase 8.4 remains in progress; Phase 8.5 integrated regression/acceptance remains planned.

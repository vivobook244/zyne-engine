# Phase 8.4 — Gameplay Interaction Contract

**Date:** 2026-12-23  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Status:** **PHASE 8.4 ACCEPTED — 2026-12-23.** Runtime contract, showcase integration, automated CI, user-local validation, and physical-GPU showcase acceptance are complete.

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

## Implemented regression coverage

The runtime module now contains focused unit tests for:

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

## Implementation record

Implemented in `crates/zyne-runtime/src/interaction.rs` and exported through `zyne-runtime`:

- `InteractionQuery` validates finite world-space origin and finite, non-negative maximum distance, returning typed errors.
- `InteractionCandidate` carries persistent `SceneEntityId` plus game-owned availability.
- `select_interaction_target` resolves composed world transforms, ignores unavailable/despawned/unresolvable candidates, uses inclusive Euclidean range, chooses the nearest target, and breaks equal-distance ties by ascending UUID bytes. Distance is calculated and returned as `f64`.
- `dispatch_interaction` revalidates target liveness immediately before invoking the synchronous game-owned closure; stale targets return `MissingTarget` without invoking it.
- Public exports are limited to the query, candidate, target, typed errors, selection function, and dispatch function.
- Ten unit tests cover empty/unavailable sets, nearest selection, deterministic UUID tie-breaking and order independence, inclusive boundary, stale candidates, invalid input, zero range, read-only selection, stale dispatch rejection, and live dispatch.
- Two integration tests exercise selection and stale-target dispatch through the public runtime API with a real `Scene`.

## Acceptance gates

- Deterministic selection and typed invalid-input behavior are covered by tests.
- Despawn between selection and dispatch cannot invoke a stale target.
- Runtime API remains renderer/input/UI agnostic.
- CI is green on Ubuntu, Windows, and Mesa lavapipe.
- User-local validation is reported by the user; do not infer it from CI.
- Physical-GPU visual acceptance is required only if a visible showcase interaction is added.

**CI evidence:** code head `d01717dd39719808d48c5b044e8d357eac623dfb` passed [GitHub Actions #51243984853](https://github.com/vivobook244/zyne-engine/actions/runs/51243984853) on Ubuntu, Windows, and Mesa lavapipe. Formatting, strict Clippy, workspace tests/check, lifecycle smoke, and all three GPU pixel regression jobs passed.

## User-local validation checkpoint — 2026-12-23

The user pulled `main` through `77a3bdc6` and reported all five required local gates passing:

- `cargo fmt --all -- --check` — passed.
- `cargo clippy --locked --workspace --all-targets -- -D warnings` — passed.
- `cargo test --locked --workspace` — **523 passed, 0 failed, 3 ignored**.
- `cargo check --locked --workspace` — passed.
- `git diff --check` — passed.

The five ignored tests require a headless GPU adapter. Mesa lavapipe GPU pixel regressions passed in CI #51248364237. The local test output also confirms the two new public interaction integration tests passed. This is user-reported local evidence; no claim is made that ignored GPU tests were run locally.

**Validation status:** all automated CI and user-local code gates are green. The reusable proximity interaction contract is validated. A small showcase integration remains the next scoped task; Phase 8.4 showcase acceptance and Phase 8.5 integrated regression/acceptance remain open.


## Showcase integration checkpoint — 2026-12-23

The proximity interaction API is now consumed by `crates/zyne-runtime/examples/controllable_character_showcase.rs`.

- The existing arena obstacles are supplied as game-owned interaction candidates; no global registry or automatic collider eligibility was added.
- The showcase refreshes the nearest target from the character's world position using a **3.0 m** inclusive proximity query.
- Press **F** to dispatch the game-owned action against the selected persistent entity ID. The showcase removes the obstacle with `Scene::despawn_entity` and removes that ID from its candidate list.
- Despawned and out-of-range candidates are ignored. The runtime dispatch boundary revalidates liveness immediately before the action.
- Target selection remains proximity-only. No raycast, line-of-sight, UI prompt, inventory, dialogue, or quest system was introduced.
- Two showcase regression tests cover nearest-obstacle removal/candidate consumption and stale/out-of-range candidate handling.

**Implementation head:** `a5f45d8d771290c1666e1b70578a7315aed3a64f` (`a5f45d8`). The preceding implementation commit `35ce198` exposed a rustfmt-only CI failure; the formatting correction is included in the validated head.

**CI evidence:** [GitHub Actions #51253368039](https://github.com/vivobook244/zyne-engine/actions/runs/51253368039) passed Ubuntu and Windows workspace validation and Mesa lavapipe GPU pixel regressions. Ubuntu/Windows formatting, strict Clippy, workspace tests/check, lifecycle smoke, and all GPU regression steps passed.

**Remaining:** user-local five-gate validation at the latest showcase head and physical-GPU interaction review remain pending. Verify that the target selection/action feels clear in the running showcase, F removes only the nearest obstacle within range, and removed obstacles cannot be selected again. Do not mark Phase 8.4 fully accepted until these checks are reported. Phase 8.5 integrated regression/acceptance remains planned.


## Phase 8.4 final acceptance — 2026-12-23

The user confirmed that the physical-GPU controllable-character showcase interaction checks are working as planned. This closes the final acceptance item for the visible Phase 8.4 integration.

- Nearest eligible obstacle selection behaves as intended.
- Pressing **F** removes only the selected nearest obstacle.
- The **3.0 m** interaction range behaves as intended; out-of-range interaction does not remove an obstacle.
- Removed obstacles are no longer selected.
- Latest-head user-local validation passed all five gates: formatting, strict Clippy, workspace tests (**523 passed, 0 failed, 3 ignored**), workspace check, and diff check.
- The showcase integration CI passed Ubuntu, Windows, and Mesa lavapipe GPU regression jobs in [GitHub Actions #51256729744](https://github.com/vivobook244/zyne-engine/actions/runs/51256729744).

**Acceptance:** **Phase 8.4 — Gameplay Interaction is ACCEPTED.** The three ignored local tests require a headless GPU adapter; the Mesa lavapipe CI regression jobs provide the corresponding automated GPU coverage. Phase 8.5 — Integrated Regression & Acceptance is the next planned phase task. The Phase 8 framework as a whole remains in progress.

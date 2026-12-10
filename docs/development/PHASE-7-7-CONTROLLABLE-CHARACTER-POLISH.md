# Phase 7.7 — Controllable Character Showcase Polish & Architecture Audit

**Status:** IN PROGRESS — initial first-frame jump correction implemented; CI green; user-local validation pending.  
**Branch:** `main`  
**Started:** 2026-12-10  
**Prerequisite:** Phase 7.6 accepted at `db591dd50db7ae61ed5f1cb7eacbac6603322275`.

## Goal

Audit the accepted controllable-character showcase and its public runtime APIs for first-frame lifecycle edge cases, predictable controller initialization, and clean separation of movement, physics, camera, and animation responsibilities. Fix only evidence-backed defects and add focused regressions. Do not expand this phase into a general-purpose character controller or editor framework.

## Working rules

- Keep all work on `main`; do not create branches unless explicitly requested.
- Check the current branch, working tree, and latest CI before every implementation slice.
- Preserve user-local modifications; never stage, reset, or discard unrelated changes.
- GitHub CI must be fully green on Ubuntu, Windows, and Mesa lavapipe before asking the user to pull.
- The user then runs the local gates:
  ```bash
  cargo fmt --all -- --check
  cargo clippy --locked --workspace --all-targets -- -D warnings
  cargo test --locked --workspace
  cargo check --locked --workspace
  git diff --check
  ```
- Do not claim visual acceptance from CI alone. If a slice changes visible behavior, request physical-GPU review and record the user's result.
- Update this tracker and `PHASE-CHECKPOINTS.md` at every accepted checkpoint.

## 7.7.1 — First-update grounded-state bootstrap

### Audit finding

A newly constructed `CharacterMovementController` starts without grounded history. Previously, its first update evaluated the edge-triggered Space input using the stored `grounded` flag before performing the downward contact probe. A jump edge received on the first update could therefore be ignored even if the entity spawned directly on a solid floor.

### Implementation

- Before consuming the first jump edge, when the controller has no grounded history and its vertical velocity is zero, perform a downward kinematic ground probe using the configured `ground_probe_distance`.
- Use the probe result to determine whether the first update may request a jump.
- Preserve airborne behavior: a character spawned above the floor must not jump merely because Space is pressed; gravity should begin acting normally.
- Keep the movement controller renderer-neutral and preserve the existing physics API and normal fixed-tick lifecycle.

### Regression coverage

- `jump_on_first_update_works_when_character_spawns_grounded`
- `first_update_does_not_allow_jump_when_character_spawns_airborne`

### Implementation and CI record

- Initial implementation: `7c19801b9df179d9cfc5cb5d4ba5f5fc65f44292`.
- Rustfmt correction: `80e550eb1740df6b69f5673e508b077758d6f480`.
- Final code commit: `fd03054317d9a91da36b24a98c9f95dfad48531f` (`fd03054`).
- GitHub Actions Rust CI #1272: **SUCCESS** on Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU pixel regressions ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48523172390)).
- **Current gate:** user-local validation of the exact code/docs head is pending.
- **7.7.1 is not accepted** until local validation is confirmed.

## Further audit queue

After 7.7.1 passes the local gate, continue with a source-and-test audit before assigning another implementation slice:

1. Controller lifecycle: initialization, repeated updates, entity despawn, and state cleanup.
2. Ground contact semantics: probe distance, edge/platform behavior, and consistency between first-update and subsequent-update grounding.
3. Input timing: edge-triggered jump behavior across fixed-update catch-up and focus loss.
4. Camera/character update ordering: camera-relative movement basis, facing smoothing, and frame/fixed-tick responsibilities.
5. Animation snapshot consistency: movement facts must reflect collision-resolved motion and the correct grounded/jump state.
6. Public API ergonomics and error contracts: avoid redundant state ownership, ambiguous defaults, or partial mutation on failure.

Each finding must include source evidence, an observable failure mode, and a minimal regression proposal. Do not implement speculative abstractions.

## Acceptance criteria

- All discovered defects in the agreed 7.7 scope have focused regressions.
- `cargo fmt`, strict locked Clippy, locked workspace tests/check, and `git diff --check` pass locally.
- CI is green on Ubuntu, Windows, and Mesa lavapipe.
- Any visible behavior change receives explicit user physical-GPU review.
- Detailed tracker and phase checkpoint index record exact commits, CI run, local evidence, and deferred items.

## Explicit non-goals

- Slopes, step climbing, capsule/mesh collision, moving-platform carry, root motion, networking, IK, retargeting, cross-fade, character-controller editor tooling, and a general-purpose gameplay framework.
- No external physics dependency or rigid-body solver.
- No changes to the existing collision semantics merely to simplify showcase behavior.

## Current next step

User pulls the CI-green code and documentation commits on `main`, runs the five local gates, and reports the result. Preserve any pre-existing local changes to `Cargo.lock` or the downloaded Vuena Knight asset; do not stage or discard them as part of this phase.

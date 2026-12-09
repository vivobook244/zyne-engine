# Phase 7.5 — Character Animation State Machine

**Status:** PHASE 7.5 ACCEPTED — 2026-12-09  
**Date:** 2026-12-09  
**Repository:** `vivobook244/zyne-engine` · **Branch:** `main`

## Goal

Provide a deterministic, renderer-neutral state resolver that selects an imported animation clip from externally supplied character movement facts. The state machine does not move entities, integrate velocity, apply gravity, detect ground contact, or implement a character controller. Those facts are owned by the caller / movement system.

The first implementation targets the original Phase 7 acceptance states: `Idle`, `Walk`, `Run`, `Jump`, and `Fall`.

## Existing runtime contracts to preserve

- `ImportedModelAnimationController` and `ImportedModelAnimationRegistry` remain the playback owners for per-entity single-clip playback, pause/resume, speed, looping, seek, update, and clip switching.
- `ImportedModelPose` and `ImportedModelPoseRegistry` remain the pose evaluation owners, including explicit bind-pose evaluation for clip replacement.
- State-machine code must not add renderer or GPU dependencies.
- Existing controller and pose public APIs remain source-compatible unless a separately reviewed necessity is documented.
- Clip switching remains transactional: a failed lookup or pose evaluation must not commit the new state/controller/pose.

## State input contract

A state update receives an immutable movement snapshot:

- `horizontal_speed`: finite, non-negative horizontal speed in world units per second.
- `grounded`: whether the movement system reports ground contact.
- `vertical_velocity`: finite vertical velocity in world units per second; positive means rising, negative means falling.
- `jump_requested`: caller-reported jump intent for this update.

The resolver does not infer ground contact or modify these inputs. Invalid numeric inputs return a typed error and leave the previous state unchanged.

## Configurable thresholds

Default thresholds:

- `walk_speed_threshold = 0.1` world units per second.
- `run_speed_threshold = 3.0` world units per second.

Validation requires both thresholds to be finite and non-negative, and `run_speed_threshold > walk_speed_threshold`.

Ground locomotion selection:

- `horizontal_speed < walk_speed_threshold` → `Idle`.
- `walk_speed_threshold <= horizontal_speed < run_speed_threshold` → `Walk`.
- `horizontal_speed >= run_speed_threshold` → `Run`.

Threshold comparisons are exact and deterministic. Hysteresis is not part of the first slice; it can be considered later if runtime evidence demonstrates state chatter around thresholds.

## Transition priority

Resolve states in this strict order:

1. If `grounded == false` and `vertical_velocity > 0`, select `Jump`.
2. If `grounded == false` and `vertical_velocity <= 0`, select `Fall`.
3. If grounded and `jump_requested == true`, select `Jump`.
4. Otherwise select `Idle`, `Walk`, or `Run` from horizontal speed thresholds.

Airborne state takes priority over horizontal locomotion. A jump request while grounded selects Jump for the current update; the movement system remains responsible for making the character airborne on a later update. The state machine does not synthesize a vertical velocity or grounded transition.

## Clip binding and missing clips

Clip indices are explicit source animation indices from the supplied `ImportedAsset`; they are never inferred from clip names or array positions. A character configuration maps each supported state to an explicit clip index.

Before runtime registration, validate that every state required by that configuration resolves to an imported clip. Missing or invalid mappings return a typed configuration error; no silent fallback to an unrelated clip is allowed. Assets may intentionally use a partial configuration during development, but a partial mapping cannot satisfy full Phase 7 state coverage.

## Update and transactional semantics

- Given the same prior state, configuration, and movement snapshot, resolution always returns the same target state.
- Re-resolving the same target state does not restart its clip or reset playback time.
- When the target state changes, the state machine requests a clip switch through the existing animation registry.
- Commit the active state only after the corresponding clip switch and initial pose evaluation succeed.
- If configuration validation, clip lookup, or pose evaluation fails, preserve the previous active state, controller, playback, and pose.
- Each entity owns independent state-machine state and clip mapping, even when entities share one imported asset.
- Removing an entity must remove its state-machine entry alongside the existing animation-controller and pose lifecycle cleanup.
- Delta-time advancement remains the responsibility of the existing animation registry update path; the state resolver itself is a pure decision step and does not advance clocks.

## Cross-fade decision

Cross-fade is explicitly deferred from the first implementation. Current pose evaluation supports current-pose and bind-pose clip replacement but does not provide a validated two-pose blending contract. Do not interpolate arbitrary affine matrices or silently decompose sheared transforms. Interruption, reversal, blend duration, and blend ownership must be designed together before a future blending slice is started.

## Deterministic CPU test plan

### Configuration and input validation

- Accept the default thresholds and custom valid thresholds.
- Reject NaN, infinity, negative thresholds, and `run <= walk`.
- Reject non-finite or negative horizontal speed.
- Reject non-finite vertical velocity.
- Verify invalid updates preserve the previous state.

### Ground locomotion

- Initial grounded, zero speed → Idle.
- Below walk threshold → Idle.
- Exactly at walk threshold → Walk.
- Between thresholds → Walk.
- Exactly at run threshold → Run.
- Above run threshold → Run.
- Run → Walk → Idle as speed decreases.

### Airborne and priority

- Airborne with positive vertical velocity → Jump.
- Airborne with zero vertical velocity → Fall.
- Airborne with negative vertical velocity → Fall.
- Airborne while horizontal speed is high remains Jump/Fall, never Walk/Run.
- Grounded jump request → Jump.
- After jump request clears and caller reports airborne/rising → Jump; airborne/falling → Fall.
- Ground contact restores Idle/Walk/Run based on horizontal speed.

### Controller and pose integration

- State change selects the configured source clip index.
- Repeated same-state updates do not restart clip playback.
- State change evaluates the new clip from bind pose.
- Missing clip mapping fails explicitly.
- Failed clip switch preserves active state, controller, playback, and pose.
- Two entities sharing one asset keep independent state and playback.
- Entity cleanup removes state-machine state without affecting another entity.

### Determinism and regression

- Identical input sequences produce identical state sequences.
- Boundary comparisons are stable across repeated runs.
- Existing animation controller, pose, and renderer tests remain unchanged and pass.
- State resolver tests run on CPU and do not require a GPU adapter.

## Implementation slices

1. **7.5.1 — State model and validated configuration:** state/input/config types, typed errors, pure resolver, deterministic unit tests.
2. **7.5.2 — Per-entity state registry:** explicit clip mapping, entity isolation, lifecycle cleanup, configuration validation.
3. **7.5.3 — Animation controller integration:** switch clips only on state changes; preserve transactional semantics and avoid playback restarts.
4. **7.5.4 — Runtime update integration:** connect caller-provided movement snapshots to the state registry without introducing movement/physics ownership.
5. **7.5.5 — Regression and acceptance:** full CPU matrix, workspace validation, CI on supported platforms, then visual validation with an asset that actually contains the required clips.

## Acceptance gates

- All five states resolve under the documented rules.
- All required state-to-clip bindings are explicit and validated.
- Controller and pose changes are transactional.
- Multiple entities remain independent and despawn cleanup is covered.
- Deterministic CPU tests pass without GPU access.
- Formatting, strict Clippy, locked workspace tests, locked workspace check, and `git diff --check` pass locally; CI is green on Ubuntu, Windows, and the configured Mesa GPU regression job.
- Full visual acceptance for Jump/Fall requires a suitable attributed asset containing those clips. The current Fox asset only supplies Survey, Walk, and Run; it can validate locomotion mapping but cannot validate Jump/Fall visuals.

## Explicit non-goals

- Character movement, gravity, jumping physics, collision response, or ground detection.
- Cross-fade / pose blending.
- IK, retargeting, motion matching, root-motion extraction, animation graph editor, or gameplay scripting UI.
- Replacing or breaking the existing `ImportedModelAnimationController` API.


## 7.5.1 implementation checkpoint — 2026-12-09

Implemented in `crates/zyne-runtime/src/character_animation_state.rs` and exported from the runtime facade.

- Added the five-state enum: Idle, Walk, Run, Jump, and Fall.
- Added immutable caller-owned movement snapshots.
- Added validated configurable walk/run thresholds with defaults 0.1 and 3.0 world units/second.
- Added typed errors for invalid thresholds and movement values.
- Added a pure deterministic resolver with airborne and grounded-jump priority exactly as specified above.
- Added CPU unit tests for default/custom thresholds, invalid configurations and inputs, exact threshold boundaries, airborne priority, grounded jump requests, decreasing locomotion speed, and deterministic repeated sequences.
- No controller, pose, registry, physics, renderer, or GPU integration was added in this slice.

Implementation commits: `ee9b105` (module and tests), `29d818f` (public exports). CI #1134 is queued at the time of this checkpoint. Acceptance remains pending CI and user-local validation; 7.5.1 is not yet marked accepted.


## Phase 7.5.1–7.5.4 acceptance checkpoint — 2026-12-09

The state-machine implementation and runtime integration slices are accepted through commit `cbc30f9bd14c20f4a984d4c17904d28460630f7b`.

- **7.5.1 — State model and validated configuration: ACCEPTED.** Five-state resolver, caller-owned movement snapshot, validated thresholds, typed errors, deterministic CPU coverage.
- **7.5.2 — Per-entity state registry: ACCEPTED.** Explicit source clip mappings, registration validation, independent entity state, commit semantics, and lifecycle cleanup.
- **7.5.3 — Animation controller integration: ACCEPTED.** State changes switch to the configured clip, evaluate from bind pose, and automatically start new state playback. Repeated states preserve playback time and deliberate pause state. Failure paths preserve the last valid state/controller/pose.
- **7.5.4 — Runtime integration: ACCEPTED.** Scene runtime consumes caller-supplied movement snapshots and updates character animation after variable update. A frame stages controller, pose, and state registries and commits only after all entity transitions and playback advancement succeed; later-entity and playback failures roll back the complete frame.
- Cross-fade remains deferred. The state machine does not own movement, gravity, collision, or ground detection.
- Fox remains limited to Survey/Walk/Run. Jump/Fall visual validation is not claimed.

### Validation evidence

- Final code head: `cbc30f9bd14c20f4a984d4c17904d28460630f7b` (`cbc30f9`).
- CI #1164 succeeded: Ubuntu workspace validation, Windows workspace validation, and Mesa lavapipe GPU regressions.
- User-confirmed Kali validation at the same head: formatting, strict locked Clippy, locked workspace tests, locked workspace check, and `git diff --check` all passed.
- Test summary: assets 67; core 25; graphics 69 passed / 2 ignored; math 23; physics 21; platform 4; runtime 152; Fox asset integration 1; animated glTF acceptance 1 passed / 1 ignored; runtime smoke 1; scene animation integration 3; scene 47. All doc tests passed.
- Working tree clean at `main...origin/main`.
- The two existing Cargo workspace manifest warnings for unused `authors` and `repository` fields remain non-failing.

**7.5.1, 7.5.2, 7.5.3, and 7.5.4 are ACCEPTED.**

## 7.5.5 — Regression & Acceptance: ACCEPTED (2026-12-09)

The final acceptance audit is complete at commit `dc6f28818f022866b1134879f5a45031a2ce8588` (`dc6f288`).

- Audited the state/configuration/transition matrix, explicit five-state clip mappings, missing-clip validation, entity isolation, despawn cleanup, controller pause/playback semantics, and transactional failure behavior.
- Added runtime integration regression `scene_character_animation_update_prunes_despawned_state_and_preserves_live_entities`. It verifies despawned character state/controller/pose are pruned while a live entity remains intact.
- Existing multi-entity rollback regression verifies a later-entity failure does not partially commit the frame.
- No movement/physics ownership or renderer/GPU dependency was introduced into the state-machine layer.
- CI #1170 succeeded on Ubuntu, Windows, and Mesa lavapipe GPU regression jobs ([run](https://github.com/vivobook244/zyne-engine/actions/runs/48283932188)).
- User-confirmed Kali validation at `dc6f288`: `cargo fmt --all -- --check`, strict locked Clippy, locked workspace tests, locked workspace check, and `git diff --check` all passed. Working tree is clean at `main...origin/main`.
- Local test summary: assets 67; core 25; graphics 69 passed / 2 ignored; math 23; physics 21; platform 4; runtime 152; Fox asset integration 1; animated glTF acceptance 1 passed / 1 ignored; runtime smoke 1; scene animation integration 4; scene 47. **415 passed, 0 failed, 3 ignored**; all doc tests passed.
- The two existing Cargo workspace warnings for unused `authors` and `repository` fields remain non-failing.

### Remaining content/visual limitation

The bundled Fox asset contains Survey, Walk, and Run only. Jump/Fall state resolution and clip selection are covered by CPU/runtime tests using explicit mappings, but Jump/Fall visual behavior has **not** been visually accepted against an asset containing those clips. This is an asset/visual-validation limitation, not a claim of complete five-state visual acceptance. Cross-fade remains deferred until a matrix-safe pose-blending contract exists.

**7.5.1, 7.5.2, 7.5.3, 7.5.4, and 7.5.5 are ACCEPTED. Phase 7.5 is complete.**

## Next phase

Phase 7.6 — Controllable Character Showcase remains unaccepted and is the next defined Phase 7 scope. It must connect player input/movement facts to the state machine without implying that a full character controller, gravity, or jumping physics already exists.

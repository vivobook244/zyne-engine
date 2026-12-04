# Phase 7.3 — Animation Runtime

Status: **7.3.1–7.3.3 accepted — CPU animation runtime foundation complete**  
Acceptance date: 2026-12-04  
Final validation head: `6b5b71a56bd555d07f2c7ffb9307e8a3f4a1ee14`  
Branch: `main`

## Objective

Build deterministic, renderer-neutral CPU animation runtime primitives on top of imported glTF animation data. Keep immutable imported clip/channel data separate from playback state and evaluated local poses. This phase does not claim skeletal skinning or animated rendering.

## Subphase history

### 7.3.1 — Deterministic Channel Sampling

Status: **accepted**

Implemented:
- Public `SampledAnimationValue`, `AnimationSamplingError`, and `sample_animation_channel`.
- STEP, LINEAR, and CUBICSPLINE sampling for translation and scale.
- Shortest-path quaternion SLERP for linear rotation.
- Cubic Hermite interpolation with segment-duration-scaled tangents and normalized quaternion results for cubic rotation.
- Endpoint clamping before the first and after the last key.
- Validation for finite sample time, nonempty channel, key count, finite and strictly increasing key times, output type, finite values/tangents, and valid non-degenerate quaternions.

Validation:
- Final formatting correction commit: `a030d7b`.
- CI #906 succeeded on Ubuntu and Windows (run ID `47261606043`).
- User-confirmed Kali validation: formatting, strict Clippy, workspace check, and diff check passed; **317 passed, 0 failed, 2 ignored**.

### 7.3.2 — Animation Playback State

Status: **accepted**

Implemented:
- Public `AnimationPlayback` and `AnimationPlaybackError`.
- Playback controls: play, pause, seek, speed, looping, and time advancement.
- Positive, negative, and zero playback speeds; reverse playback; forward/backward looping wrap; non-looping boundary clamping; zero-duration clips.
- Invalid values and overflowing time arithmetic fail without mutating playback state.

Validation:
- Final implementation/style commit: `7c71496`.
- CI #911 succeeded on Ubuntu and Windows (run ID `47268232084`).
- User-confirmed Kali validation: formatting, strict Clippy, tests, check, and diff check passed; **346 passed, 0 failed, 2 ignored**. Working tree was clean and synchronized with `origin/main`.

### 7.3.3 — Local Pose Evaluation

Status: **accepted**

Implemented in `crates/zyne-runtime/src/animation_pose.rs`:
- Public `LocalPoseEvaluationError` and `evaluate_local_pose`.
- Evaluates sampled animation channels over a complete source-node-ordered base-pose array.
- Applies sparse translation, rotation, and scale channels independently.
- Preserves untargeted properties and nodes.
- Allows distinct property channels on one node; rejects duplicate channels for the same node property and out-of-range node targets.
- Propagates sampling errors and rejects invalid resulting transforms.
- Does not mutate input base poses and returns no partial pose on failure.

Regression tests cover empty channel sets, sparse evaluation, property composition, out-of-range targets, duplicate targets, invalid sample time, and malformed channels.

Validation:
- Final validation head: `6b5b71a56bd555d07f2c7ffb9307e8a3f4a1ee14`.
- CI #918 succeeded on Ubuntu and Windows ([run](https://github.com/vivobook244/zyne-engine/actions/runs/47277305793)).
- User-confirmed Kali validation at `6b5b71a`: `cargo fmt --all -- --check`, strict locked workspace Clippy, locked workspace tests, locked workspace check, and `git diff --check` all passed.
- Local workspace tests: **330 passed, 0 failed, 2 ignored**. The ignored tests require a headless GPU adapter.
- Working tree was clean and synchronized with `origin/main`.
- Existing Cargo workspace metadata warnings for unused `authors` and `repository` fields were non-fatal; strict Clippy and all validation commands passed.

## Phase 7.3 acceptance gate — CLOSED

Accepted on 2026-12-04. The runtime now supports deterministic CPU channel sampling, independent playback state, and renderer-neutral local pose evaluation. CI #918 and user-confirmed Kali validation both passed at `6b5b71a56bd555d07f2c7ffb9307e8a3f4a1ee14`.

## Explicit scope limits and deferred work

- No hierarchy-aware scene-renderer extraction is claimed; the existing renderer path still needs to consume derived world transforms where required.
- No joint-palette evaluation or inverse-bind application.
- No CPU or GPU vertex skinning.
- No animation blending or state machine.
- No animated character visual showcase or GPU visual acceptance.
- No IK, retargeting, motion matching, or animation editor.

## Next

Proceed to Phase 7.4 — GPU Skeletal Skinning, beginning with a focused design/implementation slice for renderer-neutral joint-palette evaluation from the evaluated node pose and imported inverse-bind matrices. Audit the existing renderer's transform extraction and vertex layout before shader changes. Preserve unskinned rendering and define explicit joint-palette limits/error behavior. Do not claim animated rendering until the palette, vertex influences, shader path, hierarchy-aware transforms, and physical-GPU visual checks are integrated and validated.

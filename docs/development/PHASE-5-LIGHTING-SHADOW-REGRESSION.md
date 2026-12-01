# Phase 5 — Lighting & Shadow Regression

**Status:** COMPLETED — 2026-12-01  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Scope:** Production scene-pass GPU pixel regressions and physical-GPU visual acceptance for lighting, shadows, HDR/ACES presentation, and resize stability.

## Final acceptance

Phase 5 visual acceptance was confirmed by the user on 2026-12-01 using the existing `zyne-runtime` `material_showcase` example on the local GPU.

| Acceptance item | Result |
|---|---|
| Ambient/direct lighting balance | **PASSED — user-confirmed visual review** |
| Directional shadow placement and quality | **PASSED — user-confirmed visual review** |
| HDR/ACES highlight behavior while changing exposure | **PASSED — user-confirmed visual review** |
| Resize stability | **PASSED — user-confirmed visual review** |
| Mouse orbit and zoom interaction | **PASSED — user-confirmed runtime check** |
| Exposure increase/decrease and reset to 0 EV | **PASSED — user-confirmed runtime check** |
| Directional lighting GPU pixel regression | **PASSED** |
| Directional shadow GPU pixel regression | **PASSED** |
| CI | **PASSED — GitHub Actions #735 on Ubuntu and Windows** |

The user confirmed that the four visual-review criteria all passed. This record is based on the user's direct physical-GPU inspection; no screenshot artifact is claimed as archived in the repository.

## Directional lighting regression

Test:
`crates/zyne-graphics/src/context.rs::tests::headless_scene_pass_applies_directional_lighting_to_pixel_output`

The ignored test uses the production scene-pass encoding path and GPU readback to verify that directional lighting contributes to rendered pixel output.

Evidence:
- Implementation commit: [`66f91a4`](https://github.com/vivobook244/zyne-engine/commit/66f91a4ecee55ee076c412d7bdcd3012d2e8eec6)
- CI #726: [successful run](https://github.com/vivobook244/zyne-engine/actions/runs/46586557299), Ubuntu and Windows.
- User-reported Kali test: `headless_scene_pass_applies_directional_lighting_to_pixel_output`
- Result: 1 passed; 0 failed; 0 ignored.

## Directional shadow regression

Test:
`crates/zyne-graphics/src/context.rs::tests::headless_scene_pass_casts_directional_shadow_into_pixel_output`

The test creates a receiver and caster, renders through `encode_scene_passes`, reads back the output, and compares a shadowed pixel with an unoccluded lit pixel.

Evidence:
- Implementation commit: [`7642063`](https://github.com/vivobook244/zyne-engine/commit/7642063de254d7e5b484e5b4018682280797627a)
- Formatting-only correction: [`7dc8436`](https://github.com/vivobook244/zyne-engine/commit/7dc843677113e2dfe9da59a8daf0610685684ff8)
- CI #732: [successful run](https://github.com/vivobook244/zyne-engine/actions/runs/46600106057), Ubuntu and Windows.
- User-reported Kali command:
  ```bash
  cargo test -p zyne-graphics -- --ignored headless_scene_pass_casts_directional_shadow_into_pixel_output --nocapture
  ```
- Result: 1 passed; 0 failed; 0 ignored; finished in 12.60 seconds.

## Physical-GPU showcase review

Example: `crates/zyne-runtime/examples/material_showcase.rs`

The user confirmed successful operation and visual inspection of:
- Mouse camera orbit and scroll zoom.
- Lighting across the three showcase objects.
- Shadows on the ground receiver.
- Exposure increase/decrease using `ArrowUp` and `ArrowDown`.
- Exposure reset to 0 EV using `Digit0`.
- Window resizing.
- Ambient/direct lighting balance.
- Directional shadow placement and quality.
- HDR/ACES highlight behavior.
- Resize stability.

## Closure

Phase 5 is **COMPLETED as of 2026-12-01**. No remaining Phase 5 acceptance item is reported open.

The completed Phase 5.5.4 material texture acceptance remains closed and is not reopened by this follow-up.

**Next roadmap phase:** Phase 6 — Physics & Collision. Begin with an implementation audit of the current math, transforms, scene update flow, and existing collision-related abstractions before committing to physics API or solver design. The roadmap has not assigned Phase 6 subphase numbers; do not invent them.

## Historical note

The directional lighting and shadow regression tasks were Phase 5 follow-ups, not 5.5.5 / 5.5.6. Those numbers were intentionally not introduced.

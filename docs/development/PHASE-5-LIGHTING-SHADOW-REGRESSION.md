# Phase 5 Follow-up — Lighting & Shadow Pixel Regression

**Status date:** 2026-12-01  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Scope:** Production scene-pass GPU pixel regressions for directional lighting and directional shadows.

This tracker records the post-5.5.4 rendering validation work. These tasks are **Phase 5 follow-ups**, not 5.5.5 / 5.5.6; the roadmap has not formally established those subphase numbers.

## Progress

| Work item | Status | Implementation commit | CI / local evidence |
|---|---|---|---|
| Directional lighting pixel regression | **IMPLEMENTED AND VALIDATED** | `66f91a4ecee55ee076c412d7bdcd3012d2e8eec6` | CI #726 succeeded on Ubuntu and Windows. User ran the ignored headless GPU test on Kali; 1 passed, 0 failed. |
| Directional shadow pixel regression | **IMPLEMENTED AND VALIDATED** | `7642063de254d7e5b484e5b4018682280797627a` | Formatting-only correction `7dc843677113e2dfe9da59a8daf0610685684ff8`; CI #732 succeeded on Ubuntu and Windows. User ran the ignored headless GPU test on Kali; 1 passed, 0 failed. |

## Directional lighting regression

Test:
`crates/zyne-graphics/src/context.rs::tests::headless_scene_pass_applies_directional_lighting_to_pixel_output`

The ignored test uses the production scene-pass encoding path and GPU readback to verify that directional lighting contributes to rendered pixel output.

Evidence:
- Implementation commit: [`66f91a4`](https://github.com/vivobook244/zyne-engine/commit/66f91a4ecee55ee076c412d7bdcd3012d2e8eec6)
- CI #726: [successful run](https://github.com/vivobook244/zyne-engine/actions/runs/46586557299)
- User-reported Kali test: `headless_scene_pass_applies_directional_lighting_to_pixel_output`
- Result: 1 passed; 0 failed; 0 ignored.

## Directional shadow regression — validated

Test:
`crates/zyne-graphics/src/context.rs::tests::headless_scene_pass_casts_directional_shadow_into_pixel_output`

The test creates a receiver and caster, renders through `encode_scene_passes`, reads back the output, and compares a shadowed pixel with an unoccluded lit pixel.

Evidence:
- Implementation commit: [`7642063`](https://github.com/vivobook244/zyne-engine/commit/7642063de254d7e5b484e5b4018682280797627a)
- Formatting-only correction: [`7dc8436`](https://github.com/vivobook244/zyne-engine/commit/7dc843677113e2dfe9da59a8daf0610685684ff8)
- CI #732: [successful run](https://github.com/vivobook244/zyne-engine/actions/runs/46600106057), both Ubuntu and Windows.
- CI #732 passed formatting, Clippy, workspace tests, workspace check, and headless lifecycle smoke.
- User-reported Kali command:
  ```bash
  cargo test -p zyne-graphics -- --ignored headless_scene_pass_casts_directional_shadow_into_pixel_output --nocapture
  ```
- Result: 1 passed; 0 failed; 0 ignored; finished in 12.60 seconds.
- Earlier CI #727 formatting failure was corrected by commit `7dc8436`; it is superseded by successful CI #732.

## Remaining Phase 5 visual review

The two pixel regressions are validated. Phase 5 itself remains open pending broader physical-GPU visual acceptance:
- directional lighting balance and ambient/direct-light relationship;
- directional shadow placement, visibility, bias/acne and edge behavior;
- HDR/ACES highlight behavior;
- resize stability.

Do not change lighting equations or shadow parameters without a reproducible visual defect and recorded evidence. The completed Phase 5.5.4 material texture acceptance remains closed and must not be reopened by this follow-up.

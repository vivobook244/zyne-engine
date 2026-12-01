# Phase 5 Follow-up — Lighting & Shadow Pixel Regression

**Status date:** 2026-12-01  
**Repository:** `vivobook244/zyne-engine`  
**Branch:** `main`  
**Scope:** Production scene-pass GPU pixel regressions for directional lighting and directional shadows.

This tracker records the post-5.5.4 rendering validation work. These tasks are currently named **Phase 5 follow-ups**; they are not assigned 5.5.5 / 5.5.6 numbers because the roadmap has not formally established those subphase numbers.

## Progress

| Work item | Status | Commit | CI / local evidence |
|---|---|---|---|
| Directional lighting pixel regression | **IMPLEMENTED AND VALIDATED** | `66f91a4ecee55ee076c412d7bdcd3012d2e8eec6` | CI #726 succeeded on Ubuntu and Windows. User ran the ignored headless GPU test on Kali; `headless_scene_pass_applies_directional_lighting_to_pixel_output` passed (1 passed, 0 failed). |
| Directional shadow pixel regression | **IMPLEMENTED; VALIDATION BLOCKED BY FORMATTING FAILURE** | `7642063de254d7e5b484e5b4018682280797627a` | CI #727 failed at `cargo fmt --check` on both Ubuntu and Windows. Clippy, tests, workspace check, and lifecycle smoke steps were skipped. No compile/test or physical-GPU result is established by this run. |

## Directional lighting regression

Test:
`crates/zyne-graphics/src/context.rs::tests::headless_scene_pass_applies_directional_lighting_to_pixel_output`

The ignored test uses the production scene-pass encoding path and GPU readback to verify that directional lighting contributes to the rendered pixel output.

Evidence:
- Commit: [`66f91a4`](https://github.com/vivobook244/zyne-engine/commit/66f91a4ecee55ee076c412d7bdcd3012d2e8eec6)
- CI #726: [successful run](https://github.com/vivobook244/zyne-engine/actions/runs/465916?check_suite_focus=true)  
- User-reported Kali command:
  ```bash
  cargo test -p zyne-graphics -- --ignored headless_scene_pass_applies_directional_lighting_to_pixel_output --nocapture
  ```
- Result: 1 passed; 0 failed; 0 ignored.

## Directional shadow regression — active

Test:
`crates/zyne-graphics/src/context.rs::tests::headless_scene_pass_casts_directional_shadow_into_pixel_output`

The test creates a receiver and caster, renders through `encode_scene_passes`, reads back the output, and compares a shadowed pixel with an unoccluded lit pixel.

Evidence:
- Commit: [`7642063`](https://github.com/vivobook244/zyne-engine/commit/7642063de254d7e5b484e5b4018682280797627a)
- CI #727: [failed run](https://github.com/vivobook244/zyne-engine/actions/runs/46591737982)
- Both Ubuntu and Windows jobs failed at **Check formatting** (`cargo fmt --check`). All later validation steps were skipped.
- This is a formatting gate failure, not evidence of a Rust compile error or a shadow-test assertion failure. Those checks have not run yet.

### Next actions

1. On the local Kali checkout, confirm branch/status and sync `main`; preserve the single-branch workflow.
2. Run `cargo fmt` and inspect the resulting diff (do not make unrelated changes).
3. Run the standard gates: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo check --workspace`.
4. Commit and push the formatting correction to `main`; wait for a green CI run before GPU validation.
5. On the physical GPU host, run:
   ```bash
   cargo test -p zyne-graphics -- --ignored headless_scene_pass_casts_directional_shadow_into_pixel_output --nocapture
   ```
6. Record the exact test output and GPU/driver environment here and in the master checkpoint. Do not mark this work item complete until CI and the explicit GPU test pass.

## Remaining Phase 5 visual review

After the pixel regression is green, continue with physical-GPU review of:
- directional lighting balance and ambient/direct-light relationship;
- directional shadow placement, visibility, bias/acne and edge behavior;
- HDR/ACES highlight behavior;
- resize stability.

Do not change lighting equations or shadow parameters without a reproducible visual defect and recorded evidence. The completed Phase 5.5.4 material texture acceptance remains closed and must not be reopened by this follow-up.

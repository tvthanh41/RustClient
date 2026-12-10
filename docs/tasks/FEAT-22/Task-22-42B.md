# TASK-22-42B: Anchor `compute_role_preview_viewport` to bottom-anchored `feet_y` and `ModelPos` `Scale`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Issue #2: character floating at top of character selection screen)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** TASK-22-41 (must be Completed), TASK-22-42A (must be Completed)
- **Evidence:** [docs/evidence/role-select-wire-and-3d-preview.md](../../evidence/role-select-wire-and-3d-preview.md) — Addendum 3 (2026-12-09) §1..5

## Goal
Update `compute_role_preview_viewport` to place the character's feet at legacy `feet_y = vh - (ModelPos.Top - 130.0)` and size the preview box by `ModelPos[_01..03].Scale * (PREVIEW_ORTHO_WORLD_WIDTH, PREVIEW_ORTHO_WORLD_HEIGHT)`, centering the character cleanly across all resolutions on `KUiSelPlayer` and `KUiNewPlayer`.

## STOP — report back, do not improvise, if:
- Any test in `role_preview_tests.rs` or `f3_paperdoll_tests.rs` reveals head or foot clipping with `PREVIEW_ORTHO_WORLD_HEIGHT = 250.0`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `TASK-22-42A` constants (`PREVIEW_ORTHO_WORLD_HEIGHT`, `PREVIEW_ORTHO_WORLD_WIDTH`, `PREVIEW_FEET_FRAC_FROM_TOP`, `LEGACY_CAMERA_LOOK_AT_Y`) exist in `crates/jx2-screens/src/role_preview.rs`.

## Steps
### Step 1 — `crates/jx2-screens/src/host.rs`, symbol `compute_role_preview_viewport`
Replace top-down center math in `compute_role_preview_viewport` with legacy `represent3.dll` (`0x10027bb1..0x10027c09`) bottom-anchored foot math:
- Read `[ModelPos]` rect (`absolute` if `._Parent` set, else `local`) for `(feet_x, raw_top)`.
- Resolve `model_scale`: if `screen.tree.position_variant` is `Some(slot)` and `widget.resolution_variants[slot]` defines `Scale`, read its `f32` `Scale`; else read `[ModelPos]` `Scale` (fallback `1.8`) multiplied by `vh / 600.0`.
- Compute `feet_y = vh - (raw_top - LEGACY_CAMERA_LOOK_AT_Y)` (`LEGACY_CAMERA_LOOK_AT_Y = 130.0`).
- Compute `box_h = PREVIEW_ORTHO_WORLD_HEIGHT * model_scale`, `box_w = PREVIEW_ORTHO_WORLD_WIDTH * model_scale`.
- Return `[feet_x - box_w * 0.5, feet_y - box_h * PREVIEW_FEET_FRAC_FROM_TOP, box_w, box_h]`.
- For the missing-`ModelPos` fallback, apply the same formula using `(LEGACY_DEFAULT_MODEL_POS_X * (vw / 800.0), LEGACY_DEFAULT_MODEL_POS_Y * (vh / 600.0))` and `scale = 1.8 * (vh / 600.0)`.
- Add `/// Legacy \`represent3.dll\` \`0x10027bb1\` bottom-anchored foot projection; see docs/evidence/role-select-wire-and-3d-preview.md Addendum 3.`

### Step 2 — `crates/jx2-screens/tests/role_preview_ortho_tests.rs` *(new)* & `crates/jx2-screens/tests/f3_paperdoll_tests.rs` (829 lines)
Create `crates/jx2-screens/tests/role_preview_ortho_tests.rs` (per `docs/05_TASK_CREATION.md` rule 2.7, because `role_preview_tests.rs` is 1,941 lines) testing real-PAK `KUiSelPlayer` (`0xfb1b47c4`) and `KUiNewPlayer` (`0xa88348cf`) headless pixel bounding boxes for `ManNormal` and `ManStrong` across `(800, 600)`, `(1024, 768)`, `(1280, 800)`, `(1280, 720)`, and `(1920, 1080)`:
- Assert top-most opaque pixel `y > 50` (zero top-edge head clipping).
- Assert bottom-most opaque pixel `y` is within `+-15 px` of legacy `feet_y = H - (ModelPos.Top - 130.0)`.
In `crates/jx2-screens/tests/f3_paperdoll_tests.rs`, add a pixel-bbox assertion on the `158x280` F3 offscreen render verifying top rows `0..4` and bottom rows `276..279` remain transparent (neither head nor feet clipped) for `ManNormal` and `ManStrong`.

Run: `cargo test -p jx2-screens --test role_preview_ortho_tests --test f3_paperdoll_tests --test role_preview_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/tests/role_preview_tests.rs` (do not append; use `role_preview_ortho_tests.rs`).

## Done when
- [x] `compute_role_preview_viewport` anchors feet to `vh - (ModelPos.Top - 130.0)` and scales viewport box by active `ModelPos[_01..03].Scale`.
- [x] Headless pixel-bbox tests pass across 5 resolutions for `KUiSelPlayer`/`KUiNewPlayer` and `158x280` F3 paperdoll (`role_preview_ortho_tests.rs`, `f3_paperdoll_tests.rs`).
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test role_preview_ortho_tests --test role_preview_tests --test f3_paperdoll_tests --test role_select_data_tests --test role_creation_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test role_preview_ortho_tests --test f3_paperdoll_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`.
- [x] `git grep -n "LEGACY_PREVIEW_BASE_WIDTH\|LEGACY_PREVIEW_BASE_HEIGHT" -- crates/` returns no stale unreferenced constants.

## Log
- 2026-12-10: Completed and approved (Executor: `gemini-4-hydrogen-medium` / Fix: `gemini-4-hydrogen-high` | Reviewer: `gemini-4-neon-high`).

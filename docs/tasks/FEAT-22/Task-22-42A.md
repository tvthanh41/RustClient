# TASK-22-42A: Switch `RolePreviewRenderer` to legacy-aligned orthographic projection (`build_preview_ortho_view_proj`)

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Issue #2: 3D character head clipped in preview frustum)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** TASK-22-40B (must be Completed)
- **Evidence:** [docs/evidence/role-select-wire-and-3d-preview.md](../../evidence/role-select-wire-and-3d-preview.md) — Addendum 3 (2026-12-09) §1..5

## Goal
Add left-handed orthographic projection `build_preview_ortho_view_proj` in `jx2-render` and switch `RolePreviewRenderer::render_to_view` to unscaled mesh orthographic framing (`PREVIEW_ORTHO_WORLD_HEIGHT = 250.0`, `PREVIEW_FRAME_CENTER_Y = 100.0`) so `ManNormal`/`ManStrong` heads and feet fit without clipping across `KUiSelPlayer`, `KUiNewPlayer`, and F3 paperdoll.

## STOP — report back, do not improvise, if:
- `build_preview_view_proj` signature or `RolePreviewRenderer::render_to_view` differs from the symbols read in `entity_pipeline.rs` / `role_preview.rs`.
- `npcres_tests.rs` fails after adding `build_preview_ortho_view_proj` (do not alter `build_preview_view_proj`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "pub fn build_preview_view_proj" -- crates/jx2-render/src` confirms `entity_pipeline.rs` and `lib.rs` exports.

## Steps
### Step 1 — `crates/jx2-render/src/entity_pipeline.rs` & `crates/jx2-render/src/lib.rs`, symbol `build_preview_ortho_view_proj`
Add `pub fn build_preview_ortho_view_proj(eye: [f32; 3], target: [f32; 3], ortho_width: f32, ortho_height: f32, near: f32, far: f32) -> [[f32; 4]; 4]` beside `build_preview_view_proj` and re-export it from `crates/jx2-render/src/lib.rs`:
- Reuse the same left-handed `LookAtLH` view matrix construction as `build_preview_view_proj`.
- Apply left-handed `OrthoLH` projection for `wgpu` `z in [0, 1]`: `x_scale = 2.0 / ortho_width.max(1e-3)`, `y_scale = 2.0 / ortho_height.max(1e-3)`, `z_scale = 1.0 / (far - near).max(1e-3)`, `m[3][2] = -near * z_scale`, `m[3][3] = 1.0`.
- Add `/// Left-handed orthographic View-Projection (\`D3DXMatrixLookAtLH\` + \`D3DXMatrixOrthoLH\`, \`represent3.dll 0x10027929..0x10027b29\`).`

### Step 2 — `crates/jx2-screens/src/role_preview.rs`, symbol `RolePreviewRenderer::render_to_view`
Export constants (`pub const`):
- `LEGACY_CAMERA_LOOK_AT_Y: f32 = 130.0;`
- `PREVIEW_FRAME_CENTER_Y: f32 = 100.0;`
- `PREVIEW_ORTHO_WORLD_HEIGHT: f32 = 250.0;`
- `PREVIEW_ORTHO_WORLD_WIDTH: f32 = 180.0;`
- `PREVIEW_FEET_FRAC_FROM_TOP`: `(1.0 - (-PREVIEW_FRAME_CENTER_Y * (400.0 / 400.0_f32.hypot(70.0)) / (PREVIEW_ORTHO_WORLD_HEIGHT * 0.5))) * 0.5` (`~0.8940`).

In `RolePreviewRenderer::render_to_view`:
- Compute camera delta `eye - look_at` from `self.config.camera_position` / `self.config.camera_look_at` (preserving `role_resource.ini` pitch `[0, +70, -400]`), re-aim at `target_pt = [0.0, PREVIEW_FRAME_CENTER_Y, 0.0]`, `eye_pt = [delta[0], PREVIEW_FRAME_CENTER_Y + delta[1], delta[2]]`.
- Compute `aspect = (viewport[2] / viewport[3]).max(1e-3)` and `view_proj = build_preview_ortho_view_proj(eye_pt, target_pt, PREVIEW_ORTHO_WORLD_HEIGHT * aspect, PREVIEW_ORTHO_WORLD_HEIGHT, PREVIEW_NEAR, PREVIEW_FAR)`.
- Pass `scale = 1.0` to `build_preview_world_transform(state.yaw_rad, 1.0, 0.0)` so `viewport_rect` height determines pixel scale uniformly without clipping. Keep `clamp_viewport_and_scissor` intact (when `viewport_rect` is partially clipped by screen edges, adjust ortho bounds or use clamped `viewport` cleanly without stretching offscreen tests).

### Step 3 — `crates/jx2-render/tests/npcres_tests.rs` (1,064 lines)
Add unit tests for `build_preview_ortho_view_proj` asserting:
- With `eye = [0, 170, -400]`, `target = [0, 100, 0]`, `ortho_height = 250.0`, `aspect = 158.0 / 280.0`:
  - Foot `[0, 0, 0, 1]` projects to `ndc_y ≈ -0.7880` (`(-100 * cos_pitch) / 125`) inside `(-1.0, 0.0)`.
  - `ManStrong` head `[0, 200.6, 0, 1]` projects to `ndc_y ≈ +0.7959` inside `(0.0, +1.0)`.
  - `ManStrong` shoulders `[-70.2, 140, 0, 1]` and `[70.2, 140, 0, 1]` stay inside `(-1.0, +1.0)` in `ndc_x`.

Run: `cargo test -p jx2-render --test npcres_tests && cargo test -p jx2-screens --test role_preview_subset_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/host.rs` (`compute_role_preview_viewport` is owned by TASK-22-42B).
- `crates/jx2-screens/tests/role_preview_tests.rs` (exceeds 1,500-line cap).

## Done when
- [x] `build_preview_ortho_view_proj` exported by `jx2-render` and tested for foot/head/shoulder NDC bounds.
- [x] `RolePreviewRenderer::render_to_view` uses orthographic framing with unscaled mesh (`scale = 1.0`) and `PREVIEW_ORTHO_WORLD_HEIGHT = 250.0`.
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test npcres_tests` and `cargo test -p jx2-screens --lib --test role_preview_subset_tests --test role_preview_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render -p jx2-screens --lib --test npcres_tests --test role_preview_subset_tests -- -D warnings` and `cargo fmt -p jx2-render -p jx2-screens -- --check`.
- [x] No existing `build_preview_view_proj` callers broken.

## Log
- 2026-12-09: Completed via auto-task-runner (Executor: gemini-4-hydrogen-medium | Reviewer: gemini-4-neon-high); scoped tests, clippy, and fmt passed.

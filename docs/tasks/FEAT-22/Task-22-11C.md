# TASK-22-11C: Wire `ScreenHost` bg/fg `DrawList` split, `btnTurnLeft`/`btnTurnRight`, and `main.rs` 3-layer 3D preview compositing

- **Status:** `[x]` Completed
- **Severity:** `CRITICAL`
- **Complexity:** `[Complexity: High]`
- **Origin:** Planned (FEAT-22, Live Audit Track 3 `T3-03`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 2h — stop and re-plan before exceeding 3.5h
- **Depends on:** `TASK-22-11B` (must be Completed)
- **Evidence:** [docs/evidence/role-select-wire-and-3d-preview.md](../../evidence/role-select-wire-and-3d-preview.md) — §4 and Addendum §4 (`0xfb1b47c4[ImgBg]` has no image)

## Goal
Split `ScreenHost` login rendering into background (`LEGACY_LOGIN_BG_HASH`) and foreground `DrawList` layers, bind `btnTurnLeft`/`btnTurnRight` yaw rotation, and composite `bg -> RolePreviewRenderer -> fg` in `main.rs` so the 3D character renders cleanly between background and UI controls.

## STOP — report back, do not improvise, if:
- `LEGACY_LOGIN_BG_HASH` is not the only opaque full-screen background screen during `RoleSelect`/`CreateRole`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/{role_select.rs, host.rs, main.rs}` (`draw_list` `~lines 8171-8185`, `ActiveWindow` `~lines 360-420`).

## Steps
### Step 1 — `crates/jx2-screens/src/{role_select.rs, host.rs}`, bind turn buttons, `role_preview_inputs`, and `draw_login_layers`
1. In `role_select.rs`: define `SCRIPT_ROLE_TURN_LEFT` and `SCRIPT_ROLE_TURN_RIGHT`; bind `btnTurnLeft` and `btnTurnRight` on both `0xfb1b47c4` (`RoleSelect`) and `0xa88348cf` (`CreateRole`).
2. In `host.rs`:
   - Store `role_preview: RolePreviewState` on `LoginState`; strip `SCRIPT_ROLE_TURN_LEFT`/`SCRIPT_ROLE_TURN_RIGHT` in `is_login_or_role_script`, applying `±0.15 rad` per click (and advancing `role_preview.advance(dt_s)` in `ScreenHost::tick`, plus continuous `±0.05 rad/tick` while `btnTurnLeft`/`btnTurnRight` has `WidgetState::Pressed`).
   - Add `pub fn role_preview_inputs(&self) -> Option<(&RolePreviewState, &VirtualFileSystem, [f32; 4])>`: returns `None` when `self.active_world_vfs()` is `None`, or when `KUiConnectInfo` / `KUiSelServer` / `KUiLogin` is active; returns `Some` when `RoleSelect` (with selected role) or `CreateRole` is active, computing viewport rect from `[ModelPos]`.
   - Add `pub fn draw_login_layers(&self, now_ms: u32, metrics: &dyn TextMetrics) -> (DrawList, DrawList)`: splits `LEGACY_LOGIN_BG_HASH` into `bg_draw_list` and all remaining open screens into `fg_draw_list` (existing `draw_list` remains unchanged for tests/in-world).

### Step 2 — `crates/jx2-screens/src/main.rs`, composite `bg -> 3D preview -> fg`
1. Add `role_preview_renderer: Option<RolePreviewRenderer>` to `ActiveWindow` (lazily created when `host.role_preview_inputs()` is `Some`, resized on `WindowEvent::Resized`).
2. When `host.role_preview_inputs()` is `Some((state, vfs, viewport_rect))`:
   - Call `let (bg, fg) = host.draw_login_layers(now_ms, &metrics);`
   - Sync sprite atlas across both `bg` and `fg`.
   - Pass 1: `active.renderer.draw(..., &bg, &active.atlas, Some(CLEAR_COLOR))`.
   - Pass 2: `role_preview_renderer.render_to_view(..., target_view, size, viewport_rect, None /* LoadOp::Load */, vfs, state)`.
   - Pass 3: `active.renderer.draw(..., &fg, &active.atlas, None)`.

### Step 3 — `crates/jx2-screens/tests/role_preview_tests.rs`, add 3-layer compositing & turn-button tests
Add tests verifying:
- `draw_login_layers` places `LEGACY_LOGIN_BG_HASH` quads in `bg` and `KUiSelPlayer` buttons/cards in `fg`.
- Clicking `btnTurnLeft` / `btnTurnRight` mutates `role_preview_inputs().yaw_rad` by `+0.15` / `-0.15`.
- Headless 3-layer composite renders `bg` behind 3D model and `fg` UI quads in front of 3D model (not occluded by `bg`, not overwriting `fg`).

Run: `cargo test -p jx2-screens --test role_preview_tests --test world_gpu_composite_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- In-world F3 3D paperdoll compositing (owned by `TASK-22-22B`)
- `C2S 0x22` Delete Role (owned by `TASK-22-13`)

## Done when
- [x] `ScreenHost::draw_login_layers` & `role_preview_inputs` feed `main.rs` 3-layer compositing (`bg -> 3D -> fg`), and `btnTurnLeft`/`btnTurnRight` rotate the model
- [x] 3-layer composite & turn-button tests pass in `role_preview_tests` (production caller: `main.rs` `WindowEvent::RedrawRequested` -> `RolePreviewRenderer::render_to_view`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test role_preview_tests --test role_select_data_tests --test world_gpu_composite_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --bin jx2-client --test role_preview_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-07: Completed and approved (ScreenHost bg/fg draw_login_layers split, btnTurnLeft/btnTurnRight click+hold rotation, main.rs 3-pass bg->3D->fg compositing; scoped tests/clippy/fmt green).

# TASK-22-89A: Fix IsometricCamera 2x Z-Elevation Projection Parity (`represent3.dll`)

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Complexity:** `[Complexity: Medium]` (`Neon - Medium`)
- **Depends on:** None
- **Evidence:** [docs/evidence/overhead-nameplate-stature-height.md](../../evidence/overhead-nameplate-stature-height.md) — §1, §4, §5

## Goal
Fix the 2x vertical Z-elevation scale bug in `IsometricCamera::world_to_screen`, `screen_to_world`, and `build_isometric_view_proj` so world-Z offsets project at legacy `represent3.dll` `0.5 * ((delta_z * 887) >> 9)` (`≈ 0.8662 * delta_z`) screen pixels. Keep 3D entity and `.3e` emitter mesh heights invariant at `1.0 * s * my_up`.

## STOP — report back, do not improvise, if:
- Any unrelated camera XY projection (`dx * scale`, `dy * 0.5 * scale`, `LOOKAT_Y_OFFSET = 80`) or `zoom_scale()` behavior would change.
- Changing `build_entity_world_transform` or `build_3e_world_transform_with_pivot` alters the projected screen pixel height of a 3D mesh vertex `(0, my_up, 0)` at `world.z = 0`.
- Updating `Z_ELEVATION_FACTOR` / `Z_ELEVATION_SHIFT` breaks external public API expectations — keep `Z_ELEVATION_FACTOR = 887` and `Z_ELEVATION_SHIFT = 9` intact (`ViewPortCoordToSpaceCoord` `0x1002a442`) and introduce `Z_ELEVATION_SCREEN_FACTOR`.
- Any test outside the listed targets asserts the old 2x `((delta_z * 887) >> 9)` screen-Y shift.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Verify `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` SHA-256 starts with `e34acfbe`; inspect `crates/jx2-render/src/coords.rs` (`Z_ELEVATION_FACTOR`, `world_to_screen`, `build_isometric_view_proj`, `screen_to_world`, `build_entity_world_transform`, `test_elevation_z_shift`), `crates/jx2-render/src/entity_pipeline.rs` (`test_isometric_view_proj_matches_world_to_screen`), `crates/jx2-screens/src/world_renderer.rs` (`build_3e_world_transform_with_pivot`), `crates/jx2-world/src/render_bridge.rs` (`is_overhead_potentially_visible`), and the test files in Step 3.

## Steps
### Step 1 — `crates/jx2-render/src/{coords.rs, lib.rs, entity_pipeline.rs}`, symbols `Z_ELEVATION_SCREEN_FACTOR`, `IsometricCamera::{world_to_screen, screen_to_world, build_isometric_view_proj}`, `build_entity_world_transform`
1. In `crates/jx2-render/src/coords.rs`, add and unconditionally re-export from `crates/jx2-render/src/lib.rs`:

```rust
/// Screen-Y elevation scale per world-Z unit (`0.5 * 887 / 512 = 887 / 1024 ≈ 0.86621094`).
/// See `docs/evidence/overhead-nameplate-stature-height.md` (`represent3.dll 0x10029f58`, `0x1002a442`).
pub const Z_ELEVATION_SCREEN_FACTOR: f32 =
    Z_ELEVATION_FACTOR as f32 / (1 << (Z_ELEVATION_SHIFT + 1)) as f32;
```

2. Update `IsometricCamera` and `build_entity_world_transform` in `crates/jx2-render/src/coords.rs` (including the `world_to_screen` doc comment):

```rust
// world_to_screen:
let elevation_world_y = ((delta_z * Z_ELEVATION_FACTOR) >> Z_ELEVATION_SHIFT) as f32;
let screen_y = center_y + ((dy - elevation_world_y) * 0.5) * scale;

// screen_to_world:
let elevation_world_y = ((delta_z * Z_ELEVATION_FACTOR) >> Z_ELEVATION_SHIFT) as f32;
let world_y = (cam_y as f64 + rel_y as f64 * 2.0 + elevation_world_y as f64).round() as i32;

// build_isometric_view_proj:
let elevation_factor = Z_ELEVATION_SCREEN_FACTOR; // 887.0 / 1024.0

// build_entity_world_transform:
let s_z = s / Z_ELEVATION_SCREEN_FACTOR;
```

3. Update the stale comment in `crates/jx2-render/src/entity_pipeline.rs` (`test_isometric_view_proj_matches_world_to_screen`) from `887.0 / 512.0` to `0.5 * ((z * 887) >> 9)` vs `z * Z_ELEVATION_SCREEN_FACTOR` (`887.0 / 1024.0`).
4. In `crates/jx2-render/src/coords.rs`, update `test_elevation_z_shift` to assert `ground.y - elevated.y == 443.5` (`delta_z = 512`, `zoom = 5500`) and add `test_screen_to_world_z_matches_represent3` (`world_y = cam_y + rel_y * 2.0 + ((z * 887) >> 9)`) and `test_entity_world_transform_preserves_screen_height` (`build_isometric_view_proj * build_entity_world_transform * (0, 100, 0, 1)` shifts screen Y by `-100.0 * (scale_pct / 100.0) * zoom_scale`).

Run: `cargo test -p jx2-render --lib`
Expect: all unit tests pass (including `coords::tests::*` and `test_isometric_view_proj_matches_world_to_screen`).

### Step 2 — `crates/jx2-screens/src/world_renderer.rs` (`build_3e_world_transform_with_pivot`) & `crates/jx2-world/src/render_bridge.rs` (`is_overhead_potentially_visible`)
1. In `crates/jx2-screens/src/world_renderer.rs` (`build_3e_world_transform_with_pivot`): import `Z_ELEVATION_SCREEN_FACTOR` (removing unused `Z_ELEVATION_FACTOR` / `Z_ELEVATION_SHIFT` imports) and set `let inv_elev = 1.0 / Z_ELEVATION_SCREEN_FACTOR;`.
2. In `crates/jx2-world/src/render_bridge.rs` (`is_overhead_potentially_visible`): replace `(887.0 / 512.0)` with `jx2_render::Z_ELEVATION_SCREEN_FACTOR` and update its comment.

### Step 3 — Update dependent test assertions across `jx2-world` and `jx2-screens`
1. `crates/jx2-world/tests/world_overhead_tests.rs` (`expected_iso_screen`): update to `let elev_world_y = ((delta_z * 887) >> 9) as f32;` and `cy + ((dy - elev_world_y) * 0.5) * scale`.
2. `crates/jx2-world/tests/world_visual_transform_tests.rs` (`dir64_world_transform_matches_movement_trig_and_elevation`): replace `Z_ELEVATION_FACTOR as f32 / (1 << Z_ELEVATION_SHIFT) as f32` with `Z_ELEVATION_SCREEN_FACTOR`.
3. `crates/jx2-screens/tests/skill_vfx_socket_tests.rs` (`build_3e_socket_world_transform_scales_by_060_and_places_at_hand_socket`): replace `Z_ELEVATION_FACTOR as f32 / (1 << Z_ELEVATION_SHIFT) as f32` with `Z_ELEVATION_SCREEN_FACTOR`.
4. `crates/jx2-screens/tests/world_overlays_seam_tests.rs` (`overlay_culling_handles_viewport_edge_boundaries_and_zoom`): update synthetic `stature_offset` from `60` to `130` (realistic player stature keeping `head.y` in `(500, 600)` at `1.0x` and `1.6x` zoom while `top_ring_id`'s `head.y < 0`) and update the two projection comments.

Run: `cargo test -p jx2-world --test world_overhead_tests --test world_visual_transform_tests` and `cargo test -p jx2-screens --test skill_vfx_socket_tests --test world_overlays_seam_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-render/src/map_data.rs` (`projected_mps_y = self.y1 - ((self.z1 * 887) >> 9)` is already in world-MPS-Y units).
- `WorldEntity::stature_offset` population or `人物类型.txt` / `特殊坐骑动作路径表.txt` wiring (`TASK-22-89B`).
- `LOOKAT_Y_OFFSET`, `DEFAULT_CAMERA_ZOOM`, `zoom_scale()`, `project_isometric_depth`, `Z_ELEVATION_FACTOR`, or `Z_ELEVATION_SHIFT` values.

## Done when
- [x] `IsometricCamera::world_to_screen`, `screen_to_world`, and `build_isometric_view_proj` project `delta_z = 512` at `zoom = 5500` to `443.5 px` (`0.5 * ((delta_z * 887) >> 9)`), and 3D entity / `.3e` meshes preserve `1.0 * s * my_up` screen pixel height.
- [x] Tests `test_elevation_z_shift`, `test_screen_to_world_z_matches_represent3`, `test_entity_world_transform_preserves_screen_height`, `test_isometric_view_proj_matches_world_to_screen`, `dir64_world_transform_matches_movement_trig_and_elevation`, `build_3e_socket_world_transform_scales_by_060_and_places_at_hand_socket`, `overhead_projection_tracks_camera_and_model_anchor`, and `overlay_culling_handles_viewport_edge_boundaries_and_zoom` pass (production callers: `IsometricCamera::{world_to_screen, screen_to_world, build_isometric_view_proj}`, `build_entity_world_transform`, `build_3e_world_transform_with_pivot`, `is_overhead_potentially_visible`).
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test shader_parity_tests --test map_render_integration`, `cargo test -p jx2-world --lib --test world_overhead_tests --test world_visual_transform_tests --test render_bridge_tests --test render_frame_reuse_tests --test position_reconciliation_tests`, and `cargo test -p jx2-screens --lib --test skill_vfx_socket_tests --test skill_vfx_3d_tests --test skill_vfx_parity_tests --test world_overlays_seam_tests --test stall_world_and_player_menu_tests --test viewport_left_click_tests --test world_tick_and_map_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --lib --test shader_parity_tests --test map_render_integration -- -D warnings`, `cargo clippy -p jx2-world --lib --test world_overhead_tests --test world_visual_transform_tests --test render_bridge_tests --test render_frame_reuse_tests --test position_reconciliation_tests -- -D warnings`, `cargo clippy -p jx2-screens --lib --test skill_vfx_socket_tests --test skill_vfx_3d_tests --test skill_vfx_parity_tests --test world_overlays_seam_tests --test stall_world_and_player_menu_tests --test viewport_left_click_tests --test world_tick_and_map_tests -- -D warnings`, `cargo check -p jx2-app`, and `cargo fmt -p jx2-render -p jx2-world -p jx2-screens -- --check`.
- [x] Sweep: `git grep -n -E "887\.0 / 512\.0|Z_ELEVATION_FACTOR.*Z_ELEVATION_SHIFT" crates/` returns only `coords.rs` (`Z_ELEVATION_SCREEN_FACTOR`, `world_to_screen`, `screen_to_world`) and `map_data.rs:564` (world-Y) — zero remaining 2x screen-Y sites.
- [x] No field/state is written without a production reader.

## Log (one line per work session, maximum 5)
- 2026-12-13: Architect — Created task from `represent3.dll` `0x10029d30`/`0x1002a401` disassembly and `coords.rs` audit.
- 2026-12-14: 4 Neon — Reviewed and refined task spec: aligned to `05_TASK_CREATION.md`, upgraded Complexity to Medium, added `Z_ELEVATION_SCREEN_FACTOR` re-export, `entity_pipeline.rs` comment, `world_overhead_tests.rs`/`world_overlays_seam_tests.rs` updates, and scoped Quality Gate §8 checks.
- 2026-12-14: 4 Neon — Implemented `Z_ELEVATION_SCREEN_FACTOR` (`887/1024`) parity across `IsometricCamera`, 3D/`.3e` transforms, overhead culling, and dependent tests (including `shader_parity_tests`); 230 passed, 0 failed; clippy/fmt/check/sweep clean.

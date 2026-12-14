# TASK-22-96A: Restore Uniform `(s, s, s)` Scale in `build_entity_world_transform` (`represent3.dll` Parity)

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1h — stop and re-plan before exceeding 2h
- **Complexity:** `[Complexity: Low]` (`Neon - Low`)
- **Depends on:** [TASK-22-89A](Task-22-89A.md)
- **Evidence:** [docs/evidence/monster-model-scale-and-bone-interp-distortion.md](../../evidence/monster-model-scale-and-bone-interp-distortion.md) — §1, §2; [docs/evidence/model-transform-mount-and-override.md](../../evidence/model-transform-mount-and-override.md)

## Goal
Eliminate the `+15.45%` vertical stretch and angle-dependent limb/weapon aspect distortion on 3D characters and monsters by removing the non-uniform `s_z = s / Z_ELEVATION_SCREEN_FACTOR` scaling in `build_entity_world_transform` (`crates/jx2-render/src/coords.rs`) so all three axes use uniform `s = (scale_pct / 100.0).max(0.01)`, matching `represent3.dll 0x1001ca9b..0x1001cb63` (`D3DXMatrixScaling(s, s, s)`).

## STOP — report back, do not improvise, if:
- Removing `s_z` causes overhead nameplates (`TASK-22-89A/B`) to collide with character heads — `IsometricCamera` Z-elevation projection (`Z_ELEVATION_SCREEN_FACTOR`) stays untouched and is independent of entity model scale; verify `overhead_stature_height_tests` still passes.
- Any production caller outside `crates/jx2-render/src/coords.rs` manually compensates for `1 / Z_ELEVATION_SCREEN_FACTOR` on entity model matrices — report before editing.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-render/src/coords.rs` around `build_entity_world_transform` (lines 469–490) and `test_entity_world_transform_preserves_screen_height` (lines 691–729).
3. Inspect `crates/jx2-world/tests/world_visual_transform_tests.rs` (lines 6, 208–259) and `crates/jx2-screens/tests/skill_vfx_socket_tests.rs` (lines 10, 241–270).

## Steps
### Step 1 — `crates/jx2-render/src/coords.rs` (`build_entity_world_transform` and unit tests)
1. Replace `build_entity_world_transform` with uniform `(s, s, s)` scaling:

```rust
/// Builds a 4x4 Direct3D row-major Model-to-World transformation matrix for a 3D entity
/// standing at `mps` with yaw angle `yaw_radians` (`0.0` = facing South / towards viewer)
/// and scale percentage `scale_pct` (e.g. `60.0` for standard character, `50.0` for NPC).
///
/// Applies uniform `(s, s, s)` scale matching `represent3.dll 0x1001ca9b..0x1001cb63`.
/// See docs/evidence/monster-model-scale-and-bone-interp-distortion.md.
pub fn build_entity_world_transform(
    mps: WorldMpsCoord,
    yaw_radians: f32,
    scale_pct: f32,
) -> [[f32; 4]; 4] {
    let s = (scale_pct / 100.0).max(0.01);
    let (sin_y, cos_y) = yaw_radians.sin_cos();

    [
        [s * cos_y, -s * sin_y, 0.0, 0.0],
        [0.0, 0.0, s, 0.0],
        [-s * sin_y, -s * cos_y, 0.0, 0.0],
        [mps.x as f32, mps.y as f32, mps.z as f32, 1.0],
    ]
}
```

2. Update `test_entity_world_transform_preserves_screen_height` (`coords.rs:720`): set `expected_dy = -100.0 * (scale_pct / 100.0) * Z_ELEVATION_SCREEN_FACTOR * cam.zoom_scale();` (and update assertion message to reflect isometric `cos(30°)` foreshortening).
3. Add `entity_world_transform_is_uniformly_scaled_and_orthogonal` across `dir in [0, 8, 16, 24, 32, 48]` (`yaw = -(dir as f32) * (std::f32::consts::PI / 32.0)`), asserting all 3 basis row lengths equal `s ± 1e-5`, pairwise dot products equal `0.0 ± 1e-5`, and `det(upper_left_3x3) == s.powi(3) ± 1e-5`.

Run: `cargo test -p jx2-render --lib coords`
Expect: all tests pass, 0 failed.

### Step 2 — Update Downstream Tests Expecting Legacy `s / Z_ELEVATION_SCREEN_FACTOR`
1. `crates/jx2-world/tests/world_visual_transform_tests.rs` (`dir64_world_transform_matches_movement_trig_and_elevation`, lines 6, 211–212): change `let expected_up_z = s / elev_factor;` to `let expected_up_z = s;` and remove the unused `Z_ELEVATION_SCREEN_FACTOR` import.
2. `crates/jx2-screens/tests/skill_vfx_socket_tests.rs` (`build_3e_socket_world_transform_scales_by_060_and_places_at_hand_socket`, lines 10, 243, 263): change `assert_approx(m[0][2], -0.60 / elev, 1e-4, "row0.z (-0.60 / elev)");` to `assert_approx(m[0][2], -0.60, 1e-4, "row0.z (-0.60)");`, remove `let elev = Z_ELEVATION_SCREEN_FACTOR;`, and remove the unused `Z_ELEVATION_SCREEN_FACTOR` import.

Run: `cargo test -p jx2-world --test world_visual_transform_tests --test overhead_stature_height_tests` and `cargo test -p jx2-screens --test skill_vfx_socket_tests --test world_gpu_composite_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `IsometricCamera::world_to_screen` / `build_isometric_view_proj` (`Z_ELEVATION_SCREEN_FACTOR` for world-to-screen projection from `TASK-22-89A` stays).
- `crates/jx2-screens/src/world_renderer.rs` (`build_3e_world_transform_with_pivot` line 1730 uses `1.0 / Z_ELEVATION_SCREEN_FACTOR` for unbound `.3e` VFX, not entity model transforms).
- `crates/jx2-render/src/model.rs` bone interpolation (owned by `TASK-22-96B`).
- `crates/jx2-world/src/visual_transform.rs` mount/override rules.

## Done when
- [x] `build_entity_world_transform` applies uniform `s = (scale_pct / 100.0).max(0.01)` to all three axes (no `/ Z_ELEVATION_SCREEN_FACTOR` vertical inflation).
- [x] Unit test `entity_world_transform_is_uniformly_scaled_and_orthogonal` passes across multiple facing angles (production callers: `entity_world_transform_with_offset -> build_entity_world_transform`, `RolePreviewRenderer`).
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test scene_pipeline_tests`, `cargo test -p jx2-world --test world_visual_transform_tests --test overhead_stature_height_tests`, and `cargo test -p jx2-screens --test skill_vfx_socket_tests --test world_gpu_composite_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --lib --test scene_pipeline_tests -- -D warnings`, `cargo clippy -p jx2-world --test world_visual_transform_tests --test overhead_stature_height_tests -- -D warnings`, `cargo clippy -p jx2-screens --test skill_vfx_socket_tests --test world_gpu_composite_tests -- -D warnings`, `cargo check -p jx2-app`, and `cargo fmt -p jx2-render -p jx2-world -p jx2-screens -- --check`.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-14: Architect — Created task from `represent3.dll 0x1001ca9b..0x1001cb63` uniform `D3DXMatrixScaling(s, s, s)` disassembly and `coords.rs:481` audit.
- 2026-12-14: 4 Neon — Restored uniform (s, s, s) scaling in `build_entity_world_transform`, added `entity_world_transform_is_uniformly_scaled_and_orthogonal`, updated downstream tests; 115 passed; clippy/check/fmt clean.

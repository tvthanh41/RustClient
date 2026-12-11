# TASK-22-64B: Load full-map `ObstacleGrid` in `WorldMapRuntime` (`Extracted_Map_%d.map` + `Region_C.dat` overlay) and preserve across region streaming

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 3h
- **Depends on:** [TASK-22-64A](Task-22-64A.md) (must be Completed)
- **Evidence:** [docs/evidence/minimap-input-and-fullmap-automove.md](../../evidence/minimap-input-and-fullmap-automove.md) (§2, §3 B2)

## Goal
Load `\maps\extracted_maps\Extracted_Map_{map_id}.map` into `world.obstacle_grid` on map entry in `WorldMapRuntime` (with `Region_C.dat` active-region overlay) and stop `update_focus_regions` from wiping full-map walkability down to the `7×7` window.

## STOP — report back, do not improvise, if:
- `Extracted_Map_{map_id}.map` bounds differ from `.wor` `[MAIN] rect` on any shipped map (log warning and fall back to `ObstacleGrid::from_active_region_grid`).
- Any test in `world_map_runtime_tests.rs` or `world_tick_and_map_tests.rs` assumes unloaded regions outside `7×7` are unwalkable.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TASK-22-64A` `ExtractedMap::parse` and `ObstacleGrid::{from_extracted_map, overlay_region}` are merged.

## Steps
### Step 1 — `crates/jx2-screens/src/world_map_runtime.rs`, symbols `load_map_if_changed` and `update_focus_regions`
1. Add helper `build_map_obstacle_grid(vfs: &VirtualFileSystem, map_id: u32, grid: &ActiveRegionGrid) -> ObstacleGrid`:
   - Try `vfs.read_file(&format!(r"\maps\extracted_maps\Extracted_Map_{map_id}.map"))` and `ExtractedMap::parse(&bytes)`.
   - On success (when `extracted.bounds == MapRegionRect::from_wor(grid.wor())`), start with `ObstacleGrid::from_extracted_map(&extracted)` and call `obstacle_grid.overlay_region(region)` for every `grid.active_regions()`.
   - Otherwise fall back to `ObstacleGrid::from_active_region_grid(grid)`.
2. Call `build_map_obstacle_grid(vfs, map_id, &grid)` in both map-load branches of `load_map_if_changed`.
3. In `update_focus_regions`, when `world.obstacle_grid` is `Some(ref mut existing)` and `existing.bounds() == Some(MapRegionRect::from_wor(grid.wor()))`, overlay newly active regions via `existing.overlay_region(region)` instead of replacing the entire grid with `ObstacleGrid::from_active_region_grid(grid)`.

### Step 2 — `crates/jx2-screens/tests/world_map_tests.rs`
Add tests verifying:
- Loading a synthetic `10×10` map with `Extracted_Map_{id}.map` + `7×7` `Region_C.dat` lets `request_automove` path from `(0, 0)` to region `(9, 9)` (outside the `7×7` active window).
- Calling `update_focus_regions` preserves full-map walkability outside the new `7×7` window while updating active `Region_C.dat` details inside it.

Run: `cargo test -p jx2-screens --test world_map_tests --test world_map_runtime_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/host.rs` & `minimap.rs` (owned by `TASK-22-64C`).

## Done when
- [x] `WorldMapRuntime::load_map_if_changed` populates full-map `ObstacleGrid` from `Extracted_Map_{map_id}.map` + `Region_C.dat` overlay (`crates/jx2-screens/src/world_map_runtime.rs`).
- [x] `WorldMapRuntime::update_focus_regions` overlays active regions without discarding full-map walkability.
- [x] Tests in `world_map_tests` pass (production caller: `ScreenHost::tick -> WorldMapRuntime::{load_map_if_changed, update_focus_regions}`).
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test world_map_tests --test world_map_runtime_tests --test minimap_radar_tests --test world_tick_and_map_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test world_map_tests --test world_map_runtime_tests --test minimap_radar_tests --test world_tick_and_map_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Loaded full-map `Extracted_Map_{map_id}.map` + `Region_C.dat` overlay via `build_map_obstacle_grid` in `WorldMapRuntime::load_map_if_changed`, preserved full-map walkability across `update_focus_regions` streaming, and added 3 synthetic 10x10 tests in `world_map_tests.rs`; tests 76 passed; clippy/fmt clean.
- 2026-12-11: 4 Neon — fix iteration 1: strengthened `extracted_map_bounds_mismatch_falls_back_to_active_region_grid` with fallback-specific `.wor` bounds, `(4, 4)` region absence, and `(4, 4)` automove assertions; tests 76 passed.

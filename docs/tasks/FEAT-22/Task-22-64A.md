# TASK-22-64A: Parse full-map `Extracted_Map_%d.map` RLE walkability (`U-12-1`) and raise A\* clamp/expansion budgets in `jx2-nav`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** [TASK-22-60B](Task-22-60B.md) (must be Completed)
- **Evidence:** [docs/evidence/minimap-input-and-fullmap-automove.md](../../evidence/minimap-input-and-fullmap-automove.md) (§2, §3 B2–B3)

## Goal
Resolve `U-12-1` by decoding `\maps\extracted_maps\Extracted_Map_%d.map` into a full-map `ObstacleGrid` (`ObstacleGrid::from_extracted_map` + `overlay_region`), and raise `AStarConfig::default()` `clamp_radius` and `max_expansions` so full-city minimap clicks path reliably.

## STOP — report back, do not improvise, if:
- Real `.map` fixtures in `maps.pak` fail `ExtractedMap::parse` due to an unexpected byte count or extra trailing section offset.
- Raising `AStarConfig::default().clamp_radius` or `max_expansions` breaks any existing assertion in `astar_pathfinding_tests` or `automove_tests`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Read `crates/jx2-nav/src/astar.rs` (`AStarConfig::default`, `clamp_endpoint`) and `crates/jx2-nav/src/obstacle.rs`.

## Steps
### Step 1 — NEW `crates/jx2-nav/src/extracted_map.rs` & `crates/jx2-nav/src/lib.rs`
Create `ExtractedMap`:
```rust
/// Parsed `\maps\extracted_maps\Extracted_Map_%d.map` grid (`0x005f8020`, `0x005f7610`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedMap {
    pub budget_scale: i32,
    pub bounds: MapRegionRect,
    pub width: i32,
    pub height: i32,
    /// Row/column lookup (`walkable[gx * height + gy] == true` when RLE `val >= 0`).
    pub walkable: Vec<bool>,
}
```
Implement `ExtractedMap::parse(bytes: &[u8]) -> Result<Self, NavError>`: read 20-byte little-endian header `[budget_scale, left, top, right, bottom]`, compute `width = (right - left + 1) * 16` and `height = (bottom - top + 1) * 32`, iterate `idx = 0..(width * height)` over little-endian `i16` values (`val < 0` skips `(-val)` blocked cells; `val >= 0` marks `walkable[idx] = true` in column-major order `gx = idx / height`, `gy = idx % height`). Export `pub use extracted_map::ExtractedMap;` in `crates/jx2-nav/src/lib.rs`.

### Step 2 — `crates/jx2-nav/src/obstacle.rs`, symbols `ObstacleGrid::{from_extracted_map, overlay_region}`
1. `ObstacleGrid::from_extracted_map(map: &ExtractedMap) -> Self`: creates bounded `ObstacleGrid` covering every region in `map.bounds`; marks each walkable cell `0x00` (`Clear`) and each blocked cell `0x01` (`Blocked(ObstacleKind::Barrier)` or non-zero static block).
2. `ObstacleGrid::overlay_region(&mut self, region: &RegionData)`: inserts/replaces the exact `Region_C.dat` obstacle bits for an active streamed region onto the full-map grid (preserving jumpable/projectile/sub-cell detail locally).

### Step 3 — `crates/jx2-nav/src/astar.rs`, symbols `AStarConfig::default` and `clamp_endpoint`
Set `AStarConfig::default()` to `clamp_radius: 6` (covering `±192` MPS / ~2–3 minimap pixels on `252×252` `MapRect`) and `max_expansions: 256_000` (sufficient for `624×768` Biện Kinh city paths), and update `clamp_endpoint` to return the nearest Euclidean-distance walkable cell within `clamp_radius`.

### Step 4 — `crates/jx2-nav/tests/obstacle_grid_tests.rs` & `crates/jx2-nav/tests/astar_pathfinding_tests.rs`
Add tests for column-major RLE `ExtractedMap::parse` (`val < 0` runs + `val >= 0` cells), `ObstacleGrid::from_extracted_map` + `overlay_region`, and `clamp_radius = 6` nearest-cell clamping.

Run: `cargo test -p jx2-nav --lib --test obstacle_grid_tests --test astar_pathfinding_tests --test automove_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/world_map_runtime.rs` (owned by `TASK-22-64B`).

## Done when
- [x] `ExtractedMap::parse` decodes 20-byte header + column-major `i16` RLE stream (`crates/jx2-nav/src/extracted_map.rs`).
- [x] `ObstacleGrid::from_extracted_map` and `ObstacleGrid::overlay_region` exist (`crates/jx2-nav/src/obstacle.rs`) and `AStarConfig::default()` uses `clamp_radius = 6`, `max_expansions = 256_000`.
- [x] `obstacle_grid_tests`, `astar_pathfinding_tests`, and `automove_tests` pass (`cargo test -p jx2-nav --lib --test obstacle_grid_tests --test astar_pathfinding_tests --test automove_tests`).
- [x] Scoped lint & format clean: `cargo clippy -p jx2-nav --lib --test obstacle_grid_tests --test astar_pathfinding_tests --test automove_tests -- -D warnings` and `cargo fmt -p jx2-nav -- --check`.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Implemented ExtractedMap::parse (20-byte header + column-major i16 RLE), ObstacleGrid::{from_extracted_map, overlay_region}, raised AStarConfig::default() to clamp_radius=6 / max_expansions=256_000, and added unit + real-asset maps.pak tests; tests 25 passed; clippy/fmt clean.
- 2026-12-11: 4 Neon — fix iteration 1: updated test_real_asset_extracted_map_parse_and_fullmap_astar to run multi-region A* between distinct reachable Map 200 cells (asserting waypoints.len() > 1, expansions > 0, and endpoints) and cross-check Map 100 .wor bounds and Region_C.dat column-major alignment; tests 25 passed

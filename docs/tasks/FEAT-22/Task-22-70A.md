# TASK-22-70A: Precompute terrain `TileAtlasKey`, cull regions/tiles before sorting, and cache missing tiles

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** [TASK-22-68B](Task-22-68B.md) (must be Completed)
- **Evidence:** [docs/evidence/render-and-frame-performance-audit.md](../../evidence/render-and-frame-performance-audit.md) — §1 Item #6 (`TerrainBatchBuilder` 49-region hash/sort before culling & missing-tile re-reads)

## Goal
Eliminate ~5,000–8,000 per-frame path hashes, two full object sorts across all 49 active regions, and repeated missing-`.spr` PAK probes by precomputing `TileAtlasKey` on `Region_C.dat` parse, culling at region and tile level prior to atlas lookup/sorting, reusing scratch `Vec`s, and caching missing tile keys.

## STOP — report back, do not improvise, if:
- Coarse region-level frustum culling clips tall `BuildinObjectRef` sprites overhanging from adjacent regions (include a generous vertical/horizontal overhang padding of at least `512` px beyond region bounds).
- `GroundTileRef` / `GroundObjectRef` / `BuildinObjectRef` struct fields are constructed verbatim in external integration tests without helper constructors (`Default` or `new` helper updates needed).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `GroundTileRef`/`GroundObjectRef`/`BuildinObjectRef` (`crates/jx2-render/src/map_data.rs`), `TerrainBatchBuilder::build_visible_quads` (`crates/jx2-render/src/terrain.rs`), `TerrainTextureAtlas` (`crates/jx2-render/src/atlas.rs`), and `sync_region_textures_to_atlas_opt` (`crates/jx2-render/src/scene.rs`).

## Steps
### Step 1 — `crates/jx2-render/src/map_data.rs`, symbols `GroundTileRef`, `GroundObjectRef`, `BuildinObjectRef`
1. Precompute `atlas_key: TileAtlasKey` once when parsing `Region_C.dat` (and in any constructor/helper) instead of re-hashing `spr_path_bytes` every frame.

### Step 2 — `crates/jx2-render/src/terrain.rs`, symbol `TerrainBatchBuilder::build_visible_quads`
1. Add coarse region-level viewport culling (projected region AABB + `512` px overhang margin) before iterating tiles/objects.
2. Perform per-tile/per-object viewport culling **before** `atlas.packer().get(&key)` and **before** sorting; reuse scratch `Vec`s stored on `TerrainBatchBuilder` instead of allocating `all_ground_objs` and `all_buildin_objs` every frame.

### Step 3 — `crates/jx2-render/src/atlas.rs` & `crates/jx2-render/src/scene.rs`, symbols `TerrainTextureAtlas`, `sync_region_textures_to_atlas_opt`
1. Add `missing_tiles: HashSet<TileAtlasKey>` negative cache on `TerrainTextureAtlas` (cleared on `clear()` / map change) and consult/populate it in `sync_region_textures_to_atlas_opt`.

Run: `cargo test -p jx2-render --test map_data_tests --test terrain_tests --test atlas_tests --test map_render_integration`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/` (world map runtime & composite renderer are unchanged).

## Done when
- [x] `TileAtlasKey` is precomputed once on `Region_C.dat` parse (`crates/jx2-render/src/map_data.rs`).
- [x] `TerrainBatchBuilder` culls regions and tiles before atlas lookups and sorting with zero per-frame `Vec` allocations (`terrain.rs`), and `TerrainTextureAtlas` negatively caches missing `.spr` keys (`atlas.rs`, `scene.rs`).
- [x] Scoped tests pass: `cargo test -p jx2-render --test map_data_tests --test terrain_tests --test atlas_tests --test map_render_integration`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --test map_data_tests --test terrain_tests --test atlas_tests --test map_render_integration -- -D warnings` and `cargo fmt -p jx2-render -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Precomputed `TileAtlasKey` on `GroundTileRef`/`GroundObjectRef`/`BuildinObjectRef` (with `GroundTileRef::new`), added coarse region + pre-lookup/pre-sort viewport culling and scratch `Vec` reuse on `TerrainBatchBuilder`, and added `missing_tiles` negative cache on `TerrainTextureAtlas`/`sync_region_textures_to_atlas_opt`; tests 26 passed; clippy/fmt clean.
- 2026-12-12: 4 Neon — fix iteration 1: strengthened `test_missing_non_ground_tiles_negatively_cached_and_cleared_on_reset` to prove negative-cache short-circuit against a VFS containing the missing sprites and upload after `clear()`; tests 26 passed

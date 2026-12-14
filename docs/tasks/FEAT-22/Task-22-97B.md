# TASK-22-97B: Align Compact & Regional Minimap Origin, Edge Clamping, Entity Dots & Click Projection

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 3h
- **Complexity:** `[Complexity: Medium]` (`Neon - Medium`)
- **Depends on:** [TASK-22-97A](Task-22-97A.md)
- **Evidence:** [docs/evidence/minimap-origin-mapltregionindex-and-bounds.md](../../evidence/minimap-origin-mapltregionindex-and-bounds.md) — §1, §2, §3, §4

## Goal
Fix minimap misalignment across the compact radar (`KUiMiniMap` `0xa1b1d57c` / `MapRect`) and regional map (`0x7d4f1e51`) by anchoring JPEG pixel projection to `MapLTRegionIndex` (falling back to `.wor` `rect_left/top` only when `.ini` is absent), clamping compact minimap focus to `*24.jpg` bounds, and projecting entities and click-to-move through the same clamped viewport (`z_unpacked.exe 0x005dc147..0x005dd350`).

## STOP — report back, do not improvise, if:
- Any literal anchor symbol in `minimap.rs`, `world_map.rs`, or `host.rs` does not match the current code.
- `radar_metadata_follows_map_changes` fails its no-`borrow_mut`-on-cache-hit invariant after extracting `resolve_radar_meta`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation` with `TASK-22-97A` completed.
2. Inspect `crates/jx2-screens/src/minimap.rs` (`RadarMapOverlay`, `compute_minimap_radar_crop`, `screen_to_mps_compact_minimap`, `draw_legacy_minimap_overlay`, `draw_minimap`, `draw_minimap_entities`, `#[cfg(test)] mod tests`).
3. Inspect `crates/jx2-screens/src/world_map.rs` (`WorldMapOverlay::draw_markers`, `draw_legacy_regional_map_overlay`) and `crates/jx2-screens/src/host.rs` (`7900-8060`, `11394-11440`).
4. Inspect `crates/jx2-screens/tests/minimap_radar_tests.rs` (lines `487-545`) and `crates/jx2-screens/tests/world_map_tests.rs`.

## Steps
### Step 1 — `crates/jx2-screens/src/minimap.rs`: Origin, Edge Clamping, Entities & Click Projection
1. Add `pub lt_region: Option<(i32, i32)>` to `RadarMapOverlay<'a>`.
2. Add `minimap_origin_mps`, `minimap_jpg_mps_bounds`, and `RadarCrop::entity_to_panel`:

```rust
pub(crate) fn minimap_origin_mps(lt_region: Option<(i32, i32)>, wor: &WorFile) -> (f64, f64) {
    let (rx, ry) = lt_region.unwrap_or((wor.rect_left, wor.rect_top));
    (f64::from(rx) * 512.0, f64::from(ry) * 1024.0)
}

pub(crate) fn minimap_jpg_mps_bounds(
    lt_region: Option<(i32, i32)>,
    wor: Option<&WorFile>,
    jpg_size: (u32, u32),
) -> Option<((i32, i32), (i32, i32))> {
    let (rx, ry) = lt_region.or_else(|| wor.map(|w| (w.rect_left, w.rect_top)))?;
    let min_x = rx.checked_mul(jx2_render::coords::REGION_MPS_WIDTH)?;
    let min_y = ry.checked_mul(jx2_render::coords::REGION_MPS_HEIGHT)?;
    let max_x = min_x.checked_add(i32::try_from(jpg_size.0).ok()?.checked_mul(16)?)?;
    let max_y = min_y.checked_add(i32::try_from(jpg_size.1).ok()?.checked_mul(32)?)?;
    (max_x > min_x && max_y > min_y).then_some(((min_x, min_y), (max_x, max_y)))
}
```

```rust
impl RadarCrop {
    pub(crate) fn entity_to_panel(&self, origin_mps: (f64, f64), mps: (f32, f32)) -> Option<PointI> {
        if !mps.0.is_finite() || !mps.1.is_finite() {
            return None;
        }
        let px = ((f64::from(mps.0) - origin_mps.0) * f64::from(MINIMAP_PX_PER_MPS_X)).round();
        let py = ((f64::from(mps.1) - origin_mps.1) * f64::from(MINIMAP_PX_PER_MPS_Y)).round();
        if !px.is_finite()
            || !py.is_finite()
            || px < f64::from(i32::MIN / 2)
            || px > f64::from(i32::MAX / 2)
            || py < f64::from(i32::MIN / 2)
            || py > f64::from(i32::MAX / 2)
        {
            return None;
        }
        Some(PointI::new(
            self.dst.x + px as i32 - self.src.x,
            self.dst.y + py as i32 - self.src.y,
        ))
    }
}
```

3. Update `compute_minimap_radar_crop(panel: RectI, local_mps: (f32, f32), wor: &WorFile, lt_region: Option<(i32, i32)>, jpg_size: (u32, u32)) -> Option<RadarCrop>`:
   - Compute `(origin_x, origin_y) = minimap_origin_mps(lt_region, wor)` and `(player_px_x, player_px_y)`.
   - Clamp each axis independently (`z_unpacked.exe 0x005dc147..0x005dc542`): when `jpg_w >= panel.width`, `src_x = (player_px_x as i32).saturating_sub(panel.width / 2).clamp(0, jpg_w - panel.width)`, `src_w = panel.width`, `dst_x = panel.x`; when `jpg_w < panel.width`, `src_x = 0`, `src_w = jpg_w`, `dst_x = panel.x + (panel.width - jpg_w) / 2` (same for Y with `jpg_h` and `panel.height`).
   - `src = RectI::new(src_x, src_y, src_w, src_h)` and `dst = RectI::new(dst_x, dst_y, src_w, src_h).intersect(&panel)`; return `None` if either is empty.
4. Update `draw_legacy_minimap_overlay` and `draw_minimap_entities(session: &GameSession, panel: RectI, active_crop: Option<(RadarCrop, (f64, f64))>, list: &mut DrawList)` (passing `None` from `draw_minimap`):
   - When `Some((crop, origin_mps))`, project both NPCs and the local player via `crop.entity_to_panel(origin_mps, mps)`, skipping any entity (including local player) if `!panel.contains(point)` before calling `push_quad`.
   - When `None` (no JPEG), preserve the existing `panel.center() + (mps - local_mps) * scale` logic.
5. Update `screen_to_mps_compact_minimap(point: PointI, panel: RectI, local_mps: (f32, f32), wor: &WorFile, lt_region: Option<(i32, i32)>, jpg_size: Option<(u32, u32)>) -> Option<WorldMpsCoord>`:
   - When `jpg_size` is `Some(size)` and `compute_minimap_radar_crop(panel, local_mps, wor, lt_region, size)` returns `Some(crop)`: if `!crop.dst.contains(point)` return `None`; else compute `(rx, ry) = lt_region.unwrap_or((wor.rect_left, wor.rect_top))`, `mps_x = (i64::from(rx) * 512 + i64::from(point.x - crop.dst.x + crop.src.x) * 16).clamp(i64::from(min_x), i64::from(max_x)) as i32`, `mps_y = (i64::from(ry) * 1024 + i64::from(point.y - crop.dst.y + crop.src.y) * 32).clamp(i64::from(min_y), i64::from(max_y)) as i32`.
   - When `jpg_size` is `None`, preserve the existing centered fallback formula.
6. Update the 6 existing calls in `minimap.rs` (`screen_to_mps_compact_minimap_inverts_radar_scale_and_clamps`) to pass `None, None`, and add unit tests in `minimap.rs` (`#[cfg(test)] mod tests`) covering Map 116 origin delta (`+64 px`), edge-clamped `entity_to_panel` + `screen_to_mps_compact_minimap` round-trip, small-map (`jpg < panel`) margin click returning `None`, and `minimap_jpg_mps_bounds`.

Run: `cargo test -p jx2-screens --lib minimap`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-screens/src/world_map.rs` & `crates/jx2-screens/src/host.rs`: Regional Bounds & Metadata Helper
1. In `world_map.rs`, add `WorldMapOverlay::draw_markers_with_bounds(&self, session: &GameSession, panel: RectI, mps_bounds: ((i32, i32), (i32, i32)), list: &mut DrawList)` and have `draw_markers` delegate to it using `session.active_map_mps_bounds()`.
2. In `draw_legacy_regional_map_overlay`, when the `*24.jpg` quad is emitted (`jpg_w > 0 && jpg_h > 0 && wor.region_width() > 0 && wor.region_height() > 0`) and `minimap_jpg_mps_bounds(radar.lt_region, Some(wor), (jpg_w, jpg_h))` returns `Some(jpg_bounds)`, call `overlay.draw_markers_with_bounds(session, panel, jpg_bounds, &mut radar_overlay)`; otherwise fall back to `overlay.draw_markers(session, panel, &mut radar_overlay)`.
3. In `host.rs`:
   - Extract `fn resolve_radar_meta(pak_source: Option<&Rc<RefCell<PakSpriteSource>>>, world: &WorldItems) -> (Option<u32>, Option<(u32, u32)>)` from lines `11395-11434` (preserving the `cached_radar_meta` cache-hit guarantee with zero `pak_source.borrow_mut()` on hit).
   - At `RadarMapOverlay { ... }` (~line `11435`), populate `lt_region: world.map_runtime.minimap_lt_region()`.
   - Regional click-to-move (`lines 7929-7935`): only when `legacy_regional_panel.is_some()`, resolve `(jpg_hash, jpg_size) = resolve_radar_meta(self.pak_source.as_ref(), world)` and prefer `jpg_hash.and(jpg_size).and_then(|size| crate::minimap::minimap_jpg_mps_bounds(world.map_runtime.minimap_lt_region(), world.map_runtime.active_wor(), size))`, falling back to `session.active_map_mps_bounds()` -> `wor_mps_bounds`.
   - Compact click-to-move (`lines 8022-8025`): resolve `(_, jpg_size) = resolve_radar_meta(self.pak_source.as_ref(), world)` and pass `world.map_runtime.minimap_lt_region(), jpg_size` to `screen_to_mps_compact_minimap`.

Run: `cargo test -p jx2-screens --test minimap_tests`
Expect: all tests pass, 0 failed.

### Step 3 — Seam & Regression Tests (`crates/jx2-screens/tests/minimap_radar_tests.rs`, `world_map_tests.rs`)
Note: `mod minimap;` and `mod world_map;` are private in `crates/jx2-screens/src/lib.rs`, so integration tests drive via `ScreenHost` (`draw_list` + `handle_input` + `world_map_runtime`).
1. In `crates/jx2-screens/tests/minimap_radar_tests.rs`, update sections 3 & 4 of `minimap_radar_emits_edge_clamped_crop_1_16_by_1_32_scale_and_splices_before_coords` (lines `487-544`) from old inward-shifted `dst` assertions to clamped viewport assertions: `tl_src == RectI::new(0, 0, map_rect.width, map_rect.height)`, `tl_quad.dst == map_rect`, local dot centered at `(map_rect.x + 10, map_rect.y + 12)`; and `br_src == RectI::new(jpg_w - map_rect.width, jpg_h - map_rect.height, map_rect.width, map_rect.height)`, `br_quad.dst == map_rect`, local dot centered at `(map_rect.right() - 10, map_rect.bottom() - 12)`.
2. In `minimap_radar_tests.rs`, add `map_116_compact_minimap_aligns_lt_region_crop_entities_and_edge_click`: tests Map 116 (`Vương Mẫu động-3`, `.wor 98,92,111,105`, `.ini 96,92`, `576×480` JPG, player at `203/196` = `(51968, 100352)`) via `ScreenHost`, verifying `+64 px` X crop correction, aligned player + NPC dots, and clamped-edge click round-trip (`C2sNpcCommandSync` / `txtFlagPos`).
3. In `crates/jx2-screens/tests/world_map_tests.rs`, add `map_116_regional_map_markers_and_click_use_jpg_mps_bounds`: opens `0x7d4f1e51` on Map 116 geometry and verifies player marker position and click-to-move destination both use `[96*512..96*512+576*16) × [92*1024..92*1024+480*32)` rather than `.wor` `[98..112) × [92..106)`.

Run: `cargo test -p jx2-screens --test minimap_radar_tests --test minimap_tests --test world_map_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `GameSession::active_map_mps_bounds` (`crates/jx2-app/src/game_session.rs`) — navigation/obstacle queries stay anchored to `ObstacleGrid`.
- Terrain streaming or `clamp_mps_to_wor` in `WorldMapRuntime`.

## Done when
- [x] Compact minimap crop, entity dots, and click-to-move all share `MapLTRegionIndex` origin and JPEG edge clamping (`z_unpacked.exe 0x005dc147..0x005dd350`).
- [x] Regional map (`0x7d4f1e51`) markers and click-to-move use `minimap_jpg_mps_bounds` matching the stretched `*24.jpg`.
- [x] Map 116 (`Vương Mẫu động-3`), edge-clamping round-trip, and regional map mismatch tests pass.
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib` and `cargo test -p jx2-screens --test minimap_radar_tests --test minimap_tests --test world_map_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test minimap_radar_tests --test minimap_tests --test world_map_tests -- -D warnings`, `cargo check -p jx2-client`, and `cargo fmt -p jx2-screens -- --check`.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-14: Architect — Created and reviewed task from `z_unpacked.exe 0x005dc147..0x005dd350` disassembly, 663-map PAK census, and Map 116 (`203/196`) screenshot audit.
- 2026-12-14: 4 Neon — Aligned compact & regional minimap origin to MapLTRegionIndex, clamped compact crop/entity/click projection to *24.jpg bounds, extracted resolve_radar_meta, and added Map 116 & edge-clamping unit/seam tests; tests 81 passed; clippy/fmt clean.

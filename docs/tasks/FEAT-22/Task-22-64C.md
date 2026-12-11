# TASK-22-64C: Unblock world movement outside non-modal minimap bounds and wire compact & regional minimap click-to-automove in `ScreenHost`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3.5h
- **Depends on:** [TASK-22-64B](Task-22-64B.md) (must be Completed)
- **Evidence:** [docs/evidence/minimap-input-and-fullmap-automove.md](../../evidence/minimap-input-and-fullmap-automove.md) (§1, §3 A, B1, B4)

## Goal
Stop blocking world click-to-move, hold-move, right-click, wheel-zoom, and hover outside the non-modal minimap bounds, and wire both compact (`0xa1b1d57c`) and expanded (`0x7d4f1e51`) minimap `MapRect` clicks to `start_cross_map_auto_move`.

## STOP — report back, do not improvise, if:
- `LEGACY_WORLD_MAP_HASH` (`0xbeade0c7`, `G` full-screen `800×600`) needs separate handling — remember `0xbeade0c7` already covers `800×600` in `DawnUiShell::is_input_consumed_at(pointer)`.
- Any `world_map.is_open()` gate check is missed outside the 8 sites in `host.rs` (`rg "world_map\.is_open" crates/jx2-screens/src/`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TASK-22-64B` full-map `ObstacleGrid` loading is present.

## Steps
### Step 1 — `crates/jx2-screens/src/minimap.rs`, new `screen_to_mps_compact_minimap`
Add exact inverse of `compute_minimap_radar_crop` (`0x0068235d..0x006823e9`):
```rust
/// Converts a click `point` inside compact minimap `MapRect` (`panel`) into world MPS.
pub(crate) fn screen_to_mps_compact_minimap(
    point: PointI,
    panel: RectI,
    local_mps: (f32, f32),
    wor: &WorFile,
) -> Option<WorldMpsCoord>
```
Compute `dx = point.x - (panel.x + panel.width / 2)`, `dy = point.y - (panel.y + panel.height / 2)`, map `mps_x = (local_mps.0 + dx as f32 / MINIMAP_PX_PER_MPS_X).round() as i32` and `mps_y = (local_mps.1 + dy as f32 / MINIMAP_PX_PER_MPS_Y).round() as i32`, clamped to `wor` MPS bounds.

### Step 2 — `crates/jx2-screens/src/host.rs`, world-input gates and minimap click handlers
1. Add helper `is_pointer_blocked_by_synthetic_map(shell: &DawnUiShell, world: &WorldItems, pointer: PointI) -> bool`: returns `true` only when `world.world_map.is_open()` AND `LEGACY_REGIONAL_MAP_HASH` is NOT open AND `WorldMapOverlay::panel_rect(shell.viewport()).contains(pointer)`.
2. Replace all 8 `!world.world_map.is_open()` / `world.world_map.is_open()` gates at `host.rs:475, 5751, 7638, 7728, 7902, 7945, 8032, 10545` so clicks/hovers outside `0x7d4f1e51` (and outside `WorldMapOverlay::panel_rect`) pass through to world click-to-move, left-hold move, right-click cast, wheel zoom, and hover. (Keep `WorldMapOverlay::panel_rect` blocking clicks inside itself.)
3. In the `MouseDown::Left` minimap block (`host.rs:7442-7522`):
   - Handle `LEGACY_MINIMAP_HASH` (`0xa1b1d57c`) when `MapRect` contains `pointer` and not hitting a button (`btnLargeMap` etc.): project via `screen_to_mps_compact_minimap`, call `start_cross_map_auto_move`, update `world.world_map.set_last_dest`, cancel drag capture, and log `tracing::debug!` if `Err`.
   - On `LEGACY_REGIONAL_MAP_HASH` (`0x7d4f1e51`) click: call `screen.tree.cancel_drag_and_capture()`, fall back to `map_runtime.active_wor()` MPS bounds if `active_map_mps_bounds()` is `None`, and log `tracing::debug!` on `Err` instead of silent swallow.

### Step 3 — `crates/jx2-screens/tests/world_map_tests.rs` & `crates/jx2-screens/tests/minimap_radar_tests.rs`
1. Update `world_map_tests.rs:270-285` (`tab_map_projects_click_to_automove`) so clicking **outside** the open minimap/regional panel triggers world click-to-move (`C2S 0x23`), while clicking **inside** `MapRect` triggers auto-move (`C2S 0x23`) and sets `last_dest`.
2. Add tests in `minimap_radar_tests.rs` verifying compact `0xa1b1d57c` `MapRect` click emits `C2S 0x23` auto-move and clicking outside `0x7d4f1e51` moves the character.

Run: `cargo test -p jx2-screens --test world_map_tests --test minimap_radar_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-ui/src/shell/mod.rs` (already routes non-modal windows properly).

## Done when
- [x] Clicking outside `0xa1b1d57c` or `0x7d4f1e51` reaches world click-to-move, hold-move, right-click, wheel-zoom, and hover (`crates/jx2-screens/src/host.rs`).
- [x] Clicking `MapRect` on both compact `0xa1b1d57c` and expanded `0x7d4f1e51` starts auto-pathing (`start_cross_map_auto_move` -> `C2S 0x23`) and sets `last_dest`.
- [x] `world_map_tests` and `minimap_radar_tests` pass (`cargo test -p jx2-screens --lib --test world_map_tests --test minimap_radar_tests --test viewport_left_click_tests --test viewport_right_and_zoom_tests`).
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test world_map_tests --test minimap_radar_tests --test viewport_left_click_tests --test viewport_right_and_zoom_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`.
- [x] Sweep: `world_map\.is_open` in `crates/jx2-screens/src/host.rs` only gates fallback `WorldMapOverlay` bounds and drawing, never the full viewport.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Added `screen_to_mps_compact_minimap`, replaced 8 full-viewport `world_map.is_open()` gates with `is_pointer_blocked_by_synthetic_map`, wired compact (`0xa1b1d57c`) and regional (`0x7d4f1e51`) minimap `MapRect` clicks to `start_cross_map_auto_move` with drag-cancel/`.wor`-bounds fallback/debug logging, and updated/added tests; tests 77 passed (41 lib + 7 world_map + 7 minimap_radar + 12 viewport_left_click + 10 viewport_right_and_zoom); clippy/fmt clean
- 2026-12-11: 4 Neon — fix iteration 1: guarded regional (`0x7d4f1e51`) and compact (`0xa1b1d57c`) minimap `MouseDown::Left` handlers with `!had_modal` and pre-handler `initial_topmost_hit_screen_hash` to block post-close click-through, added regression test in `world_map_tests.rs`; tests 78 passed

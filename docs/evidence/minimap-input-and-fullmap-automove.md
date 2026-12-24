# Evidence: Minimap Non-Modal Input & Full-Map `Extracted_Map_%d.map` AutoMove

- **Binary & Corpus:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\maps.pak` (`122` `Extracted_Map_*.map` files)
- **Date:** 2026-12-11
- **Confidence:** `observed` (`objdump -d -M intel` disassembly + Rust source inspection)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  objdump -d -M intel --start-address=0x006822e0 --stop-address=0x006823f9 $exe
  objdump -d -M intel --start-address=0x0067fc00 --stop-address=0x0067fc5c $exe
  objdump -d -M intel --start-address=0x006802b0 --stop-address=0x0068031f $exe
  objdump -d -M intel --start-address=0x005f5cb0 --stop-address=0x005f5d1f $exe
  objdump -d -M intel --start-address=0x005f75b5 --stop-address=0x005f76a7 $exe
  objdump -d -M intel --start-address=0x005f8020 --stop-address=0x005f816d $exe
  ```
- **Used by:** [TASK-22-64A](../tasks/FEAT-22/Task-22-64A.md), [TASK-22-64B](../tasks/FEAT-22/Task-22-64B.md), [TASK-22-64C](../tasks/FEAT-22/Task-22-64C.md), R-14, TASK-12-07-01, TASK-12-07-02, TASK-15-45-01, TASK-15-45-02, TASK-15-45-03

---

## 1. Legacy `KUiMiniMap` Non-Modal Input & Click-to-AutoMove

- `KUiMiniMap` (`0xa1b1_d57c` compact `150×170`, `0x7d4f_1e51` expanded `274×294`) is non-modal; clicks outside its bounds fall through to world viewport movement.
- **`KUiMiniMap::WndProc` (`0x006822e0..0x006823f9`) & `0x0067fc00..0x0067fc5a`:**
  - On `WM_LBUTTONDOWN` inside `MapRect` (when `!Alt` and flag bit 1 clear), transforms local pixel coords via `0x006802b0` (`0x0088f3f8 = 0.0625`, `0x008750f8 = 16.0` MPS_X/px, `0x00888710 = 32.0` MPS_Y/px) and calls `KCoreShell::ProcessInput(op=0x33, &{map_id, mps_x, mps_y, 0}, 0)` to start `KPlayerAutoMove`.

---

## 2. `U-12-1` Resolved — `Extracted_Map_%d.map` Binary Format

Disassembly of `0x005f8020..0x005f816d`, `0x005f5cb0..0x005f5d1f`, and `0x005f75b5..0x005f76a7` establishes the full `Extracted_Map_%d.map` layout (complementing [`automove-astar-and-crossmap-pathfinder.md`](automove-astar-and-crossmap-pathfinder.md) §2):

1. **Header (20 bytes, 5 little-endian `i32`s):** `[budget_scale, left, top, right, bottom]`.
2. **Grid dimensions (`0x005f5ce0..0x005f5d14`):**
   - `width = (right - left + 1) << 4` (`* 16` cells/region)
   - `height = (bottom - top + 1) << 5` (`* 32` cells/region)
3. **Column-major cell order (`0x005f75c6..0x005f75e1`, `0x005f8153..0x005f8162`):**
   - Cell lookup computes `col_ptr[gx] + gy * 16`, so linear RLE index `idx` maps to `gx = idx / height`, `gy = idx % height`.
4. **RLE `i16` stream (`0x005f763d..0x005f769d`):**
   - Loops `idx` from `0` while `idx < width * height`, reading little-endian `val: i16`:
   - `val < 0`: skip `-val` cells (`idx += (-val) - 1` before loop `+1`), leaving those cells **blocked / unwalkable**.
   - `val >= 0`: cell `idx` is **walkable** (`component_id = val >> 4`, `flags = (val & 0x0f) + 0x20`).
   - *(Note: `0x005f9890` and `0x005f8f10` follow in the file for region-graph pre-checks, optional for grid-based A\*.)*

---

## 3. RustClient Defect Inventory

1. **Sub-Issue A — Expanded minimap blocks all outside world clicks (`crates/jx2-screens/src/host.rs`):**
   - `open_legacy_regional_map` (`host.rs:936-954`) sets `world.world_map.set_open(true)` for non-modal `274×294` `0x7d4f1e51`.
   - 8 unconditional `!world.world_map.is_open()` gates (`host.rs:475, 5751, 7638, 7728, 7902, 7945, 8032, 10545`) block all world click-move, left-hold move, right-click cast, wheel zoom, and hover across the entire viewport (locked by `crates/jx2-screens/tests/world_map_tests.rs:270-285`).
2. **Sub-Issue B1 — Compact minimap (`0xa1b1d57c`) has no click-to-automove handler (`host.rs:7442-7522`, `minimap.rs`):**
   - `DawnUiShell` consumes clicks inside compact `MapRect` (`127×127`) with no `screen_to_mps` projection or `start_cross_map_auto_move` dispatch.
3. **Sub-Issue B2 — `ObstacleGrid` only loads `7×7` active regions (`world_map_runtime.rs:147-170`, `astar.rs:173-192, 313-327`):**
   - Real maps span `416..936` regions (`88–95%` unloaded outside the `7×7` window). Unloaded regions return `None => false` in `is_walkable_cached`, so `find_path` returns `Err(NavError::GoalBlocked)` for ~91–95% of regional map clicks, silently ignored by `.is_ok()` at `host.rs:7501`.
4. **Sub-Issue B3 — Tight `AStarConfig::default()` (`astar.rs:50-56`):**
   - `clamp_radius = 1` (±32 MPS) vs `61–97` MPS/px on `252×252` `MapRect` rejects clicks near thin walls/props; `max_expansions = 64_000` can truncate cross-city paths on `624×768` grids (`39*16 × 24*32`).
5. **Sub-Issue B4 — Regional map click gaps (`host.rs:7491-7521`):**
   - Omits `screen.tree.cancel_drag_and_capture()` and silently drops clicks if `obstacle_grid` is `None`.

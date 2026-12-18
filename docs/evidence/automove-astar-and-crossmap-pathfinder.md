# Evidence: AutoMove A* & Cross-Map Pathfinder

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 repack, unpacked from Enigma)
- **Date:** 2026-11-26
- **Confidence:** `observed` (x86 disassembly of `z_unpacked.exe` plus decompressed `Extracted_Map_100.map`, `WorldPathInfo.txt`, and `WorldPathLimits.txt` from `Client-2021-Offline-Original\data\*.pak`)
- **Reproduce:** `objdump -d -M intel --start-address=0x00505ea0 --stop-address=0x00506ed0 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` and `objdump -d -M intel --start-address=0x005f5d20 --stop-address=0x005f87a0 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
- **Used by:** TASK-12-03, TASK-12-04, R-14, TASK-12-07-01, TASK-12-07-02

---

## 1. RTTI Hierarchy

- `KAutoMove` (vtable `0x00875d2c`), `KPlayerAutoMove` (vtable `0x00875d24`, methods `0x00505ba0..0x00506ed0`), `KAIAutoMove` (vtable `0x008646a0`).
- Cross-map graph edge types (`0x00616650..0x00617e00`): `WayOut`, `WayOutNPC`, `WayOutTrap`, `WayOutRapid`, `WayOutScroll`, `WayOutFactionNPC`.

---

## 2. Map Loading, PAK Census & Coordinate Conversion (`0x00506260`, `0x005062f0`)

1. `KAutoMove::LoadMap` (`0x005062f0`) resolves map folder via `\maps\map_list.ini`, reads `[MAIN] rect` from `\maps\<folder>.wor` (`rect_left` at `+0xd4`, `rect_top` at `+0xd8`), and loads `\maps\extracted_maps\Extracted_Map_%d.map` via `0x005f5d20 -> 0x005f8020`.
2. **Shipped PAK census (`maps.pak`):** `122` `Extracted_Map_*.map` archives exist (UCL nrv2b method `0x20`). `Extracted_Map_100.map` (`172,758` bytes uncompressed) starts with five `i32` values `(400, 76, 85, 105, 102)`: budget scale `400` (`[this+0x04]`) and Quanzhou region bounds `(left=76, top=85, right=105, bottom=102)`.
3. **Grid cell to MPS center (`0x00506260`):**
   - `mps_x = ((rect_left << 4) + gx) * 32 + 16`
   - `mps_y = ((rect_top << 5) + gy) * 32 + 16`

---

## 3. Hierarchical A* Search & Blocked-Goal Clamping (`0x005f5e50`, `0x005f76b0..0x005f8505`)

| Routine VA | Behavior |
| :--- | :--- |
| `0x005f5e50` | Blocked start/goal clamp: scans 3x3 neighborhood `[x-1..=x+1, y-1..=y+1]` for nearest walkable cell. |
| `0x005f76b0..0x005f8010` | Connected-component / region connectivity pre-check (`0x005f9830` on `this+0x60`), A* node expansion, and parent backtracking (`0x005f94f0`). |
| `0x005f82ef` | Octile step cost scaling: diagonal `14` (`imul esi, esi, 0xe`), orthogonal `10`. |
| `0x005f607f` | Path chunking: emits up to `32` (`0x20`) waypoints per output segment. |

---

## 4. DDA Line-of-Sight Smoothing (`0x005f6150..0x005f63e0` -> `0x005f86d0`)

- Lookahead step table at `VA 0x00888770`: **`[32, 16, 8, 4, 2]`** cells (`VA 0x00888780` terminates scan at threshold `2`).
- For current anchor waypoint `i`, tests lookahead `i + step` with `step` in `[32, 16, 8, 4, 2]` via floating-point DDA raycast `0x005f86d0`. On the first clear raycast, skips directly to `i + step`, eliminating jagged stair-step waypoints.

---

## 5. Cross-Map Pathfinder (`0x00616650..0x00617e00` & `KPlayerAutoMove` `0x00506690..0x00506c00`)

- Loads `\settings\PathFinder\WorldPathInfo.txt` (`65,111` bytes in `settings_c.pak` / `settings.pak`; TSV columns `SourceMapId`, `SourceMapString`, `TargetMapId`, `TargetMapString`, `Type`, `SourceScriptFile`, `ScrollType`, `NpcName_0`, `Position_0`, ...) and `\settings\PathFinder\WorldPathLimits.txt` (`1,815` bytes; level/silver limits per script).
- Jump table `0x00617890` dispatches `Type` in `1..=5` (`WayOutFactionNPC`, `WayOutNPC`, `WayOutTrap`, `WayOutRapid`, `WayOutScroll`).
- `KPlayerAutoMove::Tick` (`0x00506920`) selects nearest active `WayOut` node (`0x00506a99..0x00506b7b`) or final destination and invokes `0x00505ba0` (`MoveTo`) on the player entity.

---

## 6. Recorded Unknowns

- **`U-12-1`** (owned by FEAT-12 `TASK-12-03`): Full internal binary layout of `Extracted_Map_%d.map` beyond the 20-byte header (`0x005f7610`, `0x005f9890`, `0x005f8f10`). *Non-blocking:* `jx2-nav` A* operates directly on the authoritative `Region_C.dat` grid in memory without requiring pre-baked `.map` region graphs.
- **`U-12-2`** (deferred to FEAT-14 Inventory & FEAT-16 NPC Dialogs): Exact NPC dialog option execution (`WayOutNPC`) and town-portal scroll consumption (`WayOutScroll`) during cross-map auto-move. Tracked via `TODO(FEAT-16-CROSSMAP)`.

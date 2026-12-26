# Evidence: Map Search, Regional Links, Minimap Controls, Dynamic Obstacles & Pathfinding Contract (`R-14`)

- **Date:** `2026-12-16`
- **Sources:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`), `D:\Games\Volam\Client-2021-Offline-Original\data\*.pak` (`settings.pak`, `settings_c.pak`, `shiina.pak`, `update_c.pak`, `ui.pak`, `maps.pak`), RustClient workspace @ `fb3cf64` (`feat/FEAT-23-full-legacy-parity`)
- **Confidence:** `observed` (disassembly of `z_unpacked.exe`, PAK hash/size/section verification, and Rust workspace source scans); `derived` for task boundary assignments
- **Reproduce:** See §10 PowerShell + `objdump` + PAK verification commands
- **Used by:** `R-14`, `TASK-12-07-01`, `TASK-12-07-02`, `TASK-12-07-03`, `TASK-15-45-01`, `TASK-15-45-02`, `TASK-15-45-03`

---

## Claim Validation Summary (`R-14`)

| Claim | Verdict | Key evidence anchors |
| :--- | :--- | :--- |
| 1 — `WorldSearchCatalog` (`search.rs:54-314`, 3 INIs) is 100% orphaned | **Confirmed** | 0 production callers in `crates/` (3 test callers only; `from_vfs` never called in production). Legacy loads all 3 INIs (`map_search.ini` `0xf97139c2` / `npc_search.ini` `0xe18b7ce5` / `map_traffic.ini` `0x2828564c`). `search.rs:29-43` buckets `Type=2` into `MapTrafficKind::Other` instead of a typed `Sprite` variant |
| 2 — `WorldMapSearchState` & `sync_world_map_search_widgets` (`world_map.rs:476-525`) orphaned | **Confirmed** | 0 production callers; 3 `#[allow(dead_code)] // TODO(FEAT-23-STAGE2)` markers. `bind_legacy_world_map_widgets` (`:155-177`) promotes `MapEdit`/`NpcEdit` and hides result lists, but `host.rs` never reads/syncs them. Legacy `KUiWorldmap` (`0x70eb48..0x70ed7d`) binds all controls; `0x711f02..0x711f41` proves `cell * 32` MPS |
| 3 — `MapTrafficEntry` has 0 consumers | **Confirmed** | 0 production consumers across workspace (`1` test in `world_path_tests.rs`). Legacy `KUiMiniMap::LoadMapTraffic` (`0x681dc0..0x681fa4`) and `KUiWorldmap` (`0x710aec`) read traffic annotations/portals |
| 4 — `parse_regional_map_links_ini` test-only; `host.rs:3731` parses `[0]` only | **Confirmed** | `parse_regional_map_links_ini` (`world_map.rs:337-342`) 0 prod callers; `host.rs:3728-3732` calls `parse_world_map_links_ini` (`[0]` only). Shipped `map_links.ini` (`0x637af7ec`, 16,421 B) has **118 sections** (`[0]` + 117 per-map sections with `20x20` portal hotspots) |
| 5 — `MinimapControlState`, scripts, `KUiInputPos`, `KUiWorldmapButton` orphaned/unwired | **Confirmed** | All 8 bound scripts (`SCRIPT_MINIMAP_FLAG`, `SCRIPT_MINIMAP_DES_POS`, `SCRIPT_MINIMAP_PAN`, `SCRIPT_REGIONAL_PAN_{UP,DOWN,LEFT,RIGHT}`, `SCRIPT_WORLD_MAP_INPUT_POS`) have 0 handlers in `host.rs:10088-10091, 10527-10548`; `MinimapControlState` (`minimap.rs:22-64`) and `InputPosModalState` (`world_map.rs:438-474`) have 0 prod callers. `KUiInputPos` INI `\ui\第三版\坐标输入框.ini` (`0xbbf575a6`, 766 B). `KUiWorldmapButton` & `KUiFlashButton` are `KWndButton` subclasses, not standalone screen INIs |
| 6 — `ObstacleGrid::set_dynamic_obstacle`/`clear_dynamic_obstacle` (`obstacle.rs:460-490`) 0 prod callers | **Confirmed** | 0 production callers in `crates/` (9 test calls only). Legacy 1:1 caller pair: `KRegion::AddObj` (`0x5ae741`) -> `KSubWorld::SetDynamicObstacle` (`0x4e06c0 -> 0x5e1720`) using `KObj+0x218` (`object.txt` col 2 `Obstacle`, `TASK-12-06`); `KRegion::RemoveObj` (`0x5ae9be`) -> `KSubWorld::ClearDynamicObstacle` (`0x4e0740 -> 0x5e17b0`). `overlay_region` pitfall at `world_map_runtime.rs:215-217` |
| 7 — `AStarPathfinder::is_walkable_cached` (`astar.rs:313-327`) ignores sub-cell triangles & dynamic entity occupancy | **Partially Confirmed (Refuted as legacy parity defect)** | Workspace fact true, but legacy global A* (`0x5f76b0..0x5f8550`) makes **0 calls** to `TestBarrier*` (`0x553980..0x554100`), `KRegion::GetBarrier` (`0x5aea00`/`0x5aea50`), or dynamic entity occupancy. Legacy global A* uses `Extracted_Map_%d.map` cells + clearance weights `(val & 0x0f) + 0x20`. Sub-cell triangles & entity occupancy live at `LocalPathFinder`/`KFindPath` (already implemented in `find_path.rs` & `world.rs:3101`) |
| 8 — `ExtractedMap::parse` (`extracted_map.rs:24`) skips trailing hierarchical region graph | **Confirmed (in production, drops data)** | `ExtractedMap::parse` IS used in production (`world_map_runtime.rs:349, 355`), but drops per-cell `region_id = val >> 4` + `weight = (val & 0x0f) + 0x20` and ignores the entire trailing section (`0x5f9890` centroids + `0x5f8f10` `N x N` next-hop matrix), verified `0` bytes leftover on 5 maps (`100, 150, 200, 300, 350`) |

---

## 1. Claim 1 — `WorldSearchCatalog` & INI Tables (Observed)

- `WorldSearchCatalog` (`crates/jx2-nav/src/search.rs:54-314`) has **0 production callers** in `crates/` (3 test callers only; `WorldSearchCatalog::from_vfs` is never called in production).
- Legacy `z_unpacked.exe` loads all 3 INIs:

| Path | Hash | Size / Lines | Archive | Loader VA / Format |
| :--- | :--- | ---: | :--- | :--- |
| `\settings\map_search.ini` | `0xf97139c2` | 4,655 B / 337 lines | `settings/settings_c.pak` | `0x710d0e`; `[main]` `%did/%dcn/%dpy` |
| `\settings\npc_search.ini` | `0xe18b7ce5` | 19,195 B / 1,355 lines | `settings/settings_c.pak` | `0x710e7e`; **417 NPC entries**, `[<map_id>]` `%dpos/%dcn/%dpy`, `x_range=1159..2061`, `y_range=2645..3749` in **global grid cells** |
| `\settings\map_traffic.ini` | `0x2828564c` | 160,702 B (`shiina.pak`) / 160,777 B (`update_c.pak`) | `settings/settings_c/shiina.pak`, `update_c.pak` | Loaders `0x681dcc` (`KUiMiniMap`) and `0x710aec` (`KUiWorldmap`); `_Type` histogram: `0`=125 portals, `1`=1,231 text labels, `2`=1,202 `.spr` markers |

- **Schema gap:** `crates/jx2-nav/src/search.rs:29-43` currently buckets `Type=2` into `MapTrafficKind::Other` instead of a typed `Sprite { path: String }` variant.

---

## 2. Claim 2 — `WorldMapSearchState`, `sync_world_map_search_widgets` & Coordinate Unit Proof (Observed)

- `WorldMapSearchState` & `sync_world_map_search_widgets` (`crates/jx2-screens/src/world_map.rs:476-525`) have **0 production callers** and carry 3 `#[allow(dead_code)] // TODO(FEAT-23-STAGE2)` markers.
- `bind_legacy_world_map_widgets` (`world_map.rs:155-177`) promotes `MapEdit`/`NpcEdit` to interactive `WndEdit` and hides result lists (`MapList`, `MapShadow`, `NpcList`, `NpcShadow`), but `host.rs` never reads or syncs them.
- Legacy `KUiWorldmap` (`0x70eb48..0x70ed7d`) binds `MapEdit`/`MapList`/`MapShadow`, `NpcEdit`/`NpcList`/`NpcShadow`, `BtnOptions`/`BtnOption1..3`/`TxtOption1..3`/`ShadowOptions`, `BtnInputPos`, and `TxtAlert`.
- **Coordinate unit proof (`0x711f02..0x711f41`):** `NpcList` click multiplies packed grid-cell `(x, y)` by `0.125` (`double @ 0x8970a0`, i.e., `1/8`) and `0.0625` (`double @ 0x88f3f8`, i.e., `1/16`) before calling `KUiWorldmap::SetDestPos` (`0x70dfa0`), which corresponds identically to MPS `(cell_x * 32, cell_y * 32)`. This proves `world_map.rs:500` (`cell * 32`) is exact; the `192,193` test fixture at `world_map.rs:773` was synthetic.

---

## 3. Claim 3 — `MapTrafficEntry` Consumers (Observed)

- `MapTrafficEntry` (`crates/jx2-nav/src/search.rs:45-51`) has **0 production consumers** across the workspace (`1` test in `world_path_tests.rs`).
- Legacy consumers:
  - `KUiMiniMap::LoadMapTraffic` (`0x681dc0..0x681fa4`) reads `%d_Type`, `%d_Point`, `%d_TargetPoint`, `%d_Index`, `%d_Content`.
  - `KUiWorldmap` (`0x710aec`) reads `%d_Type`, `%d_Point`, `%d_Content` for map annotations and portal jump links.

---

## 4. Claim 4 — `parse_regional_map_links_ini` vs `host.rs:3731` (Observed)

- `parse_regional_map_links_ini` (`crates/jx2-screens/src/world_map.rs:337-342`) has **0 production callers**.
- `crates/jx2-screens/src/host.rs:3728-3732` calls `parse_world_map_links_ini` (which parses `[0]` only).
- Shipped `settings.pak:\settings\map_links.ini` (`0x637af7ec`, 16,421 B, loader `0x7108b4`) contains **118 sections**: `[0]` (world-map clickable regions) plus **117 per-map sections** (`[100]`, `200`, `300`, etc.) holding `20x20` clickable portal hotspots at map image pixel coordinates (e.g., `[300]` `1_pos=217,228 -> 301`, `2_pos=864,208 -> 308`).

---

## 5. Claim 5 — `MinimapControlState`, Minimap Scripts, `KUiInputPos` & Handed-Off Buttons (Observed)

- All 8 bound scripts have **0 handlers** in `host.rs:10088-10091, 10527-10548`:
  `SCRIPT_MINIMAP_FLAG`, `SCRIPT_MINIMAP_DES_POS`, `SCRIPT_MINIMAP_PAN`, `SCRIPT_REGIONAL_PAN_{UP,DOWN,LEFT,RIGHT}`, `SCRIPT_WORLD_MAP_INPUT_POS`.
- `MinimapControlState` (`crates/jx2-screens/src/minimap.rs:22-64`) and `InputPosModalState` (`crates/jx2-screens/src/world_map.rs:438-474`) have **0 production callers**.
- Legacy `KUiMiniMap::WndProc` (`0x682600..0x682817`):

| Control | Offset / Handler VA | Behavior |
| :--- | :--- | :--- |
| `btnExpandMap` / `btnPandMap` | `0xeec` / `0x1118 -> 0x67fdd0` | Toggles compact vs expanded minimap chrome; hides/shows buttons and arrows |
| `btnFlag` | `0x1570 -> 0x6826a9..0x6826e7` | Toggles flag-pin mode bit `0x2` at `this+0x2a78`; shows/hides `txtFlagPos` (`0xbd4`) |
| `btnDesPos` | `0x1bf4 -> 0x6826fa` | Calls `KUiInputPos::OpenWindow` (`0x75b810`) |
| `btnArrowUp/Right/Down/Left` | `0x2094` (stride `0x22c`, loop `0x68277a..0x682817`) | Sets pan delta and steps minimap scroll via `0x680080`/`0x67ff10` |

- Legacy `KUiInputPos` (RTTI `0x8ff9f0`, vtable `0x89bf0c`, `WndProc 0x75b280`, INI `\ui\第三版\坐标输入框.ini` in `ui.pak`, hash **`0xbbf575a6`**, 766 B):
  - Widgets: `[Main]`, `[txtX]`, `[txtY]`, `[editX]` (`MaxLen=3`), `[editY]` (`MaxLen=3`), `[btnOk]`.
  - Opened from BOTH `KUiMiniMap::btnDesPos` (`0x6826fa`) and `KUiWorldmap::BtnInputPos` (`0x711784`).
  - On confirm (`0x75b39f..0x75b3c7`), writes display `(x, y)` to `KUiMiniMap` (`0x680ab0`) and `KUiWorldmap::SetDestPos` (`0x70dfa0`), matching `InputPosModalState::parse_target_mps` (`x * 256, y * 512`).
- Handed off from `R-05A`:
  - `KUiWorldmapButton` (RTTI `0x8fe658`, vtable `0x896d74`, `WndProc 0x70e1a0`): NOT a standalone screen INI — it is a `KWndButton` subclass for `KUiWorldmap` locus markers displaying hover tooltips (`0x506 -> 0x70d8a0 -> 0x716040/0x716070`).
  - `KUiFlashButton` (RTTI `0x8fcb68`, vtable `0x88da2c`, single ref `0x6676d4`): NOT a standalone screen INI — an animated HUD `KWndButton` subclass.

---

## 6. Claim 6 — Dynamic Obstacles & `KRegion::AddObj`/`RemoveObj` Chain (Observed)

- `ObstacleGrid::set_dynamic_obstacle` / `clear_dynamic_obstacle` (`crates/jx2-nav/src/obstacle.rs:460-490`) have **0 production callers** in `crates/` (9 test calls only).
- Legacy `z_unpacked.exe` exact 1-to-1 client caller pair:
  - `KSubWorld::SetDynamicObstacle` (`0x4e06c0 -> 0x5e1720`): called by `KRegion::AddObj` (`0x5ae4a0 -> 0x5ae741`, called from `KObjSet::ClientAdd 0x4f2cf3` (`S2C 0x2c`) & `KSubWorld::AddObj 0x556b65`), passing `KObj+0x218` (`m_nObstacle`, loaded from `\settings\object.txt` col 2 `Obstacle`, parsed by `TASK-12-06`).
  - `KSubWorld::ClearDynamicObstacle` (`0x4e0740 -> 0x5e17b0`): called by `KRegion::RemoveObj` (`0x5ae9be`).
- **Overlay pitfall:** `WorldMapRuntime::update_focus_regions` (`crates/jx2-screens/src/world_map_runtime.rs:215-217`) calls `existing.overlay_region(region)`, which overwrites in-place dynamic obstacle writes unless dynamic obstacles are stored in a separate overlay layer or re-applied on `overlay_region`.

---

## 7. Claim 7 — `AStarPathfinder::is_walkable_cached` Legacy Design Refutation (Observed)

- Workspace fact true: `is_walkable_cached` (`crates/jx2-nav/src/astar.rs:313-327`) checks whole-cell `ObstacleKind::None` without sub-cell triangles or `EntityOccupancyQuery`.
- **Legacy RE refutation:** Complete call-graph scan of `0x5f5000..0x5fa000` (`KAutoMove` A* `0x5f76b0..0x5f8550`) proves legacy global A* makes **0 calls** to `KSubWorld::TestBarrier*` (`0x553980..0x554100`), `KRegion::GetBarrier` (`0x5aea00`/`0x5aea50`), or dynamic entity occupancy.
- Legacy global A* operates solely on `Extracted_Map_%d.map` cells + clearance weights `(val & 0x0f) + 0x20` (`((w1+w2)*14)/2` diagonal @ `0x5f82ef`, `((w1+w2)*10)/2` cardinal @ `0x5f8339`).
- Sub-cell triangles (`nKind=2..5`) and `EntityOccupancyQuery` live at `LocalPathFinder`/`KFindPath`, already implemented in `crates/jx2-nav/src/find_path.rs` and `crates/jx2-world/src/world.rs:3101`.

---

## 8. Claim 8 — `ExtractedMap::parse` & Exact Binary Schema (Observed)

- `ExtractedMap::parse` (`crates/jx2-nav/src/extracted_map.rs:24`) IS actively used in production (`world_map_runtime.rs:349, 355`), but drops per-cell `region_id = val >> 4` + `weight = (val & 0x0f) + 0x20` and ignores the entire trailing binary section.
- Exact binary layout proved by disassembly (`0x5f8020 -> 0x5f7610 -> 0x5f9890 -> 0x5f8f10`) and verified with `0` trailing bytes leftover on 5 shipped maps (`100, 150, 200, 300, 350` in `maps.pak`):

1. **Header (20 bytes):** `ver: i32` (`400`), `rect: [i32; 4]` (`left, top, right, bottom` -> `width = (right - left + 1) * 16`, `height = (bottom - top + 1) * 32` @ `0x5f5cb0`).
2. **RLE cell stream (`0x5f7610`):** `i16` values (`< 0` = skip `-val` blocked cells; `>= 0` = walkable cell with 1-based `region_id = val >> 4` and `weight = (val & 0x0f) + 0x20`).
3. **Region centroids (`0x5f9890`, `this+0x30`):** `n_nodes: i16` (`== max_region_id`), `xs: [i16; n_nodes]`, `ys: [i16; n_nodes]`.
4. **All-pairs next-hop routing matrix (`0x5f8f10`, `this+0x60`):** `n_mat: i32` (`== n_nodes`), row-major `next_hop: [i16; n_mat * n_mat]`, queried via `0x5f9830(src - 1, dst - 1) + 1` (`<= 0` = O(1) unreachable @ `0x5f77a1..0x5f77ce`; if `dx^2 + dy^2 > 200`, uses `centroids[next_reg - 1]` via `0x5f97f0` as intermediate hierarchical target).

| Map ID | `n_nodes` (`N`) | Trailing bytes leftover |
| ---: | ---: | ---: |
| `100` | `88` | `0` |
| `150` | `33` | `0` |
| `200` | `86` | `0` |
| `300` | `71` | `0` |
| `350` | `57` | `0` |

---

## 9. Output Task Boundary Assignments (Derived)

- **`TASK-12-07` (`FEAT-12`, depends on `TASK-12-06`):** `ExtractedMap` cell weights/region IDs + trailing region graph (`0x5f9890`/`0x5f8f10`), A* O(1) reachability pre-check + `dx^2 + dy^2 > 200` centroid routing + legacy cell-weight edge costs (`0x5f82ef`/`0x5f8339`), typed `MapTrafficKind::Sprite`, and `KObj` dynamic obstacle wiring (`KRegion::AddObj`/`RemoveObj` + `overlay_region` preservation).
- **`TASK-15-45-01..03` (`FEAT-15`, depends on `TASK-12-07-01`):** `WorldSearchCatalog::from_vfs` + all-118-section `map_links.ini`, `WorldMapSearchState`/`sync_world_map_search_widgets` + `0x711f02..0x711f41` click coordinate mapping, `MapTrafficEntry` & regional hotspot rendering/hit-testing + `KUiWorldmapButton` hover tooltips, `MinimapControlState` + 8 orphaned script handlers, and PAK-backed `KUiInputPos` (`0xbbf575a6`).

---

## 10. Reproduce Commands (Observed)

```powershell
$exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
objdump -d -M intel --start-address=0x00682600 --stop-address=0x00682817 $exe
objdump -d -M intel --start-address=0x0070dfa0 --stop-address=0x0070e200 $exe
objdump -d -M intel --start-address=0x00711f02 --stop-address=0x00711f41 $exe
objdump -d -M intel --start-address=0x0075b280 --stop-address=0x0075b3d0 $exe
objdump -d -M intel --start-address=0x005ae4a0 --stop-address=0x005ae9e0 $exe
objdump -d -M intel --start-address=0x005f7610 --stop-address=0x005f8550 $exe
objdump -d -M intel --start-address=0x005f8f10 --stop-address=0x005f9890 $exe
```

---

## Addendum (2026-12-18)

Direct `objdump` verification on canonical `z_unpacked.exe` (`83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) for `TASK-12-07` decomposition:

1. **`KRegion::AddObj` (`0x005ae603..0x005ae741`) & `0x005e1720` dynamic obstacle guard:** `0x005ae603` checks `cmp DWORD PTR [obj+0x218], 0; jle skip` before calling `KSubWorld::SetDynamicObstacle` (`0x004e06c0 -> 0x005e1720`). `0x005e1729..0x005e1735` validates `0 <= kind < 6` and writes `kind + 0x10` (`0x005e1784`). Therefore live `KObj` dynamic obstacles apply strictly for `m_nObstacle` in `1..=5` (`ObstacleKind::from_raw`).
2. **`KAutoMove` hierarchical routing (`0x005f77a1..0x005f7ae7`):** `0x005f77d3..0x005f77fd` computes `is_long = ((start_x - goal_x)^2 + (start_y - goal_y)^2) > 200` in map-local grid cells; `0x005f7886..0x005f78c6` resolves `centroid(next_reg - 1)` via `0x005f97f0` in map-local grid cells (subtracted directly from `start_x`/`start_y` at `0x005f78c6..0x005f78db`), overrides target to `(goal_x, goal_y)` when `start_reg == next_reg` (`0x005f78a9..0x005f78c6`), and stops the regional hop once a popped node enters `next_reg` (`0x005f7ac2..0x005f7ae7`).

---

## Addendum (2026-12-26)

### TASK-15-45-02 Non-Critical Decision: `map_traffic.ini` Parsed Catalog Counts vs. Raw `_Type=` Line Counts

- **Context:** `TASK-15-45-02` STOP / Step 4 Test 1 / `Done when` originally stated that shipped `update_c.pak` `\settings\map_traffic.ini` (`0x2828564c`) yields `125` `Portal`, `1,227` `Label`, and `1,200` `Sprite` entries in `WorldSearchCatalog::from_vfs`, while `crates/jx2-nav/**` is under `Do NOT touch` (`TASK-12-07-01..03`).
- **Observed live behavior (confidence: observed):**
  - Raw `_Type=` lines in `update_c.pak` `\settings\map_traffic.ini` (`len=160777`): `0:125, 1:1227, 2:1200`.
  - Parsed `WorldSearchCatalog::from_vfs` (`crates/jx2-nav/src/search.rs:216-248,365-372`) on the same VFS: `Portal == 125`, `Label == 1_225`, `Sprite == 1_191`, `Other == 0`.
  - Source of the 11-entry difference: `IniDocument::parse` (`crates/jx2-data/src/ini.rs:40-42`) skips 4 `;`-commented lines in `[509]` (`;24_Type=1` x2, `;25_Type=2` x2), and `parse_map_traffic_bytes` / `parse_coord_pair` skips 7 `[8900]` `_Type=2` entries whose `_Point=0` is a single value rather than a coordinate pair (`1227 - 2 = 1225`, `1200 - 2 - 7 = 1191`).
- **Decision (recommended option chosen per batch workflow):** Assert the parsed `WorldSearchCatalog` counts `Portal == 125`, `Label == 1_225`, `Sprite == 1_191` (and `Other == 0`) in `map_traffic_counts_and_regional_overlay_renders_portal_label_sprite` (optionally also asserting raw `_Type=` counts `(125, 1227, 1200)` as documentation of raw vs. parsed), and do NOT modify `crates/jx2-nav/**`.
- **Alternatives considered:**
  1. *Modify `crates/jx2-nav/src/search.rs` to include malformed `_Point=0` / commented rows:* rejected — violates `Do NOT touch` (`TASK-12-07-01..03` owns `jx2-nav`), and `Point=0` lacks valid `(x, y)` coordinates.
  2. *Skip or block `TASK-15-45-02` entirely:* unnecessary — the delta is an intentional parser filter difference, not a missing capability or gameplay design change.
- **Rationale:** Preserves `Do NOT touch` ownership boundaries, tests the real production `WorldSearchCatalog::from_vfs` seam consumed by rendering, and reconciles the task doc's raw-line histogram numbers with parsed catalog entries.

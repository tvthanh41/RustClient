# Evidence: Minimap Origin (`MapLTRegionIndex`), Edge Clamping & Regional Map Bounds

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Client Data:** `D:\Games\Volam\Client-2021-Offline-Original\data\` (`shiina.pak`, `update.pak`, `update_c.pak`, `maps.pak`) — 663 maps in `\maps\map_list.ini`
- **Date:** 2026-12-14
- **Confidence:** observed (`z_unpacked.exe` disassembly + 663-map PAK census + live screenshot comparison on Map `116` `Vương Mẫu động-3` at `203/196`)
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x004dda30 --stop-address=0x004ddbe0 z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x005dc040 --stop-address=0x005dc560 z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x005dcc60 --stop-address=0x005dd350 z_unpacked.exe`
- **Used by:** TASK-22-97A, TASK-22-97B

## 1. Legacy Minimap Origin (`KScenePlaceMapC::Load`, `0x005dc040`)

Prior evidence (`docs/evidence/minimap-radar-and-world-hud-assembly.md` §2) attributed `origin_mps_x/y` to `.wor` `rect_left/top`. Disassembly of the caller (`0x004dda30`) and `KScenePlaceMapC::Load` (`0x005dc040`) proves the minimap JPEG origin comes from `\maps\<folder>.ini` `[Main] MapLTRegionIndex`, **not** from `.wor` `[MAIN] rect`:

| VA | Instruction / Call | Meaning |
| :--- | :--- | :--- |
| `0x004dda30..0x004ddb8e` | Appends `".ini"` (`0x008750d4`) to `\maps\<folder>`, opens `KIniFile` (`0x0085f198`), calls `0x005dc040` | Passes `<folder>.ini` (not `<folder>.wor`) into `KScenePlaceMapC::Load` |
| `0x005dc084` | Formats `"%s24.jpg"` (`0x00887f80`), checks existence (`0x0085f0a4`) | Resolves `\maps\<folder>24.jpg` |
| `0x005dc0bc..0x005dc0f1` | `this+0x8c = -1`; `pIni->GetInteger2("Main", "MapLTRegionIndex", &this+0x8c, &this+0x90)` (`0x00887fa0`, `0x00887f8c`) | Reads `(lt_rx, lt_ry)` via C `atoi`-style prefix parsing on comma-separated values. If `this+0x8c == -1`, sets `m_bHavePicMap = 0` (`0x005dc1b2`) |
| `0x005dc10c` | `shl eax, 9` -> `this+0x8c` | `origin_mps_x = lt_rx * 512` (`REGION_MPS_WIDTH`) |
| `0x005dc121` | `shl eax, 10` -> `this+0x90` | `origin_mps_y = lt_ry * 1024` (`REGION_MPS_HEIGHT`) |

## 2. 663-Map Real Client PAK Census & Map 116 Screenshot Root Cause

Scanning all `663` map entries in `\maps\map_list.ini` across `shiina.pak`, `update.pak`, `update_c.pak`, and `maps.pak`:

- `has_wor = 639`, `has_jpg = 632`, `has_ini = 638`, `has_lt = 638`, `ini_no_lt = 0`, `jpg_no_ini = 1`.
- **`247 / 638` maps (`38.7%`) have `MapLTRegionIndex != (wor.rect_left, wor.rect_top)`.**
- **`jpg_size` also differs from `(wor.region_width() * 32, wor.region_height() * 32)` on `294` maps.**

### Concrete Examples (Including Screenshot Map `116`)

| Map ID | Name / Folder | `.wor` `rect` (`L,T,R,B`) | `.ini` `MapLTRegionIndex` | `*24.jpg` size (px) | Origin Delta (`ini - wor`) |
| ---: | :--- | :--- | :--- | :--- | :--- |
| `116` | `Vương Mẫu động-3` (`江南区\王母洞三层`) | `98,92,111,105` (14×14 = `448×448` px) | `96,92` | `576×480` (18×15 reg) | **`(-2, 0)` reg = `-64 px` X** |
| `300` | `Thành Đô` | `94,99,131,119` | `95,99` | `1184×672` | `(+1, 0)` reg = `+32 px` X |
| `350` | `Tương Dương` | `79,84,104,99` | `79,83` | `832×544` | `(0, -1)` reg = `-32 px` Y |
| `103` | `Đông Hải Hải Tân 1` | `98,94,117,109` | `97,93` | `704×544` | `(-1, -1)` reg = `(-32, -32)` px |
| `210` | `Dương Trung Động 1` | `75,89,101,102` | `79,89` | `736×448` | `(+4, 0)` reg = `+128 px` X |

**Screenshot verification (Map `116`, player at `203/196`):**
- RustClient used `wor.rect_left = 98` instead of `MapLTRegionIndex.x = 96`, computing `player_px_x` `64 px` too small.
- That shifted the JPEG crop `64 px` left, pushing the walkable icy terrain `64 px` to the right while the centered player square and NPC dots rendered in the black void on the left.

### Parser Edge Cases (`KIniFile::GetInteger2` C `atoi` Parity — 9 Maps)
- Map `6076`: `MapLTRegionIndex=95,96;` (trailing `;` after second integer).
- Maps `7111..7118`: 4-value strings such as `93,98,118,114` / `99,95,111,101` (only the first two comma-separated integers are `lt_rx, lt_ry`).
- Rust parser must split on `,` and parse leading signed ASCII digits on parts `[0]` and `[1]` (ignoring trailing `;` or extra comma-separated values), matching `KIniFile::GetInteger2`.

## 3. Legacy Focus Clamping & Shared Viewport Entity Projection

In `z_unpacked.exe`, the minimap clamps its camera focus to the `*24.jpg` bounds and projects **both** the local player and all NPCs from the same clamped viewport origin `(view_left_px, view_top_px)` — it does **not** pin the local player to `panel.center()` near map edges:

| VA | Formula |
| :--- | :--- |
| `0x005dc147..0x005dc1a7` | `min_focus_x (this+0xa4) = origin_mps_x + ((panel_w << 4) / 2)`; `min_focus_y (this+0xa8) = origin_mps_y + ((panel_h << 5) / 2)` |
| `0x005dc4a3..0x005dc542` | `max_focus_x (this+0xac) = max(min_focus_x, min_focus_x + ((jpg_w - panel_w) << 4))`; `max_focus_y (this+0xb0) = max(min_focus_y, min_focus_y + ((jpg_h - panel_h) << 5))` |
| `0x005dc1d0..0x005dc308` (`SetFocusPosition`) | Clamps `focus_x` to `[min_focus_x, max_focus_x]` and `focus_y` to `[min_focus_y, max_focus_y]`; sets `view_left_px (this+0x4a8) = (focus_x / 16) - (panel_w / 2)` and `view_top_px (this+0x4ac) = (focus_y / 32) - (panel_h / 2)` (in world-px, i.e., `jpg_src_x = view_left_px - (lt_rx << 5)`, `jpg_src_y = view_top_px - (lt_ry << 5)`) |
| `0x005dcc60..0x005dd350` (`PaintMap` / `PaintCharacters`) | Projects every entity (including local player) via `px = mps_x / 16`, `py = mps_y / 32`, clips to `[view_left_px..view_left_px + panel_w) × [view_top_px..view_top_px + panel_h)`, and draws at `(panel.x + px - view_left_px, panel.y + py - view_top_px)` |

Equivalently, in JPEG-local pixel space (when `jpg_w >= panel_w`, `jpg_h >= panel_h`):
- `src_x = (player_px_x - panel.width / 2).clamp(0, jpg_w - panel.width)`
- `src_y = (player_px_y - panel.height / 2).clamp(0, jpg_h - panel.height)`
- Entity screen coordinate: `screen_x = panel.x + (entity_px_x - src_x)`, `screen_y = panel.y + (entity_px_y - src_y)`
- Click-to-MPS inverse: `mps_x = origin_mps_x + (src_x + (click.x - panel.x)) * 16`, `mps_y = origin_mps_y + (src_y + (click.y - panel.y)) * 32`
- When `jpg_w < panel.width` or `jpg_h < panel.height`, `src` covers `0..jpg_w` / `0..jpg_h` (clamped at `0`) and `dst` is offset by `(dx, dy)` inside `panel`, with entities and clicks using the same `(dst.x - src.x, dst.y - src.y)` mapping.

## 4. RustClient Defect Audit

1. **Missing `.ini` origin (`crates/jx2-screens/src/world_map_runtime.rs`):** `WorldMapRuntime` loads `.wor` and hashes `*24.jpg`, but never reads `\maps\<folder>.ini` or `MapLTRegionIndex`.
2. **Wrong origin + unclamped crop (`crates/jx2-screens/src/minimap.rs:190-244`):** `compute_minimap_radar_crop` computes `wor_min_x = wor.rect_left * 512.0`, `wor_min_y = wor.rect_top * 1024.0`, and shifts `dst` inward instead of clamping `src` to `[0, jpg_w - panel.width]`.
3. **Unclamped entity & click projection (`crates/jx2-screens/src/minimap.rs:269-294`, `535-581`):** `draw_minimap_entities` always draws the local player at `panel.center()` and offsets NPCs from `local_mps`; `screen_to_mps_compact_minimap` likewise assumes `panel.center()` maps to `local_mps`. Near map edges, clamping the JPEG crop without projecting entities/clicks through the same clamped viewport origin would re-introduce misalignment.
4. **Regional map (`0x7d4f1e51`) bounds mismatch (`crates/jx2-screens/src/world_map.rs:234-272`, `413-448`; `crates/jx2-screens/src/host.rs:7929-7939`):** `draw_legacy_regional_map_overlay` stretches the full `*24.jpg` (which spans `origin_mps .. origin_mps + (jpg_w * 16, jpg_h * 32)`) into `panel`, while `WorldMapOverlay::draw_markers` and regional click-to-move project against `session.active_map_mps_bounds()` (derived from `ObstacleGrid` / `wor.rect`). On Map `116`, the JPEG spans `[96..114) × [92..107)` regions while markers/clicks project onto `[98..112) × [92..106)` regions.

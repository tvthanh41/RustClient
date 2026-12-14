# Evidence: Overhead Nameplate Stature Height & Isometric Z-Projection Parity

- **Status**: Complete
- **Topic**: Why character and monster nameplates render centered on bodies/torsos instead of above heads (`U-7-1` + `U-7-4` + `represent3.dll` 2x Z-projection parity)
- **Consumer tasks**: TASK-22-89A, TASK-22-89B
- **Binaries / archives inspected**:
  - `C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (SHA-256: `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`)
  - `D:/Games/Volam/Client-2021-Offline-Original/represent3.dll` (SHA-256: `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`)
  - `D:/Games/Volam/Jx2_2017_Research/extracted_settings/file_0126_0x64d8690e.dat` (`\settings\npcres\人物类型.txt`, 2,266 lines)
  - `D:/Games/Volam/Jx2_2017_Research/extracted_settings/file_0022_0xf0d83de.dat` (`\settings\npcres\特殊坐骑动作路径表.txt`, 101 lines)
- **Date**: 2026-12-13
- **Reproduce**:
  - `objdump -d -M intel --start-address=0x004f7830 --stop-address=0x004f7cb0 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x005f2f90 --stop-address=0x005f3310 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x005f3a90 --stop-address=0x005f3b70 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x004a40f0 --stop-address=0x004a4230 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x004a46a0 --stop-address=0x004a4838 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -s --start-address=0x00875a10 --stop-address=0x00875a28 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x0047c000 --stop-address=0x0047c440 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x0047d9e0 --stop-address=0x0047dc10 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x10029d30 --stop-address=0x1002a000 D:/Games/Volam/Client-2021-Offline-Original/represent3.dll`
  - `objdump -d -M intel --start-address=0x1002a3b0 --stop-address=0x1002a460 D:/Games/Volam/Client-2021-Offline-Original/represent3.dll`
  - `objdump -d -M intel --start-address=0x10026970 --stop-address=0x10026a40 D:/Games/Volam/Client-2021-Offline-Original/represent3.dll`

---

## 1. Executive Root Cause Summary

The symptom (*"Monster and character nameplates appear centered on their bodies/torsos instead of above their heads"*) is caused by **two coupled defects** that must be fixed together:

1. **Primary defect (`U-7-1` / `U-7-4` never populated in Rust):** `WorldEntity::stature_offset` (`crates/jx2-world/src/entity.rs:466`) is hardcoded to `0` at every production spawn site (`sync.rs:872, 2023`, `world.rs:1095, 3562`) and is never written anywhere in production. As a result, `nameplate::build_overhead_with_offset` (`crates/jx2-world/src/nameplate.rs:200-212`) anchors HP bars at `z = entity.map_z + 0` (the entity's feet) and primary nameplates at `z = 15..25` (~26–43 px above feet), directly over the character/monster torso.
2. **Coupled secondary defect (`IsometricCamera` 2x vertical Z-elevation scale bug in `coords.rs`):** `IsometricCamera::world_to_screen` (`crates/jx2-render/src/coords.rs:360-368`), `build_isometric_view_proj` (`coords.rs:407-419`), and `screen_to_world` (`coords.rs:441-445`) apply `((delta_z * 887) >> 9) ≈ 1.7324 * delta_z` directly in **screen-Y** pixels instead of **world-Y** units (which are halved by `0.5` into screen-Y pixels, `0.5 * 887 / 512 ≈ 0.8662 * delta_z`). **If Defect 1 is fixed without fixing Defect 2**, a standard player (`height = 130`) projects its HP bar to `225 px` and nameplate to `259 px` above feet at 1.0x zoom — floating more than a full character height in empty air above the head.

---

## 2. Legacy Binary Mechanics (`z_unpacked.exe`)

### 2.1 `\settings\npcres\人物类型.txt` Height Loader (`0x0047c000..0x0047c435`)

- String VA `0x00866df0`: `\settings\npcres\人物类型.txt`.
- Column 5 (`高度`, 1-based column 5 / 0-based index 4) is parsed as an integer with default `0`:
  - **4 player body types (`i = 0..3`, rows 2..5):** `0x0047c132..0x0047c152`, stored as `i16` at `this + i*0x158 + 0x7aa94` (global `0x00b66f3c + i*0x158`).
  - **Normal NPCs (`j = 0..count-1`, rows 6..N):** `0x0047c39a..0x0047c3c0`, stored as `i16` at `[this + 0x7aea0] + j*0x56 + 0x52` (global `[0x00b67348] + j*0x56 + 0x52`).
- Column 6 (`缩放比例`, scale): players default `100` (`0x64`, `0x0047c173`), normal NPCs default `0` (`0x0047c3db`).

### 2.2 `\settings\npcres\特殊坐骑动作路径表.txt` Mount Height Loader (`0x0047da3b..0x0047dc08`)

- String VA `0x00867060`: `\settings\npcres\特殊坐骑动作路径表.txt`.
- **0-based data row indexing (`0x0047daa4..0x0047dc08`):** loop `i = 0..row_count - 1` reads `KTabFile` row `i + 2` (i.e., `TabDocument` data row `i`, where `data_row = 0` is `马00`, `46` is `玉麒麟`, `49` is `象`) and stores `AniPath` (`0x867088`, 80-byte buffer) at `this + i*0x58 + 0x83034` (global `0x00b6f4dc + i*0x58`) and `Height` (`0x8670b0`, `i32`, default `0`) at `this + i*0x58 + 0x83088` (global `0x00b6f530 + i*0x58`).
- Columns read by header name: `AniPath` (`0x867088`), `HideNpc` (`0x867090`), `DoubleRide` (`0x867098`), `HideWeapon` (`0x8670a4`), `Height` (`0x8670b0`).
- **`AniPath[0] != 0` gate in `KNpcRes::SetHorse` (`0x005f3287..0x005f32ee`):** `[KNpcRes+0xe04]` copies `Height` from `[horse_id * 0x58 + 0x00b6f530]` **only when** `BYTE PTR [horse_id * 0x58 + 0x00b6f4dc] != 0` (`AniPath` non-empty); otherwise it writes `0` (`0x005f32ce..0x005f32ed`, same as init/dismount at `0x005ef5c4`, `0x005f3089`).

### 2.3 Stature Height Accessors (`0x005f3a90..0x005f3b63`)

- **`KNpcRes::GetHeight` (`0x005f3a90..0x005f3b37`, on `KNpc+0x11ac`):**
  - If `[this+0x20] < 4` (player body type `0..3`): loads `i16` from `0x00b66f3c + type*0x158`.
  - Else (normal NPC `idx = type - 4`): loads `i16` from `[0x00b67348] + idx*0x56 + 0x52`.
  - In **both** branches, if mounted (`[this+0x608] != 0`), adds **`+0x23` (`+35`)**.
- **`KNpcRes::GetHorseHeightOffset` (`0x005f3b40..0x005f3b63`):**
  - If mounted (`[this+0x608] != 0`), returns `i32 [this+0xe04]`; else `0`.

### 2.4 Overhead Orchestrator (`0x004f7830..0x004f7ca7`)

- `0x004f7830..0x004f7850`: `height = GetHeight() + GetHorseHeightOffset()`.
- `0x004f78e0..0x004f7a3d`: computes `extra_z` (`[ebp-0x18]`) for legacy `m_Doing` states:
  - `0x0d` (`KNpc::DoSit` `0x004a40f0`, mapped to Rust `NpcDoing::SpecialSkill = 13` in `crates/jx2-world/src/fsm.rs`; there is **no** `NpcDoing::Sit` variant): `elapsed_ms = now - [npc+0x3928]`; if `elapsed_ms <= 1200` (`0x4b0`, ~22 ticks at 18 TPS), `extra_z = -((elapsed_ms * 45) / 1200)`, else `-45` (`-0x2d`).
  - `0x0e` / `0x0f` / `0x10` (`DoSpecial1..3` `0x004a46aa..0x004a4837`, mapped to Rust `NpcDoing::Special1 (14) / Special2 (15) / Special3 (16)` — 3-phase Khinh Công leap, **not** `NpcDoing::Jump`): uses f64 constant `0.45` at `ds:0x00875a18` (`0.45 * 55.556 ms/tick = 25.0` world-Z/tick):
    - `0x0e` (`Special1`): `elapsed_ms = now - [npc+0x3924] - 277` (`0x115` ≈ 5 ticks); if `>= 0`, `min((elapsed_ms * 0.45) as i32, 100)`, else `0` (at 18 TPS: `0` for `cur_frame < 5`, `((cur_frame - 5) * 25).min(100)` for `cur_frame >= 5`).
    - `0x0f` (`Special2`): `+100` (`0x64`).
    - `0x10` (`Special3`): `elapsed_ms = now - [npc+0x3924]`; if `< 222` (`0xde` ≈ 4 ticks), `max(100 - (elapsed_ms * 0.45) as i32, 0)`, else `0` (at 18 TPS: `100 - cur_frame.min(4) * 25`).
  - `0x14` (`0x004f79ee..0x004f7a3a`): queries `ISkill::vtable[5](6, 0, 0)` for skill-defined custom Z offset (deferred residual of `U-7-4`).
- `0x004f9650` (`PaintLife`): submits `KRUShadow` at `nZ = pos.z + *height + extra_z`.
- `0x004f9d30` (`PaintName`): calls `g_pRepresent->OutputText(..., world_x, world_y, color, 0, *height + extra_z, 0)`.

---

## 3. Legacy PAK Table Census

### 3.1 `人物类型.txt` (`file_0126_0x64d8690e.dat`, 2,265 data rows)

| Row | Display Type | Kind | `高度` (`height`) | `缩放比例` (`scale`) |
| ---: | :--- | :--- | ---: | ---: |
| 2 | `标准男主角` | `主角` | `130` | `60` |
| 3 | `魁梧男主角` | `主角` | `135` | `60` |
| 4 | `性感女主角` | `主角` | `130` | `60` |
| 5 | `娇小女主角` | `主角` | `110` | `60` |
| 6 | `木人桩` | `普通npc` | `130` | `50` |
| 12 | `饿狼` | `普通npc` | `80` | `70` |
| 14 | `蜘蛛` | `普通npc` | `90` | `70` |
| 21 | `老虎` | `普通npc` | `110` | `60` |

- Aggregate across 2,265 rows: **2,212 non-zero heights**, 53 zero/empty; min `30`, max `630`, median `140`; most common values: `130` (649), `140` (473), `150` (166), `100` (141), `200` (114), `160` (101).

### 3.2 `特殊坐骑动作路径表.txt` (`file_0022_0xf0d83de.dat`, 100 data rows)

- `data_row = 0..19` are `马00..马19` (empty `AniPath`, `Height = 0`).
- 41 data rows have non-zero `Height`; 1 of those 41 (`data_row = 75`, `斑马`, `Height = 50`) has an empty `AniPath`, leaving **40 active non-zero special mount heights** after the `0x005f328d` `AniPath[0] != 0` gate (added on top of the `+35` mounted offset), e.g., `data_row = 46` `玉麒麟 = 50`, `47` `火麒麟 = 50`, `49` `象 = 100`, `53` `牦牛 = 50`, `61` `白兔子 = 50`, `64` `飞天御鹿（红） = 50`.

---

## 4. `represent3.dll` Isometric Z-Projection Proof

1. **`LookAt` (`0x10029d30..0x10029fcd`):**
   - `at = (focus_x, focus_y - 80, focus_z)` (`0x10029d42: sub eax, 0x50`).
   - `eye = (focus_x, (focus_y - 80) + d, focus_z + d * C)` where `d = *(f32*)0x1011d518 = 6200.0` and `C = *(f64*)0x1011d510 = 0.5773500204086304` (`= tan(30°) = 1/√3`), with `up = (0, 0, 1)`.
   - Resulting D3D left-handed view basis (`0x10070b26`): `xaxis = (1, 0, 0)`, `yaxis = (0, -0.5, +0.8660254)`, `zaxis = (0, -0.8660254, -0.5)`.
   - `OutputText` (`0x1002698b..0x100269fe`) transforms `(world_x, world_y, nZ)` through this view-projection matrix (`0x1006f472`), so `Δz` shifts screen Y by **`-0.8660254 * Δz * zoom_scale`**.
2. **`ViewPortCoordToSpaceCoord` (`0x1002a401..0x1002a452`):**
   - Computes `world_y = cam_y + 2.0 * rel_y + ((nZ * 0x377) >> 9)` (`0x377 = 887`, `887/512 = 1.732421875 ≈ √3`).
   - Because `((nZ * 887) >> 9)` is added **after** `fadd st(0), st` (`2.0 * rel_y`), it is in **world-Y** units. Solving for `rel_y` gives:
     - `rel_y = (world_y - cam_y - ((nZ * 887) >> 9)) * 0.5 ≈ 0.5 * dy - 0.86621 * nZ`.
   - `LookAt` and `ViewPortCoordToSpaceCoord` agree to 4 significant figures (`0.8660` vs `0.8662`).

### Pixel Comparison (`标准男主角`, `height = 130`, `scale = 60%`, ~108 px mesh height at `zoom = 5500` / `scale = 1.0`)

| Configuration | HP Bar (`z_off = 0`) | Nameplate (`z_off = +20`) | Visual Result |
| :--- | ---: | ---: | :--- |
| **Current Rust** (`stature_offset = 0`, 2x Z bug) | `0 px` above feet | `34 px` above feet | Centered on body/torso |
| **Stature only** (`stature_offset = 130`, 2x Z bug unfixed) | `225 px` above feet | `259 px` above feet | Floating >2x character height above head |
| **Legacy `represent3.dll` & Fixed Rust** (`stature_offset = 130`, `0.5 * ((dz * 887) >> 9)`) | **`112.5 px`** above feet | **`129.5 px`** above feet | Directly above the ~108 px head |

---

## 5. Rust Codebase Audit

1. **`crates/jx2-render/src/coords.rs` & dependent projection sites:**
   - `world_to_screen` (`coords.rs:360-368`): subtracts `elevation_px = ((delta_z * 887) >> 9)` directly in screen space (`dy * 0.5 - elevation_px`) instead of `(dy - elevation_world_y) * 0.5`.
   - `screen_to_world` (`coords.rs:441-445`): computes `(rel_y + elevation_px) * 2.0` (adding `2 * ((delta_z * 887) >> 9)` instead of `((delta_z * 887) >> 9)`).
   - `build_isometric_view_proj` (`coords.rs:407-419`): uses `elevation_factor = 887.0 / 512.0` instead of `887.0 / 1024.0` (`0.5 * 887.0 / 512.0`).
   - `build_entity_world_transform` (`coords.rs:475-476`) and `build_3e_world_transform_with_pivot` (`crates/jx2-screens/src/world_renderer.rs:1718, 1737-1738`, called by `build_3e_world_transform` and line `1020`): divide model-Y by `elevation_factor` so 3D models project `1.0 * s * my_up` screen pixels; updating both to the shared `Z_ELEVATION_SCREEN_FACTOR = 887.0 / 1024.0` keeps 3D model and `.3e` sizes invariant while fixing world-Z projection (`stature_offset`, `map_z`, leap height, `.3e` emitter `height`).
   - Related sites & tests: `is_overhead_potentially_visible` (`crates/jx2-world/src/render_bridge.rs:2124-2125`), stale comment in `crates/jx2-render/src/entity_pipeline.rs:3206-3209`, hardcoded 2x helper `expected_iso_screen` in `crates/jx2-world/tests/world_overhead_tests.rs:221-233`, `elev_factor` in `world_visual_transform_tests.rs:212` / `skill_vfx_socket_tests.rs:243`, and `stature_offset = 60` clipping at 1.6x zoom in `world_overlays_seam_tests.rs:1210, 1225, 1305`. (`crates/jx2-render/src/map_data.rs:564` `self.y1 - ((self.z1 * 887) >> 9)` is in world-MPS-Y units and already correct.)
2. **`crates/jx2-render/src/npcres.rs`:**
   - Already parses `高度` from `人物类型.txt` into `CharacterTypeEntry::height: f32` (`npcres.rs:306, 615`, exposed on `NormalNpcResolvedRes::height`), except `parse_character_types` (`npcres.rs:1349-1351`) uses `.unwrap_or(130.0)` instead of legacy `0.0` (wrongly lifting 53 empty-height rows such as `箱子`/`maptrap*` to `130`).
   - Does not yet parse `\settings\npcres\特殊坐骑动作路径表.txt` (`AniPath` + `Height` by 0-based data row index).
3. **`crates/jx2-world/src/{entity.rs, sync.rs, world.rs, render_bridge.rs, tick.rs, nameplate.rs}`:**
   - `stature_offset` is `0` at all 4 spawn sites (`sync.rs:872, 2023`, `world.rs:1095, 3562`) and never updated.
   - `WorldEntity::equipment` tracks active mount state in `equipment.is_riding: bool` and the horse row in `equipment.ids.horse: i16` (there is no `equipment.horse` field, and `ids.horse` stays non-zero across dismount/remount via `S2C 0x27` cmd `5`/`6`).
   - `WorldSimulation::apply_decoded_server_packet` (`tick.rs:116-220`) currently omits `ServerPacket::NpcSecondarySync(p) => Some(p.id)` in `packet_identity_target_dw_id` (`tick.rs:38-47`), and `DurationIdentity::Player` does not include `ids.horse`. Tracking a dedicated `StatureIdentity` (`is_player`, `display_type`, `is_riding`, `ids.horse`) syncs `WorldEntity::stature_offset` via `WorldRenderBridge::sync_entity_stature` only on spawn or stature-identity change (preventing unrelated `NpcSecondarySync` packets such as `cmd_state == 0x0b` in `persist_sfx_tests.rs` from clobbering synthetic test values).
   - Populating `WorldEntity::stature_offset` automatically fixes all overhead consumers (`render_bridge.rs:1384, 2074`, `crates/jx2-screens/src/world_overlays.rs:85`, `crates/jx2-screens/src/host/player_interact.rs:69`) plus `EntitySfxAnchor::stature_height` (`render_bridge.rs:1378, 1694`).
   - `nameplate::build_overhead_with_offset` (`nameplate.rs:200-212`) does not yet apply doing-state vertical `extra_z` for `NpcDoing::SpecialSkill` (`0x0d` Sit ramp to `-45`) and `NpcDoing::Special1..=Special3` (`0x0e..=0x10` leap arc `0..=+100`), which should also be shared with `is_overhead_potentially_visible` (`render_bridge.rs:2074`).

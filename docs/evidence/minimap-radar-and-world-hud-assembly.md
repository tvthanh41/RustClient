# Evidence: World Map Initial Focus Race, Minimap Radar JPEG/Scale/Labels, Core World HUDs & Atlas Recovery

- **Binary / Artifacts:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,update_c,maps,resource,ui,settings}.pak` (`EopiVip.ini` mount order)
- **Date:** 2026-12-07
- **Confidence:** `observed` (direct Rust source inspection, live PAK probing across Maps 100/200/300/350, x86 disassembly of `z_unpacked.exe`)
- **Reproduce:**
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x005dc040 --stop-address=0x005dc1b0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x00680500 --stop-address=0x00680b80 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x00623330 --stop-address=0x00623450 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
- **Used by:** [TASK-22-05](../tasks/FEAT-22/Task-22-05.md), [TASK-22-14A](../tasks/FEAT-22/Task-22-14A.md), [TASK-22-14B](../tasks/FEAT-22/Task-22-14B.md), [TASK-22-15A](../tasks/FEAT-22/Task-22-15A.md), [TASK-22-15B](../tasks/FEAT-22/Task-22-15B.md), [TASK-22-16](../tasks/FEAT-22/Task-22-16.md), [TASK-22-17A](../tasks/FEAT-22/Task-22-17A.md), [TASK-22-17B](../tasks/FEAT-22/Task-22-17B.md), [TASK-22-18](../tasks/FEAT-22/Task-22-18.md)

---

## 1. Real Client Map Bounds & `S2cSyncWorld` `(0, 0)` Race Proof

- **Verified healthy on real client PAKs (`D:\Games\Volam\Client-2021-Offline-Original`):**
  - `InstallRoot::package_ini()` selects `EopiVip.ini` (14 mounted PAKs: `shiina`, `font`, `update`, `update_c`, `settings`, `maps`, `resource`, `ui`, `image`, `uimage`, `spr`, `sound`, `script`, `music`).
  - `\maps\map_list.ini` (`update_c.pak` `0x27e6088c`, 47,665 B, 663 maps) parses cleanly with `MapList::parse`.
  - All 7 `\settings\npcres\*.txt` tables, `\settings\npcs.txt` (`0x38ebcb17`), `\settings\map_links.ini` (`0x637af7ec`), and `\settings\npcres\character_name_color.ini` (`0x049f95b9`) resolve under `EopiVip.ini`.
  - Starting map asset checks (`streaming_radius = 3`, 7x7 regions):

| Map ID | Name (TCVN3) | `.wor` `rect` (`maps.pak`) | Center 3x3 `Region_C.dat` | 7x7 Tile / GObj / BObj `.spr` (`resource.pak`) | Minimap `*24.jpg` (`maps.pak`) | JPEG Dims & px/region |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `100` | Tuyền Châu | `76,85,105,102` (30x18) | 9/9 | 85/85, 48/48, 206/206 | `0xcef0e970` HIT | `960x576` (`32.0x32.0`) |
| `200` | Biện Kinh | `67,77,105,100` (39x24) | 9/9 | 147/147, 76/76, 290/290 | `0x54561714` HIT | `1248x768` (`32.0x32.0`) |
| `300` | Thành Đô | `94,99,131,119` (38x21) | 9/9 | 174/174, 60/60, 277/277 | `0xf7d20b09` HIT | `1184x672` (`31.2x32.0`) |
| `350` | Tương Dương | `79,84,104,99` (26x16) | 9/9 | 178/178, 75/75, 322/322 | `0x4969fb5b` HIT | `832x544` (`32.0x34.0`) |

- **`S2cSyncWorld` `(0, 0)` fallback race (`host.rs:7566-7586, 9135-9155`, `world_map_runtime.rs:40-220`):**
  - When `S2cSyncWorld` sets `subworld_id` before `local_player` has non-zero coordinates, `host.rs:7571` falls back to `(0, 0)` instead of `world.subworld.center_region` (unpacked from `S2cSyncWorld.region_id` at `world.rs:587`) or `.wor` center.
  - Because **zero real JX2 `.wor` rects contain `(0, 0)`**, `ActiveRegionGrid::update_focus(vfs, (0, 0))` loads **0 regions**, latches `active_map_id = Some(id)` and `last_region_coord = Some((0, 0))`, installs an empty `ObstacleGrid`, and `sync_world_camera_to_local_player` leaves `camera` at `(0, 0, 0)` -> black screen. Furthermore, `failed_map_load = VfsFailure(map_id)` (`world_map_runtime.rs:91`) permanently blocks retries.

---

## 2. Minimap Radar JPEG, Scale & Label Contract (`z_unpacked.exe`, `0xa1b1d57c`, `0x7d4f1e51`)

- **Minimap Radar JPEG Loader (`z_unpacked.exe` `VA 0x005dc040..0x005dc1b0`):**
  - `0x005dc084`: `sprintf(buf, "%s24.jpg", map_path)` (`0x00887f80 = "%s24.jpg"`), loads JPEG via `0x0085f0a4`.
  - `0x005dc10c`: `origin_mps_x = wor_rect_left << 9` (`* 512`).
  - `0x005dc121`: `origin_mps_y = wor_rect_top << 10` (`* 1024`).
  - `0x005dc150` / `0x005dc173`: scale factors **`16` MPS_X per JPEG pixel (`<< 4`, `1/16`)** and **`32` MPS_Y per JPEG pixel (`<< 5`, `1/32`)** (`1` region = `512x1024` MPS = `32x32` minimap pixels).
  - Regional map (`0x7d4f1e51`) renders the same `*24.jpg` mapped into `[MapRect]` (`Left=2, Top=40, Width=252, Height=252`).
- **Minimap Widget Contract (`0xa1b1d57c` in `shiina.pak`, `KUiMiniMap` `VA 0x0068050c..0x00680b79`):**
  - `[txtSceneName]` (`Left=35, Top=25, Width=110, Height=8`): map display name (`MapListEntry::name_utf8`).
  - `[txtScenePos]` (`Left=39, Top=41, Width=56, Height=8`): current player coordinate formatted at `0x00680aed..0x00680b75` as `(mps_x >> 8)` / `(mps_y >> 9)` separated by `'/'` (`0x2f`).
  - `[txtFlagPos]` (`Left=39, Top=156, Width=56, Height=8`, INI default `$Text=-/-`): flag/destination coordinate or `"-/-"` (`0x0068000a`).
  - `[txtTime]` (`Top=60, Left=132, Width=12, Height=14`): in-game hour name from `\ui\common\time_setting.ini` (`0x16b2be43` in `ui.pak`).
  - `[MapRect]` (`Left=4, Top=41, Width=127, Height=127`): cropped `*24.jpg` centered on player + entity dots + arrow/flag.
- **Rust defects (`minimap.rs:12,113-235`, `world_map.rs:404-415`, `host.rs:1153-1162`):**
  - `LEGACY_CLIENT_PAKS` omits `"maps.pak"`, preventing `PakSpriteSource` from reading `*24.jpg` from `maps.pak`.
  - Neither `minimap.rs` nor `world_map.rs` loads or renders `*24.jpg` (only colored quads on a black `MapRect`).
  - `txtSceneName`, `txtScenePos`, `txtFlagPos`, and `txtTime` are never updated (leaving blank header + `-/-` footer).
  - `minimap.rs:12` hardcodes `PIXELS_PER_MPS = 1.0`, **16x (X) / 32x (Y) too large** vs `1/16` and `1/32`.

---

## 3. World Entry Persistent HUD Assembly (`VA 0x00623338..0x0062344a`)

| Call VA | Legacy RTTI Class | Layout INI (`\ui\第三版\...`) | PAK Hash | PAKs | RustClient Status |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `0x623338` | `KUiMiniMap` | `小地图_小窗口.ini` | `0xa1b1d57c` | `shiina,ui` | Opened (missing JPG/text/scale) |
| `0x62333d` | `KUiRoleStatus` | `主界面-头像血条小窗口.ini` | `0x96211aae` | `shiina,update_c,ui` | **Missing** (HP/MP/Sta/Exp/Lvl/Buffs) |
| `0x623342` | `KUiSystemStatus` | `主界面-左上角时间框.ini` | `0x3c92c2b5` | `shiina,ui` | **Missing** |
| `0x623347` | `KUiTeamOverview` | `队伍一览信息.ini` | `0x0fd376e4` | `shiina,ui` | Opened (hidden solo) |
| `0x62334c` | `KUiGatherProgress` | `主界面-聚气进度条.ini` | `0xcef6b2cb` | `shiina,update_c,ui` | **Missing** (cast/gather progress bar) |
| `0x623351` | `KUiComposeProgress` | `主界面-合成进度条.ini` | `0x0d8efa20` | `shiina,update_c,ui` | **Missing** |
| `0x623356` | `KUiSkillBar` | `左右键技能框.ini` | `0xbf32c1af` | `shiina,update_c,ui` | **Missing** (L/R active skill slots) |
| `0x62335b` | `KUiMsgCentrePad` | `消息集合面板_左.ini` | `0x181bce67` | `shiina,update_c,ui` | Opened (composed w/ `0x0c294e41`) |
| `0x623360` | `KUiPlayerBar` | `主界面-主角主操作栏-小.ini` | `0x0c294e41` | `shiina,update_c,ui` | Opened (composed into `0x181bce67`) |
| `0x623365` | `KUiQuickBar` | `主界面-快捷栏.ini` | `0xf6ac8088` | `shiina,update_c,ui` | Opened |
| `0x62336f` | `KUiInteractiveBar` | `主界面-交互栏.ini` | `0xf9a4d907` | `shiina,update_c,ui` | **Missing** (trade/party/friend/follow bar) |

- **`KUiRoleStatus` (`0x96211aae`, 240 sections in `shiina.pak`) widgets:** `[Main]` (`28,0,348x43`), `[BtnLevel]` (level), `[Life]`/`[LifeTxt]` (HP bar + text), `[LifeOuterWound]`/`[LifeInnerWound]` (wounds), `[Mana]`/`[ManaTxt]` (MP bar + text), `[Sta]`/`[StaminaTxt]` (Stamina bar + text), `[Exp]`/`[ExpTxt]`/`[Ico-Exp]` (Exp bar + %), `[BtnRank]` (rank), `[StatusPic0..N]` + `[txtStatusLeftTime]` (buff/debuff icons + timers).
- **Target HP bar:** Legacy `z_unpacked.exe` RTTI (`0x008fb9d0..0x00901224`) has no separate `KUiTarget` window class; target HP renders as the world-space overhead bar/nameplate (`crates/jx2-screens/src/world_overlays.rs`).

---

## 4. `TerrainTextureAtlas` `AtlasFull` Silent Drop

- `WorldGpuRenderer` (`crates/jx2-screens/src/world_renderer.rs:160-169`) only clears `TerrainTextureAtlas` (`8192x8192`) on `map_id` change.
- Walking across large maps (`39x24` regions) accumulates tiles until `ShelfAtlasPacker` returns `AtlasFull`, which `sync_region_textures_to_atlas` (`crates/jx2-render/src/scene.rs:155-163`) silently ignores, causing missing terrain/building tiles during long exploration.


---

## Addendum (2026-12-07) — PAK Precedence, `UiSpriteAtlas` Sizing, Real HUD INI Quirks & `KUiRoleStatus` Buff Mapping

### 1. PAK Precedence (`package.ini`)
- `update_c.pak` overrides `ui.pak` for `0x96211aae` (`KUiRoleStatus`, 27,075 B / 174 `StatusPic*`), `0xbf32c1af` (`KUiSkillBar`, 1,231 B), `0xcef6b2cb` (`KUiGatherProgress`, 487 B), and `0xf9a4d907` (`KUiInteractiveBar`, 4,220 B).
- `ui.pak` wins for `0x16b2be43` (`\ui\common\time_setting.ini`, 963 B) and `0x3c92c2b5` (`KUiSystemStatus`, 258 B).

### 2. `\ui\common\time_setting.ini` (`0x16b2be43`) & `DEFAULT_ATLAS_SIZE = 4096`
- `HourName=` values are **TCVN3 delimited by `/`** (trailing `/`, NOT `|` despite the GBK comment): `Tý/Sửu/Dần/Mão/Thìn/Tỵ/Ngọ/Mùi/Thân/Dậu/Tuất/Hợi/`.
- **Atlas sizing safety:** Workspace uses `wgpu 30.0.1` with `wgpu::Limits::default()` (`max_texture_dimension_2d = 8192`) in both `crates/jx2-render/src/context.rs:144,231` and zero `downlevel_defaults` calls. Bumping `DEFAULT_ATLAS_SIZE` from `2048` to `4096` (`crates/jx2-ui/src/render/atlas.rs:18`, automatically raising `decode_jpeg` cap in `sprites.rs:169`) safely fits `1248x768` `*24.jpg` + `800x600` WorldMap + all HUDs.

### 3. `KUiRoleStatus` (`0x96211aae`) Real INI Quirks & `z_unpacked.exe` Buff Mapping
- **Real INI quirks requiring normalization:**
  - `[BtnRank_01..03]` exist without `AutoAglin=1` on `[BtnRank]` -> must strip `BtnRank_01..03`.
  - `174` (`update_c.pak`) / `210` (`ui.pak`) `StatusPic*` sections omit `Hide=1` -> must hide all `StatusPic*` on init to prevent screen flooding & atlas overflow.
  - `[Img18]` references `18_32.png` (`.png` unsupported by `PakSpriteSource`) -> must hide/clear `Img18`.
  - `[Ico-Life]`, `[Ico-Mana]`, `[Ico-Sta]` use bracketed `._Parent=[Life]` / `[Mana]` / `[Sta]` -> must strip `[`/`]` brackets so parent resolution succeeds.
  - `[LifeTxt]`, `[ManaTxt]`, `[StaminaTxt]`, `[ExpTxt]` omit `._WndType` (parse as `WndWindow`) -> must set `WndClass::WndText`.
  - `[BtnLevel]`, `[Ico-Exp]`, `[BtnRank]` are `WndLabeledBtn` -> update `$Label` (not `$Text`).
  - `[Life]`, `[LifeOuterWound]`, `[LifeInnerWound]`, `[Mana]`, `[Sta]`, `[Exp]` are `WndWindow` with `PartType=1`, `ShadowColor=0,0,0` (or wound colors), `ShadowColorAlpha=128`, no `Image=` -> render right-to-left dark mask over missing portion `[fill_w..width]` on top of `[Main]` `x血条.spr`.
  - Hide placeholder/data sections: `LifeOuterWoundTxt`, `LifeInnerWoundTxt`, `txtStatusLeftTime*`, `HealthExp`, `CustomStatePic`, `CustomStateDesc`, `StatusPicOffset`, `VirtualWnd`.
- **Exact `status_id -> StatusPic` mapping (`z_unpacked.exe VA 0x0067de80..0x0067e2b5`, `0x0067f28f..0x0067f82c`):**
  - `status_id` in `0..=153`: directly indexes `StatusPic{status_id}`.
  - `status_id` in `154..=163`: routes to `CustomStatusPic[status_id - 154]` using `[CustomStatePic]` (`Image_0..7`) & `[CustomStateDesc]` (`Desc_0..19`).
  - Active slot `k` (`0..20`) positions icon at `(m_SlotPos[k].x + StatusPicOffset.X, m_SlotPos[k].y + StatusPicOffset.Y)` (`StatusPicOffset`: `X=290, Y=-48`; `m_SlotPos[0..19]` cached from initial `StatusPic0..19` positions).
  - Remaining time `sec`: `< 0` -> `"N/A"`, `sec / 3600 > 0` -> `" {}h"`, `(sec % 3600) / 60 > 10` -> `" {}m"`, else `"{}:{:02}"`, drawn at `(slot_x + Offset.X - 1, slot_y + Offset.Y + icon_h + 8)`.

### 4. `KUiSkillBar`, `KUiSystemStatus`, `KUiGatherProgress`, `KUiInteractiveBar` Real INI Inventories
- **`KUiSkillBar` (`0xbf32c1af`, 9 sections):** `[wndMain]` (`AutoAglin=1`, `Left=395, Top=548`), `[wndMain_01..03]`, `[ImediaRightSkill]`, `[RightUseLevelNum]` (`Heigh=12`), `[ImediaLeftSkill]`, `[LeftUseLevelNum]`, `[txtCurBooks]` (`$Text=0`). **No popup/toggle buttons exist.** Preserve `wndMain_01..03` for `UiTree::resolution_sections`; reparent the 5 child sections to `wndMain`.
- **`KUiSystemStatus` (`0x3c92c2b5`, 2 sections):** `[Main]` is **top-right** (`Left=660, Top=2, 132x22, DummyWnd=1, AutoAglin=1`) with single child `[txtGameTitle]` (`WndText`).
- **`KUiGatherProgress` (`0xcef6b2cb`):** `[Main]` + `[Main_01..03]` (`AutoAglin=1`), `[ProgressBar]` (`ShadowColor=0,0,0, ShadowColorAlpha=128`), `[TxtDiscrib]` (`WndText`).
- **`KUiInteractiveBar` (`0xf9a4d907`, 23 sections):** `[WndMain]` + `[WndMain_01..03]` (`AutoAglin=1`), unparented `[BntJiaoHu]` & `[ImgEnergyProcess]` (must reparent to `WndMain`), data sections `[UiConfig]` & `[test]` (hide), `[BtnExpand]`/`[BtnUnexpand]` (`237,-4`), and `[BntJiaoHu1..10]`: `1`=Trade (`Giao dịch`), `2`=Party (`Tổ đội`), `3`=Friend (`Hảo hữu`), `4`=ViewStall (`Xem bày bán`), `5`=ViewEquip (`Tìm hiểu`), `6`=Follow (`Theo sau`), `7`=Whisper (`Chat mật`), `8`=QuickGather (`DummyWnd=1`), `9`=Battlefield `[B]`, `10`=Help `[F1]`.

## Addendum (2026-12-14)
- **Correction to §2 (`origin_mps_x/y`):** Disassembly of `0x004dda30` and `KScenePlaceMapC::Load` (`0x005dc040..0x005dc121`) proves that `origin_mps_x/y` is loaded from `\maps\<folder>.ini` `[Main] MapLTRegionIndex` (`lt_rx << 9`, `lt_ry << 10`), **not** from `.wor` `[MAIN] rect` (`wor_rect_left/top`). Across all 638 real-client maps with `.ini` files, `247` (`38.7%`) differ from `.wor` `rect_left/top` (e.g., Map `116` `Vương Mẫu động-3` differs by `-2` regions = `-64 px` in X). Furthermore, `0x005dc147..0x005dd350` clamps minimap focus to `*24.jpg` bounds and projects both local player and NPCs from the clamped viewport origin. See [minimap-origin-mapltregionindex-and-bounds.md](minimap-origin-mapltregionindex-and-bounds.md) (`TASK-22-97A`, `TASK-22-97B`).

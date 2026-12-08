# Evidence: F3 Character Sheet (`0x7a35dec6` / `0x3c652479`), Invisible `\u{2014}`, HUD Z-Order & Legacy Chat/Quickbar

- **Binary / Artifacts:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,ui,image,uimage}.pak` (`0x7a35dec6`, `0x3c652479`, `0x4b7593bb`, `0x181bce67`)
- **Date:** 2026-12-07
- **Confidence:** `observed` (direct PAK INI extraction, item/skill `.spr` resolution checks across all 29 item tables & `skill_res.txt`, Rust source & binary string inspection)
- **Reproduce:**
  - Inspect offsets `0x499d40..0x49a00c` and `0x493985` in `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - Inspect `crates/jx2-ui/src/{shell/mod.rs, item_screen.rs}`, `crates/jx2-screens/src/host/{chat.rs, skill_screen.rs}`
- **Used by:** [TASK-22-19](../tasks/FEAT-22/Task-22-19.md), [TASK-22-20A](../tasks/FEAT-22/Task-22-20A.md), [TASK-22-20B](../tasks/FEAT-22/Task-22-20B.md), [TASK-22-21A](../tasks/FEAT-22/Task-22-21A.md), [TASK-22-21B](../tasks/FEAT-22/Task-22-21B.md), [TASK-22-22A](../tasks/FEAT-22/Task-22-22A.md), [TASK-22-22B](../tasks/FEAT-22/Task-22-22B.md), [TASK-22-22-01](../tasks/FEAT-22/Task-22-22-01.md)

---

## 1. `DawnUiShell` Flat Screen Stack & Chat-Over-F3 Z-Order Root Cause

- `DawnUiShell` (`crates/jx2-ui/src/shell/mod.rs:154-183, 661-672`) maintains a flat `screens: Vec<OpenScreen>` with only `modal: bool` and `closable: bool` — no persistent HUD layer below normal windows.
- Every left `MouseDown` calls `self.move_to_top(target)` (`shell/mod.rs:662-672`).
- `compose_legacy_chat_layout` (`crates/jx2-screens/src/host/chat.rs:118-166`) reparents `KUiPlayerBar` (`0x0c294e41`, bottom action buttons including `BtnRoleInfo`, `BtnDaoJu`, `BtnSkill`, `BtnRenWu`) into `LEGACY_CHAT_PANEL_HASH` (`0x181bce67`, expanded to `800x246`).
- Clicking any bottom-bar button (e.g. `BtnDaoJu` after F3 is open) or clicking Chat triggers `MouseDown` on `0x181bce67` -> `move_to_top` promotes Chat+PlayerBar **above F3**, obscuring the lower half of F3.
- Note: `crates/jx2-screens/tests/chat_commands_links_news_tests.rs:628-670` (`filter_tab_click_does_not_raise_overlapping_screen_behind_chat`) currently asserts/relies on clicking `WndMain` raising Chat above F3.

---

## 2. F3 Character Sheet (`0x7a35dec6` + `0x3c652479`) Audit

Binary string anchors in `z_unpacked.exe` (`0x499d40..0x49a00c`, `0x493985`) confirm `KUiPlayerAttributePad` / `KUiState` binds `TextAttrs`, `_txt%d`, `_Tip%d`, `_YOffset_Add1`, `_YOffset_Add2`, `AttributeTextClr`, `PotentialPointColor`, `TxtCurLevelExp`, `TxtNextLevelExp`, `txtElementDefend_%d`, `txtElementAttack_%d`, `imgElement_%d`, `Obj_%d`, `WndSubTitle`.

| Legacy Section (`0x7a35dec6` / `0x3c652479`) | Legacy Meaning | Rust State (`item_screen.rs`) | Gap |
| :--- | :--- | :--- | :--- |
| `WndSubTitle` (`0x7a35dec6`) | Player name | 0 refs | Never bound (`WorldEntity.name` exists) |
| `WndLabel` (`0x7a35dec6`) | Gender | 0 refs | Never bound (`WorldEntity.sex` exists) |
| `BtnInfoPad_1..4` (`0x7a35dec6`) | `Tin tức`, `Thú nuôi`, `Thông tin sư đồ`, `Thông tin kết hôn` | `item_screen.rs:340-352` | Disabled (`script: None`); tabs 3-4 (`Width=75, Font=12`) clip text |
| `Obj_0..12`, `Obj_17..28` (`0x3c652479`) | 25 Equipment slots | `item_screen.rs:373-376, 1307-1327` | Wired (`EQUIP_SLOT_COUNT=36`); empty only when `S2C 0x31` dropped |
| `RoleImg`, `ChangeModelView`, `SelfImage`, `RoleDetail`, `Bntzouzuang`, `Bntyouzuang`, `CheckButton` | 3D paperdoll preview + rotate + coat toggle | `item_screen.rs:358-382` | Hidden / no-op (no 3D paperdoll render pass) |
| `TxtCurLevelExp` (`$PrefixText=Hiện tại:`) | Current EXP | `item_screen.rs:391, 2368-2426` | Reads `local_experience()`; fallback `\u{2014}` invisible |
| `TxtNextLevelExp` (`$PrefixText=Tăng cấp:`) | Next-level EXP | `item_screen.rs:392, 2373` | Hardcoded `"\u{2014}"`; level EXP table not loaded |
| `txtElementDefend_0..4`, `txtElementAttack_0..4` | 5-Element Resist & Attack (`Kim/Mộc/Thủy/Hỏa/Thổ`) | 0 refs | Missing `._WndType=WndText` in INI -> parsed as `WndWindow`; never bound/populated |
| `TextAttrs` (`_txt1.._txt25`, `_Tip1.._Tip25`) in `AttributePad` | 25 Vietnamese stats (`Sinh lực`, `Nội lực`, `Ngoại công`, `Nội công`, `Sát thương`, `Chính xác`, `Ngoại phòng`, `Nội phòng`, `Né tránh`, `Chí mạng`, `Bạo kích`, `Bạo phòng`, `Bạo kích cộng thêm`, `Miễn giảm bạo kích`, `Phá địch`, `Vô cụ`, `Tốc độ xuất chiêu`, `Tốc độ đánh thường`, `Tốc độ di chuyển`, `Sức mạnh`, `Thân pháp`, `Nội công`, `Gân cốt`, `Linh hoạt`, `Tiềm năng`) | `item_screen.rs:390` hides `TextAttrs`; `630, 1380, 1514-1566` draw English `"Outer damage"`, `"Inner damage"`, `"Remain:"`, `"Str/Vit/Dex/Eng/Ins"` | 17 of 25 rows unrendered; `vital_sync` HP/MP (`entity.rs:289-296`) unread by UI; base stat order wrong (`Str,Vit,Dex,Eng,Ins` vs `Str,Dex,Eng,Vit,Ins`); `"AttribPoint"` lookup (`item_screen.rs:2200`) misses and places `Remain:` above stats |

---

## 3. Invisible Unicode `\u{2014}` in ASF Bitmap Fonts

- `crates/jx2-ui/src/item_screen.rs` lines `1395`, `1517`, `1519`, `1565`, `2372`, `2373` emit Unicode em-dash `"\u{2014}"`.
- `crates/jx2-text/src/encoding/tcvn3.rs:107-116` (`char_to_tcvn3`) returns `None` for `U+2014` (absent from `TCVN3_HIGH_TABLE`).
- `crates/jx2-text/src/font/fallback.rs:84, 129-143` (`CompositeFont::glyph`) falls through to `NoFallbackFont`, returning `None` and rendering nothing.

---

## 4. Real PAK Item & Skill Icon Verification

- `open_legacy_sprite_source` (`crates/jx2-screens/src/host.rs:1153-1179`) mounts `LEGACY_CLIENT_PAKS` (`shiina.pak`, `update.pak`, `update_c.pak`, `resource.pak`, `ui.pak`, `image.pak`, `uimage.pak`, `spr.pak`).
- Probed directly on `D:\Games\Volam\Client-2021-Offline-Original\data\`:
  - `ItemAttributeTables::from_vfs` succeeds (`item_attribute.txt` `0x59b92c17`, `weapon_enhance.txt` `0x11d458d3`).
  - All 29 `T1_ITEM_TABLE_PATHS` exist in `shiina.pak` with `.spr` paths at `col[18]` (`crates/jx2-item/src/catalog.rs:313-317`); ~99.9% of sampled `.spr` paths resolve in `LEGACY_CLIENT_PAKS` (`image.pak`/`shiina.pak`, 31/33 in `plate_item.txt`, 100% in other 28 tables).
  - 142/142 sampled skill icons (`\settings\skill\skill_res.txt` col `36`, prefix `\uimage\技能图标\`) resolve in `uimage.pak`/`shiina.pak`.
  - F4 `[ItemBox]` (`0x4b7593bb` in `shiina.pak`) is `5x6` primary + `5x6` `F4_EXT` (`0x0fd2045a`) = 60 cells, matching `INVENTORY_GRID_COLS=5, INVENTORY_GRID_ROWS=12`.

---

## 5. Legacy Chat Layout Violations & Quickbar Item Icons

- **Chat (`crates/jx2-screens/src/host/chat.rs:518-544, 831-847, 1015-1055`):**
  - `0x181bce67` defines `[TabButtons] StartX=15, StartY=120, XOffset=55` (below `ChatRoom_List` `Height=120`) using `[TabButton]` `.spr` (`\UImage\第三版\主界面\按钮\频道分页_a.spr`). `chat.rs:526` draws synthetic solid-box tabs above `root.y` (`y = root.y - FILTER_TAB_Y_ABOVE`), extending Chat upward over F3.
  - `chat.rs:1015-1055` unconditionally draws a synthetic English `"[GUILD]"` solid box at `(root.x + 249, root.y + 150)` even in legacy mode, duplicating `BtnBangPai`.
- **Quickbar (`crates/jx2-screens/src/host/skill_screen.rs:1141-1185`):**
  - `draw_legacy_quickbar_overlay` only looks up `.spr` icons for `entry_type == 4` (skills); items/potions render as `SpriteKey::SOLID` gray boxes with raw numeric IDs.


---

## Addendum (2026-12-07) — Verbatim `0x3c652479[TextAttrs]`, Exact Row Math, and All 5 F3 Tab INIs

### 1. Verbatim `0x3c652479` Key Sections (`shiina.pak` / `ui.pak`, 16,671 B)
- `[AttributePad]`: `Left=368, Top=-58, Width=178, Height=506`, `AttributeTextClr=205,205,205`, `AttributeOuterWoundClor=255,0,0`, `AttributeInnerWoundClor=255,0,121`, `PotentialPointColor=255,206,0`.
- `[TextAttrs]`: `._Parent=AttributePad`, `Left=18, Top=13, Width=180, Height=12, Font=12, HAlign=0`, `Color=205,205,205`, `BorderColor=211,213,200`, `PrefixColor=79,142,101`, `PrefixBorderColor=0,0,0`, `_YOffset=16`, `_YOffset_Add1=5`, `_YOffset_Add2=12`.
- Paperdoll widgets: `[RoleImg]` (`100,20 158x280`), `[SelfImage]` (`48,12 158x280`), `[ChangeModelView]` (`100,20 158x280`, `_ModuleOffsetX=0, _ModuleOffsetY=-40, _ModuleScale=120`), `[RoleDetail]` (`ScaleValue=2.65,2.48,2.9,3.1`), `[Bntzouzuang]` (`360,9 15x15`), `[Bntyouzuang]` (`360,26 15x15`), `[CheckButton]` (`326,294 24x20`, `CheckBox=1`, `$Tip=Hiển thị ngoại trang`).

### 2. Exact `[TextAttrs]` Row Layout & 25-Row Mapping (`z_unpacked.exe`)
- **`KUiPlayerAttributePad::LoadScheme` (`VA 0x00733380..0x00733628`):**
  - For `i = 0..24` (INI keys `_txt{i+1}`, `_Tip{i+1}`):
    `extra = (if i >= 19 { _YOffset_Add1 } else { 0 }) + (if i >= 24 { _YOffset_Add2 } else { 0 })` (cumulative at `i = 24`!).
    `x = base_left`, `y = base_top + i * _YOffset + extra`.
  - **`KWndPrefixText` (`VA 0x0068a8c0..0x0068b670`):** `HAlign == 0` draws `{prefix} {value}` with a single ASCII space separator (no right-alignment gap).
  - **Row value colors:** `i = 0` (`Sinh lực`) forced `RGB(239, 95, 95)`; `i = 1` (`Nội lực`) forced `RGB(68, 151, 232)`; `i = 24` (`Tiềm năng`) uses `PotentialPointColor` (`255,206,0`) when `remain > 0` else `AttributeTextClr` (`205,205,205`).
- **Exact 25-row mapping (`VA 0x00733c20..0x00734050`, `0x004152b9..0x0041596c`):**
  - `0` (`_txt1` `Sinh lực`): `%d/%d` HP; `1` (`_txt2` `Nội lực`): `%d/%d` MP; `2` (`_txt3` `Ngoại công`): `%d-%d` Outer Attack; **`3` (`_txt4` `Nội công`): `%d-%d` Inner Attack (combat stat, NOT base Energy)**;
  - `4..17` (`_txt5.._txt18`): Fixed dmg, Accuracy, Outer Def `%d%%+%d`, Inner Def `%d%%+%d`, Dodge, Fatal Strike, Crit Rate, Crit Def (`_txt12`), Crit Dmg Bonus (`_txt13`), Crit Dmg Red, Armor Pierce, Dmg Negation, Cast Speed, Attack Speed;
  - `18` (`_txt19` `Tốc độ di chuyển`): walk/run speed;
  - `19..23` (`_txt20.._txt24`): `Sức mạnh` (`Str`, wire `0`), `Thân pháp` (`Dex`, wire `2`), **`Nội công` (`Eng`, wire `3` — base attribute)**, `Gân cốt` (`Vit`, wire `1`), `Linh hoạt` (`Ins`, wire `4`) -> `LEGACY_STAT_WIRE_ORDER = [0, 2, 3, 1, 4]`;
  - `24` (`_txt25` `Tiềm năng`): unallocated potential points (`%d`).

### 3. All 5 `KUiPlayerInfoFrame` (`0x7a35dec6`) Tab INIs (`z_unpacked.exe VA 0x007067a0..0x00707035`)
Scheme prefix: `\ui\第三版\`.

| Tab | Button (`0x7a35dec6`) | Label | Legacy Class | Virtual Path | PAK Hash | Root `[Main]` |
| :---: | :--- | :--- | :--- | :--- | :---: | :--- |
| `0` | `BtnInfoPad_0` | `Trang bị` | `KUiEquipPad` | `\ui\第三版\主界面-玩家信息分页-属性装备.ini` | `0x3c652479` | `10,57 360x400` |
| `1` | `BtnInfoPad_1` | `Tin tức` | `KUiPlayerBaseInfoPad` | `\ui\第三版\主界面-玩家信息分页-基本.ini` | `0xc75537f6` | `0,53` (`g社会关系.spr`) |
| `2` | `BtnInfoPad_2` | `Thú nuôi` | `KUiPlayerPetPad` | `\ui\第三版\主界面-玩家信息分页-宠物.ini` | `0x8c1b9a5e` | `0,57 390x388` |
| `3` | `BtnInfoPad_3` | `Thông tin sư đồ` | `KUiMasterPrentice` | `\ui\第三版\主界面-玩家信息分页-师徒.ini` | `0xe88e6ea9` | `5,57 331x388` (`s师徒主界面.spr`) |
| `4` | `BtnInfoPad_4` | `Thông tin kết hôn` | `KUiMarriageInfo` | `\ui\第三版\主界面-玩家信息分页-婚姻.ini` | `0x7da8d02b` | `5,57 326x388` (`j结婚_底图.spr`) |

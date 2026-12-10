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

---

## Addendum (2026-12-08) — `0x7a35dec6` `WndSubTitle` / `WndLabel` Overlap with `BtnInfoPad_1..2`

- **Used by:** [TASK-22-26](../tasks/FEAT-22/Task-22-26.md)
- **Confidence:** `observed` (live `0x7a35dec6` INI dump from `shiina.pak` + user screenshot)

1. In `shiina.pak:0x7a35dec6`:
   - `[WndTitle]` (`._Parent=MainHead`): `Left=0, Top=8, Width=340, Height=16` (`y=8..24`).
   - `[BtnInfoPad_0..2]`: `Top=31, Height=20` (`y=31..51`), spanning `x=5..233`.
   - `[WndSubTitle]`: `Left=90, Top=42, Width=96, Height=15` (`y=42..57`) — directly overlaps `BtnInfoPad_1` (`Tin tức`, `x=81..156, y=31..51`).
   - `[WndLabel]`: `Left=192, Top=43, Width=12, Height=12` (`y=43..55`) — directly overlaps `BtnInfoPad_2` (`Thú nuôi`, `x=158..233, y=31..51`) and `Width=12` clips `"Nam"`/`"Nữ"`.
2. During F3 frame normalization (`crates/jx2-ui/src/item_screen.rs`), reposition `WndSubTitle` and `WndLabel` into the non-overlapping header band above the tabs (`Top=8, Height=16`, `bottom <= 30`, with `WndLabel` `Width >= 36`) — or below the tabs without intersecting `BtnInfoPad_0..4` or `RoleImg` — while keeping `WndSubTitle` and `WndLabel` text bound for `f3_character_sheet_tests`.

---

## Addendum 2 (2026-12-08) — Complete 25-Row `[TextAttrs]` `S2C 0x34` Tags, Client-Side Dodge/Accuracy (`gblvar_cfg.ini`), `uplevel.txt`, 5-Elements & `_txt1` Clipping

- **Used by:** [TASK-22-30A](../tasks/FEAT-22/Task-22-30A.md), [TASK-22-30B](../tasks/FEAT-22/Task-22-30B.md), [TASK-22-30C](../tasks/FEAT-22/Task-22-30C.md)
- **Confidence:** `observed` (`z_unpacked.exe` `0x415095..0x41596c`, `0x508bf8..0x50a60c`, `0x514140..0x516600`, `0x5fe400..0x5fe5d5`, `0x733c20..0x734c14`; `SO2GameSvrD_unpacked.bin` `0x52fab2..0x533000`; `ServerFiles/enter_world.pcap`; `shiina.pak`/`update_c.pak`)

1. **Missing `S2C 0x34` tags (`z_unpacked.exe 0x508bf8..0x50a4c5`, `SO2GameSvrD 0x52fab2..0x533000`):**
   - `0x0a`/`0x0e`/`0x0f`: 64-bit current EXP (`KNpc+0x38a0/+0x38a4`).
   - `0x1f` (`i16`): `Tốc độ đánh thường` (`_txt18`, `attr[0x2d]`; `enter_world.pcap` F3 sends `100`).
   - `0x2c` (`u16`): `Tốc độ di chuyển` (`_txt19`, format **`%d/%d`** `walk/run` = `lo8` `attr[0x99]` / `hi8` `attr[0x9a]`; `enter_world.pcap` F3 sends `0x0e05` -> `5/14`).
   - `0x3b` (`i16`): `Sát thương` (`_txt5`, `attr[0x90]`).
   - `0x3c` (`i16`): `Chí mạng` (`_txt10`, hi8 signed `(v >> 8)` -> `attr[0x9f]`; `enter_world.pcap` F3 sends `0x0100` -> `1`).
   - `0x3d` (`i16`) + `0x3e` (`i16`) + `0x3f` (`i16`): `Ngoại phòng` (`_txt7`, format `%d%%+%d`, `0x3d` hi8 signed `attr[0x9e]` + `0x3e` `attr[0x1b]`) and `Nội phòng` (`_txt8`, format `%d%%+%d`, `0x3d` lo8 unsigned `attr[0x9d]` + `0x3f` `attr[0x1a]`; `enter_world.pcap` F17 sends `0x3f=1` -> `0%+1`).
   - `0x42` (`i16`): `Tốc độ xuất chiêu` (`_txt17`, `attr[0x92]`).
   - `0x72, 0x74, 0x76, 0x78, 0x7a` (`i16`): 5-Element Attack (`txtElementAttack_0..4`, `attr[0x191 + 2*i]`).
   - `0x73, 0x75, 0x77, 0x79, 0x7b` (`i16`): 5-Element Defend (`txtElementDefend_0..4`, `attr[0x192 + 2*i]`).
   - `0x82` (`i16`): `Bạo kích` (`_txt11`, `attr[0x1ca]`); `0x83` (`i16`): `Bạo kích cộng thêm` (`_txt13`, `attr[0x1cd]`); `0x84` (`i16`): `Bạo phòng` (`_txt12`, `attr[0x1cb]`); `0x85` (`i16`): `Miễn giảm bạo kích` (`_txt14`, `attr[0x1ce]`).
   - `0x86` (`i16`): Dodge flat bonus (`attr[0x1d0]`); `0x87` (`i16`): Accuracy flat bonus (`attr[0x1d2]`).
   - `0x89` (`i16`): `Phá địch` (`_txt15`, `attr[0x1db]`); `0x8a` (`i16`): `Vô cụ` (`_txt16`, `attr[0x1dc]`).
2. **Server delta-sync zero omission (`SO2GameSvrD 0x52fdc2..0x52fdfe`):** Server shadows start at `0` and omit tags whose value is `0` (including tag `0x1a` `Tiềm năng`). Legacy zero-initializes `KPlayer+0x665c = 0` and all `KNpc.attr[...] = 0`, displaying `0` (or `0%+0`) once `S2C 0x23` arrives — never `"-"`.
3. **Client-side Dodge (`_txt9`, `0x516260`) & Accuracy (`_txt6`, `0x5165e0`):**
   - Loaded from `\settings\datacfg\gblvar_cfg.ini` (`[GlovalVariable]`, `0x24fc8a21`, present in `update_c.pak`/`shiina.pak`/`settings_c.pak`):
     - Dodge (`attr[0x1d8]`): `trunc_f32((reborn * 10000 + (level + 1) * 400 + str * 0 + dex * 180 + eng * 0 + vit * 20 + ins * 300) / 100.0 + dodge_bonus_1d0)` (using INI coefficients `gblvar{TransLife,Level,Strength,Desterity,Energy,Vitality,Observe}2DogePara`).
     - Accuracy (`attr[0x1d9]`): `trunc_f32((reborn * 8500 + (level + 1) * 300 + str * 100 + dex * 100 + eng * 20 + vit * 20 + ins * 80) / 100.0 + accuracy_bonus_1d2)` (using INI coefficients `gblvar*2HitPara`).
4. **Next-level EXP (`TxtNextLevelExp`, `0x5fe400..0x5fe5d5`):** Loaded from `\settings\uplevel.txt` (`0x2803c186`, present in `shiina.pak`/`settings_c.pak`/`settings.pak`), row = `level + 1` (1-based line `level + 2`, `level in 1..=99`), `next_exp = col[3 + reborn*4] * 2_000_000_000i64 + col[2 + reborn*4]`.
5. **Correction to Addendum §2 (`LEGACY_STAT_WIRE_ORDER`):** Wire stat order is **1:1 `[0, 1, 2, 3, 4]`** (`[Str, Dex, Eng, Vit, Ins]`), NOT `[0, 2, 3, 1, 4]` (see [character-equip-and-stat-actions.md](character-equip-and-stat-actions.md) Addendum 2026-12-08).
6. **`_txt1` (`Sinh lực`) right-edge clipping:** `0x3c652479` defines `[AttributePad]` `Width=178` and `[TextAttrs]` `Left=18, Width=180` (`18 + 180 = 198 > 178`). Intersecting with `AttributePad.absolute` (`item_screen.rs:1547,1595,1683,1708`) cuts text width to `160px`, clipping 6-digit HP (`322499/348800`); legacy draws across the full `180px` width clamped only to F3/viewport.


---

## Addendum 3 (2026-12-08) — `S2C 0x34` EXP Bit-Shifts, Per-Term `f32` Dodge/Accuracy Accumulation & `0x7a35dec6` Header Band

- **Used by:** [TASK-22-26-01](../tasks/FEAT-22/Task-22-26-01.md), [TASK-22-30-01](../tasks/FEAT-22/Task-22-30-01.md), [TASK-22-30-02](../tasks/FEAT-22/Task-22-30-02.md), [TASK-22-30-03](../tasks/FEAT-22/Task-22-30-03.md), [TASK-22-30C](../tasks/FEAT-22/Task-22-30C.md)
- **Confidence:** `observed` (§1, §2: `objdump -d -M intel` on `C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`, SHA-256 `83ba1862…`); `derived` (§3: layout chosen from observed Addendum (2026-12-08) rects, not read from the binary)
- **Reproduce:** `objdump -d -M intel --start-address=0x00508bf8 --stop-address=0x00508d70 <z_unpacked.exe>` and `objdump -d -M intel --start-address=0x00516450 --stop-address=0x00516598 <z_unpacked.exe>`

1. **EXP tags (`KNpc+0x38a0` low32 / `+0x38a4` high32), `value` = the tag's `u16` payload:**

   | Tag | VA | Effect on the 64-bit `exp` |
   | :--- | :--- | :--- |
   | `0x0a` | `0x508bf8..0x508ca4` | `high32 = sign_extend_i16(value) as u32` (`or ecx,0xffff0000` when `value & 0x8000`); low32 unchanged |
   | `0x0e` | `0x508ca9..0x508d0b` | `exp = (exp & 0xffff_ffff_0000_ffff) \| (u64::from(value) << 16)` |
   | `0x0f` | `0x508d10..0x508d67` | `exp = (exp & 0xffff_ffff_ffff_0000) \| u64::from(value)` |

2. **Dodge/Accuracy accumulation (`0x516466..0x516595`):** each of the 7 terms is `fild(input * para)` → `fdiv 100.0` (`f64` at `0x860e60`) → `fstp` to a 32-bit slot → `fadd` into the `f32` accumulator `[ebp-0x18]`; the flat bonus (`attr[0x1d0]`) is `fild` + `fadd` with no division; the result is truncated by `_ftol2` (`0x7aa370`). Term inputs in order: `reborn`, `level + 1`, `str`, `dex`, `eng`, `vit`, `ins`.
3. **Header band choice for `0x7a35dec6`** (`MainHead` is `380x500`, see `kui-legacy-skin-widget-bindings.md` SCR-03): keep inside `x=8..336, y=8..24`, above `BtnInfoPad_0..4` (`Top=31`): `WndTitle (8, 8, 140x16)`, `WndSubTitle (152, 8, 132x16)`, `WndLabel (288, 8, 48x16)`.
   - **U-22-26-1:** the `BtnClose`/`BtnHelp` rects of `0x7a35dec6` have not been recorded. Owner: `TASK-22-26-01` (STOP if either intersects `x=8..336, y=8..24`).
4. **Fixtures:** only `crates/jx2-protocol/tests/fixtures/enter_world_frame{1,2,3}.bin` are checked in. `0x3f=1` (`enter_world.pcap` F17) is not, so tests must build it synthetically.
5. **U-3 (`reborn`):** `WorldEntity` carries no `reborn`; `character-equip-and-stat-actions.md` U-3 owns it. Until resolved, `reborn = 0` with `// TODO(FEAT-15-21-U3)`.


---

## Addendum 4 (2026-12-09) — Correction to Addendum 2 §4: 0-Based `uplevel.txt` Column Indices (`0x5fe400..0x5fe58f`)

- **Used by:** [TASK-22-30-02](../tasks/FEAT-22/Task-22-30-02.md), [TASK-22-30-03](../tasks/FEAT-22/Task-22-30-03.md), [TASK-22-30C](../tasks/FEAT-22/Task-22-30C.md)
- **Confidence:** `observed` (`objdump -d -M intel` on `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`, SHA-256 `83ba1862…`; `settings_c.pak` `0x2803c186` 25-column layout)
- **Reproduce:** `objdump -d -M intel --start-address=0x005fe4a9 --stop-address=0x005fe590 "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"`

1. **Why Addendum 2 §4 was off by one column:** At `0x5fe4f2..0x5fe511`, `z_unpacked.exe` calls `ITabFile::GetInteger` (`Shiina.dll`) with 1-based `nRow = level + 2` (`0x5fe502`) and 1-based `nColumn = j + reborn * 4 + 2` (`0x5fe4fa`, `j = 0..3`). `Shiina.dll` decrements **both** `nRow` and `nColumn` by `1` to convert to 0-based indices. Addendum 2 §4 converted `nRow` to 0-based `level + 1` but kept the 1-based `nColumn` offsets `2 + reborn*4` and `3 + reborn*4`.
2. **Corrected 0-based column layout in `\settings\uplevel.txt` (`25` columns `0..=24`, `reborn in 0..=5`):**
   - `col[1 + reborn * 4]`: EXP low (`[ebp-0x20]`, `i32` widened via `cdq`)
   - `col[2 + reborn * 4]`: `ExpAdd{reborn}` high (`[ebp-0x1c]`, `i32` widened via `cdq`)
   - `col[3 + reborn * 4]`: potential points (`[ebp-0x18]`)
   - `col[4 + reborn * 4]`: title/string column (`0x5fe530`, 1-based `reborn * 4 + 5`)
3. **Corrected formula (`0x5fe54c..0x5fe569`):** `next_exp = i64::from(col[2 + reborn * 4]) * 2_000_000_000 + i64::from(col[1 + reborn * 4])`, for `level in 1..=99` and `reborn <= 5`.

---

## Addendum 4 (2026-12-09) — F3 Secondary Tabs (`KUiPlayerInfoFrame` `0x00705c90..0x007072a5` & Tabs `1..4`)

- **Binaries / Artifacts:** `z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862…`), `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,uimage}.pak`
- **Confidence:** `observed` (`objdump -d -M intel` + PAK INI/SPR extraction across all 9 `LEGACY_CLIENT_PAKS`)
- **Reproduce:** `objdump -d -M intel --start-address=0x00705c90 --stop-address=0x007072a5 z_unpacked.exe`; `--start-address=0x007062f0 --stop-address=0x007064a0`; `--start-address=0x00786de0 --stop-address=0x00787885`
- **Used by:** [TASK-22-49A](../tasks/FEAT-22/Task-22-49A.md), [TASK-22-49B](../tasks/FEAT-22/Task-22-49B.md)

1. **Frame & Tab Gating (`KUiPlayerInfoFrame` `0x007069d0..0x0070704a`):**
   - 5 child pads: Tab 0 `KUiEquipPad` (`0x3c652479`), Tab 1 `KUiPlayerBaseInfoPad` (`0xc75537f6`), Tab 2 `KUiPlayerPetPad` (`0x8c1b9a5e`), Tab 3 `KUiMasterPrentice` (`0xe88e6ea9`), Tab 4 `KUiMarriageInfo` (`0x7da8d02b`).
   - `Initialize` (`0x007069d0..0x00706c41`) gates `MasterPrentice` (`GetGameData(0x21)`) and `MarriageInfo` (hides `BtnInfoPad_4` via `m_bPadEnabled = 0` when marriage record count `0x6886f0 == 0`), and shifts visible `BtnInfoPad_i` left contiguously (`0x00706ba1..0x00706c1e`).
   - `ActivePage(nPage)` (`0x00705c90..0x00705dd8`) copies active pad's `$WndTitle` into `WndTitle` (`+0x37d98`), calls `pad->UpdateData()`, checks `BtnInfoPad_{nPage}`, and disables the active tab button.
   - Frame overlap: `AttributePad` (`378, -1, 178×506` relative to `MainHead`) overlaps the rightmost `6 px` (`x=378..384`) of `BtnInfoPad_4` (`Left=309, Top=31, 75×20`). `BtnInfoPad_3`/`BtnInfoPad_4` (`Width=75`) both truncate to `"Thông tin .."`.
2. **Tab 1 — `KUiPlayerBaseInfoPad` (`0xc75537f6`, `shiina.pak`, 8,393 B):**
   - Constructor (`0x00706376..0x00706455`) builds `m_InfoTexts[16]` (`0x00900140..0x0090017f`) + `txtCharm` + `txtFightTeam` as **`KWndPrefixText` (`0x68b400`)**, overriding INI `._WndType=WndText`. Because `crates/jx2-ui/src/widgets/text.rs` only renders `$PrefixText` for `WndPrefixText`, keeping `WndText` hides 10/15 fields completely!
   - 16-slot `m_InfoTexts` mapping in `UpdateBaseData` (`0x00786de0..0x00787240`, `GetGameData(0)`): `[0] Name`, `[1] Id` (`Điểm sư môn`), `[2] Level` (`"%d chuyển %d cấp"`), `[3] Faction` (`Môn phái`), `[4] Title` (absent in INI), `[5] Cultural` (`Môn Hội`), `[6] Reputation` (`"%d Sao"` `Cảnh giới`), `[7] FactionContri` (`Quân hàm`), `[8] WinCount` (`Công trạng`), `[9] LoseCount` (`Trị PK`), `[10] State` (`Danh vọng`), `[11] Tong` (`Bang phái`, fallback `"Chưa"`), `[12] TongTitle` (`Chức vụ`, fallback `"Chưa"`), `[13] PKValue` (`Chân khí`), `[14] Attrib` (absent), `[15] FactionPrestige` (`Danh Vọng Sư Môn`); plus `txtCharm` (`Sức quyến rũ`), `EditNickName` (`KWndEdit`), `TitleList` (`<Hiển thị biệt hiệu>` + up to 200 titles).
   - Unloaded/colliding in legacy `LoadScheme` (`0x00787580`): `Brother`, `____txtFightTeam`, `____btnFightTeam`. Hidden: `MatePic`, `TxtMate`, `ImgMate_0..4`. Dropdown internals: `BtnScrollUp`, `BtnScrollDown`, `TitleList_List`, `TitleList_Scroll`, `TitleList_Scroll_Btn`.
3. **Tab 2 — `KUiPlayerPetPad` (`0x8c1b9a5e`, `shiina.pak`, 5,497 B):**
   - `LoadScheme` (`0x00725a20`) treats `AttrTxts`, `AttrTxtValues`, `txtPetTitle`, `btnButtons`, `imgSkillBacks`, `objSkills`, `ImgPetLocks` as template sections cloned in C++; `[PetViewBg]` `_Image01.._Image06` are static element-keyed backdrops, NOT an animated slideshow (`moving_image_spec` cycles them erroneously).
4. **Tabs 3 & 4 — `KUiMasterPrentice` (`0xe88e6ea9`, 9,080 B) & `KUiMarriageInfo` (`0x7da8d02b`, 2,540 B):**
   - INI ships developer placeholder text (`"Thời tiết hôm nay khá tốt!"`, `"%d giờ %d phút %dgiây"`, `"1000"`, `"10000"`, `"Tên nam"`, `"Tên nữ"`, `"năm %d tháng %d ngày %d"`, `"99999"`), mutually-exclusive stacked button pairs (`BtnGetTask`/`BtnCreateTask` at `127,305`; `BtnChangeWords`/`BtnConfirmChangeWords` at `228,305`), corrupted `[BtnHelp] Script=Ope? (...)`, and `388×388` Tab 4 backdrop exceeding `MainHead` (`380`).
5. **Rust root causes (`crates/jx2-ui/src/item_screen.rs`):**
   - `draw_f3_overlay` exits immediately when `active_f3_tab != 0`; `bind_legacy_f3_widgets` ignores all `TabPage_1..4` children; `set_f3_tab` never updates `WndTitle` or gates Tab 4; `f3_secondary_tabs_tests.rs` only asserted `HIDDEN`/`CHECKED` flags with `None` sprite source.
6. **Unknowns:**
   - `U-F3T-1`: S2C packet / `S2C 0x34` tag sources for unsynced Tab 1 fields (`Id`, `PKValue` Chân khí, `WinCount`, `FactionContri`, `Cultural`, `txtCharm`, `FactionPrestige`, `Reputation` Cảnh giới, `TitleList` & `EditNickName`).
   - `U-F3T-2`: Server S2C/C2S pet protocol (`KUiPlayerPetPad`).
   - `U-F3T-3`: Server S2C/C2S master/prentice protocol & `GetGameData(0x21)`.
   - `U-F3T-4`: Server S2C/C2S marriage record protocol (`KUiMarriageInfo`).

---

## Addendum 5 (2026-12-09) — Resolution of `U-F3T-1` (Tab 1 Sources, Opcodes, `U-3` Reborn) & Cross-Link to `U-F3T-2..4`

- **Binaries:** `z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862…`), `SO2GameSvrD_unpacked.bin` (`25,399,296` B)
- **Confidence:** `observed` (`objdump -d -M intel` on `GetGameData(0)`, `OperationRequest(0x67/0x6b/0x6c)`, `KProtocolProcess`, and server handlers)
- **Reproduce:** `objdump -d -M intel --start-address=0x00414a25 --stop-address=0x00414f96 z_unpacked.exe`; `--start-address=0x00419c1f --stop-address=0x00419dba`; `--start-address=0x0050b5e0 --stop-address=0x0050b735`; `--start-address=0x00508d6c --stop-address=0x00508dd3`; `--start-address=0x004e80a3 --stop-address=0x004e8160`; `--start-address=0x004e97ea --stop-address=0x004e99a9`; `--start-address=0x004ecfa0 --stop-address=0x004ed029`; `--start-address=0x004ed440 --stop-address=0x004ed490`; `--start-address=0x004ee390 --stop-address=0x004ee3d5`; `objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x00400000 --start-address=0x0066a186 --stop-address=0x0066a1e9 SO2GameSvrD_unpacked.bin`
- **Used by:** [TASK-22-50A](../tasks/FEAT-22/Task-22-50A.md), [TASK-22-50B](../tasks/FEAT-22/Task-22-50B.md)

### 1. `U-F3T-1` Field-by-Field Mapping (`KUiPlayerBaseInfo` `0x6898` B, `0x00414a25..0x00414f96`)
- **Already stored via `S2C 0x50` (`SyncTaskValue`, Fixed 9 B) in `QuestStore` (`crates/jx2-quest`):**
  - `[1] Id` (`Điểm sư môn`, `+0x6838`): `task(0x150)` (`336`).
  - `[2] Level` `reborn` (`0..5`, `+0x6884`) & `[5] Cultural` (`Môn Hội`, `+0x6888`): when `KPlayer+0x1c8 == 0`, `reborn = task(0x602) & 0xff`, `cultural = (task(0x602) >> 8) & 0xff` (`task 0x602 = 1538`). Lookup `*0x8f70fc = 0x009a13a8` (stride `0x100`): `0="Không", 1="Long Tử", 2="Hổ Tử", 3="Ưng Tử", 4="Phụng Tử"`.
  - `[6] Reputation` (`Cảnh giới`, `"%d Sao"`, `+0x6894`): `task(0xdb6)` (`3510`).
  - `[7] FactionContri` (`Quân hàm`, `+0x6864`): `abs((task(0x2c0) as i8) as i32)` (`704`) -> lookup `*0x8f7104 = 0x009a8da8` (stride `0x100`): `0="Chưa", 1="Binh sĩ", 2="Hiệu úy", 3="Đô thống", 4="Tiên phong", 5="Tướng quân", 6="Nguyên Soái", 7="Nguyên soái vĩnh viễn"`.
  - `[8] WinCount` (`Công trạng`, `+0x6840`): `task(0x2bd).abs()` (`701`).
  - `[13] PKValue` (`Chân khí`, `+0x683c`): `task(0xb76) + task(0xb83) + task(0xb84) + task(0xb85) + task(0xb86)` (`2934 + 2947..=2950`, table `0x00876170`).
  - `[15] FactionPrestige` (`Danh Vọng Sư Môn`, `+0x6890`): `task(0xe13)` (`3603`).
- **Already stored via `S2C 0x23`/`0x3a`:** `[9] LoseCount` (`Trị PK`, `+0xa6`): `S2C 0x23 aux_0c` & `S2C 0x3a sub=5` -> `LocalPkState::pk_value()` (`0..=10`).
- **Missing S2C / C2S Codecs & State:**
  - **`S2C 0x87` (Fixed 65 B, `0x004ed440`):** `memcpy(KPlayer+0x1c8, pkt+1, 2)`. When `pkt[1] != 0`, `reborn = u32(pkt[1]) + 5` (`6..=10`) and `cultural = u32(pkt[2])` — **also resolves `U-3` (`reborn`)** for Dodge/Accuracy & `uplevel.txt`!
  - **`S2C 0x34` tags `0x1c` (lo16) & `0x1d` (hi16) (`0x00508d6c`/`0x00508d9e`):** `[10] State` (`Danh vọng`, `+0x80`, `i32`).
  - **`S2C 0xa4` (Fixed 29 B, `0x004ee390 -> 0x0053d2d0`):** `[0x15..0x19]` = `charm: i32` (`txtCharm` `Sức quyến rũ`, `+0x688c`).
  - **`TitleList` (`+0x114`, `+0x434`, `+0x6834`):** Add/Remove via `S2C 0x32` `sub=0x0f` (`0x004e80a3`) / `0x10` (`0x004e8104`) (`[0x32, sub, genre:u8, pad:u8, detail:u16_le]`); Active title via `S2C 0x33` `sub=0x00` (`0x004e97ea`: `[0x33, 0x00, npc_dwID:u32_le, genre:u8, pad:u8, detail:u16_le]`, `(0xff, 0xffff)` = show nickname). Titles resolved from `\settings\player\title.txt` (`GENRE`, `DETAIL_TYPE`, `CONTENT`, `ICONPATH`, `TYPE`); final entry is `"<Hiển thị biệt hiệu>"` (`0x00ff_ffff`). Select via `OperationRequest(0x67)` -> **`C2S 0x26 sub=0x0d`** (`[0x26, 0x0d, u16_le(genre), detail:u16_le]`, 6 B, `0x0050b5e0`).
  - **`EditNickName` (`OperationRequest(0x6c)` `0x00419d18`):** Initial via `S2C 0x23 +0x8c` (currently misnamed `stall_name` in `player.rs:181` & `entity.rs:376`); live update via **`S2C 0x5e`** (`VariableU32AtOffset1`, `0x004ecfa0`: `[0x5e, wLen:u32 (n+8), npc_dwID:u32, nick_nul[n]]`, `10..=41 B`). Commit via `OperationRequest(0x6b)` -> **`C2S 0x46`** (`SetMoodPhrase`, **`VariableU32AtOffset1`**: `[0x46, wLen:u32 (n+4), nick_nul[n]]`, `6..=37 B`, `0x0050b650` / server `0x0066a186` — **fixes `opcode.rs:280` `VariableU16AtOffset1` bug**).

### 2. Resolution of `U-F3T-2..4`
- **`U-F3T-2` (Pet), `U-F3T-3` (Master/Prentice), and `U-F3T-4` (Marriage)** are resolved in [f3-pet-master-marriage-protocols.md](f3-pet-master-marriage-protocols.md).

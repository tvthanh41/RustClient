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

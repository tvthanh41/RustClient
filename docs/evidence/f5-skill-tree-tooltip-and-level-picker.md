# Evidence: F5 Skill Tree (`KUiSkill`/`KUiFightSkill`), Hover Tooltips, Level Picker, and 4-Tab PageSet

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **PAK Corpus:** `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,update_c,ui}.pak`, `Client-2021-Offline\settings\skill\skill_res.txt`
- **Date:** 2026-12-09
- **Confidence:** `observed` (`objdump -d -M intel` disassembly, PAK INI extraction, and `skill_res.txt` inspection); `derived` for Rust mapping
- **Reproduce:** `objdump -d -M intel --start-address=0x00704a40 --stop-address=0x00705bda z_unpacked.exe`; `--start-address=0x006d3d00 --stop-address=0x006d47d0`; `--start-address=0x006d5ec0 --stop-address=0x006d72f0`; `--start-address=0x004e7ef1 --stop-address=0x004e7f15`; `--start-address=0x004f03e0 --stop-address=0x004f07c0`; `--start-address=0x004638d0 --stop-address=0x00464800`; `--start-address=0x00417e20 --stop-address=0x004180c0`; `--start-address=0x00679170 --stop-address=0x006794c8`
- **Used by:** [TASK-22-46A](../tasks/FEAT-22/Task-22-46A.md), [TASK-22-46B](../tasks/FEAT-22/Task-22-46B.md), [TASK-22-46C](../tasks/FEAT-22/Task-22-46C.md), [TASK-22-47](../tasks/FEAT-22/Task-22-47.md), [TASK-22-48](../tasks/FEAT-22/Task-22-48.md), [TASK-22-56A](../tasks/FEAT-22/Task-22-56A.md), [TASK-22-56B](../tasks/FEAT-22/Task-22-56B.md)

---

## 1. Per-Skill Level Display (`UseLevelLabelBtn`)

1. `KUiFightSkill` (`ctor 0x006d47d0`, `vtable 0x00893664`) renders `SkillBox_0..SkillNum-1` plus `SkillBox_Jump` (`0xedd10ced`, `SkillId=20`). In route 11 (`0xf2ac33c8`, `shiina.pak`), `SkillBox_0..10` are main tree IDs `103..113` and `SkillBox_11..13` are right-side skills IDs `2328..2330` (`Left=251, Top=50/141/231`).
2. Skill levels are NOT drawn by `KWndObjectBox`; they use per-slot **`UseLevelLabelBtn`** (`[this+0x1128]`, stride `0x274`, INI `[UseLevelLabelBtn]`: `Width=37, Height=15, VOffset=2, FontSize=12`):
   - **Position (`0x006d5fe3..0x006d600f`):** `x = skillbox.x - (label.width / 2) + 6`, `y = skillbox.y + skillbox.height - label.height - 4` (bottom-left/bottom-center of the `36×36` icon, avoiding collision with `LearnSkillBtn` at `x+16, y+16`).
   - **Visibility & format (`0x006d3e80..0x006d3f20`):** Shown **only** when `current_level > 0`; formatted `"%d"` (`0x00889fdc`); color `0x00ffff00` normal or `0x00ff0000` when boosted (`0x006d3ed3..0x006d3ee3`).
3. **Rust defect (`crates/jx2-screens/src/host/skill_screen.rs`):** `draw_f5_overlay` draws the level in bottom-right and immediately overwrites the exact pixels with the opaque `+` box (`legacy_f5_learn_boxes`), leaving only `SkillBox_Jump` (excluded from route boxes) visible; `bind_legacy_f5_widgets` also hides `UseLevelLabelBtn`.

---

## 2. Master NPC Learn-Mode Gate (`ms_bLearnSkill` `0x00bc5cb0`)

1. **Global flag & wire trigger (`0x004e7ef1..0x004e7f15` -> `0x004bf7a0` case `1` -> `CoreDataChanged(0x3d, 0, param)` -> `0x00633e16..0x00633e5a`):**
   - `S2C 0x32 sub=0x07` (`[0x32, 0x07, ui_id: u16 LE, param: u16 LE]`), for `ui_id == 1` (`F5`):
     - `param == 0`: close F5 (`0x00705560(0)`).
     - `param == 1`: open F5 normally (`ms_bLearnSkill` remains `0`).
     - `param == 2`: set **`ms_bLearnSkill = 1`** (`0x00bc5cb0` at `0x00633e49`) and open F5 Tab 0 (`0x00705b20(0)`).
   - `KUiSkill::CloseWindow` (`0x007055ad`) and `KUiFightSkill::Hide` (`0x006d3982`) clear `ms_bLearnSkill = 0`. Opening F5 via hotkey (`0x006378b1` / `0x0064b6c2`) never sets `ms_bLearnSkill`.
2. **Per-skill `LearnSkillBtn` gate (`0x006d666a..0x006d67ab`):**
   - When `ms_bLearnSkill == 0`: **hide all `LearnSkillBtn`** (`0x006d6671 -> 0x006d679d`).
   - When `ms_bLearnSkill != 0`: show only if unlocked (learned or `LeadLine` prereq met), visible, AND:
     - `base_level == 0`: `player_level >= PlayerLevel` (template `LearnSkill_Image` = `SkillLearn.spr`, tip `Học võ công này`).
     - `base_level > 0`: `base_level < TopLearnableLevel` AND (`player_level >= PlayerLevel + base_level * LevelInterval`, with `skill_type == 15 && base_level == 1 -> PlayerLevel + 1`, OR `TopLearnableLevel > max_level`) (template `LevelUpSkill_Image` = `SkillLevelUp.spr`, tip `Tăng cấp`).
   - While `ms_bLearnSkill != 0`, left/right-clicking `SkillBox_*` to select/drag skills is disabled (`0x006d6fde`, `0x006d7220`).
3. **Rust defects:** `S2cOpenUiSync` (`crates/jx2-protocol/src/item.rs`) lacks `UI_ID_SKILL = 0x0001`; `GameSession` ignores `ui_id == 1`; `SkillUiState` has no `learn_mode` flag so `+` is always drawn and clickable.

---

## 3. Skill Hover Tooltip (`0x004f03e0` -> `0x004638d0` / `0x004642f0`)

1. Hovering a `KWndObjectBox` with `uGenre == 4` (`CGOG_SKILL_FIGHT`, `0x10004/0x20004/0x40004`) or QuickBar shortcut (`uGenre == 12` resolving to skill type `4` at `0x004f074a..0x004f07b6`) invokes `g_SkillResManager::GetSkillDesc(skill_id, level, out_buf, bShowNextLevel, bShowMore)` (`0x004638d0`, or `0x00466480` when unlearnable `0x10000` flag is set at `0x006d6658`).
2. **`\settings\skill\skill_res.txt` (44 cols, TCVN3):** `[1] Name`, `[2] Type`, `[3] EffectDesc`, `[4] BGDesc`, `[36] Icon`, `[37] Desc`, `[38] NameColor`, `[39..42] SubSkill1/2Name/Desc`.
3. **Formatted output sections (`0x004638d0`):**
   1. `<color=%NameColor>%Name\t%Type` (`0x00463a93..0x00463ade`)
   2. `\n\n<color=White>%Desc` (`0x00463ae6..0x00463b04`)
   3. Status: `level == 0` -> `\n\n<color=Red>Chưa lĩnh hội được` (`0x0092a8a8`); `level > 0` -> `\n\nLuyện đến: cấp %d ` (`0x00927ba8`) + optional `<color=Red>(Cao nhất)` (`0x0092a5a8`)
   4. `EffectDesc` interpolation (`0x004642f0`): evaluates `[=expr]` (e.g. `cost_mana_point`, `state_0`, `damage_0`, `skill_effect_persist_time`, `skill_cast_interval/18`, `+-*/<>?`) against resolved `SkillLevelData`, omitting `{...}` optional blocks whose inner expression evaluates to `0`
   5. Optional `Chiêu 1:` / `Chiêu 2:` (`SubSkill1/2Name/Desc`)
   6. Next-level preview (`0x004641b4..0x004642a6`, `bShowNextLevel` enabled in F5 `0x006d665f` when `level < max_level`): `<color=Gray>\n\nCấp kế tiếp\n\n` (`0x0092a3a8`) + `0x004642f0(level + 1)` replacing `<color=White>` with `<color=Gray>`.

---

## 4. Skill Level-Picker Popup (`0xbf2403f6`) & QuickBar Drag/Cast

1. **Popup INI:** `\ui\第三版\技能树_选择等级.ini` — hash **`0xbf2403f6`** (`ui.pak`, `off=0x7970b`, `sz=5,373` B, 44 sections: `ImgMain` using `Image` for `<= 10` levels / `BigImage` for `> 10` levels at `0x006d426a..0x006d4289`, `SkillBox_0..19`, `TxtLevel_0..19`, `TxtTitle`, `CloseBtn`, `BtnHelp`).
2. **Legacy flow (`ms_bLearnSkill == 0`):**
   - Left-click learned active skill (`skill_type != 3`, `0x006d6fde..0x006d7089`): `skill_id == 20` (`Khinh công`) drags directly onto cursor via `Wnd_DragBegin` + `OperationRequest(0x0d, 20, level)`; any other learned active skill opens `KUiSelectSkillLevel` (`0x00bc5cb4`, `0x006d6dd0`) populated with levels `1..=min(learned_level, 20)` (`0x006d41d0..0x006d4352`).
   - In `KUiSelectSkillLevel::WndProc` (`0x006d4060`): left-click slot `i` starts drag via `OperationRequest(0x0d, skill_id, chosen_level)` (`player+0x5d60=4, +0x5d64=skill_id, +0x5d68=chosen_level` at `0x00417fcd..0x00418021`); right-click slot `i` assigns right active skill at `chosen_level` (`vtable+0x34(5, skill_id, chosen_level)`).
   - Drop on `KUiQuickBar` slot `(page, col)` (`0x00417e63..0x00417ed4`): emits 9-byte `C2S 0x29` (`0x0050ab00`) with `entry_type=4, sub_param=chosen_level, entry_id=skill_id`.
   - Pressing QuickBar hotkey `1..8` (`0x00641540` -> `0x006793d0` -> `0x00679170`): if dragging (`Wnd_GetDragObj` `0x00641569`), binds dragged skill directly to slot `col` via `OperationRequest(0x0f)`; otherwise reads active `[KUiQuickBar+0xbd0]` `page` slot `(page, col)`, selecting `(skill_id, sub_param)` (or casting cmd `0x11` immediately for type-25 skills).
3. **Rust defects:** `0xbf2403f6` is not loaded; F5 clicks drag `sub_param = 0`; `GameSession::check_cast` ignores chosen level and uses `base_level`; `trigger_quickbar_slot` hardcodes `page = 0` and ignores `entry.sub_param`.

---

## 5. F5 4-Tab PageSet (`KUiSkill`, `0x00704a40..0x00705bda`)

Frame `\ui\第三版\主界面-技能分页-公用底图.ini` (`0xc6f24499`, `update_c.pak`) hosts `BtnInfoPad_0..3` -> 4 pads (`[this+0xbcec..0xbcf8]`):
- **Tab 0 (`Võ công`):** `KUiFightSkill` (`0x006d47d0`, route INIs `0x008fdbe8` + `0xedd10ced`).
- **Tab 1 (`Sống`):** `KUiLiveSkill` (`0x0073e5f0`) — `\ui\第三版\生活技能.ini`, hash **`0x2af97e06`** (`ui.pak`, 6,588 B, 33 sections: `wndMain`, `txtLabel1..3`, `imgBaseSkill1`/`btnBaseSkill1`/`txtBaseSkillDesc1`, `imgExpProgress1..4`, `btnSkill1..4`, `txtName1..4`, `txtLevel1..4`, `ExpProgress1..4`, `txtExp1..4`, `btnForward`, `btnBack`), reading `GetGameData(0x16)` (`0x00410a7f`).
- **Tab 2 (`Mật tịch`):** `KUiBook` (`0x00786000`) — `\ui\第三版\秘笈.ini`, hash **`0xe6150d9f`** (`ui.pak`, 3,526 B, 25 sections: `Main`, `ObjSecret`, `ObjSkill`, `BtnAddPoint`, `TxtPractice`, `TxtProgress`, `Progress`, `TxtSecretName`, `BtnUp`, `BtnDown`, `Scroll`, `ImgKeyBack_0..2`, `ImgKey_0..2`, `TxtDescrib_0..2`, `MoreInfo`, `ListArticle`), reading `GetGameData(0x18, 0x1b..0x1e)`.
- **Tab 3 (`Phó Mật tịch`):** `KUiSubBook` (`0x00704850`), inherits `KUiBook` (`0xe6150d9f`) with `BtnExchangePoint`, `prcJingli`, `ImgItemBG`.
- **Rust defect:** `bind_legacy_f5_widgets` disables `BtnInfoPad_1..3` (`WidgetFlags::DISABLED`, `script: None`), and `0x2af97e06`/`0xe6150d9f` are never loaded.

---

## 6. Unknowns

- **`U-F5-1`:** Exact S2C opcodes populating `KPlayer` life skills (`GetGameData(0x16)`) and book/appendix state (`GetGameData(0x1b..0x1e)`, `0x00437f2a`).
- **`U-F5-2`:** Edge-case expression tokens in `0x004642f0` / `0x00466480` across the full `skill_res.txt` corpus (beyond `cost_*`, `state_N`, `damage_N`, `skill_*`, `+-*/<>?`, `{...}`).
- **`U-F5-3`:** Whether `KUiQuickBar` renders skill `sub_param` (`chosen_level`) via `SpecialNum_0` or a separate overlay.

---

## Addendum (2026-12-09) — Resolution of `U-F5-1`, `U-F5-2`, and `U-F5-3`

- **Binary / Corpus:** `z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862…`), `D:\Games\Volam\Client-2021-Offline-Original\data\{settings,shiina,ui,update_c}.pak`, `D:\Games\Volam\Client-2021-Offline\settings\skill\skill_res.txt`
- **Confidence:** `observed` (`objdump -d -M intel` + full corpus scan)
- **Reproduce:** `objdump -d -M intel --start-address=0x004e7d40 --stop-address=0x004e7e20 z_unpacked.exe`; `--start-address=0x004e8002 --stop-address=0x004e809e`; `--start-address=0x004ebc70 --stop-address=0x004ebe00`; `--start-address=0x005085e0 --stop-address=0x00508680`; `--start-address=0x0041f3de --stop-address=0x0041f5bb`; `--start-address=0x004e6981 --stop-address=0x004e6c5e`; `--start-address=0x004642f0 --stop-address=0x0046679b`; `--start-address=0x00679310 --stop-address=0x006793c3`
- **Used by:** [TASK-22-46B](../tasks/FEAT-22/Task-22-46B.md), [TASK-22-47](../tasks/FEAT-22/Task-22-47.md), [TASK-22-48](../tasks/FEAT-22/Task-22-48.md), [TASK-22-48B](../tasks/FEAT-22/Task-22-48B.md)

### 1. `U-F5-1` Resolved — F5 Tabs 1–3 Opcodes & `KCoreShell` Vtable Correction
- **Correction to §5:** `GetGameData(0x16)` is an item-room query (room 3, 35 slots/page), NOT life skills. Life skills route through `KCoreShell` `vtable+0x34` (`0x0040c4b0`, cmds `0x16/0x1c/0x1d`) & `OperationRequest(0x82)` (`0x004179a9 -> 0x005085e0`), storing 2 categories × 32 slots (`14 B` stride) + learned recipe IDs at `KPlayer+0x5e28`. Book/Sub-Book queries route through `vtable+0x50` (`0x0041e560`, cmds `0x1b..0x1e`) on equipped `KItem` (equip slot `0x0b` Main Book `detail=0x6b`, slot `0x09` Sub-Book `detail=0x70`).
- **Exact Wire Opcodes (`KProtocolProcess` `0x004e17ed..0x004e22b0`):**
  - **`S2C 0x4f` (Fixed 15 B, `0x004ebd20`):** `[0x4f, u8 skill_type, u8 skill_id, u8 level, u8 max_level, u32_le exp, u8 flag, pad[5]]` (`max_level > 0` upsert, else remove; `CoreDataChanged(0x0b)`).
  - **`S2C 0x69` (Fixed 5 B, `0x004ebc70`, currently `Unverified0x69`):** `[0x69, u32_le recipe_id]` add recipe to `KPlayer+0x5e28+0x388`.
  - **`S2C 0x6a` (Fixed 5 B, `0x004ebcd0`):** `[0x6a, u32_le recipe_id]` remove recipe.
  - **`S2C 0x32` subs (Fixed 6 B):** `0x0a` (`0x004e7d40`: `[0x32, 0x0a, u8 type, u8 id, pad[2]]` learn life skill level 1), `0x0b` (`0x004e7d8e`: `[0x32, 0x0b, u8 id, u8 type, u16_le exp_or_val]` update life skill), `0x0c` (`0x004e7df0`: `[0x32, 0x0c, pad, u8 p1, u16_le p2]` UI notify), **`0x11`** (`0x004e8002`: `[0x32, 0x11, u32_le item_id]` increments `[KItem+0x4c]` book practice by `+1`, `CoreDataChanged(0x53)`).
  - **`S2C 0x31` (`0x004e6981..0x004e6bd5`):** for `genre == 0 && detail ∈ {0x6b, 0x70}`, `item.level` (`+0x0d`) = book practice `[KItem+0x4c]`, `item.series & 0x7f` (`+0x11`) = book level `[KItem+0x50]` (`0..100`).
  - **`C2S 0x51` (`C2sCatchLifeSkill`, Fixed 9 B, `0x005085e0`):** `[0x51, u32_le op=1, u32_le skill_id]`.
  - **`C2S 0x26` sub `0x14` (`BtnAddPoint`, Fixed 6 B, `0x00508640`):** `[0x26, 0x14, u32_le (((equip_slot as u32) << 24) | ((target_slot << 16) | amount))]` (`equip_slot = 0x0b | 0x09`).

### 2. `U-F5-2` Resolved — `0x004642f0` Expression Grammar, `0x00466480`, and 58-Identifier `skill_res.txt` Census
- **Corpus:** `Client-2021-Offline\settings\skill\skill_res.txt` (1,954 lines, 58 distinct identifiers; strict superset of `settings.pak` 54 and `shiina.pak` 49; `update_c.pak` `0xe3181eca` is repack-encrypted hex).
- **Exact `0x004642f0..0x0046641b` evaluation pipeline:**
  1. `{...}` optional block (depth 1, `strtok("{}")`): drops the entire block if any inner `[=...]` evaluates to `0` (`0.0`) or is missing.
  2. Cross-skill prefix `[=OtherSkillID=expr]` (`0x004645ad`, 665 hits): overrides target `skill_id` at the same `level`.
  3. Bit-unpack operators (`0x0046463a`, NOT comparisons): `<` (2 hits) = `(val >> 16) & 0xFFFF` (hi16 unsigned); `>` (30 hits) = `(val as i16) as i32` (lo16 signed).
  4. Arithmetic `* > / > + > -` with one integer RHS (`atoi`, negative constants allowed, evaluated in `f32`).
  5. `?` lookup map (`0x004647ea`, 87 hits, NOT ternary): `[=expr?k1:text1,k2:text2,...]` maps truncated `i32` to `textN`.
  6. Output formatting (`0x00464ebf`): `%.1f` when fractional, else `%d`.
  7. Variables: `damage_N`, `state_N`, `imme_N` (`0..9`), optional `&ss_<t|d>` state-manager lookup (4 hits: `state_0&ss_1`), optional trailing `p` suffix (39 hits: outputs probability `+0x40` as `%d` instead of value `+0x44`), plus 25 `skill_*` (`0x008652e0`), 38 `cost_*` (`0x00865600`), and 24 `missle_*` (`0x00865ac0`) attributes.
- **58 corpus identifiers:** `damage_0..3,5,1p`, `state_0..9,0p,1p,2p`, `imme_0..5,0p`, `ss_1`, `cost_{goods_id,life_percent,love_degree,mana_per_second,mana_percent,mana_point,mana_point_pk,momentum}`, `skill_{burst_speed_percent,burst_time,cast_interval,diffuse_interval,display_persist_time,effect_persist_time,gaslimit,missle_num,missle_waittime,move_param,param1,param2,sub_skill1_factor,sub_skill1_probability,sub_skill2_factor,sub_skill2_probability,use_range,valid_object}`, `missle_{generate_data,life_time,param1,param2,speed}`.
- **`0x00466480` (unlearnable tooltip):** reads `\ui\common\skill\技能学习条件说明.txt` (`0xe76ad591`), which is absent from all 6 client PAKs (returns empty / no-op gracefully).

### 3. `U-F5-3` Resolved — `KUiQuickBar` `SpecialNum_0..7` (`0x00679310..0x006793c2`)
- `[SpecialNum_0]` in `0xf6ac8088` (`Left=55, Top=31` = `box.x + 5, box.y + 27`, `Width=13, Heigh=12`, `Color=130,202,156 (#82CA9C)`, `HAlign=2`).
- `KUiQuickBar::UpdateData`: for `uGenre == 4` (skill), calls `SpecialNum[col].SetIntText(uSubParam, 0)` (chosen skill level `1..=20`); for `uGenre != 4` (items `5`, empty slots, or during drag-pick), clears `SpecialNum[col]` to `""` (items draw stack counts via `KWndObjectBox`).

---

## Addendum (2026-12-10) — Skill Tooltip `CalcMagicAttrib` Formulas, `SubSkillOwnerID` & Proc-Rate Display, and `KMouseOver` Wrapping

- **Binary / Corpus:** `z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`), `D:\Games\Volam\Client-2021-Offline-Original\data\{shiina,settings,script,update_c,ui,font}.pak`, `D:\Games\Volam\Client-2021-Offline\settings\skill\{skill_res,skills}.txt`
- **Confidence:** `observed` (`objdump -d -M intel` disassembly + full TSV/Lua corpus scan); `derived` for Rust failure mapping
- **Reproduce:** `objdump -d -M intel --start-address=0x004638d0 --stop-address=0x004642e0 z_unpacked.exe`; `--start-address=0x004642f0 --stop-address=0x00466420`; `--start-address=0x004a0950 --stop-address=0x004a0df4`; `--start-address=0x004a9f10 --stop-address=0x004aa195`; `--start-address=0x004abf50 --stop-address=0x004ac02e`; `--start-address=0x00715800 --stop-address=0x00716500`
- **Used by:** [TASK-22-56A](../tasks/FEAT-22/Task-22-56A.md), [TASK-22-56B](../tasks/FEAT-22/Task-22-56B.md)

### 1. Live Case Study (`Thông Tý Quyền` ID `105` -> `Thông Tý Quyền Pháp` ID `334`)
- **`skill_res.txt` (`shiina.pak`, matches screenshot):**
  - `[1] Name`: `Thông Tý Quyền`, `[2] Type`: `<enter><enter><color=Red3>Hỗ trợ chủ động tấn công chính diện`, `[37] Desc`: `Quyền pháp sơ cấp, nâng lực đánh quyền pháp thông thường`, `[38] NameColor`: `Gold`.
  - `[3] EffectDesc`: references `[=334=damage_0]` (`Lực tấn công cơ bản <color=Blue1>[=334=damage_0]`), `[=cost_mana_point]`, `[=skill_effect_persist_time]`, `[=skill_cast_interval/18]`.
  - `[39] SubSkill1Name`: `Tí Tảo Tứ Hải`, `[40] SubSkill1Desc`: `<color=White>Lực tấn công tăng <color=Blue1>25%`, `[41..42] SubSkill2Name/Desc`: *(empty)*, **`[43] SubSkillOwnerID`: `334`**.
- **Lua (`update_c.pak` `\script\skill\丐帮净衣\通臂拳法.lua` for ID `334`, `DamageType = 0` Outer):**
  - `SKILL_MAGIC_DAMAGE_ATTRIB[0]` (`damage_0`): `damage_factor_x = {{1,120},{5,150}}`; `damage_factor_z` is **omitted** (defaults to `0`).
  - `SKILL_LEVEL_BASE_ATTRIB`: `skill_sub_skill1_probability = {{1,14},{2,18},{3,22},{4,26},{5,30}}` (lv5 = `30`), `skill_sub_skill1_factor = {{1,34},{5,34}}` (lv5 = `34`).

### 2. `KNpc::GetAttackAndWeaponDamage` (`0x004a9f10`) & `KNpc::CalcMagicAttrib` (`0x004a0950`)
For all three magic groups (`damage_N`, `state_N`, `imme_N`), `0x004642f0` (`0x00464a6a..0x004656c6`) calls `0x004a9f10(DamageType, &base_atk, &weapon_atk, mode=3)` and `0x004a0950`:
1. **`DamageType` (`skills.txt` col `12`, `skill->vtable+0x04(8)`):**
   - `0` (Outer, `0x004a9f40`): `base_atk = (attr[0x1e] + attr[0x1f]) / 2`; weapon slot 2 `[item+0x58]` lo16/hi16 average (`weapon_atk = (wmin + wmax) / 2`).
   - `1` (Inner, `0x004a9f68`): `base_atk = (attr[0x20] + attr[0x21]) / 2`; weapon slot 2 `[item+0x5c]` lo16/hi16 average.
   - `2` (Fixed, `0x004a9f90`): `base_atk = 0`, `weapon_atk = 0`.
2. **Exact `attr[0x12..0x16]` -> `damage_factor_{a..e}` mapping (`0x004a0978..0x004a09d4`):**
   - `A` (`+0x14`) <- `attr[0x12]` (`Str` = `effective[0]`), `B` (`+0x18`) <- `attr[0x15]` (`Vit` = `effective[3]`), `C` (`+0x1c`) <- `attr[0x13]` (`Dex` = `effective[1]`), `D` (`+0x20`) <- `attr[0x14]` (`Eng` = `effective[2]`), `E` (`+0x24`) <- `attr[0x16]` (`Ins` = `effective[4]`).
3. **Value formula (`0x004a0a8f..0x004a0c71`, `[entry+0x44]`):**
   - Each stat term uses C signed `idiv 100` before summing: `stat_sum = (Str*A)/100 + (Vit*B)/100 + (Dex*C)/100 + (Eng*D)/100 + (Ins*E)/100`.
   - `val = trunc(((base_atk * X) / 100) as f64 + (1.0 + (level * Y) as f64 / 100.0) * stat_sum as f64 + ((weapon_atk * F) / 100) as f64 + Z as f64)`; if `M > 0`, `val = min(val, M)`.
4. **Probability formula (`0x004a0cb0..0x004a0de8`, `[entry+0x40]`):**
   - Struct offsets (`0x0059beb1..0x0059bf08`): `+0x00 = prob_a`, `+0x04 = prob_b`, `+0x08 = prob_c`, `+0x0c = prob_d` (default `100`), `+0x10 = prob_x` (default `100`).
   - With `lvl_diff = 0` in tooltip (`0x00464aa4`): `term = (base_atk * prob_a) / 100 + (level * prob_c) / 100`; `prob = max(0, (term * prob_d) / 100 + prob_x)`.
- **Rust defects (`crates/jx2-combat/src/data/skill_tooltip.rs:512-539`):**
  - `resolve_magic_slot` reads ONLY `damage_factor_z`/`m`, causing `389` expressions across `273` skills (including `[=334=damage_0]`) to always display `0` and `581` expressions across `398` skills to be wrong; `SkillCombatRow` omits `DamageType` (col 12) and `ValidObject` (col 40).
  - `resolve_magic_slot` reads `probability_factor_d` (`100`, overridden in `0` scripts) instead of evaluating the `probability_factor_{a,c,d,x}` formula (`667` Lua overrides on `prob_x`), breaking all `34/34` `p`-suffix tooltip expressions.

### 3. Sub-Skill Proc Rate & Formatting (`0x00463d96..0x0046418d`)
- **`SubSkillOwnerID` (`[res+0xf94]`, col `43`, `0x004635cc..0x004635fe`):** if `> 0`, resolves `skill_sub_skill{1,2}_{probability,factor}` on `SubSkillOwnerID` at `level` (`72` skills, e.g. `105 -> 334`); otherwise on `skill_id`.
- **Proc-rate formula (`0x00463e21..0x00463ead`, `0x00463ffe..0x0046408a`):** `sub_prob = trunc(prob + (fatal_strike / 100.0) * factor)` using `player.attr[0x9f]` (`fatal_strike`).
- **Zero-probability gate (`0x00463eb3`, `0x00464090`):** if `sub_prob <= 0`, omits the sub-skill block entirely (e.g. `742` `Huyễn Thần Quyết` lv1–2 hides Sub1, lv1–5 hides Sub2).
- **Exact string layout (`0x00864f34..0x0086501c`, `0x009271a8..0x0092a4a8`):**
  - Sub1 prefix is `"* "` (`0x0092a4a8`) when `SubSkill2Name` is empty (`424` skills), `"Chiêu 1: "` (`0x009271a8`) when non-empty; Sub2 prefix is `"Chiêu 2: "` (`0x009272a8`).
  - Format: `\n\n<color=Gold>{prefix}<color={NameColor}>{sub_name}<color=Blue0>\n{sub_desc}\n<color=White>Tỷ lệ xuất hiện <color=Blue0>{sub_prob}%` (plus optional ` <color=White>(+{bonus}%)` via `0x004abf50` when `> 0`).

### 4. `KMouseOver` Wrapping (`0x00715800..0x007162b8`) & Corpus Audit
- `KMouseOver` (`弹出说明文字.ini` `0x22bfd3f7`) uses `Indent = 6`, `row_space = 1` (`font_size + 1 = 13px/line` at `0x00715f88`), and minimum width `156px` (`0x1a * 12 / 2` at `0x00715f67`). Rust `draw_skill_tooltip_overlay` (`crates/jx2-screens/src/host/skill_screen.rs:3360`) passes `viewport_rect.width`, so `657` `Desc` lines `> 40` bytes (up to `219` B) never wrap unless wider than the screen.
- **Full `skill_res.txt` (`1,945` rows / `2,414` exprs) audit:** `581` non-Z magic exprs (`398` skills), `389` always-`0` without Z (`273` skills), `34` `p`-suffix exprs (`34` skills), `523` Sub1 (`72` `SubSkillOwnerID`, `424` Sub1-only), `99` Sub2, `1` `skill_valid_object` col 40 fallback.
- **Deferred unknowns:** `U-TT-1` (`&ss_1` state-manager lookup on 5 skills `1136,1138,1141,1142,30177`); `U-TT-2` (`skill_skill_rate_add_per_gas` 5 skills & `skill_need_practice` 22 skills).

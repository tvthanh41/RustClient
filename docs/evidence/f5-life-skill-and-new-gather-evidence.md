# Evidence: F5 Tab 1 (`KUiLiveSkill`) & Quick Gather (`KUiNewGather`) Broken Routing and UI Parity

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **PAK Corpus:** `D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak` (`0x2af97e06`, `0xd034c259`, `0x082c4d08`) and `shiina.pak` (`0x6ac0361e`, `0x3c72cde3`, `0x9a630314`, `0x2ec864d1`, `0xf278a14a`, `0x7d7fde12`, `0xa7aa0864`, `0xd0b8e03b`)
- **Date:** 2026-12-31
- **Confidence:** `observed` for all binary VAs, PAK INI/TSV contents, Rust source lines, and screenshot defects (`image_196a9b.png`); `derived` for cross-layer root-cause chains.
- **Reproduce:**
  - `objdump -d -M intel --start-address=0x0073d550 --stop-address=0x0073ec00 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`KUiLiveSkill`)
  - `objdump -d -M intel --start-address=0x006ca480 --stop-address=0x006cb500 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`KUiNewGather`)
  - Decompress `ui.pak` hashes `0x2af97e06` (`\ui\第三版\生活技能.ini`), `0xd034c259` (`\ui\第三版\快捷采集.ini`), `0x082c4d08` (`\ui\第三版\合成物品.ini`).
- **Used by:** `TASK-22-109A`, `TASK-22-109B`

---

## 1. Visual Defect Mapping (`image_196a9b.png`)

Every defect visible in the user-supplied screenshot of the `Thu thập nhanh` (`232×391`) window maps to a concrete Rust implementation defect (`observed`):

| # | Visible Symptom in `image_196a9b.png` | Grounded Root Cause | Rust Source Anchor |
| :--- | :--- | :--- | :--- |
| **V-1** | Clicking a base/compose life skill on F5 Tab 1 opens **`Thu thập nhanh`** (`KUiNewGather`) showing `"Đốn cây"` instead of the compose window (`KUiComposeItem`). | `open_live_skill_recipe` checks `catalog.gather_skill(skill_id).is_some()` **before** checking `open.skill_type`. Because `skills_gather.txt` (`1..=7`) and `skills_compose.txt` (`1..=10`) share numeric IDs `1..=7`, any compose skill with `skill_id <= 7` (including `Kỹ nghệ gia truyền`, `skill_type=1, skill_id=1`) is misrouted to `NewGather`. | `crates/jx2-screens/src/host/crafting.rs` (`open_live_skill_recipe`, ~L418–425) |
| **V-2** | Top-right `?` (`BtnHelp`) and `X` (`Exit`) buttons are **overlapped** by a vertical up/down scrollbar thumb widget. | `ListRecipe_Scroll` (`Left=198, Top=0`) and `ListRecipe_Scroll_Btn` (`Left=0, Top=0`) omit `._Parent` in both `快捷采集.ini` (`0xd034c259`) and `合成物品.ini` (`0x082c4d08`). `prepare_crafting_pak_doc` only reparents `ListRecipe_List -> ListRecipe`; `force_single_root` attaches `ListRecipe_Scroll` and `ListRecipe_Scroll_Btn` directly to `Main`, placing them over `BtnHelp` (`185, 5`) and `Exit` (`205, 5`). | `crates/jx2-screens/src/host/crafting.rs` (`prepare_crafting_pak_doc`, ~L859–862) |
| **V-3** | Top list box (`ListRecipe_List`) shows yellow compose/cooking recipes **`"Bánh Ngô"`** and **`"Băng"`** inside the gather window, and clicking them does nothing. | `sync_crafting_snapshot` populates `NewGather`'s `ListRecipe_List` from `c.recipes` (`compose\recipe.txt`, rows `ID=1 Bánh Ngô`, `ID=2 Băng`) instead of the gather skill's `GatherListFile` + `DropRateFile` + `gather_map.ini`. `on_input` also has no `ListRecipe_List` selection handler for `NewGather`. | `crates/jx2-screens/src/host/crafting.rs` (`sync_crafting_snapshot`, ~L593–612) |
| **V-4** | Middle area shows bare `"Đốn cây"` and `"Exp: 16"`; `objProduct` and `txtProductName` are blank. | `txtSkillName` receives bare `gather_skill.name` instead of `CommonString.GatherSkillInfo` (`Kỹ năng::%s đẳng cấp:%d/%d`). `txtExp` receives `gather_skill.item_exp` (`16`, per-gather XP reward) instead of the player's current `exp/upexp` from `skills_gather_exp.txt`. `objProduct` and `txtProductName` are never populated. | `crates/jx2-screens/src/host/crafting.rs` (`sync_crafting_snapshot`, ~L613–625) |
| **V-5** | Bottom `"Yêu cầu"` box shows 4 empty icon slots (`objStuff_0..3`), `"Gather complete"` in `info_0`, `"Kỹ năng đốn cây"` in `info_1`, and **raw unformatted INI placeholders** `"Ngươi có %s xác suất thu thập được vật phẩm này"` (`info_2`) and `"Đẳng cấp bản đồ hoặc đẳng cấp kỹ năng quá thấp, không thể thu thập đến vật phẩm này"` (`info_3`). | `sync_crafting_snapshot` writes `status_banner` to `info_0` and `gather_desc` to `info_1`, leaving `info_2` and `info_3` untouched with their default INI `$Text` templates. `objStuff_0..3` are never populated. | `crates/jx2-screens/src/host/crafting.rs` (`sync_crafting_snapshot`, ~L626–640) |
| **V-6** | Bottom-right button label reads **`"Bắt đầu thu th"`**, hard-clipped at the window's right edge. | `[BtnStartGather]` in `0xd034c259` is `._WndType=WndLabeledBtn`, `Left=143, Top=370, Width=68, Height=19`, `$Label=Bắt đầu thu thập`. `open_craft_screen` calls `set_widget_button`, which overwrites `w.class = WndClass::WndButton` (`minimap.rs:552`). In `emit_text` (`emit.rs:545–565`), `WndButton` bypasses `WndLabeledBtn`'s `fit_label_text` and button-width scissor, so the 16-char Vietnamese label overflows the `68 px` button and gets clipped by `Main`'s `232 px` right scissor. | `crates/jx2-screens/src/host/crafting.rs` (~L798–803), `crates/jx2-screens/src/minimap.rs` (~L545–558), `crates/jx2-ui/src/render/draw_list/emit.rs` (~L545–565) |

---

## 2. Binary Ground Truth: `KUiLiveSkill` (F5 Tab 1)

Verified from `z_unpacked.exe` (`vtable` `0x0089a5e4`, `Init` `0x0073ddb0` loading `\ui\第三版\生活技能.ini` `0x2af97e06`) (`observed`):

| Method / Routine | VA Range | Observed Behavior |
| :--- | :--- | :--- |
| `KUiLiveSkill::UpdateData` | `0x0073e450..0x0073e482` | Partitions the player's learned life skills into **3 separate buckets** via helper `0x0073e230`: `[this+0x6d8]` (group `2` / base `Kỹ nghệ giang hồ`), `[this+0x6e0]` (group `1` / production `Kỹ năng sản xuất`), and `[this+0x6e8]` (group `0` / gather `Thu thập`). |
| `KUiLiveSkill::RefreshBase` | `0x0073da30..0x0073dac7` | Clears base slots (`0x0073d850`), then populates `btnBaseSkill1` + `txtBaseSkillDesc1` (`0x0073d580`) from bucket `[this+0x6d8]`. |
| `KUiLiveSkill::RefreshPage` | `0x0073dc00..0x0073dc37` -> `0x0073dad0..0x0073dbf8` | Clears skill slots (`0x0073d8d0`), calls `0x0073dad0(2, ...)` for **1 production slot** (`btnSkill1`), and `0x0073dad0(3, ...)` for **3 gather slots per page** (`btnSkill2..4`, offset `page * 3` via `lea ebp, [eax+eax*2]` at `0x0073db08`). |
| `KUiLiveSkill::UpdateSkillSlot` | `0x0073d630..0x0073d842` | For `group == 2` caps slot index at `< 1` (`0x0073d653`); for `group == 3` caps slot index at `< 3` (`0x0073d679`). Formats level as `"%u/%u"` (`0x0089a520`) or `"-/-"` (`0x0088f3f4`), exp as `"%d/%d"` (`0x0088e840`) or `"-/-"`, updates `ExpProgress` (`0x0074ab30`), and sets skill icon + name. |
| `KUiLiveSkill::OnButtonClick` | `0x0073ea50..0x0073eb74` | `btnBack` (`this+0x968`) advances gather page while `page * 3 + 3 < gather_count` (`0x0073ea65`); `btnForward` (`this+0x6f4`) decrements page while `page > 0` (`0x0073ea81`). Clicking any skill button dispatches to `0x0073e3e0`. |
| `KUiLiveSkill::OnSkillClick` | `0x0073e3e0..0x0073e449` -> `0x0073d550` / `0x0073e190` / `0x0073e1e0` | Dispatches on the skill entry's `Belong` (`[entry+0x00]`): **`Belong == 1`** (`Kỹ nghệ gia truyền`) and **`Belong == 3`** (production compose skills `2..=10`) jump to `0x0073d1e0` (**Compose window**); **`Belong == 2`** (gather skills `1..=7`) jumps to `0x0073dc40` (**NewGather window**, calling `0x00705560`). |

### Current Rust Defects in F5 Tab 1 (`f5_book.rs`, `world_ui_scripts.rs`)

- **Flat 4-slot pagination instead of 3-section layout (`observed`):** `crates/jx2-screens/src/host/skill_screen/f5_book.rs` (~L20–48, L202–263) and `crates/jx2-screens/src/host/world_ui_scripts.rs` (~L565–636) iterate `session.life_skills()` flatly across `btnSkill1..4` (4 per page), ignoring `btnBaseSkill1`/`txtBaseSkillDesc1` and conflating production (`btnSkill1`) with paginated gather (`btnSkill2..4`, 3/page).
- **Placeholder names, missing icons, fake EXP progress (`observed`):** `f5_book.rs` (~L229) renders `"Kỹ năng #{skill_type}-{skill_id}"` instead of `CraftCatalog` localized names; draws zero icons onto `btnBaseSkill1`/`btnSkill1..4` (none of which have `Image=` in `0x2af97e06`, because icons come from `skills_gather.txt`/`skills_compose.txt` `Icon`); leaves `txtBaseSkillDesc1` empty; displays raw `entry.exp` instead of `exp/upexp` from `skills_gather_exp.txt`/`skills_compose_exp.txt`; and computes progress as `entry.exp / 100.0`.

---

## 3. PAK Asset & Data Table Ground Truth

### 3.1 UI Layouts (`ui.pak`)

| Hash | PAK Path | Size | Key Structural Facts (`observed`) |
| :--- | :--- | ---: | :--- |
| `0x2af97e06` | `\ui\第三版\生活技能.ini` | 6,588 B | `[wndMain]` `6,49 220×331`, `$WndTitle=Kỹ năng sống`. Section 1 (`Kỹ nghệ giang hồ`): `imgBaseSkill1`, `btnBaseSkill1` (`14,32 36×36`, no `Image=`), `txtBaseSkillDesc1` (`58,32 140×36`). Section 2 (`Kỹ năng sản xuất`, 1 slot): `imgExpProgress1`, `btnSkill1` (`15,108 36×36`), `txtName1`, `txtLevel1`, `ExpProgress1`, `txtExp1`. Section 3 (`Thu thập`, 3 slots/page): `imgExpProgress2..4`, `btnSkill2..4`, `txtName2..4`, `txtLevel2..4`, `ExpProgress2..4`, `txtExp2..4`, `btnForward` (`70,152`), `btnBack` (`95,152`). |
| `0xd034c259` | `\ui\第三版\快捷采集.ini` | 6,091 B | `[Main]` `1,56 232×391`. `[ListRecipe]` `11,35 212×82`; `[ListRecipe_List]` `3,3 192×76` (no `._Parent`); `[ListRecipe_Scroll]` `198,0 17×76` (no `._Parent`); `[ListRecipe_Scroll_Btn]` `0,0 15×15` (no `._Parent`). `[BtnHelp]` `185,5 17×17`; `[Exit]` `205,5 23×19`. `[BtnStartGather]`/`[BtnStopGather]` `._WndType=WndLabeledBtn`, `143,370 68×19`, `Font=12`, `LabelYOffset=3`, `$Label=Bắt đầu thu thập` / `Ngừng thu thập`. `[CommonString]` contains `MayGather`, `QuestItemGather`, `CanNotGather`, `CanGather=Có %d%% tỷ lệ thu thập vật phẩm này`, `GatherSkillInfo=Kỹ năng::%s đẳng cấp:%d/%d`, `ExpInfo=Kinh nghiệm: %d/%d`. `[info_0..3]` contain raw default `$Text` placeholders. |
| `0x082c4d08` | `\ui\第三版\合成物品.ini` | 7,985 B | `[Main]` `1,56 232×391`. `[ListRecipe]` `11,35 212×88`; `[ListRecipe_List]` `3,3 192×82` (no `._Parent`); `[ListRecipe_Scroll]` `198,-4 17×82` (no `._Parent`); `[ListRecipe_Scroll_Btn]` `1,0 15×15` (no `._Parent`). Same unparented scrollbar defect as `0xd034c259`. |

### 3.2 Gameplay Tables (`shiina.pak`)

| Hash | PAK Path | Size | Schema & Key Values (`observed`) |
| :--- | :--- | ---: | :--- |
| `0x6ac0361e` | `\settings\skill\skills_gather.txt` | 1,699 B | IDs **1..7** (`1=Đốn cây`, `2=Làm da`, `3=Canh tác`, `4=Hái thuốc`, `5=Đào khoáng`, `6=Kéo tơ`, `7=Tập linh`), all `Belong=2`. Columns include `Icon`, `GatherListFile`, `DropRateFile`, `ExpSettingFile`, `Desc`, `ItemExp`, `Time`. |
| `0x3c72cde3` | `\settings\skill\skills_compose.txt` | 1,824 B | IDs **1..10** (`1=Kỹ nghệ gia truyền` **`Belong=1`**; `2..10` production skills **`Belong=3`**). Columns include `Icon`, `Desc`, `LevelExp`, `BGM`. |
| `0x9a630314` | `\settings\skill\compose\recipe.txt` | 94,753 B | Compose recipes only (e.g., `ID=1 Bánh Ngô Belong=1`, `ID=2 Băng Belong=1`). Must **never** be fed into `NewGather`. |
| `0x2ec864d1` | `\settings\skill\gather\skill_famu_gather_list.ini` | 4,141 B | Per-level sections (`[Level1]` `Count=14`, `Idx_1=13`, `CanGather_1=1`, …) listing gatherable item indices for `Đốn cây` (similar files exist per gather skill). |
| `0xf278a14a` | `\settings\skill\gather\skill_famu_drop_rate.txt` | 425 B | `maplevel`, `item1..item16` drop weights (e.g. level 1: `item1=8000`, `item14=800`). |
| `0x7d7fde12` | `\settings\skill\skills_gather_exp.txt` | 1,553 B | `level\ttotalexp\tupexp` table for gather skill EXP denominators (`exp/upexp`). |
| `0xa7aa0864` | `\settings\skill\skills_compose_exp.txt` | 1,311 B | `level\ttotalexp\tupexp` table for compose skill EXP denominators (`exp/upexp`). |
| `0xd0b8e03b` | `\settings\skill\gather_map.ini` | 3,818 B | `Count=15`, `mapidN`, `maplevelN_1..4`, `originX/Y`, `maptype` bitmask (`0:伐木, 1:制皮, 2:收耕, 3:采药, 4:挖矿, 5:抽丝`). |

---

## 4. Open Unknowns (`U-n`)

- **`U-22-109-1` (owned by `TASK-22-109B`):** Confirm the exact `KUiNewGather` (`0x006ca880..0x006cb038`) mapping between `objStuff_0..3` / `info_0..3` and gather tool requirements (`gather_tool.txt`) vs. drop-probability lines (`CommonString.CanGather` / `CanNotGather` / `MayGather` / `QuestItemGather`) when an item is selected in `ListRecipe_List`. Until verified, `TASK-22-109B` must clear all raw `%s`/`%d` INI placeholders in `info_0..3` and render structured gather skill/map/drop-rate/tool info cleanly.

---

## Addendum (2026-12-31) — Binary Verification of `skill_type`, `KUiNewGather` (`0x006ca2b0..0x006ce53a`), and Rust Anchors

1. **`S2C 0x4f` `skill_type` wire values (`observed`):** `0x004ebd20` -> `g_LifeSkillMgr::GetSkill` (`0x0046ce80`):
   - `skill_type == 0` (`0x0046cff4`): allocates `KGatherSkill` (`0x7ce4` B, ctor `0x0046f2e0`, vtable `0x00866b5c`, `Init` `0x0059e150` -> `0x0059e180`), reading `skills_gather.txt` (`Belong=2`, `GatherListFile`, `DropRateFile`, `ExpSettingFile`).
   - `skill_type == 1` (`0x0046ced9`): allocates `KComposeSkill` (`0x1c0` B, ctor `0x0046f0f0`, vtable `0x00866b08`, `Init` `0x0059e0e0` -> `0x0059dda0`), reading `skills_compose.txt` (`Belong=1` base or `Belong=3` production, `LevelExp`).
2. **Correction to `V-3` & resolution of `U-22-109-1` (`observed`, `0x006ca2b0..0x006ce53a`):**
   - `KUiNewGather` (`\ui\第三版\快捷采集.ini`, `0xd034c259`) is a **recipe-driven** quick-gather window, NOT a raw gather-item list.
   - `KUiNewGather::UpdateList` (`0x006ccaf0..0x006cd000`) populates `ListRecipe_List` from the player's **learned compose recipes** (`0xcc`-byte recipe structs) that contain at least one ingredient (`Stuff[0..3]`) matching the gatherable key list (`0x006ca610`). The Rust defect in `V-3` is filtering all unlearned `c.recipes` by `r.belong_skill_id == selected_gather_skill_id` (accidentally matching compose `Belong=1` rows `"Bánh Ngô"`/`"Băng"` when `gather_skill_id == 1`) instead of filtering `session.life_skill_recipes()`.
   - On recipe selection (`0x006cb560..0x006cb950`), `0x006ca4c0` first clears `objStuff_0..3`, `info_0..3` (`SetText("")`), `objProduct`, and `txtProductName`. Then:
     - `objProduct` (`+0x10ac`) binds the recipe's product (`+0x3c`), and `txtProductName` (`+0x0d8c`) renders `"%s[%d]"` (`product_name[recipe.level]`, `0x00892ca4`).
     - `objStuff_0..3` (`+0x1bfc`, stride `0x1e8`) bind the recipe's up to 4 ingredients (`Stuff[0..3]`).
     - `info_0..3` (`+0x239c`, stride `0x1bc`) show per-ingredient gatherability using `[CommonString]` loaded at `0x006ca2b0..0x006ca3e1`:
       - `[+0x3ebc]` `CanGather` (`"Có %d%% tỷ lệ thu thập vật phẩm này"`, `pct = (w * 100) / sum_positive_weights`) when gatherable on the current map (`0x006ca610 != 0`), or `[+0x413c]` `QuestItemGather` when `recipe.belong_skill_id == 50` (`0x32`).
       - `[+0x3f0c]` `MayGather` when gatherable by this skill on another map/level (`0x006ca660 != 0`).
       - `[+0x3f5c]` `CanNotGather` formatted with `gather_skill.name` when not gatherable by this skill (`0x006ca660 == 0`).
     - `0x006cab50..0x006cac9e` formats `txtSkillName` (`+0x1294`) with `[+0x3ffc]` `GatherSkillInfo` (`(name, level, max_level)`) and `txtExp` (`+0x1420`) with `[+0x3fac]` `ExpInfo` (`(exp, up_exp)`).
   - **`U-22-109-1` is closed** by the mapping above.
   - **New open unknown `U-22-109-2` (deferred beyond `TASK-22-109B`):** `KUiNewGather` queries `Core->OperationRequest(0x80, gather_skill_id, 0)` (`0x006ce3c8`, `0x006ce52d`) to populate its packed `(G,D,P)` gatherable-item array `[this+0x3abc]` used by `0x006ca610`/`0x006ca660`. The mapping from `skill_*_gather_list.ini` `Idx_%d` indices to `(G,D,P)` item keys is not yet mapped in `jx2-item`; until resolved, `TASK-22-109B` populates `ListRecipe_List` from `session.life_skill_recipes()` (never unlearned `c.recipes`), displays selected recipe product/ingredients/clean status lines without raw `%s`/`%d` tokens, and tracks `TODO(FEAT-22-109B)` for exact per-map drop-weight filtering.
3. **Anchor & width corrections (`observed`):**
   - `crates/jx2-screens/src/host/crafting.rs` symbols are `sync_craft_widgets` (not `sync_crafting_snapshot`) and `bind_craft_buttons` (not `open_craft_screen`).
   - `0x082c4d08` PAK path is `\ui\第三版\物品合成.ini` (reversed in §1/§3.1 above).
   - In `crates/jx2-ui/src/render/draw_list/emit.rs:545–565`, `WndLabeledBtn` truncates with `fit_label_text(text, width / (font / 2))`. At `Width=68, Font=12`, `limit = 11` chars, which still truncates 16-char `"Bắt đầu thu thập"` to `"Bắt đầu th.."`; `BtnStartGather`/`BtnStopGather` must therefore also be widened leftward inside `Main.Width=232` (e.g. `Left=112, Width=108`, `Strentch=1`, giving `limit = 18 >= 16` and `112 + 108 = 220 <= 232`).

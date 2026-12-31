# Evidence: Life Skill Crafting Window (`KUiComposeItem`, `0x082c4d08`) Selection Deadlock, Overlapping Text & Mixed Localization

- **Project:** `D:\Games\Volam\RustClient`
- **PAK Corpus:** `D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak` — hash `0x082c4d08` (`\ui\第三版\物品合成.ini`, offset `0x81e18`, compressed `0x8a9` B, uncompressed `7,985` B, UCL NRV2B)
- **Date:** 2026-12-31
- **Confidence:** `observed` for all PAK INI sections/coordinates/TCVN3 strings, Rust source lines, and screenshot defects (`image_098d44.png`); `derived` for cross-layer root-cause chains.
- **Reproduce:**
  - Decompress `ui.pak` entry `0x082c4d08` (`offset=0x81e18`, `size=7985`, `packed=0x8a9`).
  - Inspect `crates/jx2-screens/src/host/crafting.rs` (`sync_craft_widgets`, `bind_craft_buttons`, `prepare_crafting_pak_doc`, `tick`, `handle_ui_action`).
  - Inspect `crates/jx2-ui/src/widgets/list.rs` (`ListModel::new`), `crates/jx2-ui/src/shell/dispatch.rs` (`hit_test_tree` / `list_model_mut`), and `crates/jx2-ui/src/render/draw_list/emit.rs` (`emit_text`).
- **Used by:** [TASK-15-49-01](../tasks/FEAT-15/Task-15-49-01.md)

---

## 1. Visual Defect Mapping (`image_098d44.png`)

Every defect visible in the `ComposeItem` screenshot maps directly to a concrete Rust implementation defect (`observed`):

| # | Visible Symptom in `image_098d44.png` | Grounded Root Cause | Source Anchor |
| :--- | :--- | :--- | :--- |
| **C-1** | Two recipes (`Bánh Ngô`, `Băng`) appear in yellow in `ListRecipe_List`, but neither can be clicked or selected to craft. | `tick()` calls `sync_craft_widgets()` every tick. For `ComposeItem`, `sync_craft_widgets()` unconditionally rebuilds `ListModel::new(...)` (resetting `selected = None`, `scroll.pos = 0`) and never reads back `model.selected` or stores recipe IDs per row. Even though `jx2-ui` `dispatch.rs` calls `list.select(row.index)` on click, the next tick wipes selection immediately and `selected_recipe_id` never changes. | `crafting.rs:596-607`, `crafting.rs:1458`, `list.rs:211-225`, `dispatch.rs:754-764` |
| **C-2** | Window title `Kỹ nghệ gia truyền (Tuyệt` overflows right across `?` (`BtnHelp`) and `X` (`Exit`). | `[txtTitle]` in `0x082c4d08` is `Left=31, Top=6, Width=140, Height=20, Font=16, HAlign=1` (sized for `$Text=Hợp thành`). `sync_craft_widgets()` writes `"{compose_skill_name} ({compose_type_name})"` without width-fitting, and `emit_text` clips `WndText` to parent `Main` scissor rather than `widget.absolute.width`. | `crafting.rs:562-569`, `emit.rs:583-600`, `0x082c4d08` `[txtTitle]` |
| **C-3** | Raw placeholder text `1111` appears below `Exp: 0`, with its left edge overlapped by `Yêu cầu`. | `[buildalltip]` in `0x082c4d08` has `Left=73, Top=172, Width=145, Height=15, $Text=1111` (`$BuildAllTip=Chế tạo số lượng lớn thời gian còn [%d:%d]`). `prepare_crafting_pak_doc()` promotes `buildalltip` to `WndText` so it renders, but `sync_craft_widgets()` never clears or populates it. | `crafting.rs:1109`, `crafting.rs:560-608`, `0x082c4d08` `[buildalltip]` |
| **C-4** | Inside `Yêu cầu`, `Stamina: 3` collides with `Rate: 100%` and `: 2000` (`Stamina: 3Rate:o0%: 2000`). | `[prefixConsumeStamina]` (`Left=16, Top=195, Width=60, Height=15`) receives `"Stamina: 3 \| Cost: 2000"` (~138 px wide at Font=12, >2× the 60 px width). `[prefixTools]` (`Left=78, Top=195, Width=140, Height=15`) receives `"Rate: 100%"`. `WndText` does not clip to `widget.absolute.width`, so `prefixConsumeStamina` bleeds directly into `prefixTools`. | `crafting.rs:576-589`, `emit.rs:583-600`, `0x082c4d08` `[prefixConsumeStamina]`, `[prefixTools]` |
| **C-5** | Mixed English and Vietnamese text across the panel (`Exp: 0`, `Stamina:`, `Cost:`, `Rate:`, `Ready` alongside `Kỹ nghệ gia truyền`, `Yêu cầu`, `Chế tạo`, `Chế tạo hết`). | Hardcoded English strings in `sync_craft_widgets()` ignore the INI's Vietnamese `$PrefixText` / `$Text` properties (`Nhận Điểm:`, `Thể lực:`, `Công cụ:`, `Vật phẩm`, `0/0`). `txtLabel_1` (the `Vật phẩm 0/0` addon header) is overwritten with `"Ready"`. | `crafting.rs:561,574,580,588,591,696` |
| **C-6** | `objProduct`, `objStuff_0..3` (4 requirement slots), and `objAddon_0..9` (10 lower slots) are all empty. | `crafting.rs:592-594` calls `screen.set_object_box_slot(id, 0)` on `objProduct` without setting `Image` (unlike `bind_gather_object()` at `crafting.rs:966-985`). `objStuff_0..3` and `objAddon_0..9` are never bound at all in `ComposeItem`. | `crafting.rs:592-594`, `crafting.rs:966-985` |
| **C-7** | `BtnBuildAll` (`Chế tạo hết`) and `BtnScrollUp`/`BtnScrollDown` have broken/partial behavior. | `BtnBuildAll` is bound to `SCRIPT_CRAFT_CONFIRM` (same as `Confirm`), so it submits `self.craft_count` instead of max craftable batch. `BtnScrollDown` is bound to `SCRIPT_CRAFT_NEXT`, which cycles globally across all `cat.recipes` instead of scrolling `ListRecipe_List`. `BtnScrollUp` is promoted to `WndButton` but never bound to a script. `BtnBuildAll` (`Left=12, Width=76`) sits flush against `BtnReduce` (`Left=88`) with 0 px margin. | `crafting.rs:996-1000`, `crafting.rs:1025-1027`, `crafting.rs:1137`, `crafting.rs:1404-1421` |

---

## 2. Original JX2 Layout & Localization Ground Truth (`ui.pak` `0x082c4d08`)

Extracted from `\ui\第三版\物品合成.ini` (`7,985` B, TCVN3 decoded to UTF-8) (`observed`):

| Section | Type | Rect (`L, T, W×H`) | Font | Default Vietnamese `$Text` / `$PrefixText` / `$Label` | Notes |
| :--- | :--- | :--- | ---: | :--- | :--- |
| `[Main]` | `WndImage` | `1, 56, 232×391` | — | — | `Trans=1`, `Moveable=1` |
| `[txtTitle]` | `WndText` | `31, 6, 140×20` | 16 | `$Text=Hợp thành` | Centered (`HAlign=1, VAlign=1`); `BtnHelp` starts at `Left=187`, `Exit` at `Left=207` |
| `[ListRecipe]` | container | `11, 35, 212×88` | — | — | Parent of list + scrollbar after `prepare_crafting_pak_doc()` |
| `[ListRecipe_List]` | list | `3, 3, 192×82` | 12 | — | `Color=255,255,0`, `SelColor=255,255,255`, `SelItemBgColor=94,98,86`, `AlwaysSel=1` |
| `[ListRecipe_Scroll]` | scroll | `198, -4, 17×82` | — | — | `Type=1, Min=0, Max=9, PageSize=1, SlideBegin=24, SlideEnd=65` |
| `[BtnScrollUp]` | `WndButton` | `210, 35, 15×15` | — | — | Unbound in Rust |
| `[BtnScrollDown]` | `WndButton` | `210, 112, 15×15` | — | — | Currently cycles global `cat.recipes` |
| `[objProduct]` | obj box | `17, 135, 36×36` | — | — | Missing `Image` binding in Rust |
| `[txtProductName]` | `WndText` | `59, 138, 160×12` | 16 | `$Text=Tên sản phẩm` | `VAlign=1` |
| `[prefixProductExp]` | `WndText` | `59, 157, 120×15` | 12 | `$PrefixText=Nhận Điểm:`, `$Text=0` | `PrefixColor=200,200,200` |
| `[buildalltip]` | `WndText` | `73, 172, 145×15` | 12 | `$BuildAllTip=Chế tạo số lượng lớn thời gian còn [%d:%d]`, `$Text=1111` | Raw `1111` placeholder visible because Rust never clears it |
| `[txtLabel_0]` | `WndText` | `16, 180, 50×12` | 12 | `$Text=Yêu cầu` | Requirement section header |
| `[prefixConsumeStamina]` | `WndText` | `16, 195, 60×15` | 12 | `$PrefixText=Thể lực:`, `$Text=0` | Only `60` px wide! Overflows into `prefixTools` |
| `[prefixTools]` | `WndText` | `78, 195, 140×15` | 12 | `$PrefixText=Công cụ:`, `$Text=0` | Currently overwritten with `"Rate: {}%"` |
| `[objStuff_0..3]` | obj box ×4 | `16/57/98/139, 216, 38×38` | — | — | Never bound in Rust `ComposeItem` |
| `[txtLabel_1]` | `WndText` | `14, 260, 200×12` | 12 | `$PrefixText=Vật phẩm`, `$Text=0/0` | Currently overwritten with `"Ready"` |
| `[objAddon_0..9]` | obj box ×10 | `17/58/99/140/181, 278 & 319, 36×36` | — | — | 2 rows × 5 cols; never bound in Rust |
| `[BtnBuildAll]` | `WndButton` | `12, 362, 76×19` | 12 | `$Label=Chế tạo hết` | Flush with `BtnReduce` at `Left=88` |
| `[BtnReduce]` | `WndButton` | `88, 364, 15×15` | — | — | Decrements `craft_count` |
| `[TxtPrepairNum]` | `WndText` | `106, 365, 30×14` | 12 | `$Text=0` | `HAlign=1, MaxLen=3` |
| `[BtnIncrease]` | `WndButton` | `140, 364, 15×15` | — | — | Increments `craft_count` |
| `[Confirm]` | `WndButton` | `155, 362, 63×19` | 12 | `$Label=Chế tạo` | Submits `C2sItemCompose` |
| `[CancelCompose]` | `WndButton` | `155, 362, 63×19` | 12 | `$Label=Hủy bỏ` | Shown while crafting |
| `[BtnHelp]` | `WndButton` | `187, 5, 17×17` | — | `$Tip=Giúp Đỡ` | Overlapped by wide `txtTitle` |
| `[Exit]` | `WndButton` | `207, 5, 23×19` | — | `$Tip=Đóng` | Overlapped by wide `txtTitle` |

### `[CommonString]` entries in `0x082c4d08`
- `ExistAddonError=Khi thêm vật phẩm không thể làm với số lượng lớn.`
- `DoMoreMore=Muốn làm %d cái %s phải không?`
- `AnswerYes=Đúng`
- `AnswerNo=Sai`
- `NoVisableError=Mở cửa sổ hợp thành mới có thể thao tác.`

---

## 3. Rust Source Anchors (`observed`)

### 3.1 `ListRecipe_List` Selection Reset Loop (`crafting.rs`)
- `CraftingUiState::tick()` (`crafting.rs:1443-1459`) calls `self.sync_craft_widgets(ctx.shell, ctx.session)` unconditionally at line `1458`.
- `ComposeItem` branch (`crafting.rs:596-607`) calls `ListModel::new(...)` on every sync:
  - `ListModel::new` (`crates/jx2-ui/src/widgets/list.rs:211-225`) sets `selected: None` and `scroll.pos = 0`.
  - No `last_synced_compose_selected` / `last_synced_compose_scroll` tracking exists (compare `NewGather::sync_gather_recipe_list` at `crafting.rs:712-758`).
  - `snap.skill_recipe_names: Vec<String>` (`crafting.rs:150`, `191-195`) drops the recipe IDs, so selection index cannot map back to `self.selected_recipe_id`.
- `crates/jx2-ui/src/shell/dispatch.rs:754-764` already handles mouse clicks on `WndList` widgets via `list.select(row.index)` — the click **is** processed by `jx2-ui`, then immediately discarded by `crafting.rs`.

### 3.2 `ComposeItem` Text Writes & Overlaps (`crafting.rs:560-595`)
- `txtTitle` (`crafting.rs:562-569`): `format!("{} ({kind})", snap.compose_skill_name)` overflows `Width=140` at `Font=16`.
- `prefixProductExp` (`crafting.rs:571-575`): `format!("Exp: {}", snap.recipe_exp)` (English; INI uses `Nhận Điểm:`).
- `buildalltip` (`crafting.rs:1109`): promoted to `WndText`, never written -> raw `"1111"` remains visible under `Yêu cầu`.
- `prefixConsumeStamina` (`crafting.rs:576-584`): `format!("Stamina: {} | Cost: {}", snap.recipe_stamina, snap.compose_price.unwrap_or(0))` (English + >2× wider than `Width=60`, collides with `prefixTools` at `Left=78`).
- `prefixTools` (`crafting.rs:585-589`): `format!("Rate: {}%", snap.compose_rate_first.unwrap_or(0))` (English + wrong semantic field; INI label is `Công cụ:`).
- `txtLabel_1` (`crafting.rs:591`): overwritten with `self.status_banner.as_deref().unwrap_or("Ready")` (English).
- `objProduct` (`crafting.rs:592-594`): only calls `set_object_box_slot(id, 0)` without binding `Image` from `session.item_catalog()`.

### 3.3 `WndText` Width Clipping (`crates/jx2-ui/src/render/draw_list/emit.rs:583-600`)
- Non-button `WndText` emits `UiTextCmd` with `scissor = widget.clip` (the parent container's clip rect, i.e., `Main` `232×391`), NOT `widget.absolute.intersect(&scissor)`. Therefore any `WndText` wider than its INI `Width` bleeds into adjacent widgets (`txtTitle` into `BtnHelp`/`Exit`; `prefixConsumeStamina` into `prefixTools`).

---

## 4. Open Unknowns (`U-n`)

- **`U-15-49-1`:** Exact binary behavior of `KUiComposeItem` `prefixTools` (tool icon/name vs. success rate) and `BtnBuildAll` (how max craftable count is computed from stamina, bag materials, and silver) in `z_unpacked.exe`. Until verified, `TASK-15-49-01` should display localized Vietnamese labels cleanly without overlapping (`Thể lực: {}`, `Bạc: {}` or `Tỷ lệ: {}%` moved into a non-overlapping layout/width) and clear `buildalltip` when idle.
- **`U-15-49-2`:** Whether `ListRecipe_List` in `ComposeItem` should show only `session.life_skill_recipes()` (learned recipes, matching `KUiNewGather`) or all `cat.recipes_for_skill(belong_skill_id)`.

# Evidence: Item Tooltip Formatting

- **Binary:** `C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`, 19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
- **Date:** 2026-11-28
- **Confidence:** Observed a rich-text item enhancement formatter and the Rust presentation APIs. Full legacy tooltip composition and hover behavior are open.
- **Reproduce:** Run `objdump -d -M intel --start-address=0x00560480 --stop-address=0x00560750 <binary>` or request REA pseudocode at `0x00560480`. Inspect the existing `RichText` and tooltip measurement APIs using the source paths below.
- **Used by:** [TASK-14-07](../tasks/FEAT-14/Task-14-07.md)

| ID | Anchor | Observation |
| --- | --- | --- |
| H1 | `0x00560480`, near `0x005605e0` | One item enhancement formatter walks a list of attribute entries, formats names and values through `0x004071c0` and `0x00431360`, and wraps the resulting lines with `<color=Fire>` and a color reset. It separately increments a line count. REA `ev_399bff3b038644ec45a5fb501ac1918f112b4c77232530ad26c99f16551e06d8`. |
| H2 | `crates/jx2-text/src/rich_text/mod.rs`, `crates/jx2-text/src/layout.rs`, `crates/jx2-ui/src/widgets/tooltip.rs` | Rust already has rich-text parsing and layout. The UI helper measures and places hover text. A FEAT-14 presenter can supply semantic item lines and use these boundaries for measurement and drawing. |

## Unknowns

| ID | Owner | Verification condition |
| --- | --- | --- |
| U-1 | TASK-14-07 | Observe an ordinary consumable and one equipped item with active and inactive modifiers. Verify the source and conditional presence of durability, requirements, display colors and vendor value. Treat comparisons and unavailable fields as presentation decisions until verified. |

## Addendum (2026-11-28) — U-1 Tooltip Composition Order and Colors

- **Call chain (`0x0041a92e..0x0041a9d5`, `0x004f0c55..0x004f0d56`, `0x004cf420..0x004cf675`, `0x004b4230..0x004b8244`):**
  1. **Title (`0x004f0c55`, `0x004cf420`):** quality color byte `[item+0x4bc]` `0..=5` maps to `Nor`, `BAttr`, `Green2`, `Purple`, `Gold`, `Fire`; unidentified items (`flag & 0x1 == 0`) use `BAttr`. Appends `[+%d]` when `enhance > 0`.
  2. **Meta (`0x004b6f60`):** subtitle, consumable duration (`genre == 1`), equip socket/spirit energy (`genre == 0`), expiry, soul-bind tier.
  3. **Body (`KItem::GetDesc` `0x004b4230(buf, price_mode)`):**
     - **Durability (`0x004b4f8a..0x004b5076`):** shown on equipment (`genre == 0`, excluding `0x77..=0x79` and `0x7a`) as `Độ bền: cur/max`.
     - **Requirements (`0x004b5135`, `0x004b584c`):** level/reborn, sex/body, faction — `<color=white>` when met, `<color=red>` when unmet.
     - **Vendor/Repair Price (`0x004b6af0..0x004b6ddb`):** shown for `price_mode` `0..=4` (buy/sell/repair/stall/currency), skipped for `5+`.
  4. **Affixes (`0x004b7890`):** magic affixes (`0..9`) use quality color; inherent/set/inlay inactive lines use `<color=gray>`; enhancement lines (`0x00560480`) use `<color=Fire>`.
- **Reproduce:** `objdump -d -M intel` on `0x0041a92e..0x0041a9d5`, `0x004cf420..0x004cf675`, `0x004b4f80..0x004b8244`, `0x00560480..0x00560750` (`z_unpacked.exe`).

---

## Addendum (2026-12-08) — Localized Vietnamese Affix Templates (`item_attribute.txt` Col 20) & Equipment Catalog Fields

- **Used by:** [TASK-22-25A](../tasks/FEAT-22/Task-22-25A.md), [TASK-22-25B](../tasks/FEAT-22/Task-22-25B.md)
- **Confidence:** `observed` (direct inspection of `shiina.pak:\settings\item\{item_attribute,cap,cloth,shoe,weapon}.txt` and `z_unpacked.exe` `0x00430080..0x00431580`)

1. **Magic-affix Vietnamese templates (`\settings\item\item_attribute.txt`, 64 cols, 3,741 lines):**
   - Column `20` (header `Miêu tả `, TCVN3-encoded) holds the localized Vietnamese display string for each attribute ID, e.g.:
     - `id=1` (`state_stamina_max_point_add`): `Thể lực +/1`
     - `id=2` (`state_physic_damage_rebound`): `Phản đòn sát thương/1%`
     - `id=6` (`state_balance_damage`): `Tỷ lệ sát thương tuyệt đối /1%`
   - Placeholders formatted by `z_unpacked.exe` (`0x00430080..0x00431580`): `/1`, `/2`, `/3` substitute sub-effect `0..2` resolved integer values; `<enter>` splits into separate tooltip lines; inline `<color=...>` tags override line color (resetting with `<color>`).
2. **Equipment table tooltip fields (`cap.txt`, `cloth.txt`, `shoe.txt`, `weapon.txt`):**
   - `col[8]` in `cap.txt`/`cloth.txt`/`shoe.txt`: `(Ngoại; Nội) phòng` pair (e.g. `25;17` on `Chiến Cuồng Thần Du Cân` GDP `(0, 103, 30157)`).
   - `col[9]`/`col[10]` in `weapon.txt`: outer/inner damage ranges (already parsed in `ItemTemplate`).
   - `col[14]` (`required_level`), `col[15]` (`required_sex`: `1=Nam`, `2=Nữ`), `col[16]` (`required_figure`), `col[27]` (`required_route`, mapped via `g_RouteNames` `0..=32`): already parsed in `ItemTemplate`.
   - `col[20]` (`Thuyết minh`, TCVN3): flavor description (e.g. `Quản tận thiên hạ bất bình sự, dĩ thiên vi cái địa vi lư .`).
   - `col[22]`: drop/bind display tag (e.g. `Đã khóa` on bound items).
3. **Vietnamese UI strings (`build_item_tooltip_lines`, `crates/jx2-ui/src/item_screen.rs:2434-2506`):**
   - Replace English `"Durability {cur}/{max}"` with `"Độ bền: {cur}/{max}"`.
   - Replace raw `"{affix.name}: +{value}"` with the formatted Column 20 Vietnamese template (falling back gracefully only if an attribute ID has an empty template).
   - Format vendor `price` (in copper) as Vietnamese gold/silver/copper (`vàng` = `price / 10_000`, `bạc` = `(price % 10_000) / 100`, `đồng` = `price % 100`, omitting zero leading components, prefixed `"Giá: "`).


---

## Addendum 2 (2026-12-08) — Catalog Column Guards & Unknowns `U-22-25-1` / `U-22-25-2`

- **Used by:** [TASK-22-25-01](../tasks/FEAT-22/Task-22-25-01.md), [TASK-22-25-02](../tasks/FEAT-22/Task-22-25-02.md), [TASK-22-25B](../tasks/FEAT-22/Task-22-25B.md)
- **Confidence:** `observed` (`crates/jx2-item/src/catalog.rs`, `attributes.rs`, `crates/jx2-ui/src/item_screen.rs`)

1. **`U-22-25-2` (column guards):** in `catalog.rs` `parse_table_into`, `(genre, detail) = (0, 0x7a)` (`left_pearl.txt`) already reads `cols[8]` as `pearl_group_5c`. Armor defense `col[8]` is therefore valid only for `genre == 0 && matches!(detail, 100 | 101 | 103)` (`cloth.txt`, `shoe.txt`, `cap.txt`). `col[20]` (`Thuyết minh`) is observed only for `genre == 0 && (detail < 15 || matches!(detail, 100 | 101 | 103))`; other tables are not yet audited. Owner: `TASK-22-25-02`.
2. **`U-22-25-1` (title colour):** the legacy quality byte `[item+0x4bc]` has no counterpart in `RawItemDetails`, `S2cItemSync`, `ItemTemplate`, or `ResolvedItemAttributes`. `TASK-22-25B` uses `BAttr` `[72, 141, 255]` when `flags & 0x1 == 0` (unidentified) and `[238, 224, 196]` otherwise. Owner: `TASK-22-25B`.
3. **Requirement colour:** `build_item_tooltip_lines` has no `GameSession` argument, so met/unmet requirement colours (`white`/`red`) cannot be evaluated; requirements render neutral `[220, 220, 220]`. Owner: `TASK-22-25B`.
4. **Second English formatter:** `format_item_template_tooltip` in `crates/jx2-app/src/game_session.rs` (chat `<item=g,d,p>` links) still emits English labels (`Required Level:`, `Durability:`, `Price:`). Out of scope for `TASK-22-25B`; tracked as `// TODO(FEAT-22-25B-CHAT)` only if a task is later allocated.
5. **Struct names:** the affix type is `ResolvedItemAffix` (`attributes.rs`), not `ResolvedAffix`.

---

## Addendum (2026-12-08) — Per-Pak `item_attribute.txt` Template Column (`Miêu tả`)

- **Used by:** [TASK-22-25-01](../tasks/FEAT-22/Task-22-25-01.md)
- **Confidence:** `observed` (direct inspection of `D:\Games\Volam\Client-2021-Offline` `.pak` archives, cross-checked against [docs/evidence/item-attributes-and-durability.md](./item-attributes-and-durability.md))

1. **Template column index varies by pak layout:**
   - `settings.pak` (`30` columns): header `Miêu tả ` (TCVN3) is at `col[20]` (`3,179/3,179` non-empty).
   - `shiina.pak` (`64` columns): header `Miêu tả ` (TCVN3) is at `col[20]` (`3,740/3,740` non-empty).
   - `update_c.pak` (`54` columns, mounted by `package.ini`): `col[20]` is `Xác suất thuộc tính 4` (`0/3,740` non-empty); header `Miêu tả ` (TCVN3) is at **`col[44]`** (`3,740/3,740` non-empty).
2. **Parser rule:** Detect the template column by matching the TCVN3-decoded, trimmed header name `"Miêu tả"` as the single source of truth; use positional fallback (`44` for 54-column tables, `20` otherwise) only for synthetic headers that omit `"Miêu tả"`.
3. **Row `ID=4` (`state_defend_neili_suck`):** real template in both `update_c.pak` (`col[44]`) and `shiina.pak` (`col[20]`) is `"Hút nội miễn dịch"` (contains no `/1` placeholder). Rows with `/1` include `ID=1` (`"Thể lực +/1"`) and `ID=6` (`"Tỷ lệ sát thương tuyệt đối /1%"`).

---

## Addendum (2026-12-11) — Full 3-Stage Item & Book Tooltip Pipeline, Unconditional `col[20]` Description, Permissions, and Systemic Rust Defects

- **Used by:** [TASK-22-73A](../tasks/FEAT-22/Task-22-73A.md), [TASK-22-73B](../tasks/FEAT-22/Task-22-73B.md)
- **Confidence:** `observed` (`z_unpacked.exe` `0x0041a92e..0x0041a9d2`, `0x004b4230..0x004b7920`, `0x004b88d0`, `0x004c714c..0x004c762f`, `0x00571890..0x00572740`; `D:\Games\Volam\Client-2021-Offline\settings\item\weapon.txt`; `crates/jx2-item/src/{catalog,attributes,book}.rs`; `crates/jx2-ui/src/item_screen.rs`; `crates/jx2-app/src/game_session.rs`)
- **Reproduce:** `objdump -d -M intel --start-address=0x004b4920 --stop-address=0x004b62d0 <z_unpacked.exe>`, `objdump -d -M intel --start-address=0x004b6f60 --stop-address=0x004b7920 <z_unpacked.exe>`, `objdump -d -M intel --start-address=0x004c7140 --stop-address=0x004c7640 <z_unpacked.exe>`, `objdump -d -M intel --start-address=0x00571890 --stop-address=0x00571cf0 <z_unpacked.exe>`.

### 1. Legacy 3-Stage Item Tooltip Pipeline (`0x0041a92e..0x0041a9d2`)

`KCoreShell::GetGameData` assembles every item tooltip via three calls in sequence:

| Stage | Function | Key Legacy Behavior & Offsets |
| --- | --- | --- |
| 1 | `0x004b6f60` | Prints item flavor description `[item+0x808]` (`m_szItemDesc`), loaded **unconditionally** from 1-based col `0x15` (0-based `col[20]`, `Thuyết minh`) across **all 29 item tables** (`0x004c7304..0x004c7330`). For `genre == 1` (consumables), prints duration `[item+0x4c] / 18` seconds (`0x004b6fd5..0x004b7038`, loaded from `col[15] * 18` at `0x004c714c..0x004c7160`). For `genre == 0`, prints spirit stone / socket metadata (`0x004b7048..`). |
| 2 | `KItem::GetDesc` (`0x004b4230`) | **Book header (`detail == 0x6b \|\| detail == 0x70`):** `Cấp:` (`0x90dba8`) with `[item+0x50]` (`0x004b493d..0x004b49b5`); `Luyện:` (`0x9104a8`) `%d/%d` (`[item+0x4c]` / `KBookManager::GetNextLevelPractice(particular, level+1)` at `0x004b4b68..0x004b4bf6`); `Bảng phụ lục:` (`0x9105a8`) `%d/%d` (`[item+0x4c0]%10` / `[item+0x56c]%10` when `page_count > 0` at `0x004b4bfe..0x004b4c72`).<br>**Weight (`0x004b4ef9..0x004b4f3f`, `0x004b6002..0x004b6048`):** `Nặng:` (`0x90f8a8`) with `[item+0x4a8]`.<br>**Durability (`0x004b4f42..0x004b5076`):** skipped for `detail` `0x69` (horse), `0x6b` (main book), `0x70` (sub-book), coats/ornaments (`0x4b40f0`), left pearl (`0x422710`), and `flags & 0x10000`.<br>**Requirements (`0x004b5120..0x004b52ab`, `0x004b5d59..0x004b5e9a`):** `Cần:` (`0x90f5a8`) formatted with `%d chuyển %d cấp` (`0x9a84a8`, `req / 100` and `req % 100`), colored red if player level < requirement; plus sex (`0x004b580e..0x004b58d3`) and route (`0x004b58d6..0x004b596a`).<br>**Permissions (`0x004b54fe..0x004b5767`, `0x004b604b..0x004b62b4`):** Calls `0x004b88d0(perm_id, 0, 0)` for `1`=`Bán tiệm` (`0x9b41a8`), `2`=`Giao dịch` (`0x9b42a8`), `6`=`Vứt bỏ` (`0x9b43a8`), `0xf`=`Tách` (`0x9b44a8`); disallowed entries are wrapped in `<color=gray>%s<color>` (`0x8737d8`). Table flags are loaded from `col[25]` (`Có/không thể giao dịch`) and `col[26]` (`Có/không thể vứt`) at `0x004c7591..0x004c762f`.<br>**Set bonuses & price:** `0x004b596a..0x004b5d54` and `0x004b6ac5..0x004b6ddb`. |
| 3 | `KItem::GetMagicAttribDesc` (`0x004b7890`) | When `genre == 0 && (detail == 0x6b \|\| detail == 0x70)` (`0x004b78ec..0x004b790c`), delegates directly to `KBookManager::GetBookDesc(item, buf, 1)` (`0x00571890`) instead of equipment magic affixes:<br>1. If `[item+0x58]` (`miji_skill_id`) > 0 and `[item+0x56d]` (`book_skill_level`) > 0: `Tâm pháp võ công <color=Gold>%s<color> lĩnh hội được <color=HBlue>%d<color> thành.\n` (`0x9103a8`).<br>2. If equipped in slot `0x0b`/`0x09`, appends player bonus `0x18a` (`state_add_book_attribute_value`, `0x00421fc0`) as `+%d%%` or `-%d%%`.<br>3. If `page_count > 0`, emits 4 affinity bonus lines from `[item+0x568..+0x56b]` using labels `0x9106a8..0x9109a8`: `Công kích ngoại công chủ động tăng `, `Công kích nội công chủ động tăng `, `Hỗ trợ tấn công tăng `, `Hỗ trợ phòng ngự tăng `.<br>4. After each affinity `t = 1..=4`, calls `0x00572740(item, t, t, buf)` to list socketed `yếu quyết` names (`jue.txt` `col[0]` in Gold) whose `AddendaEntry.addenda_type == t` (or `0x005721d0` for formatted `AddendaEntry.disc`). |

### 2. Verified Systemic Rust Defects

1. **Superseding `U-22-25-2` (`crates/jx2-item/src/catalog.rs:357`):** `parse_table_into` restricts `description` (`col[20]`) to `genre == 0 && (detail < 15 || matches!(detail, 100 | 101 | 103))`, returning `None` for 25 of 29 item tables (including books `0x6b`/`0x70`, rings/amulets, horses `0x69`, coats/capes/ornaments, left pearls, all `genre == 1` consumables, and all `genre == 2` items). `ItemTemplate` also omits permission flags (`col[25]`/`col[26]`) and consumable duration (`col[15]`).
2. **Book & non-durability mis-decoding (`crates/jx2-item/src/attributes.rs:576`):** `resolve_item_attributes` decodes durability (`fields[0x1a..0x1e]`) and 3 magic affixes (`fields[0x09..0x15]`) for every `genre == 0` item. On books (`0x6b`/`0x70`), those raw fields actually hold socketed `yếu quyết` IDs (`+0x27..+0x2f`) and book affinities/`page_count`/`book_skill_level`, producing garbage durability/affixes. Durability is also not skipped for horses (`0x69`), coats/ornaments, or left pearls (`0x7a`).
3. **All-or-nothing tooltip gate & missing sections (`crates/jx2-ui/src/item_screen.rs:3031`):** `build_item_tooltip_lines` places all body lines (including template-only fields like `required_level`, `weight`, `description`, `price`) inside `if let Some(resolved) = resolved`, receives no `ItemCatalog`, `BookAppendixCatalog`, or `SkillTable`, and omits `Nặng:`, `Cần: %d chuyển %d cấp` (renders raw `Yêu cầu cấp:`), permission tokens (`Bán tiệm, Giao dịch, Vứt bỏ, Tách`), book header (`Cấp:`, `Luyện:`, `Bảng phụ lục:`), `KBookManager::GetBookDesc` skill/affinity/socketed `yếu quyết` lines, consumable duration, and `jue` addenda descriptions. `ResolvedBookAppendix` (`crates/jx2-item/src/book.rs:84`) omits the `jue.txt` item name.
4. **Incomplete UI surface coverage:** Only F3/F4 (`item_screen.rs`) and chat `<item=g,d,p>` link previews (`game_session.rs:922`, still using English labels) render item tooltips. Storage, Shop, Trade, Stall, and QuickBar item slots have no unified item hover tooltip integration.
5. **Verified non-cause:** Running `ItemAttributeTables::from_vfs` against `D:\Games\Volam\Client-2021-Offline` (`cargo test -p jx2-item --test item_attribute_tests -- --ignored`) passes 2/2, confirming the missing tooltip content is caused by the catalog/resolution/rendering defects above rather than a table load failure.

## Addendum (2026-12-12) — Tooltip rendering corrections for [TASK-22-73B](../tasks/FEAT-22/Task-22-73B.md)

**Observed** on the binary identified above (SHA-256 rechecked with `Get-FileHash`). Reproduce each range with `objdump -d -M intel --start-address=<start> --stop-address=<end> <binary>` and inspect format strings with `objdump -s --start-address=0x877be8 --stop-address=0x877cc4 <binary>`. These findings qualify the 2026-12-11 addendum.

- `0x0041a92e..0x0041a9d8` writes three separate buffers at `+0x438/+0x63c/+0x840`, with price mode 0 for the middle call. This proves call order for this path only. Shared presentation on other screens is a Rust design choice. `0x004b6f9a..0x004b7038` prints nonempty flavor text and, for genre 1 with positive ticks, duration in whole seconds. Both weight sites (`0x004b4ef9..0x004b4f42`, `0x004b6002..0x004b604b`) print the signed word even when zero.
- `0x004b5121..0x004b52ae` uses positive equipment requirement `+0x68` minus player attribute `0xe4`, or replaces it via `0x0058dbb0` when `0x004b9980` succeeds. Clamp to at least 1 before division and remainder by 100 and compare against `0x0048c3d0`. The second path at `0x004b5d59..0x004b5e9a` requires the special lookup. `0x004b580e..0x004b596a` compares figure `+0x6c` in 0..3 with player `+0xa8`, then shows a route only for a mismatch in 1..32. The book initializer at `0x004d0038..0x004d006d` sets `+0x6a=0` and `+0x6c=-1`. The cited figure check does not establish a sex check.
- `0x004b493d..0x004b49b7` prints a single book level. `0x004b4b68..0x004b4c75` uses the stored practice numerator unchanged even when the next requirement is zero. The two page counts use remainder by 10. `0x00571620..0x00571849` sets used pages to the last positive signed socket's one-based index, including after gaps. This differs from counting F5 descriptions.
- `0x004b78ec..0x004b7911` passes mode 1. `0x00571890..0x00571c85` also requires a nonempty skill name for mastery. It compares the exact item against both equipped slots before reading `0x18a`. Positive page count enables four HBlue rows, with a signed nonzero suffix and a switch to Gold for names. `0x00572740..0x005728f0` appends matching records' names (`+0x360`) and newlines in slot order. The alternate `0x005721d0` branch is skipped. These calls do not establish formatted effects below names or a standalone `(2,6,p)` effect. See [F5 appendix evidence](f5-book-appendices-and-subbook.md) for the distinct effect renderer and unresolved bonus source U-BK-1.
- **Source audit at `3660be0`** — Run `rg -n 'build_item_tooltip_lines|format_item_template_tooltip|next_level_practice|BONUS_0X18A|expected_id_line' crates`. In `jx2-ui/src/item_screen.rs`, `tables.map(...)` gates body lines on table availability, even with zero affixes. Each row currently draws a single color. `jx2-item/src/book.rs` increments the current level internally. `jx2-ui/Cargo.toml` already depends on both app and combat. The chat click at `jx2-screens/src/host.rs:6126` calls the app's English formatter, and `chat_commands_links_news_tests.rs` asserts its debug template ID. These are distinct from the F3/F4 hover path. No runtime screen comparison was made.

## Addendum (2026-12-12) — Catalog, durability and permissions

Corrections to the 2026-12-11 addendum for [TASK-22-73A](../tasks/FEAT-22/Task-22-73A.md) and [TASK-22-73B](../tasks/FEAT-22/Task-22-73B.md). **Observed** on the same executable. Repeat the rendering addendum's objdump command for the ranges below.

- **Description and duration.** The loader requests one-based column 21 at `0x004c7304..0x004c7331`. For the [PakFirst profile](book-skill-activation-and-max-level.md#addendum-2026-12-12--practice-lookup-and-sample-data), read each path in `T1_ITEM_TABLE_PATHS` through `load_tab_bytes_from_vfs`. Concatenate each header's raw field [20] followed by LF in catalog order (348 bytes, SHA-256 `e34f4bb84f4ee459b5d94ac04f2b88e1dafda43f0ff77383bbe583f9878b26f1`). All 29 say `Thuyết minh`. Blank cells are valid, including all inspected rows of `pet_book.txt` and `gem.txt`. The old guard excludes keys by genre/detail, so 25 tables with lost content is an overstatement. At `0x004c711c..0x004c7161` genre 1 converts [15] seconds to ticks by multiplying by 18.
- **Permissions.** `0x004c75e6..0x004c7662` reads [25] through a string parser and [26] as an integer. In decoded `weapon.txt` (853,220 bytes, SHA-256 `d8c94b48af8a29a3c068a4720c449709b6655453d823c2f94853f491e2cedfff`), [25] includes 2, 3 and 4 despite the binary wording of the header. Book 30051 has `0;60`. The jump table (`objdump -s --start-address=0x4b94fc --stop-address=0x4b953c <binary>`) maps 1, 2, 6 and 15 to `0x004b890a`, `0x004b8abb`, `0x004b8d0c` and `0x004b93fd`. Inspect through `0x004b94fb`. The first three check runtime flags via `0x00422750`, player context and fields at +0xba8 or +0xbac. The last requires both lookups `0x0043b6b0` and `0x0043b740` using the composite key and, for the latter, byte +0xbb0. Four template booleans or stack size alone cannot represent these decisions. **U-22-73-2 (73B)** — trace these inputs to Rust data and compare allowed and denied instances before assigning any unresolved token a color.
- **Durability display.** The flag test at `0x004b46c6..0x004b46d9` supplies the identified check at `0x004b4fb0`. The block `0x004b4f42..0x004b5076` excludes 0x69, 0x6b, 0x70, 0x77–0x79 (`0x004b40f0..0x004b4132`), 0x7a (`0x00422710..0x00422750`) and mask 0x10000. It does not exclude 0x6c–0x6e by detail. This proves display rules only. Preserve ordinary equipment condition calculations.
- **Book data.** At `0x004b78bd..0x004b7916` both book details bypass ordinary affix rendering. In `jx2-item/src/book.rs::BookItemDetails::from_raw`, fields [9..15] carry affinities, pages and mastery. The first two of four socket IDs occupy [0x1a..0x1e]. At `3660be0`, `attributes.rs::resolve_item_attributes` reads durability for genre 0 and attempts affixes for identified items regardless of genre. False lines depend on the actual bytes and table matches. `ItemDurability` uses Known/Unknown. The fixture in `item_attribute_tests.rs` expects book durability and affixes, and `item_screen.rs` expects unidentified durability.
- **Test scope.** Set `JX2_ITEM_TEST_CLIENT_ROOT` to the profile above and run `cargo test -p jx2-item --test item_attribute_tests --test item_catalog_tests -- --ignored`. Two attribute and three catalog cases pass. This checks selected fixtures only. It cannot exclude runtime loading failures. `cargo test -p jx2-item --test book_appendix_tests real_pak_corpus` passes separately against its hardcoded `Client-2021-Offline-Original` root. That test has no ignore attribute.

### U-22-73-2 Resolution & Remaining Runtime Gaps (`KItem::CanOp`, `0x004b88d0`)

- **Observed** in `z_unpacked.exe` (`0x004064c0`, `0x004b890a..0x004b94fb`, `0x004c75e6..0x004c7662`).
  - `col[25]` (`[item+0xba8]`) is parsed via `0x004064c0` (first signed integer before `;`); `col[26]` (`[item+0xbac]`) is an integer; runtime flags `KItem[+0xc14]` map to `RawItemDetails.fields[0x15..0x19]` (`u32::from_le_bytes`).
  - **Case 1 (`Bán tiệm`, `0x004b890a`)**: Denied when `col[25] ∈ {1, 3, 5}` or `flags & (0x10 | 0x20000 | 0x40) != 0`; else if `flags & (0x200 | 0x800) != 0` requires `player[+0xae] >= 1` (`Unknown` when unmapped); else Allowed.
  - **Case 2 (`Giao dịch`, `0x004b8abb`)**: Denied when `flags & (0x10 | 0x08 | 0x80 | 0x20000) != 0`, or when `col[25] ∉ {0, 3, 4, 5}` and `flags & (0x20 | 0x04) == 0`; if `flags & 0x40 != 0` requires `[item+0xc00] != 0` (`Unknown` when unmapped); if `flags & (0x200 | 0x800) != 0` requires `player[+0xae] >= 1` (`Unknown` when unmapped); else Allowed.
  - **Case 6 (`Vứt bỏ`, `0x004b8d0c`)**: Denied when `col[26] != 0` or `flags & (0x10 | 0x08 | 0x40 | 0x20000) != 0`; else if `flags & (0x200 | 0x800) != 0` requires `player[+0xae] >= 1` (`Unknown` when unmapped); else Allowed.
  - **Case 15 (`Tách`, `0x004b93fd`)**: Requires `0x0043b6b0` / `0x0043b740` split-table lookup with `[item+0xbb0]` (unmapped in Rust; stays `Unknown` unless supplied in context).
- **Remaining unmapped inputs**: `player[+0xae]` lock/unlock state, `[item+0xc00]` trade-override field, and the `0x0043b6b0`/`0x0043b740` split table remain unmapped in Rust; affected permission tokens stay `ItemPermissionState::Unknown` (omitted from tooltip) rather than guessing allowed/denied.

### Correction (2026-12-12) — Packed `col[25]` (`0x004064c0`) and book `[item+0xba8]` zeroing (`0x004d000a`)

- **Observed** in `z_unpacked.exe`:
  - `0x004064c0` (`0x00406584..0x0040658d`) packs `"a;b"` as `(b << 16) + a`, not just the first integer before `;` (e.g. `book.txt` row `30051` has `"0;60"` -> `0x003c0000`).
  - The book initializer at `0x004cffbf..0x004d0011` (`0x004d000a`) explicitly executes `mov DWORD PTR [eax+0xba8], 0x0`, so main books and sub-books (`genre == 0 && (detail == 0x6b || detail == 0x70)`) always have `[item+0xba8] = 0` and are not trade-denied by `col[25]`.



## Addendum 2026-12-28 — TASK-14-12-02

The existing `inventory_hover_and_drop_use_the_rendered_cell` integration test failed at its 599 ms assertion on baseline `df2fa6bb`. Reproduce with `cargo test -p jx2-app --test item_ui_integration_tests inventory_hover_and_drop_use_the_rendered_cell -- --exact`. The test starts hovering at 100 ms and still assumed a 500 ms delay after `4711bccd` changed `DEFAULT_TOOLTIP_DELAY_MS` to 400 ms. See the [tooltip delay evidence](kwnd-widget-framework-and-layout-parity.md).

The test now derives the visibility boundary from `DEFAULT_TOOLTIP_DELAY_MS` and checks the frame immediately before it and the frame at it. Using literal timestamps of 499 and 500 ms would duplicate the configured delay. Restoring the former runtime delay would conflict with the documented hover timing.

The same test exercises the installed recycle table through the inventory draw path. The unmatched item now displays a gray `Tách` token beneath its unidentified title. The test checks both rows against the background and clipping rectangle. The 96 px width includes the current 6 px padding on each side of the 84 px title, and the two 12 px rows plus vertical padding give a 30 px height.

## Addendum (2027-01-01 — Task Review)

Verified item expiry formatting branch in Stage 1 Meta (`0x004b6f60`, sub-branch `0x004b72f2..0x004b73b7`, `z_unpacked.exe` 19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`). **Confidence:** observed.

- **Reproduce:**
  - `objdump -d -M intel --start-address=0x004b72f2 --stop-address=0x004b73c0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -d -M intel --start-address=0x004b74c0 --stop-address=0x004b74e0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -s --start-address=0x873b90 --stop-address=0x873bc8 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `objdump -s --start-address=0x9130a8 --stop-address=0x9130c8 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
- **Guard:** `cmp DWORD PTR [eax+0x4e0], 0; jle 0x4b73b7` (`expire_time as i32 > 0`; `0` and values with sign bit set are skipped).
- **Calendar conversion:** sign-extends `[item+0x4e0]` (`cdq`) to 64-bit `time_t` and calls `0x4b74c0` (`call DWORD PTR ds:0x85f5a8` -> `_localtime64`).
- **Color tags:** prefix `0x873b98` = `"\n<color=Red1>"`, suffix `0x873ba8` = `"<color>\n"` (`Red1` = `Rgba8::rgb(255, 170, 144)` in `crates/jx2-text/src/rich_text/palette.rs:59`).
- **Format string (`0x9130a8`):** TCVN3 bytes `43 e3 20 68 69 d6 75 20 6c f9 63 20 ae d5 6e 20 25 64 2d 25 64 2d 25 64 20 25 64 20 67 69 ea 00` = `"Có hiệu lực đến %d-%d-%d %d giờ"`, formatted (unpadded `%d`) with `(tm_year + 1900 [0x76c], tm_mon + 1, tm_mday, tm_hour)`.
- **Note:** `0x004b6f60` is Stage 1 Meta (not `KItem::GetDesc` at `0x004b4230`).
- **Used by:** [TASK-15-50-14](../tasks/FEAT-15/Task-15-50-14.md)

## 2027-01-01 — TASK-15-50-14: Durability assertion scope

The preflight sweep flagged `[235, 90, 90]` in two assertions outside `item_tooltip_tests.rs`, at `crates/jx2-ui/src/item_screen/tests.rs:501` and `:718`. Both assert the color of the durability line `Độ bền: 0/200`. The executor paused for clarification under the task's STOP clause.

The options were to stop on any match for the RGB value or proceed if the assertions covered a different tooltip field. The coordinator chose to proceed and retain both durability assertions because the STOP clause protects assertions about the old expiry line. Durability and expiry have independent color requirements.

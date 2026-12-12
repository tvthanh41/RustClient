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

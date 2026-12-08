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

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

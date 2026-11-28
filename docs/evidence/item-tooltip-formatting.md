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

# Evidence: Item Attributes, Enhancement, and Durability

- **Binary:** `C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`, 19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
- **Date:** 2026-11-28
- **Confidence:** Observed table fields, binary loaders, and selected item consumers. Final stat arithmetic and zero-durability effects remain open.
- **Reproduce:** Extract table entries using [item-template-catalog.md](item-template-catalog.md). Run `objdump -d -M intel --start-address=<start> --stop-address=<end> <binary>` or request REA pseudocode for the listed routines. Archive identities are in the catalog evidence.
- **Used by:** [TASK-14-05](../tasks/FEAT-14/Task-14-05.md), [TASK-14-08](../tasks/FEAT-14/Task-14-08.md)

| ID | Anchor | Observation |
| --- | --- | --- |
| A1 | `\settings\item\item_attribute.txt`, path VA `0x008763b0`, loader reference `0x0052be72` | Update entry `0x5651eb24` yields 597,265 plaintext bytes, SHA-256 `cbb75b8639069a2cf8855a769869abb51fa4f6a377960e436159d1352b3427b1`, with 3,740 nonblank rows and 54 header cells. Lower `settings.pak` entry `0x260266` yields 402,040 bytes and has 3,179 rows and 30 header cells. The selected table groups effect duration, trigger, attribute name and value by column. Template columns, table groups, raw instance words, and rendered affix lines have distinct roles. |
| A2 | `0x00560e90`, `\settings\item\enhance\weapon_enhance.txt`, `settings_c.pak` entry `0xad1377`, payload `0x923b9e` | The loader opens seven category-specific enhancement tables. The weapon fixture is 1,197 bytes, SHA-256 `a366731846f091257868e9f52dc92aeedcc8ef885ef22ee53f46940bbc25106d`. Its `EnhanceNum` column runs from 1 to 20. The `OutEnhance` and `InterEnhance` columns contain 5 on row `EnhanceNum=10` and 2 on row `EnhanceNum=20`. These are table values before applying gameplay logic. REA `ev_cc02375da02e1f7a6bdb415d7cefff9b7f462a786415ec8c215fecda67e52fe6`. |
| A3 | `0x004cd27d..0x004cd28f`, `\settings\item\abrade_rate.ini`, `settings.pak` entry `0x260ca6`, payload `0x2fa78` | The client opens a separate durability configuration. The 423-byte payload has `[Repair]`, `[Attack]`, `[Defend]`, and `[Move]` sections. SHA-256 `cc6e03770a1da2d83d27ea20eee8fda200c0f13d7a35491eace346abd8c833fd`. Packet field interpretation varies by category as recorded in [item-sync-and-move-protocol.md](item-sync-and-move-protocol.md). |
| A4 | `0x00503af0` calls `0x004cf350`, `0x004b9570`, and `0x004b1e70` | Equipment placement refreshes dependent state and enters attribute application. A broad sum over every equipped field would need additional evidence for eligibility, effect activation and evaluation order. |

## Unknowns

| ID | Owner | Verification condition |
| --- | --- | --- |
| U-1 | TASK-14-05 | Trace one ordinary weapon and one triggered affix from template and synchronized instance through effective outer/inner damage. Compare base, enhancement 10, bonus present/absent, and zero durability. Verify the unit and rounding of each table term before publishing a formula. |
| U-2 | TASK-14-08 | Verify the owner of the displayed equipped modifiers and the events that refresh them on equip, unequip, broken equipment and session reset. |

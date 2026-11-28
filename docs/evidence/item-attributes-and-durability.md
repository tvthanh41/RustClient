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

## Addendum (2026-11-28) — U-1 Per-Item Formula and U-2 F3 Damage Owner

- **U-1 resolved (client `0x004e6450..0x004e7810`, `0x00560e90..0x00564345`, `0x004b1e70..0x004b374d`; server `0x0064b450..0x0064be00`, `0x0084e900..0x00851911`):**
  - **`S2C 0x31` offsets (`RawItemDetails::fields` index = `frame_off - 0x0d`):**
    - `+0x16..+0x1b` (`3 × u16`): `word & 0x3fff` = `item_attribute.txt` `ID` (`0` or `0x3fff` = empty); `word >> 14` = grade/set bits.
    - `+0x1c..+0x21` (`3 × u16`): `word >> 11` = `magic_level` (`0..=31`), `word & 0x7ff` = `magic_value_seed` (`0..=2047`).
    - `+0x22` (`u32`): flags (`0x1` = identified/generated, gates enhancement & `CalcAttrib`).
    - `+0x26` (`u8`): `enhance` level.
    - `+0x27` (`u16`): `max_durability` (`genre == 0`) / `max_stack` (`genre == 1 | 2`).
    - `+0x29` (`u16`): `cur_durability` (`genre == 0`) / `stack_count` (`genre == 1 | 2`).
  - **`weapon_enhance.txt` row cap & arithmetic:** Both client (`0x00561098..0x005610ab`) and server (`0x0084ea6d..0x0084ea7a`) load at most **15 rows (`EnhanceNum` `1..=15`)**: `[1, 1, 3, 4, 5, 6, 10, 5, 5, 5, 3, 3, 3, 2, 2]`.
    - **Weapon (`genre == 0 && detail < 15`, `0x00564070`, `0x00851771`):** iterative compounding loop for `i = 0..enhance.min(15)` independently on `lo` (min damage) and `hi` (max damage), using truncating signed integer division (`idiv 100`) and a minimum `+1` increment per step:
      `add = (pct * v) / 100; v += if add > 0 { add } else { 1 };`
      Exact reference outputs: `(10, 20) -> +10 = (20, 31)`, `+15 = (25, 36)`; `(50, 100) -> +10 = (75, 151)`, `+15 = (83, 169)`; `(100, 120) -> +10 = (151, 181)`, `+15 = (169, 202)`.
    - **Armor (`genre == 0 && detail >= 15`, `0x0056428d..0x0056433c`):** cumulative additive sum of `OutEnhance`/`InterEnhance` across `0..enhance.min(15)`.
  - **Zero-durability (`cur_durability == 0`):** disables weapon damage (`0x00512c36`), armor defense (`0x00513b45`), and equip magic/enhance attributes (`0x004b1e98`, `0x005040c4`) when `genre == 0` (exempting `detail == 0x6b` and `0x70`).
  - **`item_attribute.txt` (`0x0052be20`, `0x0052cd30`, `0x004b1e70`):** keyed by `ID` column; `OnEquip` calls `0x004b1e70` with `trigger_filter = 0`, activating only sub-effects whose trigger type equals `0` (passive/on-equip).
- **U-2 resolved (`KUiStatus::UpdateData` `0x00733c20` → `GetGameData(2)` `0x00415559..0x004155c8`; `S2C 0x34` `0x005096b1..0x00509920`, `0x0050a625`; `S2C 0x5c` `0x004ecb60`):**
  - F3 reads signed `i32` attributes `0x1e` (`KNpc+0x36c` Outer Min), `0x1f` (`+0x370` Outer Max), `0x20` (`+0x374` Inner Min), `0x21` (`+0x378` Inner Max).
  - **Definitive runtime owner:** **`server-effective`** via **`S2C 0x34` (`S2cNpcTagValueSync`)** tags `0x24`/`0x25` (Outer Max HI16/LO16), `0x26`/`0x27` (Outer Min HI16/LO16), `0x28`/`0x29` (Inner Max HI16/LO16), `0x2a`/`0x2b` (Inner Min HI16/LO16) + sole F3 runtime refresh trigger `CoreDataChanged(3)` at `0x0050a625` (with optional `S2C 0x5c` additive deltas).
  - Negative proof: `OnEquip` (`0x00503af0`), `OnUnEquip` (`0x00503f10`), `S2C 0x23`, `0x32`, `0x33`, and `0x44` never write `0x1e..0x21` and never call `CalcAllAttrib`.
- **Reproduce:** `objdump -d -M intel` on `0x00561080..0x00561140`, `0x00564070..0x00564345`, `0x004b1e90..0x004b1ec5`, `0x00512c30..0x00512c50`, `0x00415550..0x004155d0`, `0x005096b0..0x00509926`, `0x0050a603..0x0050a63e` (`z_unpacked.exe`).

## Addendum (2026-11-28, Option A) — `item_attribute.txt` Positional Schema, `Shiina.dll!g_Random`, and `weapon.txt` Base Damage

- **`Shiina.dll` RNG (`D:/Games/Volam/Client-2021-Offline-Original/Shiina.dll`, SHA-256 `4ed822383bcaf499f9daa996e7a16720d8702374e8665488179670d4e3365d92`, `ImageBase=0x10000000`):**
  - `g_RandomSeed(u32 seed)` (RVA `0x000da740`): sets seed global `ds:0x101fc350 = seed`.
  - `g_Random(u32 max_val)` (RVA `0x000da750`): if `max_val == 0`, returns `0` without advancing seed; otherwise `seed = seed.wrapping_mul(0x0f25).wrapping_add(0x7385)` (`3877`, `29573`), returns `seed % max_val` (`u32`, no shift/mask).
- **`item_attribute.txt` positional schema (`z_unpacked.exe` `0x0052be20`, `0x0052cd30`, `0x0052e9d0`):**
  - Only `idx 0` is looked up by name (`"ID"`); remaining columns are positional:
  - `idx 8..=19`: 3 sub-effects (`k = 0..3`, 4 cols each): `8+k*4` prob (`/10`), `9+k*4` `trigger` (`0` = passive/on-equip, `1..=6` = event trigger), `10+k*4` attribute key (ASCII), `11+k*4` curve `"base;step"` (single int `x` => `(x, x)`).
  - `idx 20`: description; `idx 28`: `"min_lv;max_lv"` (defaults `min_lv = 1`); `idx 29`: `is_fixed` (`0` = random roll, `1` = deterministic).
  - Value formula: `curve(lv) = if lv < min_lv { 0 } else { base + (lv - min_lv) * step }`; `hi = curve(magic_level)`; `lo = if magic_level <= 1 { hi / 2 } else { curve(magic_level - 1) }`. If `is_fixed != 0`, `value = (hi / 10).max(1)`; if `is_fixed == 0`, seed `g_RandomSeed(magic_value_seed)`, `r = g_Random(hi - lo)`, `value = ((lo + r) / 10 + 1).max(1)`. Missing `magic_id` is skipped.
- **`weapon.txt` base damage (`z_unpacked.exe` `0x004c6f94..0x004c7059`, `update_c.pak` / `settings.pak`):**
  - `idx 9` (`Sát thương ngoại công`) = outer `"min;max"`, `idx 10` (`Sát thương Nội công `) = inner `"min;max"` (e.g., `(0, 0, 1)` => outer `(10, 20)`, inner `(9, 17)`). No other `genre == 0` equippable table carries base weapon damage.

## Addendum (2026-11-28) — 54-Column `update_c.pak` `item_attribute.txt` Layout, Level Clamping, and Single-Side Weapon Damage

- **54-column `update_c.pak` `item_attribute.txt` layout (`597,265` B, `3,740` rows, `54` cols vs. `settings.pak` `30` cols):**
  - `col[0]`: `ID`; `col[1..=7]`: durations (`Thời gian hiệu quả cấp 1..7`).
  - `col[8..=43]`: 9 sub-effect groups (`4` columns each: probability, trigger, attribute key, `"base;step"` curve), expanding the `30`-column layout (`3` groups in `col[8..=19]`).
  - `col[44]` (`Miêu tả`): description; `col[45..=51]` (`Tỷ lệ 1..7`): spawn weights; **`col[52]` (`col_count - 2`, `Phạm vi đẳng cấp`)**: `"min_lv;max_lv"` (single int `x` => `(x, x)`); **`col[53]` (`col_count - 1`)**: `is_fixed` (`0` = random, `1` = fixed).
  - Empirical example row `ID=4`: `col[9] = "0"`, `col[10] = "state_defend_neili_suck"`, `col[11] = "1000;0"`, `col[52] = "7"`, `col[53] = "1"` => at `magic_level = 7`, `value = 100`.
- **Level clamping & bounds (`z_unpacked.exe` `0x0052c156..0x0052c1e2`, `0x0052cd6b..0x0052cd8d`):**
  - During table load, `min_lv` defaults to `1` if outside `1..=7`, and `max_lv` is clamped to `7..=100` (empty/missing cell yields `min_lv = 1, max_lv = 7`).
  - During affix evaluation, `magic_level < 1 || magic_level > max_lv` returns `0` (skips the affix).
- **Single-side `weapon.txt` damage (`z_unpacked.exe` `0x004c702c`, `0x004064c0`, `0x00564070`):**
  - Weapons with only one damage column populated (e.g., `(0, 5, 27)` `"Hiệp Thiếu côn"` in `update_c.pak` `weapon.txt` with `col[9] = "10;20"` and empty `col[10]`) parse the missing side as `(0, 0)`, which remains `(0, 0)` across enhancement.

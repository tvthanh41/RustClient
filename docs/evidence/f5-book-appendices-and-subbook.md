# Evidence: F5 Book Appendices (`AddendaAttribute.txt` / `jue.txt`), `book_level_up.txt`, and `KUiBook` / `KUiSubBook`

- **Binary:** `z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **PAK Corpus:** `D:\Games\Volam\Client-2021-Offline-Original\data\{ui,shiina,update_c,settings_c,settings}.pak`
- **Date:** 2026-12-11
- **Confidence:** `observed` (`objdump -d -M intel` disassembly + PAK TSV/INI corpus scan); `derived` for Rust defect mapping
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  objdump -d -M intel --start-address=0x004e6980 --stop-address=0x004e6e44 $exe
  objdump -d -M intel --start-address=0x004e7157 --stop-address=0x004e7840 $exe
  objdump -d -M intel --start-address=0x00571620 --stop-address=0x005728f0 $exe
  objdump -d -M intel --start-address=0x005cfa40 --stop-address=0x005d0250 $exe
  objdump -d -M intel --start-address=0x004c76c0 --stop-address=0x004c78c0 $exe
  objdump -d -M intel --start-address=0x0060fef0 --stop-address=0x00610760 $exe
  objdump -d -M intel --start-address=0x0041f3de --stop-address=0x0041f5c0 $exe
  objdump -d -M intel --start-address=0x007846c0 --stop-address=0x007865c0 $exe
  ```
- **Used by:** [TASK-22-59A](../tasks/FEAT-22/Task-22-59A.md), [TASK-22-59B](../tasks/FEAT-22/Task-22-59B.md)

---

## 1. `S2C 0x31` Book Wire Layout & `KBookManager::UpdateBookItem` (`0x00571620`)

Both the update path (`0x004e6981..0x004e6e43`, table `0x004e7814` + index map `0x004e7820`) and create path (`0x004e6e44..0x004e780b`, table `0x004e782c` + map `0x004e7838`) compute `(genre << 16) + detail - 0x6b` (`<= 0x0a`). Both Main Book (`genre=0, detail=0x6b`, equip slot `11`) and Sub-Book (`genre=0, detail=0x70`, equip slot `9`) map to **case `0`** (`0x004e6bd5` update / `0x004e7157` create).

`GameSession::handle_item_sync` (`crates/jx2-app/src/game_session.rs`) copies `frame[0x0d..0x5e]` verbatim into `RawItemDetails.fields[0x00..0x51]` (`fields_off = wire_off - 0x0d`):

| `S2C 0x31` Wire | `S2cItemSync` Field | `RawItemDetails.fields` | `KItem` Offset | Book Meaning (`0/0x6b`, `0/0x70`) | Evidence VA |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `+0x0d..+0x11` | `level: u32` | `fields[0x00..0x04]` | `[+0x4c] u32` | Current book practice (`tu luyện`) | `0x4e6987` |
| `+0x11` | `series: u8` | `fields[0x04]` | `[+0x50] u16` (`& 0x7f`) | Current book level (`0..=100`) | `0x4e69ba` |
| `+0x16..+0x19` | `magic_level[0..2]` | `fields[0x09..0x0d]` | `[+0x568..+0x56b] u8[4]` | Type `1..=4` affinity % (`0x5725c1`) | `0x4e6bf9`, `0x571a3d` |
| `+0x1a` | `magic_level[2]` lo8 | `fields[0x0d]` | `[+0x56c] u8` | Book appendix/page count (`> 0` tooltip gate) | `0x4e6bf9`, `0x571a22` |
| `+0x1b` | `magic_level[2]` hi8 | `fields[0x0e]` | `[+0x56d] u8` | Book skill level | `0x4e6bf9`, `0x5718bc` |
| `+0x1c..+0x22` | `magic_value[0..3]` | `fields[0x0f..0x15]` | `[+0x56e..+0x574]` | Affinity growth rates | `0x4e6c12` |
| **`+0x27..+0x29`** | `max_durability: u16` | **`fields[0x1a..0x1c]`** | **`[+0x66] i16`** | **Socketed Yếu Quyết slot 0 `particular`** `(2,6,p0)` | `0x4e6c27`, `0x571692` |
| **`+0x29..+0x2b`** | `cur_durability: u16` | **`fields[0x1c..0x1e]`** | **`[+0x72] i16`** | **Socketed Yếu Quyết slot 1 `particular`** `(2,6,p1)` | `0x4e6c35`, `0x5716ff` |
| **`+0x2b..+0x2d`** | `stack_count: u16` | **`fields[0x1e..0x20]`** | **`[+0x74] i16`** | **Socketed Yếu Quyết slot 2 `particular`** `(2,6,p2)` | `0x4e6c43`, `0x57176e` |
| **`+0x2d..+0x2f`** | `max_stack_count: u16` | **`fields[0x20..0x22]`** | **`[+0x76] i16`** | **Socketed Yếu Quyết slot 3 `particular`** `(2,6,p3)` | `0x4e6c51`, `0x5717dd` |

- **Derived fields (`0x00571620`, called from `0x4b3360 -> 0x4b341b` on `S2C 0x31` update `0x4e6dd8`, create `0x4e75f8`, and `S2C 0x43` `0x4e2373`):**
  - Resets `[item+0x4c0] = 0` and slot AddendaIDs (`+0x5c`, `+0x60`, `+0x64`, `+0x70`).
  - For slots `0..=3` (`+0x66/+0x72/+0x74/+0x76`), if `particular > 0`, resolves `(2, 6, particular)` via `0x004c7f80`, stores template `AddendaId` (`+0x394`), and sets `[item+0x4c0] = slot + 1`.
  - `KCoreShell` `cmd=0x1b` (`0x0041f42b..0x0041f4b6`) loops `slot = 0..6` (calling `0x572470` which switches `0..3` only) and **stops on the first empty slot**.
- **Book Skill ID `[item+0x58]` (`0x004cffcf`):** populated from `book.txt` `col[7]` (`miji_skill_id`).
- **Notifications:** `S2C 0x31` emits `CoreDataChanged(0x53, 0xb|0x9, 0)` (no dedicated appendix-socket opcode); `S2C 0x43` (`0x004e22b0`) updates `KItem+0x568..+0x573` (`fields[0x09..0x15]`) and re-runs `0x4b3360`.

---

## 2. TSV Schemas & Description Formatter (`0x00572470`, `0x0060fef0..0x0061075f`)

1. **`\settings\item\AddendaAttribute.txt`** (`0x3e7137d4`, `0x005cfa40` into `[core+0x3ef9e8]`, struct `0x380` B, lookup `0x005d0200`; `415` rows in `shiina.pak` & `update_c.pak`):
   - `ID` (`+0x00`), `Type` (`+0x04`, all `1..=4`: `1`: 113, `2`: 63, `3`: 135, `4`: 104).
   - For `k = 1..=10` (`idx = k - 1`): `Value{k}` (`+0xd0`), `Value{k}Fixup` (`+0xf8`, default `0`), `Rate{k}` (`+0x120`, default `100` at `0x5cfe56`), `Rate{k}Fixup` (`+0x148`, default `0`), `Time{k}` (`+0x170`), `Time{k}Fixup` (`+0x198`, default `0`).
   - `Icon` (`+0x210`, `0x50` B) & `Name` (`+0x360`, `0x20` B) are populated from `jue.txt` (`0x004c785f..0x004c78bd`); `Disc` (`+0x260`, `0x100` B) holds the TCVN3 rich-text template.
2. **`\settings\item\jue.txt`** (`415` rows, `genre=2, detail=6`): `col[0]` Name, `col[3]` Particular (`1..=415`), `col[7]` `AddendaId`, `col[18]` Icon `.spr` (`0x00572620` copies `+0x210` for `Type ∈ 1..=4`).
3. **`\settings\item\book_level_up.txt`** (`0x00571410`, lookup `0x00572150(particular, next_level)`): row 1 cols `2..` = book `particular`; rows `2..=99` = required practice (`next_level <= 0 -> i32::MAX`, `>= 100 -> 0`). `cmd=0x1d` (`0x0041f4fa`) queries `book_level + 1` when `book_level < 100`.
4. **`\settings\item\book.txt`** (`201` Main Books, `27` Sub-Books): `col[7]` = `miji_skill_id`; `col[29]` (`Bối cảnh`, `0x004c76c2..0x004c7746`) = Sub-Book article text (`21 / 27` Sub-Books non-empty), queried by `cmd=0x1f` (`0x0041f5bb`).
5. **Formatter (`0x00572470 -> 0x0060fef0 -> 0x0060ffb0 -> 0x00610160 -> 0x006103c0`):**
   - Effective percentage: **`pct = (u8 [item + 0x567 + entry.Type] as i32) + bonus_0x18a`** (`state_add_book_attribute_value`, `0x00421fc0`).
   - Evaluates `[=lhs (op rhs)?]` (`+`, `-`, `*`, `/`; signed `idiv`, returns `0` if divisor `<= 0`) formatted `%d`.
   - Each operand: literal integer if `atoi != 0`; else `Value|Time|Rate` + digit `'1'..'9'` (`idx = digit - '1'`), optional trailing `<` (`(val >> 16) & 0xffff`) or `>` (`val & 0xffff`) applied **before** Fixup (`0x610563..0x61058b`).
   - Fixup mode (`TimeFixup`/`RateFixup` collapse nonzero to `1`; `ValueFixup` switches `0..=4` at `0x61074c`):
     - `0`: `(val * pct) / 100` (signed)
     - `1`: `val` (unscaled)
     - `2`: `(val & 0xffff0000) + (((val & 0xffff) * pct) / 100)`
     - `3`: `((((val as u32) & 0xffff0000).wrapping_mul(pct as u32)) / 100) as i32 + (val & 0xffff)`
     - `4`: scale both hi16 (unsigned) and lo16 (signed) and add.
   - **415-row corpus census:** Only 20 distinct `[=...]` tokens, `0` `&ss_` occurrences: `[=Value1]`, `[=Rate1]`, `[=Value1/18]`, `[=Value2]`, `[=Value3]`, `[=Value5]`, `[=Time1/18]`, `[=Value4]`, `[=Value2/18]`, `[=Value1>]`, `[=Value1-196608]`, `[=Rate2]`, `[=Rate3]`, `[=Time1]`, `[=Value2-589824]`, `[=Value3/18]`, `[=Value1-8912896]`, `[=Value3*4]`, `[=Value1-2621440]`, `[=Value6]`.

---

## 3. `KUiBook` & `KUiSubBook` Layout (`0xe6150d9f`, `0x007846c0..0x007865b9`)

Frame `\ui\第三版\秘笈.ini` (`0xe6150d9f`, `ui.pak`, `3,526` B, relative to `[Main]` `Left=6, Top=49, Width=220, Height=333`):
- `ObjSecret` `(53,24,120×120)`, `TxtSecretName` `(61,7,100×14)`.
- `ImgKeyBack_0..2` `(3, 152/194/236, 196×41)` (`Image=\UImage\第三版\j技能\m秘笈\y要诀框.spr`, always visible in appendix mode), `ImgKey_0..2` `(5, 154/196/239, 36×36)` (yếu quyết `.spr`), `TxtDescrib_0..2` `(45, 154/196/238, 150×40, MultiLine=1)` (formatted description; hovering shows full text in `KMouseOver` at `0x00784b10`).
- `BtnUp` `(204,153,15×15)`, `BtnDown` `(204,263,15×15)`, `Scroll` `(204,170,15×90)`: range `0..=max(0, appendix_count - 3)` (`0x00785390`) for scrolling 4 socketed yếu quyết.
- `TxtProgress` `(5,283)` (`$PrefixText=Mức luyện`, `"%d/%d"` `cur_practice / next_level_practice`), `Progress` `(6,301,162×9)` (`cur_practice / next_level_practice`), `TxtPractice` `(5,315)` (`$PrefixText=Độ luyện`), `BtnAddPoint` `(100,312,67×19)`.
- `ObjSkill` `(177,289,38×38)`: `cmd=0x1e` (`0x0041f55f` -> `0x004220a0`) displays equipped book's skill icon + effective level; left-click opens `KUiSelectSkillLevel` (`0xbf2403f6`) when active & learned (`0x0078560e`).
- `ListArticle` `(5,154,196×123)`: Sub-Book (`KUiSubBook` `0x007859f0`, Tab 3) only — when `book.txt` `col[29]` is non-empty, hides `ImgKeyBack_0..2`/`ImgKey_0..2`/`TxtDescrib_0..2` and displays `'$'`-delimited article lines scrolled by `BtnUp`/`BtnDown`/`Scroll`; when `col[29]` is empty, displays appendices identically to Tab 2. `MoreInfo` is a data section for Ginseng prompts (`0x7863a9`), NOT a toggle widget.

---

## 4. Rust Defect Inventory & Unknowns

- **D1 (`crates/jx2-item/src/catalog.rs`):** `ItemTemplate` ignores `jue.txt` `col[7]` (`addenda_id`) and `book.txt` `col[29]` (`sub_book_article`).
- **D2 (`crates/jx2-item/src/`):** No `AddendaAttribute.txt` or `book_level_up.txt` loader, no `BookItemDetails` extractor, and no `[=...]` appendix description formatter (`0x0060fef0`/`0x006103c0`).
- **D3 (`crates/jx2-app/src/game_session.rs`):** `BookAppendixCatalog` is not loaded/exposed, and `ServerPacket::IdentifyItemSync` (`S2C 0x43`) is a no-op instead of updating `RawItemDetails.fields[0x09..0x15]`.
- **D4 (`crates/jx2-screens/src/host/skill_screen.rs` `draw_legacy_f5_book_tab`):** Never draws `ImgKey_0..2`, `TxtDescrib_0..2`, `ObjSkill`, or `ListArticle`; never wires `BtnUp`/`BtnDown`/`Scroll` or `TxtDescrib` hover tooltips; renders `book_level / 100` in `TxtProgress`/`Progress` instead of `cur_practice / next_level_practice`.
- **`U-BK-1`:** Source of player bonus `0x18a` (`state_add_book_attribute_value`) in `GameSession` / `WorldState` (defaults safely to `0` when absent; owned by future status/equip attribute pass).
- **`U-BK-2`:** Sync tag for player unspent practice points (`GetGameData(0)+0xb0` for `TxtPractice`; keep existing book-practice fallback until mapped).

## Addendum (2026-12-16) — `U-BK-1` Closed (`S2C 0x34` Tag `0x70` -> `attr 0x18a`)

See [`docs/evidence/server-driven-ui-and-s2c-multiplexers.md`](server-driven-ui-and-s2c-multiplexers.md) §5 for full `S2C 0x34` tag resolution.

1. **`U-BK-1` resolved (`observed`):** `S2C 0x34` tag `0x70` (`z_unpacked.exe` `0x0050a1be`) writes `attr 0x18a` on the player and fires `CDC(0x53, 0xb/0x9, 0)`. `0x00421fc0` (`state_add_book_attribute_value`) is `GetAttr(int)`. `crates/jx2-world/src/sync.rs:875` already populates `entity_attr(_, 0x18a)`.
2. **Wiring contract (`TASK-05-15`):** `crates/jx2-app/src/game_session.rs:1145` replaces `const BONUS_0X18A: i32 = 0` with `self.world.entity_attr(local_npc, 0x18a).unwrap_or(0)`, and updates the `U-BK-1` comment at `crates/jx2-ui/src/item_screen.rs:3025`.

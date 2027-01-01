# Evidence: `KUiStrengthRank` & `KUiJbz` Legacy PAK Screens

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (image base `0x400000`)
- **PAKs:** `D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak` (7,174,838 B, magic `EOPI`, 491 entries), `update_c.pak` (1,448,394,196 B, 17,182 entries)
- **Date:** 2027-01-01
- **Confidence:** observed for PAK hashes, sizes, INI section census, RTTI / vtable / ctor / open / close VAs. Derived for routing. Unknown for C2S / S2C opcodes and the Jbz open body.
- **Reproduce:** PAK hash via `jx2_vfs::hash_bytes`; index walk for `EOPI` entries; NRV2B decode per `crates/jx2-vfs/src/decompress.rs` (flag `0x2000_0000`), verified by matching uncompressed size. Disassembly: `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=<va> --stop-address=<va> <z_unpacked.exe>`.
- **Used by:** [R-21](../tasks/RESEARCH/R-21.md), [R-21B](../tasks/RESEARCH/R-21B.md)

## 1. `KUiStrengthRank` (claim 1 — partially confirmed)

### 1.1 PAK entries

| Hash | Location | Size | Sections / widgets |
| :--- | :--- | :--- | :--- |
| `0xEEE4EEC9` | `ui.pak` offset `0x7A051` | 3,758 B (decoded) | 19 sections including `[Main]`, `[ImgBack]`, `[IndexList]`, `[BtnClose]`, `[IndexScroll]`, `[MessageTip]`, `[MessageList]`, `[BtnHelp]`, `[WndTitle]`, `[OrderTxt]`, `[NameTxt]`, `[SchoolTxt]`, `[LevelTxt]`, `[TxtStrenthName]`. Widgets: `WndImage` ×2, `WndText` ×1. |
| `0xC815A842` | `update_c.pak` offset `0x46266` | 1,511 B (decoded) | 4 sections: `[Main]`, `[Index]`, `[NpcMode]`, `[NpcIndex]`. Not present in `ui.pak`. |

### 1.2 Class and entry points

| Item | VA |
| :--- | :--- |
| RTTI `.?AVKUiStrengthRank@@` | TD `0x008FE094` |
| vtable | `0x00895014` (COL `0x008AAE94`) |
| Constructor (fn `0x6F24C0`) writes vtable | `0x6F24FA`, `0x6F26A8` |
| Slot 0 (deleting dtor) | `0x006F2830` → `0x006F2680` |
| Singleton global | `0x00BC5F40` |
| Open | `0x006F30A0` (alloc `0x29C0`, ctor `0x6F24C0`, stores global) — **confirmed** |
| Close | `0x006F2120` (reads global, calls `0x6F1D00` / `0x6F0EC0` / `0x63B4E0`, zeroes global) — **confirmed** |

### 1.3 Rust seams

- `crates/jx2-screens/src/host/role_status_hud.rs:88, 219, 239, 271` — `BtnRank` label and logic.
- `crates/jx2-screens/src/script_bridge.rs:294` — `("rank", OpenTarget::Arena)`: `Open([[rank]])` routes to Arena, not `StrengthRank`.
- `crates/jx2-screens/src/host/arena.rs:29` — `LEGACY_XVX_RANK_HASH = 0x23EA_02BA`; used at `arena.rs:182, 269, 376`.
- `crates/jx2-screens/tests/role_status_parity_tests.rs:47, 825-826`.

### 1.4 Correction (refuted sub-part)

`0x23EA02BA` is **not** `KUiStrengthRank`. It is `\ui\第三版\XvX-各种排名.ini` (`ui.pak`, 8,912 B, 55 sections: `RankList`, `RankScroll`, `txtSeason*`, `txtWeekBiWu*`, `BtnLastSeasonAward`). The earlier plan to migrate `BtnRank` from `0x23EA02BA` to `StrengthRank` conflated two screens. Which screen `BtnRank` should open is a separate decision (see U-SCR-1a).

### 1.5 Unknowns

- **U-SCR-1a (OPEN):** Does `BtnRank` open XvX (`0x23EA02BA`, via Arena) or `StrengthRank`? Hypothesis: XvX via `script_bridge.rs:294`. Plan: trace the `rank` Open path and compare with Arena's XvX path.
- **U-SCR-1b (OPEN):** `StrengthRank` C2S / S2C opcodes. `crates/jx2-protocol/src/opcode.rs:217` `GestConventionRankOp = 0x5C` is a different packet; no link to `StrengthRank` found. Plan: xref callers of `0x6F30A0`; trace handlers writing global `0x00BC5F40`.

## 2. `KUiJbz` (claim 2 — structure confirmed, routing partial)

### 2.1 PAK entry

- Hash `0xA6B25939` — `ui.pak` offset `0x4D69D` — 3,960 B (decoded).
- 19 sections: `[Main]`, `[imgBg]`, `[imgBox]`, `[imgAward]`, `[txtTitle]`, `[btnClose]`, `[txtTitleInMidPage]`, `[txtMidInfoShow]`, `[btnStartFree]`, `[btnStartIB]`, `[btnStartIB10]`, `[imgLeft/Right/Top/DownLine]`, `[txtTip1]`, `[txtTip4]`, `[HowToPlay]`, `[LightInfo]`.
- Widget types: `WndImage` ×7, `WndWindow` ×1, `WndText` ×4, `WndButton` ×1, `WndLabeledBtn` ×3.

### 2.2 Class and entry points

| Item | VA |
| :--- | :--- |
| RTTI `.?AVKUiJbz@@` | TD `0x008FD538` |
| Primary vtable | `0x00890A90` (COL `0x008A9548`) — **confirmed** |
| Secondary-base vtable | `0x00890A44` (COL `0x008A959C`) |
| Constructor `0x6A0EF0` writes both | `0x6A0F0F`, `0x6A0F15`; second ctor writes `0x6A100F`, `0x6A1015` |
| Open chain | `0x64BE9A` → `0x649890` → `0x6A0FB0` (prologues seen; bodies not decoded) |
| Candidate WndProc slots of `0x00890A90` | `0x6A1110`, `0x6A0BF0`, `0x6A0C30`, `0x6A03E0` (not decoded) |

### 2.3 Rust seams

- `crates/jx2-screens/src/script_bridge.rs:339` — `("jbzbox", OpenTarget::Storage)`: **misrouted** (confirmed).
- `crates/jx2-screens/tests/parity_hooks_tests.rs:622` — `("JbzBox", OpenTarget::Storage)`: asserts the misroute (confirmed).
- `crates/jx2-screens/tests/r12b_tong_screens_tests.rs:44-45` — asserts `KUiJbz` is not a Tong subscreen.

### 2.4 Unknowns

- **U-SCR-2a (OPEN):** Does `Open("JbzBox")` (opcode `0x3F`) reach `KUiJbz` via `0x6A0FB0`? Plan: decode `0x6A0FB0` and `0x649890`.
- **U-SCR-2b (OPEN):** C2S / S2C opcodes for `btnStartFree` / `btnStartIB` / `btnStartIB10` and reward-slot bindings. Plan: decode the WndProc slots above and look for opcode pushes.

## Addendum (2027-01-01)

- None yet.

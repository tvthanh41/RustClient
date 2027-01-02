# Evidence: `KUiStrengthRank` & `KUiJbz` Legacy PAK Screens

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (image base `0x400000`)
- **PAKs:** `D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak` (7,174,838 B, magic `EOPI`, 491 entries), `update_c.pak` (1,448,394,196 B, 17,182 entries)
- **Date:** 2027-01-01
- **Confidence:** observed for PAK hashes, sizes, INI section census, RTTI / vtable / ctor / open / close VAs. Derived for routing. Unknown for C2S / S2C opcodes and the Jbz open body.
- **Reproduce:** PAK hash via `jx2_vfs::hash_bytes`; index walk for `EOPI` entries; NRV2B decode per `crates/jx2-vfs/src/decompress.rs` (flag `0x2000_0000`), verified by matching uncompressed size. Disassembly: `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=<va> --stop-address=<va> <z_unpacked.exe>`.
- **Used by:** [R-21](../tasks/RESEARCH/R-21.md), [R-21B](../tasks/RESEARCH/R-21B.md), [TASK-05-24](../tasks/FEAT-05/Task-05-24.md), [TASK-18-13](../tasks/FEAT-18/Task-18-13.md), [TASK-15-55](../tasks/FEAT-15/Task-15-55.md), [TASK-15-56](../tasks/FEAT-15/Task-15-56.md)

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

## Addendum (2027-01-02 — R-21B)

All four unknowns (`U-SCR-1a`, `U-SCR-1b`, `U-SCR-2a`, `U-SCR-2b`) are **RESOLVED** against `z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) at workspace `HEAD e42c8f5b`. **Confidence:** `observed` (direct disassembly of `KUiRoleStatus`, `KUiStrengthRank`, `KUiJbz`, `KCoreShell`, `CoreDataChanged`, and `KProtocolProcess`).

### 1. `U-SCR-1a` RESOLVED (`BtnRank` -> `KUiStrengthRank`, Claim 1 Refuted)

- `KUiRoleStatus::LoadScheme` (`0x0067F0C9`) initializes `"BtnRank"` (`0x0088F2A4`) at `this + 0x9F4`.
- `KUiRoleStatus::WndProc` (`0x0067FB9E..0x0067FBCC`) compares the clicked widget against `this + 0x9F4` and toggles **`KUiStrengthRank`** directly: `0x006F0EA0` (`GetIfVisible`) -> `0x006F2120(0)` (`CloseWindow`) or `0x006F30A0(-1)` (`OpenWindow`). `0x0067FBC2` is the sole caller of `0x006F30A0` in the binary.
- `KUiRoleStatus` never opens XvX (`0x23EA02BA`, `\ui\第三版\XvX-各种排名.ini`). Instead, `Open("XvxRank")` (`0x008FBBA0[0x37]`, `0x0064BD3F -> 0x00709520`, bound to `Ctrl+K` in `autoexec.lua`) opens `KUiXvXFrame` (`0xBD5CE0`), while `"rank"` does not appear in the legacy `Open()` table `0x008FBBA0`.
- **Rust seam defect:** `crates/jx2-screens/src/host/role_status_hud.rs:16,224` (`SCRIPT_ROLE_STATUS_RANK = "Open([[rank]])"`), `script_bridge.rs:294` (`("rank", OpenTarget::Arena)`), and `tests/role_status_parity_tests.rs:748,822-826` misroute `BtnRank` to Arena/XvX instead of `KUiStrengthRank`.

### 2. `U-SCR-1b` RESOLVED (`KUiStrengthRank` Wire Protocol & INIs)

- **INIs:** `KUiStrengthRank::LoadScheme` (`0x006F28A4`) loads `\ui\第三版\排名.ini` (`0xEEE4EEC9`), and `0x006F1FA0` (`0x006F1FCC`) loads `\ui\排名ID.ini` (`0xC815A842`, `[Main] ListCount`, `[NpcMode] ListCount / SpecailItem`, `%d_Unit`, `%d_ShowValue`).
- **C2S (`C2S 0x47 SyncCompList`, `Fixed(6)`):**
  - `KUiStrengthRank::0x006F0F10` enforces a `10,000 ms` (`0x2710`) per-rank throttle and calls `KCoreShell::OperationRequest(0x6F, rank_id, 0)` (`0x0041A26E`), which checks `0 <= rank_id < 0x1D` (`29`) and calls `0x00422130 -> 0x005591B0`.
  - `0x005591B0` gates on `BYTE PTR ds:0x9BE5FA != 0` (`S2C 0x23` `feature_flags` bit `0x02`) and sends **6 bytes**: `[0x47, rank_id: u8, cached_version: u32 LE]` (read from `[this + rank_id * 0x180]`, already typed as `C2sSyncCompList` in `crates/jx2-protocol/src/c2s_remaining.rs:78`).
- **S2C:**
  - **`S2C 0x61`** (`KProtocolProcess[0x61]` `0x004EB8B0`, `VariableU32AtOffset1`, currently `Unverified0x61` -> `StrengthRankSync`): header `[0x61, w_len: u32 LE, version: u32 LE, rank_id: u8]` (`10` B). When `version == 0`, client skips updating cache and notifies UI with cached data (`10` B frame); when `version != 0`, `w_len + 1 == 0x186` (`390` B = `10` header + `0x17C` = `10 × 38` B records). Calls `0x004EEAC0 -> 0x00559230 -> 0x00559290 -> CoreDataChanged(0x33, data_ptr, rank_id)` (`0x00633A73 -> KUiStrengthRank::0x006F1F20 -> 0x006F15F0`). Each `38` B (`0x26`) entry: `name: [u8; 32]` (`+0x00..+0x20`), `school: u8` (`+0x20`), `trend: u8` (`+0x21`), `value: u32 LE` (`+0x22..+0x26`).
  - **`S2C 0x32` sub `0x24`** (`0x004E7850` jt `0x004E9624 -> 0x004E8545 -> CoreDataChanged(0x72, 0, 0)` -> `0x006347AD -> KUiStrengthRank::0x006F2FC0`): opens `KUiStrengthRank` in `NpcMode` (`ds:0xBC5F50 = 1`).

### 3. `U-SCR-2a` & `U-SCR-2b` RESOLVED (`KUiJbz` Open Path & Wire Protocol)

- **Open path (`U-SCR-2a`):** `Open("JbzBox")` (`0x008FBBA0[0x3F]`, `0x0064BE9A`) checks `0x006238A0` (`GetIfVisible`) -> closes via `0x006471F0(1)` or opens via `0x00649890`, which allocates `0xAF70`, calls ctor `0x006A0FB0` (vtables `0x00890A90` + `0x00890A44`), stores singleton at `0x00B8F414`, and runs `0x00649400 -> 0x006482F0` (`0x0064834B`) loading `\ui\第三版\jbz.ini` (`0xA6B25939`). (Note: `0x00623870` / `0x006A1130` / `S2C 0xA0` belong to sibling `KUiLuckyBox` `0x3B`, not `KUiJbz`.)
- **C2S (`U-SCR-2b`):**
  - Open init (`0x006A0C30`): calls `GetGameData(0x8B, 0, 0)` (`0x00413A2C -> 0x0051B780`) sending **`C2S 0x26` sub `0x62` param `0`** (query 28-slot reward pool) and `OperationRequest(0x96, 0x32, 0)` (`0x0041BA11`) sending **`C2S 0x26` sub `0x33` param `0x32` (`50`)**.
  - Button clicks (`0x006A0BF0` WndProc -> `0x006A0A30`, mapped in `0x006A0C48..0x006A0CB4`):
    - `btnStartFree` (`+0xAF14`, `0x006A0A8A`): `OperationRequest(0xCA, 1, 1)` (`0x0041C877`) -> **`C2S 0x26` sub `0x63` param `0x0001_0001`** (`(count << 16) | mode`).
    - `btnStartIB` (`+0xAF18`, `0x006A0AF6`): `OperationRequest(0xCA, 2, 1)` -> **`C2S 0x26` sub `0x63` param `0x0001_0002`**.
    - `btnStartIB10` (`+0xAF1C`, `0x006A0B92`): `OperationRequest(0xCA, 2, 10)` -> **`C2S 0x26` sub `0x63` param `0x000A_0002`**.
    - `btnClose` (`+0xAF20`, `0x006A0BC2`): `OperationRequest(0x96, 0x32, 0)` -> **`C2S 0x26` sub `0x33` param `0x32`**, then `0x006471F0(1)`.
  - Local task queries (`vtbl+0x2C(0x12, task_id, 0)`): task `0x13AC` (`5036`, `txtTip1` at `0x006A04FC`) and task `0x13AB` (`5035`, winning slot `1..=28` polled in `Breathe` `0x0069FF15`).
- **S2C (`U-SCR-2b`):**
  - **`S2C 0xA1`** (`KProtocolProcess[0xA1]` `0x004EE290 -> 0x0051B7F0 -> CoreDataChanged(0xBB, buf, 0)` -> `0x00635A06 -> KUiJbz::0x0069FCD0`, `Fixed(449)`, currently `ActiveS2c0xa1` -> `JbzRewardListSync`): `[0xA1, slots: 28 × 16 B]` (`0x1C0 = 448` B). Each `16` B slot: `genre: u32 LE` (`+0x00`), `detail: u8` (`+0x04`, 3 pad bytes), `particular: u16 LE` (`+0x08`, 2 pad bytes), `count: u32 LE` (`+0x0C`). `0x0069FCD0` resolves each item locally via `OperationRequest(0xA4, (genre<<24)|(detail<<16)|particular, 0)` (`0x0041BDC5`) into the `28` `imgBox`/`imgAward` widgets and re-enables all 3 start buttons.
  - **`S2C 0x32` sub `0x4D`** (`0x004E96C8 -> 0x004E9438 -> CoreDataChanged(0xBC, mode, remaining)` -> `0x00635A61 -> KUiJbz::0x006A01B0`): `mode: u16 LE` (`+0x02`, `1` or `2`), `remaining_count: u16 LE` (`+0x04`, `> 0` starts spin animation; `<= 0` re-enables buttons).

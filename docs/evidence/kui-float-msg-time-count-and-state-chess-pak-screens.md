# Evidence: `KUiFloatMsgWnd`, `KUiInformationTimeCount` & `KUiStateChess` Legacy PAK Screens

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (image base `0x400000`)
- **PAKs:** `ui.pak`, `update_c.pak`, `shiina.pak` under `D:\Games\Volam\Client-2021-Offline-Original\data\`
- **Date:** 2027-01-01
- **Confidence:** observed for PAK hashes, sizes, INI census, RTTI / vtable / ctor write sites. Derived for the `KUiInformationTimeCount` INI choice (unresolved). Unknown for triggers and `KWndChessBoard` protocol.
- **Reproduce:** PAK hash via `jx2_vfs::hash_bytes`; `EOPI` index walk; NRV2B decode per `crates/jx2-vfs/src/decompress.rs`. Disassembly: `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=<va> --stop-address=<va> <z_unpacked.exe>`.
- **Used by:** [R-21](../tasks/RESEARCH/R-21.md), [R-21B](../tasks/RESEARCH/R-21B.md), [TASK-05-24](../tasks/FEAT-05/Task-05-24.md), [TASK-18-13](../tasks/FEAT-18/Task-18-13.md), [TASK-15-57](../tasks/FEAT-15/Task-15-57.md), [TASK-15-58](../tasks/FEAT-15/Task-15-58.md)

## 1. `KUiFloatMsgWnd` (claim 3 — partially confirmed)

- INI hash `0xC754FAE4` — `ui.pak` 354 B (decoded) — sections `[Main]`, `[TxtMsg]`. **Confirmed.**
- RTTI TD `0x008FC558`; vtable `0x0088C24C` (COL `0x008A7A48`); ctor write `0x65109B`; one ctor reference found.
- Triggers (S2C / CDC): not resolved. Collision check against `crates/jx2-screens/src/host/alerts.rs:720-772` and `npc_dialog_panel.rs`: not performed.

## 2. `KUiInformationTimeCount` (claim 3 — partially confirmed)

| Hash | Location | Size | Sections |
| :--- | :--- | :--- | :--- |
| `0x9BFD2164` | `update_c.pak` 1,629 B (shadows); `shiina.pak` 1,604 B | 1,604 B (`shiina`) | `[Main]`, `[NpcPic]`, `[Info]`, `[Info_NoStroll]`, `[FirstBtn]`, `[SecondBtn]`, `[BtnClose]`, `[ImgHead]`. **Not in `ui.pak`.** |
| `0x874E3551` | `ui.pak` and `shiina.pak`, 1,371 B each (SHA-256 identical) | 1,371 B | `[main]`, `[caption]`, `[shadow]`, `[description]`, `[timeinfo]`, `[PlaneWnd]`, `[PicFrame]` |

- RTTI TD `0x008FC750`; vtable `0x0088C744` (COL `0x008A7FAC`); ctor `0x655C80` writes vtable at `0x655CAA`.
- Ambiguity: which INI the class loads is **unresolved**. `[timeinfo]` suggests `0x874E3551` is the TimeCount layout, but the ctor's path string has not been traced. Correction to the earlier "ui.pak / shiina" wording: `0x9BFD2164` is not in `ui.pak`.
- Triggers and collision check: not resolved.

## 3. `KUiStateChess` (claim 4 — confirmed for INI; protocol open)

- INI hash `0x613572F2` (`\ui\第三版\山河社稷图.ini`) — `ui.pak` 13,632 B and `update_c.pak` 13,673 B (both decoded; SHA-256 differ, sizes match the recorded values). **Confirmed.**
- Census: 38 sections, including `[ImgMain]`, `[BtnSwitch]`, `[BtnClose]`, `[ChessDaily]`, `[ImgBoardDaily]`, `[ImgPiece]`, `[BtnDice]`, `[MdlDice1/2]`, `[BgInfo]`, `[TxtRound]`, `[TxtPrize...]`, `[Settings]`, `[WndChessInfo]`, `[ImgTaskBoard]`, `[boxTaskDetail]`, `[boxTaskMain]`, `[btnTaskFinish/Close/Pass/Award]`, `[msgTable]`, `[txtChessBtn]`, `[imgPathGl]`, `[imgPathEvent]`, `[txtGoodLuck*]`, `[txtEvent*]`. Widget types: `WndImage` ×6, `WndButton` ×7, `WndText` ×12, `WndWindow` ×2.
- RTTI TD `0x008FD59C`; vtable `0x00890B8C` (COL `0x008A9660`); ctor writes at `0x6A3218`, `0x6A32CD`.
- `LoadScheme` caller at `0x6A3063` calls `0x6A2D10`; open range `0x6A2FC0..0x6A3065`.
- Correction for `0x3FE8B771`: recorded in the earlier addendum as an unrelated rich-text INI. Not re-verified in this pass.
- Protocol and `KWndChessBoard` `PaintWindow` / `WndProc` VAs: not resolved.

## 4. Unknowns

- **U-SCR-3a (OPEN):** Which INI do the `KUiFloatMsgWnd` / `KUiInformationTimeCount` constructors load (`0x9BFD2164` vs `0x874E3551`)? Plan: trace the string pointer passed to `Initialize` in ctors `0x65109B` and `0x655C80`.
- **U-SCR-3b (OPEN):** S2C / CDC triggers for both screens, and collision with `alerts.rs:720-772`. Plan: xref callers of the ctor functions; grep the opcode table.
- **U-SCR-4a (OPEN):** `KUiStateChess` protocol and `KWndChessBoard` WndProc / `PaintWindow` VAs. Plan: decode the vtable slots of `KWndChessBoard`.

## Addendum (2027-01-01)

- None yet.

## Addendum (2027-01-02 — R-21B)

All three unknowns (`U-SCR-3a`, `U-SCR-3b`, `U-SCR-4a`) are **RESOLVED** against `z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`) at workspace `HEAD e42c8f5b`. **Confidence:** `observed` (direct disassembly of `KUiFloatMsgWnd`, `KUiInformationTimeCount`, `KUiTimeGuage`, `KUiSys`, `KUiStateChess`, `KWndChessBoard`, `KWndChessInfo`, `KCoreShell`, `CoreDataChanged`, and `KProtocolProcess`).

### 1. `U-SCR-3a` RESOLVED (INI Ownership for `FloatMsgWnd`, `InformationTimeCount`, `TimeGuage`)

- **`KUiFloatMsgWnd`** (`vt 0x0088C24C`, singleton `0x00BA7068`, `OpenWindow 0x00651810 -> 0x006515A0 -> LoadScheme 0x006514D0`): loads **`\ui\第三版\漂浮消息.ini`** (`0x0088C320`, hash **`0xC754FAE4`**, `ui.pak` 354 B). `0x00650C40` reads `[Main]` `_HOffset` / `_VOffset` (default `0` / `200`) and `[TxtMsg]`.
- **`KUiInformationTimeCount`** (`vt 0x0088C744`, static global `0x00BAC5B8`, `LoadScheme 0x00655D40`): loads **`\ui\第三版\提示4.ini`** (`0x0088C664`, hash **`0x9BFD2164`**, `update_c.pak` 1,629 B shadowing `shiina.pak` 1,604 B; absent from `ui.pak`). Binds `Main`, `Info_NoStroll`, `FirstBtn` (`+0x430`), and `SecondBtn` (`+0x6A4`).
- **Disambiguation of `0x874E3551` (`\ui\第三版\时间进度提示.ini`):** `0x874E3551` is **not** loaded by `KUiInformationTimeCount`. It is loaded at `0x00656150` (`0x0088C844`, sections `main`, `caption`, `shadow`, `description`, `timeinfo`, `PlaneWnd`, `PicFrame`) by **`KUiTimeGuage`** (`TD 0x008FC7DC`, `vt 0x0088C9B4`, singleton `0x00BAC5B4`, ctor `0x00657530`).

### 2. `U-SCR-3b` RESOLVED (Triggers & Zero Collision with `alerts.rs` / `npc_dialog_panel.rs`)

- **`KUiFloatMsgWnd` trigger:** Dispatched solely at `CoreDataChanged` `GDCNI 0x28` (`0x00635DA4 -> 0x006336E0..0x00633704`) when **`nParam == 3`**, calling `KUiFloatMsgWnd::ShowMsg` (`0x006518B0`, empty string closes via `0x00650C00(1)`). Produced by `KPlayer::SystemMessage` (`0x004BFA00`, `0x004BFB09..0x004BFB2F`) whenever localized string ID is in **`1500..=1598` (`0x5DC..0x63F`)** (while `1400..=1498` sets `nParam = 2`). Fed from **`S2C 0x42`** (`SystemMessageId`, `0x004EB440`), `S2C 0x5F` (`0x004EB7E0`), and client-local message calls. **Zero collision** with `alerts.rs:720-772` (`S2C 0x8D`, `0x55`, `0x80`, `0x9D`, `0x7C`) or `npc_dialog_panel.rs`.
- **`KUiInformationTimeCount` trigger:** **Not** S2C-triggered. Invoked exclusively by `KUiSys` (System Menu Esc -> Exit Game / Return to Login, `0x0063BF92..0x0063C09C`): clicking Exit/Relogin calls `OperationRequest(0x76, 0, 0)` (`0x004199EA`), which checks local NPC flag bit `0x08` (`0x422620(8)`); if `0` (not in safe zone), it sends **`C2S 0x26` sub `0x1B` param `0`** (`0x00419A56`) and returns `1`, opening `KUiInformationTimeCount` with a `15` s timer (`0x00655860`, `Breathe 0x00655ED0` formatting `"%2d giây sau sẽ thoát..."` at `0x0094F9A8`, `"Thoát ngay"` `0x0094F7A8`, `"Trở lại"` `0x0094F8A8`). `WndProc` (`0x00655570`): `FirstBtn` (`+0x430`) -> `0x006554D0(0)` -> `OperationRequest(0x77, 0, 0)` (`0x00419A75`) sending **`C2S 0x26` sub `0x1C` param `0`** (cancel logout); `SecondBtn` (`+0x6A4`) -> `0x006554D0(1)` -> immediate exit callback (`0x0063BE40`). **Zero collision** with `KUiCountDown` (`S2C 0x7C`, `0x9D3133C1`, `npc_dialog_panel.rs`) or `alerts.rs`.

### 3. `U-SCR-4a` RESOLVED (`KUiStateChess`, `KWndChessBoard` & `KWndChessInfo` Protocol)

- **Reachability:** Opened by **`Open("chess")`** (`0x008FBBA0[0x3A]`, `0x0064BDD3 -> 0x006A3350`, currently misrouted to `OpenTarget::Battlefield` at `script_bridge.rs:289`) and by `KUiInteractiveBar` `BntStateChess` (`0x00674DE5..0x00674E02`, currently bound to unhandled `"Open([[statechess]])"` at `world_huds.rs:301`). `OpenWindow` (`0x006A3350`) gates on `GetGameData(0x7C, 2, 0x10)` (`0x00413350`), which also sends **`C2S 0x26` sub `0x65` param `0x0002_0010`**.
- **Vtable slots:**
  - `KWndChessBoard` (`TD 0x008FFC04`, `vt 0x0089CD84`): `slot 0 dtor = 0x007640F0`, `slot 1 Query = 0x00763400`, `slot 3 Init = 0x00762E60`, `slot 4 WndProc = 0x00763810`, `slot 6 PaintWindow = 0x00691370` (inherited `KWndImage::PaintWindow`), `slot 17 Breathe = 0x007633E0`, `slot 18 UpdateState = 0x00763880`, `slot 19 SetDice = 0x00763B50`, `slot 20 SetTipPrize = 0x00763430`, `slot 21 SetTipMsg = 0x00763450`.
  - `KWndChessInfo` (`TD 0x008FFBE8`, `vt 0x0089CD34`): `slot 0 dtor = 0x00763F70`, `slot 3 Init = 0x00761FD0`, `slot 4 WndProc = 0x00763730`, `slot 6 PaintWindow = 0x00691370`.
- **C2S (`KCoreShell::vtbl+0x30` `0x0040AE60`, jt `0x0040C394` -> `0x0050BD80`, `C2S 0x26` with `param = board_type`, `0` = daily):**
  - `0x54` (op `0x3B`, `0x0040C289`): board query (`KWndChessBoard::0x00763400`).
  - `0x55` (op `0x3C`, `0x0040C29E`): roll dice (`BtnDice` `+0x528` -> `0x00763470`).
  - `0x56` (op `0x3D`, `0x0040C2B3`): auxiliary op `0x3D`.
  - `0x57` (op `0x3E`, `0x0040C2C8`): piece-move animation complete (`WndProc` msg `0x598` -> `0x007634D0`).
  - `0x58` / `0x5C` / `0x5E` (ops `0x3F` / `0x43` / `0x44`, `0x0040C2DD` / `0x0040C328` / `0x0040C33A`): `KWndChessInfo` `btnTaskPass` (`+0x163C` -> `0x00762D40`) task modes `1` / `2` / `3`.
  - `0x59` / `0x5D` / `0x5F` (ops `0x40` / `0x45` / `0x46`, `0x0040C2F2` / `0x0040C34C` / `0x0040C35E`): `KWndChessInfo` `btnTaskFinish` (`+0x13C8` -> `0x00762DA0`) task modes `1` / `2` / `3`.
  - `0x5A` (op `0x41`, `0x0040C304`): `KWndChessInfo` `btnTaskAward` #1 (`+0x1A44` -> `0x00762E00`).
  - `0x5B` (op `0x42`, `0x0040C316`): `KWndChessInfo` `btnTaskAward` #2 (`+0x1CB8` -> `0x00762E20`).
  - (`btnTaskClose` `+0x1F2C` closes `KUiStateChess` via `0x006A2820(0)`.)
- **S2C:**
  - **`S2C 0x9F`** (`KProtocolProcess[0x9F]` `0x004EE1A0 -> CoreDataChanged(0xB7, board_type, &state)` -> `0x0063597D -> KUiStateChess::0x006A2760 -> KWndChessBoard::0x00763880`, `Fixed(45)`, currently `ActiveS2c0x9f` -> `StateChessBoardSync`): `[0x9F, board_type: u32 LE, fields: [u32; 10]]` (`40`-byte state copied into `[board+0x18A14..+0x18A3C]`; drives `ImgPiece` tile index, `TxtRound`, `TxtPrizeExp`, `TxtBagCout`, `TxtPrizeEx`, `TxtPrizeCountEx`, `BtnDice` enable, and `WndChessInfo`).
  - **`S2C 0x32` sub `0x49`** (`0x004E96B8 -> 0x004E935F -> CoreDataChanged(0xB5, board_type, dice)` -> `0x00635921 -> 0x006A26C0 -> 0x00763B50`): `board_type: u16 LE` (`+2`), `dice_value: u16 LE` (`+4`, `1..=6`).
  - **`S2C 0x32` sub `0x4A`** (`0x004E96BC -> 0x004E9387 -> CoreDataChanged(0xB6, board_type, prize)` -> `0x0063594F -> 0x006A26E0 -> 0x00763430`): `board_type: u16 LE` (`+2`), `prize_val: u16 LE` (`+4`, formats `[Settings] MsgPrize` into `TxtTipPrize`).
  - **`S2C 0x32` sub `0x4B`** (`0x004E96C0 -> 0x004E93AF -> CoreDataChanged(0xB8, board_type, (msg_idx<<16)|param)` -> `0x006359AB -> 0x006A2900 -> 0x00763450`): `board_type: u8` (`+2`), `msg_idx: u8` (`+3`, `< 15`), `param: u16 LE` (`+4`, formats `[Settings] Msg_%d` into `TxtTipMsg`).

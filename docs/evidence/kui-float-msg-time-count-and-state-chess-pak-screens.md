# Evidence: `KUiFloatMsgWnd`, `KUiInformationTimeCount` & `KUiStateChess` Legacy PAK Screens

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (image base `0x400000`)
- **PAKs:** `ui.pak`, `update_c.pak`, `shiina.pak` under `D:\Games\Volam\Client-2021-Offline-Original\data\`
- **Date:** 2027-01-01
- **Confidence:** observed for PAK hashes, sizes, INI census, RTTI / vtable / ctor write sites. Derived for the `KUiInformationTimeCount` INI choice (unresolved). Unknown for triggers and `KWndChessBoard` protocol.
- **Reproduce:** PAK hash via `jx2_vfs::hash_bytes`; `EOPI` index walk; NRV2B decode per `crates/jx2-vfs/src/decompress.rs`. Disassembly: `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=<va> --stop-address=<va> <z_unpacked.exe>`.
- **Used by:** [R-21](../tasks/RESEARCH/R-21.md), [R-21B](../tasks/RESEARCH/R-21B.md)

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

# Evidence: NPC Dialogue (`KUiMsgSel` / `KUiInformation2`), Talk Initiation & Common Input (`KUiGetString`)

- **Binaries & Archives:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (`file_offset = VA - 0x00400000`, REA `ev_183a939a2ba44c6ce3835c6390d20e8b4be06819d03a84766c018dd22607c886`)
  - `D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin` — `25,399,296` bytes — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224` (ELF64 `LOAD0` VMA `0x00400000`)
  - `D:\Games\Volam\Client-2021-Offline-Original\Shiina.dll` — `2,185,728` bytes — SHA-256 `4ed822383bcaf499f9daa996e7a16720d8702374e8665488179670d4e3365d92` (REA `ev_6a6b6d6b70fbf2fd5c96ae62c189e10f937cd396011c70c130c9beac0618fc8f`)
  - `D:\Games\Volam\Client-2021-Offline-Original\Engine.dll` — `227,840` bytes — SHA-256 `696d9051906fee0ca36f336be31e12902f10afcfba7cddc6a752f44e0395a3de` (REA `ev_f8336bcbe7ef65143b26dd522b44debb52c85a49dd3c4ae4f67e2add78e097d2`)
  - `D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak` — `7,174,838` bytes — SHA-256 `be00f3ec6cd1674b59cb5860e2f3169358ef3ae92d48e407a7fa7438d9f7444e` (`491` entries)
  - `D:\Games\Volam\Client-2021-Offline-Original\data\update_c.pak` — `1,448,394,196` bytes — SHA-256 `436da66229483b34ef0f70e0499a3bcc37e993883de42b56446e71f3206e25f9`
  - `D:\Games\Volam\Dev2021\GameServer2021\script\global\技能树操作.lua` (`learnskill` / `yeslearn` server script)
- **Date:** 2026-12-04
- **Confidence:** `observed` for all RTTI descriptors, vtables, VAs, S2C/C2S wire layouts, PAK hashes, INI sections, and Lua lines; `derived` for Rust `jx2-protocol` / `jx2-app` / `jx2-screens` seam mapping
- **Reproduce:** See §6 PowerShell + `objdump` + Python PAK verification commands
- **Used by:** TASK-16-01, TASK-16-01-01, TASK-16-01-02, TASK-16-01-03, TASK-16-02-01, TASK-16-03-01, TASK-16-05, TASK-16-06-02, R-13, TASK-16-09-02, TASK-15-44-02

---

## 1. NPC Talk Initiation & Range Gate (`C2S 0x23` `cmd = 4`)

1. **CoreShell Entry (`ICoreShell::ProcessPeople`, `vtable+0x30` = `0x0040ae60`):**
   - Jump table `0x0040c394` (`id - 2`) maps `id = 6` (`Talk` / interact with friendly NPC, invoked e.g. at `0x00506d55`) to **`0x0040b07a..0x0040b0c2`** (**observed**).
   - `0x0040b07a` resolves the local player's controlled `KNpc` pointer and calls **`KNpc::QueueCommand(4, target_npc_dw_id, 0, 0, 0, 0, 0, 0)`** (`0x0049ebd0`, `cmd = 4`).
2. **Client Talk Range Gate & Auto-Approach (`KNpc::ProcessTalkCommand` `0x004a2960..0x004a2a50`):**
   - `KNpc::ProcessQueuedCommand` (`0x0049f6b0`, jump table `0x0049f9a4[4 - 1] = 0x0049f7f7`) invokes **`0x004a2960`** (**observed**).
   - `0x004a2986` calls `KNpcSet::SearchID` (`0x0050ff90`) using `target_npc_dw_id` (`[npc+0x33a4]`) to resolve `target_npc_idx`, storing `target_npc_idx` at `[player_npc+0xbb8]` and `target_npc_dw_id` at `[player_npc+0xbb4]`.
   - `0x004a2a0d` calls `KNpcSet::GetDistance(player_npc_idx, target_npc_idx)` (`0x00494100..0x00494257`, computing integer-truncated Euclidean MPS distance `sqrt(dx_mps^2 + dy_mps^2)` via `sqrtf` `0x00422e20` + `_ftol2` `0x007aa370`, returning `-1` if `subworld_id` differs at `0x00494161`).
   - Requires `0 <= dist_mps < 0x400` (`1024` MPS = `32` grid cells, `0x004a2a21..0x004a2a2e`) and `KPlayer::DialogNpc` (`0x0054e2e0`) acceptance; when accepted, `0x004a086a` emits **`C2S 0x23` (`C2sNpcCommandSync`)** (`0x005078d0..0x005079fb`).
3. **`C2S 0x23` (`NpcCommandSync`) Wire Layout for `cmd = 4` (`Talk`):**
   - Client `0x0050793e..0x005079a2` (**observed**; cross-verified with `movement-c2s-s2c-sync-and-reconciliation.md` §2 and server `0x00663bd4`):
     - `+0x00`: `0x23` (`u8` opcode)
     - `+0x01..+0x05`: `w_length = 0x0000_0011` (`17`, `i32 LE`; `total_bytes = w_length + 1 = 18` bytes because `cmd != 3`)
     - `+0x05`: `0x04` (`u8` `cmd = Talk`)
     - `+0x06..+0x0a`: `target_npc_dw_id` (`u32 LE`)
     - `+0x0a..+0x0e`: `0` (`i32 LE`)
     - `+0x0e..+0x12`: `0` (`i32 LE`)
   - Server `KNpc::SendCommand` (`0x005aca52`) walks the player into melee/talk proximity if still outside server script talk radius, then invokes the NPC's bound Lua `main()` entry point.

---

## 2. Legacy Dialogue & Input UI Classes, INI Layouts & PAK Hashes

Exhaustive RTTI TypeDescriptor scan of `z_unpacked.exe` (`249` `KUi*` classes) confirms there is **no class named `KUiNpcDialog`** (**observed**). NPC dialogue and prompts are owned by three dedicated classes:

| Legacy Class | RTTI / Vtable / Singleton | INI Path & Verified PAK Hash | Observed Widget Sections & Input Bindings |
| :--- | :--- | :--- | :--- |
| **`KUiMsgSel`** (Branching `Say` Dialogue) | RTTI `0x008fe640`, COL `0x008ab7fc`, vtable `0x00896cf4`, singleton `ds:0x00bd5e4c` (`0x105c` B @ `0x0070c8ba`), `Initialize` `0x0070c7f0` (`WL_TOPMOST = 2` via `0x00638290`, non-exclusive), `LoadScheme` `0x0070c470`, `Show` `0x0070c890`, `WndProc` `0x0070c290`, `OnClickMsg` `0x0070beb0` | Format `"%s\\滚动选择界面.ini"` (`0x00896cdc`) -> **`\ui\第三版\滚动选择界面.ini`** (`hash = 0xd7a95ff2`): `ui.pak` (`off=527630, usz=1429`) **overridden by `update_c.pak` (`off=1135743600, usz=1414`)** (`[Main] Left=134 Top=341 Width=561 Height=194 Image=\UImage\第三版\npc对话框\NPC对话框_超大.spr`) | Sections: `Main` (`Left`, `Top`, `LeftLow`, `TopLow`), `Select` (`+0x1c4` / `KWndMessageListBox` `+0x288`), `InfoText_Big` (`+0x7a0`), `Spliter` (`+0xd0c`), `NpcPic` (`+0xea0`, portrait lookup via `GetGameData(0x49, 0, 0)` @ `0x0070bf70` against `0x00b8f4dc`). `WndProc` (`0x0070c290..0x0070c467`): list click `0x692` -> `OnClickMsg(idx)`; wheel `0x695`; hover auto-scroll `0x200` (`±50 px` zones); `WM_KEYDOWN` (`0x100` @ `0x0070c39e`): **`VK_UP` (`0x26`)** / **`VK_DOWN` (`0x28`)** move highlight (`0x0070bf10`), **`VK_RETURN` (`0x0d`)** submits highlighted row `[esi+0x37c]`. Digit keys `1..=9` are **not** bound in `KUiMsgSel::WndProc`. |
| **`KUiInformation` / `KUiInformation2`** (Sequential `Talk` Pages & Prompts) | `KUiInformation`: RTTI `0x008fc800`, vt `0x0088ca04`, `WndProc` `0x00657bf0`; `KUiInformation2`: RTTI `0x008fc540`, vt `0x0088c1f4`, `WndProc` `0x006509f0` | **`\ui\第三版\提示.ini`** (`hash = 0x6c932e86`): `ui.pak` (`off=501982, usz=1185`), `shiina.pak`, **overridden by `update_c.pak` (`off=1135729434, usz=1210`)** | Sequential click-through pages (`CoreDataChanged(0x20)` -> `0x00633582`); clicking / pressing confirm advances through queued `Talk(...)` pages locally and emits **0 C2S bytes** when the final page closes. |
| **`KUiGetString`** (String / Number Input Modal) | RTTI `0x008fec7c`, COL `0x008ac404`, vt `0x00899304`, singleton `ds:0x00be8250`, ctor `0x0072dd10`, `LoadScheme` `0x0072ddd0`, `WndProc` `0x0072dc80`, `OnOk` `0x0072da30`, `OnCancel` `0x0072db50` | Basename `"输入字串界面.ini"` (`0x00899358`) -> **`\ui\第三版\输入字串界面.ini`** (`hash = 0x951c85d8`): `ui.pak` (`off=567811, usz=1095`) (`[Main] Width=134 Height=104 Image=\uimage\第三版\t通用\t图素\x小小面版底图.spr`) | Sections: `Main`, `Title` (`+0x19c`), `StringInput` (`+0x330`), `OkBtn` (`+0x468`), `CancelBtn` (`+0x6dc`). `Enter` (`0x0d`) invokes `OnOk`; `Esc` (`0x1b`) or `CancelBtn` invokes `OnCancel` (local close, **0 C2S bytes**). |

---

## 3. Dialogue & Input S2C / C2S Wire Contracts (Client <-> Server Cross-Verified)

**Audit Correction:** `S2C 0x71` (`0x004e3e40`) and `S2C 0x74` (`0x004e3e80`) are **NOT** NPC dialogue packets (`CDC 0x73`/`0x74` on `0x009be618`). Standard NPC `Talk`/`Say` arrives on **`S2C 0x28`**, extended `Say` arrives on **`S2C 0x7c`**, and string/number prompts arrive on **`S2C 0x6c`** (**observed**).

| Dir | Opcode | Name | Framing | Exact Observed Wire Layout | Client Anchor | Server Anchor |
| :---: | :---: | :--- | :--- | :--- | :--- | :--- |
| `S2C` | `0x28` | `S2cPlayerSyncAction` (`Talk` / `Say`) | `VariableU32AtOffset1` (`g_nProtocolSize[0x28] = -1`, `total = wLength + 1`) | `+0x00 = 0x28`, `+0x01..+0x05 = u32 wLength`, `+0x05 = u8 action_type` (`0..=8` via jump table `0x004e5458`):<br>• **`action_type == 0` (`Talk`)**: `+0x0b = u8 page_count`, `+0x0c = u8 b_str_id`, `+0x0e..` NUL/pipe page text sequence -> fires `CDC(0x20)` (`0x004beba0 -> 0x00633582` `KUiInformation2`).<br>• **`action_type == 1` (`Say`)**: `+0x06..+0x0a = u32 dialog_param`, `+0x0a = u8 b_str_id`, `+0x0b = u8 option_count`. When `b_str_id == 0`, `+0x0e..` contains `question\|opt_0\|opt_1\|...` split on `0x7c` (`'\|'` @ `0x004becc1`, `0x004bee02`); when `b_str_id != 0`, `+0x0e..+0x12 = u32 str_id` (resolved via `0x00457b40`) followed by `+0x12..` pipe-separated options. Passes through `WayOutNPC` interceptor `0x00506d70` (`0x004bef22`); if `0`, fires `CDC(0x1f)` -> `KUiMsgSel::Show(..., is_ext=0)` (`[KUiMsgSel+0x1058] = 0`). | `0x004e5390..0x004e547c`, `0x004be830`, `0x004bebe0..0x004bef60` | `Say` / `Talk` Lua bindings |
| `S2C` | `0x7c` | `S2cExtNpcSay` | `VariableU32AtOffset1` | Extended `Say` payload -> `0x004bef70` -> `CDC(0x1f)` with `[KUiMsgSel+0x1058] = 1` (`is_ext = 1`, stores three `u32` callback params `p1, p2, p3`). | `0x004e4090 -> 0x004bef70` | Extended `Say` emitter |
| `C2S` | `0x55` | `C2sNotifyBig` (`sub = 0x01`, standard `Say` reply) | `Fixed(10)` | `+0x00 = 0x55`, `+0x01 = 0x01` (`sub_op`), `+0x02..+0x06 = select_index: u32 LE` (0-based), `+0x06..+0x0a = dialog_param: u32 LE` (echoed from `S2C 0x28` `+0x06`). Sent when `[KUiMsgSel+0x1058] == 0` via `OperationRequest(0x15, dialog_param, select_index)`. | `0x0070beb0 -> 0x004182aa -> 0x004bf259..0x004bf2b2` | `C2S_NotifyBig` `0x00663e8e`, jump table `0x013aa9d4[1]` -> `0x00664141 -> 0x0073de40` |
| `C2S` | `0x65` | `C2sPlayerSelectResult` (extended `Say` reply) | `VariableU32AtOffset1` (`min_size = 19`, `max_size = 4096`) | `+0x00 = 0x65`, `+0x01..+0x05 = u32 wLength` (`18 + strlen(ans)`, `total = wLength + 1`), `+0x05..+0x09 = u32 p1`, `+0x09..+0x0d = u32 p2`, `+0x0d..+0x11 = u32 p3`, `+0x11 = u8 select_index`, `+0x12.. = ans_bytes_with_nul`. Sent when `[KUiMsgSel+0x1058] != 0` via `OperationRequest(0x9b)`. | `0x004182d3 -> 0x004bf1e0 -> 0x0054dc00 -> 0x0050cc20` | `0x0066bd94..0x0066be72` |
| `S2C` | `0x6c` | `S2cCommonInput` | `Fixed(78)` | `+0x00 = 0x6c`, `+0x01 = u8 mode` (`0` = string, `!= 0` = integer), `+0x02..+0x06 = u32 callback_id`, `+0x06..+0x26 = [u8; 32] title` (TCVN3/GBK NUL-padded), `+0x26..+0x2a = i32 min_val_or_len`, `+0x2a..+0x2e = i32 max_val_or_len`, `+0x2e..+0x4e = [u8; 32] extra` -> fires `CDC(0x48)` -> `0x006341b5 -> KUiGetString` (`0x0072dfe0`). | `0x004ed070` | `AskClientForString` (`0x0154e6af`) / `AskClientForNumber` (`0x0154eac7`) |
| `C2S` | `0x4c` | `C2sCommonInputString` | `VariableU32AtOffset1` (`min_size = 12`, `max_size = 267`) | `+0x00 = 0x4c`, `+0x01..+0x05 = u32 wLength` (`10 + len_with_nul`, upper 16 bits `0x0000` so server `CheckProtocolSize` `0x0067b892` reading `u16` at `+0x01` + `1` matches `total = 11 + len_with_nul`), `+0x05..+0x09 = u32 callback_id`, `+0x09..+0x0b = u16 len_with_nul`, `+0x0b.. = bytes_with_nul`. | `0x0072da30 -> 0x0050ba52..0x0050bae5` | `CheckProtocolSize` `0x0067b892`, `C2S_CommonInputString` `0x0066a4b0` |
| `C2S` | `0x4d` | `C2sCommonInputNumber` | `Fixed(9)` | `+0x00 = 0x4d`, `+0x01..+0x05 = u32 callback_id`, `+0x05..+0x09 = i32 value`. | `0x0072da30 -> 0x0050bb10` | `C2S_CommonInputNumber` `0x0066a552` |

### Protocol Defect Identified in `crates/jx2-protocol/src/opcode.rs` (`observed`)
- `crates/jx2-protocol/src/opcode.rs:296-299` currently declares `Self::CommonInputString => PacketLengthSpec::VariableU16AtOffset1 { min_size: 3, max_size: 256 }`.
- Both `z_unpacked.exe` (`0x0050ba52`, writing `DWORD [pkt+1] = 10 + len_with_nul`) and `SO2GameSvrD_unpacked.bin` (`0x0066a4b0`, reading `callback_id` at `+0x05`, `u16 len` at `+0x09`, string at `+0x0b`, while `CheckProtocolSize` `0x0067b892` reads `WORD [pkt+1] + 1`) prove the wire framing is **`PacketLengthSpec::VariableU32AtOffset1 { min_size: 12, max_size: 267 }`** (matching `StallMarkPrice`, `NewTongHandler`, and `DynChannelMsg` in `opcode.rs:269-295`). `TASK-16-01-01` must fix this entry.

---

## 4. `F5` Skill Learning `Say` Confirmation Contract (Resolves `bag-and-skill-screen-actions.md` `U-4`)

Direct inspection of `D:\Games\Volam\Dev2021\GameServer2021\script\global\技能树操作.lua` (`lines 70–134`, **observed**) resolves the complete `F5` skill learn/upgrade handshake:

1. Client `F5` skill tree button sends **`C2S 0x26` sub `0x07`** (`[0x26, 0x07, skill_id_lo, skill_id_hi, 0x00, 0x00]`, 6 bytes).
2. Server invokes Lua `learnskill(id)` (`L70`), computes `needExp = get_learn_need_exp(id)` (`L80`) and `needRep` (`L83–86`), and at `L96`/`L98` executes:
   `Say(tipbeforelearn.."Häc vâ c«ng nµy cÇn "..needRep.." ®iÓm danh väng vµ "..needExp.." ®iÓm kinh nghiÖm!"..floor(needExp/2).." ®ång, x¸c ®Þnh chø?", 2, "§ång ý/yeslearn", "Bá qua/no")`
3. Server strips `/yeslearn` and `/no` callback suffixes and sends **`S2C 0x28` (`action_type = 1`, `option_count = 2`)** displaying TCVN3 options `"Đồng ý"` (index `0`) and `"Bỏ qua"` (index `1`) in `KUiMsgSel`.
4. Clicking `"Đồng ý"` sends **`C2S 0x55` (`[0x55, 0x01, 0, dialog_param]`)** -> server runs `yeslearn()` (`L103–134`), calling `canlearnskill(id)`, `ModifyExp(-needExp)`, `Pay(floor(needExp/2))`, and `LearnSkill(id)` / `LevelUpSkill(id)` (which emit `S2C 0x40` skill level sync + `S2C 0x33` exp sync + `S2C 0x32/0x02` silver sync; or `showlimit(n)` `Talk` notice on cap/resource failure). Clicking `"Bỏ qua"` sends **`C2S 0x55` (`select_index = 1`)** -> `no()` -> 0 state mutations. No separate skill-point counter opcode exists.

---

## 5. Downstream Rust Seam Mapping (`derived`)

1. **`crates/jx2-protocol`**: Fix `C2sOpcode::CommonInputString` framing; add `S2cPlayerSyncAction` (`Talk`/`Say` on `0x28`), `S2cExtNpcSay` (`0x7c`), `S2cCommonInput` (`0x6c`), `C2sNotifyBigDialogSelect` (`0x55/0x01`), `C2sPlayerSelectResult` (`0x65`), `C2sCommonInputString` (`0x4c`), `C2sCommonInputNumber` (`0x4d`), and `C2sNpcCommandSync::talk(npc_dw_id)` (`0x23`, 18 B).
2. **`crates/jx2-app`**: Own `NpcDialogState` and `CommonInputState` inside `GameSession` (`feed_network_frame` + `drain_outbound_packets`), exposing `request_talk_npc`, `select_dialog_option`, `advance_talk_page`, `submit_common_input_string`, `submit_common_input_number`, `cancel_dialog_local`, and read-only `NpcDialogView` / `CommonInputView`. Movement and map-change (`S2C 0x22`/`0x23`) close active dialogue/input states.
3. **`crates/jx2-screens`**: Render `KUiMsgSel` (`\ui\第三版\滚动选择界面.ini`), `KUiInformation2` (`\ui\第三版\提示.ini`), and `KUiGetString` (`\ui\第三版\输入字串界面.ini`), routing world friendly-NPC clicks -> `request_talk_npc` and `SmartEsc` -> local close (0 C2S bytes).

---

## 6. Reproduction Commands

```powershell
$obj = 'C:\msys64\ucrt64\bin\objdump.exe'
$z   = 'C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe'
$s   = 'D:\Games\Volam\Dev2021\GameServer2021\SO2GameSvrD_unpacked.bin'

Get-FileHash -Algorithm SHA256 $z, $s, `
  'D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak', `
  'D:\Games\Volam\Client-2021-Offline-Original\data\update_c.pak'

& $obj -d -M intel --start-address=0x0040b07a --stop-address=0x0040b0c5 $z  # ProcessPeople(6) -> QueueCommand(4)
& $obj -d -M intel --start-address=0x004a2960 --stop-address=0x004a2a50 $z  # ProcessTalkCommand (< 0x400 MPS)
& $obj -d -M intel --start-address=0x00507938 --stop-address=0x005079fb $z  # C2S 0x23 (18 B for cmd != 3)
& $obj -d -M intel --start-address=0x004e5390 --stop-address=0x004e547c $z  # S2C 0x28 dispatch (Talk=0, Say=1)
& $obj -d -M intel --start-address=0x004be830 --stop-address=0x004bef90 $z  # Talk/Say/ExtSay parsers + 0x506d70 hook
& $obj -d -M intel --start-address=0x004ed070 --stop-address=0x004ed13f $z  # S2C 0x6c CommonInput (78 B)
& $obj -d -M intel --start-address=0x004bf1e0 --stop-address=0x004bf2b5 $z  # C2S 0x55 sub 0x01 (10 B) vs 0x65
& $obj -d -M intel --start-address=0x0050ba50 --stop-address=0x0050bb60 $z  # C2S 0x4c & C2S 0x4d serializers
& $obj -d -M intel --start-address=0x0070beb0 --stop-address=0x0070c8f0 $z  # KUiMsgSel WndProc, LoadScheme, Show
& $obj -d -M intel --start-address=0x0072da30 --stop-address=0x0072e050 $z  # KUiGetString OnOk, OnCancel, LoadScheme
```


## Addendum (2026-12-04 — RE Review Corrections)

1. **`S2C 0x7c` is `KUiCountDown` (`CDC 0x7e`), NOT `S2cExtNpcSay` / `KUiMsgSel` (`is_ext = 1`) (`observed`):**
   - `z_unpacked.exe` `0x004e4090 -> 0x004bef70` reads `u16` at `+0x05`, `u32` at `+0x07`, and pipe-separated text (`question|opt0|opt1|opt2`, max 3 options, `mov [ebp-0x8], 3` at `0x004bef89`) starting at **`+0x0b`** (11-byte header, NOT `+0x12`), and fires **`CoreDataChanged(0x7e, out, [pkt+0x07])`** (`0x004bf1a3`).
   - UiShell switch table `0x00635d84` routes `CDC(0x7e)` -> `0x006349e3` -> `0x006565c0` -> constructor `0x00655f40` (vtable `0x0088c7a4`, RTTI `.?AVKUiCountDown@@`, singleton `ds:0x00bac5b0`).
   - `KUiMsgSel::Show(..., is_ext = 1)` (`CDC 0x1f -> 0x00633318 -> 0x0070c890`) is triggered by `0x00579ebf..0x00579f3a` (`push 1; call 0x4bebe0`), which builds a client-side synthetic `S2C 0x28` (`action_type = 1`) backed by local callback table `[player+0x8808]` (`0x0054db60`, clicked via `OperationRequest(0x9b)` -> `0x004bf1e0(..., 1)` -> `0x0054dc00`). `C2S 0x65` (`PlayerSelectResult`, `0x0050cc20`) is emitted via `0x004f6000..0x004f6028`, not from `S2C 0x7c`.
2. **`S2C 0x28` `action_type == 0` (`Talk`) header offsets (`0x004be849..0x004be85a`, `0x004bea06`, `observed`):**
   - `+0x06..+0x0a`: `u32` (copied to `[page+0x484]`), **`+0x0a`: `u8 b_str_id`** (NOT `+0x0c`), **`+0x0b`: `u8 page_count`**, **`+0x0c`: `u8 b_callback_flag`** (sets `[page+0x482] = 1` when `== 1`), `+0x0e..`: pipe-separated pages.
3. **`F5` `learnskill` authoritative skill sync opcode (§4, `observed`):**
   - `LearnSkill(id)` / `LevelUpSkill(id)` sync learned skill levels via **`S2C 0x32` subtype `0x03`** (`Fixed(6)`, `0x004e7c16`; see [`combat-learned-skill-sync.md`](combat-learned-skill-sync.md) Addendum), **NOT `S2C 0x40`**.

## Addendum (2026-12-16) — `Talk` `b_callback`, `Say` `str_id`, and `KUiCountDown` Semantics

See [`docs/evidence/server-driven-ui-and-s2c-multiplexers.md`](server-driven-ui-and-s2c-multiplexers.md) §2 & §6 for full anchors.

1. **`S2C 0x28` `Talk` `b_callback == 1` (`observed`):** `0x004be830` stores `[+0x482] = 1` and `[+0x484] = dw_param` (`+0x06..+0x0a`). Closing `KUiInformation2` (`0x00650900`) calls `OperationRequest(0x14, dw_param, 0)` -> `0x00419044` -> `0x004bf1e0`, emitting 10-byte `C2S 0x55` (`sub_opcode = 0x01`, `param1 = 0`, `param2 = dw_param`). `b_str_id != 0` resolves text via `0x00457b40`.
2. **`S2C 0x28` `Say` `b_str_id != 0` (`observed`):** `0x004bebe0` (`0x004bed4f`) reads `u32 str_id` at `+0x0e..+0x12` (resolved via `0x00457b40`), followed by pipe-separated options starting at `+0x12`.
3. **`S2C 0x7c` `KUiCountDown` (`0x00655600..0x00656780`, `倒计时.ini`) (`observed`):** `duration_or_flag` (`+0x05 u16`) is in **seconds** (`[+0x918]`, ticked via `_time64` at `0x006558c0..0x00655954`). On expiry, `KUiCountDown` closes locally (`0x006555c0(0)`) **without** sending `C2S 0x53` (contradicting the current `npc_dialog.rs:267-277` timeout auto-submit). `FirstBtn` (`+0x430`) sends `choice = 1`; `BtnClose` (`+0x6a4`) sends `choice = 0` via `OperationRequest(0x87)` (`0x0041b164`) -> 6-byte `C2S 0x53` `[0x53, choice:u8, callback_id:u32 LE]`, guarded by one-shot `[+0xb30]`.

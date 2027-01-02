# Evidence: 3v3 Countdown (`Btn3V3`), `WeaponEffectActive` Script Command & `KUiWorldmap` Options

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (image base `0x400000`)
- **Date:** 2027-01-01
- **Confidence:** observed for VAs, gates, and the script-command registry entry (objdump); inferred for the S2C `0xaa` → `OperationRequest(0xc6)` producer (slot index not fully proven); unknown for the `WeaponEffectActive` `vtbl+0x50` target and for `KUiWorldmap` options (PAK entry not yet decoded).
- **Reproduce:** `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x66b5e0 --stop-address=0x66b670 <z_unpacked.exe>`; same tool for `0x417780`, `0x41c807`, `0x4ee520`, `0x644280`. Registry slot: `0x8fc010` / `0x8fc014`.
- **Used by:** [R-20](../tasks/RESEARCH/R-20.md), [R-20B](../tasks/RESEARCH/R-20B.md), [TASK-05-23](../tasks/FEAT-05/Task-05-23.md), [TASK-12-08](../tasks/FEAT-12/Task-12-08.md), [TASK-15-52](../tasks/FEAT-15/Task-15-52.md), [TASK-15-53](../tasks/FEAT-15/Task-15-53.md), [TASK-15-54](../tasks/FEAT-15/Task-15-54.md)

## 1. Btn3V3 countdown — `KUiNoticeFuncZone` (`UI-HUD-21`)

| # | Item | VA / Location | Detail |
| :-- | :--- | :--- | :--- |
| 1 | Map gate | `0x66B670` | Compares map id (vtable `+0x08`, arg `0x88`) to `0x1F40` (8000) and `0x17B4` (6068) at `0x66B694` / `0x66B69C`; shows or hides the button via `[esi+0x194]` vtable `+0x30` / `+0x34`. |
| 2 | Remaining-frames query | `0x66B5E0..0x66B66F` (call at `0x66B611..0x66B617`) | `push 0xc6; call [vtbl+0x0c]` with out-pointer; count at `[esp+0x14]`, read only if > 0. This is a **getter/query**, not a send. (Corrects an earlier anchor of `0x66B670`.) |
| 3 | Dispatcher | `0x417780` | Jump table `0x41CA88` indexed by `(op-1)`, range `0..0xD5`. Op `0xC6` → handler `0x41C807` (calls object getter `0x547E40`, copies dword `+0x10` via `0x548110`). Slot `0x41CD9C` is the only xref to `0x41C807`. |
| 4 | Dispatcher gate | `0x417780` checks `[this+0x202308]` | If zero, only a whitelist of ops runs: `0x73, 1, 0x3E, 2, 4, 6, 5, 7, 0x36, 0x64, 0x65, 0x66, 0x38, 0x37, 0x49, 0x6A, 0x8F`. `0xC6` is **not** in the whitelist, so the getter works only when the flag is non-zero. Flag meaning: unknown. |
| 5 | S2C `0xaa` producer | handler `0x4EE520` (stored at object `+0x2a8` by init `0x4E1EB4`) | Reads dword at `pkt[1..5]`, calls `0x40A900(op=0xc6, sub=0, value=dword)` → sink vfunc via pointer `0xA65A08`. Hypothesis: S2C `0xaa` u32 = remaining 3v3 frames (observed range `0..=0x1518` = 5400 frames). Slot-index for opcode `0xaa` not fully proven. |

Rust seams (observed):

- `crates/jx2-screens/src/host/world_huds.rs:1172` — `TODO(FEAT-15-29-02)`.
- `crates/jx2-screens/src/host/world_huds.rs:1174` — `8000 | 6068 => Some("Btn3V3")` gate.
- No `mm:ss` label rendering in the Rust sync function.
- `crates/jx2-protocol/src/opcode.rs:811` `ActiveS2c0xaa`; `:1051` `Fixed(5)`; `dispatcher.rs:1172` routes to `ActiveOpaque`. The 5-byte frame is framed; the u32 payload is not decoded.

`KUiNoticeFuncZone::PaintWindow` (`0x66B770..0x66B855`) renders yellow `"%02d:%02d"` (`0x88DF34`) at `(btn_x - 41, btn_y + 5)`. Not re-verified in this pass.

## 2. `WeaponEffectActive` — script command, not a packet handler (`UI-PAR-01`)

| # | Item | VA / Location | Detail |
| :-- | :--- | :--- | :--- |
| 1 | Registry entry | name `0x88AFF0` "WeaponEffectActive"; registry slot `0x8FC010` (name) / `0x8FC014` (handler `0x644280`) | Neighbours: `"Include"`, `"CL_GetWorldPos"`. Script-command table, not a packet table. |
| 2 | Body | `0x644280` | Loads global object `[0xB8D37C]`, calls vtable `+0x08` (count → `[esp+0x40]`), loops, and calls `[vtbl+0x50]` with `(0x39, 5, n)`, then `(0x3A)`, then finally `(0x37, flag 0/1)`. |
| 3 | Dispatch target | `vtbl+0x50` | **Not** `OperationRequest` (`+0x0c`). The earlier "`0x37` = `KUiOfflineTrade` collision" was a conflation of two interfaces. Target unresolved. |
| 4 | Direct callers | none via `E8` | Table entry only (abs-dword `0x8FC014`); 0 direct calls is expected for a table, not evidence of absence. |

Rust seams (observed):

- `crates/jx2-world/src/render_bridge/cosmetics.rs:297-306` — `entity.decoded_mantle()` → `registry.weapon_effect_active_ani(detail_type, is_riding)` → push `.3e` descriptor (call at `:299`).
- The glow is driven by equipment detail type and riding state from the static `weapon_effect_active_info.txt`. **No server-acked toggle** drives it.
- `crates/jx2-screens/src/host/battlefield.rs:126` `weapon_effect_active: bool` (TODO at `:125`, match arm `:662-666`) is **not read** by `cosmetics.rs`. Toggling it has no visual effect today.

## 3. `KUiWorldmap` options (`UI-PAR-05`)

- **Status:** NOT YET OBSERVED (neither confirmed nor refuted).
- A raw byte scan of `D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak` (7,174,838 bytes, header `EOPI`) found 0 ASCII hits for `BtnOption1`, `TxtOption1`, `BtnOptions`, `[BtnOption`, `Option1`. This is **not** a valid absence: the PAK is compressed and indexed, so a raw scan cannot see INI text. The rule-8 double-negation check applies only after extraction of entry hash `0xBEADE0C7` (`\ui\第三版\世界地图.ini`).
- `KUiWorldmap::WndProc` (`0x70EB48..0x711F41`) not disassembled in this pass.

## 4. Unknowns

| ID | Status | Hypothesis | Verification plan (owned by [R-20B](../tasks/RESEARCH/R-20B.md)) |
| :-- | :--- | :--- | :--- |
| `U-HUD-1` | OPEN | S2C `0xaa` u32 = remaining frames | Trace sink `0xA65A08` vfunc[0]; find writer of `0x547E40().+0x10`; confirm opcode → `0x4EE520` index in init `0x4E1D00..0x4E1EB8`. |
| `U-HUD-1b` | OPEN | Flag `[this+0x202308]` gates op `0xc6` | Find writers of offset `0x202308`. |
| `U-1` (weapon) | OPEN | `vtbl+0x50` is the same sender family as `0x50BD80` (C2S `0x26` Notify with sub-command) | Resolve vtable at `[0xB8D37C]`; check for any S2C ack. |
| `U-WMAP-1` | OPEN | Three independent pathfinding checkboxes rather than a locus-filter dropdown | Extract `ui.pak` entry `0xBEADE0C7`, decode `TxtOption1..3` (TCVN3/GBK), disassemble `KUiWorldmap::WndProc`. |

## Addendum (2027-01-01)

- None yet.

## Addendum (2027-01-02 — R-20B Complete Resolution of `U-HUD-1`, `U-HUD-1b`, `U-1`, `U-WMAP-1`)

Workspace baseline: `HEAD aac90fc3` (branch `research/R-19B`). Binary verified: `z_unpacked.exe` (`19,681,280` B, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`). All four unknowns are **RESOLVED** (confidence: **observed**):

### 1. `U-HUD-1` & `U-HUD-1b` — 3v3 Countdown Producer (`S2C 0x9A`, NOT `S2C 0xAA`) & `[KCoreShell+0x202308]`

1. **`S2C 0xAA` hypothesis REFUTED as 3v3 countdown producer:**
   - `KProtocolProcess::ProcessNetMsg` (`0x4E2020..0x4E202C`) dispatches `this[pkt[0] * 4]`, confirming `[this + 0x2a8]` (`0x2a8 / 4 = 0xAA`, `G_N_S2C_PROTOCOL_SIZE` `0x8F760C + 0x8A*4 = 5`) is indeed `0x4EE520`.
   - `0x4EE520` reads `u32` at `pkt[1..5]` and calls `0x40A900(0xC6, 0, dword)` (`CoreDataChanged` via `[0xA65A08]->vfunc[0]`, registered at `0x40AE12`), which enters `KUiShell::CoreDataChanged` (`0x632350`, jump table `0x635D08`, index `uMsg - 1`).
   - Slot `0xC6` (`0x635D08 + 0xC5*4 = 0x63601C -> 0x635C07`) calls `0x623930()` (global window pointer `0xB8F420`, INI `0x899CA8` `"c沧海遗珠.ini"`) with `WndProc(0x501, 2, dword)` — unrelated to `KUiNoticeFuncZone`. The R-20 hypothesis conflated `CoreDataChanged(0xC6)` with `OperationRequest(0xC6)`.
2. **Authoritative 3v3 countdown producer (`S2C 0x9A` -> `K3V3Hall_Client` -> `CoreDataChanged(0xAF/0xB0)` -> `OperationRequest(0xC6)`):**
   - `0x547E40` returns `TSingleton<K3V3Hall_Client>` (global `0xB855C4`, RTTI `0x8F9A50` `.?AVK3V3Hall_Client@@` / `.?AVI3v3Hall@@`, vtables `0x8769B4` / `0x87699C`). On construction (`0x548230 -> 0x548265 -> 0x5482D0`) it registers module ID `0` with the sub-protocol router `0x4EEEA0` (`0xB80C80`).
   - **S2C `0x9A`** (`ActiveS2c0x9a`, `G_N_S2C_PROTOCOL_SIZE` = `-1` `VariableU32AtOffset1`, `KProtocolProcess` slot `+0x268` at `0x4E1DF8` -> handler `0x4EDFD0`):
     - Wire layout (`0x4EDFD0..0x4EE027`): `pkt[0]=0x9A`, `pkt[1..5]=u32 len`, `pkt[5]=u8`, `pkt[6..10]=u32 module_id`, `pkt[10..14]=u32 op_code`, `pkt[14..]=payload`.
     - Looks up `module_id` in `0x4EEEA0` (`0x4EDFE6 -> 0x4EEBA0`) and calls `handler->Require(module_id, op_code, payload_ptr, len)` (`vfunc+0x10` = `0x547F80` for `K3V3Hall_Client`).
   - `K3V3Hall_Client::Require` (`0x547F80`, jump table `0x548084`, index map `0x5480A4`, error string `0x876970` `"[K3V3Hall::Require] [unknow opCode %d]"`):
     - `op_code = 1` (`0x547FD4`): `[+0x0c] = -1`, fires `CoreDataChanged(0xB0, 0, 0)` -> `0x635FC4 -> 0x63578D -> KUiNoticeFuncZone::0x66B650` (zeros `[esi+0x3c0]` & `[esi+0x3c4]`).
     - `op_code = 0x64` (`100`, `0x547FB3`): `[+0x0c] = *(u32*)payload` (active/phase flag), fires `CoreDataChanged(0xA7, 0, 0)`.
     - `op_code = 0x65` (`101`, `0x548047`): `[+0x08] = *(u32*)payload`.
     - `op_code = 0x66` (`102`, `0x54801B`): `[+0x10] = *(u32*)payload` (remaining 3v3 frames).
     - `op_code = 0x67` (`103`, `0x548028`): `[+0x14], [+0x18] = *(u32[2]*)payload`.
     - `op_code = 0x68` (`104`, `0x548000`): fires `CoreDataChanged(0xA8, payload, 0)`.
     - `op_code = 0x69` (`105`, `0x548054`): fires `CoreDataChanged(0xAF, 0, 0)` -> `0x635FC0 -> 0x635761 -> KUiNoticeFuncZone::0x66B5E0` -> queries `OperationRequest(0xC6, &out, 0)` (`0x41C807 -> 0x548110`, copying `[+0x10, +0x14, +0x18, +0x1c, +0x0c]` into `out[0..5]`); if `out[4] > 0`, stores `out[0]` into `[esi+0x3c0]` and sets `[esi+0x3c4] = 1`.
   - `K3V3Hall_Client::Breathe` (`0x547ED0`, vtable `0x8769B4 + 0x04`): decrements `[+0x10]` by `1` per tick at 18 TPS while `[+0x0c] != 0 && [+0x10] > 0`.
   - `KUiNoticeFuncZone::UpdateData` (`0x66B920`, vtable `0x88DEEC + 0x04`, polled every 50 ticks by `Breathe` `0x66B740`): re-queries `OperationRequest(0xC6)` while `[esi+0x3c4] != 0`, updates `[esi+0x3c0]`, clears `[esi+0x3c4] = 0` when `<= 0`.
   - `KUiNoticeFuncZone::PaintWindow` (`0x66B770..0x66B855`): verified — when `[esi+0x3c4] != 0` and `0 < frames <= 0x1518` (`5400` frames = `300s` = `05:00`), computes `secs = frames / 18` (`imul 0x38E38E39; sar edx, 2`), formats `"%02d:%02d"` (`0x88DF34`), and calls `OutputText(font=16, text, -1, btn_x - 41, btn_y + 5, 0xFFFFFF00, 0, 0xFFFF8001, 0)`.
3. **`U-HUD-1b` (`[KCoreShell + 0x202308]` gate flag):**
   - World-session-active flag (`m_bInGame`): constructed to `0` by `KCoreShell::ctor` (`0x40AA4C -> 0x406640`), set to **`1`** on `S2C 0x22` `SyncWorld` (`0x4E288F`), cleared to **`0`** on `S2C 0x32` leave-world (`0x4E8515`, followed by `CoreDataChanged(0x1A)`) and disconnect/teardown (`0x4178B5`, `0x4178DC`).

### 2. `U-1` — `WeaponEffectActive` (`C2S 0x26/0x34` & `S2C 0x85` Live Ack)

- `[0xB8D37C]` is `g_pCoreShell` (vtable `0x00860D84`); `vtbl+0x50` is **`0x0041E560`** (item-operation dispatcher, jump table `0x421668`, `0..=0x66`):
  - Op `0x39` (`0x4208B9`): checks `arg3 == 5` and verifies equipped weapon item has `[item + 0x80] > 0`.
  - Op `0x3A` (`0x420921`): verifies `arg2 == KItemList::GetEquip(2)` (`0x501790(2)`) and returns `IsWeaponEffectActive(local_KNpc)` (`0x49A950 -> 0x499AC0(0)` -> `*(i32*)(KNpc + 0x3930) > 0`).
  - Op `0x37` (`0x4207A8`): verifies `arg2 == GetEquip(2)`:
    - OFF (`arg3 == 0`): if active (`0x49A950 != 0`), sends **`C2S 0x26` (`SendNotify` `0x50BD80`), sub `0x34`, param `0`** (`[0x26, 0x34, 0, 0, 0, 0]`).
    - ON (`arg3 != 0`): if inactive (`0x49A950 == 0`), checks cooldown/eligibility (`0x499FD0` on `KPlayer+0x11EC8`), then sends **`C2S 0x26`, sub `0x34`, param `1`** (`[0x26, 0x34, 1, 0, 0, 0]`).
- **Server Ack (`S2C 0x85`, plus initial/tag sync `S2C 0x24 +0x23` and `S2C 0x34 tag 0x6e`):**
  - **S2C `0x85`** (`ActiveS2c0x85`, `G_N_S2C_PROTOCOL_SIZE` = `7`, `KProtocolProcess` slot `+0x214` at `0x4E1CDA` -> `0x4ED310`): `[0x85, dwID: u32 LE, packed_23: i16 LE]`.
  - If `packed_23 != 0`: calls `0x49A3C0(npc, packed_23 & 0x7FF, (packed_23 & 0xF800) >> 11, 1)` -> writes `[KNpc+0x3930] = res_id`, `[KNpc+0x3934] = detail_type`, attaches `.3e` glow (`0x49AB70`).
  - If `packed_23 == 0`: calls `0x49A720(npc)` -> detaches `.3e` glow (`0x49A820`), writes `[KNpc+0x3930] = 0`, posts local system message `0x9150A8` and `CoreDataChanged(0x89, weapon_idx, 0)`.
  - Same `packed_23` is applied on spawn via `S2C 0x24 +0x23` (`0x4E3403 -> 0x49A3C0`) and `S2C 0x34` tag `0x6e` (`0x50A162 -> 0x49A3C0 / 0x49A720`, already wired at `crates/jx2-world/src/sync/tags.rs:328`), and `crates/jx2-world/src/render_bridge/cosmetics.rs:297-306` + `scene_collect.rs:784` **already** drive `.3e` glow from `entity.decoded_mantle()` (`packed_23 != 0`). Updating `entity.equipment.packed_23` on `S2C 0x85` toggles the 3D glow automatically.

### 3. `U-WMAP-1` — `KUiWorldmap` Pathfinding Checkboxes (`0xBEADE0C7` & `0x70DFA0`)

- **PAK Extraction:** Entry `0xBEADE0C7` (`\ui\第三版\世界地图.ini`) exists only in `ui.pak` (idx `340`, offset `0x66A27`, compressed `1,566` B NRV2B `0x20`, uncompressed `6,043` B, SHA-256 `cb45bd1354caa5c554dd7d72b201976f09b5365653753296ec6a9d83ed200e2b`; not shadowed by any higher-priority PAK in `EopiVip.ini`).
- **Decoded INI controls (TCVN3 -> UTF-8):**
  - `[BtnOptions]`: `$Tip="Thiết lập tìm đường"`, `Image=\UImage\第三版\l老版本\寻路设置.spr`, `19×19`.
  - `[ShadowOptions]`: `170×60`, `ShadowColor=0,0,0`, `ShadowColorAlpha=128`.
  - `[BtnOption1..3]`: all `CheckBox=1`, `Width=150`, `Height=15`, `Image=\uimage\第三版\t通用\a按钮\d对勾_无有a.spr` (default unchecked — 0 `CheckButton` calls in `KUiWorldmap` init).
  - `[TxtOption1]`: `"Dùng xa phu, môn phái hộ tống nhân"` (carriage / sect teleporter NPCs).
  - `[TxtOption2]`: `"Dùng Hồi phù"` (Return Talisman / recall scrolls).
  - `[TxtOption3]`: `"Dùng Thần hành bảo điển, mật tịch"` (Divine Travel Book / secret manual rapid travel).
- **Dynamic layout (`0x711309..0x7113B0` relative to map width `w`):** `ShadowOptions` `(w - 180, 27)`, `BtnOption1..3` `(w - 165, 30/50/70)`, `TxtOption1..3` `(w - 145, 33/53/73)`.
- **Dispatch & 4-bit pathfinding mask:**
  - `KUiWorldmap::OnButtonClick` (`0x711770..0x711922`, from `WndProc` `0x711960` on `0x565`): `BtnOptions` (`+0xc94`, `0x7117B4..0x7118B2`) toggles visibility of `ShadowOptions`, `BtnOption1..3`, and `TxtOption1..3`. `BtnOption1..3` have **no** `WndProc` click handler — `KWndButton` toggles `CheckBox=1` (`0x200` flag, read by `KWndButton::IsButtonChecked` `0x719980`) natively **without** closing the options popup.
  - `KUiWorldmap::FindPath` (`0x70DFA0..0x70E0E9`) reads `IsButtonChecked()` on `BtnOption1..3` and passes a 4-bit mask to `CoreShell::vtbl+0x30(0x33)` (`0x40AE60 -> 0x40BECB -> 0x506540 -> 0x5FC280`):
    - Bit `0x2` (always set): base walk/trap route.
    - Bit `0x1` (`!BtnOption1.IsButtonChecked()`): `bFreeOnly` (`0x5FC390..0x5FC398` -> `0x5FD10A` skips paid carriage/NPC teleporters; equivalent to `PlayerTravelContext::allow_paid = BtnOption1.is_checked()`).
    - Bit `0x4` (`BtnOption2.IsButtonChecked()`): enables `Type 5` `WayOutScroll` (`0x5FC3A8`, `0x5FC523`).
    - Bit `0x8` (`BtnOption3.IsButtonChecked()`): enables `Type 4` `WayOutRapid` (`0x5FC39C..0x5FC520`, equivalent to `PlayerTravelContext::allow_rapid = BtnOption3.is_checked()`).
  - Return codes `1..=4` populate `[TxtAlert]` from `0x9A0DA8..0x9A10A8` (`"Mục tiêu bị chặn"`, `"Mục tiêu lỗi"`, `"Trạng thái hiện tại không thể bắt đầu tự tìm đường."`, `"Tự động tìm đường thất bại"`).

### 4. Unknown Disposition Summary

| ID | Status | Resolution | Owning Tasks |
| :-- | :--- | :--- | :--- |
| `U-HUD-1` | **RESOLVED** | `S2C 0x9A` (`0x4EDFD0`, `module_id=0`) -> `K3V3Hall_Client::Require` (`0x547F80`, ops `1, 0x64..0x69`) -> `CoreDataChanged(0xAF/0xB0)` -> `OperationRequest(0xC6)`; `S2C 0xAA` refuted (`c沧海遗珠.ini`) | `TASK-05-23`, `TASK-15-52` |
| `U-HUD-1b` | **RESOLVED** | `[KCoreShell+0x202308]` = `m_bInGame` (`1` on `S2C 0x22` `0x4E288F`, `0` on `S2C 0x32` `0x4E8515` & disconnect `0x4178B5`/`0x4178DC`) | `TASK-15-52` |
| `U-1` | **RESOLVED** | `vtbl+0x50` (`0x41E560`) op `0x37` -> `C2S 0x26/0x34` (`0/1`); live ack = `S2C 0x85` (`0x4ED310`, 7 B `[0x85, dwID, packed_23]`) driving `[KNpc+0x3930]` / `cosmetics.rs:297` | `TASK-05-23`, `TASK-15-53` |
| `U-WMAP-1` | **RESOLVED** | `ui.pak` `0xBEADE0C7` (`BtnOption1..3` `CheckBox=1`: carriage/NPC, recall scroll, rapid book) -> `FindPath` `0x70DFA0` 4-bit mask -> `0x5FC280` (`allow_paid`, `allow_scrolls`, `allow_rapid`) | `TASK-12-08`, `TASK-15-54` |

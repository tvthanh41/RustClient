# Evidence: 3v3 Countdown (`Btn3V3`), `WeaponEffectActive` Script Command & `KUiWorldmap` Options

- **Binary:** `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (image base `0x400000`)
- **Date:** 2027-01-01
- **Confidence:** observed for VAs, gates, and the script-command registry entry (objdump); inferred for the S2C `0xaa` → `OperationRequest(0xc6)` producer (slot index not fully proven); unknown for the `WeaponEffectActive` `vtbl+0x50` target and for `KUiWorldmap` options (PAK entry not yet decoded).
- **Reproduce:** `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x66b5e0 --stop-address=0x66b670 <z_unpacked.exe>`; same tool for `0x417780`, `0x41c807`, `0x4ee520`, `0x644280`. Registry slot: `0x8fc010` / `0x8fc014`.
- **Used by:** [R-20](../tasks/RESEARCH/R-20.md), [R-20B](../tasks/RESEARCH/R-20B.md)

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

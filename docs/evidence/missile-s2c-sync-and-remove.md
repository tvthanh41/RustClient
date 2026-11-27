# Evidence: S2C Missile Synchronization and Removal

- **Binary:** `C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` (JX2-VIP-2022 repack), 19,681,280 bytes, SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
- **Date:** 2026-11-27
- **Confidence:** Observed client framing, packed loads and dispatch branches. Derived field and transition names from their downstream consumers. Server emitters and packet cadence remain unverified.
- **Reproduce:** `objdump -d -M intel --start-address=0x004e1896 --stop-address=0x004e18d4 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` and `objdump -s --start-address=0x008f7638 --stop-address=0x008f763c C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`. Substitute the VA ranges in the tables to reproduce handler disassembly. The mapped ranges in this image use `file_offset = VA - 0x00400000`.
- **Used by:** [TASK-13-09](../tasks/FEAT-13/Task-13-09.md)

## 1. Fixed-length wire frames

The client dispatch array is written at `0x004e18a3` and `0x004e18b0`. `0x2b * 4 = 0xac` points to `0x004e5b60`. `0x75 * 4 = 0x1d4` points to `0x004e5d70`. The size table cells at `0x008f7638` and `0x008f7760` contain `0x15` and `0x05`, respectively. All multi-byte fields are little-endian.

| Opcode | Offset | Type | Consumer |
| --- | ---: | --- | --- |
| `0x2b` | `0` | `u8` | Dispatcher entry for missile phase sync, total 21 bytes |
| | `1` | `u8` | Phase `1` fly, `2` collision, `3` vanish, checked at `0x004e5b96..0x004e5bba` |
| | `2` | `u8` | Skill level for lookup and reconstruction, `0x004e5bcd` and `0x004e5d35` |
| | `3` | `u16` | Skill ID passed to `0x0046ce80`, `0x004e5bd5..0x004e5bdf` |
| | `5`, `9` | `i32`, `i32` | MPS `x`, `y` passed to `0x00553840` for loaded-region validation and to the missing-instance constructor, `0x004e5c09..0x004e5c32`, `0x004e5d27..0x004e5d3d` |
| | `13` | `u32` | Network missile ID for lookup `0x004afcf0` and registration `0x004f5138..0x004f5164`, separate from the local pool slot |
| | `17` | `u32` | Launcher NPC stable ID, resolved by `0x004ef770` on the missing-instance branch. The resolver compares the requested value against the NPC identity getter at `0x004ef7fd..0x004ef802`. |
| `0x75` | `0` | `u8` | Dispatcher entry for missile removal, total 5 bytes |
| | `1` | `u32` | Same network missile ID lookup, followed by `0x004f5170` for positive slots only (`0x004e5d82..0x004e5dc4`) |

## 2. `0x2b` receive behavior

1. `0x004e5b60..0x004e5c34` requires the local player NPC, recognized phase, resolvable skill at the supplied level, and a loaded region for the supplied MPS pair, in that order.
2. `0x004e5c39..0x004e5d0c` resolves the network ID to a live pool slot. The phase is at missile offset `+0x80`. If the phase already matches, it skips the phase entry call. Otherwise it calls `0x005e84f0` for fly, `0x005e9f00(packet_level)` for collision or `0x005ea230(0, packet_level)` for vanish. The existing-instance branch uses the MPS pair for validation and does not replace the stored position with it.
3. On lookup miss, `0x004e5d0e..0x004e5d42` calls `0x0059ab20(level, x, y, missile_id, launcher_id, phase)`. It resolves the launcher to a local slot, then uses `0x0059a270` to allocate from the skill's missile definition and requested level. This initializer supplies angle zero, no target and no parent missile. A nonzero network ID is registered on allocation (`0x004f5138..0x004f5164`). Failed allocation returns zero. Successful allocation enters fly, collision or vanish immediately, using the initialized level when the collision and vanish functions receive their zero fallback at `0x0059abb2..0x0059abcf`.
4. The allocator rejects a missing launcher except for definition `Type = 1` (`0x0059a2c0..0x0059a308`). Even for that type, the fly entry returns before setting phase when its launcher lookup fails (`0x005e84f9..0x005e8525`). A successful handler return does not imply every entry branch created a visible effect. `0x004f5610` records a clock value for an existing positive slot only when its definition type equals `1`.
5. On `0x75`, an unknown ID does not reach removal. A known ID reaches live-slot validation and region detachment at `0x004f517a..0x004f522f`, the `Type = 1` bookkeeping branch at `0x004f5234..0x004f5305`, and pooled object reset at `0x004f530a..0x004f5328`. This immediate removal differs from the vanish presentation phase.

## 3. Boundaries and open verification

- **U-1 (`TASK-13-09`)**. Capture a controlled server-originated sequence to establish emitters, duplicate/late packet cadence, launcher absence in live traffic and which table types carry nonzero network keys. Decoder fixtures can establish ID, phase and length handling from static evidence. Do not infer HP changes or damage amounts from these messages.
- **U-2 (`TASK-13-09`)**. Dispatch `0x76` is assigned to `0x004e5dd0` at `0x004e18bd` with fixed size 4 at `0x008f7764`. The handler writes `key:u16` and `value:u8` into the missile manager's map at `+0x4c` via `0x004ef310`. Resolve map consumers and semantics before treating it as a transition or adopting a gameplay name.
- **U-3 (`TASK-13-10`)**. `0x7e` (fixed size 21 at `0x008f7784`, dispatch `0x004e5640`) handles an NPC-linked path that calls a second constructor `0x0059abe0` at `0x004e5a57`. This constructor validates motion initialization and enters flight. `0x7e` has a distinct layout and additional NPC side effects. Reconstruct its complete contract before wiring that path.

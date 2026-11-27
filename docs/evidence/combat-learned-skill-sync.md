# Evidence: Learned combat skill sync

- **Binary:** `C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 repack).
- **Comparison artifact:** `D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin` — 25,399,296 bytes — SHA-256 `ca9fb6ec6fd71f004840f4d5ca6d68518dc3796bb737e5621044ad6c3a9ae224`. This is a separate local server build.
- **Date:** 2026-11-27
- **Confidence:** Observed framing, dispatch, field loads and stores. Derived ownership from the shared write/read container and the item-registry calls.
- **Reproduce:** `objdump -d -M intel --start-address=0x004e3d80 --stop-address=0x004e3e40 <client>` and the other ranges below. Read the framing DWORDs using `objdump -s --start-address=0x008f7744 --stop-address=0x008f7748 <client>`. For the server use `objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x0064e0be --stop-address=0x0064e19a <server>`. REA/Ghidra 12.1.4 batch evidence `ev_07fee59a3e07efa0f189ba1d83539367d8bac2180259e8451021eb7f2eba7df7` includes the `0x004e3d80` writer and `0x0048bac0` reader.
- **Used by:** [TASK-13-03](../tasks/FEAT-13/Task-13-03.md), [TASK-13-04](../tasks/FEAT-13/Task-13-04.md)

## S2C `0x6e` updates the local player's skill record

Registration `0x004e1c0a` writes `0x004e3d80` to slot `4 * 0x6e`. `0x008f7744` gives a fixed size of 14. The handler resolves local player registry slot 1 and checks for a live player before applying the following layout to the record keyed by skill ID. Offsets below include the opcode byte.

| Packet offset | Observed load | Destination in the record |
| :--- | :--- | :--- |
| `+1` | `i16` | Lookup key, passed to `0x0048b9e0` at `0x004e3e30`. Its reader `0x0048bac0` receives the current skill ID from `0x0051a8d8`. |
| `+3`, `+9` | 16-bit words | `+0`, `+2` |
| `+5` | 16-bit word | `+0xa` |
| `+7`, `+8` | low byte zero-extended, high byte sign-extended | `+4`, `+6` |
| `+0xb` | byte | `+8` |
| `+0xc` | 16-bit word | `+0xc` |

`0x0048b9e0..0x0048babd` replaces all seven fields in the `player+0x66dc` map and removes the key when all seven are zero. `0x0048bac0..0x0048bb62` reads through the same container and returns selected fields. `0x0051a8d8..0x0051a8e6` reads the returned word at `+0xa` as a signed timing adjustment. `0x004a6885` and `0x004a688a..0x004a68e5` consume the returned byte at `+8` during attack completion. Unknown field meanings can remain raw through the protocol boundary until a consumer is established.

## `0x3b` and `0x44` are item records in the selected client

| Opcode | Client handler | Observed use |
| :--- | :--- | :--- |
| `0x3b` | `0x004eb200` from `0x004e19b4` | Resolves the DWORD at `+1` through the local inventory lookup `0x004ffb50`. It applies the signed word at `+5` through item logic including item `+0x72`, removes or updates the inventory entry as appropriate and refreshes inventory UI. The lookup at `0x004ffb7c..0x004ffbb8` walks the inventory rows and compares the object ID from registry `world+0x36d30c`. |
| `0x44` | `0x004e2380` from `0x004e19e8` | Resolves the same item registry using the DWORD at `+1`. The two words at `+5` and `+7` update item `+0x72` and `+0x66` (`0x004e246a..0x004e2482`). Equipped slots can trigger an inventory-derived recomputation (`0x004e2492..0x004e24e2`). |

The comparison server emits exactly 7 and 9 bytes from `0x0064e132` and `0x0064e0be`. Those serializers establish field widths and opcodes. The client handler and object provenance establish what the fields refer to. Existing Rust `SkillLevelSync` and `SkillExpSync` names therefore cannot serve as a feed for the learned skills of this client. Preserve frame compatibility and audit callers before changing those public APIs. Item behavior remains owned by FEAT-14.

## Open contracts

- **U-1 — TASK-13-03:** Find the initial roster source and prove the gameplay meanings of the raw words at `+3`, `+5`, `+9` and `+0xc`. Start at the reader `0x0048bac0`, its cast call sites, and a controlled login/skill-change trace. A seven-field delta alone does not establish a complete learned roster or effective level formula.
- **U-2 — TASK-13-04:** Establish which packet and equipment inputs affect the chosen cast profile before advertising an effective level in UI. Keep one authoritative roster keyed by the packet skill ID and clear it at the verified player/session boundary.

## Addendum (2026-11-27) — Learned levels and supplemental records

The ordinary learned-level writer is S2C `0x32` subtype `3`. `0x004e1918` assigns slot `4 * 0x32` to `0x004e7850`, `0x008f7654` contains fixed size 6, and jump-table entry `0x004e95a0` points to `0x004e7c16`. The branch resolves the local player's NPC through `player+0xf4`. It reads a `u16` skill ID at `+2` and `u16` base level at `+4`. A positive level calls `0x0051a0a0(id, level, 0)` to add or replace the level. Zero calls `0x0051a020(id)` to remove it. Reproduce with `objdump -s --start-address=0x004e9594 --stop-address=0x004e95a4 <client>` and `objdump -d -M intel --start-address=0x004e7c16 --stop-address=0x004e7cab <client>`.

The casting and selection readers `0x00422060` and `0x004220a0` use the skill index at `(npc+0x35e0)+0x240`. The latter returns base level from slot `+0x38` or effective level from slot `+0x39`, selected by its second parameter. `0x0051b000` computes the effective level as the base plus the result of `0x0059f870` when the NPC has the relevant player context, capped by `0x0046eb90`. The key at `player+0x66dc` from `0x6e` holds supplemental modifiers, with its own delete rule. Removing all modifier fields does not remove a learned level. This narrows U-1 to initial roster population, the remaining `0x6e` fields and the full writer census. U-2 still needs the bonus source and its refresh timing. REA/Ghidra corroboration: `ev_26a2cdc74ec43c29ef665c2bd72f825cb7c0cd1225aa6831648f9e572737cfe2` and `ev_1b708e658f67679d56a8c081120c3a5b7e1f67c23c8d826a416016a3c4620462`.

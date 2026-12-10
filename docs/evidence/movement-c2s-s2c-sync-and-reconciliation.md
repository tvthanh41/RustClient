# Evidence: Movement C2S/S2C Sync & Position Reconciliation

- **Binaries:**
  - `z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e` (JX2-VIP-2022 repack, unpacked from Enigma)
  - `SO2GameSvrD_unpacked.bin` — x86-64 ELF (`LOAD0` vaddr `0x400000`)
- **Date:** 2026-11-26
- **Confidence:** `observed` (client + server disassembly)
- **Reproduce:** `objdump -d -M intel --start-address=0x005078d0 --stop-address=0x00507ac4 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`, `objdump -d -M intel --start-address=0x004e4c30 --stop-address=0x004e4ea5 C:/Users/Thanh/AppData/Local/Temp/z_unpacked.exe`, and `objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x00663bd4 --stop-address=0x00663dd0 D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin`
- **Used by:** TASK-12-04, TASK-12-05

---

## 1. `KNpc::SendClientCommand` (`0x0049d170..0x0049eb6d`)

1. Stamps `KNpc+0x3914 = m_nLoopRate` (`0x0049d226`; paired with 2-tick debounce at `0x004eed00`).
2. Jump table `0x0049eb70` dispatches commands `1..=20`. Command `2` (`MoveTo`) at `0x0049d35b` checks blocking doing states (`2, 5, 7, 8, 9, 0xa, 0xb, 0xd, 0xe, 0xf, 0x10, 0x11, 0x15, 0x1b`), `attr 0xc2 & 1`, and `(attr 0xa8 >> 6) == 2`.
3. Cancels active `KPlayerAutoMove` (`0x005068d0` on global `0x00b80e78` at `0x0049d678`) before invoking local prediction `0x004a40f0`.
4. At `0x0049eb11..0x0049eb51`, when `IsPlayer() == 1 && bFromServer == 0`, calls `0x00507a00` (`C2S 0x24`).

---

## 2. Outbound C2S Movement Packets (Client <-> Server Cross-Verified)

| Opcode | Name | Client VA | Server VA | Wire Size & Layout | Callers / Server Action |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `0x24` | `C2S_NpcImmedCommandSync` | `0x00507a00` | `0x00663d08` | **18 bytes** fixed: `+0x00 = 0x24` (`u8`), `+0x01..+0x05 = u32` padding (unwritten by client; ignored by server), `+0x05 = cmd` (`u8`), `+0x06 = param_x` (`i32`), `+0x0a = param_y` (`i32`), `+0x0e = param_z` (`i32`) | Called by `SendClientCommand` (`0x0049eb4c`) for immediate `MoveTo` (`cmd = 2`). Server forwards to `KNpc::SendImmedCommand` (`0x5ab1b0`). |
| `0x23` | `C2S_NpcCommandSync` | `0x005078d0` | `0x00663bd4` | **18 bytes** (`wLength = 0x11`) when `cmd != 3`; **26 bytes** (`wLength = 0x19`) when `cmd == 3` (`Attack`): `+0x00 = 0x23`, `+0x01..+0x05 = wLength` (`i32`), `+0x05 = cmd` (`u8`), `+0x06..+0x12 = param_x/y/z`, optional `+0x12..+0x1a = param4/5` | Callers: `0x4a028b`, `0x4a0356`, `0x4a04f1` (queued chase-move `cmd = 2`, `param_z = [subworld+0x20]`), `0x4a086a`. Server ignores `cmd == 0x1a`, masks `param_z &= 0xFFFF` for `cmd == 2` (`0x00663cab`), calls `KNpc::SendCommand` (`0x5aca52`). |

**Existing Rust Protocol Defect (`crates/jx2-protocol/src/npc.rs::C2sNpcCommandSync`):** Currently encodes `26` bytes (`w_length = 25`) for all `cmd_kind` values, whereas `z_unpacked.exe` (`0x0050793e..0x005079a2`) emits `18` bytes (`w_length = 17`) whenever `cmd != 3` (`Attack`). Note: both `C2sNpcCommandSync` and `S2cNpcCommandSync` decode `w_length` dynamically, so fixing `C2sNpcCommandSync::w_length` and `EncodePacket` aligns wire length with the original client.

---

## 3. Inbound `S2C 0x25` (`NpcPosMinSync`) Position Reconciliation (`0x004e47b0..0x004e50d6`)

| Target Entity | Max Axis Delta `max(\|dx\|, \|dy\|)` | Extra Gates | Legacy Client Action |
| :--- | :---: | :--- | :--- |
| Remote entity (`0x004e4c3a..0x004e4d96`) | `> 200` MPS | `\|\| m_RegionIndex < 0 \|\| (flags & 0x10) \|\| (attr_c1 & 8)` | Hard snap via `0x0050f2e0`; clears flag `0x10`. |
| Remote entity (`0x004e4c3a..0x004e4d96`) | `51..=200` MPS | `IsDoing(0)` (`Stand`/`None`) | Dispatches `SendCommand(2, server_x, server_y)` to walk smoothly. |
| Remote entity (`0x004e4c3a..0x004e4d96`) | `<= 50` MPS | `—` | Ignored (no snap or walk issued). |
| Local player (`0x004e4d9b..0x004e4e9d`) | `> 400` MPS | `\|\| m_RegionIndex < 0 \|\| (flags & 0x10) \|\| (attr_c1 & 8)` | Hard snap via `0x0050f2e0` (reloads region via `0x005541f0` if unloaded); clears flag `0x10`. |
| Local player (`0x004e4d9b..0x004e4e9d`) | `<= 400` MPS | `—` | No simulation-layer correction in legacy client. `crates/jx2-world/src/sync.rs` already implements the exact gates above; `jx2-nav` adds non-destructive visual LERP decay on top without mutating `MapCellCoord`. |

---

## 4. Audit Correction: `S2C 0x60..0x63` Are Not Movement Sync Packets

- Earlier planning notes in `docs/features/FEAT-12-MOVEMENT-AND-PATHFINDING.md` listed `S2C 0x60` (`NpcWalkSync`, 14B) and `0x61..0x63`.
- Verified in `z_unpacked.exe`: `S2C 0x60` (`0x004eb830`, `g_nProtocolSize[0x60] = 5` bytes) synchronizes `m_nLoopRate` (`[world+0x36d2d0]` / `+0x36d2d4`), and `S2C 0x61..0x63` are variable-length (`-1`) non-movement packets. All runtime movement synchronization arrives via `S2C 0x25` (`NpcPosMinSync`), `S2C 0x26` (`NpcCommandSync`), and `S2C 0x27` (`NpcSecondarySync`).

---

## 2026-11-26 Addendum — `m_Doing` Numbering vs Rust `NpcDoing` & Exact `0x23`/`0x24` Layouts

- **Used by:** `TASK-12-04-01`, `TASK-12-04-02`, `TASK-12-04-03`
- **Confidence:** `observed` (`objdump -d -M intel` on `z_unpacked.exe` at `0x00422620..0x00422690`, `0x0049d170..0x0049d700`, `0x0049eb00..0x0049eb70`, and `0x005078d0..0x00507ac4`)

1. **`KNpc::IsDoing` (`0x00422660`) vs Rust `jx2_world::NpcDoing`:**
   - `0x00422660` compares `DWORD PTR [this+0xfc]` (`m_Doing`) against its argument.
   - In `z_unpacked.exe`, `m_Doing == 0` is `Stand`/`None`, `m_Doing == 1` is unified Walk/Run (`OnDoing[1]` at `0x004a60f0`), and `m_Doing == 2` is non-walk (`Jump`/blocked in `0x0049d3ee`).
   - In Rust `crates/jx2-world/src/fsm.rs`, `NpcDoing` separates `None (0)`, `Stand (1)`, `Walk (2)`, `Run (3)`, `Jump (4)`, `Death (5)`, `Corpse (6)`, etc. Never pass raw binary `m_Doing` integers (`2`) to filter Rust `NpcDoing`, or `NpcDoing::Walk` (`2`) will be falsely blocked. Gate voluntary client movement via a single source of truth (`NpcDoing::blocks_client_move`) that allows `None | Stand | Walk | Run | None2` and blocks all other states (`Jump`, `Death`, `Corpse`, `Attack`, `Cast`, `Hurt`, `Knockdown`, `GetUp`, `Hurt2`, `Special*`, `RunAttack*`, `ManyAttack`, `JumpAttack`, `Revive`, `Stall`, `MovePos`, `KnockBack`, `Drag`, `Pet`).
   - Note also: in `0x0049d170`, preamble checks (`0x0049d1db..0x0049d206`, `m_Doing == 5 | 6`) and blocking-state checks (`0x0049d35b..0x0049d4a6`, including `attr 0xc2 & 1`) execute **before** cancelling `KPlayerAutoMove` (`0x0049d678`).
2. **Verified `C2S 0x23` (`0x005078d0`) & `C2S 0x24` (`0x00507a00`) wire writes:**
   - `0x0050793e..0x005079a2`: `0x23` writes `wLength = 0x19` (`25`, `26` bytes total, including `param4` at `+0x12` and `param5` at `+0x16`) iff `cmd == 3` (`Attack`); for all other commands it writes `wLength = 0x11` (`17`, `18` bytes total) and omits `param4`/`param5`.
   - `0x00507a5b..0x00507a93`: `0x24` always sends `0x12` (`18`) bytes: `+0x00 = 0x24`, `+0x01..+0x05` unwritten padding (ignored by server `0x00663d08`; holds `npc_id` in Rust `C2sNpcImmedCommandSync`), `+0x05 = cmd`, `+0x06 = param_x`, `+0x0a = param_y`, `+0x0e = param_z`.

---

## Addendum (2026-12-08) — Correction: `C2S 0x24 cmd=2` Is Sit/Meditate; Live Movement MUST Use `C2S 0x23 cmd=2`

- **Used by:** [TASK-22-23](../tasks/FEAT-22/Task-22-23.md)
- **Confidence:** `observed` (`SO2GameSvrD_unpacked.bin` disassembly + `ServerFiles/enter_world.pcap` live capture)
- **Reproduce:**
  - `objdump -D -b binary -m i386:x86-64 -M intel --adjust-vma=0x400000 --start-address=0x005ab1b0 --stop-address=0x005ab490 D:/Games/Volam/Dev2021/GameServer2021/SO2GameSvrD_unpacked.bin`
  - Inspect `ServerFiles/enter_world.pcap` TCP frames to port `6666` (`frames 53..75`)

1. **Correction to §2 (`C2S 0x24` is NOT `MoveTo`):**
   - `SO2GameSvrD_unpacked.bin` `0x00663d08` (`C2S 0x24` handler) dispatches into `KNpc::SendImmedCommand` (`0x005ab1b0`, jump table at `0x0138760c`):
     - `cmd == 1`: stand / unsit
     - **`cmd == 2` (`0x005ab432` -> `0x005ba4a0` -> `SetDoing(0x0d)`)**: **Sit / Meditate (`Doing = 0x0d`), NEVER movement!**
     - `cmd == 3/4`: toggle walk/run bit `0x100`
     - `cmd == 5/6`: toggle ride/fight
   - Sending `C2S 0x24 cmd=2` from `MovementCommandEmitter::try_emit_move_to` (`crates/jx2-nav/src/command_emitter.rs:114`) and `GameSession::issue_move_command` (`crates/jx2-app/src/game_session.rs:4753`) puts the character into `Doing = 0x0d` (`NpcDoing::Special1` / Sit) on the server without moving; once synced back, `NpcDoing::blocks_client_move()` (`crates/jx2-world/src/fsm.rs:157`) rejects all subsequent local clicks.
2. **Verified live movement packet (`C2S 0x23`, 18 bytes):**
   - `SO2GameSvrD` `0x00663bd4` (`C2S 0x23` -> `KNpc::SendCommand` `0x005aca52`) handles **`cmd == 2` (`MoveTo`)**, reading `param_x` (`i32`), `param_y` (`i32`), and `param_z & 0xFFFF` (`subworld_id`, masked at `0x00663cab`).
   - Confirmed in `ServerFiles/enter_world.pcap` (all 79 C2S frames on port `6666`): every single movement packet (`frames 53..75`) is **18-byte `C2S 0x23`**: `23 11000000 02 <x:i32> <y:i32> <subworld_id:i32>`. Zero `C2S 0x24` movement frames exist.
3. **Combat input default skill gap (`crates/jx2-app/src/game_session.rs:362, 2856, 2883`):**
   - `GameSession::selected_skill` starts as `None` and is never auto-selected when skills sync (`S2C 0x32` / login), causing both left-click hostile target (`MouseAction`) and right-click (`MouseForce1`) to return `CombatInputOutcome::None`. Auto-selecting the first active learned skill (or basic attack skill `1`) when `selected_skill.is_none()` restores immediate combat responsiveness.


---

## Addendum 2 (2026-12-08) — `0x0d` Rust Mapping Correction & Unknowns `U-22-23-1` / `U-22-23-2`

- **Used by:** [TASK-22-23-01](../tasks/FEAT-22/Task-22-23-01.md), [TASK-22-23-02](../tasks/FEAT-22/Task-22-23-02.md)
- **Confidence:** `observed` (`z_unpacked.exe` `0x0049d35b..0x0049d450` via `objdump -d -M intel`; `crates/jx2-world/src/fsm.rs`, `sync.rs`, `crates/jx2-protocol/src/npc.rs`)

1. **Correction to Addendum (2026-12-08) §1:** `Doing = 0x0d` is `NpcDoing::SpecialSkill` (`fsm.rs`, `13`), not `NpcDoing::Special1` (`14`). `INITIAL_DOING_TABLE[0x0d] = 14` maps through `doing_from_command_id(0x0e)` to `NpcDoing::SpecialSkill`; `Special1` is never set by `sync.rs`.
2. **Client gate:** `SendClientCommand` `Command 2` (`MoveTo`) at `0x0049d35b..0x0049d4a6` calls `KNpc::IsDoing` (`0x00422660`) for `7, 8, 0xd, 0x11, 0xf, 0xe, 0x10, 2, 9, 0xa, 0xb, 5, 0x15…`; any hit jumps to `0x0049d4a6` (command rejected). The legacy client therefore does **not** send `MoveTo` while `m_Doing == 0x0d`.
3. **U-22-23-1:** how the legacy client leaves Sit (`C2S 0x24 cmd=1` stand-up first, versus staying blocked) is not yet observed. Owner: a future task; `NpcDoing::blocks_client_move` must not change until resolved. `TASK-22-23-01` does not touch `fsm.rs`.
4. **U-22-23-2:** no `z_unpacked.exe` VA has been observed for the initial `selected_skill`. `TASK-22-23-02` applies an explicit playability policy: prefer learned skill `1`, else the first learned skill with `skill_type % 100` in `-1..=2`.
5. **Corrections of fact for task authors:** `C2sNpcCommandSync` already encodes 18 bytes for `MoveTo` (`npc.rs` `w_length()` method; there is no `w_length` field); the map ID source is `GameSession::sim.world.subworld.subworld_id`; skill sync arrives as `ServerPacket::PlayerAttrSync` (`S2C 0x32`) through `WorldSyncHandler::handle_packet` → `local_skills.apply_learned_level`.

---

## Addendum 3 (2026-12-10) — Correction to §3: Do Not Emit `SmoothDrift` Without Mutating `WorldEntity.spatial`

- **Used by:** [TASK-22-53](../tasks/FEAT-22/Task-22-53.md)
- **Evidence:** [stationary-camera-shake-reconciliation.md](stationary-camera-shake-reconciliation.md)

The remark in §3 stating *"jx2-nav adds non-destructive visual LERP decay on top without mutating `MapCellCoord`"* was inaccurate. `VisualPositionReconciler::apply_event(SmoothDrift)` (`crates/jx2-nav/src/reconciler.rs`) adds `old_mps - new_mps` under the post-snap invariant that `authoritative_mps` already moved to `new_mps`. Emitting `SmoothDrift` in `crates/jx2-world/src/sync.rs` without mutating `WorldEntity.spatial` (for local `delta <= 400`, or remote `51..=200` `NpcCommand::Walk`) kicks `visual_mps` in the opposite direction (`old + (old - target)`) and triggers an infinite 3 Hz stationary camera shake on every 6-tick `S2C 0x25` sync. Legacy `z_unpacked.exe` (`0x004e4dfe: je 0x4e4e9d`) performs no visual offset when `<= 400` MPS and no snap gate is active.

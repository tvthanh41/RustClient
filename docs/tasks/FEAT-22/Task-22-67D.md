# TASK-22-67D: Wire `S2C 0x7e` NPC-linked missile spawn (`CreateMissle2`) and decode `S2C 0x76`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** [TASK-22-67B](Task-22-67B.md) (must be Completed)
- **Evidence:** [docs/evidence/skill-missile-spawn-collision-and-3e-parity.md](../../evidence/skill-missile-spawn-collision-and-3e-parity.md) — §2 (`0x004e5640..0x004e5b50`, `0x0059abe0`, `0x004e5dd0..0x004e5e10`, `U-22-67D-1`)

## Goal
Complete the `TODO(FEAT-11-05C)` missile tail in `WorldSyncHandler::on_npc_med_sync` (`S2C 0x7e`, `CreateMissle2`) so server-driven NPC-linked projectiles spawn and bind properly, and decode 4-byte `S2C 0x76` in `jx2-protocol`.

## STOP — report back, do not improvise, if:
- `S2C 0x76` (`0x004e5dd0 -> 0x004ef310`) mutates map/missile state in `z_unpacked.exe` that is not documented in evidence (`U-22-67D-1`): inspect `0x004ef310` first and record an addendum in `skill-missile-spawn-collision-and-3e-parity.md` before wiring a consumer, or keep it decoded & traced only if it is a no-op/server-only stub.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `S2cNpcMedSync` (`crates/jx2-protocol/src/npc.rs`), `S2cOpcode` (`crates/jx2-protocol/src/opcode.rs`), and `WorldSyncHandler::on_npc_med_sync` (`crates/jx2-world/src/sync.rs`).

## Steps
### Step 1 — `crates/jx2-protocol/src/opcode.rs`, `combat.rs`, `dispatcher.rs`
1. Add `S2cOpcode::MissileSync0x76 = 0x76` (or `MissileStateSync = 0x76`, `PacketLengthSpec::Fixed(4)`, matching `G_N_S2C_PROTOCOL_SIZE[0x76 - 0x20] == 4`).
2. Add `S2cMissileStateSync` in `combat.rs` decoding `[opcode=0x76, param1: u16, param2: u8]` (`0x004e5dd0..0x004e5e0c`) and dispatch it in `dispatcher.rs`.

Run: `cargo test -p jx2-protocol --test missile_wire_tests --test s2c_opcode_table_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-world/src/sync.rs`, symbol `WorldSyncHandler::on_npc_med_sync`
1. Inspect `0x004e5a2b..0x004e5b45` (`KSkill::CreateMissle2` `0x0059abe0`): when `word_param` resolves to a valid skill with a `missile_id > 0` (and `byte_param2` parameter), spawn the NPC-linked missile via `world.missiles` anchored/linked to the NPC (`p.id`, `p.related_id`, `(p.mps_x, p.mps_y)`, `p.dir & 0x3f`) and replace the previous linked missile if one was tracked for `p.id`.
2. Handle `ServerPacket::MissileStateSync` cleanly in `WorldSyncHandler::handle_packet` (dispatching per `0x004ef310` if applicable or tracing debug if `U-22-67D-1` shows server-only/empty stub).

Run: `cargo test -p jx2-world --lib`
Expect: all unit tests pass, 0 failed.

### Step 3 — NEW `crates/jx2-world/tests/missile_npc_sync_tests.rs`
1. Test `S2C 0x7e` (`S2cNpcMedSync`) spawning an NPC-linked missile when `word_param` maps to a skill with a missile, and updating/replacing it on subsequent `0x7e` packets.
2. Test `S2C 0x76` round-trip decode + `WorldSyncHandler` handling without dropping frames as `RawUnknown`.

Run: `cargo test -p jx2-world --test missile_npc_sync_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-world/tests/network_sync_tests.rs` (> 3,500 lines — read/run only, do not append).
- `S2cNpcMedSync` existing NPC spawn/position behavior for non-missile `word_param` skills.

## Done when
- [x] `S2C 0x76` decodes cleanly as 4 bytes without falling into `RawUnknown`.
- [x] `WorldSyncHandler::on_npc_med_sync` spawns NPC-linked missiles for `0x7e` (`TODO(FEAT-11-05C)` resolved).
- [x] NEW `missile_npc_sync_tests` passes (production caller: `WorldSyncHandler::handle_packet -> on_npc_med_sync`).
- [x] Scoped tests pass: `cargo test -p jx2-protocol --test missile_wire_tests --test s2c_opcode_table_tests` and `cargo test -p jx2-world --test missile_npc_sync_tests --test network_sync_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-protocol --test missile_wire_tests --test s2c_opcode_table_tests -p jx2-world --test missile_npc_sync_tests -- -D warnings` and `cargo fmt -p jx2-protocol -p jx2-world -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Decoded 4-byte S2C 0x76 (`S2cMissileStateSync`), recorded `U-22-67D-1`/`CreateMissle2` addendum, wired `on_npc_med_sync` NPC-linked missile spawn/replace + `missile_npc_sync_tests`; tests 63 passed; clippy/fmt clean
- 2026-12-11: 4 Neon — fix iteration 1: wired `byte_param2`->`attr_c1` bit `0x400`, shared Lua `SkillMissileOverrides` for `0x7e`, fixed addendum `+0x54`/`+0x58` + skip note, removed no-op SFX drain, added tests; tests 148 passed

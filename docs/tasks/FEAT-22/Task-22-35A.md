# TASK-22-35A: Decode `S2C 0x60` `SyncFrame`, consume `S2C 0x28` type 8, and rename unverified `0x61/0x63/0x68/0x69` placeholders

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — issue #9 protocol review: live S2C opcodes decoded as `RawUnknown`, misnamed placeholders)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** TASK-22-34C (must be Completed; `game_session.rs` and `host.rs` are shared)
- **Evidence:** [docs/evidence/live-protocol-and-movement-audit.md](../../evidence/live-protocol-and-movement-audit.md) — §3 `P-5`, `P-6`, §5 (`U-22-35-1`); size/handler table [gameserver-s2c-demux-and-handshake.md](../../evidence/gameserver-s2c-demux-and-handshake.md) line 60 (`0x60`, handler `0x004eb830`)

## Goal
`S2C 0x60` (244× per login) decodes to a typed `ServerPacket::SyncFrame`, `S2C 0x28` type 8 is consumed explicitly instead of falling into the world simulation, and the four placeholders whose names were never verified are renamed to the crate's `Unverified0x..` convention.

## STOP — report back, do not improvise, if:
- A snippet below does not match its anchor symbol, or `git grep -n -E "NpcRunSync|NpcStandSync|NpcSitSync|NpcRideSync" -- crates` finds a user outside `opcode.rs` and `tests/s2c_opcode_table_tests.rs`.
- **U-22-35-1** Payloads of live `S2C 0x69, 0x70, 0x8d, 0x92` are undecoded: do not add codecs here; reverse them first (evidence §5). `0x69`'s 5-byte frame stays opaque.
- **U-22-35-2** How the `0x60` frame counter maps to the shichen clock (`host.rs` `~9452`, `TODO(FEAT-22-14B)`) is unobserved (handler `0x004eb830`): this task does NOT touch the clock; `TODO(FEAT-22-14B)` stays the tracked owner.
- **U-22-35-3** What the client does with `S2C 0x28` type 8 (`Open('nvnHall', 0)`, `Open([[DailyGuide]], 1)`) is unobserved; this task consumes it with a debug trace only.
- TASK-22-37A has not rebased on this task's `opcode.rs` edits (it edits the `0x64`/`0x66`/`0x5d` arms of the same matches; do not touch those).

## Pre-flight
1. `git status` clean; on the branch above.
2. `git grep -n -E "NpcRunSync|NpcStandSync|NpcSitSync|NpcRideSync" -- crates` returns hits only in `crates/jx2-protocol/src/opcode.rs` (4 per name) and `crates/jx2-protocol/tests/s2c_opcode_table_tests.rs`.

## Steps
### Step 1 — `crates/jx2-protocol/src/opcode.rs`, `enum S2cOpcode` and its three matches (`length_spec`, `name`, `TryFrom<u8>`)
Rename in all four places (keep discriminants and length specs byte-identical; the sizes are evidence-verified, only the names were guesses):

| Old | New | `name()` string |
| :-- | :-- | :-- |
| `NpcRunSync = 0x61` | `Unverified0x61 = 0x61` | `"S2C_Unverified0x61"` |
| `NpcStandSync = 0x63` | `Unverified0x63 = 0x63` | `"S2C_Unverified0x63"` |
| `NpcSitSync = 0x68` | `Unverified0x68 = 0x68` | `"S2C_Unverified0x68"` |
| `NpcRideSync = 0x69` | `Unverified0x69 = 0x69` | `"S2C_Unverified0x69"` |

Add above the `Unverified0x61` enum line: `// 0x61/0x63/0x68/0x69: sizes verified (docs/evidence/gameserver-s2c-demux-and-handshake.md line 60); legacy names never were (U-22-35-1).` Do not rename `NpcAttackSync`/`NpcHurtSync` (TASK-22-37A).

### Step 2 — `crates/jx2-protocol/src/dispatcher.rs`, `enum ServerPacket`, `opcode`, `encode`, `decode_s2c`
Mirror the inline `SyncTime` variant. Add after `SyncEnd`:

```rust
    /// `S2C 0x60` (5 B, `0x004eb830`): server frame counter sent with every 55 ms tick.
    SyncFrame {
        frame: u32,
    },
```
`opcode`: `Self::SyncFrame { .. } => S2cOpcode::SyncFrame as u8,`. `encode`:

```rust
            Self::SyncFrame { frame } => {
                writer.write_u8(S2cOpcode::SyncFrame as u8);
                writer.write_u32_le(*frame);
                Ok(())
            }
```
`decode_s2c`, before the `Ok(S2cOpcode::SyncWorld)` arm:

```rust
            Ok(S2cOpcode::SyncFrame) => {
                let _opcode = reader.read_u8()?;
                Ok(ServerPacket::SyncFrame {
                    frame: reader.read_u32_le()?,
                })
            }
```
Run: `cargo check -p jx2-protocol`
Expect: compiles; if `E0004` names a downstream exhaustive `ServerPacket` match, add the arm in Step 3 only.

### Step 3 — `crates/jx2-app/src/game_session.rs`, symbol `feed_network_frame_inner` (`let applied = match &packet`)
Next to the `ServerPacket::SyncTime { client_tick, .. }` arm add (the frame has no Rust consumer until U-22-35-2 is resolved, so nothing is stored):

```rust
            ServerPacket::SyncFrame { .. } => true,
```
In the `ServerPacket::PlayerShowChat(p)` `None => match p.msg_type {` block add before `_ =>`:

```rust
                    8 => {
                        tracing::debug!(msg = %p.msg, "S2C 0x28 type 8 (U-22-35-3): consumed without a dialog");
                        true
                    }
```

### Step 4 — `crates/jx2-protocol/tests/s2c_opcode_table_tests.rs` (209 lines, existing subject file)
In `eight_remediated_s2c_opcodes_match_z_unpacked_evidence` replace `S2cOpcode::NpcRunSync` / `NpcStandSync` / `NpcSitSync` / `NpcRideSync` with `Unverified0x61` / `Unverified0x63` / `Unverified0x68` / `Unverified0x69` (assertions unchanged). Append:

```rust
#[test]
fn sync_frame_0x60_round_trips_as_typed_packet() {
    let mut dispatcher = ProtocolDispatcher::new();
    let packet = ServerPacket::SyncFrame { frame: 0x0102_0304 };
    let frame = dispatcher.encode_s2c(&packet).expect("encode").to_vec();
    assert_eq!(frame, vec![0x60, 0x04, 0x03, 0x02, 0x01]);
    assert_eq!(dispatcher.decode_s2c(&frame).expect("decode"), packet);
}

#[test]
fn unverified_placeholders_keep_evidence_sizes() {
    assert_eq!(S2cOpcode::try_from(0x69), Ok(S2cOpcode::Unverified0x69));
    assert_eq!(S2cOpcode::Unverified0x69.name(), "S2C_Unverified0x69");
}
```
Import `ProtocolDispatcher` and `ServerPacket` from `jx2_protocol` if the file does not already.

### Step 5 — `crates/jx2-protocol/tests/dialog_protocol_tests.rs` (356 lines)
Next to the existing `assert_eq!(sys_chat.as_dialog_view(), None);` (`~line 92`) add a type-8 packet built by copying the `sys_chat` literal with `msg_type: 8` and `msg: "Open('nvnHall', 0)".to_string()`; assert `as_dialog_view() == None` (type 8 must never open an NPC dialog).

### Step 6 — `crates/jx2-app/tests/npc_dialog_session_tests.rs` (713 lines)
Append `show_chat_type_8_is_consumed_without_opening_a_dialog`: reuse the file's existing `S2C 0x28` frame builder (copy the one used by its `Say` test), set `msg_type = 8`, feed it with `GameSession::feed_network_frame`, assert the call returns `Ok(true)` and the same accessor the `Say` test uses to assert "no dialog" still reports closed.

Run: `cargo test -p jx2-protocol --test s2c_opcode_table_tests --test dialog_protocol_tests --test opcode_tests --test dispatcher_integration_tests`; `cargo test -p jx2-app --test npc_dialog_session_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- `0x5d`, `0x64`, `0x66` codecs and renames (TASK-22-37A); the shichen clock and `TODO(FEAT-22-14B)` (U-22-35-2); payload decoding of `0x69/0x70/0x8d/0x92` (U-22-35-1); `as_dialog_view` itself (type 8 intentionally stays `None`).

## Done when
- [x] `ProtocolDispatcher::decode_s2c(&[0x60, 4, 3, 2, 1])` returns `ServerPacket::SyncFrame { frame: 0x0102_0304 }` and re-encodes byte-identically.
- [x] Tests `sync_frame_0x60_round_trips_as_typed_packet` and `show_chat_type_8_is_consumed_without_opening_a_dialog` pass (production caller: `GameSession::feed_network_frame -> ProtocolDispatcher::decode_s2c -> match &packet`).
- [x] Scoped tests pass: `cargo test -p jx2-protocol --lib` and the Step 6 commands.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-protocol --lib --test s2c_opcode_table_tests -- -D warnings`; `cargo clippy -p jx2-app --lib --test npc_dialog_session_tests -- -D warnings`; `cargo check -p jx2-world -p jx2-screens`; `cargo fmt -p jx2-protocol -p jx2-app -- --check`.
- [x] Sweep: `git grep -n -E "NpcRunSync|NpcStandSync|NpcSitSync|NpcRideSync" -- crates` returns 0 hits.
- [x] No field/state is written but never read (`SyncFrame.frame` is only decoded; recorded as U-22-35-2, no session field added).

## Log (one line per work session, maximum 5)
- 2026-12-09: Renamed `0x61/0x63/0x68/0x69` to `Unverified0x..`, added `ServerPacket::SyncFrame` (`0x60`) codec & `S2C 0x28` type-8 handling, and added protocol/session tests; `review-10-1` approved.

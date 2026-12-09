# TASK-22-37A: Decode `S2C 0x5d`, `0x66`, and `0x64` system-message packets

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — user issue #8, no system notifications in chat)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-35A (must be Completed; it edits the `0x60/0x61/0x63/0x68/0x69` arms of the same `opcode.rs` matches and `s2c_opcode_table_tests.rs`)
- **Evidence:** [docs/evidence/f5-route-sync-and-chat-sysmsg.md](../../evidence/f5-route-sync-and-chat-sysmsg.md) — §3 (opcode table rows `0x5d`, `0x66`, `0x51`, `0x98`, `0x64`)

## Goal
Replace the `NpcHurtSync` (`0x66`) and `NpcAttackSync` (`0x64`) placeholders with real system-message codecs and add `0x5d`, so the server's `Msg2Player` and formatted notices reach `ServerPacket`. `0x51` / `0x98` already expose `msg_id` and text, so no change there.

## STOP — report back, do not improvise, if:
- A snippet below does not match the code at its anchor symbol (re-anchor by symbol; `35A` may have moved lines).
- `git grep -n -E "NpcHurtSync|NpcAttackSync" -- crates` finds a user outside `opcode.rs` and `s2c_opcode_table_tests.rs`.
- `cargo check -p jx2-world -p jx2-app -p jx2-screens` reports `E0004` non-exhaustive `ServerPacket` match (a consumer needs a `_` arm; report it).

## Pre-flight
1. `git status` clean; on the branch above; TASK-22-35A is Completed.
2. `git grep -n -E "NpcHurtSync|NpcAttackSync" -- crates` returns hits only in `opcode.rs` and `tests/s2c_opcode_table_tests.rs`.

## Steps
### Step 1 — `crates/jx2-protocol/src/opcode.rs`, `enum S2cOpcode` and its four matches
- Enum: after `StallRestoreSync = 0x5b,` add `SystemMessageText = 0x5d,`; rename `NpcAttackSync = 0x64` to `SystemMessageFormat2 = 0x64` and `NpcHurtSync = 0x66` to `SystemMessageParam = 0x66`.
- `length_spec`: add `Self::SystemMessageText => PacketLengthSpec::Fixed(135),`; replace the `NpcAttackSync` arm with the first block below; rename `NpcHurtSync` to `SystemMessageParam` (still `Fixed(135)`).
- `name`: `"S2C_SystemMessageText"`, `"S2C_SystemMessageFormat2"`, `"S2C_SystemMessageParam"`. `TryFrom<u8>`: add `0x5d => Ok(Self::SystemMessageText),` and rename the `0x64` / `0x66` targets.

```rust
            // 0x64: [opcode, u32 wLength, u16 msg_id, NUL s1, NUL s2] (docs/evidence/f5-route-sync-and-chat-sysmsg.md §3).
            Self::SystemMessageFormat2 => PacketLengthSpec::VariableU32AtOffset1 {
                min_size: 9,
                max_size: 4096,
            },
```

### Step 2 — `crates/jx2-protocol/src/social.rs`, append three packet types
```rust
const SYSTEM_MESSAGE_FRAME_SIZE: usize = 135;
const SYSTEM_MESSAGE_TEXT_LEN: usize = 128;

fn read_system_message_fixed_header(reader: &mut PacketReader<'_>, opcode: u8) -> Result<(), ProtocolError> {
    let actual = reader.remaining();
    let op = reader.read_u8()?;
    if op != opcode {
        return Err(ProtocolError::UnknownS2cOpcode(op));
    }
    if actual != SYSTEM_MESSAGE_FRAME_SIZE {
        return Err(ProtocolError::LengthMismatch { opcode, expected: SYSTEM_MESSAGE_FRAME_SIZE, actual });
    }
    Ok(())
}

/// `S2C 0x5d` (`Msg2Player`, 135 B): `+1..+7` padding, `+7` `char[128]` NUL TCVN3; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cSystemMessageText {
    pub text: String,
}

impl S2cSystemMessageText {
    pub const OPCODE: u8 = S2cOpcode::SystemMessageText as u8;
}

impl GamePacket for S2cSystemMessageText {
    fn opcode(&self) -> u8 {
        Self::OPCODE
    }
}

impl EncodePacket for S2cSystemMessageText {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(Self::OPCODE);
        writer.write_bytes(&[0u8; 6]);
        writer.write_fixed_tcvn3_str(&self.text, SYSTEM_MESSAGE_TEXT_LEN);
        Ok(())
    }
}

impl DecodePacket for S2cSystemMessageText {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        read_system_message_fixed_header(reader, Self::OPCODE)?;
        reader.read_bytes(6)?;
        Ok(Self { text: reader.read_fixed_tcvn3_str(SYSTEM_MESSAGE_TEXT_LEN)? })
    }
}
```
Add `S2cSystemMessageParam { pub param: i16, pub text: String }` with the same shape (`OPCODE = S2cOpcode::SystemMessageParam`): doc `/// S2C 0x66 (135 B): +1 u32 always 0, +5 i16 param, +7 char[128] NUL TCVN3; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §3.`; encode writes `write_u8(OPCODE); write_u32_le(0); write_i16_le(self.param); write_fixed_tcvn3_str(&self.text, 128)`; decode calls `read_system_message_fixed_header`, `reader.read_u32_le()?`, then `param = reader.read_i16_le()?` and the text. Then:

```rust
/// `S2C 0x64` (variable): `[opcode, u32 wLength, u16 msg_id, NUL s1, NUL s2]`; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cSystemMessageFormat2 {
    pub msg_id: u16,
    pub arg1: String,
    pub arg2: String,
}

impl S2cSystemMessageFormat2 {
    pub const OPCODE: u8 = S2cOpcode::SystemMessageFormat2 as u8;
    pub const HEADER_SIZE: usize = 7;
    pub const MAX_PACKET_SIZE: usize = 4096;
}
```
with `GamePacket` as above; encode: `let (mut a, mut b) = (utf8_to_tcvn3(&self.arg1), utf8_to_tcvn3(&self.arg2)); a.push(0); b.push(0);` then `writer.write_s2c_variable_u32_header(Self::OPCODE, Self::HEADER_SIZE + a.len() + b.len(), Some(Self::MAX_PACKET_SIZE))?; writer.write_u16_le(self.msg_id); writer.write_bytes(&a); writer.write_bytes(&b);` (use `jx2_data::utf8_to_tcvn3`). Decode: `let total = read_s2c_variable_u32_header(reader, Self::OPCODE, Self::HEADER_SIZE + 2, Some(Self::MAX_PACKET_SIZE))?; let msg_id = reader.read_u16_le()?; let body = reader.read_bytes(total - Self::HEADER_SIZE)?; let mut parts = body.splitn(3, |b| *b == 0);` and `arg1` / `arg2` = `jx2_data::tcvn3_to_utf8(parts.next().unwrap_or_default())`.

### Step 3 — `crates/jx2-protocol/src/dispatcher.rs` and `lib.rs`
Add the three types to `use crate::social::{..}` and to the `pub use social::{..}` list in `lib.rs`. In `enum ServerPacket` add `SystemMessageText(S2cSystemMessageText), SystemMessageParam(S2cSystemMessageParam), SystemMessageFormat2(S2cSystemMessageFormat2),`; in `fn opcode` and the encode match add `Self::<Variant>(p) => p.opcode(),` / `p.encode(writer),`; in `decode_s2c` before the `Ok(_)` fallback add:

```rust
            Ok(S2cOpcode::SystemMessageText) => {
                S2cSystemMessageText::decode(&mut reader).map(ServerPacket::SystemMessageText)
            }
```
and the same two arms for `SystemMessageParam` and `SystemMessageFormat2`.

### Step 4 — `crates/jx2-protocol/tests/s2c_opcode_table_tests.rs`
In `eight_remediated_s2c_opcodes_match_z_unpacked_evidence` replace `S2cOpcode::NpcAttackSync.length_spec(), var_default` with `S2cOpcode::SystemMessageFormat2.length_spec(), PacketLengthSpec::VariableU32AtOffset1 { min_size: 9, max_size: 4096 }` and `S2cOpcode::NpcHurtSync` with `S2cOpcode::SystemMessageParam`.

### Step 5 — NEW `crates/jx2-protocol/tests/sysmsg_protocol_tests.rs`
Build byte-exact frames, decode with `ProtocolDispatcher::decode_s2c`, re-encode with `encode_s2c` and compare:
- `0x5d`: `vec![0u8; 135]`, `[0] = 0x5d`, `b"Xin chao"` at `[7..15]` → `ServerPacket::SystemMessageText` text `"Xin chao"`; re-encode equals the frame.
- `0x66`: `[0] = 0x66`, `(-3i16).to_le_bytes()` at `[5..7]`, text at `[7..]` → `param == -3`; re-encode equals; a 134-byte frame is `Err`.
- `0x64`: `[0x64, 10,0,0,0, 0xdc,0x05, b'A',0, b'B',0]` → `msg_id 1500, arg1 "A", arg2 "B"`; `[0x64, 8,0,0,0, 0xdc,0x05, b'A',0]` → `arg2 ""`; both re-encode equal.
- Real pcap Frame #3 `[0x51, 7,0,0,0, 0xdc,0x05, 0]` → `ServerPacket::TaskProgressText(S2cTaskProgressText::new(1500, ""))`; `[0x98, 12,0,0,0, 0x21,0, 3,0, 9,0, b'x',0]` → `msg_id 0x21, cur_val 3, max_val 9, target_name "x"`.
- `S2cOpcode::try_from(0x5d) == Ok(SystemMessageText)`, `validate_s2c_frame(&[0x5d; 135]) == Ok(135)`.

Run: `cargo test -p jx2-protocol --test sysmsg_protocol_tests --test s2c_opcode_table_tests --test opcode_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- Placeholders `0x60/0x61/0x63/0x68/0x69` (TASK-22-35A); `S2cSystemMessageId` (`0x42`); `S2cTaskProgressText/Packed` codecs.
- Any `GameSession` / chat routing (TASK-22-37B).

## Done when
- [x] `0x5d`/`0x66`/`0x64` frames decode to the three new `ServerPacket` variants and re-encode byte-identically.
- [x] Test `sysmsg_protocol_tests` passes (production caller: `GameSession::feed_network_frame -> ProtocolDispatcher::decode_s2c`, consumed by TASK-22-37B).
- [x] Scoped tests pass: `cargo test -p jx2-protocol --lib` and `--test sysmsg_protocol_tests --test s2c_opcode_table_tests --test opcode_tests --test dispatcher_integration_tests --test quest_protocol_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-protocol --lib --test sysmsg_protocol_tests -- -D warnings`; `cargo check -p jx2-world -p jx2-app -p jx2-screens`; `cargo fmt -p jx2-protocol -- --check`.
- [x] Sweep: `git grep -n -E "NpcHurtSync|NpcAttackSync" -- crates` returns 0 hits.
- [x] No field/state is written but never read (`param`, `arg1`, `arg2`, `text` are consumed by TASK-22-37B; the wire `u32 0` at `0x66 +1` is a documented constant).

## Log (one line per work session, maximum 5)
- 2026-12-09: Added `S2cSystemMessageText` (`0x5d`), `S2cSystemMessageParam` (`0x66`), `S2cSystemMessageFormat2` (`0x64`) codecs, retired `NpcHurtSync`/`NpcAttackSync`, and added `sysmsg_protocol_tests.rs`; `review-13-1` approved.

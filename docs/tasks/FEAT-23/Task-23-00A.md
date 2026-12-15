# TASK-23-00A: [SUBAGENT-00] Implement missing S2C and C2S wire codecs in `jx2-protocol`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 4h — stop and re-plan before exceeding 6h
- **Depends on:** None
- **Evidence:** [docs/evidence/parity-audit-protocol-and-opcodes.md](../../evidence/parity-audit-protocol-and-opcodes.md) — sections 1–5, `U-23-PROTO-1`, `U-23-PROTO-2`

## Goal
Add typed S2C/C2S codecs in `jx2-protocol` for the live-dropped S2C opcodes (`0x41, 0x4c, 0x55, 0x70, 0x78, 0x80, 0x8d, 0x92, 0x9b, 0x9d`), typed `S2C 0x3a` PK payloads, `S2C 0x33/0x17`, generic `S2C 0x32/0x07`, and missing C2S feature opcodes so Stage 1 workstreams never touch `jx2-protocol`.

## STOP — report back, do not improvise, if:
- `z_unpacked.exe` SHA-256 differs from `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`.
- Disassembling a `KProtocolProcess` VA for an uncaptured S2C/C2S opcode leaves field offsets ambiguous (`U-23-PROTO-1` / `U-23-PROTO-2`).
- Any public `ServerPacket` or `ClientPacket` signature break fails `jx2-app` or `jx2-world` compilation outside additive variants.

## Pre-flight
1. `git status` clean; on branch `feat/FEAT-23-full-legacy-parity`.
2. Confirm `G_N_S2C_PROTOCOL_SIZE` (`0x008f760c`) and `KProtocolProcess` VAs match `parity-audit-protocol-and-opcodes.md` §2.

## Steps
### Step 1 — `crates/jx2-protocol/src/opcode.rs`, enums `S2cOpcode` & `C2sOpcode`
Add missing `S2cOpcode` variants for live-dropped `0x4c, 0x78, 0x80, 0x8d, 0x92, 0x9b, 0x9d` and missing `C2sOpcode` slots (`0x2f, 0x4e, 0x4f, 0x56, 0x5d, 0x5e, 0x70, 0x72, 0x73`) matching `G_N_S2C_PROTOCOL_SIZE` and `G_N_PROTOCOL_SIZE`.

Run: `cargo test -p jx2-protocol --test s2c_opcode_table_tests`
Expect: all opcode size assertions pass, 0 failed.

### Step 2 — `crates/jx2-protocol/src/{combat.rs,dialog.rs,item.rs,npc.rs,player.rs,quest.rs,social.rs}`, wire structs
1. Replace opaque `S2cPlayerPkSync { sub_cmd, payload: Vec<u8> }` (`combat.rs`) with typed variants for `sub_cmd 1..=5` (preserving spar target ID in `sub 4`).
2. Add typed S2C structs for `0x41, 0x4c, 0x55, 0x70, 0x78, 0x80, 0x8d, 0x92, 0x9b, 0x9d`, `0x33/0x17`, generic `0x32/0x07 { ui_id, param }`, and remaining `0x62` Tong / `0x3e` Relation / `0x7f` MasterPrentice sub-cmds verified in `z_unpacked.exe`.
3. Add typed C2S structs for `0x2c..0x33, 0x3a, 0x3d..0x3f, 0x4b, 0x50, 0x53, 0x58..0x5c, 0x61..0x64, 0x68..0x6f` and missing `C2S 0x48` Tong sub-cmds.

Run: `cargo test -p jx2-protocol --lib`
Expect: all codec unit tests pass, 0 failed.

### Step 3 — `crates/jx2-protocol/src/dispatcher.rs` & `crates/jx2-protocol/tests/parity_protocol_tests.rs`
Wire all new S2C decoders in `ProtocolDispatcher::decode_s2c` and C2S encoders in `ProtocolDispatcher::encode_c2s`, and add roundtrip + binary-fixture tests in `crates/jx2-protocol/tests/parity_protocol_tests.rs`.

Run: `cargo test -p jx2-protocol --test parity_protocol_tests`
Expect: all parity roundtrip tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-app/**`, `crates/jx2-world/**`, `crates/jx2-ui/**`, `crates/jx2-screens/**` (handled in `TASK-23-00C` and Stage 1).

## Done when
- [x] Live-dropped S2C opcodes `0x41, 0x4c, 0x55, 0x70, 0x78, 0x80, 0x8d, 0x92, 0x9b, 0x9d` decode to typed `ServerPacket` variants (production caller: `ProtocolDispatcher::decode_s2c`)
- [x] Missing C2S codecs (`0x2c..0x33, 0x3a, 0x3d..0x3f, 0x4b, 0x50, 0x53, 0x58..0x5c, 0x61..0x64, 0x68..0x6f`) encode cleanly via `ProtocolDispatcher::encode_c2s`
- [x] Test `parity_protocol_tests` passes in `crates/jx2-protocol/tests/parity_protocol_tests.rs`
- [x] Scoped tests pass: `cargo test -p jx2-protocol --lib`, `cargo test -p jx2-protocol --test parity_protocol_tests`, `cargo test -p jx2-protocol --test s2c_opcode_table_tests`, `cargo test -p jx2-protocol --test dispatcher_integration_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-protocol --lib --test parity_protocol_tests --test s2c_opcode_table_tests --test dispatcher_integration_tests -- -D warnings`, `cargo check -p jx2-app -p jx2-world`, and `cargo fmt -p jx2-protocol -- --check`
- [x] No field/state is written without documentation or consumer (`U-23-PROTO-*` marked if still pending Stage 1)

## Log (one line per work session, maximum 5)
- 2026-12-15: Completed via Swarm (`exec-1-r` / `fix-1-1` `gemini-4-hydrogen-high`, `review-1-2` `gemini-4-neon-high` APPROVED).

# TASK-22-03B: Add `SyncEnd` (`0x21`/`0x22`) & `SyncTime` (`0x20`) codecs and fix `jx2-net` `0xe6 -> 0x20` 9-byte pong

- **Status:** `[x]` Completed
- **Severity:** `CRITICAL`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 1 `T1-04`, `T1-05`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-03A` (must be Completed)
- **Evidence:** [docs/evidence/gameserver-s2c-demux-and-handshake.md](../../evidence/gameserver-s2c-demux-and-handshake.md) — §4 (`SyncEnd` & `SyncTime` wire layouts)

## Goal
Add `SyncEnd` (`S2C 0x21` / `C2S 0x22`) and `SyncTime` (`S2C 0x20` / `C2S 0x20`) packet codecs in `jx2-protocol`, align `jx2-world/tests/tick_tests.rs`, and fix `jx2-net`'s heartbeat pong detection (`0xe6` 5B -> `0x20` 9B).

## STOP — report back, do not improvise, if:
- Any downstream crate has a non-exhaustive match on `ServerPacket` or `ClientPacket` that fails to compile after adding `SyncEnd`/`SyncTime` outside `jx2-protocol`, `jx2-world`, and `jx2-app`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-protocol/src/{opcode.rs, dispatcher.rs}`, `crates/jx2-world/tests/tick_tests.rs` (`~lines 600-615`), and `crates/jx2-net/src/{heartbeat.rs, session.rs}` (`~lines 250-270`).

## Steps
### Step 1 — `crates/jx2-protocol/src/{opcode.rs, dispatcher.rs}`, add `SyncEnd` and `SyncTime` codecs
1. In `opcode.rs`:
   - Add `C2sOpcode::SyncTime = 0x20` (`Fixed(5)`) and `C2sOpcode::SyncEnd = 0x22` (`Fixed(1)`).
   - Rename `S2cOpcode::PlayerStateSync = 0x21` -> `S2cOpcode::SyncEnd = 0x21` (`Fixed(1)`, `"S2C_SyncEnd"`).
2. In `dispatcher.rs`:
   - Add `ServerPacket::SyncTime { client_tick: u32, server_tick: u32 }` (`0x20`, 9 B: `[0x20, u32 LE, u32 LE]`) and `ServerPacket::SyncEnd` (`0x21`, 1 B: `[0x21]`).
   - Add `ClientPacket::SyncTime { client_tick: u32 }` (`0x20`, 5 B: `[0x20, u32 LE]`) and `ClientPacket::SyncEnd` (`0x22`, 1 B: `[0x22]`).
   - Wire both into `ProtocolDispatcher::decode_s2c`, `decode_c2s`, and `encode_c2s`.
3. Update existing tests:
   - `crates/jx2-protocol/tests/opcode_tests.rs` (`~lines 32-35, 294`): update `C2sOpcode::try_from(0x22)` -> `Ok(C2sOpcode::SyncEnd)` and `S2cOpcode::PlayerStateSync` -> `S2cOpcode::SyncEnd`.
   - `crates/jx2-protocol/tests/dispatcher_integration_tests.rs` (`~lines 474-488`): switch the `RawUnknown` C2S test frame from `0x20` to an unparsed C2S opcode from `G_N_PROTOCOL_SIZE` (e.g., `&[0x5d]`, 1 B), and add round-trip tests for `SyncEnd` & `SyncTime`.

Run: `cargo test -p jx2-protocol --test opcode_tests --test dispatcher_integration_tests --test s2c_burst_demux_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-world/tests/tick_tests.rs` (`~lines 605-609`), update unknown-opcode fixture
Because `S2C 0x21` is now a known `ServerPacket::SyncEnd` instead of `RawUnknown`, update `tick_tests.rs:605-609` to feed an actually unparsed 1-byte S2C opcode (e.g. `&[0x78]`) when asserting `unknown_s2c_opcodes` increments.

Run: `cargo test -p jx2-world --test tick_tests`
Expect: all tests pass, 0 failed.

### Step 3 — `crates/jx2-net/src/{heartbeat.rs, session.rs}`, fix `0xe6` -> `0x20` 9-byte pong
1. In `crates/jx2-net/src/heartbeat.rs`: change `JX2_PONG_OPCODE_RESPONSE` from `0xe6` to `0x20` (9-byte `S2C_SyncTime` response: `[0x20, u32 client_tick, u32 server_tick]`).
2. In `crates/jx2-net/src/session.rs` (`~lines 256-263`): replace `if packet.len() == 5 && (packet[0] == 0xe6 || packet[0] == 0x20)` with `if packet.len() == 9 && packet[0] == 0x20` (extracting `client_tick` from `packet[1..5]`).
3. Update any `0xe6` / 5-byte pong fixtures in `crates/jx2-net/tests/{handshake_tests.rs, session_tests.rs}`.

Run: `cargo test -p jx2-net --test handshake_tests --test session_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-net/src/codec/{crypto.rs, sbox.rs}` (0xe6 hex values in S-boxes are cipher constants, not opcodes)
- `crates/jx2-app/`, `crates/jx2-screens/` (owned by `TASK-22-04A`/`22-04B`)

## Done when
- [x] `SyncEnd` (`0x21`/`0x22`) and `SyncTime` (`0x20`) decode/encode round-trip cleanly in `jx2-protocol`
- [x] `jx2-net` recognizes 9-byte `0x20` pongs in both `heartbeat.rs` and `session.rs` (production caller: `NetworkSession::process_inbound`)
- [x] Scoped tests pass: `cargo test -p jx2-protocol --lib --test opcode_tests --test dispatcher_integration_tests --test s2c_burst_demux_tests`; `cargo test -p jx2-world --test tick_tests`; `cargo test -p jx2-net --lib --test handshake_tests --test session_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-protocol -p jx2-net --lib --tests -- -D warnings`; `cargo check -p jx2-world -p jx2-app`; `cargo fmt -p jx2-protocol -p jx2-net -p jx2-world -- --check`
- [x] Sweep: `git grep -n "0xe6" crates/jx2-net/src/heartbeat.rs crates/jx2-net/src/session.rs crates/jx2-protocol/src/` returns 0 hits
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-07: Completed and approved (scoped tests/clippy/fmt green).

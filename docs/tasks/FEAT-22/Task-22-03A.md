# TASK-22-03A: Add multi-packet S2C burst splitter (`split_s2c_tcp_frame`) and `enter_world.pcap` frame fixtures

- **Status:** `[x]` Completed
- **Severity:** `CRITICAL`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 1 `T1-01`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-01`, `TASK-22-02` (both must be Completed)
- **Evidence:** [docs/evidence/gameserver-s2c-demux-and-handshake.md](../../evidence/gameserver-s2c-demux-and-handshake.md) — §1, §5, and Addendum (2026-12-07)

## Goal
Implement `S2cBurstSplit` and `split_s2c_tcp_frame` in `jx2-protocol` to demux back-to-back S2C subpackets inside each `Standard4` GameServer TCP frame, and commit the 3 extracted raw fixtures from `enter_world.pcap` for deterministic regression testing.

## STOP — report back, do not improvise, if:
- `ServerFiles/enter_world.pcap` SHA-256 does not match `b6b330a9e912ec5e0c1276003908beb9a04793b39cdde3e76331e5f7197a9e7d`.
- Extracted `enter_world_frame{1,2,3}.bin` sizes or SHA-256 hashes do not match the Addendum table.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Verify `ServerFiles/enter_world.pcap` hash: `(Get-FileHash ServerFiles\enter_world.pcap -Algorithm SHA256).Hash` == `B6B330A9E912EC5E0C1276003908BEB9A04793B39CDDE3E76331E5F7197A9E7D`.
3. Inspect `crates/jx2-protocol/src/{dispatcher.rs, lib.rs, opcode.rs}`.

## Steps
### Step 1 — `crates/jx2-protocol/src/{dispatcher.rs, lib.rs}`, add `S2cBurstSplit` and `split_s2c_tcp_frame`
Implement and re-export from `jx2_protocol`:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S2cBurstSplit<'a> {
    pub packets: Vec<&'a [u8]>,
    pub unconsumed_offset: usize,
    pub error: Option<ProtocolError>,
}

/// Splits a stripped `Standard4` GameServer S2C TCP frame into individual subpackets
/// using `G_N_S2C_PROTOCOL_SIZE` (`z_unpacked.exe VA 0x00622d40..0x00622e80`).
pub fn split_s2c_tcp_frame(frame: &[u8]) -> S2cBurstSplit<'_> { /* ... */ }
```

Exact loop rules:
- Loop while `offset < frame.len()`:
  - Read `opcode = frame[offset]`. Look up `s2c_protocol_size(opcode)`; if `None`, set `error = Some(ProtocolError::UnknownS2cOpcode(opcode))` and `break`.
  - If `size > 0`: `len = size as usize`.
  - If `size == -1`: require `offset + 3 <= frame.len()` (else `UnexpectedEof`), read `w_len = u16::from_le_bytes([frame[offset + 1], frame[offset + 2]]) as usize`, `len = 1 + w_len` (note `z_unpacked.exe` variable S2C framing: `1`-byte opcode + `w_len`, where `w_len` includes the 2-byte length field itself; verify `w_len >= 2` else `InvalidLength`).
  - If `offset + len > frame.len()`: set `error = Some(ProtocolError::UnexpectedEof { needed: len, available: frame.len() - offset })` and `break`.
  - Push `&frame[offset..offset + len]` and advance `offset += len`.
  - **Special break (`z_unpacked.exe 0x00622e22`/`0x00622e26`):** if `opcode == 0x3c || opcode == 0x8a`, `break` cleanly with `error: None` (so `unconsumed_offset == offset`).
- Return `S2cBurstSplit { packets, unconsumed_offset: offset, error }`.

### Step 2 — Extract raw frame fixtures `crates/jx2-protocol/tests/fixtures/enter_world_frame{1,2,3}.bin`
Run the 15-line stdlib-only Python command in `docs/evidence/gameserver-s2c-demux-and-handshake.md` Addendum §1 (using `C:\msys64\ucrt64\bin\python.exe`) and verify:
- `enter_world_frame1.bin`: `6,464` B, SHA-256 `d0f3d023fe9acfb2a9f854222ccaffafc0441884ef433f25e1d497dbbba3e50b`
- `enter_world_frame2.bin`: `1` B, SHA-256 `bb7208bc9b5d7c04f1236a82a0093a5e33f40423d5ba8d4266f7092c3ba43b62`
- `enter_world_frame3.bin`: `626` B, SHA-256 `289cf91c6471bc266ffdc7121d8d12dea8c07a9e919ab2741fc66ec5e14877de`

### Step 3 — `crates/jx2-protocol/tests/s2c_burst_demux_tests.rs`, add real-fixture & edge-case tests
Create `crates/jx2-protocol/tests/s2c_burst_demux_tests.rs` using `include_bytes!("fixtures/enter_world_frame{1,2,3}.bin")`:
- Frame #1 splits into **41** subpackets, `unconsumed_offset == 6464`, `error.is_none()`, starting with `0x22` (14 B) and `0x23` (273 B), containing **7** `0x31` (`ItemSync`, 97 B each) subpackets, and `S2cPlayerNormalSync::decode` succeeds on subpacket #2.
- Frame #2 splits into **1** subpacket (`[0x21]`), `unconsumed_offset == 1`, `error.is_none()`.
- Frame #3 splits into **55** subpackets, `unconsumed_offset == 626`, `error.is_none()`.
- Synthetic tests: `0x3c` (23 B) / `0x8a` (10 B) stop cleanly with `error.is_none()`; truncated variable/fixed tail returns `Some(ProtocolError::UnexpectedEof { .. })` with prior valid packets preserved.

Run: `cargo test -p jx2-protocol --test s2c_burst_demux_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `C2sOpcode::SyncEnd`, `ServerPacket::SyncEnd`/`SyncTime`, `crates/jx2-net/`, `crates/jx2-world/` (owned by `TASK-22-03B`)
- `crates/jx2-app/`, `crates/jx2-screens/` (owned by `TASK-22-04A`/`22-04B`)

## Done when
- [x] `split_s2c_tcp_frame` demuxes Frame #1 (`41` pkts / `6,464` B), Frame #2 (`1` pkt / `1` B), and Frame #3 (`55` pkts / `626` B) with `0` unconsumed bytes and `error == None`
- [x] `s2c_burst_demux_tests` passes (production caller: `GameSession::feed_tcp_frame` wired in `TASK-22-04A`)
- [x] Scoped tests pass: `cargo test -p jx2-protocol --lib` and `cargo test -p jx2-protocol --test s2c_burst_demux_tests --test dispatcher_integration_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-protocol --lib --test s2c_burst_demux_tests --test dispatcher_integration_tests -- -D warnings` and `cargo fmt -p jx2-protocol -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-07: Completed and approved (scoped tests/clippy/fmt green; variable-length uses 4B LE u32 per evidence §1).

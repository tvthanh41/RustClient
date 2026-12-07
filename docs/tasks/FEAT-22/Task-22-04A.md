# TASK-22-04A: Add `GameSession::feed_tcp_frame`, `SyncEnd`/`SyncTime` state, and `push_system_message` in `jx2-app`

- **Status:** `[x]` Completed
- **Severity:** `CRITICAL`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 1 `T1-01`, `T1-04`, `T1-05`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-03B` (must be Completed)
- **Evidence:** [docs/evidence/gameserver-s2c-demux-and-handshake.md](../../evidence/gameserver-s2c-demux-and-handshake.md) — §1, §4, and Addendum (2026-12-07)

## Goal
Add burst-frame demuxing (`GameSession::feed_tcp_frame` + `TcpFrameSummary`), single-owner `C2S 0x22` `SyncEnd` reply queuing, `SyncTime` tick tracking, and `push_system_message` in `jx2-app`, verified against real `enter_world.pcap` fixtures.

## STOP — report back, do not improvise, if:
- `GameSession::feed_network_frame` already queues `ClientPacket::SyncEnd` elsewhere.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-app/src/{game_session.rs, lib.rs}` and confirm `crates/jx2-protocol/tests/fixtures/enter_world_frame{1,2,3}.bin` exist.

## Steps
### Step 1 — `crates/jx2-app/src/{game_session.rs, lib.rs}`, add `TcpFrameSummary`, `feed_tcp_frame`, `SyncEnd`/`SyncTime`, `push_system_message`
1. Define and re-export from `crates/jx2-app/src/lib.rs`:
```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TcpFrameSummary {
    pub packets_split: usize,
    pub packets_handled: usize,
    pub packets_failed: usize,
    pub saw_sync_end: bool,
    pub unconsumed_bytes: usize,
}
```
2. Add fields on `GameSession` with public getters (no unread state):
   - `sync_end_received: bool` (`pub fn sync_end_received(&self) -> bool`)
   - `last_sync_time_tick: Option<u32>` (`pub fn last_sync_time_tick(&self) -> Option<u32>`)
3. Implement `pub fn feed_tcp_frame(&mut self, frame: &[u8]) -> TcpFrameSummary`:
   - Call `jx2_protocol::split_s2c_tcp_frame(frame)`.
   - If `split.error` is `Some(err)`, log `tracing::warn!(unconsumed = frame.len().saturating_sub(split.unconsumed_offset), error = ?err, "S2C TCP burst split error")`.
   - For each subpacket `pkt` in `split.packets`, feed into `self.feed_network_frame(pkt)` (incrementing `packets_handled` on `Ok(true)`/`Ok(false)` and `packets_failed` + `tracing::warn!` on decode error; setting `saw_sync_end = true` when `pkt.first() == Some(&0x21)`).
4. In `GameSession::feed_network_frame`:
   - Handle `ServerPacket::SyncEnd` (**single owner** of `C2S 0x22`): set `self.sync_end_received = true` and push `ClientPacket::SyncEnd` into `self.outbound_packets`.
   - Handle `ServerPacket::SyncTime { client_tick, .. }`: set `self.last_sync_time_tick = Some(client_tick)` (do NOT subtract against `session_clock_ms`, which uses a different epoch than host `now_ms`).
5. Add `pub fn push_system_message(&mut self, text: impl Into<String>)` appending a system notice to `self.chat` (visible via `self.chat_view()`).

### Step 2 — `crates/jx2-app/tests/session_burst_handshake_tests.rs`, add real-fixture session tests
Create `crates/jx2-app/tests/session_burst_handshake_tests.rs`:
- Initialize `GameSession` with `session.configure_items(...)` (so `ItemSync` `0x31` is active; `GameSession::new` leaves `items: None`).
- Feed `enter_world_frame1.bin` via `session.feed_tcp_frame(...)`: assert `packets_split == 41`, `unconsumed_bytes == 0`, `local_player` is spawned, map `200` is synced, and `InventoryState` contains **7** items from the 7 `0x31` `ItemSync` subpackets.
- Feed `enter_world_frame2.bin` (`[0x21]`): assert `saw_sync_end == true`, `session.sync_end_received() == true`, and `session.drain_outbound_packets()` yields exactly **1** `ClientPacket::SyncEnd`.
- Feed synthetic 9-byte `S2C 0x20` (`client_tick = 12345`): assert `session.last_sync_time_tick() == Some(12345)`.
- Call `session.push_system_message("Disconnected: test")`: assert `session.chat_view()` contains the message.

Run: `cargo test -p jx2-app --test session_burst_handshake_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/` (owned by `TASK-22-04B`)
- `crates/jx2-protocol/` (completed in `TASK-22-03A`/`22-03B`)

## Done when
- [x] `GameSession::feed_tcp_frame` demuxes `enter_world_frame1.bin` (`41` pkts, `7` items) and `enter_world_frame2.bin` (queues exactly 1 `ClientPacket::SyncEnd`)
- [x] `session_burst_handshake_tests` passes (production caller: `ScreenHost::tick` wired in `TASK-22-04B`)
- [x] Scoped tests pass: `cargo test -p jx2-app --lib --test session_burst_handshake_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app --lib --test session_burst_handshake_tests -- -D warnings` and `cargo fmt -p jx2-app -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-07: Completed and approved (scoped tests/clippy/fmt green).

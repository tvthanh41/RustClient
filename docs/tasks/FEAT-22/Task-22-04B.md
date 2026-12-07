# TASK-22-04B: Wire `feed_tcp_frame`, 3-second `C2S 0x20` keepalive, and disconnect logging in `jx2-screens`

- **Status:** `[x]` Completed
- **Severity:** `CRITICAL`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 1 `T1-01`, `T1-04`, `T1-05`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-04A` (must be Completed)
- **Evidence:** [docs/evidence/gameserver-s2c-demux-and-handshake.md](../../evidence/gameserver-s2c-demux-and-handshake.md) — §1, §4, and Addendum (2026-12-07)

## Goal
Route live GameServer TCP frames through `GameSession::feed_tcp_frame` in `jx2-screens`, arm the 3-second `C2S 0x20` keepalive after `SyncEnd` without double-sending `C2S 0x22`, and surface `Disconnected` events via `tracing::warn!` and system chat.

## STOP — report back, do not improvise, if:
- `ScreenHost::tick` no longer drains `world.session.drain_outbound_packets()` into `self.game_transport.send_frame(...)`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/{game_transport.rs, host.rs}` and `crates/jx2-screens/tests/{game_transport_tests.rs, world_tick_and_map_tests.rs}`.

## Steps
### Step 1 — `crates/jx2-screens/src/game_transport.rs` & tests, rename `first_sync_world` -> `initial_frame`
1. Rename `GameTransportEvent::Connected { first_sync_world: Vec<u8> }` -> `GameTransportEvent::Connected { initial_frame: Vec<u8> }`.
2. Update all callers & tests: `crates/jx2-screens/src/host.rs`, `crates/jx2-screens/tests/game_transport_tests.rs` (`~lines 247, 250`), and the helper parameter name in `crates/jx2-screens/tests/world_tick_and_map_tests.rs` (`~lines 655, 689`).

Run: `cargo test -p jx2-screens --test game_transport_tests --test world_tick_and_map_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-screens/src/host.rs`, wire `feed_tcp_frame`, 3s `C2S 0x20` keepalive, and disconnect logging
1. In `GameTransportEvent::Connected { initial_frame }` and `GameTransportEvent::Frame(frame)`: feed `&frame` into `world.session.feed_tcp_frame(&frame)` instead of single-packet `feed_network_frame`.
2. **Do NOT manually send `C2S 0x22` in `host.rs`** — `GameSession::feed_network_frame` already pushes `ClientPacket::SyncEnd`, and `ScreenHost::tick`'s existing `drain_outbound_packets()` loop flushes it once.
3. Add `last_ping_sent_ms: Option<u32>` on `WorldItems`:
   - When `world.session.sync_end_received()` is `true` and `world.last_ping_sent_ms.is_none()`, arm it to `Some(now_ms)` (first keepalive fires at `now_ms + 3_000`).
   - When `let Some(last) = world.last_ping_sent_ms` and `now_ms.saturating_sub(last) >= 3_000`, encode `ClientPacket::SyncTime { client_tick: now_ms }` via `ProtocolDispatcher::encode_c2s`, send over `self.game_transport`, and set `world.last_ping_sent_ms = Some(now_ms)`.
4. On `GameTransportEvent::Disconnected { reason }`: log `tracing::warn!(%reason, "GameServer disconnected")` and call `world.session.push_system_message(format!("Disconnected: {reason}"))`.

### Step 3 — `crates/jx2-screens/tests/live_burst_handshake_tests.rs`, add end-to-end burst & keepalive tests
Create `crates/jx2-screens/tests/live_burst_handshake_tests.rs`:
- Feed `enter_world_frame1.bin`, `enter_world_frame2.bin`, and `enter_world_frame3.bin` through mock `GameTransport` into `ScreenHost`.
- Assert exactly **1** outbound `[0x22]` (`C2S SyncEnd`) frame is sent after Frame #2 (not 2!).
- Advance `host.tick(now_ms + 2_999)`: assert 0 `C2S 0x20` frames sent; advance `host.tick(now_ms + 3_000)`: assert exactly **1** 5-byte `C2S 0x20` keepalive frame with `client_tick == now_ms + 3_000`.
- Emit `GameTransportEvent::Disconnected { reason: "EOF".into() }`: assert system chat contains `"Disconnected: EOF"`.

Run: `cargo test -p jx2-screens --test live_burst_handshake_tests --test game_transport_tests --test world_tick_and_map_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/world_map_runtime.rs` (owned by `TASK-22-05`)
- `crates/jx2-app/src/game_session.rs` (completed in `TASK-22-04A`)

## Done when
- [x] `ScreenHost` demuxes `initial_frame` and `Frame` via `feed_tcp_frame`, sends exactly 1 `C2S 0x22` on `SyncEnd`, sends `C2S 0x20` every `3_000` ms, and pushes disconnect system message
- [x] `live_burst_handshake_tests` passes (production caller: `ScreenHost::tick` -> `GameSession::feed_tcp_frame` & `GameTransport::send_frame`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test live_burst_handshake_tests --test game_transport_tests --test world_tick_and_map_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test live_burst_handshake_tests --test game_transport_tests --test world_tick_and_map_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] Sweep: `git grep -n "first_sync_world" crates/` returns 0 hits
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-07: Completed and approved (scoped tests/clippy/fmt green).

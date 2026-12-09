# TASK-22-34B: Hold outbound packets until SyncEnd, then subscribe chat channels and toggle channel cost

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — issue #9 protocol review, chat cannot send)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-34A (must be Completed; both edit `game_session.rs`)
- **Evidence:** [docs/evidence/live-protocol-and-movement-audit.md](../../evidence/live-protocol-and-movement-audit.md) — §3 rows P-1, P-2; §4 (`0x71`); §5 U-22-34-1

## Goal
No packet except `C2S 0x22` leaves the client before `S2C 0x21`, and right after SyncEnd the client sends the 38 `C2S 0x71 sub=2` channel subscriptions captured in `enter_world.pcap`. Each `S2C 0x3d sub=3` reply is answered with `C2S 0x71 sub=6`, so `chat_view().channels` fills and chat submits stop failing with `ChannelNotSubscribed`.

## STOP — report back, do not improvise, if:
- A snippet below does not match the code at its anchor symbol.
- `jx2_social::WHISPER_CHANNEL_SENTINEL` or `jx2_protocol::C2sExtendChat` is not importable from `jx2-app`.
- A test shows `0x71 sub=6` must also be sent for replies received before SyncEnd (none are in the pcap; U-22-34-6).
- The server's `level <= 9` limit of 16 message bytes (`0x0048772c`) is requested here: the client has no such check (`validate_channel_policy`), the server answers with `ChannelReceipt` which `ChatStore` already shows; owned by a future task (U-22-34-5).

## Pre-flight
1. `git status` clean; on the branch above; TASK-22-34A Completed (`git grep -n "fn queue_run_mode_command" -- crates/jx2-app/src` returns 1 hit).
2. `git grep -n "SubscribeChannel" -- "crates/jx2-app/src" "crates/jx2-screens/src"` returns 0 hits.
3. `git grep -n "drain_outbound_packets" -- crates/jx2-screens/src` returns exactly 1 hit (`host.rs`, `ScreenHost::tick`).

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, constants below `NPC_FLAG_TEAM_FLAG_0X40`
Add `C2sExtendChat` to the `use jx2_protocol::{ ... }` list and add (list and order decoded from `ServerFiles/enter_world.pcap` C2S frames #05..#42 zero-based, duplicates are intentional; wire example frame #05 = `71 25 00 00 00 02 43 cb 6e 00 ..` (38 B)):

```rust
/// Subscribe order sent after `C2S 0x22` (docs/evidence/live-protocol-and-movement-audit.md P-1).
const DEFAULT_CHANNEL_SUBSCRIPTIONS: [&str; 38] = [
    "Cận", "Thế giới", "GM", "Thành", "Bang hội", "Custom", "Thôn trang", "tài nguyên",
    "Pháo đài", "Chiến trường", "Thôn trang", "Thôn trang", "tài nguyên", "tài nguyên",
    "Pháo đài", "Pháo đài", "Chiến trường", "Chiến trường", "Tống", "Liêu", "Kết hôn",
    "Tuyền Châu", "Thành Đô", "Tương Dương", "Phe công", "Phe thủ_", "Phe công", "Phe thủ_",
    "Phe công", "Phe thủ_", "Chiến trường", "Chiến trường", "Chiến trường", "Tống", "Liêu",
    "Đại Lý", "Thổ Phồn", "Tây Hạ",
];
/// `param` of every `C2S 0x71 sub=6` in the pcap (frames #49..#51 zero-based).
const CHANNEL_COST_TOGGLE_PARAM: u32 = 1;
```

### Step 2 — `crates/jx2-app/src/game_session.rs`, symbol `feed_network_frame_inner`
1. In the `ServerPacket::SyncEnd` arm, after `self.outbound_packets.push(ClientPacket::SyncEnd);` add:

```rust
                self.outbound_packets.extend(DEFAULT_CHANNEL_SUBSCRIPTIONS.iter().map(|name| {
                    ClientPacket::ExtendChat(C2sExtendChat::SubscribeChannel {
                        channel_name: (*name).to_string(),
                    })
                }));
```
2. In the `ServerPacket::ChatChannel(p)` arm, directly after `self.chat.apply_chat_channel(p);` add (replies only exist after our subscribes, so SyncEnd gates it):

```rust
                if let S2cChatChannel::NotifyChannelId { channel_id, .. } = p {
                    if self.sync_end_received && *channel_id != jx2_social::WHISPER_CHANNEL_SENTINEL {
                        self.outbound_packets.push(ClientPacket::ExtendChat(
                            C2sExtendChat::ChannelCostToggle {
                                channel_id: *channel_id,
                                param: CHANNEL_COST_TOGGLE_PARAM,
                            },
                        ));
                    }
                }
```
Run: `cargo check -p jx2-app`
Expect: compiles.

### Step 3 — `crates/jx2-app/src/game_session.rs`, symbol `drain_outbound_packets`
Add directly after it:

```rust
    /// Drains what the server accepts now: nothing before `S2C 0x21`, then `C2S 0x22` first.
    ///
    /// Server `NetStatus=2` ignores every non-`0x22` packet (`0x00486a82`); held packets stay queued.
    pub fn drain_sendable_outbound_packets(&mut self) -> Vec<ClientPacket> {
        if !self.sync_end_received {
            return Vec::new();
        }
        let mut out = self.drain_outbound_packets();
        out.sort_by_key(|packet| !matches!(packet, ClientPacket::SyncEnd));
        out
    }
```

### Step 4 — `crates/jx2-screens/src/host.rs`, symbol `ScreenHost::tick` (`if self.game_transport.is_connected()` block, `~line 9487`)
Replace `world.session.drain_outbound_packets()` with `world.session.drain_sendable_outbound_packets()`; leave the keepalive code below it unchanged.
Run: `cargo check -p jx2-screens`
Expect: compiles.

### Step 5 — `crates/jx2-app/tests/chat_session_sync_tests.rs` (436 lines, existing subject file)
Add (reuse `real_vfs`, `bind_local_player`, `encode_s2c`, `parse_hex`; feed SyncEnd with `session.feed_network_frame(&encode_s2c(&ServerPacket::SyncEnd))`; import `ClientPacket`, `C2sExtendChat`, `ChatSendRequest`, `ChatSendError` as needed):
- `sync_end_queues_sync_end_then_38_subscribes_in_pcap_order`: drain → `[0]` is `ClientPacket::SyncEnd`, `len() == 39`, every other packet is `ExtendChat(SubscribeChannel { channel_name })`; names equal the literal 38-name list typed again in the test; `ProtocolDispatcher::new().encode_c2s` of `[1]` equals `parse_hex("71 25 00 00 00 02 43 cb 6e")` followed by 29 zero bytes, and of `[26]` (`"Phe thủ_"`) starts `71 25 00 00 00 02 50 68 65 20 74 68 f1 5f`.
- `sendable_drain_holds_everything_before_sync_end`: after `bind_local_player`, `request_chat_send(&ChatSendRequest::Whisper { target: "Other".into(), text: "Hi".into() }, 1000)` is `Ok`; `drain_sendable_outbound_packets()` is empty (the whisper stays queued); then feed SyncEnd and `drain_sendable_outbound_packets()` gives `[0] == SyncEnd`, `[1]` is the held whisper (`ClientPacket::ExtendChat(C2sExtendChat::Whisper { .. })`), `len() == 40`.
- `notify_channel_after_sync_end_queues_cost_toggle_and_unlocks_send`: before SyncEnd `request_chat_send(&ChatSendRequest::Channel { channel_id: 1, text: "Hi".into() }, 1000) == Err(ChatSendError::ChannelNotSubscribed)`; feed SyncEnd, drain; feed `NotifyChannelId { channel_name: "Cận", channel_id: 1, cost: 0, flag: 1 }`; drained packets equal exactly `[ExtendChat(ChannelCostToggle { channel_id: 1, param: 1 })]` whose wire is `71 0d 00 00 00 06 01 00 00 00 01 00 00 00`; then the same send is `Ok(())`. A `NotifyChannelId` fed with `channel_id: 0xffff_ffff` queues nothing.

### Step 6 — `crates/jx2-app/tests/session_burst_handshake_tests.rs`, test `enter_world_frame1_and_frame2_demux_sync_world_items_and_sync_end`
Replace `assert_eq!(frame2_outbound, vec![ClientPacket::SyncEnd]);` with `assert_eq!(frame2_outbound[0], ClientPacket::SyncEnd);` and `assert_eq!(frame2_outbound.len(), 39);`.

### Step 7 — `crates/jx2-screens/tests/live_burst_handshake_tests.rs` (556 lines), test `live_enter_world_burst_sends_single_sync_end_3s_keepalive_and_disconnect_chat`
1. Right after the assertion `host.is_in_world()` ("host must enter world on Frame #1") add `assert!(drain_received(&raw_c2s_rx, Duration::from_millis(100)).is_empty(), "nothing may be sent before SyncEnd");`.
2. Where `all_outbound` is built, use `Duration::from_millis(300)` for the `drain_received` settle and add: `all_outbound[0] == [0x22]`; the frames whose `f[0] == 0x71 && f[5] == 0x02` number exactly 38 and are in order after it; the first equals `71 25 00 00 00 02 43 cb 6e` + 29 zero bytes.

Run: `cargo test -p jx2-app --test chat_session_sync_tests --test session_burst_handshake_tests`
Run: `cargo test -p jx2-screens --test live_burst_handshake_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- `crates/jx2-social/**`, `crates/jx2-protocol/src/chat.rs` (codec already byte-exact: `C2sExtendChat::{SubscribeChannel, ChannelCostToggle}`).
- `C2S 0x72`, `0x3c`, `0x55`, `0x57`, `0x48 sub=0x13`, `0x5b` init payloads (U-22-34-1); level `<= 9` message limit (U-22-34-5).
- `GameSession::drain_outbound_packets` semantics (existing tests drain before SyncEnd); QuickBar/Sit/Mount/PK wiring (TASK-22-34C).

## Done when
- [x] After `S2C 0x21`: queue is `0x22` then the 38 subscribes in the order above; before it `drain_sendable_outbound_packets()` is empty.
- [x] Test `notify_channel_after_sync_end_queues_cost_toggle_and_unlocks_send` passes (production caller: `ScreenHost::tick -> GameSession::drain_sendable_outbound_packets`; `feed_network_frame_inner -> ChatStore::apply_chat_channel`).
- [x] Scoped tests pass: `cargo test -p jx2-app --lib`; `cargo test -p jx2-app --test chat_session_sync_tests --test session_burst_handshake_tests --test overhead_chat_bubble_tests --test movement_e2e_tests`; `cargo test -p jx2-screens --test live_burst_handshake_tests --test chat_screen_tests --test chat_commands_links_news_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app --lib --test chat_session_sync_tests --test session_burst_handshake_tests -- -D warnings`; `cargo clippy -p jx2-screens --lib --test live_burst_handshake_tests -- -D warnings`; `cargo fmt -p jx2-app -p jx2-screens -- --check`
- [x] Sweep: `git grep -n "drain_outbound_packets" -- crates/jx2-screens/src` returns 0 hits; `git grep -n "SubscribeChannel" -- "crates/jx2-app/src"` returns only `game_session.rs`.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-09: Gated outbound packets on `SyncEnd` via `drain_sendable_outbound_packets`, queued 38 `C2S 0x71 sub=2` subscribes + `sub=6` cost toggles, updated `jx2-screens` loopback & `economy_legacy_common` tests; `review-8-3` approved.

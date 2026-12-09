# TASK-22-37B: Show server system notices in the chat `System` tab

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Remediation — user issue #8, no system notifications in chat)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 3.5h
- **Depends on:** TASK-22-37A (must be Completed)
- **Evidence:** [docs/evidence/f5-route-sync-and-chat-sysmsg.md](../../evidence/f5-route-sync-and-chat-sysmsg.md) — §3 (rows `0x5d`, `0x66`, `0x51`, `0x98`, `0x64`, `0x3d` on channel `0xffffffff`; `U-1`, `U-2`)

## Goal
Route `S2C 0x5d`/`0x66` text and `0x51`/`0x98`/`0x64` string-resource messages into the chat store as system messages, and map a `0x3d` broadcast on channel `0xffffffff` (`Chú ý: …`) to the GM channel or the system source.

## STOP — report back, do not improvise, if:
- A snippet below does not match the code at its anchor symbol, or `ServerPacket::SystemMessageText/Param/Format2` (TASK-22-37A) are missing.
- `msg_id` `1400..=1599` needs its own UI (original categories 2/3, `0x004bfa00`): unobserved; this task pushes them to chat like category 0.

## Pre-flight
1. `git status` clean; on the branch above; `git grep -n "ServerPacket::SystemMessageText" -- crates/jx2-protocol/src` returns 1 hit.

## Steps
### Step 1 — `crates/jx2-app/src/news_and_sysmsg.rs`, new `format_sysmsg`
Add above `StringResourceTable`, export in `lib.rs` (`pub use news_and_sysmsg::{..}`), import in `game_session.rs`:
```rust
/// Substitutes `%s`/`%d` in order (missing args become empty); stand-in for `sprintf` at `0x004bfa00`/`0x004bfb50`.
#[must_use]
pub fn format_sysmsg(template: &str, args: &[&str]) -> String {
    let (mut args, mut out) = (args.iter(), String::new());
    for (i, part) in template.replace("%d", "%s").split("%s").enumerate() {
        if i > 0 { out.push_str(args.next().copied().unwrap_or("")); }
        out.push_str(part);
    }
    out
}
```

### Step 2 — `crates/jx2-app/src/game_session.rs`, `impl GameSession` and `feed_network_frame_inner`
```rust
    fn push_resolved_system_message(&mut self, msg_id: u16, args: &[&str]) {
        let text = match self.string_resources.get(msg_id) {
            Some(template) => format_sysmsg(template, args),
            None => { tracing::warn!(msg_id, "sysmsg id missing from string_resource.txt"); args.join(" ") }
        };
        self.chat.push_system_message(strip_color_tags(&text));
    }
```
In `TaskProgressText(p)` / `TaskProgressPacked(p)`, keep `QUEST_PROGRESS_MSG_ID` and add before `true`: `self.push_resolved_system_message(p.msg_id, &[&p.text]);` / `self.push_resolved_system_message(p.msg_id, &[&format!("{} {}/{}", p.target_name, p.cur_val, p.max_val)]);`. Next to `SystemMessageId`:
```rust
            ServerPacket::SystemMessageText(p) => { self.chat.push_system_message(strip_color_tags(&p.text)); true }
            ServerPacket::SystemMessageParam(p) => {
                tracing::debug!(param = p.param, "S2C 0x66 system message");
                self.chat.push_system_message(strip_color_tags(&p.text));
                true
            }
            ServerPacket::SystemMessageFormat2(p) => { self.push_resolved_system_message(p.msg_id, &[&p.arg1, &p.arg2]); true }
```

### Step 3 — `crates/jx2-social/src/store.rs`, `apply_chat_channel`, arm `S2cChatChannel::ChannelMessage`
Insert at start of arm body, before `let source = ..`:
```rust
                // `ChannelMessageArrival` (0x00630803) remaps 0xffffffff to GM or system; docs/evidence/f5-route-sync-and-chat-sysmsg.md §3 (U-2).
                if *channel_id == WHISPER_CHANNEL_SENTINEL && !sender.is_empty() {
                    let (source, text) = if self.channels.contains_key(&GM_CHANNEL_ID) {
                        (ChatMessageSource::Channel { channel_id: GM_CHANNEL_ID, sender: sender.clone(), succeeded: true }, message.clone())
                    } else {
                        (ChatMessageSource::System, format!("{sender}: {message}"))
                    };
                    self.push_message(source, text);
                    return;
                }
```

### Step 4 — `crates/jx2-social/tests/chat_store_tests.rs` (695 lines — extend)
Import `ChatTabFilter`; append `sentinel_channel_broadcast_maps_to_gm_channel_or_system_source`:
```rust
#[test]
fn sentinel_channel_broadcast_maps_to_gm_channel_or_system_source() {
    let msg = S2cChatChannel::ChannelMessage { sender: "Chú ý".into(), channel_id: WHISPER_CHANNEL_SENTINEL, message: "Số liệu xếp hạng".into() };
    let mut store = ChatStore::new();
    store.apply_chat_channel(&msg);
    let view = store.view();
    assert_eq!((&view.messages[0].source, view.messages[0].text.as_str()), (&ChatMessageSource::System, "Chú ý: Số liệu xếp hạng"));
    assert!(ChatTabFilter::System.matches(&view.messages[0], &view.channels));
    store.apply_chat_channel(&notify_channel("GM", GM_CHANNEL_ID, 0, 0));
    store.apply_chat_channel(&msg);
    let view = store.view();
    assert_eq!(view.messages[1].source, ChatMessageSource::Channel { channel_id: GM_CHANNEL_ID, sender: "Chú ý".into(), succeeded: true });
    assert!(ChatTabFilter::System.matches(&view.messages[1], &view.channels));
}
```
Run: `cargo test -p jx2-social --test chat_store_tests sentinel_channel` — Expect: 1 passed.

### Step 5 — `crates/jx2-app/tests/chat_sysmsg_and_news_tests.rs` (356 lines — extend)
Import `format_sysmsg` and `jx2_protocol::{S2cChatChannel, S2cSystemMessageFormat2, S2cSystemMessageParam, S2cSystemMessageText, S2cTaskProgressPacked, S2cTaskProgressText}`; append (reuses `real_vfs`, `bind_local_player`, `encode_s2c`):
```rust
#[test]
fn s2c_system_notices_reach_system_chat() {
    let mut session = GameSession::new(WorldSimulation::new(real_vfs()).expect("sim"));
    let tsv = "1\t0\tA: %s | %s\r\n33\t0\tTiến độ: Đã diệt %s\r\n1500\t0\t%s\r\n";
    session.set_string_resources(StringResourceTable::from_tsv_bytes(&jx2_data::utf8_to_tcvn3(tsv)));
    bind_local_player(&mut session, 1001, "Hero");
    assert!(session.feed_network_frame(&[0x51, 7, 0, 0, 0, 0xdc, 0x05, 0])); // pcap Frame #3: msg_id 1500 empty -> dropped
    assert!(session.chat_view().messages.is_empty());
    for packet in [
        ServerPacket::SystemMessageText(S2cSystemMessageText { text: "<color=Red>Xin chao</color>".into() }),
        ServerPacket::SystemMessageParam(S2cSystemMessageParam { param: 2, text: "Hai".into() }),
        ServerPacket::TaskProgressText(S2cTaskProgressText::new(1500, "<color=Gold>Kiếm</color>")),
        ServerPacket::TaskProgressPacked(S2cTaskProgressPacked::new(33, 3, 9, "Sói")),
        ServerPacket::SystemMessageFormat2(S2cSystemMessageFormat2 { msg_id: 1, arg1: "x".into(), arg2: "y".into() }),
        ServerPacket::TaskProgressText(S2cTaskProgressText::new(999, "Raw")),
    ] { assert!(session.feed_network_frame(&encode_s2c(&packet))); }
    let broadcast = ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
        sender: "Chú ý".into(), channel_id: 0xffff_ffff, message: "Số liệu xếp hạng [3V3]Server Nguồn đã đổi mới".into(),
    });
    assert_eq!(session.feed_tcp_frame(&encode_s2c(&broadcast)).packets_handled, 1); // pcap Frame #5
    let msgs = session.chat_view().messages;
    let texts: Vec<&str> = msgs.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(texts, ["Xin chao", "Hai", "Kiếm", "Tiến độ: Đã diệt Sói 3/9", "A: x | y", "Raw", "Chú ý: Số liệu xếp hạng [3V3]Server Nguồn đã đổi mới"]);
    assert!(msgs.iter().all(|m| m.source == ChatMessageSource::System));
}
```
Run: `cargo test -p jx2-app --test chat_sysmsg_and_news_tests` — Expect: all pass (6), 0 failed.

## Do NOT touch
- `S2C 0x42`, `S2C 0x28`, `ChatTabFilter`, `host/chat.rs`, `U-1` notices (`0x3e`, `0x2a`, `0x32/0x33`), and `msg_id == 0x21` quest updates.

## Done when
- [x] Step 5 packets produce the seven `System` texts; unknown id `999` logs `WARN` + raw text; `0x21` quest progress still updates.
- [x] `sentinel_channel_broadcast_maps_to_gm_channel_or_system_source` and `s2c_system_notices_reach_system_chat` pass (caller: `ScreenHost -> feed_tcp_frame -> feed_network_frame_inner -> push_resolved_system_message / ChatStore::apply_chat_channel -> host/chat.rs`).
- [x] Scoped tests pass: `cargo test -p jx2-app --lib --test chat_sysmsg_and_news_tests --test chat_session_sync_tests --test quest_state_projection_tests`; `cargo test -p jx2-social --test chat_store_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app --lib --test chat_sysmsg_and_news_tests -- -D warnings`; `cargo clippy -p jx2-social --lib --test chat_store_tests -- -D warnings`; `cargo fmt -p jx2-app -p jx2-social -- --check`.
- [x] Sweep: `git grep -n "channel_id == WHISPER_CHANNEL_SENTINEL" -- crates/jx2-social/src` returns 3 hits; `S2cSystemMessageParam.param` read only by `debug!` (meaning unobserved).

## Log (one line per work session, maximum 5)
- 2026-12-09: Added `format_sysmsg` & `push_resolved_system_message`, routed `0x5d`/`0x66`/`0x51`/`0x98`/`0x64` & `0xffffffff` broadcasts to system chat, and added `chat_store_tests` & `chat_sysmsg_and_news_tests`; `review-14-1` approved.

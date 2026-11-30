use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    EncodePacket, PacketWriter, ProtocolDispatcher, S2cChatChannel, S2cDynChannelSync,
    S2cNewTongHandler, S2cPlayerShowChat, S2cSyncWorld, ServerPacket,
};
use jx2_render::RegionCoord;
use jx2_social::{
    ChatChannelKind, ChatMessageSource, ChatSendError, ChatSendRequest, TONG_CHANNEL_ID,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-15-16-02: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-15-16-02: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-15-16-02: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn parse_hex(hex: &str) -> Vec<u8> {
    hex.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).expect("valid hex byte"))
        .collect()
}

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_s2c(pkt)
        .expect("S2C packet must encode cleanly")
        .to_vec()
}

fn bind_local_player(session: &mut GameSession, player_id: u32, name: &str) {
    let sync_world = encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 0,
        reserved: [0; 4],
    }));
    assert!(session.feed_network_frame(&sync_world));
    send_player_normal_sync(session, player_id, name);
    let _ = session.drain_outbound_packets();
}

fn send_player_normal_sync(session: &mut GameSession, player_id: u32, name: &str) {
    let player_sync = encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(
        S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
            camp: 2,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 0,
            stat_17: 0,
            stat_19: 0,
            stat_1b: 0,
            stat_1d: 0,
            field_1f: 0,
            life: 100,
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: name.to_string(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        },
    )));
    assert!(session.feed_network_frame(&player_sync));
}

#[test]
fn session_syncs_raw_s2c_chat_queues_exact_c2s_bytes_and_ignores_0x28() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    bind_local_player(&mut session, 1001, "Hero");

    // 1. S2C 0x3d sub 3 — NotifyChannelID (§4.4 Fixture 1: "Nearby", id=1)
    let f1 = parse_hex(
        "3d 2b 00 00 00 03 4e 65 61 72 62 79 00 00 00 00 \
         00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 \
         00 00 00 00 00 00 01 00 00 00 00 00",
    );
    assert!(session.feed_network_frame(&f1));

    // Register Tong channel (0x2710) via S2C 0x3d sub 3.
    let tong_notify = encode_s2c(&ServerPacket::ChatChannel(
        S2cChatChannel::NotifyChannelId {
            channel_name: "Bang hội".to_string(),
            channel_id: TONG_CHANNEL_ID,
            cost: 0,
            flag: 0,
        },
    ));
    assert!(session.feed_network_frame(&tong_notify));

    // 2. S2C 0x3d sub 8 — ChannelMessageArrival (§4.4 Fixture 2)
    let f2 = parse_hex(
        "3d 33 00 00 00 08 ff ff ff ff 50 6c 61 79 65 72 \
         41 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 \
         00 00 00 00 00 00 00 00 00 00 01 00 00 00 05 48 \
         65 6c 6c 6f",
    );
    assert!(session.feed_network_frame(&f2));

    // 3. S2C 0x3d sub 7 — MSNMessageArrival Whisper (§4.4 Fixture 3)
    let f3 = parse_hex(
        "3d 2c 00 00 00 07 ff ff ff ff 50 6c 61 79 65 72 \
         42 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 \
         00 00 00 00 00 00 00 00 00 00 02 48 69",
    );
    assert!(session.feed_network_frame(&f3));

    // S2C 0x3d sub 11 — ChannelReceipt & WhisperReceipt
    let ch_receipt = encode_s2c(&ServerPacket::ChatChannel(S2cChatChannel::ChannelReceipt {
        status: 0,
        channel_id: 1,
        message: "Ack".to_string(),
    }));
    assert!(session.feed_network_frame(&ch_receipt));
    let whisper_receipt = encode_s2c(&ServerPacket::ChatChannel(S2cChatChannel::WhisperReceipt {
        status: 2,
        target: "PlayerB".to_string(),
        message: "Offline".to_string(),
    }));
    assert!(session.feed_network_frame(&whisper_receipt));

    // S2C 0x67 sub 0 (Open), sub 3 (§4.4 Fixture 4 Say), sub 1 (Close), and re-Open for send test.
    let dyn_open = encode_s2c(&ServerPacket::DynChannelSync(S2cDynChannelSync::Open {
        channel_id: 7,
        flag: 0,
        channel_name: "Arena".to_string(),
    }));
    assert!(session.feed_network_frame(&dyn_open));
    let f4 = parse_hex(
        "67 2c 00 00 00 00 03 07 00 50 6c 61 79 65 72 41 \
         00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 \
         00 00 00 00 00 00 00 00 00 02 00 59 6f",
    );
    assert!(session.feed_network_frame(&f4));
    let dyn_close = encode_s2c(&ServerPacket::DynChannelSync(S2cDynChannelSync::Close {
        channel_id: 7,
    }));
    assert!(session.feed_network_frame(&dyn_close));
    assert!(!session
        .chat_view()
        .channels
        .iter()
        .any(|c| c.channel_id == 7));
    assert!(session.feed_network_frame(&dyn_open));

    // S2C 0x62 sub 0x1c — Tong Chat Arrival
    let tong_arrival = encode_s2c(&ServerPacket::NewTongHandler(
        S2cNewTongHandler::ChatArrival {
            reserved: [0; 4],
            sender: "Leader".to_string(),
            message: "TongHi".to_string(),
        },
    ));
    assert!(session.feed_network_frame(&tong_arrival));

    // S2C 0x28 — PlayerShowChat must NOT pollute chat_view().
    let msg_before_0x28 = session.chat_view().messages.len();
    let show_chat = encode_s2c(&ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(
        0,
        0xffff_ffff,
        "NPC dialog line",
    )));
    let _ = session.feed_network_frame(&show_chat);
    assert_eq!(session.chat_view().messages.len(), msg_before_0x28);

    let view = session.chat_view();
    assert_eq!(view.channels.len(), 3);
    assert_eq!(view.channels[0].channel_id, 1);
    assert_eq!(view.channels[1].channel_id, 7);
    assert_eq!(view.channels[1].kind, ChatChannelKind::Dynamic);
    assert_eq!(view.channels[2].channel_id, TONG_CHANNEL_ID);
    assert_eq!(view.channels[2].kind, ChatChannelKind::Tong);

    assert_eq!(view.messages.len(), 9);
    for pair in view.messages.windows(2) {
        assert!(pair[0].seq < pair[1].seq);
    }
    assert_eq!(
        view.messages[0].source,
        ChatMessageSource::Channel {
            channel_id: 1,
            sender: "PlayerA".to_string(),
            succeeded: true,
        }
    );
    assert_eq!(view.messages[0].text, "Hello");
    assert_eq!(
        view.messages[1].source,
        ChatMessageSource::Whisper {
            source: "PlayerB".to_string(),
            sender: "PlayerB".to_string(),
            status: 0,
        }
    );
    assert_eq!(view.messages[1].text, "Hi");
    assert_eq!(
        view.messages[2].source,
        ChatMessageSource::Channel {
            channel_id: 1,
            sender: "Hero".to_string(),
            succeeded: true,
        }
    );
    assert_eq!(
        view.messages[3].source,
        ChatMessageSource::Whisper {
            source: "PlayerB".to_string(),
            sender: "Hero".to_string(),
            status: 1,
        }
    );
    assert_eq!(view.messages[4].source, ChatMessageSource::System);
    assert_eq!(
        view.messages[5].source,
        ChatMessageSource::Channel {
            channel_id: 7,
            sender: "PlayerA".to_string(),
            succeeded: true,
        }
    );
    assert_eq!(view.messages[5].text, "Yo");
    assert_eq!(view.messages[6].source, ChatMessageSource::System);
    assert_eq!(view.messages[7].source, ChatMessageSource::System);
    assert_eq!(
        view.messages[8].source,
        ChatMessageSource::Channel {
            channel_id: TONG_CHANNEL_ID,
            sender: "Leader".to_string(),
            succeeded: true,
        }
    );

    // Send intents must queue exact §4.4 Fixtures 5-8 without mutating chat_view().messages.
    let history_before_send = session.chat_view().messages;
    assert_eq!(
        session.request_chat_send(
            &ChatSendRequest::Channel {
                channel_id: 1,
                text: "Hello".to_string(),
            },
            1000,
        ),
        Ok(())
    );
    assert_eq!(
        session.request_chat_send(
            &ChatSendRequest::Whisper {
                target: "PlayerB".to_string(),
                text: "Hi".to_string(),
            },
            1000,
        ),
        Ok(())
    );
    assert_eq!(
        session.request_chat_send(
            &ChatSendRequest::Channel {
                channel_id: 7,
                text: "Yo".to_string(),
            },
            1000,
        ),
        Ok(())
    );
    assert_eq!(
        session.request_chat_send(
            &ChatSendRequest::Channel {
                channel_id: TONG_CHANNEL_ID,
                text: "Hi".to_string(),
            },
            1000,
        ),
        Ok(())
    );
    assert_eq!(session.chat_view().messages, history_before_send);

    let outbound: Vec<Vec<u8>> = session
        .drain_outbound_packets()
        .into_iter()
        .map(|pkt| {
            let mut w = PacketWriter::new();
            pkt.encode(&mut w).expect("outbound packet must encode");
            w.as_slice().to_vec()
        })
        .collect();
    assert_eq!(
        outbound,
        vec![
            parse_hex("71 16 00 00 00 08 ff ff ff ff 01 01 00 00 00 00 05 00 48 65 6c 6c 6f"),
            parse_hex(
                "71 2c 00 00 00 07 ff ff ff ff 50 6c 61 79 65 72 \
                 42 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 \
                 00 00 00 00 00 00 00 00 00 00 02 48 69"
            ),
            parse_hex("71 0c 00 00 00 0a 02 07 00 02 00 59 6f"),
            parse_hex("48 0d 00 00 00 12 00 00 00 00 02 00 48 69"),
        ]
    );
}

#[test]
fn local_player_switch_clears_chat_view_and_updates_self_whisper_name() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);

    bind_local_player(&mut session, 1001, "HeroOne");
    let notify = encode_s2c(&ServerPacket::ChatChannel(
        S2cChatChannel::NotifyChannelId {
            channel_name: "Nearby".to_string(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        },
    ));
    let msg = encode_s2c(&ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
        sender: "PlayerA".to_string(),
        channel_id: 1,
        message: "Before switch".to_string(),
    }));
    assert!(session.feed_network_frame(&notify));
    assert!(session.feed_network_frame(&msg));
    assert_eq!(session.chat_view().channels.len(), 1);
    assert_eq!(session.chat_view().messages.len(), 1);
    assert_eq!(
        session.request_chat_send(
            &ChatSendRequest::Whisper {
                target: "heroone".to_string(),
                text: "Ping".to_string(),
            },
            1000,
        ),
        Err(ChatSendError::SelfWhisper)
    );

    // Switching to another local player clears channels/messages and binds new player name.
    bind_local_player(&mut session, 1002, "HeroTwo");
    assert!(session.chat_view().channels.is_empty());
    assert!(session.chat_view().messages.is_empty());
    assert_eq!(
        session.request_chat_send(
            &ChatSendRequest::Whisper {
                target: "herotwo".to_string(),
                text: "Ping".to_string(),
            },
            1000,
        ),
        Err(ChatSendError::SelfWhisper)
    );
    assert_eq!(
        session.request_chat_send(
            &ChatSendRequest::Whisper {
                target: "HeroOne".to_string(),
                text: "Ping".to_string(),
            },
            1000,
        ),
        Ok(())
    );

    // Refreshing the bound local player with an empty packet name preserves entity.name sync.
    send_player_normal_sync(&mut session, 1002, "");
    assert_eq!(
        session.request_chat_send(
            &ChatSendRequest::Whisper {
                target: "herotwo".to_string(),
                text: "Ping".to_string(),
            },
            1000,
        ),
        Err(ChatSendError::SelfWhisper)
    );

    // Switching to another player with empty name clears old name and leaves no stale self-whisper block.
    send_player_normal_sync(&mut session, 1003, "");
    assert_eq!(
        session.request_chat_send(
            &ChatSendRequest::Whisper {
                target: "HeroTwo".to_string(),
                text: "Ping".to_string(),
            },
            1000,
        ),
        Ok(())
    );
}

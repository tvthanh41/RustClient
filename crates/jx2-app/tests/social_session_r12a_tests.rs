use std::path::Path;
use std::sync::Arc;

use jx2_app::{GameSession, GameSessionParityExt, ParityS2cEvent};
use jx2_protocol::npc::{PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sFriendRelation, ClientPacket, ProtocolDispatcher, S2cChatChannel, S2cFriendRelationSync,
    S2cMailOperation, S2cNpcTagValueSync, S2cSyncWorld, ServerPacket,
};
use jx2_render::RegionCoord;
use jx2_social::{ChatSendError, ChatSendRequest, FriendActionRequest, MailActionRequest};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{EntityKey, NpcKind, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const NEARBY_CHANNEL_ID: u32 = 1;

fn session() -> GameSession {
    let client = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    let mut vfs = VirtualFileSystem::new(client, FindFileMode::PakFirst);
    for name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let path = client.join("data").join(name);
        vfs.add_package(
            PakArchive::open(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())),
        );
    }
    GameSession::new(WorldSimulation::new(Arc::new(vfs)).expect("load world fixtures"))
}

fn feed(session: &mut GameSession, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let frame = dispatcher.encode_s2c(packet).expect("encode S2C fixture");
    assert!(session.feed_network_frame(&frame));
}

fn spawn_speaker(session: &mut GameSession, id: u32, name: &str) -> EntityKey {
    feed(
        session,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id,
            position: PackedNpcPosition {
                mps_x: 64,
                mps_y: 64,
                life_percent: 100,
                ..PackedNpcPosition::default()
            },
            npc_setting_idx: 1,
            kind: NpcKind::Player.to_raw() as u8,
            camp: 1,
            name: name.to_owned(),
            ..S2cNpcNormalSync::default()
        })),
    );
    session.sim.world.get_by_dw_id(id).expect("speaker exists")
}

fn whisper(session: &mut GameSession, sender: &str, text: &str) {
    feed(
        session,
        &ServerPacket::ChatChannel(S2cChatChannel::Whisper {
            sender: sender.to_owned(),
            message: text.to_owned(),
        }),
    );
}

fn nearby(session: &mut GameSession, sender: &str, text: &str) {
    feed(
        session,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: sender.to_owned(),
            channel_id: NEARBY_CHANNEL_ID,
            message: text.to_owned(),
        }),
    );
}

#[test]
fn friend_relation_sync_updates_friend_view_marriage_and_parity_event() {
    let mut session = session();
    let sync = Box::new(S2cFriendRelationSync::SingleRelation {
        rel_type: S2cFriendRelationSync::REL_SPOUSE,
        state: 120,
        reserved_0b: 0,
        name: "Ngọc Nhi".to_owned(),
    });
    let initial_epoch = session.friend_relation_epoch();
    feed(
        &mut session,
        &ServerPacket::FriendRelationSync(sync.clone()),
    );

    assert!(session.has_friend_relation_sync());
    assert_ne!(session.friend_relation_epoch(), initial_epoch);
    let view = session.friend_view();
    let spouse = &view.groups[0].members[0];
    assert_eq!(spouse.name, "Ngọc Nhi");
    assert_eq!(spouse.friendliness, 120);
    let marriage = session.marriage_info().expect("spouse projection");
    assert_eq!(marriage.spouse_name, "Ngọc Nhi");
    assert_eq!(marriage.spouse_friendliness, 120);
    assert_eq!(
        session.drain_parity_s2c_events(),
        [ParityS2cEvent::FriendRelationSync(sync)]
    );
}

#[test]
fn prepare_friend_action_queues_c2s_and_applies_local_blacklist() {
    let mut session = session();
    assert_eq!(
        session.prepare_friend_action(&FriendActionRequest::RequestSync),
        Ok(true)
    );
    let packets = session.drain_outbound_packets();
    assert!(
        matches!(packets.as_slice(), [ClientPacket::FriendRelation(packet)]
        if matches!(packet.as_ref(), C2sFriendRelation::SyncRequest { .. }))
    );
    assert_eq!(
        session.prepare_friend_action(&FriendActionRequest::AddBlackList {
            name: "Spammer".to_owned(),
        }),
        Ok(false)
    );
    assert!(session.drain_outbound_packets().is_empty());

    feed(
        &mut session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed(
        &mut session,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Cận".to_owned(),
            channel_id: NEARBY_CHANNEL_ID,
            cost: 0,
            flag: 0,
        }),
    );
    let spammer = spawn_speaker(&mut session, 2002, "Spammer");
    let ally = spawn_speaker(&mut session, 2003, "Ally");

    whisper(&mut session, "Spammer", "blocked whisper");
    nearby(&mut session, "Spammer", "blocked Nearby");
    assert!(session.chat_view().messages.is_empty());
    let entity = session.sim.world.get(spammer).expect("Spammer exists");
    assert_eq!(entity.name, "Spammer");
    assert_eq!(entity.kind, NpcKind::Player);
    assert!(entity.chat_bubble.is_none());

    whisper(&mut session, "Ally", "allowed whisper");
    nearby(&mut session, "Ally", "allowed Nearby");
    let view = session.chat_view();
    let texts: Vec<_> = view
        .messages
        .iter()
        .map(|message| message.text.as_str())
        .collect();
    assert_eq!(texts, ["allowed whisper", "allowed Nearby"]);
    let entity = session.sim.world.get(ally).expect("Ally exists");
    assert_eq!(
        entity.chat_bubble.as_ref().expect("Nearby bubble").text,
        "allowed Nearby"
    );
}

#[test]
fn blacklist_ini_session_roundtrip() {
    let mut original = session();
    assert_eq!(
        original.prepare_friend_action(&FriendActionRequest::AddBlackList {
            name: "Spammer".to_owned(),
        }),
        Ok(false)
    );

    let mut restored = session();
    restored.load_blacklist_ini(&original.serialize_blacklist_ini());
    assert_eq!(restored.friend_view().blacklist, ["Spammer"]);
    whisper(&mut restored, "Spammer", "blocked after reload");
    whisper(&mut restored, "Ally", "allowed after reload");
    let view = restored.chat_view();
    assert_eq!(view.messages.len(), 1);
    assert_eq!(view.messages[0].text, "allowed after reload");
}

#[test]
fn mail_operation_s2c_updates_mail_view_and_prepare_mail_action_queues_c2s() {
    let mut session = session();
    assert!(!session.mail_view().new_mail_announced);

    let announce = Box::new(S2cMailOperation::NewMailAnnounce {
        sender: "Lan".to_owned(),
    });
    feed(&mut session, &ServerPacket::MailOperation(announce.clone()));

    assert!(session.mail_view().new_mail_announced);
    assert!(session
        .drain_parity_s2c_events()
        .contains(&ParityS2cEvent::MailOperation(announce)));

    session
        .prepare_mail_action(&MailActionRequest::RequestList { last_guid: 0 })
        .expect("prepare RequestList");
    let packets = session.drain_outbound_packets();
    assert!(matches!(
        packets.as_slice(),
        [ClientPacket::MailOperation(op)]
            if matches!(op.as_ref(), jx2_protocol::C2sMailOperation::Action { sub_cmd: 4, .. })
    ));

    assert_eq!(session.social_summary().unread_mails, 0);
}

fn bind_player_with_vitals(
    session: &mut GameSession,
    player_id: u32,
    name: &str,
    vitals: (u8, u32, u32, u16, i32),
) {
    let (level, mana, max_mana, stamina, bag_silver) = vitals;
    feed(
        session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed(
        session,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level,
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
            field_1f: 1000,
            life: 1000,
            field_27: max_mana,
            mana,
            field_2f: 0,
            attr_11_raw: stamina,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags: 0x0001,
            bag_silver,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: name.to_owned(),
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
        })),
    );
    let _ = session.drain_outbound_packets();
}

#[test]
fn chat_sent_filter_cost_and_ban_gate_request_chat_send() {
    let mut main_session = session();
    bind_player_with_vitals(
        &mut main_session,
        1001,
        "Hero",
        (50, 1000, 1000, 1000, 100_000),
    );

    feed(
        &mut main_session,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Cận".to_owned(),
            channel_id: NEARBY_CHANNEL_ID,
            cost: 0,
            flag: 0,
        }),
    );
    feed(
        &mut main_session,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "WorldCost".to_owned(),
            channel_id: 9,
            cost: 2,
            flag: 0,
        }),
    );

    let channel_req = |channel_id: u32, text: &str| ChatSendRequest::Channel {
        channel_id,
        text: text.to_owned(),
    };

    // 1. Sent filter: blocked path + allowed clean path
    main_session.load_chat_sent_filter(b"badword\r\n");
    assert_eq!(
        main_session.request_chat_send(
            &channel_req(NEARBY_CHANNEL_ID, "has badword inside"),
            10_000
        ),
        Err(ChatSendError::FilteredText)
    );
    assert!(main_session.drain_outbound_packets().is_empty());
    assert_eq!(
        main_session.request_chat_send(&channel_req(NEARBY_CHANNEL_ID, "clean talk"), 10_000),
        Ok(())
    );
    assert!(matches!(
        main_session.drain_outbound_packets().as_slice(),
        [ClientPacket::ExtendChat(_)]
    ));
    main_session.load_chat_sent_filter(b"");

    // 2. Cost table tiers on channel 9 (cost = 2)
    main_session.load_chat_cost_table(
        b"[2]\r\nLevel=60\r\nMoney=500\r\nManaPercent=50\r\nStaminaPercent=20\r\n",
    );

    // InsufficientLevel: level 50 < 60 (bind new level via fresh main_session to avoid cooldown)
    let mut low_level = session();
    bind_player_with_vitals(
        &mut low_level,
        1002,
        "LowLv",
        (50, 1000, 1000, 1000, 100_000),
    );
    feed(
        &mut low_level,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "WorldCost".to_owned(),
            channel_id: 9,
            cost: 2,
            flag: 0,
        }),
    );
    low_level.load_chat_cost_table(
        b"[2]\r\nLevel=60\r\nMoney=500\r\nManaPercent=50\r\nStaminaPercent=20\r\n",
    );
    assert_eq!(
        low_level.request_chat_send(&channel_req(9, "hi world"), 10_000),
        Err(ChatSendError::InsufficientLevel { required: 60 })
    );
    assert!(low_level.drain_outbound_packets().is_empty());
    low_level.load_chat_cost_table(b"[2]\r\nLevel=10\r\nMoney=500\r\n");
    assert_eq!(
        low_level.request_chat_send(&channel_req(9, "hi world"), 10_000),
        Ok(())
    );
    assert_eq!(low_level.drain_outbound_packets().len(), 1);

    // InsufficientMoney: money 100 < 500
    let mut poor = session();
    bind_player_with_vitals(&mut poor, 1003, "Poor", (60, 1000, 1000, 1000, 100));
    feed(
        &mut poor,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "WorldCost".to_owned(),
            channel_id: 9,
            cost: 2,
            flag: 0,
        }),
    );
    poor.load_chat_cost_table(b"[2]\r\nLevel=10\r\nMoney=500\r\n");
    assert_eq!(
        poor.request_chat_send(&channel_req(9, "hi world"), 10_000),
        Err(ChatSendError::InsufficientMoney { required: 500 })
    );
    assert!(poor.drain_outbound_packets().is_empty());
    feed(
        &mut poor,
        &ServerPacket::BagSilverSync(jx2_protocol::S2cBagSilverSync {
            new_bag_silver: 5_000,
        }),
    );
    assert_eq!(
        poor.request_chat_send(&channel_req(9, "hi world"), 10_000),
        Ok(())
    );
    assert_eq!(poor.drain_outbound_packets().len(), 1);

    // InsufficientMana: mana 200/1000 = 20% < 50%
    let mut low_mana = session();
    bind_player_with_vitals(&mut low_mana, 1004, "LowMp", (60, 200, 1000, 1000, 100_000));
    feed(
        &mut low_mana,
        &ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "WorldCost".to_owned(),
            channel_id: 9,
            cost: 2,
            flag: 0,
        }),
    );
    low_mana.load_chat_cost_table(
        b"[2]\r\nLevel=10\r\nMoney=0\r\nManaPercent=50\r\nStaminaPercent=20\r\n",
    );
    assert_eq!(
        low_mana.request_chat_send(&channel_req(9, "hi world"), 10_000),
        Err(ChatSendError::InsufficientMana {
            required_percent: 50
        })
    );
    assert!(low_mana.drain_outbound_packets().is_empty());
    feed(
        &mut low_mana,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1004,
            pairs: vec![(0x17, 800)],
        }),
    );
    assert_eq!(
        low_mana.request_chat_send(&channel_req(9, "hi world"), 10_000),
        Ok(())
    );
    assert_eq!(low_mana.drain_outbound_packets().len(), 1);

    // ChannelBanned: blocked via ban_chat_channel + set_banned_chat_channels, then unbanned
    main_session.ban_chat_channel("Cận");
    assert_eq!(
        main_session.request_chat_send(&channel_req(NEARBY_CHANNEL_ID, "banned check"), 20_000),
        Err(ChatSendError::ChannelBanned)
    );
    assert!(main_session.drain_outbound_packets().is_empty());

    main_session.set_banned_chat_channels(&[]);
    assert_eq!(
        main_session.request_chat_send(
            &channel_req(NEARBY_CHANNEL_ID, "allowed after unban"),
            20_000
        ),
        Ok(())
    );
    let unbanned_packets = main_session.drain_outbound_packets();
    assert!(matches!(
        unbanned_packets.as_slice(),
        [ClientPacket::ExtendChat(
            jx2_protocol::C2sExtendChat::ChannelSay {
                channel_id: NEARBY_CHANNEL_ID,
                ..
            }
        )]
    ));

    main_session.set_banned_chat_channels(&["Cận".to_owned()]);
    assert_eq!(
        main_session.request_chat_send(&channel_req(NEARBY_CHANNEL_ID, "banned again"), 30_000),
        Err(ChatSendError::ChannelBanned)
    );
    main_session.set_banned_chat_channels(&[]);

    // Channel interval override via load_chat_channel_intervals
    main_session
        .load_chat_channel_intervals(&jx2_data::utf8_to_tcvn3("[Gần]\r\nSendMsgInterval=500\r\n"));
    assert_eq!(
        main_session.request_chat_send(&channel_req(NEARBY_CHANNEL_ID, "interval msg"), 40_000),
        Ok(())
    );
    assert_eq!(main_session.drain_outbound_packets().len(), 1);
    assert_eq!(
        main_session.request_chat_send(&channel_req(NEARBY_CHANNEL_ID, "too fast"), 40_499),
        Err(ChatSendError::RateLimited { retry_after_ms: 1 })
    );
    assert_eq!(
        main_session.request_chat_send(&channel_req(NEARBY_CHANNEL_ID, "interval ok"), 40_500),
        Ok(())
    );
}

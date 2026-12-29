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

#[test]
fn session_emote_catalog_exposes_loaded_tables() {
    use jx2_social::{
        EmoteCatalog, CHAT_ACTION_INI_HASH, EMOTION_ACTION_TABLE_HASH, FACE_CATALOG_INI_HASH,
        GESTURE_CATALOG_INI_HASH,
    };
    use jx2_vfs::{FLAG_TYPE_NONE, MAGIC_PACK, PAK_HEADER_SIZE};

    let emotion_bytes = b"ID\tDescName\tAniName\tFrameMan1\tFrameMan2\tFrameWoman1\tFrameWoman2\tDistance\tLevelLimit\r\n2\t\xb0\xdd\t\xb0\xdd\t115\t91\t101\t115\t300\t10\r\n".to_vec();
    let mut faces_bytes = b"[List]\r\nCount=1\r\n[Face1]\r\nTip=".to_vec();
    faces_bytes.extend(jx2_data::utf8_to_tcvn3("Cười khỉ"));
    faces_bytes.extend_from_slice(
        b"\r\nText=:)\r\nSpr=\\UImage\\\xb1\xed\xc7\xe9\xb7\xfb\xb5\xc8\\01.spr\r\n",
    );

    let mut gestures_bytes = b"[Button0]\r\n$Tip=".to_vec();
    gestures_bytes.extend(jx2_data::utf8_to_tcvn3("Nắm tay nhau"));
    gestures_bytes.extend_from_slice(b"\r\nIndex=0\r\nNeedOther=1\r\n");

    let chat_bytes = jx2_data::utf8_to_tcvn3(
        "[Main]\r\nMyNameColor=255,255,255\r\nTargetColor=0,255,255\r\n[Phrase]\r\nCount=1\r\n0_Name=Ha Ha\r\n0_String=$N nhìn $n cười ha ha\r\n0_StringOnlyMe=$N cười hi hi\r\n0_Command=haha\r\n",
    );
    let mut entries: Vec<(u32, &[u8])> = vec![
        (FACE_CATALOG_INI_HASH, &faces_bytes),
        (GESTURE_CATALOG_INI_HASH, &gestures_bytes),
        (EMOTION_ACTION_TABLE_HASH, &emotion_bytes),
        (CHAT_ACTION_INI_HASH, &chat_bytes),
    ];
    entries.sort_by_key(|(hash, _)| *hash);

    let data_offset = PAK_HEADER_SIZE as u32;
    let total_data_len: usize = entries.iter().map(|(_, data)| data.len()).sum();
    let index_offset = data_offset + total_data_len as u32;
    let mut buf = Vec::new();
    buf.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    buf.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    buf.extend_from_slice(&index_offset.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&[0u8; 12]);

    let mut offsets = Vec::new();
    let mut cursor = data_offset;
    for (_, data) in &entries {
        offsets.push(cursor);
        buf.extend_from_slice(data);
        cursor += data.len() as u32;
    }
    for ((hash, data), offset) in entries.iter().zip(offsets.iter()) {
        buf.extend_from_slice(&hash.to_le_bytes());
        buf.extend_from_slice(&offset.to_le_bytes());
        buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
        buf.extend_from_slice(&(data.len() as u32 | FLAG_TYPE_NONE).to_le_bytes());
    }

    let archive = PakArchive::from_bytes(buf).expect("parse synthetic emote PAK");
    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(archive);

    let mut session = session();
    assert!(session.emote_catalog().faces.is_empty());
    session.configure_social_tables_from_vfs(&vfs);

    let loaded = session.emote_catalog();
    let e2 = loaded.emotion_action(2).expect("emotion 2 loaded from PAK");
    assert_eq!(e2.desc_name, "拜");
    assert_eq!(e2.distance, 300);
    assert_eq!(loaded.faces.len(), 1);
    assert_eq!(loaded.faces[0].tip, "Cười khỉ");
    assert_eq!(loaded.faces[0].text, ":)");
    assert_eq!(loaded.faces[0].spr, "\\UImage\\表情符等\\01.spr");
    assert_eq!(
        loaded.faces[0].spr_raw,
        b"\\UImage\\\xb1\xed\xc7\xe9\xb7\xfb\xb5\xc8\\01.spr"
    );
    assert_eq!(loaded.gestures.len(), 1);
    assert_eq!(loaded.gestures[0].button_index, 0);
    assert_eq!(loaded.gestures[0].tip, "Nắm tay nhau");
    assert!(loaded.gestures[0].need_other);
    assert_eq!(loaded.phrase_actions.len(), 1);
    assert_eq!(loaded.phrase_actions[0].command, "haha");
    assert_eq!(
        loaded.phrase_actions[0].text_with_target,
        "$N nhìn $n cười ha ha"
    );
    assert_eq!(loaded.phrase_actions[0].text_only_me, "$N cười hi hi");

    let custom = EmoteCatalog {
        my_name_color: "1,2,3".to_owned(),
        ..EmoteCatalog::default()
    };
    session.set_emote_catalog(custom);
    assert_eq!(session.emote_catalog().my_name_color, "1,2,3");
    assert!(session.emote_catalog().emotion_action(2).is_none());
}

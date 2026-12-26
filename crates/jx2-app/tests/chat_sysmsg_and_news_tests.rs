use std::path::Path;
use std::sync::Arc;

use jx2_app::news_and_sysmsg::{NEWS_SCROLL_INTERVAL_MS, NEWS_SHOW_DURATION_MS};
use jx2_app::{
    format_sysmsg, ActiveNpcDialogView, DoScriptAction, GameSession, GameSessionParityExt,
    NewsMarqueeView, ParityS2cEvent, ShowChatAudioEvent, StringResourceTable,
};
use jx2_item::{default_profile_rooms, EquipmentSlot, EQUIP_SLOT_COUNT};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    ProtocolDispatcher, S2cBattleReportSync, S2cChatChannel, S2cPlayerShowChat, S2cSyncWorld,
    S2cSystemMessageFormat2, S2cSystemMessageId, S2cSystemMessageParam, S2cSystemMessageText,
    S2cTaskProgressPacked, S2cTaskProgressText, ServerPacket,
};
use jx2_render::RegionCoord;
use jx2_social::ChatMessageSource;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "required pak missing: {}",
            pak_path.display()
        );
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn sample_string_table() -> StringResourceTable {
    let tsv_utf8 = concat!(
        "Số thứ tự\tĐộ trường thành max\tSTRING\r\n",
        "4\t0\t<color> Bạn nhận được <color=Gold> %s<color>\r\n",
        "7\t0\tGiao dịch thành công!\r\n",
        "14\t0\tHành trang của bạn không đủ chỗ trống!\r\n",
        "27\t0\t%s này không thể giao dịch\r\n",
        "bad\t0\tignored\r\n",
        "99\t0\t\r\n",
    );
    let tcvn3_bytes = jx2_data::utf8_to_tcvn3(tsv_utf8);
    StringResourceTable::from_tsv_bytes(&tcvn3_bytes)
}

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_s2c(pkt)
        .expect("S2C packet must encode")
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
            mana: 100,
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
    let _ = session.drain_outbound_packets();
}

/// Builds a raw `S2C 0x28` (`PlayerShowChat`) wire frame without re-encoding `msg` via UTF-8/TCVN3.
fn build_raw_show_chat_frame(
    msg_type: u8,
    color: u32,
    flag1: u8,
    flag2: u8,
    reserved: u16,
    payload: &[u8],
) -> Vec<u8> {
    let total_len = 14 + payload.len();
    let w_length = (total_len - 1) as u32;
    let mut frame = Vec::with_capacity(total_len);
    frame.push(0x28);
    frame.extend_from_slice(&w_length.to_le_bytes());
    frame.push(msg_type);
    frame.extend_from_slice(&color.to_le_bytes());
    frame.push(flag1);
    frame.push(flag2);
    frame.extend_from_slice(&reserved.to_le_bytes());
    frame.extend_from_slice(payload);
    frame
}

#[test]
fn string_resource_table_parses_tsv_and_optional_shiina_pak() {
    let table = sample_string_table();
    assert_eq!(
        table.get(4),
        Some("<color> Bạn nhận được <color=Gold> %s<color>")
    );
    assert_eq!(table.get(7), Some("Giao dịch thành công!"));
    assert_eq!(
        table.get(14),
        Some("Hành trang của bạn không đủ chỗ trống!")
    );
    assert_eq!(table.get(27), Some("%s này không thể giao dịch"));
    assert_eq!(table.get(99), None);

    let shiina_path = Path::new(REAL_CLIENT_DIR).join("data").join("shiina.pak");
    if shiina_path.exists() {
        let mut pak_vfs =
            VirtualFileSystem::new(Path::new(REAL_CLIENT_DIR), FindFileMode::PakFirst);
        let archive = PakArchive::open(&shiina_path).expect("open shiina.pak");
        pak_vfs.add_package(archive);

        let real_table = StringResourceTable::from_vfs_optional(&pak_vfs);
        assert_eq!(
            real_table.get(4),
            Some("<color> Bạn nhận được <color=Gold> %s<color>")
        );
        assert_eq!(real_table.get(7), Some("Giao dịch thành công!"));
        assert_eq!(
            real_table.get(14),
            Some("Hành trang của bạn không đủ chỗ trống!")
        );
        assert_eq!(real_table.get(27), Some("%s này không thể giao dịch"));
    }

    let empty_vfs = VirtualFileSystem::new(Path::new("."), FindFileMode::PakFirst);
    assert_eq!(
        StringResourceTable::from_vfs_optional(&empty_vfs).get(7),
        None
    );
}

#[test]
fn s2c_0x28_msg_type_9_flag1_id_and_inline_route_to_chat_store() {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    let slots: Vec<EquipmentSlot> = (0..EQUIP_SLOT_COUNT as u8)
        .map(EquipmentSlot::new)
        .collect();
    session
        .configure_items(&vfs, &default_profile_rooms(), &slots)
        .expect("configure_items must succeed");
    bind_local_player(&mut session, 1001, "Hero");

    // Failed configure_items (duplicate rooms) must preserve loaded string_resources.
    let mut bad_rooms = default_profile_rooms();
    bad_rooms.push(bad_rooms[0]);
    assert!(session.configure_items(&vfs, &bad_rooms, &slots).is_err());

    // Raw wire S2C 0x28: msg_type = 9, flag1 = 1, 4-byte LE u32 = 7 ([0x07, 0x00, 0x00, 0x00]).
    let raw_id_frame = build_raw_show_chat_frame(9, 0, 1, 0, 4, &[0x07, 0x00, 0x00, 0x00]);
    assert!(session.feed_network_frame(&raw_id_frame));

    // Inline msg_type = 9 with color tags stripped.
    let inline_sys = encode_s2c(&ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(
        9,
        0xffff_ffff,
        "<color=Red>Bảo trì hệ thống!</color>",
    )));
    assert!(session.feed_network_frame(&inline_sys));

    let msgs = session.chat_view().messages;
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[0].source, ChatMessageSource::System);
    assert_eq!(msgs[0].text, "Giao dịch thành công!");
    assert_eq!(msgs[1].source, ChatMessageSource::System);
    assert_eq!(msgs[1].text, "Bảo trì hệ thống!");
    assert_eq!(session.news_marquee_view(), None);
    assert_eq!(session.npc_dialog_view(), None);
}

#[test]
fn s2c_0x28_news_marquee_scrolls_expires_and_resets_on_role_change() {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(vfs).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    session.set_string_resources(sample_string_table());
    bind_local_player(&mut session, 1001, "HeroOne");

    // Mode 2 inline marquee with color tags.
    let mode2 = encode_s2c(&ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(
        2,
        0,
        "<Color=Gold>Tin tức mới</COLOR>",
    )));
    assert!(session.feed_network_frame(&mode2));

    // Mode 4 with trailing u16 countdown bytes trimmed via `reserved` (text_len = 8).
    let mut mode4_payload = jx2_data::utf8_to_tcvn3("ModeFour");
    let text_len = mode4_payload.len() as u16;
    mode4_payload.extend_from_slice(&[0x3c, 0x00]);
    let mode4 = build_raw_show_chat_frame(4, 0, 0, 0, text_len, &mode4_payload);
    assert!(session.feed_network_frame(&mode4));

    assert_eq!(
        session.news_marquee_view(),
        Some(NewsMarqueeView {
            text: "Tin tức mới".to_string(),
            scroll_char_offset: 0,
            remaining_ms: NEWS_SHOW_DURATION_MS,
        })
    );

    session.advance_clock_ms(NEWS_SCROLL_INTERVAL_MS * 3);
    assert_eq!(
        session.news_marquee_view(),
        Some(NewsMarqueeView {
            text: "Tin tức mới".to_string(),
            scroll_char_offset: 3,
            remaining_ms: NEWS_SHOW_DURATION_MS - NEWS_SCROLL_INTERVAL_MS * 3,
        })
    );

    // At 10_000 ms elapsed, the first item expires and advances to queued "ModeFour".
    session.advance_clock_ms(NEWS_SHOW_DURATION_MS - NEWS_SCROLL_INTERVAL_MS * 3);
    assert_eq!(
        session.news_marquee_view(),
        Some(NewsMarqueeView {
            text: "ModeFour".to_string(),
            scroll_char_offset: 0,
            remaining_ms: NEWS_SHOW_DURATION_MS,
        })
    );

    // Role change clears marquee without clearing string_resources.
    bind_local_player(&mut session, 1002, "HeroTwo");
    assert_eq!(session.news_marquee_view(), None);

    // S2C 0x42 still resolves after role change.
    let sys_7 = encode_s2c(&ServerPacket::SystemMessageId(S2cSystemMessageId {
        msg_id: 7,
    }));
    assert!(session.feed_network_frame(&sys_7));
    assert_eq!(session.chat_view().messages.len(), 1);
    assert_eq!(
        session.chat_view().messages[0].text,
        "Giao dịch thành công!"
    );
}

#[test]
fn s2c_0x28_types_0_and_1_remain_exclusively_in_npc_dialog() {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(vfs).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    session.set_string_resources(sample_string_table());
    bind_local_player(&mut session, 1001, "Hero");

    let talk = encode_s2c(&ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(
        0,
        0xffff_ffff,
        "Trang 1|Trang 2",
    )));
    assert!(session.feed_network_frame(&talk));
    assert!(matches!(
        session.npc_dialog_view(),
        Some(ActiveNpcDialogView::Talk { .. })
    ));
    assert!(session.chat_view().messages.is_empty());
    assert_eq!(session.news_marquee_view(), None);

    let say = encode_s2c(&ServerPacket::PlayerShowChat(S2cPlayerShowChat {
        msg_type: 1,
        color: 42,
        flag1: 0,
        flag2: 2,
        reserved: 0,
        msg: "Chọn mục?|Mở tiệm|Đóng".to_string(),
        raw_msg_bytes: Box::default(),
    }));
    assert!(session.feed_network_frame(&say));
    assert!(matches!(
        session.npc_dialog_view(),
        Some(ActiveNpcDialogView::Say { .. })
    ));
    assert!(session.chat_view().messages.is_empty());
    assert_eq!(session.news_marquee_view(), None);
}

#[test]
fn s2c_0x42_routes_static_ids_skips_format_templates_and_ignores_missing() {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(vfs).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    session.set_string_resources(sample_string_table());
    bind_local_player(&mut session, 1001, "Hero");

    for msg_id in [7u16, 14, 27, 1102] {
        let pkt = encode_s2c(&ServerPacket::SystemMessageId(S2cSystemMessageId {
            msg_id,
        }));
        assert!(session.feed_network_frame(&pkt));
    }

    let msgs = session.chat_view().messages;
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[0].source, ChatMessageSource::System);
    assert_eq!(msgs[0].text, "Giao dịch thành công!");
    assert_eq!(msgs[1].source, ChatMessageSource::System);
    assert_eq!(msgs[1].text, "Hành trang của bạn không đủ chỗ trống!");
}

#[test]
fn s2c_system_notices_reach_system_chat() {
    assert_eq!(format_sysmsg("x %d %s", &["1", "y"]), "x 1 y");
    let mut session = GameSession::new(WorldSimulation::new(real_vfs()).expect("sim"));
    let tsv = "1\t0\tA: %s | %s\r\n33\t0\tTiến độ: Đã diệt %s\r\n1500\t0\t%s\r\n";
    session.set_string_resources(StringResourceTable::from_tsv_bytes(
        &jx2_data::utf8_to_tcvn3(tsv),
    ));
    bind_local_player(&mut session, 1001, "Hero");
    assert!(session.feed_network_frame(&[0x51, 7, 0, 0, 0, 0xdc, 0x05, 0])); // pcap Frame #3: msg_id 1500 empty -> dropped
    assert!(session.chat_view().messages.is_empty());
    for packet in [
        ServerPacket::SystemMessageText(S2cSystemMessageText {
            text: "<color=Red>Xin chao</color>".into(),
        }),
        ServerPacket::SystemMessageParam(S2cSystemMessageParam {
            param: 2,
            text: "Hai".into(),
        }),
        ServerPacket::TaskProgressText(S2cTaskProgressText::new(1500, "<color=Gold>Kiếm</color>")),
        ServerPacket::TaskProgressPacked(S2cTaskProgressPacked::new(33, 3, 9, "Sói")),
        ServerPacket::SystemMessageFormat2(S2cSystemMessageFormat2 {
            msg_id: 1,
            arg1: "x".into(),
            arg2: "y".into(),
        }),
        ServerPacket::TaskProgressText(S2cTaskProgressText::new(999, "Raw")),
    ] {
        assert!(session.feed_network_frame(&encode_s2c(&packet)));
    }
    let broadcast = ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
        sender: "Chú ý".into(),
        channel_id: 0xffff_ffff,
        message: "Số liệu xếp hạng [3V3]Server Nguồn đã đổi mới".into(),
    });
    assert_eq!(
        session
            .feed_tcp_frame(&encode_s2c(&broadcast))
            .packets_handled,
        1
    ); // pcap Frame #5
    let msgs = session.chat_view().messages;
    let texts: Vec<&str> = msgs.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "Xin chao",
            "Hai",
            "Kiếm",
            "Tiến độ: Đã diệt Sói 3/9",
            "A: x | y",
            "Raw",
            "Chú ý: Số liệu xếp hạng [3V3]Server Nguồn đã đổi mới"
        ]
    );
    assert!(msgs.iter().all(|m| m.source == ChatMessageSource::System));
}

#[test]
fn s2c_0x28_msg_types_5_to_8_route_audio_and_doscript() {
    let mut session = GameSession::new(WorldSimulation::new(real_vfs()).expect("sim"));
    bind_local_player(&mut session, 1001, "Hero");

    let noop = S2cPlayerShowChat::new(5, 0, "ignored");
    assert!(session.feed_network_frame(&encode_s2c(&ServerPacket::PlayerShowChat(noop))));
    assert!(session.drain_audio_effects().is_empty());
    assert!(session.drain_do_script_actions().is_empty());

    let mut music_loop = S2cPlayerShowChat::new(6, 0, "\\music\\battle.mp3");
    music_loop.flag1 = 1;
    let music_once = S2cPlayerShowChat::new(6, 0, "\\music\\town.mp3");
    let sound = S2cPlayerShowChat::new(7, 0, "\\sound\\ding.wav");
    for pkt in [music_loop, music_once, sound] {
        assert!(session.feed_network_frame(&encode_s2c(&ServerPacket::PlayerShowChat(pkt))));
    }
    assert_eq!(
        session.drain_audio_effects(),
        vec![
            ShowChatAudioEvent::PlayMusic {
                path: "\\music\\battle.mp3".to_owned(),
                looped: true,
            },
            ShowChatAudioEvent::PlayMusic {
                path: "\\music\\town.mp3".to_owned(),
                looped: false,
            },
            ShowChatAudioEvent::PlaySound {
                path: "\\sound\\ding.wav".to_owned(),
            },
        ]
    );

    let open_shop = S2cPlayerShowChat::new(8, 0, "Open([[EquipShop]], 3, [[Badge]]);");
    let open_yunbiao = S2cPlayerShowChat::new(8, 0, "Open([[YunBiao]])");
    let open_help = S2cPlayerShowChat::new(8, 0, "Open(\"help\")");
    for pkt in [open_shop, open_yunbiao, open_help] {
        assert!(session.feed_network_frame(&encode_s2c(&ServerPacket::PlayerShowChat(pkt))));
    }
    let shop_view = session.equip_shop_view();
    assert!(shop_view.is_open);
    assert_eq!(shop_view.shop_id, 3);
    assert_eq!(shop_view.title, "Badge");
    assert_eq!(
        session.drain_do_script_actions(),
        vec![
            DoScriptAction::OpenWindow {
                target: "YunBiao".to_owned(),
            },
            DoScriptAction::OpenWindow {
                target: "help".to_owned(),
            },
        ]
    );
}

#[test]
fn s2c_0x7a_routes_to_battle_report_sync_not_equip_shop() {
    let mut session = GameSession::new(WorldSimulation::new(real_vfs()).expect("sim"));
    bind_local_player(&mut session, 1001, "Hero");

    let payload = b"Open([[EquipShop]], 3, [[Shop]])\0".to_vec();
    let pkt = ServerPacket::BattleReportSync(S2cBattleReportSync::new(payload.clone()));
    assert!(session.feed_network_frame(&encode_s2c(&pkt)));
    assert!(!session.equip_shop_view().is_open);
    assert_eq!(
        session.drain_parity_s2c_events(),
        vec![ParityS2cEvent::BattleReportSync(S2cBattleReportSync::new(
            payload
        ))]
    );
}

use std::path::Path;
use std::sync::Arc;

use jx2_app::{GameSession, GameSessionParityExt, ParityS2cEvent, StorageError};
use jx2_item::{
    default_profile_rooms, EquipRequirements, InventoryLocation, ROOM_BAG, ROOM_GUILD_BOX,
};
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNewTongHandler, C2sPlayerMoveItem, ClientPacket, ItemGridCoord, ProtocolDispatcher,
    S2cItemMoved, S2cItemSync, S2cNewTongHandler, S2cNpcTongSync, S2cTongBaseInfo,
    S2cTongBaseRefresh, ServerPacket,
};
use jx2_social::{
    ChatMessageSource, GuildActionError, GuildActionRequest, GuildNoticeKind, GuildPanelView,
    MAX_GUILD_MEMBER_NAME_TCVN3_BYTES, MAX_GUILD_TEXT_TCVN3_BYTES, MAX_RECENT_GUILD_EVENTS,
    TONG_CHANNEL_ID,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    evaluate_verified_prefix, NpcKind, RelationContext, RelationOutcome, RelationRaw,
    WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE, RELATION_RAW_OBSERVED_NEUTRAL,
    RELATION_RAW_PLAYER_CAMP_ZERO,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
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

fn new_session() -> GameSession {
    let sim = WorldSimulation::new(real_vfs()).expect("world simulation init");
    GameSession::new(sim)
}

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_s2c(pkt)
        .expect("S2C packet must encode cleanly")
        .to_vec()
}

fn encode_c2s_packet(pkt: &ClientPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_c2s(pkt)
        .expect("C2S packet must encode cleanly")
        .to_vec()
}

#[allow(clippy::too_many_arguments)]
fn send_player_normal_sync_with_tong(
    session: &mut GameSession,
    player_id: u32,
    name: &str,
    tong_name_id: u32,
    tong_name: &str,
    tong_title: &str,
    tong_field: u32,
    tong_flag: u8,
) {
    let frame = encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(
        S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 50,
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
            tong_name: tong_name.to_string(),
            tong_title: tong_title.to_string(),
            tong_field,
            tong_flag,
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
            tong_name_id,
        },
    )));
    assert!(session.feed_network_frame(&frame));
}

fn send_player_normal_sync(
    session: &mut GameSession,
    player_id: u32,
    name: &str,
    tong_name_id: u32,
    tong_name: &str,
    tong_title: &str,
) {
    send_player_normal_sync_with_tong(
        session,
        player_id,
        name,
        tong_name_id,
        tong_name,
        tong_title,
        0,
        0,
    );
}

#[allow(clippy::too_many_arguments)]
fn send_npc_normal_sync(
    session: &mut GameSession,
    id: u32,
    kind: u8,
    mode_nibble: u8,
    tong_name_id: u32,
    tong_name: &str,
    tong_title: &str,
    tong_figure: u32,
    tong_flag: u8,
) {
    let frame = encode_s2c(&ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: 100,
            mps_y: 100,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 1,
        kind,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte: 0,
        stats_3d_41: [0; 5],
        camp: 2,
        command_params: [0; 5],
        aux_flags_57_5d: [0, mode_nibble & 0x0f, 0, 0, 0, 0, 0],
        linked_npc_ids: [0; 5],
        master_id: 0,
        tong_banner_raw: 0,
        tong_name_id,
        tong_name: tong_name.to_string(),
        tong_title: tong_title.to_string(),
        tong_figure,
        tong_flag,
        mount_aura_byte_c3: 0,
        mount_aura_flag_c4: 0,
        mount_aura_word_c5: 0,
        aux_c7: 0,
        secondary_name: String::new(),
        stall_name: String::new(),
        title: String::new(),
        name: format!("Entity{id}"),
    })));
    assert!(session.feed_network_frame(&frame));
}

fn feed_new_tong(session: &mut GameSession, pkt: S2cNewTongHandler) {
    let frame = encode_s2c(&ServerPacket::NewTongHandler(pkt));
    assert!(session.feed_network_frame(&frame));
}

#[test]
fn configure_items_loads_real_tongtotem_tsv_and_projects_guild_totem_view() {
    let vfs = real_vfs();
    let mut session = GameSession::new(WorldSimulation::new(Arc::clone(&vfs)).expect("world sim"));
    assert!(session.guild_totem_view().catalog.is_empty());
    session
        .configure_items(&vfs, &default_profile_rooms(), &[])
        .expect("configure_items must succeed");
    send_player_normal_sync_with_tong(
        &mut session,
        1001,
        "Hero",
        0x1122_3344,
        "Dragon",
        "Member",
        1,
        1,
    );
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::Totem {
            totem_id: 7,
            totem_param: 99,
        },
    );
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::TotemMaterial {
            materials: [1, 2, 3, 4, 5],
        },
    );

    let view = session.guild_totem_view();
    assert_eq!(view.catalog.len(), 10);
    assert!(view.catalog.iter().map(|entry| entry.id).eq(1..=10));
    assert_eq!(view.catalog[3].offset_y, -220);
    assert_eq!(view.catalog[6].offset_y, -80);
    assert_eq!(view.totem_id, Some(7));
    assert_eq!(view.totem_param, Some(99));
    assert_eq!(view.totem_materials, Some([1, 2, 3, 4, 5]));
}

#[test]
fn s2c_0x78_tong_base_refresh_syncs_in_guild_bumps_epoch_and_resets_on_role_switch() {
    let mut session = new_session();
    let refresh = encode_s2c(&ServerPacket::TongBaseRefresh(S2cTongBaseRefresh));
    let event = ParityS2cEvent::TongBaseRefresh(S2cTongBaseRefresh);

    send_player_normal_sync_with_tong(&mut session, 1001, "Solo", 0, "", "", 0, 0);
    session.drain_outbound_packets();
    session.drain_parity_s2c_events();
    assert!(session.feed_network_frame(&refresh));
    assert_eq!(session.guild_base_refresh_epoch(), 0);
    assert!(session.drain_outbound_packets().is_empty());
    assert!(session.drain_parity_s2c_events().contains(&event));

    send_player_normal_sync_with_tong(
        &mut session,
        1002,
        "Hero",
        0x1122_3344,
        "Dragon",
        "Member",
        1,
        1,
    );
    session.drain_outbound_packets();
    session.drain_parity_s2c_events();
    let mut queries = vec![C2sNewTongHandler::RefreshBaseInfo];
    queries.extend((1..=6).map(|rank_kind| C2sNewTongHandler::QueryMemberList {
        rank_kind,
        start_index: 0,
        count: 30,
    }));
    queries.extend([
        C2sNewTongHandler::QueryRule,
        C2sNewTongHandler::QueryNotice,
        C2sNewTongHandler::QueryAllEvents,
    ]);
    let expected: Vec<_> = queries
        .into_iter()
        .map(ClientPacket::NewTongHandler)
        .collect();

    assert!(session.feed_network_frame(&refresh));
    assert_eq!(session.guild_base_refresh_epoch(), 1);
    assert!(session.drain_parity_s2c_events().contains(&event));
    assert_eq!(session.drain_outbound_packets(), expected);

    assert!(session.feed_network_frame(&refresh));
    assert_eq!(session.guild_base_refresh_epoch(), 2);
    assert_eq!(session.drain_outbound_packets(), expected);

    send_player_normal_sync_with_tong(&mut session, 2002, "Alt", 0, "", "", 0, 0);
    assert_eq!(session.guild_base_refresh_epoch(), 0);
}

#[test]
fn guild_view_reads_identity_from_world_entity_and_telemetry_from_store() {
    let mut session = new_session();
    // 0x23 initial spawn persists tong_field -> tong_figure and tong_flag -> tong_flag.
    send_player_normal_sync_with_tong(
        &mut session,
        1001,
        "HeroOne",
        0x1122_3344,
        "InitTong",
        "Member",
        0x0011_2233,
        4,
    );
    let local_key = session.sim.world.local_player.expect("local player bound");
    let local_entity = session.sim.world.get(local_key).expect("local entity");
    assert_eq!(local_entity.tong_figure, 0x0011_2233);
    assert_eq!(local_entity.tong_flag, 4);

    // 0x23 re-sync updates tong_figure and tong_flag via apply_player_fields.
    send_player_normal_sync_with_tong(
        &mut session,
        1001,
        "HeroOne",
        0x1122_3344,
        "InitTong",
        "Member",
        0x0044_5566,
        6,
    );
    let local_entity = session.sim.world.get(local_key).expect("local entity");
    assert_eq!(local_entity.tong_figure, 0x0044_5566);
    assert_eq!(local_entity.tong_flag, 6);

    // 0x24 kind == 5 persists tong_figure / tong_flag; non-kind-5 keeps them zeroed.
    send_npc_normal_sync(
        &mut session,
        2002,
        5,
        3,
        0x5566_7788,
        "ThienDiaHoi",
        "Member",
        0x7788_99aa,
        11,
    );
    let peer_key = session.sim.world.get_by_dw_id(2002).expect("peer spawned");
    let peer_entity = session.sim.world.get(peer_key).expect("peer entity");
    assert_eq!(peer_entity.kind, NpcKind::Player);
    assert_eq!(peer_entity.tong_name_id, Some(0x5566_7788));
    assert_eq!(peer_entity.tong_figure, 0x7788_99aa);
    assert_eq!(peer_entity.tong_flag, 11);

    send_npc_normal_sync(
        &mut session,
        2003,
        0,
        3,
        0x5566_7788,
        "Ignored",
        "Ignored",
        0x1234_5678,
        99,
    );
    let npc_key = session.sim.world.get_by_dw_id(2003).expect("npc spawned");
    let npc_entity = session.sim.world.get(npc_key).expect("npc entity");
    assert_eq!(npc_entity.tong_figure, 0);
    assert_eq!(npc_entity.tong_flag, 0);

    // 0x65 NpcTongSync updates tong_name_id, tong_figure, tong_flag, tong_name, tong_title.
    let tong_sync = encode_s2c(&ServerPacket::NpcTongSync(S2cNpcTongSync {
        npc_id: 1001,
        tong_figure: 0xabcd_0001,
        tong_name_id: 0x5566_7788,
        tong_flag: 7,
        tong_name: "ThienDia".to_string(),
        tong_title: "TruongLao".to_string(),
    }));
    assert!(session.feed_network_frame(&tong_sync));

    // 0x62 sub 0x28 BaseInfo updates local WorldEntity identity directly.
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::BaseInfo(Box::new(S2cTongBaseInfo {
            tong_name: "ThienDiaHoi".to_string(),
            duty_title: "BangChu".to_string(),
            tong_flag: 9,
            tong_figure: 0x0000_beef,
            raw_metrics: [1, 2, 3, 4, 5, 6, 7, 8],
        })),
    );

    // Telemetry + events + acks + non-reset error + ChatArrival preservation.
    feed_new_tong(&mut session, S2cNewTongHandler::LevelUp { level: 5 });
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::Population { population: 120 },
    );
    feed_new_tong(&mut session, S2cNewTongHandler::Rank { rank: 3 });
    feed_new_tong(&mut session, S2cNewTongHandler::Cash { cash: 987_654 });

    for idx in 0..(MAX_RECENT_GUILD_EVENTS as u32 + 3) {
        feed_new_tong(
            &mut session,
            S2cNewTongHandler::NewEvent {
                timestamp_or_id: 100 + idx,
                message: format!("Event-{idx}"),
            },
        );
    }

    feed_new_tong(
        &mut session,
        S2cNewTongHandler::KickAck {
            member_name: "OldMember".to_string(),
        },
    );
    feed_new_tong(&mut session, S2cNewTongHandler::RuleUpdated);
    feed_new_tong(&mut session, S2cNewTongHandler::NoticePosted);
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::ErrorNotice {
            op_code: 0x09,
            err_code: 42,
        },
    );

    let view_before_chat = session.guild_view();
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::ChatArrival {
            reserved: [0; 4],
            sender: "GuildMate".to_string(),
            message: "Hello guild".to_string(),
        },
    );
    assert_eq!(session.guild_view(), view_before_chat);
    let chat = session.chat_view();
    assert_eq!(chat.messages.len(), 1);
    assert_eq!(
        chat.messages[0].source,
        ChatMessageSource::Channel {
            channel_id: TONG_CHANNEL_ID,
            sender: "GuildMate".to_string(),
            succeeded: true,
        }
    );
    assert_eq!(chat.messages[0].text, "Hello guild");

    // Parity with WorldState::local_player and GetRelation (mv == 3 guild branch).
    let local_entity = session.sim.world.get(local_key).expect("local entity");
    assert_eq!(local_entity.tong_name, "ThienDiaHoi");
    assert_eq!(local_entity.tong_title, "BangChu");
    assert_eq!(local_entity.tong_name_id, Some(0x5566_7788));
    assert_eq!(local_entity.tong_figure, 0x0000_beef);
    assert_eq!(local_entity.tong_flag, 9);

    let same_guild_target = session.sim.world.get(peer_key).expect("peer entity");
    let mut viewer_for_rel = local_entity.clone();
    viewer_for_rel.relation_mode_211 = Some(3);
    let non_peace_ctx = RelationContext {
        viewer_peace: Some(false),
        target_peace: Some(false),
        team_shortcut: Some(false),
    };
    let peace_ctx = RelationContext {
        viewer_peace: Some(true),
        target_peace: Some(false),
        team_shortcut: Some(false),
    };
    assert_eq!(
        evaluate_verified_prefix(
            Some(&viewer_for_rel),
            Some(same_guild_target),
            &non_peace_ctx
        ),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO))
    );
    assert_eq!(
        evaluate_verified_prefix(Some(&viewer_for_rel), Some(same_guild_target), &peace_ctx),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_PLAYER_CAMP_ZERO))
    );

    let mut diff_guild_target = same_guild_target.clone();
    diff_guild_target.tong_name_id = Some(0xDEAD_BEEF);
    assert_eq!(
        evaluate_verified_prefix(
            Some(&viewer_for_rel),
            Some(&diff_guild_target),
            &non_peace_ctx
        ),
        RelationOutcome::Raw(RelationRaw(0x8))
    );
    assert_eq!(
        evaluate_verified_prefix(Some(&viewer_for_rel), Some(&diff_guild_target), &peace_ctx),
        RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL))
    );

    let view = session.guild_view();
    match view {
        GuildPanelView::MemberSummary {
            tong_name,
            tong_title,
            tong_name_id,
            tong_figure,
            tong_flag,
            level,
            population,
            rank,
            cash,
            recent_events,
            last_notice,
            ..
        } => {
            assert_eq!(tong_name, local_entity.tong_name);
            assert_eq!(tong_title, local_entity.tong_title);
            assert_eq!(tong_name_id, local_entity.tong_name_id.unwrap_or(0));
            assert_eq!(tong_figure, local_entity.tong_figure);
            assert_eq!(tong_flag, local_entity.tong_flag);
            assert_eq!(level, Some(5));
            assert_eq!(population, Some(120));
            assert_eq!(rank, Some(3));
            assert_eq!(cash, Some(987_654));
            assert_eq!(recent_events.len(), MAX_RECENT_GUILD_EVENTS);
            assert_eq!(recent_events[0].timestamp_or_id, 103);
            assert_eq!(
                recent_events.last().expect("last event").timestamp_or_id,
                122
            );
            let notice = last_notice.expect("last_notice present");
            assert_eq!(notice.kind, GuildNoticeKind::Error);
            assert!(notice.text.contains("0x09"));
            assert!(notice.text.contains("42"));
        }
        other => panic!("expected MemberSummary, got {other:?}"),
    }
}

#[test]
fn membership_reset_packets_clear_world_entity_and_guild_telemetry() {
    let cases = [
        (
            S2cNewTongHandler::LeaveAck,
            Some(GuildNoticeKind::MembershipCleared),
        ),
        (
            S2cNewTongHandler::KickedNotice,
            Some(GuildNoticeKind::MembershipCleared),
        ),
        (S2cNewTongHandler::RemovedSilent, None),
        (
            S2cNewTongHandler::TongDeleted,
            Some(GuildNoticeKind::MembershipCleared),
        ),
        (
            S2cNewTongHandler::ErrorNotice {
                op_code: 0x1b,
                err_code: 7,
            },
            Some(GuildNoticeKind::Error),
        ),
    ];

    for (reset_pkt, expected_notice_kind) in cases {
        let mut session = new_session();
        send_player_normal_sync(
            &mut session,
            1001,
            "HeroOne",
            0x9988_7766,
            "MyTong",
            "Elder",
        );
        feed_new_tong(
            &mut session,
            S2cNewTongHandler::BaseInfo(Box::new(S2cTongBaseInfo {
                tong_name: "MyTong".to_string(),
                duty_title: "Elder".to_string(),
                tong_flag: 3,
                tong_figure: 0x44,
                raw_metrics: [0; 8],
            })),
        );
        feed_new_tong(&mut session, S2cNewTongHandler::LevelUp { level: 4 });
        feed_new_tong(
            &mut session,
            S2cNewTongHandler::Population { population: 55 },
        );
        feed_new_tong(&mut session, S2cNewTongHandler::Rank { rank: 2 });
        feed_new_tong(&mut session, S2cNewTongHandler::Cash { cash: 5000 });
        feed_new_tong(
            &mut session,
            S2cNewTongHandler::NewEvent {
                timestamp_or_id: 1,
                message: "Joined".to_string(),
            },
        );

        send_npc_normal_sync(
            &mut session,
            2002,
            5,
            3,
            0x9988_7766,
            "MyTong",
            "Elder",
            0x44,
            3,
        );
        let peer_key = session.sim.world.get_by_dw_id(2002).expect("peer spawned");

        feed_new_tong(&mut session, reset_pkt.clone());

        let local_key = session.sim.world.local_player.expect("local player bound");
        let local_entity = session.sim.world.get(local_key).expect("local entity");
        assert_eq!(local_entity.tong_name_id, Some(0));
        assert_eq!(local_entity.tong_figure, 0);
        assert_eq!(local_entity.tong_flag, 0);
        assert!(local_entity.tong_name.is_empty());
        assert!(local_entity.tong_title.is_empty());

        let peer_entity = session.sim.world.get(peer_key).expect("peer entity");
        let mut viewer_after_reset = local_entity.clone();
        viewer_after_reset.relation_mode_211 = Some(3);
        assert_eq!(
            evaluate_verified_prefix(
                Some(&viewer_after_reset),
                Some(peer_entity),
                &RelationContext {
                    viewer_peace: Some(false),
                    target_peace: Some(false),
                    team_shortcut: Some(false),
                },
            ),
            RelationOutcome::Raw(RelationRaw(0x8))
        );
        assert_eq!(
            evaluate_verified_prefix(
                Some(&viewer_after_reset),
                Some(peer_entity),
                &RelationContext {
                    viewer_peace: Some(true),
                    target_peace: Some(false),
                    team_shortcut: Some(false),
                },
            ),
            RelationOutcome::Raw(RelationRaw(RELATION_RAW_OBSERVED_NEUTRAL))
        );

        match session.guild_view() {
            GuildPanelView::NotInGuild { last_notice } => match expected_notice_kind {
                Some(kind) => {
                    let notice = last_notice.expect("expected reset notice");
                    assert_eq!(notice.kind, kind);
                }
                None => assert!(
                    last_notice.is_none(),
                    "RemovedSilent must stay silent: {last_notice:?}"
                ),
            },
            other => panic!("expected NotInGuild after {reset_pkt:?}, got {other:?}"),
        }
    }

    // Role switch resets GuildStore.
    let mut session = new_session();
    send_player_normal_sync(&mut session, 1001, "RoleA", 0x10, "TongA", "TitleA");
    feed_new_tong(&mut session, S2cNewTongHandler::LevelUp { level: 9 });
    feed_new_tong(&mut session, S2cNewTongHandler::RuleUpdated);
    send_player_normal_sync(&mut session, 2002, "RoleB", 0x20, "TongB", "TitleB");
    match session.guild_view() {
        GuildPanelView::MemberSummary {
            tong_name,
            level,
            last_notice,
            ..
        } => {
            assert_eq!(tong_name, "TongB");
            assert_eq!(level, None);
            assert!(last_notice.is_none());
        }
        other => panic!("expected MemberSummary after role switch, got {other:?}"),
    }

    // Unbound local player guards cleanly without panicking or mutating GuildStore.
    let mut unbound = new_session();
    feed_new_tong(&mut unbound, S2cNewTongHandler::LevelUp { level: 99 });
    feed_new_tong(&mut unbound, S2cNewTongHandler::RuleUpdated);
    assert_eq!(
        unbound.guild_view(),
        GuildPanelView::NotInGuild { last_notice: None }
    );
}

#[test]
fn admitted_guild_actions_emit_exact_c2s_0x48_frames_and_unsupported_emit_zero() {
    let mut session = new_session();

    // Disconnected / unbound local player emits zero packets.
    assert_eq!(
        session.request_guild_action(GuildActionRequest::RefreshBaseInfo),
        Err(GuildActionError::Disconnected)
    );
    assert!(session.drain_outbound_packets().is_empty());

    // Bound but not in guild: RefreshBaseInfo is admitted, others return NotInGuild.
    send_player_normal_sync(&mut session, 1001, "SoloPlayer", 0, "", "");
    let _ = session.drain_outbound_packets();
    assert_eq!(
        session.request_guild_action(GuildActionRequest::LeaveGuild),
        Err(GuildActionError::NotInGuild)
    );
    assert_eq!(
        session.request_guild_action(GuildActionRequest::KickMember {
            member_name: "Target".to_string(),
        }),
        Err(GuildActionError::NotInGuild)
    );
    assert!(session.drain_outbound_packets().is_empty());

    assert_eq!(
        session.request_guild_action(GuildActionRequest::RefreshBaseInfo),
        Ok(C2sNewTongHandler::RefreshBaseInfo)
    );
    let out = session.drain_outbound_packets();
    assert_eq!(out.len(), 1);
    assert_eq!(
        encode_c2s_packet(&out[0]),
        vec![0x48, 0x05, 0x00, 0x00, 0x00, 0x1b]
    );

    // Bind into guild.
    send_player_normal_sync(&mut session, 1001, "GuildMaster", 0x1234, "Alpha", "Leader");
    let view_snapshot = session.guild_view();

    // Unsupported actions emit zero packets and do not mutate guild_view().
    for label in [
        "DismissGuild",
        "CreateGuild",
        "AppointMember",
        "Treasury",
        "Totem",
        "RequestEventLog",
    ] {
        assert_eq!(
            session.request_guild_action(GuildActionRequest::Unsupported { label }),
            Err(GuildActionError::Unsupported(label))
        );
    }
    assert!(session.drain_outbound_packets().is_empty());
    assert_eq!(session.guild_view(), view_snapshot);

    // Invalid inputs emit zero packets and do not mutate guild_view().
    assert_eq!(
        session.request_guild_action(GuildActionRequest::KickMember {
            member_name: "   ".to_string(),
        }),
        Err(GuildActionError::EmptyInput)
    );
    assert_eq!(
        session.request_guild_action(GuildActionRequest::KickMember {
            member_name: "A".repeat(MAX_GUILD_MEMBER_NAME_TCVN3_BYTES + 1),
        }),
        Err(GuildActionError::InputTooLong)
    );
    assert_eq!(
        session.request_guild_action(GuildActionRequest::UpdateRule {
            text: " \t ".to_string(),
        }),
        Err(GuildActionError::EmptyInput)
    );
    assert_eq!(
        session.request_guild_action(GuildActionRequest::PostNotice {
            text: "X".repeat(MAX_GUILD_TEXT_TCVN3_BYTES + 1),
        }),
        Err(GuildActionError::InputTooLong)
    );
    assert_eq!(
        session.request_guild_action(GuildActionRequest::UpdateRule {
            text: "X".repeat(MAX_GUILD_TEXT_TCVN3_BYTES + 1),
        }),
        Err(GuildActionError::InputTooLong)
    );
    assert!(session.drain_outbound_packets().is_empty());
    assert_eq!(session.guild_view(), view_snapshot);

    // Multi-byte UTF-8 -> TCVN3 byte-length counting: 'ệ' is 3 UTF-8 bytes, 1 TCVN3 byte.
    let viet_128 = "ệ".repeat(MAX_GUILD_TEXT_TCVN3_BYTES);
    assert_eq!(viet_128.len(), 384);
    assert_eq!(
        session.request_guild_action(GuildActionRequest::UpdateRule {
            text: viet_128.clone(),
        }),
        Ok(C2sNewTongHandler::UpdateRule {
            text: viet_128.clone(),
        })
    );
    let out = session.drain_outbound_packets();
    assert_eq!(out.len(), 1);
    assert_eq!(
        encode_c2s_packet(&out[0]).len(),
        8 + MAX_GUILD_TEXT_TCVN3_BYTES
    );

    let ascii_128 = "X".repeat(MAX_GUILD_TEXT_TCVN3_BYTES);
    assert_eq!(
        session.request_guild_action(GuildActionRequest::PostNotice {
            text: ascii_128.clone(),
        }),
        Ok(C2sNewTongHandler::PostNotice { text: ascii_128 })
    );
    let out = session.drain_outbound_packets();
    assert_eq!(out.len(), 1);
    assert_eq!(
        encode_c2s_packet(&out[0]).len(),
        8 + MAX_GUILD_TEXT_TCVN3_BYTES
    );

    let viet_129 = "ệ".repeat(MAX_GUILD_TEXT_TCVN3_BYTES + 1);
    assert_eq!(
        session.request_guild_action(GuildActionRequest::PostNotice { text: viet_129 }),
        Err(GuildActionError::InputTooLong)
    );
    let viet_31 = "ệ".repeat(MAX_GUILD_MEMBER_NAME_TCVN3_BYTES);
    assert_eq!(viet_31.len(), 93);
    assert_eq!(
        session.request_guild_action(GuildActionRequest::KickMember {
            member_name: viet_31.clone(),
        }),
        Ok(C2sNewTongHandler::KickMember {
            member_name: viet_31,
        })
    );
    assert_eq!(session.drain_outbound_packets().len(), 1);
    assert_eq!(
        session.request_guild_action(GuildActionRequest::KickMember {
            member_name: "ệ".repeat(MAX_GUILD_MEMBER_NAME_TCVN3_BYTES + 1),
        }),
        Err(GuildActionError::InputTooLong)
    );
    assert!(session.drain_outbound_packets().is_empty());
    assert_eq!(session.guild_view(), view_snapshot);

    // 1. RefreshBaseInfo (0x1b)
    assert_eq!(
        session.request_guild_action(GuildActionRequest::RefreshBaseInfo),
        Ok(C2sNewTongHandler::RefreshBaseInfo)
    );
    let out = session.drain_outbound_packets();
    assert_eq!(out.len(), 1);
    assert_eq!(
        encode_c2s_packet(&out[0]),
        vec![0x48, 0x05, 0x00, 0x00, 0x00, 0x1b]
    );
    assert_eq!(session.guild_view(), view_snapshot);

    // 2. LeaveGuild (0x0a)
    assert_eq!(
        session.request_guild_action(GuildActionRequest::LeaveGuild),
        Ok(C2sNewTongHandler::LeaveGuild)
    );
    let out = session.drain_outbound_packets();
    assert_eq!(out.len(), 1);
    assert_eq!(
        encode_c2s_packet(&out[0]),
        vec![0x48, 0x05, 0x00, 0x00, 0x00, 0x0a]
    );
    assert_eq!(session.guild_view(), view_snapshot);

    // 3. KickMember (0x09)
    assert_eq!(
        session.request_guild_action(GuildActionRequest::KickMember {
            member_name: " BadMember ".to_string(),
        }),
        Ok(C2sNewTongHandler::KickMember {
            member_name: "BadMember".to_string(),
        })
    );
    let out = session.drain_outbound_packets();
    assert_eq!(out.len(), 1);
    let mut expected_kick = vec![0x48, 0x25, 0x00, 0x00, 0x00, 0x09];
    let mut name_buf = [0u8; 32];
    name_buf[..9].copy_from_slice(b"BadMember");
    expected_kick.extend_from_slice(&name_buf);
    assert_eq!(encode_c2s_packet(&out[0]), expected_kick);
    assert_eq!(session.guild_view(), view_snapshot);

    // 4. UpdateRule (0x0d)
    assert_eq!(
        session.request_guild_action(GuildActionRequest::UpdateRule {
            text: " Rule 1 ".to_string(),
        }),
        Ok(C2sNewTongHandler::UpdateRule {
            text: "Rule 1".to_string(),
        })
    );
    let out = session.drain_outbound_packets();
    assert_eq!(out.len(), 1);
    assert_eq!(
        encode_c2s_packet(&out[0]),
        vec![0x48, 0x0d, 0x00, 0x00, 0x00, 0x0d, 0x06, 0x00, b'R', b'u', b'l', b'e', b' ', b'1']
    );
    assert_eq!(session.guild_view(), view_snapshot);

    // 5. PostNotice (0x0e)
    assert_eq!(
        session.request_guild_action(GuildActionRequest::PostNotice {
            text: "Hi".to_string(),
        }),
        Ok(C2sNewTongHandler::PostNotice {
            text: "Hi".to_string(),
        })
    );
    let out = session.drain_outbound_packets();
    assert_eq!(out.len(), 1);
    assert_eq!(
        encode_c2s_packet(&out[0]),
        vec![0x48, 0x09, 0x00, 0x00, 0x00, 0x0e, 0x02, 0x00, b'H', b'i']
    );
    assert_eq!(session.guild_view(), view_snapshot);
}

#[test]
fn guild_box_move_enforces_open_state_bounds_and_emits_c2s_0x25() {
    let vfs = real_vfs();
    let mut session = GameSession::new(WorldSimulation::new(Arc::clone(&vfs)).expect("world sim"));
    assert!(!session.is_guild_box_open());
    session.open_guild_box_local();
    assert!(session.is_guild_box_open());
    assert_eq!(
        session.guild_box_move_item(
            7001,
            InventoryLocation {
                room: ROOM_GUILD_BOX,
                x: 0,
                y: 0,
            },
            EquipRequirements::Met,
        ),
        Err(StorageError::ItemsNotConfigured)
    );

    session.close_guild_box_local();
    session
        .configure_items(&vfs, &default_profile_rooms(), &[])
        .expect("configure_items must succeed");
    send_player_normal_sync_with_tong(
        &mut session,
        1001,
        "Hero",
        0x1122_3344,
        "Dragon",
        "Member",
        1,
        1,
    );
    let _ = session.drain_outbound_packets();

    let sync_frame = encode_s2c(&ServerPacket::ItemSync(Box::new(S2cItemSync::new(
        7001,
        1,
        2,
        1,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, 0, 0),
    ))));
    assert!(session.feed_network_frame(&sync_frame));

    assert!(!session.is_guild_box_open());
    assert_eq!(
        session.guild_box_move_item(
            7001,
            InventoryLocation {
                room: ROOM_GUILD_BOX,
                x: 0,
                y: 0,
            },
            EquipRequirements::Met,
        ),
        Err(StorageError::NotOpen)
    );
    assert!(!session.request_item_move(
        7001,
        InventoryLocation {
            room: ROOM_GUILD_BOX,
            x: 0,
            y: 0,
        },
        EquipRequirements::Met,
    ));
    assert!(session.drain_outbound_packets().is_empty());

    session.open_guild_box_local();
    assert!(session.is_guild_box_open());
    assert!(session.drain_outbound_packets().is_empty());

    for (item_id, target) in [
        (
            7001,
            InventoryLocation {
                room: ROOM_BAG,
                x: 1,
                y: 0,
            },
        ),
        (
            7001,
            InventoryLocation {
                room: ROOM_GUILD_BOX,
                x: 5,
                y: 0,
            },
        ),
        (
            7001,
            InventoryLocation {
                room: ROOM_GUILD_BOX,
                x: 0,
                y: 12,
            },
        ),
        (
            9999,
            InventoryLocation {
                room: ROOM_GUILD_BOX,
                x: 0,
                y: 0,
            },
        ),
    ] {
        assert_eq!(
            session.guild_box_move_item(item_id, target, EquipRequirements::Met),
            Err(StorageError::InvalidLocation)
        );
    }
    assert!(session.drain_outbound_packets().is_empty());

    assert_eq!(
        session.guild_box_move_item(
            7001,
            InventoryLocation {
                room: ROOM_GUILD_BOX,
                x: 4,
                y: 11,
            },
            EquipRequirements::Met,
        ),
        Ok(())
    );
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::PlayerMoveItem(C2sPlayerMoveItem::new(
            ItemGridCoord::new(ROOM_BAG, 0, 0),
            ItemGridCoord::new(ROOM_GUILD_BOX, 4, 11),
        ))]
    );

    assert_eq!(
        session.guild_box_move_item(
            7001,
            InventoryLocation {
                room: ROOM_GUILD_BOX,
                x: 0,
                y: 0,
            },
            EquipRequirements::Met,
        ),
        Err(StorageError::InvalidMove)
    );
    assert!(session.drain_outbound_packets().is_empty());

    let moved_frame = encode_s2c(&ServerPacket::ItemMoved(S2cItemMoved::new(
        7001,
        ItemGridCoord::new(ROOM_GUILD_BOX, 4, 11),
    )));
    assert!(session.feed_network_frame(&moved_frame));

    assert_eq!(
        session.guild_box_move_item(
            7001,
            InventoryLocation {
                room: ROOM_BAG,
                x: 1,
                y: 0,
            },
            EquipRequirements::Met,
        ),
        Ok(())
    );
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::PlayerMoveItem(C2sPlayerMoveItem::new(
            ItemGridCoord::new(ROOM_GUILD_BOX, 4, 11),
            ItemGridCoord::new(ROOM_BAG, 1, 0),
        ))]
    );

    session.close_guild_box_local();
    assert!(!session.is_guild_box_open());
    assert!(session.drain_outbound_packets().is_empty());
    assert_eq!(
        session.guild_box_move_item(
            7001,
            InventoryLocation {
                room: ROOM_GUILD_BOX,
                x: 0,
                y: 0,
            },
            EquipRequirements::Met,
        ),
        Err(StorageError::NotOpen)
    );
}

#[test]
fn guild_box_resets_closed_on_role_switch_and_player_normal_sync() {
    let mut session = new_session();
    send_player_normal_sync_with_tong(
        &mut session,
        1001,
        "Hero",
        0x1122_3344,
        "Dragon",
        "Member",
        1,
        1,
    );
    session.open_guild_box_local();
    assert!(session.is_guild_box_open());

    send_player_normal_sync_with_tong(
        &mut session,
        1001,
        "Hero",
        0x1122_3344,
        "Dragon",
        "Member",
        1,
        1,
    );
    assert!(!session.is_guild_box_open());

    session.open_guild_box_local();
    assert!(session.is_guild_box_open());
    send_player_normal_sync_with_tong(&mut session, 2002, "Alt", 0, "", "", 0, 0);
    assert!(!session.is_guild_box_open());
}

use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNewTongHandler, ProtocolDispatcher, S2cNewTongHandler, S2cTongBaseInfo, S2cTongEventEntry,
    S2cTongMemberEntry, ServerPacket,
};
use jx2_social::{
    filter_and_sort_members, validate_guild_action_packets, GuildActionError, GuildActionRequest,
    GuildEventEntry, GuildMemberSortKey, GuildMemberView, GuildNoticeKind, GuildPanelView,
    GUILD_REFRESH_COOLDOWN_MS, MAX_RECENT_GUILD_EVENTS,
};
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

fn encode_c2s(pkt: &jx2_protocol::ClientPacket) -> Vec<u8> {
    let mut dispatcher = ProtocolDispatcher::new();
    dispatcher
        .encode_c2s(pkt)
        .expect("C2S packet must encode cleanly")
        .to_vec()
}

fn bind_player(session: &mut GameSession, player_id: u32, name: &str, tong_id: u32, tong: &str) {
    let frame = encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(
        S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 60,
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
            tong_name: tong.to_string(),
            tong_title: if tong.is_empty() {
                String::new()
            } else {
                "Member".to_string()
            },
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
            tong_name_id: tong_id,
        },
    )));
    assert!(session.feed_network_frame(&frame));
}

fn feed_new_tong(session: &mut GameSession, pkt: S2cNewTongHandler) {
    let frame = encode_s2c(&ServerPacket::NewTongHandler(pkt));
    assert!(session.feed_network_frame(&frame));
}

fn member_entry(
    name: &str,
    title: &str,
    online: bool,
    level: u8,
    weekly_liveness: u32,
    contribution: u32,
) -> S2cTongMemberEntry {
    S2cTongMemberEntry {
        name: name.to_string(),
        title: title.to_string(),
        sex_or_route: 2,
        online,
        level,
        join_time: 1_700_000_000,
        weekly_liveness,
        contribution,
        salary_or_score: 10,
        reserved: [0; 8],
        last_logout_or_id: 42,
    }
}

#[test]
fn base_info_hydrates_level_population_cash_and_personal_liveness() {
    let mut session = new_session();
    bind_player(&mut session, 1001, "HeroOne", 0x1234, "ThienDia");

    feed_new_tong(
        &mut session,
        S2cNewTongHandler::BaseInfo(Box::new(S2cTongBaseInfo {
            tong_name: "ThienDia".to_string(),
            duty_title: "BangChu".to_string(),
            tong_flag: 7,
            tong_figure: 0x00aa_bbcc,
            raw_metrics: [1, 0x0f, 88, 2, 0x03, 9, 450_000, 1_350],
        })),
    );

    match session.guild_view() {
        GuildPanelView::MemberSummary {
            tong_name,
            tong_title,
            tong_figure,
            tong_flag,
            level,
            population,
            cash,
            personal_liveness,
            ..
        } => {
            assert_eq!(tong_name, "ThienDia");
            assert_eq!(tong_title, "BangChu");
            assert_eq!(tong_figure, 0x00aa_bbcc);
            assert_eq!(tong_flag, 7);
            assert_eq!(level, Some(9));
            assert_eq!(population, Some(88));
            assert_eq!(cash, Some(450_000));
            assert_eq!(personal_liveness, Some(1_350));
        }
        other => panic!("expected MemberSummary, got {other:?}"),
    }
}

#[test]
fn relay_list_ready_auto_emits_fetch_relay_list_for_roster_and_boards() {
    let mut session = new_session();

    // Unbound and non-guild players do not emit FetchRelayList.
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::RelayListReady {
            list_kind: 5,
            list_id: 0x1234,
        },
    );
    assert!(session.drain_outbound_packets().is_empty());

    bind_player(&mut session, 1001, "Solo", 0, "");
    let _ = session.drain_outbound_packets();
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::RelayListReady {
            list_kind: 5,
            list_id: 0xdead_beef,
        },
    );
    assert!(session.drain_outbound_packets().is_empty());

    // Guild member emits 11-byte C2S 0x48 sub 0x06 for list_kind 1..=6 | 8..=11.
    bind_player(&mut session, 1001, "MemberA", 0x5555, "Alpha");
    let _ = session.drain_outbound_packets();

    feed_new_tong(
        &mut session,
        S2cNewTongHandler::RelayListReady {
            list_kind: 5,
            list_id: 0x1234,
        },
    );
    let out = session.drain_outbound_packets();
    assert_eq!(out.len(), 1);
    let wire = encode_c2s(&out[0]);
    assert_eq!(wire.len(), 11);
    assert_eq!(
        wire,
        vec![0x48, 0x0a, 0x00, 0x00, 0x00, 0x06, 0x05, 0x34, 0x12, 0x00, 0x00]
    );

    for kind in [1u8, 6, 8, 9, 10, 11] {
        feed_new_tong(
            &mut session,
            S2cNewTongHandler::RelayListReady {
                list_kind: kind,
                list_id: 0x00ab_cdef,
            },
        );
        let packets = session.drain_outbound_packets();
        assert_eq!(packets.len(), 1);
        assert_eq!(
            packets[0],
            jx2_protocol::ClientPacket::NewTongHandler(C2sNewTongHandler::FetchRelayList {
                list_kind: kind,
                list_id: 0x00ab_cdef,
            })
        );
    }

    for ignored_kind in [0u8, 7, 12] {
        feed_new_tong(
            &mut session,
            S2cNewTongHandler::RelayListReady {
                list_kind: ignored_kind,
                list_id: 0x99,
            },
        );
    }
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn roster_liveness_boards_and_bulk_events_project_complete_member_summary() {
    let mut session = new_session();
    bind_player(&mut session, 1001, "HeroOne", 0x2222, "HoaSon");

    // Out-of-range rank_kind is ignored.
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::MemberList {
            rank_kind: 7,
            header_meta: [0; 9],
            members: vec![member_entry("Ghost", "None", true, 1, 0, 0)],
        },
    );

    feed_new_tong(
        &mut session,
        S2cNewTongHandler::MemberList {
            rank_kind: 5,
            header_meta: [0; 9],
            members: vec![
                member_entry("HeroOne", "DeTu", true, 75, 100, 500),
                member_entry("OfflineBob", "DeTu", false, 40, 20, 120),
            ],
        },
    );
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::MemberList {
            rank_kind: 1,
            header_meta: [0; 9],
            members: vec![member_entry("MasterZ", "BangChu", true, 99, 800, 9_000)],
        },
    );

    // Non-local liveness updates member row without overwriting local personal_liveness.
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::MemberLiveness {
            member_name: "MasterZ".to_string(),
            liveness: 950,
        },
    );
    // Local player liveness updates both member row and personal_liveness.
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::MemberLiveness {
            member_name: "HeroOne".to_string(),
            liveness: 777,
        },
    );

    feed_new_tong(
        &mut session,
        S2cNewTongHandler::RuleText {
            metadata: [0; 5],
            text: "No PK in town".to_string(),
        },
    );
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::PostNoticeText {
            header: [0; 7],
            has_post: true,
            post_meta: [0; 4],
            text: "Siege at 20:00".to_string(),
        },
    );

    let bulk_events: Vec<S2cTongEventEntry> = (0..MAX_RECENT_GUILD_EVENTS as u32)
        .map(|i| S2cTongEventEntry {
            timestamp_or_id: 500 + i,
            message: format!("BulkEvent-{i}"),
        })
        .collect();
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::AllEvents {
            entries: bulk_events,
        },
    );

    match session.guild_view() {
        GuildPanelView::MemberSummary {
            personal_liveness,
            rule_text,
            notice_text,
            members,
            online_member_count,
            recent_events,
            ..
        } => {
            assert_eq!(personal_liveness, Some(777));
            assert_eq!(rule_text, "No PK in town");
            assert_eq!(notice_text, "Siege at 20:00");
            assert_eq!(online_member_count, 2);
            // Flattened in rank order 1..=6.
            assert_eq!(members.len(), 3);
            assert_eq!(members[0].rank_kind, 1);
            assert_eq!(members[0].name, "MasterZ");
            assert_eq!(members[0].weekly_liveness, 950);
            assert_eq!(members[1].rank_kind, 5);
            assert_eq!(members[1].name, "HeroOne");
            assert_eq!(members[1].weekly_liveness, 777);
            assert_eq!(members[2].name, "OfflineBob");
            assert_eq!(recent_events.len(), MAX_RECENT_GUILD_EVENTS);
            assert_eq!(
                recent_events[0],
                GuildEventEntry {
                    timestamp_or_id: 500,
                    message: "BulkEvent-0".to_string(),
                }
            );
            assert_eq!(
                recent_events[19],
                GuildEventEntry {
                    timestamp_or_id: 519,
                    message: "BulkEvent-19".to_string(),
                }
            );
        }
        other => panic!("expected MemberSummary, got {other:?}"),
    }

    // Empty post notice clears notice_text.
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::PostNoticeText {
            header: [0; 7],
            has_post: false,
            post_meta: [0; 4],
            text: "Ignored".to_string(),
        },
    );
    if let GuildPanelView::MemberSummary { notice_text, .. } = session.guild_view() {
        assert!(notice_text.is_empty());
    } else {
        panic!("expected MemberSummary");
    }
}

#[test]
fn filter_and_sort_members_handles_online_filter_and_all_sort_keys() {
    let members = vec![
        GuildMemberView {
            rank_kind: 5,
            name: "Charlie".to_string(),
            title: "Zeta".to_string(),
            sex_or_route: 1,
            online: true,
            level: 50,
            weekly_liveness: 10,
            contribution: 200,
        },
        GuildMemberView {
            rank_kind: 5,
            name: "Alice".to_string(),
            title: "Alpha".to_string(),
            sex_or_route: 2,
            online: true,
            level: 50,
            weekly_liveness: 20,
            contribution: 500,
        },
        GuildMemberView {
            rank_kind: 1,
            name: "Bob".to_string(),
            title: "Beta".to_string(),
            sex_or_route: 1,
            online: false,
            level: 90,
            weekly_liveness: 30,
            contribution: 900,
        },
    ];

    let online_by_level_desc =
        filter_and_sort_members(&members, true, GuildMemberSortKey::Level, false);
    assert_eq!(
        online_by_level_desc
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Alice", "Charlie"]
    );

    let all_by_name_desc =
        filter_and_sort_members(&members, false, GuildMemberSortKey::Name, false);
    assert_eq!(
        all_by_name_desc
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Charlie", "Bob", "Alice"]
    );

    let all_by_title_asc =
        filter_and_sort_members(&members, false, GuildMemberSortKey::Title, true);
    assert_eq!(
        all_by_title_asc
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Alice", "Bob", "Charlie"]
    );

    let all_by_contrib_desc =
        filter_and_sort_members(&members, false, GuildMemberSortKey::Contribution, false);
    assert_eq!(
        all_by_contrib_desc
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Bob", "Alice", "Charlie"]
    );
}

#[test]
fn initial_sync_cooldown_and_leave_ack_reset_behave_per_contract() {
    // Query validators enforce in_guild and 1..=6 while RefreshBaseInfo allows !in_guild.
    assert_eq!(
        validate_guild_action_packets(false, GuildActionRequest::RefreshBaseInfo),
        Ok(vec![C2sNewTongHandler::RefreshBaseInfo])
    );
    for req in [
        GuildActionRequest::QueryRosterAllRanks,
        GuildActionRequest::QueryMemberPage {
            rank_kind: 1,
            start_index: 0,
            count: 30,
        },
        GuildActionRequest::QueryRule,
        GuildActionRequest::QueryNotice,
        GuildActionRequest::QueryAllEvents,
    ] {
        assert_eq!(
            validate_guild_action_packets(false, req),
            Err(GuildActionError::NotInGuild)
        );
    }
    assert_eq!(
        validate_guild_action_packets(
            true,
            GuildActionRequest::QueryMemberPage {
                rank_kind: 7,
                start_index: 0,
                count: 30,
            }
        ),
        Err(GuildActionError::Unsupported("InvalidRankKind"))
    );

    let mut session = new_session();
    assert!(session.request_initial_guild_sync().is_empty());

    bind_player(&mut session, 1001, "Solo", 0, "");
    assert!(session.request_initial_guild_sync().is_empty());

    bind_player(&mut session, 1001, "HeroOne", 0x3333, "MinhGiao");
    let _ = session.drain_outbound_packets();

    // Initial sync emits 10 packets without consuming BtnRefresh cooldown.
    let initial = session.request_initial_guild_sync();
    assert_eq!(initial.len(), 10);
    assert_eq!(initial[0], C2sNewTongHandler::RefreshBaseInfo);
    for r in 1..=6 {
        assert_eq!(
            initial[r as usize],
            C2sNewTongHandler::QueryMemberList {
                rank_kind: r,
                start_index: 0,
                count: 30,
            }
        );
    }
    assert_eq!(initial[7], C2sNewTongHandler::QueryRule);
    assert_eq!(initial[8], C2sNewTongHandler::QueryNotice);
    assert_eq!(initial[9], C2sNewTongHandler::QueryAllEvents);
    assert_eq!(session.drain_outbound_packets().len(), 10);

    // Even at now_ms = 0 immediately after initial sync, first manual refresh succeeds.
    let refresh_pkts = session
        .request_guild_action_at(GuildActionRequest::QueryRosterAllRanks, 0)
        .expect("first manual refresh at now_ms = 0 must succeed");
    assert_eq!(refresh_pkts.len(), 6);
    assert_eq!(session.drain_outbound_packets().len(), 6);

    // Repeat within 60_000 ms is blocked with RefreshCooldown.
    assert_eq!(
        session.request_guild_action_at(GuildActionRequest::QueryRosterAllRanks, 10),
        Err(GuildActionError::RefreshCooldown {
            retry_after_ms: GUILD_REFRESH_COOLDOWN_MS - 10,
        })
    );
    assert!(session.drain_outbound_packets().is_empty());

    // After 60_000 ms, refresh succeeds again.
    assert_eq!(
        session
            .request_guild_action_at(
                GuildActionRequest::QueryRosterAllRanks,
                GUILD_REFRESH_COOLDOWN_MS
            )
            .expect("refresh at 60s boundary succeeds")
            .len(),
        6
    );
    let _ = session.drain_outbound_packets();

    // Populate roster/boards/liveness, then LeaveAck must wipe everything including cooldown.
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::BaseInfo(Box::new(S2cTongBaseInfo {
            tong_name: "MinhGiao".to_string(),
            duty_title: "Member".to_string(),
            tong_flag: 1,
            tong_figure: 2,
            raw_metrics: [1, 2, 30, 4, 5, 6, 700, 800],
        })),
    );
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::MemberList {
            rank_kind: 5,
            header_meta: [0; 9],
            members: vec![member_entry("HeroOne", "Member", true, 60, 100, 200)],
        },
    );
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::RuleText {
            metadata: [0; 5],
            text: "Old rule".to_string(),
        },
    );
    feed_new_tong(
        &mut session,
        S2cNewTongHandler::PostNoticeText {
            header: [0; 7],
            has_post: true,
            post_meta: [0; 4],
            text: "Old notice".to_string(),
        },
    );
    feed_new_tong(&mut session, S2cNewTongHandler::LeaveAck);

    match session.guild_view() {
        GuildPanelView::NotInGuild { last_notice } => {
            assert_eq!(
                last_notice.expect("leave notice").kind,
                GuildNoticeKind::MembershipCleared
            );
        }
        other => panic!("expected NotInGuild after LeaveAck, got {other:?}"),
    }

    // Rejoining starts fresh with cleared roster/boards/liveness and cleared cooldown.
    bind_player(&mut session, 1001, "HeroOne", 0x4444, "NewTong");
    match session.guild_view() {
        GuildPanelView::MemberSummary {
            personal_liveness,
            rule_text,
            notice_text,
            members,
            online_member_count,
            recent_events,
            ..
        } => {
            assert_eq!(personal_liveness, None);
            assert!(rule_text.is_empty());
            assert!(notice_text.is_empty());
            assert!(members.is_empty());
            assert_eq!(online_member_count, 0);
            assert!(recent_events.is_empty());
        }
        other => panic!("expected clean MemberSummary after rejoin, got {other:?}"),
    }
    assert_eq!(
        session
            .request_guild_action_at(GuildActionRequest::QueryRosterAllRanks, 10)
            .expect("cooldown cleared on LeaveAck")
            .len(),
        6
    );
}

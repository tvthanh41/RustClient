use std::path::Path;
use std::sync::Arc;

use std::time::{Duration, Instant};

use jx2_app::GameSession;
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNotify, C2sNotifyEnvelope, C2sRandomTaskCallBack, ClientPacket, ProtocolDispatcher,
    S2cSyncTaskValue, S2cSyncWorld, S2cTaskProgressPacked, S2cTaskProgressText, ServerPacket,
};
use jx2_quest::{
    ClientTriggerTable, MainEventDef, QuestActionPoint, QuestEntryView, QuestFamily, QuestStatus,
    QuestStepProgress, QuestTargetProgress,
};
use jx2_render::{IsometricCamera, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcQuestMarker, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-15-15-02: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-15-15-02: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-15-15-02: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn feed_s2c(session: &mut GameSession, pkt: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let frame = dispatcher
        .encode_s2c(pkt)
        .expect("S2C packet must encode cleanly");
    assert!(
        session.feed_network_frame(&frame),
        "S2C packet {:?} must apply cleanly",
        pkt.opcode()
    );
}

fn sync_world(session: &mut GameSession) {
    feed_s2c(
        session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
}

fn sync_local_player(session: &mut GameSession, player_id: u32) {
    feed_s2c(
        session,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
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
            name: "Hero".to_string(),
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
}

fn bind_local_player(session: &mut GameSession, player_id: u32) {
    sync_world(session);
    sync_local_player(session, player_id);
}

#[test]
fn raw_frames_drive_empty_active_in_progress_completed() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);

    assert!(session.quest_log_view().entries.is_empty());

    assert!(session.feed_network_frame(&[0x33, 0x18, 2, 0, 1, 0, 5, 0, 0, 0]));
    assert_eq!(
        session.quest_log_view().entries,
        vec![QuestEntryView {
            family: QuestFamily::GTask,
            quest_id: 2053,
            task_value_id: None,
            title: "TASK 2-5".to_string(),
            description: String::new(),
            hint: String::new(),
            prize_text: String::new(),
            action_point: None,
            can_cancel: false,
            live_progress: Vec::new(),
            status: QuestStatus::Active,
            step: None,
        }]
    );

    session.quest_catalog_mut().insert_main_event(
        7,
        MainEventDef {
            title: "MAIN 7".to_string(),
            finish_step: 3,
        },
    );
    assert!(session.feed_network_frame(&[0x50, 7, 0, 0, 0, 1, 0, 0, 0]));
    assert_eq!(
        session.quest_log_view().entries,
        vec![
            QuestEntryView {
                family: QuestFamily::GTask,
                quest_id: 2053,
                task_value_id: None,
                title: "TASK 2-5".to_string(),
                description: String::new(),
                hint: String::new(),
                prize_text: String::new(),
                action_point: None,
                can_cancel: false,
                live_progress: Vec::new(),
                status: QuestStatus::Active,
                step: None,
            },
            QuestEntryView {
                family: QuestFamily::MainEvent,
                quest_id: 7,
                task_value_id: Some(7),
                title: "MAIN 7".to_string(),
                description: String::new(),
                hint: String::new(),
                prize_text: String::new(),
                action_point: None,
                can_cancel: false,
                live_progress: Vec::new(),
                status: QuestStatus::InProgress,
                step: Some(QuestStepProgress {
                    current: 1,
                    finish: 3,
                }),
            },
        ]
    );

    assert!(session.feed_network_frame(&[0x50, 7, 0, 0, 0, 3, 0, 0, 0]));
    assert_eq!(
        session.quest_log_view().entries[1],
        QuestEntryView {
            family: QuestFamily::MainEvent,
            quest_id: 7,
            task_value_id: Some(7),
            title: "MAIN 7".to_string(),
            description: String::new(),
            hint: String::new(),
            prize_text: String::new(),
            action_point: None,
            can_cancel: false,
            live_progress: Vec::new(),
            status: QuestStatus::Completed,
            step: Some(QuestStepProgress {
                current: 3,
                finish: 3,
            }),
        }
    );

    assert!(session.feed_network_frame(&[0x33, 0x18, 2, 0, 0, 0, 5, 0, 0, 0]));
    assert_eq!(
        session.quest_log_view().entries,
        vec![QuestEntryView {
            family: QuestFamily::MainEvent,
            quest_id: 7,
            task_value_id: Some(7),
            title: "MAIN 7".to_string(),
            description: String::new(),
            hint: String::new(),
            prize_text: String::new(),
            action_point: None,
            can_cancel: false,
            live_progress: Vec::new(),
            status: QuestStatus::Completed,
            step: Some(QuestStepProgress {
                current: 3,
                finish: 3,
            }),
        }]
    );

    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn local_player_change_clears_quest_state() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);

    bind_local_player(&mut session, 1001);
    assert!(session.feed_network_frame(&[0x33, 0x18, 2, 0, 1, 0, 5, 0, 0, 0]));
    assert_eq!(session.quest_log_view().entries.len(), 1);

    bind_local_player(&mut session, 1002);
    assert!(session.quest_log_view().entries.is_empty());
}

fn real_quest_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in [
        "update_c.pak",
        "update.pak",
        "settings.pak",
        "settings_c.pak",
        "ui.pak",
    ]
    .into_iter()
    .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
    }
    Arc::new(vfs)
}

fn spawn_named_npc(session: &mut GameSession, id: u32, name: &str, mps: (i32, i32), kind: u8) {
    feed_s2c(
        session,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id,
            position: PackedNpcPosition {
                mps_x: mps.0 as u32,
                mps_y: mps.1 as u32,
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
            aux_flags_57_5d: [0; 7],
            linked_npc_ids: [0; 5],
            master_id: 0,
            tong_banner_raw: 0,
            tong_name_id: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_figure: 0,
            tong_flag: 0,
            mount_aura_byte_c3: 0,
            mount_aura_flag_c4: 0,
            mount_aura_word_c5: 0,
            aux_c7: 0,
            secondary_name: String::new(),
            stall_name: String::new(),
            title: String::new(),
            name: name.to_string(),
        })),
    );
}

#[test]
fn vfs_catalog_and_0x51_0x98_live_progress_updates() {
    let vfs = real_quest_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
    let mut session = GameSession::new(sim);
    session
        .attach_quest_catalog_from_vfs(&vfs)
        .expect("attach_quest_catalog_from_vfs");

    // Activate GTask 2 ("Thu thập nguyên liệu chế dược", Finish_Condition 30003: "Thanh Lang Vương Nha")
    // and GTask 5 ("Thu thập nguyên liệu độc dược", Finish_Condition 30005: "Đề Huyết Nha Huyết").
    assert!(session.feed_network_frame(&[0x33, 0x18, 0, 0, 1, 0, 2, 0, 0, 0]));
    assert!(session.feed_network_frame(&[0x33, 0x18, 0, 0, 1, 0, 5, 0, 0, 0]));
    let initial = session.quest_log_view();
    assert_eq!(initial.entries.len(), 2);
    assert!(initial.entries[0].can_cancel);
    assert!(!initial.entries[0].title.is_empty());
    assert!(!initial.entries[0].description.is_empty());
    assert!(!initial.entries[0].hint.is_empty());
    assert_eq!(initial.entries[0].status, QuestStatus::Active);
    assert_eq!(initial.entries[1].status, QuestStatus::Active);

    let gtask2_target = {
        let catalog = session.quest_catalog_mut();
        catalog
            .gtask_main(2)
            .and_then(|m| m.finish_conditions.first().copied())
            .and_then(|cid| catalog.gtask_condition(cid))
            .map(|c| c.values[4].clone())
            .expect("GTask 2 catalog condition target must exist in real PAK")
    };
    assert!(
        !gtask2_target.is_empty(),
        "GTask 2 finish condition item target must be non-empty"
    );

    // Non-0x21 S2C 0x51 must be ignored by QuestStore.
    feed_s2c(
        &mut session,
        &ServerPacket::TaskProgressText(S2cTaskProgressText::new(
            0x0001,
            format!("{gtask2_target} 1/5"),
        )),
    );
    assert!(session.quest_log_view().entries[0].live_progress.is_empty());

    // Unmatched msg_id == 0x21 progress must NOT contaminate any active GTask.
    feed_s2c(
        &mut session,
        &ServerPacket::TaskProgressText(S2cTaskProgressText::new(0x0021, "Grey Wolf 2/5")),
    );
    let after_unmatched = session.quest_log_view();
    assert!(after_unmatched.entries[0].live_progress.is_empty());
    assert_eq!(after_unmatched.entries[0].status, QuestStatus::Active);
    assert!(after_unmatched.entries[1].live_progress.is_empty());
    assert_eq!(after_unmatched.entries[1].status, QuestStatus::Active);

    // Catalog-matched msg_id == 0x21 S2C 0x51 updates ONLY GTask 2 and leaves GTask 5 Active.
    feed_s2c(
        &mut session,
        &ServerPacket::TaskProgressText(S2cTaskProgressText::new(
            0x0021,
            format!("{gtask2_target} 2/5"),
        )),
    );
    let after_51 = session.quest_log_view();
    assert_eq!(after_51.entries[0].quest_id, 2);
    assert_eq!(after_51.entries[0].status, QuestStatus::InProgress);
    assert_eq!(
        after_51.entries[0].live_progress,
        vec![QuestTargetProgress {
            label: gtask2_target.clone(),
            current: 2,
            target: 5,
            completed: false,
        }]
    );
    assert_eq!(after_51.entries[1].quest_id, 5);
    assert_eq!(after_51.entries[1].status, QuestStatus::Active);
    assert!(after_51.entries[1].live_progress.is_empty());

    // msg_id == 0x21 S2C 0x98 clamps cur_val to max_val and transitions ONLY GTask 2 to Completed.
    feed_s2c(
        &mut session,
        &ServerPacket::TaskProgressPacked(S2cTaskProgressPacked::new(
            0x0021,
            7,
            5,
            gtask2_target.clone(),
        )),
    );
    let after_98 = session.quest_log_view();
    assert_eq!(after_98.entries[0].status, QuestStatus::Completed);
    assert_eq!(
        after_98.entries[0].live_progress,
        vec![QuestTargetProgress {
            label: gtask2_target,
            current: 5,
            target: 5,
            completed: true,
        }]
    );
    assert_eq!(after_98.entries[1].status, QuestStatus::Active);
    assert!(after_98.entries[1].live_progress.is_empty());

    // Deactivating GTask 2 (state_flag = 0) prunes its progress and must NOT leak onto GTask 5.
    assert!(session.feed_network_frame(&[0x33, 0x18, 0, 0, 0, 0, 2, 0, 0, 0]));
    let after_deactivate = session.quest_log_view();
    assert_eq!(after_deactivate.entries.len(), 1);
    assert_eq!(after_deactivate.entries[0].quest_id, 5);
    assert_eq!(after_deactivate.entries[0].status, QuestStatus::Active);
    assert!(after_deactivate.entries[0].live_progress.is_empty());

    // Re-accepting GTask 2 must start fresh with no stale 5/5 progress.
    assert!(session.feed_network_frame(&[0x33, 0x18, 0, 0, 1, 0, 2, 0, 0, 0]));
    let after_reaccept = session.quest_log_view();
    let gtask2 = after_reaccept
        .entries
        .iter()
        .find(|e| e.quest_id == 2)
        .expect("re-accepted GTask 2");
    assert_eq!(gtask2.status, QuestStatus::Active);
    assert!(gtask2.live_progress.is_empty());
}

#[test]
fn request_cancel_quest_and_random_task_callback_wire_contracts() {
    let vfs = real_quest_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
    let mut session = GameSession::new(sim);
    session
        .attach_quest_catalog_from_vfs(&vfs)
        .expect("attach_quest_catalog_from_vfs");

    // Task 1 has Cancel_Task = -1 -> rejected with 0 outbound packets.
    assert!(session.feed_network_frame(&[0x33, 0x18, 0, 0, 1, 0, 1, 0, 0, 0]));
    assert!(session.request_cancel_quest(1).is_err());
    assert!(session.drain_outbound_packets().is_empty());

    // Task 2 has Cancel_Task = 1 -> emits 6-byte C2S 0x26 sub 0x33 (NOT C2S 0x4a).
    assert!(session.feed_network_frame(&[0x33, 0x18, 0, 0, 1, 0, 2, 0, 0, 0]));
    let notify = session
        .request_cancel_quest(2)
        .expect("cancel cancellable quest 2");
    assert_eq!(notify, C2sNotify::cancel_gtask(2));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::cancel_gtask(2)
        ))]
    );

    // RandomTaskCallBack emits 9-byte C2S 0x4a separately.
    let cb = session.request_random_task_callback(42, 7);
    assert_eq!(cb, C2sRandomTaskCallBack::new(42, 7));
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::RandomTaskCallBack(
            C2sRandomTaskCallBack::new(42, 7)
        )]
    );
}

#[test]
fn same_map_action_point_starts_move_and_cross_map_defers() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new");
    let mut session = GameSession::new(sim);
    bind_local_player(&mut session, 1001);
    spawn_named_npc(&mut session, 2001, "Yue Buqun", (1000, 1950), 6);
    let _ = session.drain_outbound_packets();

    let same_map = QuestActionPoint {
        npc_name: "Yue Buqun".to_string(),
        action: "talk".to_string(),
        display_text: "Yue Buqun".to_string(),
    };
    let immediate = session
        .navigate_to_quest_action_point(&same_map)
        .expect("same-map action point should start approach");
    assert!(!immediate);
    assert_eq!(session.pending_talk_npc_id(), Some(2001));
    assert!(
        !session.drain_outbound_packets().is_empty(),
        "must emit outbound move command toward same-map NPC"
    );

    let cross_map = QuestActionPoint {
        npc_name: "Unknown Cross Map Npc".to_string(),
        action: "talk".to_string(),
        display_text: "Unknown Cross Map Npc".to_string(),
    };
    assert!(session.navigate_to_quest_action_point(&cross_map).is_err());
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn vietnamese_unicode_action_point_matches_case_insensitively() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new");
    let mut session = GameSession::new(sim);
    bind_local_player(&mut session, 1001);
    spawn_named_npc(&mut session, 2002, "Đường Ánh Ưng", (1000, 1950), 6);
    let _ = session.drain_outbound_packets();

    let vietnamese_point = QuestActionPoint {
        npc_name: "đường ánh ưng".to_string(),
        action: "talk".to_string(),
        display_text: "Đường Ánh Ưng".to_string(),
    };
    let immediate_vn = session
        .navigate_to_quest_action_point(&vietnamese_point)
        .expect("Vietnamese Unicode case-insensitive match must succeed");
    assert!(!immediate_vn);
    assert_eq!(session.pending_talk_npc_id(), Some(2002));
    assert!(!session.drain_outbound_packets().is_empty());
}

#[test]
fn client_trigger_overhead_markers_drive_accept_turn_in_and_completion_end_to_end() {
    let vfs = real_quest_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
    let mut session = GameSession::new(sim);
    session
        .attach_quest_catalog_from_vfs(&vfs)
        .expect("attach_quest_catalog_from_vfs must load client_trigger.txt");
    assert!(!session.client_triggers().is_empty());

    bind_local_player(&mut session, 1001);
    spawn_named_npc(&mut session, 2001, "Dã Tẩu", (64, 64), 6);
    spawn_named_npc(&mut session, 2002, "dã tẩu", (96, 64), 6);
    spawn_named_npc(&mut session, 2003, "Dã Tẩu", (128, 64), 4);
    spawn_named_npc(&mut session, 2004, "Dã Tẩu", (160, 64), 5);

    let cam = IsometricCamera::with_focus(0, 0, 1280, 720);
    let mut now = Instant::now();
    let dt = Duration::from_millis(16);

    // Initially TaskID 1 == 0 -> no marker.
    let frame0 = session.update_simulated(dt, now, &cam);
    assert!(frame0.overlays.iter().all(|ov| ov.quest_marker.is_none()));

    // S2C 0x50 TaskID 1 = 100 -> Accept (!) SFX 906 on both Dialoger casing variants only.
    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 1,
            value: 100,
        }),
    );
    now += dt;
    let frame1 = session.update_simulated(dt, now, &cam);
    for id in [2001, 2002] {
        let ov = frame1
            .overlays
            .iter()
            .find(|o| o.entity_id == id)
            .expect("dialoger overlay");
        let qm = ov.quest_marker.expect("Accept marker");
        assert_eq!(qm.marker, NpcQuestMarker::Accept);
        assert_eq!(qm.sfx_id, 906);
        assert_eq!(qm.sfx_path, r"\Image\effect\sfx\其他\接任务状态.3e");
    }
    for excluded in [1001, 2003, 2004] {
        let ov = frame1
            .overlays
            .iter()
            .find(|o| o.entity_id == excluded)
            .expect("excluded entity overlay");
        assert_eq!(ov.quest_marker, None);
    }

    // S2C 0x50 TaskID 1 = 6 -> TurnIn (?) SFX 907.
    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 1,
            value: 6,
        }),
    );
    now += dt;
    let frame2 = session.update_simulated(dt, now, &cam);
    let qm2 = frame2
        .overlays
        .iter()
        .find(|o| o.entity_id == 2001)
        .unwrap()
        .quest_marker
        .expect("TurnIn marker");
    assert_eq!(qm2.marker, NpcQuestMarker::TurnIn);
    assert_eq!(qm2.sfx_id, 907);
    assert_eq!(qm2.sfx_path, r"\Image\effect\sfx\其他\完成任务状态.3e");

    // Synthetic overlapping rules: TurnIn overrides Accept, and is_gtask_finished (nSave[3008] bit 0)
    // clears the marker immediately on S2C 0x50.
    let triggers = ClientTriggerTable::parse_bytes(
        b"NpcName\tLevel\tReputation\tExp\tMoney\tTaskID1\tTaskValue1\tTaskID2\tTaskValue2\tTaskID3\tTaskValue3\tEventType\tDesc\r\n\
          D\xc3\xa3 T\xe1\xba\xa9u\t1\t0\t0\t0\t3008\t0\t-1\t-1\t-1\t-1\t0\taccept\r\n\
          D\xc3\xa3 T\xe1\xba\xa9u\t1\t0\t0\t0\t3008\t0\t20\t2\t-1\t-1\t1\tturnin\r\n",
    );
    session.attach_client_triggers(triggers);
    assert_eq!(
        session
            .sim
            .world
            .get(session.sim.world.get_by_dw_id(2001).unwrap())
            .unwrap()
            .quest_marker,
        Some(NpcQuestMarker::Accept)
    );

    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 20,
            value: 2,
        }),
    );
    assert_eq!(
        session
            .sim
            .world
            .get(session.sim.world.get_by_dw_id(2001).unwrap())
            .unwrap()
            .quest_marker,
        Some(NpcQuestMarker::TurnIn)
    );

    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 3008,
            value: 1,
        }),
    );
    assert!(session.quest_store().is_gtask_finished(1));
    now += dt;
    let frame3 = session.update_simulated(dt, now, &cam);
    assert_eq!(
        frame3
            .overlays
            .iter()
            .find(|o| o.entity_id == 2001)
            .unwrap()
            .quest_marker,
        None,
        "completing quest (is_gtask_finished == true) must clear marker immediately"
    );
}

#[test]
fn sync_npc_quest_markers_requires_bound_local_player() {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new");
    let mut session = GameSession::new(sim);
    let triggers = ClientTriggerTable::parse_bytes(
        b"NpcName\tLevel\tReputation\tExp\tMoney\tTaskID1\tTaskValue1\tTaskID2\tTaskValue2\tTaskID3\tTaskValue3\tEventType\tDesc\r\n\
          D\xc3\xa3 T\xe1\xba\xa9u\t0\t0\t0\t0\t-1\t-1\t-1\t-1\t-1\t-1\t0\taccept\r\n",
    );
    session.attach_client_triggers(triggers);
    sync_world(&mut session);
    spawn_named_npc(&mut session, 2001, "Dã Tẩu", (64, 64), 6);
    assert!(session.sim.world.local_player.is_none());
    assert_eq!(
        session
            .sim
            .world
            .get(session.sim.world.get_by_dw_id(2001).unwrap())
            .unwrap()
            .quest_marker,
        None,
        "must not project markers against PlayerTriggerContext::default() before local_player binds"
    );

    sync_local_player(&mut session, 1001);
    assert_eq!(
        session
            .sim
            .world
            .get(session.sim.world.get_by_dw_id(2001).unwrap())
            .unwrap()
            .quest_marker,
        Some(NpcQuestMarker::Accept)
    );

    // Clearing markers if local_player is detached while NPC remains in world.
    session.sim.world.local_player = None;
    session.sync_npc_quest_markers();
    assert_eq!(
        session
            .sim
            .world
            .get(session.sim.world.get_by_dw_id(2001).unwrap())
            .unwrap()
            .quest_marker,
        None
    );
}

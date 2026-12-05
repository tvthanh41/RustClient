use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_quest::{MainEventDef, QuestEntryView, QuestFamily, QuestStatus, QuestStepProgress};
use jx2_render::RegionCoord;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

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

fn bind_local_player(session: &mut GameSession, player_id: u32) {
    feed_s2c(
        session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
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

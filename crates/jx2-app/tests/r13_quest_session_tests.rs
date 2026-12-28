mod quest_session_common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_app::{GameSession, TaskClearPeriod, TaskWriteResult};
use jx2_protocol::{
    C2sPlayerSelectResult, ClientPacket, ProtocolDispatcher, S2cSyncTaskValue, ServerPacket,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::WorldSimulation;
use quest_session_common::{bind_local_player, feed_s2c};

fn open_real_vfs() -> Option<Arc<VirtualFileSystem>> {
    let client = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    if !client.exists() {
        eprintln!("skipping quest session test: client directory missing");
        return None;
    }

    let data = client.join("data");
    let mut vfs = VirtualFileSystem::new(client, FindFileMode::PakFirst);
    for file in [
        "update_c.pak",
        "update.pak",
        "settings_c.pak",
        "settings.pak",
        "image.pak",
    ] {
        let archive = PakArchive::open(data.join(file))
            .unwrap_or_else(|error| panic!("cannot open {file}: {error}"));
        vfs.add_package(archive);
    }
    Some(Arc::new(vfs))
}

struct SyntheticQuestTables(PathBuf);

impl SyntheticQuestTables {
    fn new() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let temp_dir = std::env::temp_dir();
        loop {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path = temp_dir.join(format!("jx2_r13_quest_{}_{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create synthetic quest fixture directory: {error}"),
            }
        }
    }

    fn write(&self, relative_path: &str, tsv: &str) {
        let path = self.0.join(relative_path);
        fs::create_dir_all(path.parent().expect("fixture parent")).expect("create fixture parent");
        fs::write(&path, tsv)
            .unwrap_or_else(|error| panic!("cannot write {relative_path}: {error}"));
    }

    fn vfs(&self) -> VirtualFileSystem {
        VirtualFileSystem::new(&self.0, FindFileMode::DiskFirst)
    }
}

impl Drop for SyntheticQuestTables {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn vfs_loads_trigger_tables_and_config_tables_into_game_session() {
    let Some(real_vfs) = open_real_vfs() else {
        return;
    };
    let mut session = GameSession::new(
        WorldSimulation::new(Arc::clone(&real_vfs)).expect("WorldSimulation::new"),
    );
    session
        .attach_quest_catalog_from_vfs(&real_vfs)
        .expect("load real quest and trigger tables");

    let triggers = session.quest_triggers();
    assert!(triggers.command_count() > 0);
    assert!(triggers.kill_count() > 0);
    assert!(triggers.log_count() > 0);
    assert!(triggers.rect_count() > 0);
    assert!(triggers.time_count() > 0);

    let kill = (1..=u32::from(u16::MAX))
        .find_map(|id| triggers.kill_trigger(id))
        .expect("installed kill trigger");
    assert!(triggers
        .matching_kill_triggers(kill.target_map.unwrap_or(1), &kill.target_name)
        .contains(&kill));
    let rect = (1..=u32::from(u16::MAX))
        .find_map(|id| triggers.rect_trigger(id))
        .expect("installed rectangle trigger");
    let (x, y) = rect.rect_left_top.unwrap_or_default();
    assert!(triggers
        .matching_rect_triggers(rect.target_map.unwrap_or(1), x, y)
        .contains(&rect));
    let log = (1..=u32::from(u16::MAX))
        .find_map(|id| triggers.log_trigger(id))
        .expect("installed log trigger");
    assert!(triggers
        .log_triggers_by_type(log.trigger_type)
        .contains(&log));

    assert_eq!(session.monthly_goals().len(), 120);
    assert_eq!(session.activity_interface_conditions().len(), 537);
    assert_eq!(session.pop_tables().family_count(), 2);
    assert_eq!(session.pop_tables().entry_count(), 7);
    assert_eq!(session.large_msg_info().len(), 10);
}

#[test]
fn acceptable_quests_view_evaluates_14_type_context_and_exposes_dialog_pages() {
    let Some(real_vfs) = open_real_vfs() else {
        return;
    };
    let mut session = GameSession::new(
        WorldSimulation::new(Arc::clone(&real_vfs)).expect("WorldSimulation::new"),
    );
    let tables = SyntheticQuestTables::new();
    tables.write(
        "settings/gtask/gtask_main.txt",
        "Task_ID\tTask_Name\tTask_Flag\tFrom_NPC\tTo_NPC\tEx_Condition\r\n\
         10\tTraining\t1\tMentor\tMentor\t101;102\r\n",
    );
    tables.write(
        "settings/gtask/gtask_condition.txt",
        "Condition_ID\tType\tValue_1\tValue_2\tValue_3\r\n\
         101\tLv\t42\t\t\r\n\
         102\tTv\t250\t5\t1\r\n",
    );
    tables.write(
        "settings/gtask/gtask_dialog.txt",
        "Task_ID\tdialog_diff\tdialog_1\tdialog_2\tdialog_3\tDescription\r\n\
         10\tget_talk\tPage 1\tPage 2\tPage 3\tTraining quest\r\n\
         10\tfinish_talk\tDone 1\tDone 2\t\t\r\n",
    );
    session
        .attach_quest_catalog_from_vfs(&tables.vfs())
        .expect("load synthetic quest catalog");
    bind_local_player(&mut session, 1001);
    assert_eq!(session.player_condition_context().level, 42);
    let blocked = session.acceptable_quests_view();
    assert!(blocked.can_receive.is_empty());
    assert_eq!(blocked.cannot_receive.len(), 1);
    assert_eq!(blocked.cannot_receive[0].task_id, 10);
    assert!(!blocked.cannot_receive[0].level_blocked);

    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 250,
            value: 5,
        }),
    );
    let ready = session.acceptable_quests_view();
    assert!(ready.cannot_receive.is_empty());
    assert_eq!(ready.can_receive.len(), 1);
    assert_eq!(ready.can_receive[0].task_id, 10);
    assert_eq!(
        session.gtask_get_talk_pages(10),
        ["Page 1", "Page 2", "Page 3"]
    );
    assert_eq!(session.gtask_finish_talk(10), ["Done 1", "Done 2"]);
}

#[test]
fn checked_task_value_mutations_enforce_status_table_and_period_recycle_clears() {
    let Some(real_vfs) = open_real_vfs() else {
        return;
    };
    let mut session = GameSession::new(
        WorldSimulation::new(Arc::clone(&real_vfs)).expect("WorldSimulation::new"),
    );
    let tables = SyntheticQuestTables::new();
    tables.write(
        "settings/player/taskid_status.txt",
        "TaskId\tRecycleVersion\tAccessCode\tClientModify\tClearFlag\r\n\
         100\t0\t7\t0\t1\r\n\
         101\t0\t7\t1\t1\r\n\
         102\t2\t0\t0\t0\r\n",
    );
    session
        .attach_quest_catalog_from_vfs(&tables.vfs())
        .expect("load synthetic task value status table");
    assert_eq!(
        session.set_task_value_checked(0x10000, 1, 0, true),
        TaskWriteResult::OutOfRange
    );
    assert_eq!(
        session.set_task_value_checked(100, 1, 6, true),
        TaskWriteResult::AccessDenied
    );
    assert_eq!(
        session.set_task_value_checked(100, 1, 7, true),
        TaskWriteResult::ClientModifyForbidden
    );
    assert_eq!(session.quest_store().task_value(100), 0);
    assert_eq!(
        session.set_task_value_checked(101, 42, 7, true),
        TaskWriteResult::Applied {
            sync_to_server: true
        }
    );
    assert_eq!(
        session.set_task_value_checked(102, 5, 0, false),
        TaskWriteResult::Applied {
            sync_to_server: false
        }
    );
    assert_eq!(session.quest_store().task_value(101), 42);
    assert_eq!(session.quest_store().task_value(102), 5);
    assert_eq!(
        session.clear_task_values_by_period(TaskClearPeriod::Daily),
        1
    );
    assert_eq!(session.quest_store().task_value(101), 0);
    assert_eq!(session.quest_store().task_value(102), 5);
    assert_eq!(session.apply_task_recycle_version(1), 1);
    assert_eq!(session.quest_store().task_value(102), 0);

    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 100,
            value: 77,
        }),
    );
    assert_eq!(session.quest_store().task_value(100), 77);
}

#[test]
fn extended_say_dialog_confirms_via_send_player_select_result_c2s_0x65() {
    let Some(real_vfs) = open_real_vfs() else {
        return;
    };
    let mut session = GameSession::new(
        WorldSimulation::new(Arc::clone(&real_vfs)).expect("WorldSimulation::new"),
    );
    session.open_extended_say_dialog(
        Some(99),
        None,
        0x1111_2222,
        0x3333_4444,
        0x5555_6666,
        "Choose",
        vec!["Shaolin".into()],
    );
    let expected = ClientPacket::PlayerSelectResult(C2sPlayerSelectResult::new(
        0,
        0x1111_2222,
        0x3333_4444,
        0x5555_6666,
        b"Shaolin\0".to_vec(),
    ));
    assert_eq!(session.npc_dialog_confirm_option(0), Some(expected.clone()));
    let outbound = session.drain_outbound_packets();
    assert_eq!(outbound, [expected]);
    let mut dispatcher = ProtocolDispatcher::new();
    let wire = dispatcher
        .encode_c2s(&outbound[0])
        .expect("encode extended Say reply");
    assert_eq!(wire[0], 0x65);
}

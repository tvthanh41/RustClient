use std::path::PathBuf;

use jx2_quest::{
    parse_action_points, ClientTriggerTable, GTaskConditionEntry, NpcQuestMarker,
    PlayerTriggerContext, QuestActionPoint, QuestCatalog, QuestFamily, QuestStatus,
    QuestStepProgress, QuestStepView, QuestStore, QuestTriggerTables, RandomTaskKind,
    LEGACY_TASK_CHAIN_DESC_HASH, LEGACY_TASK_LIST_HASH, LEGACY_TASK_STEP_MAP_HASH,
    QUEST_MARKER_ACCEPT_SFX_ID, QUEST_MARKER_TURN_IN_SFX_ID,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

const DEFAULT_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const QUEST_ARCHIVE_PRECEDENCE: [&str; 6] = [
    "update_c.pak",
    "update.pak",
    "settings.pak",
    "settings_c.pak",
    "shiina.pak",
    "ui.pak",
];

fn resolve_client_root() -> Option<PathBuf> {
    for env_key in ["JX2_DATA_DIR", "JX2_CLIENT_DIR"] {
        if let Some(raw) = std::env::var_os(env_key) {
            let p = PathBuf::from(raw);
            if p.join("data").join("ui.pak").exists() {
                return Some(p);
            }
            if p.join("ui.pak").exists() {
                if let Some(parent) = p.parent() {
                    return Some(parent.to_path_buf());
                }
            }
        }
    }
    let fallback = PathBuf::from(DEFAULT_CLIENT_DIR);
    fallback
        .join("data")
        .join("ui.pak")
        .exists()
        .then_some(fallback)
}

fn open_real_vfs() -> Option<VirtualFileSystem> {
    open_real_vfs_with_archives(&QUEST_ARCHIVE_PRECEDENCE)
}

fn open_real_vfs_with_archives(archives: &[&str]) -> Option<VirtualFileSystem> {
    let client_dir = resolve_client_root()?;
    let data_dir = client_dir.join("data");
    let mut vfs = VirtualFileSystem::new(&client_dir, FindFileMode::PakFirst);
    for pak_name in archives {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
    }
    Some(vfs)
}

#[test]
fn synthetic_catalog_parses_all_tables_and_projects_rich_views() {
    let mut catalog = QuestCatalog::default();
    catalog.parse_main_event_desc_bytes(
        b"EventID\tEventName\tEventDesc\r\n\
          2\tBad Omen\tMonsters gather outside the village.\r\n",
    );
    catalog.parse_sub_event_desc_bytes(
        b"SubTask\tEventID\tTaskDesc\r\n\
          2053\t2\tCollect herbs for Gu Mo.\r\n",
    );
    catalog.parse_f11_left_bytes(
        b"ID\tName\tMother\tChildren\tValue\t\tRemark\r\n\
          2\tMain Story\t0\t\t\t\tRoot\r\n\
          4\tFind Antidote\t2\t\t\t\tChild\r\n",
    );
    catalog.parse_f11_right_bytes(
        b"Task_ID\tMotherID\tTask_Target\tTask_Describe\tPrize_ID\tLevel\tTop\tValue2\tRemark\r\n\
          2\t4\tMeet <ActionPoint=Yue Buqun,talk>Yue Buqun</ActionPoint> on Mount Hua\tSeek the antidote.\t30020\t80\t0\t\t\r\n",
    );
    catalog.parse_gtask_main_bytes(
        b"Task_Name\tTask_ID\tTask_Flag\tFrom_NPC\tTo_NPC\tEx_Condition\tFinish_Condition\tTask_Action\tTask_Prize\tAction_Room_Weight\tPrize_Room_Weight\tCancel_Task\tSkip_Task\r\n\
          Comment\tComment\tComment\t\t\t\t\t\t\t\t\t\t\r\n\
          Gather Antidote Herbs\t2\t0\tYue Buqun\tYue Buqun\t30001\t30003&30004\t30103\t30020&30021\t1;0\t1;0\t1\t-1\r\n",
    );
    catalog.parse_gtask_dialog_bytes(
        b"Task_ID\tdialog_diff\tdialog_1\tdialog_2\r\n\
          id\tdiff\td1\td2\r\n\
          2\tget_talk\tBring me the fangs.\tHurry back.\r\n\
          2\tfinish_talk\tWell done.\t\r\n",
    );
    catalog.parse_gtask_condition_bytes(
        b"Condition_ID\tType\tValue_1\tValue_2\tValue_3\tValue_4\tValue_5\tValue_6\tRemark\r\n\
          id\ttype\t\t\t\t\t\t\t\r\n\
          30003\tItem\t2\t0\t30008\t1\tBlue Wolf Fang\tObtain %d/1 Blue Wolf Fang\t\r\n\
          30004\tItem\t2\t0\t30007\t1\tEarth Wolf Fang\tObtain %d/1 Earth Wolf Fang\t\r\n",
    );
    catalog.parse_gtask_prize_bytes(
        b"Prize_ID\tType\tValue_1\tValue_2\tValue_3\tValue_4\tValue_5\tValue_6\tRemark\r\n\
          id\ttype\t\t\t\t\t\t\t\r\n\
          30020\tExp\t50000\t\t\t\t\t\t\r\n\
          30021\tItem\t2,0,30020,1\tQingling Powder\t\t\t\t\t\r\n",
    );
    catalog.parse_taskid_status_bytes(
        b"TaskId\tRecycleVersion\tAccessCode\tClientModify\tClearFlag\t_belong_system\t_remark\r\n\
          2\t0\t1\t0\t0\tmain_story\tAct 1\r\n",
    );
    catalog.parse_task_info_bytes(
        b"Index\tLevel\tTaskID\tTaskValue\tTaskInfo\r\n\
          idx\tlv\tid\tval\tinfo\r\n\
          1\t1\t2\t1\tSpeak with the village elder.\r\n",
    );

    assert_eq!(catalog.f11_left(2).unwrap().mother_id, 0);
    assert_eq!(catalog.f11_left(4).unwrap().mother_id, 2);
    assert_eq!(
        catalog.task_id_status(2).unwrap().belong_system,
        "main_story"
    );
    assert_eq!(
        catalog.gtask_condition_summary(2),
        "Obtain %d/1 Blue Wolf Fang; Obtain %d/1 Earth Wolf Fang"
    );
    assert_eq!(catalog.gtask_dialog(2).unwrap().get_talk.len(), 2);
    assert_eq!(catalog.gtask_main(2).unwrap().skip_task, "-1");

    let mut store = QuestStore::default();
    store.set_gtask_state(0, 2, 1);
    store.set_task_value(2, 1);
    store.set_task_value(0x803, 1 << 26); // expanded_id = 0x803 + 2 = 2053

    let view = store.project(&catalog);
    assert_eq!(view.entries.len(), 3);

    let gtask = &view.entries[0];
    assert_eq!(gtask.family, QuestFamily::GTask);
    assert_eq!(gtask.title, "Gather Antidote Herbs");
    assert_eq!(gtask.description, "Seek the antidote.");
    assert_eq!(
        gtask.hint,
        "Meet <ActionPoint=Yue Buqun,talk>Yue Buqun</ActionPoint> on Mount Hua"
    );
    assert_eq!(gtask.prize_text, "Exp 50000; Qingling Powder");
    assert!(gtask.can_cancel);
    assert_eq!(
        gtask.action_point,
        Some(QuestActionPoint {
            npc_name: "Yue Buqun".to_string(),
            action: "talk".to_string(),
            display_text: "Yue Buqun".to_string(),
        })
    );

    let main = &view.entries[1];
    assert_eq!(main.family, QuestFamily::MainEvent);
    assert_eq!(main.title, "Bad Omen");
    assert_eq!(main.description, "Monsters gather outside the village.");
    assert_eq!(main.hint, "Speak with the village elder.");

    let sub = &view.entries[2];
    assert_eq!(sub.family, QuestFamily::SubEvent);
    assert_eq!(sub.quest_id, 2053);
    assert_eq!(sub.title, "Collect herbs for Gu Mo.");
    assert_eq!(sub.description, "Monsters gather outside the village.");
}

#[test]
fn gtask_main_cancel_cost_and_skip_task_variants() {
    let mut catalog = QuestCatalog::default();
    catalog.parse_gtask_main_bytes(
        b"Task_Name\tTask_ID\tTask_Flag\tFrom_NPC\tTo_NPC\tEx_Condition\tFinish_Condition\tTask_Action\tTask_Prize\tCancel_Task\tSkip_Task\r\n\
          Comment\tComment\tComment\t\t\t\t\t\t\t\t\r\n\
          Uncancellable\t10\t0\tNpcA\tNpcB\t\t\t\t\t-1\t-1\r\n\
          FreeCancel\t11\t0\tNpcA\tNpcB\t\t\t\t\t0\t0\r\n\
          OneCopperCancel\t12\t0\tNpcA\tNpcB\t\t\t\t\t1\t\r\n\
          TenCopperCancel\t239\t0\tNpcA\tNpcB\t\t\t\t\t10\t100\r\n\
          EmptyCancelItemSkip\t265\t0\tNpcA\tNpcB\t\t\t\t\t\t 2;97;236;100 \r\n",
    );

    let t10 = catalog.gtask_main(10).expect("Task_ID 10");
    assert!(!t10.can_cancel);
    assert_eq!(t10.skip_task, "-1");

    let t11 = catalog.gtask_main(11).expect("Task_ID 11");
    assert!(t11.can_cancel);
    assert_eq!(t11.skip_task, "0");

    let t12 = catalog.gtask_main(12).expect("Task_ID 12");
    assert!(t12.can_cancel);
    assert_eq!(t12.skip_task, "");

    let t239 = catalog.gtask_main(239).expect("Task_ID 239");
    assert!(t239.can_cancel);
    assert_eq!(t239.skip_task, "100");

    let t265 = catalog.gtask_main(265).expect("Task_ID 265");
    assert!(!t265.can_cancel);
    assert_eq!(t265.skip_task, "2;97;236;100");

    let mut store = QuestStore::default();
    store.set_gtask_state(0, 10, 1);
    store.set_gtask_state(0, 11, 1);
    store.set_gtask_state(0, 12, 1);
    store.set_gtask_state(0, 239, 1);
    store.set_gtask_state(0, 265, 1);
    let view = store.project(&catalog);
    let flags: Vec<(u32, bool)> = view
        .entries
        .iter()
        .map(|e| (e.quest_id, e.can_cancel))
        .collect();
    assert_eq!(
        flags,
        vec![
            (10, false),
            (11, true),
            (12, true),
            (239, true),
            (265, false),
        ]
    );
}

#[test]
fn gtask_condition_killer_summary_formats_target_and_count() {
    let mut catalog = QuestCatalog::default();
    catalog.parse_gtask_main_bytes(
        b"Task_Name\tTask_ID\tFinish_Condition\tCancel_Task\r\n\
          Hunt Quest\t50\t40001&40002&40003\t0\r\n",
    );
    catalog.parse_gtask_condition_bytes(
        b"Condition_ID\tType\tValue_1\tValue_2\tValue_3\tValue_4\tValue_5\tValue_6\tRemark\r\n\
          40001\tKiller\tGrey Wolf\t10\t\t\t\t\t\r\n\
          40002\tKiller\tBandit Chief\t\t\t\t\t\t\r\n\
          40003\tKiller\tWild Boar\t5\t\t\t\tSlay %d/5 Wild Boar\t\r\n",
    );

    assert_eq!(
        catalog.gtask_condition(40001).unwrap().summary(),
        "Grey Wolf x10"
    );
    assert_eq!(
        catalog.gtask_condition(40002).unwrap().summary(),
        "Bandit Chief"
    );
    assert_eq!(
        catalog.gtask_condition(40003).unwrap().summary(),
        "Slay %d/5 Wild Boar"
    );
    assert_eq!(
        catalog.gtask_condition_summary(50),
        "Grey Wolf x10; Bandit Chief; Slay %d/5 Wild Boar"
    );

    let empty_killer = GTaskConditionEntry {
        condition_id: 40004,
        kind: "Killer".to_string(),
        ..Default::default()
    };
    assert_eq!(empty_killer.summary(), "Killer");
}

#[test]
fn parse_action_points_handles_multiple_tags() {
    let text = "Defeat <ActionPoint=Grey Wolf,talk>Grey Wolf</ActionPoint> and report to <ActionPoint=Bai Yingying,talk>Bai Yingying</ActionPoint>";
    let points = parse_action_points(text);
    assert_eq!(
        points,
        vec![
            QuestActionPoint {
                npc_name: "Grey Wolf".to_string(),
                action: "talk".to_string(),
                display_text: "Grey Wolf".to_string(),
            },
            QuestActionPoint {
                npc_name: "Bai Yingying".to_string(),
                action: "talk".to_string(),
                display_text: "Bai Yingying".to_string(),
            },
        ]
    );
}

#[test]
fn is_gtask_finished_bitmask_boundaries() {
    let mut store = QuestStore::default();
    assert!(!store.is_gtask_finished(0));
    assert!(!store.is_gtask_finished(1));
    assert!(!store.is_gtask_finished(31));
    assert!(!store.is_gtask_finished(32));
    assert!(!store.is_gtask_finished(1240));
    assert!(!store.is_gtask_finished(1241));

    // id = 1 -> nSave[3008] bit 0
    store.set_task_value(3008, 1 << 0);
    assert!(store.is_gtask_finished(1));
    assert!(!store.is_gtask_finished(2));
    assert!(!store.is_gtask_finished(31));

    // id = 31 -> nSave[3008] bit 30
    store.set_task_value(3008, 1 << 30);
    assert!(!store.is_gtask_finished(1));
    assert!(store.is_gtask_finished(31));
    assert!(!store.is_gtask_finished(32));

    // id = 32 -> nSave[3009] bit 0
    store.set_task_value(3009, 1 << 0);
    assert!(store.is_gtask_finished(32));
    assert!(!store.is_gtask_finished(33));

    // id = 1240 -> 1240 / 31 = 40, rem = 0 -> slot_off = 39 -> nSave[3047] bit 30
    store.set_task_value(3047, 1 << 30);
    assert!(store.is_gtask_finished(1240));
    assert!(!store.is_gtask_finished(1239));
    assert!(!store.is_gtask_finished(1241));
}

#[test]
fn client_trigger_turn_in_takes_priority_over_accept_and_unpacks_subtasks() {
    let tsv = b"NpcName\tLevel\tReputation\tExp\tMoney\tTaskID1\tTaskValue1\tTaskID2\tTaskValue2\tTaskID3\tTaskValue3\tEventType\tDesc\r\n\
                Elder\t10\t0\t0\t0\t1\t100\t-1\t-1\t-1\t-1\t0\taccept\r\n\
                Elder\t10\t0\t0\t0\t2053\t2\t-1\t-1\t-1\t-1\t1\tturnin\r\n\
                Smith\t20\t50\t1000\t500\t5\t3\t-1\t-1\t-1\t-1\t0\taccept_gated\r\n";
    let table = ClientTriggerTable::parse_bytes(tsv);
    assert_eq!(table.len(), 3);

    let mut store = QuestStore::default();
    let low_player = PlayerTriggerContext {
        level: 5,
        reputation: 0,
        exp: 0,
        money: 0,
    };
    let ok_player = PlayerTriggerContext {
        level: 25,
        reputation: 100,
        exp: 2000,
        money: 1000,
    };

    // Level too low -> no marker even when TaskID1 matches.
    store.set_task_value(1, 100);
    assert_eq!(table.evaluate_npc("Elder", &store, &low_player), None);

    // Level ok -> Accept (!) SFX 906.
    let marker = table.evaluate_npc("  Elder ", &store, &ok_player);
    assert_eq!(marker, Some(NpcQuestMarker::Accept));
    assert_eq!(marker.unwrap().sfx_id(), QUEST_MARKER_ACCEPT_SFX_ID);

    // Now also satisfy 2-bit sub-task 2053 == 2:
    // offset = 2053 - 2051 = 2 -> word 2051 (0x803), shift = (15 - 2) * 2 = 26.
    store.set_task_value(0x803, 2 << 26);
    let marker = table.evaluate_npc("Elder", &store, &ok_player);
    assert_eq!(marker, Some(NpcQuestMarker::TurnIn));
    assert_eq!(marker.unwrap().sfx_id(), QUEST_MARKER_TURN_IN_SFX_ID);

    // Smith requires TaskID 5 == 3 and player thresholds.
    assert_eq!(table.evaluate_npc("Smith", &store, &ok_player), None);
    store.set_task_value(5, 3);
    assert_eq!(
        table.evaluate_npc("Smith", &store, &ok_player),
        Some(NpcQuestMarker::Accept)
    );
}

#[test]
fn real_pak_archives_load_all_quest_tables_and_triggers() {
    let Some(vfs) = open_real_vfs() else {
        return;
    };

    let catalog = QuestCatalog::from_vfs(&vfs).expect("QuestCatalog::from_vfs must succeed");
    assert!(catalog.main_event_count() > 0, "MainEventDesc.txt rows");
    assert!(catalog.sub_event_count() > 0, "SubEventDesc.txt rows");
    assert!(catalog.f11_left_count() > 0, "F11_left.txt rows");
    assert!(catalog.f11_right_count() > 0, "F11_right.txt rows");
    assert!(catalog.gtask_main_count() > 0, "gtask_main.txt rows");
    assert!(catalog.gtask_dialog_count() > 0, "gtask_dialog.txt rows");
    assert!(
        catalog.gtask_condition_count() > 0,
        "gtask_condition.txt rows"
    );
    assert!(catalog.gtask_prize_count() > 0, "gtask_prize.txt rows");
    assert!(catalog.task_id_status_count() > 0, "taskid_status.txt rows");
    assert!(!catalog.task_infos().is_empty(), "task_info.txt rows");

    // Verify F11_right ActionPoint extraction and gtask_main Cancel_Task / Skip_Task parsing on real data.
    let task1 = catalog.f11_right(1).expect("F11_right Task_ID 1");
    assert!(
        !task1.action_points.is_empty(),
        "Task_ID 1 must parse ActionPoint"
    );
    let gtask1 = catalog.gtask_main(1).expect("gtask_main Task_ID 1");
    assert!(
        !gtask1.can_cancel,
        "gtask_main Task_ID 1 has Cancel_Task=-1"
    );

    let gtask2 = catalog.gtask_main(2).expect("gtask_main Task_ID 2");
    assert!(gtask2.can_cancel, "gtask_main Task_ID 2 has Cancel_Task=1");
    assert!(!gtask2.name.is_empty());

    let gtask239 = catalog.gtask_main(239).expect("gtask_main Task_ID 239");
    assert!(
        gtask239.can_cancel,
        "gtask_main Task_ID 239 has Cancel_Task=10"
    );

    let gtask586 = catalog.gtask_main(586).expect("gtask_main Task_ID 586");
    assert!(
        !gtask586.can_cancel,
        "gtask_main Task_ID 586 has empty Cancel_Task"
    );

    let cancellable_count = (0..=u16::MAX)
        .filter_map(|id| catalog.gtask_main(id))
        .filter(|entry| entry.can_cancel)
        .count();
    assert_eq!(
        cancellable_count, 381,
        "update_c.pak gtask_main.txt has 381 cancellable quests (Cancel_Task >= 0)"
    );

    let gtask265 = catalog.gtask_main(265).expect("gtask_main Task_ID 265");
    assert_eq!(gtask265.skip_task, "2;97;236;100");

    let killer_cond = catalog
        .gtask_condition(30010)
        .expect("gtask_condition 30010 (Killer)");
    assert_eq!(killer_cond.kind, "Killer");
    assert_eq!(killer_cond.values[0], "Giáo đồ");
    assert_eq!(killer_cond.values[1], "4");
    let mut killer_fallback = killer_cond.clone();
    killer_fallback.values[5].clear();
    assert_eq!(killer_fallback.summary(), "Giáo đồ x4");

    let mut store = QuestStore::default();
    store.set_gtask_state(0, 2, 1);
    let view = store.project(&catalog);
    assert_eq!(view.entries.len(), 1);
    assert_eq!(view.entries[0].title, gtask2.name);
    assert!(view.entries[0].can_cancel);
    assert!(!view.entries[0].hint.is_empty());
    assert!(!view.entries[0].description.is_empty());

    let triggers = ClientTriggerTable::from_vfs(&vfs).expect("ClientTriggerTable::from_vfs");
    assert!(triggers.len() > 100, "client_trigger.txt rules");

    let mut trigger_store = QuestStore::default();
    let player_lv1 = PlayerTriggerContext {
        level: 1,
        reputation: 0,
        exp: 0,
        money: 0,
    };
    assert_eq!(
        triggers.evaluate_npc("Dã Tẩu", &trigger_store, &player_lv1),
        None
    );
    trigger_store.set_task_value(1, 100);
    assert_eq!(
        triggers.evaluate_npc("Dã Tẩu", &trigger_store, &player_lv1),
        Some(NpcQuestMarker::Accept),
        "Vietnamese TCVN3 settings.pak client_trigger.txt must match Dã Tẩu"
    );

    let trigger_tables = QuestTriggerTables::from_vfs(&vfs)
        .expect("QuestTriggerTables::from_vfs must handle optional/present tables cleanly");
    let _ = trigger_tables.len();
    assert!(!catalog.f11_left_tree().is_empty(), "F11_left tree roots");
}

#[test]
fn eopi_vip_archives_project_legacy_f11_quest_details() {
    let Some(vfs) = open_real_vfs_with_archives(&[
        "shiina.pak",
        "font.pak",
        "update.pak",
        "update_c.pak",
        "update_c2.pak",
        "settings.pak",
        "maps.pak",
        "resource.pak",
        "ui.pak",
        "image.pak",
        "uimage.pak",
        "spr.pak",
        "sound.pak",
        "script.pak",
        "music.pak",
        "UpdateP_c.pak",
    ]) else {
        return;
    };
    let read = |hash| {
        vfs.read_file_by_hash(hash)
            .unwrap_or_else(|error| panic!("verified legacy quest hash {hash:#010x}: {error}"))
    };
    let chains = [
        (337, 0xe6de_0fa6, 20_010_101, "Nhiệm vụ sư môn"),
        (341, 0x0c9e_d4c1, 10_010_001, "Nhiệm vụ Thương hội"),
        (345, 0x5ff6_9569, 1, "Nhiệm vụ võ lâm đại sự"),
    ];
    let task_list = read(LEGACY_TASK_LIST_HASH);
    let _ = read(LEGACY_TASK_STEP_MAP_HASH);
    let _ = read(0xf17c_5d6e);
    let chain_list = read(LEGACY_TASK_CHAIN_DESC_HASH);
    for (_, hash, _, _) in chains {
        let _ = read(hash);
    }
    for (list, count) in [
        (task_list.as_slice(), b"Count=159".as_slice()),
        (&chain_list, b"Count=3"),
    ] {
        assert!(list
            .split(|&byte| byte == b'\n')
            .any(|line| line.trim_ascii() == count));
    }

    let catalog = QuestCatalog::from_vfs(&vfs).expect("load legacy quest catalog");
    let task_ids = task_list.split(|&byte| byte == b'\n').filter_map(|line| {
        let mut pair = line.splitn(2, |&byte| byte == b'=');
        pair.next()?.trim_ascii().strip_suffix(b"_TaskID")?;
        std::str::from_utf8(pair.next()?.trim_ascii())
            .ok()?
            .parse::<u32>()
            .ok()
    });
    let mut task_count = 0;
    for id in task_ids {
        assert_eq!(
            catalog
                .legacy_task_def(id)
                .expect("shipped task definition")
                .task_id,
            id
        );
        task_count += 1;
    }
    assert_eq!(task_count, 158, "the shipped list omits row 52");
    assert_eq!(catalog.legacy_task_step(1, 100), Some((1_000_002, 0)));
    assert!(catalog.task_infos().is_empty());

    let mut store = QuestStore::default();
    store.set_task_value(1, 100);
    let view = store.project(&catalog);
    let guide = view
        .entries
        .iter()
        .find(|entry| entry.family == QuestFamily::MainEvent)
        .expect("beginner guide");
    assert_eq!(guide.quest_id, 1_000_002);
    assert_eq!(guide.task_value_id, Some(1));
    assert_eq!(guide.title, "Nhiệm vụ hướng dẫn Tân Thủ");
    assert_eq!(
        guide.step,
        Some(QuestStepProgress {
            current: 0,
            finish: 25
        })
    );
    assert_eq!(guide.status, QuestStatus::InProgress);
    assert!(!guide.description.is_empty());
    assert_eq!(
        guide.steps,
        [QuestStepView {
            index: 0,
            text: "*Bái kiến Dã Tẩu.".to_string(),
            is_current: true,
        }]
    );

    store.set_task_value(300, 2);
    for (base, _, node_id, _) in chains {
        store.set_task_value(base, node_id);
    }
    let view = store.project(&catalog);
    assert_eq!(
        view.entries
            .iter()
            .filter(|entry| entry.family == QuestFamily::Repeatable)
            .count(),
        3
    );
    for (base, _, _, title) in chains {
        let entry = view
            .entries
            .iter()
            .find(|entry| entry.family == QuestFamily::Repeatable && entry.quest_id == base)
            .expect("shipped repeatable chain");
        assert_eq!(entry.title, title);
        assert!(!entry.description.is_empty(), "chain {base} brief");
        assert!(!entry.hint.is_empty(), "chain {base} node brief");
    }
}

#[test]
fn main_event_finish_step_precedence_and_non_overwrite() {
    let mut catalog = QuestCatalog::default();
    catalog.parse_task_info_bytes(
        b"Index\tLevel\tTaskID\tTaskValue\tTaskInfo\r\n\
          1\t1\t20\t2\tStep 2\r\n\
          2\t1\t20\t7\tStep 7\r\n\
          3\t1\t21\t9\tStep 9\r\n",
    );
    catalog.parse_main_event_desc_bytes(
        b"EventID\tEventName\tEventDesc\tFinishStep\r\n\
          20\tInferred Event\tDesc\t\r\n\
          21\tExplicit Event\tDesc\t4\r\n\
          22\tZero Event\tDesc\t0\r\n",
    );
    assert_eq!(catalog.main_event(20).unwrap().finish_step, 7);
    assert_eq!(catalog.main_event(21).unwrap().finish_step, 4);
    assert_eq!(catalog.main_event(22).unwrap().finish_step, 0);

    // Calling parse_task_info_bytes afterwards must raise inferred finish_step on 20
    // and populate 22, without overwriting explicit FinishStep=4 on 21.
    catalog.parse_task_info_bytes(
        b"Index\tLevel\tTaskID\tTaskValue\tTaskInfo\r\n\
          4\t1\t20\t12\tStep 12\r\n\
          5\t1\t21\t15\tStep 15\r\n\
          6\t1\t22\t6\tStep 6\r\n",
    );
    assert_eq!(catalog.main_event(20).unwrap().finish_step, 12);
    assert_eq!(catalog.main_event(21).unwrap().finish_step, 4);
    assert_eq!(catalog.main_event(22).unwrap().finish_step, 6);
}

#[test]
fn random_task_tables_and_quest_trigger_tables_parse_and_match() {
    let mut catalog = QuestCatalog::default();
    catalog.parse_random_task_talk_bytes(
        b"TaskID\tTalkNpc\tTalkMap\tTaskText\r\n\
          id\tnpc\tmap\tdesc\r\n\
          5\tVillage Elder\t300\tSpeak to the Village Elder.\r\n",
    );
    catalog.parse_random_task_coll_bytes(
        b"TaskID\tGoodsName\tGenre\tDetail\tParticular\tNum\tMapID\tValue\tTaskText\r\n\
          id\tname\tg\td\tp\tnum\tmap\tval\tdesc\r\n\
          8\t5 Corn Cakes\t1\t1\t1\t5\t\t100\tBring 5 Corn Cakes.\r\n",
    );
    assert_eq!(
        catalog.random_task(RandomTaskKind::Talk, 5).unwrap().title,
        "Village Elder"
    );
    assert_eq!(
        catalog
            .random_task(RandomTaskKind::Collect, 8)
            .unwrap()
            .title,
        "5 Corn Cakes"
    );

    let mut triggers = QuestTriggerTables::default();
    triggers.parse_command_bytes(
        b"ID\tCommandType\tTargetMap\tTargetDisplayName\tScriptFile\tScriptFunc\r\n\
          1\t0\t300\tMartial Instructor\t\\script\\a.lua\tfn_a\r\n",
    );
    triggers.parse_kill_bytes(
        b"ID\tEventType\tTriggerType\tTargetName\tTargetMap\tTotalCount\tScriptFile\tScriptFunc\r\n\
          2\t0\t1\tBandit\t300\t10\t\\script\\b.lua\tfn_b\r\n\
          3\t0\t1\t\t\t1\t\\script\\c.lua\tfn_c\r\n",
    );
    triggers.parse_log_bytes(
        b"ID\tTriggerType\tScriptFile\tScriptFunc\r\n\
          201\t1\t\\script\\log.lua\tLeave_Game\r\n",
    );
    triggers.parse_rect_bytes(
        b"ID\tTriggerType\tTargetMap\tRectLeftTopX\tRectLeftTopY\tRectRightBottomX\tRectRightBottomY\tScriptFile\tScriptFunc\r\n\
          10\t0\t201\t100\t200\t150\t250\t\\script\\rect.lua\tfn_rect\r\n",
    );
    triggers.parse_time_bytes(
        b"ID\tTriggerType\tTotalCount\tScriptFile\tScriptFunc\r\n\
          50\t0\t56\t\\script\\time.lua\tOnTimer\r\n",
    );

    assert_eq!(triggers.len(), 6);
    assert_eq!(triggers.command_trigger(1).unwrap().script_func, "fn_a");
    assert_eq!(
        triggers
            .matching_command_triggers(300, "martial instructor")
            .len(),
        1
    );
    assert_eq!(triggers.matching_kill_triggers(300, "Bandit").len(), 2);
    assert_eq!(triggers.matching_kill_triggers(400, "Wolf").len(), 1);
    assert_eq!(triggers.matching_rect_triggers(201, 125, 225).len(), 1);
    assert!(triggers.matching_rect_triggers(201, 160, 225).is_empty());
    assert_eq!(triggers.log_triggers_by_type(1).len(), 1);
    assert_eq!(triggers.time_trigger(50).unwrap().total_count, 56);
}

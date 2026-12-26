use std::path::PathBuf;

use jx2_quest::{
    evaluate_gtask_condition, GTaskConditionEntry, PlayerConditionContext, QuestCatalog,
    QuestConfigTables, QuestStore, QuestTriggerTables,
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
    let client_dir = resolve_client_root()?;
    let data_dir = client_dir.join("data");
    let mut vfs = VirtualFileSystem::new(&client_dir, FindFileMode::PakFirst);
    for pak_name in QUEST_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
    }
    Some(vfs)
}

fn make_cond(id: u32, kind: &str, values: [&str; 6]) -> GTaskConditionEntry {
    GTaskConditionEntry {
        condition_id: id,
        kind: kind.to_string(),
        values: values.map(str::to_string),
        remark: String::new(),
    }
}

#[test]
fn evaluate_gtask_condition_covers_all_14_types_and_projects_acceptable_quests() {
    let mut store = QuestStore::default();
    let mut ctx = PlayerConditionContext::with_level(50);

    // Lv without and with optional Value_2 reborn count
    let lv_only = make_cond(1, "Lv", ["50", "", "", "", "", ""]);
    let lv_reborn = make_cond(2, "Lv", ["50", "5", "", "", "", ""]);
    assert!(evaluate_gtask_condition(&lv_only, &store, &ctx));
    assert!(!evaluate_gtask_condition(&lv_reborn, &store, &ctx));
    ctx.reborn_count = 5;
    assert!(evaluate_gtask_condition(&lv_reborn, &store, &ctx));
    ctx.level = 49;
    assert!(!evaluate_gtask_condition(&lv_only, &store, &ctx));
    ctx.level = 50;

    // Item 4-int (genre, detail, particular, count)
    let item_cond = make_cond(3, "Item", ["2", "1", "30001", "5", "Herb", ""]);
    assert!(!evaluate_gtask_condition(&item_cond, &store, &ctx));
    ctx.item_counts.insert((2, 1, 30001), 4);
    assert!(!evaluate_gtask_condition(&item_cond, &store, &ctx));
    ctx.item_counts.insert((2, 1, 30001), 5);
    assert!(evaluate_gtask_condition(&item_cond, &store, &ctx));

    // Killer string NPC name + count
    let killer_cond = make_cond(4, "Killer", ["Bandit", "3", "", "", "", ""]);
    assert!(!evaluate_gtask_condition(&killer_cond, &store, &ctx));
    ctx.kill_counts.insert("Bandit".to_string(), 3);
    assert!(evaluate_gtask_condition(&killer_cond, &store, &ctx));

    // Tv ops: 1 (==), 2 (!=), 3 (>=), "" (>=), 4 (>), 5 (<=), 6 (<)
    store.set_task_value(200, 10);
    assert!(evaluate_gtask_condition(
        &make_cond(5, "Tv", ["200", "10", "1", "", "", ""]),
        &store,
        &ctx
    ));
    assert!(!evaluate_gtask_condition(
        &make_cond(5, "Tv", ["200", "11", "1", "", "", ""]),
        &store,
        &ctx
    ));
    assert!(evaluate_gtask_condition(
        &make_cond(6, "Tv", ["200", "9", "2", "", "", ""]),
        &store,
        &ctx
    ));
    assert!(!evaluate_gtask_condition(
        &make_cond(6, "Tv", ["200", "10", "2", "", "", ""]),
        &store,
        &ctx
    ));
    assert!(evaluate_gtask_condition(
        &make_cond(7, "Tv", ["200", "10", "3", "", "", ""]),
        &store,
        &ctx
    ));
    assert!(evaluate_gtask_condition(
        &make_cond(7, "Tv", ["200", "10", "", "", "", ""]),
        &store,
        &ctx
    ));
    assert!(!evaluate_gtask_condition(
        &make_cond(7, "Tv", ["200", "11", "3", "", "", ""]),
        &store,
        &ctx
    ));
    assert!(evaluate_gtask_condition(
        &make_cond(8, "Tv", ["200", "9", "4", "", "", ""]),
        &store,
        &ctx
    ));
    assert!(!evaluate_gtask_condition(
        &make_cond(8, "Tv", ["200", "10", "4", "", "", ""]),
        &store,
        &ctx
    ));
    assert!(evaluate_gtask_condition(
        &make_cond(9, "Tv", ["200", "10", "5", "", "", ""]),
        &store,
        &ctx
    ));
    assert!(!evaluate_gtask_condition(
        &make_cond(9, "Tv", ["200", "9", "5", "", "", ""]),
        &store,
        &ctx
    ));
    assert!(evaluate_gtask_condition(
        &make_cond(10, "Tv", ["200", "11", "6", "", "", ""]),
        &store,
        &ctx
    ));
    assert!(!evaluate_gtask_condition(
        &make_cond(10, "Tv", ["200", "10", "6", "", "", ""]),
        &store,
        &ctx
    ));

    // TaskID: finished ("1"/""), neither ("0"), active (other)
    let task_finished = make_cond(11, "TaskID", ["1", "1", "", "", "", ""]);
    let task_neither = make_cond(12, "TaskID", ["2", "0", "", "", "", ""]);
    let task_active = make_cond(13, "TaskID", ["2", "2", "", "", "", ""]);
    assert!(!evaluate_gtask_condition(&task_finished, &store, &ctx));
    store.set_task_value(3008, 1); // gtask 1 finished bit
    assert!(evaluate_gtask_condition(&task_finished, &store, &ctx));
    assert!(evaluate_gtask_condition(&task_neither, &store, &ctx));
    assert!(!evaluate_gtask_condition(&task_active, &store, &ctx));
    store.set_gtask_state(1, 2, 1);
    assert!(!evaluate_gtask_condition(&task_neither, &store, &ctx));
    assert!(evaluate_gtask_condition(&task_active, &store, &ctx));

    // Meridian & Reborn with Value_2 = "3" (>=)
    let meridian_cond = make_cond(14, "Meridian", ["3", "3", "", "", "", ""]);
    assert!(!evaluate_gtask_condition(&meridian_cond, &store, &ctx));
    ctx.meridian_level = 3;
    assert!(evaluate_gtask_condition(&meridian_cond, &store, &ctx));

    let reborn_cond = make_cond(15, "Reborn", ["6", "3", "", "", "", ""]);
    assert!(!evaluate_gtask_condition(&reborn_cond, &store, &ctx));
    ctx.reborn_count = 6;
    assert!(evaluate_gtask_condition(&reborn_cond, &store, &ctx));

    // Sex
    let sex_cond = make_cond(16, "Sex", ["2", "", "", "", "", ""]);
    assert!(!evaluate_gtask_condition(&sex_cond, &store, &ctx));
    ctx.sex = 2;
    assert!(evaluate_gtask_condition(&sex_cond, &store, &ctx));

    // Money (i64)
    let money_cond = make_cond(17, "Money", ["10000000", "", "", "", "", ""]);
    assert!(!evaluate_gtask_condition(&money_cond, &store, &ctx));
    ctx.money = 10_000_000;
    assert!(evaluate_gtask_condition(&money_cond, &store, &ctx));

    // Exp (i64)
    let exp_cond = make_cond(18, "Exp", ["2000000000", "", "", "", "", ""]);
    assert!(!evaluate_gtask_condition(&exp_cond, &store, &ctx));
    ctx.exp = 2_000_000_000i64;
    assert!(evaluate_gtask_condition(&exp_cond, &store, &ctx));

    // JunGong
    let jungong_cond = make_cond(19, "JunGong", ["800000", "", "", "", "", ""]);
    assert!(!evaluate_gtask_condition(&jungong_cond, &store, &ctx));
    ctx.jun_gong = 800_000;
    assert!(evaluate_gtask_condition(&jungong_cond, &store, &ctx));

    // CheckPlayerRoute
    let route_cond = make_cond(20, "CheckPlayerRoute", ["4", "", "", "", "", ""]);
    assert!(!evaluate_gtask_condition(&route_cond, &store, &ctx));
    ctx.route_id = 4;
    assert!(evaluate_gtask_condition(&route_cond, &store, &ctx));

    // Script & ExTask always return false (server-authoritative)
    assert!(!evaluate_gtask_condition(
        &make_cond(21, "Script", ["", "", "", "", "", "Server check"]),
        &store,
        &ctx
    ));
    assert!(!evaluate_gtask_condition(
        &make_cond(22, "ExTask", ["", "", "", "", "", ""]),
        &store,
        &ctx
    ));

    // Projection moves quest from cannot_receive (level_blocked: false) to can_receive
    let mut catalog = QuestCatalog::default();
    catalog.parse_gtask_main_bytes(
        b"Task_ID\tTask_Name\tTask_Flag\tFrom_Npc\tTo_Npc\tEx_Condition\tFinish_Condition\tTask_Action\tTask_Prize\tCan_Cancel\tSkip_Task\r\n\
          50\tGather Herbs\t1\tGu Mo\tGu Mo\t101;102\t\t\t\t1\t\r\n",
    );
    catalog.parse_gtask_condition_bytes(
        b"Condition_ID\tType\tValue_1\tValue_2\tValue_3\tValue_4\tValue_5\tValue_6\tRemark\r\n\
          101\tItem\t2\t1\t30001\t2\tHerb\t\t\r\n\
          102\tTv\t250\t5\t3\t\t\t\t\r\n",
    );

    let proj_store = QuestStore::default();
    let blocked_view = proj_store
        .project_acceptable_quests_with_context(&catalog, &PlayerConditionContext::with_level(50));
    assert!(blocked_view.can_receive.is_empty());
    assert_eq!(blocked_view.cannot_receive.len(), 1);
    assert_eq!(blocked_view.cannot_receive[0].task_id, 50);
    assert!(!blocked_view.cannot_receive[0].level_blocked);
    assert!(!blocked_view.cannot_receive[0].can_accept);

    // Backwards-compatible wrapper yields the same blocked result when only level is supplied
    let wrapper_view = proj_store.project_acceptable_quests(&catalog, 50);
    assert_eq!(wrapper_view.can_receive.len(), 0);
    assert_eq!(wrapper_view.cannot_receive.len(), 1);

    // Satisfying both Item and Tv moves quest 50 into can_receive
    let mut ready_store = QuestStore::default();
    ready_store.set_task_value(250, 5);
    let mut ready_ctx = PlayerConditionContext::with_level(50);
    ready_ctx.item_counts.insert((2, 1, 30001), 2);
    let ready_view = ready_store.project_acceptable_quests_with_context(&catalog, &ready_ctx);
    assert_eq!(ready_view.can_receive.len(), 1);
    assert_eq!(ready_view.can_receive[0].task_id, 50);
    assert!(ready_view.can_receive[0].can_accept);
    assert!(ready_view.cannot_receive.is_empty());
}

#[test]
fn gtask_dialog_exposes_finish_talk_and_all_get_talk_pages() {
    let mut catalog = QuestCatalog::default();
    catalog.parse_gtask_dialog_bytes(
        b"Task_ID\tdialog_diff\tdialog_1\tdialog_2\tdialog_3\tDescription\r\n\
          10\tget_talk\tPage 1\tPage 2\tPage 3\tQuest desc\r\n\
          10\tfinish_talk\tDone 1\tDone 2\t\t\r\n",
    );

    assert_eq!(
        catalog.gtask_get_talk_pages(10),
        &[
            "Page 1".to_string(),
            "Page 2".to_string(),
            "Page 3".to_string()
        ]
    );
    assert_eq!(
        catalog.gtask_finish_talk(10),
        &["Done 1".to_string(), "Done 2".to_string()]
    );
    assert!(catalog.gtask_get_talk_pages(999).is_empty());
    assert!(catalog.gtask_finish_talk(999).is_empty());
}

#[test]
fn config_tables_parse_synthetic_and_skip_comment_legend_rows() {
    let mut tables = QuestConfigTables::default();
    tables.monthly_goals.parse_bytes(
        b"TaskIndex\tTaskType\tTitle\tTaskDes\tIsGet\tIsFinished\tIsAwarded\tNeedRoom\tAward1\r\n\
          // comment row\t\t\t\t\t\t\t\t\r\n\
          \t\t\t\t\t\t\t\t\r\n\
          101\t2\tDaily Hunt\tDefeat 10 wolves\tget_101\tfin_101\tawd_101\t1\tGold\r\n",
    );
    assert_eq!(tables.monthly_goals.len(), 1);
    assert!(!tables.monthly_goals.is_empty());
    let mg = tables.monthly_goals.get(101).unwrap();
    assert_eq!(mg.task_type, 2);
    assert_eq!(mg.title, "Daily Hunt");
    assert_eq!(mg.need_room, 1);
    assert_eq!(mg.award1, "Gold");

    tables.activity_conditions.parse_bytes(
        b"ID\tConditionDes\tComment\tType\tValue1\tValue2\tValue3\tValue4\tValue5\r\n\
          Legend\tignored\tignored\t0\t\t\t\t\t\r\n\
          \t\t\t\t\t\t\t\t\r\n\
          7\tReach Lv 60\tCheck level\t3\t60\t1\t2\t3\t4\r\n",
    );
    assert_eq!(tables.activity_conditions.len(), 1);
    let ac = tables.activity_conditions.get(7).unwrap();
    assert_eq!(ac.kind, 3);
    assert_eq!(ac.description, "Reach Lv 60");
    assert_eq!(ac.values, ["60", "1", "2", "3", "4"]);

    tables.pop.parse_family_bytes(
        b"ID\tName\tMother\r\n\
          note\tignore\t0\r\n\
          1\tRoot\t0\r\n\
          2\tChild\t1\r\n",
    );
    tables.pop.parse_data_bytes(
        b"ID\tTaskID\tName\tMother\tRwxxxx\r\n\
          \t\t\t\t\r\n\
          1\t3281\tFirst Pop\t2\t3281 start\r\n",
    );
    assert_eq!(tables.pop.family_count(), 2);
    assert_eq!(tables.pop.entry_count(), 1);
    assert_eq!(tables.pop.family(2).unwrap().mother_id, 1);
    assert_eq!(tables.pop.entry(1).unwrap().script_key, "3281 start");

    tables.large_msg.parse_bytes(
        b"msg_id\tpre_msg_id\tnext_msg_id\tmsg_info\r\n\
          header-note\t0\t0\tskip\r\n\
          3\t0\t4\tHello chain\r\n\
          4\t3\t0\tNext page\r\n",
    );
    assert_eq!(tables.large_msg.len(), 2);
    assert_eq!(tables.large_msg.get(3).unwrap().next_msg_id, 4);
    assert_eq!(tables.large_msg.get(4).unwrap().pre_msg_id, 3);
    assert_eq!(tables.large_msg.get(4).unwrap().msg_info, "Next page");
}

#[test]
fn real_pak_archives_load_trigger_tables_and_config_tables_with_exact_counts() {
    let Some(vfs) = open_real_vfs() else {
        eprintln!("skipping real PAK verification: client directory not found");
        return;
    };

    let triggers = QuestTriggerTables::from_vfs(&vfs).expect("load trigger tables");
    assert!(triggers.command_count() > 0);
    assert!(triggers.kill_count() > 0);
    assert!(triggers.log_count() > 0);
    assert!(triggers.rect_count() > 0);
    assert!(triggers.time_count() > 0);

    let cfg = QuestConfigTables::from_vfs(&vfs).expect("load config tables");
    assert_eq!(cfg.monthly_goals.len(), 120);
    assert_eq!(cfg.activity_conditions.len(), 537);
    assert_eq!(cfg.pop.family_count(), 2);
    assert_eq!(cfg.pop.entry_count(), 7);
    assert_eq!(cfg.pop.family(2).unwrap().mother_id, 1);
    assert_eq!(cfg.pop.entry(1).unwrap().mother_id, 2);
    assert_eq!(cfg.large_msg.len(), 10);
    assert_eq!(cfg.large_msg.get(3).unwrap().next_msg_id, 4);
}

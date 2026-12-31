use jx2_quest::{
    MainEventDef, QuestCatalog, QuestEntryView, QuestFamily, QuestStatus, QuestStepProgress,
    QuestStore, TaskClearPeriod, TaskWriteResult,
};

fn base_entry(
    family: QuestFamily,
    quest_id: u32,
    task_value_id: Option<u16>,
    title: &str,
    status: QuestStatus,
    step: Option<QuestStepProgress>,
) -> QuestEntryView {
    QuestEntryView {
        family,
        quest_id,
        task_value_id,
        title: title.to_string(),
        description: String::new(),
        hint: String::new(),
        prize_text: String::new(),
        action_point: None,
        can_cancel: false,
        live_progress: Vec::new(),
        status,
        step,
        steps: Vec::new(),
    }
}

#[test]
fn task_values_ignore_out_of_range_and_zero_clears() {
    let mut store = QuestStore::default();
    let mut catalog = QuestCatalog::default();
    catalog.insert_main_event(
        0,
        MainEventDef {
            title: "MAIN 0".to_string(),
            finish_step: 1,
        },
    );

    store.set_task_value(0x1_0000, 5);
    assert!(store.project(&catalog).entries.is_empty());

    store.set_task_value(7, 2);
    assert_eq!(store.task_value(7), 2);
    store.set_task_value(7, 0);
    assert_eq!(store.task_value(7), 0);
}

#[test]
fn main_event_requires_catalog_and_skips_excluded_range() {
    let mut store = QuestStore::default();
    let mut catalog = QuestCatalog::default();
    catalog.insert_main_event(
        7,
        MainEventDef {
            title: "MAIN 7".to_string(),
            finish_step: 3,
        },
    );
    catalog.insert_main_event(
        337,
        MainEventDef {
            title: "EXCLUDED 337".to_string(),
            finish_step: 2,
        },
    );

    store.set_task_value(7, 1);
    store.set_task_value(337, 1);
    store.set_task_value(9, 4);

    let view = store.project(&catalog);
    assert_eq!(
        view.entries,
        vec![base_entry(
            QuestFamily::MainEvent,
            7,
            Some(7),
            "MAIN 7",
            QuestStatus::InProgress,
            Some(QuestStepProgress {
                current: 1,
                finish: 3,
            }),
        )]
    );

    store.set_task_value(7, 3);
    let view = store.project(&catalog);
    assert_eq!(view.entries.len(), 1);
    assert_eq!(view.entries[0].status, QuestStatus::Completed);
    assert_eq!(
        view.entries[0].step,
        Some(QuestStepProgress {
            current: 3,
            finish: 3,
        })
    );
}

#[test]
fn sub_event_unpacks_two_bit_slots() {
    let mut store = QuestStore::default();
    let mut catalog = QuestCatalog::default();
    catalog.insert_sub_event(0x803, "SUB 803".to_string());
    catalog.insert_sub_event(0x812, "SUB 812".to_string());

    store.set_task_value(0x803, (1 << 30) | 2);

    let view = store.project(&catalog);
    assert_eq!(
        view.entries,
        vec![
            base_entry(
                QuestFamily::SubEvent,
                0x803,
                Some(0x803),
                "SUB 803",
                QuestStatus::Active,
                None,
            ),
            base_entry(
                QuestFamily::SubEvent,
                0x812,
                Some(0x803),
                "SUB 812",
                QuestStatus::Active,
                None,
            ),
        ]
    );
}

#[test]
fn repeatable_respects_capacity() {
    let mut store = QuestStore::default();
    let catalog = QuestCatalog::default();

    store.set_task_value(337, 9);
    store.set_task_value(341, 9);
    store.set_task_value(300, 1);

    let view = store.project(&catalog);
    assert_eq!(
        view.entries,
        vec![base_entry(
            QuestFamily::Repeatable,
            337,
            Some(337),
            "Nhiệm vụ tuần hoàn #1",
            QuestStatus::Active,
            None,
        )]
    );

    store.set_task_value(337, 0);
    store.set_task_value(345, 9);

    let view = store.project(&catalog);
    assert_eq!(
        view.entries,
        vec![
            base_entry(
                QuestFamily::Repeatable,
                341,
                Some(341),
                "Nhiệm vụ tuần hoàn #2",
                QuestStatus::Active,
                None,
            ),
            base_entry(
                QuestFamily::Repeatable,
                345,
                Some(345),
                "Nhiệm vụ tuần hoàn #3",
                QuestStatus::Active,
                None,
            ),
        ]
    );
}

#[test]
fn gtask_state_toggles_and_bounds() {
    let mut store = QuestStore::default();
    let catalog = QuestCatalog::default();

    store.set_gtask_state(2, 5, 1);
    store.set_gtask_state(2, 0, 1);
    store.set_gtask_state(2, 1024, 1);

    let view = store.project(&catalog);
    assert_eq!(
        view.entries,
        vec![base_entry(
            QuestFamily::GTask,
            2053,
            None,
            "TASK 2-5",
            QuestStatus::Active,
            None,
        )]
    );

    store.set_gtask_state(2, 5, 0);
    assert!(store.project(&catalog).entries.is_empty());
}

#[test]
fn gtask_live_progress_is_isolated_and_pruned_on_deactivate() {
    let mut catalog = QuestCatalog::default();
    catalog.parse_gtask_main_bytes(
        b"Task_Name\tTask_ID\tFinish_Condition\tCancel_Task\r\n\
          Comment\tComment\t\t\r\n\
          Wolf Hunt\t2\t40001\t1\r\n\
          Boar Hunt\t5\t40002\t1\r\n",
    );
    catalog.parse_gtask_condition_bytes(
        b"Condition_ID\tType\tValue_1\tValue_2\tValue_3\tValue_4\tValue_5\tValue_6\r\n\
          40001\tKiller\tGrey Wolf\t5\t\t\t\tDefeat %d/5 Grey Wolf\r\n\
          40002\tKiller\tWild Boar\t3\t\t\t\tDefeat %d/3 Wild Boar\r\n",
    );

    let mut store = QuestStore::default();
    store.set_gtask_state(0, 2, 1);
    store.set_gtask_state(0, 5, 1);

    // Unmatched target must not contaminate any active GTask.
    assert!(store.update_progress_text("Unrelated Bandit 5/5"));
    let after_unmatched = store.project(&catalog);
    assert!(after_unmatched.entries[0].live_progress.is_empty());
    assert_eq!(after_unmatched.entries[0].status, QuestStatus::Active);
    assert!(after_unmatched.entries[1].live_progress.is_empty());
    assert_eq!(after_unmatched.entries[1].status, QuestStatus::Active);

    // Matching progress attaches ONLY to GTask 2, not GTask 5.
    assert!(store.update_target_progress("Grey Wolf", 5, 5));
    let after_match = store.project(&catalog);
    assert_eq!(after_match.entries[0].quest_id, 2);
    assert_eq!(after_match.entries[0].status, QuestStatus::Completed);
    assert_eq!(after_match.entries[0].live_progress.len(), 1);
    assert_eq!(after_match.entries[1].quest_id, 5);
    assert_eq!(after_match.entries[1].status, QuestStatus::Active);
    assert!(after_match.entries[1].live_progress.is_empty());

    // Deactivating GTask 2 must NOT leak its 5/5 progress onto remaining GTask 5.
    store.set_gtask_state(0, 2, 0);
    store.prune_unmatched_progress(&catalog);
    let after_deactivate = store.project(&catalog);
    assert_eq!(after_deactivate.entries.len(), 1);
    assert_eq!(after_deactivate.entries[0].quest_id, 5);
    assert_eq!(after_deactivate.entries[0].status, QuestStatus::Active);
    assert!(after_deactivate.entries[0].live_progress.is_empty());

    // Re-accepting GTask 2 starts clean with no stale 5/5 progress.
    store.set_gtask_state(0, 2, 1);
    let after_reaccept = store.project(&catalog);
    let gtask2 = after_reaccept
        .entries
        .iter()
        .find(|e| e.quest_id == 2)
        .expect("re-accepted GTask 2");
    assert_eq!(gtask2.status, QuestStatus::Active);
    assert!(gtask2.live_progress.is_empty());
}

#[test]
fn repeatable_resolves_catalog_metadata_and_hint() {
    let mut catalog = QuestCatalog::default();
    catalog.parse_task_event_bytes(
        b"EventID\tCanShare\tEventText\r\n\
          3\t1\tColliding Event 3\r\n\
          201\t1\tRabbit Hunt Event\r\n",
    );
    catalog.parse_random_task_kill_bytes(
        b"TaskID\tKillNpc\tKillNum\tValue\tEventID\tMapID\tTaskText\r\n\
          ID\tName\tNum\tVal\tEvt\tMap\tDesc\r\n\
          1\t10 Wild Rabbits\t10\t500\t201\t304\tDefeat 10 wild rabbits outside town.\r\n\
          2\t\t5\t200\t\t304\t\r\n",
    );
    catalog.parse_task_info_bytes(
        b"Index\tLevel\tTaskID\tTaskValue\tTaskInfo\r\n\
          1\t10\t337\t3\tTalk to Bao Xiaotian after hunting.\r\n",
    );

    let mut store = QuestStore::default();
    store.set_task_value(300, 3);
    store.set_task_value(337, 3); // type = Kill
    store.set_task_value(338, 1); // task_id = 1
    store.set_task_value(341, 201); // event_id fallback when no random task matches
    store.set_task_value(345, 3); // type = Kill
    store.set_task_value(346, 2); // task_id = 2 with no event_id must not collide with EventID=3

    let view = store.project(&catalog);
    assert_eq!(view.entries.len(), 3);
    assert_eq!(view.entries[0].title, "10 Wild Rabbits");
    assert_eq!(
        view.entries[0].description,
        "Defeat 10 wild rabbits outside town."
    );
    assert_eq!(view.entries[0].hint, "Talk to Bao Xiaotian after hunting.");
    assert_eq!(view.entries[1].title, "Rabbit Hunt Event");
    assert_eq!(view.entries[1].description, "Rabbit Hunt Event");
    assert_eq!(view.entries[2].title, "Nhiệm vụ tuần hoàn #3");
    assert_eq!(view.entries[2].description, "");
}

#[test]
fn main_event_finish_step_zero_remains_in_progress_until_resolved() {
    let mut catalog = QuestCatalog::default();
    catalog.parse_main_event_desc_bytes(
        b"EventID\tEventName\tEventDesc\r\n\
          10\tZero Finish Event\tDesc\r\n",
    );
    let mut store = QuestStore::default();
    store.set_task_value(10, 2);
    assert_eq!(
        store.project(&catalog).entries[0].status,
        QuestStatus::InProgress
    );

    // Loading task_info resolves finish_step = 4 without overwriting explicit finish_step.
    catalog.parse_task_info_bytes(
        b"Index\tLevel\tTaskID\tTaskValue\tTaskInfo\r\n\
          1\t1\t10\t2\tStep 2\r\n\
          2\t1\t10\t4\tStep 4\r\n",
    );
    assert_eq!(catalog.main_event(10).unwrap().finish_step, 4);
    assert_eq!(
        store.project(&catalog).entries[0].status,
        QuestStatus::InProgress
    );
    store.set_task_value(10, 4);
    assert_eq!(
        store.project(&catalog).entries[0].status,
        QuestStatus::Completed
    );
}

#[test]
fn task_id_status_checks_access_client_modify_clear_and_recycle() {
    let mut catalog = QuestCatalog::default();
    catalog.parse_taskid_status_bytes(
        b"TaskId\tRecycleVersion\tAccessCode\tClientModify\tClearFlag\t_belong_system\t_remark\r\n\
          100\t0\t7\t0\t1\tdaily\tServer only daily\r\n\
          101\t3\t7\t1\t2\tweekly\tClient allowed weekly\r\n\
          102\t5\t0\t0\t3\tmonthly\tMonthly recycle v5\r\n",
    );

    let mut store = QuestStore::default();
    assert_eq!(
        store.set_task_value_checked(&catalog, 0x1_0000, 1, 0, false),
        TaskWriteResult::OutOfRange
    );
    assert_eq!(
        store.set_task_value_checked(&catalog, 100, 5, 99, false),
        TaskWriteResult::AccessDenied
    );
    assert_eq!(
        store.set_task_value_checked(&catalog, 100, 5, 7, true),
        TaskWriteResult::ClientModifyForbidden
    );
    assert_eq!(
        store.set_task_value_checked(&catalog, 100, 5, 7, false),
        TaskWriteResult::Applied {
            sync_to_server: false
        }
    );
    assert_eq!(
        store.set_task_value_checked(&catalog, 101, 9, 7, true),
        TaskWriteResult::Applied {
            sync_to_server: true
        }
    );
    assert_eq!(
        store.set_task_value_checked(&catalog, 102, 11, 0, false),
        TaskWriteResult::Applied {
            sync_to_server: false
        }
    );

    assert_eq!(store.clear_by_period(&catalog, TaskClearPeriod::Daily), 1);
    assert_eq!(store.task_value(100), 0);
    assert_eq!(store.task_value(101), 9);

    assert_eq!(store.apply_recycle_version(&catalog, 3), 1);
    assert_eq!(store.task_value(101), 9);
    assert_eq!(store.task_value(102), 0);

    assert_eq!(store.clear_by_period(&catalog, TaskClearPeriod::Weekly), 1);
    assert_eq!(store.task_value(101), 0);

    assert_eq!(
        store.set_task_value_checked(&catalog, 102, 11, 0, false),
        TaskWriteResult::Applied {
            sync_to_server: false
        }
    );
    assert_eq!(store.clear_by_period(&catalog, TaskClearPeriod::Monthly), 1);
    assert_eq!(store.task_value(102), 0);
}

#[test]
fn project_acceptable_quests_splits_by_level_and_builds_f11_tree() {
    let mut catalog = QuestCatalog::default();
    catalog.parse_f11_left_bytes(
        b"ID\tName\tMother\tChildren\tValue\t\tRemark\r\n\
          1\tMain Story\t0\t\t\t\tRoot\r\n\
          2\tBeginner\t1\t\t\t\tChild\r\n",
    );
    catalog.parse_f11_right_bytes(
        b"Task_ID\tMotherID\tTask_Target\tTask_Describe\tPrize_ID\tLevel\tTop\tValue2\tRemark\r\n\
          10\t2\tTalk to Elder\tLevel 10 task\t\t10\t0\t\t\r\n\
          11\t2\tSlay Boss\tLevel 50 task\t\t50\t0\t\t\r\n",
    );
    catalog.parse_gtask_main_bytes(
        b"Task_Name\tTask_ID\tFrom_NPC\tTo_NPC\r\n\
          Intro\t10\tElder\tElder\r\n\
          Challenge\t11\tGeneral\tGeneral\r\n",
    );

    let mut store = QuestStore::default();
    let low = store.project_acceptable_quests(&catalog, 20);
    assert_eq!(low.categories.len(), 1);
    assert_eq!(low.categories[0].children.len(), 1);
    assert_eq!(low.can_receive.len(), 1);
    assert_eq!(low.can_receive[0].task_id, 10);
    assert_eq!(low.cannot_receive.len(), 1);
    assert_eq!(low.cannot_receive[0].task_id, 11);
    assert!(low.cannot_receive[0].level_blocked);

    // Accepting 10 removes it from acceptable list.
    store.set_gtask_state(0, 10, 1);
    let after_accept = store.project_acceptable_quests(&catalog, 60);
    assert_eq!(after_accept.can_receive.len(), 1);
    assert_eq!(after_accept.can_receive[0].task_id, 11);
    assert!(after_accept.cannot_receive.is_empty());
}

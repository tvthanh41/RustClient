use jx2_quest::{
    MainEventDef, QuestCatalog, QuestEntryView, QuestFamily, QuestStatus, QuestStepProgress,
    QuestStore,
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
            "REPEATABLE 1",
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
                "REPEATABLE 2",
                QuestStatus::Active,
                None,
            ),
            base_entry(
                QuestFamily::Repeatable,
                345,
                Some(345),
                "REPEATABLE 3",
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

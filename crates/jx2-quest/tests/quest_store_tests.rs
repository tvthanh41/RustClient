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

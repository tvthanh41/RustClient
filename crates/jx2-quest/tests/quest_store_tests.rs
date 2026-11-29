use jx2_quest::{
    MainEventDef, QuestCatalog, QuestEntryView, QuestFamily, QuestStatus, QuestStepProgress,
    QuestStore,
};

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
        vec![QuestEntryView {
            family: QuestFamily::MainEvent,
            quest_id: 7,
            task_value_id: Some(7),
            title: "MAIN 7".to_string(),
            status: QuestStatus::InProgress,
            step: Some(QuestStepProgress {
                current: 1,
                finish: 3,
            }),
        }]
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
            QuestEntryView {
                family: QuestFamily::SubEvent,
                quest_id: 0x803,
                task_value_id: Some(0x803),
                title: "SUB 803".to_string(),
                status: QuestStatus::Active,
                step: None,
            },
            QuestEntryView {
                family: QuestFamily::SubEvent,
                quest_id: 0x812,
                task_value_id: Some(0x803),
                title: "SUB 812".to_string(),
                status: QuestStatus::Active,
                step: None,
            },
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
        vec![QuestEntryView {
            family: QuestFamily::Repeatable,
            quest_id: 337,
            task_value_id: Some(337),
            title: "REPEATABLE 1".to_string(),
            status: QuestStatus::Active,
            step: None,
        }]
    );

    store.set_task_value(337, 0);
    store.set_task_value(345, 9);

    let view = store.project(&catalog);
    assert_eq!(
        view.entries,
        vec![
            QuestEntryView {
                family: QuestFamily::Repeatable,
                quest_id: 341,
                task_value_id: Some(341),
                title: "REPEATABLE 2".to_string(),
                status: QuestStatus::Active,
                step: None,
            },
            QuestEntryView {
                family: QuestFamily::Repeatable,
                quest_id: 345,
                task_value_id: Some(345),
                title: "REPEATABLE 3".to_string(),
                status: QuestStatus::Active,
                step: None,
            },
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
        vec![QuestEntryView {
            family: QuestFamily::GTask,
            quest_id: 2053,
            task_value_id: None,
            title: "TASK 2-5".to_string(),
            status: QuestStatus::Active,
            step: None,
        }]
    );

    store.set_gtask_state(2, 5, 0);
    assert!(store.project(&catalog).entries.is_empty());
}

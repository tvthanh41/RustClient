use std::collections::{BTreeMap, BTreeSet};

use crate::view::{QuestEntryView, QuestFamily, QuestLogView, QuestStatus, QuestStepProgress};

// See docs/evidence/quest-log-screen-contract.md §4.
const TASK_VALUE_SLOTS: u32 = 0x1_0000;
const MAIN_EVENT_MAX_ID: u16 = 2050;
const MAIN_EVENT_EXCLUDED_START: u16 = 301;
const MAIN_EVENT_EXCLUDED_END: u16 = 360;
const SUB_EVENT_WORD_START: u16 = 0x803;
const SUB_EVENT_WORD_END: u16 = 0x9f7;
const REPEATABLE_COUNT_ID: u16 = 300;
const REPEATABLE_BASES: [u16; 3] = [0x151, 0x155, 0x159];
const GTASK_SLOT_MIN: u32 = 1;
const GTASK_SLOT_MAX: u32 = 1023;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MainEventDef {
    pub title: String,
    pub finish_step: i32,
}

#[derive(Debug, Clone, Default)]
pub struct QuestCatalog {
    main_events: BTreeMap<u16, MainEventDef>,
    sub_events: BTreeMap<u32, String>,
}

impl QuestCatalog {
    pub fn insert_main_event(&mut self, event_id: u16, def: MainEventDef) {
        self.main_events.insert(event_id, def);
    }

    pub fn insert_sub_event(&mut self, expanded_id: u32, title: String) {
        self.sub_events.insert(expanded_id, title);
    }
}

#[derive(Debug, Clone, Default)]
pub struct QuestStore {
    task_values: BTreeMap<u16, i32>,
    gtask_active: BTreeSet<(u16, u16)>,
}

impl QuestStore {
    pub fn set_task_value(&mut self, task_id: u32, value: i32) {
        if task_id >= TASK_VALUE_SLOTS {
            return;
        }
        let key = task_id as u16;
        if value == 0 {
            self.task_values.remove(&key);
        } else {
            self.task_values.insert(key, value);
        }
    }

    #[must_use]
    pub fn task_value(&self, task_id: u16) -> i32 {
        self.task_values.get(&task_id).copied().unwrap_or(0)
    }

    pub fn set_gtask_state(&mut self, category: u16, slot_id: u32, state_flag: u16) {
        if !(GTASK_SLOT_MIN..=GTASK_SLOT_MAX).contains(&slot_id) {
            return;
        }
        let key = (category, slot_id as u16);
        if state_flag != 0 {
            self.gtask_active.insert(key);
        } else {
            self.gtask_active.remove(&key);
        }
    }

    pub fn clear(&mut self) {
        self.task_values.clear();
        self.gtask_active.clear();
    }

    #[must_use]
    pub fn project(&self, catalog: &QuestCatalog) -> QuestLogView {
        let mut entries = Vec::new();
        self.push_gtask_entries(&mut entries);
        self.push_main_event_entries(catalog, &mut entries);
        self.push_sub_event_entries(catalog, &mut entries);
        self.push_repeatable_entries(&mut entries);
        QuestLogView { entries }
    }

    fn push_gtask_entries(&self, entries: &mut Vec<QuestEntryView>) {
        for &(cat, slot) in &self.gtask_active {
            // TODO(FEAT-16-04): title from gtask_main.txt (U-2).
            let title = format!("TASK {cat}-{slot}");
            entries.push(QuestEntryView {
                family: QuestFamily::GTask,
                quest_id: (u32::from(cat) << 10) | u32::from(slot),
                task_value_id: None,
                title,
                status: QuestStatus::Active,
                step: None,
            });
        }
    }

    fn push_main_event_entries(&self, catalog: &QuestCatalog, entries: &mut Vec<QuestEntryView>) {
        for (&id, &v) in self.task_values.range(0..=MAIN_EVENT_MAX_ID) {
            if v == 0 || (MAIN_EVENT_EXCLUDED_START..=MAIN_EVENT_EXCLUDED_END).contains(&id) {
                continue;
            }
            let Some(def) = catalog.main_events.get(&id) else {
                continue;
            };
            let status = if v == def.finish_step {
                QuestStatus::Completed
            } else {
                QuestStatus::InProgress
            };
            entries.push(QuestEntryView {
                family: QuestFamily::MainEvent,
                quest_id: u32::from(id),
                task_value_id: Some(id),
                title: def.title.clone(),
                status,
                step: Some(QuestStepProgress {
                    current: v,
                    finish: def.finish_step,
                }),
            });
        }
    }

    fn push_sub_event_entries(&self, catalog: &QuestCatalog, entries: &mut Vec<QuestEntryView>) {
        for (&w, &v) in self
            .task_values
            .range(SUB_EVENT_WORD_START..=SUB_EVENT_WORD_END)
        {
            if v == 0 {
                continue;
            }
            for j in (0..16u32).rev() {
                let state = ((v as u32) >> (j * 2)) & 0x3;
                if state == 0 {
                    continue;
                }
                let expanded =
                    ((u32::from(w) - u32::from(SUB_EVENT_WORD_START)) << 4) + (16 - j) + 0x802;
                let Some(title) = catalog.sub_events.get(&expanded) else {
                    continue;
                };
                entries.push(QuestEntryView {
                    family: QuestFamily::SubEvent,
                    quest_id: expanded,
                    task_value_id: Some(w),
                    title: title.clone(),
                    status: QuestStatus::Active,
                    step: None,
                });
            }
        }
    }

    fn push_repeatable_entries(&self, entries: &mut Vec<QuestEntryView>) {
        let capacity = self.task_value(REPEATABLE_COUNT_ID).max(0) as usize
            + usize::from(self.task_value(0x159) != 0);
        let mut emitted = 0usize;
        for (n, &base) in REPEATABLE_BASES.iter().enumerate() {
            if emitted >= capacity {
                break;
            }
            if self.task_value(base) == 0 {
                continue;
            }
            entries.push(QuestEntryView {
                family: QuestFamily::Repeatable,
                quest_id: u32::from(base),
                task_value_id: Some(base),
                title: format!("REPEATABLE {}", n + 1),
                status: QuestStatus::Active,
                step: None,
            });
            emitted += 1;
        }
    }
}

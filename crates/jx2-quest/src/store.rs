use std::collections::{BTreeMap, BTreeSet};

use crate::catalog::QuestCatalog;
use crate::view::{QuestEntryView, QuestFamily, QuestLogView, QuestStatus, QuestStepProgress};

// See docs/evidence/quest-log-screen-contract.md §4 and quest-markers-and-crossmap-seam.md §1.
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
const GTASK_FINISHED_MAX_ID: u16 = 0x4d8;
const GTASK_FINISHED_BASE_SLOT: u16 = 3008;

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

    /// Tests GTask completion bitmask in `nSave[3008..=3047]` (`0x005475f0..0x0054769d`).
    #[must_use]
    pub fn is_gtask_finished(&self, gtask_id: u16) -> bool {
        if gtask_id == 0 || gtask_id > GTASK_FINISHED_MAX_ID {
            return false;
        }
        let quot = gtask_id / 31;
        let rem = gtask_id % 31;
        let (slot_off, bit) = if rem == 0 {
            (quot - 1, 30)
        } else {
            (quot, rem - 1)
        };
        let word = self.task_value(GTASK_FINISHED_BASE_SLOT + slot_off) as u32;
        ((word >> bit) & 1) != 0
    }

    pub fn clear(&mut self) {
        self.task_values.clear();
        self.gtask_active.clear();
    }

    #[must_use]
    pub fn project(&self, catalog: &QuestCatalog) -> QuestLogView {
        let mut entries = Vec::new();
        self.push_gtask_entries(catalog, &mut entries);
        self.push_main_event_entries(catalog, &mut entries);
        self.push_sub_event_entries(catalog, &mut entries);
        self.push_repeatable_entries(&mut entries);
        QuestLogView { entries }
    }

    fn push_gtask_entries(&self, catalog: &QuestCatalog, entries: &mut Vec<QuestEntryView>) {
        for &(cat, slot) in &self.gtask_active {
            let main = catalog.gtask_main(slot);
            let title = main
                .filter(|m| !m.name.is_empty())
                .map(|m| m.name.clone())
                .unwrap_or_else(|| format!("TASK {cat}-{slot}"));
            let description = catalog.gtask_description(slot);
            let hint = catalog.gtask_hint(slot);
            let prize_text = catalog.gtask_prize_summary(slot);
            let action_point = catalog
                .f11_right(slot)
                .and_then(|detail| detail.action_points.first().cloned());
            let can_cancel = main.is_some_and(|m| m.can_cancel);
            entries.push(QuestEntryView {
                family: QuestFamily::GTask,
                quest_id: (u32::from(cat) << 10) | u32::from(slot),
                task_value_id: None,
                title,
                description,
                hint,
                prize_text,
                action_point,
                can_cancel,
                live_progress: Vec::new(),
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
            let description = catalog.main_event_desc(id).unwrap_or_default().to_string();
            let hint = catalog
                .task_info(id, v)
                .map(|entry| entry.task_info.clone())
                .unwrap_or_default();
            entries.push(QuestEntryView {
                family: QuestFamily::MainEvent,
                quest_id: u32::from(id),
                task_value_id: Some(id),
                title: def.title.clone(),
                description,
                hint,
                prize_text: String::new(),
                action_point: None,
                can_cancel: false,
                live_progress: Vec::new(),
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
                let Some(sub) = catalog.sub_events.get(&expanded) else {
                    continue;
                };
                let description = if sub.event_id != 0 {
                    catalog
                        .main_event_desc(sub.event_id)
                        .unwrap_or_default()
                        .to_string()
                } else {
                    String::new()
                };
                entries.push(QuestEntryView {
                    family: QuestFamily::SubEvent,
                    quest_id: expanded,
                    task_value_id: Some(w),
                    title: sub.description.clone(),
                    description,
                    hint: String::new(),
                    prize_text: String::new(),
                    action_point: None,
                    can_cancel: false,
                    live_progress: Vec::new(),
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
                description: String::new(),
                hint: String::new(),
                prize_text: String::new(),
                action_point: None,
                can_cancel: false,
                live_progress: Vec::new(),
                status: QuestStatus::Active,
                step: None,
            });
            emitted += 1;
        }
    }
}

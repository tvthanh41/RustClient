use std::collections::BTreeMap;

use jx2_vfs::Vfs;

use crate::catalog::{load_optional_tab, parse_tcvn3_tab, trimmed_cell, QuestCatalogError};

// See docs/evidence/quest-triggers-and-bounty-automation-contract.md §5.3 & Addendum (2026-12-25).
pub const MONTHLY_GOALS_TASK_MAIN_PATH: &str = r"\settings\online\monthly_goals\task_main.txt";
pub const ACTIVITY_INTERFACE_CONDITION_PATH: &str =
    r"\settings\activity_interface\activity_interface_condition.txt";
pub const POP_FAMILY_PATH: &str = r"\settings\pop\pop_family.txt";
pub const POP_DATA_PATH: &str = r"\settings\pop\pop_data.txt";
pub const LARGE_MSG_INFO_PATH: &str = r"\settings\datacfg\large_msg_info.txt";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MonthlyGoalEntry {
    pub task_index: u32,
    pub task_type: i32,
    pub title: String,
    pub description: String,
    pub is_get: String,
    pub is_finished: String,
    pub is_awarded: String,
    pub need_room: i32,
    pub award1: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MonthlyGoalTable {
    entries: BTreeMap<u32, MonthlyGoalEntry>,
}

impl MonthlyGoalTable {
    pub fn parse_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(task_index) = doc
                .get_int_by_name(row, "TaskIndex")
                .and_then(|v| u32::try_from(v).ok())
            else {
                continue;
            };
            self.entries.insert(
                task_index,
                MonthlyGoalEntry {
                    task_index,
                    task_type: doc.get_int_default(row, "TaskType", 0),
                    title: trimmed_cell(&doc, row, "Title"),
                    description: trimmed_cell(&doc, row, "TaskDes"),
                    is_get: trimmed_cell(&doc, row, "IsGet"),
                    is_finished: trimmed_cell(&doc, row, "IsFinished"),
                    is_awarded: trimmed_cell(&doc, row, "IsAwarded"),
                    need_room: doc.get_int_default(row, "NeedRoom", 0),
                    award1: trimmed_cell(&doc, row, "Award1"),
                },
            );
        }
    }

    #[must_use]
    pub fn get(&self, id: u32) -> Option<&MonthlyGoalEntry> {
        self.entries.get(&id)
    }

    #[must_use]
    pub fn entries(&self) -> &BTreeMap<u32, MonthlyGoalEntry> {
        &self.entries
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActivityConditionEntry {
    pub id: u32,
    pub description: String,
    pub comment: String,
    pub kind: i32,
    pub values: [String; 5],
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActivityConditionTable {
    entries: BTreeMap<u32, ActivityConditionEntry>,
}

impl ActivityConditionTable {
    pub fn parse_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(id) = doc
                .get_int_by_name(row, "ID")
                .and_then(|v| u32::try_from(v).ok())
            else {
                continue;
            };
            self.entries.insert(
                id,
                ActivityConditionEntry {
                    id,
                    description: trimmed_cell(&doc, row, "ConditionDes"),
                    comment: trimmed_cell(&doc, row, "Comment"),
                    kind: doc.get_int_default(row, "Type", 0),
                    values: [
                        trimmed_cell(&doc, row, "Value1"),
                        trimmed_cell(&doc, row, "Value2"),
                        trimmed_cell(&doc, row, "Value3"),
                        trimmed_cell(&doc, row, "Value4"),
                        trimmed_cell(&doc, row, "Value5"),
                    ],
                },
            );
        }
    }

    #[must_use]
    pub fn get(&self, id: u32) -> Option<&ActivityConditionEntry> {
        self.entries.get(&id)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PopFamilyEntry {
    pub id: u32,
    pub name: String,
    pub mother_id: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PopDataEntry {
    pub id: u32,
    pub task_id: u32,
    pub name: String,
    pub mother_id: u32,
    pub script_key: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PopTable {
    families: BTreeMap<u32, PopFamilyEntry>,
    entries: BTreeMap<u32, PopDataEntry>,
}

impl PopTable {
    pub fn parse_family_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(id) = doc
                .get_int_by_name(row, "ID")
                .and_then(|v| u32::try_from(v).ok())
            else {
                continue;
            };
            self.families.insert(
                id,
                PopFamilyEntry {
                    id,
                    name: trimmed_cell(&doc, row, "Name"),
                    mother_id: doc
                        .get_int_by_name(row, "Mother")
                        .and_then(|v| u32::try_from(v).ok())
                        .unwrap_or(0),
                },
            );
        }
    }

    pub fn parse_data_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(id) = doc
                .get_int_by_name(row, "ID")
                .and_then(|v| u32::try_from(v).ok())
            else {
                continue;
            };
            self.entries.insert(
                id,
                PopDataEntry {
                    id,
                    task_id: doc
                        .get_int_by_name(row, "TaskID")
                        .and_then(|v| u32::try_from(v).ok())
                        .unwrap_or(0),
                    name: trimmed_cell(&doc, row, "Name"),
                    mother_id: doc
                        .get_int_by_name(row, "Mother")
                        .and_then(|v| u32::try_from(v).ok())
                        .unwrap_or(0),
                    script_key: trimmed_cell(&doc, row, "Rwxxxx"),
                },
            );
        }
    }

    #[must_use]
    pub fn family(&self, id: u32) -> Option<&PopFamilyEntry> {
        self.families.get(&id)
    }

    #[must_use]
    pub fn entry(&self, id: u32) -> Option<&PopDataEntry> {
        self.entries.get(&id)
    }

    #[must_use]
    pub fn family_count(&self) -> usize {
        self.families.len()
    }

    #[must_use]
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.families.is_empty() && self.entries.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LargeMsgEntry {
    pub msg_id: u32,
    pub pre_msg_id: u32,
    pub next_msg_id: u32,
    pub msg_info: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LargeMsgTable {
    entries: BTreeMap<u32, LargeMsgEntry>,
}

impl LargeMsgTable {
    pub fn parse_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(msg_id) = doc
                .get_int_by_name(row, "msg_id")
                .and_then(|v| u32::try_from(v).ok())
            else {
                continue;
            };
            self.entries.insert(
                msg_id,
                LargeMsgEntry {
                    msg_id,
                    pre_msg_id: doc
                        .get_int_by_name(row, "pre_msg_id")
                        .and_then(|v| u32::try_from(v).ok())
                        .unwrap_or(0),
                    next_msg_id: doc
                        .get_int_by_name(row, "next_msg_id")
                        .and_then(|v| u32::try_from(v).ok())
                        .unwrap_or(0),
                    msg_info: trimmed_cell(&doc, row, "msg_info"),
                },
            );
        }
    }

    #[must_use]
    pub fn get(&self, id: u32) -> Option<&LargeMsgEntry> {
        self.entries.get(&id)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

// TODO(FEAT-16-09-02): wire GameSession consumer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestConfigTables {
    pub monthly_goals: MonthlyGoalTable,
    pub activity_conditions: ActivityConditionTable,
    pub pop: PopTable,
    pub large_msg: LargeMsgTable,
}

impl QuestConfigTables {
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, QuestCatalogError> {
        let mut tables = Self::default();
        if let Some(bytes) = load_optional_tab(vfs, MONTHLY_GOALS_TASK_MAIN_PATH)? {
            tables.monthly_goals.parse_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, ACTIVITY_INTERFACE_CONDITION_PATH)? {
            tables.activity_conditions.parse_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, POP_FAMILY_PATH)? {
            tables.pop.parse_family_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, POP_DATA_PATH)? {
            tables.pop.parse_data_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, LARGE_MSG_INFO_PATH)? {
            tables.large_msg.parse_bytes(&bytes);
        }
        Ok(tables)
    }
}

use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};
use std::str::FromStr;

use jx2_data::{load_tab_bytes_from_vfs, tcvn3_to_utf8, DataError, TabDocument};
use jx2_vfs::{hash_bytes, Vfs, VfsError};

use crate::view::{QuestActionPoint, QuestCategoryNodeView};

// See docs/evidence/quest-markers-and-crossmap-seam.md §1 and Addendum (2026-12-04).
pub const MAIN_EVENT_DESC_PATH: &str = r"\ui\Common\task\MainEventDesc.txt";
pub const SUB_EVENT_DESC_PATH: &str = r"\ui\Common\task\SubEventDesc.txt";
pub const F11_LEFT_PATH: &str = r"\ui\Common\task\F11_left.txt";
pub const F11_RIGHT_PATH: &str = r"\ui\Common\task\F11_right.txt";
pub const GTASK_MAIN_PATH: &str = r"\settings\gtask\gtask_main.txt";
pub const GTASK_DIALOG_PATH: &str = r"\settings\gtask\gtask_dialog.txt";
pub const GTASK_CONDITION_PATH: &str = r"\settings\gtask\gtask_condition.txt";
pub const GTASK_PRIZE_PATH: &str = r"\settings\gtask\gtask_prize.txt";
pub const TASKID_STATUS_PATH: &str = r"\settings\player\taskid_status.txt";
pub const TASK_INFO_PATH: &str = r"\settings\task\task_info.txt";
pub const TASK_EVENT_PATH: &str = r"\settings\task\task_event.txt";
pub const RANDOM_TASK_KILL_PATH: &str = r"\settings\task\random\task_kill.txt";
pub const RANDOM_TASK_COLL_PATH: &str = r"\settings\task\random\task_coll.txt";
pub const RANDOM_TASK_TALK_PATH: &str = r"\settings\task\random\task_talk.txt";

pub const LEGACY_TASK_LIST_HASH: u32 = 0x2083_717d;
pub const LEGACY_TASK_STEP_MAP_HASH: u32 = 0xc9f6_f2c6;
pub const LEGACY_TASK_CHAIN_DESC_HASH: u32 = 0xc492_be12;

#[derive(Debug, thiserror::Error)]
pub enum QuestCatalogError {
    #[error("cannot load quest catalog table {path}: {source}")]
    Table {
        path: &'static str,
        #[source]
        source: DataError,
    },
    #[error("cannot load legacy quest table at hash {hash:#010x}: {source}")]
    LegacyTable {
        hash: u32,
        #[source]
        source: VfsError,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyTaskDef {
    pub task_id: u32,
    pub finish_step: i32,
    pub name: String,
    pub ini_gbk: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyTaskDetail {
    pub brief: String,
    pub steps: BTreeMap<i32, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatableChainDef {
    pub task_id: u32,
    pub name: String,
    pub brief: String,
    pub ini_gbk: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MainEventDef {
    pub title: String,
    pub finish_step: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubEventEntry {
    pub sub_task_id: u32,
    pub event_id: u16,
    pub description: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct F11CategoryNode {
    pub id: u32,
    pub name: String,
    pub mother_id: u32,
    pub children: String,
    pub value: String,
    pub remark: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct F11TaskDetail {
    pub task_id: u16,
    pub mother_id: u32,
    pub target: String,
    pub description: String,
    pub prize_id: String,
    pub level: i32,
    pub top: i32,
    pub value2: String,
    pub remark: String,
    pub action_points: Vec<QuestActionPoint>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GTaskMainEntry {
    pub task_id: u16,
    pub name: String,
    pub task_flag: i32,
    pub from_npc: String,
    pub to_npc: String,
    pub ex_conditions: Vec<u32>,
    pub finish_conditions: Vec<u32>,
    pub task_actions: Vec<u32>,
    pub task_prizes: Vec<u32>,
    pub can_cancel: bool,
    pub skip_task: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GTaskDialogEntry {
    pub task_id: u16,
    pub get_talk: Vec<String>,
    pub finish_talk: Vec<String>,
    pub description: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GTaskConditionEntry {
    pub condition_id: u32,
    pub kind: String,
    pub values: [String; 6],
    pub remark: String,
}

impl GTaskConditionEntry {
    /// Returns trimmed `Value_{index + 1}` cell from `gtask_condition.txt` (`0x0f584165`).
    #[must_use]
    pub fn value_str(&self, index: usize) -> &str {
        self.values.get(index).map_or("", |s| s.trim())
    }

    #[must_use]
    pub fn value_i32(&self, index: usize) -> i32 {
        self.value_str(index).parse::<i32>().unwrap_or(0)
    }

    #[must_use]
    pub fn value_i64(&self, index: usize) -> i64 {
        self.value_str(index).parse::<i64>().unwrap_or(0)
    }

    #[must_use]
    pub fn summary(&self) -> String {
        if !self.values[5].is_empty() {
            return self.values[5].clone();
        }
        match self.kind.as_str() {
            "Item" => {
                if !self.values[4].is_empty() {
                    if !self.values[3].is_empty() {
                        return format!("{} x{}", self.values[4], self.values[3]);
                    }
                    return self.values[4].clone();
                }
            }
            "Lv" if !self.values[0].is_empty() => {
                return format!("Lv >= {}", self.values[0]);
            }
            "Money" if !self.values[0].is_empty() => {
                return format!("Money >= {}", self.values[0]);
            }
            "Killer" if !self.values[0].is_empty() => {
                if !self.values[1].is_empty() {
                    return format!("{} x{}", self.values[0], self.values[1]);
                }
                return self.values[0].clone();
            }
            _ => {}
        }
        let non_empty: Vec<&str> = self
            .values
            .iter()
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .collect();
        if non_empty.is_empty() {
            self.kind.clone()
        } else {
            format!("{}: {}", self.kind, non_empty.join(", "))
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GTaskPrizeEntry {
    pub prize_id: u32,
    pub kind: String,
    pub values: [String; 6],
    pub remark: String,
}

impl GTaskPrizeEntry {
    #[must_use]
    pub fn summary(&self) -> String {
        match self.kind.as_str() {
            "Exp" if !self.values[0].is_empty() => format!("Exp {}", self.values[0]),
            "Money" if !self.values[0].is_empty() => format!("Money {}", self.values[0]),
            "Item" => {
                if !self.values[1].is_empty() {
                    self.values[1].clone()
                } else if !self.values[0].is_empty() {
                    format!("Item {}", self.values[0])
                } else {
                    self.kind.clone()
                }
            }
            _ => {
                let non_empty: Vec<&str> = self
                    .values
                    .iter()
                    .map(String::as_str)
                    .filter(|s| !s.is_empty())
                    .collect();
                if non_empty.is_empty() {
                    self.kind.clone()
                } else {
                    format!("{}: {}", self.kind, non_empty.join(", "))
                }
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskIdStatusEntry {
    pub task_id: u16,
    pub recycle_version: i32,
    pub access_code: i32,
    pub client_modify: i32,
    pub clear_flag: i32,
    pub belong_system: String,
    pub remark: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskInfoEntry {
    pub index: u32,
    pub level: i32,
    pub task_id: u16,
    pub task_value: i32,
    pub task_info: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskEventEntry {
    pub event_id: u32,
    pub can_share: bool,
    pub event_text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum RandomTaskKind {
    Talk = 1,
    Collect = 2,
    Kill = 3,
}

impl RandomTaskKind {
    #[must_use]
    pub const fn from_type_id(type_id: i32) -> Option<Self> {
        match type_id {
            1 => Some(Self::Talk),
            2 => Some(Self::Collect),
            3 => Some(Self::Kill),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandomTaskEntry {
    pub kind: RandomTaskKind,
    pub task_id: u32,
    pub title: String,
    pub task_text: String,
    pub event_id: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct QuestCatalog {
    pub(crate) main_events: BTreeMap<u16, MainEventDef>,
    main_event_descs: BTreeMap<u16, String>,
    explicit_finish_events: BTreeSet<u16>,
    legacy_task_defs: BTreeMap<u32, LegacyTaskDef>,
    legacy_task_steps: BTreeMap<(u16, i32), (u32, i32)>,
    legacy_task_details: BTreeMap<u32, LegacyTaskDetail>,
    repeatable_chains: BTreeMap<u32, RepeatableChainDef>,
    repeatable_node_briefs: BTreeMap<(u32, i32), String>,
    pub(crate) sub_events: BTreeMap<u32, SubEventEntry>,
    pub(crate) f11_left: BTreeMap<u32, F11CategoryNode>,
    pub(crate) f11_right: BTreeMap<u16, F11TaskDetail>,
    pub(crate) gtask_main: BTreeMap<u16, GTaskMainEntry>,
    gtask_dialog: BTreeMap<u16, GTaskDialogEntry>,
    gtask_condition: BTreeMap<u32, GTaskConditionEntry>,
    gtask_prize: BTreeMap<u32, GTaskPrizeEntry>,
    task_id_status: BTreeMap<u16, TaskIdStatusEntry>,
    task_infos: Vec<TaskInfoEntry>,
    task_events: BTreeMap<u32, TaskEventEntry>,
    random_tasks: BTreeMap<(u8, u32), RandomTaskEntry>,
}

impl QuestCatalog {
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, QuestCatalogError> {
        let mut catalog = Self::default();
        if let Some(bytes) = load_optional_tab(vfs, MAIN_EVENT_DESC_PATH)? {
            catalog.parse_main_event_desc_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, SUB_EVENT_DESC_PATH)? {
            catalog.parse_sub_event_desc_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, F11_LEFT_PATH)? {
            catalog.parse_f11_left_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, F11_RIGHT_PATH)? {
            catalog.parse_f11_right_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, GTASK_MAIN_PATH)? {
            catalog.parse_gtask_main_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, GTASK_DIALOG_PATH)? {
            catalog.parse_gtask_dialog_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, GTASK_CONDITION_PATH)? {
            catalog.parse_gtask_condition_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, GTASK_PRIZE_PATH)? {
            catalog.parse_gtask_prize_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, TASKID_STATUS_PATH)? {
            catalog.parse_taskid_status_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, TASK_INFO_PATH)? {
            catalog.parse_task_info_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, TASK_EVENT_PATH)? {
            catalog.parse_task_event_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, RANDOM_TASK_KILL_PATH)? {
            catalog.parse_random_task_kill_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, RANDOM_TASK_COLL_PATH)? {
            catalog.parse_random_task_coll_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, RANDOM_TASK_TALK_PATH)? {
            catalog.parse_random_task_talk_bytes(&bytes);
        }
        catalog.load_legacy_quest_tables(vfs)?;
        Ok(catalog)
    }

    fn load_legacy_quest_tables(&mut self, vfs: &Vfs) -> Result<(), QuestCatalogError> {
        if let Some(bytes) = load_optional_legacy_table(vfs, LEGACY_TASK_LIST_HASH)? {
            self.parse_legacy_task_list_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_legacy_table(vfs, LEGACY_TASK_STEP_MAP_HASH)? {
            self.parse_legacy_task_step_map_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_legacy_table(vfs, LEGACY_TASK_CHAIN_DESC_HASH)? {
            self.parse_repeatable_chain_desc_bytes(&bytes);
        }

        let task_files: Vec<_> = self
            .legacy_task_defs
            .values()
            .filter(|def| !def.ini_gbk.is_empty())
            .map(|def| (def.task_id, hash_task_subfile(&def.ini_gbk)))
            .collect();
        let chain_files: Vec<_> = self
            .repeatable_chains
            .values()
            .filter(|chain| !chain.ini_gbk.is_empty())
            .map(|chain| (chain.task_id, hash_task_subfile(&chain.ini_gbk)))
            .collect();
        let mut cached_files = BTreeMap::new();
        for (task_id, hash) in task_files {
            if let Some(bytes) = cached_legacy_table(vfs, &mut cached_files, hash)? {
                self.parse_legacy_task_detail_bytes(task_id, bytes);
            }
        }
        for (task_id, hash) in chain_files {
            if let Some(bytes) = cached_legacy_table(vfs, &mut cached_files, hash)? {
                self.parse_repeatable_node_brief_bytes(task_id, bytes);
            }
        }
        Ok(())
    }

    pub fn parse_legacy_task_list_bytes(&mut self, bytes: &[u8]) {
        let list: BTreeMap<_, _> = ini_section(bytes, b"List").collect();
        let count: u32 = ini_value(&list, "Count").unwrap_or(0);
        for index in 0..count {
            let Some(task_id) = ini_value(&list, &format!("{index}_TaskID")) else {
                continue;
            };
            self.legacy_task_defs.insert(
                task_id,
                LegacyTaskDef {
                    task_id,
                    finish_step: ini_value(&list, &format!("{index}_TaskFinishStep")).unwrap_or(0),
                    name: ini_text(&list, &format!("${index}_Name")),
                    ini_gbk: list
                        .get(format!("{index}_Ini").as_bytes())
                        .copied()
                        .unwrap_or_default()
                        .to_vec(),
                },
            );
        }
    }

    pub fn parse_legacy_task_step_map_bytes(&mut self, bytes: &[u8]) {
        for line in bytes.split(|&byte| byte == b'\n').skip(1) {
            let mut columns = line.split(|&byte| byte == b'\t');
            let (Some(var_id), Some(var_value), Some(task_id), Some(step_index)) = (
                columns.next().and_then(parse_ascii),
                columns.next().and_then(parse_ascii),
                columns.next().and_then(parse_ascii),
                columns.next().and_then(parse_ascii),
            ) else {
                continue;
            };
            self.legacy_task_steps
                .insert((var_id, var_value), (task_id, step_index));
        }
    }

    pub fn parse_legacy_task_detail_bytes(&mut self, task_id: u32, bytes: &[u8]) {
        let mut brief = String::new();
        let mut steps = BTreeMap::new();
        for (key, value) in ini_section(bytes, task_id.to_string().as_bytes()) {
            if key == b"$brief" {
                brief = decode_tcvn3_or_utf8(value);
            } else if let Some(index) = key.strip_prefix(b"$step_").and_then(parse_ascii) {
                steps.insert(index, decode_tcvn3_or_utf8(value));
            }
        }
        self.legacy_task_details
            .insert(task_id, LegacyTaskDetail { brief, steps });
    }

    pub fn parse_repeatable_chain_desc_bytes(&mut self, bytes: &[u8]) {
        let list: BTreeMap<_, _> = ini_section(bytes, b"List").collect();
        let count: u32 = ini_value(&list, "Count").unwrap_or(0);
        for index in 0..count {
            let Some(task_id) = ini_value(&list, &format!("{index}_TaskID")) else {
                continue;
            };
            self.repeatable_chains.insert(
                task_id,
                RepeatableChainDef {
                    task_id,
                    name: ini_text(&list, &format!("${task_id}_Name")),
                    brief: ini_text(&list, &format!("${task_id}_Brief")),
                    ini_gbk: list
                        .get(format!("{task_id}_Ini").as_bytes())
                        .copied()
                        .unwrap_or_default()
                        .to_vec(),
                },
            );
        }
    }

    pub fn parse_repeatable_node_brief_bytes(&mut self, chain_task_id: u32, bytes: &[u8]) {
        for (key, value) in ini_section(bytes, b"TaskNodeBrief") {
            if let Some(node_id) = key.strip_prefix(b"$").and_then(parse_ascii) {
                self.repeatable_node_briefs
                    .insert((chain_task_id, node_id), decode_tcvn3_or_utf8(value));
            }
        }
    }

    pub fn legacy_task_step(&self, var_id: u16, var_value: i32) -> Option<(u32, i32)> {
        self.legacy_task_steps.get(&(var_id, var_value)).copied()
    }

    pub fn legacy_task_def(&self, task_id: u32) -> Option<&LegacyTaskDef> {
        self.legacy_task_defs.get(&task_id)
    }

    pub fn legacy_task_detail(&self, task_id: u32) -> Option<&LegacyTaskDetail> {
        self.legacy_task_details.get(&task_id)
    }

    pub fn repeatable_chain(&self, chain_task_id: u32) -> Option<&RepeatableChainDef> {
        self.repeatable_chains.get(&chain_task_id)
    }

    pub fn repeatable_node_brief(&self, chain_task_id: u32, node_id: i32) -> Option<&str> {
        self.repeatable_node_briefs
            .get(&(chain_task_id, node_id))
            .map(String::as_str)
    }

    pub fn insert_main_event(&mut self, event_id: u16, def: MainEventDef) {
        if def.finish_step > 0 {
            self.explicit_finish_events.insert(event_id);
        } else {
            self.explicit_finish_events.remove(&event_id);
        }
        self.main_events.insert(event_id, def);
    }

    pub fn insert_main_event_desc(&mut self, event_id: u16, description: String) {
        self.main_event_descs.insert(event_id, description);
    }

    pub fn insert_sub_event(&mut self, expanded_id: u32, title: String) {
        self.sub_events.insert(
            expanded_id,
            SubEventEntry {
                sub_task_id: expanded_id,
                event_id: 0,
                description: title,
            },
        );
    }

    pub fn parse_main_event_desc_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(event_id) = doc
                .get_int_by_name(row, "EventID")
                .and_then(|v| u16::try_from(v).ok())
            else {
                continue;
            };
            let title = trimmed_cell(&doc, row, "EventName");
            let desc = trimmed_cell(&doc, row, "EventDesc");
            let explicit_finish = doc.get_int_by_name(row, "FinishStep").filter(|&v| v > 0);
            if explicit_finish.is_some() {
                self.explicit_finish_events.insert(event_id);
            }
            self.main_events
                .entry(event_id)
                .and_modify(|e| {
                    if !title.is_empty() {
                        e.title.clone_from(&title);
                    }
                    if let Some(step) = explicit_finish {
                        e.finish_step = step;
                    }
                })
                .or_insert(MainEventDef {
                    title,
                    finish_step: explicit_finish.unwrap_or(0),
                });
            if !desc.is_empty() {
                self.main_event_descs.insert(event_id, desc);
            }
        }
        self.resolve_main_event_finish_steps();
    }

    pub fn parse_sub_event_desc_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(sub_task_id) = doc
                .get_int_by_name(row, "SubTask")
                .and_then(|v| u32::try_from(v).ok())
            else {
                continue;
            };
            let event_id = doc
                .get_int_by_name(row, "EventID")
                .and_then(|v| u16::try_from(v).ok())
                .unwrap_or(0);
            let description = trimmed_cell(&doc, row, "TaskDesc");
            self.sub_events.insert(
                sub_task_id,
                SubEventEntry {
                    sub_task_id,
                    event_id,
                    description,
                },
            );
        }
    }

    pub fn parse_f11_left_bytes(&mut self, bytes: &[u8]) {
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
            let mother_id = doc
                .get_int_by_name(row, "Mother")
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(0);
            self.f11_left.insert(
                id,
                F11CategoryNode {
                    id,
                    name: trimmed_cell(&doc, row, "Name"),
                    mother_id,
                    children: trimmed_cell(&doc, row, "Children"),
                    value: trimmed_cell(&doc, row, "Value"),
                    remark: trimmed_cell(&doc, row, "Remark"),
                },
            );
        }
    }

    pub fn parse_f11_right_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(task_id) = doc
                .get_int_by_name(row, "Task_ID")
                .and_then(|v| u16::try_from(v).ok())
            else {
                continue;
            };
            let target = trimmed_cell(&doc, row, "Task_Target");
            let description = trimmed_cell(&doc, row, "Task_Describe");
            let mut action_points = parse_action_points(&target);
            if action_points.is_empty() {
                action_points = parse_action_points(&description);
            }
            self.f11_right.insert(
                task_id,
                F11TaskDetail {
                    task_id,
                    mother_id: doc
                        .get_int_by_name(row, "MotherID")
                        .and_then(|v| u32::try_from(v).ok())
                        .unwrap_or(0),
                    target,
                    description,
                    prize_id: trimmed_cell(&doc, row, "Prize_ID"),
                    level: doc.get_int_default(row, "Level", 0),
                    top: doc.get_int_default(row, "Top", 0),
                    value2: trimmed_cell(&doc, row, "Value2"),
                    remark: trimmed_cell(&doc, row, "Remark"),
                    action_points,
                },
            );
        }
    }

    pub fn parse_gtask_main_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            // Comment row 2 in shipped gtask_main.txt has non-numeric Task_ID and is skipped cleanly.
            let Some(task_id) = doc
                .get_int_by_name(row, "Task_ID")
                .and_then(|v| u16::try_from(v).ok())
            else {
                continue;
            };
            let entry = GTaskMainEntry {
                task_id,
                name: trimmed_cell(&doc, row, "Task_Name"),
                task_flag: doc.get_int_default(row, "Task_Flag", 0),
                from_npc: trimmed_cell(&doc, row, "From_NPC"),
                to_npc: trimmed_cell(&doc, row, "To_NPC"),
                ex_conditions: parse_id_list(&trimmed_cell(&doc, row, "Ex_Condition")),
                finish_conditions: parse_id_list(&trimmed_cell(&doc, row, "Finish_Condition")),
                task_actions: parse_id_list(&trimmed_cell(&doc, row, "Task_Action")),
                task_prizes: parse_id_list(&trimmed_cell(&doc, row, "Task_Prize")),
                can_cancel: doc
                    .get_int_by_name(row, "Cancel_Task")
                    .is_some_and(|cost| cost >= 0),
                skip_task: trimmed_cell(&doc, row, "Skip_Task"),
            };
            self.gtask_main.insert(task_id, entry);
        }
    }

    pub fn parse_gtask_dialog_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        let dialog_cols: Vec<usize> = (0..doc.col_count())
            .filter(|&c| {
                doc.column_name(c)
                    .is_some_and(|name| name.starts_with("dialog_") && name != "dialog_diff")
            })
            .collect();
        for row in 0..doc.row_count() {
            let Some(task_id) = doc
                .get_int_by_name(row, "Task_ID")
                .and_then(|v| u16::try_from(v).ok())
            else {
                continue;
            };
            let diff = trimmed_cell(&doc, row, "dialog_diff");
            let desc_col = trimmed_cell(&doc, row, "Description");
            let lines: Vec<String> = dialog_cols
                .iter()
                .filter_map(|&c| doc.get_str(row, c).map(str::trim))
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .collect();

            let entry = self
                .gtask_dialog
                .entry(task_id)
                .or_insert_with(|| GTaskDialogEntry {
                    task_id,
                    ..Default::default()
                });
            if !desc_col.is_empty() {
                entry.description = desc_col;
            }
            if diff.eq_ignore_ascii_case("get_talk") {
                entry.get_talk.extend(lines);
            } else if diff.eq_ignore_ascii_case("finish_talk") {
                entry.finish_talk.extend(lines);
            } else if diff.eq_ignore_ascii_case("description") && !lines.is_empty() {
                entry.description = lines.join("\n");
            } else if entry.get_talk.is_empty() && !lines.is_empty() {
                entry.get_talk.extend(lines);
            }
        }
    }

    pub fn parse_gtask_condition_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(condition_id) = doc
                .get_int_by_name(row, "Condition_ID")
                .and_then(|v| u32::try_from(v).ok())
            else {
                continue;
            };
            self.gtask_condition.insert(
                condition_id,
                GTaskConditionEntry {
                    condition_id,
                    kind: trimmed_cell(&doc, row, "Type"),
                    values: [
                        trimmed_cell(&doc, row, "Value_1"),
                        trimmed_cell(&doc, row, "Value_2"),
                        trimmed_cell(&doc, row, "Value_3"),
                        trimmed_cell(&doc, row, "Value_4"),
                        trimmed_cell(&doc, row, "Value_5"),
                        trimmed_cell(&doc, row, "Value_6"),
                    ],
                    remark: trimmed_cell(&doc, row, "Remark"),
                },
            );
        }
    }

    pub fn parse_gtask_prize_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(prize_id) = doc
                .get_int_by_name(row, "Prize_ID")
                .and_then(|v| u32::try_from(v).ok())
            else {
                continue;
            };
            self.gtask_prize.insert(
                prize_id,
                GTaskPrizeEntry {
                    prize_id,
                    kind: trimmed_cell(&doc, row, "Type"),
                    values: [
                        trimmed_cell(&doc, row, "Value_1"),
                        trimmed_cell(&doc, row, "Value_2"),
                        trimmed_cell(&doc, row, "Value_3"),
                        trimmed_cell(&doc, row, "Value_4"),
                        trimmed_cell(&doc, row, "Value_5"),
                        trimmed_cell(&doc, row, "Value_6"),
                    ],
                    remark: trimmed_cell(&doc, row, "Remark"),
                },
            );
        }
    }

    pub fn parse_taskid_status_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(task_id) = doc
                .get_int_by_name(row, "TaskId")
                .and_then(|v| u16::try_from(v).ok())
            else {
                continue;
            };
            self.task_id_status.insert(
                task_id,
                TaskIdStatusEntry {
                    task_id,
                    recycle_version: doc.get_int_default(row, "RecycleVersion", 0),
                    access_code: doc.get_int_default(row, "AccessCode", 0),
                    client_modify: doc.get_int_default(row, "ClientModify", 0),
                    clear_flag: doc.get_int_default(row, "ClearFlag", 0),
                    belong_system: trimmed_cell(&doc, row, "_belong_system"),
                    remark: trimmed_cell(&doc, row, "_remark"),
                },
            );
        }
    }

    pub fn parse_task_info_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(index) = doc
                .get_int_by_name(row, "Index")
                .and_then(|v| u32::try_from(v).ok())
            else {
                continue;
            };
            let Some(task_id) = doc
                .get_int_by_name(row, "TaskID")
                .and_then(|v| u16::try_from(v).ok())
            else {
                continue;
            };
            self.task_infos.push(TaskInfoEntry {
                index,
                level: doc.get_int_default(row, "Level", 0),
                task_id,
                task_value: doc.get_int_default(row, "TaskValue", 0),
                task_info: trimmed_cell(&doc, row, "TaskInfo"),
            });
        }
        self.resolve_main_event_finish_steps();
    }

    fn resolve_main_event_finish_steps(&mut self) {
        for (&event_id, def) in &mut self.main_events {
            if self.explicit_finish_events.contains(&event_id) {
                continue;
            }
            if let Some(max_step) = self
                .task_infos
                .iter()
                .filter(|entry| entry.task_id == event_id && entry.task_value > 0)
                .map(|entry| entry.task_value)
                .max()
            {
                def.finish_step = def.finish_step.max(max_step);
            }
        }
    }

    pub fn parse_task_event_bytes(&mut self, bytes: &[u8]) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(event_id) = doc
                .get_int_by_name(row, "EventID")
                .and_then(|v| u32::try_from(v).ok())
            else {
                continue;
            };
            self.task_events.insert(
                event_id,
                TaskEventEntry {
                    event_id,
                    can_share: doc.get_int_default(row, "CanShare", 0) != 0,
                    event_text: trimmed_cell(&doc, row, "EventText"),
                },
            );
        }
    }

    pub fn parse_random_task_kill_bytes(&mut self, bytes: &[u8]) {
        self.parse_random_task_table(bytes, RandomTaskKind::Kill, "KillNpc");
    }

    pub fn parse_random_task_coll_bytes(&mut self, bytes: &[u8]) {
        self.parse_random_task_table(bytes, RandomTaskKind::Collect, "GoodsName");
    }

    pub fn parse_random_task_talk_bytes(&mut self, bytes: &[u8]) {
        self.parse_random_task_table(bytes, RandomTaskKind::Talk, "TalkNpc");
    }

    fn parse_random_task_table(&mut self, bytes: &[u8], kind: RandomTaskKind, title_col: &str) {
        let Ok(doc) = parse_tcvn3_tab(bytes) else {
            return;
        };
        for row in 0..doc.row_count() {
            let Some(task_id) = doc
                .get_int_by_name(row, "TaskID")
                .and_then(|v| u32::try_from(v).ok())
            else {
                continue;
            };
            let title = trimmed_cell(&doc, row, title_col);
            let task_text = trimmed_cell(&doc, row, "TaskText");
            let event_id = doc
                .get_int_by_name(row, "EventID")
                .and_then(|v| u32::try_from(v).ok())
                .filter(|&id| id > 0);
            self.random_tasks.insert(
                (kind as u8, task_id),
                RandomTaskEntry {
                    kind,
                    task_id,
                    title,
                    task_text,
                    event_id,
                },
            );
        }
    }

    #[must_use]
    pub fn main_event(&self, event_id: u16) -> Option<&MainEventDef> {
        self.main_events.get(&event_id)
    }

    #[must_use]
    pub fn main_event_desc(&self, event_id: u16) -> Option<&str> {
        self.main_event_descs.get(&event_id).map(String::as_str)
    }

    #[must_use]
    pub fn main_event_count(&self) -> usize {
        self.main_events.len()
    }

    #[must_use]
    pub fn sub_event(&self, expanded_id: u32) -> Option<&SubEventEntry> {
        self.sub_events.get(&expanded_id)
    }

    #[must_use]
    pub fn sub_event_count(&self) -> usize {
        self.sub_events.len()
    }

    #[must_use]
    pub fn f11_left(&self, id: u32) -> Option<&F11CategoryNode> {
        self.f11_left.get(&id)
    }

    #[must_use]
    pub fn f11_left_count(&self) -> usize {
        self.f11_left.len()
    }

    #[must_use]
    pub fn f11_right(&self, task_id: u16) -> Option<&F11TaskDetail> {
        self.f11_right.get(&task_id)
    }

    #[must_use]
    pub fn f11_right_count(&self) -> usize {
        self.f11_right.len()
    }

    #[must_use]
    pub fn gtask_main(&self, task_id: u16) -> Option<&GTaskMainEntry> {
        self.gtask_main.get(&task_id)
    }

    #[must_use]
    pub fn gtask_main_count(&self) -> usize {
        self.gtask_main.len()
    }

    #[must_use]
    pub fn gtask_dialog(&self, task_id: u16) -> Option<&GTaskDialogEntry> {
        self.gtask_dialog.get(&task_id)
    }

    #[must_use]
    pub fn gtask_dialog_count(&self) -> usize {
        self.gtask_dialog.len()
    }

    #[must_use]
    pub fn gtask_condition(&self, condition_id: u32) -> Option<&GTaskConditionEntry> {
        self.gtask_condition.get(&condition_id)
    }

    #[must_use]
    pub fn gtask_condition_count(&self) -> usize {
        self.gtask_condition.len()
    }

    #[must_use]
    pub fn gtask_prize(&self, prize_id: u32) -> Option<&GTaskPrizeEntry> {
        self.gtask_prize.get(&prize_id)
    }

    #[must_use]
    pub fn gtask_prize_count(&self) -> usize {
        self.gtask_prize.len()
    }

    #[must_use]
    pub fn task_id_status(&self, task_id: u16) -> Option<&TaskIdStatusEntry> {
        self.task_id_status.get(&task_id)
    }

    #[must_use]
    pub fn task_id_status_count(&self) -> usize {
        self.task_id_status.len()
    }

    #[must_use]
    pub fn task_infos(&self) -> &[TaskInfoEntry] {
        &self.task_infos
    }

    #[must_use]
    pub fn task_info(&self, task_id: u16, task_value: i32) -> Option<&TaskInfoEntry> {
        self.task_infos
            .iter()
            .find(|entry| entry.task_id == task_id && entry.task_value == task_value)
    }

    #[must_use]
    pub fn task_event(&self, event_id: u32) -> Option<&TaskEventEntry> {
        self.task_events.get(&event_id)
    }

    #[must_use]
    pub fn task_event_count(&self) -> usize {
        self.task_events.len()
    }

    #[must_use]
    pub fn random_task(&self, kind: RandomTaskKind, task_id: u32) -> Option<&RandomTaskEntry> {
        self.random_tasks.get(&(kind as u8, task_id))
    }

    #[must_use]
    pub fn random_task_count(&self) -> usize {
        self.random_tasks.len()
    }

    /// Builds the hierarchical `F11_left.txt` category tree rooted at `Mother == 0`.
    #[must_use]
    pub fn f11_left_tree(&self) -> Vec<QuestCategoryNodeView> {
        let mut by_mother: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (&id, node) in &self.f11_left {
            let mother = if node.mother_id == id || !self.f11_left.contains_key(&node.mother_id) {
                0
            } else {
                node.mother_id
            };
            by_mother.entry(mother).or_default().push(id);
        }
        let mut visited = BTreeSet::new();
        let mut roots = Vec::new();
        if let Some(root_ids) = by_mother.get(&0) {
            for &id in root_ids {
                if let Some(node) = self.build_f11_tree_node(id, &by_mother, &mut visited) {
                    roots.push(node);
                }
            }
        }
        roots
    }

    fn build_f11_tree_node(
        &self,
        id: u32,
        by_mother: &BTreeMap<u32, Vec<u32>>,
        visited: &mut BTreeSet<u32>,
    ) -> Option<QuestCategoryNodeView> {
        if !visited.insert(id) {
            return None;
        }
        let raw = self.f11_left.get(&id)?;
        let mut children = Vec::new();
        if let Some(child_ids) = by_mother.get(&id) {
            for &child_id in child_ids {
                if let Some(child) = self.build_f11_tree_node(child_id, by_mother, visited) {
                    children.push(child);
                }
            }
        }
        Some(QuestCategoryNodeView {
            id: raw.id,
            name: raw.name.clone(),
            mother_id: raw.mother_id,
            value: raw.value.clone(),
            remark: raw.remark.clone(),
            children,
        })
    }

    #[must_use]
    pub fn gtask_description(&self, task_id: u16) -> String {
        if let Some(dialog) = self.gtask_dialog.get(&task_id) {
            if !dialog.description.is_empty() {
                return dialog.description.clone();
            }
        }
        if let Some(detail) = self.f11_right.get(&task_id) {
            if !detail.description.is_empty() {
                return detail.description.clone();
            }
        }
        if let Some(dialog) = self.gtask_dialog.get(&task_id) {
            if let Some(first) = dialog.get_talk.first() {
                return first.clone();
            }
        }
        String::new()
    }

    /// Returns `finish_talk` pages from `gtask_dialog.txt` (`0x12ce973c`, loader `0x004c3ccb`).
    #[must_use]
    pub fn gtask_finish_talk(&self, task_id: u16) -> &[String] {
        self.gtask_dialog
            .get(&task_id)
            .map_or(&[], |d| d.finish_talk.as_slice())
    }

    /// Returns all `get_talk` pages (including `get_talk[1..]`) from `gtask_dialog.txt` (`0x12ce973c`).
    #[must_use]
    pub fn gtask_get_talk_pages(&self, task_id: u16) -> &[String] {
        self.gtask_dialog
            .get(&task_id)
            .map_or(&[], |d| d.get_talk.as_slice())
    }

    #[must_use]
    pub fn gtask_condition_summary(&self, task_id: u16) -> String {
        let Some(main) = self.gtask_main.get(&task_id) else {
            return String::new();
        };
        let parts: Vec<String> = main
            .finish_conditions
            .iter()
            .filter_map(|id| self.gtask_condition.get(id))
            .map(GTaskConditionEntry::summary)
            .filter(|s| !s.is_empty())
            .collect();
        parts.join("; ")
    }

    #[must_use]
    pub fn gtask_hint(&self, task_id: u16) -> String {
        if let Some(detail) = self.f11_right.get(&task_id) {
            if !detail.target.is_empty() {
                return detail.target.clone();
            }
        }
        self.gtask_condition_summary(task_id)
    }

    #[must_use]
    pub fn gtask_prize_summary(&self, task_id: u16) -> String {
        let Some(main) = self.gtask_main.get(&task_id) else {
            return String::new();
        };
        let parts: Vec<String> = main
            .task_prizes
            .iter()
            .filter_map(|id| self.gtask_prize.get(id))
            .map(GTaskPrizeEntry::summary)
            .filter(|s| !s.is_empty())
            .collect();
        parts.join("; ")
    }
}

/// Parses `<ActionPoint=NpcName,talk>DisplayText</ActionPoint>` links from F11 quest text.
#[must_use]
pub fn parse_action_points(text: &str) -> Vec<QuestActionPoint> {
    const OPEN_TAG: &str = "<ActionPoint=";
    const CLOSE_TAG: &str = "</ActionPoint>";

    let mut points = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(OPEN_TAG) {
        let after_open = &rest[start + OPEN_TAG.len()..];
        let Some(gt_idx) = after_open.find('>') else {
            break;
        };
        let header = &after_open[..gt_idx];
        let after_gt = &after_open[gt_idx + 1..];
        let Some(close_idx) = after_gt.find(CLOSE_TAG) else {
            break;
        };
        let display_text = after_gt[..close_idx].trim();
        let (npc_name, action) = match header.split_once(',') {
            Some((npc, act)) => (npc.trim(), act.trim()),
            None => (header.trim(), "talk"),
        };
        if !npc_name.is_empty() {
            points.push(QuestActionPoint {
                npc_name: npc_name.to_string(),
                action: if action.is_empty() {
                    "talk".to_string()
                } else {
                    action.to_string()
                },
                display_text: if display_text.is_empty() {
                    npc_name.to_string()
                } else {
                    display_text.to_string()
                },
            });
        }
        rest = &after_gt[close_idx + CLOSE_TAG.len()..];
    }
    points
}

fn load_optional_legacy_table(vfs: &Vfs, hash: u32) -> Result<Option<Vec<u8>>, QuestCatalogError> {
    match vfs.read_file_by_hash(hash) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(VfsError::FileNotFound(_)) => Ok(None),
        Err(source) => Err(QuestCatalogError::LegacyTable { hash, source }),
    }
}

fn cached_legacy_table<'a>(
    vfs: &Vfs,
    cache: &'a mut BTreeMap<u32, Option<Vec<u8>>>,
    hash: u32,
) -> Result<Option<&'a [u8]>, QuestCatalogError> {
    let bytes = match cache.entry(hash) {
        Entry::Occupied(entry) => entry.into_mut(),
        Entry::Vacant(entry) => entry.insert(load_optional_legacy_table(vfs, hash)?),
    };
    Ok(bytes.as_deref())
}

fn hash_task_subfile(ini_gbk: &[u8]) -> u32 {
    let mut path = b"\\ui\\common\\task\\".to_vec();
    path.extend(
        ini_gbk
            .iter()
            .copied()
            .skip_while(|&byte| matches!(byte, b'/' | b'\\')),
    );
    // The path hash normalizes forward slashes and ASCII case.
    hash_bytes(&path)
}

fn ini_section<'a>(
    bytes: &'a [u8],
    section: &'a [u8],
) -> impl Iterator<Item = (&'a [u8], &'a [u8])> {
    let mut in_section = false;
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    bytes.split(|&byte| byte == b'\n').filter_map(move |line| {
        let line = line.trim_ascii();
        if line.is_empty() || line.starts_with(b";") || line.starts_with(b"//") {
            return None;
        }
        if let Some(header) = line
            .strip_prefix(b"[")
            .and_then(|line| line.strip_suffix(b"]"))
        {
            in_section = header.trim_ascii().eq_ignore_ascii_case(section);
            return None;
        }
        if !in_section {
            return None;
        }
        let mut pair = line.splitn(2, |&byte| byte == b'=');
        Some((pair.next()?.trim_ascii(), pair.next()?.trim_ascii()))
    })
}

fn parse_ascii<T: FromStr>(value: &[u8]) -> Option<T> {
    std::str::from_utf8(value.trim_ascii()).ok()?.parse().ok()
}

fn ini_value<T: FromStr>(list: &BTreeMap<&[u8], &[u8]>, key: &str) -> Option<T> {
    parse_ascii(list.get(key.as_bytes())?)
}

fn ini_text(list: &BTreeMap<&[u8], &[u8]>, key: &str) -> String {
    decode_tcvn3_or_utf8(list.get(key.as_bytes()).copied().unwrap_or_default())
}

pub(crate) fn load_optional_tab(
    vfs: &Vfs,
    path: &'static str,
) -> Result<Option<Vec<u8>>, QuestCatalogError> {
    match load_tab_bytes_from_vfs(vfs, path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(DataError::FileNotFound(_)) => Ok(None),
        Err(source) => Err(QuestCatalogError::Table { path, source }),
    }
}

pub(crate) fn decode_tcvn3_or_utf8(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(utf8) => utf8.to_string(),
        Err(_) => tcvn3_to_utf8(bytes),
    }
}

pub(crate) fn parse_tcvn3_tab(bytes: &[u8]) -> Result<TabDocument, DataError> {
    let text = decode_tcvn3_or_utf8(bytes);
    TabDocument::parse(&text)
}

pub(crate) fn trimmed_cell(doc: &TabDocument, row: usize, col: &str) -> String {
    doc.get_str_by_name(row, col)
        .map(str::trim)
        .unwrap_or_default()
        .to_string()
}

fn parse_id_list(raw: &str) -> Vec<u32> {
    raw.split(['&', ';', ','])
        .filter_map(|part| part.trim().parse::<u32>().ok())
        .collect()
}

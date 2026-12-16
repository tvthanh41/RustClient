use std::collections::{BTreeMap, HashMap};

use jx2_data::{decode_text, load_tab_bytes_from_vfs, DataError, TabDocument};
use jx2_vfs::Vfs;

use crate::catalog::{load_optional_tab, parse_tcvn3_tab, trimmed_cell, QuestCatalogError};
use crate::store::QuestStore;

// See docs/evidence/quest-markers-and-crossmap-seam.md §3 (`0x0045c1a0..0x0045c802`).
pub const CLIENT_TRIGGER_PATH: &str = r"\settings\npcres\client_trigger.txt";
pub const CLIENT_TRIGGER_MAX_ROWS: usize = 8_500;
pub const QUEST_MARKER_ACCEPT_SFX_ID: u16 = 906;
pub const QUEST_MARKER_TURN_IN_SFX_ID: u16 = 907;

pub const TRIGGER_COMMAND_PATH: &str = r"\settings\trigger\command.txt";
pub const TRIGGER_KILL_PATH: &str = r"\settings\trigger\kill.txt";
pub const TRIGGER_LOG_PATH: &str = r"\settings\trigger\log.txt";
pub const TRIGGER_RECT_PATH: &str = r"\settings\trigger\rect.txt";
pub const TRIGGER_TIME_PATH: &str = r"\settings\trigger\time.txt";

const SUB_EVENT_WORD_START: i32 = 0x803;
const SUB_EVENT_WORD_END: i32 = 0x9f7;
const TASK_VALUE_SLOTS: i32 = 0x1_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcQuestMarker {
    Accept,
    TurnIn,
}

impl NpcQuestMarker {
    #[must_use]
    pub const fn sfx_id(self) -> u16 {
        match self {
            Self::Accept => QUEST_MARKER_ACCEPT_SFX_ID,
            Self::TurnIn => QUEST_MARKER_TURN_IN_SFX_ID,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlayerTriggerContext {
    pub level: i32,
    pub reputation: i32,
    pub exp: i64,
    pub money: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientTriggerRule {
    pub npc_name: String,
    pub level: i32,
    pub reputation: i32,
    pub exp: i64,
    pub money: i64,
    pub task_checks: [(i32, i32); 3],
    pub event_type: NpcQuestMarker,
}

#[derive(Debug, Clone, Default)]
pub struct ClientTriggerTable {
    rules_by_npc: HashMap<String, Vec<ClientTriggerRule>>,
    rule_count: usize,
}

impl ClientTriggerTable {
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, QuestCatalogError> {
        match load_tab_bytes_from_vfs(vfs, CLIENT_TRIGGER_PATH) {
            Ok(bytes) => Ok(Self::parse_bytes(&bytes)),
            Err(DataError::FileNotFound(_)) => Ok(Self::default()),
            Err(source) => Err(QuestCatalogError::Table {
                path: CLIENT_TRIGGER_PATH,
                source,
            }),
        }
    }

    #[must_use]
    pub fn parse_bytes(bytes: &[u8]) -> Self {
        let text = decode_text(bytes);
        let Ok(doc) = TabDocument::parse(&text) else {
            return Self::default();
        };
        let mut table = Self::default();
        for row in 0..doc.row_count().min(CLIENT_TRIGGER_MAX_ROWS) {
            let npc_name =
                normalize_npc_name(doc.get_str_by_name(row, "NpcName").unwrap_or_default());
            if npc_name.is_empty() {
                continue;
            }
            let npc_key = npc_name.to_lowercase();
            let event_type = match doc.get_int_by_name(row, "EventType") {
                Some(0) => NpcQuestMarker::Accept,
                Some(1) => NpcQuestMarker::TurnIn,
                _ => continue,
            };
            let rule = ClientTriggerRule {
                npc_name,
                level: doc.get_int_default(row, "Level", 0),
                reputation: doc.get_int_default(row, "Reputation", 0),
                exp: doc.get_i64_by_name(row, "Exp").unwrap_or(0),
                money: doc.get_i64_by_name(row, "Money").unwrap_or(0),
                task_checks: [
                    (
                        doc.get_int_default(row, "TaskID1", -1),
                        doc.get_int_default(row, "TaskValue1", -1),
                    ),
                    (
                        doc.get_int_default(row, "TaskID2", -1),
                        doc.get_int_default(row, "TaskValue2", -1),
                    ),
                    (
                        doc.get_int_default(row, "TaskID3", -1),
                        doc.get_int_default(row, "TaskValue3", -1),
                    ),
                ],
                event_type,
            };
            table.rules_by_npc.entry(npc_key).or_default().push(rule);
            table.rule_count += 1;
        }
        table
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.rule_count
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rule_count == 0
    }

    #[must_use]
    pub fn rules_for_npc(&self, npc_name: &str) -> &[ClientTriggerRule] {
        let key = normalize_npc_name(npc_name).to_lowercase();
        self.rules_by_npc
            .get(&key)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Evaluates active overhead quest marker for `npc_name` (`TurnIn` SFX 907 takes priority over `Accept` SFX 906).
    #[must_use]
    pub fn evaluate_npc(
        &self,
        npc_name: &str,
        store: &QuestStore,
        player: &PlayerTriggerContext,
    ) -> Option<NpcQuestMarker> {
        let mut accept_matched = false;
        for rule in self.rules_for_npc(npc_name) {
            if !rule_matches(rule, store, player) {
                continue;
            }
            match rule.event_type {
                NpcQuestMarker::TurnIn => return Some(NpcQuestMarker::TurnIn),
                NpcQuestMarker::Accept => accept_matched = true,
            }
        }
        accept_matched.then_some(NpcQuestMarker::Accept)
    }
}

#[must_use]
pub fn normalize_npc_name(name: &str) -> String {
    name.trim().to_string()
}

fn rule_matches(
    rule: &ClientTriggerRule,
    store: &QuestStore,
    player: &PlayerTriggerContext,
) -> bool {
    if player.level < rule.level
        || player.reputation < rule.reputation
        || player.exp < rule.exp
        || player.money < rule.money
    {
        return false;
    }
    rule.task_checks
        .iter()
        .all(|&(task_id, expected)| task_check_matches(store, task_id, expected))
}

fn task_check_matches(store: &QuestStore, task_id: i32, expected: i32) -> bool {
    if task_id == -1 {
        return true;
    }
    if (SUB_EVENT_WORD_START..=SUB_EVENT_WORD_END).contains(&task_id) {
        let offset = (task_id - SUB_EVENT_WORD_START) as u16;
        let word = store.task_value(SUB_EVENT_WORD_START as u16 + offset / 16) as u32;
        let shift = (15 - (offset % 16)) * 2;
        let unpacked = ((word >> shift) & 0x3) as i32;
        return unpacked == expected;
    }
    if !(0..TASK_VALUE_SLOTS).contains(&task_id) {
        return false;
    }
    store.task_value(task_id as u16) == expected
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandTriggerRule {
    pub id: u32,
    pub command_type: i32,
    pub target_map: Option<u16>,
    pub target_display_name: String,
    pub script_file: String,
    pub script_func: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KillTriggerRule {
    pub id: u32,
    pub event_type: i32,
    pub trigger_type: i32,
    pub target_name: String,
    pub target_map: Option<u16>,
    pub total_count: i32,
    pub script_file: String,
    pub script_func: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogTriggerRule {
    pub id: u32,
    pub trigger_type: i32,
    pub script_file: String,
    pub script_func: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RectTriggerRule {
    pub id: u32,
    pub trigger_type: i32,
    pub target_map: Option<u16>,
    pub rect_left_top: Option<(i32, i32)>,
    pub rect_right_bottom: Option<(i32, i32)>,
    pub script_file: String,
    pub script_func: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeTriggerRule {
    pub id: u32,
    pub trigger_type: i32,
    pub total_count: i32,
    pub script_file: String,
    pub script_func: String,
}

/// Loaded `\settings\trigger\{command,kill,log,rect,time}.txt` trigger definition tables.
#[derive(Debug, Clone, Default)]
pub struct QuestTriggerTables {
    commands: BTreeMap<u32, CommandTriggerRule>,
    kills: BTreeMap<u32, KillTriggerRule>,
    logs: BTreeMap<u32, LogTriggerRule>,
    rects: BTreeMap<u32, RectTriggerRule>,
    times: BTreeMap<u32, TimeTriggerRule>,
}

impl QuestTriggerTables {
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, QuestCatalogError> {
        let mut tables = Self::default();
        if let Some(bytes) = load_optional_tab(vfs, TRIGGER_COMMAND_PATH)? {
            tables.parse_command_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, TRIGGER_KILL_PATH)? {
            tables.parse_kill_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, TRIGGER_LOG_PATH)? {
            tables.parse_log_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, TRIGGER_RECT_PATH)? {
            tables.parse_rect_bytes(&bytes);
        }
        if let Some(bytes) = load_optional_tab(vfs, TRIGGER_TIME_PATH)? {
            tables.parse_time_bytes(&bytes);
        }
        Ok(tables)
    }

    pub fn parse_command_bytes(&mut self, bytes: &[u8]) {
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
            self.commands.insert(
                id,
                CommandTriggerRule {
                    id,
                    command_type: doc.get_int_default(row, "CommandType", 0),
                    target_map: doc
                        .get_int_by_name(row, "TargetMap")
                        .and_then(|v| u16::try_from(v).ok())
                        .filter(|&m| m > 0),
                    target_display_name: trimmed_cell(&doc, row, "TargetDisplayName"),
                    script_file: trimmed_cell(&doc, row, "ScriptFile"),
                    script_func: trimmed_cell(&doc, row, "ScriptFunc"),
                },
            );
        }
    }

    pub fn parse_kill_bytes(&mut self, bytes: &[u8]) {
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
            self.kills.insert(
                id,
                KillTriggerRule {
                    id,
                    event_type: doc.get_int_default(row, "EventType", 0),
                    trigger_type: doc.get_int_default(row, "TriggerType", 0),
                    target_name: trimmed_cell(&doc, row, "TargetName"),
                    target_map: doc
                        .get_int_by_name(row, "TargetMap")
                        .and_then(|v| u16::try_from(v).ok())
                        .filter(|&m| m > 0),
                    total_count: doc.get_int_default(row, "TotalCount", 0),
                    script_file: trimmed_cell(&doc, row, "ScriptFile"),
                    script_func: trimmed_cell(&doc, row, "ScriptFunc"),
                },
            );
        }
    }

    pub fn parse_log_bytes(&mut self, bytes: &[u8]) {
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
            self.logs.insert(
                id,
                LogTriggerRule {
                    id,
                    trigger_type: doc.get_int_default(row, "TriggerType", 0),
                    script_file: trimmed_cell(&doc, row, "ScriptFile"),
                    script_func: trimmed_cell(&doc, row, "ScriptFunc"),
                },
            );
        }
    }

    pub fn parse_rect_bytes(&mut self, bytes: &[u8]) {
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
            let rect_left_top = match (
                doc.get_int_by_name(row, "RectLeftTopX"),
                doc.get_int_by_name(row, "RectLeftTopY"),
            ) {
                (Some(x), Some(y)) => Some((x, y)),
                _ => None,
            };
            let rect_right_bottom = match (
                doc.get_int_by_name(row, "RectRightBottomX"),
                doc.get_int_by_name(row, "RectRightBottomY"),
            ) {
                (Some(x), Some(y)) => Some((x, y)),
                _ => None,
            };
            self.rects.insert(
                id,
                RectTriggerRule {
                    id,
                    trigger_type: doc.get_int_default(row, "TriggerType", 0),
                    target_map: doc
                        .get_int_by_name(row, "TargetMap")
                        .and_then(|v| u16::try_from(v).ok())
                        .filter(|&m| m > 0),
                    rect_left_top,
                    rect_right_bottom,
                    script_file: trimmed_cell(&doc, row, "ScriptFile"),
                    script_func: trimmed_cell(&doc, row, "ScriptFunc"),
                },
            );
        }
    }

    pub fn parse_time_bytes(&mut self, bytes: &[u8]) {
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
            self.times.insert(
                id,
                TimeTriggerRule {
                    id,
                    trigger_type: doc.get_int_default(row, "TriggerType", 0),
                    total_count: doc.get_int_default(row, "TotalCount", 0),
                    script_file: trimmed_cell(&doc, row, "ScriptFile"),
                    script_func: trimmed_cell(&doc, row, "ScriptFunc"),
                },
            );
        }
    }

    #[must_use]
    pub fn command_trigger(&self, id: u32) -> Option<&CommandTriggerRule> {
        self.commands.get(&id)
    }

    #[must_use]
    pub fn kill_trigger(&self, id: u32) -> Option<&KillTriggerRule> {
        self.kills.get(&id)
    }

    #[must_use]
    pub fn log_trigger(&self, id: u32) -> Option<&LogTriggerRule> {
        self.logs.get(&id)
    }

    #[must_use]
    pub fn rect_trigger(&self, id: u32) -> Option<&RectTriggerRule> {
        self.rects.get(&id)
    }

    #[must_use]
    pub fn time_trigger(&self, id: u32) -> Option<&TimeTriggerRule> {
        self.times.get(&id)
    }

    #[must_use]
    pub fn command_count(&self) -> usize {
        self.commands.len()
    }

    #[must_use]
    pub fn kill_count(&self) -> usize {
        self.kills.len()
    }

    #[must_use]
    pub fn log_count(&self) -> usize {
        self.logs.len()
    }

    #[must_use]
    pub fn rect_count(&self) -> usize {
        self.rects.len()
    }

    #[must_use]
    pub fn time_count(&self) -> usize {
        self.times.len()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.commands.len()
            + self.kills.len()
            + self.logs.len()
            + self.rects.len()
            + self.times.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[must_use]
    pub fn matching_command_triggers(
        &self,
        map_id: u16,
        target_display_name: &str,
    ) -> Vec<&CommandTriggerRule> {
        let needle = target_display_name.trim().to_lowercase();
        self.commands
            .values()
            .filter(|rule| {
                rule.target_map.is_none_or(|m| m == map_id)
                    && (rule.target_display_name.is_empty()
                        || rule.target_display_name.to_lowercase() == needle)
            })
            .collect()
    }

    #[must_use]
    pub fn matching_kill_triggers(&self, map_id: u16, target_name: &str) -> Vec<&KillTriggerRule> {
        let needle = target_name.trim().to_lowercase();
        self.kills
            .values()
            .filter(|rule| {
                rule.target_map.is_none_or(|m| m == map_id)
                    && (rule.target_name.is_empty() || rule.target_name.to_lowercase() == needle)
            })
            .collect()
    }

    #[must_use]
    pub fn matching_rect_triggers(
        &self,
        map_id: u16,
        pos_x: i32,
        pos_y: i32,
    ) -> Vec<&RectTriggerRule> {
        self.rects
            .values()
            .filter(|rule| {
                if !rule.target_map.is_none_or(|m| m == map_id) {
                    return false;
                }
                match (rule.rect_left_top, rule.rect_right_bottom) {
                    (Some((x1, y1)), Some((x2, y2))) => {
                        let (min_x, max_x) = if x1 <= x2 { (x1, x2) } else { (x2, x1) };
                        let (min_y, max_y) = if y1 <= y2 { (y1, y2) } else { (y2, y1) };
                        (min_x..=max_x).contains(&pos_x) && (min_y..=max_y).contains(&pos_y)
                    }
                    _ => true,
                }
            })
            .collect()
    }

    #[must_use]
    pub fn log_triggers_by_type(&self, trigger_type: i32) -> Vec<&LogTriggerRule> {
        self.logs
            .values()
            .filter(|rule| rule.trigger_type == trigger_type)
            .collect()
    }
}

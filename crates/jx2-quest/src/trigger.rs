use std::collections::HashMap;

use jx2_data::{decode_text, load_tab_bytes_from_vfs, DataError, TabDocument};
use jx2_vfs::Vfs;

use crate::catalog::QuestCatalogError;
use crate::store::QuestStore;

// See docs/evidence/quest-markers-and-crossmap-seam.md §3 (`0x0045c1a0..0x0045c802`).
pub const CLIENT_TRIGGER_PATH: &str = r"\settings\npcres\client_trigger.txt";
pub const CLIENT_TRIGGER_MAX_ROWS: usize = 8_500;
pub const QUEST_MARKER_ACCEPT_SFX_ID: u16 = 906;
pub const QUEST_MARKER_TURN_IN_SFX_ID: u16 = 907;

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

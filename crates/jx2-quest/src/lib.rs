//! Quest-state owner (FEAT-16); FEAT-15 screens consume only [`QuestLogView`].

mod catalog;
mod store;
mod trigger;
mod view;

pub use catalog::{
    parse_action_points, F11CategoryNode, F11TaskDetail, GTaskConditionEntry, GTaskDialogEntry,
    GTaskMainEntry, GTaskPrizeEntry, MainEventDef, QuestCatalog, QuestCatalogError, SubEventEntry,
    TaskIdStatusEntry, TaskInfoEntry, F11_LEFT_PATH, F11_RIGHT_PATH, GTASK_CONDITION_PATH,
    GTASK_DIALOG_PATH, GTASK_MAIN_PATH, GTASK_PRIZE_PATH, MAIN_EVENT_DESC_PATH,
    SUB_EVENT_DESC_PATH, TASKID_STATUS_PATH, TASK_INFO_PATH,
};
pub use store::QuestStore;
pub use trigger::{
    normalize_npc_name, ClientTriggerRule, ClientTriggerTable, NpcQuestMarker,
    PlayerTriggerContext, CLIENT_TRIGGER_MAX_ROWS, CLIENT_TRIGGER_PATH, QUEST_MARKER_ACCEPT_SFX_ID,
    QUEST_MARKER_TURN_IN_SFX_ID,
};
pub use view::{
    QuestActionPoint, QuestEntryView, QuestFamily, QuestLogView, QuestStatus, QuestStepProgress,
    QuestTargetProgress,
};

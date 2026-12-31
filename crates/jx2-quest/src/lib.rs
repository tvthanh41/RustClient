//! Quest-state owner (FEAT-16); FEAT-15 screens consume only [`QuestLogView`].

mod catalog;
mod config_tables;
mod store;
mod trigger;
mod view;

pub use catalog::{
    parse_action_points, F11CategoryNode, F11TaskDetail, GTaskConditionEntry, GTaskDialogEntry,
    GTaskMainEntry, GTaskPrizeEntry, LegacyTaskDef, LegacyTaskDetail, MainEventDef, QuestCatalog,
    QuestCatalogError, RandomTaskEntry, RandomTaskKind, RepeatableChainDef, SubEventEntry,
    TaskEventEntry, TaskIdStatusEntry, TaskInfoEntry, F11_LEFT_PATH, F11_RIGHT_PATH,
    GTASK_CONDITION_PATH, GTASK_DIALOG_PATH, GTASK_MAIN_PATH, GTASK_PRIZE_PATH,
    LEGACY_TASK_CHAIN_DESC_HASH, LEGACY_TASK_LIST_HASH, LEGACY_TASK_STEP_MAP_HASH,
    MAIN_EVENT_DESC_PATH, RANDOM_TASK_COLL_PATH, RANDOM_TASK_KILL_PATH, RANDOM_TASK_TALK_PATH,
    SUB_EVENT_DESC_PATH, TASKID_STATUS_PATH, TASK_EVENT_PATH, TASK_INFO_PATH,
};
pub use config_tables::{
    ActivityConditionEntry, ActivityConditionTable, LargeMsgEntry, LargeMsgTable, MonthlyGoalEntry,
    MonthlyGoalTable, PopDataEntry, PopFamilyEntry, PopTable, QuestConfigTables,
    ACTIVITY_INTERFACE_CONDITION_PATH, LARGE_MSG_INFO_PATH, MONTHLY_GOALS_TASK_MAIN_PATH,
    POP_DATA_PATH, POP_FAMILY_PATH,
};
pub use store::{
    evaluate_gtask_condition, PlayerConditionContext, QuestStore, TaskClearPeriod, TaskWriteResult,
};
pub use trigger::{
    normalize_npc_name, ClientTriggerRule, ClientTriggerTable, CommandTriggerRule, KillTriggerRule,
    LogTriggerRule, NpcQuestMarker, PlayerTriggerContext, QuestTriggerTables, RectTriggerRule,
    TimeTriggerRule, CLIENT_TRIGGER_MAX_ROWS, CLIENT_TRIGGER_PATH, QUEST_MARKER_ACCEPT_SFX_ID,
    QUEST_MARKER_TURN_IN_SFX_ID, TRIGGER_COMMAND_PATH, TRIGGER_KILL_PATH, TRIGGER_LOG_PATH,
    TRIGGER_RECT_PATH, TRIGGER_TIME_PATH,
};
pub use view::{
    AcceptableQuestView, QuestActionPoint, QuestCategoryNodeView, QuestEntryView, QuestFamily,
    QuestLogView, QuestStatus, QuestStepProgress, QuestStepView, QuestTargetProgress,
    QuestTaskCanView,
};

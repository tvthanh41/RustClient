#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuestFamily {
    GTask,
    MainEvent,
    SubEvent,
    Repeatable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuestStatus {
    Active,
    InProgress,
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuestStepProgress {
    pub current: i32,
    pub finish: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestActionPoint {
    pub npc_name: String,
    pub action: String,
    pub display_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestTargetProgress {
    pub label: String,
    pub current: u16,
    pub target: u16,
    pub completed: bool,
}

/// Single step line in a legacy MainEvent quest detail (`\ui\Common\task\<ini>` `[<TaskID>] $step_%d`).
/// Legacy anchor: `0x006f5df0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestStepView {
    pub index: i32,
    pub text: String,
    pub is_current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestEntryView {
    pub family: QuestFamily,
    pub quest_id: u32,
    pub task_value_id: Option<u16>,
    pub title: String,
    pub description: String,
    pub hint: String,
    pub prize_text: String,
    pub action_point: Option<QuestActionPoint>,
    pub can_cancel: bool,
    pub live_progress: Vec<QuestTargetProgress>,
    pub status: QuestStatus,
    pub step: Option<QuestStepProgress>,
    pub steps: Vec<QuestStepView>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestLogView {
    pub entries: Vec<QuestEntryView>,
}

/// Tree node built from `\ui\Common\task\F11_left.txt` (`Mother == 0` roots).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestCategoryNodeView {
    pub id: u32,
    pub name: String,
    pub mother_id: u32,
    pub value: String,
    pub remark: String,
    pub children: Vec<QuestCategoryNodeView>,
}

/// Acceptable / unavailable GTask entry projected for `KUiTaskCan` (`F11_right` + `gtask_main`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptableQuestView {
    pub task_id: u16,
    pub mother_id: u32,
    pub name: String,
    pub from_npc: String,
    pub to_npc: String,
    pub level: i32,
    pub target: String,
    pub description: String,
    pub prize_text: String,
    pub action_point: Option<QuestActionPoint>,
    pub can_accept: bool,
    pub level_blocked: bool,
}

/// Combined `KUiTaskCan` projection partitioned into acceptable vs level-blocked/locked quests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestTaskCanView {
    pub categories: Vec<QuestCategoryNodeView>,
    pub can_receive: Vec<AcceptableQuestView>,
    pub cannot_receive: Vec<AcceptableQuestView>,
}

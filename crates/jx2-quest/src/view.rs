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
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestLogView {
    pub entries: Vec<QuestEntryView>,
}

/// Authoritative FEAT-17 -> FEAT-15 read-only snapshot of subscribed channels and delivered history.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatPanelView {
    pub channels: Vec<ChatChannelInfo>,
    pub messages: Vec<DeliveredChatMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatChannelInfo {
    pub channel_id: u32,
    pub kind: ChatChannelKind,
    pub name: String,
    pub cost: u8,
    pub flag: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChatChannelKind {
    Team,
    Faction,
    Tong,
    Nearby,
    Gm,
    TongUnion,
    Dynamic,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatMessageSource {
    Channel {
        channel_id: u32,
        sender: String,
        succeeded: bool,
    },
    Whisper {
        source: String,
        sender: String,
        status: u8,
    },
    System,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveredChatMessage {
    pub seq: u64,
    pub source: ChatMessageSource,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatSendRequest {
    Channel { channel_id: u32, text: String },
    Whisper { target: String, text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatSendError {
    Disconnected,
    EmptyMessage,
    ChannelNotSubscribed,
    MessageTooLong { max_bytes: usize },
    RateLimited { retry_after_ms: u32 },
    SelfWhisper,
    InvalidTarget,
}

/// Authoritative FEAT-17 -> FEAT-15 read-only snapshot of subscribed channels, delivered history, and recent whispers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatPanelView {
    pub channels: Vec<ChatChannelInfo>,
    pub messages: Vec<DeliveredChatMessage>,
    pub recent_whispers: Vec<String>,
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
    World,
    City,
    Gm,
    TongUnion,
    Dynamic,
    Other,
}

impl ChatChannelKind {
    /// Per-channel `SendMsgInterval` cooldown in milliseconds (`None` = read-only).
    /// See `docs/evidence/chat-commands-itemlinks-and-news.md` §1.2.
    #[must_use]
    pub const fn send_interval_ms(self) -> Option<u32> {
        match self {
            Self::Nearby => Some(3_000),
            Self::Team => Some(1_000),
            Self::World | Self::Faction | Self::Tong | Self::TongUnion => Some(10_000),
            Self::Gm => Some(15_000),
            Self::City => None,
            Self::Dynamic => Some(2_000),
            Self::Other => Some(crate::store::DEFAULT_SEND_INTERVAL_MS),
        }
    }

    /// Legacy `[Channels]` `TextColor` RGB palette (`docs/evidence/chat-commands-itemlinks-and-news.md` §1.2).
    #[must_use]
    pub const fn rgb_color(self) -> [u8; 3] {
        match self {
            Self::Nearby => [255, 255, 255],
            Self::Team => [64, 190, 255],
            Self::World => [146, 255, 143],
            Self::Faction => [255, 244, 0],
            Self::Gm => [255, 0, 0],
            Self::City => [169, 255, 224],
            Self::Tong | Self::TongUnion | Self::Dynamic => [0, 255, 255],
            Self::Other => [255, 249, 148],
        }
    }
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
    GmPrefixRequired,
    GmPrefixForbidden,
    ChannelReadOnly,
}

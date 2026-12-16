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
    FilteredText,
    ChannelBanned,
    InsufficientLevel { required: u32 },
    InsufficientMoney { required: u32 },
    InsufficientMana { required_percent: u8 },
    InsufficientStamina { required_percent: u8 },
}

/// Legacy `S2C 0x3e` / `C2S 0x72` social relation category (`docs/evidence/f3-pet-master-marriage-protocols.md` §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RelationKind {
    Friend,
    Family,
    Spouse,
    Enemy,
    Other(u8),
}

impl RelationKind {
    #[must_use]
    pub const fn from_wire(code: u8) -> Self {
        match code {
            1 => Self::Friend,
            2 => Self::Family,
            3 => Self::Spouse,
            4 => Self::Enemy,
            other => Self::Other(other),
        }
    }

    #[must_use]
    pub const fn to_wire(self) -> Option<u8> {
        match self {
            Self::Friend => Some(1),
            Self::Family => Some(2),
            Self::Spouse => Some(3),
            Self::Enemy => Some(4),
            Self::Other(code) if code != 0 => Some(code),
            Self::Other(_) => None,
        }
    }

    #[must_use]
    pub const fn default_group_name(self) -> &'static str {
        match self {
            Self::Friend => "Hảo hữu",
            Self::Family => "Thân nhân",
            Self::Spouse => "Phối ngẫu",
            Self::Enemy => "Thù",
            Self::Other(_) => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FriendMemberView {
    pub name: String,
    pub online: bool,
    pub friendliness: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FriendGroupView {
    pub group: String,
    pub unit: String,
    pub subgroup: String,
    pub members: Vec<FriendMemberView>,
}

/// Authoritative FEAT-17 -> FEAT-15 read-only snapshot of friends, family/spouse, enemies, and blacklist.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FriendPanelView {
    pub has_sync: bool,
    pub epoch: u64,
    pub groups: Vec<FriendGroupView>,
    pub blacklist: Vec<String>,
    pub check_invisible: bool,
    pub last_notice: Option<String>,
}

/// Friend/relation intent dispatched from `KUiChatCentre` (`host/friends.rs`) or player context menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendActionRequest {
    RequestSync,
    AddRelation {
        rel_type: RelationKind,
        name: String,
    },
    SyncGroupBatch {
        unit_group: String,
        members: Vec<String>,
    },
    AddBlackList {
        name: String,
    },
    RemoveBlackList {
        name: String,
    },
    SetCheckInvisible(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FriendActionError {
    EmptyName,
    NameTooLong { max_bytes: usize },
    InvalidRelationType(u8),
    EmptyGroupName,
    SelfTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MailBoxKind {
    Inbox,
    Outbox,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailAttachmentItemView {
    pub item_name: String,
    pub item_genre: u8,
    pub item_detail: u8,
    pub item_particular: u16,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailSummaryView {
    pub guid: u64,
    pub guid_lo: u32,
    pub guid_hi: u32,
    pub mailbox: MailBoxKind,
    pub sender: String,
    pub recipient: String,
    pub title: String,
    pub read: bool,
    pub has_attachment: bool,
    pub attachment_taken: bool,
    pub silver_copper: u64,
    pub left_seconds: u32,
    pub mail_type: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailBodyView {
    pub guid: u64,
    pub sender: String,
    pub recipient: String,
    pub title: String,
    pub content: String,
    pub silver_copper: u64,
    pub attachment_taken: bool,
    pub attachments: Vec<MailAttachmentItemView>,
    pub cost_copper: u32,
}

/// Authoritative FEAT-17 -> FEAT-15 read-only snapshot of mailbox state (`KUiPostOffice*`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailPanelView {
    pub inbox: Vec<MailSummaryView>,
    pub outbox: Vec<MailSummaryView>,
    pub selected_guid: Option<u64>,
    pub open_body: Option<MailBodyView>,
    pub unread_count: usize,
    pub new_mail_announced: bool,
    pub last_notice: Option<String>,
    pub epoch: u64,
}

/// Mail intent dispatched from `KUiPostOffice*` (`host/mail.rs`) to build `C2S 0x69` (`C2sMailOperation`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailActionRequest {
    RequestList {
        last_guid: u64,
    },
    ReadMail {
        guid: u64,
    },
    TakeOutAttachment {
        guid: u64,
    },
    DeleteMail {
        guid: u64,
    },
    SendMail {
        recipient: String,
        title: String,
        content: String,
        copper: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailActionError {
    EmptyRecipient,
    RecipientTooLong { max_bytes: usize },
    EmptyTitle,
    TitleTooLong { max_bytes: usize },
    ContentTooLong { max_bytes: usize },
    InvalidGuid,
    NoAttachment,
    AttachmentAlreadyTaken,
}

/// Aggregate social snapshot combining chat, friends/relations, and mailbox counters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SocialSummaryView {
    pub subscribed_channels: usize,
    pub online_friends: usize,
    pub total_relations: usize,
    pub blacklist_count: usize,
    pub unread_mails: usize,
    pub inbox_count: usize,
    pub outbox_count: usize,
}

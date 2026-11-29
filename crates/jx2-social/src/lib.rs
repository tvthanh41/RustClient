//! Authoritative social state owner (FEAT-17): chat ([`ChatStore`], [`ChatPanelView`]) and transient party prompts/views ([`PartySocialState`], [`PartyPanelView`]).

mod party;
mod store;
mod view;

pub use party::{
    NearbyPlayerView, PartyActionError, PartyActionRequest, PartyFeedbackNotice, PartyMemberView,
    PartyNoticeKind, PartyPanelView, PartyRoleState, PartySocialState, PendingPartyPrompt,
};

pub use store::{
    ChatStore, DEFAULT_MAX_HISTORY, DEFAULT_SEND_INTERVAL_MS, DYN_CHANNEL_COST,
    DYN_CHANNEL_MAX_BYTES, GM_CHANNEL_ID, STANDARD_MAX_BYTES, TONG_CHANNEL_ID, TONG_MAX_BYTES,
    WHISPER_CHANNEL_SENTINEL,
};
pub use view::{
    ChatChannelInfo, ChatChannelKind, ChatMessageSource, ChatPanelView, ChatSendError,
    ChatSendRequest, DeliveredChatMessage,
};

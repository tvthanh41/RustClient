//! Authoritative chat state owner (FEAT-17); FEAT-15 screens consume only [`ChatPanelView`].

mod store;
mod view;

pub use store::{
    ChatStore, DEFAULT_MAX_HISTORY, DEFAULT_SEND_INTERVAL_MS, DYN_CHANNEL_COST,
    DYN_CHANNEL_MAX_BYTES, GM_CHANNEL_ID, STANDARD_MAX_BYTES, TONG_CHANNEL_ID, TONG_MAX_BYTES,
    WHISPER_CHANNEL_SENTINEL,
};
pub use view::{
    ChatChannelInfo, ChatChannelKind, ChatMessageSource, ChatPanelView, ChatSendError,
    ChatSendRequest, DeliveredChatMessage,
};

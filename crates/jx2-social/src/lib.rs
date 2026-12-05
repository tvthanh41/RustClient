//! Authoritative social state owner (FEAT-17): chat ([`ChatStore`], [`ChatPanelView`]), transient party prompts/views ([`PartySocialState`], [`PartyPanelView`]), and guild telemetry/notices/actions ([`GuildStore`], [`GuildPanelView`]).

mod grammar;
mod guild;
mod party;
mod store;
mod view;

pub use grammar::{
    format_item_link, parse_chat_input, parse_chat_rich_spans, ChatRichSpan, ChatTabFilter,
};

pub use guild::{
    filter_and_sort_members, validate_guild_action, validate_guild_action_packets,
    GuildActionError, GuildActionRequest, GuildEventEntry, GuildMemberSortKey, GuildMemberView,
    GuildMembershipEffect, GuildNotice, GuildNoticeKind, GuildPanelView, GuildStore,
    GUILD_REFRESH_COOLDOWN_MS, MAX_GUILD_MEMBER_NAME_TCVN3_BYTES, MAX_GUILD_TEXT_TCVN3_BYTES,
    MAX_RECENT_GUILD_EVENTS,
};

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

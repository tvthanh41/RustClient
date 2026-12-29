//! Authoritative social state owner (FEAT-17 / FEAT-23): chat ([`ChatStore`], [`ChatPanelView`]),
//! transient party prompts/views ([`PartySocialState`], [`PartyPanelView`]), guild telemetry/notices/actions
//! ([`GuildStore`], [`GuildPanelView`]), friends/relations ([`FriendListStore`], [`FriendPanelView`]),
//! and mailbox state ([`MailStore`], [`MailPanelView`]).

mod emote;
mod friends;
mod grammar;
mod guild;
mod mail;
mod party;
mod player_menu;
mod store;
mod view;

pub use emote::{
    ChatActionEntry, EmoteCatalog, EmotionActionEntry, FaceEmoteEntry, GestureButtonEntry,
    CHAT_ACTION_INI_HASH, CHAT_ACTION_INI_PATH, EMOTION_ACTION_TABLE_HASH,
    EMOTION_ACTION_TABLE_PATH, FACE_CATALOG_INI_HASH, FACE_CATALOG_INI_PATH,
    GESTURE_CATALOG_INI_HASH, GESTURE_CATALOG_INI_PATH,
};

pub use friends::{
    build_add_friend_relation_packet, build_friend_group_batch_packet,
    build_friend_sync_request_packet, FriendListStore, BLACKLIST_INI_PATH,
    FRIEND_C2S_SUB_ADD_RELATION, FRIEND_C2S_SUB_GROUP_BATCH, FRIEND_C2S_SUB_SYNC_REQUEST,
    FRIEND_RELATION_C2S_OPCODE, MAX_FRIEND_NAME_TCVN3_BYTES, SPOUSE_GROUP_NAME,
};

pub use grammar::{
    format_item_link, parse_chat_input, parse_chat_rich_spans, ChatFilterRule, ChatRichSpan,
    ChatSentFilter, ChatTabFilter, CHAT_SENT_FILTER_PATH,
};

pub use guild::{
    filter_and_sort_members, parse_tong_totem_tsv, validate_guild_action,
    validate_guild_action_packets, GuildActionError, GuildActionRequest, GuildEventEntry,
    GuildMemberMetadata, GuildMemberSortKey, GuildMemberView, GuildMembershipEffect, GuildNotice,
    GuildNoticeKind, GuildPanelView, GuildStore, GuildTotemView, TongTotemEntry,
    GUILD_REFRESH_COOLDOWN_MS, MAX_GUILD_DECLARATION_TCVN3_BYTES,
    MAX_GUILD_MEMBER_NAME_TCVN3_BYTES, MAX_GUILD_TEXT_TCVN3_BYTES,
    MAX_GUILD_TREASURY_SILVER_COPPER, MAX_RECENT_GUILD_EVENTS, TONG_TOTEM_PATH,
};

pub use mail::{
    MailStore, S2cDeleteMailResult, S2cMailBody, S2cMailEvent, S2cMailList, S2cMailListEntry,
    S2cMailSendResult, S2cNewMailAnnounce, S2cTakeOutAttachmentResult, MAIL_C2S_SUB_DELETE_ONE,
    MAIL_C2S_SUB_REQUEST_LIST, MAIL_C2S_SUB_REQUEST_ONE, MAIL_C2S_SUB_SEND,
    MAIL_C2S_SUB_TAKE_ATTACHMENT, MAIL_S2C_SUB_DELETE_MAIL_RESULT, MAIL_S2C_SUB_MAIL_BODY,
    MAIL_S2C_SUB_MAIL_LIST, MAIL_S2C_SUB_NEW_MAIL_ANNOUNCE, MAIL_S2C_SUB_SEND_RESULT,
    MAIL_S2C_SUB_TAKE_ATTACHMENT_RESULT, MAX_MAIL_CONTENT_TCVN3_BYTES,
    MAX_MAIL_RECIPIENT_TCVN3_BYTES, MAX_MAIL_TITLE_TCVN3_BYTES,
};

pub use party::{
    NearbyPlayerView, PartyActionError, PartyActionRequest, PartyFeedbackNotice,
    PartyMemberAttrOverride, PartyMemberView, PartyNoticeKind, PartyPanelView, PartyRoleState,
    PartySocialState, PendingPartyPrompt, DEFAULT_PARTY_PROMPT_TTL_MS,
};

pub use player_menu::{
    build_extended_player_social_packet, extended_player_social_actions, party_action_for_target,
    visible_window_range, ExtendedPlayerSocialAction, LABEL_ADD_FRIEND, LABEL_BLACKLIST,
    LABEL_CANCEL, LABEL_COPY_NAME, LABEL_DUEL, LABEL_FOLLOW, LABEL_GUILD_INVITE,
    LABEL_INSPECT_STALL, LABEL_PARTY, LABEL_TRADE, LABEL_VIEW_EQUIP, LABEL_WHISPER,
};

pub use store::{
    ChatCostTable, ChatCostTier, ChatPlayerVitals, ChatStore, CHAT_COST_INI_PATH,
    CHAT_PANEL_LEFT_INI_HASH, CHAT_PANEL_LEFT_INI_PATH, CHAT_READONLY_INTERVAL_MS,
    DEFAULT_MAX_HISTORY, DEFAULT_SEND_INTERVAL_MS, DYN_CHANNEL_COST, DYN_CHANNEL_MAX_BYTES,
    GM_CHANNEL_ID, STANDARD_MAX_BYTES, TONG_CHANNEL_ID, TONG_MAX_BYTES, WHISPER_CHANNEL_SENTINEL,
};
pub use view::{
    ChatChannelInfo, ChatChannelKind, ChatMessageSource, ChatPanelView, ChatSendError,
    ChatSendRequest, DeliveredChatMessage, FriendActionError, FriendActionRequest, FriendGroupView,
    FriendMemberView, FriendPanelView, MailActionError, MailActionRequest, MailAttachmentItemView,
    MailBodyView, MailBoxKind, MailPanelView, MailSummaryView, RelationKind, SocialSummaryView,
};

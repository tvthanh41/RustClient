use std::collections::{BTreeMap, HashMap, VecDeque};

use jx2_protocol::{
    C2sExtendChat, C2sTongChatSend, ClientPacket, S2cChatChannel, S2cDynChannelSync,
    S2cNewTongHandler,
};

use crate::friends::FriendListStore;
use crate::mail::MailStore;
use crate::view::{
    ChatChannelInfo, ChatChannelKind, ChatMessageSource, ChatPanelView, ChatSendError,
    ChatSendRequest, DeliveredChatMessage, SocialSummaryView,
};

// See docs/evidence/chat-screen-contract.md §4.1–§4.3.
pub const TONG_CHANNEL_ID: u32 = 0x2710;
pub const GM_CHANNEL_ID: u32 = 0;
pub const WHISPER_CHANNEL_SENTINEL: u32 = 0xffff_ffff;
pub const DYN_CHANNEL_COST: u8 = 0xf0;
pub const TONG_MAX_BYTES: usize = 64;
pub const STANDARD_MAX_BYTES: usize = 255;
// 11-byte C2sExtendChat::DynChannelSay header.
pub const DYN_CHANNEL_MAX_BYTES: usize = C2sExtendChat::MAX_SIZE - 11;
pub const DEFAULT_MAX_HISTORY: usize = 200;
pub const DEFAULT_SEND_INTERVAL_MS: u32 = 1000;

const TARGET_MAX_BYTES: usize = 31;
const MAX_RECENT_WHISPERS: usize = 10;

/// Authoritative owner of subscribed chat channels, delivered history, and send validation.
#[derive(Debug, Clone)]
pub struct ChatStore {
    channels: BTreeMap<u32, ChatChannelInfo>,
    messages: VecDeque<DeliveredChatMessage>,
    recent_whispers: VecDeque<String>,
    next_seq: u64,
    revision: u64,
    last_sent_ms: HashMap<u32, u32>,
    local_player_name: Option<String>,
}

impl Default for ChatStore {
    fn default() -> Self {
        Self {
            channels: BTreeMap::new(),
            messages: VecDeque::new(),
            recent_whispers: VecDeque::new(),
            next_seq: 1,
            revision: 0,
            last_sent_ms: HashMap::new(),
            local_player_name: None,
        }
    }
}

impl ChatStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn send_interval_ms(&self) -> u32 {
        DEFAULT_SEND_INTERVAL_MS
    }

    #[must_use]
    pub fn channel_kind(&self, channel_id: u32) -> Option<ChatChannelKind> {
        self.channels.get(&channel_id).map(|c| c.kind)
    }

    pub fn set_local_player_name(&mut self, name: Option<String>) {
        self.local_player_name = name;
    }

    #[must_use]
    pub fn local_player_name(&self) -> Option<&str> {
        self.local_player_name.as_deref()
    }

    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn clear(&mut self) {
        self.channels.clear();
        self.messages.clear();
        self.recent_whispers.clear();
        self.last_sent_ms.clear();
        self.local_player_name = None;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn push_system_message(&mut self, text: impl Into<String>) {
        let cleaned = text.into().replace('\0', "");
        if cleaned.trim().is_empty() {
            return;
        }
        self.push_message(ChatMessageSource::System, cleaned);
    }

    #[must_use]
    pub fn view(&self) -> ChatPanelView {
        ChatPanelView {
            channels: self.channels.values().cloned().collect(),
            messages: self.messages.iter().cloned().collect(),
            recent_whispers: self.recent_whispers.iter().cloned().collect(),
        }
    }

    /// Projects an aggregate social summary combining chat channels, relation counts, and mailbox counts.
    #[must_use]
    pub fn social_summary(&self, friends: &FriendListStore, mail: &MailStore) -> SocialSummaryView {
        let mail_view = mail.view();
        SocialSummaryView {
            subscribed_channels: self.channels.len(),
            online_friends: friends.online_count(),
            total_relations: friends.total_relation_count(),
            blacklist_count: friends.blacklist().len(),
            unread_mails: mail_view.unread_count,
            inbox_count: mail_view.inbox.len(),
            outbox_count: mail_view.outbox.len(),
        }
    }

    /// Applies an inbound `S2C 0x3d` chat packet while dropping whispers from locally blacklisted senders.
    pub fn apply_chat_channel_with_blacklist(
        &mut self,
        pkt: &S2cChatChannel,
        friends: &FriendListStore,
    ) -> bool {
        if let S2cChatChannel::Whisper { sender, .. } = pkt {
            if friends.is_blacklisted(sender) {
                return false;
            }
        }
        self.apply_chat_channel(pkt);
        true
    }

    pub fn apply_chat_channel(&mut self, pkt: &S2cChatChannel) {
        match pkt {
            S2cChatChannel::NotifyChannelId {
                channel_name,
                channel_id,
                cost,
                flag,
            } => {
                if *channel_id == WHISPER_CHANNEL_SENTINEL {
                    self.channels.retain(|_, info| info.name != *channel_name);
                } else {
                    let kind = classify_channel(*channel_id, channel_name, *cost);
                    self.channels.insert(
                        *channel_id,
                        ChatChannelInfo {
                            channel_id: *channel_id,
                            kind,
                            name: channel_name.clone(),
                            cost: *cost,
                            flag: *flag,
                        },
                    );
                }
                self.revision = self.revision.wrapping_add(1);
            }
            S2cChatChannel::ChannelMessage {
                sender,
                channel_id,
                message,
            } => {
                // `ChannelMessageArrival` (0x00630803) remaps 0xffffffff to GM or system; docs/evidence/f5-route-sync-and-chat-sysmsg.md §3 (U-2).
                if *channel_id == WHISPER_CHANNEL_SENTINEL && !sender.is_empty() {
                    let (source, text) = if self.channels.contains_key(&GM_CHANNEL_ID) {
                        (
                            ChatMessageSource::Channel {
                                channel_id: GM_CHANNEL_ID,
                                sender: sender.clone(),
                                succeeded: true,
                            },
                            message.clone(),
                        )
                    } else {
                        (ChatMessageSource::System, format!("{sender}: {message}"))
                    };
                    self.push_message(source, text);
                    return;
                }
                let source = if sender.is_empty() && *channel_id != TONG_CHANNEL_ID {
                    ChatMessageSource::System
                } else {
                    ChatMessageSource::Channel {
                        channel_id: *channel_id,
                        sender: sender.clone(),
                        succeeded: true,
                    }
                };
                self.push_message(source, message.clone());
            }
            S2cChatChannel::Whisper { sender, message } => {
                self.record_recent_whisper(sender);
                self.push_message(
                    ChatMessageSource::Whisper {
                        source: sender.clone(),
                        sender: sender.clone(),
                        status: 0,
                    },
                    message.clone(),
                );
            }
            S2cChatChannel::ChannelReceipt {
                status,
                channel_id,
                message,
            } => {
                self.push_message(
                    ChatMessageSource::Channel {
                        channel_id: *channel_id,
                        sender: self.local_name_or_empty(),
                        succeeded: *status != 1,
                    },
                    message.clone(),
                );
            }
            S2cChatChannel::WhisperReceipt {
                status,
                target,
                message,
            } => {
                self.record_recent_whisper(target);
                // Status mapping per z_unpacked.exe 0x005e59ae.
                let mapped_status = match status {
                    2 => 1,
                    0 => 0,
                    _ => 2,
                };
                self.push_message(
                    ChatMessageSource::Whisper {
                        source: target.clone(),
                        sender: self.local_name_or_empty(),
                        status: mapped_status,
                    },
                    message.clone(),
                );
            }
            S2cChatChannel::OfflineForwardStatus { mode, target } => {
                self.push_message(
                    ChatMessageSource::System,
                    format!("Offline forward status for {target} (mode {mode})"),
                );
            }
            S2cChatChannel::UnknownSub { .. } => {}
        }
    }

    pub fn apply_dyn_channel(&mut self, pkt: &S2cDynChannelSync) {
        match pkt {
            S2cDynChannelSync::Open {
                channel_id,
                flag,
                channel_name,
            } => {
                let id = u32::from(*channel_id);
                self.channels.insert(
                    id,
                    ChatChannelInfo {
                        channel_id: id,
                        kind: ChatChannelKind::Dynamic,
                        name: channel_name.clone(),
                        cost: DYN_CHANNEL_COST,
                        flag: *flag as u8,
                    },
                );
                self.push_message(
                    ChatMessageSource::System,
                    format!("Joined dynamic channel: {channel_name}"),
                );
            }
            S2cDynChannelSync::Close { channel_id } => {
                let id = u32::from(*channel_id);
                let notice = match self.channels.remove(&id) {
                    Some(info) => format!("Left dynamic channel: {}", info.name),
                    None => format!("Left dynamic channel #{id}"),
                };
                self.push_message(ChatMessageSource::System, notice);
            }
            S2cDynChannelSync::Say {
                channel_id,
                sender,
                message,
            } => {
                self.push_message(
                    ChatMessageSource::Channel {
                        channel_id: u32::from(*channel_id),
                        sender: sender.clone(),
                        succeeded: true,
                    },
                    message.clone(),
                );
            }
            S2cDynChannelSync::UnknownSub { .. } => {}
        }
    }

    pub fn apply_tong_handler(&mut self, pkt: &S2cNewTongHandler) {
        if let S2cNewTongHandler::ChatArrival {
            sender, message, ..
        } = pkt
        {
            self.push_message(
                ChatMessageSource::Channel {
                    channel_id: TONG_CHANNEL_ID,
                    sender: sender.clone(),
                    succeeded: true,
                },
                message.clone(),
            );
        }
    }

    pub fn prepare_send(
        &mut self,
        req: &ChatSendRequest,
        now_ms: u32,
    ) -> Result<ClientPacket, ChatSendError> {
        match req {
            ChatSendRequest::Channel { channel_id, text } => {
                if text.trim().is_empty() {
                    return Err(ChatSendError::EmptyMessage);
                }
                if *channel_id == WHISPER_CHANNEL_SENTINEL {
                    return Err(ChatSendError::ChannelNotSubscribed);
                }
                let entry = self
                    .channels
                    .get(channel_id)
                    .ok_or(ChatSendError::ChannelNotSubscribed)?
                    .clone();
                validate_channel_policy(entry.kind, text)?;
                let encoded = jx2_data::utf8_to_tcvn3(text);
                let (max_bytes, packet) = if *channel_id == TONG_CHANNEL_ID {
                    (
                        TONG_MAX_BYTES,
                        ClientPacket::TongChatSend(C2sTongChatSend {
                            sub_channel: 0,
                            message: text.clone(),
                        }),
                    )
                } else if entry.cost == DYN_CHANNEL_COST && *channel_id <= u32::from(u16::MAX) {
                    (
                        DYN_CHANNEL_MAX_BYTES,
                        ClientPacket::ExtendChat(C2sExtendChat::DynChannelSay {
                            channel_id: *channel_id as u16,
                            message: text.clone(),
                        }),
                    )
                } else {
                    (
                        STANDARD_MAX_BYTES,
                        ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
                            channel_id: *channel_id,
                            cost: entry.cost,
                            flag: entry.flag,
                            message: text.clone(),
                        }),
                    )
                };
                if encoded.len() > max_bytes {
                    return Err(ChatSendError::MessageTooLong { max_bytes });
                }
                let interval_ms = entry
                    .kind
                    .send_interval_ms()
                    .ok_or(ChatSendError::ChannelReadOnly)?;
                self.check_rate_limit(*channel_id, now_ms, interval_ms)?;
                self.last_sent_ms.insert(*channel_id, now_ms);
                Ok(packet)
            }
            ChatSendRequest::Whisper { target, text } => {
                if text.trim().is_empty() {
                    return Err(ChatSendError::EmptyMessage);
                }
                let trimmed_target = target.trim();
                let encoded_target = jx2_data::utf8_to_tcvn3(trimmed_target);
                if trimmed_target.is_empty() || encoded_target.len() > TARGET_MAX_BYTES {
                    return Err(ChatSendError::InvalidTarget);
                }
                if self.local_player_name.as_deref().is_some_and(|local| {
                    local.trim().to_lowercase() == trimmed_target.to_lowercase()
                }) {
                    return Err(ChatSendError::SelfWhisper);
                }
                let encoded_msg = jx2_data::utf8_to_tcvn3(text);
                if encoded_msg.len() > STANDARD_MAX_BYTES {
                    return Err(ChatSendError::MessageTooLong {
                        max_bytes: STANDARD_MAX_BYTES,
                    });
                }
                self.check_rate_limit(WHISPER_CHANNEL_SENTINEL, now_ms, DEFAULT_SEND_INTERVAL_MS)?;
                self.last_sent_ms.insert(WHISPER_CHANNEL_SENTINEL, now_ms);
                self.record_recent_whisper(trimmed_target);
                Ok(ClientPacket::ExtendChat(C2sExtendChat::Whisper {
                    target: trimmed_target.to_string(),
                    message: text.clone(),
                }))
            }
        }
    }

    fn check_rate_limit(
        &self,
        key: u32,
        now_ms: u32,
        interval_ms: u32,
    ) -> Result<(), ChatSendError> {
        if let Some(&prev_ms) = self.last_sent_ms.get(&key) {
            let elapsed = now_ms.wrapping_sub(prev_ms);
            if elapsed < interval_ms {
                return Err(ChatSendError::RateLimited {
                    retry_after_ms: interval_ms - elapsed,
                });
            }
        }
        Ok(())
    }

    fn record_recent_whisper(&mut self, name: &str) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        let lower = trimmed.to_lowercase();
        self.recent_whispers
            .retain(|existing| existing.to_lowercase() != lower);
        self.recent_whispers.push_front(trimmed.to_string());
        while self.recent_whispers.len() > MAX_RECENT_WHISPERS {
            self.recent_whispers.pop_back();
        }
        self.revision = self.revision.wrapping_add(1);
    }

    fn push_message(&mut self, source: ChatMessageSource, text: String) {
        while self.messages.len() >= DEFAULT_MAX_HISTORY {
            self.messages.pop_front();
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.messages
            .push_back(DeliveredChatMessage { seq, source, text });
        self.revision = self.revision.wrapping_add(1);
    }

    fn local_name_or_empty(&self) -> String {
        self.local_player_name.clone().unwrap_or_default()
    }
}

fn validate_channel_policy(kind: ChatChannelKind, text: &str) -> Result<(), ChatSendError> {
    let trimmed = text.trim_start();
    match kind {
        ChatChannelKind::City => Err(ChatSendError::ChannelReadOnly),
        ChatChannelKind::Gm => {
            let has_prefix = trimmed.starts_with('?')
                || trimmed
                    .get(..4)
                    .is_some_and(|p| p.eq_ignore_ascii_case("[gm]"));
            if has_prefix {
                Ok(())
            } else {
                Err(ChatSendError::GmPrefixRequired)
            }
        }
        _ => {
            if trimmed
                .get(..3)
                .is_some_and(|p| p.eq_ignore_ascii_case("?gm"))
            {
                Err(ChatSendError::GmPrefixForbidden)
            } else {
                Ok(())
            }
        }
    }
}

fn classify_channel(channel_id: u32, name: &str, cost: u8) -> ChatChannelKind {
    if channel_id == TONG_CHANNEL_ID || name == "Bang hội" {
        ChatChannelKind::Tong
    } else if channel_id == GM_CHANNEL_ID || name == "GM" {
        ChatChannelKind::Gm
    } else if cost == DYN_CHANNEL_COST {
        ChatChannelKind::Dynamic
    } else if name == "Tổ" {
        ChatChannelKind::Team
    } else if name.starts_with("Faction#") {
        ChatChannelKind::Faction
    } else if matches!(name, "Cận" | "Gần") {
        ChatChannelKind::Nearby
    } else if name == "Thế giới" {
        ChatChannelKind::World
    } else if name == "Thành" {
        ChatChannelKind::City
    } else if name.starts_with("TongUnion#") {
        ChatChannelKind::TongUnion
    } else {
        ChatChannelKind::Other
    }
}

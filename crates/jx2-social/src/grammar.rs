use crate::store::{GM_CHANNEL_ID, TONG_CHANNEL_ID};
use crate::view::{
    ChatChannelInfo, ChatChannelKind, ChatMessageSource, ChatSendError, ChatSendRequest,
    DeliveredChatMessage,
};

const TARGET_MAX_BYTES: usize = 31;
const ITEM_OPEN_PREFIX: &str = "<item=";
const ITEM_CLOSE_TAG: &str = "</item>";
pub const CHAT_SENT_FILTER_PATH: &str = r"\settings\chatsentfilter.txt";

/// One profanity/pattern rule loaded from `\settings\chatsentfilter.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatFilterRule {
    pub exact: bool,
    pub pattern: String,
}

/// Outbound chat filter parsed from `\settings\chatsentfilter.txt` (`@+` substring, `=` exact).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatSentFilter {
    rules: Vec<ChatFilterRule>,
}

impl ChatSentFilter {
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Self {
        let mut rules = Vec::new();
        for raw_line in bytes.split(|&b| b == b'\n') {
            let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
            let decoded = jx2_data::tcvn3_to_utf8(line);
            let trimmed = decoded.trim();
            if trimmed.is_empty() || trimmed.starts_with("//") {
                continue;
            }
            if let Some(pat) = trimmed.strip_prefix("@+") {
                let unescaped = pat.replace(r"\.", ".").trim().to_lowercase();
                if !unescaped.is_empty() {
                    rules.push(ChatFilterRule {
                        exact: false,
                        pattern: unescaped,
                    });
                }
            } else if let Some(pat) = trimmed.strip_prefix('=') {
                let exact_pat = pat.trim();
                if !exact_pat.is_empty() {
                    rules.push(ChatFilterRule {
                        exact: true,
                        pattern: exact_pat.to_owned(),
                    });
                }
            } else {
                let unescaped = trimmed.replace(r"\.", ".").to_lowercase();
                if !unescaped.is_empty() {
                    rules.push(ChatFilterRule {
                        exact: false,
                        pattern: unescaped,
                    });
                }
            }
        }
        Self { rules }
    }

    #[must_use]
    pub fn matches(&self, text: &str) -> bool {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return false;
        }
        let lower = trimmed.to_lowercase();
        self.rules.iter().any(|rule| {
            if rule.exact {
                trimmed == rule.pattern
            } else {
                lower.contains(&rule.pattern)
            }
        })
    }

    #[must_use]
    pub fn rules(&self) -> &[ChatFilterRule] {
        &self.rules
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.rules.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
}

/// Legacy 5-tab chat filter (`0x181bce67` `[ChatTab]`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ChatTabFilter {
    #[default]
    All,
    Whisper,
    System,
    Faction,
    Tong,
}

impl ChatTabFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Whisper,
        Self::System,
        Self::Faction,
        Self::Tong,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "Tổng hợp",
            Self::Whisper => "Mật",
            Self::System => "Hệ thống",
            Self::Faction => "Môn phái",
            Self::Tong => "Bang phái",
        }
    }

    #[must_use]
    pub fn matches(self, msg: &DeliveredChatMessage, channels: &[ChatChannelInfo]) -> bool {
        match self {
            Self::All => true,
            Self::Whisper => matches!(msg.source, ChatMessageSource::Whisper { .. }),
            Self::System => {
                matches!(msg.source, ChatMessageSource::System)
                    || matches!(
                        msg.source,
                        ChatMessageSource::Channel { channel_id, .. }
                            if channel_id == GM_CHANNEL_ID
                                || channels.iter().any(|c| {
                                    c.channel_id == channel_id && c.kind == ChatChannelKind::Gm
                                })
                    )
            }
            Self::Faction => matches!(
                msg.source,
                ChatMessageSource::Channel { channel_id, .. }
                    if channels.iter().any(|c| {
                        c.channel_id == channel_id && c.kind == ChatChannelKind::Faction
                    })
            ),
            Self::Tong => matches!(
                msg.source,
                ChatMessageSource::Channel { channel_id, .. }
                    if channel_id == TONG_CHANNEL_ID
                        || channels.iter().any(|c| {
                            c.channel_id == channel_id
                                && matches!(
                                    c.kind,
                                    ChatChannelKind::Tong | ChatChannelKind::TongUnion
                                )
                        })
            ),
        }
    }
}

/// Rich-text span inside a chat message (`<item=g,d,p>...</item>` or plain text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatRichSpan {
    Text(String),
    ItemLink {
        genre: u16,
        detail: u16,
        particular: u16,
        label: String,
    },
}

/// Formats an item link tag, wrapping `label` in `[...]` when not already bracketed.
#[must_use]
pub fn format_item_link(genre: u16, detail: u16, particular: u16, label: &str) -> String {
    if label.starts_with('[') && label.ends_with(']') {
        format!("<item={genre},{detail},{particular}>{label}</item>")
    } else {
        format!("<item={genre},{detail},{particular}>[{label}]</item>")
    }
}

/// Parses `<item=g,d,p>...</item>` spans without regex, degrading malformed/unclosed tags to text.
#[must_use]
pub fn parse_chat_rich_spans(text: &str) -> Vec<ChatRichSpan> {
    if text.is_empty() {
        return Vec::new();
    }

    let mut spans = Vec::new();
    let mut cursor = 0;

    while cursor < text.len() {
        let Some(rel_start) = text[cursor..].find(ITEM_OPEN_PREFIX) else {
            push_text_span(&mut spans, &text[cursor..]);
            break;
        };

        let tag_start = cursor + rel_start;
        let header_start = tag_start + ITEM_OPEN_PREFIX.len();

        if let Some((genre, detail, particular, label_start)) =
            parse_item_header(text, header_start)
        {
            if let Some(rel_close) = text[label_start..].find(ITEM_CLOSE_TAG) {
                let close_start = label_start + rel_close;
                push_text_span(&mut spans, &text[cursor..tag_start]);
                spans.push(ChatRichSpan::ItemLink {
                    genre,
                    detail,
                    particular,
                    label: text[label_start..close_start].to_string(),
                });
                cursor = close_start + ITEM_CLOSE_TAG.len();
                continue;
            }
        }

        // Advance past "<item=" so malformed or unclosed tags degrade to text without eating later valid tags.
        push_text_span(&mut spans, &text[cursor..header_start]);
        cursor = header_start;
    }

    spans
}

fn push_text_span(spans: &mut Vec<ChatRichSpan>, slice: &str) {
    if slice.is_empty() {
        return;
    }
    if let Some(ChatRichSpan::Text(existing)) = spans.last_mut() {
        existing.push_str(slice);
    } else {
        spans.push(ChatRichSpan::Text(slice.to_string()));
    }
}

fn parse_item_header(text: &str, start: usize) -> Option<(u16, u16, u16, usize)> {
    let (genre, pos) = parse_u16_component(text, start, b',')?;
    let (detail, pos) = parse_u16_component(text, pos, b',')?;
    let (particular, pos) = parse_u16_component(text, pos, b'>')?;
    Some((genre, detail, particular, pos))
}

fn parse_u16_component(text: &str, start: usize, delimiter: u8) -> Option<(u16, usize)> {
    let bytes = text.as_bytes();
    let mut end = start;
    while end < bytes.len() && bytes[end].is_ascii_digit() && end - start < 5 {
        end += 1;
    }
    if end == start || end >= bytes.len() || bytes[end] != delimiter {
        return None;
    }
    let value = text[start..end].parse::<u16>().ok()?;
    Some((value, end + 1))
}

/// Parses legacy `/TargetName msg`, `&Alias msg`, `#msg`, `!msg`, or active-channel input.
pub fn parse_chat_input(
    raw: &str,
    channels: &[ChatChannelInfo],
    active_channel_id: Option<u32>,
) -> Result<ChatSendRequest, ChatSendError> {
    if let Some(rest) = raw.strip_prefix('/') {
        if rest.is_empty() || rest.starts_with(' ') {
            return Err(ChatSendError::InvalidTarget);
        }
        let Some((target, body)) = rest.split_once(' ') else {
            return Err(ChatSendError::EmptyMessage);
        };
        if body.trim().is_empty() {
            return Err(ChatSendError::EmptyMessage);
        }
        let target_len = jx2_data::utf8_to_tcvn3(target).len();
        if !(1..=TARGET_MAX_BYTES).contains(&target_len) {
            return Err(ChatSendError::InvalidTarget);
        }
        return Ok(ChatSendRequest::Whisper {
            target: target.to_string(),
            text: body.to_string(),
        });
    }

    if let Some(rest) = raw.strip_prefix('&') {
        let Some((channel, body)) = split_alias_channel_and_body(rest, channels)? else {
            return Err(ChatSendError::ChannelNotSubscribed);
        };
        return Ok(ChatSendRequest::Channel {
            channel_id: channel.channel_id,
            text: body.to_string(),
        });
    }

    if let Some(rest) = raw.strip_prefix('#') {
        return parse_shortcut_channel(rest, channels, ChatChannelKind::Team);
    }

    if let Some(rest) = raw.strip_prefix('!') {
        return parse_shortcut_channel(rest, channels, ChatChannelKind::Tong);
    }

    if raw.trim().is_empty() {
        return Err(ChatSendError::EmptyMessage);
    }

    let channel_id = active_channel_id
        .filter(|id| channels.iter().any(|c| c.channel_id == *id))
        .ok_or(ChatSendError::ChannelNotSubscribed)?;
    Ok(ChatSendRequest::Channel {
        channel_id,
        text: raw.to_string(),
    })
}

fn parse_shortcut_channel(
    rest: &str,
    channels: &[ChatChannelInfo],
    kind: ChatChannelKind,
) -> Result<ChatSendRequest, ChatSendError> {
    let body = rest.trim_start();
    if body.trim().is_empty() {
        return Err(ChatSendError::EmptyMessage);
    }
    let channel = channels
        .iter()
        .find(|c| {
            c.kind == kind || (kind == ChatChannelKind::Tong && c.channel_id == TONG_CHANNEL_ID)
        })
        .ok_or(ChatSendError::ChannelNotSubscribed)?;
    Ok(ChatSendRequest::Channel {
        channel_id: channel.channel_id,
        text: body.to_string(),
    })
}

fn split_alias_channel_and_body<'a>(
    rest: &'a str,
    channels: &'a [ChatChannelInfo],
) -> Result<Option<(&'a ChatChannelInfo, &'a str)>, ChatSendError> {
    let Some((_, first_tail)) = rest.split_once(' ') else {
        return Err(ChatSendError::EmptyMessage);
    };

    let trimmed = rest.trim_end();
    if !trimmed.is_empty() && resolve_alias_channel(trimmed, channels).is_some() {
        return Err(ChatSendError::EmptyMessage);
    }

    for (space_idx, _) in rest.rmatch_indices(' ') {
        let alias = &rest[..space_idx];
        if alias.is_empty() {
            continue;
        }
        if let Some(channel) = resolve_alias_channel(alias, channels) {
            let body = &rest[space_idx + 1..];
            if body.trim().is_empty() {
                return Err(ChatSendError::EmptyMessage);
            }
            return Ok(Some((channel, body)));
        }
    }

    if first_tail.trim().is_empty() {
        return Err(ChatSendError::EmptyMessage);
    }
    Ok(None)
}

fn resolve_alias_channel<'a>(
    alias: &str,
    channels: &'a [ChatChannelInfo],
) -> Option<&'a ChatChannelInfo> {
    let lower = alias.to_lowercase();
    if let Some(direct) = channels.iter().find(|c| c.name.to_lowercase() == lower) {
        return Some(direct);
    }
    let kind = alias_to_channel_kind(&lower)?;
    channels.iter().find(|c| c.kind == kind)
}

fn alias_to_channel_kind(lower_alias: &str) -> Option<ChatChannelKind> {
    match lower_alias {
        "đội" | "t" | "tổ" => Some(ChatChannelKind::Team),
        "cung" | "sj" | "thế giới" => Some(ChatChannelKind::World),
        "phái" => Some(ChatChannelKind::Faction),
        "chửi" | "cận" | "gần" => Some(ChatChannelKind::Nearby),
        "gm" | "hệ thống" => Some(ChatChannelKind::Gm),
        "c" | "thành" | "cs" => Some(ChatChannelKind::City),
        "đồng ý" | "bang hội" | "bang" => Some(ChatChannelKind::Tong),
        "minh" => Some(ChatChannelKind::TongUnion),
        "tự" => Some(ChatChannelKind::Dynamic),
        _ => None,
    }
}

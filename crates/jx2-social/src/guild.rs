use std::collections::VecDeque;

use jx2_protocol::{C2sNewTongHandler, S2cNewTongHandler};

pub const MAX_RECENT_GUILD_EVENTS: usize = 20;
pub const MAX_GUILD_MEMBER_NAME_TCVN3_BYTES: usize = 31;
pub const MAX_GUILD_TEXT_TCVN3_BYTES: usize = 128;

/// One guild event feed entry from `S2C 0x62 sub 0x35` (`NewEvent`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildEventEntry {
    pub timestamp_or_id: u32,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuildNoticeKind {
    Ack,
    Error,
    MembershipCleared,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildNotice {
    pub kind: GuildNoticeKind,
    pub text: String,
}

/// Authoritative FEAT-17 -> FEAT-15 read-only guild overview projection.
///
/// Identity fields (`tong_name`, `tong_title`, `tong_name_id`, `tong_figure`, `tong_flag`) are
/// projected live from local `WorldEntity` rather than duplicated in `GuildStore`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuildPanelView {
    NotInGuild {
        last_notice: Option<GuildNotice>,
    },
    MemberSummary {
        tong_name: String,
        tong_title: String,
        tong_name_id: u32,
        tong_figure: u32,
        tong_flag: u8,
        level: Option<u32>,
        population: Option<u32>,
        rank: Option<u8>,
        cash: Option<u32>,
        recent_events: Vec<GuildEventEntry>,
        last_notice: Option<GuildNotice>,
    },
}

/// Guild action intent dispatched from FEAT-15 UI to `GameSession::request_guild_action`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuildActionRequest {
    RefreshBaseInfo,
    LeaveGuild,
    KickMember { member_name: String },
    UpdateRule { text: String },
    PostNotice { text: String },
    Unsupported { label: &'static str },
}

/// Client-side pre-send rejection reasons for [`GuildActionRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuildActionError {
    Disconnected,
    NotInGuild,
    EmptyInput,
    InputTooLong,
    Unsupported(&'static str),
}

/// Membership side-effect signaled by [`GuildStore::apply_telemetry_or_notice`] for `WorldState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuildMembershipEffect {
    None,
    ApplyBaseInfo,
    ClearMembership,
}

/// Guild-wide telemetry, event feed, and action-ack notices (zero duplicated identity fields).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuildStore {
    level: Option<u32>,
    population: Option<u32>,
    rank: Option<u8>,
    cash: Option<u32>,
    recent_events: VecDeque<GuildEventEntry>,
    last_notice: Option<GuildNotice>,
}

impl GuildStore {
    #[must_use]
    pub fn level(&self) -> Option<u32> {
        self.level
    }

    #[must_use]
    pub fn population(&self) -> Option<u32> {
        self.population
    }

    #[must_use]
    pub fn rank(&self) -> Option<u8> {
        self.rank
    }

    #[must_use]
    pub fn cash(&self) -> Option<u32> {
        self.cash
    }

    #[must_use]
    pub fn recent_events(&self) -> &VecDeque<GuildEventEntry> {
        &self.recent_events
    }

    #[must_use]
    pub fn last_notice(&self) -> Option<&GuildNotice> {
        self.last_notice.as_ref()
    }

    /// Applies telemetry, ack/error notices, and membership-reset effects from `S2C 0x62`.
    pub fn apply_telemetry_or_notice(&mut self, pkt: &S2cNewTongHandler) -> GuildMembershipEffect {
        match pkt {
            S2cNewTongHandler::BaseInfo(_) => GuildMembershipEffect::ApplyBaseInfo,
            S2cNewTongHandler::LevelUp { level } => {
                self.level = Some(*level);
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::Population { population } => {
                self.population = Some(*population);
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::Rank { rank } => {
                self.rank = Some(*rank);
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::Cash { cash } => {
                self.cash = Some(*cash);
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::NewEvent {
                timestamp_or_id,
                message,
            } => {
                if self.recent_events.len() >= MAX_RECENT_GUILD_EVENTS {
                    self.recent_events.pop_front();
                }
                self.recent_events.push_back(GuildEventEntry {
                    timestamp_or_id: *timestamp_or_id,
                    message: message.clone(),
                });
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::KickAck { member_name } => {
                self.last_notice = Some(GuildNotice {
                    kind: GuildNoticeKind::Ack,
                    text: format!("Kicked guild member: {member_name}"),
                });
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::RuleUpdated => {
                self.last_notice = Some(GuildNotice {
                    kind: GuildNoticeKind::Ack,
                    text: "Guild rule updated".to_string(),
                });
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::NoticePosted => {
                self.last_notice = Some(GuildNotice {
                    kind: GuildNoticeKind::Ack,
                    text: "Guild notice posted".to_string(),
                });
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::LeaveAck => {
                self.clear_telemetry();
                self.last_notice = Some(GuildNotice {
                    kind: GuildNoticeKind::MembershipCleared,
                    text: "Left guild".to_string(),
                });
                GuildMembershipEffect::ClearMembership
            }
            S2cNewTongHandler::KickedNotice => {
                self.clear_telemetry();
                self.last_notice = Some(GuildNotice {
                    kind: GuildNoticeKind::MembershipCleared,
                    text: "Removed from guild".to_string(),
                });
                GuildMembershipEffect::ClearMembership
            }
            S2cNewTongHandler::TongDeleted => {
                self.clear_telemetry();
                self.last_notice = Some(GuildNotice {
                    kind: GuildNoticeKind::MembershipCleared,
                    text: "Guild disbanded".to_string(),
                });
                GuildMembershipEffect::ClearMembership
            }
            S2cNewTongHandler::RemovedSilent => {
                self.clear_telemetry();
                GuildMembershipEffect::ClearMembership
            }
            S2cNewTongHandler::ErrorNotice { op_code, err_code } => {
                self.last_notice = Some(GuildNotice {
                    kind: GuildNoticeKind::Error,
                    text: format!("Guild action error (op=0x{op_code:02x}, code={err_code})"),
                });
                if *op_code == C2sNewTongHandler::REFRESH_BASE_INFO_SUB {
                    self.clear_telemetry();
                    GuildMembershipEffect::ClearMembership
                } else {
                    GuildMembershipEffect::None
                }
            }
            S2cNewTongHandler::ChatArrival { .. }
            | S2cNewTongHandler::MemberList { .. }
            | S2cNewTongHandler::RuleText { .. }
            | S2cNewTongHandler::PostNoticeText { .. }
            | S2cNewTongHandler::RelayListReady { .. }
            | S2cNewTongHandler::MemberLiveness { .. }
            | S2cNewTongHandler::AllEvents { .. }
            | S2cNewTongHandler::UnknownSub { .. } => GuildMembershipEffect::None,
        }
    }

    /// Clears guild telemetry and event history while preserving `last_notice`.
    pub fn clear_telemetry(&mut self) {
        self.level = None;
        self.population = None;
        self.rank = None;
        self.cash = None;
        self.recent_events.clear();
    }

    /// Clears all telemetry, event history, and `last_notice` (e.g. on role change).
    pub fn reset(&mut self) {
        self.clear_telemetry();
        self.last_notice = None;
    }
}

/// Validates a [`GuildActionRequest`] and builds the corresponding `C2S 0x48` packet.
pub fn validate_guild_action(
    in_guild: bool,
    req: GuildActionRequest,
) -> Result<C2sNewTongHandler, GuildActionError> {
    match req {
        GuildActionRequest::Unsupported { label } => Err(GuildActionError::Unsupported(label)),
        GuildActionRequest::RefreshBaseInfo => Ok(C2sNewTongHandler::RefreshBaseInfo),
        GuildActionRequest::LeaveGuild => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            Ok(C2sNewTongHandler::LeaveGuild)
        }
        GuildActionRequest::KickMember { member_name } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            let trimmed = trim_and_validate_tcvn3(&member_name, MAX_GUILD_MEMBER_NAME_TCVN3_BYTES)?;
            Ok(C2sNewTongHandler::KickMember {
                member_name: trimmed,
            })
        }
        GuildActionRequest::UpdateRule { text } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            let trimmed = trim_and_validate_tcvn3(&text, MAX_GUILD_TEXT_TCVN3_BYTES)?;
            Ok(C2sNewTongHandler::UpdateRule { text: trimmed })
        }
        GuildActionRequest::PostNotice { text } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            let trimmed = trim_and_validate_tcvn3(&text, MAX_GUILD_TEXT_TCVN3_BYTES)?;
            Ok(C2sNewTongHandler::PostNotice { text: trimmed })
        }
    }
}

fn trim_and_validate_tcvn3(input: &str, max_bytes: usize) -> Result<String, GuildActionError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(GuildActionError::EmptyInput);
    }
    if jx2_data::utf8_to_tcvn3(trimmed).len() > max_bytes {
        return Err(GuildActionError::InputTooLong);
    }
    Ok(trimmed.to_string())
}

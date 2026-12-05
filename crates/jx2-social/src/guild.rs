use std::collections::{BTreeMap, VecDeque};

use jx2_protocol::{C2sNewTongHandler, S2cNewTongHandler};

pub const MAX_RECENT_GUILD_EVENTS: usize = 20;
pub const MAX_GUILD_MEMBER_NAME_TCVN3_BYTES: usize = 31;
pub const MAX_GUILD_TEXT_TCVN3_BYTES: usize = 128;
pub const GUILD_REFRESH_COOLDOWN_MS: u64 = 60_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GuildMemberSortKey {
    #[default]
    Name,
    Level,
    Title,
    Contribution,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildMemberView {
    pub rank_kind: u8,
    pub name: String,
    pub title: String,
    pub sex_or_route: u8,
    pub online: bool,
    pub level: u8,
    pub weekly_liveness: u32,
    pub contribution: u32,
}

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
        personal_liveness: Option<u32>,
        rule_text: String,
        notice_text: String,
        members: Vec<GuildMemberView>,
        online_member_count: usize,
        recent_events: Vec<GuildEventEntry>,
        last_notice: Option<GuildNotice>,
    },
}

/// Guild action intent dispatched from FEAT-15 UI to `GameSession::request_guild_action`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuildActionRequest {
    RefreshBaseInfo,
    QueryRosterAllRanks,
    QueryMemberPage {
        rank_kind: u8,
        start_index: u16,
        count: u16,
    },
    QueryRule,
    QueryNotice,
    QueryAllEvents,
    LeaveGuild,
    KickMember {
        member_name: String,
    },
    UpdateRule {
        text: String,
    },
    PostNotice {
        text: String,
    },
    Unsupported {
        label: &'static str,
    },
}

/// Client-side pre-send rejection reasons for [`GuildActionRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuildActionError {
    Disconnected,
    NotInGuild,
    EmptyInput,
    InputTooLong,
    RefreshCooldown { retry_after_ms: u64 },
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
    personal_liveness: Option<u32>,
    rule_text: String,
    notice_text: String,
    roster_by_rank: BTreeMap<u8, Vec<GuildMemberView>>,
    recent_events: VecDeque<GuildEventEntry>,
    last_notice: Option<GuildNotice>,
    last_roster_refresh_ms: Option<u64>,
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
    pub fn personal_liveness(&self) -> Option<u32> {
        self.personal_liveness
    }

    #[must_use]
    pub fn rule_text(&self) -> &str {
        &self.rule_text
    }

    #[must_use]
    pub fn notice_text(&self) -> &str {
        &self.notice_text
    }

    #[must_use]
    pub fn members(&self) -> Vec<GuildMemberView> {
        self.roster_by_rank
            .range(1..=6)
            .flat_map(|(_, list)| list.iter().cloned())
            .collect()
    }

    #[must_use]
    pub fn online_member_count(&self) -> usize {
        self.roster_by_rank
            .range(1..=6)
            .flat_map(|(_, list)| list.iter())
            .filter(|member| member.online)
            .count()
    }

    #[must_use]
    pub fn recent_events(&self) -> &VecDeque<GuildEventEntry> {
        &self.recent_events
    }

    #[must_use]
    pub fn last_notice(&self) -> Option<&GuildNotice> {
        self.last_notice.as_ref()
    }

    /// Enforces the 60s `BtnRefresh` cooldown; `Option<u64>` avoids false rejections at `now_ms = 0`.
    pub fn check_and_mark_refresh(&mut self, now_ms: u64) -> Result<(), GuildActionError> {
        if let Some(last_ms) = self.last_roster_refresh_ms {
            let elapsed = now_ms.saturating_sub(last_ms);
            if elapsed < GUILD_REFRESH_COOLDOWN_MS {
                return Err(GuildActionError::RefreshCooldown {
                    retry_after_ms: GUILD_REFRESH_COOLDOWN_MS - elapsed,
                });
            }
        }
        self.last_roster_refresh_ms = Some(now_ms);
        Ok(())
    }

    /// Applies telemetry, ack/error notices, and membership-reset effects from `S2C 0x62`.
    pub fn apply_telemetry_or_notice(
        &mut self,
        pkt: &S2cNewTongHandler,
        local_player_name: Option<&str>,
    ) -> GuildMembershipEffect {
        match pkt {
            S2cNewTongHandler::BaseInfo(info) => {
                self.population = Some(info.population());
                self.level = Some(info.level());
                self.cash = Some(info.cash());
                self.personal_liveness = Some(info.personal_liveness());
                GuildMembershipEffect::ApplyBaseInfo
            }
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
            S2cNewTongHandler::MemberList {
                rank_kind, members, ..
            } => {
                if (1..=6).contains(rank_kind) {
                    let mapped = members
                        .iter()
                        .map(|m| GuildMemberView {
                            rank_kind: *rank_kind,
                            name: m.name.clone(),
                            title: m.title.clone(),
                            sex_or_route: m.sex_or_route,
                            online: m.online,
                            level: m.level,
                            weekly_liveness: m.weekly_liveness,
                            contribution: m.contribution,
                        })
                        .collect();
                    self.roster_by_rank.insert(*rank_kind, mapped);
                }
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::RuleText { text, .. } => {
                self.rule_text = text.clone();
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::PostNoticeText { has_post, text, .. } => {
                if *has_post {
                    self.notice_text = text.clone();
                } else {
                    self.notice_text.clear();
                }
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::MemberLiveness {
                member_name,
                liveness,
            } => {
                for members in self.roster_by_rank.values_mut() {
                    for member in members {
                        if member.name == *member_name {
                            member.weekly_liveness = *liveness;
                        }
                    }
                }
                if local_player_name.is_some_and(|local_name| local_name == member_name) {
                    self.personal_liveness = Some(*liveness);
                }
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::AllEvents { entries } => {
                self.recent_events.clear();
                for entry in entries.iter().take(MAX_RECENT_GUILD_EVENTS) {
                    self.recent_events.push_back(GuildEventEntry {
                        timestamp_or_id: entry.timestamp_or_id,
                        message: entry.message.clone(),
                    });
                }
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::ChatArrival { .. }
            | S2cNewTongHandler::RelayListReady { .. }
            | S2cNewTongHandler::UnknownSub { .. } => GuildMembershipEffect::None,
        }
    }

    /// Clears guild telemetry, roster, boards, cooldown, and event history while preserving `last_notice`.
    pub fn clear_telemetry(&mut self) {
        self.level = None;
        self.population = None;
        self.rank = None;
        self.cash = None;
        self.personal_liveness = None;
        self.rule_text.clear();
        self.notice_text.clear();
        self.roster_by_rank.clear();
        self.recent_events.clear();
        self.last_roster_refresh_ms = None;
    }

    /// Clears all telemetry, event history, and `last_notice` (e.g. on role change).
    pub fn reset(&mut self) {
        self.clear_telemetry();
        self.last_notice = None;
    }
}

/// Validates a [`GuildActionRequest`] and builds the corresponding `C2S 0x48` packet sequence.
pub fn validate_guild_action_packets(
    in_guild: bool,
    req: GuildActionRequest,
) -> Result<Vec<C2sNewTongHandler>, GuildActionError> {
    match req {
        GuildActionRequest::Unsupported { label } => Err(GuildActionError::Unsupported(label)),
        GuildActionRequest::RefreshBaseInfo => Ok(vec![C2sNewTongHandler::RefreshBaseInfo]),
        GuildActionRequest::QueryRosterAllRanks => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            Ok((1..=6)
                .map(|rank_kind| C2sNewTongHandler::QueryMemberList {
                    rank_kind,
                    start_index: 0,
                    count: 30,
                })
                .collect())
        }
        GuildActionRequest::QueryMemberPage {
            rank_kind,
            start_index,
            count,
        } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            if !(1..=6).contains(&rank_kind) {
                return Err(GuildActionError::Unsupported("InvalidRankKind"));
            }
            Ok(vec![C2sNewTongHandler::QueryMemberList {
                rank_kind,
                start_index,
                count,
            }])
        }
        GuildActionRequest::QueryRule => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            Ok(vec![C2sNewTongHandler::QueryRule])
        }
        GuildActionRequest::QueryNotice => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            Ok(vec![C2sNewTongHandler::QueryNotice])
        }
        GuildActionRequest::QueryAllEvents => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            Ok(vec![C2sNewTongHandler::QueryAllEvents])
        }
        GuildActionRequest::LeaveGuild => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            Ok(vec![C2sNewTongHandler::LeaveGuild])
        }
        GuildActionRequest::KickMember { member_name } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            let trimmed = trim_and_validate_tcvn3(&member_name, MAX_GUILD_MEMBER_NAME_TCVN3_BYTES)?;
            Ok(vec![C2sNewTongHandler::KickMember {
                member_name: trimmed,
            }])
        }
        GuildActionRequest::UpdateRule { text } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            let trimmed = trim_and_validate_tcvn3(&text, MAX_GUILD_TEXT_TCVN3_BYTES)?;
            Ok(vec![C2sNewTongHandler::UpdateRule { text: trimmed }])
        }
        GuildActionRequest::PostNotice { text } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            let trimmed = trim_and_validate_tcvn3(&text, MAX_GUILD_TEXT_TCVN3_BYTES)?;
            Ok(vec![C2sNewTongHandler::PostNotice { text: trimmed }])
        }
    }
}

/// Validates a single-packet [`GuildActionRequest`] and builds the corresponding `C2S 0x48` packet.
pub fn validate_guild_action(
    in_guild: bool,
    req: GuildActionRequest,
) -> Result<C2sNewTongHandler, GuildActionError> {
    let packets = validate_guild_action_packets(in_guild, req)?;
    packets
        .into_iter()
        .next()
        .ok_or(GuildActionError::Unsupported("EmptyAction"))
}

/// Filters guild members by online presence and sorts them by `sort_key` with a name tie-breaker.
#[must_use]
pub fn filter_and_sort_members(
    members: &[GuildMemberView],
    online_only: bool,
    sort_key: GuildMemberSortKey,
    ascending: bool,
) -> Vec<GuildMemberView> {
    let mut filtered: Vec<GuildMemberView> = members
        .iter()
        .filter(|member| !online_only || member.online)
        .cloned()
        .collect();
    filtered.sort_by(|a, b| {
        let primary = match sort_key {
            GuildMemberSortKey::Name => a.name.cmp(&b.name),
            GuildMemberSortKey::Level => a.level.cmp(&b.level),
            GuildMemberSortKey::Title => a.title.cmp(&b.title),
            GuildMemberSortKey::Contribution => a.contribution.cmp(&b.contribution),
        };
        let ordered = if ascending {
            primary
        } else {
            primary.reverse()
        };
        ordered.then_with(|| a.name.cmp(&b.name))
    });
    filtered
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

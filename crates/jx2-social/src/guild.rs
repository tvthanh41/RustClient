use std::collections::{BTreeMap, VecDeque};

use jx2_protocol::{
    C2sNewTongHandler, C2sTongCreatePayload, C2sTongSub0bPayload, C2sTongSub1cPayload,
    S2cNewTongHandler,
};

pub const MAX_RECENT_GUILD_EVENTS: usize = 20;
pub const MAX_GUILD_MEMBER_NAME_TCVN3_BYTES: usize = 31;
pub const MAX_GUILD_TEXT_TCVN3_BYTES: usize = 128;
pub const MAX_GUILD_DECLARATION_TCVN3_BYTES: usize = 128;
pub const MAX_GUILD_TREASURY_SILVER_COPPER: u32 = 5_000_000;
pub const GUILD_REFRESH_COOLDOWN_MS: u64 = 60_000;
pub const TONG_TOTEM_PATH: &str = r"\settings\tongsetting\tongtotem.txt";

/// One totem definition row parsed from `\settings\tongsetting\tongtotem.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TongTotemEntry {
    pub id: u32,
    pub name: String,
    pub shop_level: u32,
    pub templete: String,
    pub offset_x: i32,
    pub offset_y: i32,
    pub scale: u32,
    pub cash_cost_per_week: u32,
}

/// Parses `\settings\tongsetting\tongtotem.txt` TSV bytes (TCVN3 -> UTF-8).
#[must_use]
pub fn parse_tong_totem_tsv(bytes: &[u8]) -> Vec<TongTotemEntry> {
    let mut entries = Vec::new();
    let mut header_seen = false;
    let mut col_idx = [0usize, 1, 2, 3, 4, 5, 6, 7];

    for raw_line in bytes.split(|&b| b == b'\n') {
        let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        if line.iter().all(|b| b.is_ascii_whitespace()) {
            continue;
        }
        let cols: Vec<String> = line
            .split(|&b| b == b'\t')
            .map(|c| jx2_data::tcvn3_to_utf8(c.trim_ascii()).trim().to_owned())
            .collect();
        if !header_seen {
            header_seen = true;
            if cols
                .first()
                .is_some_and(|first| first.eq_ignore_ascii_case("ID"))
            {
                let find_col = |name: &str, default: usize| -> usize {
                    cols.iter()
                        .position(|c| c.eq_ignore_ascii_case(name))
                        .unwrap_or(default)
                };
                col_idx = [
                    find_col("ID", 0),
                    find_col("Name", 1),
                    find_col("ShopLevel", 2),
                    find_col("Templete", 3),
                    find_col("OffsetX", 4),
                    find_col("OffsetY", 5),
                    find_col("Scale", 6),
                    find_col("CashCostPerWeek", 7),
                ];
                continue;
            }
        }

        let get_col = |idx: usize| cols.get(idx).map(String::as_str).unwrap_or("");
        let Ok(id) = get_col(col_idx[0]).parse::<u32>() else {
            continue;
        };
        let name = get_col(col_idx[1]).to_owned();
        let shop_level = get_col(col_idx[2]).parse::<u32>().unwrap_or(0);
        let templete = get_col(col_idx[3]).to_owned();
        let offset_x = get_col(col_idx[4]).parse::<i32>().unwrap_or(0);
        let offset_y = get_col(col_idx[5]).parse::<i32>().unwrap_or(0);
        let scale = get_col(col_idx[6]).parse::<u32>().unwrap_or(100);
        let cash_cost_per_week = get_col(col_idx[7]).parse::<u32>().unwrap_or(0);
        entries.push(TongTotemEntry {
            id,
            name,
            shop_level,
            templete,
            offset_x,
            offset_y,
            scale,
            cash_cost_per_week,
        });
    }
    entries
}

/// Per-member roster metadata stored in `GuildStore` side-map to keep `GuildMemberView` ABI stable.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GuildMemberMetadata {
    pub join_time: u32,
    pub salary_or_score: u32,
    pub last_logout_or_id: u32,
}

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
    CreateTong {
        tong_name: String,
        faction_or_title: String,
        declaration: String,
    },
    QueryTongInfoList {
        start_index: u16,
        count: u16,
    },
    FetchRelayList {
        list_kind: u8,
        list_id: u32,
    },
    ApplyAddTong {
        target_player_id: u32,
    },
    AgreeAddTong {
        applicant_id: u32,
        accept: bool,
    },
    /// Wire `C2S 0x48 sub 0x0b` (`z_unpacked.exe 0x00559c40`, 150 B): `4×32 B` names/titles + `4×u32` (`duty`/`prev_duty`/`right_mask_a`/`right_mask_b`).
    AppointMember {
        name_a: String,
        name_b: String,
        old_title: String,
        new_title: String,
        duty: u32,
        prev_duty: u32,
        right_mask_a: u32,
        right_mask_b: u32,
    },
    MasterDemise {
        target_name: String,
        param: u32,
    },
    SetDutyAgent {
        target_name: String,
        duty: u32,
    },
    RemoveDutyAgent,
    /// Server NO-OP stub `0x11` (`SO2GameSvrD 0x00832bae`, 20 B): always rejected as `GuildActionError::Unsupported`.
    DismissTong,
    QueryBaseByHash {
        tong_hash: u32,
    },
    PutResToTong {
        entries: Vec<(u8, u32)>,
    },
    GetResFromTong {
        entries: Vec<(u8, u32)>,
    },
    /// Server NO-OP stub `0x16` (`SO2GameSvrD 0x00833574`, 20 B): always rejected as `GuildActionError::Unsupported`.
    TransResTongToCity {
        entries: Vec<(u8, u32)>,
    },
    /// Server NO-OP stub `0x17` (`SO2GameSvrD 0x00833588`, 20 B): always rejected as `GuildActionError::Unsupported`.
    TransResCityToTong {
        entries: Vec<(u8, u32)>,
    },
    QueryCompList {
        flag: u8,
        param: u32,
    },
    QueryCityList {
        start_index: u16,
        count: u16,
    },
    ViewTongInfo {
        tong_id: u32,
    },
    /// Wire `C2S 0x48 sub 0x1c` (`z_unpacked.exe 0x00559b80`, 78 B): `2×32 B` strings + `2×u32` (`param1`/`param2` at `+0x46`/`+0x4a`).
    ModifyMemberTitle {
        member_name: String,
        new_title: String,
        param1: u32,
        param2: u32,
    },
    QueryTotemMaterial,
    TotemButtonClick {
        btn_id: u32,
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
    AlreadyInGuild,
    EmptyInput,
    InputTooLong,
    InvalidTarget,
    InvalidAmount,
    InvalidDuty,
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

/// Read-only `UiTongTotem` (`0x8ab9408f`) projection of the static catalog and live `S2C 0x62` totem state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuildTotemView {
    pub catalog: Vec<TongTotemEntry>,
    pub totem_id: Option<u32>,
    pub totem_param: Option<u32>,
    pub totem_materials: Option<[u32; 5]>,
}

/// Guild-wide telemetry, event feed, and action-ack notices (zero duplicated identity fields).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuildStore {
    level: Option<u32>,
    population: Option<u32>,
    rank: Option<u8>,
    cash: Option<u32>,
    personal_liveness: Option<u32>,
    role_slot_index: Option<u32>,
    member_right_flags: Option<u32>,
    duty_rank: Option<u32>,
    manage_status_flags: Option<u32>,
    header_meta: BTreeMap<u8, [u8; 9]>,
    post_meta: Option<[u8; 4]>,
    member_metadata: BTreeMap<String, GuildMemberMetadata>,
    totem_id: Option<u32>,
    totem_param: Option<u32>,
    totem_materials: Option<[u32; 5]>,
    totem_catalog: Vec<TongTotemEntry>,
    last_approve_register: Option<(u8, String)>,
    last_master_demise: Option<String>,
    duty_agent_removed_count: u32,
    pending_relay_lists: Vec<(u8, u32)>,
    unknown_sub_counts: BTreeMap<u8, usize>,
    last_unknown_sub: Option<(u8, usize)>,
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
    pub fn role_slot_index(&self) -> Option<u32> {
        self.role_slot_index
    }

    #[must_use]
    pub fn member_right_flags(&self) -> Option<u32> {
        self.member_right_flags
    }

    #[must_use]
    pub fn duty_rank(&self) -> Option<u32> {
        self.duty_rank
    }

    #[must_use]
    pub fn manage_status_flags(&self) -> Option<u32> {
        self.manage_status_flags
    }

    #[must_use]
    pub fn header_meta(&self, rank_kind: u8) -> Option<[u8; 9]> {
        self.header_meta.get(&rank_kind).copied()
    }

    #[must_use]
    pub fn post_meta(&self) -> Option<[u8; 4]> {
        self.post_meta
    }

    #[must_use]
    pub fn member_metadata(&self, name: &str) -> Option<GuildMemberMetadata> {
        self.member_metadata.get(name).copied()
    }

    #[must_use]
    pub fn totem_id(&self) -> Option<u32> {
        self.totem_id
    }

    #[must_use]
    pub fn totem_param(&self) -> Option<u32> {
        self.totem_param
    }

    #[must_use]
    pub fn totem_materials(&self) -> Option<[u32; 5]> {
        self.totem_materials
    }

    pub fn set_totem_catalog(&mut self, entries: Vec<TongTotemEntry>) {
        self.totem_catalog = entries;
    }

    #[must_use]
    pub fn totem_catalog(&self) -> &[TongTotemEntry] {
        &self.totem_catalog
    }

    /// Projects the static `tongtotem.txt` catalog alongside live `S2C 0x62` (`0x30`/`0x36`) totem fields.
    #[must_use]
    pub fn totem_view(&self) -> GuildTotemView {
        GuildTotemView {
            catalog: self.totem_catalog.clone(),
            totem_id: self.totem_id,
            totem_param: self.totem_param,
            totem_materials: self.totem_materials,
        }
    }

    #[must_use]
    pub fn last_approve_register(&self) -> Option<(u8, &str)> {
        self.last_approve_register
            .as_ref()
            .map(|(res, name)| (*res, name.as_str()))
    }

    #[must_use]
    pub fn last_master_demise(&self) -> Option<&str> {
        self.last_master_demise.as_deref()
    }

    #[must_use]
    pub fn duty_agent_removed_count(&self) -> u32 {
        self.duty_agent_removed_count
    }

    #[must_use]
    pub fn pending_relay_lists(&self) -> &[(u8, u32)] {
        &self.pending_relay_lists
    }

    pub fn take_pending_relay_lists(&mut self) -> Vec<(u8, u32)> {
        std::mem::take(&mut self.pending_relay_lists)
    }

    #[must_use]
    pub fn unknown_sub_counts(&self) -> &BTreeMap<u8, usize> {
        &self.unknown_sub_counts
    }

    #[must_use]
    pub fn last_unknown_sub(&self) -> Option<(u8, usize)> {
        self.last_unknown_sub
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
                self.role_slot_index = Some(info.role_slot_index());
                self.member_right_flags = Some(info.member_right_flags());
                self.duty_rank = Some(info.duty_rank());
                self.manage_status_flags = Some(info.manage_status_flags());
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
                rank_kind,
                header_meta,
                members,
            } => {
                if (1..=6).contains(rank_kind) {
                    self.header_meta.insert(*rank_kind, *header_meta);
                    let mapped = members
                        .iter()
                        .map(|m| {
                            self.member_metadata.insert(
                                m.name.clone(),
                                GuildMemberMetadata {
                                    join_time: m.join_time,
                                    salary_or_score: m.salary_or_score,
                                    last_logout_or_id: m.last_logout_or_id,
                                },
                            );
                            GuildMemberView {
                                rank_kind: *rank_kind,
                                name: m.name.clone(),
                                title: m.title.clone(),
                                sex_or_route: m.sex_or_route,
                                online: m.online,
                                level: m.level,
                                weekly_liveness: m.weekly_liveness,
                                contribution: m.contribution,
                            }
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
            S2cNewTongHandler::PostNoticeText {
                has_post,
                post_meta,
                text,
                ..
            } => {
                if *has_post {
                    self.post_meta = Some(*post_meta);
                    self.notice_text = text.clone();
                } else {
                    self.post_meta = None;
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
            S2cNewTongHandler::RelayListReady { list_kind, list_id } => {
                // Drained by `GameSession::feed_network_frame` to emit `C2sNewTongHandler::FetchRelayList`.
                if !self.pending_relay_lists.contains(&(*list_kind, *list_id)) {
                    self.pending_relay_lists.push((*list_kind, *list_id));
                }
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::ApproveRegister { result, name } => {
                self.last_approve_register = Some((*result, name.clone()));
                self.last_notice = Some(GuildNotice {
                    kind: if *result != 0 {
                        GuildNoticeKind::Ack
                    } else {
                        GuildNoticeKind::Error
                    },
                    text: if *result != 0 {
                        format!("Approved guild registration: {name}")
                    } else {
                        format!("Guild registration rejected: {name}")
                    },
                });
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::MasterDemise { name } => {
                self.last_master_demise = Some(name.clone());
                self.last_notice = Some(GuildNotice {
                    kind: GuildNoticeKind::Ack,
                    text: format!("Guild master demised to: {name}"),
                });
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::RemoveDutyAgent => {
                self.duty_agent_removed_count = self.duty_agent_removed_count.saturating_add(1);
                self.last_notice = Some(GuildNotice {
                    kind: GuildNoticeKind::Ack,
                    text: "Guild duty agent removed".to_string(),
                });
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::Totem {
                totem_id,
                totem_param,
            } => {
                self.totem_id = Some(*totem_id);
                self.totem_param = Some(*totem_param);
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::TotemMaterial { materials } => {
                self.totem_materials = Some(*materials);
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::BinaryNoOp { .. } => GuildMembershipEffect::None,
            // TODO(R-12B): domain state consumers for typed S2C 0x62 notices.
            S2cNewTongHandler::Sub0dNotice { .. }
            | S2cNewTongHandler::Sub12Notice
            | S2cNewTongHandler::Sub14Name { .. }
            | S2cNewTongHandler::Sub17Title { .. }
            | S2cNewTongHandler::Sub1aDutyTitle { .. }
            | S2cNewTongHandler::Sub1dClear
            | S2cNewTongHandler::Sub20Name { .. }
            | S2cNewTongHandler::Sub24Notice
            | S2cNewTongHandler::Sub26Notice { .. }
            | S2cNewTongHandler::Sub27Notice { .. }
            | S2cNewTongHandler::Sub29Notice { .. }
            | S2cNewTongHandler::Sub2bNotice
            | S2cNewTongHandler::Sub2cNotice
            | S2cNewTongHandler::Sub2dNotice { .. }
            | S2cNewTongHandler::Sub33Notice { .. }
            | S2cNewTongHandler::Sub02TongSync(_)
            | S2cNewTongHandler::Sub03TongInit(_)
            | S2cNewTongHandler::Sub09TongSync(_)
            | S2cNewTongHandler::Sub10DutyUpdate { .. }
            | S2cNewTongHandler::Sub19DutyEntry { .. }
            | S2cNewTongHandler::Sub1eData { .. }
            | S2cNewTongHandler::Sub1fData { .. }
            | S2cNewTongHandler::Sub25Info(_) => GuildMembershipEffect::None,
            S2cNewTongHandler::UnknownSub { sub_cmd, payload } => {
                *self.unknown_sub_counts.entry(*sub_cmd).or_default() += 1;
                self.last_unknown_sub = Some((*sub_cmd, payload.len()));
                GuildMembershipEffect::None
            }
            S2cNewTongHandler::ChatArrival { .. } => GuildMembershipEffect::None,
        }
    }

    /// Clears guild telemetry, roster, boards, cooldown, and event history while preserving `last_notice` and static `totem_catalog`.
    pub fn clear_telemetry(&mut self) {
        self.level = None;
        self.population = None;
        self.rank = None;
        self.cash = None;
        self.personal_liveness = None;
        self.role_slot_index = None;
        self.member_right_flags = None;
        self.duty_rank = None;
        self.manage_status_flags = None;
        self.header_meta.clear();
        self.post_meta = None;
        self.member_metadata.clear();
        self.totem_id = None;
        self.totem_param = None;
        self.totem_materials = None;
        self.last_approve_register = None;
        self.last_master_demise = None;
        self.duty_agent_removed_count = 0;
        self.pending_relay_lists.clear();
        self.unknown_sub_counts.clear();
        self.last_unknown_sub = None;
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
        GuildActionRequest::CreateTong {
            tong_name,
            faction_or_title,
            declaration,
        } => {
            if in_guild {
                return Err(GuildActionError::AlreadyInGuild);
            }
            let tong_name = trim_and_validate_tcvn3(&tong_name, MAX_GUILD_MEMBER_NAME_TCVN3_BYTES)?;
            let faction_or_title =
                validate_optional_tcvn3(&faction_or_title, MAX_GUILD_MEMBER_NAME_TCVN3_BYTES)?;
            let declaration =
                validate_optional_tcvn3(&declaration, MAX_GUILD_DECLARATION_TCVN3_BYTES)?;
            Ok(vec![C2sNewTongHandler::CreateTong(Box::new(
                C2sTongCreatePayload {
                    tong_name,
                    faction_or_title,
                    declaration,
                },
            ))])
        }
        GuildActionRequest::QueryTongInfoList { start_index, count } => {
            Ok(vec![C2sNewTongHandler::QueryTongInfoList {
                param1: start_index,
                param2: count,
            }])
        }
        GuildActionRequest::FetchRelayList { list_kind, list_id } => {
            Ok(vec![C2sNewTongHandler::FetchRelayList {
                list_kind,
                list_id,
            }])
        }
        GuildActionRequest::ApplyAddTong { target_player_id } => {
            if in_guild {
                return Err(GuildActionError::AlreadyInGuild);
            }
            if target_player_id == 0 {
                return Err(GuildActionError::InvalidTarget);
            }
            Ok(vec![C2sNewTongHandler::ApplyAddTong {
                param: target_player_id,
            }])
        }
        GuildActionRequest::AgreeAddTong {
            applicant_id,
            accept,
        } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            if applicant_id == 0 {
                return Err(GuildActionError::InvalidTarget);
            }
            Ok(vec![C2sNewTongHandler::AgreeAddTong {
                param1: applicant_id,
                param2: u32::from(accept),
            }])
        }
        GuildActionRequest::AppointMember {
            name_a,
            name_b,
            old_title,
            new_title,
            duty,
            prev_duty,
            right_mask_a,
            right_mask_b,
        } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            if !(1..=6).contains(&duty) {
                return Err(GuildActionError::InvalidDuty);
            }
            let name_a = trim_and_validate_tcvn3(&name_a, MAX_GUILD_MEMBER_NAME_TCVN3_BYTES)?;
            let name_b = validate_optional_tcvn3(&name_b, MAX_GUILD_MEMBER_NAME_TCVN3_BYTES)?;
            let old_title = validate_optional_tcvn3(&old_title, MAX_GUILD_MEMBER_NAME_TCVN3_BYTES)?;
            let new_title = validate_optional_tcvn3(&new_title, MAX_GUILD_MEMBER_NAME_TCVN3_BYTES)?;
            Ok(vec![C2sNewTongHandler::AppointMember(Box::new(
                C2sTongSub0bPayload {
                    name_a,
                    name_b,
                    str_a: old_title,
                    str_b: new_title,
                    param1: duty,
                    param2: prev_duty,
                    param3: right_mask_a,
                    param4: right_mask_b,
                },
            ))])
        }
        GuildActionRequest::MasterDemise { target_name, param } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            let target_name =
                trim_and_validate_tcvn3(&target_name, MAX_GUILD_MEMBER_NAME_TCVN3_BYTES)?;
            Ok(vec![C2sNewTongHandler::MasterDemise { target_name, param }])
        }
        GuildActionRequest::SetDutyAgent { target_name, duty } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            if !(1..=6).contains(&duty) {
                return Err(GuildActionError::InvalidDuty);
            }
            let target_name =
                trim_and_validate_tcvn3(&target_name, MAX_GUILD_MEMBER_NAME_TCVN3_BYTES)?;
            Ok(vec![C2sNewTongHandler::SetDutyAgent {
                target_name,
                param: duty,
            }])
        }
        GuildActionRequest::RemoveDutyAgent => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            Ok(vec![C2sNewTongHandler::RemoveDutyAgent])
        }
        GuildActionRequest::DismissTong => Err(GuildActionError::Unsupported("DismissTong")),
        GuildActionRequest::QueryBaseByHash { tong_hash } => {
            if tong_hash == 0 {
                return Err(GuildActionError::InvalidTarget);
            }
            Ok(vec![C2sNewTongHandler::QueryBaseByHash { tong_hash }])
        }
        GuildActionRequest::PutResToTong { entries } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            validate_treasury_entries(&entries)?;
            Ok(vec![C2sNewTongHandler::PutResToTong { entries }])
        }
        GuildActionRequest::GetResFromTong { entries } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            validate_treasury_entries(&entries)?;
            Ok(vec![C2sNewTongHandler::GetResFromTong { entries }])
        }
        GuildActionRequest::TransResTongToCity { .. } => {
            Err(GuildActionError::Unsupported("TransResTongToCity"))
        }
        GuildActionRequest::TransResCityToTong { .. } => {
            Err(GuildActionError::Unsupported("TransResCityToTong"))
        }
        GuildActionRequest::QueryCompList { flag, param } => {
            Ok(vec![C2sNewTongHandler::QueryCompList { flag, param }])
        }
        GuildActionRequest::QueryCityList { start_index, count } => {
            Ok(vec![C2sNewTongHandler::QueryCityList {
                param1: start_index,
                param2: count,
            }])
        }
        GuildActionRequest::ViewTongInfo { tong_id } => {
            if tong_id == 0 {
                return Err(GuildActionError::InvalidTarget);
            }
            Ok(vec![C2sNewTongHandler::ViewTongInfo { param: tong_id }])
        }
        GuildActionRequest::ModifyMemberTitle {
            member_name,
            new_title,
            param1,
            param2,
        } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            let member_name =
                trim_and_validate_tcvn3(&member_name, MAX_GUILD_MEMBER_NAME_TCVN3_BYTES)?;
            let new_title = trim_and_validate_tcvn3(&new_title, MAX_GUILD_MEMBER_NAME_TCVN3_BYTES)?;
            Ok(vec![C2sNewTongHandler::ModifyMemberTitle(Box::new(
                C2sTongSub1cPayload {
                    str_a: member_name,
                    str_b: new_title,
                    param1,
                    param2,
                },
            ))])
        }
        GuildActionRequest::QueryTotemMaterial => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            Ok(vec![C2sNewTongHandler::QueryTotemMaterial])
        }
        GuildActionRequest::TotemButtonClick { btn_id } => {
            if !in_guild {
                return Err(GuildActionError::NotInGuild);
            }
            if btn_id > 7 {
                return Err(GuildActionError::InvalidTarget);
            }
            Ok(vec![C2sNewTongHandler::TotemButtonClick { param: btn_id }])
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

fn validate_optional_tcvn3(input: &str, max_bytes: usize) -> Result<String, GuildActionError> {
    let trimmed = input.trim();
    if jx2_data::utf8_to_tcvn3(trimmed).len() > max_bytes {
        return Err(GuildActionError::InputTooLong);
    }
    Ok(trimmed.to_string())
}

fn validate_treasury_entries(entries: &[(u8, u32)]) -> Result<(), GuildActionError> {
    if entries.is_empty() || entries.len() > 2 {
        return Err(GuildActionError::InvalidAmount);
    }
    for &(kind, amount) in entries {
        if amount == 0 || (kind == 1 && amount > MAX_GUILD_TREASURY_SILVER_COPPER) {
            return Err(GuildActionError::InvalidAmount);
        }
    }
    Ok(())
}

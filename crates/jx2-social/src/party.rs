use std::collections::BTreeMap;

use jx2_protocol::S2cTeamSyncEvent;

pub const DEFAULT_PARTY_PROMPT_TTL_MS: u64 = 60_000;

/// Read-only view of one occupied party roster slot, projected from `WorldState.local_team`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyMemberView {
    pub slot: usize,
    pub dw_id: u32,
    pub name: String,
    pub is_leader: bool,
    pub online: bool,
    pub camp: u8,
    pub attr: u8,
    pub route: u8,
    pub blood_step: u8,
    pub mana_step: u8,
    pub level: Option<u8>,
    pub map_id: u16,
    pub pos_x: u16,
    pub pos_y: u16,
}

/// Read-only view of a nearby AOI player eligible for party invite/apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NearbyPlayerView {
    pub dw_id: u32,
    pub name: String,
}

/// Pending incoming party invite or join application prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingPartyPrompt {
    pub dw_id: u32,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyNoticeKind {
    Joined,
    InviteRejected,
    ApplyRejected,
    LootModeChanged,
    LeaderChanged,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyFeedbackNotice {
    pub kind: PartyNoticeKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PartyRoleState {
    #[default]
    Closed,
    Member,
    Leader,
    Unavailable,
}

/// Authoritative FEAT-17 -> FEAT-15 read-only snapshot of party state and transient prompts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartyPanelView {
    pub role: PartyRoleState,
    pub leader_id: u32,
    pub loot_mode: u8,
    pub members: Vec<PartyMemberView>,
    pub nearby_players: Vec<NearbyPlayerView>,
    pub pending_invites: Vec<PendingPartyPrompt>,
    pub pending_applies: Vec<PendingPartyPrompt>,
    pub reject_invites: bool,
    pub team_flag_0x40: bool,
    pub last_notice: Option<PartyFeedbackNotice>,
}

/// Party action intent dispatched from FEAT-15 UI to `GameSession::request_party_action`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyActionRequest {
    CreateTeam,
    DismissTeam,
    LeaveTeam,
    InvitePlayer { target_dw_id: u32 },
    ApplyJoin { leader_dw_id: u32 },
    ReplyInvite { inviter_dw_id: u32, accept: bool },
    ReplyApply { applicant_dw_id: u32, accept: bool },
    KickMember { member_dw_id: u32 },
    TransferLeader { member_dw_id: u32 },
    SetLootMode { mode: u8 },
    SetRejectInvite { reject: bool },
    SetTeamFlag0x40 { enabled: bool },
}

/// Client-side pre-send rejection reasons for [`PartyActionRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyActionError {
    Disconnected,
    RosterUnavailable,
    CreateBlocked,
    NotLeader,
    NotInParty,
    AlreadyInParty,
    InvalidTarget,
    InvalidLootMode,
}

/// Cached `S2C 0x39 sub 13` (`MemberAttrSync`) overrides stored in `PartySocialState`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartyMemberAttrOverride {
    pub online: bool,
    pub camp: u8,
    pub attr: u8,
    pub route: u8,
    pub name: String,
}

/// Transient party UI prompts and toggle reflections (single source of truth for roster is `WorldState.local_team`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartySocialState {
    pending_invites: Vec<PendingPartyPrompt>,
    pending_applies: Vec<PendingPartyPrompt>,
    invite_received_at_ms: BTreeMap<u32, u64>,
    apply_received_at_ms: BTreeMap<u32, u64>,
    member_attr_overrides: BTreeMap<u32, PartyMemberAttrOverride>,
    last_notice: Option<PartyFeedbackNotice>,
    reject_invites: bool,
    team_flag_0x40: bool,
}

impl PartySocialState {
    #[must_use]
    pub fn pending_invites(&self) -> &[PendingPartyPrompt] {
        &self.pending_invites
    }

    #[must_use]
    pub fn pending_applies(&self) -> &[PendingPartyPrompt] {
        &self.pending_applies
    }

    #[must_use]
    pub fn last_notice(&self) -> Option<&PartyFeedbackNotice> {
        self.last_notice.as_ref()
    }

    #[must_use]
    pub fn reject_invites(&self) -> bool {
        self.reject_invites
    }

    #[must_use]
    pub fn team_flag_0x40(&self) -> bool {
        self.team_flag_0x40
    }

    pub fn set_reject_invites(&mut self, reject: bool) {
        self.reject_invites = reject;
    }

    pub fn set_team_flag_0x40(&mut self, enabled: bool) {
        self.team_flag_0x40 = enabled;
    }

    #[must_use]
    pub fn member_attr_override(&self, dw_id: u32) -> Option<&PartyMemberAttrOverride> {
        self.member_attr_overrides.get(&dw_id)
    }

    // TODO(FEAT-23-STAGE2): apply in game_session.rs::party_view() and handle sub 13 online/name in jx2-world/src/team.rs.
    pub fn apply_member_attr_overrides(&self, members: &mut [PartyMemberView]) {
        for member in members {
            if let Some(ov) = self.member_attr_overrides.get(&member.dw_id) {
                member.online = ov.online;
                member.camp = ov.camp;
                member.attr = ov.attr;
                member.route = ov.route;
                if !ov.name.is_empty() {
                    member.name = ov.name.clone();
                }
            }
        }
    }

    /// Updates transient prompts and feedback notices from a decoded `S2C 0x39` event.
    pub fn on_team_sync_event(&mut self, ev: &S2cTeamSyncEvent, local_dw_id: u32) {
        self.apply_team_sync_event(ev, local_dw_id, None);
    }

    /// Updates transient prompts and feedback notices at `now_ms` so stale prompts can expire.
    pub fn on_team_sync_event_at(&mut self, ev: &S2cTeamSyncEvent, local_dw_id: u32, now_ms: u64) {
        self.apply_team_sync_event(ev, local_dw_id, Some(now_ms));
    }

    /// Expires stale pending invites and join applications older than [`DEFAULT_PARTY_PROMPT_TTL_MS`].
    pub fn expire_stale_prompts(&mut self, now_ms: u64) -> usize {
        self.expire_stale_prompts_with_ttl(now_ms, DEFAULT_PARTY_PROMPT_TTL_MS)
    }

    /// Expires stale pending invites and join applications older than `ttl_ms`.
    pub fn expire_stale_prompts_with_ttl(&mut self, now_ms: u64, ttl_ms: u64) -> usize {
        let mut expired = 0usize;
        let inv_times = &self.invite_received_at_ms;
        let before_inv = self.pending_invites.len();
        self.pending_invites.retain(|p| {
            inv_times
                .get(&p.dw_id)
                .is_none_or(|&t| now_ms.saturating_sub(t) < ttl_ms)
        });
        expired += before_inv.saturating_sub(self.pending_invites.len());
        self.invite_received_at_ms
            .retain(|dw_id, _| self.pending_invites.iter().any(|p| p.dw_id == *dw_id));

        let app_times = &self.apply_received_at_ms;
        let before_app = self.pending_applies.len();
        self.pending_applies.retain(|p| {
            app_times
                .get(&p.dw_id)
                .is_none_or(|&t| now_ms.saturating_sub(t) < ttl_ms)
        });
        expired += before_app.saturating_sub(self.pending_applies.len());
        self.apply_received_at_ms
            .retain(|dw_id, _| self.pending_applies.iter().any(|p| p.dw_id == *dw_id));

        expired
    }

    fn apply_team_sync_event(
        &mut self,
        ev: &S2cTeamSyncEvent,
        local_dw_id: u32,
        now_ms: Option<u64>,
    ) {
        match ev {
            S2cTeamSyncEvent::CreateTeam => {
                self.pending_invites.clear();
                self.pending_applies.clear();
                self.invite_received_at_ms.clear();
                self.apply_received_at_ms.clear();
                self.member_attr_overrides.clear();
                self.last_notice = Some(PartyFeedbackNotice {
                    kind: PartyNoticeKind::Info,
                    text: "Party created.".to_owned(),
                });
            }
            S2cTeamSyncEvent::DisbandTeam => {
                self.pending_invites.clear();
                self.pending_applies.clear();
                self.invite_received_at_ms.clear();
                self.apply_received_at_ms.clear();
                self.member_attr_overrides.clear();
                self.last_notice = Some(PartyFeedbackNotice {
                    kind: PartyNoticeKind::Info,
                    text: "Party disbanded.".to_owned(),
                });
            }
            S2cTeamSyncEvent::InviteReceived {
                inviter_dw_id,
                inviter_name,
            } => {
                if self.reject_invites || *inviter_dw_id == 0 {
                    return;
                }
                let display = display_name_or_id(inviter_name, *inviter_dw_id);
                upsert_prompt(&mut self.pending_invites, *inviter_dw_id, display.clone());
                if let Some(ts) = now_ms {
                    self.invite_received_at_ms.insert(*inviter_dw_id, ts);
                }
                self.last_notice = Some(PartyFeedbackNotice {
                    kind: PartyNoticeKind::Info,
                    text: format!("{display} invited you to join a party."),
                });
            }
            S2cTeamSyncEvent::FullSnapshot {
                leader_id, members, ..
            } => {
                self.pending_invites.clear();
                self.invite_received_at_ms.clear();
                self.member_attr_overrides.clear();
                if *leader_id != local_dw_id {
                    self.pending_applies.clear();
                    self.apply_received_at_ms.clear();
                } else {
                    for member in members {
                        self.consume_apply(member.dw_id);
                    }
                }
                self.last_notice = Some(PartyFeedbackNotice {
                    kind: PartyNoticeKind::Joined,
                    text: "Joined party.".to_owned(),
                });
            }
            S2cTeamSyncEvent::JoinedNotice { leader_name } => {
                let text = if leader_name.is_empty() {
                    "Joined party.".to_owned()
                } else {
                    format!("Joined {leader_name}'s party.")
                };
                self.last_notice = Some(PartyFeedbackNotice {
                    kind: PartyNoticeKind::Joined,
                    text,
                });
            }
            S2cTeamSyncEvent::ApplyReceived {
                applicant_dw_id,
                applicant_name,
            } => {
                if *applicant_dw_id == 0 {
                    return;
                }
                let display = display_name_or_id(applicant_name, *applicant_dw_id);
                upsert_prompt(&mut self.pending_applies, *applicant_dw_id, display.clone());
                if let Some(ts) = now_ms {
                    self.apply_received_at_ms.insert(*applicant_dw_id, ts);
                }
                self.last_notice = Some(PartyFeedbackNotice {
                    kind: PartyNoticeKind::Info,
                    text: format!("{display} requested to join your party."),
                });
            }
            S2cTeamSyncEvent::RejectedNoticeA {
                target_dw_id,
                target_name,
            } => {
                let display = display_name_or_id(target_name, *target_dw_id);
                self.last_notice = Some(PartyFeedbackNotice {
                    kind: PartyNoticeKind::ApplyRejected,
                    text: format!("Join application to {display} was declined."),
                });
            }
            S2cTeamSyncEvent::RejectedNoticeB {
                target_dw_id,
                target_name,
            } => {
                let display = display_name_or_id(target_name, *target_dw_id);
                self.last_notice = Some(PartyFeedbackNotice {
                    kind: PartyNoticeKind::InviteRejected,
                    text: format!("Party invite to {display} was declined."),
                });
            }
            S2cTeamSyncEvent::LeaderChanged {
                new_leader_dw_id,
                new_leader_name,
            } => {
                if *new_leader_dw_id != local_dw_id {
                    self.pending_applies.clear();
                    self.apply_received_at_ms.clear();
                }
                let display = display_name_or_id(new_leader_name, *new_leader_dw_id);
                self.last_notice = Some(PartyFeedbackNotice {
                    kind: PartyNoticeKind::LeaderChanged,
                    text: format!("{display} is now party leader."),
                });
            }
            S2cTeamSyncEvent::LootModeSync { loot_mode } => {
                self.last_notice = Some(PartyFeedbackNotice {
                    kind: PartyNoticeKind::LootModeChanged,
                    text: format!("Loot mode changed to {}.", loot_mode_label(*loot_mode)),
                });
            }
            S2cTeamSyncEvent::AddMember { member_dw_id, .. } => {
                self.consume_apply(*member_dw_id);
                self.consume_invite(*member_dw_id);
                self.member_attr_overrides.remove(member_dw_id);
            }
            S2cTeamSyncEvent::RemoveMember { member_dw_id, .. } => {
                if *member_dw_id == local_dw_id {
                    self.pending_applies.clear();
                    self.apply_received_at_ms.clear();
                    self.member_attr_overrides.clear();
                } else {
                    self.member_attr_overrides.remove(member_dw_id);
                }
            }
            S2cTeamSyncEvent::MemberAttrSync {
                member_dw_id,
                online,
                camp,
                attr,
                route,
                name,
            } => {
                if *member_dw_id != 0 {
                    self.member_attr_overrides.insert(
                        *member_dw_id,
                        PartyMemberAttrOverride {
                            online: *online,
                            camp: *camp,
                            attr: *attr,
                            route: *route,
                            name: name.clone(),
                        },
                    );
                }
            }
            S2cTeamSyncEvent::MemberPosSync { .. } => {}
        }
    }

    pub fn consume_invite(&mut self, dw_id: u32) {
        self.pending_invites.retain(|p| p.dw_id != dw_id);
        self.invite_received_at_ms.remove(&dw_id);
    }

    pub fn consume_apply(&mut self, dw_id: u32) {
        self.pending_applies.retain(|p| p.dw_id != dw_id);
        self.apply_received_at_ms.remove(&dw_id);
    }

    pub fn clear_applies(&mut self) {
        self.pending_applies.clear();
        self.apply_received_at_ms.clear();
    }

    pub fn reset(&mut self) {
        self.pending_invites.clear();
        self.pending_applies.clear();
        self.invite_received_at_ms.clear();
        self.apply_received_at_ms.clear();
        self.member_attr_overrides.clear();
        self.last_notice = None;
        self.reject_invites = false;
        self.team_flag_0x40 = false;
    }
}

fn upsert_prompt(prompts: &mut Vec<PendingPartyPrompt>, dw_id: u32, name: String) {
    if let Some(existing) = prompts.iter_mut().find(|p| p.dw_id == dw_id) {
        existing.name = name;
    } else {
        prompts.push(PendingPartyPrompt { dw_id, name });
    }
}

fn display_name_or_id(name: &str, dw_id: u32) -> String {
    if name.is_empty() {
        format!("#{dw_id}")
    } else {
        name.to_owned()
    }
}

fn loot_mode_label(mode: u8) -> &'static str {
    match mode {
        0 => "Individual",
        1 => "LeaderOnly",
        2 => "InOrder",
        3 => "FreeShare",
        _ => "Unknown",
    }
}

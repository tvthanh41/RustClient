use jx2_protocol::S2cTeamSyncEvent;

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

/// Transient party UI prompts and toggle reflections (single source of truth for roster is `WorldState.local_team`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartySocialState {
    pending_invites: Vec<PendingPartyPrompt>,
    pending_applies: Vec<PendingPartyPrompt>,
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

    /// Updates transient prompts and feedback notices from a decoded `S2C 0x39` event.
    pub fn on_team_sync_event(&mut self, ev: &S2cTeamSyncEvent, local_dw_id: u32) {
        match ev {
            S2cTeamSyncEvent::CreateTeam => {
                self.pending_invites.clear();
                self.pending_applies.clear();
                self.last_notice = Some(PartyFeedbackNotice {
                    kind: PartyNoticeKind::Info,
                    text: "Party created.".to_owned(),
                });
            }
            S2cTeamSyncEvent::DisbandTeam => {
                self.pending_invites.clear();
                self.pending_applies.clear();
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
                self.last_notice = Some(PartyFeedbackNotice {
                    kind: PartyNoticeKind::Info,
                    text: format!("{display} invited you to join a party."),
                });
            }
            S2cTeamSyncEvent::FullSnapshot {
                leader_id, members, ..
            } => {
                self.pending_invites.clear();
                if *leader_id != local_dw_id {
                    self.pending_applies.clear();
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
            }
            S2cTeamSyncEvent::RemoveMember { member_dw_id, .. } => {
                if *member_dw_id == local_dw_id {
                    self.pending_applies.clear();
                }
            }
            S2cTeamSyncEvent::MemberPosSync { .. } | S2cTeamSyncEvent::MemberAttrSync { .. } => {}
        }
    }

    pub fn consume_invite(&mut self, dw_id: u32) {
        self.pending_invites.retain(|p| p.dw_id != dw_id);
    }

    pub fn consume_apply(&mut self, dw_id: u32) {
        self.pending_applies.retain(|p| p.dw_id != dw_id);
    }

    pub fn clear_applies(&mut self) {
        self.pending_applies.clear();
    }

    pub fn reset(&mut self) {
        self.pending_invites.clear();
        self.pending_applies.clear();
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

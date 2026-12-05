//! Verified player counterpart provenance and `0x39` local team-roster state.
//!
//! Evidence (`z_unpacked.exe`, `docs/evidence/social-relation-predicates.md`):
//! - Counterpart lookup `0x0048eee0`: requires `KNpc+0xf0 & 0x200` and `player_registry[KNpc+0xf4]`.
//! - Ordinary `0x23` (`0x004e2a90 -> 0x00495660`) binds local slot `1`. Ordinary remote `0x24`
//!   (`0x004e318b`) allocates no player counterpart. Observer `0x58` and general remote
//!   counterparts remain open (`TODO(FEAT-11-06-51)`).
//! - Team dispatcher `0x004eae30` (jump table `0x004eb098`) maintains `player_registry[1]+0x5d78`.

use jx2_protocol::{S2cTeamSync, S2cTeamSyncEvent};

use crate::entity::EntityKey;
use crate::pk::LocalPkRelationView;

/// Fixed 8-slot capacity scanned linearly by `0x004b0d20` (`roster+0xf8..+0x118`).
pub const MAX_TEAM_MEMBERS: usize = 8;
/// Maximum packed 4-bit HP/mana step (`0..=15`) carried by `S2C 0x39 sub 11` (`0x004bfe20`).
pub const MAX_TEAM_VITAL_STEP: u8 = 15;
/// Payload bytes before the counted 21-byte name tail in `0x39` subtype `5` (`+0x06..+0x4f`).
pub const TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN: usize = 73;
/// Per-member name-slot stride in `0x39` subtype `5` (`+0x4f + 21 * i`).
pub const TEAM_SNAPSHOT_NAME_STRIDE: usize = 21;
/// Exact payload size of `0x39` subtypes `0` and `1` (46-byte frame minus 6-byte header).
pub const TEAM_MEMBER_EVENT_PAYLOAD_LEN: usize = 40;
/// NPC flag bit checked by `0x0055ac20` (`0x39` subtype `2` creation guard).
pub const NPC_FLAG_TEAM_CREATE_BLOCKED: u32 = 0x0080_0000;
/// NPC flag bit set on the bound local NPC by `0x0055b0f0` (`0x0055b237..0x0055b241`) and `0x0055ad1b`.
pub const NPC_FLAG_TEAM_SNAPSHOT_BIT: u32 = 0x2000;
/// NPC flag bit set on the local leader NPC by `0x004b13ea` / `0x004b1712` and cleared by `0x0055ab1f` / `0x004b177f`.
pub const NPC_FLAG_TEAM_LEADER_BIT: u32 = 0x0800;

/// Verified live player-registry counterpart binding for a world entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerCounterpart {
    /// Player-registry slot index (`1` = local player slot from `0x23`).
    pub slot_index: u32,
    /// Live generational entity key bound to this counterpart.
    pub entity_key: EntityKey,
    /// Wire identity (`dw_id`) verified at bind time (`KNpc+0x4` / `KPlayer+0x4`).
    pub dw_id: u32,
}

/// Counterpart provenance returned for a live entity (`0x0048eee0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CounterpartLookup {
    Bound(PlayerCounterpart),
    VerifiedAbsent,
    Unavailable,
}

/// Outcome of querying a target wire ID (`dw_id`) against a counterpart's team roster (`0x0055ad90`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamMembership {
    Member,
    NotMember,
    Unavailable,
}

/// One slot in the 8-entry team roster (`KTeam` at `0x008f869c`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TeamSlot {
    pub dw_id: u32,
    pub occupied: bool,
    pub name: String,
    pub online: bool,
    pub camp: u8,
    pub attr: u8,
    pub route: u8,
    pub blood_step: u8,
    pub mana_step: u8,
    pub map_id: u16,
    pub pos_x: u16,
    pub pos_y: u16,
}

/// Authority status of the local player's team roster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamRosterAuthority {
    Authoritative,
    Unavailable,
}

/// Bound local-owner context passed into [`LocalTeamState::apply_sync`].
#[derive(Debug, Clone, Copy)]
pub struct LocalTeamOwnerContext<'a> {
    pub entity_flags: u32,
    pub name: &'a str,
    pub camp: u8,
    pub attr: u8,
    pub route: u8,
    pub local_pk: LocalPkRelationView,
}

/// Side-effect flags returned when applying a `0x39` packet to [`LocalTeamState`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TeamSyncApplyResult {
    /// `Some(true)` sets `NPC_FLAG_TEAM_SNAPSHOT_BIT` (`0x2000`); `Some(false)` clears it.
    pub owner_flag_2000: Option<bool>,
    /// `Some(true)` sets `NPC_FLAG_TEAM_LEADER_BIT` (`0x0800`); `Some(false)` clears it.
    pub owner_flag_800: Option<bool>,
}

/// Single authoritative owner for local slot-1 (`player_registry[1]+0x5d78`) team roster state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum LocalTeamState {
    #[default]
    Unowned,
    Owned {
        owner_dw_id: u32,
        authority: TeamRosterAuthority,
        active: bool,
        leader_id: u32,
        loot_mode: u8,
        slots: Box<[TeamSlot; MAX_TEAM_MEMBERS]>,
    },
}

#[inline]
fn empty_team_slots() -> [TeamSlot; MAX_TEAM_MEMBERS] {
    std::array::from_fn(|_| TeamSlot::default())
}

impl LocalTeamState {
    /// Constructs a confirmed-inactive roster for a newly bound ordinary `0x23` login identity.
    #[must_use]
    pub fn new_inactive(owner_dw_id: u32) -> Self {
        Self::Owned {
            owner_dw_id,
            authority: TeamRosterAuthority::Authoritative,
            active: false,
            leader_id: 0,
            loot_mode: 0,
            slots: Box::new(empty_team_slots()),
        }
    }

    #[must_use]
    pub fn owner_dw_id(&self) -> Option<u32> {
        match self {
            Self::Unowned => None,
            Self::Owned { owner_dw_id, .. } => Some(*owner_dw_id),
        }
    }

    #[must_use]
    pub fn authority(&self) -> TeamRosterAuthority {
        match self {
            Self::Unowned => TeamRosterAuthority::Unavailable,
            Self::Owned { authority, .. } => *authority,
        }
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        matches!(
            self,
            Self::Owned {
                authority: TeamRosterAuthority::Authoritative,
                active: true,
                ..
            }
        )
    }

    #[must_use]
    pub fn leader_id(&self) -> Option<u32> {
        match self {
            Self::Owned {
                authority: TeamRosterAuthority::Authoritative,
                active: true,
                leader_id,
                ..
            } => Some(*leader_id),
            _ => None,
        }
    }

    #[must_use]
    pub fn loot_mode(&self) -> u8 {
        match self {
            Self::Owned {
                authority: TeamRosterAuthority::Authoritative,
                active: true,
                loot_mode,
                ..
            } => *loot_mode,
            _ => 0,
        }
    }

    /// Queries `0x0055ad90 -> 0x004b0d20` for `target_dw_id` under `expected_owner_dw_id`.
    /// Zero target IDs stay `Unavailable` so empty slots never produce a false hit.
    #[must_use]
    pub fn query_member(&self, expected_owner_dw_id: u32, target_dw_id: u32) -> TeamMembership {
        if target_dw_id == 0 {
            return TeamMembership::Unavailable;
        }
        match self {
            Self::Owned {
                owner_dw_id,
                authority: TeamRosterAuthority::Authoritative,
                active,
                slots,
                ..
            } if *owner_dw_id == expected_owner_dw_id => {
                if !*active {
                    TeamMembership::NotMember
                } else if slots.iter().any(|slot| slot.dw_id == target_dw_id) {
                    TeamMembership::Member
                } else {
                    TeamMembership::NotMember
                }
            }
            _ => TeamMembership::Unavailable,
        }
    }

    /// Downgrades a retained `Owned` roster to `Unavailable` when a membership-mutating
    /// `0x39` subtype (`0, 1, 2, 3, 5, 10`; VA `0x004eae30`) arrives while the live
    /// counterpart entity key is detached (e.g. after `0x22` `SyncWorld`) or stale.
    /// Read-only notice (`6`) and metadata/out-of-range subtypes leave authority unchanged.
    pub fn note_detached_sync(&mut self, sub_cmd: u8) {
        if matches!(sub_cmd, 0 | 1 | 2 | 3 | 5 | 10) {
            if let Self::Owned { authority, .. } = self {
                *authority = TeamRosterAuthority::Unavailable;
            }
        }
    }

    /// Applies one decoded S2C `0x39` (`S2cTeamSync`) event atomically for the live slot-1 owner.
    pub fn apply_sync(
        &mut self,
        expected_owner_dw_id: u32,
        owner: LocalTeamOwnerContext<'_>,
        sub_cmd: u8,
        payload: &[u8],
    ) -> TeamSyncApplyResult {
        let Self::Owned {
            owner_dw_id,
            authority,
            active,
            leader_id,
            loot_mode,
            slots,
        } = self
        else {
            return TeamSyncApplyResult::default();
        };
        if *owner_dw_id != expected_owner_dw_id {
            return TeamSyncApplyResult::default();
        }

        let Ok(event) = S2cTeamSync::decode_event_parts(sub_cmd, payload) else {
            return TeamSyncApplyResult::default();
        };

        match event {
            // Subtype 0 (VA 0x004eaeec -> 0x0055b3b0 -> 0x004b0f50): add member to highest-indexed
            // unoccupied slot (`rfind`).
            S2cTeamSyncEvent::AddMember {
                member_dw_id,
                online,
                camp,
                attr,
                route,
                name,
            } => {
                if *authority != TeamRosterAuthority::Authoritative || !*active {
                    return TeamSyncApplyResult::default();
                }
                if member_dw_id == 0 || slots.iter().any(|slot| slot.dw_id == member_dw_id) {
                    return TeamSyncApplyResult::default();
                }
                if let Some(slot) = slots.iter_mut().rfind(|slot| !slot.occupied) {
                    slot.dw_id = member_dw_id;
                    slot.occupied = !name.is_empty();
                    slot.name = name;
                    slot.online = online;
                    slot.camp = camp;
                    slot.attr = attr;
                    slot.route = route;
                    slot.blood_step = MAX_TEAM_VITAL_STEP;
                    slot.mana_step = MAX_TEAM_VITAL_STEP;
                    slot.map_id = 0;
                    slot.pos_x = 0;
                    slot.pos_y = 0;
                }
                TeamSyncApplyResult::default()
            }
            // Subtype 1 (VA 0x004eaf50 -> 0x0055b430 -> 0x004b10c0): remove member / leader / self.
            S2cTeamSyncEvent::RemoveMember { member_dw_id, .. } => {
                if *authority != TeamRosterAuthority::Authoritative || !*active {
                    return TeamSyncApplyResult::default();
                }
                if member_dw_id == 0 {
                    return TeamSyncApplyResult::default();
                }
                if member_dw_id == *leader_id || member_dw_id == *owner_dw_id {
                    **slots = empty_team_slots();
                    *leader_id = 0;
                    *loot_mode = 0;
                } else {
                    for slot in slots.iter_mut() {
                        if slot.dw_id == member_dw_id {
                            *slot = TeamSlot::default();
                        }
                    }
                }
                if member_dw_id == *owner_dw_id {
                    *active = false;
                    TeamSyncApplyResult {
                        owner_flag_2000: Some(false),
                        owner_flag_800: Some(false),
                    }
                } else {
                    TeamSyncApplyResult::default()
                }
            }
            // Subtype 2 (VA 0x004eaec6 -> 0x0055ac20 -> 0x004b1320): create team.
            // Guards: `team+0xc == 0` (no S2C writer), `!active`, `0x800000` clear, and `enmity_state == 0`.
            // See `docs/evidence/party-guild-screen-contract.md` §2.3 `sub 2`.
            S2cTeamSyncEvent::CreateTeam => {
                if *authority != TeamRosterAuthority::Authoritative {
                    return TeamSyncApplyResult::default();
                }
                if *active || (owner.entity_flags & NPC_FLAG_TEAM_CREATE_BLOCKED) != 0 {
                    return TeamSyncApplyResult::default();
                }
                match owner.local_pk {
                    LocalPkRelationView::Unavailable => {
                        *authority = TeamRosterAuthority::Unavailable;
                        TeamSyncApplyResult::default()
                    }
                    LocalPkRelationView::Authoritative { enmity_state, .. }
                        if enmity_state != 0 =>
                    {
                        TeamSyncApplyResult::default()
                    }
                    LocalPkRelationView::Authoritative { .. } => {
                        **slots = empty_team_slots();
                        *leader_id = *owner_dw_id;
                        *loot_mode = 0;
                        slots[0] = TeamSlot {
                            dw_id: *owner_dw_id,
                            occupied: true,
                            name: owner.name.to_owned(),
                            online: true,
                            camp: owner.camp,
                            attr: owner.attr,
                            route: owner.route,
                            blood_step: MAX_TEAM_VITAL_STEP,
                            mana_step: MAX_TEAM_VITAL_STEP,
                            map_id: 0,
                            pos_x: 0,
                            pos_y: 0,
                        };
                        *active = true;
                        TeamSyncApplyResult {
                            owner_flag_2000: Some(true),
                            owner_flag_800: Some(true),
                        }
                    }
                }
            }
            // Subtype 3 (VA 0x004eaed9 -> 0x0055b010 -> 0x004b14f0 / 0x0055aac0): disband/leave.
            S2cTeamSyncEvent::DisbandTeam => {
                let clear_flags = *active || *authority == TeamRosterAuthority::Unavailable;
                **slots = empty_team_slots();
                *leader_id = 0;
                *loot_mode = 0;
                *active = false;
                *authority = TeamRosterAuthority::Authoritative;
                TeamSyncApplyResult {
                    owner_flag_2000: clear_flags.then_some(false),
                    owner_flag_800: clear_flags.then_some(false),
                }
            }
            // Subtype 5 (VA 0x004eaf33 -> 0x0055b0f0): packed snapshot (`79 + 21*n` frame -> `73 + 21*n` payload).
            // Inactive path resets all 8 slots; active reuse overwrites only `0..count` and preserves tail.
            S2cTeamSyncEvent::FullSnapshot {
                leader_id: new_leader,
                loot_mode: new_loot_mode,
                members,
            } => {
                let count = members.len();
                let mut parsed = empty_team_slots();
                for (slot, member) in parsed.iter_mut().zip(members) {
                    slot.dw_id = member.dw_id;
                    slot.occupied = !member.name.is_empty();
                    slot.name = member.name;
                    slot.online = member.online;
                    slot.camp = member.camp;
                    slot.attr = member.attr;
                    slot.route = member.route;
                    if slot.dw_id != 0 {
                        slot.blood_step = MAX_TEAM_VITAL_STEP;
                        slot.mana_step = MAX_TEAM_VITAL_STEP;
                    }
                }

                let owner_flag_2000 = match *authority {
                    TeamRosterAuthority::Authoritative if !*active => {
                        **slots = empty_team_slots();
                        slots[..count].clone_from_slice(&parsed[..count]);
                        *leader_id = new_leader;
                        *loot_mode = new_loot_mode;
                        *active = true;
                        Some(true)
                    }
                    TeamRosterAuthority::Authoritative => {
                        slots[..count].clone_from_slice(&parsed[..count]);
                        *leader_id = new_leader;
                        *loot_mode = new_loot_mode;
                        None
                    }
                    TeamRosterAuthority::Unavailable => {
                        slots[..count].clone_from_slice(&parsed[..count]);
                        *leader_id = new_leader;
                        *loot_mode = new_loot_mode;
                        *active = true;
                        if count == MAX_TEAM_MEMBERS {
                            *authority = TeamRosterAuthority::Authoritative;
                        }
                        Some(true)
                    }
                };
                TeamSyncApplyResult {
                    owner_flag_2000,
                    owner_flag_800: None,
                }
            }
            // Subtype 10 (VA 0x004eb02b -> 0x0055bd60 -> 0x004b15f0): transfer leader to existing member.
            S2cTeamSyncEvent::LeaderChanged {
                new_leader_dw_id, ..
            } => {
                if *authority != TeamRosterAuthority::Authoritative || !*active {
                    return TeamSyncApplyResult::default();
                }
                if new_leader_dw_id != 0
                    && new_leader_dw_id != *leader_id
                    && slots.iter().any(|slot| slot.dw_id == new_leader_dw_id)
                {
                    *leader_id = new_leader_dw_id;
                    TeamSyncApplyResult {
                        owner_flag_2000: None,
                        owner_flag_800: Some(new_leader_dw_id == *owner_dw_id),
                    }
                } else {
                    TeamSyncApplyResult::default()
                }
            }
            // Subtype 11 (VA 0x004eae84 -> 0x004b0da0, 0x004bfe20): periodic member vitals/map/coordinate updates.
            S2cTeamSyncEvent::MemberPosSync { entries } => {
                if *authority != TeamRosterAuthority::Authoritative || !*active {
                    return TeamSyncApplyResult::default();
                }
                for entry in entries {
                    if entry.dw_id == 0 {
                        continue;
                    }
                    for slot in slots.iter_mut() {
                        if slot.dw_id == entry.dw_id {
                            slot.blood_step = entry.blood_step.min(MAX_TEAM_VITAL_STEP);
                            slot.mana_step = entry.mana_step.min(MAX_TEAM_VITAL_STEP);
                            slot.map_id = entry.map_id;
                            slot.pos_x = entry.pos_x;
                            slot.pos_y = entry.pos_y;
                        }
                    }
                }
                TeamSyncApplyResult::default()
            }
            // Subtype 12 (VA 0x004eb048 -> 0x0055b680): loot distribution mode.
            S2cTeamSyncEvent::LootModeSync {
                loot_mode: new_loot_mode,
            } => {
                if *authority != TeamRosterAuthority::Authoritative || !*active {
                    return TeamSyncApplyResult::default();
                }
                *loot_mode = new_loot_mode;
                TeamSyncApplyResult::default()
            }
            // Subtype 13 (VA 0x004eb066 -> 0x004b17f0): member camp/attr/route sync.
            S2cTeamSyncEvent::MemberAttrSync {
                member_dw_id,
                camp,
                attr,
                route,
                ..
            } => {
                if *authority != TeamRosterAuthority::Authoritative || !*active {
                    return TeamSyncApplyResult::default();
                }
                if member_dw_id != 0 {
                    for slot in slots.iter_mut() {
                        if slot.dw_id == member_dw_id {
                            slot.camp = camp;
                            slot.attr = attr;
                            slot.route = route;
                        }
                    }
                }
                TeamSyncApplyResult::default()
            }
            // Subtypes 4, 6, 7, 8, 9 leave roster membership and active flag untouched.
            S2cTeamSyncEvent::InviteReceived { .. }
            | S2cTeamSyncEvent::JoinedNotice { .. }
            | S2cTeamSyncEvent::ApplyReceived { .. }
            | S2cTeamSyncEvent::RejectedNoticeA { .. }
            | S2cTeamSyncEvent::RejectedNoticeB { .. } => TeamSyncApplyResult::default(),
        }
    }
}

//! Verified player counterpart provenance and `0x39` local team-roster state.
//!
//! Evidence (`z_unpacked.exe`, `docs/evidence/social-relation-predicates.md`):
//! - Counterpart lookup `0x0048eee0`: requires `KNpc+0xf0 & 0x200` and `player_registry[KNpc+0xf4]`.
//! - Ordinary `0x23` (`0x004e2a90 -> 0x00495660`) binds local slot `1`. Ordinary remote `0x24`
//!   (`0x004e318b`) allocates no player counterpart. Observer `0x58` and general remote
//!   counterparts remain open (`TODO(FEAT-11-06-51)`).
//! - Team dispatcher `0x004eae30` (jump table `0x004eb098`) maintains `player_registry[1]+0x5d78`.

use crate::entity::EntityKey;

/// Fixed 8-slot capacity scanned linearly by `0x004b0d20` (`roster+0xf8..+0x118`).
pub const MAX_TEAM_MEMBERS: usize = 8;
/// Payload bytes before the counted 21-byte name tail in `0x39` subtype `5` (`+0x06..+0x4f`).
pub const TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN: usize = 73;
/// Per-member name-slot stride in `0x39` subtype `5` (`+0x4f + 21 * i`).
pub const TEAM_SNAPSHOT_NAME_STRIDE: usize = 21;
/// Exact payload size of `0x39` subtypes `0` and `1` (46-byte frame minus 6-byte header).
pub const TEAM_MEMBER_EVENT_PAYLOAD_LEN: usize = 40;
/// NPC flag bit checked by `0x0055ac20` (`0x39` subtype `2` creation guard).
pub const NPC_FLAG_TEAM_CREATE_BLOCKED: u32 = 0x0080_0000;
/// NPC flag bit set on the bound local NPC by `0x0055b0f0` (`0x0055b237..0x0055b241`).
pub const NPC_FLAG_TEAM_SNAPSHOT_BIT: u32 = 0x2000;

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

/// One slot in the 8-entry team roster (`+0xf8` DWORD ID + empty-name occupancy at `0x004b0fa5`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TeamSlot {
    pub dw_id: u32,
    pub occupied: bool,
}

/// Authority status of the local player's team roster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamRosterAuthority {
    Authoritative,
    Unavailable,
}

/// Side-effect flags returned when applying a `0x39` packet to [`LocalTeamState`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TeamSyncApplyResult {
    /// `Some(true)` sets `NPC_FLAG_TEAM_SNAPSHOT_BIT` (`0x2000`, VA `0x0055b237`);
    /// `Some(false)` clears it (VA `0x0055aac0 -> 0x0055ab0e`); `None` leaves it unchanged.
    pub owner_flag_2000: Option<bool>,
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
        slots: [TeamSlot; MAX_TEAM_MEMBERS],
    },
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
            slots: [TeamSlot::default(); MAX_TEAM_MEMBERS],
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
        owner_entity_flags: u32,
        sub_cmd: u8,
        payload: &[u8],
    ) -> TeamSyncApplyResult {
        let Self::Owned {
            owner_dw_id,
            authority,
            active,
            leader_id,
            slots,
        } = self
        else {
            return TeamSyncApplyResult::default();
        };
        if *owner_dw_id != expected_owner_dw_id {
            return TeamSyncApplyResult::default();
        }

        match sub_cmd {
            // Subtype 0 (VA 0x004eaeec -> 0x0055b3b0 -> 0x004b0f50): add member to last unoccupied
            // slot (`0x004b0f8a..0x004b0fbd` scans `0..8` without `break`, retaining highest empty index).
            0 => {
                if payload.len() != TEAM_MEMBER_EVENT_PAYLOAD_LEN
                    || *authority != TeamRosterAuthority::Authoritative
                    || !*active
                {
                    return TeamSyncApplyResult::default();
                }
                let member_id =
                    u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
                if member_id == 0 || slots.iter().any(|slot| slot.dw_id == member_id) {
                    return TeamSyncApplyResult::default();
                }
                if let Some(slot) = slots.iter_mut().rfind(|slot| !slot.occupied) {
                    slot.dw_id = member_id;
                    slot.occupied = payload[8] != 0;
                }
                TeamSyncApplyResult::default()
            }
            // Subtype 1 (VA 0x004eaf50 -> 0x0055b430 -> 0x004b10c0): remove member / leader / self.
            1 => {
                if payload.len() != TEAM_MEMBER_EVENT_PAYLOAD_LEN
                    || *authority != TeamRosterAuthority::Authoritative
                    || !*active
                {
                    return TeamSyncApplyResult::default();
                }
                let member_id =
                    u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
                if member_id == 0 {
                    return TeamSyncApplyResult::default();
                }
                if member_id == *leader_id || member_id == *owner_dw_id {
                    *slots = [TeamSlot::default(); MAX_TEAM_MEMBERS];
                    *leader_id = 0;
                } else {
                    for slot in slots.iter_mut() {
                        if slot.dw_id == member_id {
                            *slot = TeamSlot::default();
                        }
                    }
                }
                if member_id == *owner_dw_id {
                    *active = false;
                    TeamSyncApplyResult {
                        owner_flag_2000: Some(false),
                    }
                } else {
                    TeamSyncApplyResult::default()
                }
            }
            // Subtype 2 (VA 0x004eaec6 -> 0x0055ac20 -> 0x004b1320): create team.
            // PK guard `[player+0x5da0+0x08] == 0` is open (`TODO(FEAT-11-06-50)` / U-50-1):
            // if known guards do not reject creation, resulting authority becomes Unavailable.
            2 => {
                if !payload.is_empty() {
                    return TeamSyncApplyResult::default();
                }
                if *authority == TeamRosterAuthority::Authoritative
                    && (*active || (owner_entity_flags & NPC_FLAG_TEAM_CREATE_BLOCKED) != 0)
                {
                    return TeamSyncApplyResult::default();
                }
                *authority = TeamRosterAuthority::Unavailable;
                TeamSyncApplyResult::default()
            }
            // Subtype 3 (VA 0x004eaed9 -> 0x0055b010 -> 0x004b14f0 / 0x0055aac0): disband/leave.
            3 => {
                if !payload.is_empty() {
                    return TeamSyncApplyResult::default();
                }
                let clear_flag_2000 = *active || *authority == TeamRosterAuthority::Unavailable;
                *slots = [TeamSlot::default(); MAX_TEAM_MEMBERS];
                *leader_id = 0;
                *active = false;
                *authority = TeamRosterAuthority::Authoritative;
                TeamSyncApplyResult {
                    owner_flag_2000: clear_flag_2000.then_some(false),
                }
            }
            // Subtype 5 (VA 0x004eaf33 -> 0x0055b0f0): packed snapshot (`79 + 21*n` frame -> `73 + 21*n` payload).
            // Inactive path resets all 8 slots; active reuse overwrites only `0..count` and preserves tail.
            5 => {
                if payload.len() < TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN {
                    return TeamSyncApplyResult::default();
                }
                let count =
                    u32::from_le_bytes([payload[4], payload[5], payload[6], payload[7]]) as usize;
                if !(1..=MAX_TEAM_MEMBERS).contains(&count) {
                    return TeamSyncApplyResult::default();
                }
                let expected_len =
                    TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN + TEAM_SNAPSHOT_NAME_STRIDE * count;
                if payload.len() != expected_len {
                    return TeamSyncApplyResult::default();
                }

                let new_leader =
                    u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
                let mut parsed = [TeamSlot::default(); MAX_TEAM_MEMBERS];
                for (i, slot) in parsed.iter_mut().enumerate().take(count) {
                    let id_off = 9 + i * 4;
                    let name_off = TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN + i * TEAM_SNAPSHOT_NAME_STRIDE;
                    slot.dw_id = u32::from_le_bytes([
                        payload[id_off],
                        payload[id_off + 1],
                        payload[id_off + 2],
                        payload[id_off + 3],
                    ]);
                    slot.occupied = payload[name_off] != 0;
                }

                let owner_flag_2000 = match *authority {
                    TeamRosterAuthority::Authoritative if !*active => {
                        *slots = [TeamSlot::default(); MAX_TEAM_MEMBERS];
                        slots[..count].copy_from_slice(&parsed[..count]);
                        *leader_id = new_leader;
                        *active = true;
                        Some(true)
                    }
                    TeamRosterAuthority::Authoritative => {
                        slots[..count].copy_from_slice(&parsed[..count]);
                        *leader_id = new_leader;
                        None
                    }
                    TeamRosterAuthority::Unavailable => {
                        slots[..count].copy_from_slice(&parsed[..count]);
                        *leader_id = new_leader;
                        *active = true;
                        if count == MAX_TEAM_MEMBERS {
                            *authority = TeamRosterAuthority::Authoritative;
                        }
                        Some(true)
                    }
                };
                TeamSyncApplyResult { owner_flag_2000 }
            }
            // Subtype 10 (VA 0x004eb02b -> 0x0055bd60 -> 0x004b15f0): transfer leader to existing member.
            10 => {
                if payload.len() < 4 || *authority != TeamRosterAuthority::Authoritative || !*active
                {
                    return TeamSyncApplyResult::default();
                }
                let proposed = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
                if proposed != 0 && slots.iter().any(|slot| slot.dw_id == proposed) {
                    *leader_id = proposed;
                }
                TeamSyncApplyResult::default()
            }
            // Subtype 6 (notice, VA 0x004eafc0 -> 0x0055b4d0), metadata branches (4, 7..=9, 11..=13),
            // and out-of-range subtypes (> 13): leave roster slots and active flag unchanged.
            _ => TeamSyncApplyResult::default(),
        }
    }
}

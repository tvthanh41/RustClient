//! Local player PK sub-object state (`player_registry[1]+0x5da0`) for `S2C 0x3A`.
//!
//! Evidence (`z_unpacked.exe`, `docs/evidence/social-relation-predicates.md`):
//! - Init `0x0053bfd0` (called by `0x004956bf -> 0x004890c0 -> 0x0048930c` on `0x23` bind)
//!   zeroes `+0x8`, `+0xc`, and `+0x3c`.
//! - Dispatcher `0x004eb0d0` (`S2C 0x3A`): sub-cmd `3` (`0x0053c960`) updates `+0x8`/`+0xc`;
//!   sub-cmd `4` (`0x0053cd40`) clears `+0x8`/`+0xc` via `0x0053c960(0,0,0)` then sets `+0x3c`.
//! - Sub-cmd `1` (`0x0053c070`) updates `normal_pk_mode`/`normal_pk_submode`; sub-cmd `5`
//!   (`0x0053cdc0`) and `0x23 aux_0c` update clamped `pk_value` (`0..=10`), without modifying Row-9 fields.
//! - Sub-cmd `2` (`0x0053c520`) does not modify Row-9 fields or normal PK mode/value.

/// Authority status of [`LocalPkState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PkStateAuthority {
    Authoritative,
    Unavailable,
}

/// Read-only Row-9 PK view consumed by `relation.rs` (`TASK-11-06-60`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalPkRelationView {
    Authoritative {
        /// `[player+0x5da0+0x8]` enmity/feud state (`2` triggers Row-9 peace on ID match).
        enmity_state: u32,
        /// `[player+0x5da0+0xc]` identity DWORD compared against opposite `dw_id`.
        enmity_target_id: u32,
        /// `[player+0x5da0+0x3c]` exercise/sparring active flag (nonzero triggers Row-9 peace on ID match).
        exercise_active: bool,
    },
    Unavailable,
}

/// Single authoritative owner for local slot-1 (`player_registry[1]+0x5da0`) Row-9 PK state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum LocalPkState {
    #[default]
    Unowned,
    Owned {
        owner_dw_id: u32,
        authority: PkStateAuthority,
        enmity_state: u32,
        enmity_target_id: u32,
        exercise_active: bool,
        normal_pk_mode: u8,
        normal_pk_submode: u8,
        pk_value: u8,
    },
}

impl LocalPkState {
    /// Constructs a confirmed-zeroed PK state for a newly bound ordinary `0x23` login identity.
    #[must_use]
    pub fn new_initialized(owner_dw_id: u32) -> Self {
        Self::Owned {
            owner_dw_id,
            authority: PkStateAuthority::Authoritative,
            enmity_state: 0,
            enmity_target_id: 0,
            exercise_active: false,
            normal_pk_mode: 0,
            normal_pk_submode: 0,
            pk_value: 0,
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
    pub fn normal_pk_mode(&self) -> Option<u8> {
        match self {
            Self::Unowned => None,
            Self::Owned { normal_pk_mode, .. } => Some(*normal_pk_mode),
        }
    }

    #[must_use]
    pub fn normal_pk_submode(&self) -> Option<u8> {
        match self {
            Self::Unowned => None,
            Self::Owned {
                normal_pk_submode, ..
            } => Some(*normal_pk_submode),
        }
    }

    #[must_use]
    pub fn pk_value(&self) -> Option<u8> {
        match self {
            Self::Unowned => None,
            Self::Owned { pk_value, .. } => Some(*pk_value),
        }
    }

    /// Sets PK value (`0x0053cdc0`), clamped to `0..=10`, when owned by `expected_owner_dw_id`.
    pub fn set_pk_value(&mut self, expected_owner_dw_id: u32, raw: i8) {
        if let Self::Owned {
            owner_dw_id,
            pk_value,
            ..
        } = self
        {
            if *owner_dw_id == expected_owner_dw_id {
                *pk_value = raw.clamp(0, 10) as u8;
            }
        }
    }

    /// Returns the read-only Row-9 PK view when owned by `expected_owner_dw_id` and authoritative.
    #[must_use]
    pub fn relation_view(&self, expected_owner_dw_id: u32) -> LocalPkRelationView {
        match self {
            Self::Owned {
                owner_dw_id,
                authority: PkStateAuthority::Authoritative,
                enmity_state,
                enmity_target_id,
                exercise_active,
                ..
            } if *owner_dw_id == expected_owner_dw_id => LocalPkRelationView::Authoritative {
                enmity_state: *enmity_state,
                enmity_target_id: *enmity_target_id,
                exercise_active: *exercise_active,
            },
            _ => LocalPkRelationView::Unavailable,
        }
    }

    /// Downgrades a retained `Owned` PK state to `Unavailable` when a Row-9-mutating `0x3A`
    /// sub-command (`3 | 4`) arrives while the live counterpart is detached (e.g. after `0x22`).
    /// Sub-commands `1`, `2`, `5`, and out-of-range values do not touch Row-9 fields.
    pub fn note_detached_sync(&mut self, sub_cmd: u8) {
        if matches!(sub_cmd, 3 | 4) {
            if let Self::Owned { authority, .. } = self {
                *authority = PkStateAuthority::Unavailable;
            }
        }
    }

    /// Applies one decoded `S2C 0x3A` (`S2cPlayerPkSync`) event for the live slot-1 owner.
    pub fn apply_sync(&mut self, expected_owner_dw_id: u32, sub_cmd: u8, payload: &[u8]) {
        let Self::Owned {
            owner_dw_id,
            authority,
            enmity_state,
            enmity_target_id,
            exercise_active,
            normal_pk_mode,
            normal_pk_submode,
            pk_value,
        } = self
        else {
            return;
        };
        if *owner_dw_id != expected_owner_dw_id {
            return;
        }

        match sub_cmd {
            // Sub-cmd 1 (VA 0x004eb12d -> 0x0053c070): update normal PK mode and submode.
            1 => {
                let Some(&byte) = payload.first() else {
                    return;
                };
                *normal_pk_mode = byte & 0x0f;
                *normal_pk_submode = byte >> 4;
            }
            // Sub-cmd 3 (VA 0x004eb158 -> 0x0053c960): update enmity state (+0x8) and target (+0xc).
            3 => {
                if payload.len() < 5 {
                    return;
                }
                let mode = payload[0];
                let id = u32::from_le_bytes([payload[1], payload[2], payload[3], payload[4]]);
                match mode {
                    0 => {
                        *enmity_state = 0;
                        *enmity_target_id = 0;
                    }
                    mode @ (1 | 2) => {
                        let target_state = u32::from(mode);
                        if *authority == PkStateAuthority::Authoritative
                            && *enmity_state != target_state
                        {
                            *enmity_state = target_state;
                            if (id as i32) > 0 {
                                *enmity_target_id = id;
                            }
                        }
                    }
                    _ => {}
                }
            }
            // Sub-cmd 4 (VA 0x004eb184 -> 0x0053cd40): unconditionally clears enmity via
            // 0x0053c960(0, 0, 0) then sets exercise_active (+0x3c).
            4 => {
                if payload.len() < 5 {
                    return;
                }
                *enmity_state = 0;
                *enmity_target_id = 0;
                *exercise_active = payload[0] != 0;
                *authority = PkStateAuthority::Authoritative;
            }
            // Sub-cmd 5 (VA 0x004eb1b0 -> 0x0053cdc0): set PK value clamped to 0..=10.
            5 => {
                let Some(&raw) = payload.first() else {
                    return;
                };
                *pk_value = (raw as i8).clamp(0, 10) as u8;
            }
            // Sub-cmd 2 and out-of-range do not modify tracked PK fields.
            _ => {}
        }
    }
}

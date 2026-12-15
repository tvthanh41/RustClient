//! Player `KPlayer+0x668c` bit-4 sleep-effect state and `\settings\npcres\角色特效.txt` lookup.
//!
//! Evidence (`z_unpacked.exe`, `docs/evidence/entity-visibility-resource-state.md`):
//! - Writers: `0x25` `flags1` bit 3 (`0x004e4f3a..0x004e4ff0`), `0x6d` `bit28` (`0x004e4626..0x004e46dc`).
//! - Resource ID `0x03a60102`: category `2`, variant `1`, effect ID `0x03a6` (`934`) -> `\Image\effect\sfx\其他\睡眠.3e`.
//! - Consumed by `WorldRenderBridge::collect_scene` (`RenderFrame::local_sleep_effect_active`).

use std::collections::HashMap;

use jx2_data::TabDocument;
use jx2_render::{decode_gbk_text, read_vfs_gbk, Effect3eFile, RenderError};
use jx2_vfs::VirtualFileSystem;

use crate::error::WorldError;

/// `KPlayer+0x668c` sleep bit tested by `0x00422b70(player, 4)` and updated by `0x0048a0d0`.
pub const PLAYER_FLAG_SLEEP: u32 = 0x4;
/// Packed resource mode passed to `0x0054f780` (attach) and `0x00550000` (remove).
pub const SLEEP_EFFECT_RESOURCE_ID: u32 = 0x03a6_0102;
/// Unpacked effect ID `(0x03a60102 >> 16) as i16` (`VA 0x0054f7c5..0x0054f7ce`).
pub const SLEEP_EFFECT_ID: i32 = 934;
/// GBK VFS path loaded by `0x0047e060` (`VA 0x008670c0`).
pub const NPC_EFFECT_TABLE_PATH: &str = r"\settings\npcres\角色特效.txt";
/// Maximum entries loaded by `0x0047e132` (`cmp [eax+0x5400], 0x100`).
pub const MAX_NPC_EFFECT_ENTRIES: usize = 256;

/// Clear-side `KNpc+0x3914` (`0x004eed00`) 2-tick `SendCommand` debounce window (`0x0049ec22`).
/// See `docs/evidence/npc-duration-and-cooldown-audit.md`.
pub const SEND_COMMAND_DEBOUNCE_TICKS: u64 = 2;

/// Outcome of one idempotent sleep-bit transition (`0x004e4665..0x004e46dc`, `0x004e4f79..0x004e4ff0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerSleepTransition {
    Attached { resource_id: u32 },
    Detached { resource_id: u32 },
    Unchanged,
}

/// Single authoritative owner for local slot-1 `KPlayer+0x668c` bit-4 sleep-effect state.
///
/// Zero-initialized on fresh `0x23` identity bind (`0x00488a7e`, `0x00488b2b`, `0x00488b9a`,
/// `0x004896c3`), preserved across same-ID `0x23` refreshes.
/// `sleep_effect_active` is consumed by `WorldRenderBridge::collect_scene`
/// (`RenderFrame::local_sleep_effect_active`).
/// Clear-side `KNpc+0x3914` (`0x004eed00`) is a 2-tick `SendCommand` debounce stamp
/// (`0x0049ec22`, `docs/evidence/npc-duration-and-cooldown-audit.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LocalPlayerEffectState {
    #[default]
    Unowned,
    Owned {
        owner_dw_id: u32,
        player_flags_668c: u32,
        sleep_effect_active: bool,
        sleep_attach_count: u64,
        sleep_detach_count: u64,
        // TODO(TASK-23-03A): wire last_debounce_tick, apply_sleep_bit_at, and is_command_debounced into sync/SendCommand.
        last_debounce_tick: Option<u64>,
    },
}

impl LocalPlayerEffectState {
    #[must_use]
    pub fn new_clear(owner_dw_id: u32) -> Self {
        Self::Owned {
            owner_dw_id,
            player_flags_668c: 0,
            sleep_effect_active: false,
            sleep_attach_count: 0,
            sleep_detach_count: 0,
            last_debounce_tick: None,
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
    pub fn sleep_active(&self) -> bool {
        matches!(
            self,
            Self::Owned {
                sleep_effect_active: true,
                ..
            }
        )
    }

    #[must_use]
    pub fn transition_counts(&self) -> (u64, u64) {
        match self {
            Self::Unowned => (0, 0),
            Self::Owned {
                sleep_attach_count,
                sleep_detach_count,
                ..
            } => (*sleep_attach_count, *sleep_detach_count),
        }
    }

    /// Returns active packed `.3e` resource IDs attached to the local player state.
    // TODO(TASK-23-03A): consume active_effect_resource_ids and load_transition_effect_3e in world/render sync.
    #[must_use]
    pub fn active_effect_resource_ids(&self) -> Vec<u32> {
        if self.sleep_active() {
            vec![SLEEP_EFFECT_RESOURCE_ID]
        } else {
            Vec::new()
        }
    }

    /// Stamps `KNpc+0x3914` (`0x004eed00`, `0x0049ee0d`) with `now_tick` for 2-tick command debounce.
    pub fn stamp_command_debounce(&mut self, now_tick: u64) {
        if let Self::Owned {
            last_debounce_tick, ..
        } = self
        {
            *last_debounce_tick = Some(now_tick);
        }
    }

    /// Returns `true` when `now_tick - last_debounce_tick < 2` (`0x0049ec22`).
    #[must_use]
    pub fn is_command_debounced(&self, now_tick: u64) -> bool {
        match self {
            Self::Owned {
                last_debounce_tick: Some(stamp),
                ..
            } => now_tick.saturating_sub(*stamp) < SEND_COMMAND_DEBOUNCE_TICKS,
            _ => false,
        }
    }

    pub fn apply_sleep_bit(
        &mut self,
        expected_owner_dw_id: u32,
        incoming: bool,
    ) -> PlayerSleepTransition {
        self.apply_sleep_bit_inner(expected_owner_dw_id, incoming, None)
    }

    /// Applies the sleep bit and stamps `last_debounce_tick` on clear (`0x004eed00`).
    // TODO(TASK-23-03A): replace WorldState::apply_sleep_bit call with apply_sleep_bit_at(now_tick).
    pub fn apply_sleep_bit_at(
        &mut self,
        expected_owner_dw_id: u32,
        incoming: bool,
        now_tick: u64,
    ) -> PlayerSleepTransition {
        self.apply_sleep_bit_inner(expected_owner_dw_id, incoming, Some(now_tick))
    }

    fn apply_sleep_bit_inner(
        &mut self,
        expected_owner_dw_id: u32,
        incoming: bool,
        now_tick: Option<u64>,
    ) -> PlayerSleepTransition {
        let Self::Owned {
            owner_dw_id,
            player_flags_668c,
            sleep_effect_active,
            sleep_attach_count,
            sleep_detach_count,
            last_debounce_tick,
        } = self
        else {
            return PlayerSleepTransition::Unchanged;
        };
        if *owner_dw_id != expected_owner_dw_id {
            return PlayerSleepTransition::Unchanged;
        }
        let currently_set = (*player_flags_668c & PLAYER_FLAG_SLEEP) != 0;
        match (currently_set, incoming) {
            (false, true) => {
                *player_flags_668c |= PLAYER_FLAG_SLEEP;
                *sleep_effect_active = true;
                *sleep_attach_count += 1;
                PlayerSleepTransition::Attached {
                    resource_id: SLEEP_EFFECT_RESOURCE_ID,
                }
            }
            (true, false) => {
                *player_flags_668c &= !PLAYER_FLAG_SLEEP;
                *sleep_effect_active = false;
                *sleep_detach_count += 1;
                if let Some(tick) = now_tick {
                    *last_debounce_tick = Some(tick);
                }
                PlayerSleepTransition::Detached {
                    resource_id: SLEEP_EFFECT_RESOURCE_ID,
                }
            }
            _ => PlayerSleepTransition::Unchanged,
        }
    }
}

/// Unpacks `(category, variant_flag, effect_id)` from a packed resource mode (`VA 0x0054f7a7..0x0054f7e2`).
#[must_use]
pub fn unpack_effect_resource_id(packed: u32) -> Option<(u8, bool, i32)> {
    let category = (packed & 0xff) as u8;
    if category >= 7 {
        return None;
    }
    let variant = (packed & 0x100) != 0;
    let effect_id = i32::from(((packed as i32) >> 16) as i16);
    Some((category, variant, effect_id))
}

/// Parsed `\settings\npcres\角色特效.txt` table (`VA 0x0047e060..0x0047e236`).
#[derive(Debug, Clone, Default)]
pub struct NpcEffectTable {
    entries: HashMap<i32, String>,
}

impl NpcEffectTable {
    /// Parses TSV content matching `0x0047e12c..0x0047e236`: skips header row, stops on `id == 0`
    /// or `256` entries, ignores rows with empty path column.
    pub fn parse_tsv(text: &str) -> Result<Self, WorldError> {
        let doc = TabDocument::parse(text)?;
        let mut entries = HashMap::new();
        for row_idx in 0..doc.row_count() {
            if entries.len() >= MAX_NPC_EFFECT_ENTRIES {
                break;
            }
            let Some(id_str) = doc.get_str(row_idx, 0) else {
                break;
            };
            let id: i32 = id_str.trim().parse().unwrap_or(0);
            if id == 0 {
                break;
            }
            if let Some(path) = doc
                .get_str(row_idx, 1)
                .map(str::trim)
                .filter(|p| !p.is_empty())
            {
                entries.entry(id).or_insert_with(|| path.to_string());
            }
        }
        Ok(Self { entries })
    }

    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, WorldError> {
        let bytes = read_vfs_gbk(vfs, NPC_EFFECT_TABLE_PATH)?;
        let text = decode_gbk_text(&bytes);
        Self::parse_tsv(&text)
    }

    #[must_use]
    pub fn path_for_id(&self, effect_id: i32) -> Option<&str> {
        self.entries.get(&effect_id).map(String::as_str)
    }

    pub fn load_effect_3e(
        &self,
        vfs: &VirtualFileSystem,
        packed: u32,
    ) -> Result<(String, Effect3eFile), WorldError> {
        let (_, _, effect_id) = unpack_effect_resource_id(packed).ok_or_else(|| {
            WorldError::Render(RenderError::InvalidEffectHeader(format!(
                "invalid effect category in 0x{packed:08x}"
            )))
        })?;
        let path = self.path_for_id(effect_id).ok_or_else(|| {
            WorldError::Render(RenderError::InvalidEffectHeader(format!(
                "missing effect id {effect_id} in {NPC_EFFECT_TABLE_PATH}"
            )))
        })?;
        let bytes = read_vfs_gbk(vfs, path)?;
        let effect = Effect3eFile::parse(&bytes)?;
        Ok((path.to_string(), effect))
    }

    /// Resolves and loads the `.3e` effect for a [`PlayerSleepTransition::Attached`] trigger.
    pub fn load_transition_effect_3e(
        &self,
        vfs: &VirtualFileSystem,
        transition: PlayerSleepTransition,
    ) -> Result<Option<(String, Effect3eFile)>, WorldError> {
        match transition {
            PlayerSleepTransition::Attached { resource_id } => {
                self.load_effect_3e(vfs, resource_id).map(Some)
            }
            PlayerSleepTransition::Detached { .. } | PlayerSleepTransition::Unchanged => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleep_clear_stamps_two_tick_command_debounce_and_triggers_resource_id() {
        let mut state = LocalPlayerEffectState::new_clear(42);
        assert!(state.active_effect_resource_ids().is_empty());
        assert!(!state.is_command_debounced(10));

        assert_eq!(
            state.apply_sleep_bit_at(42, true, 10),
            PlayerSleepTransition::Attached {
                resource_id: SLEEP_EFFECT_RESOURCE_ID,
            }
        );
        assert_eq!(
            state.active_effect_resource_ids(),
            vec![SLEEP_EFFECT_RESOURCE_ID]
        );
        assert!(!state.is_command_debounced(10));

        assert_eq!(
            state.apply_sleep_bit_at(42, false, 15),
            PlayerSleepTransition::Detached {
                resource_id: SLEEP_EFFECT_RESOURCE_ID,
            }
        );
        assert!(state.active_effect_resource_ids().is_empty());
        assert!(state.is_command_debounced(15));
        assert!(state.is_command_debounced(16));
        assert!(!state.is_command_debounced(17));
    }
}

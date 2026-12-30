//! World entity network synchronization (`0x22..0x2a`, `0x40`, `0x6d`, `0x7e`, `0x88`, `0x89`).
//!
//! Consumes the typed [`ServerPacket`]s decoded by `jx2-protocol` and
//! mutates [`WorldState`]/`KSubWorld`.
//!
//! Deliberate deviations from the original client are marked with `Deviation:`.

mod attributes;
mod combat_packets;
mod commands;
mod entity_sync;
mod tags;

use entity_sync::apply_player_state_flags;
use std::collections::HashMap;

use jx2_nav::ReconcileEvent;
use jx2_protocol::dispatcher::ServerPacket;
use jx2_protocol::npc::{
    initial_doing_from_state_byte, C2sNpcRequest, DecodedAttackCommand, NpcCommandKind,
    NpcNormalEquipRaw, S2cCustomCampPairSync, S2cNpcCommandSync, S2cNpcCustomCampSync,
    S2cNpcDeathSync, S2cNpcMedSync, S2cNpcMinSync, S2cNpcNormalSync, S2cNpcPlayerSync,
    S2cNpcPosMinSync, S2cNpcRemoveSync, S2cNpcSecondarySync, S2cNpcSyncWithoutPos,
    S2cNpcTagValueSync, S2cNpcTongSync, S2cSyncWorld,
};
use jx2_protocol::player::{
    AntiAddictionState, RoleSex, S2cAntiAddictionSync, S2cAttributeSetSync, S2cNpcNicknameSync,
    S2cPlayerAttr2Sync, S2cPlayerAttrSync, S2cPlayerCharmSync, S2cPlayerFactionSync,
    S2cPlayerNormalSync, S2cPlayerRebornSync, S2cPlayerSaveBlobSync,
};
use jx2_protocol::social::S2cTeamSync;
use jx2_protocol::{C2sObjStateRequest, S2cCombatFeedback, S2cMissileSync, WireAttackTarget};
use jx2_render::coords::{mps_to_map, WorldMpsCoord};
use jx2_render::PlayerEquipmentIds;

use crate::entity::{
    ActiveCastState, CharacterStatSync, EffectiveDamageSync, EntityEquipment, EntityKey,
    FiveElementSeries, LinkedEntityRef, LocalVitalSync, NpcKind, PlayerNormalSyncMirror, RushState,
    WorldEntity,
};
use crate::error::WorldError;
use crate::fsm::{can_change_doing_for_entity, NpcCommand, NpcDoing};
use crate::movement::dir64_from_delta;
use crate::template::NpcTemplateTable;
use crate::world::WorldState;

/// Cooldown between two unknown-entity recovery requests for the same ID (18 simulation ticks).
pub const REQUEST_COOLDOWN_TICKS: u64 = 18;

/// Maximum local entity count at which recovery requests are issued.
pub const MAX_REQUESTED_ENTITY_COUNT: usize = 254;

/// Simulation ticks per second used for timed entities (18 TPS).
pub const TICKS_PER_SECOND: u32 = 18;

/// Inclusive local status ID range preserved across local-player death (`0x004a2d51..0x004a2e72`).
pub use jx2_combat::DEATH_PRESERVED_STATUS_ID_RANGE;

/// Camp-to-current-camp mapping table (33 entries; out-of-range maps to 0).
const CURRENT_CAMP_TABLE: [u8; 33] = [
    0x00, 0x01, 0x01, 0x01, 0x01, 0x05, 0x05, 0x03, 0x03, 0x03, 0x04, 0x04, 0x04, 0x02, 0x02, 0x02,
    0x06, 0x06, 0x06, 0x07, 0x07, 0x07, 0x08, 0x08, 0x09, 0x09, 0x09, 0x09, 0x0a, 0x0a, 0x0a, 0x05,
    0x08,
];

/// Maps camp to current camp; values outside `0..=0x20` map to `0`.
#[must_use]
pub fn current_camp_from_camp(camp: u8) -> u8 {
    CURRENT_CAMP_TABLE
        .get(usize::from(camp))
        .copied()
        .unwrap_or(0)
}

/// Maps a `SendCommand` command id to the `NpcDoing` state its dispatch handler sets
/// (`0x0049f9a4`; `0x04` selects a target without changing `m_Doing`).
#[must_use]
pub fn doing_from_command_id(command_id: u32) -> Option<NpcDoing> {
    let doing = match command_id {
        1 => NpcDoing::None,
        2 | 0x12 | 0x18 => NpcDoing::Stand,
        3 | 0x19 => NpcDoing::Attack,
        5 => NpcDoing::Hurt,
        6 => NpcDoing::Block,
        7 => NpcDoing::Dodge,
        8 => NpcDoing::Death,
        9 => NpcDoing::Corpse,
        10 => NpcDoing::Hurt,
        11 => NpcDoing::Knockdown,
        0x0e => NpcDoing::SpecialSkill,
        0x0f => NpcDoing::RunAttack,
        0x11 => NpcDoing::JumpAttack,
        0x13 => NpcDoing::Revive,
        0x14 => NpcDoing::Stall,
        0x15 => NpcDoing::MovePos,
        0x16 => NpcDoing::KnockBack,
        0x17 => NpcDoing::Drag,
        0x1a => NpcDoing::Special4,
        0x1b => NpcDoing::Pet,
        0x1d => NpcDoing::None2,
        0x1e => NpcDoing::RunAttackMagic,
        // Dispatch default -> SetDoing(0).
        0x0c | 0x0d | 0x10 | 0x1c => NpcDoing::None,
        _ => return None,
    };
    Some(doing)
}

/// Resolves stationary reaction frame budgets for ordinary `0x26`/`0x24` commands `5`/`6`/`7`
/// (`Hurt`/`Block`/`Dodge`) from `NpcTemplateTable`, falling back to clip metadata / default.
/// See docs/evidence/s2c-0x26-combat-reaction-rubberbanding.md.
pub(crate) fn resolve_reaction_frames(
    entity: &mut WorldEntity,
    templates: &NpcTemplateTable,
    command_id: u32,
    param_y: i32,
) -> u32 {
    if let Some((hurt, block, dodge)) = templates.reaction_budgets_for(entity) {
        return match command_id {
            5 => {
                ((i32::from(hurt).saturating_mul(param_y.saturating_add(100))) / 100).max(1) as u32
            }
            6 => i32::from(block).max(1) as u32,
            7 => i32::from(dodge).max(1) as u32,
            _ => 1,
        };
    }
    let doing = match command_id {
        5 => NpcDoing::Hurt,
        6 => NpcDoing::Block,
        7 => NpcDoing::Dodge,
        _ => NpcDoing::Stand,
    };
    entity.resolve_command_duration(doing, None).frames.max(1)
}

/// Resolves the `0x24` `S2cNpcNormalSync` initial command frame budget for `command_id`/`doing`
/// (`z_unpacked.exe` `0x004e3662..0x004e36f7`).
///
/// Single source of truth shared between `WorldSyncHandler::apply_npc_normal` and
/// `WorldSimulation::feed_network_frame` post-preparation reconciliation.
pub(crate) fn resolve_npc_normal_initial_total_frames(
    entity: &mut WorldEntity,
    templates: &NpcTemplateTable,
    command_id: u32,
    doing: NpcDoing,
    param_y: i32,
) -> u32 {
    match command_id {
        0x01 | 0x02 | 0x0c | 0x10 => 0,
        0x05..=0x07 => resolve_reaction_frames(entity, templates, command_id, param_y),
        0x08 | 0x0b => 0x36,
        0x09 => 0,
        0x0a => u32::try_from(param_y).unwrap_or(1).max(1),
        _ => entity.resolve_command_duration(doing, None).frames,
    }
}

/// Sets or clears `mask` in a raw entity flag word.
fn set_flag(bits: &mut u32, mask: u32, enabled: bool) {
    if enabled {
        *bits |= mask;
    } else {
        *bits &= !mask;
    }
}

/// Applies the three entity flags shared by `0x25` and `0x6d`:
/// `0x0020_0000`, `0x0800_0000`, `0x0004_0000`.
fn apply_pos_min_flag_trio(
    entity: &mut WorldEntity,
    flag_200000: bool,
    flag_8000000: bool,
    flag_40000: bool,
) {
    set_flag(&mut entity.entity_flags, 0x0020_0000, flag_200000);
    set_flag(&mut entity.entity_flags, 0x0800_0000, flag_8000000);
    set_flag(&mut entity.entity_flags, 0x0004_0000, flag_40000);
}

/// Resets an entity directly to Stand/None state.
///
/// Bypasses [`NpcCommand`] priority guards; used by detached entry gates.
fn reset_to_on_stand(entity: &mut WorldEntity) {
    entity.doing = NpcDoing::None;
    entity.target_mps = None;
    entity.knockback_speed = 0;
    entity.cur_frame = 0;
    entity.total_frames = 0;
    entity.last_attack_target = None;
    entity.active_cast = None;
    entity.leap = None;
    entity.rush = None;
}

/// Shared cmd-8 death-cast body for `0x26` id `8` and `0x2a`.
///
/// Sets `life = 1`, clears `attr_c1`/`attr_c2` and `map_z`, and sets death flags.
/// `TODO(FEAT-13-BUFFS)`: buff purge and container clears in FEAT-13.
/// `TODO(FEAT-11-05-06)`: auxiliary death helpers.
fn apply_cmd8_death_cast(entity: &mut WorldEntity) {
    entity.life_percent = 1;
    entity.attr_c1 = 0;
    entity.attr_c2 = 0;
    entity.map_z = 0;
    entity.misc_flags_f0 |= 2;
    entity.entity_flags |= 0x80;
    entity.last_attack_target = None;
}

/// The `0x26` handler only forwards these command ids for the local player;
/// all other ids are ignored for the local player.
#[must_use]
pub fn local_player_accepts_command(command_id: u8) -> bool {
    matches!(
        command_id,
        0x01 | 0x05
            | 0x06
            | 0x07
            | 0x0a
            | 0x0b
            | 0x0e
            | 0x11
            | 0x12
            | 0x15
            | 0x16
            | 0x17
            | 0x18
            | 0x19
    )
}

/// Counters describing how many entity-sync packets were applied.
#[derive(Debug, Default, Clone, Copy)]
pub struct SyncStats {
    pub spawned: u64,
    pub removed: u64,
    pub updated: u64,
    pub unknown_requests: u64,
    pub dropped_unknown_requests: u64,
    /// `0x26` command ids ignored for the local player.
    pub filtered_local_commands: u64,
    /// `0x26`/`0x27`/`0x40` sub-values decoded but intentionally not applied.
    pub unhandled_subcommands: u64,
    /// `0x25` packets for player-kind entities whose counterpart provenance is `Unavailable`
    /// (unbound remote players without `S2C 0x58` counterpart).
    pub unapplied_player_state_bit3: u64,
    /// `0x6d` packets for player-kind entities whose counterpart provenance is `Unavailable`
    /// (unbound remote players without `S2C 0x58` counterpart).
    pub unapplied_player_state_bit28: u64,
    /// `0x23` packets whose sex byte is anomalous.
    pub anomalous_sex: u64,
}

/// Applies decoded S2C entity-sync packets to a [`WorldState`].
pub struct WorldSyncHandler {
    pending_requests: Vec<C2sNpcRequest>,
    pending_obj_state_requests: Vec<C2sObjStateRequest>,
    request_cooldowns: HashMap<u32, u64>,
    reconcile_events: Vec<ReconcileEvent>,
    pub stats: SyncStats,
}

impl Default for WorldSyncHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl WorldSyncHandler {
    #[must_use]
    pub fn new() -> Self {
        Self {
            pending_requests: Vec::new(),
            pending_obj_state_requests: Vec::new(),
            request_cooldowns: HashMap::new(),
            reconcile_events: Vec::new(),
            stats: SyncStats::default(),
        }
    }

    /// Applies one decoded server packet. `current_tick` is the world simulation tick used for
    /// the per-ID recovery-request cooldown.
    pub fn handle_packet(
        &mut self,
        world: &mut WorldState,
        packet: &ServerPacket,
        current_tick: u64,
    ) {
        world.current_tick = world.current_tick.max(current_tick);
        match packet {
            ServerPacket::SyncWorld(p) => self.on_sync_world(world, p),
            ServerPacket::PlayerNormalSync(p) => self.on_player_normal_sync(world, p),
            ServerPacket::NpcNormalSync(p) => self.on_npc_normal_sync(world, p),
            ServerPacket::NpcPlayerSync(p) => self.on_npc_player_sync(world, p),
            ServerPacket::NpcPosMinSync(p) => self.on_npc_pos_min_sync(world, p, current_tick),
            ServerPacket::NpcMinSync(p) => self.on_npc_min_sync(world, p, current_tick),
            ServerPacket::NpcMedSync(p) => self.on_npc_med_sync(world, p, current_tick),
            ServerPacket::NpcSyncWithoutPos(p) => self.on_npc_sync_without_pos(world, p),
            ServerPacket::NpcSecondarySync(p) => self.on_npc_secondary_sync(world, p, current_tick),
            ServerPacket::NpcCommandSync(p) => self.on_npc_command_sync(world, p, current_tick),
            ServerPacket::NpcRemoveSync(p) => self.on_npc_remove_sync(world, p),
            ServerPacket::NpcDeathSync(p) => self.on_npc_death_sync(world, p, current_tick),
            ServerPacket::CustomCampPairSync(p) => self.on_custom_camp_pair_sync(world, p),
            ServerPacket::NpcCustomCampSync(p) => self.on_npc_custom_camp_sync(world, p),
            ServerPacket::TeamSync(p) => self.on_team_sync(world, p),
            ServerPacket::PlayerPkSync(p) => self.on_player_pk_sync(world, p),
            ServerPacket::PlayerAttrSync(p) => self.on_player_attr_sync(world, p),
            ServerPacket::PlayerAttr2Sync(p) => self.on_player_attr2_sync(world, p),
            ServerPacket::SkillModifierSync(rec) => {
                if world.local_player.is_some() {
                    world.local_skills.apply_modifier(*rec);
                }
            }
            ServerPacket::NpcTagValueSync(p) => self.on_npc_tag_value_sync(world, p),
            ServerPacket::NpcTongSync(p) => self.on_npc_tong_sync(world, p),
            ServerPacket::NpcNicknameSync(p) => self.on_npc_nickname_sync(world, p),
            ServerPacket::PlayerFactionSync(p) => self.on_player_faction_sync(world, p),
            ServerPacket::AttributeSetSync(p) => self.on_attribute_set_sync(world, p),
            ServerPacket::AntiAddictionSync(p) => self.on_anti_addiction_sync(world, p),
            ServerPacket::PlayerSaveBlobSync(p) => self.on_player_save_blob_sync(world, p),
            ServerPacket::PlayerRebornSync(p) => self.on_player_reborn_sync(world, p),
            ServerPacket::PlayerCharmSync(p) => self.on_player_charm_sync(world, p),
            ServerPacket::SyncTaskValue(p) if p.task_id == 0x602 => {
                world.set_local_task_0x602(p.value);
            }
            ServerPacket::MissileSync(p) => self.on_missile_sync(world, p, current_tick),
            ServerPacket::MissileRemove(p) => {
                world.missiles.apply_s2c_remove(p.missile_id);
            }
            // See docs/evidence/skill-missile-spawn-collision-and-3e-parity.md (0x004e5dd0 -> 0x004ef310).
            ServerPacket::MissileStateSync(p) => {
                tracing::debug!(
                    missile_id = p.param1,
                    active_count = p.param2,
                    "S2C 0x76 missile active-count sync"
                );
            }
            ServerPacket::ObjAddSync(p) => world.sync_ground_object_add(&p.0),
            ServerPacket::ObjSyncState(p) => {
                if !world.ground_objects.apply_state(p) {
                    self.pending_obj_state_requests
                        .push(C2sObjStateRequest { obj_id: p.obj_id });
                }
            }
            ServerPacket::ObjSyncData(p) => world.sync_ground_object_refresh(&p.0),
            ServerPacket::ObjRemove(p) => world.sync_ground_object_remove(p.obj_id),
            ServerPacket::CombatStatus(msg) if world.local_player.is_some() => {
                world.local_statuses.apply_update(msg, current_tick);
            }
            ServerPacket::CombatFeedback(p) => self.on_combat_feedback(world, p, current_tick),
            ServerPacket::ItemSessionReset(_) => {
                if let Some(entity) = world.local_player.and_then(|key| world.get_mut(key)) {
                    entity.effective_damage = EffectiveDamageSync::default();
                    entity.stat_sync = CharacterStatSync::default();
                }
            }
            _ => {}
        }
    }

    /// Returns and clears the queued `C2S 0x26` sub-opcode `0` recovery requests.
    pub fn drain_outbound_requests(&mut self) -> Vec<C2sNpcRequest> {
        std::mem::take(&mut self.pending_requests)
    }

    /// Returns and clears queued `C2S 0x26/0x08` unknown ground-object state requests.
    pub fn drain_obj_state_requests(&mut self) -> Vec<C2sObjStateRequest> {
        std::mem::take(&mut self.pending_obj_state_requests)
    }

    /// Returns and clears queued visual position reconciliation events (`0x25`, `0x22`, `0x29`, `0x27`).
    pub fn take_reconcile_events(&mut self) -> Vec<ReconcileEvent> {
        std::mem::take(&mut self.reconcile_events)
    }

    /// Dispatches a server-forced FSM command (`bForce == 1`) and counts accepted applications.
    fn send(&mut self, world: &mut WorldState, key: EntityKey, command: NpcCommand) -> bool {
        match world.send_forced_command(key, command) {
            Ok(true) => {
                self.stats.updated += 1;
                true
            }
            Ok(false) => false,
            Err(error) => {
                tracing::warn!(%error, "entity command dispatch failed");
                false
            }
        }
    }
    /// `0x22` `S2C_SyncWorld`: removes non-local entities, detaches the preserved local player,
    /// switches map, and stores weather.
    fn on_sync_world(&mut self, world: &mut WorldState, p: &S2cSyncWorld) {
        world.sync_world(p.subworld_id, p.region_id, p.weather);
        self.pending_obj_state_requests.clear();
        self.reconcile_events.clear();
        self.reconcile_events.push(ReconcileEvent::clear_all());
    }
}

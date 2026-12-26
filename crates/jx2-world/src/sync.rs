//! World entity network synchronization (`0x22..0x2a`, `0x40`, `0x6d`, `0x7e`, `0x88`, `0x89`).
//!
//! Consumes the typed [`ServerPacket`]s decoded by `jx2-protocol` and
//! mutates [`WorldState`]/`KSubWorld`.
//!
//! Deliberate deviations from the original client are marked with `Deviation:`.

use std::collections::HashMap;

use jx2_nav::ReconcileEvent;
use jx2_protocol::dispatcher::ServerPacket;
use jx2_protocol::npc::{
    initial_doing_from_state_byte, C2sNpcRequest, DecodedAttackCommand, NpcCommandKind,
    NpcMinFlags, NpcNormalEquipRaw, S2cCustomCampPairSync, S2cNpcCommandSync, S2cNpcCustomCampSync,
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

/// Merges the signed high 16-bit word of a `S2C 0x34` tag pair into an `i32` bound.
fn merge_hi16(field: &mut Option<i32>, value: u16) {
    let cur = field.unwrap_or(0);
    *field = Some((i32::from(value as i16) << 16) | (cur & 0xffff));
}

/// Merges the unsigned low 16-bit word of a `S2C 0x34` tag pair into an `i32` bound.
fn merge_lo16(field: &mut Option<i32>, value: u16) {
    let cur = field.unwrap_or(0);
    *field = Some((cur & !0xffff) | i32::from(value));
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
            ServerPacket::PlayerPkSync(p) => world.apply_player_pk_sync(p.sub_cmd, &p.payload),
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

    /// Applies a valid feedback frame to the resolved entity's overhead queue. Legacy anchor: 0x004f7cb0.
    fn on_combat_feedback(
        &mut self,
        world: &mut WorldState,
        p: &S2cCombatFeedback,
        current_tick: u64,
    ) {
        if p.amount <= 0 {
            return;
        }
        let Some(key) = world.get_by_dw_id(p.target_dw_id) else {
            return;
        };
        let Some(entity) = world.get_mut(key) else {
            return;
        };
        entity
            .overhead_feedback
            .push(p.amount, p.effective_kind(), current_tick);
        if p.opcode == S2cCombatFeedback::HIT_OPCODE {
            entity.entity_flags |= 0x10;
        }
    }

    /// Applies server missile messages to the live projectile store. Legacy anchor: 0x004e5b60.
    fn on_missile_sync(&mut self, world: &mut WorldState, p: &S2cMissileSync, current_tick: u64) {
        let region = mps_to_map(WorldMpsCoord::new_2d(p.mps_x, p.mps_y)).region;
        if world.local_player.is_none() {
            tracing::debug!(
                missile_id = p.missile_id,
                skill_id = p.skill_id,
                skill_level = p.skill_level,
                launcher_dw_id = p.launcher_dw_id,
                phase = ?p.phase,
                ?region,
                "dropping S2C 0x2b missile sync: local player not spawned"
            );
            return;
        }
        if !world.skills.is_valid_skill_level(p.skill_id, p.skill_level) {
            tracing::debug!(
                missile_id = p.missile_id,
                skill_id = p.skill_id,
                skill_level = p.skill_level,
                launcher_dw_id = p.launcher_dw_id,
                phase = ?p.phase,
                ?region,
                "dropping S2C 0x2b missile sync: invalid skill/level"
            );
            return;
        }
        if !world.subworld.is_region_loaded(region) {
            tracing::debug!(
                missile_id = p.missile_id,
                skill_id = p.skill_id,
                skill_level = p.skill_level,
                launcher_dw_id = p.launcher_dw_id,
                phase = ?p.phase,
                ?region,
                "dropping S2C 0x2b missile sync: region not loaded"
            );
            return;
        }
        let launcher = world
            .get_by_dw_id(p.launcher_dw_id)
            .and_then(|key| world.get(key));
        let launcher_exists = launcher.is_some();
        let dir = if let Some(launcher) = launcher {
            let launcher_mps = launcher.mps_pos();
            let dx = p.mps_x - launcher_mps.x;
            let dy = p.mps_y - launcher_mps.y;
            if dx != 0 || dy != 0 {
                dir64_from_delta(dx, dy)
            } else {
                launcher.dir
            }
        } else {
            0
        };
        let overrides = world.resolve_skill_missile_overrides(p.skill_id, p.skill_level);
        let prev_phase = (p.missile_id != 0)
            .then(|| world.missiles.get_by_net_id(p.missile_id))
            .flatten()
            .map(|(_, m)| m.phase);
        let synced = world.missiles.apply_s2c_sync(
            p,
            &world.missile_table,
            &world.skills,
            launcher_exists,
            dir,
            &overrides,
            current_tick,
        );
        if synced.is_none() {
            tracing::debug!(
                missile_id = p.missile_id,
                skill_id = p.skill_id,
                skill_level = p.skill_level,
                launcher_dw_id = p.launcher_dw_id,
                phase = ?p.phase,
                ?region,
                "dropping S2C 0x2b missile sync: apply_s2c_sync rejected"
            );
        }
        if synced.is_some()
            && p.phase == jx2_protocol::MissileSyncPhase::Collision
            && prev_phase != Some(jx2_combat::MissilePhase::Collision)
        {
            world.spawn_target_sfx(p.skill_id, None, (p.mps_x, p.mps_y), current_tick);
        }
        world.consume_missile_phase_sfx_events(current_tick);
        world.consume_chained_skill_events();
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

    /// `0x22` `S2C_SyncWorld`: removes non-local entities, detaches the preserved local player,
    /// switches map, and stores weather.
    fn on_sync_world(&mut self, world: &mut WorldState, p: &S2cSyncWorld) {
        world.sync_world(p.subworld_id, p.region_id, p.weather);
        self.pending_obj_state_requests.clear();
        self.reconcile_events.clear();
        self.reconcile_events.push(ReconcileEvent::clear_all());
    }

    /// S2C 0x88: VA 0x004ed4a0 forwards ordered keys and signed value to VA 0x005b5290.
    fn on_custom_camp_pair_sync(&mut self, world: &mut WorldState, p: &S2cCustomCampPairSync) {
        world.update_custom_camp_entry(p.key1, p.key2, p.value);
    }

    /// S2C 0x89: VA 0x004ed547 stores packet +0x5 in resolved NPC +0xb0.
    fn on_npc_custom_camp_sync(&mut self, world: &mut WorldState, p: &S2cNpcCustomCampSync) {
        let _ = world.set_custom_camp_by_dw_id(p.id, p.custom_camp);
    }

    fn on_player_attr_sync(&mut self, world: &mut WorldState, p: &S2cPlayerAttrSync) {
        let Some(local_key) = world.local_player else {
            return;
        };
        if let Some((id, lvl)) = p.learned_skill_delta() {
            world.local_skills.apply_learned_level(id, lvl);
        }
        if let Some((is_add, genre, detail)) = p.title_delta() {
            if let Some(entity) = world.get_mut(local_key) {
                if is_add {
                    if !entity.owned_titles.contains(&(genre, detail)) {
                        entity.owned_titles.push((genre, detail));
                    }
                } else {
                    entity.owned_titles.retain(|&t| t != (genre, detail));
                }
            }
        }
        if let Some(momentum) = p.momentum_value() {
            world.set_local_momentum(momentum);
        }
    }

    fn on_player_attr2_sync(&mut self, world: &mut WorldState, p: &S2cPlayerAttr2Sync) {
        let Some((npc_dw_id, genre, detail)) = p.active_title_sync() else {
            return;
        };
        let Some(key) = world.get_by_dw_id(npc_dw_id) else {
            return;
        };
        let Some(entity) = world.get_mut(key) else {
            return;
        };
        if entity.kind != NpcKind::Player {
            return;
        }
        if (genre, detail) == (0xff, 0xffff) {
            entity.custom_text_title_enabled = true;
            entity.active_title = Some((0xff, 0xffff));
        } else if (genre, detail) == (0, 0) {
            entity.custom_text_title_enabled = false;
            entity.active_title = None;
        } else {
            entity.custom_text_title_enabled = false;
            entity.active_title = Some((genre, detail));
        }
    }

    fn on_npc_nickname_sync(&mut self, world: &mut WorldState, p: &S2cNpcNicknameSync) {
        let Some(key) = world.get_by_dw_id(p.npc_dw_id) else {
            return;
        };
        let Some(entity) = world.get_mut(key) else {
            return;
        };
        if entity.kind == NpcKind::Player {
            entity.stall_name.clone_from(&p.nickname);
        }
    }

    fn on_player_reborn_sync(&mut self, world: &mut WorldState, p: &S2cPlayerRebornSync) {
        // `z_unpacked.exe 0x004ed440` copies only bytes `[1..=2]` (`reborn_hi`, `cultural_hi`);
        // `p.tail` (`[u8; 62]`) is never read by the original client.
        world.set_local_reborn_hi(p.reborn_hi, p.cultural_hi);
    }

    fn on_player_charm_sync(&mut self, world: &mut WorldState, p: &S2cPlayerCharmSync) {
        let state = crate::world::CharmState {
            categories: p.categories(),
            total: p.total(),
            rank: p.rank(),
        };
        world.set_local_charm_state(state);
        let Some(local_key) = world.local_player else {
            return;
        };
        if let Some(entity) = world.get_mut(local_key) {
            entity.charm = state.total as i32;
        }
    }

    /// `0x41` `S2C_PlayerFactionSync` (`0x004eb3c0 -> 0x004abf00`).
    fn on_player_faction_sync(&mut self, world: &mut WorldState, p: &S2cPlayerFactionSync) {
        world.set_local_faction(p.faction);
    }

    /// `0x70` `S2C_AttributeSetSync` (`0x004eab70 -> 0x00514520`).
    fn on_attribute_set_sync(&mut self, world: &mut WorldState, p: &S2cAttributeSetSync) {
        let Some(key) = world.get_by_dw_id(p.npc_id) else {
            return;
        };
        world.set_entity_attr(key, p.attr_id, p.value);
        if let Some(entity) = world.get_mut(key) {
            match p.attr_id {
                0xa2 => {
                    entity.stat_sync.ankylose_speed_rate = 100i32.saturating_add(p.value).max(1);
                }
                0xa8 => {
                    entity.immobilize_root = (p.value & 2) != 0 || (p.value >> 6) == 2;
                }
                0x177 => {
                    entity.allow_high_speed = p.value != 0;
                }
                _ => {}
            }
        }
    }

    /// `0x8d` `S2C_AntiAddictionSync` (`0x004ed6d0 -> 0x005a6d50`).
    fn on_anti_addiction_sync(&mut self, world: &mut WorldState, p: &S2cAntiAddictionSync) {
        let Some(local_key) = world.local_player else {
            return;
        };
        if let Some(entity) = world.get_mut(local_key) {
            entity.player_normal_sync_mirror.anti_addiction = AntiAddictionState {
                kind: p.kind as u8,
                value_lo: p.value_lo,
                value_hi: p.value_hi,
            };
        }
    }

    /// `0x92` `S2C_PlayerSaveBlobSync` (`0x004ed8e0 -> 0x0056fdc0`).
    fn on_player_save_blob_sync(&mut self, world: &mut WorldState, p: &S2cPlayerSaveBlobSync) {
        world.set_collection_slot(p.category, p.active_slice().to_vec());
    }

    /// `0x39` `S2C_TeamSync` (VA `0x004eae30`, jump table `0x004eb098`): applies verified
    /// local slot-1 team roster transitions.
    fn on_team_sync(&mut self, world: &mut WorldState, p: &S2cTeamSync) {
        world.apply_team_sync(p.sub_cmd, &p.payload);
    }

    /// `0x34` `S2C_NpcTagValueSync` (`VA 0x004eab50 -> 0x005087b0`): dispatches all verified
    /// tags in `0x00..=0x8a` (`0x50a644` jump table).
    fn on_npc_tag_value_sync(&mut self, world: &mut WorldState, p: &S2cNpcTagValueSync) {
        let Some(key) = world.get_by_dw_id(p.npc_id) else {
            return;
        };
        let is_local = world.local_player == Some(key);
        let Some(entity) = world.get_mut(key) else {
            return;
        };
        let mut life_changed = false;
        let mut clear_cd_mask: i16 = 0;
        let mut attr_writes: Vec<(u32, i32)> = Vec::new();
        let mut state_effect_ops: Vec<(u16, i32)> = Vec::new();
        for &(tag, value) in &p.pairs {
            match tag {
                0x10 if is_local => {
                    merge_hi16(&mut entity.vital_sync.max_life, value);
                    life_changed = true;
                }
                0x11 if is_local => {
                    merge_lo16(&mut entity.vital_sync.max_life, value);
                    life_changed = true;
                }
                0x12 if is_local => {
                    merge_hi16(&mut entity.vital_sync.life, value);
                    life_changed = true;
                }
                0x13 if is_local => {
                    merge_lo16(&mut entity.vital_sync.life, value);
                    life_changed = true;
                }
                0x14 if is_local => merge_hi16(&mut entity.vital_sync.max_mana, value),
                0x15 if is_local => merge_lo16(&mut entity.vital_sync.max_mana, value),
                0x16 if is_local => merge_hi16(&mut entity.vital_sync.mana, value),
                0x17 if is_local => merge_lo16(&mut entity.vital_sync.mana, value),
                0x18 if is_local => {
                    entity.vital_sync.max_stamina = Some(value as i16);
                }
                0x19 if is_local => {
                    entity.vital_sync.stamina = Some(value as i16);
                }
                0x1a if is_local => {
                    entity.stat_sync.unspent_stat_points = Some(i32::from(value as i16));
                }
                0x1c if is_local => {
                    entity.reputation =
                        ((entity.reputation as u32 & 0xffff_0000) | u32::from(value)) as i32;
                }
                0x1d if is_local => {
                    entity.reputation = ((u32::from(value) << 16)
                        | (entity.reputation as u32 & 0x0000_ffff))
                        as i32;
                }
                0x24 => merge_hi16(&mut entity.effective_damage.outer_max, value),
                0x25 => merge_lo16(&mut entity.effective_damage.outer_max, value),
                0x26 => merge_hi16(&mut entity.effective_damage.outer_min, value),
                0x27 => merge_lo16(&mut entity.effective_damage.outer_min, value),
                0x28 => merge_hi16(&mut entity.effective_damage.inner_max, value),
                0x29 => merge_lo16(&mut entity.effective_damage.inner_max, value),
                0x2a => merge_hi16(&mut entity.effective_damage.inner_min, value),
                0x2b => merge_lo16(&mut entity.effective_damage.inner_min, value),
                0x2f..=0x33 => {
                    entity.stat_sync.confirmed_base[usize::from(tag - 0x2f)] =
                        i32::from(value as i16);
                }
                0x34..=0x38 => {
                    entity.stat_sync.effective[usize::from(tag - 0x34)] = i32::from(value as i16);
                }
                0x48 => {
                    entity.stat_sync.allowed_weapon_mask = u32::from(value);
                }
                0x4f => {
                    entity.stat_sync.equip_level_reduction = value as i16;
                }
                0x50 => entity.relation_byte_210 = Some(((value as i16) >> 8) as i8),
                0x51 => {
                    entity.kind = NpcKind::from_raw(i32::from(value as i16));
                    if matches!(
                        entity.kind,
                        NpcKind::Player | NpcKind::Monster | NpcKind::MonsterLow
                    ) {
                        entity.quest_marker = None;
                    }
                }
                0x52 => {
                    entity.relation_mode_211 = Some((value & 0x0f) as i8);
                    entity.relation_submode_212 = Some(((value >> 4) & 0x0f) as i8);
                }
                0x0a if is_local => {
                    let hi32 = i32::from(value as i16) as u32;
                    let exp = &mut entity.player_normal_sync_mirror.experience;
                    *exp = (u64::from(hi32) << 32) | (*exp & 0x0000_0000_ffff_ffff);
                }
                0x0e if is_local => {
                    let exp = &mut entity.player_normal_sync_mirror.experience;
                    *exp = (*exp & 0xffff_ffff_0000_ffff) | (u64::from(value) << 16);
                }
                0x0f if is_local => {
                    let exp = &mut entity.player_normal_sync_mirror.experience;
                    *exp = (*exp & 0xffff_ffff_ffff_0000) | u64::from(value);
                }
                0x1e => apply_player_state_flags(entity, value),
                0x1f => entity.stat_sync.combat_attrs.attack_speed = i32::from(value as i16),
                0x2c => {
                    let (walk, run) = ((value & 0xff) as u8, (value >> 8) as u8);
                    entity.stat_sync.combat_attrs.walk_speed_attr = Some(walk);
                    entity.stat_sync.combat_attrs.run_speed_attr = Some(run);
                    entity.walk_speed = u16::from(walk);
                    entity.run_speed = u16::from(run);
                }
                0x3b => entity.stat_sync.combat_attrs.fixed_damage = i32::from(value as i16),
                0x3c => entity.stat_sync.combat_attrs.fatal_strike = i32::from((value as i16) >> 8),
                0x3d => {
                    entity.stat_sync.combat_attrs.outer_def_pct = i32::from((value as i16) >> 8);
                    entity.stat_sync.combat_attrs.inner_def_pct = i32::from(value & 0xff);
                }
                0x3e => entity.stat_sync.combat_attrs.outer_def_flat = i32::from(value as i16),
                0x3f => entity.stat_sync.combat_attrs.inner_def_flat = i32::from(value as i16),
                0x42 => entity.stat_sync.combat_attrs.cast_speed = i32::from(value as i16),
                0x63 if is_local => clear_cd_mask |= value as i16,
                0x72..=0x7b => {
                    let idx = usize::from((tag - 0x72) / 2);
                    if tag % 2 == 0 {
                        entity.stat_sync.combat_attrs.element_attack[idx] = i32::from(value as i16);
                    } else {
                        entity.stat_sync.combat_attrs.element_defend[idx] = i32::from(value as i16);
                    }
                }
                0x82 => entity.stat_sync.combat_attrs.crit_rate = i32::from(value as i16),
                0x83 => entity.stat_sync.combat_attrs.crit_dmg_bonus = i32::from(value as i16),
                0x84 => entity.stat_sync.combat_attrs.crit_def = i32::from(value as i16),
                0x85 => entity.stat_sync.combat_attrs.crit_dmg_red = i32::from(value as i16),
                0x86 => entity.stat_sync.combat_attrs.dodge_bonus = i32::from(value as i16),
                0x87 => entity.stat_sync.combat_attrs.accuracy_bonus = i32::from(value as i16),
                0x89 => entity.stat_sync.combat_attrs.armor_pierce = i32::from(value as i16),
                0x8a => entity.stat_sync.combat_attrs.dmg_negation = i32::from(value as i16),
                0x00 => entity.equipment.ids.body = value as i16,
                0x01 => entity.equipment.ids.head = value as i16,
                0x02 => entity.equipment.ids.leg = value as i16,
                0x03 => {
                    entity.equipment.ids.horse = (value as i16).max(0);
                    entity.set_riding(entity.equipment.ids.horse > 0);
                }
                0x04 => {
                    let raw = value as i16;
                    let weapon = raw & 0x1ff;
                    let ids = &mut entity.equipment.ids;
                    (ids.weapon, ids.weapon_hand_mode) = if weapon == 0x1ff || weapon <= 0 {
                        (0, 0)
                    } else {
                        (weapon, ((raw as u16 & 0xc000) >> 14) as u8)
                    };
                }
                0x05 => entity.equipment.ids.coat_head = value as i16,
                0x06 => entity.equipment.ids.coat_body = value as i16,
                0x07 => entity.equipment.ids.coat_leg = value as i16,
                0x08 | 0x09 => {
                    let ids = &mut entity.equipment.ids;
                    let body = if value == 0 { 0 } else { (value as i16).max(0) };
                    ids.coat_body = body;
                    ids.coat_leg = if value == 0 { 0 } else { -1 };
                    if tag == 0x08 {
                        ids.coat_head = if value == 0 { 0 } else { -1 };
                    }
                }
                // `0x00508b1b -> 0x004a9a60`: packed cloak/extra slot (`slot = (val>>12)&0xf`, clamped <2).
                0x0b => {
                    let slot = usize::from((value >> 12) & 0xf);
                    let clamped_slot = if slot >= 2 { 0 } else { slot };
                    entity.equipment.extra_slots[clamped_slot] = value & 0x0fff;
                }
                // `0x00508b64 -> 0x004a9a60(1, slot, val)` (`[npc+0x2e4 + slot*2]`, slots 2..=3).
                // See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §5 & Addendum (2026-12-17).
                0x0c => {
                    let slot = usize::from((value >> 12) & 0xf);
                    let clamped_slot = if slot >= 2 { 0 } else { slot };
                    entity.equipment.extra_slots[2 + clamped_slot] = value & 0x0fff;
                }
                // `0x00508bae -> 0x004a9a60(2, slot, val)` (`[npc+0x2e8 + slot*2]`, slots 4..=5).
                0x0d => {
                    let slot = usize::from((value >> 12) & 0xf);
                    let clamped_slot = if slot >= 2 { 0 } else { slot };
                    entity.equipment.extra_slots[4 + clamped_slot] = value & 0x0fff;
                }
                0x21 => {
                    entity.current_camp = (value & 0xff) as u8;
                    entity.camp = ((value >> 8) & 0xff) as u8;
                    entity.current_camp = current_camp_from_camp(entity.camp);
                }
                0x22 => {
                    let signed = i32::from(value as i16);
                    entity.immobilize_root = (signed & 2) != 0 || (signed >> 6) == 2;
                    attr_writes.push((0xa8, signed));
                }
                0x23 => {
                    entity.attr_c1 = value;
                    attr_writes.push((0xc1, i32::from(value as i16)));
                }
                0x65 => {
                    entity.allow_high_speed = value != 0;
                    attr_writes.push((0x177, i32::from(value as i16)));
                }
                0x68 => {
                    set_flag(&mut entity.entity_flags, 0x4000_0000, (value & 1) != 0);
                }
                0x6c | 0x6d | 0x7c | 0x7d => {
                    state_effect_ops.push((tag, i32::from(value as i16)));
                }
                0x6e => entity.equipment.packed_23 = value,
                0x6f => entity.equipment.param_25 = value as i16,
                0x71 => entity.hidden_by_state_flag = (value as i16) > 0,
                // See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §5.
                0x1b => {
                    attr_writes.push((0x04, i32::from((value as i16) >> 8)));
                    attr_writes.push((0x03, i32::from(value & 0xff)));
                }
                0x2d => attr_writes.push((0x50, i32::from(value as i16))),
                0x2e => attr_writes.push((0xc3, i32::from(value as i16))),
                0x20 => attr_writes.push((0x67, i32::from(value as i16))),
                0x39 => attr_writes.push((0x2a, i32::from(value as i16))),
                0x3a => attr_writes.push((0x30, i32::from(value as i16))),
                0x40 => attr_writes.push((0x17, i32::from(value as i16))),
                0x43 => {
                    let signed = i32::from(value as i16);
                    entity.stat_sync.ankylose_speed_rate = 100i32.saturating_add(signed).max(1);
                    attr_writes.push((0xa2, signed));
                }
                0x44 => attr_writes.push((0x3c, i32::from(value as i16))),
                0x45 => {
                    attr_writes.push((0xe3, i32::from(value & 0xff)));
                    attr_writes.push((0xe5, i32::from((value >> 8) & 0xff)));
                }
                0x49 => attr_writes.push((0x7c, i32::from(value as i16))),
                0x4a => attr_writes.push((0x35, i32::from(value as i16))),
                0x4b => attr_writes.push((0x34, i32::from(value as i16))),
                0x4c => attr_writes.push((0x36, i32::from(value as i16))),
                0x4d => attr_writes.push((0xb4, i32::from(value as i16))),
                0x4e => attr_writes.push((0xb3, i32::from(value as i16))),
                0x53 => attr_writes.push((0x96, i32::from(value as i16))),
                0x54 => attr_writes.push((0x105, i32::from(value as i16))),
                0x55 => attr_writes.push((0x106, i32::from(value as i16))),
                0x56 => attr_writes.push((0x10f, i32::from(value as i16))),
                0x57 => attr_writes.push((0xbe, i32::from(value as i16))),
                0x58 => attr_writes.push((0x97, i32::from(value as i16))),
                0x5d => attr_writes.push((0x142, i32::from(value as i16))),
                0x5e => attr_writes.push((0x144, i32::from(value as i16))),
                0x62 => attr_writes.push((0x16f, i32::from(value as i16))),
                0x64 => attr_writes.push((0x17c, i32::from(value as i16))),
                0x66 | 0x67 => {
                    let unpacked = ((i32::from(value) & 0xf000) << 4) + (i32::from(value) & 0x0fff);
                    let attr_id = if tag == 0x66 { 0x17d } else { 0x17e };
                    attr_writes.push((attr_id, unpacked));
                }
                0x6a => attr_writes.push((0x93, i32::from(value as i16))),
                0x6b => attr_writes.push((0x98, i32::from(value as i16))),
                0x70 => attr_writes.push((0x18a, i32::from(value as i16))),
                0x88 => attr_writes.push((0x10e, i32::from(value as i16))),
                // See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §5.
                0x41 => entity.npc_35e0_params = (0, value & 0x07ff, value >> 11),
                0x46 if is_local => {
                    entity.player_data_1519c =
                        (u32::from(value) << 16) | (entity.player_data_1519c & 0x0000_ffff);
                }
                0x47 if is_local => {
                    entity.player_data_1519c =
                        (entity.player_data_1519c & 0xffff_0000) | u32::from(value);
                }
                // `KPlayer+0x65e4` Account Gold Coin (`0x00509c72` lo16 / `0x00509cd2` hi16).
                // See `docs/evidence/ibshop-end-to-end-parity.md` §2.3.
                0x59 if is_local => {
                    entity.ib_gold_coin = (entity.ib_gold_coin & 0xffff_0000) | u32::from(value);
                }
                0x5a if is_local => {
                    entity.ib_gold_coin =
                        (entity.ib_gold_coin & 0x0000_ffff) | (u32::from(value) << 16);
                }
                // `CollectionCoin` (`0x00509d35` lo16 / `0x00509daf` hi16).
                0x5b if is_local => {
                    entity.collection_coin =
                        (entity.collection_coin & 0xffff_0000) | u32::from(value);
                }
                0x5c if is_local => {
                    entity.collection_coin =
                        (entity.collection_coin & 0x0000_ffff) | (u32::from(value) << 16);
                }
                0x5f if is_local => {
                    entity.player_data_6668 =
                        (u32::from(value) << 16) | (entity.player_data_6668 & 0x0000_ffff);
                }
                0x60 if is_local => {
                    entity.player_data_6668 =
                        (entity.player_data_6668 & 0xffff_0000) | u32::from(value);
                }
                0x61 if is_local => entity.player_data_6674 = u32::from(value),
                0x69 if is_local => entity.player_field_200 = i32::from(value as i16),
                0x80 => entity.npc_flag_3a1c = value > 0,
                0x81 => entity.npc_field_3a20 = i32::from(value as i16),
                0x7e | 0x7f => {}
                _ => {}
            }
        }
        if life_changed {
            if let (Some(life), Some(max_life)) =
                (entity.vital_sync.life, entity.vital_sync.max_life)
            {
                if max_life > 0 {
                    entity.life_percent = ((u64::from(life.max(0) as u32) * 100)
                        / u64::from(max_life as u32))
                    .min(100) as u8;
                }
            }
        }
        for (attr_id, attr_val) in attr_writes {
            world.set_entity_attr(key, attr_id, attr_val);
        }
        for (tag, effect_id) in state_effect_ops {
            match tag {
                0x6c => world.set_entity_state_effect_ac0(key, effect_id),
                0x6d => world.clear_entity_state_effect_ac0(key, effect_id),
                0x7c => world.set_entity_state_effect_ae0(key, effect_id),
                0x7d => world.clear_entity_state_effect_ae0(key, effect_id),
                _ => {}
            }
        }
        if clear_cd_mask != 0 {
            let ids: Vec<u16> = world
                .cooldowns
                .tracked_skill_ids()
                .filter(|&skill_id| {
                    world.skills.get(skill_id).is_some_and(|def| {
                        let style = def.style1;
                        ((clear_cd_mask & 0x01) != 0 && (0..=7).contains(&style))
                            || ((clear_cd_mask & 0x02) != 0 && (8..=13).contains(&style))
                            || ((clear_cd_mask & 0x04) != 0 && matches!(style, 16 | 17 | 19))
                            || ((clear_cd_mask & 0x08) != 0 && style == 18)
                    })
                })
                .collect();
            world.cooldowns.clear_skill_ids(ids);
        }
    }

    /// `0x65` `S2C_NpcTongSync` (`VA 0x004eb930`): updates `KNpc+0x264` (`tong_name_id`),
    /// `tong_figure`, `tong_flag`, `tong_name`, and `tong_title` for an existing entity without spawning.
    fn on_npc_tong_sync(&mut self, world: &mut WorldState, p: &S2cNpcTongSync) {
        let Some(key) = world.get_by_dw_id(p.npc_id) else {
            return;
        };
        let Some(entity) = world.get_mut(key) else {
            return;
        };
        entity.tong_name_id = Some(p.tong_name_id);
        entity.tong_figure = p.tong_figure;
        entity.tong_flag = p.tong_flag;
        entity.tong_name.clone_from(&p.tong_name);
        entity.tong_title.clone_from(&p.tong_title);
    }

    /// `0x23` `S2C_PlayerNormalSync`: creates or binds local player and applies login position,
    /// appearance, and attributes.
    ///
    /// Copies sex, figure, level, stall name, and secondary name. Title is preserved from `0x24`.
    fn note_anomalous_sex(&mut self, player_id: u32, sex: u8) {
        if sex != 0 && RoleSex::from_wire(sex).is_none() {
            self.stats.anomalous_sex += 1;
            tracing::debug!(player_id, sex, "0x23 anomalous sex byte");
        }
    }

    fn on_player_normal_sync(&mut self, world: &mut WorldState, p: &S2cPlayerNormalSync) {
        self.note_anomalous_sex(p.player_id, p.sex);
        if let Some(key) = world.local_player {
            match world.get_mut(key) {
                Some(entity) if entity.dw_id == p.player_id => {
                    apply_player_fields(entity, p);
                    world.bind_local_player_counterpart(key, p.player_id);
                    world.set_local_pk_value(p.player_id, p.aux_0c as i8);
                    apply_player_normal_world_attrs(world, key, p);
                    self.stats.updated += 1;
                    self.apply_login_position(world, key, p);
                    return;
                }
                Some(_) => {
                    world.unbind_local_player_counterpart(true);
                    let _ = world.remove_entity(key);
                }
                None => {
                    world.unbind_local_player_counterpart(false);
                }
            }
        }

        if let Some(key) = world.get_by_dw_id(p.player_id) {
            // A remote player entity may already exist from `0x24`; bind it and refresh the
            // singleton `Player` fields instead of spawning a duplicate.
            if world.bind_local_player_counterpart(key, p.player_id) {
                world.set_local_pk_value(p.player_id, p.aux_0c as i8);
                if let Some(entity) = world.get_mut(key) {
                    apply_player_fields(entity, p);
                }
                apply_player_normal_world_attrs(world, key, p);
                self.stats.updated += 1;
                self.apply_login_position(world, key, p);
            }
            return;
        }

        let mut entity = WorldEntity {
            key: EntityKey::default(),
            dw_id: p.player_id,
            template_id: 0,
            level: u16::from(p.level),
            sex: p.sex,
            figure: p.figure,
            kind: NpcKind::Player,
            // `0x23` does not transmit five-element series: keep Unknown on spawn; only 0x24 sets it.
            series: FiveElementSeries::Unknown,
            camp: p.camp,
            route: p.camp,
            current_camp: current_camp_from_camp(p.camp),
            // Name update: copy unconditionally on spawn, guarded on update for robustness.
            name: p.name.clone(),
            // `0x23` carries no title: title is owned solely by 0x24.
            title: String::new(),
            tong_name: p.tong_name.clone(),
            tong_title: p.tong_title.clone(),
            tong_figure: p.tong_field,
            tong_flag: p.tong_flag,
            // Stall name and secondary name are copied unconditionally.
            stall_name: p.stall_name.clone(),
            secondary_name: p.secondary_name.clone(),
            stall_state: 0,
            custom_text_title_enabled: false,
            npc_res_type: String::new(),
            walk_speed: world.templates.player_walk_speed,
            run_speed: world.templates.player_run_speed,
            jump_speed: 20,
            life_percent: player_life_percent(p),
            equipment: EntityEquipment::default(),
            dir: 0,
            knockback_speed: 0,
            map_z: 0,
            stature_offset: 0,
            doing: NpcDoing::Stand,
            cur_frame: 0,
            total_frames: 0,
            // Prepared by WorldSimulation::feed_network_frame via WorldRenderBridge::prepare_entity_durations.
            action_durations: Default::default(),
            duration_fallbacks: 0,
            target_mps: None,
            spatial: Default::default(),
            region_slot: None,
            last_active_tick: None,
            entity_flags: 0,
            // State flags render bit starts clear.
            hidden_by_state_flag: false,
            attr_c1: 0,
            attr_c2: 0,
            misc_flags_f0: 0,
            duration_ticks: 0,
            min_flags: NpcMinFlags::default(),
            subworld_index: 0,
            mode_val: 0,
            doing_hint: 0,
            hint_value: 0,
            aux_33dc: 0,
            initial_command_id: 0,
            initial_command_params: [0; 5],
            last_skill_id: 0,
            last_skill_level: 0,
            last_attack_target: None,
            // Fresh-spawn tail mirror and state flags mapping.
            player_normal_sync_mirror: player_normal_sync_mirror_from(p),
            master: LinkedEntityRef::default(),
            linked: LinkedEntityRef::default(),
            custom_camp: Some(0),
            relation_byte_210: Some(p.aux_0c as i8),
            relation_mode_211: None,
            relation_submode_212: None,
            tong_name_id: Some(p.tong_name_id),
            local_path_finder: Default::default(),
            run_mode: false,
            immobilize_root: false,
            allow_high_speed: false,
            active_cast: None,
            leap: None,
            rush: None,
            cast_seq_counter: 0,
            overhead_feedback: Default::default(),
            effective_damage: EffectiveDamageSync::default(),
            stat_sync: CharacterStatSync {
                unspent_stat_points: Some(0),
                confirmed_base: initial_stats_from_player_sync(p),
                effective: initial_stats_from_player_sync(p),
                ..Default::default()
            },
            vital_sync: vital_sync_from_player_sync(p),
            quest_marker: None,
            chat_bubble: None,
            reputation: 0,
            charm: 0,
            reborn_hi: 0,
            cultural_hi: 0,
            owned_titles: Vec::new(),
            active_title: None,
            burst_speed_rate: 100,
            ib_gold_coin: 0,
            collection_coin: 0,
            npc_35e0_params: (0, 0, 0),
            player_data_1519c: 0,
            player_data_6668: 0,
            player_data_6674: 0,
            player_field_200: 0,
            npc_flag_3a1c: false,
            npc_field_3a20: 0,
        };
        // Apply state flags word (bit 0x1 overrides sex byte).
        apply_player_state_flags(&mut entity, p.state_flags);

        match world.spawn_entity(entity) {
            Ok(key) => {
                world.bind_local_player_counterpart(key, p.player_id);
                world.set_local_pk_value(p.player_id, p.aux_0c as i8);
                apply_player_normal_world_attrs(world, key, p);
                self.stats.spawned += 1;
                self.apply_login_position(world, key, p);
            }
            Err(error) => {
                tracing::warn!(player_id = p.player_id, %error, "0x23 local player spawn failed");
            }
        }
    }

    /// Applies the login position (MPS pixel coordinates) to the local player.
    ///
    /// Negative coordinates are ignored.
    /// `TODO(FEAT-11-05-14)`: decide teleport-vs-walk fidelity and model side effects.
    fn apply_login_position(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        p: &S2cPlayerNormalSync,
    ) {
        // `TODO(FEAT-11-05-14)`: teleport-vs-walk fidelity and motion side effects.
        if p.map_x < 0 || p.map_y < 0 {
            return;
        }
        let mps = WorldMpsCoord::new_2d(p.map_x, p.map_y);
        if let Err(error) = world.set_entity_mps_pos(key, mps) {
            tracing::warn!(player_id = p.player_id, %error, "0x23 login position update failed");
        }
    }

    /// `0x58` `S2C_NpcPlayerSync`: binds a remote `KPlayer` counterpart (slot `>= 2`),
    /// spawning a provisional `NpcKind::Player` entity when absent (`0x004ec8c0..0x004ecb55`).
    fn on_npc_player_sync(&mut self, world: &mut WorldState, p: &S2cNpcPlayerSync) {
        let mps = WorldMpsCoord::new_2d(p.mps_x, p.mps_y);
        let key = if let Some(key) = world.get_by_dw_id(p.dw_id) {
            self.stats.updated += 1;
            key
        } else {
            let Some(key) = self.spawn_provisional(world, p.dw_id, 0, mps, NpcKind::Player) else {
                return;
            };
            self.stats.spawned += 1;
            key
        };

        if world.bind_remote_player_counterpart(key, p.dw_id).is_none() {
            return;
        }
        if let Some(entity) = world.get_mut(key) {
            entity.entity_flags |= 0x200 | 0x2;
            if p.has_extra != 0 && !p.name.is_empty() {
                entity.name = p.name.clone();
            }
        }
        if p.has_extra != 0 && p.extra_id != 0 {
            tracing::debug!(
                dw_id = p.dw_id,
                extra_id = p.extra_id,
                resolved = world.get_by_dw_id(p.extra_id).is_some(),
                "0x58 extra_id observed"
            );
        }
    }

    /// `0x24` `S2C_NpcNormalSync`: resolves template and applies full spawn header
    /// (position, appearance, state, guild/stall strings).
    fn on_npc_normal_sync(&mut self, world: &mut WorldState, p: &S2cNpcNormalSync) {
        let mps = WorldMpsCoord::new_2d(p.position.mps_x as i32, p.position.mps_y as i32);

        let key = if let Some(key) = world.get_by_dw_id(p.id) {
            // Updating an existing entity by dw_id is a deliberate Rust robustness choice.
            if let Err(error) = world.set_entity_mps_pos(key, mps) {
                tracing::warn!(id = p.id, %error, "0x24 duplicate position update failed");
            }
            if Some(key) != world.local_player {
                world.mark_counterpart_verified_absent(key);
            }
            self.stats.updated += 1;
            key
        } else {
            match world.spawn_from_setting_idx(p.id, p.npc_setting_idx, Some((mps.x, mps.y))) {
                Ok(key) => {
                    world.mark_counterpart_verified_absent(key);
                    self.stats.spawned += 1;
                    key
                }
                Err(WorldError::TemplateNotFound(template_id)) => {
                    tracing::warn!(
                        id = p.id,
                        template_id,
                        "0x24 unknown npc template; spawning provisional entity"
                    );
                    match self.spawn_provisional(
                        world,
                        p.id,
                        p.npc_setting_idx,
                        mps,
                        NpcKind::Unknown,
                    ) {
                        Some(key) => {
                            world.mark_counterpart_verified_absent(key);
                            self.stats.spawned += 1;
                            key
                        }
                        None => return,
                    }
                }
                Err(error) => {
                    tracing::warn!(id = p.id, %error, "0x24 npc spawn failed");
                    return;
                }
            }
        };

        self.apply_npc_normal(world, key, p);
    }

    /// Applies the fields shared by the `0x24` spawn and duplicate-update paths.
    fn apply_npc_normal(&mut self, world: &mut WorldState, key: EntityKey, p: &S2cNpcNormalSync) {
        // Resolve master and linked entity keys before borrowing entity.
        let resolved_master_key = (p.master_id != 0)
            .then(|| world.get_by_dw_id(p.master_id))
            .flatten();
        let resolved_linked_key = (p.linked_npc_ids[0] != 0)
            .then(|| world.get_by_dw_id(p.linked_npc_ids[0]))
            .flatten();

        let is_local = world.local_player == Some(key);
        let Some((entity, templates)) = world.entity_and_templates_mut(key) else {
            return;
        };

        entity.kind = NpcKind::from_raw(i32::from(p.kind));
        entity.series = FiveElementSeries::from_raw(i32::from(p.series));
        entity.camp = p.camp;
        entity.route = p.camp;
        entity.current_camp = current_camp_from_camp(p.camp);
        // 0x24 writes raw NPC +0xb0 (VA 0x004e3740).
        entity.custom_camp = Some(p.aux_c7);
        // 0x24 extracts position and dir; life_percent stays untouched.
        entity.dir = p.position.dir & 0x3F;
        // Non-empty wire name updates entity name; empty preserves existing.
        if !p.name.is_empty() {
            entity.name = if p.kind == 5 {
                p.name.clone()
            } else {
                templates.resolve_display_name(&p.name).to_string()
            };
        }
        // Non-empty wire title updates entity title; empty preserves existing.
        // `0x23` carries no title slot, so this is the sole producer.
        if !p.title.is_empty() {
            entity.title.clone_from(&p.title);
        }
        entity.tong_name.clone_from(&p.tong_name);
        entity.tong_title.clone_from(&p.tong_title);
        entity.stall_name.clone_from(&p.stall_name);
        // Secondary name: 0x24 and 0x23 write the same secondary_name field.
        entity.secondary_name.clone_from(&p.secondary_name);
        // `0x004e35f5 -> 0x0050ab70` applies `p.state_flags` (bits `0x0008` and `0x1000` gated on Player).
        apply_player_state_flags(entity, p.state_flags);
        // Paperdoll block and mode/+0x25c/+0x260/+0x264 fields apply to Player (kind 5) only;
        // extra appearance slots apply to all kinds.
        if p.kind == 5 {
            entity.figure = p.series as u8; // S2C 0x24 +0x18 is the player body figure (evidence §4)
            entity.equipment = equipment_from_raw(&p.equipment);
            entity.set_riding(entity.equipment.ids.horse > 0 || (p.state_flags & 0x8) != 0);
            entity.relation_byte_210 = Some(p.aux_flags_57_5d[0] as i8);
            entity.relation_mode_211 = Some((p.aux_flags_57_5d[1] & 0x0f) as i8);
            entity.relation_submode_212 = Some((p.aux_flags_57_5d[1] >> 4) as i8);
            entity.tong_name_id = Some(p.tong_name_id);
            entity.tong_figure = p.tong_figure;
            entity.tong_flag = p.tong_flag;
            // `KNpc+0x1d8 == -1` custom text title mode when `(genre, detail) == (0xff, 0xffff)`.
            entity.custom_text_title_enabled = (p.tong_banner_raw & 0x00ff_ffff) == 0x00ff_ffff;
            let masked = p.tong_banner_raw & 0x00ff_ffff;
            entity.active_title = if masked == 0 {
                None
            } else if entity.custom_text_title_enabled {
                Some((0xff, 0xffff))
            } else {
                Some((((masked >> 16) & 0xff) as u8, (masked & 0xffff) as u16))
            };
        } else {
            entity.equipment.extra_slots = p.equipment.extra_slots;
            entity.tong_figure = 0;
            entity.tong_flag = 0;
        }
        if p.kind == 13 {
            set_flag(
                &mut entity.entity_flags,
                0x4000_0000,
                p.aux_flags_57_5d[0] & 1 != 0,
            );
            // Kind 13 stores master_id.
            entity.master = LinkedEntityRef {
                dw_id: p.master_id,
                key: resolved_master_key,
            };
        } else if p.kind == 7 {
            // Kind 7 stores master_id and linked_npc_ids[0].
            entity.master = LinkedEntityRef {
                dw_id: p.master_id,
                key: resolved_master_key,
            };
            entity.linked = LinkedEntityRef {
                dw_id: p.linked_npc_ids[0],
                key: resolved_linked_key,
            };
        }

        // State byte maps to initial SendCommand id (`0x004e3662..0x004e36f7`).
        let mut initial_attack_cmd: Option<DecodedAttackCommand> = None;
        entity.initial_command_id = 0;
        entity.initial_command_params = [
            p.command_params[0],
            p.command_params[1],
            p.command_params[2],
            0,
            0,
        ];
        if let Some(command_id) = initial_doing_from_state_byte(p.state_byte) {
            entity.initial_command_id = command_id as u8;
            if command_id == 5 && p.command_params[0] == -1 {
                // See docs/evidence/s2c-0x26-combat-reaction-rubberbanding.md (`0x49eced..0x49ed57`):
                // cmd 5 with X = -1 rewrites local to Attack and drops for remote entities.
                entity.target_mps = None;
                entity.cur_frame = 0;
                entity.active_cast = None;
                entity.leap = None;
                entity.rush = None;
                if is_local {
                    let param_z = p.command_params[2] as u32;
                    let skill_id = (param_z & 0x00ff_ffff) as u16;
                    let skill_level = ((param_z >> 24) & 0xff) as u8;
                    let decoded = DecodedAttackCommand {
                        cmd_kind: NpcCommandKind::Walk,
                        skill_id,
                        skill_level,
                        target: WireAttackTarget::EntityId(p.command_params[1] as u32),
                        param4: 0,
                        param5: 0,
                    };
                    entity.doing = NpcDoing::Attack;
                    entity.total_frames = entity
                        .resolve_command_duration(NpcDoing::Attack, None)
                        .frames
                        .max(1);
                    entity.last_skill_id = skill_id;
                    entity.last_skill_level = skill_level;
                    entity.last_attack_target = Some(decoded.target);
                    initial_attack_cmd = Some(decoded);
                } else {
                    entity.doing = NpcDoing::Stand;
                    entity.total_frames = 0;
                }
            } else if command_id == 3 {
                entity.initial_command_params = p.command_params;
                entity.doing = NpcDoing::Attack;
                entity.cur_frame = 0;
                entity.target_mps = None;
                entity.active_cast = None;
                entity.leap = None;
                entity.rush = None;
                entity.total_frames = resolve_npc_normal_initial_total_frames(
                    entity,
                    templates,
                    command_id,
                    NpcDoing::Attack,
                    p.command_params[1],
                );
                let x = p.command_params[0];
                let y = p.command_params[1];
                let z = p.command_params[2] as u32;
                let skill_id = (z & 0xffff) as u16;
                let skill_level = ((z >> 16) & 0xff) as u8;
                let target = if x == -1 {
                    WireAttackTarget::EntityId(y as u32)
                } else if x == -2 {
                    WireAttackTarget::CursorToken(y)
                } else {
                    WireAttackTarget::GroundMps { x, y }
                };
                let decoded = DecodedAttackCommand {
                    cmd_kind: NpcCommandKind::Attack,
                    skill_id,
                    skill_level,
                    target,
                    param4: p.command_params[3],
                    param5: p.command_params[4],
                };
                entity.last_skill_id = skill_id;
                entity.last_skill_level = skill_level;
                entity.last_attack_target = Some(target);
                initial_attack_cmd = Some(decoded);
            } else {
                match doing_from_command_id(command_id) {
                    Some(doing) => {
                        entity.doing = doing;
                        entity.target_mps = None;
                        entity.cur_frame = 0;
                        entity.active_cast = None;
                        entity.leap = None;
                        entity.rush = None;
                        // Command-specific frame budgets (`z_unpacked.exe` `0x004e3662..0x004e36f7`):
                        // Reachable `None`/`Stand` entries in `INITIAL_DOING_TABLE` (`0x01` idx 0,
                        // `0x02` idx 1, `0x0c` idx 12, `0x10` idx 18) use 0 directly without fallback
                        // tracking (`0x0d`, `0x12`, `0x18`, `0x1c` are unreachable from `0x24` and
                        // handled in `0x26`), commands 5/6/7 use template reaction budgets,
                        // commands 8 and 11 use fixed 0x36 frames (`0x004a2a60`, `0x004a4040`),
                        // command 9 (`Corpse`) uses 0 for non-players (`0x004a3f87`),
                        // and command 10 uses full-width `param_y` (`0x004a400b`). Other commands
                        // use metadata or fallback.
                        entity.total_frames = resolve_npc_normal_initial_total_frames(
                            entity,
                            templates,
                            command_id,
                            doing,
                            p.command_params[1],
                        );
                    }
                    None => {
                        self.stats.unhandled_subcommands += 1;
                        tracing::debug!(
                            id = p.id,
                            command_id,
                            "0x24 initial command id has no verified doing mapping"
                        );
                    }
                }
            }
        }

        if matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
            || matches!(
                entity.kind,
                NpcKind::Player | NpcKind::Monster | NpcKind::MonsterLow
            )
        {
            entity.quest_marker = None;
        }
        let is_dead_or_corpse = matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse);
        if is_dead_or_corpse {
            world.clear_entity_persist_effects(p.id);
        }
        if let Some(decoded) = initial_attack_cmd {
            apply_attack_cast_state(world, key, &decoded);
        }
        world.set_mount_aura(
            key,
            p.mount_aura_byte_c3,
            p.mount_aura_flag_c4 != 0,
            p.mount_aura_word_c5,
        );
        world.set_entity_attr(key, 0x99, i32::from(p.stats_3d_41[0]));
        world.set_entity_attr(key, 0x9a, i32::from(p.stats_3d_41[1]));
        let attr_2d = i16::from_le_bytes([p.stats_3d_41[2], p.stats_3d_41[3]]);
        world.set_entity_attr(key, 0x2d, i32::from(attr_2d));
        world.set_entity_attr(key, 0x9f, i32::from(p.stats_3d_41[4]));
        let aux_i8 = p.aux_flags_57_5d[2] as i8;
        let raw_u32 = u32::from_le_bytes([
            p.aux_flags_57_5d[3],
            p.aux_flags_57_5d[4],
            p.aux_flags_57_5d[5],
            p.aux_flags_57_5d[6],
        ]);
        let local_dw = world
            .local_player
            .and_then(|k| world.get(k))
            .map(|e| e.dw_id);
        let aux_u32 = if local_dw == Some(raw_u32) {
            0
        } else {
            raw_u32
        };
        world.set_npc_res_aux(key, aux_i8, aux_u32);

        // Owner-list back-patch for Player kind (only fills unresolved master keys).
        if p.kind == 5 {
            for &linked_dw_id in &p.linked_npc_ids {
                if linked_dw_id == 0 {
                    break;
                }
                if let Some(pet_key) = world.get_by_dw_id(linked_dw_id) {
                    if let Some(pet) = world.get_mut(pet_key) {
                        if pet.kind.to_raw() == 13
                            && pet.master.dw_id == p.id
                            && pet.master.key.is_none()
                        {
                            pet.master.key = Some(key);
                        }
                    }
                }
            }
        }
    }

    /// `0x25` `S2C_NpcPosMinSync`: position/interpolation, life, direction, flags, and camp
    /// for non-local entities.
    fn on_npc_pos_min_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cNpcPosMinSync,
        current_tick: u64,
    ) {
        let Some(key) = world.get_by_dw_id(p.id) else {
            self.queue_request(world, p.id, current_tick);
            return;
        };

        let is_local = world.local_player == Some(key);
        {
            let Some(entity) = world.get(key) else {
                return;
            };
            // Detached entity gate.
            if entity.subworld_index < 0 {
                return;
            }
        }

        // Bit 30 sets the forced snap gate before movement processing.
        if p.position.flag_bit30 {
            if let Some(entity) = world.get_mut(key) {
                entity.entity_flags |= 0x10;
            }
        }

        let Some(entity) = world.get(key) else {
            return;
        };
        let current_mps = entity.mps_pos();
        let doing = entity.doing;
        let region_gate = entity.region_slot.is_none();
        let flag_gate = entity.entity_flags & 0x10 != 0;
        let attr_gate = entity.attr_c1 & 0x8 != 0;

        let target = WorldMpsCoord::new_2d(p.position.mps_x as i32, p.position.mps_y as i32);

        // Mode nibble ((flags2 >> 1) & 0xf) stored in mode_val.
        // Consumed by `visibility::can_see_concealed` (`0x004ae240`).
        if let Some(entity) = world.get_mut(key) {
            entity.mode_val = ((p.flags2 >> 1) & 0xf) as u8;
        }

        // Life, direction, and flags are applied to non-local entities.
        // Consumed by `visibility::evaluate_entity_visibility`, `relation.rs`, and `nameplate::build_overhead`.
        if !is_local {
            if let Some(entity) = world.get_mut(key) {
                entity.life_percent = p.position.life_percent;
                // `TODO(FEAT-11-05-05)`: attr 1 baseline implicit in percent life model.
                if !matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
                    entity.dir = p.position.dir & 0x3F;
                }
                apply_pos_min_flag_trio(
                    entity,
                    (p.flags1 >> 6) & 1 != 0,
                    (p.flags1 >> 5) & 1 != 0,
                    (p.flags1 >> 7) & 1 != 0,
                );
                // Attribute 0xc1 flags: bit 0x2 from flags2 bit 0, bit 0x4000 from mode_val > 0.
                let mut attr = entity.attr_c1;
                if p.flags2 & 1 != 0 {
                    attr |= 0x2;
                } else {
                    attr &= !0x2;
                }
                if (p.flags2 >> 1) & 0xf > 0 {
                    attr |= 0x4000;
                } else {
                    attr &= !0x4000;
                }
                entity.attr_c1 = attr;
            }
            self.stats.updated += 1;
        }

        // Doing hint and auxiliary value.
        let hint = ((p.flags1 >> 12) & 0xf) as u8;
        let val8 = ((p.flags1 >> 8) & 0xf) as u8;
        if let Some(entity) = world.get_mut(key) {
            entity.doing_hint = hint;
            entity.hint_value = val8;
            if hint == 1 && entity.stall_state != val8 {
                entity.stall_state = val8;
            }
            if hint == 2 {
                entity.entity_flags |= 0x8000;
                entity.aux_33dc = u32::from(val8);
            }
        }

        let delta = (target.x - current_mps.x)
            .abs()
            .max((target.y - current_mps.y).abs());
        let snap_threshold = if is_local { 400 } else { 200 };
        let snap = delta > snap_threshold || region_gate || flag_gate || attr_gate;

        if snap {
            if let Err(error) = world.set_entity_mps_pos(key, target) {
                tracing::warn!(id = p.id, %error, "0x25 position snap rejected");
            }
            // Authoritative snap: drop predicted Walk/Run/Jump (see docs/evidence/s2c-0x26-combat-reaction-rubberbanding.md).
            if is_local {
                world.halt_local_movement(key);
            }
            // The primed gate is consumed by the snap path.
            if let Some(entity) = world.get_mut(key) {
                entity.entity_flags &= !0x10;
            }
            self.reconcile_events.push(ReconcileEvent::hard_snap(
                p.id,
                (current_mps.x, current_mps.y),
                (target.x, target.y),
            ));
        } else if !is_local && delta > 50 && doing == NpcDoing::None {
            // See docs/evidence/world-entity-sync-fsm-and-tables-parity.md §2.3 (SendCommand(2)).
            let use_run = world.get(key).is_some_and(|e| e.run_mode);
            let cmd = if use_run {
                NpcCommand::Run {
                    target_mps_x: target.x,
                    target_mps_y: target.y,
                }
            } else {
                NpcCommand::Walk {
                    target_mps_x: target.x,
                    target_mps_y: target.y,
                }
            };
            self.send(world, key, cmd);
        }
        // Local <= 400 MPS without snap gates is a no-op (docs/evidence/stationary-camera-shake-reconciliation.md, 0x004e4dfe).

        // Alive-state discrepancy check.
        let is_alive_wire = p.flags1 & (1 << 4) != 0;
        let local_alive = !matches!(doing, NpcDoing::Death | NpcDoing::Corpse);
        if is_alive_wire != local_alive {
            if is_alive_wire {
                self.send(world, key, NpcCommand::Corpse { frames: Some(0) });
            } else {
                self.send(world, key, NpcCommand::Death { frames: Some(0x36) });
            }
        }

        // Camp is applied from flags1.
        if let Some(entity) = world.get_mut(key) {
            entity.camp = (p.flags1 & 0x7) as u8;
        }

        self.apply_player_sleep_signal(world, key, (p.flags1 & 0x08) != 0, false, current_tick);
    }

    /// `0x6d` `S2C_NpcMinSync`: state-only sync for life, direction, flags, and camp.
    ///
    /// Consumed by `visibility::evaluate_entity_visibility`, `relation.rs`, and `nameplate::build_overhead`.
    fn on_npc_min_sync(&mut self, world: &mut WorldState, p: &S2cNpcMinSync, current_tick: u64) {
        let Some(key) = world.get_by_dw_id(p.id) else {
            self.queue_request(world, p.id, current_tick);
            return;
        };
        let is_local = world.local_player == Some(key);

        if let Some(entity) = world.get_mut(key) {
            if !is_local {
                entity.life_percent = p.life_percent;
                if !matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
                    && entity.kind != NpcKind::Dialoger
                {
                    entity.dir = p.dir & 0x3F;
                }
                apply_pos_min_flag_trio(entity, p.flags.flag2 != 0, p.flags.bit29, p.flags.bit30);
            }
            // Camp, stall state (bits 20..27), and snap flag (docs/evidence/trade-stall-screen-contract.md §4.2).
            entity.camp = p.flags.value3;
            entity.stall_state = p.flags.camp_raw;
            if p.flags.bit14 {
                entity.entity_flags |= 0x10;
            }
            entity.min_flags = p.flags;
        }

        // Alive-state correction for non-local entities.
        let is_alive_wire = p.flags.bit15;
        let local_alive = !matches!(
            world.get(key).map(|entity| entity.doing),
            Some(NpcDoing::Death | NpcDoing::Corpse)
        );
        if !is_local && is_alive_wire != local_alive {
            self.stats.unhandled_subcommands += 1;
        }
        self.apply_player_sleep_signal(world, key, p.flags.bit28, true, current_tick);
        self.stats.updated += 1;
    }

    /// Applies U-8 sleep-effect state (`0x25` `flags1` bit 3 at `0x004e4f3a..0x004e4ff0`,
    /// `0x6d` `bit28` at `0x004e4626..0x004e46dc`), stamping `current_tick` on clear (`0x004eed00`).
    fn apply_player_sleep_signal(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
        sleep_bit: bool,
        from_min_sync: bool,
        current_tick: u64,
    ) {
        match world.counterpart_for(key) {
            crate::team::CounterpartLookup::Bound(cp) if cp.slot_index == 1 => {
                let _ = world.apply_local_sleep_bit_at(cp.dw_id, sleep_bit, current_tick);
            }
            crate::team::CounterpartLookup::VerifiedAbsent => {}
            crate::team::CounterpartLookup::Bound(_)
            | crate::team::CounterpartLookup::Unavailable => {
                if world.get(key).is_some_and(|e| e.kind == NpcKind::Player) {
                    if from_min_sync {
                        self.stats.unapplied_player_state_bit28 += 1;
                    } else {
                        self.stats.unapplied_player_state_bit3 += 1;
                    }
                }
            }
        }
    }

    /// `0x7e` `S2C_NpcMedSync`: skill-gated kind-14 spawn/update with linked owner, position, life, and dir.
    /// Also refreshes master for Pet/Kind13 entities and spawns (or refreshes while active) the
    /// NPC-linked missile via `KSkill::CreateMissle2` when `word_param` resolves to a missile skill.
    /// See docs/evidence/skill-vfx-systemic-remediation-audit.md (§2 Defect 4, `0x004e59d6..0x004e5b45`).
    fn on_npc_med_sync(&mut self, world: &mut WorldState, p: &S2cNpcMedSync, current_tick: u64) {
        if !world
            .skills
            .is_valid_skill_level(p.word_param, p.byte_param1)
        {
            return;
        }
        let linked = LinkedEntityRef {
            dw_id: p.related_id,
            key: (p.related_id != 0)
                .then(|| world.get_by_dw_id(p.related_id))
                .flatten(),
        };
        let mps = WorldMpsCoord::new_2d(p.mps_x as i32, p.mps_y as i32);
        let key = if let Some(key) = world.get_by_dw_id(p.id) {
            if let Err(error) = world.set_entity_mps_pos(key, mps) {
                tracing::warn!(id = p.id, %error, "0x7e position update rejected");
            }
            key
        } else {
            let Some(key) = self.spawn_provisional(world, p.id, 0, mps, NpcKind::Kind14) else {
                return;
            };
            self.stats.spawned += 1;
            key
        };

        let dir = p.dir & 0x3F;
        if let Some(entity) = world.get_mut(key) {
            entity.life_percent = p.life_percent;
            entity.dir = dir;
            entity.linked = linked;
            // `0x004e5892..0x004e58fb`: `byte_param2` toggles bit `0x400` on NPC attr `0xc1`.
            if p.byte_param2 != 0 {
                entity.attr_c1 |= 0x400;
            } else {
                entity.attr_c1 &= !0x400;
            }
            // Refresh master identity for Pet and Kind13 entities.
            if matches!(entity.kind, NpcKind::Pet | NpcKind::Kind13) {
                entity.master = linked;
            }
        }
        self.stats.updated += 1;

        if let Some(row) = world.skills.combat_row(p.word_param).cloned() {
            if row.missile_id > 0 {
                if let Some(def) = world.missile_table.get_def(row.missile_id).cloned() {
                    let spatial = mps_to_map(mps);
                    if world.subworld.is_region_loaded(spatial.region) {
                        // Legacy `0x004e5a12..0x004e5a18`: skip respawning while the NPC's linked missile is active.
                        // See docs/evidence/skill-vfx-systemic-remediation-audit.md.
                        if p.id != 0
                            && world.missiles.refresh_linked_npc_missile_sync(
                                p.id,
                                spatial,
                                dir,
                                current_tick,
                            )
                        {
                            return;
                        }
                        let launcher_dw_id = if p.related_id != 0 {
                            p.related_id
                        } else {
                            p.id
                        };
                        let overrides =
                            world.resolve_skill_missile_overrides(p.word_param, p.byte_param1);
                        world.missiles.spawn(
                            &def,
                            jx2_combat::MissileSpawnParams {
                                net_id: None,
                                linked_npc_id: (p.id != 0).then_some(p.id),
                                skill_id: p.word_param,
                                skill_level: p.byte_param1,
                                launcher_dw_id,
                                target_dw_id: None,
                                wait_ticks: 0,
                                dir,
                                valid_object: row.valid_object,
                                life_time_override: overrides.life_time_override,
                                height_override: overrides.height_override,
                                speed_override: overrides.speed_override,
                                z_speed_override: overrides.z_speed_override,
                                z_acceleration_override: overrides.z_acceleration_override,
                                collid_range_w_override: overrides.collid_range_w_override,
                                collid_range_h_override: overrides.collid_range_h_override,
                                param1_override: overrides.param1_override,
                                param2_override: overrides.param2_override,
                                move_kind_override: overrides.move_kind_override,
                                valid_object_override: overrides.valid_object_override,
                                vanish_after_collide: overrides.vanish_after_collide,
                                damage_interval: overrides.damage_interval,
                                collide_skill_id: overrides.collide_skill_id,
                                vanish_skill_id: overrides.vanish_skill_id,
                                onfly_skill_id: overrides.onfly_skill_id,
                                onfly_interval: overrides.onfly_interval,
                                chain_depth: 0,
                                spatial,
                                last_sync_tick: if def.missile_type == 1 {
                                    current_tick
                                } else {
                                    0
                                },
                                spawn_tick: current_tick,
                                ..Default::default()
                            },
                        );
                    }
                }
            }
        }
    }

    /// `0x40` `S2C_NpcSyncWithoutPos`: creates kind-4 linked entity or updates life/duration.
    fn on_npc_sync_without_pos(&mut self, world: &mut WorldState, p: &S2cNpcSyncWithoutPos) {
        let duration_ticks = u32::from(p.duration_s) * TICKS_PER_SECOND;

        let key = if let Some(key) = world.get_by_dw_id(p.id) {
            key
        } else {
            let mps = WorldMpsCoord::new_2d(p.mps_x as i32, p.mps_y as i32);
            let key = match world.spawn_from_setting_idx_with_kind(
                p.id,
                p.npc_setting_idx,
                Some((mps.x, mps.y)),
                Some(NpcKind::Monster),
            ) {
                Ok(key) => {
                    self.stats.spawned += 1;
                    key
                }
                Err(WorldError::TemplateNotFound(template_id)) => {
                    tracing::warn!(
                        id = p.id,
                        template_id,
                        "0x40 unknown npc template; spawning provisional entity"
                    );
                    match self.spawn_provisional(
                        world,
                        p.id,
                        p.npc_setting_idx,
                        mps,
                        NpcKind::Monster,
                    ) {
                        Some(key) => {
                            self.stats.spawned += 1;
                            key
                        }
                        None => return,
                    }
                }
                Err(error) => {
                    tracing::warn!(id = p.id, %error, "0x40 npc spawn failed");
                    return;
                }
            };

            let linked_dw_id = u32::from_le_bytes([
                p.state_raw[0],
                p.state_raw[1],
                p.state_raw[2],
                p.state_raw[3],
            ]);
            let linked_key = (linked_dw_id != 0)
                .then(|| world.get_by_dw_id(linked_dw_id))
                .flatten();
            if let Some(entity) = world.get_mut(key) {
                entity.linked = LinkedEntityRef {
                    dw_id: linked_dw_id,
                    key: linked_key,
                };
            }
            key
        };

        if let Some(entity) = world.get_mut(key) {
            entity.life_percent = p.life_percent;
            entity.duration_ticks = duration_ticks;
            // `TODO(FEAT-11-05B)`: state_raw unmapped tail.
        }
        self.stats.updated += 1;
    }

    /// `0x27` `S2C_NpcSecondarySync`: dispatches all jump-table states `1..=0x14` (`0x0049eb70`).
    fn on_npc_secondary_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cNpcSecondarySync,
        current_tick: u64,
    ) {
        let Some(key) = world.get_by_dw_id(p.id) else {
            return;
        };
        if world.local_player == Some(key) && p.flag == 0 {
            return;
        }

        match p.cmd_state {
            // 1 (`0x0049d2b3..0x0049d356`): call OnStand only when doing is in the allowed active set.
            1 => {
                let can_stand = world.get(key).is_some_and(|e| {
                    matches!(
                        e.doing,
                        NpcDoing::SpecialSkill
                            | NpcDoing::RunAttack
                            | NpcDoing::Stand
                            | NpcDoing::Revive
                            | NpcDoing::RunAttackMagic
                            | NpcDoing::Pet
                    )
                });
                if can_stand {
                    self.send(world, key, NpcCommand::None);
                }
                self.stats.updated += 1;
            }
            // 2 (`0x0049d35b..0x0049d4a6`): 14-state + attr_c2/attr 0xa8 gate before OnSpecialSkill (`0x004a40f0`).
            2 => {
                let blocked_by_doing_or_c2 = world.get(key).is_some_and(|entity| {
                    matches!(
                        entity.doing,
                        NpcDoing::Walk
                            | NpcDoing::Death
                            | NpcDoing::Attack
                            | NpcDoing::Cast
                            | NpcDoing::Hurt
                            | NpcDoing::Knockdown
                            | NpcDoing::GetUp
                            | NpcDoing::SpecialSkill
                            | NpcDoing::Special1
                            | NpcDoing::Special2
                            | NpcDoing::Special3
                            | NpcDoing::RunAttack
                            | NpcDoing::Stall
                            | NpcDoing::RunAttackMagic
                    ) || (entity.attr_c2 & 1) != 0
                });
                let blocked_by_a8 = world.entity_attr(key, 0xa8).is_some_and(|v| (v >> 6) == 2);
                if !blocked_by_doing_or_c2 && !blocked_by_a8 && p.param1 > 0 {
                    self.send(
                        world,
                        key,
                        NpcCommand::Action {
                            doing: NpcDoing::SpecialSkill,
                            frames: None,
                        },
                    );
                }
                self.stats.updated += 1;
            }
            // z_unpacked.exe 0x0049d6bb/0x0049d725 set/clear flag 0x100; 0x0049d78f/0x0049d7a4 mount/dismount.
            3 | 4 => {
                if let Some(entity) = world.get_mut(key) {
                    entity.set_run_mode(p.cmd_state == 3);
                }
                self.stats.updated += 1;
            }
            5 | 6 => {
                if let Some(entity) = world.get_mut(key) {
                    entity.set_riding(p.cmd_state == 5);
                }
                self.stats.updated += 1;
            }
            // 7 (`0x0049d7b9 -> 0x004f9340`): overhead bubble/script trigger.
            7 => {
                world.push_overhead_bubble_trigger(crate::world::OverheadBubbleTrigger {
                    entity_dw_id: p.id,
                    param1: p.param1,
                    param2: p.param2,
                    tick: current_tick,
                });
                self.stats.updated += 1;
            }
            // 8 (`0x0049d7de`): burst hit when Attack/Cast active skill matches param1.
            8 => {
                let skip_local = world.local_player == Some(key) && p.param2 == 1 && p.flag != 0;
                if !skip_local {
                    let burst = world.get(key).and_then(|e| {
                        if !matches!(e.doing, NpcDoing::Attack | NpcDoing::Cast) {
                            return None;
                        }
                        let cast = e.active_cast?;
                        if i32::from(cast.skill_id) == p.param1 {
                            Some((cast.skill_id, cast.cast_seq))
                        } else {
                            None
                        }
                    });
                    if let Some((skill_id, cast_seq)) = burst {
                        world.spawn_cast_burst_effects(key, skill_id, cast_seq);
                    }
                }
                self.stats.updated += 1;
            }
            9 => {
                let source_id = p.param1 as u32;
                let Some(source_key) = world.get_by_dw_id(source_id) else {
                    return;
                };
                if source_key == key {
                    return;
                }
                let (Some(source), Some(target)) = (world.get(source_key), world.get(key)) else {
                    return;
                };
                let source_mps = source.mps_pos();
                let target_mps = target.mps_pos();
                let dir =
                    dir64_from_delta(source_mps.x - target_mps.x, source_mps.y - target_mps.y);
                if let Some(entity) = world.get_mut(key) {
                    // Face the source entity; no `doing` change and no hurt animation.
                    entity.dir = dir;
                }
                self.stats.updated += 1;
            }
            // 0x0a (`0x0049da77 -> 0x004a56e0`): enter Hurt2 (doing 12) only from None.
            0x0a => {
                if world.get(key).is_some_and(|e| e.doing == NpcDoing::None) {
                    self.send(
                        world,
                        key,
                        NpcCommand::Action {
                            doing: NpcDoing::Hurt2,
                            frames: None,
                        },
                    );
                }
                self.stats.updated += 1;
            }
            0x0b => {
                let skill_id = (p.param1 & 0xffff) as u16;
                if p.param2 != 0 {
                    world.add_persist_skill_effect(p.id, skill_id);
                } else {
                    world.remove_persist_skill_effect(p.id, skill_id);
                }
                self.stats.updated += 1;
            }
            // z_unpacked.exe 0x0049de0b..0x0049e011: 6=(redmiss), 7=(whitemiss), 8=(reddy), 9=(whitedy);
            // out-of-range param1 returns early in KNpcRes::AddOverheadMarkup (0x004f7d40).
            0x0c => {
                if (6..=9).contains(&p.param1) {
                    if let Some(entity) = world.get_mut(key) {
                        entity
                            .overhead_feedback
                            .push_markup(p.param1 as u8, current_tick);
                    }
                }
                self.stats.updated += 1;
            }
            // 0x0d (`0x0049e016 -> 0x004a25f0`): OnStand.
            0x0d => {
                self.send(world, key, NpcCommand::None);
                self.stats.updated += 1;
            }
            0x0e => {
                let old_mps = world.get(key).map(WorldEntity::mps_pos);
                let mps = WorldMpsCoord::new_2d(p.param1, p.param2);
                match world.set_entity_mps_pos(key, mps) {
                    Ok(()) => {
                        self.stats.updated += 1;
                        if let Some(old) = old_mps {
                            self.reconcile_events.push(ReconcileEvent::hard_snap(
                                p.id,
                                (old.x, old.y),
                                (mps.x, mps.y),
                            ));
                        }
                    }
                    Err(error) => {
                        tracing::warn!(id = p.id, %error, "0x27 forced move rejected");
                    }
                }
            }
            // 0x0f (`0x0049e04d`): OnStand, pack `(param2 << 16) + param1` as skill/level, and call OnAttack.
            0x0f => {
                self.send(world, key, NpcCommand::None);
                let packed = p.param2.wrapping_shl(16).wrapping_add(p.param1) as u32;
                let skill_id = (packed & 0xffff) as u16;
                let skill_level = ((packed >> 16) & 0xff) as u8;
                if skill_id != 0 {
                    let mps = world
                        .get(key)
                        .map_or_else(|| WorldMpsCoord::new_2d(0, 0), WorldEntity::mps_pos);
                    let decoded = DecodedAttackCommand {
                        cmd_kind: NpcCommandKind::Attack,
                        skill_id,
                        skill_level,
                        target: WireAttackTarget::GroundMps { x: mps.x, y: mps.y },
                        param4: 0,
                        param5: 0,
                    };
                    let applied = self.send(
                        world,
                        key,
                        NpcCommand::Attack {
                            target_x: mps.x,
                            target_y: mps.y,
                            frames: None,
                        },
                    );
                    if applied {
                        if let Some(entity) = world.get_mut(key) {
                            entity.last_skill_id = skill_id;
                            entity.last_skill_level = skill_level;
                            entity.last_attack_target = Some(decoded.target);
                        }
                        apply_attack_cast_state(world, key, &decoded);
                    }
                }
                self.stats.updated += 1;
            }
            // 0x10 (`0x0049e139..0x0049e14c`): HasFlag(0x2) with discarded return value (effective no-op).
            // See docs/evidence/world-entity-sync-fsm-and-tables-parity.md Addendum (2026-12-17).
            0x10 => {
                self.stats.updated += 1;
            }
            // 0x11 (`0x0049e151`): Type-25 skill validation (full 0x5958e0 execution deferred).
            0x11 => {
                let skill_id = (p.param1 & 0xffff) as u16;
                let has_skill = world.local_player != Some(key)
                    || world.local_skills.base_level(skill_id).is_some();
                let is_type_25 = world
                    .skills
                    .get(skill_id)
                    .is_some_and(|s| s.skill_type == 25);
                if p.param2 > 0 && has_skill && is_type_25 {
                    if let Some(entity) = world.get_mut(key) {
                        entity.last_skill_id = skill_id;
                    }
                }
                self.stats.updated += 1;
            }
            // 0x12 (`0x0049dbd3`): one-shot cast burst effect for valid skill_id.
            0x12 => {
                let skill_id = (p.param1 & 0xffff) as u16;
                if world.skills.get(skill_id).is_some() {
                    let cast_seq = world.get_mut(key).map(WorldEntity::allocate_cast_seq);
                    if let Some(seq) = cast_seq {
                        world.spawn_cast_burst_effects(key, skill_id, seq);
                    }
                }
                self.stats.updated += 1;
            }
            // 0x13 (`0x0049d690 -> 0x004ad010(0) + 0x004acdd0`): reset cast state and enter RunAttackMagic.
            0x13 => {
                if let Some(entity) = world.get_mut(key) {
                    entity.active_cast = None;
                    entity.target_mps = None;
                }
                self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::RunAttackMagic,
                        frames: None,
                    },
                );
                self.stats.updated += 1;
            }
            // 0x14 (`0x0049e279`): client skill/missile cast using param3 and target (param1, param2).
            0x14 => {
                let skill_id = (p.param3 & 0xffff) as u16;
                let skill_level = ((p.param3 >> 16) & 0xff) as u8;
                if skill_id != 0 {
                    let (target, target_x, target_y) = if p.param1 == -1 {
                        let target_id = p.param2 as u32;
                        let target_mps = world
                            .get_by_dw_id(target_id)
                            .and_then(|tk| world.get(tk))
                            .or_else(|| world.get(key))
                            .map_or_else(|| WorldMpsCoord::new_2d(0, 0), WorldEntity::mps_pos);
                        (
                            WireAttackTarget::EntityId(target_id),
                            target_mps.x,
                            target_mps.y,
                        )
                    } else {
                        (
                            WireAttackTarget::GroundMps {
                                x: p.param1,
                                y: p.param2,
                            },
                            p.param1,
                            p.param2,
                        )
                    };
                    let decoded = DecodedAttackCommand {
                        cmd_kind: NpcCommandKind::Attack,
                        skill_id,
                        skill_level,
                        target,
                        param4: 0,
                        param5: 0,
                    };
                    let applied = self.send(
                        world,
                        key,
                        NpcCommand::Attack {
                            target_x,
                            target_y,
                            frames: None,
                        },
                    );
                    if applied {
                        if let Some(entity) = world.get_mut(key) {
                            entity.last_skill_id = skill_id;
                            entity.last_skill_level = skill_level;
                            entity.last_attack_target = Some(target);
                        }
                        apply_attack_cast_state(world, key, &decoded);
                    }
                }
                self.stats.updated += 1;
            }
            _ => {
                self.stats.unhandled_subcommands += 1;
            }
        }
    }

    /// `0x26` `S2C_NpcCommandSync`: dispatches action and movement commands (`0x0049f6b0`).
    ///
    /// Local player only accepts commands allowed by [`local_player_accepts_command`].
    fn on_npc_command_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cNpcCommandSync,
        current_tick: u64,
    ) {
        let Some(key) = world.get_by_dw_id(p.npc_id) else {
            return;
        };
        let command_id = u8::from(p.cmd_kind);
        let is_local = world.local_player == Some(key);
        if is_local && !local_player_accepts_command(command_id) {
            self.stats.filtered_local_commands += 1;
            return;
        }

        if let Some(decoded) = p.decode_attack() {
            let is_local_walk_attack = decoded.cmd_kind == NpcCommandKind::Walk;
            if is_local_walk_attack && !is_local {
                self.stats.filtered_local_commands += 1;
                return;
            }
            let caster_mps = world
                .get(key)
                .map_or_else(|| WorldMpsCoord::new_2d(0, 0), WorldEntity::mps_pos);
            let previous_dir = world.get(key).map_or(0, |entity| entity.dir);
            let (target_x, target_y) = match decoded.target {
                WireAttackTarget::EntityId(id) => world
                    .get_by_dw_id(id)
                    .and_then(|target_key| world.get(target_key))
                    .map_or((caster_mps.x, caster_mps.y), |target_entity| {
                        let mps = target_entity.mps_pos();
                        (mps.x, mps.y)
                    }),
                WireAttackTarget::GroundMps { x, y } => (x, y),
                WireAttackTarget::CursorToken(_) => (caster_mps.x, caster_mps.y),
            };
            let leap_cmd = matches!(command_id, 0x03 | 0x19)
                .then(|| {
                    let skill_type = world.skills.get(decoded.skill_id)?.skill_type;
                    if !matches!(skill_type, 7 | 14) {
                        return None;
                    }
                    let row = world.skills.combat_row(decoded.skill_id)?;
                    Some(NpcCommand::Leap {
                        skill_id: decoded.skill_id,
                        skill_level: decoded.skill_level,
                        skill_type,
                        target_x,
                        target_y,
                        up_frames: row.burst_time,
                        down_frames: row.ankylose_time,
                        speed: row.burst_speed,
                    })
                })
                .flatten();
            let cmd = leap_cmd.unwrap_or(NpcCommand::Attack {
                target_x,
                target_y,
                frames: None,
            });
            let applied = self.send(world, key, cmd);
            if applied {
                if let Some(entity) = world.get_mut(key) {
                    entity.last_skill_id = decoded.skill_id;
                    entity.last_skill_level = decoded.skill_level;
                    entity.last_attack_target = Some(decoded.target);
                    if is_local_walk_attack {
                        entity.dir = previous_dir;
                    }
                }
                apply_attack_cast_state(world, key, &decoded);
            }
            return;
        }

        match command_id {
            // None command (`0x01`, `0x0c`, `0x0d`, `0x10`, `0x1c` -> `0x004a25f0` `OnStand`, no frame budget).
            0x01 | 0x0c | 0x0d | 0x10 | 0x1c => {
                self.send(world, key, NpcCommand::None);
            }
            // Stand command (`0x12`, `0x18` -> `0x004a2650` `SetDoing(1)`, no frame budget).
            0x12 | 0x18 => {
                self.send(world, key, NpcCommand::Stand);
            }
            // Move-to command mapped to Walk.
            0x02 => {
                self.send(
                    world,
                    key,
                    NpcCommand::Walk {
                        target_mps_x: p.param_x,
                        target_mps_y: p.param_y,
                    },
                );
            }
            // Stationary combat reactions (`5` Hurt, `6` Block, `7` Dodge); never read `(param_x, param_y)` as coordinates.
            // See docs/evidence/s2c-0x26-combat-reaction-rubberbanding.md.
            0x05..=0x07 => {
                let doing = match command_id {
                    0x05 => NpcDoing::Hurt,
                    0x06 => NpcDoing::Block,
                    _ => NpcDoing::Dodge,
                };
                let probe = NpcCommand::Action {
                    doing,
                    frames: Some(1),
                };
                let can_accept = world.get(key).is_some_and(|entity| {
                    can_change_doing_for_entity(
                        entity.doing,
                        entity.cur_frame,
                        entity.total_frames,
                        entity.target_mps.is_some(),
                        is_local,
                        &probe,
                    )
                });
                if !can_accept {
                    return;
                }
                let frames = world
                    .entity_and_templates_mut(key)
                    .map(|(entity, templates)| {
                        resolve_reaction_frames(entity, templates, u32::from(command_id), p.param_y)
                    })
                    .unwrap_or(1);
                self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing,
                        frames: Some(frames.min(u16::MAX as u32) as u16),
                    },
                );
            }
            // Death command (cmd 8): sets death state and applies death cast.
            0x08 => {
                if world
                    .get(key)
                    .is_some_and(|entity| entity.region_slot.is_none())
                {
                    if let Some(entity) = world.get_mut(key) {
                        reset_to_on_stand(entity);
                    }
                    return;
                }
                if self.send(world, key, NpcCommand::Death { frames: Some(0x36) }) {
                    if let Some(entity) = world.get_mut(key) {
                        apply_cmd8_death_cast(entity);
                    }
                    if world.local_player == Some(key) {
                        world.local_statuses.apply_death_preservation(current_tick);
                    }
                }
            }
            // Corpse state.
            0x09 => {
                self.send(world, key, NpcCommand::Corpse { frames: Some(0) });
            }
            // Hurt state with frame duration.
            0x0a => {
                let frames = u32::try_from(p.param_y).unwrap_or(1);
                self.send(world, key, NpcCommand::Hurt { frames });
            }
            // Knockdown state with fixed 0x36 frames.
            0x0b => {
                self.send(world, key, NpcCommand::Knockdown { frames: Some(0x36) });
            }
            // SpecialSkill state.
            0x0e => {
                self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::SpecialSkill,
                        frames: None,
                    },
                );
            }
            // 0x04 (`0x0049f7f7 -> 0x004a2960`): Target selection without doing change.
            0x04 => {
                if let Some(entity) = world.get_mut(key) {
                    entity.last_attack_target =
                        (p.param_x > 0).then_some(WireAttackTarget::EntityId(p.param_x as u32));
                }
            }
            0x0f | 0x1a | 0x1b => {
                if let Some(doing) = doing_from_command_id(u32::from(command_id)) {
                    if self.send(
                        world,
                        key,
                        NpcCommand::Action {
                            doing,
                            frames: None,
                        },
                    ) {
                        if let Some(entity) = world.get_mut(key) {
                            entity.initial_command_params = [p.param_x, p.param_y, 0, 0, 0];
                        }
                    }
                }
            }
            0x11 | 0x13 => {
                if let Some(doing) = doing_from_command_id(u32::from(command_id)) {
                    if self.send(
                        world,
                        key,
                        NpcCommand::Action {
                            doing,
                            frames: None,
                        },
                    ) {
                        if let Some(entity) = world.get_mut(key) {
                            entity.initial_command_params = [p.param_x, p.param_y, p.param_z, 0, 0];
                        }
                    }
                }
            }
            0x14 => {
                if self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::Stall,
                        frames: None,
                    },
                ) {
                    if let Some(entity) = world.get_mut(key) {
                        entity.initial_command_params = [p.param_x, 0, p.param_z, 0, 0];
                    }
                }
            }
            0x15 | 0x1e => {
                if let Some(doing) = doing_from_command_id(u32::from(command_id)) {
                    if self.send(
                        world,
                        key,
                        NpcCommand::Action {
                            doing,
                            frames: None,
                        },
                    ) {
                        if let Some(entity) = world.get_mut(key) {
                            entity.initial_command_params = [0; 5];
                        }
                    }
                }
            }
            // 0x16 KnockBack (`0x004a53d0`): `param_x` is skill ID (`GetSkill` `0x46ce80`), not MPS coords.
            0x16 => {
                let applied = self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::KnockBack,
                        frames: None,
                    },
                );
                if applied && p.param_x > 0 {
                    let skill_id = (p.param_x & 0xffff) as u16;
                    let _ = world.skills.get(skill_id);
                    if let Some(entity) = world.get_mut(key) {
                        entity.last_skill_id = skill_id;
                        entity.initial_command_params = [p.param_x, 0, 0, 0, 0];
                    }
                }
            }
            // 0x17 Drag (`0x004a54b0`): records `[param_x, param4]` without fabricating displacement.
            0x17 => {
                if self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::Drag,
                        frames: None,
                    },
                ) {
                    let p4 = p.skill_params.map_or(0, |(a, _)| a);
                    if let Some(entity) = world.get_mut(key) {
                        entity.initial_command_params = [p.param_x, 0, 0, p4, 0];
                    }
                }
            }
            0x1d => {
                if self.send(
                    world,
                    key,
                    NpcCommand::Action {
                        doing: NpcDoing::None2,
                        frames: None,
                    },
                ) {
                    if let Some(entity) = world.get_mut(key) {
                        entity.initial_command_params = [p.param_x, 0, 0, 0, 0];
                    }
                }
            }
            other => {
                if let Some(doing) = doing_from_command_id(u32::from(other)) {
                    self.send(
                        world,
                        key,
                        NpcCommand::Action {
                            doing,
                            frames: None,
                        },
                    );
                } else {
                    // `0x0049f6f4`: `cmd == 0 || cmd > 0x1e` falls through to `0x004a25f0` (`OnStand`).
                    self.send(world, key, NpcCommand::None);
                }
            }
        }
    }

    /// `0x2a` `S2C_NpcDeathSync`: local-player death sync (applies cmd 8 death cast).
    fn on_npc_death_sync(
        &mut self,
        world: &mut WorldState,
        p: &S2cNpcDeathSync,
        current_tick: u64,
    ) {
        let Some(key) = world.get_by_dw_id(p.id) else {
            return;
        };
        if world.local_player != Some(key) {
            return;
        }
        if world
            .get(key)
            .is_some_and(|entity| entity.region_slot.is_none())
        {
            if let Some(entity) = world.get_mut(key) {
                reset_to_on_stand(entity);
            }
            return;
        }
        let previous_dir = world.get(key).map_or(0, |entity| entity.dir);
        let applied = self.send(world, key, NpcCommand::Death { frames: Some(0x36) });
        if applied {
            if let Some(entity) = world.get_mut(key) {
                apply_cmd8_death_cast(entity);
                entity.dir = previous_dir;
                entity.quest_marker = None;
            }
            world.local_statuses.apply_death_preservation(current_tick);
        }
    }

    /// `0x29` `S2C_NpcRemoveSync`: removes remote entities only.
    fn on_npc_remove_sync(&mut self, world: &mut WorldState, p: &S2cNpcRemoveSync) {
        if world.remove_remote_by_dw_id(p.id).is_some() {
            self.stats.removed += 1;
            self.reconcile_events.push(ReconcileEvent::remove(p.id));
        }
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

    /// Queues one `C2S 0x26` sub-opcode `0` recovery request, throttled per ID.
    fn queue_request(&mut self, world: &WorldState, id: u32, current_tick: u64) {
        if id == 0 {
            return;
        }
        if world.entity_count() >= MAX_REQUESTED_ENTITY_COUNT {
            self.stats.dropped_unknown_requests += 1;
            return;
        }
        if let Some(&last_tick) = self.request_cooldowns.get(&id) {
            if current_tick.saturating_sub(last_tick) < REQUEST_COOLDOWN_TICKS {
                return;
            }
        }
        let Ok(request) = C2sNpcRequest::new(id) else {
            return;
        };
        self.pending_requests.push(request);
        self.request_cooldowns.insert(id, current_tick);
        self.stats.unknown_requests += 1;
    }

    /// Spawns a provisional entity that has no usable `npcs.txt` template.
    fn spawn_provisional(
        &mut self,
        world: &mut WorldState,
        dw_id: u32,
        setting_idx: u32,
        mps: WorldMpsCoord,
        kind: NpcKind,
    ) -> Option<EntityKey> {
        let entity = WorldEntity {
            key: EntityKey::default(),
            dw_id,
            template_id: (setting_idx >> 16) as u16,
            level: (setting_idx & 0xFFFF) as u16,
            // Provisional entities have no `0x23` identity header yet.
            sex: 0,
            figure: 0,
            kind,
            series: FiveElementSeries::Unknown,
            camp: 0,
            route: 0,
            current_camp: 0,
            name: String::new(),
            title: String::new(),
            tong_name: String::new(),
            tong_title: String::new(),
            tong_figure: 0,
            tong_flag: 0,
            stall_name: String::new(),
            secondary_name: String::new(),
            stall_state: 0,
            custom_text_title_enabled: false,
            npc_res_type: String::new(),
            walk_speed: 8,
            run_speed: 12,
            jump_speed: 20,
            life_percent: 100,
            equipment: EntityEquipment::default(),
            dir: 0,
            knockback_speed: 0,
            map_z: 0,
            stature_offset: 0,
            doing: NpcDoing::Stand,
            cur_frame: 0,
            total_frames: 0,
            // Prepared by WorldSimulation::feed_network_frame via WorldRenderBridge::prepare_entity_durations.
            action_durations: Default::default(),
            duration_fallbacks: 0,
            target_mps: None,
            spatial: mps_to_map(mps),
            region_slot: None,
            last_active_tick: None,
            entity_flags: 0,
            // State flags render bit starts clear.
            hidden_by_state_flag: false,
            attr_c1: 0,
            attr_c2: 0,
            misc_flags_f0: 0,
            duration_ticks: 0,
            min_flags: NpcMinFlags::default(),
            subworld_index: 0,
            mode_val: 0,
            doing_hint: 0,
            hint_value: 0,
            aux_33dc: 0,
            initial_command_id: 0,
            initial_command_params: [0; 5],
            last_skill_id: 0,
            last_skill_level: 0,
            last_attack_target: None,
            // Default player mirror for provisional entities.
            player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
            master: LinkedEntityRef::default(),
            linked: LinkedEntityRef::default(),
            custom_camp: Some(0),
            relation_byte_210: None,
            relation_mode_211: None,
            relation_submode_212: None,
            tong_name_id: None,
            local_path_finder: Default::default(),
            run_mode: false,
            immobilize_root: false,
            allow_high_speed: false,
            active_cast: None,
            leap: None,
            rush: None,
            cast_seq_counter: 0,
            overhead_feedback: Default::default(),
            effective_damage: EffectiveDamageSync::default(),
            stat_sync: CharacterStatSync::default(),
            vital_sync: LocalVitalSync::default(),
            quest_marker: None,
            chat_bubble: None,
            reputation: 0,
            charm: 0,
            reborn_hi: 0,
            cultural_hi: 0,
            owned_titles: Vec::new(),
            active_title: None,
            burst_speed_rate: 100,
            ib_gold_coin: 0,
            collection_coin: 0,
            npc_35e0_params: (0, 0, 0),
            player_data_1519c: 0,
            player_data_6668: 0,
            player_data_6674: 0,
            player_field_200: 0,
            npc_flag_3a1c: false,
            npc_field_3a20: 0,
        };

        match world.spawn_entity(entity) {
            Ok(key) => Some(key),
            Err(error) => {
                tracing::warn!(dw_id, %error, "provisional entity spawn failed");
                None
            }
        }
    }
}

/// Applies accepted server action fields to the existing world command path. Legacy anchor: 0x004e50e0.
fn apply_attack_cast_state(world: &mut WorldState, key: EntityKey, decoded: &DecodedAttackCommand) {
    if decoded.skill_id == 0 {
        return;
    }
    let action_rate = ((decoded.param4 >> 16) & 0xff) * 10;
    let combat_row = world.skills.combat_row(decoded.skill_id);
    let burst_time = combat_row
        .map(|r| r.burst_time)
        .filter(|&v| v > 0)
        .unwrap_or(17);
    let existing_delay = if world.local_player == Some(key) {
        world
            .get(key)
            .and_then(|e| e.active_cast)
            .filter(|c| {
                !c.released
                    && c.skill_id == decoded.skill_id
                    && c.skill_level == decoded.skill_level
            })
            .map(|c| c.cooldown_delay_ticks)
    } else {
        None
    };
    let cooldown_delay_ticks = if world.local_player == Some(key) {
        combat_row
            .and_then(|row| {
                row.default_attribs
                    .iter()
                    .rev()
                    .find(|(k, _)| k == "skill_cast_interval")
                    .map(|(_, v)| *v)
            })
            .or(existing_delay)
            .unwrap_or(0)
    } else {
        0
    };
    let release_frame = if action_rate > 0 {
        u32::try_from((i64::from(burst_time) * 100 / i64::from(action_rate)).max(1))
            .unwrap_or(u32::MAX)
    } else {
        burst_time as u32
    };
    let ankylose_frames = if let Some(row) = combat_row {
        let ankylose_time = row.ankylose_time.max(0);
        if ankylose_time == 0 {
            0
        } else if action_rate > 0 {
            u32::try_from((i64::from(ankylose_time) * 100 / i64::from(action_rate)).max(1))
                .unwrap_or(u32::MAX)
        } else {
            ankylose_time as u32
        }
    } else {
        4
    };
    let is_rush_skill = world
        .skills
        .get(decoded.skill_id)
        .is_some_and(|def| def.skill_type == 20);
    let rush_param1 = if is_rush_skill {
        world
            .resolve_cached_skill_level(decoded.skill_id, decoded.skill_level)
            .and_then(|data| data.attr_value("skill_param1"))
            .unwrap_or(0)
    } else {
        0
    };
    let caster_mps = world
        .get(key)
        .map_or_else(|| WorldMpsCoord::new_2d(0, 0), WorldEntity::mps_pos);
    let rush_target_mps = match decoded.target {
        WireAttackTarget::EntityId(id) => world
            .get_by_dw_id(id)
            .and_then(|target_key| world.get(target_key))
            .map_or((caster_mps.x, caster_mps.y), |target_entity| {
                let mps = target_entity.mps_pos();
                (mps.x, mps.y)
            }),
        WireAttackTarget::GroundMps { x, y } => (x, y),
        WireAttackTarget::CursorToken(_) => (caster_mps.x, caster_mps.y),
    };
    let is_local = world.local_player == Some(key);
    let ankylose_rate = ((decoded.param4 >> 24) & 0xff) * 10;
    let cast_seq = if let Some(entity) = world.get_mut(key) {
        let cast_seq = entity.allocate_cast_seq();
        entity.burst_speed_rate = if action_rate > 0 { action_rate } else { 100 };
        if !is_local {
            entity.stat_sync.ankylose_speed_rate = if ankylose_rate > 0 {
                ankylose_rate
            } else {
                100
            };
        }
        entity.active_cast = Some(ActiveCastState {
            skill_id: decoded.skill_id,
            skill_level: decoded.skill_level,
            target: decoded.target,
            release_frame,
            total_frames: release_frame.saturating_add(ankylose_frames),
            released: false,
            cooldown_delay_ticks,
            cast_seq,
            chain_depth: 0,
        });
        entity.rush = (is_rush_skill && rush_param1 != 0).then_some(RushState {
            speed_mps_per_tick: rush_param1.saturating_abs(),
            allow_pass_target: rush_param1 < 0,
            target_mps: rush_target_mps,
        });
        Some(cast_seq)
    } else {
        None
    };
    if let Some(seq) = cast_seq {
        world.spawn_cast_burst_effects(key, decoded.skill_id, seq);
    }
}

/// Applies player state flags word (entity flags, sex override, and alternate part-slot bit).
///
/// Visual reconciliation is pull-based in `WorldRenderBridge::reconcile_active_entities`
/// (no push callbacks needed). `hidden_by_state_flag` (`0x1000`, `KNpc+0x3a18`) is an
/// alternate part-slot selector (`0x005f1cc0`, `U-8-3`, `TODO(FEAT-14-EQUIP)`), not a visibility cull bit.
fn apply_player_state_flags(entity: &mut WorldEntity, flags: u16) {
    set_flag(&mut entity.entity_flags, 0x4, flags & 0x0002 != 0);
    entity.set_run_mode(flags & 0x0004 != 0);
    if entity.kind == NpcKind::Player {
        entity.set_riding(flags & 0x0008 != 0);
    }
    // Flag 0x2000; reconciled pull-based by WorldRenderBridge::reconcile_active_entities.
    set_flag(&mut entity.entity_flags, 0x2000, flags & 0x0010 != 0);
    set_flag(&mut entity.entity_flags, 0x800, flags & 0x0020 != 0);
    set_flag(&mut entity.entity_flags, 0x4000, flags & 0x0040 != 0);
    set_flag(&mut entity.entity_flags, 0x20, flags & 0x0080 != 0);
    // Flag 0x8; reconciled pull-based by WorldRenderBridge::reconcile_active_entities.
    set_flag(&mut entity.entity_flags, 0x8, flags & 0x0100 != 0);
    set_flag(&mut entity.entity_flags, 0x40, flags & 0x0200 != 0);
    set_flag(&mut entity.entity_flags, 0x200000, flags & 0x0400 != 0);
    set_flag(&mut entity.entity_flags, 0x800000, flags & 0x0800 != 0);
    set_flag(&mut entity.entity_flags, 0x8000, flags & 0x2000 != 0);
    set_flag(&mut entity.entity_flags, 0x20000000, flags & 0x4000 != 0);
    // Bit 0x0001 overrides sex: 1 = male, 2 = female.
    let flag_sex = if flags & 0x0001 != 0 {
        u8::from(RoleSex::Male)
    } else {
        u8::from(RoleSex::Female)
    };
    if entity.sex != flag_sex {
        tracing::debug!(
            player_id = entity.dw_id,
            raw_sex = entity.sex,
            flag_sex,
            "0x23 +0x3d bit 0x1 overrides the +0x07 sex byte"
        );
        entity.sex = flag_sex;
    }
    if entity.kind == NpcKind::Player {
        // Bit 0x1000 alternate part-slot selector (KNpc+0x3a18, 0x005f1cc0, U-8-3, TODO(FEAT-14-EQUIP)).
        entity.hidden_by_state_flag = flags & 0x1000 != 0;
    }
}

fn apply_player_normal_world_attrs(
    world: &mut WorldState,
    key: EntityKey,
    p: &S2cPlayerNormalSync,
) {
    // See docs/evidence/world-entity-sync-fsm-and-tables-parity.md §2.1.
    world.set_entity_attr(key, 0x38b0, i32::from(p.field_2f as i16));
    world.set_entity_attr(key, 0x38c4, i32::from(p.field_33 as i16));
    world.set_entity_attr(key, 0x38cc, p.stat_f9 as i32);
    world.set_entity_attr(key, 0x38d4, p.stat_101 as i32);
    world.set_entity_attr(key, 0x38d8, p.stat_109 as i32);
    world.set_global_feature_flags(p.feature_flags);
}

/// Copies decoded player sync fields onto an existing local entity.
///
/// Updates sex, figure, camp, names, and life. Preserves title from `0x24`.
/// Mirrors attribute payloads and tail stats into `player_normal_sync_mirror`.
fn apply_player_fields(entity: &mut WorldEntity, p: &S2cPlayerNormalSync) {
    entity.kind = NpcKind::Player;
    entity.level = u16::from(p.level);
    entity.sex = p.sex;
    entity.figure = p.figure;
    entity.camp = p.camp;
    entity.route = p.camp;
    entity.current_camp = current_camp_from_camp(p.camp);
    // Non-empty display name updates entity name; empty preserves existing.
    if !p.name.is_empty() {
        entity.name.clone_from(&p.name);
    }
    // Stall and secondary names are copied; title is preserved from 0x24.
    entity.stall_name.clone_from(&p.stall_name);
    entity.secondary_name.clone_from(&p.secondary_name);
    entity.tong_name.clone_from(&p.tong_name);
    entity.tong_title.clone_from(&p.tong_title);
    entity.life_percent = player_life_percent(p);
    // Apply state flags (overrides sex if bit 0x1 set).
    apply_player_state_flags(entity, p.state_flags);
    // Refresh authoritative +0x210, +0x25c, +0x260, and +0x264; preserve +0x211/+0x212 from 0x24/0x34.
    entity.relation_byte_210 = Some(p.aux_0c as i8);
    entity.tong_name_id = Some(p.tong_name_id);
    entity.tong_figure = p.tong_field;
    entity.tong_flag = p.tong_flag;
    // Attribute payloads and stat tail copied to mirror.
    entity.player_normal_sync_mirror = player_normal_sync_mirror_from(p);
    let initial_stats = initial_stats_from_player_sync(p);
    entity.stat_sync.confirmed_base = initial_stats;
    if entity.stat_sync.effective == [0; 5] {
        entity.stat_sync.effective = initial_stats;
    }
    entity.stat_sync.unspent_stat_points.get_or_insert(0);
    apply_player_vital_sync(&mut entity.vital_sync, p);
}

fn vital_sync_from_player_sync(p: &S2cPlayerNormalSync) -> LocalVitalSync {
    let mut vital = LocalVitalSync::default();
    apply_player_vital_sync(&mut vital, p);
    vital
}

fn apply_player_vital_sync(vital: &mut LocalVitalSync, p: &S2cPlayerNormalSync) {
    vital.life = Some(p.life as i32);
    vital.max_life = Some(p.field_1f as i32);
    vital.mana = Some(p.mana as i32);
    vital.max_mana = Some(p.field_27 as i32);
    vital.stamina = Some(p.attr_11_raw as i16);
}

fn initial_stats_from_player_sync(p: &S2cPlayerNormalSync) -> [i32; 5] {
    [
        i32::from(p.stat_15),
        i32::from(p.stat_17),
        i32::from(p.stat_19),
        i32::from(p.stat_1b),
        i32::from(p.stat_1d),
    ]
}

/// Builds the player normal sync tail mirror from decoded packet fields.
///
/// Net values of sequential writes (stat_101 and stat_109) are stored.
fn player_normal_sync_mirror_from(p: &S2cPlayerNormalSync) -> PlayerNormalSyncMirror {
    PlayerNormalSyncMirror {
        attr_2_payload: p.bag_silver as u32,
        attr_3_payload: p.storage_silver as u32,
        feature_flags: p.feature_flags,
        player_word_ee: p.player_word_ee,
        anti_addiction: p.anti_addiction,
        stat_f9: p.stat_f9,
        stat_d4: p.stat_101,
        stat_d8: p.stat_109,
        experience: (u64::from(p.exp_high) << 32) | u64::from(p.exp_low),
    }
}

/// Computes life percentage (0..=100) from player life and max life.
fn player_life_percent(p: &S2cPlayerNormalSync) -> u8 {
    if p.field_1f == 0 {
        return 100;
    }
    ((u64::from(p.life) * 100) / u64::from(p.field_1f)).min(100) as u8
}

/// Converts the wire paperdoll block into [`EntityEquipment`].
fn equipment_from_raw(raw: &NpcNormalEquipRaw) -> EntityEquipment {
    let s = raw.slots_19_21;
    let ids = PlayerEquipmentIds {
        head: s[0],
        coat_head: s[1],
        body: s[2],
        coat_body: s[3],
        weapon: if s[4] > 0 { s[4] & 0x1ff } else { 0 },
        weapon_hand_mode: raw.equip_byte_27,
        leg: raw.equip_word_28,
        coat_leg: raw.equip_word_2a,
        horse: raw.equip_word_2c.max(0),
        show_coat: true, // U-22-33B-1
    };
    EntityEquipment {
        slots_19_21: raw.slots_19_21,
        packed_23: raw.packed_23,
        param_25: raw.param_25,
        equip_byte_27: raw.equip_byte_27,
        equip_word_28: raw.equip_word_28,
        equip_word_2a: raw.equip_word_2a,
        equip_word_2c: raw.equip_word_2c,
        extra_slots: raw.extra_slots,
        is_riding: ids.horse > 0,
        ids,
    }
}

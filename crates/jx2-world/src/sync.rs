//! World entity network synchronization (`0x22..0x2a`, `0x40`, `0x6d`, `0x7e`).
//!
//! Consumes the typed [`ServerPacket`]s decoded by `jx2-protocol` (Task-11-04) and
//! mutates [`WorldState`]/`KSubWorld`. Every behaviour below is grounded in the
//! Kingsoft 2021 client handlers (`z_unpacked.exe`) and the server packers
//! (`SO2GameSvrD_unpacked.bin`); the evidence is collected in
//! `docs/tasks/FEAT-11/RE-FINDINGS.md` §3 and summarized per handler here.
//!
//! Deliberate deviations from the original client are marked with `Deviation:`.

use std::collections::HashMap;

use jx2_protocol::dispatcher::ServerPacket;
use jx2_protocol::npc::{
    initial_doing_from_state_byte, C2sNpcRequest, NpcCommandKind, NpcMinFlags, NpcNormalEquipRaw,
    S2cNpcCommandSync, S2cNpcDeathSync, S2cNpcMedSync, S2cNpcMinSync, S2cNpcNormalSync,
    S2cNpcPosMinSync, S2cNpcRemoveSync, S2cNpcSecondarySync, S2cNpcSyncWithoutPos, S2cSyncWorld,
};
use jx2_protocol::player::S2cPlayerNormalSync;
use jx2_render::coords::{mps_to_map, WorldMpsCoord};

use crate::entity::{EntityEquipment, EntityKey, FiveElementSeries, NpcKind, WorldEntity};
use crate::error::WorldError;
use crate::fsm::{NpcCommand, NpcDoing};
use crate::movement::dir64_from_delta;
use crate::world::WorldState;

/// Design cooldown between two unknown-entity recovery requests for the same ID.
///
/// TODO(FEAT-11-05D): the client throttles through a timestamp cache
/// (`0xA64E4C` / `[+0x36d2d0]`), not through a proven `18`-tick interval; this constant is a
/// deliberate design approximation.
pub const REQUEST_COOLDOWN_TICKS: u64 = 18;

/// Maximum local entity count at which the client still issues `0x26` sub-opcode `0`
/// recovery requests (`cmp eax, 0xfe` at `VA 0x004e5011`).
pub const MAX_REQUESTED_ENTITY_COUNT: usize = 254;

/// Simulation ticks per second used by `0x40` `duration_s * 18`
/// (`VA 0x004e553d imul edx,edx,0x12`).
pub const TICKS_PER_SECOND: u32 = 18;

/// Counters describing how many entity-sync packets were applied.
#[derive(Debug, Default, Clone, Copy)]
pub struct SyncStats {
    pub spawned: u64,
    pub removed: u64,
    pub updated: u64,
    pub unknown_requests: u64,
    pub dropped_unknown_requests: u64,
    /// `0x26`/`0x27`/`0x40` sub-values that are decoded but intentionally not applied.
    pub unhandled_subcommands: u64,
}

/// Applies decoded S2C entity-sync packets to a [`WorldState`].
pub struct WorldSyncHandler {
    pending_requests: Vec<C2sNpcRequest>,
    request_cooldowns: HashMap<u32, u64>,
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
            request_cooldowns: HashMap::new(),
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
        match packet {
            ServerPacket::SyncWorld(p) => self.on_sync_world(world, p),
            ServerPacket::PlayerNormalSync(p) => self.on_player_normal_sync(world, p),
            ServerPacket::NpcNormalSync(p) => self.on_npc_normal_sync(world, p),
            ServerPacket::NpcPosMinSync(p) => self.on_npc_pos_min_sync(world, p, current_tick),
            ServerPacket::NpcMinSync(p) => self.on_npc_min_sync(world, p, current_tick),
            ServerPacket::NpcMedSync(p) => self.on_npc_med_sync(world, p),
            ServerPacket::NpcSyncWithoutPos(p) => self.on_npc_sync_without_pos(world, p),
            ServerPacket::NpcSecondarySync(p) => self.on_npc_secondary_sync(world, p),
            ServerPacket::NpcCommandSync(p) => self.on_npc_command_sync(world, p),
            ServerPacket::NpcRemoveSync(p) => self.on_npc_remove_sync(world, p),
            ServerPacket::NpcDeathSync(p) => self.on_npc_death_sync(world, p),
            _ => {}
        }
    }

    /// Returns and clears the queued `C2S 0x26` sub-opcode `0` recovery requests.
    pub fn drain_outbound_requests(&mut self) -> Vec<C2sNpcRequest> {
        std::mem::take(&mut self.pending_requests)
    }

    /// `0x22` `S2C_SyncWorld` (`VA 0x004e2830`): `FUN_00494430` removes every NPC first,
    /// then `LoadMap` (`0x005541f0`) switches the map, then the weather is stored.
    fn on_sync_world(&mut self, world: &mut WorldState, p: &S2cSyncWorld) {
        world.sync_world(p.subworld_id, p.region_id, p.weather);
    }

    /// `0x23` `S2C_PlayerNormalSync` (`VA 0x004e2a90`): creates/binds the singleton local
    /// `Player`. The handler never calls `SetMpsPos`, so the entity stays at the default
    /// `MapCellCoord` (region `(0,0)`, cell `(0,0)`) until the first `0x25`.
    fn on_player_normal_sync(&mut self, world: &mut WorldState, p: &S2cPlayerNormalSync) {
        if let Some(key) = world.local_player {
            if let Some(entity) = world.get_mut(key) {
                apply_player_fields(entity, p);
                self.stats.updated += 1;
                return;
            }
            world.local_player = None;
        }

        if let Some(key) = world.get_by_dw_id(p.player_id) {
            // A remote player entity may already exist from `0x24`; bind it and refresh the
            // singleton `Player` fields instead of spawning a duplicate.
            if world.set_local_player(key) {
                if let Some(entity) = world.get_mut(key) {
                    apply_player_fields(entity, p);
                }
                self.stats.updated += 1;
            }
            return;
        }

        let entity = WorldEntity {
            key: EntityKey::default(),
            dw_id: p.player_id,
            template_id: 0,
            level: u16::from(p.level),
            kind: NpcKind::Player,
            series: FiveElementSeries::from_raw(p.series as i32),
            camp: p.camp,
            current_camp: p.camp,
            name: p.name.clone(),
            title: p.title.clone(),
            tong_name: p.tong_name.clone(),
            tong_title: p.tong_title.clone(),
            stall_name: String::new(),
            npc_res_type: String::new(),
            walk_speed: world.templates.player_walk_speed,
            run_speed: world.templates.player_run_speed,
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
            target_mps: None,
            spatial: Default::default(),
            region_slot: None,
            last_active_tick: None,
            entity_flags: 0,
            attr_c1: 0,
            duration_ticks: 0,
            min_flags: NpcMinFlags::default(),
        };

        match world.spawn_entity(entity) {
            Ok(key) => {
                world.set_local_player(key);
                self.stats.spawned += 1;
            }
            Err(error) => {
                tracing::warn!(player_id = p.player_id, %error, "0x23 local player spawn failed");
            }
        }
    }

    /// `0x24` `S2C_NpcNormalSync` (`VA 0x004e3050`): resolves `npc_setting_idx` and applies the
    /// full spawn header (position, appearance, state, guild/stall strings).
    fn on_npc_normal_sync(&mut self, world: &mut WorldState, p: &S2cNpcNormalSync) {
        let mps = WorldMpsCoord::new_2d(p.position.mps_x as i32, p.position.mps_y as i32);

        let key = if let Some(key) = world.get_by_dw_id(p.id) {
            // Deviation: the client never searches for an existing dw_id; it unconditionally
            // calls KNpcSet::Add (0x004955b0) and would create a second NPC. Updating the
            // existing entity is a deliberate Rust-side robustness choice.
            if let Err(error) = world.set_entity_mps_pos(key, mps) {
                tracing::warn!(id = p.id, %error, "0x24 duplicate position update failed");
            }
            self.stats.updated += 1;
            key
        } else {
            match world.spawn_from_setting_idx(p.id, p.npc_setting_idx, Some((mps.x, mps.y))) {
                Ok(key) => {
                    self.stats.spawned += 1;
                    key
                }
                Err(WorldError::TemplateNotFound(template_id)) => {
                    tracing::warn!(
                        id = p.id,
                        template_id,
                        "0x24 unknown npc template; spawning provisional entity"
                    );
                    match self.spawn_provisional(world, p.id, p.npc_setting_idx, mps) {
                        Some(key) => {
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
        let Some(entity) = world.get_mut(key) else {
            return;
        };

        entity.kind = NpcKind::from_raw(i32::from(p.kind));
        entity.series = FiveElementSeries::from_raw(i32::from(p.series));
        entity.camp = p.camp;
        entity.life_percent = p.position.life_percent;
        entity.dir = p.position.dir & 0x3F;
        if !p.name.is_empty() {
            entity.name.clone_from(&p.name);
        }
        entity.title.clone_from(&p.title);
        entity.tong_name.clone_from(&p.tong_name);
        entity.tong_title.clone_from(&p.tong_title);
        entity.stall_name.clone_from(&p.stall_name);
        entity.equipment = equipment_from_raw(&p.equipment);

        // `+0x3c` indexes the 29-entry table at `0x00875200`. TODO(FEAT-11-05I): the table is
        // documented as `SendCommand` command ids, not `NpcDoing` values. For the verified
        // range (`1..=28`) the numeric identity is provisionally used as the doing state;
        // entry 27 = 30 is out of range and is counted instead of being silently collapsed to
        // Stand through `NpcDoing::from_u8`. The `command_params` (`+0x43..+0x57`) are not
        // dispatched yet because the command-id -> parameter role table is unresolved.
        match initial_doing_from_state_byte(p.state_byte) {
            None => {}
            Some(command_id) if (1..=28).contains(&command_id) => {
                entity.doing = NpcDoing::from_u8(command_id as u8);
                entity.target_mps = None;
                entity.cur_frame = 0;
                entity.total_frames = 0;
            }
            Some(command_id) => {
                // TODO(FEAT-11-05I): resolve command-id -> doing translation (entry 27 = 30).
                self.stats.unhandled_subcommands += 1;
                tracing::debug!(
                    id = p.id,
                    command_id,
                    "0x24 initial command id is outside NpcDoing"
                );
            }
        }
    }

    /// `0x25` `S2C_NpcPosMinSync` (`VA 0x004e47b0`): position/interpolation + life/dir/camp.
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
        let Some(entity) = world.get(key) else {
            return;
        };
        let current_mps = entity.mps_pos();
        let doing = entity.doing;
        // `+0x58` m_RegionIndex is `-1` when the entity is not linked into a region; our
        // `region_slot == None` is the same observable state.
        let region_gate = entity.region_slot.is_none();
        let flag_gate = entity.entity_flags & 0x10 != 0;
        let attr_gate = entity.attr_c1 & 0x8 != 0;

        let target = WorldMpsCoord::new_2d(p.position.mps_x as i32, p.position.mps_y as i32);

        // life/dir are applied only to non-local entities; `dir` additionally requires
        // m_Doing != Skill(5) and != Magic(6) (`0x004e4be2..0x004e4c0f`).
        if !is_local {
            if let Some(entity) = world.get_mut(key) {
                entity.life_percent = p.position.life_percent;
                if !matches!(entity.doing, NpcDoing::Skill | NpcDoing::Magic) {
                    entity.dir = p.position.dir & 0x3F;
                }
            }
            self.stats.updated += 1;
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
        } else if !is_local && delta > 50 && doing == NpcDoing::None {
            // The client never issues Run from `0x25`; direct Run sync stays deferred
            // (TODO(FEAT-11-05F)).
            self.send(
                world,
                key,
                NpcCommand::Walk {
                    target_mps_x: target.x,
                    target_mps_y: target.y,
                },
            );
        }

        // Sit/stand correction: `not_casting = !(m_Doing == 5 || 6)`. The client issues
        // SendCommand(8) or (9) when `is_sit != not_casting`; the 8/9 <-> sit/stand polarity
        // is unresolved, so the discrepancy is counted instead of guessed
        // (TODO(FEAT-11-05D)).
        let is_sit = p.flags1 & (1 << 4) != 0;
        let not_casting = !matches!(doing, NpcDoing::Skill | NpcDoing::Magic);
        if is_sit != not_casting {
            self.stats.unhandled_subcommands += 1;
        }

        // Camp (`flags1 & 0x7` -> attribute 0x9b) is applied after the movement block
        // (`0x004e4e9d..0x004e4eb8`).
        if let Some(entity) = world.get_mut(key) {
            entity.camp = (p.flags1 & 0x7) as u8;
        }
    }

    /// `0x6d` `S2C_NpcMinSync` (`VA 0x004e4270`): state-only, never touches position.
    fn on_npc_min_sync(&mut self, world: &mut WorldState, p: &S2cNpcMinSync, current_tick: u64) {
        let Some(key) = world.get_by_dw_id(p.id) else {
            self.queue_request(world, p.id, current_tick);
            return;
        };
        if let Some(entity) = world.get_mut(key) {
            entity.life_percent = p.life_percent;
            entity.dir = p.dir & 0x3F;
            // TODO(FEAT-11-05D): `camp_raw` is deliberately not written to `WorldEntity.camp`.
            // The client applies it through 0x4abb50/0x4abb70, but the target attribute is not
            // confirmed to be KNpc::m_Camp; this is a documented deviation, not a client gap.
            entity.min_flags = p.flags;
        }
        self.stats.updated += 1;
    }

    /// `0x7e` `S2C_NpcMedSync` (`VA 0x004e5640`): position + life + dir, provisional spawn when
    /// the entity is unknown. Aux fields stay opaque (`TODO(FEAT-11-05C)`).
    fn on_npc_med_sync(&mut self, world: &mut WorldState, p: &S2cNpcMedSync) {
        let mps = WorldMpsCoord::new_2d(p.mps_x as i32, p.mps_y as i32);
        let key = if let Some(key) = world.get_by_dw_id(p.id) {
            if let Err(error) = world.set_entity_mps_pos(key, mps) {
                tracing::warn!(id = p.id, %error, "0x7e position update rejected");
            }
            key
        } else {
            let Some(key) = self.spawn_provisional(world, p.id, 0, mps) else {
                return;
            };
            self.stats.spawned += 1;
            key
        };

        if let Some(entity) = world.get_mut(key) {
            entity.life_percent = p.life_percent;
            entity.dir = p.dir & 0x3F;
        }
        self.stats.updated += 1;
    }

    /// `0x40` `S2C_NpcSyncWithoutPos` (`VA 0x004e54f0`): provisional spawn / transient lifetime.
    fn on_npc_sync_without_pos(&mut self, world: &mut WorldState, p: &S2cNpcSyncWithoutPos) {
        let duration_ticks = u32::from(p.duration_s) * TICKS_PER_SECOND;

        let key = if let Some(key) = world.get_by_dw_id(p.id) {
            // Known entities never receive a position write from `0x40`.
            key
        } else {
            let mps = WorldMpsCoord::new_2d(p.mps_x as i32, p.mps_y as i32);
            match world.spawn_from_setting_idx(p.id, p.npc_setting_idx, Some((mps.x, mps.y))) {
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
                    match self.spawn_provisional(world, p.id, p.npc_setting_idx, mps) {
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
            }
        };

        if let Some(entity) = world.get_mut(key) {
            entity.life_percent = p.life_percent;
            entity.duration_ticks = duration_ticks;
            // TODO(FEAT-11-05B): `state_raw` (`+0x11..+0x18`) state words remain unmapped.
        }
        self.stats.updated += 1;
    }

    /// `0x27` `S2C_NpcSecondarySync` (`VA 0x004e5270`).
    ///
    /// The local player ignores the packet when `flag == 0`. `9` faces `param1` and `0x0e`
    /// performs a forced position move; every other state (including the out-of-range `0x17`)
    /// is counted without applying anything (`TODO(FEAT-11-05H)`).
    fn on_npc_secondary_sync(&mut self, world: &mut WorldState, p: &S2cNpcSecondarySync) {
        let Some(key) = world.get_by_dw_id(p.id) else {
            return;
        };
        if world.local_player == Some(key) && p.flag == 0 {
            return;
        }

        match p.cmd_state {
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
            0x0e => {
                let mps = WorldMpsCoord::new_2d(p.param1, p.param2);
                match world.set_entity_mps_pos(key, mps) {
                    Ok(()) => self.stats.updated += 1,
                    Err(error) => {
                        tracing::warn!(id = p.id, %error, "0x27 forced move rejected");
                    }
                }
            }
            _ => {
                // TODO(FEAT-11-05H): cmd_state 1..=0x14 semantics beyond 9 and 0x0e.
                self.stats.unhandled_subcommands += 1;
            }
        }
    }

    /// `0x26` `S2C_NpcCommandSync` (`VA 0x004e50e0`).
    ///
    /// Only the evidenced command kinds are mapped (`2` Walk, `3`/`0x19` Skill,
    /// `1` Stand, `5` + `param1 == -1` skill encoding); every other value is counted
    /// (`TODO(FEAT-11-05G)`). Parameters are command-specific, not blanket MPS targets.
    fn on_npc_command_sync(&mut self, world: &mut WorldState, p: &S2cNpcCommandSync) {
        let Some(key) = world.get_by_dw_id(p.npc_id) else {
            return;
        };

        match p.cmd_kind {
            NpcCommandKind::Stand => {
                self.send(world, key, NpcCommand::Stand);
            }
            NpcCommandKind::WalkOrRun => {
                self.send(
                    world,
                    key,
                    NpcCommand::Walk {
                        target_mps_x: p.param_x,
                        target_mps_y: p.param_y,
                    },
                );
            }
            NpcCommandKind::DoSkill | NpcCommandKind::CastSkill2 => {
                // TODO(FEAT-11-05G): the exact role of the two extra `+0x17`/`+0x1b`
                // parameters is not fully evidenced; they are treated as skill id/level and
                // `param_x`/`param_y` as the target.
                let (skill_id, skill_level) = match p.skill_params {
                    Some((id, level)) => {
                        ((id as u32 & 0xFFFF) as u16, ((level as u32) & 0xFF) as u8)
                    }
                    None => (
                        (p.param_z as u32 & 0xFFFF) as u16,
                        ((p.param_z as u32 >> 24) & 0xFF) as u8,
                    ),
                };
                self.send(
                    world,
                    key,
                    NpcCommand::Skill {
                        skill_id,
                        skill_level,
                        target_x: p.param_x,
                        target_y: p.param_y,
                        frames: None,
                    },
                );
            }
            NpcCommandKind::Sit if p.param_x == -1 => {
                // Command 5 with param1 == -1 is a skill encoding: the client calls
                // 0x51a6a0(1, param3 & 0xffff, (param3 >> 24) & 0xff) and rewrites the
                // command to 3. There is no movement target, so keep the current facing.
                let packed = p.param_z as u32;
                let current = world
                    .get(key)
                    .map_or_else(|| WorldMpsCoord::new_2d(0, 0), WorldEntity::mps_pos);
                let previous_dir = world.get(key).map_or(0, |entity| entity.dir);
                let applied = self.send(
                    world,
                    key,
                    NpcCommand::Skill {
                        skill_id: (packed & 0xFFFF) as u16,
                        skill_level: ((packed >> 24) & 0xFF) as u8,
                        target_x: current.x,
                        target_y: current.y,
                        frames: None,
                    },
                );
                if applied {
                    if let Some(entity) = world.get_mut(key) {
                        entity.dir = previous_dir;
                    }
                }
            }
            _ => {
                self.stats.unhandled_subcommands += 1;
            }
        }
    }

    /// `0x2a` `S2C_NpcDeathSync` (`VA 0x004e5480`): triggers `SendCommand(DO_DEATH)` and keeps
    /// the entity alive until `0x29`.
    fn on_npc_death_sync(&mut self, world: &mut WorldState, p: &S2cNpcDeathSync) {
        let Some(key) = world.get_by_dw_id(p.id) else {
            return;
        };
        if let Ok(true) = world.send_command(key, NpcCommand::Death { frames: None }) {
            self.stats.updated += 1;
        }
    }

    /// `0x29` `S2C_NpcRemoveSync` (`VA 0x004e5300`): removes remote entities only.
    fn on_npc_remove_sync(&mut self, world: &mut WorldState, p: &S2cNpcRemoveSync) {
        if world.remove_remote_by_dw_id(p.id).is_some() {
            self.stats.removed += 1;
        }
    }

    /// Dispatches an FSM command and counts accepted applications.
    fn send(&mut self, world: &mut WorldState, key: EntityKey, command: NpcCommand) -> bool {
        match world.send_command(key, command) {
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

    /// Spawns a provisional entity that has no usable `npcs.txt` template
    /// (`0x24`/`0x40` `TemplateNotFound`, or `0x7e` which carries no `npc_setting_idx`).
    fn spawn_provisional(
        &mut self,
        world: &mut WorldState,
        dw_id: u32,
        setting_idx: u32,
        mps: WorldMpsCoord,
    ) -> Option<EntityKey> {
        let entity = WorldEntity {
            key: EntityKey::default(),
            dw_id,
            template_id: (setting_idx >> 16) as u16,
            level: (setting_idx & 0xFFFF) as u16,
            kind: NpcKind::Unknown,
            series: FiveElementSeries::Unknown,
            camp: 0,
            current_camp: 0,
            name: String::new(),
            title: String::new(),
            tong_name: String::new(),
            tong_title: String::new(),
            stall_name: String::new(),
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
            target_mps: None,
            spatial: mps_to_map(mps),
            region_slot: None,
            last_active_tick: None,
            entity_flags: 0,
            attr_c1: 0,
            duration_ticks: 0,
            min_flags: NpcMinFlags::default(),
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

/// Copies the `0x23` `Player` fields onto an existing local entity.
fn apply_player_fields(entity: &mut WorldEntity, p: &S2cPlayerNormalSync) {
    entity.kind = NpcKind::Player;
    entity.level = u16::from(p.level);
    entity.series = FiveElementSeries::from_raw(p.series as i32);
    entity.camp = p.camp;
    if !p.name.is_empty() {
        entity.name.clone_from(&p.name);
    }
    entity.title.clone_from(&p.title);
    entity.tong_name.clone_from(&p.tong_name);
    entity.tong_title.clone_from(&p.tong_title);
}

/// Converts the `0x24` wire paperdoll block (`+0x19..+0x3a`) into [`EntityEquipment`].
fn equipment_from_raw(raw: &NpcNormalEquipRaw) -> EntityEquipment {
    EntityEquipment {
        slots_19_21: raw.slots_19_21,
        packed_23: raw.packed_23,
        param_25: raw.param_25,
        equip_byte_27: raw.equip_byte_27,
        equip_word_28: raw.equip_word_28,
        equip_word_2a: raw.equip_word_2a,
        equip_word_2c: raw.equip_word_2c,
        extra_slots: raw.extra_slots,
        // TODO(FEAT-11-05A): mount/riding flag mapping is not verified in `+0x19..+0x3a`.
        is_riding: false,
    }
}

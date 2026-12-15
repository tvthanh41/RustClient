use std::collections::HashMap;

use jx2_nav::{
    dir64_cos_q10, dir64_from_delta, dir64_sin_q10, BarrierResult, EntityOccupancyQuery,
    ObstacleGrid,
};
use jx2_protocol::{MissileSyncPhase, S2cMissileSync};
use jx2_render::coords::{
    map_to_mps, mps_to_map, MapCellCoord, WorldMpsCoord, CELL_MPS_SIZE, REGION_CELL_HEIGHT,
    REGION_CELL_WIDTH, SUBCELL_FIXED_SCALE,
};
use jx2_render::map_data::ObstacleKind;
use slotmap::SlotMap;

use crate::data::{MissileDef, MissileTable, SkillCombatRow, SkillLevelData, SkillTable};
use crate::LocalSkillRoster;

const CELL_FIXED_SCALE: i32 = CELL_MPS_SIZE * SUBCELL_FIXED_SCALE;
const SUBSTEP_MPS: i32 = 10;

slotmap::new_key_type! {
    /// Generational key identifying an active missile slot in [`MissileEngine`].
    pub struct MissileKey;
}

/// Lifecycle phase of an active missile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MissilePhase {
    Wait = 0,
    Fly = 1,
    Collision = 2,
    Vanish = 3,
}

impl From<MissileSyncPhase> for MissilePhase {
    #[inline]
    fn from(phase: MissileSyncPhase) -> Self {
        match phase {
            MissileSyncPhase::Fly => Self::Fly,
            MissileSyncPhase::Collision => Self::Collision,
            MissileSyncPhase::Vanish => Self::Vanish,
        }
    }
}

/// Terminal missile phase SFX event emitted once per phase entry (`0x005e9f93` / `0x005ea2e5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissilePhaseSfxEvent {
    pub def_id: u16,
    pub phase: MissilePhase,
    pub world_mps: (i32, i32),
    pub height: i32,
    pub dir: u8,
    pub move_kind: i32,
    pub crit: bool,
}

/// Chained child-skill spawn request emitted on missile `Collision` (`0x005e9f4b..0x005e9f7d`),
/// `Vanish` (`0x005ea290..0x005ea2c5`), or periodic `OnFly` / `Type == 4` (`0x005e8a20..0x005e8b42`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissileChainedSkillEvent {
    pub skill_id: u16,
    pub skill_level: u8,
    pub launcher_dw_id: u32,
    pub dir: u8,
    pub spatial: MapCellCoord,
    pub chain_depth: u8,
}

/// Lua `SKILL_LEVEL_MISSLE_ATTRIB` & `skill_valid_object` overrides (`0x0059a368..0x0059a635`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SkillMissileOverrides {
    pub life_time_override: Option<i32>,
    pub height_override: Option<i32>,
    pub speed_override: Option<i32>,
    pub z_speed_override: Option<i32>,
    pub z_acceleration_override: Option<i32>,
    pub collid_range_w_override: Option<i32>,
    pub collid_range_h_override: Option<i32>,
    pub damage_range_w_override: Option<i32>,
    pub damage_range_h_override: Option<i32>,
    pub param1_override: Option<i32>,
    pub param2_override: Option<i32>,
    pub move_kind_override: Option<i32>,
    pub valid_object_override: Option<i32>,
    pub vanish_after_collide: Option<bool>,
    pub damage_interval: i32,
    pub collide_skill_id: u16,
    pub vanish_skill_id: u16,
    /// `missle_fly_timing_skill_id` (`0x4b`) & `missle_fly_timing_cycle` (`0x4c`) (`0x005e8a75..0x005e8ab2`).
    pub onfly_skill_id: u16,
    pub onfly_interval: i32,
}

impl SkillMissileOverrides {
    /// Extracts missile attribute overrides from resolved Lua `SkillLevelData`.
    /// See docs/evidence/skill-vfx-systemic-remediation-audit.md.
    #[must_use]
    pub fn from_level_data(level_data: Option<&SkillLevelData>) -> Self {
        let attr = |key: &str| level_data.and_then(|d| d.attr_value(key));
        let skill_id_attr = |key: &str| {
            attr(key)
                .and_then(|v| (v > 0).then(|| u16::try_from(v).unwrap_or(0)))
                .unwrap_or(0)
        };
        Self {
            life_time_override: attr("missle_life_time"),
            height_override: attr("missle_height"),
            speed_override: attr("missle_speed"),
            z_speed_override: attr("missle_z_speed"),
            z_acceleration_override: attr("missle_z_acceleration"),
            collid_range_w_override: attr("missle_collide_range_w"),
            collid_range_h_override: attr("missle_collide_range_h"),
            damage_range_w_override: attr("missle_damage_range_w"),
            damage_range_h_override: attr("missle_damage_range_h"),
            param1_override: attr("missle_param1"),
            param2_override: attr("missle_param2"),
            move_kind_override: attr("missle_move_kind"),
            valid_object_override: attr("skill_valid_object"),
            // Legacy `0x0059a8c3..0x0059a8e4` & `0x005ea1f6..0x005ea223`: `> 0` persists/pierces, `<= 0` or absent vanishes.
            vanish_after_collide: attr("missle_vanish_after_collide").map(|v| v <= 0),
            damage_interval: attr("missle_damage_interval").unwrap_or(0).max(0),
            collide_skill_id: skill_id_attr("missle_collide_skill_id"),
            vanish_skill_id: skill_id_attr("missle_vanish_skill_id"),
            onfly_skill_id: skill_id_attr("missle_fly_timing_skill_id"),
            onfly_interval: attr("missle_fly_timing_cycle").unwrap_or(0).max(0),
        }
    }
}

/// Piercing collision hit emitted when a persisting missile hits an entity while staying in `Fly`
/// (`!vanish_after_collide`, `0x005e9fe0..0x005ea220`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissilePierceHitEvent {
    pub skill_id: u16,
    pub launcher_dw_id: u32,
    pub hit_spatial: MapCellCoord,
}

/// Runtime state for a single active missile instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveMissile {
    pub net_id: Option<u32>,
    /// Owning NPC `dw_id` for `S2C 0x7e` linked missiles (`[missile+0x54..+0x58]`).
    pub linked_npc_id: Option<u32>,
    pub def_id: u16,
    pub missile_type: i32,
    pub move_kind: i32,
    pub skill_id: u16,
    pub skill_level: u8,
    pub launcher_dw_id: u32,
    pub target_dw_id: Option<u32>,
    pub phase: MissilePhase,
    pub phase_start_tick: u64,
    pub terminal_sfx_emitted_phase: Option<MissilePhase>,
    pub wait_ticks: i32,
    pub age: i32,
    pub lifetime: i32,
    pub dir: u8,
    pub speed: i32,
    pub height: i32,
    pub z_speed: i8,
    pub z_acceleration: i8,
    pub param1: i32,
    pub param2: i32,
    pub auto_explode: bool,
    pub collid_range_w: u16,
    pub collid_range_h: u16,
    pub damage_range_w: u16,
    pub damage_range_h: u16,
    pub damage_num_limit: i32,
    pub damage_hit_count: i32,
    pub valid_object: u32,
    pub vanish_after_collide: bool,
    pub damage_interval: i32,
    pub collide_skill_id: u16,
    pub vanish_skill_id: u16,
    pub onfly_skill_id: u16,
    pub onfly_interval: i32,
    pub missle_reference_frame: i32,
    pub missle_relative_pos_type: i32,
    pub follow_launcher: bool,
    pub missle_stop_when_move: bool,
    pub initial_launcher_mps: (i32, i32),
    pub origin_mps: (i32, i32),
    pub rel_offset_x_fixed: i32,
    pub rel_offset_y_fixed: i32,
    pub launcher_mounted: bool,
    pub last_damage_tick: Option<i32>,
    pub chain_depth: u8,
    pub spatial: MapCellCoord,
    pub last_sync_tick: u64,
}

/// Parameters supplied when spawning a missile into [`MissileEngine`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MissileSpawnParams {
    pub net_id: Option<u32>,
    pub linked_npc_id: Option<u32>,
    pub skill_id: u16,
    pub skill_level: u8,
    pub launcher_dw_id: u32,
    pub target_dw_id: Option<u32>,
    pub wait_ticks: i32,
    pub dir: u8,
    pub valid_object: u32,
    pub life_time_override: Option<i32>,
    pub height_override: Option<i32>,
    pub speed_override: Option<i32>,
    pub z_speed_override: Option<i32>,
    pub z_acceleration_override: Option<i32>,
    pub collid_range_w_override: Option<i32>,
    pub collid_range_h_override: Option<i32>,
    pub param1_override: Option<i32>,
    pub param2_override: Option<i32>,
    pub move_kind_override: Option<i32>,
    pub valid_object_override: Option<i32>,
    pub vanish_after_collide: Option<bool>,
    pub damage_interval: i32,
    pub collide_skill_id: u16,
    pub vanish_skill_id: u16,
    pub onfly_skill_id: u16,
    pub onfly_interval: i32,
    pub missle_reference_frame: i32,
    pub follow_launcher: bool,
    pub initial_launcher_mps: (i32, i32),
    pub launcher_mounted: bool,
    pub chain_depth: u8,
    pub spatial: MapCellCoord,
    pub last_sync_tick: u64,
    pub spawn_tick: u64,
}

/// Entity occupancy query evaluated for an active missile at its current spatial cell.
///
/// Returns the hit entity's [`MapCellCoord`] so `MissileEngine::step_tick` snaps the missile
/// onto the hit entity before entering `MissilePhase::Collision` (`0x005e9403..0x005e9471`).
pub trait MissileOccupancyQuery {
    fn find_hit_cell(&self, missile: &ActiveMissile) -> Option<MapCellCoord>;
}

impl<T: EntityOccupancyQuery + ?Sized> MissileOccupancyQuery for T {
    fn find_hit_cell(&self, missile: &ActiveMissile) -> Option<MapCellCoord> {
        (self.cell_collision(
            missile.spatial.region,
            missile.spatial.cell_x,
            missile.spatial.cell_y,
            true,
        ) != 0)
            .then_some(missile.spatial)
    }
}

/// Generational missile simulation engine and `0x2b`/`0x75` network sync state.
#[derive(Debug, Clone, Default)]
pub struct MissileEngine {
    slots: SlotMap<MissileKey, ActiveMissile>,
    by_net_id: HashMap<u32, MissileKey>,
    by_linked_npc_id: HashMap<u32, MissileKey>,
    pending_phase_sfx: Vec<MissilePhaseSfxEvent>,
    pending_chained_skills: Vec<MissileChainedSkillEvent>,
    pending_pierce_hits: Vec<MissilePierceHitEvent>,
}

impl MissileEngine {
    /// Creates an empty [`MissileEngine`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of active missiles.
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Returns `true` if there are no active missiles.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Removes all active missiles and clears network ID mappings.
    pub fn clear(&mut self) {
        self.slots.clear();
        self.by_net_id.clear();
        self.by_linked_npc_id.clear();
        self.pending_phase_sfx.clear();
        self.pending_chained_skills.clear();
        self.pending_pierce_hits.clear();
    }

    /// Drains pending terminal phase SFX events emitted by `step_tick` or `apply_s2c_sync`.
    pub fn drain_phase_sfx_events(&mut self) -> Vec<MissilePhaseSfxEvent> {
        std::mem::take(&mut self.pending_phase_sfx)
    }

    /// Drains pending chained child-skill spawn events emitted on `Collision`, `Vanish`, periodic `OnFly`, or `Type == 4` spawning.
    pub fn drain_chained_skill_events(&mut self) -> Vec<MissileChainedSkillEvent> {
        std::mem::take(&mut self.pending_chained_skills)
    }

    /// Drains pending piercing collision hit events emitted while a missile stays in `Fly`.
    pub fn drain_pierce_hit_events(&mut self) -> Vec<MissilePierceHitEvent> {
        std::mem::take(&mut self.pending_pierce_hits)
    }

    /// Returns a shared reference to the missile at `key`, if still alive.
    #[must_use]
    pub fn get(&self, key: MissileKey) -> Option<&ActiveMissile> {
        self.slots.get(key)
    }

    /// Returns a mutable reference to the missile at `key`, if still alive.
    #[must_use]
    pub fn get_mut(&mut self, key: MissileKey) -> Option<&mut ActiveMissile> {
        self.slots.get_mut(key)
    }

    /// Resolves a network missile ID to its generational key and state.
    #[must_use]
    pub fn get_by_net_id(&self, net_id: u32) -> Option<(MissileKey, &ActiveMissile)> {
        let &key = self.by_net_id.get(&net_id)?;
        self.slots.get(key).map(|m| (key, m))
    }

    /// Resolves an `S2C 0x7e` NPC-linked missile by owning NPC `dw_id` (`0x004e5a12`).
    #[must_use]
    pub fn get_by_linked_npc_id(&self, npc_dw_id: u32) -> Option<(MissileKey, &ActiveMissile)> {
        let &key = self.by_linked_npc_id.get(&npc_dw_id)?;
        self.slots.get(key).map(|m| (key, m))
    }

    /// Refreshes position/dir/`last_sync_tick` for an active linked missile without resetting
    /// `phase_start_tick` (`0x004e5a12..0x004e5a18`). Returns `false` if none is active.
    pub fn refresh_linked_npc_missile_sync(
        &mut self,
        npc_dw_id: u32,
        spatial: MapCellCoord,
        dir: u8,
        now_tick: u64,
    ) -> bool {
        let Some(&key) = self.by_linked_npc_id.get(&npc_dw_id) else {
            return false;
        };
        if let Some(missile) = self.slots.get_mut(key) {
            missile.spatial = spatial;
            missile.dir = dir & 63;
            if missile.missile_type == 1 {
                missile.last_sync_tick = now_tick;
            }
            true
        } else {
            self.by_linked_npc_id.remove(&npc_dw_id);
            false
        }
    }

    /// Removes the missile linked to `npc_dw_id` on NPC despawn or death.
    pub fn remove_by_linked_npc_id(&mut self, npc_dw_id: u32) -> bool {
        let Some(key) = self.by_linked_npc_id.remove(&npc_dw_id) else {
            return false;
        };
        if let Some(removed) = self.slots.remove(key) {
            remove_id_mapping(&mut self.by_net_id, key, removed.net_id);
            true
        } else {
            false
        }
    }

    /// Iterates over all active `(MissileKey, &ActiveMissile)` pairs.
    pub fn iter(&self) -> impl Iterator<Item = (MissileKey, &ActiveMissile)> {
        self.slots.iter()
    }

    /// Spawns a new missile from `def` and `params`, returning its generational key.
    ///
    /// Legacy anchors: `0x0059a84f`, `0x0059a867..0x0059a8b9`, `0x005e82ad`.
    pub fn spawn(&mut self, def: &MissileDef, params: MissileSpawnParams) -> MissileKey {
        let wait_ticks = if params.wait_ticks > 1 {
            params.wait_ticks - 1
        } else {
            params.wait_ticks.max(0)
        };

        let base_lifetime = params.life_time_override.unwrap_or(def.lifetime);
        let lifetime = if def.missile_type == 1 {
            i32::MAX
        } else {
            base_lifetime.saturating_add(wait_ticks)
        };

        let dir = params.dir & 63;

        let phase = if wait_ticks == 0 {
            MissilePhase::Fly
        } else {
            MissilePhase::Wait
        };

        let net_id = params.net_id.filter(|&id| id != 0);
        if let Some(id) = net_id {
            if let Some(prev_key) = self.by_net_id.remove(&id) {
                if let Some(removed) = self.slots.remove(prev_key) {
                    remove_id_mapping(&mut self.by_linked_npc_id, prev_key, removed.linked_npc_id);
                }
            }
        }

        let linked_npc_id = params.linked_npc_id.filter(|&id| id != 0);
        if let Some(id) = linked_npc_id {
            if let Some(prev_key) = self.by_linked_npc_id.remove(&id) {
                if let Some(removed) = self.slots.remove(prev_key) {
                    remove_id_mapping(&mut self.by_net_id, prev_key, removed.net_id);
                }
            }
        }

        let move_kind = params.move_kind_override.unwrap_or(def.move_kind);
        let speed = params.speed_override.unwrap_or(def.speed);
        let height = params.height_override.unwrap_or(def.height);
        let z_speed = params.z_speed_override.unwrap_or(def.z_speed) as i8;
        let z_acceleration = params.z_acceleration_override.unwrap_or(def.z_acceleration) as i8;
        let param1 = params.param1_override.unwrap_or(def.param1);
        let param2 = params.param2_override.unwrap_or(def.param2);
        let valid_object = params
            .valid_object_override
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or(params.valid_object);
        let collid_range_w = u16::try_from(
            params
                .collid_range_w_override
                .unwrap_or(def.collid_range_w)
                .max(0),
        )
        .unwrap_or(u16::MAX);
        let collid_range_h = u16::try_from(
            params
                .collid_range_h_override
                .unwrap_or(def.collid_range_h)
                .max(0),
        )
        .unwrap_or(u16::MAX);
        let damage_range_w = u16::try_from(def.damage_range_w.max(0)).unwrap_or(u16::MAX);
        let damage_range_h = u16::try_from(def.damage_range_h.max(0)).unwrap_or(u16::MAX);
        let spawn_mps = map_to_mps(&params.spatial);

        let mut missile = ActiveMissile {
            net_id,
            linked_npc_id,
            def_id: def.id,
            missile_type: def.missile_type,
            move_kind,
            skill_id: params.skill_id,
            skill_level: params.skill_level,
            launcher_dw_id: params.launcher_dw_id,
            target_dw_id: params.target_dw_id,
            phase,
            phase_start_tick: params.spawn_tick,
            terminal_sfx_emitted_phase: None,
            wait_ticks,
            age: 0,
            lifetime,
            dir,
            speed,
            height,
            z_speed,
            z_acceleration,
            param1,
            param2,
            auto_explode: def.auto_explode != 0,
            collid_range_w,
            collid_range_h,
            damage_range_w,
            damage_range_h,
            damage_num_limit: def.damage_num_limit,
            damage_hit_count: 0,
            valid_object,
            vanish_after_collide: params.vanish_after_collide.unwrap_or(true),
            damage_interval: params.damage_interval.max(0),
            collide_skill_id: params.collide_skill_id,
            vanish_skill_id: params.vanish_skill_id,
            onfly_skill_id: params.onfly_skill_id,
            onfly_interval: params.onfly_interval.max(0),
            missle_reference_frame: params.missle_reference_frame,
            missle_relative_pos_type: 0,
            follow_launcher: params.follow_launcher,
            missle_stop_when_move: false,
            initial_launcher_mps: params.initial_launcher_mps,
            origin_mps: (spawn_mps.x, spawn_mps.y),
            rel_offset_x_fixed: 0,
            rel_offset_y_fixed: 0,
            launcher_mounted: params.launcher_mounted,
            last_damage_tick: None,
            chain_depth: params.chain_depth,
            spatial: params.spatial,
            last_sync_tick: params.last_sync_tick,
        };

        if wait_ticks == 0 {
            init_fly(&mut missile, None);
        }

        let key = self.slots.insert(missile);
        if let Some(id) = net_id {
            self.by_net_id.insert(id, key);
        }
        if let Some(id) = linked_npc_id {
            self.by_linked_npc_id.insert(id, key);
        }
        key
    }

    /// Spawns a missile and applies [`SkillCombatRow`] attributes (`MoveType`, `MissleStopWhenMove`,
    /// `MissleRelativePosType`) and `SkillMissileOverrides` (`damage_range_w/h`) without altering [`MissileSpawnParams`].
    pub fn spawn_with_skill(
        &mut self,
        def: &MissileDef,
        params: MissileSpawnParams,
        row: &SkillCombatRow,
        overrides: &SkillMissileOverrides,
    ) -> MissileKey {
        let key = self.spawn(def, params);
        self.apply_skill_attrs(key, row, Some(overrides));
        key
    }

    /// Applies [`SkillCombatRow`] and optional [`SkillMissileOverrides`] onto an existing missile.
    pub fn apply_skill_attrs(
        &mut self,
        key: MissileKey,
        row: &SkillCombatRow,
        overrides: Option<&SkillMissileOverrides>,
    ) -> bool {
        let Some(missile) = self.slots.get_mut(key) else {
            return false;
        };
        missile.follow_launcher = missile.follow_launcher || row.follow_launcher();
        missile.missle_stop_when_move = row.missle_stop_when_move;
        missile.missle_relative_pos_type = row.missle_relative_pos_type;
        if let Some(ov) = overrides {
            if let Some(w) = ov.damage_range_w_override {
                missile.damage_range_w = u16::try_from(w.max(0)).unwrap_or(u16::MAX);
            }
            if let Some(h) = ov.damage_range_h_override {
                missile.damage_range_h = u16::try_from(h.max(0)).unwrap_or(u16::MAX);
            }
        }
        true
    }

    /// Sets `missle_stop_when_move` (`KSkill::GetAttr(0x20)`) on an active missile.
    pub fn set_stop_when_move(&mut self, key: MissileKey, stop_when_move: bool) -> bool {
        let Some(missile) = self.slots.get_mut(key) else {
            return false;
        };
        missile.missle_stop_when_move = stop_when_move;
        true
    }

    /// Sets `missle_relative_pos_type` (`KSkill::GetAttr(0x21)`) on an active missile.
    pub fn set_relative_pos_type(&mut self, key: MissileKey, relative_pos_type: i32) -> bool {
        let Some(missile) = self.slots.get_mut(key) else {
            return false;
        };
        missile.missle_relative_pos_type = relative_pos_type;
        true
    }

    /// Returns whether `key` still has remaining hit budget under `damage_num_limit`.
    #[must_use]
    pub fn can_apply_damage(&self, key: MissileKey) -> bool {
        let Some(missile) = self.slots.get(key) else {
            return false;
        };
        missile.damage_num_limit < 0 || missile.damage_hit_count < missile.damage_num_limit
    }

    /// Records one damage hit against `damage_num_limit`, returning `false` when exhausted.
    pub fn record_damage_hit(&mut self, key: MissileKey) -> bool {
        let Some(missile) = self.slots.get_mut(key) else {
            return false;
        };
        if missile.damage_num_limit >= 0 && missile.damage_hit_count >= missile.damage_num_limit {
            return false;
        }
        missile.damage_hit_count = missile.damage_hit_count.saturating_add(1);
        true
    }

    /// Caps a target slice by the remaining `damage_num_limit` budget and advances `damage_hit_count`.
    pub fn apply_damage_budget<'a, T>(&mut self, key: MissileKey, targets: &'a [T]) -> &'a [T] {
        let Some(missile) = self.slots.get_mut(key) else {
            return &[];
        };
        let allowed = if missile.damage_num_limit < 0 {
            targets.len()
        } else {
            let rem = (missile.damage_num_limit - missile.damage_hit_count).max(0) as usize;
            targets.len().min(rem)
        };
        missile.damage_hit_count = missile
            .damage_hit_count
            .saturating_add(i32::try_from(allowed).unwrap_or(i32::MAX));
        &targets[..allowed]
    }

    /// Computes the rectangular damage footprint cells around `key` using `damage_range_w` × `damage_range_h`
    /// (`[x - w/2 .. x + (w + w%2)/2)` × `[y - h/2 .. y + (h + h%2)/2)`, `0x005e960a`).
    #[must_use]
    pub fn damage_footprint_cells(&self, key: MissileKey) -> Vec<MapCellCoord> {
        let Some(missile) = self.slots.get(key) else {
            return Vec::new();
        };
        let w = i32::from(missile.damage_range_w);
        let h = i32::from(missile.damage_range_h);
        if w <= 0 || h <= 0 {
            return Vec::new();
        }
        let x_start = -(w / 2);
        let x_end = (w + (w & 1)) / 2;
        let y_start = -(h / 2);
        let y_end = (h + (h & 1)) / 2;
        let mut cells = Vec::with_capacity((w * h) as usize);
        for dx in x_start..x_end {
            for dy in y_start..y_end {
                let mut cell = missile.spatial;
                cell.cell_x += dx;
                cell.cell_y += dy;
                wrap_map_cell_coord(&mut cell);
                cells.push(cell);
            }
        }
        cells
    }

    /// Applies an incoming `S2C 0x2b` missile phase synchronization packet.
    ///
    /// Legacy anchors: `0x004e5b60..0x004e5d42`, `0x0059ab20`, `0x004f5610`.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_s2c_sync(
        &mut self,
        sync: &S2cMissileSync,
        table: &MissileTable,
        skills: &SkillTable,
        launcher_exists: bool,
        dir: u8,
        overrides: &SkillMissileOverrides,
        now_tick: u64,
    ) -> Option<MissileKey> {
        if !skills.is_valid_skill_level(sync.skill_id, sync.skill_level) {
            return None;
        }
        let combat_row = skills.combat_row(sync.skill_id)?;
        let def = table.get_def(combat_row.missile_id)?;

        let target_phase = MissilePhase::from(sync.phase);

        if sync.missile_id != 0 {
            if let Some(&key) = self.by_net_id.get(&sync.missile_id) {
                if let Some(missile) = self.slots.get_mut(key) {
                    if missile.missile_type == 1 {
                        missile.last_sync_tick = now_tick;
                    }
                    if missile.phase != target_phase {
                        transition_missile_phase(
                            missile,
                            target_phase,
                            now_tick,
                            &mut self.pending_phase_sfx,
                            &mut self.pending_chained_skills,
                        );
                    } else if target_phase == MissilePhase::Collision {
                        // Repeated Collision resets the .3e clock without duplicating terminal SFX (`0x0045d01a`).
                        missile.phase_start_tick = now_tick;
                    }
                    return Some(key);
                }
                self.by_net_id.remove(&sync.missile_id);
            }
        }

        if def.missile_type != 1 && !launcher_exists {
            return None;
        }

        let key = self.spawn(
            def,
            MissileSpawnParams {
                net_id: (sync.missile_id != 0).then_some(sync.missile_id),
                skill_id: sync.skill_id,
                skill_level: sync.skill_level,
                launcher_dw_id: sync.launcher_dw_id,
                target_dw_id: None,
                wait_ticks: 0,
                dir,
                valid_object: combat_row.valid_object,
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
                spatial: mps_to_map(WorldMpsCoord::new_2d(sync.mps_x, sync.mps_y)),
                last_sync_tick: if def.missile_type == 1 { now_tick } else { 0 },
                spawn_tick: now_tick,
                ..Default::default()
            },
        );

        if let Some(missile) = self.slots.get_mut(key) {
            missile.missle_relative_pos_type = combat_row.missle_relative_pos_type;
            if let Some(w) = overrides.damage_range_w_override {
                missile.damage_range_w = u16::try_from(w.max(0)).unwrap_or(u16::MAX);
            }
            if let Some(h) = overrides.damage_range_h_override {
                missile.damage_range_h = u16::try_from(h.max(0)).unwrap_or(u16::MAX);
            }
            // Keep `missle_stop_when_move` disabled when `initial_launcher_mps` is unknown on S2C sync.
            if missile.phase != target_phase {
                transition_missile_phase(
                    missile,
                    target_phase,
                    now_tick,
                    &mut self.pending_phase_sfx,
                    &mut self.pending_chained_skills,
                );
            }
        }

        Some(key)
    }

    /// Applies an incoming `S2C 0x75` explicit missile removal packet.
    ///
    /// Legacy anchor: `0x004e5d70..0x004e5dc4`, `0x004f5170`.
    pub fn apply_s2c_remove(&mut self, missile_id: u32) -> bool {
        let Some(key) = self.by_net_id.remove(&missile_id) else {
            return false;
        };
        if let Some(removed) = self.slots.remove(key) {
            remove_id_mapping(&mut self.by_linked_npc_id, key, removed.linked_npc_id);
            true
        } else {
            false
        }
    }

    /// Retires expired projectiles from the same store used for sync. Legacy anchor: 0x004f5680.
    pub fn step_tick(
        &mut self,
        loop_rate: u64,
        grid: Option<&ObstacleGrid>,
        occ: Option<&dyn MissileOccupancyQuery>,
        target_mps_fn: impl Fn(u32) -> Option<(i32, i32)>,
    ) {
        let by_net_id = &mut self.by_net_id;
        let by_linked_npc_id = &mut self.by_linked_npc_id;
        let events = &mut self.pending_phase_sfx;
        let chained_events = &mut self.pending_chained_skills;
        let pierce_hits = &mut self.pending_pierce_hits;
        self.slots.retain(|key, missile| {
            if grid.is_some_and(|g| !g.has_region(missile.spatial.region)) {
                remove_id_mapping(by_net_id, key, missile.net_id);
                remove_id_mapping(by_linked_npc_id, key, missile.linked_npc_id);
                return false;
            }

            missile.age += 1;

            match missile.phase {
                MissilePhase::Wait => {
                    if missile.age >= missile.wait_ticks {
                        if init_fly(missile, Some(&target_mps_fn)) {
                            transition_missile_phase(
                                missile,
                                MissilePhase::Fly,
                                loop_rate,
                                events,
                                chained_events,
                            );
                        } else {
                            // Forced OnVanish(bForce=1) aborts silently without VanishSFX or vanish_skill_id (`0x005e7d22..0x005ea2e5`).
                            missile.phase = MissilePhase::Vanish;
                            missile.phase_start_tick = loop_rate;
                        }
                    }
                }
                MissilePhase::Fly => {
                    if missile.age >= missile.lifetime
                        || (missile.height <= 0
                            && missile.missile_type != 1
                            && missile.missile_type != 2)
                    {
                        transition_missile_phase(
                            missile,
                            terminal_hit_phase(missile.auto_explode),
                            loop_rate,
                            events,
                            chained_events,
                        );
                        return true;
                    }

                    // KMissle::OnFly (`0x005e8622..0x005e86c7`): vanish if MissleStopWhenMove != 0 && MoveType == 0
                    // and launcher is missing or moved from initial_launcher_mps.
                    if missile.missle_stop_when_move && !missile.follow_launcher {
                        let launcher_moved_or_missing = missile.launcher_dw_id == 0
                            || target_mps_fn(missile.launcher_dw_id)
                                != Some(missile.initial_launcher_mps);
                        if launcher_moved_or_missing {
                            transition_missile_phase(
                                missile,
                                MissilePhase::Vanish,
                                loop_rate,
                                events,
                                chained_events,
                            );
                            return true;
                        }
                    }

                    if missile.z_speed != 0 {
                        missile.height = (missile.height + i32::from(missile.z_speed)).max(0);
                        missile.z_speed = missile.z_speed.wrapping_sub(missile.z_acceleration);
                    }

                    if missile.move_kind == 3
                        && missile.param1 > 0
                        && missile.age % missile.param1 == 0
                    {
                        if let Some(target_id) = missile.target_dw_id {
                            if let Some((tx, ty)) = target_mps_fn(target_id) {
                                let cur = map_to_mps(&missile.spatial);
                                let dx = tx - cur.x;
                                let dy = ty - cur.y;
                                if dx != 0 || dy != 0 {
                                    missile.dir = dir64_from_delta(dx, dy);
                                }
                            }
                        }
                    }

                    if (1..=3).contains(&missile.move_kind) {
                        let speed = missile.speed.max(0);
                        let full_steps = speed / SUBSTEP_MPS;
                        let rem_step = speed % SUBSTEP_MPS;
                        let mut stopped = false;

                        for _ in 0..full_steps {
                            if let Some(hit_phase) = check_and_step(
                                missile,
                                SUBSTEP_MPS,
                                grid,
                                occ,
                                Some(&target_mps_fn),
                                events,
                                chained_events,
                                pierce_hits,
                            ) {
                                transition_missile_phase(
                                    missile,
                                    hit_phase,
                                    loop_rate,
                                    events,
                                    chained_events,
                                );
                                stopped = true;
                                break;
                            }
                        }
                        if !stopped {
                            if let Some(hit_phase) = check_and_step(
                                missile,
                                rem_step,
                                grid,
                                occ,
                                Some(&target_mps_fn),
                                events,
                                chained_events,
                                pierce_hits,
                            ) {
                                transition_missile_phase(
                                    missile,
                                    hit_phase,
                                    loop_rate,
                                    events,
                                    chained_events,
                                );
                            }
                        }
                    } else {
                        if let Some((ox, oy)) =
                            resolve_relative_origin_mps(missile, Some(&target_mps_fn))
                        {
                            missile.spatial = mps_to_map(WorldMpsCoord::new_2d(
                                ox + (missile.rel_offset_x_fixed >> 10),
                                oy + (missile.rel_offset_y_fixed >> 10),
                            ));
                        }
                        match check_current_cell(missile, grid, occ) {
                            CellCheckOutcome::Clear => {}
                            CellCheckOutcome::Transition(hit_phase) => {
                                transition_missile_phase(
                                    missile,
                                    hit_phase,
                                    loop_rate,
                                    events,
                                    chained_events,
                                );
                            }
                            CellCheckOutcome::PierceHit(hit_spatial) => {
                                emit_pierce_collision(
                                    missile,
                                    hit_spatial,
                                    events,
                                    chained_events,
                                    pierce_hits,
                                );
                            }
                        }
                    }

                    if missile.phase == MissilePhase::Fly {
                        // Periodic OnFly child skill (`0x005e8a20..0x005e8ab2`); see docs/evidence/skill-vfx-systemic-remediation-audit.md.
                        if missile.onfly_skill_id > 0
                            && missile.onfly_interval > 0
                            && missile.age % missile.onfly_interval == 0
                        {
                            chained_events.push(MissileChainedSkillEvent {
                                skill_id: missile.onfly_skill_id,
                                skill_level: missile.skill_level,
                                launcher_dw_id: missile.launcher_dw_id,
                                dir: missile.dir,
                                spatial: missile.spatial,
                                chain_depth: missile.chain_depth.saturating_add(1),
                            });
                        }

                        // Type == 4 periodic child spawner (`0x005e8ab2..0x005e8b42`); see docs/evidence/skill-vfx-systemic-remediation-audit.md.
                        if missile.missile_type == 4
                            && missile.param1 > 0
                            && missile.age % missile.param1 == 0
                        {
                            let child_skill_id = ((missile.param2 >> 16) & 0xffff) as u16;
                            let child_skill_level = (missile.param2 & 0xffff) as u8;
                            if child_skill_id > 0 && child_skill_level > 0 {
                                chained_events.push(MissileChainedSkillEvent {
                                    skill_id: child_skill_id,
                                    skill_level: child_skill_level,
                                    launcher_dw_id: missile.launcher_dw_id,
                                    dir: missile.dir,
                                    spatial: missile.spatial,
                                    chain_depth: missile.chain_depth.saturating_add(1),
                                });
                            }
                        }
                    }
                }
                MissilePhase::Collision => {
                    transition_missile_phase(
                        missile,
                        MissilePhase::Vanish,
                        loop_rate,
                        events,
                        chained_events,
                    );
                }
                MissilePhase::Vanish => {
                    remove_id_mapping(by_net_id, key, missile.net_id);
                    remove_id_mapping(by_linked_npc_id, key, missile.linked_npc_id);
                    return false;
                }
            }

            true
        });

        // Type-1 sweep (0x004f19b2, 0x004f5680).
        if loop_rate.is_multiple_of(18) {
            self.retire_stale_type1(loop_rate);
        }
    }

    fn retire_stale_type1(&mut self, loop_rate: u64) {
        let by_net_id = &mut self.by_net_id;
        let by_linked_npc_id = &mut self.by_linked_npc_id;
        self.slots.retain(|key, missile| {
            let expired =
                missile.missile_type == 1 && loop_rate.saturating_sub(missile.last_sync_tick) > 18;
            if expired {
                remove_id_mapping(by_net_id, key, missile.net_id);
                remove_id_mapping(by_linked_npc_id, key, missile.linked_npc_id);
            }
            !expired
        });
    }
}

/// Applies legacy `KMissle::InitFly` (`0x005e7d50..0x005e84d5`); returns `false` if the target is missing.
/// See docs/evidence/skill-vfx-systemic-remediation-audit.md.
fn init_fly(
    missile: &mut ActiveMissile,
    entity_mps_fn: Option<&dyn Fn(u32) -> Option<(i32, i32)>>,
) -> bool {
    if let Some(lookup) = entity_mps_fn {
        let shift_by_launcher = |m: &mut ActiveMissile| {
            if m.launcher_dw_id != 0 {
                if let Some((lx, ly)) = lookup(m.launcher_dw_id) {
                    let dx = lx - m.initial_launcher_mps.0;
                    let dy = ly - m.initial_launcher_mps.1;
                    if dx != 0 || dy != 0 {
                        m.spatial.dx_fixed += dx * SUBCELL_FIXED_SCALE;
                        m.spatial.dy_fixed += dy * SUBCELL_FIXED_SCALE;
                        wrap_map_cell_coord(&mut m.spatial);
                    }
                }
            }
        };

        if missile.missle_reference_frame == 3 {
            shift_by_launcher(missile);
        }

        if let Some(tid) = missile.target_dw_id {
            let Some((tx, ty)) = lookup(tid) else {
                return false;
            };
            if missile.move_kind == 0 {
                missile.spatial = mps_to_map(WorldMpsCoord::new_2d(tx, ty));
            } else if missile.move_kind == 1 || missile.move_kind == 3 {
                let cur = map_to_mps(&missile.spatial);
                let dx = tx - cur.x;
                let dy = ty - cur.y;
                if dx != 0 || dy != 0 {
                    missile.dir = dir64_from_delta(dx, dy);
                }
            }
        } else if missile.follow_launcher && missile.missle_reference_frame != 3 {
            shift_by_launcher(missile);
        }
    }

    if missile.move_kind == 2 {
        missile.dir = (missile.dir + 32) & 63;
    }

    if missile.missile_type == 0 && missile.launcher_mounted {
        missile.height += 35;
    }

    true
}

#[inline]
fn transition_missile_phase(
    missile: &mut ActiveMissile,
    new_phase: MissilePhase,
    tick: u64,
    events: &mut Vec<MissilePhaseSfxEvent>,
    chained_events: &mut Vec<MissileChainedSkillEvent>,
) {
    missile.phase = new_phase;
    missile.phase_start_tick = tick;
    if matches!(new_phase, MissilePhase::Collision | MissilePhase::Vanish)
        && missile.terminal_sfx_emitted_phase != Some(new_phase)
    {
        missile.terminal_sfx_emitted_phase = Some(new_phase);
        let mps = map_to_mps(&missile.spatial);
        events.push(MissilePhaseSfxEvent {
            def_id: missile.def_id,
            phase: new_phase,
            world_mps: (mps.x, mps.y),
            height: missile.height,
            dir: missile.dir,
            move_kind: missile.move_kind,
            crit: false,
        });
        let chained_skill_id = match new_phase {
            MissilePhase::Collision => missile.collide_skill_id,
            MissilePhase::Vanish => missile.vanish_skill_id,
            _ => 0,
        };
        if chained_skill_id > 0 {
            chained_events.push(MissileChainedSkillEvent {
                skill_id: chained_skill_id,
                skill_level: missile.skill_level,
                launcher_dw_id: missile.launcher_dw_id,
                dir: missile.dir,
                spatial: missile.spatial,
                chain_depth: missile.chain_depth.saturating_add(1),
            });
        }
    }
}

/// Emits a piercing `Collision` SFX and optional chained-skill trigger while keeping the missile
/// in `Fly`, gated by `damage_interval` (`0x005e9fe0..0x005ea220`).
fn emit_pierce_collision(
    missile: &mut ActiveMissile,
    hit_spatial: MapCellCoord,
    events: &mut Vec<MissilePhaseSfxEvent>,
    chained_events: &mut Vec<MissileChainedSkillEvent>,
    pierce_hits: &mut Vec<MissilePierceHitEvent>,
) {
    if missile.damage_num_limit >= 0 && missile.damage_hit_count >= missile.damage_num_limit {
        return;
    }
    let interval = missile.damage_interval.max(1);
    if missile
        .last_damage_tick
        .is_some_and(|last| missile.age.saturating_sub(last) < interval)
    {
        return;
    }
    missile.last_damage_tick = Some(missile.age);
    missile.damage_hit_count = missile.damage_hit_count.saturating_add(1);
    pierce_hits.push(MissilePierceHitEvent {
        skill_id: missile.skill_id,
        launcher_dw_id: missile.launcher_dw_id,
        hit_spatial,
    });
    let mps = map_to_mps(&hit_spatial);
    events.push(MissilePhaseSfxEvent {
        def_id: missile.def_id,
        phase: MissilePhase::Collision,
        world_mps: (mps.x, mps.y),
        height: missile.height,
        dir: missile.dir,
        move_kind: missile.move_kind,
        crit: false,
    });
    if missile.collide_skill_id > 0 {
        chained_events.push(MissileChainedSkillEvent {
            skill_id: missile.collide_skill_id,
            skill_level: missile.skill_level,
            launcher_dw_id: missile.launcher_dw_id,
            dir: missile.dir,
            spatial: hit_spatial,
            chain_depth: missile.chain_depth.saturating_add(1),
        });
    }
}

enum CellCheckOutcome {
    Clear,
    Transition(MissilePhase),
    PierceHit(MapCellCoord),
}

#[inline]
fn remove_id_mapping(id_map: &mut HashMap<u32, MissileKey>, key: MissileKey, id: Option<u32>) {
    if let Some(id) = id {
        if id_map.get(&id) == Some(&key) {
            id_map.remove(&id);
        }
    }
}

#[inline]
fn terminal_hit_phase(auto_explode: bool) -> MissilePhase {
    if auto_explode {
        MissilePhase::Collision
    } else {
        MissilePhase::Vanish
    }
}

/// Resolves dynamic origin MPS for `MissleRelativePosType` `1..=4` (`0x005e9da0`).
fn resolve_relative_origin_mps(
    missile: &ActiveMissile,
    entity_mps_fn: Option<&dyn Fn(u32) -> Option<(i32, i32)>>,
) -> Option<(i32, i32)> {
    match missile.missle_relative_pos_type {
        1 | 3 => Some(missile.origin_mps),
        2 => (missile.launcher_dw_id != 0)
            .then(|| entity_mps_fn.and_then(|f| f(missile.launcher_dw_id)))
            .flatten()
            .or(Some(missile.origin_mps)),
        4 => missile
            .target_dw_id
            .and_then(|tid| entity_mps_fn.and_then(|f| f(tid)))
            .or(Some(missile.origin_mps)),
        _ => None,
    }
}

/// Checks current cell against terrain/unloaded/occupancy (`0x005e8b80`),
/// then advances by `step_mps` when positive and rejects unloaded destinations (`0x005e9a70`).
#[allow(clippy::too_many_arguments)]
fn check_and_step(
    missile: &mut ActiveMissile,
    step_mps: i32,
    grid: Option<&ObstacleGrid>,
    occ: Option<&dyn MissileOccupancyQuery>,
    entity_mps_fn: Option<&dyn Fn(u32) -> Option<(i32, i32)>>,
    events: &mut Vec<MissilePhaseSfxEvent>,
    chained_events: &mut Vec<MissileChainedSkillEvent>,
    pierce_hits: &mut Vec<MissilePierceHitEvent>,
) -> Option<MissilePhase> {
    match check_current_cell(missile, grid, occ) {
        CellCheckOutcome::Clear => {}
        CellCheckOutcome::Transition(hit_phase) => return Some(hit_phase),
        CellCheckOutcome::PierceHit(hit_spatial) => {
            emit_pierce_collision(missile, hit_spatial, events, chained_events, pierce_hits);
        }
    }

    if step_mps <= 0 && missile.missle_relative_pos_type == 0 {
        return None;
    }

    let clamped_step = step_mps.max(0);
    let cos_step = dir64_cos_q10(missile.dir) * clamped_step;
    let sin_step = dir64_sin_q10(missile.dir) * clamped_step;
    let next_spatial = if let Some((ox, oy)) = resolve_relative_origin_mps(missile, entity_mps_fn) {
        missile.rel_offset_x_fixed += cos_step;
        missile.rel_offset_y_fixed += sin_step;
        mps_to_map(WorldMpsCoord::new_2d(
            ox + (missile.rel_offset_x_fixed >> 10),
            oy + (missile.rel_offset_y_fixed >> 10),
        ))
    } else {
        let mut s = missile.spatial;
        s.dx_fixed += cos_step;
        s.dy_fixed += sin_step;
        wrap_map_cell_coord(&mut s);
        s
    };

    if let Some(grid) = grid {
        if matches!(
            grid.get_cell_barrier(
                next_spatial.region,
                next_spatial.cell_x,
                next_spatial.cell_y
            ),
            BarrierResult::UnloadedRegion
        ) {
            return Some(MissilePhase::Vanish);
        }
    }

    missile.spatial = next_spatial;
    None
}

fn check_current_cell(
    missile: &mut ActiveMissile,
    grid: Option<&ObstacleGrid>,
    occ: Option<&dyn MissileOccupancyQuery>,
) -> CellCheckOutcome {
    if let Some(grid) = grid {
        match grid.get_cell_barrier(
            missile.spatial.region,
            missile.spatial.cell_x,
            missile.spatial.cell_y,
        ) {
            BarrierResult::Clear => {}
            BarrierResult::Blocked(kind) => {
                if missile.missile_type != 2
                    && matches!(kind, ObstacleKind::Normal | ObstacleKind::Jump)
                {
                    return CellCheckOutcome::Transition(MissilePhase::Vanish);
                }
            }
            BarrierResult::UnloadedRegion => {
                return CellCheckOutcome::Transition(MissilePhase::Vanish);
            }
        }
    }

    if missile.missile_type != 1 && missile.missile_type != 2 {
        if let Some(occ) = occ {
            if let Some(hit_spatial) = occ.find_hit_cell(missile) {
                if missile.vanish_after_collide {
                    // Snap to hit NPC only when `[missile+0x64] == 0` (`0x005e93ef..0x005e9471`).
                    missile.spatial = hit_spatial;
                    return CellCheckOutcome::Transition(MissilePhase::Collision);
                }
                // Piercing missiles (`!vanish_after_collide`) skip the hit-NPC snap (`0x005e93ef..0x005e9403`).
                return CellCheckOutcome::PierceHit(hit_spatial);
            }
        }
    }

    CellCheckOutcome::Clear
}

fn wrap_map_cell_coord(coord: &mut MapCellCoord) {
    let cell_dx = coord.dx_fixed.div_euclid(CELL_FIXED_SCALE);
    coord.dx_fixed = coord.dx_fixed.rem_euclid(CELL_FIXED_SCALE);
    coord.cell_x += cell_dx;

    let reg_dx = coord.cell_x.div_euclid(REGION_CELL_WIDTH);
    coord.cell_x = coord.cell_x.rem_euclid(REGION_CELL_WIDTH);
    coord.region.rx += reg_dx;

    let cell_dy = coord.dy_fixed.div_euclid(CELL_FIXED_SCALE);
    coord.dy_fixed = coord.dy_fixed.rem_euclid(CELL_FIXED_SCALE);
    coord.cell_y += cell_dy;

    let reg_dy = coord.cell_y.div_euclid(REGION_CELL_HEIGHT);
    coord.cell_y = coord.cell_y.rem_euclid(REGION_CELL_HEIGHT);
    coord.region.ry += reg_dy;
}

/// Secondary speed modifiers for `KSkill::GetScaledBurstOrAnkylose` (`0x0059ce90..0x0059d4f0`).
/// See `docs/evidence/missile-wait-time-attack-speed-scaling.md` §2.3.
// TODO(FEAT-23-STAGE2): populate SecondarySpeedModifiers from WorldEntity combat attrs in world.rs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SecondarySpeedModifiers {
    /// `skill_id` for per-skill bonus scan (`attr[0x153..=0x157]`).
    pub skill_id: u16,
    /// `attr[0x97]`: slow debuff (`slow_bonus = max(0, -attr[0x97])` when `skill_speed_percent >= 0`).
    pub attr_97_burst_slow: i32,
    /// `attr[0x98]`: negative-percent slow (`slow_98 = max(0, -attr[0x98])` when `effective_type == 8`).
    pub attr_98_ankylose_neg: i32,
    /// `attr[0x93]`: speed modifier for negative burst percent when `effective_type == 8`.
    pub attr_93_burst_neg: i32,
    /// `attr[0xa2]`: ankylose speed bonus when `is_ankylose == true` and `skill_speed_percent >= 0`.
    pub attr_a2_ankylose_speed: i32,
    /// `attr[0x153..=0x157]` (5 packed slots): `(skill_id << 16) | (delta as u16)`.
    pub per_skill_speed_slots: [u32; 5],
    /// `(i16)0x0048bac0[+0x00]`: player book/item burst speed bonus (`S2cSkillModifierRecord::field_0`).
    pub player_skill_speed_bonus: i32,
    /// `(i16)0x0048bac0[+0x02]`: player book/item ankylose speed bonus (`S2cSkillModifierRecord::field_2`).
    pub player_ankylose_speed_bonus: i32,
    /// `[KNpc+0x3420]` weapon-skill type override (`0x0059d317..0x0059d343`); `None` uses normalized `skill_type`.
    pub effective_skill_type_override: Option<i32>,
}

impl SecondarySpeedModifiers {
    /// Populates `player_skill_speed_bonus` and `player_ankylose_speed_bonus` from [`LocalSkillRoster`].
    #[must_use]
    pub fn from_roster(roster: &LocalSkillRoster, skill_id: u16) -> Self {
        Self {
            skill_id,
            player_skill_speed_bonus: i32::from(roster.field_0(skill_id) as i16),
            player_ankylose_speed_bonus: i32::from(roster.field_2(skill_id) as i16),
            ..Self::default()
        }
    }
}

/// Computes speed-scaled burst or ankylose frame count (`KSkill::GetScaledBurstOrAnkylose`,
/// `z_unpacked.exe 0x0059ce90..0x0059d4f0`, normalizing raw `skills.txt` `Type` via `0x0059ad42..0x0059ad77`).
/// `skill_speed_percent` defaults to `100` (`0x0059b209..0x0059b273`).
#[must_use]
pub fn compute_scaled_burst_or_ankylose(
    base_time: i32,
    skill_type: i32,
    style1: i32,
    is_ankylose: bool,
    skill_speed_percent: i32,
    attack_speed: i32,
    cast_speed: i32,
) -> i32 {
    compute_scaled_burst_or_ankylose_with_modifiers(
        base_time,
        skill_type,
        style1,
        is_ankylose,
        skill_speed_percent,
        attack_speed,
        cast_speed,
        &SecondarySpeedModifiers::default(),
    )
}

/// Computes speed-scaled burst or ankylose frame count with secondary speed modifiers
/// (`attr[0x93]/[0x97]/[0x98]/[0xa2]/[0x153..=0x157]` and `0x0048bac0`).
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn compute_scaled_burst_or_ankylose_with_modifiers(
    base_time: i32,
    skill_type: i32,
    style1: i32,
    is_ankylose: bool,
    skill_speed_percent: i32,
    attack_speed: i32,
    cast_speed: i32,
    mods: &SecondarySpeedModifiers,
) -> i32 {
    if base_time <= 0 {
        return 0;
    }
    let normalized_type = if skill_type == -1 {
        0
    } else {
        skill_type % 100
    };
    let mut f_rate: f32 = if normalized_type == 0 {
        ((f64::from(attack_speed) / 100.0) * (f64::from(base_time) / 18.0)) as f32
    } else if skill_speed_percent >= 0 {
        let slow_bonus = if mods.attr_97_burst_slow < 0 {
            mods.attr_97_burst_slow.saturating_neg()
        } else {
            0
        };
        let bonus = if !is_ankylose {
            mods.player_skill_speed_bonus.saturating_add(cast_speed)
        } else {
            mods.player_ankylose_speed_bonus
                .saturating_add(mods.attr_a2_ankylose_speed)
        };
        (f64::from(
            skill_speed_percent
                .saturating_add(slow_bonus)
                .saturating_add(bonus),
        ) / 100.0) as f32
    } else {
        let effective_type = mods
            .effective_skill_type_override
            .unwrap_or(normalized_type);
        let slow_98 = if mods.attr_98_ankylose_neg < 0 {
            mods.attr_98_ankylose_neg.saturating_neg()
        } else {
            0
        };
        let bonus = if effective_type == 8 {
            if !is_ankylose {
                slow_98.saturating_add(mods.attr_93_burst_neg)
            } else {
                slow_98
            }
        } else {
            0
        };
        (f64::from(skill_speed_percent.saturating_neg().saturating_add(bonus)) / 100.0) as f32
    };
    if !is_ankylose && mods.skill_id != 0 {
        for &packed in &mods.per_skill_speed_slots {
            if ((packed >> 16) & 0xffff) as u16 == mods.skill_id {
                let delta = (packed & 0xffff) as i16;
                f_rate = (f64::from(f_rate) + f64::from(delta) / 100.0) as f32;
                break;
            }
        }
    }
    if f64::from(f_rate) < 0.050_000_000_745_058_06 {
        f_rate = 0.05;
    }
    if matches!(style1, 3 | 7) {
        f_rate = 1.0;
    }
    let raw = (f64::from(base_time) / f64::from(f_rate)) as f32;
    let trunc = raw as i32;
    if raw > trunc as f32 {
        trunc.saturating_add(1)
    } else {
        trunc
    }
}

/// Converts `(base_time, scaled_time)` to `[KNpc+0x3424]` percentage rate (`KNpc::DoAttack`, `0x004a3995..0x004a3a65`).
#[must_use]
pub fn compute_burst_speed_rate(base_time: i32, scaled_time: i32) -> i32 {
    if base_time <= 0 || scaled_time <= 0 {
        return 100;
    }
    ((f64::from(base_time) / f64::from(scaled_time)) * 100.0) as i32
}

/// Scales raw missile wait ticks by `[KNpc+0x3424] / 100.0` (`KSkill::CreateMissle`, `0x0059a7d8..0x0059a84d`).
/// The post-scale `if > 1 { - 1 }` adjustment remains in `MissileEngine::spawn`.
#[must_use]
pub fn scale_missile_wait_time(raw_wait: i32, burst_speed_rate: i32) -> i32 {
    if raw_wait < 0 {
        return 0;
    }
    let f_speed = (f64::from(burst_speed_rate) / 100.0) as f32;
    if f_speed > 0.0 {
        (f64::from(raw_wait) / f64::from(f_speed)) as i32
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_nav::MapRegionRect;
    use jx2_render::coords::RegionCoord;

    fn test_def(id: u16, missile_type: i32, lifetime: i32) -> MissileDef {
        MissileDef {
            id,
            name_raw: b"UnitTestMissile".to_vec(),
            missile_type,
            lifetime,
            height: 60,
            speed: 0,
            z_speed: 0,
            z_acceleration: 0,
            collid_range_w: 1,
            collid_range_h: 1,
            damage_range_w: 1,
            damage_range_h: 1,
            param1: 0,
            param2: 0,
            auto_explode: 0,
            move_kind: 0,
            damage_num_limit: -1,
        }
    }

    #[test]
    fn retirement_removes_entries_from_by_net_id_map() {
        let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 0, 0));
        grid.insert_raw_region(
            RegionCoord::new(0, 0),
            [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize],
        );

        let mut engine = MissileEngine::new();
        let origin = mps_to_map(WorldMpsCoord::new_2d(0, 0));

        // 1. Vanish completion removes net_id from `by_net_id`.
        let vanish_def = test_def(1, 0, 1);
        engine.spawn(
            &vanish_def,
            MissileSpawnParams {
                net_id: Some(101),
                spatial: origin,
                ..Default::default()
            },
        );
        assert_eq!(engine.by_net_id.len(), 1);
        engine.step_tick(1, Some(&grid), None, |_| None);
        assert_eq!(engine.by_net_id.len(), 1);
        engine.step_tick(2, Some(&grid), None, |_| None);
        assert!(engine.slots.is_empty());
        assert!(engine.by_net_id.is_empty());

        // 2. Unloaded region detachment removes net_id from `by_net_id`.
        engine.spawn(
            &vanish_def,
            MissileSpawnParams {
                net_id: Some(102),
                spatial: mps_to_map(WorldMpsCoord::new_2d(512, 0)),
                ..Default::default()
            },
        );
        assert_eq!(engine.by_net_id.len(), 1);
        engine.step_tick(3, Some(&grid), None, |_| None);
        assert!(engine.slots.is_empty());
        assert!(engine.by_net_id.is_empty());

        // 3. Type-1 sweep removes expired net_id from `by_net_id`.
        let type1_def = test_def(2, 1, 10);
        engine.spawn(
            &type1_def,
            MissileSpawnParams {
                net_id: Some(103),
                spatial: origin,
                last_sync_tick: 18,
                ..Default::default()
            },
        );
        assert_eq!(engine.by_net_id.len(), 1);
        engine.step_tick(36, Some(&grid), None, |_| None);
        assert_eq!(engine.by_net_id.len(), 1);
        engine.step_tick(54, Some(&grid), None, |_| None);
        assert!(engine.slots.is_empty());
        assert!(engine.by_net_id.is_empty());
    }

    #[test]
    fn retirement_removes_entries_from_by_linked_npc_id_map() {
        let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 0, 0));
        grid.insert_raw_region(
            RegionCoord::new(0, 0),
            [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize],
        );

        let mut engine = MissileEngine::new();
        let origin = mps_to_map(WorldMpsCoord::new_2d(0, 0));

        // 1. Vanish completion removes linked_npc_id from `by_linked_npc_id`.
        let vanish_def = test_def(1, 0, 1);
        engine.spawn(
            &vanish_def,
            MissileSpawnParams {
                linked_npc_id: Some(201),
                spatial: origin,
                ..Default::default()
            },
        );
        assert_eq!(engine.by_linked_npc_id.len(), 1);
        assert!(engine.by_net_id.is_empty());
        engine.step_tick(1, Some(&grid), None, |_| None);
        assert_eq!(engine.by_linked_npc_id.len(), 1);
        engine.step_tick(2, Some(&grid), None, |_| None);
        assert!(engine.slots.is_empty());
        assert!(engine.by_linked_npc_id.is_empty());

        // 2. Unloaded region detachment removes linked_npc_id from `by_linked_npc_id`.
        engine.spawn(
            &vanish_def,
            MissileSpawnParams {
                linked_npc_id: Some(202),
                spatial: mps_to_map(WorldMpsCoord::new_2d(512, 0)),
                ..Default::default()
            },
        );
        assert_eq!(engine.by_linked_npc_id.len(), 1);
        engine.step_tick(3, Some(&grid), None, |_| None);
        assert!(engine.slots.is_empty());
        assert!(engine.by_linked_npc_id.is_empty());

        // 3. Type-1 sweep removes expired linked_npc_id from `by_linked_npc_id`.
        let type1_def = test_def(2, 1, 10);
        engine.spawn(
            &type1_def,
            MissileSpawnParams {
                linked_npc_id: Some(203),
                spatial: origin,
                last_sync_tick: 18,
                spawn_tick: 18,
                ..Default::default()
            },
        );
        assert_eq!(engine.by_linked_npc_id.len(), 1);
        // Refreshing updates last_sync_tick without resetting phase_start_tick.
        assert!(engine.refresh_linked_npc_missile_sync(203, origin, 12, 36));
        assert!(!engine.refresh_linked_npc_missile_sync(999, origin, 0, 36));
        let (_, m) = engine.get_by_linked_npc_id(203).expect("active type-1");
        assert_eq!(m.phase_start_tick, 18);
        assert_eq!(m.last_sync_tick, 36);
        assert_eq!(m.dir, 12);
        engine.step_tick(54, Some(&grid), None, |_| None);
        assert_eq!(engine.by_linked_npc_id.len(), 1);
        engine.step_tick(72, Some(&grid), None, |_| None);
        assert!(engine.slots.is_empty());
        assert!(engine.by_linked_npc_id.is_empty());

        // 4. Explicit remove_by_linked_npc_id and clear clean up `by_linked_npc_id`.
        engine.spawn(
            &type1_def,
            MissileSpawnParams {
                linked_npc_id: Some(204),
                spatial: origin,
                ..Default::default()
            },
        );
        assert!(engine.remove_by_linked_npc_id(204));
        assert!(!engine.remove_by_linked_npc_id(204));
        assert!(engine.by_linked_npc_id.is_empty());

        engine.spawn(
            &type1_def,
            MissileSpawnParams {
                linked_npc_id: Some(205),
                spatial: origin,
                ..Default::default()
            },
        );
        engine.clear();
        assert!(engine.slots.is_empty());
        assert!(engine.by_linked_npc_id.is_empty());
    }

    #[test]
    fn negative_burst_speed_negates_without_cast_speed_and_positive_scales() {
        assert_eq!(
            compute_scaled_burst_or_ankylose(54, 20, 2, false, -100, 100, 50),
            54
        );
        assert_eq!(
            compute_scaled_burst_or_ankylose(54, 20, 2, false, -200, 100, 50),
            27
        );
        assert_eq!(
            compute_scaled_burst_or_ankylose(18, 1, 2, false, 200, 100, 0),
            9
        );
    }
}

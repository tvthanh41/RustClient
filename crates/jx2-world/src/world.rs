use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::Arc;

use slotmap::SlotMap;

use jx2_nav::EntityOccupancyQuery;
use jx2_protocol::player::AntiAddictionState;
use jx2_render::coords::{
    map_to_mps, mps_to_map, MapCellCoord, RegionCoord, WorldMpsCoord, CELL_MPS_SIZE,
    REGION_CELL_HEIGHT, REGION_CELL_WIDTH, SUBCELL_FIXED_SCALE,
};
use jx2_vfs::VirtualFileSystem;

use crate::entity::{
    ActiveCastState, EntityChatBubble, EntityEquipment, EntityKey, LeapTrajectoryState, NpcKind,
    NpcQuestMarker, PlayerNormalSyncMirror, WorldEntity, DEFAULT_CHAT_BUBBLE_TICKS,
};
use crate::error::WorldError;
use crate::fsm::{NpcCommand, NpcDoing};
use crate::movement::{jump_move_step, move_multi_step_with_avoidance, move_one_step};
use crate::obj::{GroundObjectTable, ObjDataKindTable};
use crate::pk::{LocalPkRelationView, LocalPkState};
use crate::player_effect::{LocalPlayerEffectState, PlayerSleepTransition};
use crate::region::KRegion;
use crate::relation::CustomCampTable;
use crate::skill::SkillTable;
use crate::subworld::KSubWorld;
use crate::team::{
    CounterpartLookup, LocalTeamOwnerContext, LocalTeamState, PlayerCounterpart, TeamMembership,
    NPC_FLAG_TEAM_LEADER_BIT, NPC_FLAG_TEAM_SNAPSHOT_BIT,
};
use crate::template::NpcTemplateTable;

/// Maximum recursive depth for chained `OnCollision`/`OnVanish` child skills (`0x005993c0`).
const MAX_MISSILE_CHAIN_DEPTH: u8 = 4;

/// Maximum recursive depth for `FollowingSkillID` cast chains (`KNpc::OnAttack` `0x004a691d`).
const MAX_FOLLOWING_CHAIN_DEPTH: u8 = 4;

/// Bit masks for the 7 global feature flags latched from `S2C 0x23 +0xec`
/// (`ds:0x9be5f9/fa/fb/fd/60a/610/614`). See docs/evidence/world-entity-sync-fsm-and-tables-parity.md.
pub const FEATURE_FLAG_MASKS: [u16; 7] = [0x01, 0x02, 0x04, 0x10, 0x20, 0x40, 0x80];

/// Decodes the 7 client-latched global feature flags from `S2C 0x23 +0xec`.
#[must_use]
pub const fn decode_feature_flags(word: u16) -> [bool; 7] {
    [
        word & 0x01 != 0,
        word & 0x02 != 0,
        word & 0x04 != 0,
        word & 0x10 != 0,
        word & 0x20 != 0,
        word & 0x40 != 0,
        word & 0x80 != 0,
    ]
}

/// Origin of a position change, which selects the handover semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PositionSource {
    /// Client-predicted movement: reject an unloaded destination and roll back
    /// (replicates `KNpc::MoveOneStep`).
    Movement,
    /// Server-authoritative snap (`0x25` / `0x7E`): always commit the position,
    /// detaching the entity when the destination region is not loaded yet.
    Server,
}

/// Returns `true` when a discrete cell position is inside the 16 x 32 region grid
/// and its sub-cell offsets are inside `0..0x8000` (Q22.10).
fn is_valid_position(p: &MapCellCoord) -> bool {
    let subcell_limit = CELL_MPS_SIZE * SUBCELL_FIXED_SCALE;
    (0..REGION_CELL_WIDTH).contains(&p.cell_x)
        && (0..REGION_CELL_HEIGHT).contains(&p.cell_y)
        && (0..subcell_limit).contains(&p.dx_fixed)
        && (0..subcell_limit).contains(&p.dy_fixed)
}

/// Event emitted once when an active skill cast reaches its `release_frame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CastReleaseEvent {
    pub caster_dw_id: u32,
    pub skill_id: u16,
    pub skill_level: u8,
    pub target: jx2_protocol::WireAttackTarget,
    pub tick: u64,
}

/// Upper bound on unconsumed [`ResolvedSubSkillCast`] events to prevent unbounded growth in live sessions.
pub const MAX_SUB_SKILL_CAST_EVENTS: usize = 256;

/// Resolved `SubSkill1ID`/`SubSkill2ID` trigger emitted on cast release (`0x004a7468..0x004a75fa`).
/// See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md (§4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedSubSkillCast {
    pub caster_dw_id: u32,
    pub parent_skill_id: u16,
    pub sub_skill_id: u16,
    pub sub_skill_level: u8,
    pub probability: i32,
    pub tick: u64,
}

/// Default bounded lifetime in 18 TPS ticks (10.0 s) for one-shot skill `.3e` effects.
pub const DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS: u64 = 180;
/// Maximum unconsumed age in ticks for ready audio buffers on headless `WorldState` stepping.
const MAX_UNCONSUMED_AUDIO_AGE_TICKS: u64 = 36;

/// Scheduled skill audio command queued on [`WorldState`] and projected into [`crate::RenderFrame`].
/// See `docs/evidence/combat-skill-and-npc-action-sfx.md` (§2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillAudioCommand {
    Start {
        owner_dw_id: u32,
        skill_id: u16,
        raw_cell: Vec<u8>,
        world_mps: (i32, i32),
        wait_ticks: u16,
        looping: bool,
        crit: bool,
        seed: usize,
    },
    StopPersist {
        owner_dw_id: u32,
        skill_id: u16,
    },
}

/// Matches legacy `KSkillRes::PlaySound` (`0x004670a6`) + `KNpc+0xa9` (`0x004aed20`):
/// female players select token 1 (`crit = true`), male players and non-players select token 0.
#[inline]
fn skill_sound_female_token(entity: &WorldEntity) -> bool {
    entity.kind == NpcKind::Player
        && match entity.sex {
            2 => true,
            1 => false,
            _ => crate::player_visual::sex_for_figure(entity.figure) == 2,
        }
}

/// Active skill `.3e`/`.spr` effect spawned from `skill_res.txt` slots
/// (`LauncherBurstSFX_1/2`, `LauncherEndSFX`, `TargetSFX`, `PersistSFX_1/2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveSkillEffect {
    pub raw_sfx_path: Vec<u8>,
    pub anchor_dw_id: Option<u32>,
    pub fallback_mps: (i32, i32),
    pub pos_slot: u8,
    pub height_override: Option<i32>,
    pub dir_override: Option<u8>,
    pub rotate_by_dir: bool,
    pub start_tick: u64,
    pub wait_ticks: u16,
    pub looping: bool,
    pub crit: bool,
    pub persist_owner: Option<(u32, u16)>,
}

#[inline]
fn has_non_empty_sfx_path(raw: &[u8]) -> bool {
    raw.iter().any(|b| !b.is_ascii_whitespace())
}

#[inline]
fn entity_occupies_cell(e: &WorldEntity, cell_x: i32, cell_y: i32) -> bool {
    (e.spatial.cell_x, e.spatial.cell_y) == (cell_x, cell_y)
        || (e.kind == NpcKind::Monster
            && (e.spatial.cell_x - cell_x).abs() <= 1
            && (e.spatial.cell_y - cell_y).abs() <= 1)
}

#[inline]
fn missile_valid_object_mask(valid_object: u32) -> Option<u32> {
    if valid_object == 0 {
        return None;
    }
    // See docs/evidence/skill-missile-spawn-collision-and-3e-parity.md §2 (`0x005e8dbe..0x005e8dda`).
    let mut mask = valid_object & 0x000e_203e;
    if (mask & 0x4) != 0 {
        mask |= 0x600;
    }
    Some(mask)
}

/// Read-only local player equipment eligibility context projected from `WorldState`.
/// See `docs/evidence/character-equip-and-stat-actions.md` §1.4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalEquipContext {
    pub level: u16,
    pub reborn_count: Option<u16>,
    pub equip_level_reduction: i16,
    pub sex: u8,
    pub figure: u8,
    pub route: u8,
    pub allowed_weapon_mask: u32,
    pub pk_mode: Option<u8>,
    pub slot_lock_mask: Option<u32>,
    pub faction_reputation: Option<i32>,
    pub task_6b3_state: Option<i32>,
    pub costume_appearance_valid: Option<(bool, bool)>,
}

/// Read-only local player stat-allocation snapshot projected from `WorldState`.
/// See `docs/evidence/character-equip-and-stat-actions.md` §2.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalStatAllocationState {
    pub confirmed_remain_points: Option<i32>,
    pub confirmed_base_stats: [i32; 5],
    pub effective_stats: [i32; 5],
    pub anti_addiction: AntiAddictionState,
    pub external_injury: i32,
    pub internal_injury: i32,
    pub reborn_stat_cap: Option<i32>,
    pub doing: NpcDoing,
}

/// Zero-allocation missile occupancy adapter over `KSubWorld` and `WorldState::entities`.
struct WorldMissileOccupancy<'a> {
    subworld: &'a KSubWorld,
    entities: &'a SlotMap<EntityKey, WorldEntity>,
    by_dw_id: &'a HashMap<u32, EntityKey>,
    custom_camps: &'a CustomCampTable,
    local_pk_view: LocalPkRelationView,
    local_counterpart: Option<PlayerCounterpart>,
    remote_counterparts: &'a HashMap<EntityKey, PlayerCounterpart>,
    local_team: &'a LocalTeamState,
    verified_absent_counterparts: &'a HashSet<EntityKey>,
}

impl WorldMissileOccupancy<'_> {
    fn entity_matches_valid_mask(
        &self,
        launcher: Option<&WorldEntity>,
        candidate: &WorldEntity,
        valid_mask: Option<u32>,
    ) -> bool {
        let Some(mask) = valid_mask else {
            return true;
        };
        if mask == 0 {
            return false;
        }
        let relation_ctx = crate::relation::RelationContext {
            viewer_peace: Some(false),
            target_peace: Some(false),
            team_shortcut: None,
        };
        let counterpart_unavailable = std::cell::Cell::new(false);
        let mut outcome = crate::relation::evaluate_verified_prefix_with_lookup(
            launcher,
            Some(candidate),
            &relation_ctx,
            |key| self.entities.get(key),
            self.custom_camps,
            |resolved_viewer, resolved_target| {
                if let Some(cp) = self
                    .local_counterpart
                    .filter(|cp| cp.entity_key == resolved_viewer.key)
                {
                    crate::relation::ViewerCounterpartView::Bound {
                        slot_index: cp.slot_index,
                        target_membership: self
                            .local_team
                            .query_member(cp.dw_id, resolved_target.dw_id),
                    }
                } else if let Some(cp) = self
                    .remote_counterparts
                    .get(&resolved_viewer.key)
                    .filter(|cp| cp.dw_id == resolved_viewer.dw_id)
                {
                    crate::relation::ViewerCounterpartView::Bound {
                        slot_index: cp.slot_index,
                        target_membership: TeamMembership::Unavailable,
                    }
                } else if self
                    .verified_absent_counterparts
                    .contains(&resolved_viewer.key)
                {
                    crate::relation::ViewerCounterpartView::VerifiedAbsent
                } else {
                    counterpart_unavailable.set(true);
                    crate::relation::ViewerCounterpartView::Unavailable
                }
            },
            self.local_pk_view,
        );
        if matches!(
            outcome,
            crate::relation::RelationOutcome::ConservativeUnknown { .. }
        ) && counterpart_unavailable.get()
        {
            outcome = crate::relation::evaluate_missile_pairwise_relation(
                launcher,
                candidate,
                &relation_ctx,
                |key| self.entities.get(key),
                self.custom_camps,
                self.local_pk_view,
            );
        }
        outcome.raw_value().is_some_and(|raw| (raw & mask) != 0)
    }
}

impl jx2_combat::MissileOccupancyQuery for WorldMissileOccupancy<'_> {
    fn find_hit_cell(&self, missile: &jx2_combat::ActiveMissile) -> Option<MapCellCoord> {
        // See docs/evidence/skill-missile-spawn-collision-and-3e-parity.md §2 (`0x005e8cf0..0x005e9484`).
        let valid_mask = missile_valid_object_mask(missile.valid_object);
        if valid_mask == Some(0) {
            return None;
        }
        let launcher = self
            .by_dw_id
            .get(&missile.launcher_dw_id)
            .copied()
            .and_then(|key| self.entities.get(key));

        let w = i32::from(missile.collid_range_w);
        let h = i32::from(missile.collid_range_h);
        let x_start = -w / 2;
        let x_end = (w + (w & 1)) / 2;
        let y_start = -h / 2;
        let y_end = (h + (h & 1)) / 2;

        let cos = f64::from(jx2_nav::dir64_cos_q10(missile.dir)) / 1024.0;
        let sin = f64::from(jx2_nav::dir64_sin_q10(missile.dir)) / 1024.0;

        for dx in x_start..x_end {
            for dy in y_start..y_end {
                let (off_x, off_y) = if missile.move_kind != 0 {
                    let fx = f64::from(dx) * cos + f64::from(dy) * sin;
                    let fy = f64::from(dy) * cos - f64::from(dx) * sin;
                    (fx as i32, fy as i32)
                } else {
                    (dx, dy)
                };

                let raw_x = missile.spatial.cell_x + off_x;
                let raw_y = missile.spatial.cell_y + off_y;
                let reg_dx = raw_x.div_euclid(REGION_CELL_WIDTH);
                let norm_x = raw_x.rem_euclid(REGION_CELL_WIDTH);
                let reg_dy = raw_y.div_euclid(REGION_CELL_HEIGHT);
                let norm_y = raw_y.rem_euclid(REGION_CELL_HEIGHT);
                let target_region = RegionCoord::new(
                    missile.spatial.region.rx + reg_dx,
                    missile.spatial.region.ry + reg_dy,
                );

                if self
                    .subworld
                    .cell_collision(target_region, norm_x, norm_y, true)
                    == 0
                {
                    continue;
                }
                let Some(reg) = self.subworld.get_region(target_region) else {
                    continue;
                };
                for &key in &reg.entities {
                    let Some(e) = self.entities.get(key) else {
                        continue;
                    };
                    if e.dw_id == missile.launcher_dw_id || !entity_occupies_cell(e, norm_x, norm_y)
                    {
                        continue;
                    }
                    if self.entity_matches_valid_mask(launcher, e, valid_mask) {
                        return Some(e.spatial);
                    }
                }
            }
        }
        None
    }
}

/// Local-player F3 values: decoded `S2C 0x34` tags plus computed Dodge/Accuracy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalCombatAttributes {
    pub fixed_damage: i32,
    pub accuracy: i32,
    pub outer_def_pct: i32,
    pub outer_def_flat: i32,
    pub inner_def_pct: i32,
    pub inner_def_flat: i32,
    pub dodge: i32,
    pub fatal_strike: i32,
    pub crit_rate: i32,
    pub crit_def: i32,
    pub crit_dmg_bonus: i32,
    pub crit_dmg_red: i32,
    pub armor_pierce: i32,
    pub dmg_negation: i32,
    pub cast_speed: i32,
    pub attack_speed: i32,
    pub walk_speed: u16,
    pub run_speed: u16,
    pub element_attack: [i32; 5],
    pub element_defend: [i32; 5],
}

/// Fixed slot count and per-slot byte cap for `KPlayerCollection` (`KPlayer+0x13658 + (slot << 10)`).
/// See docs/evidence/character-progression-systems-parity.md (§1.1).
pub const COLLECTION_SLOT_COUNT: usize = 6;
pub const COLLECTION_SLOT_MAX_BYTES: usize = 0x400;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MeridianState {
    pub level: i32,
    pub zhen_qi: i32,
    pub node_levels: [i32; 4],
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FairState {
    pub level: i32,
    pub star: i32,
    pub status: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CharmState {
    pub categories: [u32; 5],
    pub total: u32,
    pub rank: u32,
}

/// Overhead bubble/script trigger queued by `S2C 0x27` `cmd_state == 7` (`KNpcRes::0x4f9340`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverheadBubbleTrigger {
    pub entity_dw_id: u32,
    pub param1: i32,
    pub param2: i32,
    pub tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ComboChainWindow {
    root_skill_id: u16,
    next_skill_id: u16,
    expire_tick: u64,
}

/// Authoritative client-side world simulation state holding all active world entities.
pub struct WorldState {
    entities: SlotMap<EntityKey, WorldEntity>,
    by_dw_id: HashMap<u32, EntityKey>,
    pub templates: NpcTemplateTable,
    pub skills: SkillTable,
    pub subworld: KSubWorld,
    pub local_player: Option<EntityKey>,
    selected_entity: Option<EntityKey>,
    local_counterpart: Option<PlayerCounterpart>,
    remote_counterparts: HashMap<EntityKey, PlayerCounterpart>,
    next_remote_counterpart_slot: u32,
    verified_absent_counterparts: HashSet<EntityKey>,
    local_team: LocalTeamState,
    local_pk: LocalPkState,
    local_effect_state: LocalPlayerEffectState,
    local_skills_owner: Option<u32>,
    pub local_skills: jx2_combat::LocalSkillRoster,
    pub local_statuses: jx2_combat::LocalStatusTable,
    pub status_titles: jx2_combat::SkillStateTitleTable,
    pub cooldowns: jx2_combat::CombatCooldowns,
    pub skill_mutex: jx2_combat::SkillMutexTable,
    pub missile_table: jx2_combat::MissileTable,
    pub missiles: jx2_combat::MissileEngine,
    pub ground_objects: GroundObjectTable,
    // Image-global table VA 0x00a64e8c: full-image query/update refs 0x00493a19/0x004ed4c4.
    // NPC removal resets entity input (0x00494682 -> 0x0048eec5), not this shared table.
    // Keep pairs across removal/0x22; Task 46 records the static lifecycle evidence and limits.
    custom_camps: CustomCampTable,
    /// Optional terrain obstacle grid used by `step_entity_fsm` for `Walk`/`Run` avoidance.
    pub obstacle_grid: Option<jx2_nav::ObstacleGrid>,
    /// Current 18 TPS simulation tick updated by [`Self::step_single_tick`].
    pub current_tick: u64,
    cast_release_events: Vec<CastReleaseEvent>,
    sub_skill_cast_events: VecDeque<ResolvedSubSkillCast>,
    overhead_bubble_triggers: Vec<OverheadBubbleTrigger>,
    pending_missile_spawns: Vec<CastReleaseEvent>,
    skill_effects: Vec<ActiveSkillEffect>,
    pending_skill_audio: Vec<SkillAudioCommand>,
    ready_skill_audio: Vec<(u64, u64, SkillAudioCommand)>,
    pending_missile_audio: Vec<(u64, u64, crate::render_bridge::MissileAudioEvent)>,
    active_persist_audio: HashSet<(u32, u16)>,
    next_audio_seq: u64,
    audio_seed_counter: usize,
    presented_burst_casts: HashMap<EntityKey, (u16, u32)>,
    spawned_burst_missiles: HashMap<EntityKey, (u16, u32)>,
    combo_windows: HashMap<EntityKey, ComboChainWindow>,
    pub combat_formula: crate::attr_tables::GlobalCombatFormulaConfig,
    pub level_exp: crate::attr_tables::LevelExpTable,
    pub title_table: crate::attr_tables::PlayerTitleTable,
    pub reborn_table: crate::attr_tables::PlayerRebornTable,
    progression_tables: jx2_item::ProgressionCatalog,
    pub npc_effects: crate::player_effect::NpcEffectTable,
    local_task_0x602: Option<i32>,
    local_reborn_hi: Option<(u8, u8)>,
    local_faction: Option<u8>,
    local_momentum: u32,
    pending_momentum_notifications: Vec<u32>,
    local_meridian: MeridianState,
    local_fair: FairState,
    collection_slots: [Vec<u8>; COLLECTION_SLOT_COUNT],
    local_charm_state: CharmState,
    entity_attrs: HashMap<EntityKey, HashMap<u32, i32>>,
    state_effects_ac0: HashMap<EntityKey, BTreeSet<i32>>,
    state_effects_ae0: HashMap<EntityKey, BTreeSet<i32>>,
    mount_auras: HashMap<EntityKey, (u8, bool, u16)>,
    loaded_local_effect_3e: Option<String>,
    vfs: Option<Arc<VirtualFileSystem>>,
    skill_level_cache: HashMap<(u16, u8), Option<jx2_combat::SkillLevelData>>,
    cooldown_rng_state: u32,
    global_feature_flags: [bool; 7],
}

/// Maps `KObj::m_nObstacle` (`0x005ae603` `> 0`, `0x005e1729` `< 6`) to an `ObstacleKind`.
/// See docs/evidence/map-search-minimap-controls-dynamic-obstacles-contract.md.
fn kobj_obstacle_kind(obstacle: i32) -> Option<jx2_render::map_data::ObstacleKind> {
    (1..=5)
        .contains(&obstacle)
        .then(|| jx2_render::map_data::ObstacleKind::from_raw(obstacle))
}

impl WorldState {
    /// Constructs a new empty `WorldState` with the provided template table.
    pub fn new(templates: NpcTemplateTable) -> Self {
        Self {
            entities: SlotMap::with_key(),
            by_dw_id: HashMap::new(),
            templates,
            skills: SkillTable::empty(),
            subworld: KSubWorld::new(0),
            local_player: None,
            selected_entity: None,
            local_counterpart: None,
            remote_counterparts: HashMap::new(),
            next_remote_counterpart_slot: 2,
            verified_absent_counterparts: HashSet::new(),
            local_team: LocalTeamState::Unowned,
            local_pk: LocalPkState::Unowned,
            local_effect_state: LocalPlayerEffectState::Unowned,
            local_skills_owner: None,
            local_skills: jx2_combat::LocalSkillRoster::default(),
            local_statuses: jx2_combat::LocalStatusTable::default(),
            status_titles: jx2_combat::SkillStateTitleTable::default(),
            cooldowns: jx2_combat::CombatCooldowns::default(),
            skill_mutex: jx2_combat::SkillMutexTable::default(),
            missile_table: jx2_combat::MissileTable::empty(),
            missiles: jx2_combat::MissileEngine::new(),
            ground_objects: GroundObjectTable::new(),
            custom_camps: CustomCampTable::new(),
            obstacle_grid: None,
            current_tick: 0,
            cast_release_events: Vec::new(),
            sub_skill_cast_events: VecDeque::new(),
            overhead_bubble_triggers: Vec::new(),
            pending_missile_spawns: Vec::new(),
            skill_effects: Vec::new(),
            pending_skill_audio: Vec::new(),
            ready_skill_audio: Vec::new(),
            pending_missile_audio: Vec::new(),
            active_persist_audio: HashSet::new(),
            next_audio_seq: 0,
            audio_seed_counter: 0,
            presented_burst_casts: HashMap::new(),
            spawned_burst_missiles: HashMap::new(),
            combo_windows: HashMap::new(),
            combat_formula: Default::default(),
            level_exp: Default::default(),
            title_table: Default::default(),
            reborn_table: Default::default(),
            progression_tables: jx2_item::ProgressionCatalog::default(),
            npc_effects: Default::default(),
            local_task_0x602: None,
            local_reborn_hi: None,
            local_faction: None,
            local_momentum: 0,
            pending_momentum_notifications: Vec::new(),
            local_meridian: MeridianState::default(),
            local_fair: FairState::default(),
            collection_slots: std::array::from_fn(|_| Vec::new()),
            local_charm_state: CharmState::default(),
            entity_attrs: HashMap::new(),
            state_effects_ac0: HashMap::new(),
            state_effects_ae0: HashMap::new(),
            mount_auras: HashMap::new(),
            loaded_local_effect_3e: None,
            vfs: None,
            skill_level_cache: HashMap::new(),
            cooldown_rng_state: 0x1357_9bdf,
            global_feature_flags: [false; 7],
        }
    }

    /// Drains all pending [`CastReleaseEvent`]s emitted during simulation ticks.
    pub fn drain_cast_release_events(&mut self) -> Vec<CastReleaseEvent> {
        std::mem::take(&mut self.cast_release_events)
    }

    /// Drains resolved `SubSkill1ID`/`SubSkill2ID` cast-release events.
    ///
    /// Bounded deferred public API seam (`MAX_SUB_SKILL_CAST_EVENTS = 256`).
    // TODO(FEAT-13-23): consume in sub-skill proc/VFX dispatch once unsynced attrs are wired.
    pub fn drain_sub_skill_cast_events(&mut self) -> Vec<ResolvedSubSkillCast> {
        self.sub_skill_cast_events.drain(..).collect()
    }

    pub fn push_overhead_bubble_trigger(&mut self, trigger: OverheadBubbleTrigger) {
        self.overhead_bubble_triggers.push(trigger);
    }

    #[must_use]
    pub fn drain_overhead_bubble_triggers(&mut self) -> Vec<OverheadBubbleTrigger> {
        std::mem::take(&mut self.overhead_bubble_triggers)
    }

    /// Active skill `.3e`/`.spr` effects currently tracked by `WorldState`.
    #[must_use]
    pub fn skill_effects(&self) -> &[ActiveSkillEffect] {
        &self.skill_effects
    }

    #[inline]
    fn next_audio_seed(&mut self) -> usize {
        let seed = self.audio_seed_counter;
        self.audio_seed_counter = self.audio_seed_counter.wrapping_add(1);
        seed
    }

    #[inline]
    fn alloc_audio_seq(&mut self) -> u64 {
        self.next_audio_seq = self.next_audio_seq.saturating_add(1);
        self.next_audio_seq
    }

    fn queue_skill_audio(&mut self, cmd: SkillAudioCommand) {
        if matches!(cmd, SkillAudioCommand::Start { wait_ticks, .. } if wait_ticks > 0) {
            self.pending_skill_audio.push(cmd);
        } else {
            let seq = self.alloc_audio_seq();
            self.ready_skill_audio.push((seq, self.current_tick, cmd));
        }
    }

    fn push_pending_missile_audio(&mut self, ev: crate::render_bridge::MissileAudioEvent) {
        let seq = self.alloc_audio_seq();
        self.pending_missile_audio
            .push((seq, self.current_tick, ev));
    }

    fn tick_pending_skill_audio(&mut self) {
        let pending = std::mem::take(&mut self.pending_skill_audio);
        let mut remaining = Vec::with_capacity(pending.len());
        let mut ready = Vec::new();
        for cmd in pending {
            match cmd {
                SkillAudioCommand::Start {
                    owner_dw_id,
                    skill_id,
                    raw_cell,
                    world_mps,
                    wait_ticks,
                    looping,
                    crit,
                    seed,
                } => {
                    let next_wait = wait_ticks.saturating_sub(1);
                    if next_wait == 0 {
                        let live_mps = self
                            .by_dw_id
                            .get(&owner_dw_id)
                            .copied()
                            .and_then(|k| self.entities.get(k))
                            .map(WorldEntity::mps_pos)
                            .map_or(world_mps, |m| (m.x, m.y));
                        ready.push(SkillAudioCommand::Start {
                            owner_dw_id,
                            skill_id,
                            raw_cell,
                            world_mps: live_mps,
                            wait_ticks: 0,
                            looping,
                            crit,
                            seed,
                        });
                    } else {
                        remaining.push(SkillAudioCommand::Start {
                            owner_dw_id,
                            skill_id,
                            raw_cell,
                            world_mps,
                            wait_ticks: next_wait,
                            looping,
                            crit,
                            seed,
                        });
                    }
                }
                other => ready.push(other),
            }
        }
        self.pending_skill_audio = remaining;
        for cmd in ready {
            let seq = self.alloc_audio_seq();
            self.ready_skill_audio.push((seq, self.current_tick, cmd));
        }
        let current_tick = self.current_tick;
        self.ready_skill_audio.retain(|(_, emitted_tick, _)| {
            current_tick.saturating_sub(*emitted_tick) <= MAX_UNCONSUMED_AUDIO_AGE_TICKS
        });
        self.pending_missile_audio.retain(|(_, emitted_tick, _)| {
            current_tick.saturating_sub(*emitted_tick) <= MAX_UNCONSUMED_AUDIO_AGE_TICKS
        });
    }

    pub(crate) fn ready_skill_audio_since(&self, after_seq: u64) -> (u64, Vec<SkillAudioCommand>) {
        let mut max_seq = after_seq;
        let mut out = Vec::new();
        for (seq, _, cmd) in &self.ready_skill_audio {
            if *seq > after_seq {
                max_seq = max_seq.max(*seq);
                out.push(cmd.clone());
            }
        }
        (max_seq, out)
    }

    pub(crate) fn pending_missile_audio_since(
        &self,
        after_seq: u64,
    ) -> (u64, Vec<crate::render_bridge::MissileAudioEvent>) {
        let mut max_seq = after_seq;
        let mut out = Vec::new();
        for (seq, _, ev) in &self.pending_missile_audio {
            if *seq > after_seq {
                max_seq = max_seq.max(*seq);
                out.push(ev.clone());
            }
        }
        (max_seq, out)
    }

    pub(crate) fn clear_ready_audio_events(&mut self) {
        self.ready_skill_audio.clear();
        self.pending_missile_audio.clear();
    }

    /// Returns `next_skill_id` when `requested_skill_id` matches the active `skill_type == 13`
    /// combo root within `NextSkillWaitTime` (`0x004a7a62..0x004a7ab6`); otherwise `requested_skill_id`.
    /// See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md (§4).
    #[must_use]
    pub fn resolve_combo_cast_skill(&self, key: EntityKey, requested_skill_id: u16) -> u16 {
        let Some(def) = self.skills.get(requested_skill_id) else {
            return requested_skill_id;
        };
        if def.skill_type != 13 {
            return requested_skill_id;
        }
        match self.combo_windows.get(&key) {
            Some(win)
                if win.root_skill_id == requested_skill_id
                    && win.next_skill_id != 0
                    && self.current_tick <= win.expire_tick =>
            {
                win.next_skill_id
            }
            _ => requested_skill_id,
        }
    }

    /// Advances or clears the `NextSkillID` combo window after casting `cast_skill_id` (`0x004a7a62`).
    pub fn record_combo_chain_window(
        &mut self,
        key: EntityKey,
        root_skill_id: u16,
        cast_skill_id: u16,
        skill_level: u8,
    ) {
        if !self
            .skills
            .get(root_skill_id)
            .is_some_and(|d| d.skill_type == 13)
        {
            self.combo_windows.remove(&key);
            return;
        }
        let chain = self.skills.resolve_next_skill_chain(root_skill_id);
        let next_step = if cast_skill_id == root_skill_id {
            chain.first().copied()
        } else {
            chain
                .iter()
                .position(|s| s.skill_id == cast_skill_id)
                .and_then(|idx| chain.get(idx + 1).copied())
        };
        let wait_override = self
            .resolve_cached_skill_level(cast_skill_id, skill_level)
            .and_then(|d| d.attr_value("skill_nextskill_wait_time"))
            .filter(|&v| v > 0);
        if let Some(step) = next_step {
            let wait = wait_override.unwrap_or(step.wait_time).max(0) as u64;
            self.combo_windows.insert(
                key,
                ComboChainWindow {
                    root_skill_id,
                    next_skill_id: step.skill_id,
                    expire_tick: self.current_tick.saturating_add(wait),
                },
            );
        } else {
            self.combo_windows.remove(&key);
        }
    }

    /// Resolves `SubSkill1ID`/`SubSkill2ID` entries on cast release (`0x004a7468..0x004a75fa`).
    /// See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md (§4).
    #[must_use]
    pub fn resolve_cast_sub_skills(
        &mut self,
        caster_dw_id: u32,
        parent_skill_id: u16,
        parent_level: u8,
    ) -> Vec<ResolvedSubSkillCast> {
        let sub_ids = self.skills.resolve_sub_skills(parent_skill_id);
        if sub_ids.is_empty() {
            return Vec::new();
        }
        let sub1_id = self
            .skills
            .combat_row(parent_skill_id)
            .map_or(0, |r| r.sub_skill1_id);
        let level_data = self.resolve_cached_skill_level(parent_skill_id, parent_level);
        // TODO(FEAT-13-23): wire `skill_sub_skill{1,2}_factor`, `attr[0x9f]`, `attr[0x105]`, `attr[0xe3]`, `attr[0x106]`, `[npc+0x344c]`.
        sub_ids
            .into_iter()
            .map(|sub_skill_id| {
                let prob_key = if sub_skill_id == sub1_id {
                    "skill_sub_skill1_probability"
                } else {
                    "skill_sub_skill2_probability"
                };
                let prob = level_data
                    .as_ref()
                    .and_then(|d| d.attr_value(prob_key))
                    .unwrap_or(100)
                    .clamp(0, 100);
                ResolvedSubSkillCast {
                    caster_dw_id,
                    parent_skill_id,
                    sub_skill_id,
                    sub_skill_level: parent_level,
                    probability: prob,
                    tick: self.current_tick,
                }
            })
            .collect()
    }

    /// Spawns `LauncherBurstSFX_1/2` and schedules `LauncherBurstSound_1/2` once per `(key, skill_id, cast_seq)`.
    pub(crate) fn spawn_cast_burst_effects(
        &mut self,
        key: EntityKey,
        skill_id: u16,
        cast_seq: u32,
    ) {
        if self.presented_burst_casts.get(&key) == Some(&(skill_id, cast_seq)) {
            return;
        }
        let Some(entity) = self.entities.get(key) else {
            return;
        };
        let dw_id = entity.dw_id;
        let mps = entity.mps_pos();
        let crit = skill_sound_female_token(entity);
        self.presented_burst_casts.insert(key, (skill_id, cast_seq));
        let burst_sounds = {
            let Some(entry) = self.skills.resource_entry(skill_id) else {
                return;
            };
            for slot in &entry.launcher_burst_sfx {
                if has_non_empty_sfx_path(&slot.raw_path) {
                    self.skill_effects.push(ActiveSkillEffect {
                        raw_sfx_path: slot.raw_path.clone(),
                        anchor_dw_id: Some(dw_id),
                        fallback_mps: (mps.x, mps.y),
                        pos_slot: slot.pos,
                        height_override: None,
                        dir_override: None,
                        rotate_by_dir: true,
                        start_tick: self.current_tick,
                        wait_ticks: slot.waittime_ticks,
                        looping: false,
                        crit: false,
                        persist_owner: None,
                    });
                }
            }
            entry
                .launcher_burst_sound
                .iter()
                .filter(|slot| has_non_empty_sfx_path(&slot.raw_path))
                .map(|slot| {
                    (
                        slot.raw_path.clone(),
                        u16::try_from(slot.waittime_ticks).unwrap_or(0),
                    )
                })
                .collect::<Vec<_>>()
        };
        for (raw_cell, wait_ticks) in burst_sounds {
            let seed = self.next_audio_seed();
            self.queue_skill_audio(SkillAudioCommand::Start {
                owner_dw_id: dw_id,
                skill_id,
                raw_cell,
                world_mps: (mps.x, mps.y),
                wait_ticks,
                looping: false,
                crit,
                seed,
            });
        }
    }

    fn spawn_cast_end_effect(&mut self, caster_dw_id: u32, skill_id: u16, caster_mps: (i32, i32)) {
        let Some(entry) = self.skills.resource_entry(skill_id) else {
            return;
        };
        let slot = &entry.launcher_end_sfx;
        if has_non_empty_sfx_path(&slot.raw_path) {
            self.skill_effects.push(ActiveSkillEffect {
                raw_sfx_path: slot.raw_path.clone(),
                anchor_dw_id: Some(caster_dw_id),
                fallback_mps: caster_mps,
                pos_slot: slot.pos,
                height_override: None,
                dir_override: None,
                rotate_by_dir: true,
                start_tick: self.current_tick,
                wait_ticks: slot.waittime_ticks,
                looping: false,
                crit: false,
                persist_owner: None,
            });
        }
    }

    /// Spawns looping `PersistSFX_1/2` descriptors and persist audio for `(dw_id, skill_id)` (`0x004aa8e0` stage=2).
    pub fn add_persist_skill_effect(&mut self, dw_id: u32, skill_id: u16) {
        let Some(entity) = self
            .by_dw_id
            .get(&dw_id)
            .copied()
            .and_then(|key| self.entities.get(key))
        else {
            return;
        };
        let mps = entity.mps_pos();
        let crit = skill_sound_female_token(entity);
        let persist_sound_raw = {
            let Some(entry) = self.skills.resource_entry(skill_id) else {
                return;
            };
            if !self
                .skill_effects
                .iter()
                .any(|fx| fx.persist_owner == Some((dw_id, skill_id)))
            {
                for slot in &entry.persist_sfx {
                    if has_non_empty_sfx_path(&slot.raw_path) {
                        self.skill_effects.push(ActiveSkillEffect {
                            raw_sfx_path: slot.raw_path.clone(),
                            anchor_dw_id: Some(dw_id),
                            fallback_mps: (mps.x, mps.y),
                            pos_slot: slot.pos,
                            height_override: None,
                            dir_override: None,
                            rotate_by_dir: true,
                            start_tick: self.current_tick,
                            wait_ticks: 0,
                            looping: true,
                            crit: false,
                            persist_owner: Some((dw_id, skill_id)),
                        });
                    }
                }
            }
            entry.persist_sound.raw_path.clone()
        };
        if has_non_empty_sfx_path(&persist_sound_raw)
            && self.active_persist_audio.insert((dw_id, skill_id))
        {
            let seed = self.next_audio_seed();
            self.queue_skill_audio(SkillAudioCommand::Start {
                owner_dw_id: dw_id,
                skill_id,
                raw_cell: persist_sound_raw,
                world_mps: (mps.x, mps.y),
                wait_ticks: 0,
                looping: true,
                crit,
                seed,
            });
        }
    }

    /// Removes looping `PersistSFX_1/2` descriptors and stops persist audio for `(dw_id, skill_id)` (`0x004aadb0`).
    pub fn remove_persist_skill_effect(&mut self, dw_id: u32, skill_id: u16) {
        self.skill_effects
            .retain(|fx| fx.persist_owner != Some((dw_id, skill_id)));
        if self.active_persist_audio.remove(&(dw_id, skill_id)) {
            self.queue_skill_audio(SkillAudioCommand::StopPersist {
                owner_dw_id: dw_id,
                skill_id,
            });
        }
    }

    /// Removes all looping `PersistSFX_1/2` descriptors and stops persist audio owned by `dw_id`.
    pub fn clear_entity_persist_effects(&mut self, dw_id: u32) {
        self.skill_effects
            .retain(|fx| !matches!(fx.persist_owner, Some((owner_id, _)) if owner_id == dw_id));
        let mut stopped_skills: Vec<u16> = self
            .active_persist_audio
            .iter()
            .filter_map(|&(owner_id, skill_id)| (owner_id == dw_id).then_some(skill_id))
            .collect();
        stopped_skills.sort_unstable();
        for skill_id in stopped_skills {
            self.active_persist_audio.remove(&(dw_id, skill_id));
            self.queue_skill_audio(SkillAudioCommand::StopPersist {
                owner_dw_id: dw_id,
                skill_id,
            });
        }
    }

    pub(crate) fn spawn_target_sfx(
        &mut self,
        skill_id: u16,
        anchor_dw_id: Option<u32>,
        fallback_mps: (i32, i32),
        start_tick: u64,
    ) {
        let target_sound = {
            let Some(entry) = self.skills.resource_entry(skill_id) else {
                return;
            };
            let slot = &entry.target_sfx;
            if has_non_empty_sfx_path(&slot.raw_path) {
                self.skill_effects.push(ActiveSkillEffect {
                    raw_sfx_path: slot.raw_path.clone(),
                    anchor_dw_id,
                    fallback_mps,
                    pos_slot: slot.pos,
                    height_override: None,
                    dir_override: None,
                    rotate_by_dir: true,
                    start_tick,
                    wait_ticks: slot.waittime_ticks,
                    looping: false,
                    crit: false,
                    persist_owner: None,
                });
            }
            entry.target_sound.clone()
        };
        if has_non_empty_sfx_path(&target_sound.raw_path) {
            let crit = anchor_dw_id
                .and_then(|id| self.by_dw_id.get(&id).copied())
                .and_then(|key| self.entities.get(key))
                .is_some_and(skill_sound_female_token);
            let seed = self.next_audio_seed();
            self.queue_skill_audio(SkillAudioCommand::Start {
                owner_dw_id: anchor_dw_id.unwrap_or(0),
                skill_id,
                raw_cell: target_sound.raw_path,
                world_mps: fallback_mps,
                wait_ticks: u16::try_from(target_sound.waittime_ticks).unwrap_or(0),
                looping: false,
                crit,
                seed,
            });
        }
    }

    pub(crate) fn queue_cast_start_missile_spawn(&mut self, key: EntityKey) {
        let Some(entity) = self.entities.get(key) else {
            return;
        };
        let Some(cast) = entity.active_cast else {
            return;
        };
        if self.spawned_burst_missiles.get(&key) == Some(&(cast.skill_id, cast.cast_seq)) {
            return;
        }
        let dw_id = entity.dw_id;
        let entities = &self.entities;
        self.spawned_burst_missiles
            .retain(|k, _| entities.contains_key(*k));
        self.spawned_burst_missiles
            .insert(key, (cast.skill_id, cast.cast_seq));
        if self
            .skills
            .combat_row(cast.skill_id)
            .is_some_and(|row| row.missile_id != 0)
        {
            self.pending_missile_spawns.push(CastReleaseEvent {
                caster_dw_id: dw_id,
                skill_id: cast.skill_id,
                skill_level: cast.skill_level,
                target: cast.target,
                tick: self.current_tick,
            });
        }
    }

    pub(crate) fn consume_missile_phase_sfx_events(&mut self, tick: u64) {
        let events = self.missiles.drain_phase_sfx_events();
        for ev in events {
            let (raw_path, sound_index, sound_raw) = {
                let Some(res) = self.missile_table.get_res(ev.def_id) else {
                    continue;
                };
                match ev.phase {
                    jx2_combat::MissilePhase::Collision => (
                        res.collision_sfx_raw.clone(),
                        1u8,
                        res.collision_sound_raw.clone(),
                    ),
                    jx2_combat::MissilePhase::Vanish => (
                        res.vanish_sfx_raw.clone(),
                        2u8,
                        res.vanish_sound_raw.clone(),
                    ),
                    jx2_combat::MissilePhase::Wait | jx2_combat::MissilePhase::Fly => continue,
                }
            };
            if has_non_empty_sfx_path(&raw_path) {
                self.skill_effects.push(ActiveSkillEffect {
                    raw_sfx_path: raw_path,
                    anchor_dw_id: None,
                    fallback_mps: ev.world_mps,
                    pos_slot: 0,
                    height_override: Some(ev.height),
                    dir_override: Some(ev.dir),
                    rotate_by_dir: ev.move_kind != 0,
                    start_tick: tick,
                    wait_ticks: 0,
                    looping: false,
                    crit: ev.crit,
                    persist_owner: None,
                });
            }
            if has_non_empty_sfx_path(&sound_raw) {
                self.push_pending_missile_audio(crate::render_bridge::MissileAudioEvent {
                    def_id: ev.def_id,
                    phase: ev.phase,
                    sound_index,
                    sound_raw,
                    world_mps: ev.world_mps,
                });
            }
        }
    }

    /// Installs or clears the terrain obstacle grid used for `Walk`/`Run` movement avoidance.
    /// Re-applies active blocking ground objects so dynamic obstacles survive grid replacement.
    pub fn set_obstacle_grid(&mut self, grid: Option<jx2_nav::ObstacleGrid>) {
        self.obstacle_grid = grid;
        if let Some(grid) = self.obstacle_grid.as_mut() {
            for obj in self.ground_objects.iter() {
                if let Some(kind) =
                    kobj_obstacle_kind(self.ground_objects.visual_metrics_for(obj).obstacle)
                {
                    let _ = grid.set_dynamic_obstacle(obj.mps_x, obj.mps_y, kind);
                }
            }
        }
    }

    /// Applies `S2C 0x2c` and mirrors `KRegion::AddObj` (`0x005ae741`) dynamic obstacle into `ObstacleGrid`.
    /// See docs/evidence/map-search-minimap-controls-dynamic-obstacles-contract.md.
    pub fn sync_ground_object_add(&mut self, pkt: &jx2_protocol::S2cObjSyncPayload) {
        self.ground_objects.apply_add(pkt);
        if let Some(obj) = self.ground_objects.get(pkt.obj_id) {
            if let (Some(kind), Some(grid)) = (
                kobj_obstacle_kind(self.ground_objects.visual_metrics_for(obj).obstacle),
                self.obstacle_grid.as_mut(),
            ) {
                let _ = grid.set_dynamic_obstacle(obj.mps_x, obj.mps_y, kind);
            }
        }
    }

    /// Applies `S2C 0x2e` refresh and reconciles dynamic obstacle cell if position or obstacle kind changed.
    pub fn sync_ground_object_refresh(&mut self, pkt: &jx2_protocol::S2cObjSyncPayload) {
        let prev = self.ground_objects.get(pkt.obj_id).map(|o| {
            (
                o.mps_x,
                o.mps_y,
                self.ground_objects.visual_metrics_for(o).obstacle,
            )
        });
        self.ground_objects.apply_refresh(pkt);
        if let Some((old_x, old_y, _)) = prev.filter(|(_, _, o)| kobj_obstacle_kind(*o).is_some()) {
            self.reconcile_dynamic_obstacle_at(old_x, old_y);
        }
        if let Some(obj) = self.ground_objects.get(pkt.obj_id) {
            if let (Some(kind), Some(grid)) = (
                kobj_obstacle_kind(self.ground_objects.visual_metrics_for(obj).obstacle),
                self.obstacle_grid.as_mut(),
            ) {
                let _ = grid.set_dynamic_obstacle(obj.mps_x, obj.mps_y, kind);
            }
        }
    }

    /// Applies `S2C 0x2f` remove and mirrors `KRegion::RemoveObj` (`0x005ae9be`) dynamic obstacle clear.
    pub fn sync_ground_object_remove(&mut self, obj_id: u32) {
        let removed = self.ground_objects.get(obj_id).map(|o| {
            (
                o.mps_x,
                o.mps_y,
                self.ground_objects.visual_metrics_for(o).obstacle,
            )
        });
        if self.ground_objects.remove(obj_id) {
            if let Some((mps_x, mps_y, _)) =
                removed.filter(|(_, _, o)| kobj_obstacle_kind(*o).is_some())
            {
                self.reconcile_dynamic_obstacle_at(mps_x, mps_y);
            }
        }
    }

    fn reconcile_dynamic_obstacle_at(&mut self, mps_x: i32, mps_y: i32) {
        let target =
            jx2_render::coords::mps_to_map(jx2_render::coords::WorldMpsCoord::new_2d(mps_x, mps_y));
        let remaining_kind = self
            .ground_objects
            .iter()
            .filter_map(|obj| {
                let cell = jx2_render::coords::mps_to_map(
                    jx2_render::coords::WorldMpsCoord::new_2d(obj.mps_x, obj.mps_y),
                );
                ((cell.region, cell.cell_x, cell.cell_y)
                    == (target.region, target.cell_x, target.cell_y))
                    .then(|| {
                        kobj_obstacle_kind(self.ground_objects.visual_metrics_for(obj).obstacle)
                            .map(|k| (obj.obj_id, k))
                    })
                    .flatten()
            })
            .min_by_key(|(obj_id, _)| *obj_id)
            .map(|(_, kind)| kind);
        if let Some(grid) = self.obstacle_grid.as_mut() {
            match remaining_kind {
                Some(kind) => {
                    let _ = grid.set_dynamic_obstacle(mps_x, mps_y, kind);
                }
                None => {
                    let _ = grid.clear_dynamic_obstacle(mps_x, mps_y);
                }
            }
        }
    }

    #[must_use]
    pub fn with_skills(mut self, skills: SkillTable) -> Self {
        self.skills = skills;
        self.skill_level_cache.clear();
        self
    }

    /// Attaches the VFS used for lazy-cached `SkillLevelData` Lua resolution during missile spawns.
    pub fn set_vfs(&mut self, vfs: Arc<VirtualFileSystem>) {
        self.vfs = Some(vfs);
        self.skill_level_cache.clear();
    }

    /// Loads the world catalog used by NPC skill validation. Legacy anchor: 0x0046ce80.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, WorldError> {
        let templates = NpcTemplateTable::from_vfs(vfs)?;
        let skills = SkillTable::from_vfs(vfs)?;
        let skill_mutex = jx2_combat::SkillMutexTable::from_vfs(vfs)?;
        let missile_table = match jx2_combat::MissileTable::from_vfs(vfs) {
            Ok(table) => table,
            Err(jx2_combat::CombatError::Data(jx2_data::DataError::FileNotFound(_))) => {
                jx2_combat::MissileTable::empty()
            }
            Err(err) => return Err(WorldError::Combat(err)),
        };
        let status_titles = jx2_combat::SkillStateTitleTable::from_vfs(vfs)?;
        let mut world = Self::new(templates).with_skills(skills);
        world.skill_mutex = skill_mutex;
        world.missile_table = missile_table;
        world.status_titles = status_titles;
        world
            .ground_objects
            .set_kind_table(ObjDataKindTable::load_from_vfs(vfs));
        world.combat_formula = crate::attr_tables::GlobalCombatFormulaConfig::from_vfs(vfs);
        world.level_exp = crate::attr_tables::LevelExpTable::from_vfs(vfs);
        world.title_table = crate::attr_tables::PlayerTitleTable::from_vfs(vfs);
        world.reborn_table = crate::attr_tables::PlayerRebornTable::from_vfs(vfs);
        world.progression_tables = jx2_item::ProgressionCatalog::load_from_vfs(vfs);
        world.npc_effects = crate::player_effect::NpcEffectTable::from_vfs(vfs).unwrap_or_default();
        Ok(world)
    }

    /// Loads all 22 progression config tables from VFS into `WorldState`.
    /// See docs/evidence/character-progression-systems-parity.md (§3, §3.1).
    pub fn load_progression_tables(&mut self, vfs: &VirtualFileSystem) {
        self.progression_tables = jx2_item::ProgressionCatalog::load_from_vfs(vfs);
    }

    #[must_use]
    pub fn progression_tables(&self) -> &jx2_item::ProgressionCatalog {
        &self.progression_tables
    }

    #[must_use]
    pub fn reputation_title(&self, rank: usize) -> Option<&str> {
        self.progression_tables
            .reputation(rank)
            .map(|row| row.title.as_str())
    }

    #[must_use]
    pub fn life_level_inc(&self, level: i32) -> Option<&jx2_item::LifeLevelIncRow> {
        self.progression_tables.life_level_inc(level)
    }

    #[must_use]
    pub fn muti_exp_for_level(&self, level: i32) -> Option<i32> {
        self.progression_tables
            .muti_exp_info(level)
            .map(|row| row.exp)
    }

    /// Supplies the original VFS context to the skill-level resolver. Legacy anchor: 0x0046c051.
    pub fn resolve_skill_level(
        &self,
        vfs: &jx2_vfs::VirtualFileSystem,
        skill_id: u16,
        level: u8,
    ) -> Result<jx2_combat::SkillLevelData, WorldError> {
        Ok(self.skills.resolve_level(vfs, skill_id, level)?)
    }

    /// Spawns an entity into the world arena and links it into its loaded region if present.
    ///
    /// Rejects `dw_id == 0` with `WorldError::InvalidEntityId`.
    /// Rejects duplicate `dw_id` with `WorldError::DuplicateEntityId`.
    /// Rejects an out-of-grid cell/sub-cell position with `WorldError::InvalidCellPosition`.
    ///
    /// Note: `seed.key` is ignored and overwritten with the newly allocated generational `EntityKey`.
    /// If the destination region is not loaded yet the entity stays detached and is linked
    /// by [`Self::relink_entities`] once the region enters the pool.
    pub fn spawn_entity(&mut self, mut seed: WorldEntity) -> Result<EntityKey, WorldError> {
        if seed.dw_id == 0 {
            return Err(WorldError::InvalidEntityId);
        }
        if self.by_dw_id.contains_key(&seed.dw_id) {
            return Err(WorldError::DuplicateEntityId(seed.dw_id));
        }
        if !is_valid_position(&seed.spatial) {
            return Err(WorldError::InvalidCellPosition {
                cell_x: seed.spatial.cell_x,
                cell_y: seed.spatial.cell_y,
                dx_fixed: seed.spatial.dx_fixed,
                dy_fixed: seed.spatial.dy_fixed,
            });
        }

        let dw_id = seed.dw_id;
        let spatial = seed.spatial;
        let kind = seed.kind;

        let key = self.entities.insert_with_key(|k| {
            seed.key = k;
            seed
        });
        self.by_dw_id.insert(dw_id, key);

        // Link into the loaded region (active window or pool buffer).
        if let Some(reg) = self.subworld.get_region_mut(spatial.region) {
            reg.add_entity(key, kind, spatial.cell_x, spatial.cell_y);
            let slot = reg.slot_index();
            if let Some(entity) = self.entities.get_mut(key) {
                entity.region_slot = Some(slot);
            }
        }

        Ok(key)
    }

    /// Spawns an entity from a Kingsoft `m_NpcSettingIdx` integer (`+0x3414`).
    ///
    /// Resolves `setting_idx` by full 32-bit `g_FileName2Id` template name hash first
    /// (using `client_stats.level` from `npcs.txt`, falling back to `1` when absent or `0`),
    /// falling back to `(setting_idx >> 16)` as `template_id` and
    /// `(setting_idx & 0xFFFF)` as `level` when no hash matches.
    ///
    /// `at = None` intentionally falls back to region `(0, 0)`, cell `(0, 0)`
    /// (the local player is created there; the `0x23` login position and the first
    /// `0x25` snap then place it, see `Task-11-05-04` / `TODO(FEAT-11-05E)`).
    pub fn spawn_from_setting_idx(
        &mut self,
        dw_id: u32,
        setting_idx: u32,
        at: Option<(i32, i32)>,
    ) -> Result<EntityKey, WorldError> {
        self.spawn_from_setting_idx_with_kind(dw_id, setting_idx, at, None)
    }

    pub(crate) fn spawn_from_setting_idx_with_kind(
        &mut self,
        dw_id: u32,
        setting_idx: u32,
        at: Option<(i32, i32)>,
        kind_override: Option<NpcKind>,
    ) -> Result<EntityKey, WorldError> {
        let (template, matched_by_hash) = self
            .templates
            .resolve_by_setting_idx(setting_idx)
            .ok_or(WorldError::TemplateNotFound((setting_idx >> 16) as u16))?;
        let template_id = template.template_id;
        // `S2cNpcNormalSync` carries no level byte; on a hash match read `client_stats.level` (fallback 1).
        let level = if matched_by_hash {
            self.templates
                .client_stats(template_id)
                .map(|stats| stats.level)
                .filter(|&lvl| lvl > 0)
                .unwrap_or(1)
        } else {
            (setting_idx & 0xFFFF) as u16
        };

        let kind = kind_override.unwrap_or(template.kind);
        // TODO(FEAT-11-01C): Run/jump speeds, stature, and combat frame counts are not present in the shipped npcs.txt.
        // Use verified player speeds from player_setting.ini for players, and engine fallbacks (run: 12, jump: 20, stature: 0) for NPCs.
        let walk_speed = if kind == NpcKind::Player {
            self.templates.player_walk_speed
        } else {
            template.walk_speed
        };
        let run_speed = if kind == NpcKind::Player {
            self.templates.player_run_speed
        } else {
            12
        };
        let jump_speed = 20;

        // NOTE: entity.series is provisionally initialized from template.series_def;
        // authoritative runtime series will be updated when S2C 0x24 arrives in Task-11-05 (+0x18).
        let series = template.series_def;
        let spatial = at
            .map(|(x, y)| mps_to_map(WorldMpsCoord::new_2d(x, y)))
            .unwrap_or_default();

        let entity = WorldEntity {
            key: EntityKey::default(),
            dw_id,
            template_id,
            level,
            // Template-spawned entities carry no `0x23` identity header; the wire bytes
            // are filled by `on_player_normal_sync` for the local player.
            sex: 0,
            figure: 0,
            kind,
            series,
            camp: 0,
            route: 0,
            current_camp: 0,
            name: self
                .templates
                .resolve_display_name(&template.name)
                .to_string(),
            title: String::new(),
            tong_name: String::new(),
            tong_title: String::new(),
            tong_figure: 0,
            tong_flag: 0,
            stall_name: String::new(),
            // Template spawns have no `0x23`/`0x24` string producers yet; the wire
            // values are filled by `apply_npc_normal`/`apply_player_fields`.
            secondary_name: String::new(),
            stall_state: 0,
            custom_text_title_enabled: false,
            npc_res_type: if !template.npc_res_type.is_empty() {
                template.npc_res_type.clone()
            } else {
                template.replace_res.clone()
            },
            walk_speed,
            run_speed,
            jump_speed,
            life_percent: 100,
            equipment: EntityEquipment::default(),
            dir: 0,
            knockback_speed: 0,
            map_z: 0,
            stature_offset: 0,
            doing: NpcDoing::Stand,
            cur_frame: 0,
            total_frames: 0,
            // Prepared by `WorldSimulation::feed_network_frame` -> `WorldRenderBridge::prepare_entity_durations`
            // via `WorldEntity::prepare_action_durations`.
            action_durations: Default::default(),
            duration_fallbacks: 0,
            target_mps: None,
            spatial,
            region_slot: None,
            last_active_tick: None,
            entity_flags: 0,
            // Template-spawned entities carry no `0x23` state word; the render bit
            // stays clear until the local player's own `0x23` fills it.
            hidden_by_state_flag: false,
            attr_c1: 0,
            attr_c2: 0,
            misc_flags_f0: 0,
            duration_ticks: 0,
            min_flags: Default::default(),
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
            // Template-spawned entities carry no `0x23`; the mirror stays zeroed until
            // the local player's own `0x23` fills theirs (Task-11-05-02 requirement 10).
            player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
            master: Default::default(),
            linked: Default::default(),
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
            effective_damage: Default::default(),
            stat_sync: crate::entity::CharacterStatSync::default(),
            vital_sync: Default::default(),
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

        self.spawn_entity(entity)
    }

    /// Sets an entity's continuous World Map Pixel Space (MPS) position from a
    /// server sync (`0x23` login position, `0x25` / `0x7E`).
    ///
    /// This is the **server-authoritative** path: unlike client movement it never
    /// rejects a position. The position is committed even when the destination
    /// region is not loaded, in which case the entity is detached
    /// (`region_slot = None`) and re-linked by [`Self::relink_entities`] once the
    /// region enters the pool. If the entity is the local player, the 3x3 window
    /// is recentered around the destination first (loading the map for the local
    /// player before relinking).
    pub fn set_entity_mps_pos(
        &mut self,
        key: EntityKey,
        mps: WorldMpsCoord,
    ) -> Result<(), WorldError> {
        let new_spatial = mps_to_map(mps);
        self.apply_position(key, new_spatial, PositionSource::Server)
    }

    /// Sets an entity's discrete Region/Cell and sub-cell position from a
    /// client-side movement step.
    ///
    /// Transactional: if the destination region is not loaded, returns
    /// `WorldError::RegionNotActive` and leaves coordinates and cell references
    /// untouched, replicating the `m_RegionIndex == -1` rollback in
    /// `KNpc::MoveOneStep`.
    pub fn set_entity_subcell_pos(
        &mut self,
        key: EntityKey,
        new_spatial: MapCellCoord,
    ) -> Result<(), WorldError> {
        self.apply_position(key, new_spatial, PositionSource::Movement)
    }

    fn apply_position(
        &mut self,
        key: EntityKey,
        new_spatial: MapCellCoord,
        source: PositionSource,
    ) -> Result<(), WorldError> {
        let (old_spatial, kind, is_local, was_detached) = {
            let entity = self.entities.get(key).ok_or(WorldError::InvalidEntityId)?;
            (
                entity.spatial,
                entity.kind,
                Some(key) == self.local_player,
                entity.region_slot.is_none(),
            )
        };

        if !is_valid_position(&new_spatial) {
            return Err(WorldError::InvalidCellPosition {
                cell_x: new_spatial.cell_x,
                cell_y: new_spatial.cell_y,
                dx_fixed: new_spatial.dx_fixed,
                dy_fixed: new_spatial.dy_fixed,
            });
        }

        // ---- Same region: move the cell reference in place. ----
        if old_spatial.region == new_spatial.region {
            if !self.subworld.is_region_loaded(old_spatial.region) {
                if is_local {
                    // The local player always owns the window (triggers map load).
                    self.recenter_region_window(old_spatial.region);
                } else if source == PositionSource::Movement {
                    // An unlinked NPC cannot move; bail out and leave position untouched.
                    return Err(WorldError::RegionNotActive(old_spatial.region));
                }
            }
            if old_spatial.cell_x != new_spatial.cell_x
                || old_spatial.cell_y != new_spatial.cell_y
                || was_detached
            {
                if let Some(reg) = self.subworld.get_region_mut(new_spatial.region) {
                    if reg.entities.contains(&key) {
                        reg.move_cell_ref(
                            kind,
                            old_spatial.cell_x,
                            old_spatial.cell_y,
                            new_spatial.cell_x,
                            new_spatial.cell_y,
                        );
                    } else {
                        // Detached/orphaned entity: establish membership instead of
                        // decrementing a reference it never owned.
                        reg.add_entity(key, kind, new_spatial.cell_x, new_spatial.cell_y);
                    }
                    let slot = reg.slot_index();
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.region_slot = Some(slot);
                    }
                }
            }
            if let Some(entity) = self.entities.get_mut(key) {
                entity.spatial = new_spatial;
            }
            return Ok(());
        }

        // ---- Cross-region handover. ----
        // Local player always drives the window.
        if is_local && !self.subworld.is_region_loaded(new_spatial.region) {
            self.recenter_region_window(new_spatial.region);
        }

        // Client movement must roll back if the destination is still not loaded.
        if source == PositionSource::Movement && !self.subworld.is_region_loaded(new_spatial.region)
        {
            return Err(WorldError::RegionNotActive(new_spatial.region));
        }

        // Unlink from the old region (duplicate-safe; no-op when it was evicted).
        if let Some(old_reg) = self.subworld.get_region_mut(old_spatial.region) {
            old_reg.remove_entity(key, kind, old_spatial.cell_x, old_spatial.cell_y);
        }

        // Commit the new position. The entity is detached until linked below.
        if let Some(entity) = self.entities.get_mut(key) {
            entity.spatial = new_spatial;
            entity.region_slot = None;
        }

        if let Some(new_reg) = self.subworld.get_region_mut(new_spatial.region) {
            new_reg.add_entity(key, kind, new_spatial.cell_x, new_spatial.cell_y);
            let slot = new_reg.slot_index();
            if let Some(entity) = self.entities.get_mut(key) {
                entity.region_slot = Some(slot);
            }
        }

        if is_local && self.subworld.center_region != Some(new_spatial.region) {
            self.recenter_region_window(new_spatial.region);
        }

        Ok(())
    }

    /// Handles `S2cSyncWorld` (`0x22`) by removing non-local entities, detaching the
    /// preserved local player (`region_slot = None`), clearing transient map/cast/missile
    /// state while keeping local persistent buff effects, resetting the subworld, and
    /// loading the new center window without relinking old-map coordinates.
    pub fn sync_world(&mut self, subworld_id: u32, region_id: u32, weather: u8) {
        let preserved = self
            .local_player
            .and_then(|key| self.entities.get(key).map(|e| (key, e.dw_id)));
        let local_key = preserved.map(|(k, _)| k);
        let local_dw_id = preserved.map(|(_, id)| id);

        self.entities.retain(|key, _| Some(key) == local_key);
        self.by_dw_id.retain(|_, key| Some(*key) == local_key);
        self.entity_attrs.retain(|key, _| Some(*key) == local_key);
        self.state_effects_ac0
            .retain(|key, _| Some(*key) == local_key);
        self.state_effects_ae0
            .retain(|key, _| Some(*key) == local_key);
        self.mount_auras.retain(|key, _| Some(*key) == local_key);
        self.verified_absent_counterparts.clear();
        self.remote_counterparts.clear();
        self.local_player = local_key;
        self.selected_entity = None;
        if self
            .local_counterpart
            .is_some_and(|cp| Some(cp.entity_key) != local_key)
        {
            self.local_counterpart = None;
        }

        if let Some(entity) = local_key.and_then(|k| self.entities.get_mut(k)) {
            entity.region_slot = None;
            entity.doing = NpcDoing::Stand;
            entity.target_mps = None;
            entity.active_cast = None;
            entity.leap = None;
            entity.rush = None;
            entity.cur_frame = 0;
            entity.total_frames = 0;
            entity.knockback_speed = 0;
            entity.last_attack_target = None;
            entity.local_path_finder.reset();
            entity.overhead_feedback = Default::default();
        }

        self.obstacle_grid = None;
        self.cast_release_events.clear();
        self.sub_skill_cast_events.clear();
        self.pending_missile_spawns.clear();
        self.skill_effects.retain(|fx| {
            local_dw_id
                .is_some_and(|id| matches!(fx.persist_owner, Some((owner_id, _)) if owner_id == id))
        });
        self.pending_skill_audio.clear();
        self.ready_skill_audio.clear();
        self.pending_missile_audio.clear();
        let mut stopped_remote_persists: Vec<(u32, u16)> = self
            .active_persist_audio
            .iter()
            .copied()
            .filter(|&(owner_id, _)| Some(owner_id) != local_dw_id)
            .collect();
        stopped_remote_persists.sort_unstable();
        for (owner_dw_id, skill_id) in stopped_remote_persists {
            self.active_persist_audio.remove(&(owner_dw_id, skill_id));
            self.queue_skill_audio(SkillAudioCommand::StopPersist {
                owner_dw_id,
                skill_id,
            });
        }
        self.presented_burst_casts.clear();
        self.spawned_burst_missiles.clear();
        self.combo_windows.clear();
        self.missiles.clear();
        self.ground_objects.clear();
        self.subworld.reset(subworld_id, weather);

        let center = RegionCoord::from_region_id(region_id);
        let _ = self.subworld.recenter_window(center);
    }

    /// Recenters the 3 x 3 active region window around `new_center`.
    ///
    /// Preserves overlapping and buffered regions in the 15-slot pool.
    /// Remote entities are **never** despawned on a window shift: entities whose
    /// region is evicted are only detached (`region_slot = None`) and stay in
    /// `entities` / `by_dw_id`.
    /// All detached entities whose region is loaded are then re-linked, so an
    /// entity that was created before its region entered the pool becomes active
    /// as soon as the region loads.
    pub fn recenter_region_window(&mut self, new_center: RegionCoord) {
        for entity_key in self.subworld.recenter_window(new_center) {
            if let Some(entity) = self.entities.get_mut(entity_key) {
                entity.region_slot = None;
            }
        }
        self.relink_entities();
    }

    /// Re-links every detached entity whose region is currently loaded.
    ///
    /// This covers both entities spawned before their region entered the pool and
    /// entities detached by pool eviction. It is idempotent and safe to call at any
    /// time (e.g. after movement or protocol handling).
    pub fn relink_entities(&mut self) {
        let pending: Vec<(EntityKey, RegionCoord, i32, i32, NpcKind)> = self
            .entities
            .iter()
            .filter(|(_, entity)| entity.region_slot.is_none())
            .filter(|(_, entity)| self.subworld.is_region_loaded(entity.spatial.region))
            .map(|(key, entity)| {
                (
                    key,
                    entity.spatial.region,
                    entity.spatial.cell_x,
                    entity.spatial.cell_y,
                    entity.kind,
                )
            })
            .collect();

        for (key, region, cell_x, cell_y, kind) in pending {
            if let Some(reg) = self.subworld.get_region_mut(region) {
                reg.add_entity(key, kind, cell_x, cell_y);
                let slot = reg.slot_index();
                if let Some(entity) = self.entities.get_mut(key) {
                    entity.region_slot = Some(slot);
                }
            }
        }
    }

    /// Returns a reference to the **loaded** region matching `coord`
    /// (active 3x3 window or pool buffer).
    #[inline]
    pub fn get_region(&self, coord: RegionCoord) -> Option<&KRegion> {
        self.subworld.get_region(coord)
    }

    /// Returns a mutable reference to the **loaded** region matching `coord`.
    #[inline]
    pub fn get_region_mut(&mut self, coord: RegionCoord) -> Option<&mut KRegion> {
        self.subworld.get_region_mut(coord)
    }

    /// Returns a reference to the region only if it is inside the active 3x3 window.
    #[inline]
    pub fn get_active_region(&self, coord: RegionCoord) -> Option<&KRegion> {
        self.subworld.get_active_region(coord)
    }

    /// Retrieves an entity by its generational `EntityKey`.
    pub fn get(&self, key: EntityKey) -> Option<&WorldEntity> {
        self.entities.get(key)
    }

    /// Retrieves a mutable reference to an entity by its generational `EntityKey`.
    pub fn get_mut(&mut self, key: EntityKey) -> Option<&mut WorldEntity> {
        self.entities.get_mut(key)
    }

    /// Split-borrows a mutable entity alongside the immutable NPC template table.
    pub(crate) fn entity_and_templates_mut(
        &mut self,
        key: EntityKey,
    ) -> Option<(&mut WorldEntity, &NpcTemplateTable)> {
        self.entities
            .get_mut(key)
            .map(|entity| (entity, &self.templates))
    }

    /// Looks up the generational `EntityKey` corresponding to a server `dw_id`.
    pub fn get_by_dw_id(&self, dw_id: u32) -> Option<EntityKey> {
        self.by_dw_id.get(&dw_id).copied()
    }

    /// Returns the currently selected world entity key, if any.
    #[must_use]
    pub fn selected_entity(&self) -> Option<EntityKey> {
        self.selected_entity
    }

    /// Selects a live AOI entity by server `dw_id` (`0x0040c640..0x0040c665`),
    /// returning `false` without clearing the existing selection when missing.
    pub fn select_entity_by_dw_id(&mut self, dw_id: u32) -> bool {
        let Some(key) = self
            .get_by_dw_id(dw_id)
            .filter(|&k| self.entities.contains_key(k))
        else {
            return false;
        };
        self.selected_entity = Some(key);
        true
    }

    /// Returns all live entities currently linked inside the active 3x3 region window,
    /// deduplicated by `EntityKey` and sorted deterministically by `dw_id`.
    ///
    /// Detached entities (`region_slot == None`) and entities in the 6 inactive buffered
    /// pool slots are excluded.
    #[must_use]
    pub fn active_entities(&self) -> Vec<(EntityKey, &WorldEntity)> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for reg in self.subworld.active_regions() {
            for &key in &reg.entities {
                if seen.insert(key) {
                    if let Some(entity) = self.entities.get(key) {
                        out.push((key, entity));
                    }
                }
            }
        }
        out.sort_by_key(|(_, entity)| entity.dw_id);
        out
    }

    /// Populates `seen` and `out` with all currently active entity keys in the 9-region window,
    /// deduplicated and sorted deterministically by `dw_id`, reusing caller-owned buffers.
    pub fn collect_active_entity_keys_into(
        &self,
        seen: &mut HashSet<EntityKey>,
        out: &mut Vec<EntityKey>,
    ) {
        seen.clear();
        out.clear();
        for reg in self.subworld.active_regions() {
            for &key in &reg.entities {
                if self.entities.contains_key(key) && seen.insert(key) {
                    out.push(key);
                }
            }
        }
        out.sort_by_key(|&key| {
            self.entities
                .get(key)
                .map_or(u32::MAX, |entity| entity.dw_id)
        });
    }

    /// Evaluates relation for `viewer` and `target` using generation-safe world
    /// entity lookups for pet/master and linked-entity substitution, rows 4–5
    /// (`resolved_target.entity_flags` bits `0x0004_0000` and `0x0800_0000`) whenever
    /// the resolved viewer has a verified bound player counterpart (`0x0048eee0`),
    /// custom-camp routes, Row-9 PK predicates (`local_pk_relation_view()`),
    /// rows 10–12 mode/DWORD predicates (`relation_byte_210`, `relation_mode_211`,
    /// `relation_submode_212`, `tong_name_id`), verified conditional-peace entries
    /// (`RelationContext::{viewer_peace, target_peace}`), the resolved viewer's
    /// counterpart/team provenance, and `RelationContext::team_shortcut`.
    #[must_use]
    pub fn evaluate_relation(
        &self,
        viewer: Option<EntityKey>,
        target: Option<EntityKey>,
        ctx: &crate::relation::RelationContext,
    ) -> crate::relation::RelationOutcome {
        crate::relation::evaluate_verified_prefix_with_lookup(
            viewer.and_then(|key| self.get(key)),
            target.and_then(|key| self.get(key)),
            ctx,
            |key| self.get(key),
            &self.custom_camps,
            |resolved_viewer, resolved_target| {
                self.viewer_counterpart_view(resolved_viewer, resolved_target)
            },
            self.local_pk_relation_view(),
        )
    }

    /// Evaluates model and overhead paint eligibility for `target_key` using the verified
    /// local slot-1 counterpart viewer (`0x004efc87..0x004efcd4`).
    #[must_use]
    pub fn evaluate_visibility(
        &self,
        target_key: EntityKey,
    ) -> crate::visibility::VisibilityOutcome {
        let viewer_key = self.local_player.filter(|&key| {
            matches!(
                self.counterpart_for(key),
                CounterpartLookup::Bound(cp) if cp.slot_index == 1
            )
        });
        crate::visibility::evaluate_entity_visibility(self, viewer_key, target_key)
    }

    /// Evaluates model and overhead paint eligibility for `target_key` from an explicit
    /// `viewer_key` (`0x004efc87..0x004efe39`).
    #[must_use]
    pub fn evaluate_visibility_for_viewer(
        &self,
        viewer_key: Option<EntityKey>,
        target_key: EntityKey,
    ) -> crate::visibility::VisibilityOutcome {
        crate::visibility::evaluate_entity_visibility(self, viewer_key, target_key)
    }

    /// Records that `key` was created by a traced path with no player counterpart (ordinary `0x24`,
    /// VA `0x004e318b`), unless `key` is already bound as the local player.
    pub fn mark_counterpart_verified_absent(&mut self, key: EntityKey) {
        if self.entities.contains_key(key)
            && self.local_player != Some(key)
            && self.local_counterpart.is_none_or(|cp| cp.entity_key != key)
            && !self.remote_counterparts.contains_key(&key)
        {
            self.verified_absent_counterparts.insert(key);
        }
    }

    /// Binds a remote `KPlayer` counterpart (slot `>= 2`, `S2C 0x58`, VA `0x004ec8c0..0x004ecb55`).
    pub fn bind_remote_player_counterpart(
        &mut self,
        key: EntityKey,
        expected_dw_id: u32,
    ) -> Option<PlayerCounterpart> {
        let entity = self.entities.get(key)?;
        if entity.dw_id != expected_dw_id || self.local_player == Some(key) {
            return None;
        }
        let slot_index = if let Some(existing) = self.remote_counterparts.get(&key) {
            existing.slot_index
        } else {
            let slot = self.next_remote_counterpart_slot.max(2);
            self.next_remote_counterpart_slot = slot.wrapping_add(1).max(2);
            slot
        };
        let cp = PlayerCounterpart {
            slot_index,
            entity_key: key,
            dw_id: expected_dw_id,
        };
        self.verified_absent_counterparts.remove(&key);
        self.remote_counterparts.insert(key, cp);
        Some(cp)
    }

    fn reconcile_local_skills_owner(&mut self, owner_dw_id: Option<u32>) {
        if owner_dw_id.is_none() || self.local_skills_owner != owner_dw_id {
            self.local_skills.clear();
            self.local_statuses.clear();
            self.cooldowns.clear();
        }
        self.local_skills_owner = owner_dw_id;
    }

    /// Binds the ordinary `0x23` local player counterpart (slot `1`, VA `0x004e2a90 -> 0x00495660`)
    /// after verifying live `key` matches `expected_dw_id`. Retains existing `local_team`,
    /// `local_pk`, `local_effect_state`, `local_skills`, `local_statuses`, and `cooldowns` only
    /// when owned by the same `expected_dw_id`; otherwise initializes a confirmed-inactive roster,
    /// confirmed-zeroed PK state, clear effect state, an empty `local_skills` roster, a cleared
    /// `local_statuses` table, and cleared `cooldowns`.
    pub fn bind_local_player_counterpart(&mut self, key: EntityKey, expected_dw_id: u32) -> bool {
        let Some(entity) = self.entities.get(key) else {
            return false;
        };
        if entity.dw_id != expected_dw_id {
            return false;
        }
        self.local_player = Some(key);
        self.verified_absent_counterparts.remove(&key);
        self.remote_counterparts.remove(&key);
        self.local_counterpart = Some(PlayerCounterpart {
            slot_index: 1,
            entity_key: key,
            dw_id: expected_dw_id,
        });
        if self.local_team.owner_dw_id() != Some(expected_dw_id) {
            self.local_team = LocalTeamState::new_inactive(expected_dw_id);
        }
        if self.local_pk.owner_dw_id() != Some(expected_dw_id) {
            self.local_pk = LocalPkState::new_initialized(expected_dw_id);
        }
        if self.local_effect_state.owner_dw_id() != Some(expected_dw_id) {
            self.local_effect_state = LocalPlayerEffectState::new_clear(expected_dw_id);
        }
        if self
            .local_skills_owner
            .is_some_and(|prev| prev != expected_dw_id)
        {
            self.local_task_0x602 = None;
            self.local_reborn_hi = None;
            self.local_faction = None;
            self.local_momentum = 0;
            self.pending_momentum_notifications.clear();
            self.local_meridian = MeridianState::default();
            self.local_fair = FairState::default();
            for slot in &mut self.collection_slots {
                slot.clear();
            }
            self.local_charm_state = CharmState::default();
            self.loaded_local_effect_3e = None;
        }
        self.reconcile_local_skills_owner(Some(expected_dw_id));
        let (reborn_hi, cultural_hi) = self.local_reborn_hi.unwrap_or((0, 0));
        let local_faction = self.local_faction;
        if let Some(entity) = self.entities.get_mut(key) {
            entity.reborn_hi = reborn_hi;
            entity.cultural_hi = cultural_hi;
            if let Some(faction) = local_faction {
                entity.stat_sync.faction = faction;
            }
        }
        true
    }

    /// Clears the live local counterpart binding (and optionally drops team/PK/effect/`local_skills`/
    /// `local_statuses`/`cooldowns` ownership on identity replacement or teardown).
    pub fn unbind_local_player_counterpart(&mut self, clear_team: bool) {
        if clear_team {
            if let Some(entity) = self.local_player.and_then(|key| self.entities.get_mut(key)) {
                entity.reborn_hi = 0;
                entity.cultural_hi = 0;
                entity.stat_sync.faction = 0;
            }
        }
        self.local_player = None;
        self.selected_entity = None;
        self.local_counterpart = None;
        if clear_team {
            self.local_team = LocalTeamState::Unowned;
            self.local_pk = LocalPkState::Unowned;
            self.local_effect_state = LocalPlayerEffectState::Unowned;
            self.local_task_0x602 = None;
            self.local_reborn_hi = None;
            self.local_faction = None;
            self.local_momentum = 0;
            self.pending_momentum_notifications.clear();
            self.local_meridian = MeridianState::default();
            self.local_fair = FairState::default();
            for slot in &mut self.collection_slots {
                slot.clear();
            }
            self.local_charm_state = CharmState::default();
            self.loaded_local_effect_3e = None;
            self.reconcile_local_skills_owner(None);
        }
    }

    /// Applies one decoded `0x39` (`S2cTeamSync`) event to the verified live local counterpart.
    ///
    /// When `local_counterpart` is unbound (e.g. before initial `0x23` bind or after
    /// `ItemSessionReset` / role switch) or its cached entity key is stale, membership-mutating
    /// subtypes (`0, 1, 2, 3, 5, 10`) downgrade any retained `Owned` roster to
    /// `TeamRosterAuthority::Unavailable` (VA `0x00494430`, `0x004eae30`).
    pub fn apply_team_sync(&mut self, sub_cmd: u8, payload: &[u8]) {
        let Some(cp) = self.local_counterpart else {
            self.local_team.note_detached_sync(sub_cmd);
            return;
        };
        let Some((owner_flags, owner_name, owner_camp, owner_attr)) = self
            .entities
            .get(cp.entity_key)
            .filter(|entity| entity.dw_id == cp.dw_id)
            .map(|entity| {
                (
                    entity.entity_flags,
                    if sub_cmd == 2 {
                        entity.name.clone()
                    } else {
                        String::new()
                    },
                    entity.camp,
                    entity.level as u8,
                )
            })
        else {
            self.local_counterpart = None;
            self.local_team.note_detached_sync(sub_cmd);
            return;
        };
        let local_pk = self.local_pk_relation_view();
        let owner_ctx = LocalTeamOwnerContext {
            entity_flags: owner_flags,
            name: &owner_name,
            camp: owner_camp,
            attr: owner_attr,
            // `KNpc` does not yet mirror `player+0x1c8` / task `0x602` route byte.
            route: 0,
            local_pk,
        };
        let result = self
            .local_team
            .apply_sync(cp.dw_id, owner_ctx, sub_cmd, payload);
        if let Some(entity) = self.entities.get_mut(cp.entity_key) {
            if let Some(set_flag) = result.owner_flag_2000 {
                if set_flag {
                    entity.entity_flags |= NPC_FLAG_TEAM_SNAPSHOT_BIT;
                } else {
                    entity.entity_flags &= !NPC_FLAG_TEAM_SNAPSHOT_BIT;
                }
            }
            if let Some(set_flag) = result.owner_flag_800 {
                if set_flag {
                    entity.entity_flags |= NPC_FLAG_TEAM_LEADER_BIT;
                } else {
                    entity.entity_flags &= !NPC_FLAG_TEAM_LEADER_BIT;
                }
            }
        }
    }

    /// Records `S2C 0x50` task `0x602` (`1538`) for `reborn` / `cultural` resolution.
    pub fn set_local_task_0x602(&mut self, value: i32) {
        self.local_task_0x602 = Some(value);
    }

    /// Records `S2C 0x87` `(reborn_hi, cultural_hi)` on `WorldState` and mirrors it to `local_player` if bound.
    pub fn set_local_reborn_hi(&mut self, reborn_hi: u8, cultural_hi: u8) {
        self.local_reborn_hi = Some((reborn_hi, cultural_hi));
        if let Some(entity) = self.local_player.and_then(|key| self.entities.get_mut(key)) {
            entity.reborn_hi = reborn_hi;
            entity.cultural_hi = cultural_hi;
        }
    }

    #[must_use]
    pub fn local_task_0x602(&self) -> Option<i32> {
        self.local_task_0x602
    }

    /// Resolves effective `reborn` (`0..=10`) per `z_unpacked.exe 0x00582830`:
    /// `if reborn_hi != 0 { reborn_hi + 5 } else { task(0x602) & 0xff }`.
    /// Returns `None` before either `S2C 0x87` or `S2C 0x50` (`task 0x602`) is synced.
    #[must_use]
    pub fn local_effective_reborn(&self) -> Option<u8> {
        let entity = self.local_player.and_then(|key| self.get(key))?;
        if entity.reborn_hi != 0 {
            Some(entity.reborn_hi.saturating_add(5))
        } else if let Some(task_val) = self.local_task_0x602 {
            Some((task_val & 0xff) as u8)
        } else if self.local_reborn_hi.is_some() {
            Some(0)
        } else {
            None
        }
    }

    /// Resolves effective `cultural` (`Môn Hội`) per `z_unpacked.exe 0x00414ce1..0x00414d3f`:
    /// `if reborn_hi != 0 { cultural_hi } else { (task(0x602) >> 8) & 0xff }` (`0` if `task 0x602` unsynced).
    /// Returns `None` before either `S2C 0x87` or `S2C 0x50` (`task 0x602`) is synced.
    #[must_use]
    pub fn local_effective_cultural(&self) -> Option<u8> {
        let entity = self.local_player.and_then(|key| self.get(key))?;
        if entity.reborn_hi != 0 {
            Some(entity.cultural_hi)
        } else if let Some(task_val) = self.local_task_0x602 {
            Some(((task_val >> 8) & 0xff) as u8)
        } else if self.local_reborn_hi.is_some() {
            Some(0)
        } else {
            None
        }
    }

    /// Resolves `(genre, detail)` via `\settings\player\title.txt`.
    #[must_use]
    pub fn resolve_title(&self, genre: u8, detail: u16) -> Option<&str> {
        self.title_table.get(genre, detail)
    }

    /// Projects the local player's equipment eligibility context, or `None` before `S2C 0x23`.
    pub fn local_equip_context(&self) -> Option<LocalEquipContext> {
        let key = self.local_player?;
        let entity = self.entities.get(key)?;
        Some(LocalEquipContext {
            level: entity.level,
            reborn_count: self.local_effective_reborn().map(u16::from),
            equip_level_reduction: entity.stat_sync.equip_level_reduction,
            sex: entity.sex,
            figure: entity.figure,
            route: entity.route,
            allowed_weapon_mask: entity.stat_sync.allowed_weapon_mask,
            pk_mode: self.local_pk.normal_pk_mode(),
            // U-1, U-2, U-4: unobserved upstream writers deferred to server validation.
            slot_lock_mask: None,
            faction_reputation: None,
            task_6b3_state: None,
            costume_appearance_valid: None,
        })
    }

    /// Projects the local player's server-confirmed stat allocation state, or `None` before `S2C 0x23`.
    pub fn local_stat_allocation_state(&self) -> Option<LocalStatAllocationState> {
        let key = self.local_player?;
        let entity = self.entities.get(key)?;
        Some(LocalStatAllocationState {
            confirmed_remain_points: entity.stat_sync.unspent_stat_points,
            confirmed_base_stats: entity.stat_sync.confirmed_base,
            effective_stats: entity.stat_sync.effective,
            anti_addiction: entity.player_normal_sync_mirror.anti_addiction,
            external_injury: entity.stat_sync.external_injury,
            internal_injury: entity.stat_sync.internal_injury,
            reborn_stat_cap: self
                .local_effective_reborn()
                .and_then(|r| self.reborn_table.stat_cap(r)),
            doing: entity.doing,
        })
    }

    /// Local F3 combat values; `None` until the local player is bound.
    #[must_use]
    pub fn local_combat_attributes(&self) -> Option<LocalCombatAttributes> {
        let entity = self.local_player.and_then(|key| self.get(key))?;
        let c = entity.stat_sync.combat_attrs;
        let stats = entity.stat_sync.effective;
        let reborn = self.local_effective_reborn().unwrap_or(0);
        Some(LocalCombatAttributes {
            fixed_damage: c.fixed_damage,
            accuracy: self
                .combat_formula
                .accuracy(reborn, entity.level, stats, c.accuracy_bonus),
            outer_def_pct: c.outer_def_pct,
            outer_def_flat: c.outer_def_flat,
            inner_def_pct: c.inner_def_pct,
            inner_def_flat: c.inner_def_flat,
            dodge: self
                .combat_formula
                .dodge(reborn, entity.level, stats, c.dodge_bonus),
            fatal_strike: c.fatal_strike,
            crit_rate: c.crit_rate,
            crit_def: c.crit_def,
            crit_dmg_bonus: c.crit_dmg_bonus,
            crit_dmg_red: c.crit_dmg_red,
            armor_pierce: c.armor_pierce,
            dmg_negation: c.dmg_negation,
            cast_speed: c.cast_speed,
            attack_speed: c.attack_speed,
            walk_speed: c.walk_speed_attr.map_or(entity.walk_speed, u16::from),
            run_speed: c.run_speed_attr.map_or(entity.run_speed, u16::from),
            element_attack: c.element_attack,
            element_defend: c.element_defend,
        })
    }

    /// EXP needed for the local player's next level (`uplevel.txt`, keyed by `reborn_hi` `0..=5`).
    #[must_use]
    pub fn local_next_level_exp(&self) -> Option<i64> {
        let entity = self.local_player.and_then(|key| self.get(key))?;
        self.level_exp
            .next_level_exp(entity.level, entity.reborn_hi)
    }

    /// Updates local `WorldEntity` guild identity from `S2C 0x62 sub 0x28` (`0x005a5840..0x005a58a9`).
    pub fn apply_local_tong_base_info(
        &mut self,
        tong_name: String,
        tong_title: String,
        tong_figure: u32,
        tong_flag: u8,
    ) -> bool {
        let Some(key) = self.local_player else {
            return false;
        };
        let Some(entity) = self.entities.get_mut(key) else {
            return false;
        };
        entity.tong_name = tong_name;
        entity.tong_title = tong_title;
        entity.tong_figure = tong_figure;
        entity.tong_flag = tong_flag;
        true
    }

    /// Clears local `WorldEntity` guild identity (`0x005a5ea0 -> 0x005a8880(0)`).
    pub fn clear_local_tong_identity(&mut self) -> bool {
        let Some(key) = self.local_player else {
            return false;
        };
        let Some(entity) = self.entities.get_mut(key) else {
            return false;
        };
        entity.tong_name_id = Some(0);
        entity.tong_figure = 0;
        entity.tong_flag = 0;
        entity.tong_name.clear();
        entity.tong_title.clear();
        true
    }

    /// Applies one decoded `0x3A` (`S2cPlayerPkSync`) event to the verified live local counterpart.
    ///
    /// When `local_counterpart` is unbound (e.g. before initial `0x23` bind or after
    /// `ItemSessionReset` / role switch) or its cached entity key is stale, Row-9-mutating
    /// sub-commands (`3 | 4`) downgrade any retained `Owned` PK state to
    /// `PkStateAuthority::Unavailable`.
    pub fn apply_player_pk_sync(&mut self, sub_cmd: u8, payload: &[u8]) {
        let Some(cp) = self.local_counterpart else {
            self.local_pk.note_detached_sync(sub_cmd);
            return;
        };
        if self
            .entities
            .get(cp.entity_key)
            .is_none_or(|entity| entity.dw_id != cp.dw_id)
        {
            self.local_counterpart = None;
            self.local_pk.note_detached_sync(sub_cmd);
            return;
        }
        self.local_pk.apply_sync(cp.dw_id, sub_cmd, payload);
    }

    /// Sets local `KPlayerPK` PK value (`0x23 aux_0c`, `0x0053cdc0`) for the verified owner.
    pub fn set_local_pk_value(&mut self, expected_owner_dw_id: u32, raw: i8) {
        self.local_pk.set_pk_value(expected_owner_dw_id, raw);
    }

    /// Read-only view of local player PK state (`normal_pk_mode`, `normal_pk_submode`, `pk_value`).
    #[must_use]
    pub fn local_pk_state(&self) -> &LocalPkState {
        &self.local_pk
    }

    /// Returns verified counterpart provenance for `key` (consumed by relation rows 3–5, 8,
    /// and 9, and `visibility.rs`).
    #[must_use]
    pub fn counterpart_for(&self, key: EntityKey) -> CounterpartLookup {
        let Some(entity) = self.entities.get(key) else {
            return CounterpartLookup::Unavailable;
        };
        if let Some(cp) = self.local_counterpart {
            if cp.entity_key == key && cp.dw_id == entity.dw_id {
                return CounterpartLookup::Bound(cp);
            }
        }
        if let Some(cp) = self.remote_counterparts.get(&key).copied() {
            if cp.entity_key == key && cp.dw_id == entity.dw_id {
                return CounterpartLookup::Bound(cp);
            }
        }
        if self.verified_absent_counterparts.contains(&key) {
            CounterpartLookup::VerifiedAbsent
        } else {
            CounterpartLookup::Unavailable
        }
    }

    /// Queries the live local counterpart's team roster for `target_dw_id`.
    #[must_use]
    pub fn local_team_membership(&self, target_dw_id: u32) -> TeamMembership {
        let Some(cp) = self.local_counterpart else {
            return TeamMembership::Unavailable;
        };
        if self
            .entities
            .get(cp.entity_key)
            .is_none_or(|entity| entity.dw_id != cp.dw_id)
        {
            return TeamMembership::Unavailable;
        }
        self.local_team.query_member(cp.dw_id, target_dw_id)
    }

    /// Read-only view of local team roster state (for diagnostics and downstream consumers).
    #[must_use]
    pub fn local_team_state(&self) -> &LocalTeamState {
        &self.local_team
    }

    /// Consumed by relation.rs Row-9 evaluation (TASK-11-06-60).
    #[must_use]
    pub fn local_pk_relation_view(&self) -> LocalPkRelationView {
        let Some(cp) = self.local_counterpart else {
            return LocalPkRelationView::Unavailable;
        };
        if self
            .entities
            .get(cp.entity_key)
            .is_none_or(|entity| entity.dw_id != cp.dw_id)
        {
            return LocalPkRelationView::Unavailable;
        }
        self.local_pk.relation_view(cp.dw_id)
    }

    /// Applies one idempotent U-8 sleep-bit update (`KPlayer+0x668c` bit `4`) for the live
    /// slot-1 local counterpart (`TASK-11-06-61`), stamping `current_tick` on clear (`0x004eed00`).
    pub fn apply_local_sleep_bit(
        &mut self,
        expected_owner_dw_id: u32,
        set: bool,
    ) -> PlayerSleepTransition {
        self.apply_local_sleep_bit_at(expected_owner_dw_id, set, self.current_tick)
    }

    /// Timestamped sleep-bit update (`apply_sleep_bit_at`) that resolves the attached `.3e`
    /// resource via `NpcEffectTable::load_transition_effect_3e` when VFS is present.
    pub fn apply_local_sleep_bit_at(
        &mut self,
        expected_owner_dw_id: u32,
        set: bool,
        now_tick: u64,
    ) -> PlayerSleepTransition {
        let Some(cp) = self.local_counterpart else {
            return PlayerSleepTransition::Unchanged;
        };
        if cp.dw_id != expected_owner_dw_id
            || self
                .entities
                .get(cp.entity_key)
                .is_none_or(|entity| entity.dw_id != cp.dw_id)
        {
            return PlayerSleepTransition::Unchanged;
        }
        let transition =
            self.local_effect_state
                .apply_sleep_bit_at(expected_owner_dw_id, set, now_tick);
        match transition {
            PlayerSleepTransition::Attached { .. } => {
                if let Some(vfs) = self.vfs.as_ref() {
                    if let Ok(Some((path, _))) =
                        self.npc_effects.load_transition_effect_3e(vfs, transition)
                    {
                        self.loaded_local_effect_3e = Some(path);
                    }
                }
            }
            PlayerSleepTransition::Detached { .. } => {
                self.loaded_local_effect_3e = None;
            }
            PlayerSleepTransition::Unchanged => {}
        }
        transition
    }

    /// Active `.3e` resource IDs on the local slot-1 player (`player_effect.rs`).
    #[must_use]
    pub fn active_local_effect_resource_ids(&self) -> Vec<u32> {
        self.local_effect_state.active_effect_resource_ids()
    }

    /// Last resolved transition `.3e` asset path for local sleep effect, if loaded.
    #[must_use]
    pub fn loaded_local_effect_3e_path(&self) -> Option<&str> {
        self.loaded_local_effect_3e.as_deref()
    }

    /// Sets an entity attribute value (`S2C 0x70` / `S2C 0x34`).
    pub fn set_entity_attr(&mut self, key: EntityKey, attr_id: u32, value: i32) {
        if !self.entities.contains_key(key) {
            return;
        }
        self.entity_attrs
            .entry(key)
            .or_default()
            .insert(attr_id, value);
    }

    /// Queries an entity attribute value stored via `S2C 0x70` / `S2C 0x34`.
    #[must_use]
    pub fn entity_attr(&self, key: EntityKey, attr_id: u32) -> Option<i32> {
        self.entity_attrs
            .get(&key)
            .and_then(|map| map.get(&attr_id).copied())
    }

    /// Builds [`jx2_combat::SecondarySpeedModifiers`] for `key` and `skill_id` from
    /// `LocalSkillRoster` (`field_0`/`field_2` for the local player) and `S2C 0x70`/`0x34`
    /// entity attributes (`0x97`, `0x98`, `0x93`, `0xa2`, `0x153..=0x157`).
    // See docs/evidence/missile-wait-time-attack-speed-scaling.md §2.3.
    #[must_use]
    pub fn secondary_speed_modifiers(
        &self,
        key: EntityKey,
        skill_id: u16,
    ) -> jx2_combat::SecondarySpeedModifiers {
        let mut mods = if Some(key) == self.local_player {
            jx2_combat::SecondarySpeedModifiers::from_roster(&self.local_skills, skill_id)
        } else {
            jx2_combat::SecondarySpeedModifiers {
                skill_id,
                ..Default::default()
            }
        };
        let attr = |id: u32| self.entity_attr(key, id).unwrap_or(0);
        mods.attr_97_burst_slow = attr(0x97);
        mods.attr_98_ankylose_neg = attr(0x98);
        mods.attr_93_burst_neg = attr(0x93);
        mods.attr_a2_ankylose_speed = attr(0xa2);
        mods.per_skill_speed_slots = [
            attr(0x153) as u32,
            attr(0x154) as u32,
            attr(0x155) as u32,
            attr(0x156) as u32,
            attr(0x157) as u32,
        ];
        mods
    }

    /// Builds [`jx2_combat::CooldownEquipmentModifiers`] for the local player from
    /// `S2C 0x70`/`0x34` entity attributes and `S2C 0x6e` `local_skills` (`0x0051a80a..0x0051aa1b`).
    // See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md §2, Addendum (2026-12-18).
    #[must_use]
    pub fn cooldown_equipment_modifiers(
        &self,
        skill_id: u16,
    ) -> jx2_combat::CooldownEquipmentModifiers {
        let attr = |id: u32| {
            self.local_player
                .and_then(|key| self.entity_attr(key, id))
                .unwrap_or(0)
        };
        jx2_combat::CooldownEquipmentModifiers {
            instant_reset_chance: attr(0x16f),
            skill_cd_reduction_slots: [
                attr(0x14d) as u32,
                attr(0x14e) as u32,
                attr(0x14f) as u32,
                attr(0x150) as u32,
                attr(0x151) as u32,
                attr(0x152) as u32,
            ],
            skill_cd_extension_slots: [
                attr(0x1ee) as u32,
                attr(0x1ef) as u32,
                attr(0x1f0) as u32,
                attr(0x1f1) as u32,
                attr(0x1f2) as u32,
            ],
            global_pct_modifier: attr(0x3c),
            global_flat_reduction: attr(0x96),
            style10_flat_reduction: attr(0x7c),
            skill_timing_adjust: self.local_skills.timing_adjust(skill_id),
        }
    }

    /// Records a local skill cooldown with equipment modifiers and an explicit `0..100` reset roll.
    pub fn record_local_skill_cooldown_with_roll(
        &mut self,
        skill_id: u16,
        now_tick: u64,
        action_offset: u32,
        base_delay: i32,
        reset_roll_0_to_99: u32,
    ) -> bool {
        let skill_style1 = self.skills.get(skill_id).map_or(0, |def| def.style1);
        let mods = self.cooldown_equipment_modifiers(skill_id);
        self.cooldowns.record_cooldown_with_equipment(
            skill_id,
            skill_style1,
            now_tick,
            action_offset,
            base_delay,
            0,
            0,
            &mods,
            reset_roll_0_to_99,
        )
    }

    /// Records a local skill cooldown with equipment modifiers (`0x0051a80a..0x0051aa9d`).
    pub fn record_local_skill_cooldown(
        &mut self,
        skill_id: u16,
        now_tick: u64,
        action_offset: u32,
        base_delay: i32,
    ) -> bool {
        self.cooldown_rng_state = self
            .cooldown_rng_state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let roll = self.cooldown_rng_state % 100;
        self.record_local_skill_cooldown_with_roll(
            skill_id,
            now_tick,
            action_offset,
            base_delay,
            roll,
        )
    }

    /// Updates the 7 global feature flags latched from `S2C 0x23 +0xec`.
    pub fn set_global_feature_flags(&mut self, word: u16) {
        self.global_feature_flags = decode_feature_flags(word);
    }

    /// Returns the 7 global feature flags latched from `S2C 0x23 +0xec` (public API for FEAT-13/15).
    #[must_use]
    pub fn global_feature_flags(&self) -> [bool; 7] {
        self.global_feature_flags
    }

    /// Stores `KNpcRes::0x4fb870` aux parameters (`0x24 +0x59..+0x5d`) in entity attrs `0x10_2428`/`0x10_2429`.
    pub fn set_npc_res_aux(&mut self, key: EntityKey, aux_i8: i8, aux_u32: u32) {
        self.set_entity_attr(key, 0x10_2428, i32::from(aux_i8));
        self.set_entity_attr(key, 0x10_2429, aux_u32 as i32);
    }

    /// Returns `(aux_i8, aux_u32)` stored by `set_npc_res_aux`, if present.
    #[must_use]
    pub fn npc_res_aux(&self, key: EntityKey) -> Option<(i8, u32)> {
        let a = self.entity_attr(key, 0x10_2428)? as i8;
        let b = self.entity_attr(key, 0x10_2429)? as u32;
        Some((a, b))
    }

    /// Inserts an effect ID into `[KNpc+0xac0]` (`S2C 0x34` tag `0x6c`).
    pub fn set_entity_state_effect_ac0(&mut self, key: EntityKey, effect_id: i32) {
        if !self.entities.contains_key(key) {
            return;
        }
        self.state_effects_ac0
            .entry(key)
            .or_default()
            .insert(effect_id);
    }

    /// Removes an effect ID from `[KNpc+0xac0]` (`S2C 0x34` tag `0x6d`).
    pub fn clear_entity_state_effect_ac0(&mut self, key: EntityKey, effect_id: i32) {
        if let Some(set) = self.state_effects_ac0.get_mut(&key) {
            set.remove(&effect_id);
        }
    }

    /// Queries active effect IDs stored in `[KNpc+0xac0]`.
    #[must_use]
    pub fn entity_state_effects_ac0(&self, key: EntityKey) -> Option<&BTreeSet<i32>> {
        self.state_effects_ac0.get(&key)
    }

    /// Inserts an effect ID into `[KNpc+0xae0]` (`S2C 0x34` tag `0x7c`).
    pub fn set_entity_state_effect_ae0(&mut self, key: EntityKey, effect_id: i32) {
        if !self.entities.contains_key(key) {
            return;
        }
        self.state_effects_ae0
            .entry(key)
            .or_default()
            .insert(effect_id);
    }

    /// Removes an effect ID from `[KNpc+0xae0]` (`S2C 0x34` tag `0x7d`).
    pub fn clear_entity_state_effect_ae0(&mut self, key: EntityKey, effect_id: i32) {
        if let Some(set) = self.state_effects_ae0.get_mut(&key) {
            set.remove(&effect_id);
        }
    }

    /// Queries active effect IDs stored in `[KNpc+0xae0]`.
    #[must_use]
    pub fn entity_state_effects_ae0(&self, key: EntityKey) -> Option<&BTreeSet<i32>> {
        self.state_effects_ae0.get(&key)
    }

    /// Records `(mount_aura_byte_c3, flag_c4_nonzero, mount_aura_word_c5)` from `S2C 0x24`.
    pub fn set_mount_aura(&mut self, key: EntityKey, byte_c3: u8, active: bool, word_c5: u16) {
        if !self.entities.contains_key(key) {
            return;
        }
        self.mount_auras.insert(key, (byte_c3, active, word_c5));
    }

    /// Queries mount aura triple `(byte_c3, active, word_c5)` synced by `S2C 0x24`.
    #[must_use]
    pub fn mount_aura(&self, key: EntityKey) -> Option<(u8, bool, u16)> {
        self.mount_auras.get(&key).copied()
    }

    /// Records the local player's faction synced by `S2C 0x41`.
    pub fn set_local_faction(&mut self, faction: u8) {
        self.local_faction = Some(faction);
        if let Some(entity) = self.local_player.and_then(|k| self.entities.get_mut(k)) {
            entity.stat_sync.faction = faction;
        }
    }

    /// Local player faction synced by `S2C 0x41`.
    #[must_use]
    pub fn local_faction(&self) -> Option<u8> {
        self.local_faction
    }

    /// Local player Account Gold Coin (`IB Xu`, `KPlayer+0x65e4`) synced by `S2C 0x34` tags `0x59`/`0x5a`.
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.3 (public library API for `TASK-14-09-03`).
    #[must_use]
    pub fn local_ib_gold_coin(&self) -> u32 {
        self.local_player
            .and_then(|key| self.entities.get(key))
            .map_or(0, |entity| entity.ib_gold_coin)
    }

    /// Local player `CollectionCoin` (`0x0048ad70`) synced by `S2C 0x34` tags `0x5b`/`0x5c`.
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.3 (public library API for `TASK-14-09-03`).
    #[must_use]
    pub fn local_collection_coin(&self) -> u32 {
        self.local_player
            .and_then(|key| self.entities.get(key))
            .map_or(0, |entity| entity.collection_coin)
    }

    /// Updates local Momentum (`S2C 0x32` sub `0x32`); queues `CDC 0x0f` notification on change.
    pub fn set_local_momentum(&mut self, value: u32) {
        if self.local_momentum != value {
            self.local_momentum = value;
            self.pending_momentum_notifications.push(value);
        }
    }

    #[must_use]
    pub const fn local_momentum(&self) -> u32 {
        self.local_momentum
    }

    pub fn drain_momentum_notifications(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.pending_momentum_notifications)
    }

    /// Read-only Momentum cast-context seam (production consumer: `TASK-13-22-02` `game_session.rs` -> `TASK-13-22-01` `validator.rs`).
    #[must_use]
    pub fn momentum_cast_context(&self) -> Option<i32> {
        self.local_player.map(|_| self.local_momentum as i32)
    }

    /// Applies Meridian `KPlayerTask` (`2933`, `2934`, `2947..=2950`). Returns `true` if matched.
    pub fn apply_meridian_task(&mut self, task_id: u32, value: i32) -> bool {
        match task_id {
            2933 => self.local_meridian.level = value,
            2934 => self.local_meridian.zhen_qi = value,
            2947..=2950 => self.local_meridian.node_levels[(task_id - 2947) as usize] = value,
            _ => return false,
        }
        true
    }

    #[must_use]
    pub const fn local_meridian(&self) -> MeridianState {
        self.local_meridian
    }

    /// Applies Fair `KPlayerTask` (`3510`, `3230`). Returns `true` if matched.
    pub fn apply_fair_task(&mut self, task_id: u32, value: i32) -> bool {
        match task_id {
            3510 => self.local_fair.level = value,
            3230 => self.local_fair.star = value,
            _ => return false,
        }
        true
    }

    /// Sets Fair status (deferred `GetGameData 0x89` / `0x004139e7` `[eax+0x36d2dc]` seam;
    /// no production S2C caller in `TASK-11-10-02`/`03`/`TASK-15-41-01..03` yet).
    pub fn set_fair_status(&mut self, value: u32) {
        self.local_fair.status = value;
    }

    #[must_use]
    pub const fn local_fair(&self) -> FairState {
        self.local_fair
    }

    /// Stores `S2C 0x92` collection payload for `slot` (`0..6`), clamping length to `0x400` bytes.
    pub fn set_collection_slot(&mut self, slot: u8, mut data: Vec<u8>) {
        if let Some(dst) = self.collection_slots.get_mut(usize::from(slot)) {
            data.truncate(COLLECTION_SLOT_MAX_BYTES);
            *dst = data;
        }
    }

    /// Returns stored non-empty `S2C 0x92` collection payload for `slot` (`0..6`).
    #[must_use]
    pub fn collection_slot(&self, slot: u8) -> Option<&[u8]> {
        self.collection_slots
            .get(usize::from(slot))
            .filter(|buf| !buf.is_empty())
            .map(Vec::as_slice)
    }

    /// Compatibility forwarding alias to [`Self::collection_slot`] for existing `jx2-screens` callers
    /// (removable in a post-`TASK-15-41-01..03` cleanup once `jx2-screens` migrates; `TASK-15-41-01..03` does not edit `jx2-world`).
    #[must_use]
    pub fn local_save_blob(&self, category: u8) -> Option<&[u8]> {
        self.collection_slot(category)
    }

    /// Stores clamped `S2C 0xa4` `KPlayerCharm` state (`0x0053d2d0`).
    pub fn set_local_charm_state(&mut self, state: CharmState) {
        self.local_charm_state = state;
    }

    #[must_use]
    pub const fn local_charm_state(&self) -> CharmState {
        self.local_charm_state
    }

    /// Read-only view of local slot-1 player sleep-effect state (public library API for `TASK-11-06-08`).
    #[must_use]
    pub fn local_effect_state(&self) -> LocalPlayerEffectState {
        self.local_effect_state
    }

    #[must_use]
    pub(crate) fn viewer_counterpart_view(
        &self,
        resolved_viewer: &WorldEntity,
        resolved_target: &WorldEntity,
    ) -> crate::relation::ViewerCounterpartView {
        match self.counterpart_for(resolved_viewer.key) {
            CounterpartLookup::Bound(cp) => crate::relation::ViewerCounterpartView::Bound {
                slot_index: cp.slot_index,
                target_membership: self
                    .local_team
                    .query_member(cp.dw_id, resolved_target.dw_id),
            },
            CounterpartLookup::VerifiedAbsent => {
                crate::relation::ViewerCounterpartView::VerifiedAbsent
            }
            CounterpartLookup::Unavailable => crate::relation::ViewerCounterpartView::Unavailable,
        }
    }

    /// Returns a borrow of the shared ordered-pair custom-camp lookup.
    #[must_use]
    pub fn custom_camp_table(&self) -> &CustomCampTable {
        &self.custom_camps
    }

    /// S2C 0x88 (VA 0x004ed4a0 -> 0x005b5290) mutates the shared ordered-pair table.
    /// Negative values delete existing entries; zero/nonnegative overwrite existing;
    /// only positive values insert absent pairs. No entity lookup is required.
    pub fn update_custom_camp_entry(&mut self, key1: u32, key2: u32, value: i32) {
        self.custom_camps.update(key1, key2, value);
    }

    /// S2C 0x89 (VA 0x004ed547) writes NPC +0xb0 for a resolved dw_id, including zero.
    /// Returns false for a missing/stale entity; does not create an entity or exclude local players.
    pub fn set_custom_camp_by_dw_id(&mut self, dw_id: u32, value: u32) -> bool {
        let Some(key) = self.by_dw_id.get(&dw_id).copied() else {
            return false;
        };
        let Some(entity) = self.entities.get_mut(key) else {
            return false;
        };
        entity.custom_camp = Some(value);
        true
    }

    /// Updates `WorldEntity.secondary_name` (stall banner) for `npc_dw_id` (`S2C 0x59` / `0x5b`,
    /// `z_unpacked.exe 0x004ecdb0 -> KNpc::SetStallName 0x004abc00`).
    pub fn set_entity_stall_banner(&mut self, npc_dw_id: u32, banner_utf8: String) -> bool {
        let Some(key) = self.by_dw_id.get(&npc_dw_id).copied() else {
            return false;
        };
        let Some(entity) = self.entities.get_mut(key) else {
            return false;
        };
        entity.secondary_name = banner_utf8;
        true
    }

    /// Returns the entity's current `stall_state` (`KNpc+0x2a8`), or `None` if not in world.
    #[must_use]
    pub fn entity_stall_state(&self, npc_dw_id: u32) -> Option<u8> {
        let key = self.by_dw_id.get(&npc_dw_id).copied()?;
        self.entities.get(key).map(|entity| entity.stall_state)
    }

    /// Returns parsed `npcs.txt` client stats for the entity's `template_id`, if present.
    #[must_use]
    pub fn npc_client_stats(&self, key: EntityKey) -> Option<&crate::template::NpcClientStats> {
        let entity = self.entities.get(key)?;
        self.templates.client_stats(entity.template_id)
    }

    /// Returns the entity's current overhead stall banner (`WorldEntity.secondary_name`), or `None` if not in world.
    #[must_use]
    pub fn entity_stall_banner(&self, npc_dw_id: u32) -> Option<&str> {
        let key = self.by_dw_id.get(&npc_dw_id).copied()?;
        self.entities
            .get(key)
            .map(|entity| entity.secondary_name.as_str())
    }

    /// Returns the total count of entities in the world arena.
    pub fn entity_count(&self) -> usize {
        self.entities.len()
    }

    /// Recomputes overhead quest markers on all live NPCs using `lookup(npc_name)`,
    /// clearing markers for the local player, dead/corpse entities, players, monsters,
    /// and unnamed entities.
    pub fn sync_npc_quest_markers(&mut self, lookup: impl Fn(&str) -> Option<NpcQuestMarker>) {
        let local_player = self.local_player;
        for (key, entity) in &mut self.entities {
            let excluded = Some(key) == local_player
                || matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse)
                || matches!(
                    entity.kind,
                    NpcKind::Player | NpcKind::Monster | NpcKind::MonsterLow
                )
                || entity.name.trim().is_empty();
            entity.quest_marker = if excluded { None } else { lookup(&entity.name) };
        }
    }

    /// Attaches a transient overhead chat bubble (`DEFAULT_CHAT_BUBBLE_TICKS`) to the matching
    /// live player entity by name, stripping `<item=g,d,p>label</item>` tags to `label`.
    pub fn set_player_chat_bubble_by_name(
        &mut self,
        sender_name: &str,
        text: String,
        current_tick: u64,
    ) -> bool {
        if sender_name.is_empty() {
            return false;
        }
        let clean = strip_item_link_tags(&text);
        if clean.is_empty() {
            return false;
        }
        let Some(entity) = self.entities.values_mut().find(|e| {
            e.kind == NpcKind::Player
                && !matches!(e.doing, NpcDoing::Death | NpcDoing::Corpse)
                && e.name == sender_name
        }) else {
            return false;
        };
        entity.chat_bubble = Some(EntityChatBubble {
            text: clean,
            spawn_tick: current_tick,
            duration_ticks: DEFAULT_CHAT_BUBBLE_TICKS,
        });
        true
    }

    /// Returns the transient lifetime in simulation ticks assigned by the `0x40`
    /// `S2C_NpcSyncWithoutPos` handler (`duration_s * 18`, `KNpc+0x38e0`).
    ///
    /// `None` when `dw_id` is unknown; `0` means no pending transient lifetime.
    /// `KNpc::Activate` (`0x0049c690`) has no client-side expiry reader for `+0x38e0`
    /// (`docs/evidence/world-tick-activation-and-guard.md` claim 8); server `0x29`
    /// (`S2C_NpcRemoveSync`) remains authoritative for despawning.
    pub fn entity_duration_ticks(&self, dw_id: u32) -> Option<u32> {
        let key = self.by_dw_id.get(&dw_id).copied()?;
        self.entities.get(key).map(|entity| entity.duration_ticks)
    }

    /// Returns the diagnostic count of commands that used the fallback duration
    /// because no clip metadata was prepared for the entity.
    ///
    /// `None` when `dw_id` is unknown.
    pub fn duration_fallback_count(&self, dw_id: u32) -> Option<u32> {
        let key = self.by_dw_id.get(&dw_id).copied()?;
        self.entities
            .get(key)
            .map(|entity| entity.duration_fallbacks)
    }

    /// Prepares one entity's deterministic action durations from immutable
    /// clip metadata.
    ///
    /// Returns `None` when the entity is unknown. This delegates to
    /// [`WorldEntity::prepare_action_durations`].
    /// Callers: `WorldSimulation::feed_network_frame` -> `WorldRenderBridge::prepare_entity_durations`.
    pub fn prepare_action_durations(
        &mut self,
        key: EntityKey,
        clips: &[crate::visual_action::VisualClipMetadata],
    ) -> Option<crate::action_duration::DurationPreparation> {
        self.entities
            .get_mut(key)
            .map(|entity| entity.prepare_action_durations(clips))
    }

    /// Removes a remote entity by server `dw_id` (e.g. on `0x29` `S2C_NpcRemoveSync`).
    ///
    /// Never removes the local player: returns `None` and leaves the slot intact if `dw_id` belongs to the local player.
    pub fn remove_remote_by_dw_id(&mut self, dw_id: u32) -> Option<WorldEntity> {
        let key = self.by_dw_id.get(&dw_id).copied()?;
        if Some(key) == self.local_player {
            return None;
        }
        self.remove_entity(key)
    }

    /// Removes an entity by `EntityKey`, clearing its `dw_id` mapping and unlinking from its region.
    ///
    /// If the removed entity is currently designated as `local_player`, `self.local_player` is reset to `None`.
    pub fn remove_entity(&mut self, key: EntityKey) -> Option<WorldEntity> {
        self.verified_absent_counterparts.remove(&key);
        self.remote_counterparts.remove(&key);
        self.presented_burst_casts.remove(&key);
        self.spawned_burst_missiles.remove(&key);
        self.combo_windows.remove(&key);
        self.entity_attrs.remove(&key);
        self.state_effects_ac0.remove(&key);
        self.state_effects_ae0.remove(&key);
        self.mount_auras.remove(&key);
        if Some(key) == self.local_player {
            self.local_player = None;
            self.reconcile_local_skills_owner(None);
        }
        if Some(key) == self.selected_entity {
            self.selected_entity = None;
        }
        if self
            .local_counterpart
            .is_some_and(|cp| cp.entity_key == key)
        {
            self.local_counterpart = None;
            self.local_team = LocalTeamState::Unowned;
            self.local_pk = LocalPkState::Unowned;
            self.local_effect_state = LocalPlayerEffectState::Unowned;
            self.reconcile_local_skills_owner(None);
        }
        if let Some(entity) = self.entities.remove(key) {
            self.by_dw_id.remove(&entity.dw_id);
            self.clear_entity_persist_effects(entity.dw_id);
            self.missiles.remove_by_linked_npc_id(entity.dw_id);
            // Unlink from region occupancy (no-op when the owning region was evicted).
            if let Some(reg) = self.subworld.get_region_mut(entity.spatial.region) {
                reg.remove_entity(
                    key,
                    entity.kind,
                    entity.spatial.cell_x,
                    entity.spatial.cell_y,
                );
            }
            Some(entity)
        } else {
            None
        }
    }

    /// Marks the given entity key as the authoritative local player.
    ///
    /// Returns `false` (and leaves the previous designation untouched) when `key`
    /// does not belong to a live entity, preventing a dangling protection key.
    pub fn set_local_player(&mut self, key: EntityKey) -> bool {
        let Some(dw_id) = self.entities.get(key).map(|entity| entity.dw_id) else {
            return false;
        };
        self.reconcile_local_skills_owner(Some(dw_id));
        self.local_player = Some(key);
        self.verified_absent_counterparts.remove(&key);
        self.remote_counterparts.remove(&key);
        if self
            .local_counterpart
            .is_some_and(|cp| cp.entity_key != key)
        {
            self.local_counterpart = None;
            self.local_team = LocalTeamState::Unowned;
            self.local_pk = LocalPkState::Unowned;
            self.local_effect_state = LocalPlayerEffectState::Unowned;
        }
        true
    }

    /// Dispatches a client-initiated [`NpcCommand`] (`bForce == 0`, debounced during the 2-tick
    /// post-sleep window on the local player).
    ///
    /// Returns:
    /// - `Ok(true)` if the command was accepted and applied.
    /// - `Ok(false)` if debounced or rejected by state priority guards (e.g. voluntary move while dead/hurt).
    /// - `Err(WorldError::InvalidEntityId)` if the entity does not exist.
    pub fn send_command(&mut self, key: EntityKey, cmd: NpcCommand) -> Result<bool, WorldError> {
        self.send_command_inner(key, cmd, false)
    }

    /// Dispatches a server-forced [`NpcCommand`] (`bForce == 1`, bypassing the 2-tick post-sleep
    /// client command debounce).
    pub fn send_forced_command(
        &mut self,
        key: EntityKey,
        cmd: NpcCommand,
    ) -> Result<bool, WorldError> {
        self.send_command_inner(key, cmd, true)
    }

    fn send_command_inner(
        &mut self,
        key: EntityKey,
        cmd: NpcCommand,
        force: bool,
    ) -> Result<bool, WorldError> {
        let is_local = self.local_player == Some(key);
        if !force
            && is_local
            && self
                .local_effect_state
                .is_command_debounced(self.current_tick)
            && matches!(
                cmd,
                NpcCommand::Walk { .. }
                    | NpcCommand::Run { .. }
                    | NpcCommand::Jump { .. }
                    | NpcCommand::Attack { .. }
                    | NpcCommand::Cast { .. }
                    | NpcCommand::Leap { .. }
            )
        {
            return Ok(false);
        }
        let entity = self
            .entities
            .get_mut(key)
            .ok_or(WorldError::InvalidEntityId)?;
        let dw_id = entity.dw_id;
        let accepted = entity.apply_command_with_scope(cmd, is_local);
        if accepted && matches!(entity.doing, NpcDoing::Death | NpcDoing::Corpse) {
            self.clear_entity_persist_effects(dw_id);
            self.missiles.remove_by_linked_npc_id(dw_id);
        }
        Ok(accepted)
    }

    fn reset_entity_to_stand(&mut self, key: EntityKey) {
        self.presented_burst_casts.remove(&key);
        self.spawned_burst_missiles.remove(&key);
        self.combo_windows.remove(&key);
        if let Some(entity) = self.entities.get_mut(key) {
            entity.doing = NpcDoing::Stand;
            entity.target_mps = None;
            entity.knockback_speed = 0;
            entity.cur_frame = 0;
            entity.total_frames = 0;
            entity.last_attack_target = None;
            entity.active_cast = None;
            entity.leap = None;
            entity.rush = None;
            entity.local_path_finder.reset();
        }
    }

    /// Stops an active `Walk`/`Run` and clears its target; other `doing` states are untouched.
    pub fn halt_walk_run(&mut self, key: EntityKey) {
        if matches!(
            self.entities.get(key).map(|e| e.doing),
            Some(NpcDoing::Walk | NpcDoing::Run)
        ) {
            self.reset_entity_to_stand(key);
        }
    }

    /// Stops an active local `Walk`/`Run`/`Jump` and clears its target; clears any active `rush` on snap.
    pub fn halt_local_movement(&mut self, key: EntityKey) {
        if matches!(
            self.entities.get(key).map(|e| e.doing),
            Some(NpcDoing::Walk | NpcDoing::Run | NpcDoing::Jump)
        ) {
            self.reset_entity_to_stand(key);
        } else if let Some(entity) = self.entities.get_mut(key) {
            entity.rush = None;
        }
    }

    fn finish_movement_step(
        &mut self,
        key: EntityKey,
        next_spatial: MapCellCoord,
        dir: u8,
        stopped: bool,
    ) -> Result<(), WorldError> {
        match self.set_entity_subcell_pos(key, next_spatial) {
            Ok(()) => {
                if let Some(entity) = self.entities.get_mut(key) {
                    entity.dir = dir;
                    if stopped {
                        self.presented_burst_casts.remove(&key);
                        self.spawned_burst_missiles.remove(&key);
                        entity.doing = NpcDoing::Stand;
                        entity.target_mps = None;
                        entity.knockback_speed = 0;
                        entity.cur_frame = 0;
                        entity.total_frames = 0;
                        entity.last_attack_target = None;
                        entity.active_cast = None;
                        entity.leap = None;
                        entity.rush = None;
                    } else {
                        entity.cur_frame = entity.cur_frame.wrapping_add(1);
                    }
                }
                Ok(())
            }
            Err(WorldError::RegionNotActive(r)) => {
                // Cannot move into unloaded region: stop at boundary and transition to Stand
                self.reset_entity_to_stand(key);
                Err(WorldError::RegionNotActive(r))
            }
            Err(e) => Err(e),
        }
    }

    fn enter_leap_special3(&mut self, key: EntityKey, leap: LeapTrajectoryState) {
        if let Some(entity) = self.entities.get_mut(key) {
            entity.doing = NpcDoing::Special3;
            entity.cur_frame = 0;
            entity.total_frames = u32::from(leap.down_frames).max(1);
        }
        // `skill_type == 14` teleports to `target_mps` on `Special3` entry when jumpable (`0x004a47b5..0x004a47ea`).
        if leap.skill_type == 14 {
            let (tx, ty) = leap.target_mps;
            let jumpable = self.obstacle_grid.as_ref().is_none_or(|grid| {
                grid.get_barrier_at_mps(tx, ty, Some(&self.subworld))
                    .is_jumpable()
            });
            if jumpable {
                let dest = mps_to_map(WorldMpsCoord::new_2d(tx, ty));
                let _ = self.set_entity_subcell_pos(key, dest);
            }
        }
    }

    fn advance_leap_step(
        &mut self,
        key: EntityKey,
        spatial: MapCellCoord,
        dir64: u8,
        speed: i32,
    ) -> Result<bool, WorldError> {
        let step = jump_move_step(
            self.obstacle_grid.as_ref(),
            Some(&self.subworld),
            &spatial,
            dir64,
            speed,
        );
        if step.next_spatial != spatial {
            if let Err(WorldError::RegionNotActive(r)) =
                self.set_entity_subcell_pos(key, step.next_spatial)
            {
                if let Some(entity) = self.entities.get_mut(key) {
                    entity.cur_frame = entity.total_frames;
                }
                return Err(WorldError::RegionNotActive(r));
            }
        }
        Ok(step.blocked)
    }

    /// Legacy `KNpc::EndRushAndSnapToRelease` (`0x004ac150..0x004ac238`):
    /// clears `rush`, snaps `cur_frame = release_frame`, and refreshes local cooldown.
    fn end_rush_and_snap_to_release(&mut self, key: EntityKey) {
        let local_cast = if let Some(entity) = self.entities.get_mut(key) {
            entity.rush = None;
            if let Some(cast) = entity.active_cast {
                entity.cur_frame = cast.release_frame;
                Some(cast)
            } else {
                None
            }
        } else {
            None
        };
        if Some(key) == self.local_player {
            if let Some(cast) = local_cast {
                self.record_local_skill_cooldown(
                    cast.skill_id,
                    self.current_tick,
                    cast.total_frames.saturating_sub(cast.release_frame),
                    cast.cooldown_delay_ticks,
                );
            }
        }
    }

    /// Legacy `KNpc::SendCommand` (`0x004a029c..0x004a0304 -> 0x004ac150`):
    /// when re-issuing the active skill with `FollowingSkillID > 0` and
    /// `FollowingSkillBurstMode == 1`, snaps `cur_frame = release_frame` instead of
    /// restarting the attack. See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md.
    pub fn try_interrupt_following_burst_mode(
        &mut self,
        key: EntityKey,
        incoming_skill_id: u16,
    ) -> bool {
        let should_snap = self.entities.get(key).is_some_and(|e| {
            e.doing == NpcDoing::Attack
                && e.active_cast.is_some_and(|cast| {
                    !cast.released
                        && cast.skill_id == incoming_skill_id
                        && self.skills.combat_row(cast.skill_id).is_some_and(|row| {
                            row.following_skill_id != 0 && row.following_skill_burst_mode == 1
                        })
                })
        });
        if should_snap {
            self.end_rush_and_snap_to_release(key);
            true
        } else {
            false
        }
    }

    /// Legacy `KNpc::OnAttack` (`z_unpacked.exe 0x004a691d..0x004a6a3c`, server `0x5bedb2..0x5beecd`):
    /// chains `FollowingSkillID` locally on cast completion without emitting a C2S packet.
    fn try_chain_following_skill(&mut self, key: EntityKey, cast: ActiveCastState) -> bool {
        if cast.chain_depth >= MAX_FOLLOWING_CHAIN_DEPTH {
            return false;
        }
        let Some(parent_row) = self.skills.combat_row(cast.skill_id) else {
            return false;
        };
        let following_id = parent_row.following_skill_id;
        if following_id == 0 || !matches!(parent_row.following_skill_burst_mode, 0 | 1) {
            return false;
        }
        let target_mode = parent_row.following_skill_target_type;
        let Some(follow_def) = self.skills.get(following_id) else {
            return false;
        };
        let Some(follow_row) = self.skills.combat_row(following_id) else {
            return false;
        };
        let follow_skill_type = follow_def.skill_type;
        let follow_style1 = follow_def.style1;
        let row_burst_time = follow_row.burst_time;
        let row_ankylose_time = follow_row.ankylose_time;
        let row_burst_speed = follow_row.burst_speed;
        let row_ankylose_speed = follow_row.ankylose_speed;

        let level_data = self.resolve_cached_skill_level(following_id, cast.skill_level);
        let base_burst_time = level_data
            .as_ref()
            .and_then(|d| d.attr_value("skill_burst_time"))
            .filter(|&v| v > 0)
            .or((row_burst_time > 0).then_some(row_burst_time))
            .unwrap_or(17);
        let base_ankylose_time = level_data
            .as_ref()
            .and_then(|d| d.attr_value("skill_ankylose_time"))
            .unwrap_or(row_ankylose_time)
            .max(0);
        let burst_speed_pct = level_data
            .as_ref()
            .and_then(|d| d.attr_value("skill_burst_speed_percent"))
            .filter(|&v| v != 0)
            .or((row_burst_speed != 0).then_some(row_burst_speed))
            .unwrap_or(100);
        let ankylose_speed_pct = level_data
            .as_ref()
            .and_then(|d| d.attr_value("skill_ankylose_speed_percent"))
            .filter(|&v| v != 0)
            .or((row_ankylose_speed != 0).then_some(row_ankylose_speed))
            .unwrap_or(100);

        let Some((caster_mps, cur_dir, attack_speed_raw, cast_speed)) =
            self.entities.get(key).map(|e| {
                (
                    e.mps_pos(),
                    e.dir,
                    e.stat_sync.combat_attrs.attack_speed,
                    e.stat_sync.combat_attrs.cast_speed,
                )
            })
        else {
            return false;
        };
        let attack_speed = if attack_speed_raw > 0 {
            attack_speed_raw
        } else {
            100
        };
        let speed_mods = self.secondary_speed_modifiers(key, following_id);
        let scaled_burst = jx2_combat::compute_scaled_burst_or_ankylose_with_modifiers(
            base_burst_time,
            follow_skill_type,
            follow_style1,
            false,
            burst_speed_pct,
            attack_speed,
            cast_speed,
            &speed_mods,
        )
        .max(1);
        let scaled_ankylose = jx2_combat::compute_scaled_burst_or_ankylose_with_modifiers(
            base_ankylose_time,
            follow_skill_type,
            follow_style1,
            true,
            ankylose_speed_pct,
            attack_speed,
            cast_speed,
            &speed_mods,
        )
        .max(0);
        let follow_burst_speed_rate =
            jx2_combat::compute_burst_speed_rate(base_burst_time, scaled_burst);
        let release_frame = scaled_burst as u32;
        let total_frames = release_frame.saturating_add(scaled_ankylose as u32);

        let (follow_target, follow_dir) = if target_mode == 0 {
            (
                jx2_protocol::WireAttackTarget::GroundMps {
                    x: caster_mps.x,
                    y: caster_mps.y,
                },
                cur_dir,
            )
        } else {
            let new_dir = match cast.target {
                jx2_protocol::WireAttackTarget::EntityId(target_dw_id) => self
                    .by_dw_id
                    .get(&target_dw_id)
                    .and_then(|&target_key| self.entities.get(target_key))
                    .map(WorldEntity::mps_pos)
                    .filter(|t| t.x != caster_mps.x || t.y != caster_mps.y)
                    .map_or(cur_dir, |t| {
                        crate::movement::dir64_from_delta(t.x - caster_mps.x, t.y - caster_mps.y)
                    }),
                jx2_protocol::WireAttackTarget::GroundMps { x, y }
                    if x != caster_mps.x || y != caster_mps.y =>
                {
                    crate::movement::dir64_from_delta(x - caster_mps.x, y - caster_mps.y)
                }
                _ => cur_dir,
            };
            (cast.target, new_dir)
        };

        self.presented_burst_casts.remove(&key);
        self.spawned_burst_missiles.remove(&key);

        let Some(entity) = self.entities.get_mut(key) else {
            return false;
        };
        let cast_seq = entity.allocate_cast_seq();
        entity.doing = NpcDoing::Attack;
        entity.cur_frame = 0;
        entity.total_frames = total_frames;
        entity.dir = follow_dir;
        entity.last_skill_id = following_id;
        entity.last_skill_level = cast.skill_level;
        entity.last_attack_target = Some(follow_target);
        entity.burst_speed_rate = follow_burst_speed_rate;
        entity.rush = None;
        entity.active_cast = Some(ActiveCastState {
            skill_id: following_id,
            skill_level: cast.skill_level,
            target: follow_target,
            release_frame,
            total_frames,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq,
            chain_depth: cast.chain_depth.saturating_add(1),
        });

        self.spawn_cast_burst_effects(key, following_id, cast_seq);
        self.queue_cast_start_missile_spawn(key);
        true
    }

    /// Legacy `KSkill::OnRush` (`z_unpacked.exe 0x0059c660..0x0059c902`).
    fn step_rush_tick(&mut self, key: EntityKey) {
        let Some((mut rush, cast, rooted, dir64, mut spatial)) =
            self.entities.get(key).and_then(|e| {
                let rush = e.rush?;
                let cast = e.active_cast.filter(|c| !c.released)?;
                let rooted = e.immobilize_root || (e.attr_c2 & 1) != 0;
                Some((rush, cast, rooted, e.dir, e.spatial))
            })
        else {
            return;
        };

        if rooted {
            self.end_rush_and_snap_to_release(key);
            return;
        }
        if rush.speed_mps_per_tick <= 0 {
            return;
        }

        let target_mps = match cast.target {
            jx2_protocol::WireAttackTarget::EntityId(dw_id) => self
                .by_dw_id
                .get(&dw_id)
                .and_then(|&target_key| self.entities.get(target_key))
                .map_or(rush.target_mps, |target| {
                    let mps = target.mps_pos();
                    (mps.x, mps.y)
                }),
            _ => rush.target_mps,
        };
        if target_mps != rush.target_mps {
            rush.target_mps = target_mps;
            if let Some(r) = self.entities.get_mut(key).and_then(|e| e.rush.as_mut()) {
                r.target_mps = target_mps;
            }
        }

        let max_step = i32::from(crate::movement::MAX_STEP_SPEED_MPS);
        let full_substeps = rush.speed_mps_per_tick / max_step;
        let rem_substep = rush.speed_mps_per_tick % max_step;
        for chunk in (0..full_substeps)
            .map(|_| max_step)
            .chain((rem_substep > 0).then_some(rem_substep))
        {
            let step = jump_move_step(
                self.obstacle_grid.as_ref(),
                Some(&self.subworld),
                &spatial,
                dir64,
                chunk,
            );
            if step.next_spatial != spatial {
                if self.set_entity_subcell_pos(key, step.next_spatial).is_err() {
                    self.end_rush_and_snap_to_release(key);
                    break;
                }
                spatial = step.next_spatial;
            }
            if !rush.allow_pass_target {
                let cur_mps = map_to_mps(&spatial);
                let dx = i64::from(cur_mps.x) - i64::from(target_mps.0);
                let dy = i64::from(cur_mps.y) - i64::from(target_mps.1);
                if step.blocked || dx * dx + dy * dy < 64 * 64 {
                    self.end_rush_and_snap_to_release(key);
                    break;
                }
            }
        }
    }

    fn step_leap_phase(
        &mut self,
        key: EntityKey,
        doing: NpcDoing,
        leap: LeapTrajectoryState,
    ) -> Result<(), WorldError> {
        let (cur_frame, total_frames, spatial, active_cast) = {
            let entity = self
                .entities
                .get_mut(key)
                .ok_or(WorldError::InvalidEntityId)?;
            entity.cur_frame += 1;
            (
                entity.cur_frame,
                entity.total_frames.max(1),
                entity.spatial,
                entity.active_cast,
            )
        };

        // See docs/evidence/khinh-cong-leap-trajectory.md §3 (`0x004a61d0..0x004a6524`).
        match doing {
            NpcDoing::Special1 => {
                if cur_frame >= total_frames {
                    if leap.mid_frames > 0 {
                        if let Some(entity) = self.entities.get_mut(key) {
                            entity.doing = NpcDoing::Special2;
                            entity.cur_frame = 0;
                            entity.total_frames = u32::from(leap.mid_frames).max(1);
                        }
                    } else {
                        self.enter_leap_special3(key, leap);
                    }
                } else if cur_frame >= 5
                    && self.advance_leap_step(key, spatial, leap.dir64, leap.speed)?
                {
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.cur_frame = entity.total_frames;
                    }
                }
            }
            NpcDoing::Special2 => {
                if cur_frame >= total_frames {
                    self.enter_leap_special3(key, leap);
                } else if self.advance_leap_step(key, spatial, leap.dir64, leap.speed)? {
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.cur_frame = entity.total_frames;
                    }
                }
            }
            NpcDoing::Special3 => {
                if cur_frame >= total_frames {
                    if leap.skill_type == 7 && Some(key) == self.local_player {
                        if let Some(cast) = active_cast {
                            self.record_local_skill_cooldown(
                                leap.skill_id,
                                self.current_tick,
                                0,
                                cast.cooldown_delay_ticks,
                            );
                        }
                    }
                    self.presented_burst_casts.remove(&key);
                    self.spawned_burst_missiles.remove(&key);
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.leap = None;
                        entity.active_cast = None;
                        entity.doing = NpcDoing::Stand;
                        entity.cur_frame = 0;
                        entity.total_frames = 0;
                        entity.last_attack_target = None;
                    }
                } else if leap.skill_type != 14
                    && cur_frame <= total_frames.saturating_sub(5)
                    && self.advance_leap_step(key, spatial, leap.dir64, leap.speed)?
                {
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.cur_frame = entity.total_frames;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Advances the accepted skill action on the fixed world tick. Legacy anchor: 0x004a6780.
    ///
    /// Advances an entity's finite state machine and movement by one 18 TPS simulation tick:
    ///
    /// - For `Walk` and `Run`, immediately transitions to `NpcDoing::Stand` (resetting
    ///   `local_path_finder`) without moving when `immobilize_root` is true. Otherwise, when
    ///   `obstacle_grid` is `Some`, routes through `move_multi_step_with_avoidance` against
    ///   `obstacle_grid` and `&self.subworld` occupancy, updating `spatial` and `region_slot`
    ///   via `set_entity_subcell_pos` and transitioning to `NpcDoing::Stand` when `stopped`.
    /// - For `Jump`, `MovePos`, `KnockBack`, `Drag`, and `Walk`/`Run` when `obstacle_grid` is
    ///   `None`, executes `move_one_step` and updates `spatial` and `region_slot` via
    ///   `set_entity_subcell_pos`, transitioning to `NpcDoing::Stand` upon arrival.
    /// - For `Attack` with `active_cast == Some(cast)`, advances `cur_frame`; when `!cast.released`
    ///   and `cur_frame >= cast.release_frame`, marks `cast.released = true`, transitions
    ///   `Attack -> Cast`, and pushes a `CastReleaseEvent` into `self.cast_release_events`. Once
    ///   `cur_frame >= cast.total_frames` (either during `Attack` when `release_frame == total_frames`
    ///   or during `Cast`), clears `active_cast = None` and transitions to `NpcDoing::Stand`
    ///   (`cur_frame = 0`).
    /// - For `Special1..=Special3` when `leap == Some(...)`, executes 3-phase leap stepping
    ///   (`Special1 -> Special2 -> Special3 -> Stand`) via `step_leap_phase`, advancing along
    ///   `dir64` with `jump_move_step` (or snapping to `target_mps` on `Special3` entry for
    ///   `skill_type == 14`) and clearing `leap = None` / `active_cast = None` on completion.
    /// - For `Attack` and `Cast` when `active_cast == None`, `Special1..=Special3` when
    ///   `leap == None`, and other timed states (`Hurt`, `Block`, `Dodge`, `GetUp`, `Hurt2`,
    ///   `SpecialSkill`, `Special4`, `Revive`), transitions to `NpcDoing::Stand` when
    ///   `cur_frame >= total_frames.max(1)`.
    /// - For `Knockdown` (`10`), transitions into `NpcDoing::GetUp` (`11`, 27 frames)
    ///   when `cur_frame >= total_frames`.
    /// - For terminal states (`Death` `5`, `Corpse` `6`), holds state and clamps `cur_frame`
    ///   instead of returning to `Stand`.
    pub fn step_entity_fsm(&mut self, key: EntityKey) -> Result<(), WorldError> {
        let (
            target,
            speed,
            is_movement,
            immobilize_root,
            allow_high_speed,
            is_walk_or_run,
            spatial,
            cur_dir,
            mut finder,
        ) = {
            let entity = self.entities.get(key).ok_or(WorldError::InvalidEntityId)?;
            let (target, speed, is_movement, is_walk_or_run) = match entity.doing {
                NpcDoing::Walk => (entity.target_mps, entity.walk_speed, true, true),
                NpcDoing::Run => (entity.target_mps, entity.run_speed, true, true),
                NpcDoing::Jump => (entity.target_mps, entity.jump_speed, true, false),
                NpcDoing::MovePos => (None, 0, false, false),
                NpcDoing::KnockBack if entity.target_mps.is_some() => {
                    let speed = if entity.knockback_speed > 0 {
                        entity.knockback_speed
                    } else {
                        entity.walk_speed
                    };
                    (entity.target_mps, speed, true, false)
                }
                NpcDoing::KnockBack | NpcDoing::Drag => (None, 0, false, false),
                _ => (None, 0, false, false),
            };
            (
                target,
                speed,
                is_movement,
                entity.immobilize_root,
                entity.allow_high_speed,
                is_walk_or_run,
                entity.spatial,
                entity.dir,
                entity.local_path_finder,
            )
        };

        if is_movement {
            if is_walk_or_run && immobilize_root {
                self.reset_entity_to_stand(key);
                return Ok(());
            }

            let Some((tx, ty)) = target else {
                self.reset_entity_to_stand(key);
                return Ok(());
            };

            if is_walk_or_run {
                if let Some(ref grid) = self.obstacle_grid {
                    let step = move_multi_step_with_avoidance(
                        grid,
                        Some(&self.subworld),
                        &mut finder,
                        &spatial,
                        cur_dir,
                        (tx, ty),
                        speed,
                        allow_high_speed,
                    );
                    if let Some(entity) = self.entities.get_mut(key) {
                        entity.local_path_finder = finder;
                        if step.stopped {
                            entity.local_path_finder.reset();
                        }
                    }

                    if let Some(r) = step.unloaded_region {
                        if step.next_spatial != spatial {
                            let _ = self.set_entity_subcell_pos(key, step.next_spatial);
                        }
                        self.reset_entity_to_stand(key);
                        return Err(WorldError::RegionNotActive(r));
                    }

                    return self.finish_movement_step(
                        key,
                        step.next_spatial,
                        step.dir,
                        step.stopped,
                    );
                }
            }

            let step = move_one_step(&spatial, tx, ty, speed);
            self.finish_movement_step(key, step.next_spatial, step.dir, step.reached)
        } else {
            let doing = self
                .entities
                .get(key)
                .ok_or(WorldError::InvalidEntityId)?
                .doing;
            match doing {
                NpcDoing::Attack => {
                    let cast_burst = self
                        .entities
                        .get(key)
                        .and_then(|e| e.active_cast.map(|c| (c.skill_id, c.cast_seq)));
                    if let Some((skill_id, cast_seq)) = cast_burst {
                        self.spawn_cast_burst_effects(key, skill_id, cast_seq);
                        self.queue_cast_start_missile_spawn(key);
                    }
                    let is_zero_missile = cast_burst.is_some_and(|(skill_id, _)| {
                        self.skills
                            .combat_row(skill_id)
                            .is_some_and(|row| row.missile_id == 0)
                    });
                    let entity = self
                        .entities
                        .get_mut(key)
                        .ok_or(WorldError::InvalidEntityId)?;
                    entity.cur_frame += 1;
                    let should_step_rush =
                        entity.rush.is_some() && entity.active_cast.is_some_and(|c| !c.released);
                    if should_step_rush {
                        self.step_rush_tick(key);
                    }
                    let entity = self
                        .entities
                        .get_mut(key)
                        .ok_or(WorldError::InvalidEntityId)?;
                    let mut released_end_sfx: Option<(u32, u16, (i32, i32))> = None;
                    let mut released_sub_skill: Option<(u32, u16, u8)> = None;
                    let mut cleared_cast = false;
                    let mut completed_cast: Option<ActiveCastState> = None;
                    if let Some(mut cast) = entity.active_cast {
                        if !cast.released && entity.cur_frame >= cast.release_frame {
                            cast.released = true;
                            entity.doing = NpcDoing::Cast;
                            entity.rush = None;
                            let release_ev = CastReleaseEvent {
                                caster_dw_id: entity.dw_id,
                                skill_id: cast.skill_id,
                                skill_level: cast.skill_level,
                                target: cast.target,
                                tick: self.current_tick,
                            };
                            let mps = entity.mps_pos();
                            released_end_sfx = Some((entity.dw_id, cast.skill_id, (mps.x, mps.y)));
                            released_sub_skill =
                                Some((entity.dw_id, cast.skill_id, cast.skill_level));
                            self.cast_release_events.push(release_ev);
                            if is_zero_missile {
                                self.pending_missile_spawns.push(release_ev);
                            }
                        }
                        if entity.cur_frame >= cast.total_frames {
                            entity.active_cast = None;
                            entity.rush = None;
                            entity.doing = NpcDoing::Stand;
                            entity.cur_frame = 0;
                            entity.total_frames = 0;
                            entity.last_attack_target = None;
                            cleared_cast = true;
                            completed_cast = Some(cast);
                        } else {
                            entity.active_cast = Some(cast);
                        }
                    } else {
                        cleared_cast = true;
                        let total = entity.total_frames.max(1);
                        if entity.cur_frame >= total {
                            entity.rush = None;
                            entity.doing = NpcDoing::Stand;
                            entity.cur_frame = 0;
                            entity.total_frames = 0;
                            entity.last_attack_target = None;
                        }
                    }
                    if cleared_cast {
                        self.presented_burst_casts.remove(&key);
                        self.spawned_burst_missiles.remove(&key);
                    }
                    if let Some((caster_dw_id, skill_id, caster_mps)) = released_end_sfx {
                        self.spawn_cast_end_effect(caster_dw_id, skill_id, caster_mps);
                    }
                    if let Some((caster_dw_id, skill_id, skill_level)) = released_sub_skill {
                        for ev in self.resolve_cast_sub_skills(caster_dw_id, skill_id, skill_level)
                        {
                            if self.sub_skill_cast_events.len() >= MAX_SUB_SKILL_CAST_EVENTS {
                                self.sub_skill_cast_events.pop_front();
                            }
                            self.sub_skill_cast_events.push_back(ev);
                        }
                    }
                    if let Some(completed) = completed_cast {
                        let _ = self.try_chain_following_skill(key, completed);
                    }
                }
                NpcDoing::Cast => {
                    let entity = self
                        .entities
                        .get_mut(key)
                        .ok_or(WorldError::InvalidEntityId)?;
                    entity.cur_frame += 1;
                    let mut cleared_cast = false;
                    let mut completed_cast: Option<ActiveCastState> = None;
                    if let Some(cast) = entity.active_cast {
                        if entity.cur_frame >= cast.total_frames {
                            entity.active_cast = None;
                            entity.doing = NpcDoing::Stand;
                            entity.cur_frame = 0;
                            entity.total_frames = 0;
                            entity.last_attack_target = None;
                            cleared_cast = true;
                            completed_cast = Some(cast);
                        }
                    } else {
                        cleared_cast = true;
                        let total = entity.total_frames.max(1);
                        if entity.cur_frame >= total {
                            entity.doing = NpcDoing::Stand;
                            entity.cur_frame = 0;
                            entity.total_frames = 0;
                            entity.last_attack_target = None;
                        }
                    }
                    if cleared_cast {
                        self.presented_burst_casts.remove(&key);
                        self.spawned_burst_missiles.remove(&key);
                    }
                    if let Some(completed) = completed_cast {
                        let _ = self.try_chain_following_skill(key, completed);
                    }
                }
                NpcDoing::Special1 | NpcDoing::Special2 | NpcDoing::Special3 => {
                    let leap = self
                        .entities
                        .get(key)
                        .ok_or(WorldError::InvalidEntityId)?
                        .leap;
                    if let Some(leap) = leap {
                        return self.step_leap_phase(key, doing, leap);
                    }
                    let entity = self
                        .entities
                        .get_mut(key)
                        .ok_or(WorldError::InvalidEntityId)?;
                    entity.cur_frame += 1;
                    let total = entity.total_frames.max(1);
                    if entity.cur_frame >= total {
                        entity.doing = NpcDoing::Stand;
                        entity.cur_frame = 0;
                        entity.total_frames = 0;
                        entity.last_attack_target = None;
                    }
                }
                _ => {
                    let entity = self
                        .entities
                        .get_mut(key)
                        .ok_or(WorldError::InvalidEntityId)?;
                    match entity.doing {
                        NpcDoing::Hurt
                        | NpcDoing::Block
                        | NpcDoing::Dodge
                        | NpcDoing::GetUp
                        | NpcDoing::Hurt2
                        | NpcDoing::SpecialSkill
                        | NpcDoing::Special4
                        | NpcDoing::RunAttack
                        | NpcDoing::ManyAttack
                        | NpcDoing::JumpAttack
                        | NpcDoing::RunAttackMagic
                        | NpcDoing::Revive
                        | NpcDoing::MovePos
                        | NpcDoing::Drag => {
                            entity.cur_frame += 1;
                            let total = entity.total_frames.max(1);
                            if entity.cur_frame >= total {
                                entity.doing = NpcDoing::Stand;
                                entity.cur_frame = 0;
                                entity.total_frames = 0;
                                entity.last_attack_target = None;
                            }
                        }
                        NpcDoing::Knockdown => {
                            entity.cur_frame += 1;
                            let total = entity.total_frames.max(1);
                            if entity.cur_frame >= total {
                                // Transitions Knockdown (10) into GetUp (11) with 27 frames (0x1b).
                                entity.doing = NpcDoing::GetUp;
                                entity.cur_frame = 0;
                                entity.total_frames = 0x1b;
                            }
                        }
                        NpcDoing::Death => {
                            let total = entity.total_frames.max(1);
                            entity.cur_frame = (entity.cur_frame + 1).min(total);
                        }
                        NpcDoing::Corpse => {
                            entity.cur_frame = (entity.cur_frame + 1).min(entity.total_frames);
                        }
                        NpcDoing::KnockBack => {}
                        NpcDoing::Stand
                        | NpcDoing::Stall
                        | NpcDoing::Pet
                        | NpcDoing::None
                        | NpcDoing::None2 => {
                            entity.cur_frame = entity.cur_frame.wrapping_add(1);
                        }
                        _ => {
                            entity.cur_frame = entity.cur_frame.wrapping_add(1);
                        }
                    }
                }
            }
            Ok(())
        }
    }

    /// Executes one 18 TPS activation pass across the active 3x3 region window
    /// (`KSubWorld::Activate` `0x00553640` -> `KRegion::Activate` `0x005addb0` ->
    /// `KNpc::Activate` `0x0049c690`).
    ///
    /// - Activates the live local player once first when it is linked in an active region.
    /// - Iterates `subworld.active_window` in slot order, snapshotting each region's entity
    ///   list upon visiting that slot so cross-region handovers cannot corrupt iteration.
    /// - Checks `entity.last_active_tick == Some(loop_rate)` (`KNpc+0x3918`, `0x0049c6a8`)
    ///   and stamps `Some(loop_rate)` **before** [`Self::step_entity_fsm`] (`0x0049c71a`),
    ///   preventing double-ticking when an entity crosses into a later region slot.
    /// - Ignores non-fatal per-entity `RegionNotActive` stops (the entity has already
    ///   transitioned to `Stand`) so sibling entities continue activating.
    /// - Public library API consumed by `WorldSimulation::step_ticks` (`TASK-11-07-02`).
    pub fn step_single_tick(&mut self, loop_rate: u64) {
        self.current_tick = loop_rate;
        self.tick_pending_skill_audio();
        if let Some(local_key) = self.local_player {
            let local_active = self.entities.get(local_key).is_some_and(|e| {
                e.region_slot.is_some() && self.subworld.is_region_active(e.spatial.region)
            });
            if local_active {
                self.activate_entity_once(local_key, loop_rate);
            }
        }

        let active_slots: Vec<usize> = self
            .subworld
            .active_window
            .iter()
            .flatten()
            .copied()
            .collect();

        for slot in active_slots {
            let keys: Vec<EntityKey> = match self.subworld.pool[slot].as_ref() {
                Some(reg) => reg.entities.clone(),
                None => continue,
            };
            for key in keys {
                self.activate_entity_once(key, loop_rate);
            }
        }

        self.spawn_pending_missiles();
        let pre_hit_missiles: Vec<jx2_combat::MissileKey> = self
            .missiles
            .iter()
            .filter(|(_, m)| {
                matches!(
                    m.phase,
                    jx2_combat::MissilePhase::Wait | jx2_combat::MissilePhase::Fly
                )
            })
            .map(|(k, _)| k)
            .collect();
        let local_pk_view = self.local_pk_relation_view();
        let occ = WorldMissileOccupancy {
            subworld: &self.subworld,
            entities: &self.entities,
            by_dw_id: &self.by_dw_id,
            custom_camps: &self.custom_camps,
            local_pk_view,
            local_counterpart: self.local_counterpart,
            remote_counterparts: &self.remote_counterparts,
            local_team: &self.local_team,
            verified_absent_counterparts: &self.verified_absent_counterparts,
        };
        let by_dw_id = &self.by_dw_id;
        let entities = &self.entities;
        self.missiles.step_tick(
            self.current_tick,
            self.obstacle_grid.as_ref(),
            Some(&occ),
            |dw_id| {
                let key = by_dw_id.get(&dw_id).copied()?;
                let mps = entities.get(key)?.mps_pos();
                Some((mps.x, mps.y))
            },
        );
        let mut hit_target_sfx = Vec::new();
        for m_key in pre_hit_missiles {
            if let Some(m) = self.missiles.get(m_key) {
                if m.phase == jx2_combat::MissilePhase::Collision {
                    let mps = map_to_mps(&m.spatial);
                    let anchor_dw_id = self.find_hit_entity_dw_id_for_missile(m);
                    hit_target_sfx.push((m.skill_id, anchor_dw_id, (mps.x, mps.y)));
                }
            }
        }
        for hit in self.missiles.drain_pierce_hit_events() {
            let mps = map_to_mps(&hit.hit_spatial);
            let anchor_dw_id =
                self.find_hit_entity_dw_id_at_cell(hit.hit_spatial, hit.launcher_dw_id);
            hit_target_sfx.push((hit.skill_id, anchor_dw_id, (mps.x, mps.y)));
        }
        for (skill_id, anchor_dw_id, fallback_mps) in hit_target_sfx {
            self.spawn_target_sfx(skill_id, anchor_dw_id, fallback_mps, self.current_tick);
        }
        self.consume_missile_phase_sfx_events(self.current_tick);
        self.consume_chained_skill_events();
        self.skill_effects.retain(|fx| {
            if fx.looping {
                return true;
            }
            let active_start = fx.start_tick.saturating_add(u64::from(fx.wait_ticks));
            loop_rate.saturating_sub(active_start) < DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS
        });
    }

    fn find_hit_entity_dw_id_for_missile(
        &self,
        missile: &jx2_combat::ActiveMissile,
    ) -> Option<u32> {
        self.find_hit_entity_dw_id_at_cell(missile.spatial, missile.launcher_dw_id)
    }

    fn find_hit_entity_dw_id_at_cell(
        &self,
        spatial: MapCellCoord,
        launcher_dw_id: u32,
    ) -> Option<u32> {
        let reg = self.subworld.get_region(spatial.region)?;
        reg.entities.iter().find_map(|&key| {
            let e = self.entities.get(key)?;
            (e.dw_id != launcher_dw_id && entity_occupies_cell(e, spatial.cell_x, spatial.cell_y))
                .then_some(e.dw_id)
        })
    }

    fn spawn_pending_missiles(&mut self) {
        let pending = std::mem::take(&mut self.pending_missile_spawns);
        for ev in pending {
            let Some(row) = self.skills.combat_row(ev.skill_id) else {
                continue;
            };
            if row.missile_id == 0 {
                let caster_mps = self
                    .by_dw_id
                    .get(&ev.caster_dw_id)
                    .and_then(|&k| self.entities.get(k))
                    .map(WorldEntity::mps_pos);
                let (anchor_dw_id, fallback_mps) = match ev.target {
                    jx2_protocol::WireAttackTarget::EntityId(target_id) => {
                        let mps = self
                            .by_dw_id
                            .get(&target_id)
                            .and_then(|&k| self.entities.get(k))
                            .map(WorldEntity::mps_pos)
                            .or(caster_mps)
                            .map_or((0, 0), |m| (m.x, m.y));
                        (Some(target_id), mps)
                    }
                    jx2_protocol::WireAttackTarget::GroundMps { x, y } => (None, (x, y)),
                    jx2_protocol::WireAttackTarget::CursorToken(_) => (
                        Some(ev.caster_dw_id),
                        caster_mps.map_or((0, 0), |m| (m.x, m.y)),
                    ),
                };
                self.spawn_target_sfx(ev.skill_id, anchor_dw_id, fallback_mps, self.current_tick);
                continue;
            }
            let Some(caster_key) = self.by_dw_id.get(&ev.caster_dw_id).copied() else {
                continue;
            };
            let Some(caster) = self.entities.get(caster_key) else {
                continue;
            };
            let caster_mps = caster.mps_pos();
            let caster_spatial = caster.spatial;
            let (target_dw_id, target_spatial, dir) = match ev.target {
                jx2_protocol::WireAttackTarget::EntityId(target_id) => {
                    let target_entity = self
                        .by_dw_id
                        .get(&target_id)
                        .copied()
                        .and_then(|k| self.entities.get(k));
                    let dir = target_entity
                        .map(WorldEntity::mps_pos)
                        .filter(|t_mps| t_mps.x != caster_mps.x || t_mps.y != caster_mps.y)
                        .map_or(caster.dir, |t_mps| {
                            crate::movement::dir64_from_delta(
                                t_mps.x - caster_mps.x,
                                t_mps.y - caster_mps.y,
                            )
                        });
                    (Some(target_id), target_entity.map(|t| t.spatial), dir)
                }
                jx2_protocol::WireAttackTarget::GroundMps { x, y } => {
                    let dx = x - caster_mps.x;
                    let dy = y - caster_mps.y;
                    let dir = if dx != 0 || dy != 0 {
                        crate::movement::dir64_from_delta(dx, dy)
                    } else {
                        caster.dir
                    };
                    let spatial = mps_to_map(WorldMpsCoord::new_2d(x, y));
                    (None, Some(spatial), dir)
                }
                jx2_protocol::WireAttackTarget::CursorToken(_) => (None, None, caster.dir),
            };
            // `MissleReferenceFrame == 1` spawns at target origin (`0x005998c9`).
            let spawn_spatial = if row.missle_reference_frame == 1 {
                target_spatial.unwrap_or(caster_spatial)
            } else {
                caster_spatial
            };
            self.spawn_skill_missiles(SkillMissileSpawnRequest {
                skill_id: ev.skill_id,
                skill_level: ev.skill_level,
                launcher_dw_id: ev.caster_dw_id,
                target_dw_id,
                spawn_spatial,
                dir,
                chain_depth: 0,
            });
        }
    }

    pub(crate) fn resolve_skill_missile_overrides(
        &mut self,
        skill_id: u16,
        skill_level: u8,
    ) -> jx2_combat::SkillMissileOverrides {
        let level_data = self.resolve_cached_skill_level(skill_id, skill_level);
        jx2_combat::SkillMissileOverrides::from_level_data(level_data.as_ref())
    }

    pub(crate) fn resolve_cached_skill_level(
        &mut self,
        skill_id: u16,
        skill_level: u8,
    ) -> Option<jx2_combat::SkillLevelData> {
        if let Some(cached) = self.skill_level_cache.get(&(skill_id, skill_level)) {
            return cached.clone();
        }
        let resolved = if let Some(vfs) = self.vfs.as_ref() {
            self.skills.resolve_level(vfs, skill_id, skill_level).ok()
        } else if let (Some(def), Some(row)) =
            (self.skills.get(skill_id), self.skills.combat_row(skill_id))
        {
            jx2_combat::resolve_level_from_script(skill_id, skill_level, def, row, None).ok()
        } else {
            None
        };
        self.skill_level_cache
            .insert((skill_id, skill_level), resolved.clone());
        resolved
    }

    /// Consumes chained `OnCollision`/`OnVanish`/`OnFly`/`Type == 4` child-skill requests emitted
    /// by `MissileEngine` (`0x005993c0`, `0x005e8a20..0x005e8b42`), bounded by [`MAX_MISSILE_CHAIN_DEPTH`].
    pub(crate) fn consume_chained_skill_events(&mut self) {
        let events = self.missiles.drain_chained_skill_events();
        for ev in events {
            if ev.chain_depth > MAX_MISSILE_CHAIN_DEPTH {
                continue;
            }
            self.spawn_skill_missiles(SkillMissileSpawnRequest {
                skill_id: ev.skill_id,
                skill_level: ev.skill_level,
                launcher_dw_id: ev.launcher_dw_id,
                target_dw_id: None,
                spawn_spatial: ev.spatial,
                dir: ev.dir,
                chain_depth: ev.chain_depth,
            });
        }
    }

    fn spawn_skill_missiles(&mut self, req: SkillMissileSpawnRequest) {
        let Some(row) = self.skills.combat_row(req.skill_id).cloned() else {
            return;
        };
        if row.missile_id == 0 {
            let mps = map_to_mps(&req.spawn_spatial);
            self.spawn_target_sfx(req.skill_id, None, (mps.x, mps.y), self.current_tick);
            return;
        }
        let Some(def) = self.missile_table.get_def(row.missile_id).cloned() else {
            return;
        };
        let level_data = self.resolve_cached_skill_level(req.skill_id, req.skill_level);
        let overrides = jx2_combat::SkillMissileOverrides::from_level_data(level_data.as_ref());
        let attr = |key: &str| level_data.as_ref().and_then(|d| d.attr_value(key));

        let launcher_entity = self
            .by_dw_id
            .get(&req.launcher_dw_id)
            .copied()
            .and_then(|k| self.entities.get(k));
        let initial_launcher_mps = launcher_entity.map(WorldEntity::mps_pos).map_or_else(
            || {
                let mps = map_to_mps(&req.spawn_spatial);
                (mps.x, mps.y)
            },
            |m| (m.x, m.y),
        );
        let launcher_mounted = launcher_entity
            .is_some_and(|e| (e.entity_flags & WorldEntity::ENTITY_FLAG_RIDE_HORSE) != 0);
        let launcher_burst_rate = launcher_entity.map_or(100, |e| {
            if e.kind == NpcKind::Kind14 || e.burst_speed_rate <= 0 {
                100
            } else {
                e.burst_speed_rate
            }
        });

        let missile_num = attr("skill_missle_num").unwrap_or(row.missile_num).max(1);
        let base_wait = attr("skill_missle_waittime").unwrap_or(row.missile_wait_time);
        let gen_data = attr("missle_generate_data").unwrap_or(row.missle_generate_data);
        let param1 = attr("skill_param1").unwrap_or(0);
        let param2 = attr("skill_param2").unwrap_or(0);

        let placements = build_missile_form_placements(&MissileFormSpec {
            missiles_form: row.missiles_form,
            missile_num,
            param1,
            param2,
            spawn_spatial: req.spawn_spatial,
            dir: req.dir,
            seed_tick: self.current_tick,
            skill_id: req.skill_id,
        });
        let order_indices: Vec<i32> = placements.iter().map(|&(_, _, idx)| idx).collect();
        let wait_offsets = compute_generate_wait_offsets(
            row.missle_generate_order,
            gen_data,
            &order_indices,
            self.current_tick,
            req.skill_id,
        );
        for ((spatial, m_dir, _), extra_wait) in placements.into_iter().zip(wait_offsets) {
            self.missiles.spawn(
                &def,
                jx2_combat::MissileSpawnParams {
                    net_id: None,
                    linked_npc_id: None,
                    skill_id: req.skill_id,
                    skill_level: req.skill_level,
                    launcher_dw_id: req.launcher_dw_id,
                    target_dw_id: req.target_dw_id,
                    wait_ticks: jx2_combat::scale_missile_wait_time(
                        base_wait.saturating_add(extra_wait),
                        launcher_burst_rate,
                    ),
                    dir: m_dir,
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
                    missle_reference_frame: row.missle_reference_frame,
                    // Unparsed `KSkill::GetAttr(9)` column; tracked as `U-22-72-2` in docs/evidence/skill-vfx-systemic-remediation-audit.md.
                    follow_launcher: false,
                    initial_launcher_mps,
                    launcher_mounted,
                    chain_depth: req.chain_depth,
                    spatial,
                    last_sync_tick: if def.missile_type == 1 {
                        self.current_tick
                    } else {
                        0
                    },
                    spawn_tick: self.current_tick,
                },
            );
        }
    }

    fn activate_entity_once(&mut self, key: EntityKey, loop_rate: u64) {
        let Some(entity) = self.entities.get_mut(key) else {
            return;
        };
        if entity.last_active_tick == Some(loop_rate) {
            return;
        }
        entity.last_active_tick = Some(loop_rate);
        if let Some(bubble) = &entity.chat_bubble {
            if loop_rate.saturating_sub(bubble.spawn_tick) >= u64::from(bubble.duration_ticks) {
                entity.chat_bubble = None;
            }
        }
        let _ = self.step_entity_fsm(key);
    }
}

struct SkillMissileSpawnRequest {
    skill_id: u16,
    skill_level: u8,
    launcher_dw_id: u32,
    target_dw_id: Option<u32>,
    spawn_spatial: MapCellCoord,
    dir: u8,
    chain_depth: u8,
}

struct MissileFormSpec {
    missiles_form: i32,
    missile_num: i32,
    param1: i32,
    param2: i32,
    spawn_spatial: MapCellCoord,
    dir: u8,
    seed_tick: u64,
    skill_id: u16,
}

/// Deterministic splitmix64 mix for legacy random-cone (`MisslesForm == 2`, `param1 < 0`)
/// and sparse-grid (`MisslesForm == 4`, `count < cols * rows`) missile patterns.
fn deterministic_mix(seed_tick: u64, skill_id: u16, idx: i32) -> u64 {
    let mut z = seed_tick.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (u64::from(skill_id) << 32)
        ^ (idx as u32 as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Computes per-missile stagger delays from `MissleGenerateOrder` and `MissleGenerateData`
/// (`z_unpacked.exe 0x0059bf10`, jump table `0x0059c180`).
fn compute_generate_wait_offsets(
    gen_order: i32,
    gen_data: i32,
    order_indices: &[i32],
    seed_tick: u64,
    skill_id: u16,
) -> Vec<i32> {
    if gen_data <= 0 {
        return vec![0; order_indices.len()];
    }
    let total = order_indices.len() as i32;
    match gen_order {
        1 => vec![gen_data; order_indices.len()],
        2 => order_indices
            .iter()
            .map(|&idx| idx.saturating_mul(gen_data))
            .collect(),
        // `0x0059bffc`: `idx * gen_data ± rand(gen_data / 2)`.
        3 => {
            let half = gen_data / 2;
            order_indices
                .iter()
                .map(|&idx| {
                    let base = idx.saturating_mul(gen_data);
                    if half <= 0 {
                        return base;
                    }
                    let h = deterministic_mix(seed_tick, skill_id, idx);
                    let jitter = (h % (half as u64)) as i32;
                    let signed = if (h >> 8) & 1 != 0 { -jitter } else { jitter };
                    base.saturating_add(signed).max(0)
                })
                .collect()
        }
        // `0x0059c090`: uniform random slot in `0..gen_data`.
        4 => order_indices
            .iter()
            .map(|&idx| (deterministic_mix(seed_tick, skill_id, idx) % (gen_data as u64)) as i32)
            .collect(),
        5 => order_indices
            .iter()
            .map(|&idx| (total / 2 - idx).abs().saturating_mul(gen_data))
            .collect(),
        // `0x0059c0e1`: unique random slot in `0..gen_data` without replacement.
        6 => {
            let mut swaps: std::collections::HashMap<i32, i32> = std::collections::HashMap::new();
            order_indices
                .iter()
                .enumerate()
                .map(|(step_usize, &idx)| {
                    let step = step_usize as i32;
                    let h = deterministic_mix(seed_tick, skill_id, idx);
                    if step < gen_data {
                        let rem = (gen_data - step) as u64;
                        let pick = step + (h % rem) as i32;
                        let val_pick = swaps.get(&pick).copied().unwrap_or(pick);
                        let val_step = swaps.get(&step).copied().unwrap_or(step);
                        swaps.insert(pick, val_step);
                        val_pick
                    } else {
                        (h % (gen_data as u64)) as i32
                    }
                })
                .collect()
        }
        _ => vec![0; order_indices.len()],
    }
}

/// Computes `(spatial, dir, order_idx)` placements for all 5 legacy `MisslesForm` (`0..=4`)
/// multi-missile generators (`z_unpacked.exe 0x005999f0..0x0059a26c`).
fn build_missile_form_placements(spec: &MissileFormSpec) -> Vec<(MapCellCoord, u8, i32)> {
    let origin = map_to_mps(&spec.spawn_spatial);
    let base_dir = spec.dir & 63;
    let count = spec.missile_num.max(1);
    let mut out = Vec::with_capacity(count as usize);

    match spec.missiles_form {
        // 0: Wall / perpendicular line (`0x005999f0`).
        0 => {
            let step = spec.param1;
            let line_dir = if spec.param2 == 0 {
                (base_dir + 16) & 63
            } else {
                base_dir
            };
            let mut offset = -step.saturating_mul(count / 2);
            for i in 0..count {
                let x = origin
                    .x
                    .saturating_add((jx2_nav::dir64_cos_q10(line_dir) * offset) >> 10);
                let y = origin
                    .y
                    .saturating_add((jx2_nav::dir64_sin_q10(line_dir) * offset) >> 10);
                if x >= 0 && y >= 0 {
                    out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), base_dir, i));
                }
                offset = offset.saturating_add(step);
            }
        }
        // 1: Line-forward (`0x00599b50`).
        1 => {
            let step = spec.param1;
            for i in 0..count {
                let dist = step.saturating_mul(i);
                let x = origin
                    .x
                    .saturating_add((dist * jx2_nav::dir64_cos_q10(base_dir)) >> 10);
                let y = origin
                    .y
                    .saturating_add((dist * jx2_nav::dir64_sin_q10(base_dir)) >> 10);
                if x >= 0 && y >= 0 {
                    out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), base_dir, i));
                }
            }
        }
        // 2: Spread / fan / random-cone (`0x00599c60`).
        2 => {
            if count == 1 {
                let x = origin
                    .x
                    .saturating_add((jx2_nav::dir64_cos_q10(base_dir) * spec.param2) >> 10);
                let y = origin
                    .y
                    .saturating_add((jx2_nav::dir64_sin_q10(base_dir) * spec.param2) >> 10);
                if x >= 0 && y >= 0 {
                    out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), base_dir, 0));
                }
            } else if spec.param1 >= 0 {
                let angle_step = spec.param1;
                let mut rel_dir = -(angle_step.saturating_mul(count)) / 2
                    + if count % 2 == 0 { angle_step / 2 } else { 0 };
                for i in 0..count {
                    let m_dir = (i32::from(base_dir) + rel_dir).rem_euclid(64) as u8;
                    let x = origin
                        .x
                        .saturating_add((jx2_nav::dir64_cos_q10(m_dir) * spec.param2) >> 10);
                    let y = origin
                        .y
                        .saturating_add((jx2_nav::dir64_sin_q10(m_dir) * spec.param2) >> 10);
                    if x >= 0 && y >= 0 {
                        out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), m_dir, i));
                    }
                    rel_dir = rel_dir.saturating_add(angle_step);
                }
            } else {
                let cone_span = spec.param1.saturating_neg();
                let half_span = (cone_span / 2 + (cone_span % 2)).max(1);
                for i in 0..count {
                    let h = deterministic_mix(spec.seed_tick, spec.skill_id, i);
                    let mag = (h % (half_span as u64)) as i32;
                    let delta = if (h >> 8) & 1 != 0 { -mag } else { mag };
                    let m_dir = (i32::from(base_dir) + delta).rem_euclid(64) as u8;
                    let x = origin
                        .x
                        .saturating_add((jx2_nav::dir64_cos_q10(m_dir) * spec.param2) >> 10);
                    let y = origin
                        .y
                        .saturating_add((jx2_nav::dir64_sin_q10(m_dir) * spec.param2) >> 10);
                    if x >= 0 && y >= 0 {
                        out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), m_dir, i));
                    }
                }
            }
        }
        // 3: Circle / ring (`0x00599f30`).
        3 => {
            let angle_step = (64 / count).max(1);
            for i in 0..count {
                let m_dir =
                    (i32::from(base_dir) + i.saturating_mul(angle_step)).rem_euclid(64) as u8;
                let x = origin
                    .x
                    .saturating_add((jx2_nav::dir64_cos_q10(m_dir) * spec.param2) >> 10);
                let y = origin
                    .y
                    .saturating_add((jx2_nav::dir64_sin_q10(m_dir) * spec.param2) >> 10);
                if x >= 0 && y >= 0 {
                    out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), m_dir, i));
                }
            }
        }
        // 4: Grid / rect (`0x0059a060`).
        4 => {
            let (cols, rows) = if spec.param1 > 0 && spec.param2 > 0 {
                (spec.param1, spec.param2)
            } else {
                let c = (f64::from(count).sqrt().ceil() as i32).max(1);
                let r = ((count + c - 1) / c).max(1);
                (c, r)
            };
            let start_x = if cols == 1 {
                origin.x
            } else {
                origin.x.saturating_sub((cols << 5) / 2)
            };
            let start_y = if rows == 1 {
                origin.y
            } else {
                origin.y.saturating_sub((rows << 5) / 2)
            };
            if count >= cols.saturating_mul(rows) {
                for cx in 0..cols {
                    for cy in 0..rows {
                        let x = start_x.saturating_add(cx << 5);
                        let y = start_y.saturating_add(cy << 5);
                        if x >= 0 && y >= 0 {
                            out.push((
                                mps_to_map(WorldMpsCoord::new_2d(x, y)),
                                base_dir,
                                cx * rows + cy,
                            ));
                        }
                    }
                }
            } else {
                if origin.x >= 0 && origin.y >= 0 {
                    out.push((spec.spawn_spatial, base_dir, 0));
                }
                for i in 1..count {
                    let h = deterministic_mix(spec.seed_tick, spec.skill_id, i);
                    let cx = (h % (cols as u64)) as i32;
                    let cy = ((h >> 16) % (rows as u64)) as i32;
                    let x = start_x.saturating_add(cx << 5);
                    let y = start_y.saturating_add(cy << 5);
                    if x >= 0 && y >= 0 {
                        out.push((mps_to_map(WorldMpsCoord::new_2d(x, y)), base_dir, i));
                    }
                }
            }
        }
        _ => {
            out.push((spec.spawn_spatial, base_dir, 0));
        }
    }

    out
}

fn strip_item_link_tags(input: &str) -> String {
    const OPEN: &str = "<item=";
    const CLOSE: &str = "</item>";
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    while let Some(rel) = input[cursor..].find(OPEN) {
        let tag_start = cursor + rel;
        let header_start = tag_start + OPEN.len();
        if let Some(rel_gt) = input[header_start..].find('>') {
            let header = &input[header_start..header_start + rel_gt];
            let label_start = header_start + rel_gt + 1;
            let mut parts = header.split(',');
            let valid_triple = parts
                .next()
                .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
                && parts
                    .next()
                    .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
                && parts
                    .next()
                    .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
                && parts.next().is_none();
            if valid_triple {
                if let Some(rel_close) = input[label_start..].find(CLOSE) {
                    let close_start = label_start + rel_close;
                    out.push_str(&input[cursor..tag_start]);
                    out.push_str(&input[label_start..close_start]);
                    cursor = close_start + CLOSE.len();
                    continue;
                }
            }
        }
        out.push_str(&input[cursor..header_start]);
        cursor = header_start;
    }
    out.push_str(&input[cursor..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nameplate::{build_overhead, OverheadDisplayOptions};
    use crate::overhead_color::NameColorPalette;
    use jx2_render::coords::IsometricCamera;

    fn test_entity(dw_id: u32, kind: NpcKind) -> WorldEntity {
        WorldEntity {
            key: EntityKey::default(),
            dw_id,
            template_id: 1,
            level: 10,
            sex: 0,
            figure: 0,
            kind,
            series: Default::default(),
            camp: 1,
            route: 0,
            current_camp: 1,
            name: format!("Entity{dw_id}"),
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
            action_durations: Default::default(),
            duration_fallbacks: 0,
            target_mps: None,
            spatial: mps_to_map(WorldMpsCoord::new_2d(3 * 512, 3 * 1024)),
            region_slot: None,
            last_active_tick: None,
            entity_flags: 0,
            hidden_by_state_flag: false,
            attr_c1: 0,
            attr_c2: 0,
            misc_flags_f0: 0,
            duration_ticks: 0,
            min_flags: Default::default(),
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
            player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
            master: Default::default(),
            linked: Default::default(),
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
            effective_damage: Default::default(),
            stat_sync: Default::default(),
            vital_sync: Default::default(),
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
        }
    }

    #[test]
    fn world_selection_tracks_aoi_lifecycle_and_nameplate_fallback() {
        let mut world = WorldState::new(NpcTemplateTable::empty());
        world.sync_world(100, 0x0003_0003, 0);

        let local_key = world
            .spawn_entity(test_entity(1001, NpcKind::Player))
            .unwrap();
        assert!(world.bind_local_player_counterpart(local_key, 1001));
        let mob_key = world
            .spawn_entity(test_entity(2002, NpcKind::CombatNpc))
            .unwrap();
        let other_key = world
            .spawn_entity(test_entity(3003, NpcKind::Player))
            .unwrap();

        assert_eq!(world.selected_entity(), None);
        assert!(!world.select_entity_by_dw_id(9999));
        assert_eq!(world.selected_entity(), None);

        assert!(world.select_entity_by_dw_id(2002));
        assert_eq!(world.selected_entity(), Some(mob_key));

        // Missing dw_id must preserve the current selection.
        assert!(!world.select_entity_by_dw_id(9999));
        assert_eq!(world.selected_entity(), Some(mob_key));

        // build_overhead uses world.selected_entity() when options.selected_target is None.
        let cam = IsometricCamera::new(800, 600);
        let palette = NameColorPalette::default();
        let opts = OverheadDisplayOptions {
            show_all_life: false,
            show_all_name: false,
            selected_target: None,
            ..OverheadDisplayOptions::default()
        };
        let selected_ov = build_overhead(&world, mob_key, &cam, &palette, &opts)
            .expect("selected combat npc should draw HP bar via world.selected_entity()");
        assert!(selected_ov.health_bar.is_some());

        // Removing a different entity preserves selection; removing selected clears it.
        assert!(world.remove_entity(other_key).is_some());
        assert_eq!(world.selected_entity(), Some(mob_key));
        assert!(world.remove_entity(mob_key).is_some());
        assert_eq!(world.selected_entity(), None);

        // sync_world clears selection.
        let again_key = world
            .spawn_entity(test_entity(2002, NpcKind::CombatNpc))
            .unwrap();
        assert!(world.select_entity_by_dw_id(2002));
        assert_eq!(world.selected_entity(), Some(again_key));
        world.sync_world(101, 0x0003_0003, 0);
        assert_eq!(world.selected_entity(), None);
    }

    #[test]
    fn collect_active_entity_keys_into_excludes_stale_region_keys_from_seen() {
        let mut world = WorldState::new(NpcTemplateTable::empty());
        world.sync_world(100, 0x0003_0003, 0);

        let live_key = world
            .spawn_entity(test_entity(1001, NpcKind::Player))
            .unwrap();
        let stale_key = world
            .spawn_entity(test_entity(1002, NpcKind::CombatNpc))
            .unwrap();
        assert!(world.remove_entity(stale_key).is_some());

        // Inject a stale key and a duplicate live key into an active region.
        let center_coord = world.subworld.active_regions().next().unwrap().id();
        let region = world
            .subworld
            .get_region_mut(center_coord)
            .expect("active region");
        region.entities.push(stale_key);
        region.entities.push(live_key);

        let mut seen = HashSet::from([stale_key]);
        let mut out = vec![stale_key];
        world.collect_active_entity_keys_into(&mut seen, &mut out);

        assert_eq!(out, vec![live_key]);
        assert!(seen.contains(&live_key));
        assert!(
            !seen.contains(&stale_key),
            "stale/missing region key must not be inserted into seen"
        );
        assert_eq!(seen.len(), out.len());
    }
}

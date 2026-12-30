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
    ActiveCastState, EntityChatBubble, EntityKey, LeapTrajectoryState, NpcKind, NpcQuestMarker,
    WorldEntity, DEFAULT_CHAT_BUBBLE_TICKS,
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
mod attributes;
mod effects_audio;
mod fsm;
mod ground_objects;
mod lifecycle;
mod missiles;
mod social;

#[cfg(test)]
mod tests;

pub use attributes::{
    CharmState, FairState, LocalCombatAttributes, LocalEquipContext, LocalStatAllocationState,
    MeridianState, COLLECTION_SLOT_COUNT, COLLECTION_SLOT_MAX_BYTES,
};
pub use effects_audio::{
    ActiveSkillEffect, CastReleaseEvent, OverheadBubbleTrigger, ResolvedSubSkillCast,
    SkillAudioCommand, DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS, MAX_SUB_SKILL_CAST_EVENTS,
};
use missiles::WorldMissileOccupancy;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ComboChainWindow {
    root_skill_id: u16,
    next_skill_id: u16,
    expire_tick: u64,
}

pub(super) struct EntitySideTables {
    entity_attrs: HashMap<EntityKey, HashMap<u32, i32>>,
    state_effects_ac0: HashMap<EntityKey, BTreeSet<i32>>,
    state_effects_ae0: HashMap<EntityKey, BTreeSet<i32>>,
    mount_auras: HashMap<EntityKey, (u8, bool, u16)>,
}

pub(super) struct CounterpartRegistry {
    local_counterpart: Option<PlayerCounterpart>,
    remote_counterparts: HashMap<EntityKey, PlayerCounterpart>,
    next_remote_counterpart_slot: u32,
    verified_absent_counterparts: HashSet<EntityKey>,
}

pub(super) struct AudioEventQueue {
    pending_skill_audio: Vec<SkillAudioCommand>,
    ready_skill_audio: Vec<(u64, u64, SkillAudioCommand)>,
    pending_missile_audio: Vec<(u64, u64, crate::render_bridge::MissileAudioEvent)>,
    active_persist_audio: HashSet<(u32, u16)>,
    next_audio_seq: u64,
    audio_seed_counter: usize,
}

pub(super) struct LocalProgressionState {
    local_task_0x602: Option<i32>,
    local_reborn_hi: Option<(u8, u8)>,
    local_faction: Option<u8>,
    local_momentum: u32,
    pending_momentum_notifications: Vec<u32>,
    local_meridian: MeridianState,
    local_fair: FairState,
    collection_slots: [Vec<u8>; COLLECTION_SLOT_COUNT],
    local_charm_state: CharmState,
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
    counterparts: CounterpartRegistry,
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
    audio: AudioEventQueue,
    presented_burst_casts: HashMap<EntityKey, (u16, u32)>,
    spawned_burst_missiles: HashMap<EntityKey, (u16, u32)>,
    combo_windows: HashMap<EntityKey, ComboChainWindow>,
    pub combat_formula: crate::attr_tables::GlobalCombatFormulaConfig,
    pub level_exp: crate::attr_tables::LevelExpTable,
    pub title_table: crate::attr_tables::PlayerTitleTable,
    pub reborn_table: crate::attr_tables::PlayerRebornTable,
    progression_tables: jx2_item::ProgressionCatalog,
    pub npc_effects: crate::player_effect::NpcEffectTable,
    progression: LocalProgressionState,
    side_tables: EntitySideTables,
    loaded_local_effect_3e: Option<String>,
    vfs: Option<Arc<VirtualFileSystem>>,
    skill_level_cache: HashMap<(u16, u8), Option<jx2_combat::SkillLevelData>>,
    cooldown_rng_state: u32,
    global_feature_flags: [bool; 7],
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
            counterparts: CounterpartRegistry {
                local_counterpart: None,
                remote_counterparts: HashMap::new(),
                next_remote_counterpart_slot: 2,
                verified_absent_counterparts: HashSet::new(),
            },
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
            audio: AudioEventQueue {
                pending_skill_audio: Vec::new(),
                ready_skill_audio: Vec::new(),
                pending_missile_audio: Vec::new(),
                active_persist_audio: HashSet::new(),
                next_audio_seq: 0,
                audio_seed_counter: 0,
            },
            presented_burst_casts: HashMap::new(),
            spawned_burst_missiles: HashMap::new(),
            combo_windows: HashMap::new(),
            combat_formula: Default::default(),
            level_exp: Default::default(),
            title_table: Default::default(),
            reborn_table: Default::default(),
            progression_tables: jx2_item::ProgressionCatalog::default(),
            npc_effects: Default::default(),
            progression: LocalProgressionState {
                local_task_0x602: None,
                local_reborn_hi: None,
                local_faction: None,
                local_momentum: 0,
                pending_momentum_notifications: Vec::new(),
                local_meridian: MeridianState::default(),
                local_fair: FairState::default(),
                collection_slots: std::array::from_fn(|_| Vec::new()),
                local_charm_state: CharmState::default(),
            },
            side_tables: EntitySideTables {
                entity_attrs: HashMap::new(),
                state_effects_ac0: HashMap::new(),
                state_effects_ae0: HashMap::new(),
                mount_auras: HashMap::new(),
            },
            loaded_local_effect_3e: None,
            vfs: None,
            skill_level_cache: HashMap::new(),
            cooldown_rng_state: 0x1357_9bdf,
            global_feature_flags: [false; 7],
        }
    }
}

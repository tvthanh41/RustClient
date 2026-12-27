pub mod action_duration;
mod attr_tables;
pub mod entity;
pub mod error;
pub mod fsm;
pub mod movement;
pub mod nameplate;
pub mod obj;
pub mod overhead_color;
pub mod pk;
pub mod player_effect;
pub mod player_visual;
pub mod region;
pub mod relation;
pub mod render_bridge;
pub mod skill;
pub mod subworld;
pub mod sync;
pub mod team;
pub mod template;
pub mod tick;
pub mod visibility;
pub mod visual_action;
pub mod visual_resources;
pub mod visual_transform;
mod visual_validation;
pub mod world;

pub use action_duration::{
    resolve_action_duration, resolve_action_duration_with_ankylose_rate, scale_ankylose_frames,
    ticks_from_clip_metadata, ActionDurationSource, ActionDurationTable, DurationPreparation,
    ResolvedActionDuration, NPC_DOING_STATE_COUNT, SIMULATION_TICK_MS,
};
pub use attr_tables::{
    GlobalCombatFormulaConfig, LevelExpTable, PlayerRebornEntry, PlayerRebornTable,
    PlayerTitleMetadata, PlayerTitleTable, SHOW_NICKNAME_TITLE_KEY, SHOW_NICKNAME_TITLE_LABEL,
};
pub use entity::{
    compute_leap_trajectory, ActiveCastState, CharacterStatSync, CombatAttrSync,
    EffectiveDamageSync, EntityChatBubble, EntityEquipment, EntityKey, FiveElementSeries,
    LeapTrajectoryState, LinkedEntityRef, LocalVitalSync, NpcKind, NpcQuestMarker, NpcTemplate,
    PlayerNormalSyncMirror, RushState, WorldEntity, DEFAULT_CHAT_BUBBLE_TICKS,
};
pub use error::{NpcResourceKind, NpcVisualError, PlayerPartKind, PlayerVisualError, WorldError};
pub use fsm::{
    can_change_doing, can_change_doing_for_entity, NpcCommand, NpcDoing,
    DEFAULT_UNLINKED_ACTION_FRAMES,
};
pub use jx2_render::coords::{
    map_to_mps, mps_to_map, MapCellCoord, RegionCoord, WorldMpsCoord, REGION_CELL_HEIGHT,
    REGION_CELL_WIDTH,
};
pub use movement::{
    dir64_cos_q10, dir64_from_delta, dir64_sin_q10, jump_move_step, move_multi_step_with_avoidance,
    move_one_step, JumpStepResult, MoveStepResult, MultiStepMoveResult, DIR64_COS_Q10,
    DIR64_SIN_Q10, MAX_STEP_SPEED_MPS,
};
pub use nameplate::{
    build_overhead, build_overhead_with_offset, ChatBubbleDescriptor, HealthBarDescriptor,
    NameplateDescriptor, OverheadDisplayOptions, OverheadOverlayDescriptor, OverheadTextKind,
    OverheadTextLine, QuestMarkerDescriptor, StallBannerHitBox, CHAT_BUBBLE_LINE_STEP_PX,
    CHAT_BUBBLE_MAX_CHARS_PER_LINE, CHAT_BUBBLE_Z_GAP, HP_BAR_BOSS_HEIGHT, HP_BAR_BOSS_WIDTH,
    HP_BAR_BOSS_Z_ADVANCE, HP_BAR_NORMAL_HEIGHT, HP_BAR_NORMAL_WIDTH, HP_BAR_NORMAL_Z_ADVANCE,
    NAMEPLATE_TAIL_Z_ADVANCE, OVERHEAD_FONT_SIZE_PX, OVERHEAD_LINE_Z_STEP, POST_HP_DRAWN_Z_GAP,
    POST_HP_SKIPPED_Z_GAP, QUEST_MARKER_Z_GAP, STALL_BANNER_Z_GAP, STALL_TAIL_Z_ADVANCE,
    STALL_TEXT_Z_GAP,
};
pub use obj::{
    GroundObject, GroundObjectTable, ObjDataEntry, ObjDataKindTable, ObjVisualMetrics,
    OBJ_DATA_TABLE_PATH, OBJ_NAME_COLOR_PALETTE,
};
pub use overhead_color::{
    resolve_hp_bar_colors, HpBarColors, NameColorPalette, CHARACTER_NAME_COLOR_INI_PATH,
    HP_BAR_EMPTY_ARGB, HP_BAR_GREEN_ARGB, HP_BAR_PLAYER_MODE2_ARGB, HP_BAR_PLAYER_MODE3_ARGB,
    HP_BAR_RED_ARGB, HP_BAR_YELLOW_ARGB, KIND13_FLAG_40000000_COLOR_ARGB, MAX_LEVEL_DIFF_COLORS,
    PLAYER_FLAG_8000_COLOR_ARGB, STALL_TEXT_COLOR_ARGB,
};
pub use pk::{
    build_enmity_pk_packet, build_exercise_pk_packet, build_pk_mode_packet, LocalPkRelationView,
    LocalPkState, PkStateAuthority,
};
pub use player_effect::{
    unpack_effect_resource_id, LocalPlayerEffectState, NpcEffectTable, PlayerSleepTransition,
    MAX_NPC_EFFECT_ENTRIES, NPC_EFFECT_TABLE_PATH, PLAYER_FLAG_SLEEP, SLEEP_EFFECT_ID,
    SLEEP_EFFECT_RESOURCE_ID,
};
pub use player_visual::{
    body_type_for_figure, build_player_visual, select_player_body, sex_for_figure,
    PlayerBodySelection, PlayerEquipmentNote, PlayerMountComposition, PlayerVisualModel,
    PlayerVisualRequest, MAX_VERIFIED_FIGURE,
};
pub use region::{
    KRegion, COLLISION_CLEAR, COLLISION_MONSTER, COLLISION_NPC, DIR_EAST, DIR_NORTH, DIR_SOUTH,
    DIR_WEST,
};
pub use relation::{
    base_relation_value, display_category_for_raw, evaluate_verified_prefix,
    evaluate_verified_prefix_with_lookup, CustomCampTable, RelationContext, RelationDisplay,
    RelationOutcome, RelationRaw, ViewerCounterpartView, BASE_RELATION_TABLE,
    RELATION_RAW_KIND13_MONSTER_VIEWER, RELATION_RAW_KIND13_OTHER_VIEWER,
    RELATION_RAW_KIND14_OTHER_VIEWER, RELATION_RAW_KIND6_GATE_DEFAULT,
    RELATION_RAW_KIND8_GATE_DEFAULT, RELATION_RAW_MODE_GATE_200, RELATION_RAW_MODE_GATE_400,
    RELATION_RAW_OBSERVED_NEUTRAL, RELATION_RAW_PET_OWNER_VIEWER, RELATION_RAW_PET_VIEWING_OWNER,
    RELATION_RAW_PLAYER_CAMP_ZERO, RELATION_RAW_SELF, RELATION_RAW_TARGET_DOING_5_6,
};
pub use render_bridge::{
    decorate_effect_slot_key, mount_aura_decorate_key, resolve_entity_status_tint,
    resolve_entity_status_tint_with_table, AfterimageTargetDescriptor, BladeTrailRenderDescriptor,
    CombatFeedbackDescriptor, DecorateEffectRenderDescriptor, EntityShadowDescriptor,
    EntityVisualInstance, EntityVisualModel, FailedVisualEntry, GameAudioEvent,
    GroundObjectRenderDescriptor, LocalStatusDescriptor, MissileAudioEvent, MissileBlurDescriptor,
    MissileRenderDescriptor, NpcActionAudioEvent, RenderFrame, SkillAudioEvent,
    SkillEffectRenderDescriptor, VisualRequestKey, WorldRenderBridge, DEFAULT_NPC_SCALE_PCT,
    DEFAULT_PLAYER_SCALE_PCT, DEFAULT_VISUAL_LOAD_BUDGET_PER_SNAPSHOT, MAX_VISUAL_LOAD_ATTEMPTS,
};
pub use skill::{
    SkillCombatRow, SkillDef, SkillTable, COMMON_MOVEMENT_SKILL_HASH, SKILL_BRANCH_HASHES,
};
pub use subworld::{window_9_coords, KSubWorld, ACTIVE_WINDOW_SIZE, POOL_SIZE};
pub use sync::{
    SyncStats, WorldSyncHandler, DEATH_PRESERVED_STATUS_ID_RANGE, MAX_REQUESTED_ENTITY_COUNT,
    REQUEST_COOLDOWN_TICKS, TICKS_PER_SECOND,
};
pub use team::{
    CounterpartLookup, LocalTeamOwnerContext, LocalTeamState, PlayerCounterpart, TeamMembership,
    TeamRosterAuthority, TeamSlot, TeamSyncApplyResult, MAX_TEAM_MEMBERS, MAX_TEAM_VITAL_STEP,
    NPC_FLAG_TEAM_CREATE_BLOCKED, NPC_FLAG_TEAM_LEADER_BIT, NPC_FLAG_TEAM_SNAPSHOT_BIT,
    TEAM_MEMBER_EVENT_PAYLOAD_LEN, TEAM_SNAPSHOT_FIXED_PAYLOAD_LEN, TEAM_SNAPSHOT_NAME_STRIDE,
};
pub use template::{hash_npc_template_name, NpcClientStats, NpcTableParser, NpcTemplateTable};
pub use tick::WorldSimulation;
pub use visibility::{
    can_see_concealed, evaluate_entity_visibility, is_entity_concealed, mode_fallback_allowed,
    ConcealmentAccess, EntityVisibility, VisibilityOutcome,
};
pub use visual_action::{
    action_mapping, advance_model, advance_paperdoll, clip_metadata_from_clip,
    full_action_inventory, sanitize_frame_delta_ms, set_model_clip_if_changed,
    set_mount_clip_if_changed, set_paperdoll_body_clip_if_changed, should_switch_clip,
    unmapped_logical_actions, ActionMapping, MappingAssurance, VisualClipMetadata,
};
pub use visual_resources::{
    build_fixture_manifest, classify_npc_resource_corpus, describe_vfs_provenance,
    load_normal_npc_model, load_npc_registry, resolve_available_clip,
    resolve_subset_textures_from_mtl, wooden_dummy_expectation, NormalNpcWeaponModel,
    NpcCorpusEntry, NpcCorpusReport, NpcCorpusStatus, NpcFixtureExpectation, NpcFixtureManifest,
    NpcVisualCache, ResolvedTextureSource, ValidatedNpcModel, VfsProvenance,
    NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};
pub use visual_transform::{
    apply_normal_npc_world_transform, apply_normal_npc_world_transform_with_pose,
    apply_normal_npc_world_transform_with_pose_pooled, apply_paperdoll_world_transform,
    apply_paperdoll_world_transform_with_poses, apply_paperdoll_world_transform_with_poses_pooled,
    dir64_to_yaw_radians, entity_world_mps, entity_world_transform,
    entity_world_transform_with_offset, PaperdollEvaluatedPoses,
};
pub use world::{
    ActiveSkillEffect, CastReleaseEvent, CharmState, FairState, LocalCombatAttributes,
    LocalEquipContext, LocalStatAllocationState, MeridianState, OverheadBubbleTrigger,
    ResolvedSubSkillCast, SkillAudioCommand, WorldState, COLLECTION_SLOT_COUNT,
    COLLECTION_SLOT_MAX_BYTES, DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS,
    MAX_SUB_SKILL_CAST_EVENTS,
};

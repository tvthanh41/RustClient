//! World-to-render CPU visual cache, identity reconciliation, and scene bridge.
//!
//! Public library API for `TASK-11-07` (`WorldSimulation::render_snapshot`) and `TASK-11-06-09`.
//! Owns no simulation state and no clock mirror: `WorldState` owns entity truth, `EntityKey`
//! generations own cached lifetimes, and `Model3D`/`PaperdollCharacter` own `elapsed_ms`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use jx2_combat::{resolve_skill_ani_name, MissileKey, MissilePhase, SkillTable};
use jx2_nav::VisualPositionReconciler;
use jx2_render::coords::map_to_mps;
use jx2_render::{
    calculate_isometric_sort_key, decorate_trans_matrix, mat4_mul, read_vfs_gbk, AnimationSetFile,
    BlendMode, CharacterBodyType, ColorAdjustmentTable, DecorateModelEntry, IsometricCamera,
    LogicalAction, MaterialFile, MeshFile, Model3D, NpcResRegistry, PaperdollCharacter,
    PlayerEquipmentIds, PoseEvalScratch, SceneItem, SceneLayer, SceneMeshItem, SceneQueue,
    ShadowConfig, SkeletalPose, StatusTintKind, TextureWrapMode, WorldMpsCoord,
};
use jx2_vfs::VirtualFileSystem;

use crate::action_duration::{DurationPreparation, SIMULATION_TICK_MS};
use crate::entity::{EntityKey, NpcKind, WorldEntity};
use crate::error::{NpcVisualError, WorldError};
use crate::fsm::NpcDoing;
use crate::nameplate::{
    build_overhead_with_offset, doing_overhead_extra_z, OverheadDisplayOptions,
    OverheadOverlayDescriptor, OVERHEAD_FONT_SIZE_PX,
};
use crate::obj::ObjVisualMetrics;
use crate::overhead_color::NameColorPalette;
use crate::player_visual::{
    build_player_visual_cached, clip_name_from_ani_path, player_clip_switch_is_cached,
    select_player_body, switch_player_visual_action, PlayerEquipmentNote, PlayerMountComposition,
    PlayerVisualRequest,
};
use crate::template::NpcTemplateTable;
use crate::visibility::{EntityVisibility, VisibilityOutcome};
use crate::visual_action::{
    advance_model, clip_metadata_from_clip, full_action_inventory, sanitize_frame_delta_ms,
    set_model_clip_if_changed, VisualClipMetadata,
};
use crate::visual_resources::{
    load_npc_registry, resolve_available_clip, NormalNpcWeaponModel, NpcVisualCache,
    ResolvedTextureSource,
};
use crate::visual_transform::{
    apply_normal_npc_world_transform_with_pose_pooled,
    apply_paperdoll_world_transform_with_poses_pooled, entity_world_mps,
    entity_world_transform_with_offset,
};
use crate::visual_validation::pose_nonfinite_reason;
use crate::world::{SkillAudioCommand, WorldState};

/// Maximum load attempts per unchanged failed visual identity before suppressing retries/logs.
pub const MAX_VISUAL_LOAD_ATTEMPTS: u32 = 1;
/// Default maximum number of synchronous visual builds or uncached player clip switches per snapshot.
pub const DEFAULT_VISUAL_LOAD_BUDGET_PER_SNAPSHOT: usize = 6;
/// Fallback player scale percentage when `人物类型.txt` entry is absent/non-positive (`0x005f2d80`).
pub const DEFAULT_PLAYER_SCALE_PCT: f32 = 60.0;
/// Fallback NPC scale percentage when resolved scale is non-finite/non-positive (`0x005f2d80`).
pub const DEFAULT_NPC_SCALE_PCT: f32 = 50.0;
/// Base screen-space margin (pixels, scaled by `camera.zoom_scale()`) for 2D entity frustum culling.
const ENTITY_FRUSTUM_MARGIN_PX: f32 = 256.0;
/// Default circular orbit radius in MPS for `SFXPos == 5` (`0x00550f03..0x005510de`).
const DEFAULT_SFX_ORBIT_RADIUS_MPS: f32 = 32.0;
/// Angular velocity in radians/sec for `SFXPos == 5` orbiting effects.
const SFX_ORBIT_RAD_PER_SEC: f32 = std::f32::consts::PI;

/// Visual identity subset that governs `.ani` action clip durations (`prepare_entity_durations`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum DurationIdentity {
    Player {
        body_type: CharacterBodyType,
        mounted: bool,
        weapon: i16,
    },
    NormalNpc {
        display_type: String,
    },
}

/// Derives the duration-relevant visual identity from authoritative world state.
pub(crate) fn duration_identity(
    entity: &WorldEntity,
    templates: &NpcTemplateTable,
) -> DurationIdentity {
    if entity.kind == NpcKind::Player {
        DurationIdentity::Player {
            body_type: select_player_body(entity.figure, entity.sex).body_type,
            mounted: entity.equipment.is_riding,
            weapon: entity.equipment.ids.weapon,
        }
    } else {
        let display_type = templates
            .res_type_override(&entity.title)
            .unwrap_or(entity.npc_res_type.as_str())
            .to_string();
        DurationIdentity::NormalNpc { display_type }
    }
}

/// Visual identity subset that governs `WorldEntity::stature_offset` (`sync_entity_stature`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StatureIdentity {
    pub is_player: bool,
    pub display_type: String,
    pub mounted: bool,
    pub horse_id: i16,
}

/// Derives the stature-relevant visual identity from authoritative world state.
pub(crate) fn stature_identity(
    entity: &WorldEntity,
    templates: &NpcTemplateTable,
) -> StatureIdentity {
    let is_player = entity.kind == NpcKind::Player;
    let display_type = if is_player {
        select_player_body(entity.figure, entity.sex)
            .body_type
            .as_str()
            .to_string()
    } else {
        templates
            .res_type_override(&entity.title)
            .unwrap_or(entity.npc_res_type.as_str())
            .to_string()
    };
    StatureIdentity {
        is_player,
        display_type,
        mounted: entity.equipment.is_riding,
        horse_id: entity.equipment.ids.horse,
    }
}

/// Immutable visual request key derived solely from authoritative `WorldEntity` + `NpcTemplateTable`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum VisualRequestKey {
    Player {
        body_type: CharacterBodyType,
        mounted: bool,
        equipment: PlayerEquipmentIds,
        action: LogicalAction,
        skill_id: u16,
        cast_stage: u8,
        cast_seq: u32,
    },
    NormalNpc {
        /// Effective display type (`title` template override per `0x004f6900`, else `entity.npc_res_type`).
        display_type: String,
        action: LogicalAction,
    },
}

impl VisualRequestKey {
    /// Derives the immutable request key from authoritative world state.
    #[must_use]
    pub fn from_entity(entity: &WorldEntity, templates: &NpcTemplateTable) -> Self {
        let action = entity.doing.to_logical_action();
        if entity.kind == NpcKind::Player {
            let selection = select_player_body(entity.figure, entity.sex);
            let (skill_id, cast_stage, cast_seq) = match (entity.doing, entity.active_cast) {
                (
                    NpcDoing::Attack
                    | NpcDoing::SpecialSkill
                    | NpcDoing::Special1
                    | NpcDoing::Special2
                    | NpcDoing::RunAttack
                    | NpcDoing::RunAttackMagic
                    | NpcDoing::Pet
                    | NpcDoing::Revive
                    | NpcDoing::MovePos
                    | NpcDoing::KnockBack
                    | NpcDoing::Drag,
                    Some(cast),
                ) => (cast.skill_id, 0, cast.cast_seq),
                (NpcDoing::Cast | NpcDoing::Special3, Some(cast)) => {
                    (cast.skill_id, 1, cast.cast_seq)
                }
                _ => (0, 0, 0),
            };
            Self::Player {
                body_type: selection.body_type,
                mounted: entity.equipment.is_riding,
                equipment: entity.equipment.ids,
                action,
                skill_id,
                cast_stage,
                cast_seq,
            }
        } else {
            let display_type = templates
                .res_type_override(&entity.title)
                .unwrap_or(entity.npc_res_type.as_str())
                .to_string();
            Self::NormalNpc {
                display_type,
                action,
            }
        }
    }
}

/// CPU-resident visual model variant for one cached entity.
// Preserves the exact unboxed `PaperdollCharacter` field contract required by TASK-11-06-08.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum EntityVisualModel {
    PlayerPaperdoll {
        paperdoll: PaperdollCharacter,
        mount: PlayerMountComposition,
        equipment_note: PlayerEquipmentNote,
    },
    NormalNpc {
        model: Model3D,
        weapons: Vec<NormalNpcWeaponModel>,
        mount: Option<Model3D>,
        mesh_path: String,
        mtl_path: String,
        ani_path: String,
        mount_ani_path: Option<String>,
    },
}

/// Cached visual entry owned by `WorldRenderBridge`, keyed by generational `EntityKey`.
#[derive(Debug, Clone)]
pub struct EntityVisualInstance {
    pub request_key: VisualRequestKey,
    pub model: EntityVisualModel,
    pub scale_pct: f32,
    doing_loop_override: bool,
}

/// Bounded failure state for one entity's last failed visual identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedVisualEntry {
    pub request_key: VisualRequestKey,
    pub attempts: u32,
    pub last_error: String,
    /// Suppresses retries across `LogicalAction` transitions for the same `NormalNpc` `display_type`.
    pub action_independent: bool,
}

impl FailedVisualEntry {
    fn matches_request(&self, request_key: &VisualRequestKey) -> bool {
        if self.action_independent {
            matches!(
                (&self.request_key, request_key),
                (
                    VisualRequestKey::NormalNpc {
                        display_type: failed_display,
                        ..
                    },
                    VisualRequestKey::NormalNpc { display_type, .. },
                ) if failed_display == display_type
            )
        } else {
            self.request_key == *request_key
        }
    }

    fn matches_normal_npc(&self, display_type: &str, action: LogicalAction) -> bool {
        match &self.request_key {
            VisualRequestKey::NormalNpc {
                display_type: failed_display,
                action: failed_action,
            } => {
                failed_display == display_type
                    && (self.action_independent || *failed_action == action)
            }
            VisualRequestKey::Player { .. } => false,
        }
    }
}

fn is_action_independent_visual_error(err: &WorldError) -> bool {
    matches!(
        err,
        WorldError::NpcVisual(
            NpcVisualError::Missing { .. }
                | NpcVisualError::Corrupt { .. }
                | NpcVisualError::EmptyGeometry { .. }
                | NpcVisualError::InvalidGeometry { .. }
        )
    )
}

/// Visual presentation descriptor for one active non-waiting missile.
#[derive(Debug, Clone, PartialEq)]
pub struct MissileRenderDescriptor {
    pub def_id: u16,
    pub phase: MissilePhase,
    pub world_mps: (i32, i32),
    pub height: i32,
    pub dir: u8,
    pub sfx_raw: Vec<u8>,
    pub elapsed_ms: f32,
    pub crit: bool,
}

/// Visual presentation descriptor for one active skill `.3e`/`.spr` effect.
#[derive(Debug, Clone, PartialEq)]
pub struct SkillEffectRenderDescriptor {
    pub raw_sfx_path: Vec<u8>,
    pub world_mps: (i32, i32),
    pub height: i32,
    pub elapsed_ms: f32,
    pub looping: bool,
    pub crit: bool,
    pub socket_world_transform: Option<[[f32; 4]; 4]>,
    pub dir: u8,
    pub rotate_by_dir: bool,
    pub render_below_entity: bool,
}

#[derive(Debug, Clone, Copy)]
struct EntitySfxAnchor {
    socket_hl: Option<[[f32; 4]; 4]>,
    socket_hr: Option<[[f32; 4]; 4]>,
    stature_height: i32,
    dir: u8,
    visual_mps: (i32, i32),
}

/// One-shot audio trigger emitted when a missile enters a new presentation phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissileAudioEvent {
    pub def_id: u16,
    pub phase: MissilePhase,
    /// Sound phase index: `0` = Fly, `1` = Collision, `2` = Vanish (Section 3).
    pub sound_index: u8,
    pub sound_raw: Vec<u8>,
    pub world_mps: (i32, i32),
}

/// Skill audio trigger or persist-loop stop emitted into [`RenderFrame`].
/// See `docs/evidence/combat-skill-and-npc-action-sfx.md` (§2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillAudioEvent {
    pub owner_dw_id: u32,
    pub skill_id: u16,
    pub raw_cell: Vec<u8>,
    pub world_mps: (i32, i32),
    pub crit: bool,
    pub variant_seed: usize,
    pub looping: bool,
    pub stop: bool,
}

/// Character, monster, or NPC action audio trigger or footstep-loop stop emitted into [`RenderFrame`].
/// See `docs/evidence/combat-skill-and-npc-action-sfx.md` (§3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcActionAudioEvent {
    pub entity_dw_id: u32,
    pub sound_table_row: usize,
    pub action_index: usize,
    pub world_mps: (i32, i32),
    pub looping: bool,
    pub stop_loop: bool,
}

/// Live local-player status visual descriptor projected from `WorldState::local_statuses`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalStatusDescriptor {
    pub status_id: u16,
    pub remaining_seconds: i32,
    pub payload: jx2_protocol::CombatStatusPayload,
    pub title: Option<String>,
}

/// Projected overhead numeric combat feedback descriptor for one active entity slot.
#[derive(Debug, Clone, PartialEq)]
pub struct CombatFeedbackDescriptor {
    pub entity_dw_id: u32,
    pub world_mps: (i32, i32),
    pub horizontal_offset: i32,
    pub amount: i32,
    pub kind: u8,
    pub remaining_ticks: i32,
    pub aliases: Vec<String>,
    pub blood_config: Option<jx2_render::BloodPopConfig>,
}

/// Projected game-level one-shot audio event (`[Game]` indices in `\settings\sound_list.txt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameAudioEvent {
    /// Ground item drop (`[Game] 0..=8`, `KObjSet::ClientAdd` `0x004f2be9`).
    GroundDrop { obj_id: u32, sound_index: u32 },
    /// Local player level-up (`[Game] 9`).
    LevelUp { new_level: u16 },
    /// Local player learned a new skill (`[Game] 10`).
    LearnSkill { skill_id: u16 },
}

/// Active weapon blade-trail descriptor (`SkillResourceEntry.blade`, `U-SFX-3`).
#[derive(Debug, Clone, PartialEq)]
pub struct BladeTrailRenderDescriptor {
    pub entity_dw_id: u32,
    pub cast_seq: u32,
    pub blade: String,
    /// `SkillResourceEntry::blade_ani` (`\image\effect\blade\ani\`).
    pub blade_ani: String,
    /// `SkillResourceEntry::blade_mtl` (`\image\effect\blade\mtl\`).
    pub blade_mtl: String,
    pub elapsed_ms: f32,
    pub weapon_hand_mode: u8,
    pub socket_hr: Option<[[f32; 4]; 4]>,
    pub socket_hl: Option<[[f32; 4]; 4]>,
    /// Legacy `blade_screen_blend` (`represent3.dll 0x10148608`).
    pub screen_blend: bool,
}

/// Active entity motion-blur afterimage descriptor (`SkillResourceEntry.blur_num`, `U-SFX-6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AfterimageTargetDescriptor {
    pub entity_dw_id: u32,
    pub blur_num: u32,
    pub blur_interval_ms: u32,
}

/// Active flying missile motion-blur afterimage descriptor (`MissileResDef.blur_num`, `U-SFX-6`).
#[derive(Debug, Clone, PartialEq)]
pub struct MissileBlurDescriptor {
    pub missile_key: MissileKey,
    pub def_id: u16,
    pub world_mps: (i32, i32),
    pub height: i32,
    pub dir: u8,
    pub blur_num: u32,
    pub blur_interval_ms: u32,
    pub sfx_raw: Vec<u8>,
    pub elapsed_ms: f32,
}

/// Ground shadow descriptor beneath a visible entity (`CharacterTypeEntry::shadow_size`).
#[derive(Debug, Clone, PartialEq)]
pub struct EntityShadowDescriptor {
    pub entity_dw_id: u32,
    pub world_mps: (i32, i32),
    pub map_z: i32,
    pub shadow_size: u32,
    pub sort_key: f64,
    pub config: ShadowConfig,
}

/// Decorate `.3e` effect descriptor attached to an entity socket (`DecorateEffectInfo.ini`).
/// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.3.
#[derive(Debug, Clone, PartialEq)]
pub struct DecorateEffectRenderDescriptor {
    pub entity_dw_id: u32,
    pub effect_path: String,
    pub socket_world_transform: [[f32; 4]; 4],
}

/// Render-ready ground object snapshot projected from `WorldState::ground_objects`
/// (`0x004e5f7b`, `0x004f29a0..0x004f2ad6`, `0x005eaa80`).
/// See docs/evidence/world-entity-sync-fsm-and-tables-parity.md.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroundObjectRenderDescriptor {
    pub obj_id: u32,
    pub data_id: i32,
    pub kind: u8,
    pub mps_x: i32,
    pub mps_y: i32,
    pub dir: u8,
    pub state: u8,
    pub lifetime_remaining: i32,
    pub param0: i32,
    pub param1: i32,
    pub label: String,
    pub name_color_argb: Option<u32>,
    pub visual_metrics: ObjVisualMetrics,
    pub mesh: String,
    pub mtl: String,
    pub image_or_sfx: String,
    pub sound: String,
}

/// Complete CPU-side frame snapshot emitted by [`WorldRenderBridge::collect_scene`].
///
/// Intentionally carries no `alpha` field: FEAT-11 renders authoritative current positions
/// (sub-tick interpolation and GPU upload belong to downstream renderer/session tasks).
#[derive(Debug, Default)]
pub struct RenderFrame {
    /// Depth-sorted 3D scene items (`SceneLayer::WorldEntity`, deterministic tie-breaks).
    pub scene: SceneQueue,
    /// Projected overhead health bars and text stacks, sorted deterministically by `entity_id`.
    pub overlays: Vec<OverheadOverlayDescriptor>,
    /// Live slot-1 local player sleep-effect state (`KPlayer+0x668c` bit 4, `0x03a60102`).
    pub local_sleep_effect_active: bool,
    /// Active local-player status descriptors projected from `WorldState::local_statuses`.
    pub local_statuses: Vec<LocalStatusDescriptor>,
    /// Active non-waiting missile visual descriptors projected from `WorldState::missiles`.
    pub missiles: Vec<MissileRenderDescriptor>,
    /// One-shot missile audio events emitted on `(MissileKey, MissilePhase)` transitions.
    pub missile_audio_events: Vec<MissileAudioEvent>,
    /// Scheduled skill burst, target, and persist audio events projected from `WorldState`.
    pub skill_audio_events: Vec<SkillAudioEvent>,
    /// Character, monster, and NPC action transition audio events projected from `WorldState`.
    pub npc_action_audio_events: Vec<NpcActionAudioEvent>,
    /// Active overhead numeric combat feedback descriptors projected from active entities.
    pub combat_feedback: Vec<CombatFeedbackDescriptor>,
    /// Active skill caster/target/persist `.3e`/`.spr` descriptors projected from `WorldState::skill_effects`.
    pub skill_effects: Vec<SkillEffectRenderDescriptor>,
    /// Active subworld weather ID (`0xff` = clear).
    pub weather: u8,
    /// Projected `[Game]` audio events (ground drops, level-up, learn-skill).
    pub game_audio_events: Vec<GameAudioEvent>,
    /// Active weapon blade trails emitted by casting entities (`doing == Attack`).
    pub blade_trails: Vec<BladeTrailRenderDescriptor>,
    /// Active entity afterimage blur configs (`SkillResourceEntry.blur_num > 0`).
    pub afterimage_targets: Vec<AfterimageTargetDescriptor>,
    /// Active flying missile afterimage blur configs (`MissileResDef.blur_num > 0`).
    pub missile_blurs: Vec<MissileBlurDescriptor>,
    /// Ground shadow descriptors beneath visible entities.
    pub entity_shadows: Vec<EntityShadowDescriptor>,
    /// Socket-attached `.3e` decorate effect descriptors (`DecorateEffectInfo.ini`).
    pub decorate_effects: Vec<DecorateEffectRenderDescriptor>,
    /// Render-ready ground object descriptors sorted deterministically by `obj_id`.
    pub ground_objects: Vec<GroundObjectRenderDescriptor>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveLocalFootstepLoop {
    key: EntityKey,
    entity_dw_id: u32,
    sound_table_row: usize,
    world_mps: (i32, i32),
}

#[derive(Debug)]
enum PendingVisualKind {
    PlayerClipSwitch {
        request_key: VisualRequestKey,
        skill_clip: Option<String>,
        speed_percent_override: Option<u32>,
    },
    PlayerFull {
        request_key: VisualRequestKey,
        skill_clip: Option<String>,
        speed_percent_override: Option<u32>,
    },
    NormalNpc {
        action: LogicalAction,
    },
}

#[derive(Debug)]
struct PendingVisualLoad {
    key: EntityKey,
    dw_id: u32,
    is_local: bool,
    in_frustum: bool,
    dist_sq_mps: f64,
    kind: PendingVisualKind,
}

#[inline]
fn build_pending_visual_load(
    world: &WorldState,
    key: EntityKey,
    entity: &WorldEntity,
    camera: Option<&IsometricCamera>,
    reconciler: Option<&VisualPositionReconciler>,
    kind: PendingVisualKind,
) -> PendingVisualLoad {
    let is_local = world.local_player == Some(key);
    let (in_frustum, dist_sq_mps) = if let Some(cam) = camera {
        let mps = entity_world_mps(entity);
        let offset = reconciler.map_or((0.0, 0.0), |r| r.offset(entity.dw_id));
        let visual_mps = apply_mps_offset((mps.x, mps.y), offset);
        let visual_world = WorldMpsCoord::new(visual_mps.0, visual_mps.1, mps.z);
        let in_frustum = is_entity_in_viewport_frustum(cam, visual_world);
        let dx = f64::from(visual_mps.0) - f64::from(cam.focus_x);
        let dy = f64::from(visual_mps.1) - f64::from(cam.focus_y);
        (in_frustum, dx * dx + dy * dy)
    } else {
        (false, 0.0)
    };
    PendingVisualLoad {
        key,
        dw_id: entity.dw_id,
        is_local,
        in_frustum,
        dist_sq_mps,
        kind,
    }
}

/// CPU-side visual cache, identity reconciliation, and single-advance animation bridge.
#[derive(Debug)]
pub struct WorldRenderBridge {
    vfs: Arc<VirtualFileSystem>,
    registry: Arc<NpcResRegistry>,
    npc_cache: NpcVisualCache,
    duration_cache: HashMap<DurationIdentity, Vec<VisualClipMetadata>>,
    visuals: HashMap<EntityKey, EntityVisualInstance>,
    failures: HashMap<EntityKey, FailedVisualEntry>,
    presented_missile_phases: HashMap<MissileKey, MissilePhase>,
    prev_entity_actions: HashMap<EntityKey, (NpcDoing, LogicalAction)>,
    active_local_footstep_loop: Option<ActiveLocalFootstepLoop>,
    consumed_skill_audio_seq: u64,
    consumed_missile_audio_seq: u64,
    resolved_texture_paths: HashMap<u32, ResolvedTextureSource>,
    load_attempts_total: u64,
    visual_load_budget: usize,
    pending_visual_loads_scratch: Vec<PendingVisualLoad>,
    pose_scratch: PoseEvalScratch,
    pose_pool: Vec<SkeletalPose>,
    active_seen_scratch: HashSet<EntityKey>,
    active_keys_scratch_ordered: Vec<EntityKey>,
    entity_sfx_anchors_scratch: HashMap<u32, EntitySfxAnchor>,
    hand_socket_targets_scratch: HashSet<u32>,
    seen_ground_drop_obj_ids: HashSet<u32>,
    prev_local_level: Option<(u32, u16)>,
    prev_local_skills: Option<(u32, HashSet<u16>)>,
}

impl WorldRenderBridge {
    /// Loads the `NpcResRegistry` from `vfs` and initializes an empty bridge.
    pub fn new(vfs: Arc<VirtualFileSystem>) -> Result<Self, WorldError> {
        let registry = load_npc_registry(&vfs)?;
        Ok(Self::with_registry(vfs, registry))
    }

    /// Creates a bridge using a pre-loaded `NpcResRegistry`.
    #[must_use]
    pub fn with_registry(vfs: Arc<VirtualFileSystem>, registry: NpcResRegistry) -> Self {
        Self::with_shared_registry(vfs, Arc::new(registry))
    }

    /// Creates a bridge sharing a pre-loaded `Arc<NpcResRegistry>`.
    /// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §5.1.
    #[must_use]
    pub fn with_shared_registry(
        vfs: Arc<VirtualFileSystem>,
        registry: Arc<NpcResRegistry>,
    ) -> Self {
        Self {
            vfs,
            registry,
            npc_cache: NpcVisualCache::new(),
            duration_cache: HashMap::new(),
            visuals: HashMap::new(),
            failures: HashMap::new(),
            presented_missile_phases: HashMap::new(),
            prev_entity_actions: HashMap::new(),
            active_local_footstep_loop: None,
            consumed_skill_audio_seq: 0,
            consumed_missile_audio_seq: 0,
            resolved_texture_paths: HashMap::new(),
            load_attempts_total: 0,
            visual_load_budget: DEFAULT_VISUAL_LOAD_BUDGET_PER_SNAPSHOT,
            pending_visual_loads_scratch: Vec::new(),
            pose_scratch: PoseEvalScratch::default(),
            pose_pool: Vec::new(),
            active_seen_scratch: HashSet::new(),
            active_keys_scratch_ordered: Vec::new(),
            entity_sfx_anchors_scratch: HashMap::new(),
            hand_socket_targets_scratch: HashSet::new(),
            seen_ground_drop_obj_ids: HashSet::new(),
            prev_local_level: None,
            prev_local_skills: None,
        }
    }

    /// Returns a cloned handle to the shared `NpcResRegistry`.
    #[must_use]
    pub fn shared_registry(&self) -> Arc<NpcResRegistry> {
        Arc::clone(&self.registry)
    }

    /// Borrow of the loaded `NpcResRegistry`.
    #[must_use]
    pub fn registry(&self) -> &NpcResRegistry {
        &self.registry
    }

    /// Public library API for `FEAT-11`/`FEAT-18` stall mesh rendering.
    #[must_use]
    pub fn resolve_entity_stall_model(
        &self,
        entity: &WorldEntity,
    ) -> Option<&jx2_render::StallModelEntry> {
        if entity.doing != NpcDoing::Stall && entity.stall_state == 0 {
            return None;
        }
        self.registry.resolve_stall_model(
            entity.stall_state,
            select_player_body(entity.figure, entity.sex).body_type,
        )
    }

    /// Public library API for `FEAT-13` five-element combat/tooltip queries.
    #[must_use]
    pub fn resolve_entity_wuxing(
        &self,
        world: &WorldState,
        entity: &WorldEntity,
    ) -> Option<jx2_render::NpcWuxingEntry> {
        let tpl = world.templates.get(entity.template_id)?;
        self.registry.npc_wuxing_for(&tpl.name)
    }

    /// Public library API for `FEAT-11`/`FEAT-15` common-animation preloading/queries.
    #[must_use]
    pub fn is_common_npc_anim(&self, action: &str) -> bool {
        self.registry
            .common_anim_id(self.registry.canonical_action_name(action))
            .is_some()
    }

    /// Resolves a `DecorateModelInfo.ini` entry and computes its Direct3D row-vector world matrix.
    /// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.3.
    #[must_use]
    pub fn resolve_decorate_model_transform(
        &self,
        key: &str,
        socket_world: [[f32; 4]; 4],
    ) -> Option<(&DecorateModelEntry, [[f32; 4]; 4])> {
        let entry = self.registry.decorate_model(key)?;
        let local = decorate_trans_matrix(
            [entry.trans[0], entry.trans[1], entry.trans[2]],
            [entry.trans[3], entry.trans[4], entry.trans[5]],
            [entry.trans[6], entry.trans[7], entry.trans[8]],
        );
        // Direct3D row-vector convention: local * socket_world.
        Some((entry, mat4_mul(&local, &socket_world)))
    }

    /// Loads a `DecorateModelInfo.ini` mesh attachment (`MeshName`/`MtlName`/`AniName`) and queues
    /// it into `scene` on `SceneLayer::WorldEntity` at the resolved socket transform.
    pub fn push_decorate_model(
        &self,
        vfs: &VirtualFileSystem,
        key: &str,
        entity_dw_id: u32,
        socket_world: [[f32; 4]; 4],
        sort_key: f64,
        scene: &mut SceneQueue,
    ) -> bool {
        let Some((entry, world_transform)) =
            self.resolve_decorate_model_transform(key, socket_world)
        else {
            return false;
        };
        if entry.mesh_name.trim().is_empty() {
            return false;
        }
        let Ok(mesh_bytes) = read_vfs_gbk(vfs, &entry.mesh_name) else {
            return false;
        };
        let Ok(mesh) = MeshFile::parse(&mesh_bytes) else {
            return false;
        };
        let mesh = Arc::new(mesh);
        let material = if entry.mtl_name.trim().is_empty() {
            None
        } else {
            read_vfs_gbk(vfs, &entry.mtl_name)
                .ok()
                .and_then(|bytes| MaterialFile::parse(&bytes).ok())
                .map(Arc::new)
        };
        let anim_set = if entry.ani_name.trim().is_empty() {
            None
        } else {
            read_vfs_gbk(vfs, &entry.ani_name)
                .ok()
                .and_then(|bytes| AnimationSetFile::parse(&bytes).ok())
                .map(Arc::new)
        };
        let mut model = Model3D::new(Arc::clone(&mesh), material.clone(), anim_set);
        model.world_transform = world_transform;
        let pose = model.evaluate_pose();
        scene.push(
            SceneLayer::WorldEntity,
            sort_key,
            u64::from(entity_dw_id),
            SceneItem::Mesh(SceneMeshItem {
                mesh,
                pose,
                material,
                texture_hash: None,
                subset_texture_hashes: model.subset_texture_hashes,
                world_transform,
                blend_mode: BlendMode::Opaque,
                tint: [1.0, 1.0, 1.0, 1.0],
                depth_test: true,
                unlit: false,
                morph_overrides: Vec::new(),
                wrap_mode: TextureWrapMode::Repeat,
            }),
        );
        true
    }

    /// Resolves a `DecorateEffectInfo.ini` entry and appends a `.3e` descriptor with its
    /// Direct3D row-vector socket world transform.
    pub fn push_decorate_effect(
        &self,
        key: &str,
        entity_dw_id: u32,
        socket_world: [[f32; 4]; 4],
        out: &mut Vec<DecorateEffectRenderDescriptor>,
    ) -> bool {
        let Some(entry) = self.registry.decorate_effect(key) else {
            return false;
        };
        if entry.effect_name.trim().is_empty() {
            return false;
        }
        let local =
            decorate_trans_matrix(entry.trans_scale, entry.trans_rot, entry.trans_translate);
        // Direct3D row-vector convention: local * socket_world.
        let socket_world_transform = mat4_mul(&local, &socket_world);
        out.push(DecorateEffectRenderDescriptor {
            entity_dw_id,
            effect_path: entry.effect_name.clone(),
            socket_world_transform,
        });
        true
    }

    /// Number of currently cached active entity visual instances.
    #[must_use]
    pub fn cached_visual_count(&self) -> usize {
        self.visuals.len()
    }

    /// Number of currently tracked failed entity entries.
    #[must_use]
    pub fn failed_visual_count(&self) -> usize {
        self.failures.len()
    }

    /// Read-only inspection of one cached visual instance.
    #[must_use]
    pub fn get_visual(&self, key: EntityKey) -> Option<&EntityVisualInstance> {
        self.visuals.get(&key)
    }

    /// Read-only inspection of one entity's bounded failure state.
    #[must_use]
    pub fn failure_for(&self, key: EntityKey) -> Option<&FailedVisualEntry> {
        self.failures.get(&key)
    }

    /// Cumulative count of visual resource load attempts across the bridge lifetime.
    #[must_use]
    pub fn load_attempts_total(&self) -> u64 {
        self.load_attempts_total
    }

    /// Sets the maximum number of synchronous visual builds or uncached player clip switches per snapshot (clamped to `>= 1`).
    pub fn set_visual_load_budget(&mut self, limit: usize) {
        self.visual_load_budget = limit.max(1);
    }

    /// Returns the resolved diffuse TGA VFS path for a `hash_gbk_path` key, if known.
    #[must_use]
    pub fn resolved_texture_path(&self, hash: u32) -> Option<&str> {
        self.resolved_texture_paths
            .get(&hash)
            .map(|source| source.diffuse_path.as_str())
    }

    /// Returns the resolved diffuse TGA VFS path and optional separate opacity mask path.
    #[must_use]
    pub fn resolved_texture_source(&self, hash: u32) -> Option<(&str, Option<&str>)> {
        self.resolved_texture_paths
            .get(&hash)
            .map(|source| (source.diffuse_path.as_str(), source.opacity_path.as_deref()))
    }

    /// Refreshes reusable active-entity key scratch buffers from `world` in deterministic `dw_id` order.
    pub(crate) fn refresh_active_entity_keys(&mut self, world: &WorldState) {
        world.collect_active_entity_keys_into(
            &mut self.active_seen_scratch,
            &mut self.active_keys_scratch_ordered,
        );
    }

    /// Reconciles cached visuals and bounded failure records against `active_keys_scratch_ordered`.
    pub(crate) fn reconcile_active_entities_slice(
        &mut self,
        world: &WorldState,
        camera: Option<&IsometricCamera>,
        reconciler: Option<&VisualPositionReconciler>,
    ) {
        self.visuals
            .retain(|key, _| self.active_seen_scratch.contains(key));
        self.failures
            .retain(|key, _| self.active_seen_scratch.contains(key));

        let mut pending = std::mem::take(&mut self.pending_visual_loads_scratch);
        pending.clear();

        // Pass 1 (unbudgeted): visibility, exact cache hits, cached clip switches, and failure caps.
        for idx in 0..self.active_keys_scratch_ordered.len() {
            let key = self.active_keys_scratch_ordered[idx];
            let Some(entity) = world.get(key) else {
                continue;
            };
            if !matches!(
                world.evaluate_visibility(key),
                VisibilityOutcome::Decided(EntityVisibility { model: true, .. })
            ) {
                self.visuals.remove(&key);
                continue;
            }

            if entity.kind == NpcKind::Player {
                let (skill_id, cast_stage, cast_seq, skill_clip, speed_percent_override) =
                    resolve_entity_skill_visual(entity, &self.registry, &world.skills);
                let mut request_key = VisualRequestKey::from_entity(entity, &world.templates);
                if let VisualRequestKey::Player {
                    skill_id: key_skill,
                    cast_stage: key_stage,
                    cast_seq: key_seq,
                    ..
                } = &mut request_key
                {
                    *key_skill = skill_id;
                    *key_stage = cast_stage;
                    *key_seq = cast_seq;
                }

                let mut clip_switch_eligible = false;
                let mut has_stale_visual = false;
                if let Some(instance) = self.visuals.get_mut(&key) {
                    if instance.request_key == request_key {
                        apply_doing_loop_override(instance, entity.doing);
                        if entity.doing.starts_at_action_end() {
                            snap_visual_to_end(&mut instance.model);
                        }
                        if let EntityVisualModel::PlayerPaperdoll { equipment_note, .. } =
                            &mut instance.model
                        {
                            *equipment_note =
                                PlayerEquipmentNote::from_equipment(&entity.equipment);
                        }
                        self.failures.remove(&key);
                        continue;
                    }

                    // Player animation-only clip-switch fast path: when body_type, mount state, and
                    // equipment/coat slots are unchanged, swap only `.ani` clips without rebuilding
                    // meshes, materials, or textures. Cached `.ani` switches are free; uncached ones
                    // are budgeted in Pass 2.
                    if let (
                        VisualRequestKey::Player {
                            body_type: cached_body_type,
                            mounted: cached_mounted,
                            equipment: cached_equipment,
                            ..
                        },
                        EntityVisualModel::PlayerPaperdoll {
                            paperdoll,
                            mount,
                            equipment_note,
                        },
                        VisualRequestKey::Player {
                            body_type,
                            mounted,
                            equipment,
                            ..
                        },
                    ) = (&instance.request_key, &mut instance.model, &request_key)
                    {
                        if cached_body_type == body_type
                            && cached_mounted == mounted
                            && cached_equipment == equipment
                        {
                            let mut req = PlayerVisualRequest::from_entity(entity);
                            req.skill_clip = skill_clip.clone();
                            req.speed_percent_override = speed_percent_override;
                            if player_clip_switch_is_cached(
                                &self.vfs,
                                &self.registry,
                                &self.npc_cache,
                                &req,
                                paperdoll.mount.is_some(),
                            ) {
                                if switch_player_visual_action(
                                    &self.vfs,
                                    &self.registry,
                                    &mut self.npc_cache,
                                    &req,
                                    entity.doing.starts_at_action_end(),
                                    paperdoll,
                                    mount,
                                )
                                .is_ok()
                                {
                                    *equipment_note =
                                        PlayerEquipmentNote::from_equipment(&entity.equipment);
                                    instance.request_key = request_key;
                                    apply_doing_loop_override(instance, entity.doing);
                                    self.failures.remove(&key);
                                    continue;
                                }
                            } else {
                                clip_switch_eligible = true;
                            }
                        } else {
                            has_stale_visual = true;
                        }
                    } else {
                        has_stale_visual = true;
                    }
                }

                if let Some(entry) = self.failures.get(&key) {
                    if entry.matches_request(&request_key) {
                        if entry.attempts >= MAX_VISUAL_LOAD_ATTEMPTS {
                            self.visuals.remove(&key);
                            continue;
                        }
                    } else {
                        self.failures.remove(&key);
                    }
                }

                // Evict stale body/mount/equipment visuals immediately so deferred entities never render old gear.
                if has_stale_visual {
                    self.visuals.remove(&key);
                }

                let kind = if clip_switch_eligible {
                    PendingVisualKind::PlayerClipSwitch {
                        request_key,
                        skill_clip,
                        speed_percent_override,
                    }
                } else {
                    PendingVisualKind::PlayerFull {
                        request_key,
                        skill_clip,
                        speed_percent_override,
                    }
                };
                pending.push(build_pending_visual_load(
                    world, key, entity, camera, reconciler, kind,
                ));
                continue;
            }

            // Borrowed NormalNpc comparison avoids allocating `display_type: String` on cache hits,
            // same-file clip switches, and suppressed failure retries.
            let display_type = world
                .templates
                .res_type_override(&entity.title)
                .unwrap_or(entity.npc_res_type.as_str());
            let action = entity.doing.to_logical_action();

            let mut has_stale_visual = false;
            if let Some(instance) = self.visuals.get_mut(&key) {
                if let VisualRequestKey::NormalNpc {
                    display_type: cached_display_type,
                    action: cached_action,
                } = &instance.request_key
                {
                    if cached_display_type == display_type && *cached_action == action {
                        apply_doing_loop_override(instance, entity.doing);
                        if entity.doing.starts_at_action_end() {
                            snap_visual_to_end(&mut instance.model);
                        }
                        self.failures.remove(&key);
                        continue;
                    }
                }

                // NormalNpc same-file clip-switch fast path (requires matching display_type so weapons/mount stay valid).
                if let (
                    VisualRequestKey::NormalNpc {
                        display_type: cached_display_type,
                        action: cached_action,
                    },
                    EntityVisualModel::NormalNpc {
                        model,
                        weapons,
                        mount,
                        mesh_path,
                        mtl_path,
                        ani_path,
                        mount_ani_path,
                    },
                ) = (&mut instance.request_key, &mut instance.model)
                {
                    if cached_display_type == display_type {
                        if let Ok(resolved) = self.registry.resolve_normal_npc(display_type, action)
                        {
                            let same_files = resolved.mesh_path == *mesh_path
                                && resolved.mtl_path == *mtl_path
                                && resolved.ani_path == *ani_path
                                && resolved.mount.as_ref().map(|m| m.ani_path.as_str())
                                    == mount_ani_path.as_deref();
                            let mounted = mount.is_some();
                            let effective_clip = model.anim_set.as_ref().and_then(|anim| {
                                resolve_available_clip(anim, &resolved.clip_name, mounted)
                                    .map(str::to_string)
                            });
                            let clip_valid = effective_clip.as_deref().is_some_and(|name| {
                                model
                                    .anim_set
                                    .as_ref()
                                    .and_then(|anim| anim.find_clip(name))
                                    .is_some_and(|clip| {
                                        let duration = clip.total_duration_ms();
                                        duration.is_finite() && duration > 0.0
                                    })
                            });
                            if same_files && clip_valid {
                                let mut candidate = model.clone();
                                candidate.speed_percent = resolved.speed_percent as f32;
                                let looping = entity.doing.is_looping_paint();
                                let snap_to_end = entity.doing.starts_at_action_end();
                                let clip_name =
                                    effective_clip.as_deref().unwrap_or(&resolved.clip_name);
                                apply_npc_part_action_state(
                                    &mut candidate,
                                    Some(clip_name),
                                    looping,
                                    snap_to_end,
                                );
                                let pose = candidate.evaluate_pose();
                                let pose_valid = pose.bone_palette.len()
                                    == candidate.mesh.bone_count()
                                    && pose_nonfinite_reason(&pose).is_none();
                                if pose_valid {
                                    *model = candidate;
                                    if let (Some(mount_model), Some(mount_ref)) =
                                        (mount.as_mut(), &resolved.mount)
                                    {
                                        mount_model.speed_percent = resolved.speed_percent as f32;
                                        let mount_clip = mount_model
                                            .anim_set
                                            .as_ref()
                                            .and_then(|anim| {
                                                resolve_available_clip(
                                                    anim,
                                                    &mount_ref.clip_name,
                                                    true,
                                                )
                                            })
                                            .map(str::to_string);
                                        apply_npc_part_action_state(
                                            mount_model,
                                            mount_clip.as_deref(),
                                            looping,
                                            snap_to_end,
                                        );
                                    }
                                    for weapon in weapons.iter_mut() {
                                        if let Some(anim) = weapon.model.anim_set.as_ref() {
                                            let weapon_clip = resolve_available_clip(
                                                anim,
                                                &resolved.clip_name,
                                                mounted,
                                            )
                                            .map(str::to_string);
                                            apply_npc_part_action_state(
                                                &mut weapon.model,
                                                weapon_clip.as_deref(),
                                                looping,
                                                snap_to_end,
                                            );
                                        }
                                    }
                                    instance.scale_pct =
                                        sanitize_scale_pct(resolved.scale, DEFAULT_NPC_SCALE_PCT);
                                    *cached_action = action;
                                    instance.doing_loop_override = looping != action.is_looping();
                                    self.failures.remove(&key);
                                    continue;
                                }
                            }
                        }
                    } else {
                        has_stale_visual = true;
                    }
                } else {
                    has_stale_visual = true;
                }
            }

            if let Some(entry) = self.failures.get(&key) {
                if entry.matches_normal_npc(display_type, action) {
                    if entry.attempts >= MAX_VISUAL_LOAD_ATTEMPTS {
                        self.visuals.remove(&key);
                        continue;
                    }
                } else {
                    self.failures.remove(&key);
                }
            }

            if has_stale_visual {
                self.visuals.remove(&key);
            }

            pending.push(build_pending_visual_load(
                world,
                key,
                entity,
                camera,
                reconciler,
                PendingVisualKind::NormalNpc { action },
            ));
        }

        // Pass 2 (prioritized & budgeted): local -> in-frustum -> nearest MPS -> dw_id.
        if !pending.is_empty() {
            pending.sort_by(|a, b| {
                b.is_local
                    .cmp(&a.is_local)
                    .then_with(|| b.in_frustum.cmp(&a.in_frustum))
                    .then_with(|| a.dist_sq_mps.total_cmp(&b.dist_sq_mps))
                    .then_with(|| a.dw_id.cmp(&b.dw_id))
            });

            let budget = self.visual_load_budget;
            for candidate in pending.drain(..).take(budget) {
                let key = candidate.key;
                let Some(entity) = world.get(key) else {
                    continue;
                };
                match candidate.kind {
                    PendingVisualKind::PlayerClipSwitch {
                        request_key,
                        skill_clip,
                        speed_percent_override,
                    } => {
                        let mut switched = false;
                        if let Some(instance) = self.visuals.get_mut(&key) {
                            if let EntityVisualModel::PlayerPaperdoll {
                                paperdoll,
                                mount,
                                equipment_note,
                            } = &mut instance.model
                            {
                                let mut req = PlayerVisualRequest::from_entity(entity);
                                req.skill_clip = skill_clip.clone();
                                req.speed_percent_override = speed_percent_override;
                                if switch_player_visual_action(
                                    &self.vfs,
                                    &self.registry,
                                    &mut self.npc_cache,
                                    &req,
                                    entity.doing.starts_at_action_end(),
                                    paperdoll,
                                    mount,
                                )
                                .is_ok()
                                {
                                    *equipment_note =
                                        PlayerEquipmentNote::from_equipment(&entity.equipment);
                                    instance.request_key = request_key.clone();
                                    apply_doing_loop_override(instance, entity.doing);
                                    self.failures.remove(&key);
                                    switched = true;
                                }
                            }
                        }
                        if !switched {
                            self.load_player_visual_full(
                                key,
                                entity,
                                request_key,
                                skill_clip,
                                speed_percent_override,
                            );
                        }
                    }
                    PendingVisualKind::PlayerFull {
                        request_key,
                        skill_clip,
                        speed_percent_override,
                    } => {
                        self.load_player_visual_full(
                            key,
                            entity,
                            request_key,
                            skill_clip,
                            speed_percent_override,
                        );
                    }
                    PendingVisualKind::NormalNpc { action } => {
                        let display_type = world
                            .templates
                            .res_type_override(&entity.title)
                            .unwrap_or(entity.npc_res_type.as_str());
                        let request_key = VisualRequestKey::NormalNpc {
                            display_type: display_type.to_string(),
                            action,
                        };
                        self.load_attempts_total += 1;
                        let load_result = self
                            .npc_cache
                            .load_model(&self.vfs, &self.registry, display_type, action)
                            .map(|validated| {
                                let scale_pct = sanitize_scale_pct(
                                    validated.resolved.scale,
                                    DEFAULT_NPC_SCALE_PCT,
                                );
                                (
                                    EntityVisualInstance {
                                        request_key: request_key.clone(),
                                        model: EntityVisualModel::NormalNpc {
                                            model: validated.model,
                                            weapons: validated.weapons,
                                            mount: validated.mount,
                                            mesh_path: validated.resolved.mesh_path,
                                            mtl_path: validated.resolved.mtl_path,
                                            ani_path: validated.resolved.ani_path,
                                            mount_ani_path: validated
                                                .resolved
                                                .mount
                                                .as_ref()
                                                .map(|m| m.ani_path.clone()),
                                        },
                                        scale_pct,
                                        doing_loop_override: false,
                                    },
                                    validated.resolved_textures,
                                )
                            });
                        self.finish_visual_load(key, entity, request_key, load_result);
                    }
                }
            }
        }

        pending.clear();
        self.pending_visual_loads_scratch = pending;
    }

    fn load_player_visual_full(
        &mut self,
        key: EntityKey,
        entity: &WorldEntity,
        request_key: VisualRequestKey,
        skill_clip: Option<String>,
        speed_percent_override: Option<u32>,
    ) {
        self.load_attempts_total += 1;
        let mut req = PlayerVisualRequest::from_entity(entity);
        req.skill_clip = skill_clip;
        req.speed_percent_override = speed_percent_override;
        let load_result =
            build_player_visual_cached(&self.vfs, &self.registry, &req, &mut self.npc_cache).map(
                |built| {
                    let scale_pct = self
                        .registry
                        .character_types
                        .get(built.selection.body_type.as_str())
                        .map(|entry| entry.scale)
                        .map(|scale| sanitize_scale_pct(scale, DEFAULT_PLAYER_SCALE_PCT))
                        .unwrap_or(DEFAULT_PLAYER_SCALE_PCT);
                    (
                        EntityVisualInstance {
                            request_key: request_key.clone(),
                            model: EntityVisualModel::PlayerPaperdoll {
                                paperdoll: built.paperdoll,
                                mount: built.mount,
                                equipment_note: built.equipment_note,
                            },
                            scale_pct,
                            doing_loop_override: false,
                        },
                        built.resolved_textures,
                    )
                },
            );
        self.finish_visual_load(key, entity, request_key, load_result);
    }

    fn finish_visual_load(
        &mut self,
        key: EntityKey,
        entity: &WorldEntity,
        request_key: VisualRequestKey,
        load_result: Result<(EntityVisualInstance, Vec<(u32, ResolvedTextureSource)>), WorldError>,
    ) {
        match load_result {
            Ok((mut instance, textures)) => {
                apply_doing_loop_override(&mut instance, entity.doing);
                if entity.doing.starts_at_action_end() {
                    snap_visual_to_end(&mut instance.model);
                }
                for (hash, source) in textures {
                    self.resolved_texture_paths.entry(hash).or_insert(source);
                }
                self.visuals.insert(key, instance);
                self.failures.remove(&key);
            }
            Err(err) => {
                self.visuals.remove(&key);
                let action_independent = is_action_independent_visual_error(&err);
                let err_msg = err.to_string();
                tracing::warn!(
                    entity_key = ?key,
                    dw_id = entity.dw_id,
                    error = %err_msg,
                    "visual resource load failed"
                );
                match self.failures.get_mut(&key) {
                    Some(entry) if entry.matches_request(&request_key) => {
                        entry.attempts = entry.attempts.saturating_add(1);
                        entry.last_error = err_msg;
                        entry.action_independent = action_independent;
                    }
                    _ => {
                        self.failures.insert(
                            key,
                            FailedVisualEntry {
                                request_key,
                                attempts: 1,
                                last_error: err_msg,
                                action_independent,
                            },
                        );
                    }
                }
            }
        }
    }

    /// Reconciles active visuals and advances each visible cached model exactly once by `dt_ms`.
    pub fn advance_visuals(&mut self, world: &WorldState, dt_ms: f32) {
        self.refresh_active_entity_keys(world);
        self.reconcile_active_entities_slice(world, None, None);
        self.advance_visuals_reconciled(dt_ms);
    }

    /// Advances cached models for already-reconciled `active_keys_scratch_ordered` without evaluating poses.
    pub(crate) fn advance_visuals_reconciled(&mut self, dt_ms: f32) {
        let dt = sanitize_frame_delta_ms(dt_ms);
        for &key in &self.active_keys_scratch_ordered {
            if let Some(instance) = self.visuals.get_mut(&key) {
                match &mut instance.model {
                    EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
                        if dt > 0.0 {
                            paperdoll.advance_time(dt);
                        }
                    }
                    EntityVisualModel::NormalNpc {
                        model,
                        weapons,
                        mount,
                        ..
                    } => {
                        advance_model(model, dt);
                        for weapon in weapons {
                            if weapon.model.anim_set.is_some() {
                                advance_model(&mut weapon.model, dt);
                            }
                        }
                        if let Some(mount_model) = mount {
                            advance_model(mount_model, dt);
                        }
                    }
                }
            }
        }
    }

    /// Reconciles active visuals and collects a depth-sorted [`RenderFrame`] without advancing time.
    ///
    /// Calling this method repeatedly between `advance_visuals` ticks has zero timing side effect.
    /// Model and overhead eligibility follow [`WorldState::evaluate_visibility`] independently:
    /// a failed 3D resource or local `attr_c2 & 1` suppresses meshes while retaining eligible overheads.
    pub fn collect_scene(
        &mut self,
        world: &WorldState,
        camera: &IsometricCamera,
        palette: &NameColorPalette,
        options: &OverheadDisplayOptions,
    ) -> RenderFrame {
        self.collect_scene_inner(world, camera, palette, options, None)
    }

    /// Reads live status deadlines and resources when building visual feedback. Legacy anchor: 0x004ec1a0.
    pub fn collect_scene_with_offsets(
        &mut self,
        world: &WorldState,
        camera: &IsometricCamera,
        palette: &NameColorPalette,
        options: &OverheadDisplayOptions,
        reconciler: &VisualPositionReconciler,
    ) -> RenderFrame {
        self.collect_scene_inner(world, camera, palette, options, Some(reconciler))
    }

    /// Projects queued feedback from world tick timestamps. Legacy anchor: 0x004f8600.
    fn collect_scene_inner(
        &mut self,
        world: &WorldState,
        camera: &IsometricCamera,
        palette: &NameColorPalette,
        options: &OverheadDisplayOptions,
        reconciler: Option<&VisualPositionReconciler>,
    ) -> RenderFrame {
        self.refresh_active_entity_keys(world);
        self.reconcile_active_entities_slice(world, Some(camera), reconciler);
        self.collect_scene_reconciled(world, camera, palette, options, reconciler)
    }

    /// Collects a `RenderFrame` from already-reconciled `active_keys_scratch_ordered`.
    pub(crate) fn collect_scene_reconciled(
        &mut self,
        world: &WorldState,
        camera: &IsometricCamera,
        palette: &NameColorPalette,
        options: &OverheadDisplayOptions,
        reconciler: Option<&VisualPositionReconciler>,
    ) -> RenderFrame {
        let mut frame = RenderFrame::default();
        self.collect_scene_reconciled_into(world, camera, palette, options, reconciler, &mut frame);
        frame
    }

    /// Collects a `RenderFrame` in place from already-reconciled `active_keys_scratch_ordered`,
    /// recycling `SkeletalPose` allocations and all output `Vec` buffers.
    pub(crate) fn collect_scene_reconciled_into(
        &mut self,
        world: &WorldState,
        camera: &IsometricCamera,
        palette: &NameColorPalette,
        options: &OverheadDisplayOptions,
        reconciler: Option<&VisualPositionReconciler>,
        out: &mut RenderFrame,
    ) {
        out.scene.drain_poses_into(&mut self.pose_pool);
        out.overlays.clear();
        out.ground_objects.clear();
        out.local_sleep_effect_active = world.local_effect_state().sleep_active();
        out.local_statuses.clear();
        out.missiles.clear();
        out.missile_audio_events.clear();
        out.skill_audio_events.clear();
        out.npc_action_audio_events.clear();
        out.combat_feedback.clear();
        out.skill_effects.clear();
        out.weather = world.subworld.weather;
        out.game_audio_events.clear();
        out.blade_trails.clear();
        out.afterimage_targets.clear();
        out.missile_blurs.clear();
        out.entity_shadows.clear();
        out.decorate_effects.clear();
        self.entity_sfx_anchors_scratch.clear();

        // Extract hand sockets for active pos_slot ∈ {3, 4, 6} effects and Attack blade trails.
        self.hand_socket_targets_scratch.clear();
        for fx in world.skill_effects() {
            if matches!(fx.pos_slot, 3 | 4 | 6) {
                let active_start = fx.start_tick.saturating_add(u64::from(fx.wait_ticks));
                if world.current_tick >= active_start {
                    if let Some(dw_id) = fx.anchor_dw_id {
                        self.hand_socket_targets_scratch.insert(dw_id);
                    }
                }
            }
        }
        for &key in &self.active_keys_scratch_ordered {
            if let Some(entity) = world.get(key) {
                if entity.doing == NpcDoing::Attack {
                    if let Some(cast) = entity.active_cast {
                        if world
                            .skills
                            .resource_entry(cast.skill_id)
                            .is_some_and(|e| !e.blade.trim().is_empty())
                        {
                            self.hand_socket_targets_scratch.insert(entity.dw_id);
                        }
                    }
                }
            }
        }

        if let Some(active) = self.active_local_footstep_loop {
            if !self.active_seen_scratch.contains(&active.key)
                || world.local_player != Some(active.key)
            {
                let world_mps = world.get(active.key).map_or(active.world_mps, |entity| {
                    let mps = entity_world_mps(entity);
                    (mps.x, mps.y)
                });
                out.npc_action_audio_events.push(NpcActionAudioEvent {
                    entity_dw_id: active.entity_dw_id,
                    sound_table_row: active.sound_table_row,
                    action_index: logical_action_index(LogicalAction::NormalStand),
                    world_mps,
                    looping: false,
                    stop_loop: true,
                });
                self.active_local_footstep_loop = None;
            }
        }
        self.prev_entity_actions
            .retain(|key, _| self.active_seen_scratch.contains(key));

        for idx in 0..self.active_keys_scratch_ordered.len() {
            let key = self.active_keys_scratch_ordered[idx];
            let Some(entity) = world.get(key) else {
                continue;
            };
            let mps = entity_world_mps(entity);
            self.collect_entity_action_audio(
                world,
                key,
                entity,
                (mps.x, mps.y),
                &mut out.npc_action_audio_events,
            );
            for view in entity.overhead_feedback.active_entries(world.current_tick) {
                out.combat_feedback.push(CombatFeedbackDescriptor {
                    entity_dw_id: entity.dw_id,
                    world_mps: (mps.x, mps.y),
                    horizontal_offset: view.horizontal_offset,
                    amount: view.amount,
                    kind: view.kind,
                    remaining_ticks: view.remaining_ticks,
                    aliases: view.aliases,
                    blood_config: self.registry.blood_pop_config_for_feedback_kind(view.kind),
                });
            }

            let tint = resolve_entity_status_tint_with_table(
                world,
                key,
                entity,
                &self.registry.color_adjustment,
            );
            let offset = reconciler.map_or((0.0, 0.0), |r| r.offset(entity.dw_id));
            let visual_mps = apply_mps_offset((mps.x, mps.y), offset);
            let visual_world = WorldMpsCoord::new(visual_mps.0, visual_mps.1, mps.z);
            let mut socket_hl = None;
            let mut socket_hr = None;
            if is_entity_in_viewport_frustum(camera, visual_world)
                && matches!(
                    world.evaluate_visibility(key),
                    VisibilityOutcome::Decided(EntityVisibility { model: true, .. })
                )
            {
                let shadow_display_type = if entity.kind == NpcKind::Player {
                    select_player_body(entity.figure, entity.sex)
                        .body_type
                        .as_str()
                } else {
                    world
                        .templates
                        .res_type_override(&entity.title)
                        .unwrap_or(entity.npc_res_type.as_str())
                };
                if let Some(shadow_size) = self.registry.entity_shadow_size(shadow_display_type) {
                    if let Some(config) = self.registry.shadow_config_for(shadow_size) {
                        let sort_key = calculate_isometric_sort_key(
                            mps.y as f64 + f64::from(offset.1),
                            mps.z as f64,
                        );
                        out.entity_shadows.push(EntityShadowDescriptor {
                            entity_dw_id: entity.dw_id,
                            world_mps: visual_mps,
                            map_z: mps.z,
                            shadow_size,
                            sort_key,
                            config,
                        });
                    }
                }
                if let Some(instance) = self.visuals.get_mut(&key) {
                    let sort_key = calculate_isometric_sort_key(
                        mps.y as f64 + f64::from(offset.1),
                        mps.z as f64,
                    );
                    let world_transform =
                        entity_world_transform_with_offset(entity, instance.scale_pct, offset);
                    let entity_id = u64::from(entity.dw_id);
                    let needs_hand_sockets =
                        self.hand_socket_targets_scratch.contains(&entity.dw_id)
                            || entity.decoded_mantle().is_some();

                    match &mut instance.model {
                        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
                            let poses = apply_paperdoll_world_transform_with_poses_pooled(
                                paperdoll,
                                world_transform,
                                &mut self.pose_scratch,
                                &mut self.pose_pool,
                            );
                            if needs_hand_sockets {
                                if let (Some(body), Some(body_pose)) =
                                    (&paperdoll.body, poses.body.as_ref())
                                {
                                    (socket_hl, socket_hr) =
                                        read_hand_sockets_from_pose(body, body_pose);
                                }
                            }
                            collect_entity_cosmetic_effects(
                                &self.registry,
                                world,
                                key,
                                entity,
                                world_transform,
                                paperdoll.body.as_ref().zip(poses.body.as_ref()),
                                paperdoll.mount.as_ref().zip(poses.mount.as_ref()),
                                (socket_hl, socket_hr),
                                &mut out.decorate_effects,
                            );
                            out.scene.push_paperdoll_with_poses_pooled(
                                (SceneLayer::WorldEntity, sort_key, entity_id),
                                paperdoll,
                                (poses.mount, poses.body),
                                (BlendMode::Opaque, tint),
                                (&mut self.pose_scratch, &mut self.pose_pool),
                            );
                        }
                        EntityVisualModel::NormalNpc {
                            model,
                            weapons,
                            mount,
                            ..
                        } => {
                            let body_pose = apply_normal_npc_world_transform_with_pose_pooled(
                                model,
                                weapons,
                                mount.as_mut(),
                                world_transform,
                                &mut self.pose_scratch,
                                &mut self.pose_pool,
                            );
                            if needs_hand_sockets {
                                (socket_hl, socket_hr) =
                                    read_hand_sockets_from_pose(model, &body_pose);
                            }
                            collect_entity_cosmetic_effects(
                                &self.registry,
                                world,
                                key,
                                entity,
                                world_transform,
                                Some((model, &body_pose)),
                                None,
                                (socket_hl, socket_hr),
                                &mut out.decorate_effects,
                            );
                            if let Some(mount_model) = mount {
                                out.scene.push_model_pooled(
                                    SceneLayer::WorldEntity,
                                    sort_key,
                                    entity_id,
                                    mount_model,
                                    (BlendMode::Opaque, tint),
                                    (&mut self.pose_scratch, &mut self.pose_pool),
                                );
                            }
                            out.scene.push_model_with_pose(
                                SceneLayer::WorldEntity,
                                sort_key,
                                entity_id,
                                model,
                                body_pose,
                                (BlendMode::Opaque, tint),
                            );
                            for weapon in weapons {
                                out.scene.push_model_pooled(
                                    SceneLayer::WorldEntity,
                                    sort_key,
                                    entity_id,
                                    &weapon.model,
                                    (BlendMode::Opaque, tint),
                                    (&mut self.pose_scratch, &mut self.pose_pool),
                                );
                            }
                        }
                    }
                } else {
                    let default_scale_pct = if entity.kind == NpcKind::Player {
                        DEFAULT_PLAYER_SCALE_PCT
                    } else {
                        DEFAULT_NPC_SCALE_PCT
                    };
                    let world_transform =
                        entity_world_transform_with_offset(entity, default_scale_pct, offset);
                    collect_entity_cosmetic_effects(
                        &self.registry,
                        world,
                        key,
                        entity,
                        world_transform,
                        None,
                        None,
                        (None, None),
                        &mut out.decorate_effects,
                    );
                }
            }

            self.entity_sfx_anchors_scratch.insert(
                entity.dw_id,
                EntitySfxAnchor {
                    socket_hl,
                    socket_hr,
                    stature_height: entity.stature_offset,
                    dir: entity.dir,
                    visual_mps,
                },
            );

            if let Some(cast) = entity.active_cast {
                if matches!(
                    entity.doing,
                    NpcDoing::Attack
                        | NpcDoing::Cast
                        | NpcDoing::SpecialSkill
                        | NpcDoing::Special1
                        | NpcDoing::Special2
                        | NpcDoing::Special3
                ) {
                    if let Some(entry) = world.skills.resource_entry(cast.skill_id) {
                        if entity.doing == NpcDoing::Attack && !entry.blade.trim().is_empty() {
                            out.blade_trails.push(BladeTrailRenderDescriptor {
                                entity_dw_id: entity.dw_id,
                                cast_seq: cast.cast_seq,
                                blade: entry.blade.clone(),
                                blade_ani: entry.blade_ani.clone(),
                                blade_mtl: entry.blade_mtl.clone(),
                                elapsed_ms: entity.cur_frame as f32 * SIMULATION_TICK_MS,
                                weapon_hand_mode: entity.equipment.ids.weapon_hand_mode,
                                socket_hr,
                                socket_hl,
                                screen_blend: true,
                            });
                        }
                        if entry.blur_num > 0 {
                            let interval_ticks = entry.blur_interval.max(1) as u32;
                            out.afterimage_targets.push(AfterimageTargetDescriptor {
                                entity_dw_id: entity.dw_id,
                                blur_num: entry.blur_num as u32,
                                blur_interval_ms: (f32::from(interval_ticks as u16)
                                    * SIMULATION_TICK_MS)
                                    .round()
                                    .max(1.0)
                                    as u32,
                            });
                        }
                    }
                }
            }

            collect_overhead_if_visible(
                &OverheadCollectContext {
                    world,
                    camera,
                    palette,
                    options,
                },
                key,
                entity,
                offset,
                visual_mps,
                &mut out.overlays,
            );
        }

        out.scene.sort();
        if world.local_player.is_some() {
            out.local_statuses.extend(
                world
                    .local_statuses
                    .active_snapshot(world.current_tick)
                    .into_iter()
                    .map(|entry| {
                        let title = match entry.word_7() {
                            Some(word_7) => world
                                .status_titles
                                .get(entry.status_id, word_7)
                                .or_else(|| world.status_titles.get(entry.status_id, word_7 & 0xff))
                                .or_else(|| world.status_titles.get(entry.status_id, 0))
                                .map(str::to_owned),
                            None => world
                                .status_titles
                                .get(entry.status_id, 0)
                                .map(str::to_owned),
                        };
                        LocalStatusDescriptor {
                            status_id: entry.status_id,
                            remaining_seconds: entry.remaining_seconds,
                            payload: entry.payload,
                            title,
                        }
                    }),
            );
        }
        self.collect_missiles(
            world,
            &mut out.missiles,
            &mut out.missile_blurs,
            &mut out.missile_audio_events,
        );
        self.collect_skill_audio_events(world, &mut out.skill_audio_events);
        self.collect_game_audio_events(world, &mut out.game_audio_events);
        self.collect_ground_objects(world, &mut out.ground_objects);
        self.collect_skill_effects(
            world,
            &self.entity_sfx_anchors_scratch,
            &mut out.skill_effects,
        );
    }

    fn collect_game_audio_events(&mut self, world: &WorldState, out: &mut Vec<GameAudioEvent>) {
        self.seen_ground_drop_obj_ids
            .retain(|obj_id| world.ground_objects.get(*obj_id).is_some());
        let mut new_drops: Vec<(u32, u32)> = world
            .ground_objects
            .iter()
            .filter(|obj| {
                obj.should_play_drop_sound() && !self.seen_ground_drop_obj_ids.contains(&obj.obj_id)
            })
            .map(|obj| (obj.obj_id, u32::from(obj.color_or_flag).min(8)))
            .collect();
        new_drops.sort_unstable_by_key(|(obj_id, _)| *obj_id);
        for (obj_id, sound_index) in new_drops {
            self.seen_ground_drop_obj_ids.insert(obj_id);
            out.push(GameAudioEvent::GroundDrop {
                obj_id,
                sound_index,
            });
        }

        let Some(local_key) = world.local_player else {
            self.prev_local_level = None;
            self.prev_local_skills = None;
            return;
        };
        let Some(local) = world.get(local_key) else {
            self.prev_local_level = None;
            self.prev_local_skills = None;
            return;
        };

        if let Some((prev_id, prev_lvl)) = self.prev_local_level {
            if prev_id == local.dw_id && local.level > prev_lvl {
                out.push(GameAudioEvent::LevelUp {
                    new_level: local.level,
                });
            }
        }
        self.prev_local_level = Some((local.dw_id, local.level));

        match &mut self.prev_local_skills {
            Some((prev_id, seen_skills)) if *prev_id == local.dw_id => {
                for (skill_id, _) in world.local_skills.learned_levels() {
                    if seen_skills.insert(skill_id) {
                        out.push(GameAudioEvent::LearnSkill { skill_id });
                    }
                }
            }
            _ => {
                let initial = world
                    .local_skills
                    .learned_levels()
                    .map(|(skill_id, _)| skill_id)
                    .collect();
                self.prev_local_skills = Some((local.dw_id, initial));
            }
        }
    }

    fn collect_ground_objects(
        &self,
        world: &WorldState,
        out: &mut Vec<GroundObjectRenderDescriptor>,
    ) {
        for obj in world.ground_objects.iter() {
            let entry = world.ground_objects.entry_for(obj.data_id);
            out.push(GroundObjectRenderDescriptor {
                obj_id: obj.obj_id,
                data_id: obj.data_id,
                kind: obj.kind,
                mps_x: obj.mps_x,
                mps_y: obj.mps_y,
                dir: obj.normalized_dir(),
                state: obj.state,
                lifetime_remaining: obj.lifetime_remaining,
                param0: obj.param0,
                param1: obj.param1,
                label: obj.formatted_label(),
                name_color_argb: obj.name_color_argb(),
                visual_metrics: world.ground_objects.visual_metrics_for(obj),
                mesh: entry.map_or_else(String::new, |e| e.mesh.clone()),
                mtl: entry.map_or_else(String::new, |e| e.mtl.clone()),
                image_or_sfx: entry.map_or_else(String::new, |e| e.image_or_sfx.clone()),
                sound: entry.map_or_else(String::new, |e| e.sound.clone()),
            });
        }
        out.sort_unstable_by_key(|d| d.obj_id);
    }

    fn collect_entity_action_audio(
        &mut self,
        world: &WorldState,
        key: EntityKey,
        entity: &WorldEntity,
        world_mps: (i32, i32),
        out: &mut Vec<NpcActionAudioEvent>,
    ) {
        let doing = entity.doing;
        let action = doing.to_logical_action();
        let current = (doing, action);
        let prev = self.prev_entity_actions.insert(key, current);
        if prev == Some(current) {
            if let Some(active) = self.active_local_footstep_loop.as_mut() {
                if active.key == key {
                    active.world_mps = world_mps;
                }
            }
            return;
        }
        // Internal Attack -> Cast release continues the same skill cast whose Attack1 already fired.
        if matches!(prev, Some((NpcDoing::Attack, _)))
            && doing == NpcDoing::Cast
            && entity.active_cast.is_some_and(|c| c.released)
        {
            return;
        }

        let sound_table_row = if entity.kind == NpcKind::Player {
            Some(player_body_row(entity))
        } else {
            let display_type = world
                .templates
                .res_type_override(&entity.title)
                .unwrap_or(entity.npc_res_type.as_str());
            self.registry
                .normal_npc_row(display_type)
                .map(|row| 4 + row)
        };
        let Some(sound_table_row) = sound_table_row else {
            return;
        };

        let is_local = world.local_player == Some(key);
        let was_locomoting = prev
            .is_some_and(|(prev_doing, _)| matches!(prev_doing, NpcDoing::Walk | NpcDoing::Run));
        let action_index = logical_action_index(action);

        // See docs/evidence/combat-skill-and-npc-action-sfx.md (§3, `0x004a2351..0x004a2443`).
        match doing {
            NpcDoing::Walk | NpcDoing::Run => {
                if is_local {
                    self.active_local_footstep_loop = Some(ActiveLocalFootstepLoop {
                        key,
                        entity_dw_id: entity.dw_id,
                        sound_table_row,
                        world_mps,
                    });
                    out.push(NpcActionAudioEvent {
                        entity_dw_id: entity.dw_id,
                        sound_table_row,
                        action_index,
                        world_mps,
                        looping: true,
                        stop_loop: false,
                    });
                }
            }
            NpcDoing::None
            | NpcDoing::Stand
            | NpcDoing::Stall
            | NpcDoing::Pet
            | NpcDoing::Corpse => {
                if is_local {
                    let had_loop = self.active_local_footstep_loop.take().is_some();
                    if was_locomoting || had_loop {
                        out.push(NpcActionAudioEvent {
                            entity_dw_id: entity.dw_id,
                            sound_table_row,
                            action_index: logical_action_index(LogicalAction::NormalStand),
                            world_mps,
                            looping: false,
                            stop_loop: true,
                        });
                    }
                }
            }
            _ => {
                let is_skill_cast_start = entity.active_cast.is_some()
                    && matches!(
                        doing,
                        NpcDoing::Attack
                            | NpcDoing::Cast
                            | NpcDoing::SpecialSkill
                            | NpcDoing::Special1
                            | NpcDoing::Special2
                            | NpcDoing::Special3
                    );
                if is_local {
                    let had_loop = self.active_local_footstep_loop.take().is_some();
                    if was_locomoting || had_loop || is_skill_cast_start {
                        out.push(NpcActionAudioEvent {
                            entity_dw_id: entity.dw_id,
                            sound_table_row,
                            action_index: logical_action_index(LogicalAction::NormalStand),
                            world_mps,
                            looping: false,
                            stop_loop: true,
                        });
                    }
                }
                out.push(NpcActionAudioEvent {
                    entity_dw_id: entity.dw_id,
                    sound_table_row,
                    action_index,
                    world_mps,
                    looping: false,
                    stop_loop: false,
                });
            }
        }
    }

    fn collect_skill_audio_events(&mut self, world: &WorldState, out: &mut Vec<SkillAudioEvent>) {
        let (max_seq, commands) = world.ready_skill_audio_since(self.consumed_skill_audio_seq);
        self.consumed_skill_audio_seq = max_seq;
        out.extend(commands.into_iter().map(|cmd| match cmd {
            SkillAudioCommand::Start {
                owner_dw_id,
                skill_id,
                raw_cell,
                world_mps,
                looping,
                crit,
                seed,
                ..
            } => SkillAudioEvent {
                owner_dw_id,
                skill_id,
                raw_cell,
                world_mps,
                crit,
                variant_seed: seed,
                looping,
                stop: false,
            },
            SkillAudioCommand::StopPersist {
                owner_dw_id,
                skill_id,
            } => SkillAudioEvent {
                owner_dw_id,
                skill_id,
                raw_cell: Vec::new(),
                world_mps: (0, 0),
                crit: false,
                variant_seed: 0,
                looping: true,
                stop: true,
            },
        }));
    }

    /// Projects active missile phases into the existing frame queue. Legacy anchor: 0x005ea420.
    fn collect_missiles(
        &mut self,
        world: &WorldState,
        missiles: &mut Vec<MissileRenderDescriptor>,
        missile_blurs: &mut Vec<MissileBlurDescriptor>,
        missile_audio_events: &mut Vec<MissileAudioEvent>,
    ) {
        self.presented_missile_phases
            .retain(|key, _| world.missiles.get(*key).is_some());

        for (key, m) in world.missiles.iter() {
            if m.phase == MissilePhase::Wait {
                continue;
            }

            let res = world.missile_table.get_res(m.def_id);
            match m.phase {
                MissilePhase::Wait => unreachable!(),
                MissilePhase::Fly => {
                    let sfx_raw = res.map(|r| r.fly_sfx_raw.clone()).unwrap_or_default();
                    let world_mps = map_to_mps(&m.spatial);
                    let mps_xy = (world_mps.x, world_mps.y);
                    let dir = if m.move_kind != 0 { m.dir } else { 0 };
                    let elapsed_ms = world.current_tick.saturating_sub(m.phase_start_tick) as f32
                        * SIMULATION_TICK_MS;
                    missiles.push(MissileRenderDescriptor {
                        def_id: m.def_id,
                        phase: m.phase,
                        world_mps: mps_xy,
                        height: m.height,
                        dir,
                        sfx_raw,
                        elapsed_ms,
                        crit: false,
                    });
                    if let Some(res_def) = res {
                        if res_def.blur_num > 0 && !res_def.fly_sfx_raw.is_empty() {
                            let interval_ticks = res_def.blur_interval.max(1) as u32;
                            missile_blurs.push(MissileBlurDescriptor {
                                missile_key: key,
                                def_id: m.def_id,
                                world_mps: mps_xy,
                                height: m.height,
                                dir,
                                blur_num: res_def.blur_num as u32,
                                blur_interval_ms: (interval_ticks as f32 * SIMULATION_TICK_MS)
                                    .round()
                                    .max(1.0)
                                    as u32,
                                sfx_raw: res_def.fly_sfx_raw.clone(),
                                elapsed_ms,
                            });
                        }
                    }
                    if self.presented_missile_phases.get(&key) != Some(&MissilePhase::Fly) {
                        self.presented_missile_phases.insert(key, MissilePhase::Fly);
                        missile_audio_events.push(MissileAudioEvent {
                            def_id: m.def_id,
                            phase: MissilePhase::Fly,
                            sound_index: 0,
                            sound_raw: res.map(|r| r.fly_sound_raw.clone()).unwrap_or_default(),
                            world_mps: mps_xy,
                        });
                    }
                }
                MissilePhase::Collision | MissilePhase::Vanish => {
                    // Terminal phase audio is captured once in `WorldState::consume_missile_phase_sfx_events`
                    // so single-tick missiles never drop their Collision/Vanish sound.
                    self.presented_missile_phases.insert(key, m.phase);
                }
            }
        }

        let (max_seq, terminal_events) =
            world.pending_missile_audio_since(self.consumed_missile_audio_seq);
        self.consumed_missile_audio_seq = max_seq;
        missile_audio_events.extend(terminal_events);
    }

    fn collect_skill_effects(
        &self,
        world: &WorldState,
        entity_anchors: &HashMap<u32, EntitySfxAnchor>,
        out: &mut Vec<SkillEffectRenderDescriptor>,
    ) {
        out.reserve(world.skill_effects().len());
        for fx in world.skill_effects() {
            let active_start = fx.start_tick.saturating_add(u64::from(fx.wait_ticks));
            if world.current_tick < active_start {
                continue;
            }
            let anchored_entity = fx
                .anchor_dw_id
                .and_then(|dw_id| world.get_by_dw_id(dw_id))
                .and_then(|key| world.get(key));
            if fx.persist_owner.is_some()
                && anchored_entity.is_none_or(|entity| entity.region_slot.is_none())
            {
                continue;
            }
            let anchor = fx
                .anchor_dw_id
                .and_then(|dw_id| entity_anchors.get(&dw_id).copied())
                .unwrap_or_else(|| {
                    anchored_entity.map_or(
                        EntitySfxAnchor {
                            socket_hl: None,
                            socket_hr: None,
                            stature_height: 0,
                            dir: 0,
                            visual_mps: fx.fallback_mps,
                        },
                        |entity| {
                            let mps = entity.mps_pos();
                            EntitySfxAnchor {
                                socket_hl: None,
                                socket_hr: None,
                                stature_height: entity.stature_offset,
                                dir: entity.dir,
                                visual_mps: (mps.x, mps.y),
                            }
                        },
                    )
                });

            let elapsed_ticks = world.current_tick.saturating_sub(active_start);
            let elapsed_ms = elapsed_ticks as f32 * SIMULATION_TICK_MS;
            let base_mps = anchor.visual_mps;
            let dir = if fx.rotate_by_dir {
                fx.dir_override.unwrap_or(anchor.dir)
            } else {
                0
            };

            // See docs/evidence/skill-animation-and-3e-sfx-rendering.md (Addendum U-SFX-1).
            if fx.pos_slot == 6 {
                let height = fx.height_override.unwrap_or(0);
                for socket in [anchor.socket_hl, anchor.socket_hr] {
                    out.push(SkillEffectRenderDescriptor {
                        raw_sfx_path: fx.raw_sfx_path.clone(),
                        world_mps: base_mps,
                        height,
                        elapsed_ms,
                        looping: fx.looping,
                        crit: fx.crit,
                        socket_world_transform: socket,
                        dir,
                        rotate_by_dir: fx.rotate_by_dir,
                        render_below_entity: false,
                    });
                }
                continue;
            }

            let (world_mps, resolved_height, socket_world_transform, render_below_entity) =
                match fx.pos_slot {
                    0 => (base_mps, 0, None, fx.height_override.is_none()),
                    1 => (base_mps, 0, None, false),
                    2 => (
                        base_mps,
                        anchor.stature_height.saturating_add(5),
                        None,
                        false,
                    ),
                    3 => {
                        let fallback_h = if anchor.socket_hl.is_some() {
                            0
                        } else {
                            anchor.stature_height / 2
                        };
                        (base_mps, fallback_h, anchor.socket_hl, false)
                    }
                    4 => {
                        let fallback_h = if anchor.socket_hr.is_some() {
                            0
                        } else {
                            anchor.stature_height / 2
                        };
                        (base_mps, fallback_h, anchor.socket_hr, false)
                    }
                    5 => {
                        let angle = (elapsed_ms * 0.001) * SFX_ORBIT_RAD_PER_SEC;
                        let orbit_x = base_mps.0.saturating_add(
                            (angle.cos() * DEFAULT_SFX_ORBIT_RADIUS_MPS).round() as i32,
                        );
                        let orbit_y = base_mps.1.saturating_add(
                            (angle.sin() * DEFAULT_SFX_ORBIT_RADIUS_MPS).round() as i32,
                        );
                        ((orbit_x, orbit_y), anchor.stature_height / 2, None, false)
                    }
                    _ => (base_mps, 0, None, false),
                };

            out.push(SkillEffectRenderDescriptor {
                raw_sfx_path: fx.raw_sfx_path.clone(),
                world_mps,
                height: fx.height_override.unwrap_or(resolved_height),
                elapsed_ms,
                looping: fx.looping,
                crit: fx.crit,
                socket_world_transform,
                dir,
                rotate_by_dir: fx.rotate_by_dir,
                render_below_entity,
            });
        }
    }

    /// Resolves and writes `WorldEntity::stature_offset` from `人物类型.txt`, mounted `+35`,
    /// and `特殊坐骑动作路径表.txt` (`0x005f3a90..0x005f3b63`).
    /// See `docs/evidence/overhead-nameplate-stature-height.md` (§2.2–2.3).
    pub fn sync_entity_stature(&self, world: &mut WorldState, key: EntityKey) -> Option<i32> {
        let id = stature_identity(world.get(key)?, &world.templates);
        let height = self.registry.resolve_stature_height(
            &id.display_type,
            id.mounted,
            i32::from(id.horse_id),
        );
        if let Some(entity) = world.get_mut(key) {
            entity.stature_offset = height;
        }
        Some(height)
    }

    /// Populates `WorldEntity::action_durations` from cached `.ani` clip metadata without loading
    /// meshes, materials, or textures, caching the resulting inventory by [`DurationIdentity`].
    pub fn prepare_entity_durations(
        &mut self,
        world: &mut WorldState,
        key: EntityKey,
    ) -> Option<DurationPreparation> {
        let identity = {
            let entity = world.get(key)?;
            duration_identity(entity, &world.templates)
        };

        if let Some(cached) = self.duration_cache.get(&identity) {
            return world.prepare_action_durations(key, cached);
        }

        let mut seen_actions = HashSet::new();
        let mut distinct_actions = Vec::new();
        for entry in full_action_inventory() {
            if seen_actions.insert(entry.action) {
                distinct_actions.push(entry.action);
            }
        }

        let mut clips = Vec::new();
        match &identity {
            DurationIdentity::Player {
                body_type,
                mounted,
                weapon,
            } => {
                let ids = PlayerEquipmentIds {
                    weapon: *weapon,
                    horse: i16::from(*mounted),
                    show_coat: true,
                    ..PlayerEquipmentIds::default()
                };
                for action in distinct_actions {
                    let Ok(resolved) = self.registry.resolve_player_paperdoll_with_clip_override(
                        &self.vfs, *body_type, &ids, action, None,
                    ) else {
                        continue;
                    };
                    let Ok(anim_set) = self
                        .npc_cache
                        .load_animation_raw(&self.vfs, &resolved.body_ani_path)
                    else {
                        continue;
                    };
                    let clip_name = clip_name_from_ani_path(&resolved.body_ani_path);
                    if let Some(clip) = anim_set.find_clip(clip_name) {
                        if let Some(meta) =
                            clip_metadata_from_clip(action, clip, resolved.speed_percent)
                        {
                            clips.push(meta);
                        }
                    }
                }
            }
            DurationIdentity::NormalNpc { display_type } => {
                for action in distinct_actions {
                    let Ok(resolved) = self.registry.resolve_normal_npc(display_type, action)
                    else {
                        continue;
                    };
                    let Ok(anim_set) = self
                        .npc_cache
                        .load_animation_raw(&self.vfs, &resolved.ani_path)
                    else {
                        continue;
                    };
                    if let Some(clip) = anim_set.find_clip(&resolved.clip_name) {
                        if let Some(meta) =
                            clip_metadata_from_clip(action, clip, resolved.speed_percent)
                        {
                            clips.push(meta);
                        }
                    }
                }
            }
        }

        let prep = world.prepare_action_durations(key, &clips);
        self.duration_cache.insert(identity, clips);
        prep
    }
}

fn player_body_row(entity: &WorldEntity) -> usize {
    match select_player_body(entity.figure, entity.sex).body_type {
        CharacterBodyType::StandardMale => 0,
        CharacterBodyType::MuscularMale => 1,
        CharacterBodyType::SexyFemale => 2,
        CharacterBodyType::PetiteFemale => 3,
    }
}

fn logical_action_index(action: LogicalAction) -> usize {
    match action {
        LogicalAction::FightStand => 0,
        LogicalAction::GuardStand => 1,
        LogicalAction::NormalStand => 2,
        LogicalAction::Walk => 3,
        LogicalAction::Run => 4,
        LogicalAction::Hurt => 5,
        LogicalAction::Block => 6,
        LogicalAction::Dodge => 7,
        LogicalAction::Knockback => 8,
        LogicalAction::Knockdown => 9,
        LogicalAction::Death => 10,
        LogicalAction::GetUp => 11,
        LogicalAction::Attack1 => 12,
        LogicalAction::Attack2 => 13,
        LogicalAction::CritAttack => 14,
    }
}

/// Resolves a per-entity status tint multiplier from active immobilize/sleep state using a color table.
#[must_use]
pub fn resolve_entity_status_tint_with_table(
    world: &WorldState,
    key: EntityKey,
    entity: &WorldEntity,
    table: &ColorAdjustmentTable,
) -> [f32; 4] {
    let rooted = entity.immobilize_root;
    let sleeping = world.local_player == Some(key) && world.local_effect_state().sleep_active();
    let kind = match (rooted, sleeping) {
        (true, true) => StatusTintKind::OverLap,
        (true, false) => StatusTintKind::Fetter,
        (false, true) => StatusTintKind::Palsy,
        (false, false) => StatusTintKind::None,
    };
    table.tint_rgba(kind)
}

/// Resolves a per-entity status tint multiplier from active immobilize/sleep/status state.
#[must_use]
pub fn resolve_entity_status_tint(
    world: &WorldState,
    key: EntityKey,
    entity: &WorldEntity,
) -> [f32; 4] {
    resolve_entity_status_tint_with_table(world, key, entity, &ColorAdjustmentTable::default())
}

fn resolve_entity_skill_visual(
    entity: &WorldEntity,
    registry: &NpcResRegistry,
    skills: &SkillTable,
) -> (u16, u8, u32, Option<String>, Option<u32>) {
    if entity.kind != NpcKind::Player
        || !matches!(
            entity.doing,
            NpcDoing::Attack
                | NpcDoing::Cast
                | NpcDoing::SpecialSkill
                | NpcDoing::Special1
                | NpcDoing::Special2
                | NpcDoing::Special3
                | NpcDoing::RunAttack
                | NpcDoing::RunAttackMagic
                | NpcDoing::Pet
                | NpcDoing::Revive
                | NpcDoing::MovePos
                | NpcDoing::KnockBack
                | NpcDoing::Drag
        )
    {
        return (0, 0, 0, None, None);
    }
    let Some(cast) = entity.active_cast else {
        return (0, 0, 0, None, None);
    };
    let Some(entry) = skills.resource_entry(cast.skill_id) else {
        return (
            cast.skill_id,
            u8::from(matches!(entity.doing, NpcDoing::Cast | NpcDoing::Special3)),
            cast.cast_seq,
            None,
            None,
        );
    };
    let style = skills.get(cast.skill_id).map_or(1, |def| {
        if def.skill_type == -1 {
            0
        } else {
            def.skill_type % 100
        }
    });
    let weapon_res = registry.resolve_weapon_by_row(
        entity.equipment.ids.weapon,
        entity.equipment.ids.weapon_hand_mode,
    );
    let weapon_variant = usize::from(
        weapon_res
            .weapon_name
            .as_deref()
            .is_some_and(|name| name.contains('棍')),
    );
    let mounted = entity.equipment.is_riding;
    let is_self_target = matches!(
        cast.target,
        jx2_protocol::WireAttackTarget::EntityId(dw_id) if dw_id == entity.dw_id
    );
    let variant_seed = cast.cast_seq as usize;

    let burst_clip = resolve_skill_ani_name(
        entry,
        mounted,
        false,
        weapon_variant,
        false,
        is_self_target,
        style,
        0,
        variant_seed,
    );
    let (cast_stage, skill_clip) = match entity.doing {
        NpcDoing::Cast => {
            let end_clip = resolve_skill_ani_name(
                entry,
                mounted,
                true,
                weapon_variant,
                false,
                is_self_target,
                style,
                0,
                variant_seed,
            );
            if end_clip.is_some() {
                (1, end_clip)
            } else {
                let combo_next = resolve_skill_ani_name(
                    entry,
                    mounted,
                    false,
                    weapon_variant,
                    false,
                    is_self_target,
                    style,
                    1,
                    variant_seed,
                );
                if combo_next.is_some() && combo_next != burst_clip {
                    (1, combo_next)
                } else {
                    (0, burst_clip)
                }
            }
        }
        // See docs/evidence/khinh-cong-leap-trajectory.md (§4): Special1 plays stage 0 (`AniBurst*`),
        // Special2 holds stage 0 without resetting, and Special3 transitions to stage 1 (`AniEnd*`).
        NpcDoing::Special3 => {
            let end_clip = resolve_skill_ani_name(
                entry,
                mounted,
                true,
                weapon_variant,
                false,
                is_self_target,
                style,
                0,
                variant_seed,
            );
            (1, end_clip.or(burst_clip))
        }
        _ => (0, burst_clip),
    };
    let speed_override = (entry.ani_play_speed > 0).then_some(entry.ani_play_speed as u32);
    (
        cast.skill_id,
        cast_stage,
        cast.cast_seq,
        skill_clip,
        speed_override,
    )
}

#[inline]
fn apply_mps_offset(mps: (i32, i32), offset: (f32, f32)) -> (i32, i32) {
    let dx = if offset.0.is_finite() {
        offset.0.round() as i32
    } else {
        0
    };
    let dy = if offset.1.is_finite() {
        offset.1.round() as i32
    } else {
        0
    };
    (mps.0.saturating_add(dx), mps.1.saturating_add(dy))
}

/// Formats a `DecorateEffectInfo.ini` key for `extra_slots[0..6]` (`0`=`Cap_%d`, `1`=`Cloth_%d`, `2`=`Foot_%d`; `0`/out-of-range -> `None`).
/// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §4.1.
#[must_use]
pub fn decorate_effect_slot_key(kind: usize, value: u16) -> Option<String> {
    if value == 0 {
        return None;
    }
    match kind {
        0 => Some(format!("Cap_{value}")),
        1 => Some(format!("Cloth_{value}")),
        2 => Some(format!("Foot_{value}")),
        _ => None,
    }
}

/// Formats a `DecorateEffectInfo.ini` key for `mount_aura` (`Horse_%d` / `Horse_%d_%d`; `aura_id == 0` or `sub_index >= 10` -> `None`).
/// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §4.1.
#[must_use]
pub fn mount_aura_decorate_key(aura_id: u16, sub_index: usize) -> Option<String> {
    if aura_id == 0 || sub_index >= 10 {
        return None;
    }
    if sub_index == 0 {
        Some(format!("Horse_{aura_id}"))
    } else {
        Some(format!("Horse_{aura_id}_{sub_index}"))
    }
}

type SocketMatrix = [[f32; 4]; 4];

#[inline]
fn is_entity_in_viewport_frustum(camera: &IsometricCamera, world_mps: WorldMpsCoord) -> bool {
    let vp_w = camera.viewport_width as f32;
    let vp_h = camera.viewport_height as f32;
    let margin = ENTITY_FRUSTUM_MARGIN_PX * camera.zoom_scale().max(0.0);
    let screen = camera.world_to_screen(world_mps);
    screen.x >= -margin
        && screen.x <= vp_w + margin
        && screen.y >= -margin
        && screen.y <= vp_h + margin
}

/// Conservative screen-bounds pre-check for overhead overlays projecting both foot (selection ring)
/// and head (HP bar, nameplate stack, chat bubble, stall banner, quest marker) anchors.
fn is_overhead_potentially_visible(
    world: &WorldState,
    entity: &WorldEntity,
    camera: &IsometricCamera,
    visual_mps: (i32, i32),
) -> bool {
    let scale = camera.zoom_scale();
    if !scale.is_finite() || scale <= 0.0 {
        return true;
    }
    let foot = camera.world_to_screen(WorldMpsCoord::new(visual_mps.0, visual_mps.1, entity.map_z));
    let head = camera.world_to_screen(WorldMpsCoord::new(
        visual_mps.0,
        visual_mps.1,
        entity
            .map_z
            .saturating_add(entity.stature_offset)
            .saturating_add(doing_overhead_extra_z(entity)),
    ));
    if !foot.x.is_finite() || !foot.y.is_finite() || !head.x.is_finite() || !head.y.is_finite() {
        return true;
    }

    let active_chat_bubble = entity
        .chat_bubble
        .as_ref()
        .filter(|b| world.current_tick.saturating_sub(b.spawn_tick) < u64::from(b.duration_ticks));

    // Content-aware horizontal half-width covering longest nameplate line, stall banner, HP bar, ring, and chat bubble.
    let mut max_chars = entity.name.chars().count().saturating_add(7);
    max_chars = max_chars.max(
        entity
            .tong_name
            .chars()
            .count()
            .saturating_add(entity.tong_title.chars().count())
            .saturating_add(1),
    );
    max_chars = max_chars.max(entity.stall_name.chars().count());
    max_chars = max_chars.max(entity.secondary_name.chars().count());
    if entity.kind == NpcKind::Kind13 && entity.master.dw_id != 0 {
        let master_chars = entity
            .master
            .key
            .and_then(|mk| world.get(mk))
            .filter(|m| m.dw_id == entity.master.dw_id)
            .map_or(32, |m| m.name.chars().count().saturating_add(2));
        max_chars = max_chars.max(master_chars);
    }

    let text_half_w = (max_chars.max(4) as f32) * (f32::from(OVERHEAD_FONT_SIZE_PX) * 0.5) + 16.0;
    let mut half_w_px = text_half_w.max(48.0);
    let mut z_above: i32 = 120;
    let mut top_element_px: f32 = 28.0;

    if active_chat_bubble.is_some() {
        half_w_px = half_w_px.max(192.0);
        z_above = z_above.saturating_add(96);
        top_element_px = top_element_px.max(72.0);
    }
    if entity.stall_state > 0 {
        z_above = z_above.saturating_add(36);
    }
    if entity.quest_marker.is_some() {
        z_above = z_above.saturating_add(20);
    }

    // Matches `IsometricCamera::world_to_screen` Z elevation factor (`887 / 1024 * scale`).
    let top_margin_px =
        (z_above as f32) * jx2_render::Z_ELEVATION_SCREEN_FACTOR * scale + top_element_px + 24.0;
    let bottom_margin_px = 24.0;

    let vp_w = camera.viewport_width.max(1) as f32;
    let vp_h = camera.viewport_height.max(1) as f32;
    let min_x = foot.x.min(head.x) - half_w_px;
    let max_x = foot.x.max(head.x) + half_w_px;
    let min_y = foot.y.min(head.y) - top_margin_px;
    let max_y = foot.y.max(head.y) + bottom_margin_px;

    max_x >= 0.0 && min_x <= vp_w && max_y >= 0.0 && min_y <= vp_h
}

struct OverheadCollectContext<'a> {
    world: &'a WorldState,
    camera: &'a IsometricCamera,
    palette: &'a NameColorPalette,
    options: &'a OverheadDisplayOptions,
}

fn collect_overhead_if_visible(
    ctx: &OverheadCollectContext<'_>,
    key: EntityKey,
    entity: &WorldEntity,
    offset: (f32, f32),
    visual_mps: (i32, i32),
    out: &mut Vec<OverheadOverlayDescriptor>,
) {
    if !is_overhead_potentially_visible(ctx.world, entity, ctx.camera, visual_mps) {
        return;
    }
    if let Some(overlay) =
        build_overhead_with_offset(ctx.world, key, ctx.camera, ctx.palette, ctx.options, offset)
    {
        out.push(overlay);
    }
}

fn resolve_socket_or_world(
    model_and_pose: Option<(&Model3D, &SkeletalPose)>,
    slot_name: &str,
    fallback_world: [[f32; 4]; 4],
) -> [[f32; 4]; 4] {
    let slot = slot_name.trim();
    if slot.is_empty() {
        return fallback_world;
    }
    model_and_pose
        .and_then(|(m, pose)| m.socket_world_matrix_from_pose(pose, slot))
        .unwrap_or(fallback_world)
}

fn push_decorate_effect_from_registry(
    registry: &NpcResRegistry,
    key: &str,
    entity_dw_id: u32,
    socket_world: [[f32; 4]; 4],
    out: &mut Vec<DecorateEffectRenderDescriptor>,
) -> bool {
    let Some(entry) = registry.decorate_effect(key) else {
        return false;
    };
    let effect_path = entry.effect_name.trim();
    if effect_path.is_empty() {
        return false;
    }
    let local = decorate_trans_matrix(entry.trans_scale, entry.trans_rot, entry.trans_translate);
    out.push(DecorateEffectRenderDescriptor {
        entity_dw_id,
        effect_path: effect_path.to_owned(),
        socket_world_transform: mat4_mul(&local, &socket_world),
    });
    true
}

#[allow(clippy::too_many_arguments)]
fn collect_entity_cosmetic_effects(
    registry: &NpcResRegistry,
    world: &WorldState,
    key: EntityKey,
    entity: &WorldEntity,
    world_transform: [[f32; 4]; 4],
    body_pose: Option<(&Model3D, &SkeletalPose)>,
    mount_pose: Option<(&Model3D, &SkeletalPose)>,
    hand_sockets: (Option<SocketMatrix>, Option<SocketMatrix>),
    out: &mut Vec<DecorateEffectRenderDescriptor>,
) {
    for (idx, &val) in entity.equipment.extra_slots.iter().enumerate() {
        let Some(section_key) = decorate_effect_slot_key(idx / 2, val) else {
            continue;
        };
        if let Some(entry) = registry.decorate_effect(&section_key) {
            let socket_world =
                resolve_socket_or_world(body_pose, &entry.slot_name, world_transform);
            push_decorate_effect_from_registry(
                registry,
                &section_key,
                entity.dw_id,
                socket_world,
                out,
            );
        }
    }
    if entity.equipment.is_riding {
        if let Some((_byte_c3, true, aura_id)) = world.mount_aura(key) {
            for sub_idx in 0..10usize {
                let Some(section_key) = mount_aura_decorate_key(aura_id, sub_idx) else {
                    continue;
                };
                if let Some(entry) = registry.decorate_effect(&section_key) {
                    let socket_world = resolve_socket_or_world(
                        mount_pose.or(body_pose),
                        &entry.slot_name,
                        world_transform,
                    );
                    push_decorate_effect_from_registry(
                        registry,
                        &section_key,
                        entity.dw_id,
                        socket_world,
                        out,
                    );
                }
            }
        }
    }
    if let Some((_res_id, detail_type)) = entity.decoded_mantle() {
        if let Some(ani) =
            registry.weapon_effect_active_ani(i32::from(detail_type), entity.equipment.is_riding)
        {
            let weapon_socket = hand_sockets.1.or(hand_sockets.0).unwrap_or(world_transform);
            if !push_decorate_effect_from_registry(registry, ani, entity.dw_id, weapon_socket, out)
                && ani.to_ascii_lowercase().ends_with(".3e")
            {
                out.push(DecorateEffectRenderDescriptor {
                    entity_dw_id: entity.dw_id,
                    effect_path: ani.to_owned(),
                    socket_world_transform: weapon_socket,
                });
            }
        }
    }
}

#[inline]
fn read_hand_sockets_from_pose(
    model: &Model3D,
    pose: &SkeletalPose,
) -> (Option<SocketMatrix>, Option<SocketMatrix>) {
    let socket_hl = model
        .socket_world_matrix_from_pose(pose, "S_HL")
        .or_else(|| model.socket_world_matrix_from_pose(pose, "s_hand_l"));
    let socket_hr = model
        .socket_world_matrix_from_pose(pose, "S_HR")
        .or_else(|| model.socket_world_matrix_from_pose(pose, "s_hand_r"));
    (socket_hl, socket_hr)
}

#[inline]
fn sanitize_scale_pct(scale: f32, default_pct: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        default_pct
    }
}

fn apply_npc_part_action_state(
    model: &mut Model3D,
    clip_name: Option<&str>,
    looping: bool,
    snap_to_end: bool,
) {
    model.set_looping(looping);
    if let Some(clip) = clip_name {
        if !looping {
            model.set_clip(clip);
        } else {
            set_model_clip_if_changed(model, clip);
        }
    }
    if snap_to_end {
        model.snap_to_end();
    }
}

fn snap_visual_to_end(model: &mut EntityVisualModel) {
    match model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            paperdoll.snap_to_end();
        }
        EntityVisualModel::NormalNpc {
            model,
            weapons,
            mount,
            ..
        } => {
            model.snap_to_end();
            for weapon in weapons {
                if weapon.model.anim_set.is_some() {
                    weapon.model.snap_to_end();
                }
            }
            if let Some(mount_model) = mount {
                mount_model.snap_to_end();
            }
        }
    }
}

/// Applies `KNpc::Paint` `0x4ae9a0(1)`/`0x4ae9a0(0)` looping parity only for `NpcDoing` states
/// whose fallback `LogicalAction` has the opposite default (`Special4`, `Revive`, `MovePos`,
/// `KnockBack`, `Drag` => looping; `Pet` => non-looping), preserving `PlayerPaperdoll` fallback
/// looping (`body_used_fallback` / missing-`.ani` preservation on `Hurt`/`Block`).
/// See docs/evidence/world-entity-sync-fsm-and-tables-parity.md (Addendum 2026-12-18).
fn apply_doing_loop_override(instance: &mut EntityVisualInstance, doing: NpcDoing) {
    let paint_looping = doing.is_looping_paint();
    let default_looping = doing.to_logical_action().is_looping();
    let needs_override = paint_looping != default_looping;
    if !needs_override && !instance.doing_loop_override {
        return;
    }
    let target_looping = if needs_override {
        paint_looping
    } else {
        default_looping
    };
    match &mut instance.model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            paperdoll.set_looping(target_looping);
        }
        EntityVisualModel::NormalNpc {
            model,
            weapons,
            mount,
            ..
        } => {
            model.set_looping(target_looping);
            for weapon in weapons {
                if weapon.model.anim_set.is_some() {
                    weapon.model.set_looping(target_looping);
                }
            }
            if let Some(mount_model) = mount {
                mount_model.set_looping(target_looping);
            }
        }
    }
    instance.doing_loop_override = needs_override;
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_render::RegionCoord;
    use jx2_vfs::{FindFileMode, PakArchive};
    use std::path::Path;

    const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

    #[test]
    fn prepare_entity_durations_loads_only_ani_and_caches_by_duration_identity() {
        let client_path = Path::new(REAL_CLIENT_DIR);
        assert!(
            client_path.exists(),
            "real client folder missing: {REAL_CLIENT_DIR}"
        );
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
        for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
            let archive = PakArchive::open(data_dir.join(pak_name)).expect("open pak");
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);
        let templates = NpcTemplateTable::from_vfs(&vfs).expect("load npcs.txt");
        let mut world = WorldState::new(templates);
        world.recenter_region_window(RegionCoord::new(3, 3));
        let mps = (3 * 512 + 128, 3 * 1024 + 128);

        let npc1 = world
            .spawn_from_setting_idx(0x9001, (4u32 << 16) | 1, Some(mps))
            .expect("spawn npc1");
        let npc2 = world
            .spawn_from_setting_idx(0x9002, (4u32 << 16) | 1, Some(mps))
            .expect("spawn npc2");
        let player1 = world
            .spawn_from_setting_idx(0x9003, (4u32 << 16) | 1, Some(mps))
            .expect("spawn player1");
        {
            let p = world.get_mut(player1).expect("player1");
            p.kind = NpcKind::Player;
            p.figure = 0;
            p.sex = 1;
        }
        let player2 = world
            .spawn_from_setting_idx(0x9004, (4u32 << 16) | 1, Some(mps))
            .expect("spawn player2");
        {
            let p = world.get_mut(player2).expect("player2");
            p.kind = NpcKind::Player;
            p.figure = 0;
            p.sex = 1;
        }

        let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");

        let p1 = bridge
            .prepare_entity_durations(&mut world, npc1)
            .expect("npc1 prep");
        assert!(p1.prepared_states > 0);
        assert_eq!(bridge.npc_cache.mesh_count(), 0);
        assert_eq!(bridge.npc_cache.material_count(), 0);
        assert!(bridge.npc_cache.animation_count() > 0);
        assert_eq!(bridge.duration_cache.len(), 1);
        assert!(bridge.resolved_texture_paths.is_empty());

        // Second NPC of the same display_type hits duration_cache with zero new cache entries.
        let ani_count_after_npc1 = bridge.npc_cache.animation_count();
        let p2 = bridge
            .prepare_entity_durations(&mut world, npc2)
            .expect("npc2 prep");
        assert_eq!(p2, p1);
        assert_eq!(bridge.npc_cache.mesh_count(), 0);
        assert_eq!(bridge.npc_cache.material_count(), 0);
        assert_eq!(bridge.npc_cache.animation_count(), ani_count_after_npc1);
        assert_eq!(bridge.duration_cache.len(), 1);

        // First player populates a second DurationIdentity without loading meshes or materials.
        let pp1 = bridge
            .prepare_entity_durations(&mut world, player1)
            .expect("player1 prep");
        assert!(pp1.prepared_states > 0);
        assert_eq!(bridge.npc_cache.mesh_count(), 0);
        assert_eq!(bridge.npc_cache.material_count(), 0);
        assert_eq!(bridge.duration_cache.len(), 2);
        assert!(bridge.resolved_texture_paths.is_empty());

        // Second player with identical (body_type, mounted, weapon) hits duration_cache.
        let ani_count_after_player1 = bridge.npc_cache.animation_count();
        let pp2 = bridge
            .prepare_entity_durations(&mut world, player2)
            .expect("player2 prep");
        assert_eq!(pp2, pp1);
        assert_eq!(bridge.npc_cache.animation_count(), ani_count_after_player1);
        assert_eq!(bridge.duration_cache.len(), 2);
    }

    #[test]
    fn world_render_bridge_swaps_clip_on_attack_to_attack_following_chain() {
        let client_path = Path::new(REAL_CLIENT_DIR);
        assert!(
            client_path.exists(),
            "real client folder missing: {REAL_CLIENT_DIR}"
        );
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
        for pak_name in [
            "update_c.pak",
            "settings_c.pak",
            "settings.pak",
            "image.pak",
        ] {
            let pak_path = data_dir.join(pak_name);
            if pak_path.exists() {
                let archive = PakArchive::open(pak_path).expect("open pak");
                vfs.add_package(archive);
            }
        }
        let vfs = Arc::new(vfs);
        let mut sim = crate::WorldSimulation::new(Arc::clone(&vfs)).expect("sim init");
        assert!(
            sim.apply_decoded_server_packet(&jx2_protocol::ServerPacket::SyncWorld(
                jx2_protocol::S2cSyncWorld {
                    subworld_id: 1,
                    region_id: RegionCoord::new(3, 3).region_id(),
                    weather: 0,
                    reserved: [0; 4],
                }
            ))
        );
        let mps = (3 * 512 + 128, 3 * 1024 + 128);
        assert!(
            sim.apply_decoded_server_packet(&jx2_protocol::ServerPacket::PlayerNormalSync(
                Box::new(jx2_protocol::player::S2cPlayerNormalSync {
                    player_id: 0x9010,
                    sex: 1,
                    figure: 0,
                    level: 30,
                    camp: 1,
                    raw_0b: 0,
                    aux_0c: 0,
                    exp_low: 0,
                    exp_high: 0,
                    stat_15: 0,
                    stat_17: 0,
                    stat_19: 0,
                    stat_1b: 0,
                    stat_1d: 0,
                    field_1f: 0,
                    life: 100,
                    field_27: 0,
                    mana: 100,
                    field_2f: 0,
                    attr_11_raw: 0,
                    field_33: 0,
                    map_x: mps.0,
                    map_y: mps.1,
                    state_flags: 0x0001,
                    bag_silver: 0,
                    storage_silver: 0,
                    tong_name: String::new(),
                    tong_title: String::new(),
                    tong_field: 0,
                    tong_flag: 0,
                    stall_name: String::new(),
                    name: "ChainBridge".to_string(),
                    secondary_name: String::new(),
                    feature_flags: 0,
                    player_word_ee: 0,
                    anti_addiction: jx2_protocol::player::AntiAddictionState::default(),
                    stat_f9: 0,
                    stat_fd: 0,
                    stat_101: 0,
                    stat_105: 0,
                    stat_109: 0,
                    tong_name_id: 0,
                })
            ))
        );
        let player_key = sim.world.local_player.expect("local player spawned");
        {
            let p = sim.world.get_mut(player_key).expect("player");
            p.doing = crate::NpcDoing::Attack;
            p.cur_frame = 1;
            p.total_frames = 54;
            let seq1 = p.allocate_cast_seq();
            p.active_cast = Some(crate::ActiveCastState {
                skill_id: 30235,
                skill_level: 1,
                target: jx2_protocol::WireAttackTarget::GroundMps {
                    x: mps.0 + 100,
                    y: mps.1,
                },
                release_frame: 54,
                total_frames: 54,
                released: false,
                cooldown_delay_ticks: 0,
                cast_seq: seq1,
                chain_depth: 0,
            });
        }

        let mut bridge = WorldRenderBridge::new(vfs).expect("bridge init");
        let camera = IsometricCamera::with_focus(mps.0, mps.1, 1280, 720);
        let palette = NameColorPalette::default();
        let options = OverheadDisplayOptions::default();

        bridge.advance_visuals(&sim.world, 55.0);
        let _ = bridge.collect_scene(&sim.world, &camera, &palette, &options);

        // Simulate Attack -> Attack direct chain into 993 with incremented cast_seq.
        {
            let p = sim.world.get_mut(player_key).expect("player");
            p.doing = crate::NpcDoing::Attack;
            p.cur_frame = 0;
            p.total_frames = 9;
            let seq2 = p.allocate_cast_seq();
            p.active_cast = Some(crate::ActiveCastState {
                skill_id: 993,
                skill_level: 1,
                target: jx2_protocol::WireAttackTarget::GroundMps { x: mps.0, y: mps.1 },
                release_frame: 9,
                total_frames: 9,
                released: false,
                cooldown_delay_ticks: 0,
                cast_seq: seq2,
                chain_depth: 1,
            });
        }

        bridge.advance_visuals(&sim.world, 55.0);
        let _ = bridge.collect_scene(&sim.world, &camera, &palette, &options);

        let vis = bridge.get_visual(player_key).expect("player visual cached");
        match &vis.model {
            EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
                let body = paperdoll.body.as_ref().expect("player body");
                assert_eq!(body.active_clip.as_deref(), Some("六合拳法"));
            }
            other => panic!("expected PlayerPaperdoll, got {other:?}"),
        }
    }

    #[test]
    fn status_tint_event87_and_game_audio_events_work() {
        let mut world = WorldState::new(NpcTemplateTable::empty());
        let mut sync = crate::sync::WorldSyncHandler::new();
        let sync_world = jx2_protocol::ServerPacket::SyncWorld(jx2_protocol::npc::S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 2,
            reserved: [0; 4],
        });
        sync.handle_packet(&mut world, &sync_world, 0);

        let p_sync = jx2_protocol::ServerPacket::PlayerNormalSync(Box::new(
            jx2_protocol::player::S2cPlayerNormalSync {
                player_id: 777,
                sex: 1,
                figure: 0,
                level: 5,
                camp: 1,
                raw_0b: 0,
                aux_0c: 0,
                exp_low: 0,
                exp_high: 0,
                stat_15: 0,
                stat_17: 0,
                stat_19: 0,
                stat_1b: 0,
                stat_1d: 0,
                field_1f: 0,
                life: 100,
                field_27: 0,
                mana: 100,
                field_2f: 0,
                attr_11_raw: 0,
                field_33: 0,
                map_x: 32,
                map_y: 32,
                state_flags: 0x0001,
                bag_silver: 0,
                storage_silver: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_field: 0,
                tong_flag: 0,
                stall_name: String::new(),
                name: "TestHero".to_string(),
                secondary_name: String::new(),
                feature_flags: 0,
                player_word_ee: 0,
                anti_addiction: jx2_protocol::player::AntiAddictionState::default(),
                stat_f9: 0,
                stat_fd: 0,
                stat_101: 0,
                stat_105: 0,
                stat_109: 0,
                tong_name_id: 0,
            },
        ));
        sync.handle_packet(&mut world, &p_sync, 0);
        world.status_titles = jx2_combat::SkillStateTitleTable::parse_raw_bytes(
            b"SkillID\tSkillLevel\tTitle\n42\t3\tParam Shield\n43\t0\tZero Title\n",
        );

        let key = world.local_player.expect("local player bound");

        assert_eq!(
            resolve_entity_status_tint(&world, key, world.get(key).unwrap()),
            [1.0, 1.0, 1.0, 1.0]
        );
        world.get_mut(key).unwrap().immobilize_root = true;
        assert_ne!(
            resolve_entity_status_tint(&world, key, world.get(key).unwrap()),
            [1.0, 1.0, 1.0, 1.0]
        );
        world.get_mut(key).unwrap().immobilize_root = false;

        world.local_statuses.apply_update(
            &jx2_protocol::S2cCombatStatus {
                status_id: 42,
                active: true,
                duration_ticks: 180,
                payload: jx2_protocol::CombatStatusPayload::Param {
                    word_7: 3,
                    word_9: 99,
                },
            },
            0,
        );
        assert_eq!(
            resolve_entity_status_tint(&world, key, world.get(key).unwrap()),
            [1.0, 1.0, 1.0, 1.0]
        );

        let vfs = Arc::new(VirtualFileSystem::new(".", FindFileMode::PakFirst));
        let mut bridge = WorldRenderBridge::with_registry(vfs, NpcResRegistry::new_empty());
        let camera = IsometricCamera::with_focus(32, 32, 800, 600);
        let palette = NameColorPalette::default();
        let options = OverheadDisplayOptions::default();

        // First collect initializes local level/skills without spurious LevelUp/LearnSkill.
        let frame1 = bridge.collect_scene(&world, &camera, &palette, &options);
        assert_eq!(frame1.weather, 2);
        assert_eq!(frame1.local_statuses.len(), 1);
        assert_eq!(
            frame1.local_statuses[0].title.as_deref(),
            Some("Param Shield")
        );
        assert!(frame1.game_audio_events.is_empty());

        // Add ground drop, level-up, and learn skill; second collect emits all 3 events once.
        world.ground_objects.register_data_kind(100, 2);
        world
            .ground_objects
            .apply_add(&jx2_protocol::S2cObjSyncPayload {
                obj_id: 500,
                data_id: 100,
                map_x: 32,
                map_y: 32,
                dir: 0,
                state: 0,
                param0: 0,
                param1: 0,
                color_or_flag: 4,
                raw_name: b"Sword".to_vec(),
                sound_flag: true,
                have_name: true,
            });
        world.get_mut(key).unwrap().level = 6;
        world.local_skills.apply_learned_level(101, 1);

        let frame2 = bridge.collect_scene(&world, &camera, &palette, &options);
        assert_eq!(
            frame2.game_audio_events,
            vec![
                GameAudioEvent::GroundDrop {
                    obj_id: 500,
                    sound_index: 4
                },
                GameAudioEvent::LevelUp { new_level: 6 },
                GameAudioEvent::LearnSkill { skill_id: 101 },
            ]
        );
        let frame3 = bridge.collect_scene(&world, &camera, &palette, &options);
        assert!(frame3.game_audio_events.is_empty());
    }

    #[test]
    fn status_tint_uses_color_adjustment_table_for_fetter_palsy_and_overlap() {
        let mut world = WorldState::new(NpcTemplateTable::empty());
        let mut sync = crate::sync::WorldSyncHandler::new();
        let sync_world = jx2_protocol::ServerPacket::SyncWorld(jx2_protocol::npc::S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        });
        sync.handle_packet(&mut world, &sync_world, 0);
        let p_sync = jx2_protocol::ServerPacket::PlayerNormalSync(Box::new(
            jx2_protocol::player::S2cPlayerNormalSync {
                player_id: 7001,
                sex: 1,
                figure: 0,
                level: 1,
                camp: 1,
                raw_0b: 0,
                aux_0c: 0,
                exp_low: 0,
                exp_high: 0,
                stat_15: 0,
                stat_17: 0,
                stat_19: 0,
                stat_1b: 0,
                stat_1d: 0,
                field_1f: 0,
                life: 100,
                field_27: 0,
                mana: 100,
                field_2f: 0,
                attr_11_raw: 0,
                field_33: 0,
                map_x: 32,
                map_y: 32,
                state_flags: 0x0001,
                bag_silver: 0,
                storage_silver: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_field: 0,
                tong_flag: 0,
                stall_name: String::new(),
                name: "TestHero".to_string(),
                secondary_name: String::new(),
                feature_flags: 0,
                player_word_ee: 0,
                anti_addiction: jx2_protocol::player::AntiAddictionState::default(),
                stat_f9: 0,
                stat_fd: 0,
                stat_101: 0,
                stat_105: 0,
                stat_109: 0,
                tong_name_id: 0,
            },
        ));
        sync.handle_packet(&mut world, &p_sync, 0);
        let key = world.local_player.expect("local player bound");

        let table = ColorAdjustmentTable {
            none: [1.0, 1.0, 1.0],
            palsy: [0.1, 0.2, 0.3],
            fetter: [0.4, 0.5, 0.6],
            overlap: [0.7, 0.8, 0.9],
            ..ColorAdjustmentTable::default()
        };

        assert_eq!(
            resolve_entity_status_tint_with_table(&world, key, world.get(key).unwrap(), &table),
            [1.0, 1.0, 1.0, 1.0]
        );

        world.get_mut(key).unwrap().immobilize_root = true;
        assert_eq!(
            resolve_entity_status_tint_with_table(&world, key, world.get(key).unwrap(), &table),
            [0.4, 0.5, 0.6, 1.0]
        );

        world.apply_local_sleep_bit_at(7001, true, 1);
        assert_eq!(
            resolve_entity_status_tint_with_table(&world, key, world.get(key).unwrap(), &table),
            [0.7, 0.8, 0.9, 1.0]
        );

        world.get_mut(key).unwrap().immobilize_root = false;
        assert_eq!(
            resolve_entity_status_tint_with_table(&world, key, world.get(key).unwrap(), &table),
            [0.1, 0.2, 0.3, 1.0]
        );
    }
}

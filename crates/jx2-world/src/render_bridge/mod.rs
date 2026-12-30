//! World-to-render CPU visual cache, identity reconciliation, and scene bridge.
//!
//! Public library API for `TASK-11-07` (`WorldSimulation::render_snapshot`) and `TASK-11-06-09`.
//! Owns no simulation state and no clock mirror: `WorldState` owns entity truth, `EntityKey`
//! generations own cached lifetimes, and `Model3D`/`PaperdollCharacter` own `elapsed_ms`.

mod audio;
mod cosmetics;
mod descriptors;
mod durations;
mod reconcile;
mod scene_collect;
#[cfg(test)]
mod tests;

use audio::ActiveLocalFootstepLoop;
pub use cosmetics::{
    decorate_effect_slot_key, mount_aura_decorate_key, resolve_entity_status_tint,
    resolve_entity_status_tint_with_table,
};
pub use descriptors::*;
pub(crate) use durations::*;
use reconcile::PendingVisualLoad;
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

type SocketMatrix = [[f32; 4]; 4];

#[derive(Debug, Clone, Copy)]
struct EntitySfxAnchor {
    socket_hl: Option<[[f32; 4]; 4]>,
    socket_hr: Option<[[f32; 4]; 4]>,
    stature_height: i32,
    dir: u8,
    visual_mps: (i32, i32),
}

#[derive(Debug, Default)]
pub(super) struct FrameScratch {
    pending_visual_loads_scratch: Vec<PendingVisualLoad>,
    pose_scratch: PoseEvalScratch,
    pose_pool: Vec<SkeletalPose>,
    active_seen_scratch: HashSet<EntityKey>,
    active_keys_scratch_ordered: Vec<EntityKey>,
    entity_sfx_anchors_scratch: HashMap<u32, EntitySfxAnchor>,
    hand_socket_targets_scratch: HashSet<u32>,
}

#[derive(Debug, Default)]
pub(super) struct AudioTransitionState {
    prev_entity_actions: HashMap<EntityKey, (NpcDoing, LogicalAction)>,
    active_local_footstep_loop: Option<ActiveLocalFootstepLoop>,
    consumed_skill_audio_seq: u64,
    consumed_missile_audio_seq: u64,
    seen_ground_drop_obj_ids: HashSet<u32>,
    prev_local_level: Option<(u32, u16)>,
    prev_local_skills: Option<(u32, HashSet<u16>)>,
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
    resolved_texture_paths: HashMap<u32, ResolvedTextureSource>,
    load_attempts_total: u64,
    visual_load_budget: usize,
    scratch: FrameScratch,
    audio: AudioTransitionState,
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
            scratch: FrameScratch::default(),
            audio: AudioTransitionState::default(),
            registry,
            npc_cache: NpcVisualCache::new(),
            duration_cache: HashMap::new(),
            visuals: HashMap::new(),
            failures: HashMap::new(),
            presented_missile_phases: HashMap::new(),
            resolved_texture_paths: HashMap::new(),
            load_attempts_total: 0,
            visual_load_budget: DEFAULT_VISUAL_LOAD_BUDGET_PER_SNAPSHOT,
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
}

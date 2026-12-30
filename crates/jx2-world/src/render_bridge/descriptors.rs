use super::*;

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
    pub(super) doing_loop_override: bool,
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
    pub(super) fn matches_request(&self, request_key: &VisualRequestKey) -> bool {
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

    pub(super) fn matches_normal_npc(&self, display_type: &str, action: LogicalAction) -> bool {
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

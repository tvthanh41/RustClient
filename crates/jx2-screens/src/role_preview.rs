//! Standalone 3D character preview renderer for Role Select, Create Role, and F3 Character views.
//!
//! Parses `\ui\common\role_resource.ini` (`0x9080eb56`, GBK encoded) and renders either a
//! `NpcRes` paperdoll (`RolePreviewTarget::RoleSelect`) or single-mesh archetype preview
//! (`RolePreviewTarget::CreateRole`) into any `wgpu::TextureView` and viewport rectangle.
//! See `docs/evidence/role-select-wire-and-3d-preview.md` (§4 and Addendum §3).

mod effects;
use effects::{PreviewEffects, PreviewFrame};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use jx2_render::material::{
    decode_subset_texture_rgba, resolve_subset_texture_paths, subset_texture_cache_key,
};
use jx2_render::{
    build_preview_ortho_view_proj, build_preview_world_transform, decode_gbk_text,
    decorate_trans_matrix, hash_gbk_path, read_vfs_gbk, AnimationSetFile, CharacterBodyType,
    EntityRenderPipeline, EntityTextureCache, LogicalAction, MaterialFile, MaterialSubset,
    MeshFile, Model3D, NpcResRegistry, PlayerPartKind, SkinnedSceneUniforms,
};
use jx2_vfs::VirtualFileSystem;
use jx2_world::{decorate_effect_slot_key, mount_aura_decorate_key};

const GROUND_EFFECT_KEY: &str = "3DEffect";

/// VFS path to the legacy role preview resource INI.
pub const ROLE_RESOURCE_INI_PATH: &str = r"\ui\common\role_resource.ini";
/// Precomputed Kingsoft VFS hash of `\ui\common\role_resource.ini`.
pub const ROLE_RESOURCE_INI_HASH: u32 = 0x9080_eb56;
/// Legacy `[RoleButton]` portrait SPR hashes in body-type order.
pub const ROLE_BUTTON_SPRITE_HASHES: [u32; 4] =
    [0xa4cb_5670, 0x139b_4ef9, 0xd3bc_baf5, 0x06b9_a199];
/// Initial preview yaw: models face the camera at 0 rad (docs/evidence/role-select-wire-and-3d-preview.md).
pub const DEFAULT_PREVIEW_YAW_RAD: f32 = 0.0;
/// Default single-step turn angle used by legacy `btnTurnLeft` / `btnTurnRight`.
pub const DEFAULT_PREVIEW_TURN_STEP_RAD: f32 = 0.05;
/// Legacy `role_resource.ini` `[Camera] LookAt` Y coordinate.
pub const LEGACY_CAMERA_LOOK_AT_Y: f32 = 130.0;
/// World-space Y center of the orthographic preview frame (`~half ManStrong height`).
pub const PREVIEW_FRAME_CENTER_Y: f32 = 100.0;
/// World-space vertical span of the orthographic preview frustum.
pub const PREVIEW_ORTHO_WORLD_HEIGHT: f32 = 250.0;
/// Reference world-space horizontal span of the orthographic preview frustum.
pub const PREVIEW_ORTHO_WORLD_WIDTH: f32 = 180.0;
/// Normalized vertical screen fraction from top where character feet (`y = 0`) project
/// (`(1.0 - (-PREVIEW_FRAME_CENTER_Y * (400.0 / hypot(400.0, 70.0)) / (PREVIEW_ORTHO_WORLD_HEIGHT * 0.5))) * 0.5`).
pub const PREVIEW_FEET_FRAC_FROM_TOP: f32 = (1.0
    - (-PREVIEW_FRAME_CENTER_Y * (400.0 / 406.0788_f32) / (PREVIEW_ORTHO_WORLD_HEIGHT * 0.5)))
    * 0.5;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const PREVIEW_NEAR: f32 = 10.0;
const PREVIEW_FAR: f32 = 5000.0;
const LEGACY_ROLE_DETAIL_HEIGHT: f32 = 300.0;
const LEGACY_ROLE_DETAIL_SCALE: f32 = 1.9;

const BODY_TYPE_SECTIONS: [&str; 4] = ["ManNormal", "ManStrong", "WomanSexy", "WomanAmoretto"];

/// Per-body-type mesh, material, and animation settings from `role_resource.ini`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyTypeResource {
    pub mesh_body: String,
    pub mtl_body: String,
    pub ani_path: String,
    pub action_normal: String,
}

/// Parsed `\ui\common\role_resource.ini` settings for character previews and portraits.
#[derive(Debug, Clone, PartialEq)]
pub struct RoleResourceConfig {
    pub camera_position: [f32; 3],
    pub camera_look_at: [f32; 3],
    pub role_detail_height: f32,
    pub role_detail_scale: f32,
    pub role_action_normal: String,
    pub role_action_selected: String,
    pub ground_effect_file: String,
    pub ground_effect_height: f32,
    pub ground_effect_scale: f32,
    pub new_role_action_normal: String,
    pub body_types: [BodyTypeResource; 4],
    pub role_button_sprites: [String; 4],
}

impl Default for RoleResourceConfig {
    fn default() -> Self {
        Self {
            camera_position: [0.0, 200.0, -400.0],
            camera_look_at: [0.0, 130.0, 0.0],
            role_detail_height: LEGACY_ROLE_DETAIL_HEIGHT,
            role_detail_scale: LEGACY_ROLE_DETAIL_SCALE,
            role_action_normal: "已建站立00".to_string(),
            role_action_selected: String::new(),
            ground_effect_file: r"\image\effect\sfx\其他\脚底光环.3e".into(),
            ground_effect_height: -150.0,
            ground_effect_scale: 1.0,
            new_role_action_normal: "新建站立00".to_string(),
            role_button_sprites: [
                r"\UImage\第三版\t通用\a按钮\b标准男_a.spr".to_string(),
                r"\UImage\第三版\t通用\a按钮\k槐梧男_a.spr".to_string(),
                r"\UImage\第三版\t通用\a按钮\b标准女_a.spr".to_string(),
                r"\UImage\第三版\t通用\a按钮\j娇小女头像_a.spr".to_string(),
            ],
            body_types: [
                BodyTypeResource {
                    mesh_body: r"\Image\player\标准男.mesh".to_string(),
                    mtl_body: r"\Image\player\标准男.mtl".to_string(),
                    ani_path: r"\Image\player\MA_STD".to_string(),
                    action_normal: "已建站立00".to_string(),
                },
                BodyTypeResource {
                    mesh_body: r"\Image\player\魁梧男.mesh".to_string(),
                    mtl_body: r"\Image\player\魁梧男.mtl".to_string(),
                    ani_path: r"\Image\player\MA_SUP".to_string(),
                    action_normal: "已建站立00".to_string(),
                },
                BodyTypeResource {
                    mesh_body: r"\Image\player\性感女.mesh".to_string(),
                    mtl_body: r"\Image\player\性感女.mtl".to_string(),
                    ani_path: r"\Image\player\FM_SEX".to_string(),
                    action_normal: "已建站立00".to_string(),
                },
                BodyTypeResource {
                    mesh_body: r"\Image\player\娇小女.mesh".to_string(),
                    mtl_body: r"\Image\player\娇小女.mtl".to_string(),
                    ani_path: r"\Image\player\FM_EFF".to_string(),
                    action_normal: "已建站立00".to_string(),
                },
            ],
        }
    }
}

impl RoleResourceConfig {
    /// Reads and parses `\ui\common\role_resource.ini` (`0x9080eb56`, GBK encoded) from VFS.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Option<Self> {
        let bytes = read_vfs_gbk(vfs, ROLE_RESOURCE_INI_PATH)
            .ok()
            .or_else(|| vfs.read_file_by_hash(ROLE_RESOURCE_INI_HASH).ok())?;
        Some(Self::parse_gbk_bytes(&bytes))
    }

    /// Decodes GBK INI bytes and parses `RoleResourceConfig`.
    pub fn parse_gbk_bytes(bytes: &[u8]) -> Self {
        let text = decode_gbk_text(bytes);
        Self::parse_str(&text)
    }

    /// Parses UTF-8 text of `role_resource.ini` with legacy defaults for omitted fields.
    pub fn parse_str(text: &str) -> Self {
        let mut cfg = Self::default();
        let mut current_section = String::new();
        let mut explicit_body_action = [false; 4];
        let mut role_button_names = BODY_TYPE_SECTIONS.map(str::to_string);
        let mut role_button_map = HashMap::new();

        for raw_line in text.lines() {
            let line = raw_line.trim_start_matches('\u{feff}').trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') {
                if let Some(end) = line.find(']') {
                    current_section = line[1..end].trim().to_string();
                }
                continue;
            }
            let Some((raw_key, raw_val)) = line.split_once('=') else {
                continue;
            };
            let key = raw_key.trim();
            let val = raw_val.trim();

            if current_section.eq_ignore_ascii_case("Camera") {
                if key.eq_ignore_ascii_case("Position") {
                    if let Some(vec3) = parse_f32_triple(val) {
                        cfg.camera_position = vec3;
                    }
                } else if key.eq_ignore_ascii_case("LookAt") {
                    if let Some(vec3) = parse_f32_triple(val) {
                        cfg.camera_look_at = vec3;
                    }
                }
            } else if current_section.eq_ignore_ascii_case("RoleDetail") {
                if key.eq_ignore_ascii_case("Height") {
                    if let Ok(v) = val.parse::<f32>() {
                        cfg.role_detail_height = v;
                    }
                } else if key.eq_ignore_ascii_case("Scale") {
                    if let Ok(v) = val.parse::<f32>() {
                        cfg.role_detail_scale = v;
                    }
                }
            } else if current_section.eq_ignore_ascii_case(GROUND_EFFECT_KEY) {
                if key.eq_ignore_ascii_case("File") {
                    cfg.ground_effect_file = val.to_string();
                } else if key.eq_ignore_ascii_case("Height") {
                    if let Ok(v) = val.parse::<f32>() {
                        cfg.ground_effect_height = v;
                    }
                } else if key.eq_ignore_ascii_case("Scale") {
                    if let Ok(v) = val.parse::<f32>() {
                        cfg.ground_effect_scale = v;
                    }
                }
            } else if current_section.eq_ignore_ascii_case("RoleAction") {
                if (key.eq_ignore_ascii_case("ActionNormal") || key.eq_ignore_ascii_case("Normal"))
                    && !val.is_empty()
                {
                    cfg.role_action_normal = val.to_string();
                } else if key.eq_ignore_ascii_case("ActionSelected")
                    || key.eq_ignore_ascii_case("Selected")
                {
                    cfg.role_action_selected = val.to_string();
                }
            } else if current_section.eq_ignore_ascii_case("NewRoleAction") {
                if (key.eq_ignore_ascii_case("ActionNormal") || key.eq_ignore_ascii_case("Normal"))
                    && !val.is_empty()
                {
                    cfg.new_role_action_normal = val.to_string();
                }
            } else if current_section.eq_ignore_ascii_case("RoleButton") {
                if key.is_ascii() && key.len() == 11 && key[..10].eq_ignore_ascii_case("ButtonName")
                {
                    if let Ok(slot) = key[10..].parse::<usize>() {
                        if slot < 4 && !val.is_empty() {
                            role_button_names[slot] = val.to_string();
                        }
                    }
                } else if !val.is_empty() {
                    role_button_map.insert(key.to_ascii_lowercase(), val.to_string());
                }
            } else if let Some(idx) = BODY_TYPE_SECTIONS
                .iter()
                .position(|name| current_section.eq_ignore_ascii_case(name))
            {
                let body = &mut cfg.body_types[idx];
                if key.eq_ignore_ascii_case("MeshBody") && !val.is_empty() {
                    body.mesh_body = val.to_string();
                } else if key.eq_ignore_ascii_case("MtlBody") && !val.is_empty() {
                    body.mtl_body = val.to_string();
                } else if key.eq_ignore_ascii_case("AniPath") && !val.is_empty() {
                    body.ani_path = val.to_string();
                } else if (key.eq_ignore_ascii_case("ActionNormal")
                    || key.eq_ignore_ascii_case("Normal"))
                    && !val.is_empty()
                {
                    body.action_normal = val.to_string();
                    explicit_body_action[idx] = true;
                }
            }
        }

        for (idx, body) in cfg.body_types.iter_mut().enumerate() {
            if !explicit_body_action[idx] {
                body.action_normal = cfg.role_action_normal.clone();
            }
        }

        for (idx, name) in role_button_names.iter().enumerate() {
            if let Some(path) = role_button_map.get(&name.to_ascii_lowercase()) {
                cfg.role_button_sprites[idx] = path.clone();
            }
        }

        cfg
    }

    /// Normalizes legacy `[RoleDetail]` values for the preview camera and model.
    /// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §5.1.
    #[must_use]
    pub fn preview_detail_framing(&self) -> (f32, f32) {
        let height_ratio = if self.role_detail_height.is_finite() && self.role_detail_height > 0.0 {
            self.role_detail_height / LEGACY_ROLE_DETAIL_HEIGHT
        } else {
            1.0
        };
        let scale = if self.role_detail_scale.is_finite() && self.role_detail_scale > 0.0 {
            (self.role_detail_scale / LEGACY_ROLE_DETAIL_SCALE).clamp(0.5, 2.0)
        } else {
            1.0
        };
        (PREVIEW_ORTHO_WORLD_HEIGHT * height_ratio, scale)
    }

    #[must_use]
    pub fn role_action_for(&self, body_type: u8, selected: bool) -> &str {
        if selected && !self.role_action_selected.is_empty() {
            &self.role_action_selected
        } else {
            &self.body_type(body_type).action_normal
        }
    }

    /// Returns the body-type resource config for `body_type` (`0..=3`), falling back to `0`.
    pub fn body_type(&self, body_type: u8) -> &BodyTypeResource {
        self.body_types
            .get(usize::from(body_type))
            .unwrap_or(&self.body_types[0])
    }

    pub fn role_button_sprite_path(&self, body_type: u8) -> &str {
        self.role_button_sprites
            .get(usize::from(body_type))
            .map(String::as_str)
            .unwrap_or(self.role_button_sprites[0].as_str())
    }

    pub fn role_button_sprite_hash(&self, body_type: u8) -> u32 {
        hash_gbk_path(self.role_button_sprite_path(body_type))
    }
}

fn parse_f32_triple(val: &str) -> Option<[f32; 3]> {
    let mut parts = val.split(',').map(|s| s.trim().parse::<f32>().ok());
    let x = parts.next()??;
    let y = parts.next()??;
    let z = parts.next()??;
    Some([x, y, z])
}

/// Target character configuration rendered by [`RolePreviewRenderer`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RolePreviewTarget {
    RoleSelect {
        body_type: u8,
        head_res_id: u16,
        body_res_id: u16,
        leg_res_id: u16,
        coat_head_res_id: u16,
        coat_body_res_id: u16,
        coat_leg_res_id: u16,
        show_coat: bool,
        main_weapon_res_id: Option<u16>,
        off_hand_res_id: Option<u16>,
        mount_res_id: Option<u16>,
        cap_effect_id: Option<u16>,
        cloth_effect_id: Option<u16>,
        foot_effect_id: Option<u16>,
        horse_effect_id: Option<u16>,
    },
    CreateRole {
        body_type: u8,
    },
    NpcTemplate {
        npc_display_type: String,
    },
    StaticModel {
        mesh_path: String,
        mtl_path: String,
        ani_path: Option<String>,
        clip_name: Option<String>,
    },
    EffectPreview {
        ani_path: String,
        ani_speed_milli: u32,
    },
}

/// Resolved `.3e` effect from `DecorateEffectInfo.ini` or `[3DEffect]`.
/// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §5.1.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewEffectDescriptor {
    pub key: String,
    pub effect_path: String,
    pub slot_name: String,
    pub local_transform: [[f32; 4]; 4],
}

/// Mutable camera-yaw, animation clock, and active target for a 3D character preview.
#[derive(Debug, Clone, PartialEq)]
pub struct RolePreviewState {
    pub yaw_rad: f32,
    pub anim_time_s: f32,
    pub target: Option<RolePreviewTarget>,
    pub action_selected: bool,
}

impl Default for RolePreviewState {
    fn default() -> Self {
        Self::new()
    }
}

impl RolePreviewState {
    pub const fn new() -> Self {
        Self {
            yaw_rad: DEFAULT_PREVIEW_YAW_RAD,
            anim_time_s: 0.0,
            target: None,
            action_selected: false,
        }
    }

    pub fn turn_left(&mut self, delta: f32) {
        if delta.is_finite() {
            self.yaw_rad = (self.yaw_rad + delta).rem_euclid(std::f32::consts::TAU);
        }
    }

    pub fn turn_right(&mut self, delta: f32) {
        if delta.is_finite() {
            self.yaw_rad = (self.yaw_rad - delta).rem_euclid(std::f32::consts::TAU);
        }
    }

    pub fn advance(&mut self, dt_s: f32) {
        if dt_s.is_finite() && dt_s > 0.0 {
            self.anim_time_s += dt_s;
        }
    }
}

fn character_body_type(body_type: u8) -> CharacterBodyType {
    match body_type {
        1 => CharacterBodyType::MuscularMale,
        2 => CharacterBodyType::SexyFemale,
        3 => CharacterBodyType::PetiteFemale,
        _ => CharacterBodyType::StandardMale,
    }
}

fn create_depth_target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("jx2_role_preview_depth_texture"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// Standalone GPU renderer for 3D character previews (Role Select, Create Role, and F3).
pub struct RolePreviewRenderer {
    entity_pipeline: EntityRenderPipeline,
    tex_cache: EntityTextureCache,
    depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    config: RoleResourceConfig,
    npc_res: Arc<NpcResRegistry>,
    cached_models: HashMap<(RolePreviewTarget, bool), Vec<Model3D>>,
    cached_model_sockets: HashMap<(RolePreviewTarget, bool), Vec<Option<&'static str>>>,
    effects: PreviewEffects,
    cached_effects: HashMap<RolePreviewTarget, Vec<PreviewEffectDescriptor>>,
    missing_textures: HashSet<u32>,
}

impl RolePreviewRenderer {
    /// Creates a `RolePreviewRenderer`, loading `role_resource.ini` and `NpcResRegistry` from `vfs`.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
        initial_size: (u32, u32),
        vfs: &VirtualFileSystem,
    ) -> Self {
        let config = RoleResourceConfig::from_vfs(vfs).unwrap_or_default();
        let npc_res = NpcResRegistry::load_from_vfs(vfs).unwrap_or_default();
        Self::with_resources(device, queue, surface_format, initial_size, config, npc_res)
    }

    /// Creates a `RolePreviewRenderer` with prebuilt configuration and `NpcResRegistry`.
    pub fn with_resources(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
        initial_size: (u32, u32),
        config: RoleResourceConfig,
        npc_res: NpcResRegistry,
    ) -> Self {
        Self::with_shared_resources(
            device,
            queue,
            surface_format,
            initial_size,
            config,
            Arc::new(npc_res),
        )
    }

    /// Creates a `RolePreviewRenderer` loading `role_resource.ini` from `vfs` while sharing `npc_res`.
    /// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §5.1.
    pub fn with_shared_registry(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
        initial_size: (u32, u32),
        vfs: &VirtualFileSystem,
        npc_res: Arc<NpcResRegistry>,
    ) -> Self {
        let config = RoleResourceConfig::from_vfs(vfs).unwrap_or_default();
        Self::with_shared_resources(device, queue, surface_format, initial_size, config, npc_res)
    }

    /// Creates a `RolePreviewRenderer` with prebuilt configuration and a shared `Arc<NpcResRegistry>`.
    pub fn with_shared_resources(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
        initial_size: (u32, u32),
        config: RoleResourceConfig,
        npc_res: Arc<NpcResRegistry>,
    ) -> Self {
        let entity_pipeline = EntityRenderPipeline::new(device, surface_format, Some(DEPTH_FORMAT));
        let tex_cache = EntityTextureCache::new(device, queue);
        let (depth_texture, depth_view) =
            create_depth_target(device, initial_size.0.max(1), initial_size.1.max(1));

        Self {
            entity_pipeline,
            tex_cache,
            depth_texture,
            depth_view,
            config,
            npc_res,
            cached_models: HashMap::new(),
            cached_model_sockets: HashMap::new(),
            effects: PreviewEffects::new(),
            cached_effects: HashMap::new(),
            missing_textures: HashSet::new(),
        }
    }

    /// Returns a cloned handle to the shared `NpcResRegistry`.
    #[must_use]
    pub fn shared_npc_res(&self) -> Arc<NpcResRegistry> {
        Arc::clone(&self.npc_res)
    }

    #[must_use]
    pub fn config(&self) -> &RoleResourceConfig {
        &self.config
    }

    #[must_use]
    pub fn npc_res(&self) -> &NpcResRegistry {
        &self.npc_res
    }

    /// Test-only accessor for inspecting cached preview models in integration tests.
    #[doc(hidden)]
    #[must_use]
    pub fn cached_models(&self, target: &RolePreviewTarget) -> Option<&[Model3D]> {
        self.cached_models
            .get(&(target.clone(), false))
            .map(Vec::as_slice)
    }

    #[must_use]
    pub fn cached_effects(&self, target: &RolePreviewTarget) -> Option<&[PreviewEffectDescriptor]> {
        self.cached_effects.get(target).map(Vec::as_slice)
    }

    #[must_use]
    pub fn resolve_target_effects(
        &self,
        target: &RolePreviewTarget,
    ) -> Vec<PreviewEffectDescriptor> {
        let mut effects = Vec::new();
        if let RolePreviewTarget::EffectPreview {
            ani_path,
            ani_speed_milli,
        } = target
        {
            return vec![PreviewEffectDescriptor {
                key: format!("WndEffect:{ani_speed_milli}"),
                effect_path: ani_path.clone(),
                slot_name: String::new(),
                local_transform: decorate_trans_matrix([1.0; 3], [0.0; 3], [0.0; 3]),
            }];
        }
        if matches!(target, RolePreviewTarget::StaticModel { .. }) {
            return Vec::new();
        }
        if let RolePreviewTarget::RoleSelect {
            cap_effect_id,
            cloth_effect_id,
            foot_effect_id,
            mount_res_id,
            horse_effect_id,
            ..
        } = *target
        {
            let mut push_effect = |key: String| {
                if let Some(entry) = self.npc_res.decorate_effect(&key) {
                    let path = entry.effect_name.trim();
                    if !path.is_empty() {
                        effects.push(PreviewEffectDescriptor {
                            key,
                            effect_path: path.into(),
                            slot_name: entry.slot_name.clone(),
                            local_transform: decorate_trans_matrix(
                                entry.trans_scale,
                                entry.trans_rot,
                                entry.trans_translate,
                            ),
                        });
                    }
                }
            };
            for (kind, id) in [cap_effect_id, cloth_effect_id, foot_effect_id]
                .into_iter()
                .enumerate()
            {
                if let Some(key) = id.and_then(|id| decorate_effect_slot_key(kind, id)) {
                    push_effect(key);
                }
            }
            if mount_res_id.is_some_and(|row| row > 0) {
                if let Some(aura_id) = horse_effect_id {
                    for key in (0..10).filter_map(|index| mount_aura_decorate_key(aura_id, index)) {
                        push_effect(key);
                    }
                }
            }
        }

        let path = self.config.ground_effect_file.trim();
        if !path.is_empty() {
            let scale = self.config.ground_effect_scale;
            let scale = if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            };
            effects.push(PreviewEffectDescriptor {
                key: GROUND_EFFECT_KEY.into(),
                effect_path: path.into(),
                slot_name: String::new(),
                local_transform: decorate_trans_matrix(
                    [scale; 3],
                    [0.0; 3],
                    [0.0, self.config.ground_effect_height, 0.0],
                ),
            });
        }
        effects
    }

    /// Recreates the owned `Depth24Plus` attachment if dimensions changed.
    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        let current = self.depth_texture.size();
        if current.width == width && current.height == height {
            return;
        }
        let (depth_texture, depth_view) = create_depth_target(device, width, height);
        self.depth_texture = depth_texture;
        self.depth_view = depth_view;
    }

    /// Renders `state.target` into `target_view` within `viewport_rect` (`[x, y, w, h]`).
    #[allow(clippy::too_many_arguments)]
    pub fn render_to_view(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_view: &wgpu::TextureView,
        target_size: (u32, u32),
        viewport_rect: [f32; 4],
        clear_color: Option<wgpu::Color>,
        vfs: &VirtualFileSystem,
        state: &RolePreviewState,
    ) {
        let (target_w, target_h) = target_size;
        if target_w == 0 || target_h == 0 {
            return;
        }
        let clamped = clamp_viewport_and_scissor(viewport_rect, target_size);
        if (clamped.is_none() || state.target.is_none()) && clear_color.is_none() {
            return;
        }
        self.resize(device, target_w, target_h);

        let (Some((viewport, scissor)), Some(target)) = (clamped, state.target.as_ref()) else {
            if clear_color.is_some() {
                let scene_uniforms = SkinnedSceneUniforms::default();
                self.entity_pipeline.render_models_in_viewport(
                    device,
                    queue,
                    target_view,
                    Some(&self.depth_view),
                    &scene_uniforms,
                    &self.tex_cache,
                    &[],
                    Some([0.0, 0.0, 0.0, 0.0]),
                    Some([0, 0, 0, 0]),
                    clear_color,
                );
            }
            return;
        };

        let cache_key = (target.clone(), state.action_selected);
        if !self.cached_models.contains_key(&cache_key) {
            let (models, sockets) =
                self.load_target_models(device, queue, vfs, target, state.action_selected);
            self.cached_models.insert(cache_key.clone(), models);
            self.cached_model_sockets.insert(cache_key.clone(), sockets);
            self.cached_effects
                .insert(target.clone(), self.resolve_target_effects(target));
        }

        let delta = [
            self.config.camera_position[0] - self.config.camera_look_at[0],
            self.config.camera_position[1] - self.config.camera_look_at[1],
            self.config.camera_position[2] - self.config.camera_look_at[2],
        ];
        let target_pt = [0.0, PREVIEW_FRAME_CENTER_Y, 0.0];
        let eye_pt = [delta[0], PREVIEW_FRAME_CENTER_Y + delta[1], delta[2]];
        let aspect = (viewport[2] / viewport[3]).max(1e-3);
        let (ortho_world_height, model_scale) = self.config.preview_detail_framing();
        let view_proj = build_preview_ortho_view_proj(
            eye_pt,
            target_pt,
            ortho_world_height * aspect,
            ortho_world_height,
            PREVIEW_NEAR,
            PREVIEW_FAR,
        );
        let world_transform = build_preview_world_transform(state.yaw_rad, model_scale, 0.0);
        let elapsed_ms = if state.anim_time_s.is_finite() {
            let ms = state.anim_time_s.max(0.0) * 1000.0;
            if ms.is_finite() {
                ms
            } else {
                0.0
            }
        } else {
            0.0
        };

        let models = self
            .cached_models
            .get_mut(&cache_key)
            .expect("target inserted into cache");
        let sockets = &self.cached_model_sockets[&cache_key];
        for (model, socket) in models.iter_mut().zip(sockets) {
            if socket.is_none() {
                model.world_transform = world_transform;
            }
            model.elapsed_ms = elapsed_ms;
            model.is_looping = true;
            model.is_finished = false;
        }
        for (index, socket) in sockets.iter().enumerate() {
            let Some(socket) = socket else { continue };
            let alias = if *socket == "S_HR" {
                "s_hand_r"
            } else {
                "s_hand_l"
            };
            let transform = models
                .iter()
                .zip(sockets)
                .filter(|(_, attach)| attach.is_none())
                .find_map(|(root, _)| {
                    root.get_socket_world_matrix(socket)
                        .or_else(|| root.get_socket_world_matrix(alias))
                });
            models[index].world_transform = transform.unwrap_or(world_transform);
        }

        let draw_list: Vec<(&Model3D, Option<u32>, [f32; 4])> = models
            .iter()
            .map(|m| (m, m.texture_hash, [1.0, 1.0, 1.0, 1.0]))
            .collect();

        // Point light direction from camera/upper-left toward origin so front-facing normals are lit.
        let (ambient_color, diffuse_color) = preview_scene_lighting();
        let scene_uniforms = SkinnedSceneUniforms {
            view_proj,
            light_dir: [0.28, -0.46, 0.84, 0.0],
            ambient_color,
            diffuse_color,
        };

        self.entity_pipeline.render_models_in_viewport(
            device,
            queue,
            target_view,
            Some(&self.depth_view),
            &scene_uniforms,
            &self.tex_cache,
            &draw_list,
            Some(viewport),
            Some(scissor),
            clear_color,
        );

        let Some(descriptors) = self.cached_effects.get(target).filter(|d| !d.is_empty()) else {
            return;
        };
        let elapsed_ms = match target {
            RolePreviewTarget::EffectPreview {
                ani_speed_milli, ..
            } => elapsed_ms * (*ani_speed_milli as f32 / 1000.0),
            _ => elapsed_ms,
        };
        let viewport_size = (
            viewport[2].round().max(1.0) as u32,
            viewport[3].round().max(1.0) as u32,
        );
        let mut frame = PreviewFrame {
            device,
            queue,
            vfs,
            textures: &mut self.tex_cache,
            elapsed_ms,
            view_proj,
            viewport_size,
            ortho_world_height,
        };
        let mut scene = jx2_render::SceneQueue::new();
        for (index, descriptor) in descriptors.iter().enumerate() {
            // KUiSelPlayer positions the ring separately at ModelPos.EffTop (docs/evidence/role-select-wire-and-3d-preview.md).
            if descriptor.key == GROUND_EFFECT_KEY {
                continue;
            }
            let slot = descriptor.slot_name.trim();
            let socket = if slot.is_empty() {
                None
            } else {
                models.iter().zip(sockets).find_map(|(model, attached)| {
                    model.get_socket_world_matrix(slot).or_else(|| {
                        attached
                            .is_some_and(|s| s.eq_ignore_ascii_case(slot))
                            .then_some(model.world_transform)
                    })
                })
            };
            self.effects.append(
                &mut frame,
                &mut scene,
                index as u64,
                descriptor,
                socket,
                world_transform,
            );
        }
        if !scene.is_empty() {
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("preview_effects"),
            });
            self.entity_pipeline.record_scene_queues_in_viewport(
                device,
                queue,
                &mut encoder,
                target_view,
                Some(&self.depth_view),
                wgpu::LoadOp::Load,
                viewport_size,
                &scene_uniforms,
                &self.tex_cache,
                &[&scene],
                &[],
                Some(viewport),
                Some(scissor),
                wgpu::LoadOp::Load,
            );
            queue.submit([encoder.finish()]);
        }
    }

    fn load_target_models(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vfs: &VirtualFileSystem,
        target: &RolePreviewTarget,
        action_selected: bool,
    ) -> (Vec<Model3D>, Vec<Option<&'static str>>) {
        match target {
            RolePreviewTarget::RoleSelect {
                body_type,
                head_res_id,
                body_res_id,
                leg_res_id,
                coat_head_res_id,
                coat_body_res_id,
                coat_leg_res_id,
                show_coat,
                main_weapon_res_id,
                off_hand_res_id,
                mount_res_id,
                ..
            } => {
                let normalized_body_type = if *body_type < 4 { *body_type } else { 0 };
                let body_cfg = self.config.body_type(normalized_body_type);
                let anim = load_looping_animation(
                    vfs,
                    &body_cfg.ani_path,
                    self.config
                        .role_action_for(normalized_body_type, action_selected),
                );

                let parts = [
                    (PlayerPartKind::Leg, *leg_res_id, *coat_leg_res_id),
                    (PlayerPartKind::Body, *body_res_id, *coat_body_res_id),
                    (PlayerPartKind::Head, *head_res_id, *coat_head_res_id),
                ];

                let mut models = Vec::with_capacity(3);
                for (part_kind, base_id, coat_id) in parts {
                    let chosen_id = if *show_coat && coat_id != 0 && coat_id != u16::MAX {
                        coat_id
                    } else {
                        base_id
                    };
                    if let Some(model) = self.load_player_part_with_fallback(
                        device,
                        queue,
                        vfs,
                        normalized_body_type,
                        part_kind,
                        chosen_id,
                        base_id,
                        anim.as_ref(),
                    ) {
                        models.push(model);
                    }
                }
                let mut sockets = vec![None; models.len()];
                let positive_row = |id: Option<u16>| {
                    id.and_then(|value| i16::try_from(value).ok())
                        .filter(|&row| row > 0)
                };
                for (id, hand_mode, socket) in [
                    (*main_weapon_res_id, 0, "S_HR"),
                    (*off_hand_res_id, 1, "S_HL"),
                ] {
                    if let Some(row) = positive_row(id) {
                        let weapon = self.npc_res.resolve_weapon_by_row(row, hand_mode);
                        let part = if hand_mode == 0 {
                            weapon.right
                        } else {
                            weapon.left
                        };
                        if let Some(part) = part {
                            if let Some(model) = self.load_mesh_and_material(
                                device,
                                queue,
                                vfs,
                                &part.mesh_path,
                                &part.mtl_path,
                                None,
                            ) {
                                models.push(model);
                                sockets.push(Some(socket));
                            }
                        }
                    }
                }
                if let Some(mount) = positive_row(*mount_res_id).and_then(|row| {
                    self.npc_res
                        .resolve_mount_by_row(character_body_type(normalized_body_type), row)
                }) {
                    if let Some(model) = self.load_mesh_and_material(
                        device,
                        queue,
                        vfs,
                        &mount.mesh_path,
                        &mount.mtl_path,
                        None,
                    ) {
                        models.push(model);
                        sockets.push(None);
                    }
                }
                (models, sockets)
            }
            RolePreviewTarget::CreateRole { body_type } => {
                let body_cfg = self.config.body_type(*body_type).clone();
                let action = if self.config.new_role_action_normal.is_empty() {
                    &body_cfg.action_normal
                } else {
                    &self.config.new_role_action_normal
                };
                let anim = load_looping_animation(vfs, &body_cfg.ani_path, action);

                let model = self.load_mesh_and_material(
                    device,
                    queue,
                    vfs,
                    &body_cfg.mesh_body,
                    &body_cfg.mtl_body,
                    anim.as_ref(),
                );
                match model {
                    Some(model) => (vec![model], vec![None]),
                    None => (Vec::new(), Vec::new()),
                }
            }
            RolePreviewTarget::NpcTemplate { npc_display_type } => {
                let Ok(resolved) = self
                    .npc_res
                    .resolve_normal_npc(npc_display_type, LogicalAction::NormalStand)
                else {
                    return (Vec::new(), Vec::new());
                };
                let anim = read_vfs_gbk(vfs, &resolved.ani_path)
                    .ok()
                    .and_then(|bytes| AnimationSetFile::parse(&bytes).ok())
                    .map(|set| {
                        let clip = set
                            .find_clip(&resolved.clip_name)
                            .or_else(|| set.clips.first())
                            .map_or_else(|| resolved.clip_name.clone(), |c| c.name.clone());
                        (Arc::new(set), clip)
                    });
                match self.load_mesh_and_material(
                    device,
                    queue,
                    vfs,
                    &resolved.mesh_path,
                    &resolved.mtl_path,
                    anim.as_ref(),
                ) {
                    Some(model) => (vec![model], vec![None]),
                    None => (Vec::new(), Vec::new()),
                }
            }
            RolePreviewTarget::StaticModel {
                mesh_path,
                mtl_path,
                ani_path,
                clip_name,
            } => {
                let anim = ani_path
                    .as_deref()
                    .zip(clip_name.as_deref())
                    .and_then(|(p, c)| load_looping_animation(vfs, p, c));
                match self.load_mesh_and_material(
                    device,
                    queue,
                    vfs,
                    mesh_path,
                    mtl_path,
                    anim.as_ref(),
                ) {
                    Some(model) => (vec![model], vec![None]),
                    None => (Vec::new(), Vec::new()),
                }
            }
            RolePreviewTarget::EffectPreview { .. } => (Vec::new(), Vec::new()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn load_player_part_with_fallback(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vfs: &VirtualFileSystem,
        body_type: u8,
        part_kind: PlayerPartKind,
        chosen_id: u16,
        base_id: u16,
        anim: Option<&(Arc<AnimationSetFile>, String)>,
    ) -> Option<Model3D> {
        let mut candidate_rows = [chosen_id, base_id, 0];
        let mut tried = [None; 3];
        let mut tried_len = 0;

        for row_id in candidate_rows.iter_mut() {
            let row = *row_id;
            if tried[..tried_len].contains(&Some(row)) {
                continue;
            }
            tried[tried_len] = Some(row);
            tried_len += 1;

            let Some(part_ref) = self
                .npc_res
                .resolve_player_part_by_row(body_type, part_kind, row)
            else {
                continue;
            };
            if let Some(model) = self.load_mesh_and_material(
                device,
                queue,
                vfs,
                &part_ref.mesh_path,
                &part_ref.mtl_path,
                anim,
            ) {
                return Some(model);
            }
        }
        None
    }

    fn note_missing_asset(&mut self, path: &str, why: &'static str, err: &dyn std::fmt::Display) {
        if self.missing_textures.insert(hash_gbk_path(path)) {
            tracing::warn!(path, why, error = %err, "role preview asset fallback");
        }
    }

    fn load_mesh_and_material(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vfs: &VirtualFileSystem,
        mesh_path: &str,
        mtl_path: &str,
        anim: Option<&(Arc<AnimationSetFile>, String)>,
    ) -> Option<Model3D> {
        let mesh = match read_vfs_gbk(vfs, mesh_path)
            .map_err(|e| e.to_string())
            .and_then(|b| MeshFile::parse(&b).map_err(|e| e.to_string()))
        {
            Ok(m) => Arc::new(m),
            Err(err) => {
                self.note_missing_asset(mesh_path, "mesh unreadable; model skipped", &err);
                return None;
            }
        };

        let material = match read_vfs_gbk(vfs, mtl_path) {
            Ok(bytes) => match MaterialFile::parse(&bytes) {
                Ok(parsed) => Some(Arc::new(parsed)),
                Err(err) => {
                    self.note_missing_asset(
                        mtl_path,
                        "material unreadable; flat material used",
                        &err,
                    );
                    None
                }
            },
            Err(err) => {
                self.note_missing_asset(mtl_path, "material unreadable; flat material used", &err);
                None
            }
        };

        let subset_hashes = material
            .as_deref()
            .map(|mat| self.upload_material_subset_textures(device, queue, vfs, mtl_path, mat))
            .unwrap_or_default();
        let tex_hash = subset_hashes.iter().copied().flatten().next();

        let anim_set = anim.map(|(set, _)| Arc::clone(set));
        let mut model = Model3D::new(mesh, material, anim_set)
            .with_texture_hash(tex_hash)
            .with_subset_texture_hashes(subset_hashes);
        model.is_looping = true;
        if let Some((_, clip_name)) = anim {
            model.set_clip(clip_name);
        }
        Some(model)
    }

    fn upload_material_subset_textures(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vfs: &VirtualFileSystem,
        mtl_path: &str,
        material: &MaterialFile,
    ) -> Vec<Option<u32>> {
        material
            .subsets
            .iter()
            .map(|subset| self.upload_subset_texture(device, queue, vfs, mtl_path, subset))
            .collect()
    }

    fn upload_subset_texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vfs: &VirtualFileSystem,
        mtl_path: &str,
        subset: &MaterialSubset,
    ) -> Option<u32> {
        let (diffuse_path, opacity_path) = resolve_subset_texture_paths(vfs, mtl_path, subset)?;
        let tex_hash = subset_texture_cache_key(&diffuse_path, opacity_path.as_deref());
        if self.tex_cache.get_view(tex_hash).is_some() {
            return Some(tex_hash);
        }
        if self.missing_textures.contains(&tex_hash) {
            return None;
        }
        let Some(diffuse_img) =
            decode_subset_texture_rgba(vfs, &diffuse_path, opacity_path.as_deref())
        else {
            self.missing_textures.insert(tex_hash);
            return None;
        };
        self.tex_cache.upload_rgba8_with_mips(
            device,
            queue,
            tex_hash,
            diffuse_img.width,
            diffuse_img.height,
            &diffuse_img.rgba,
        );
        Some(tex_hash)
    }
}

fn clamp_viewport_and_scissor(
    viewport_rect: [f32; 4],
    target_size: (u32, u32),
) -> Option<([f32; 4], [u32; 4])> {
    let (target_w, target_h) = target_size;
    if target_w == 0 || target_h == 0 || !viewport_rect.iter().all(|v| v.is_finite()) {
        return None;
    }

    let tw = target_w as f32;
    let th = target_h as f32;
    let x0 = viewport_rect[0];
    let y0 = viewport_rect[1];
    let x1 = (x0 + viewport_rect[2].max(0.0)).clamp(0.0, tw);
    let y1 = (y0 + viewport_rect[3].max(0.0)).clamp(0.0, th);
    let vx = x0.clamp(0.0, tw);
    let vy = y0.clamp(0.0, th);
    let mut vw = (x1 - vx).max(0.0);
    let mut vh = (y1 - vy).max(0.0);
    while vx + vw > tw && vw > 0.0 {
        vw = f32::from_bits(vw.to_bits() - 1);
    }
    while vy + vh > th && vh > 0.0 {
        vh = f32::from_bits(vh.to_bits() - 1);
    }

    let sx = (vx.floor() as u32).min(target_w);
    let sy = (vy.floor() as u32).min(target_h);
    let sw = ((vx + vw).ceil() as u32).min(target_w).saturating_sub(sx);
    let sh = ((vy + vh).ceil() as u32).min(target_h).saturating_sub(sy);
    if vw <= 0.0 || vh <= 0.0 || sw == 0 || sh == 0 {
        return None;
    }

    Some(([vx, vy, vw, vh], [sx, sy, sw, sh]))
}

fn load_looping_animation(
    vfs: &VirtualFileSystem,
    ani_path: &str,
    action_stem: &str,
) -> Option<(Arc<AnimationSetFile>, String)> {
    let base = ani_path.trim_end_matches(['\\', '/']);
    let stem = action_stem.trim();
    if base.is_empty() || stem.is_empty() {
        return None;
    }

    let has_ani_ext = stem
        .len()
        .checked_sub(4)
        .is_some_and(|i| stem.as_bytes()[i..].eq_ignore_ascii_case(b".ani"));
    let full_path = if has_ani_ext {
        format!(r"{base}\{stem}")
    } else {
        format!(r"{base}\{stem}.Ani")
    };

    let bytes = read_vfs_gbk(vfs, &full_path).ok()?;
    let anim_set = AnimationSetFile::parse(&bytes).ok()?;
    let stem_no_ext = if has_ani_ext {
        &stem[..stem.len() - 4]
    } else {
        stem
    };

    let clip_name = anim_set
        .find_clip(stem_no_ext)
        .or_else(|| anim_set.clips.first())
        .map(|clip| clip.name.clone())?;

    Some((Arc::new(anim_set), clip_name))
}

/// Calibrated `(ambient_color, diffuse_color)` for 3D character previews (`ambient + diffuse <= 1.0`).
/// See docs/evidence/3d-model-lighting-clamp-and-texture-sharpness.md.
#[inline]
pub(crate) fn preview_scene_lighting() -> ([f32; 4], [f32; 4]) {
    ([0.68, 0.68, 0.68, 1.0], [0.32, 0.32, 0.32, 1.0])
}

#[cfg(test)]
mod tests {
    use super::preview_scene_lighting;

    #[test]
    fn preview_scene_lighting_does_not_exceed_unit_intensity() {
        let (ambient, diffuse) = preview_scene_lighting();
        for c in 0..3 {
            assert!(
                ambient[c] >= 0.0 && diffuse[c] >= 0.0,
                "channel {c} lighting must be non-negative: ambient={}, diffuse={}",
                ambient[c],
                diffuse[c]
            );
            assert!(
                ambient[c] + diffuse[c] <= 1.0,
                "channel {c} peak lighting {} + {} exceeds 1.0",
                ambient[c],
                diffuse[c]
            );
        }
    }
}

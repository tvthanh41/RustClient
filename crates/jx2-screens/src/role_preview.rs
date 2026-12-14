//! Standalone 3D character preview renderer for Role Select, Create Role, and F3 Character views.
//!
//! Parses `\ui\common\role_resource.ini` (`0x9080eb56`, GBK encoded) and renders either a
//! 3-part `NpcRes` paperdoll (`RolePreviewTarget::RoleSelect`) or single-mesh archetype preview
//! (`RolePreviewTarget::CreateRole`) into any `wgpu::TextureView` and viewport rectangle.
//! See `docs/evidence/role-select-wire-and-3d-preview.md` (§4 and Addendum §3).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use jx2_render::material::{apply_opacity_mask_if_opaque, candidate_texture_virtual_paths};
use jx2_render::tga::DecodedImage;
use jx2_render::{
    build_preview_ortho_view_proj, build_preview_world_transform, decode_gbk_text, decode_tga,
    hash_gbk_path, read_vfs_gbk, AnimationSetFile, EntityRenderPipeline, EntityTextureCache,
    MaterialFile, MaterialSubset, MeshFile, Model3D, NpcResRegistry, PlayerPartKind,
    SkinnedSceneUniforms,
};
use jx2_vfs::VirtualFileSystem;

/// VFS path to the legacy role preview resource INI.
pub const ROLE_RESOURCE_INI_PATH: &str = r"\ui\common\role_resource.ini";
/// Precomputed Kingsoft VFS hash of `\ui\common\role_resource.ini`.
pub const ROLE_RESOURCE_INI_HASH: u32 = 0x9080_eb56;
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

const BODY_TYPE_SECTIONS: [&str; 4] = ["ManNormal", "ManStrong", "WomanSexy", "WomanAmoretto"];

/// Per-body-type mesh, material, and animation settings from `role_resource.ini`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyTypeResource {
    pub mesh_body: String,
    pub mtl_body: String,
    pub ani_path: String,
    pub action_normal: String,
}

/// Parsed subset of `\ui\common\role_resource.ini` (`0x9080eb56`) needed for 3D character previews.
#[derive(Debug, Clone, PartialEq)]
pub struct RoleResourceConfig {
    pub camera_position: [f32; 3],
    pub camera_look_at: [f32; 3],
    pub role_detail_height: f32,
    pub role_detail_scale: f32,
    pub model_pos_left: f32,
    pub model_pos_top: f32,
    pub model_pos_scale: f32,
    pub role_action_normal: String,
    pub new_role_action_normal: String,
    pub body_types: [BodyTypeResource; 4],
}

impl Default for RoleResourceConfig {
    fn default() -> Self {
        Self {
            camera_position: [0.0, 200.0, -400.0],
            camera_look_at: [0.0, 130.0, 0.0],
            role_detail_height: 300.0,
            role_detail_scale: 1.9,
            model_pos_left: 365.0,
            model_pos_top: 240.0,
            model_pos_scale: 1.8,
            role_action_normal: "已建站立00".to_string(),
            new_role_action_normal: "新建站立00".to_string(),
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
            } else if current_section.eq_ignore_ascii_case("ModelPos") {
                if key.eq_ignore_ascii_case("Left") {
                    if let Ok(v) = val.parse::<f32>() {
                        cfg.model_pos_left = v;
                    }
                } else if key.eq_ignore_ascii_case("Top") {
                    if let Ok(v) = val.parse::<f32>() {
                        cfg.model_pos_top = v;
                    }
                } else if key.eq_ignore_ascii_case("Scale") {
                    if let Ok(v) = val.parse::<f32>() {
                        cfg.model_pos_scale = v;
                    }
                }
            } else if current_section.eq_ignore_ascii_case("RoleAction") {
                if (key.eq_ignore_ascii_case("ActionNormal") || key.eq_ignore_ascii_case("Normal"))
                    && !val.is_empty()
                {
                    cfg.role_action_normal = val.to_string();
                }
            } else if current_section.eq_ignore_ascii_case("NewRoleAction") {
                if (key.eq_ignore_ascii_case("ActionNormal") || key.eq_ignore_ascii_case("Normal"))
                    && !val.is_empty()
                {
                    cfg.new_role_action_normal = val.to_string();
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

        cfg
    }

    /// Returns the body-type resource config for `body_type` (`0..=3`), falling back to `0`.
    pub fn body_type(&self, body_type: u8) -> &BodyTypeResource {
        self.body_types
            .get(usize::from(body_type))
            .unwrap_or(&self.body_types[0])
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
    },
    CreateRole {
        body_type: u8,
    },
}

/// Mutable camera-yaw, animation clock, and active target for a 3D character preview.
#[derive(Debug, Clone, PartialEq)]
pub struct RolePreviewState {
    pub yaw_rad: f32,
    pub anim_time_s: f32,
    pub target: Option<RolePreviewTarget>,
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
    npc_res: NpcResRegistry,
    cached_models: HashMap<RolePreviewTarget, Vec<Model3D>>,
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
            missing_textures: HashSet::new(),
        }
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
        self.cached_models.get(target).map(Vec::as_slice)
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

        if !self.cached_models.contains_key(target) {
            let loaded = self.load_target_models(device, queue, vfs, target);
            self.cached_models.insert(target.clone(), loaded);
        }

        let delta = [
            self.config.camera_position[0] - self.config.camera_look_at[0],
            self.config.camera_position[1] - self.config.camera_look_at[1],
            self.config.camera_position[2] - self.config.camera_look_at[2],
        ];
        let target_pt = [0.0, PREVIEW_FRAME_CENTER_Y, 0.0];
        let eye_pt = [delta[0], PREVIEW_FRAME_CENTER_Y + delta[1], delta[2]];
        let aspect = (viewport[2] / viewport[3]).max(1e-3);
        let view_proj = build_preview_ortho_view_proj(
            eye_pt,
            target_pt,
            PREVIEW_ORTHO_WORLD_HEIGHT * aspect,
            PREVIEW_ORTHO_WORLD_HEIGHT,
            PREVIEW_NEAR,
            PREVIEW_FAR,
        );
        let world_transform = build_preview_world_transform(state.yaw_rad, 1.0, 0.0);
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
            .get_mut(target)
            .expect("target inserted into cache");
        for model in models.iter_mut() {
            model.world_transform = world_transform;
            model.elapsed_ms = elapsed_ms;
            model.is_looping = true;
            model.is_finished = false;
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
    }

    fn load_target_models(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vfs: &VirtualFileSystem,
        target: &RolePreviewTarget,
    ) -> Vec<Model3D> {
        match *target {
            RolePreviewTarget::RoleSelect {
                body_type,
                head_res_id,
                body_res_id,
                leg_res_id,
                coat_head_res_id,
                coat_body_res_id,
                coat_leg_res_id,
                show_coat,
            } => {
                let normalized_body_type = if body_type < 4 { body_type } else { 0 };
                let body_cfg = self.config.body_type(normalized_body_type).clone();
                let anim = load_looping_animation(vfs, &body_cfg.ani_path, &body_cfg.action_normal);

                let parts = [
                    (PlayerPartKind::Leg, leg_res_id, coat_leg_res_id),
                    (PlayerPartKind::Body, body_res_id, coat_body_res_id),
                    (PlayerPartKind::Head, head_res_id, coat_head_res_id),
                ];

                let mut models = Vec::with_capacity(3);
                for (part_kind, base_id, coat_id) in parts {
                    let chosen_id = if show_coat && coat_id != 0 && coat_id != u16::MAX {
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
                models
            }
            RolePreviewTarget::CreateRole { body_type } => {
                let body_cfg = self.config.body_type(body_type).clone();
                let action = if self.config.new_role_action_normal.is_empty() {
                    &body_cfg.action_normal
                } else {
                    &self.config.new_role_action_normal
                };
                let anim = load_looping_animation(vfs, &body_cfg.ani_path, action);

                self.load_mesh_and_material(
                    device,
                    queue,
                    vfs,
                    &body_cfg.mesh_body,
                    &body_cfg.mtl_body,
                    anim.as_ref(),
                )
                .into_iter()
                .collect()
            }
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
        let diffuse_stage = subset.primary_texture_stage()?;
        let opacity_stage = subset.stages.iter().find(|s| {
            !s.texture_filename.is_empty()
                && s.map_type.to_ascii_uppercase().ends_with("MAP_OPACITY")
        });

        let diffuse_candidates = candidate_texture_virtual_paths(mtl_path, diffuse_stage);
        let separate_opacity_candidates = opacity_stage
            .filter(|op| {
                !op.texture_filename
                    .eq_ignore_ascii_case(&diffuse_stage.texture_filename)
            })
            .map(|op| candidate_texture_virtual_paths(mtl_path, op));

        if let Some(opacity_candidates) = &separate_opacity_candidates {
            for d_path in &diffuse_candidates {
                for o_path in opacity_candidates {
                    if !o_path.eq_ignore_ascii_case(d_path) {
                        let combined_hash = hash_gbk_path(&format!("{d_path}|{o_path}"));
                        if self.tex_cache.get_view(combined_hash).is_some() {
                            return Some(combined_hash);
                        }
                    }
                }
            }
        } else {
            for d_path in &diffuse_candidates {
                let tex_hash = hash_gbk_path(d_path);
                if self.tex_cache.get_view(tex_hash).is_some() {
                    return Some(tex_hash);
                }
            }
        }

        let (diffuse_path, mut diffuse_img) = self.load_first_tga(vfs, &diffuse_candidates)?;
        if let Some(opacity_candidates) = &separate_opacity_candidates {
            if let Some((opacity_path, opacity_img)) = self.load_first_tga(vfs, opacity_candidates)
            {
                if !opacity_path.eq_ignore_ascii_case(&diffuse_path) {
                    let combined_hash = hash_gbk_path(&format!("{diffuse_path}|{opacity_path}"));
                    if self.tex_cache.get_view(combined_hash).is_none() {
                        apply_opacity_mask_if_opaque(
                            &mut diffuse_img.rgba,
                            (diffuse_img.width, diffuse_img.height),
                            &opacity_img.rgba,
                            (opacity_img.width, opacity_img.height),
                        );
                        self.tex_cache.upload_rgba8_with_mips(
                            device,
                            queue,
                            combined_hash,
                            diffuse_img.width,
                            diffuse_img.height,
                            &diffuse_img.rgba,
                        );
                    }
                    return Some(combined_hash);
                }
            }
        }

        let tex_hash = hash_gbk_path(&diffuse_path);
        if self.tex_cache.get_view(tex_hash).is_none() {
            self.tex_cache.upload_rgba8_with_mips(
                device,
                queue,
                tex_hash,
                diffuse_img.width,
                diffuse_img.height,
                &diffuse_img.rgba,
            );
        }
        Some(tex_hash)
    }

    fn load_first_tga(
        &mut self,
        vfs: &VirtualFileSystem,
        candidates: &[String],
    ) -> Option<(String, DecodedImage)> {
        for candidate_path in candidates {
            let path_hash = hash_gbk_path(candidate_path);
            if self.missing_textures.contains(&path_hash) {
                continue;
            }
            if let Some(img) = read_vfs_gbk(vfs, candidate_path)
                .ok()
                .and_then(|bytes| decode_tga(&bytes).ok())
                .filter(|img| img.width > 0 && img.height > 0 && !img.rgba.is_empty())
            {
                return Some((candidate_path.clone(), img));
            }
            self.missing_textures.insert(path_hash);
        }
        None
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

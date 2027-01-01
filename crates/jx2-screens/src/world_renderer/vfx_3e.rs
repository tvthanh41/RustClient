use super::vfx_math::*;
use super::*;
use jx2_render::EffectEmitterDef;

pub(super) const MIN_MISSILE_SPRITE_DIM_PX: f32 = 24.0;
// Offset above 32-bit entity dw_ids so additive missiles sort after entities at equal depth.
pub(super) const MISSILE_ENTITY_ID_BASE: u64 = 1 << 40;
const SKILL_EFFECT_ENTITY_ID_BASE: u64 = 2 << 40;
const DECORATE_EFFECT_ENTITY_ID_BASE: u64 = 5 << 40;
pub(super) const MISSILE_BLUR_FALLBACK_TEX_KEY: u32 = 0x7E00_0200;

struct EmitterContext<'a> {
    camera: &'a IsometricCamera,
    vfs: &'a VirtualFileSystem,
    world_mps: (i32, i32),
    height: i32,
    effective_dir: u8,
    socket_world_transform: Option<[[f32; 4]; 4]>,
    base_screen: (f32, f32),
    zoom_scale: f32,
    layer: SceneLayer,
    render_below_entity: bool,
    entity_id: u64,
    track_time_ms: f32,
    duration_ms: u32,
    looping: bool,
}

pub(crate) struct EmitterSample {
    pub(crate) pos: [f32; 3],
    pub(crate) rot_y: f32,
    pub(crate) scale_xyz: [f32; 3],
    pub(crate) color: [f32; 4],
}

pub(crate) fn sample_emitter(
    emitter: &EffectEmitterDef,
    track_time_ms: f32,
) -> Option<EmitterSample> {
    let pos_delta = sample_vec3_track(
        &emitter.tracks.pos_times,
        &emitter.tracks.pos_values,
        track_time_ms,
        [0.0, 0.0, 0.0],
    );
    let pos = [
        emitter.base_offset[0] + pos_delta[0],
        emitter.base_offset[1] + pos_delta[1],
        emitter.base_offset[2] + pos_delta[2],
    ];
    let rot_y = sample_scalar_track(
        &emitter.tracks.rotation_y_times,
        &emitter.tracks.rotation_y_values,
        track_time_ms,
        0.0,
    );
    let scale_xyz = sample_vec3_track(
        &emitter.tracks.scale_xyz_times,
        &emitter.tracks.scale_xyz_values,
        track_time_ms,
        [1.0, 1.0, 1.0],
    );
    if !scale_xyz[0].is_finite() || !scale_xyz[1].is_finite() || !scale_xyz[2].is_finite() {
        return None;
    }

    let base_color = evaluate_emitter_color(&emitter.tracks, emitter.color_bias, track_time_ms);
    if base_color[3] <= 0.0 {
        return None;
    }

    let color = if emitter.is_bright_additive() {
        [
            (base_color[0] * 2.0).clamp(0.0, 2.0),
            (base_color[1] * 2.0).clamp(0.0, 2.0),
            (base_color[2] * 2.0).clamp(0.0, 2.0),
            base_color[3],
        ]
    } else {
        base_color
    };
    Some(EmitterSample {
        pos,
        rot_y,
        scale_xyz,
        color,
    })
}

pub(crate) fn emitter_size(
    emitter: &EffectEmitterDef,
    spr_frame: Option<CachedSprFrame>,
) -> (f32, f32) {
    let raw_w = if emitter.base_size[0].is_finite() && emitter.base_size[0] > 0.0 {
        emitter.base_size[0]
    } else {
        spr_frame
            .map_or(MIN_MISSILE_SPRITE_DIM_PX, |f| f.width)
            .max(MIN_MISSILE_SPRITE_DIM_PX)
    };
    let raw_h = if emitter.base_size[1].is_finite() && emitter.base_size[1] > 0.0 {
        emitter.base_size[1]
    } else {
        spr_frame
            .map_or(MIN_MISSILE_SPRITE_DIM_PX, |f| f.height)
            .max(MIN_MISSILE_SPRITE_DIM_PX)
    };
    (raw_w, raw_h)
}

pub(crate) struct PrimitiveMeshes {
    pub(super) unit_quad_mesh: Arc<MeshFile>,
    unit_sphere_cache: HashMap<(u32, u32), Arc<MeshFile>>,
    unit_cylinder_cache: HashMap<(u32, i16, i16), Arc<MeshFile>>,
}
impl PrimitiveMeshes {
    pub(crate) fn new() -> Self {
        Self {
            unit_quad_mesh: Arc::new(build_unit_quad_mesh()),
            unit_sphere_cache: HashMap::new(),
            unit_cylinder_cache: HashMap::new(),
        }
    }
    fn cached_unit_sphere_mesh(&mut self, seg_u: u32, seg_v: u32) -> Arc<MeshFile> {
        let stacks = (if seg_u >= 3 { seg_u } else { 12 }).min(48);
        let slices = (if seg_v >= 3 { seg_v } else { 16 }).min(48);
        Arc::clone(
            self.unit_sphere_cache
                .entry((stacks, slices))
                .or_insert_with(|| Arc::new(build_unit_sphere_mesh(stacks, slices))),
        )
    }

    fn cached_unit_cylinder_mesh(
        &mut self,
        seg_u: u32,
        q_top: i16,
        q_bottom: i16,
    ) -> Arc<MeshFile> {
        let slices = (if seg_u >= 3 { seg_u } else { 16 }).min(48);
        Arc::clone(
            self.unit_cylinder_cache
                .entry((slices, q_top, q_bottom))
                .or_insert_with(|| {
                    Arc::new(build_unit_cylinder_mesh(
                        slices,
                        f32::from(q_top) / 1000.0,
                        f32::from(q_bottom) / 1000.0,
                    ))
                }),
        )
    }

    pub(crate) fn primitive_mesh(
        &mut self,
        emitter: &EffectEmitterDef,
        scale_xyz: [f32; 3],
        size: (f32, f32),
        track_time_ms: f32,
        resolve_3d_transform: impl Fn(f32, [f32; 3], [f32; 3]) -> [[f32; 4]; 4],
    ) -> Option<(Arc<MeshFile>, [[f32; 4]; 4])> {
        let (raw_w, raw_h) = size;
        match emitter.emitter_type {
            1 | 2 => {
                let hw = raw_w * 0.5 * scale_xyz[0];
                let hh = raw_h * 0.5 * scale_xyz[1];
                if scale_xyz[0].abs() <= 1e-6
                    || scale_xyz[1].abs() <= 1e-6
                    || hw.abs() <= 1e-6
                    || hh.abs() <= 1e-6
                {
                    return None;
                }
                let x_pitch = if emitter.emitter_type == 1 {
                    FRAC_PI_2
                } else {
                    0.0
                };
                let pivot = sample_vec3_track(
                    &emitter.tracks.rotation_pivot_times,
                    &emitter.tracks.rotation_pivot_values,
                    track_time_ms,
                    [0.0, 0.0, 0.0],
                );
                let world_transform = resolve_3d_transform(x_pitch, [hw, hh, 1.0], pivot);
                Some((Arc::clone(&self.unit_quad_mesh), world_transform))
            }
            3 => {
                let radius = emitter.base_size[0];
                if !radius.is_finite() || radius <= 0.0 {
                    return None;
                }
                let sx = scale_xyz[0];
                let sy = scale_xyz[1];
                let sz = scale_xyz[2];
                if sx.abs() <= 1e-6 || sy.abs() <= 1e-6 || sz.abs() <= 1e-6 {
                    return None;
                }
                let mesh = self.cached_unit_sphere_mesh(emitter.seg_u, emitter.seg_v);
                let world_transform = resolve_3d_transform(
                    0.0,
                    [radius * sx, radius * sy, radius * sz],
                    [0.0, 0.0, 0.0],
                );
                Some((mesh, world_transform))
            }
            4 => {
                let top_r = emitter.base_size[0].max(0.0) * scale_xyz[0];
                let bottom_r = emitter.base_size[1].max(0.0) * scale_xyz[1];
                let half_h = emitter.base_height.max(0.0) * 0.5 * scale_xyz[2];
                if !top_r.is_finite()
                    || !bottom_r.is_finite()
                    || !half_h.is_finite()
                    || (top_r.abs() <= 1e-6 && bottom_r.abs() <= 1e-6)
                    || (half_h.abs() <= 1e-6 && (top_r - bottom_r).abs() <= f32::EPSILON)
                {
                    return None;
                }
                let max_r = top_r.abs().max(bottom_r.abs());
                let q_top = ((top_r / max_r) * 1000.0).round().clamp(-1000.0, 1000.0) as i16;
                let q_bottom = ((bottom_r / max_r) * 1000.0).round().clamp(-1000.0, 1000.0) as i16;
                let mesh = self.cached_unit_cylinder_mesh(emitter.seg_u, q_top, q_bottom);
                let world_transform =
                    resolve_3d_transform(0.0, [max_r, half_h, max_r], [0.0, 0.0, 0.0]);
                Some((mesh, world_transform))
            }
            _ => None,
        }
    }
}
impl WorldGpuRenderer {
    /// Clones `frame.scene`, appends evaluated missile and skill `.3e`/`.spr` items, and sorts.
    pub fn compose_scene_queue(
        &mut self,
        ctx: &GraphicsContext,
        inputs: &WorldRenderInputs<'_>,
        frame: &RenderFrame,
    ) -> SceneQueue {
        let mut merged = frame.scene.clone();
        if !frame.missiles.is_empty() {
            self.append_missile_sprites(ctx, inputs, &frame.missiles, &mut merged);
        }
        if !frame.skill_effects.is_empty() {
            self.append_skill_effects(ctx, inputs, &frame.skill_effects, &mut merged);
        }
        merged.sort();
        merged
    }

    pub(super) fn append_missile_sprites(
        &mut self,
        ctx: &GraphicsContext,
        inputs: &WorldRenderInputs<'_>,
        missiles: &[MissileRenderDescriptor],
        scene: &mut SceneQueue,
    ) {
        let zoom_scale = inputs.camera.zoom_scale().max(0.01);
        for missile in missiles {
            if trim_ascii_ws(&missile.sfx_raw).is_empty() {
                continue;
            }
            let Some(fallback_color) = missile_phase_fallback_color(missile.phase) else {
                continue;
            };
            let entity_id = MISSILE_ENTITY_ID_BASE | u64::from(missile.def_id);
            let looping = missile.phase == MissilePhase::Fly;
            let resolved = inputs.vfs.and_then(|vfs| {
                self.evaluate_3e_emitter_quads(
                    ctx,
                    vfs,
                    inputs.camera,
                    &missile.sfx_raw,
                    missile.world_mps,
                    missile.height,
                    missile.dir,
                    true,
                    None,
                    false,
                    missile.elapsed_ms,
                    looping,
                    missile.crit,
                    entity_id,
                    scene,
                )
            });
            if resolved.is_some() {
                continue;
            }

            let screen = inputs.camera.world_to_screen(WorldMpsCoord::new(
                missile.world_mps.0,
                missile.world_mps.1,
                missile.height,
            ));
            let w = MIN_MISSILE_SPRITE_DIM_PX * zoom_scale;
            let h = MIN_MISSILE_SPRITE_DIM_PX * zoom_scale;
            let sort_key = calculate_isometric_sort_key(
                f64::from(missile.world_mps.1),
                f64::from(missile.height),
            );
            let depth_z = inputs.camera.project_isometric_depth(
                missile.world_mps.1 as f32,
                missile.height as f32,
                ISOMETRIC_DEPTH_RANGE,
            );
            push_centered_sprite_quad(
                scene,
                SceneLayer::WorldEntity,
                sort_key,
                entity_id,
                screen.x,
                screen.y,
                w,
                h,
                fallback_color,
                0,
                BlendMode::Additive,
                true,
                depth_z,
            );
        }
    }

    pub(super) fn append_skill_effects(
        &mut self,
        ctx: &GraphicsContext,
        inputs: &WorldRenderInputs<'_>,
        effects: &[SkillEffectRenderDescriptor],
        scene: &mut SceneQueue,
    ) {
        let Some(vfs) = inputs.vfs else {
            return;
        };
        for (idx, effect) in effects.iter().enumerate() {
            let entity_id = SKILL_EFFECT_ENTITY_ID_BASE | (idx as u64);
            let _ = self.evaluate_3e_emitter_quads(
                ctx,
                vfs,
                inputs.camera,
                &effect.raw_sfx_path,
                effect.world_mps,
                effect.height,
                effect.dir,
                effect.rotate_by_dir,
                effect.socket_world_transform,
                effect.render_below_entity,
                effect.elapsed_ms,
                effect.looping,
                effect.crit,
                entity_id,
                scene,
            );
        }
    }

    pub(super) fn append_decorate_effects(
        &mut self,
        ctx: &GraphicsContext,
        inputs: &WorldRenderInputs<'_>,
        effects: &[DecorateEffectRenderDescriptor],
        now_ms: u32,
        scene: &mut SceneQueue,
    ) {
        let Some(vfs) = inputs.vfs else {
            return;
        };
        for (idx, desc) in effects.iter().enumerate() {
            let sfx_raw = jx2_render::encode_gbk_bytes(&desc.effect_path);
            let world_mps = (
                desc.socket_world_transform[3][0].round() as i32,
                desc.socket_world_transform[3][1].round() as i32,
            );
            let height = desc.socket_world_transform[3][2].round() as i32;
            let _ = self.evaluate_3e_emitter_quads(
                ctx,
                vfs,
                inputs.camera,
                &sfx_raw,
                world_mps,
                height,
                0,
                false,
                Some(desc.socket_world_transform),
                false,
                now_ms as f32,
                true,
                false,
                DECORATE_EFFECT_ENTITY_ID_BASE | (idx as u64),
                scene,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate_3e_emitter_quads(
        &mut self,
        ctx: &GraphicsContext,
        vfs: &VirtualFileSystem,
        camera: &IsometricCamera,
        sfx_raw: &[u8],
        world_mps: (i32, i32),
        height: i32,
        dir: u8,
        rotate_by_dir: bool,
        socket_world_transform: Option<[[f32; 4]; 4]>,
        render_below_entity: bool,
        elapsed_ms: f32,
        looping: bool,
        crit: bool,
        entity_id: u64,
        scene: &mut SceneQueue,
    ) -> Option<usize> {
        let resolved_path = resolve_sfx_virtual_path(sfx_raw, crit)?;
        let path = resolved_path.as_slice();
        let zoom_scale = camera.zoom_scale().max(0.01);
        let layer = if render_below_entity {
            SceneLayer::Ground
        } else {
            SceneLayer::WorldEntity
        };
        let base_mps = socket_world_transform.map_or(
            WorldMpsCoord::new(world_mps.0, world_mps.1, height),
            |sock| {
                WorldMpsCoord::new(
                    sock[3][0].round() as i32,
                    sock[3][1].round() as i32,
                    sock[3][2].round() as i32,
                )
            },
        );
        let base_screen = camera.world_to_screen(base_mps);

        if raw_ends_with_ascii_ci(path, b".spr") {
            let spr_hash = jx2_vfs::hash_bytes(path);
            if spr_hash == 0 {
                return None;
            }
            let frame = self.resolve_spr_frame_raw(ctx, vfs, spr_hash, path, elapsed_ms)?;
            let w = frame.width.max(MIN_MISSILE_SPRITE_DIM_PX) * zoom_scale;
            let h = frame.height.max(MIN_MISSILE_SPRITE_DIM_PX) * zoom_scale;
            let sort_key =
                calculate_isometric_sort_key(f64::from(base_mps.y), f64::from(base_mps.z));
            let depth_z = camera.project_isometric_depth(
                base_mps.y as f32,
                base_mps.z as f32,
                ISOMETRIC_DEPTH_RANGE,
            );
            push_centered_sprite_quad(
                scene,
                layer,
                sort_key,
                entity_id,
                base_screen.x,
                base_screen.y,
                w,
                h,
                [1.0, 1.0, 1.0, 1.0],
                frame.tex_key,
                BlendMode::Additive,
                true,
                depth_z,
            );
            return Some(1);
        }

        if raw_ends_with_ascii_ci(path, b".3e") {
            let effect = self.resolve_3e_effect(vfs, path)?;

            if !looping && effect.duration_ms > 0 && elapsed_ms > effect.duration_ms as f32 {
                return Some(0);
            }
            let track_time_ms = evaluate_track_time_ms(elapsed_ms, effect.duration_ms, looping);
            let mut emitted = 0usize;
            let mut resolved_any_asset = false;

            let draw = EmitterContext {
                camera,
                vfs,
                world_mps,
                height,
                effective_dir: if rotate_by_dir { dir } else { 0 },
                socket_world_transform,
                base_screen: (base_screen.x, base_screen.y),
                zoom_scale,
                layer,
                render_below_entity,
                entity_id,
                track_time_ms,
                duration_ms: effect.duration_ms,
                looping,
            };
            for emitter in &effect.emitters {
                let spr_frame = emitter
                    .spr_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .and_then(|spr_path| {
                        let spr_hash = hash_gbk_path(spr_path);
                        (spr_hash != 0).then(|| {
                            self.resolve_spr_frame_gbk(
                                ctx,
                                vfs,
                                spr_hash,
                                spr_path,
                                elapsed_ms,
                                emitter.tex_fps,
                                emitter.tex_loop,
                                effect.duration_ms,
                            )
                        })?
                    });

                if spr_frame.is_some() {
                    resolved_any_asset = true;
                } else if emitter.emitter_type != 6 {
                    continue;
                }

                if self.emit_3e_item(&draw, emitter, spr_frame, scene) {
                    resolved_any_asset = true;
                    emitted += 1;
                }
            }

            return resolved_any_asset.then_some(emitted);
        }

        self.note_missing_texture(
            jx2_vfs::hash_bytes(path),
            "unsupported missile sfx extension",
        );
        None
    }

    fn emit_3e_item(
        &mut self,
        draw: &EmitterContext<'_>,
        emitter: &EffectEmitterDef,
        spr_frame: Option<CachedSprFrame>,
        scene: &mut SceneQueue,
    ) -> bool {
        let EmitterContext {
            camera,
            vfs,
            world_mps,
            height,
            effective_dir,
            socket_world_transform,
            base_screen,
            zoom_scale,
            layer,
            render_below_entity,
            entity_id,
            track_time_ms,
            duration_ms,
            looping,
        } = *draw;
        let Some(EmitterSample {
            pos,
            rot_y,
            scale_xyz,
            color,
        }) = sample_emitter(emitter, track_time_ms)
        else {
            return false;
        };
        let blend_mode = emitter.blend_mode();
        // Ground-layer emitters (`SFXPos == 0`) must stay in pass 1 so `WorldEntity` occludes them.
        let depth_test = render_below_entity || emitter.depth_test_enabled();
        let tex_key = spr_frame.map(|f| f.tex_key);
        let sort_key_from_transform = |m: &[[f32; 4]; 4]| {
            calculate_isometric_sort_key(f64::from(m[3][1]), f64::from(m[3][2]))
        };
        let resolve_3d_transform = |x_pitch: f32,
                                    scale: [f32; 3],
                                    pivot: [f32; 3]|
         -> [[f32; 4]; 4] {
            if let Some(sock) = socket_world_transform {
                build_3e_socket_world_transform_with_pivot(sock, pos, rot_y, x_pitch, scale, pivot)
            } else {
                build_3e_world_transform_with_pivot(
                    world_mps,
                    height,
                    effective_dir,
                    pos,
                    rot_y,
                    x_pitch,
                    scale,
                    pivot,
                )
            }
        };

        let (raw_w, raw_h) = emitter_size(emitter, spr_frame);
        match emitter.emitter_type {
            1..=4 => {
                let Some((mesh, world_transform)) = self.primitives.primitive_mesh(
                    emitter,
                    scale_xyz,
                    (raw_w, raw_h),
                    track_time_ms,
                    resolve_3d_transform,
                ) else {
                    return false;
                };
                let sort_key = sort_key_from_transform(&world_transform);
                scene.push_vfx_mesh(
                    layer,
                    sort_key,
                    entity_id,
                    mesh,
                    empty_pose(),
                    tex_key,
                    world_transform,
                    blend_mode,
                    color,
                    depth_test,
                );
            }
            5 => {
                let Some(frame) = spr_frame else {
                    return false;
                };
                let w = raw_w * scale_xyz[0] * zoom_scale;
                let h = raw_h * scale_xyz[1] * zoom_scale;
                if scale_xyz[0].abs() <= 1e-6
                    || scale_xyz[1].abs() <= 1e-6
                    || w.abs() <= 1e-6
                    || h.abs() <= 1e-6
                {
                    return false;
                }
                let cx = base_screen.0 + pos[0] * zoom_scale;
                let cy = base_screen.1 + (-pos[2] * 0.5 - pos[1]) * zoom_scale;
                let (sprite_world_y, sprite_world_z) = if let Some(sock) = socket_world_transform {
                    (sock[3][1] - pos[2], sock[3][2] + pos[1])
                } else {
                    (world_mps.1 as f32 - pos[2], height as f32 + pos[1])
                };
                let sort_key = calculate_isometric_sort_key(
                    f64::from(sprite_world_y),
                    f64::from(sprite_world_z),
                );
                let depth_z = camera.project_isometric_depth(
                    sprite_world_y,
                    sprite_world_z,
                    ISOMETRIC_DEPTH_RANGE,
                );
                push_centered_sprite_quad(
                    scene,
                    layer,
                    sort_key,
                    entity_id,
                    cx,
                    cy,
                    w,
                    h,
                    color,
                    frame.tex_key,
                    blend_mode,
                    depth_test,
                    depth_z,
                );
            }
            6 => {
                let Some(mesh_path) = emitter
                    .mesh_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                else {
                    return false;
                };
                let sx = scale_xyz[0];
                let sy = scale_xyz[1];
                if sx.abs() <= 1e-6 || sy.abs() <= 1e-6 {
                    return false;
                }
                let ani_path = emitter
                    .ani_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|p| !p.is_empty());
                let Some(evaluated) = self.resolve_type6_mesh(
                    vfs,
                    mesh_path,
                    ani_path,
                    track_time_ms,
                    duration_ms,
                    looping,
                ) else {
                    return false;
                };
                // See docs/evidence/skill-animation-and-3e-sfx-rendering.md (Addendum 2026-12-11, `0x10036724`).
                let world_transform = resolve_3d_transform(0.0, [sx, sy, sx], [0.0, 0.0, 0.0]);
                let sort_key = sort_key_from_transform(&world_transform);
                scene.push_vfx_morphed_mesh(
                    layer,
                    sort_key,
                    entity_id,
                    evaluated.mesh,
                    evaluated.pose,
                    evaluated.morph_overrides,
                    tex_key,
                    world_transform,
                    blend_mode,
                    color,
                    depth_test,
                );
            }
            _ => return false,
        }
        true
    }

    pub(super) fn resolve_3e_effect(
        &mut self,
        vfs: &VirtualFileSystem,
        path: &[u8],
    ) -> Option<Arc<Effect3eFile>> {
        let raw_hash = jx2_vfs::hash_bytes(path);
        if raw_hash == 0 || self.missing_textures.contains(&raw_hash) {
            return None;
        }
        if let Some(cached) = self.effect_3e_cache.get(&raw_hash, self.frame_counter) {
            return Some(Arc::clone(cached));
        }
        let parsed = read_raw_vfs_bytes(vfs, path, raw_hash)
            .and_then(|bytes| Effect3eFile::parse(&bytes).ok());
        let Some(parsed) = parsed else {
            self.note_missing_texture(raw_hash, ".3e missing or parse failed");
            return None;
        };
        let arc = Arc::new(parsed);
        self.effect_3e_cache
            .insert(raw_hash, Arc::clone(&arc), self.frame_counter);
        Some(arc)
    }

    fn resolve_type6_mesh(
        &mut self,
        vfs: &VirtualFileSystem,
        mesh_path: &str,
        ani_path: Option<&str>,
        track_time_ms: f32,
        effect_duration_ms: u32,
        looping: bool,
    ) -> Option<EvaluatedType6Mesh> {
        let mesh_hash = hash_gbk_path(mesh_path);
        if mesh_hash == 0 {
            return None;
        }
        let ani_hash = ani_path.map_or(0, hash_gbk_path);
        let cache_key = (mesh_hash, ani_hash);

        if !self
            .type6_model_cache
            .contains_key(&cache_key, self.frame_counter)
        {
            let mesh = self.resolve_mesh_gbk(vfs, mesh_path)?;
            let ani = ani_path.and_then(|p| self.resolve_ani_gbk(vfs, p));
            let mut model = Model3D::new(Arc::clone(&mesh), None, ani.clone());
            if let Some(first_clip) = ani.as_ref().and_then(|a| a.clips.first()) {
                let clip_name = first_clip.name.clone();
                model.set_clip(&clip_name);
            }
            self.type6_model_cache
                .insert(cache_key, model, self.frame_counter);
        }

        let model = self
            .type6_model_cache
            .get_mut(&cache_key, self.frame_counter)?;
        Some(evaluate_type6_mesh(
            model,
            track_time_ms,
            effect_duration_ms,
            looping,
        ))
    }
}

pub(crate) fn evaluate_type6_mesh(
    model: &mut Model3D,
    track_time_ms: f32,
    effect_duration_ms: u32,
    looping: bool,
) -> EvaluatedType6Mesh {
    if let Some(first_clip) = model.anim_set.as_ref().and_then(|a| a.clips.first()) {
        let clip_dur = first_clip.total_duration_ms();
        model.set_looping(looping);
        model.elapsed_ms = if effect_duration_ms > 0 && clip_dur > 0.0 {
            (track_time_ms / (effect_duration_ms as f32)) * clip_dur
        } else {
            track_time_ms
        };

        if let Some(morph_overrides) = model.evaluate_morph_overrides() {
            return EvaluatedType6Mesh {
                mesh: Arc::clone(&model.mesh),
                pose: empty_pose(),
                morph_overrides,
            };
        }
    }

    let pose = model.evaluate_pose();
    EvaluatedType6Mesh {
        mesh: Arc::clone(&model.mesh),
        pose,
        morph_overrides: Vec::new(),
    }
}

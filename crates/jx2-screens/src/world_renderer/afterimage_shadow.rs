use super::vfx_3e::*;
use super::vfx_math::*;
use super::*;

const SHADOW_ENTITY_ID_BASE: u64 = 3 << 40;
pub(super) const SHADOW_TEX_KEY_BASE: u32 = 0x7E00_0000;

impl WorldGpuRenderer {
    pub(super) fn append_entity_shadows(
        &mut self,
        ctx: &GraphicsContext,
        camera: &IsometricCamera,
        vfs: Option<&Arc<VirtualFileSystem>>,
        shadows: &[EntityShadowDescriptor],
        scene: &mut SceneQueue,
    ) {
        let zoom_scale = camera.zoom_scale().max(0.01);
        for sh in shadows {
            let cfg = &sh.config;
            if cfg.shadow_type == 0 {
                continue;
            }
            let tex_key = self.ensure_shadow_texture(ctx, vfs, sh.shadow_size, cfg);
            let color = [
                f32::from(cfg.color[1]) / 255.0,
                f32::from(cfg.color[2]) / 255.0,
                f32::from(cfg.color[3]) / 255.0,
                f32::from(cfg.color[0]) / 255.0,
            ];
            let entity_id = SHADOW_ENTITY_ID_BASE | u64::from(sh.entity_dw_id);
            if cfg.rotation.abs() > 1e-4 {
                let world_transform = build_3e_world_transform_with_pivot(
                    sh.world_mps,
                    sh.map_z,
                    0,
                    [0.0; 3],
                    cfg.rotation.to_radians(),
                    FRAC_PI_2,
                    [cfg.size * 0.5, cfg.size * 0.5, 1.0],
                    [0.0; 3],
                );
                scene.push_vfx_mesh(
                    SceneLayer::Ground,
                    sh.sort_key,
                    entity_id,
                    Arc::clone(&self.primitives.unit_quad_mesh),
                    empty_pose(),
                    Some(tex_key),
                    world_transform,
                    BlendMode::AlphaBlend,
                    color,
                    true,
                );
            } else {
                let screen = camera.world_to_screen(WorldMpsCoord::new(
                    sh.world_mps.0,
                    sh.world_mps.1,
                    sh.map_z,
                ));
                let w = cfg.size * zoom_scale;
                let h = cfg.size * 0.5 * zoom_scale;
                let depth_z = camera.project_isometric_depth(
                    sh.world_mps.1 as f32,
                    sh.map_z as f32,
                    ISOMETRIC_DEPTH_RANGE,
                );
                push_centered_sprite_quad(
                    scene,
                    SceneLayer::Ground,
                    sh.sort_key,
                    entity_id,
                    screen.x,
                    screen.y,
                    w,
                    h,
                    color,
                    tex_key,
                    BlendMode::AlphaBlend,
                    true,
                    depth_z,
                );
            }
        }
    }

    pub(super) fn ensure_shadow_texture(
        &mut self,
        ctx: &GraphicsContext,
        vfs: Option<&Arc<VirtualFileSystem>>,
        shadow_size: u32,
        cfg: &ShadowConfig,
    ) -> u32 {
        let default_path = ShadowConfig::default_for_size(shadow_size)
            .map(|d| d.file_name)
            .unwrap_or_default();
        let tex_key = if cfg.file_name.trim().is_empty()
            || cfg.file_name.eq_ignore_ascii_case(&default_path)
        {
            SHADOW_TEX_KEY_BASE | shadow_size
        } else {
            SHADOW_TEX_KEY_BASE | (hash_gbk_path(&cfg.file_name) & 0x00FF_FFFF)
        };
        if self.tex_cache.get_view(tex_key).is_none() {
            let lower = cfg.file_name.to_ascii_lowercase();
            let decoded: Option<(u32, u32, Vec<u8>)> = vfs
                .and_then(|fs| read_vfs_gbk(fs, &cfg.file_name).ok())
                .and_then(|bytes| {
                    if lower.ends_with(".png") {
                        jx2_render::decode_png(&bytes)
                            .ok()
                            .map(|i| (i.width, i.height, i.rgba))
                    } else if lower.ends_with(".tga") {
                        decode_tga(&bytes).ok().map(|i| (i.width, i.height, i.rgba))
                    } else if lower.ends_with(".spr") {
                        SprFile::parse(&bytes)
                            .ok()
                            .and_then(|s| s.decode_frame(0).ok())
                            .map(|f| (u32::from(f.width), u32::from(f.height), f.rgba))
                    } else {
                        None
                    }
                })
                .filter(|(w, h, rgba)| *w > 0 && *h > 0 && !rgba.is_empty());
            if let Some((w, h, rgba)) = decoded {
                self.tex_cache
                    .upload_rgba8(ctx.device(), ctx.queue(), tex_key, w, h, &rgba);
            } else {
                const DIM: u32 = 32;
                let rgba = build_radial_shadow_rgba8(DIM);
                self.tex_cache
                    .upload_rgba8(ctx.device(), ctx.queue(), tex_key, DIM, DIM, &rgba);
            }
        }
        tex_key
    }

    pub(super) fn append_entity_afterimages(
        &mut self,
        main_scene: &SceneQueue,
        targets: &[AfterimageTargetDescriptor],
        now_ms: u32,
        vfx_scene: &mut SceneQueue,
    ) {
        let active_ids: HashSet<u32> = targets.iter().map(|t| t.entity_dw_id).collect();
        self.entity_afterimages
            .retain(|dw_id, _| active_ids.contains(dw_id));

        let now_f32 = now_ms as f32;
        for target in targets {
            let entity_id_u64 = u64::from(target.entity_dw_id);
            let meshes: Vec<SceneMeshItem> = main_scene
                .items()
                .iter()
                .filter(|entry| entry.entity_id == entity_id_u64)
                .filter_map(|entry| match &entry.item {
                    SceneItem::Mesh(m) => Some(m.clone()),
                    SceneItem::Sprite(_) => None,
                })
                .collect();
            let trail = self
                .entity_afterimages
                .entry(target.entity_dw_id)
                .or_insert_with(|| {
                    AfterimageTrail::new(target.blur_num as usize, target.blur_interval_ms as f32)
                });
            trail.max_snapshots = (target.blur_num as usize).max(1);
            trail.interval_ms = (target.blur_interval_ms as f32).max(1.0);
            if !meshes.is_empty() {
                trail.push_snapshot(meshes, now_f32);
            }
            let lifetime_ms = (trail.max_snapshots as f32) * trail.interval_ms * 1.5;
            trail.update(now_f32, lifetime_ms);

            for (snapshot_meshes, alpha) in trail.iter_with_alpha() {
                for mesh in snapshot_meshes {
                    let mut ghost = mesh.clone();
                    ghost.blend_mode = BlendMode::AlphaBlend;
                    ghost.tint = [1.0, 1.0, 1.0, alpha];
                    let sort_key = calculate_isometric_sort_key(
                        f64::from(ghost.world_transform[3][1]) - 0.5,
                        f64::from(ghost.world_transform[3][2]),
                    );
                    vfx_scene.push(
                        SceneLayer::WorldEntity,
                        sort_key,
                        entity_id_u64,
                        SceneItem::Mesh(ghost),
                    );
                }
            }
        }
    }

    fn resolve_missile_afterimage_layers(
        &mut self,
        ctx: &GraphicsContext,
        vfs: Option<&Arc<VirtualFileSystem>>,
        sfx_raw: &[u8],
        elapsed_ms: f32,
    ) -> Vec<(u32, f32, f32, BlendMode)> {
        if let Some((vfs, resolved_path)) =
            vfs.and_then(|fs| resolve_sfx_virtual_path(sfx_raw, false).map(|p| (fs, p)))
        {
            let path = resolved_path.as_slice();
            if raw_ends_with_ascii_ci(path, b".spr") {
                let spr_hash = jx2_vfs::hash_bytes(path);
                if spr_hash != 0 {
                    if let Some(frame) =
                        self.resolve_spr_frame_raw(ctx, vfs, spr_hash, path, elapsed_ms)
                    {
                        return vec![(
                            frame.tex_key,
                            frame.width.max(MIN_MISSILE_SPRITE_DIM_PX),
                            frame.height.max(MIN_MISSILE_SPRITE_DIM_PX),
                            BlendMode::AlphaBlend,
                        )];
                    }
                }
            } else if raw_ends_with_ascii_ci(path, b".3e") {
                if let Some(effect) = self.resolve_3e_effect(vfs, path) {
                    let mut layers = Vec::new();
                    for emitter in &effect.emitters {
                        let Some(spr_path) = emitter
                            .spr_path
                            .as_deref()
                            .map(str::trim)
                            .filter(|p| !p.is_empty())
                        else {
                            continue;
                        };
                        let spr_hash = hash_gbk_path(spr_path);
                        if spr_hash == 0 {
                            continue;
                        }
                        if let Some(frame) = self.resolve_spr_frame_gbk(
                            ctx,
                            vfs,
                            spr_hash,
                            spr_path,
                            elapsed_ms,
                            emitter.tex_fps,
                            emitter.tex_loop,
                            effect.duration_ms,
                        ) {
                            let w =
                                if emitter.base_size[0].is_finite() && emitter.base_size[0] > 0.0 {
                                    emitter.base_size[0]
                                } else {
                                    frame.width.max(MIN_MISSILE_SPRITE_DIM_PX)
                                };
                            let h =
                                if emitter.base_size[1].is_finite() && emitter.base_size[1] > 0.0 {
                                    emitter.base_size[1]
                                } else {
                                    frame.height.max(MIN_MISSILE_SPRITE_DIM_PX)
                                };
                            layers.push((frame.tex_key, w, h, emitter.blend_mode()));
                        }
                    }
                    if !layers.is_empty() {
                        return layers;
                    }
                }
            }
        }

        if self
            .tex_cache
            .get_view(MISSILE_BLUR_FALLBACK_TEX_KEY)
            .is_none()
        {
            const DIM: u32 = 32;
            let rgba = build_radial_shadow_rgba8(DIM);
            self.tex_cache.upload_rgba8(
                ctx.device(),
                ctx.queue(),
                MISSILE_BLUR_FALLBACK_TEX_KEY,
                DIM,
                DIM,
                &rgba,
            );
        }
        vec![(
            MISSILE_BLUR_FALLBACK_TEX_KEY,
            MIN_MISSILE_SPRITE_DIM_PX,
            MIN_MISSILE_SPRITE_DIM_PX,
            BlendMode::AlphaBlend,
        )]
    }

    pub(super) fn append_missile_afterimages(
        &mut self,
        ctx: &GraphicsContext,
        camera: &IsometricCamera,
        vfs: Option<&Arc<VirtualFileSystem>>,
        blurs: &[MissileBlurDescriptor],
        now_ms: u32,
        vfx_scene: &mut SceneQueue,
    ) {
        let mut trails = std::mem::take(&mut self.missile_afterimages);
        let active_keys: HashSet<MissileKey> = blurs.iter().map(|b| b.missile_key).collect();
        trails.retain(|key, _| active_keys.contains(key));

        let now_f32 = now_ms as f32;
        let zoom_scale = camera.zoom_scale().max(0.01);
        for blur in blurs {
            let trail = trails.entry(blur.missile_key).or_insert_with(|| {
                AfterimageTrail::new(blur.blur_num as usize, blur.blur_interval_ms as f32)
            });
            trail.max_snapshots = (blur.blur_num as usize).max(1);
            trail.interval_ms = (blur.blur_interval_ms as f32).max(1.0);
            trail.push_snapshot(blur.clone(), now_f32);
            let lifetime_ms = (trail.max_snapshots as f32) * trail.interval_ms * 1.5;
            trail.update(now_f32, lifetime_ms);

            let entity_id = MISSILE_ENTITY_ID_BASE | u64::from(blur.def_id);
            for (snap, alpha) in trail.iter_with_alpha() {
                let layers = self.resolve_missile_afterimage_layers(
                    ctx,
                    vfs,
                    &snap.sfx_raw,
                    snap.elapsed_ms,
                );
                let screen = camera.world_to_screen(WorldMpsCoord::new(
                    snap.world_mps.0,
                    snap.world_mps.1,
                    snap.height,
                ));
                let sort_key = calculate_isometric_sort_key(
                    f64::from(snap.world_mps.1) - 0.5,
                    f64::from(snap.height),
                );
                let depth_z = camera.project_isometric_depth(
                    snap.world_mps.1 as f32,
                    snap.height as f32,
                    ISOMETRIC_DEPTH_RANGE,
                );
                for (tex_key, base_w, base_h, blend_mode) in layers {
                    let w = base_w * 0.75 * zoom_scale;
                    let h = base_h * 0.75 * zoom_scale;
                    push_centered_sprite_quad(
                        vfx_scene,
                        SceneLayer::WorldEntity,
                        sort_key,
                        entity_id,
                        screen.x,
                        screen.y,
                        w,
                        h,
                        [1.0, 1.0, 1.0, alpha],
                        tex_key,
                        blend_mode,
                        true,
                        depth_z,
                    );
                }
            }
        }
        self.missile_afterimages = trails;
    }
}

fn build_radial_shadow_rgba8(dim: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((dim * dim * 4) as usize);
    let half = (dim as f32 - 1.0) * 0.5;
    for y in 0..dim {
        let dy = (y as f32 - half) / half.max(1.0);
        for x in 0..dim {
            let dx = (x as f32 - half) / half.max(1.0);
            let dist = (dx * dx + dy * dy).sqrt();
            let alpha = (1.0 - dist).clamp(0.0, 1.0);
            let a_u8 = (alpha * alpha * 255.0).round() as u8;
            out.extend_from_slice(&[255, 255, 255, a_u8]);
        }
    }
    out
}

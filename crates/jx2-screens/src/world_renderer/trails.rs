use super::*;

pub(super) struct ActiveBladeTrailState {
    pub(super) cast_seq: u32,
    pub(super) trail: BladeTrail,
    pub(super) texture_key: Option<u32>,
    pub(super) screen_blend: bool,
}

fn sample_blade_binary_frame(bin: &BladeBinaryFile, elapsed_ms: f32) -> Option<&BladeBinaryFrame> {
    if bin.frames.is_empty() {
        return None;
    }
    if bin.frames.last().map_or(0, |f| f.time_or_flag) > 0 {
        bin.frames
            .iter()
            .rfind(|f| (f.time_or_flag as f32) <= elapsed_ms)
            .or_else(|| bin.frames.first())
    } else {
        let idx = ((elapsed_ms.max(0.0) / DEFAULT_TICK_MS).floor() as usize) % bin.frames.len();
        Some(&bin.frames[idx])
    }
}

fn transform_row_vec3(v: [f32; 3], m: &[[f32; 4]; 4]) -> [f32; 3] {
    [
        v[0] * m[0][0] + v[1] * m[1][0] + v[2] * m[2][0] + m[3][0],
        v[0] * m[0][1] + v[1] * m[1][1] + v[2] * m[2][1] + m[3][1],
        v[0] * m[0][2] + v[1] * m[1][2] + v[2] * m[2][2] + m[3][2],
    ]
}

impl WorldGpuRenderer {
    pub(super) fn update_blade_trails(
        &mut self,
        ctx: &GraphicsContext,
        vfs: Option<&Arc<VirtualFileSystem>>,
        descs: &[BladeTrailRenderDescriptor],
        now_ms: u32,
    ) {
        self.trail_vertices_scratch.clear();
        self.trail_batches_scratch.clear();
        if descs.is_empty() && self.active_blade_trails.is_empty() {
            return;
        }
        let now_f32 = now_ms as f32;
        for desc in descs {
            let config = self.resolve_blade_config(vfs, &desc.blade);
            let blade_binary = self.resolve_blade_binary(vfs, &desc.blade_ani, &desc.blade);
            let texture_key = self.resolve_blade_mtl_texture(
                ctx,
                vfs,
                &desc.blade_mtl,
                &config.texture_path,
                desc.elapsed_ms,
            );
            let slots: [(u8, Option<[[f32; 4]; 4]>); 2] = match desc.weapon_hand_mode {
                1 => [(1, desc.socket_hl), (0, None)],
                2 => [(0, desc.socket_hr), (1, desc.socket_hl)],
                _ => [(0, desc.socket_hr), (1, None)],
            };
            for (slot, sock_opt) in slots {
                let Some(sock) = sock_opt else {
                    continue;
                };
                let key = (desc.entity_dw_id, slot);
                let entry =
                    self.active_blade_trails
                        .entry(key)
                        .or_insert_with(|| ActiveBladeTrailState {
                            cast_seq: desc.cast_seq,
                            trail: BladeTrail::new(config.clone()),
                            texture_key,
                            screen_blend: desc.screen_blend,
                        });
                if entry.cast_seq != desc.cast_seq {
                    entry.cast_seq = desc.cast_seq;
                    entry.trail.clear();
                    entry.trail.config = config.clone();
                }
                entry.texture_key = texture_key;
                entry.screen_blend = desc.screen_blend;

                let (base_pos, tip_pos) = if let Some(frame) = blade_binary
                    .as_deref()
                    .and_then(|b| sample_blade_binary_frame(b, desc.elapsed_ms))
                {
                    (
                        transform_row_vec3(frame.base, &sock),
                        transform_row_vec3(frame.tip, &sock),
                    )
                } else {
                    (
                        [sock[3][0], sock[3][1], sock[3][2]],
                        [
                            sock[3][0] + sock[0][0] * 75.0,
                            sock[3][1] + sock[0][1] * 75.0,
                            sock[3][2] + sock[0][2] * 75.0,
                        ],
                    )
                };
                entry.trail.push_sample(tip_pos, base_pos, now_f32);
            }
        }

        self.active_blade_trails.retain(|_, state| {
            state.trail.update(now_f32);
            !state.trail.samples().is_empty()
        });
        for state in self.active_blade_trails.values() {
            let verts = state.trail.generate_ribbon_mesh(now_f32);
            if verts.is_empty() {
                continue;
            }
            let start = self.trail_vertices_scratch.len();
            self.trail_vertices_scratch.extend(verts);
            let end = self.trail_vertices_scratch.len();
            self.trail_batches_scratch
                .push((start..end, state.texture_key, state.screen_blend));
        }
    }

    fn resolve_blade_binary(
        &mut self,
        vfs: Option<&Arc<VirtualFileSystem>>,
        blade_ani: &str,
        blade_fallback: &str,
    ) -> Option<Arc<BladeBinaryFile>> {
        let vfs = vfs?;
        if let Some(vpath) = resolve_blade_ani_path(blade_ani) {
            if let Some(bin) = self.load_blade_binary_cached(vfs, &vpath) {
                if !bin.frames.is_empty() {
                    return Some(bin);
                }
            }
        }
        let vpath = resolve_blade_path(blade_fallback)?;
        let bin = self.load_blade_binary_cached(vfs, &vpath)?;
        (!bin.frames.is_empty()).then_some(bin)
    }

    fn load_blade_binary_cached(
        &mut self,
        vfs: &VirtualFileSystem,
        vpath: &str,
    ) -> Option<Arc<BladeBinaryFile>> {
        let hash = hash_gbk_path(vpath);
        if let Some(cached) = self.blade_binary_cache.get(&hash, self.frame_counter) {
            return cached.clone();
        }
        let parsed = read_vfs_gbk(vfs, vpath).ok().and_then(|bytes| {
            if bytes.len() < 4
                || u32::from_le_bytes(bytes[..4].try_into().ok()?) != BLADE_BINARY_MAGIC
            {
                return None;
            }
            BladeBinaryFile::parse(&bytes).ok().map(Arc::new)
        });
        self.blade_binary_cache
            .insert(hash, parsed.clone(), self.frame_counter);
        parsed
    }

    fn resolve_blade_mtl_texture(
        &mut self,
        ctx: &GraphicsContext,
        vfs: Option<&Arc<VirtualFileSystem>>,
        blade_mtl: &str,
        config_texture_path: &str,
        elapsed_ms: f32,
    ) -> Option<u32> {
        let vfs = vfs?;
        let raw = if !blade_mtl.trim().is_empty() {
            blade_mtl
        } else {
            config_texture_path
        };
        let vpath = resolve_blade_mtl_path(raw)?;
        let hash = hash_gbk_path(&vpath);
        if let Some(cached) = self.blade_mtl_tex_cache.get(&hash, self.frame_counter) {
            match *cached {
                Some(key) if self.tex_cache.get_view(key).is_some() => return Some(key),
                None => return None,
                Some(_) => {}
            }
        }
        let lower = vpath.to_ascii_lowercase();
        let resolved = if lower.ends_with(".mtl") {
            let bytes = read_vfs_gbk(vfs, &vpath).ok();
            let mtl = bytes.as_deref().and_then(|b| MaterialFile::parse(b).ok());
            mtl.as_ref()
                .and_then(|m| m.subsets.first())
                .and_then(|subset| resolve_subset_texture_paths(vfs, &vpath, subset))
                .and_then(|(diffuse_path, opacity_path)| {
                    let tex_key = subset_texture_cache_key(&diffuse_path, opacity_path.as_deref());
                    if self.tex_cache.get_view(tex_key).is_none() {
                        let img = decode_subset_texture_rgba(
                            vfs,
                            &diffuse_path,
                            opacity_path.as_deref(),
                        )?;
                        self.tex_cache.upload_rgba8_with_mips(
                            ctx.device(),
                            ctx.queue(),
                            tex_key,
                            img.width,
                            img.height,
                            &img.rgba,
                        );
                    }
                    Some(tex_key)
                })
        } else if lower.ends_with(".tga") {
            if self.tex_cache.get_view(hash).is_some() {
                Some(hash)
            } else {
                read_vfs_gbk(vfs, &vpath)
                    .ok()
                    .and_then(|bytes| decode_tga(&bytes).ok())
                    .filter(|img| img.width > 0 && img.height > 0 && !img.rgba.is_empty())
                    .map(|img| {
                        self.tex_cache.upload_rgba8_with_mips(
                            ctx.device(),
                            ctx.queue(),
                            hash,
                            img.width,
                            img.height,
                            &img.rgba,
                        );
                        hash
                    })
            }
        } else if lower.ends_with(".spr") {
            self.resolve_spr_frame_gbk(ctx, vfs, hash, &vpath, elapsed_ms, 0.0, 0, 0)
                .map(|frame| frame.tex_key)
        } else {
            None
        };
        self.blade_mtl_tex_cache
            .insert(hash, resolved, self.frame_counter);
        resolved
    }

    fn resolve_blade_config(
        &mut self,
        vfs: Option<&Arc<VirtualFileSystem>>,
        blade_raw: &str,
    ) -> BladeTrailConfig {
        let Some(vpath) = resolve_blade_path(blade_raw) else {
            return BladeTrailConfig::default();
        };
        let hash = hash_gbk_path(&vpath);
        if let Some(cached) = self.blade_config_cache.get(&hash, self.frame_counter) {
            return cached.clone();
        }
        let cfg = vfs
            .and_then(|fs| read_vfs_gbk(fs, &vpath).ok())
            .and_then(|bytes| BladeTrailConfig::parse_ini(&bytes).ok())
            .unwrap_or_default();
        self.blade_config_cache
            .insert(hash, cfg.clone(), self.frame_counter);
        cfg
    }
}

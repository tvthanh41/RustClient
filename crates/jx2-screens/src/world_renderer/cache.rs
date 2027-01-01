use super::vfx_math::*;
use super::*;

pub(super) const VFX_CACHE_CAP: usize = 256;
pub(super) const SPR_FRAME_CACHE_CAP: usize = 1024;
pub(super) const TEX_CACHE_CAP: usize = 1024;
/// Default maximum number of distinct uncached entity textures decoded and uploaded per frame.
pub const DEFAULT_ENTITY_TEX_LOAD_BUDGET_PER_FRAME: usize = 8;

#[derive(Debug, Clone, Copy)]
pub(crate) struct CachedSprFrame {
    pub(crate) tex_key: u32,
    pub(crate) width: f32,
    pub(crate) height: f32,
}

struct LruEntry<V> {
    value: V,
    last_used_frame: u64,
}

pub(super) struct LruCacheMap<K, V> {
    entries: HashMap<K, LruEntry<V>>,
    capacity: usize,
}

impl<K: Eq + std::hash::Hash, V> LruCacheMap<K, V> {
    pub(super) fn new(capacity: usize) -> Self {
        Self {
            entries: HashMap::new(),
            capacity: capacity.max(1),
        }
    }

    pub(super) fn get(&mut self, key: &K, frame: u64) -> Option<&V> {
        let entry = self.entries.get_mut(key)?;
        entry.last_used_frame = frame;
        Some(&entry.value)
    }

    pub(super) fn get_mut(&mut self, key: &K, frame: u64) -> Option<&mut V> {
        let entry = self.entries.get_mut(key)?;
        entry.last_used_frame = frame;
        Some(&mut entry.value)
    }

    pub(super) fn contains_key(&mut self, key: &K, frame: u64) -> bool {
        if let Some(entry) = self.entries.get_mut(key) {
            entry.last_used_frame = frame;
            true
        } else {
            false
        }
    }

    pub(super) fn insert(&mut self, key: K, value: V, frame: u64)
    where
        K: Clone,
    {
        if !self.entries.contains_key(&key) && self.entries.len() >= self.capacity {
            if let Some(evict_key) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used_frame)
                .map(|(k, _)| k.clone())
            {
                self.entries.remove(&evict_key);
            }
        }
        self.entries.insert(
            key,
            LruEntry {
                value,
                last_used_frame: frame,
            },
        );
    }

    pub(super) fn evict_unused_before(&mut self, min_frame: u64) {
        self.entries
            .retain(|_, entry| entry.last_used_frame >= min_frame);
    }

    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }
}

/// Snapshot of `WorldGpuRenderer` CPU/GPU cache entry counts for eviction tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldCacheStatsForTest {
    pub tex_cache_len: usize,
    pub missing_textures_len: usize,
    pub entity_tex_load_attempts: u64,
    pub effect_3e_len: usize,
    pub spr_len: usize,
    pub spr_frame_len: usize,
    pub mesh_len: usize,
    pub ani_len: usize,
    pub type6_model_len: usize,
}

#[inline]
fn cmp_entity_tex_priority(a: (f64, u64, usize), b: (f64, u64, usize)) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0)
        .then_with(|| a.1.cmp(&b.1))
        .then_with(|| a.2.cmp(&b.2))
}

impl WorldGpuRenderer {
    pub(super) fn note_missing_texture(&mut self, hash: u32, why: &'static str) {
        if self.missing_textures.insert(hash) {
            tracing::warn!(
                texture_hash = format_args!("{hash:#010x}"),
                why,
                "texture fallback"
            );
        }
    }

    pub(super) fn upload_entity_textures(
        &mut self,
        ctx: &GraphicsContext,
        inputs: &WorldRenderInputs<'_>,
        frame: &RenderFrame,
    ) {
        if let Some(vfs) = inputs.vfs {
            let focus_x = f64::from(inputs.camera.focus_x);
            let focus_y = f64::from(inputs.camera.focus_y);
            self.pending_entity_tex_map.clear();
            self.pending_entity_tex_sorted.clear();
            let mut seen_seq = 0usize;

            for entry in frame.scene.items() {
                let SceneItem::Mesh(mesh_item) = &entry.item else {
                    continue;
                };
                let dx = f64::from(mesh_item.world_transform[3][0]) - focus_x;
                let dy = f64::from(mesh_item.world_transform[3][1]) - focus_y;
                let raw_dist_sq = dx * dx + dy * dy;
                let dist_sq = if raw_dist_sq.is_finite() {
                    raw_dist_sq
                } else {
                    f64::INFINITY
                };
                let needs_fallback = mesh_item.subset_texture_hashes.is_empty()
                    || mesh_item.subset_texture_hashes.iter().any(Option::is_none)
                    || mesh_item.mesh.subsets.len() > mesh_item.subset_texture_hashes.len()
                    || mesh_item
                        .material
                        .as_ref()
                        .is_some_and(|m| m.subsets.len() > mesh_item.subset_texture_hashes.len());
                let fallback = if needs_fallback {
                    mesh_item.texture_hash
                } else {
                    None
                };
                for hash in mesh_item
                    .subset_texture_hashes
                    .iter()
                    .copied()
                    .flatten()
                    .chain(fallback)
                {
                    if self.tex_cache.get_view(hash).is_some()
                        || self.missing_textures.contains(&hash)
                    {
                        continue;
                    }
                    let prio = (dist_sq, entry.insert_order, seen_seq);
                    seen_seq += 1;
                    self.pending_entity_tex_map
                        .entry(hash)
                        .and_modify(|best| {
                            if cmp_entity_tex_priority(prio, *best).is_lt() {
                                *best = prio;
                            }
                        })
                        .or_insert(prio);
                }
            }

            if !self.pending_entity_tex_map.is_empty() {
                self.pending_entity_tex_sorted
                    .extend(self.pending_entity_tex_map.drain().map(
                        |(hash, (dist_sq, insert_order, seq))| (dist_sq, insert_order, seq, hash),
                    ));
                self.pending_entity_tex_sorted.sort_by(|a, b| {
                    cmp_entity_tex_priority((a.0, a.1, a.2), (b.0, b.1, b.2))
                        .then_with(|| a.3.cmp(&b.3))
                });

                let attempt_count = self
                    .pending_entity_tex_sorted
                    .len()
                    .min(self.entity_texture_load_budget);
                for idx in 0..attempt_count {
                    let hash = self.pending_entity_tex_sorted[idx].3;
                    self.entity_tex_load_attempts_total += 1;
                    let uploaded = inputs
                        .sim
                        .resolved_texture_source(hash)
                        .and_then(|(diffuse_path, opacity_path)| {
                            decode_subset_texture_rgba(vfs, diffuse_path, opacity_path)
                        })
                        .is_some_and(|img| {
                            self.tex_cache.upload_rgba8_with_mips(
                                ctx.device(),
                                ctx.queue(),
                                hash,
                                img.width,
                                img.height,
                                &img.rgba,
                            );
                            true
                        });
                    if !uploaded {
                        self.note_missing_texture(hash, "entity texture missing or undecodable");
                    }
                }
            }
        }
    }

    pub(super) fn resolve_spr_frame_raw(
        &mut self,
        ctx: &GraphicsContext,
        vfs: &VirtualFileSystem,
        spr_hash: u32,
        raw_path: &[u8],
        elapsed_ms: f32,
    ) -> Option<CachedSprFrame> {
        if !self.spr_cache.contains_key(&spr_hash, self.frame_counter) {
            if self.missing_textures.contains(&spr_hash) {
                return None;
            }
            let spr = read_raw_vfs_bytes(vfs, raw_path, spr_hash)
                .and_then(|bytes| SprFile::parse(&bytes).ok())
                .filter(|s| s.frame_count() > 0);
            let Some(spr) = spr else {
                self.note_missing_texture(spr_hash, ".spr load or parse failed");
                return None;
            };
            self.spr_cache.insert(
                spr_hash,
                (
                    spr,
                    (!raw_path.is_empty()).then(|| decode_gbk_text(raw_path)),
                ),
                self.frame_counter,
            );
        }
        self.decode_cached_spr_frame(ctx, vfs, spr_hash, elapsed_ms, None, 0, 0)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn resolve_spr_frame_gbk(
        &mut self,
        ctx: &GraphicsContext,
        vfs: &VirtualFileSystem,
        spr_hash: u32,
        spr_path: &str,
        elapsed_ms: f32,
        tex_fps: f32,
        tex_loop: u32,
        effect_duration_ms: u32,
    ) -> Option<CachedSprFrame> {
        if !self.spr_cache.contains_key(&spr_hash, self.frame_counter) {
            if self.missing_textures.contains(&spr_hash) {
                return None;
            }
            let spr = read_vfs_gbk(vfs, spr_path)
                .ok()
                .and_then(|bytes| SprFile::parse(&bytes).ok())
                .filter(|s| s.frame_count() > 0);
            let Some(spr) = spr else {
                self.note_missing_texture(spr_hash, ".3e spr load or parse failed");
                return None;
            };
            self.spr_cache.insert(
                spr_hash,
                (spr, Some(spr_path.to_owned())),
                self.frame_counter,
            );
        }
        self.decode_cached_spr_frame(
            ctx,
            vfs,
            spr_hash,
            elapsed_ms,
            Some(tex_fps),
            tex_loop,
            effect_duration_ms,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_cached_spr_frame(
        &mut self,
        ctx: &GraphicsContext,
        vfs: &VirtualFileSystem,
        spr_hash: u32,
        elapsed_ms: f32,
        tex_fps: Option<f32>,
        tex_loop: u32,
        effect_duration_ms: u32,
    ) -> Option<CachedSprFrame> {
        let (spr, fallback_path) = self.spr_cache.get(&spr_hash, self.frame_counter)?;
        let frame_idx = spr_frame_index(spr, elapsed_ms, tex_fps, tex_loop, effect_duration_ms);
        if let Some(&cached) = self
            .spr_frame_cache
            .get(&(spr_hash, frame_idx), self.frame_counter)
        {
            if self.tex_cache.get_view(cached.tex_key).is_some() {
                return Some(cached);
            }
        }

        let Ok(decoded) = spr.decode_frame_with_vfs(vfs, frame_idx, fallback_path.as_deref())
        else {
            self.note_missing_texture(spr_hash, ".spr frame decode failed");
            return None;
        };
        if decoded.width == 0 || decoded.height == 0 || decoded.rgba.is_empty() {
            return None;
        }
        let tex_key = spr_frame_tex_key(spr_hash, frame_idx);
        self.tex_cache.upload_rgba8(
            ctx.device(),
            ctx.queue(),
            tex_key,
            u32::from(decoded.width),
            u32::from(decoded.height),
            &decoded.rgba,
        );
        let cached = CachedSprFrame {
            tex_key,
            width: f32::from(decoded.width),
            height: f32::from(decoded.height),
        };
        self.spr_frame_cache
            .insert((spr_hash, frame_idx), cached, self.frame_counter);
        Some(cached)
    }

    pub(super) fn resolve_mesh_gbk(
        &mut self,
        vfs: &VirtualFileSystem,
        mesh_path: &str,
    ) -> Option<Arc<MeshFile>> {
        let hash = hash_gbk_path(mesh_path);
        if hash == 0 {
            return None;
        }
        if let Some(cached) = self.mesh_cache.get(&hash, self.frame_counter) {
            return cached.as_ref().map(Arc::clone);
        }
        let parsed = read_vfs_gbk(vfs, mesh_path)
            .ok()
            .and_then(|bytes| MeshFile::parse(&bytes).ok())
            .map(Arc::new);
        if parsed.is_none() {
            self.note_missing_texture(hash, ".3e mesh missing or parse failed");
        }
        self.mesh_cache
            .insert(hash, parsed.as_ref().map(Arc::clone), self.frame_counter);
        parsed
    }

    pub(super) fn resolve_ani_gbk(
        &mut self,
        vfs: &VirtualFileSystem,
        ani_path: &str,
    ) -> Option<Arc<AnimationSetFile>> {
        let hash = hash_gbk_path(ani_path);
        if hash == 0 {
            return None;
        }
        if let Some(cached) = self.ani_cache.get(&hash, self.frame_counter) {
            return cached.as_ref().map(Arc::clone);
        }
        let parsed = read_vfs_gbk(vfs, ani_path)
            .ok()
            .and_then(|bytes| AnimationSetFile::parse(&bytes).ok())
            .map(Arc::new);
        if parsed.is_none() {
            self.note_missing_texture(hash, ".3e ani missing or parse failed");
        }
        self.ani_cache
            .insert(hash, parsed.as_ref().map(Arc::clone), self.frame_counter);
        parsed
    }
}

pub(crate) fn spr_frame_index(
    spr: &SprFile,
    elapsed_ms: f32,
    tex_fps: Option<f32>,
    tex_loop: u32,
    effect_duration_ms: u32,
) -> usize {
    let frame_count = spr.frame_count().max(1);
    // `represent3.dll 0x1001e9ca`: when `tex_fps > 0`, frame step is `spr.interval * tex_fps` ms;
    // when `tex_fps <= 0` (`0x1001e9a8`), use `effect_duration_ms / frame_count`, adding `tex_loop` as start offset.
    let frame_interval_ms = match tex_fps {
        Some(fps) if fps > 0.0 && fps.is_finite() => f32::from(spr.interval().max(1)) * fps,
        Some(_) if effect_duration_ms > 0 => effect_duration_ms as f32 / frame_count as f32,
        Some(_) => 1000.0 / 18.0,
        None => {
            let interval = spr.interval();
            if interval == 0 {
                DEFAULT_TICK_MS
            } else {
                f32::from(interval) * DEFAULT_TICK_MS
            }
        }
    };
    let step = if frame_count <= 1 || !frame_interval_ms.is_finite() || frame_interval_ms <= 0.0 {
        0
    } else {
        let ratio = elapsed_ms.max(0.0) / frame_interval_ms.max(1e-3);
        if ratio >= usize::MAX as f32 {
            0
        } else {
            ratio as usize
        }
    };
    (step.wrapping_add(tex_loop as usize)) % frame_count
}

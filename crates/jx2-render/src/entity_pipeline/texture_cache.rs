use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
static NEXT_TEXTURE_CACHE_ID: AtomicU64 = AtomicU64::new(1);

struct CachedEntityTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    last_used_frame: std::cell::Cell<u64>,
}

/// Downsamples an RGBA8 image by 2x in each dimension (clamped to >= 1) using
/// alpha-weighted 2x2 box filtering so transparent neighbors never bleed dark halos.
pub fn downsample_rgba8_2x2(src: &[u8], src_w: u32, src_h: u32, dst: &mut Vec<u8>) -> (u32, u32) {
    let dst_w = (src_w / 2).max(1);
    let dst_h = (src_h / 2).max(1);
    let dst_len = (dst_w as usize) * (dst_h as usize) * 4;
    dst.resize(dst_len, 0);

    let src_w_usize = src_w as usize;
    let src_max_x = src_w.saturating_sub(1) as usize;
    let src_max_y = src_h.saturating_sub(1) as usize;

    for dy in 0..(dst_h as usize) {
        let sy0 = (dy * 2).min(src_max_y);
        let sy1 = (sy0 + 1).min(src_max_y);
        let row0 = sy0 * src_w_usize;
        let row1 = sy1 * src_w_usize;

        for dx in 0..(dst_w as usize) {
            let sx0 = (dx * 2).min(src_max_x);
            let sx1 = (sx0 + 1).min(src_max_x);

            let i00 = (row0 + sx0) * 4;
            let i10 = (row0 + sx1) * 4;
            let i01 = (row1 + sx0) * 4;
            let i11 = (row1 + sx1) * 4;

            let a00 = u32::from(src[i00 + 3]);
            let a10 = u32::from(src[i10 + 3]);
            let a01 = u32::from(src[i01 + 3]);
            let a11 = u32::from(src[i11 + 3]);
            let sum_a = a00 + a10 + a01 + a11;

            let out_idx = (dy * (dst_w as usize) + dx) * 4;
            for c in 0..3 {
                let weighted = u32::from(src[i00 + c]) * a00
                    + u32::from(src[i10 + c]) * a10
                    + u32::from(src[i01 + c]) * a01
                    + u32::from(src[i11 + c]) * a11;
                let avg = (weighted + sum_a / 2)
                    .checked_div(sum_a)
                    .unwrap_or_else(|| {
                        (u32::from(src[i00 + c])
                            + u32::from(src[i10 + c])
                            + u32::from(src[i01 + c])
                            + u32::from(src[i11 + c])
                            + 2)
                            / 4
                    });
                dst[out_idx + c] = avg as u8;
            }
            dst[out_idx + 3] = ((sum_a + 2) / 4) as u8;
        }
    }

    (dst_w, dst_h)
}

/// GPU 2D Texture Cache for 3D Entity `.tga` textures.
pub struct EntityTextureCache {
    /// Monotonic identity distinguishing separate `EntityTextureCache` instances for BindGroup caching.
    pub(super) cache_id: u64,
    /// Default fallback 4x4 white/shaded texture when an entity lacks a `.tga` texture.
    pub fallback_texture: wgpu::Texture,
    /// View into `fallback_texture`.
    pub fallback_view: wgpu::TextureView,
    /// Linear filtering sampler with repeat wrap mode.
    pub sampler: wgpu::Sampler,
    /// Linear filtering sampler with clamp-to-edge wrap mode for `.spr` and `.3e` VFX quads.
    pub clamp_sampler: wgpu::Sampler,
    /// Uploaded textures keyed by 32-bit VFS path hash.
    textures: HashMap<u32, CachedEntityTexture>,
    current_frame: u64,
    mip_scratch_a: Vec<u8>,
    mip_scratch_b: Vec<u8>,
}

impl EntityTextureCache {
    /// Creates a new `EntityTextureCache` with an initialized fallback white texture and linear sampler.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let size = wgpu::Extent3d {
            width: 4,
            height: 4,
            depth_or_array_layers: 1,
        };
        let fallback_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("jx2_entity_fallback_tex"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let white_pixels = [240u8; 4 * 4 * 4];
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &fallback_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &white_pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * 4),
                rows_per_image: Some(4),
            },
            size,
        );
        let fallback_view = fallback_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("jx2_entity_linear_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });

        let clamp_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("jx2_entity_clamp_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });

        Self {
            cache_id: NEXT_TEXTURE_CACHE_ID.fetch_add(1, Ordering::Relaxed),
            fallback_texture,
            fallback_view,
            sampler,
            clamp_sampler,
            textures: HashMap::new(),
            current_frame: 0,
            mip_scratch_a: Vec::new(),
            mip_scratch_b: Vec::new(),
        }
    }

    /// Monotonic identifier of this cache instance for BindGroup keying.
    #[inline]
    pub fn cache_id(&self) -> u64 {
        self.cache_id
    }

    /// Updates the current frame counter used to stamp subsequent uploads and lookups.
    #[inline]
    pub fn touch_frame(&mut self, frame: u64) {
        self.current_frame = frame;
    }

    /// Uploads an RGBA8 image into the cache under `tex_hash` with a single mip level.
    pub fn upload_rgba8(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tex_hash: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        self.upload_rgba8_inner(device, queue, tex_hash, width, height, rgba, false);
    }

    /// Uploads an RGBA8 image into the cache with a full alpha-weighted mipmap chain.
    pub fn upload_rgba8_with_mips(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tex_hash: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        self.upload_rgba8_inner(device, queue, tex_hash, width, height, rgba, true);
    }

    #[allow(clippy::too_many_arguments)]
    fn upload_rgba8_inner(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tex_hash: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
        generate_mips: bool,
    ) {
        if let Some(entry) = self.textures.get(&tex_hash) {
            entry.last_used_frame.set(self.current_frame);
            return;
        }
        if width == 0 || height == 0 {
            return;
        }
        let expected_len = (width as usize) * (height as usize) * 4;
        if rgba.len() < expected_len {
            return;
        }

        let mip_level_count = if generate_mips {
            width.max(height).ilog2() + 1
        } else {
            1
        };

        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("jx2_entity_tga_tex"),
            size,
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba[..expected_len],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            size,
        );

        if mip_level_count > 1 {
            let mut prev_w = width;
            let mut prev_h = height;
            let mut use_a_as_dst = true;
            for level in 1..mip_level_count {
                let (next_w, next_h) = if level == 1 {
                    downsample_rgba8_2x2(
                        &rgba[..expected_len],
                        prev_w,
                        prev_h,
                        &mut self.mip_scratch_a,
                    )
                } else if use_a_as_dst {
                    downsample_rgba8_2x2(
                        &self.mip_scratch_b,
                        prev_w,
                        prev_h,
                        &mut self.mip_scratch_a,
                    )
                } else {
                    downsample_rgba8_2x2(
                        &self.mip_scratch_a,
                        prev_w,
                        prev_h,
                        &mut self.mip_scratch_b,
                    )
                };
                let mip_bytes = if level == 1 || use_a_as_dst {
                    &self.mip_scratch_a
                } else {
                    &self.mip_scratch_b
                };
                let mip_len = (next_w as usize) * (next_h as usize) * 4;
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: level,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &mip_bytes[..mip_len],
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(next_w * 4),
                        rows_per_image: Some(next_h),
                    },
                    wgpu::Extent3d {
                        width: next_w,
                        height: next_h,
                        depth_or_array_layers: 1,
                    },
                );
                prev_w = next_w;
                prev_h = next_h;
                use_a_as_dst = !use_a_as_dst;
            }
        }

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.textures.insert(
            tex_hash,
            CachedEntityTexture {
                texture,
                view,
                last_used_frame: std::cell::Cell::new(self.current_frame),
            },
        );
    }

    /// Returns the allocated mip level count for a cached texture, if present.
    #[inline]
    pub fn texture_mip_level_count(&self, tex_hash: u32) -> Option<u32> {
        self.textures
            .get(&tex_hash)
            .map(|entry| entry.texture.mip_level_count())
    }

    /// Looks up a cached texture view by its 32-bit VFS path hash and updates its LRU frame.
    #[inline]
    pub fn get_view(&self, tex_hash: u32) -> Option<&wgpu::TextureView> {
        self.textures.get(&tex_hash).map(|entry| {
            entry.last_used_frame.set(self.current_frame);
            &entry.view
        })
    }

    /// Evicts entries unused since `min_frame` first, then oldest entries above `max_entries`.
    pub fn evict_unused_before(&mut self, min_frame: u64, max_entries: usize) -> Vec<u32> {
        let mut evicted: Vec<u32> = if min_frame > 0 {
            let stale: Vec<u32> = self
                .textures
                .iter()
                .filter_map(|(&key, entry)| {
                    (entry.last_used_frame.get() < min_frame).then_some(key)
                })
                .collect();
            for &key in &stale {
                self.textures.remove(&key);
            }
            stale
        } else {
            Vec::new()
        };
        if self.textures.len() > max_entries {
            let mut remaining: Vec<(u64, u32)> = self
                .textures
                .iter()
                .map(|(&key, entry)| (entry.last_used_frame.get(), key))
                .collect();
            remaining.sort_unstable();
            let excess = self.textures.len() - max_entries;
            for (_, key) in remaining.into_iter().take(excess) {
                self.textures.remove(&key);
                evicted.push(key);
            }
        }
        evicted
    }

    /// Returns the number of uploaded textures in the cache.
    #[inline]
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// Returns `true` if no textures have been uploaded.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }
}

//! Texture Atlas manager and 2D Shelf bin-packing for isometric map tiles and ground objects.
//!
//! In Kingsoft's original DirectX 9 client (`represent3.dll`), 64 ground tiles (`8x8`)
//! and dozens of ground overlay objects per region caused frequent state changes and
//! draw-call overhead.
//!
//! In this modern WGPU architecture, all visible terrain tiles and ground decorations
//! are dynamically packed into a GPU texture atlas (e.g. 2048x2048 or 4096x4096)
//! using a **Shelf Bin-Packing** algorithm with 1px padding (to prevent UV bleeding).
//! Deduplication ensures identical tiles across regions share the exact same atlas allocation,
//! allowing 576+ tiles across 9 active regions to be batched in a single draw call.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::RenderError;

static NEXT_ATLAS_GENERATION: AtomicU64 = AtomicU64::new(1);

/// Unique lookup key for an atlas texture entry.
///
/// Combines the 32-bit case-insensitive virtual path hash of the `.spr` file
/// with the 16-bit animation/tile frame index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TileAtlasKey {
    /// Virtual path hash (computed via `jx2_vfs::hash_string_bytes`).
    pub path_hash: u32,
    /// Frame index within the sprite/texture package.
    pub frame_index: u16,
}

impl TileAtlasKey {
    /// Creates a new key with an explicit path hash and frame index.
    #[inline]
    pub const fn new(path_hash: u32, frame_index: u16) -> Self {
        Self {
            path_hash,
            frame_index,
        }
    }

    /// Creates a new key by hashing the raw path bytes (case-insensitive, normalized slashes).
    #[inline]
    pub fn from_path_bytes(path_bytes: &[u8], frame_index: u16) -> Self {
        Self {
            path_hash: jx2_vfs::hash_bytes(path_bytes),
            frame_index,
        }
    }
}

/// Normalized UV texture coordinates `[0.0, 1.0]` inside the atlas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UvRect {
    /// Left UV coordinate.
    pub u0: f32,
    /// Top UV coordinate.
    pub v0: f32,
    /// Right UV coordinate.
    pub u1: f32,
    /// Bottom UV coordinate.
    pub v1: f32,
}

/// A committed rectangle allocation within the atlas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtlasAllocation {
    /// Owning lookup key.
    pub key: TileAtlasKey,
    /// Pixel X offset on the atlas surface.
    pub x: u32,
    /// Pixel Y offset on the atlas surface.
    pub y: u32,
    /// Pixel width of the allocated rectangle.
    pub width: u32,
    /// Pixel height of the allocated rectangle.
    pub height: u32,
    /// Precomputed normalized UV rectangle for GPU shaders.
    pub uv: UvRect,
}

/// An internal horizontal shelf strip used by the shelf bin-packer.
#[derive(Debug, Clone, Copy)]
struct Shelf {
    /// Top pixel Y coordinate of this shelf.
    y: u32,
    /// Maximum item height allowed in this shelf.
    height: u32,
    /// Current rightmost insertion X coordinate (including padding).
    cursor_x: u32,
}

/// CPU-only 2D rectangle bin-packer using the Shelf Best-Height-Fit algorithm.
///
/// Designed with zero GPU dependency for lightning-fast testing and reproducible layout.
#[derive(Debug, Clone)]
pub struct ShelfAtlasPacker {
    width: u32,
    height: u32,
    padding: u32,
    shelves: Vec<Shelf>,
    current_y: u32,
    max_tile_width: u32,
    max_tile_height: u32,
    allocations: HashMap<TileAtlasKey, AtlasAllocation>,
}

impl ShelfAtlasPacker {
    /// Constructs a new shelf packer with the given dimensions and inter-tile padding.
    pub fn new(width: u32, height: u32, padding: u32) -> Self {
        Self {
            width,
            height,
            padding,
            shelves: Vec::new(),
            current_y: padding,
            max_tile_width: 0,
            max_tile_height: 0,
            allocations: HashMap::new(),
        }
    }

    /// Atlas width in pixels.
    #[inline]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Atlas height in pixels.
    #[inline]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Padding between tiles in pixels.
    #[inline]
    pub const fn padding(&self) -> u32 {
        self.padding
    }

    /// Maximum tile width currently allocated in the packer (0 if empty).
    #[inline]
    pub const fn max_tile_width(&self) -> u32 {
        self.max_tile_width
    }

    /// Maximum tile height currently allocated in the packer (0 if empty).
    #[inline]
    pub const fn max_tile_height(&self) -> u32 {
        self.max_tile_height
    }

    /// Total number of unique allocations stored in the packer.
    #[inline]
    pub fn allocation_count(&self) -> usize {
        self.allocations.len()
    }

    /// Access to all allocations in the packer.
    #[inline]
    pub fn allocations(&self) -> &HashMap<TileAtlasKey, AtlasAllocation> {
        &self.allocations
    }

    /// Looks up an existing allocation by key in O(1).
    #[inline]
    pub fn get(&self, key: &TileAtlasKey) -> Option<&AtlasAllocation> {
        self.allocations.get(key)
    }

    /// Returns `true` if the key is already allocated.
    #[inline]
    pub fn contains(&self, key: &TileAtlasKey) -> bool {
        self.allocations.contains_key(key)
    }

    /// Allocates space for a tile of size `(tile_w, tile_h)`.
    ///
    /// If `key` is already allocated, returns the existing allocation immediately (deduplication).
    /// Otherwise, attempts to place the rectangle in an existing shelf with minimal height waste,
    /// or opens a new shelf. Returns `Err(RenderError::AtlasFull)` if no space remains.
    pub fn allocate(
        &mut self,
        key: TileAtlasKey,
        tile_w: u32,
        tile_h: u32,
    ) -> Result<AtlasAllocation, RenderError> {
        // 1. Deduplication check
        if let Some(existing) = self.allocations.get(&key) {
            return Ok(*existing);
        }

        // Validate basic bounds
        if tile_w == 0 || tile_h == 0 {
            return Err(RenderError::InvalidTileBuffer(
                "Tile width and height must be non-zero".into(),
            ));
        }

        let max_w = self.width.saturating_sub(self.padding * 2);
        let max_h = self.height.saturating_sub(self.padding * 2);
        if tile_w > max_w || tile_h > max_h {
            return Err(RenderError::AtlasFull {
                requested_w: tile_w,
                requested_h: tile_h,
            });
        }

        // 2. Try best-height-fit in existing shelves
        let mut best_shelf_idx: Option<usize> = None;
        let mut min_height_waste = u32::MAX;

        for (idx, shelf) in self.shelves.iter().enumerate() {
            if tile_h <= shelf.height
                && shelf.cursor_x + tile_w <= self.width.saturating_sub(self.padding)
            {
                let height_waste = shelf.height - tile_h;
                if height_waste < min_height_waste {
                    min_height_waste = height_waste;
                    best_shelf_idx = Some(idx);
                }
            }
        }

        let (alloc_x, alloc_y) = if let Some(idx) = best_shelf_idx {
            let shelf = &mut self.shelves[idx];
            let x = shelf.cursor_x;
            let y = shelf.y;
            shelf.cursor_x = x + tile_w + self.padding;
            (x, y)
        } else {
            // 3. Open a new shelf
            let new_y = self.current_y;
            if new_y + tile_h > self.height.saturating_sub(self.padding) {
                return Err(RenderError::AtlasFull {
                    requested_w: tile_w,
                    requested_h: tile_h,
                });
            }

            let alloc_x = self.padding;
            let alloc_y = new_y;
            let new_shelf = Shelf {
                y: new_y,
                height: tile_h,
                cursor_x: alloc_x + tile_w + self.padding,
            };
            self.shelves.push(new_shelf);
            self.current_y = new_y + tile_h + self.padding;

            (alloc_x, alloc_y)
        };

        // Inset UV coordinates by half a texel (0.5px) to prevent bilinear filtering
        // from sampling outside the tile boundary into the padding, eliminating dark seam lines.
        let half_u = 0.5 / self.width as f32;
        let half_v = 0.5 / self.height as f32;
        let u0 = alloc_x as f32 / self.width as f32 + half_u;
        let v0 = alloc_y as f32 / self.height as f32 + half_v;
        let u1 = (alloc_x + tile_w) as f32 / self.width as f32 - half_u;
        let v1 = (alloc_y + tile_h) as f32 / self.height as f32 - half_v;

        let alloc = AtlasAllocation {
            key,
            x: alloc_x,
            y: alloc_y,
            width: tile_w,
            height: tile_h,
            uv: UvRect { u0, v0, u1, v1 },
        };

        self.max_tile_width = self.max_tile_width.max(tile_w);
        self.max_tile_height = self.max_tile_height.max(tile_h);
        self.allocations.insert(key, alloc);
        Ok(alloc)
    }

    /// Clears all shelves and allocations, resetting the packer to empty state.
    pub fn clear(&mut self) {
        self.shelves.clear();
        self.allocations.clear();
        self.current_y = self.padding;
        self.max_tile_width = 0;
        self.max_tile_height = 0;
    }
}

/// GPU-backed texture atlas with CPU shadow buffer for terrain and ground tiles.
pub struct TerrainTextureAtlas {
    packer: ShelfAtlasPacker,
    cpu_pixels: Vec<u8>,
    texture: Option<wgpu::Texture>,
    view: Option<wgpu::TextureView>,
    sampler: Option<wgpu::Sampler>,
    gpu_generation: u64,
    missing_tiles: HashSet<TileAtlasKey>,
}

impl TerrainTextureAtlas {
    /// Constructs a new terrain texture atlas.
    ///
    /// If `device` is provided, allocates an underlying `wgpu::Texture` (Rgba8Unorm),
    /// `wgpu::TextureView`, and nearest-neighbor `wgpu::Sampler`.
    pub fn new(width: u32, height: u32, device: Option<&wgpu::Device>) -> Self {
        let packer = ShelfAtlasPacker::new(width, height, 2);
        let cpu_pixels = vec![0u8; (width * height * 4) as usize];

        let (texture, view, sampler, gpu_generation) = if let Some(dev) = device {
            let tex = dev.create_texture(&wgpu::TextureDescriptor {
                label: Some("jx2_terrain_texture_atlas"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let v = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let s = dev.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("jx2_terrain_linear_sampler"),
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                address_mode_w: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            });
            let gen = NEXT_ATLAS_GENERATION.fetch_add(1, Ordering::Relaxed);
            (Some(tex), Some(v), Some(s), gen)
        } else {
            (None, None, None, 0)
        };

        Self {
            packer,
            cpu_pixels,
            texture,
            view,
            sampler,
            gpu_generation,
            missing_tiles: HashSet::new(),
        }
    }

    /// Reference to the internal shelf bin-packer.
    #[inline]
    pub const fn packer(&self) -> &ShelfAtlasPacker {
        &self.packer
    }

    /// Returns `true` if `key` is negatively cached as missing/undecodable.
    #[inline]
    pub fn is_missing(&self, key: &TileAtlasKey) -> bool {
        self.missing_tiles.contains(key)
    }

    /// Records `key` in the negative cache so subsequent frames skip VFS probes.
    #[inline]
    pub fn mark_missing(&mut self, key: TileAtlasKey) {
        self.missing_tiles.insert(key);
    }

    /// Clears all atlas allocations, negative cache entries, and zeroes the CPU shadow buffer.
    pub fn clear(&mut self) {
        self.packer.clear();
        self.cpu_pixels.fill(0);
        self.missing_tiles.clear();
    }

    /// Read-only slice of the CPU pixel buffer (RGBA8, `width * height * 4` bytes).
    #[inline]
    pub fn cpu_pixels(&self) -> &[u8] {
        &self.cpu_pixels
    }

    /// Optional reference to the GPU texture.
    #[inline]
    pub fn texture(&self) -> Option<&wgpu::Texture> {
        self.texture.as_ref()
    }

    /// Optional reference to the GPU texture view.
    #[inline]
    pub fn view(&self) -> Option<&wgpu::TextureView> {
        self.view.as_ref()
    }

    /// Optional reference to the GPU nearest-neighbor sampler.
    #[inline]
    pub fn sampler(&self) -> Option<&wgpu::Sampler> {
        self.sampler.as_ref()
    }

    /// Monotonic identity for the atlas GPU texture/view/sampler (`0` when CPU-only).
    #[inline]
    pub const fn gpu_generation(&self) -> u64 {
        self.gpu_generation
    }

    /// Uploads a tile into the atlas.
    ///
    /// If `key` has already been uploaded, returns the existing allocation immediately (O(1)).
    /// Otherwise:
    /// 1. Allocates a rectangle in the shelf bin-packer.
    /// 2. Blits the RGBA8 pixel rows into the CPU shadow buffer.
    /// 3. If `queue` and GPU texture exist, syncs the subregion to the GPU via `queue.write_texture`.
    pub fn upload_tile(
        &mut self,
        queue: Option<&wgpu::Queue>,
        key: TileAtlasKey,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<AtlasAllocation, RenderError> {
        // Check deduplication
        if let Some(existing) = self.packer.get(&key) {
            return Ok(*existing);
        }

        let expected_len = (width * height * 4) as usize;
        if rgba.len() != expected_len {
            return Err(RenderError::InvalidTileBuffer(format!(
                "Tile pixel buffer length {} does not match dimensions {}x{} (expected {})",
                rgba.len(),
                width,
                height,
                expected_len
            )));
        }

        // Allocate space
        let alloc = self.packer.allocate(key, width, height)?;
        self.missing_tiles.remove(&key);

        let atlas_w = self.packer.width() as usize;
        let atlas_h = self.packer.height() as usize;
        let bytes_per_pixel = 4usize;
        let row_pitch = (width as usize) * bytes_per_pixel;

        let alloc_x = alloc.x as usize;
        let alloc_y = alloc.y as usize;
        let w = width as usize;
        let h = height as usize;

        // Blit core rows into CPU shadow buffer and extrude horizontal edges into 1px padding
        for r in 0..h {
            let src_start = r * row_pitch;
            let src_end = src_start + row_pitch;

            let dst_y = alloc_y + r;
            let dst_start = (dst_y * atlas_w + alloc_x) * bytes_per_pixel;
            let dst_end = dst_start + row_pitch;

            self.cpu_pixels[dst_start..dst_end].copy_from_slice(&rgba[src_start..src_end]);

            // Extrude left edge pixel into (alloc_x - 1)
            if alloc_x > 0 {
                let left_dst = (dst_y * atlas_w + (alloc_x - 1)) * bytes_per_pixel;
                self.cpu_pixels[left_dst..left_dst + 4]
                    .copy_from_slice(&rgba[src_start..src_start + 4]);
            }
            // Extrude right edge pixel into (alloc_x + w)
            if alloc_x + w < atlas_w {
                let right_dst = (dst_y * atlas_w + (alloc_x + w)) * bytes_per_pixel;
                self.cpu_pixels[right_dst..right_dst + 4]
                    .copy_from_slice(&rgba[src_end - 4..src_end]);
            }
        }

        // Extrude top edge row into (alloc_y - 1)
        if alloc_y > 0 {
            let top_dst = ((alloc_y - 1) * atlas_w + alloc_x) * bytes_per_pixel;
            self.cpu_pixels[top_dst..top_dst + row_pitch].copy_from_slice(&rgba[0..row_pitch]);
            if alloc_x > 0 {
                let corner_dst = ((alloc_y - 1) * atlas_w + (alloc_x - 1)) * bytes_per_pixel;
                self.cpu_pixels[corner_dst..corner_dst + 4].copy_from_slice(&rgba[0..4]);
            }
            if alloc_x + w < atlas_w {
                let corner_dst = ((alloc_y - 1) * atlas_w + (alloc_x + w)) * bytes_per_pixel;
                self.cpu_pixels[corner_dst..corner_dst + 4]
                    .copy_from_slice(&rgba[row_pitch - 4..row_pitch]);
            }
        }

        // Extrude bottom edge row into (alloc_y + h)
        if alloc_y + h < atlas_h {
            let bot_dst = ((alloc_y + h) * atlas_w + alloc_x) * bytes_per_pixel;
            let last_row_src = (h - 1) * row_pitch;
            self.cpu_pixels[bot_dst..bot_dst + row_pitch]
                .copy_from_slice(&rgba[last_row_src..last_row_src + row_pitch]);
            if alloc_x > 0 {
                let corner_dst = ((alloc_y + h) * atlas_w + (alloc_x - 1)) * bytes_per_pixel;
                self.cpu_pixels[corner_dst..corner_dst + 4]
                    .copy_from_slice(&rgba[last_row_src..last_row_src + 4]);
            }
            if alloc_x + w < atlas_w {
                let corner_dst = ((alloc_y + h) * atlas_w + (alloc_x + w)) * bytes_per_pixel;
                self.cpu_pixels[corner_dst..corner_dst + 4]
                    .copy_from_slice(&rgba[last_row_src + row_pitch - 4..last_row_src + row_pitch]);
            }
        }

        // Sync to GPU texture with 1px extruded border if queue and texture exist
        if let (Some(q), Some(tex)) = (queue, &self.texture) {
            let can_extrude =
                alloc_x > 0 && alloc_y > 0 && alloc_x + w < atlas_w && alloc_y + h < atlas_h;
            if can_extrude {
                let ext_w = (width + 2) as usize;
                let ext_h = (height + 2) as usize;
                let mut ext_buf = vec![0u8; ext_w * ext_h * 4];
                let ext_row_pitch = ext_w * 4;

                for row in 0..ext_h {
                    let atlas_row = (alloc_y - 1) + row;
                    let atlas_col_start = (alloc_x - 1) * 4;
                    let src_idx = atlas_row * atlas_w * 4 + atlas_col_start;
                    let dst_idx = row * ext_row_pitch;
                    ext_buf[dst_idx..dst_idx + ext_row_pitch]
                        .copy_from_slice(&self.cpu_pixels[src_idx..src_idx + ext_row_pitch]);
                }

                q.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: (alloc.x - 1),
                            y: (alloc.y - 1),
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &ext_buf,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some((ext_w * 4) as u32),
                        rows_per_image: Some(ext_h as u32),
                    },
                    wgpu::Extent3d {
                        width: (width + 2),
                        height: (height + 2),
                        depth_or_array_layers: 1,
                    },
                );
            } else {
                q.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: alloc.x,
                            y: alloc.y,
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    rgba,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(width * 4),
                        rows_per_image: Some(height),
                    },
                    wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }

        Ok(alloc)
    }

    /// Generates a deterministic fallback tile RGBA8 bitmap (`width x height`).
    ///
    /// Used when a sprite decoder is pending or when `\system\spr\RegionTileDefault.spr` is loaded.
    /// The tile features an isometric diamond border pattern with a tint determined by `variant`.
    pub fn generate_fallback_tile_rgba(width: u32, height: u32, variant: u8) -> Vec<u8> {
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let (base_r, base_g, base_b) = match variant % 4 {
            0 => (55u8, 120u8, 55u8),  // Grass green
            1 => (110u8, 105u8, 95u8), // Cobblestone grey
            2 => (140u8, 95u8, 60u8),  // Dirt / earth
            _ => (70u8, 90u8, 110u8),  // Pavement blue-grey
        };

        let half_w = width as f32 / 2.0;
        let half_h = height as f32 / 2.0;

        for y in 0..height {
            let dy = (y as f32 - half_h + 0.5).abs() / half_h;
            for x in 0..width {
                let dx = (x as f32 - half_w + 0.5).abs() / half_w;
                let diamond_dist = dx + dy; // 1.0 on the diamond perimeter

                let (r, g, b) = if (diamond_dist - 1.0).abs() < 0.08 {
                    // Border line of the isometric cell
                    (
                        base_r.saturating_add(60),
                        base_g.saturating_add(60),
                        base_b.saturating_add(60),
                    )
                } else if diamond_dist < 1.0 {
                    // Inside isometric cell
                    let shade = ((1.0 - diamond_dist) * 20.0) as u8;
                    (
                        base_r.saturating_add(shade),
                        base_g.saturating_add(shade),
                        base_b.saturating_add(shade),
                    )
                } else {
                    // Exterior margin
                    (
                        base_r.saturating_sub(25),
                        base_g.saturating_sub(25),
                        base_b.saturating_sub(25),
                    )
                };

                let idx = ((y * width + x) * 4) as usize;
                pixels[idx] = r;
                pixels[idx + 1] = g;
                pixels[idx + 2] = b;
                pixels[idx + 3] = 255; // Fully opaque
            }
        }

        pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shelf_packer_no_overlap_and_bounds() {
        let mut packer = ShelfAtlasPacker::new(2048, 2048, 1);
        let mut allocated = Vec::new();

        // Allocate 100 items of mixed sizes (64x64, 128x64, 256x128, 32x32)
        for i in 0..100 {
            let (w, h) = match i % 4 {
                0 => (64, 64),
                1 => (128, 64),
                2 => (256, 128),
                _ => (32, 32),
            };
            let key = TileAtlasKey::new(i as u32 + 100, 0);
            let alloc = packer.allocate(key, w, h).expect("Allocation must succeed");
            allocated.push(alloc);

            // Bounds check
            assert!(alloc.x + alloc.width <= 2048);
            assert!(alloc.y + alloc.height <= 2048);
            assert!(alloc.uv.u0 >= 0.0 && alloc.uv.u1 <= 1.0);
            assert!(alloc.uv.v0 >= 0.0 && alloc.uv.v1 <= 1.0);
            assert!(alloc.uv.u0 < alloc.uv.u1);
            assert!(alloc.uv.v0 < alloc.uv.v1);
        }

        // Verify pairwise 0% overlap
        for i in 0..allocated.len() {
            for j in (i + 1)..allocated.len() {
                let a = &allocated[i];
                let b = &allocated[j];

                let x_overlap = a.x < (b.x + b.width) && (a.x + a.width) > b.x;
                let y_overlap = a.y < (b.y + b.height) && (a.y + a.height) > b.y;

                assert!(
                    !(x_overlap && y_overlap),
                    "Overlap detected between item {} at ({},{},{},{}) and item {} at ({},{},{},{})",
                    i, a.x, a.y, a.width, a.height,
                    j, b.x, b.y, b.width, b.height
                );
            }
        }
    }

    #[test]
    fn test_deduplication_same_key_returns_cached_allocation() {
        let mut packer = ShelfAtlasPacker::new(256, 256, 1);
        let key = TileAtlasKey::from_path_bytes(b"\\system\\spr\\RegionTileDefault.spr", 0);

        let alloc1 = packer.allocate(key, 64, 64).unwrap();
        // Allocate 63 more times with the exact same key (simulating 64 tiles in a default region)
        for _ in 0..63 {
            let alloc = packer.allocate(key, 64, 64).unwrap();
            assert_eq!(
                alloc, alloc1,
                "Must return identical allocation for identical key"
            );
        }

        // Total allocations stored in the packer must be exactly 1
        assert_eq!(packer.allocation_count(), 1);
    }

    #[test]
    fn test_atlas_full_error_when_exceeding_capacity() {
        let mut packer = ShelfAtlasPacker::new(128, 128, 1);
        let k1 = TileAtlasKey::new(1, 0);
        let k2 = TileAtlasKey::new(2, 0);

        assert!(packer.allocate(k1, 64, 64).is_ok());
        let _ = packer.allocate(k2, 64, 64);

        // Attempting to allocate an oversized tile (200x200) on 128x128 atlas must fail with AtlasFull
        let err = packer
            .allocate(TileAtlasKey::new(99, 0), 200, 200)
            .unwrap_err();
        match err {
            RenderError::AtlasFull {
                requested_w,
                requested_h,
            } => {
                assert_eq!(requested_w, 200);
                assert_eq!(requested_h, 200);
            }
            other => panic!("Expected AtlasFull, got: {:?}", other),
        }
    }

    #[test]
    fn test_terrain_atlas_cpu_upload_and_fallback_pattern() {
        let mut atlas = TerrainTextureAtlas::new(256, 256, None);
        let fallback_rgba = TerrainTextureAtlas::generate_fallback_tile_rgba(64, 64, 0);
        assert_eq!(fallback_rgba.len(), 64 * 64 * 4);

        let key = TileAtlasKey::from_path_bytes(b"\\maps\\tiles\\grass01.spr", 0);
        let alloc = atlas
            .upload_tile(None, key, 64, 64, &fallback_rgba)
            .expect("Upload must succeed");

        assert_eq!(alloc.width, 64);
        assert_eq!(alloc.height, 64);

        // Check that the CPU pixels at alloc.x, alloc.y match the fallback tile
        let atlas_w = 256usize;
        let start_idx = (alloc.y as usize * atlas_w + alloc.x as usize) * 4;
        assert_eq!(
            &atlas.cpu_pixels()[start_idx..start_idx + 4],
            &fallback_rgba[0..4]
        );
    }

    #[test]
    fn test_terrain_atlas_with_headless_wgpu_device() {
        let ctx = crate::context::GraphicsContext::new_headless(
            800,
            600,
            crate::context::RenderConfig::default(),
        )
        .expect("Headless GraphicsContext must initialize");

        let mut atlas = TerrainTextureAtlas::new(512, 512, Some(ctx.device()));
        assert!(atlas.texture().is_some());
        assert!(atlas.view().is_some());
        assert!(atlas.sampler().is_some());

        let tile_rgba = TerrainTextureAtlas::generate_fallback_tile_rgba(64, 64, 1);
        let key = TileAtlasKey::new(12345, 0);

        let alloc = atlas
            .upload_tile(Some(ctx.queue()), key, 64, 64, &tile_rgba)
            .expect("Upload to WGPU texture via queue must succeed");

        assert_eq!(alloc.width, 64);
        assert_eq!(alloc.height, 64);
    }
}

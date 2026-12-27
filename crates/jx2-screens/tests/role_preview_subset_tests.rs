use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_render::{
    hash_gbk_path, GraphicsContext, NpcResRegistry, RenderConfig, MAT4_IDENTITY, MESH_MAGIC,
    MIN_MESH_HEADER_SIZE, MTL_MAGIC,
};
use jx2_screens::role_preview::{
    RolePreviewRenderer, RolePreviewState, RolePreviewTarget, RoleResourceConfig,
    DEFAULT_PREVIEW_YAW_RAD,
};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "jx2_role_preview_subset_test_{prefix}_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp test dir");
        Self { path }
    }

    fn write(&self, rel_path: &str, bytes: &[u8]) {
        let full = self.path.join(rel_path);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&full, bytes).expect("write fixture file");
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn create_offscreen_target(
    ctx: &GraphicsContext,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("role_preview_subset_test_target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ctx.texture_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn readback_rgba8(
    ctx: &GraphicsContext,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let unpadded_bytes_per_row = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;

    let staging = ctx.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("role_preview_subset_test_readback_staging"),
        size: u64::from(padded_bytes_per_row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("role_preview_subset_test_readback_encoder"),
        });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    ctx.queue().submit(std::iter::once(encoder.finish()));

    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = ctx.device().poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    });
    rx.recv()
        .expect("readback channel closed")
        .expect("staging buffer map failed");

    let mapped = slice
        .get_mapped_range()
        .expect("mapped staging buffer range");
    let is_bgra = matches!(
        ctx.texture_format,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
    );
    let mut pixels = Vec::with_capacity((unpadded_bytes_per_row * height) as usize);
    for row in 0..height as usize {
        let start = row * padded_bytes_per_row as usize;
        let end = start + unpadded_bytes_per_row as usize;
        if is_bgra {
            for &[b, g, r, a] in mapped[start..end].as_chunks::<4>().0 {
                pixels.extend_from_slice(&[r, g, b, a]);
            }
        } else {
            pixels.extend_from_slice(&mapped[start..end]);
        }
    }
    drop(mapped);
    staging.unmap();
    pixels
}

fn count_pixels_in_rows(
    pixels: &[u8],
    width: u32,
    y_range: std::ops::Range<u32>,
    pred: impl Fn([u8; 4]) -> bool,
) -> usize {
    let mut count = 0usize;
    for y in y_range {
        let row_start = (y * width * 4) as usize;
        let row_end = row_start + (width * 4) as usize;
        for &px in pixels[row_start..row_end].as_chunks::<4>().0 {
            if pred(px) {
                count += 1;
            }
        }
    }
    count
}

fn build_synthetic_2subset_mesh() -> Vec<u8> {
    let positions: [[f32; 3]; 8] = [
        [-20.0, 20.0, -10.0],
        [20.0, 20.0, -10.0],
        [20.0, 80.0, -10.0],
        [-20.0, 80.0, -10.0],
        [-20.0, 80.0, -10.0],
        [20.0, 80.0, -10.0],
        [20.0, 140.0, -10.0],
        [-20.0, 140.0, -10.0],
    ];
    let normals = [[0.0f32, 0.0, -1.0]; 8];
    let uvs: [[f32; 2]; 8] = [
        [0.0, 0.0],
        [1.0, 0.0],
        [1.0, 1.0],
        [0.0, 1.0],
        [0.0, 0.0],
        [1.0, 0.0],
        [1.0, 1.0],
        [0.0, 1.0],
    ];
    let faces: [[u32; 3]; 4] = [[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]];
    let face_subsets: [u32; 4] = [0, 0, 1, 1];

    let num_vertices = positions.len();
    let num_faces = faces.len();

    let mut out = vec![0u8; MIN_MESH_HEADER_SIZE];
    out[0x54..0x58].copy_from_slice(&MESH_MAGIC.to_le_bytes());
    out[0x90..0x94].copy_from_slice(&(num_vertices as u32).to_le_bytes());
    out[0x94..0x98].copy_from_slice(&(num_faces as u32).to_le_bytes());

    let pos_offset = out.len() as u32;
    for p in &positions {
        for &c in p {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }

    let normal_offset = out.len() as u32;
    for n in &normals {
        for &c in n {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }

    let texcoord_offset = out.len() as u32;
    for uv in &uvs {
        out.extend_from_slice(&uv[0].to_le_bytes());
        out.extend_from_slice(&uv[1].to_le_bytes());
        out.extend_from_slice(&0.0f32.to_le_bytes());
    }

    let index_offset = out.len() as u32;
    for f in &faces {
        for &idx in f {
            out.extend_from_slice(&idx.to_le_bytes());
        }
    }

    let attribute_offset = out.len() as u32;
    for &subset_id in &face_subsets {
        out.extend_from_slice(&subset_id.to_le_bytes());
    }

    let bone_offset = out.len() as u32;
    out.extend_from_slice(&1u32.to_le_bytes());
    let mut name_buf = [0u8; 30];
    name_buf[..5].copy_from_slice(b"Bip01");
    out.extend_from_slice(&name_buf);
    let mut parent_buf = [0u8; 30];
    parent_buf[..10].copy_from_slice(b"Scene Root");
    out.extend_from_slice(&parent_buf);
    out.extend_from_slice(&0u32.to_le_bytes());
    for row in &MAT4_IDENTITY {
        for &v in row {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    for row in &MAT4_IDENTITY {
        for &v in row {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out.extend_from_slice(&(num_vertices as u32).to_le_bytes());
    for idx in 0..num_vertices as u32 {
        out.extend_from_slice(&idx.to_le_bytes());
    }
    for _ in 0..num_vertices {
        out.extend_from_slice(&1.0f32.to_le_bytes());
    }
    out.extend_from_slice(&0u32.to_le_bytes());

    out[0x9c..0xa0].copy_from_slice(&pos_offset.to_le_bytes());
    out[0xa0..0xa4].copy_from_slice(&normal_offset.to_le_bytes());
    out[0xa8..0xac].copy_from_slice(&texcoord_offset.to_le_bytes());
    out[0xb4..0xb8].copy_from_slice(&index_offset.to_le_bytes());
    out[0xb8..0xbc].copy_from_slice(&attribute_offset.to_le_bytes());
    out[0xbc..0xc0].copy_from_slice(&bone_offset.to_le_bytes());
    out
}

fn build_synthetic_mtl_subsets(subsets: &[&[(&str, &str)]]) -> Vec<u8> {
    let mut body = Vec::new();
    let diffuse = [1.0f32, 1.0, 1.0, 1.0];
    let ambient = [1.0f32, 1.0, 1.0, 1.0];
    let specular = [0.0f32, 0.0, 0.0, 1.0];
    let emissive = [0.0f32, 0.0, 0.0, 1.0];

    for stages in subsets {
        for arr in [diffuse, ambient, specular, emissive] {
            for v in arr {
                body.extend_from_slice(&v.to_le_bytes());
            }
        }
        body.extend_from_slice(&0.0f32.to_le_bytes());
        body.extend_from_slice(&0u32.to_le_bytes());
        body.extend_from_slice(&0u32.to_le_bytes());
        body.extend_from_slice(&(stages.len() as u32).to_le_bytes());

        for (map_type_str, tex_filename) in *stages {
            body.extend_from_slice(&1.0f32.to_le_bytes());
            let mut map_type = [0u8; 20];
            let mt_bytes = map_type_str.as_bytes();
            map_type[..mt_bytes.len()].copy_from_slice(mt_bytes);
            body.extend_from_slice(&map_type);

            let mut raw_path = [0u8; 256];
            let path_str = format!(r"D:\Work\player\texture\{tex_filename}");
            let bytes = path_str.as_bytes();
            raw_path[..bytes.len()].copy_from_slice(bytes);
            body.extend_from_slice(&raw_path);
            body.extend_from_slice(&0u32.to_le_bytes());
        }
    }

    let total_len = (12 + body.len()) as u32;
    let mut out = Vec::with_capacity(total_len as usize);
    out.extend_from_slice(&MTL_MAGIC.to_le_bytes());
    out.extend_from_slice(&total_len.to_le_bytes());
    out.extend_from_slice(&(subsets.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn build_synthetic_tga_rgba(width: u16, height: u16, rgba: [u8; 4]) -> Vec<u8> {
    let mut out = vec![0u8; 18 + (width as usize) * (height as usize) * 4];
    out[2] = 2;
    out[12..14].copy_from_slice(&width.to_le_bytes());
    out[14..16].copy_from_slice(&height.to_le_bytes());
    out[16] = 32;
    out[17] = 0x20;
    let mut off = 18;
    for _ in 0..(width as usize * height as usize) {
        out[off] = rgba[2];
        out[off + 1] = rgba[1];
        out[off + 2] = rgba[0];
        out[off + 3] = rgba[3];
        off += 4;
    }
    out
}

#[test]
fn default_preview_yaw_is_zero() {
    assert_eq!(DEFAULT_PREVIEW_YAW_RAD, 0.0);
}

#[test]
fn preview_uploads_one_texture_per_subset() {
    let tmp = TempDirGuard::new("two_subsets");
    tmp.write("image/player/two_sub.mesh", &build_synthetic_2subset_mesh());
    tmp.write(
        "image/player/two_sub.mtl",
        &build_synthetic_mtl_subsets(&[
            &[("*MAP_DIFFUSE", "sub0.tga")],
            &[("*MAP_DIFFUSE", "sub1.tga")],
        ]),
    );
    tmp.write(
        "image/player/texture/sub0.tga",
        &build_synthetic_tga_rgba(4, 4, [220, 40, 40, 255]),
    );
    tmp.write(
        "image/player/texture/sub1.tga",
        &build_synthetic_tga_rgba(4, 4, [40, 40, 220, 255]),
    );

    let vfs = VirtualFileSystem::new(&tmp.path, FindFileMode::DiskFirst);
    let mut config = RoleResourceConfig::default();
    config.body_types[0].mesh_body = r"\image\player\two_sub.mesh".to_string();
    config.body_types[0].mtl_body = r"\image\player\two_sub.mtl".to_string();

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext init failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut renderer = RolePreviewRenderer::with_resources(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        (128, 128),
        config,
        NpcResRegistry::new_empty(),
    );

    let target = RolePreviewTarget::CreateRole { body_type: 0 };
    let mut state = RolePreviewState::new();
    state.target = Some(target.clone());
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (128, 128),
        [0.0, 0.0, 128.0, 128.0],
        Some(wgpu::Color::BLACK),
        &vfs,
        &state,
    );

    let pixels = readback_rgba8(&ctx, &target_tex, 128, 128);
    let red_dominant = count_pixels_in_rows(&pixels, 128, 0..128, |[r, g, b, _]| {
        r > g.saturating_add(40) && r > b.saturating_add(40)
    });
    let blue_dominant = count_pixels_in_rows(&pixels, 128, 0..128, |[r, g, b, _]| {
        b > r.saturating_add(40) && b > g.saturating_add(40)
    });
    assert!(
        red_dominant > 50,
        "expected visible red-dominant pixels from subset 0 (sub0.tga), got {red_dominant}"
    );
    assert!(
        blue_dominant > 50,
        "expected visible blue-dominant pixels from subset 1 (sub1.tga), got {blue_dominant}"
    );

    let models = renderer
        .cached_models(&target)
        .expect("CreateRole target must be cached after render");
    assert_eq!(models.len(), 1);
    let model = &models[0];
    assert_eq!(model.subset_texture_hashes.len(), 2);
    let h0 = hash_gbk_path(r"\image\player\texture\sub0.tga");
    let h1 = hash_gbk_path(r"\image\player\texture\sub1.tga");
    assert_eq!(model.subset_texture_hashes[0], Some(h0));
    assert_eq!(model.subset_texture_hashes[1], Some(h1));
    assert_ne!(h0, h1);
    assert_eq!(model.texture_hash, Some(h0));
}

#[test]
fn preview_merges_separate_opacity_tga() {
    let tmp = TempDirGuard::new("separate_opacity");
    tmp.write("image/player/wing.mesh", &build_synthetic_2subset_mesh());
    tmp.write(
        "image/player/wing.mtl",
        &build_synthetic_mtl_subsets(&[
            &[
                ("*MAP_DIFFUSE", "wing.tga"),
                ("*MAP_OPACITY", "wing_op.tga"),
            ],
            &[("*MAP_DIFFUSE", "same.tga"), ("*MAP_OPACITY", "same.tga")],
        ]),
    );
    tmp.write(
        "image/player/texture/wing.tga",
        &build_synthetic_tga_rgba(4, 4, [240, 200, 100, 255]),
    );
    // Cutout opacity mask (red = 0, at/below the 5/255 alpha-test discard threshold) hides subset 0.
    tmp.write(
        "image/player/texture/wing_op.tga",
        &build_synthetic_tga_rgba(4, 4, [0, 0, 0, 255]),
    );
    tmp.write(
        "image/player/texture/same.tga",
        &build_synthetic_tga_rgba(4, 4, [100, 200, 240, 200]),
    );

    let vfs = VirtualFileSystem::new(&tmp.path, FindFileMode::DiskFirst);
    let mut config = RoleResourceConfig::default();
    config.body_types[0].mesh_body = r"\image\player\wing.mesh".to_string();
    config.body_types[0].mtl_body = r"\image\player\wing.mtl".to_string();

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext init failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut renderer = RolePreviewRenderer::with_resources(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        (128, 128),
        config,
        NpcResRegistry::new_empty(),
    );

    let target = RolePreviewTarget::CreateRole { body_type: 0 };
    let mut state = RolePreviewState::new();
    state.target = Some(target.clone());
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (128, 128),
        [0.0, 0.0, 128.0, 128.0],
        Some(wgpu::Color::BLACK),
        &vfs,
        &state,
    );

    let pixels = readback_rgba8(&ctx, &target_tex, 128, 128);
    let lower_non_clear = count_pixels_in_rows(&pixels, 128, 80..128, |[r, g, b, _]| {
        r > 2 || g > 2 || b > 2
    });
    let warm_pixels = count_pixels_in_rows(&pixels, 128, 0..128, |[r, _, b, _]| {
        r > b.saturating_add(40)
    });
    let upper_blue_pixels =
        count_pixels_in_rows(&pixels, 128, 0..64, |[r, _, b, _]| b > r.saturating_add(40));
    assert_eq!(
        lower_non_clear, 0,
        "subset 0 lower region must stay clear when cutout opacity TGA is merged, got {lower_non_clear}"
    );
    assert_eq!(
        warm_pixels, 0,
        "subset 0 diffuse color must be alpha-discarded, got {warm_pixels}"
    );
    assert!(
        upper_blue_pixels > 50,
        "subset 1 must draw visible cool/blue pixels above subset 0, got {upper_blue_pixels}"
    );

    let models = renderer
        .cached_models(&target)
        .expect("CreateRole target must be cached after render");
    assert_eq!(models.len(), 1);
    let model = &models[0];
    let expected_merged =
        hash_gbk_path(r"\image\player\texture\wing.tga|\image\player\texture\wing_op.tga");
    let expected_same = hash_gbk_path(r"\image\player\texture\same.tga");
    assert_eq!(model.subset_texture_hashes.len(), 2);
    assert_eq!(model.subset_texture_hashes[0], Some(expected_merged));
    assert_eq!(model.subset_texture_hashes[1], Some(expected_same));
    assert_eq!(model.texture_hash, Some(expected_merged));
}

#[test]
fn preview_opacity_only_subset_uses_opacity_tga_as_color() {
    let tmp = TempDirGuard::new("opacity_only_subset");
    tmp.write("image/player/op_only.mesh", &build_synthetic_2subset_mesh());
    tmp.write(
        "image/player/op_only.mtl",
        &build_synthetic_mtl_subsets(&[
            &[("*MAP_OPACITY", "only_op.tga")],
            &[("*MAP_DIFFUSE", "sub1.tga")],
        ]),
    );
    tmp.write(
        "image/player/texture/only_op.tga",
        &build_synthetic_tga_rgba(4, 4, [220, 40, 40, 255]),
    );
    tmp.write(
        "image/player/texture/sub1.tga",
        &build_synthetic_tga_rgba(4, 4, [40, 40, 220, 255]),
    );

    let vfs = VirtualFileSystem::new(&tmp.path, FindFileMode::DiskFirst);
    let mut config = RoleResourceConfig::default();
    config.body_types[0].mesh_body = r"\image\player\op_only.mesh".to_string();
    config.body_types[0].mtl_body = r"\image\player\op_only.mtl".to_string();

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext init failed");
    let (_target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut renderer = RolePreviewRenderer::with_resources(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        (128, 128),
        config,
        NpcResRegistry::new_empty(),
    );

    let target = RolePreviewTarget::CreateRole { body_type: 0 };
    let mut state = RolePreviewState::new();
    state.target = Some(target.clone());
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (128, 128),
        [0.0, 0.0, 128.0, 128.0],
        Some(wgpu::Color::BLACK),
        &vfs,
        &state,
    );

    let models = renderer
        .cached_models(&target)
        .expect("CreateRole target must be cached after render");
    assert_eq!(models.len(), 1);
    let model = &models[0];
    assert_eq!(
        model.subset_texture_hashes[0],
        Some(hash_gbk_path(r"\image\player\texture\only_op.tga"))
    );
}

#[test]
fn role_preview_renderer_shares_arc_npc_res_registry() {
    let Ok(ctx) = GraphicsContext::new_headless(64, 64, RenderConfig::default()) else {
        eprintln!(
            "skipping role_preview_renderer_shares_arc_npc_res_registry: no headless WGPU adapter"
        );
        return;
    };
    let shared = Arc::new(NpcResRegistry::new_empty());
    let r1 = RolePreviewRenderer::with_shared_resources(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        (64, 64),
        RoleResourceConfig::default(),
        Arc::clone(&shared),
    );
    let r2 = RolePreviewRenderer::with_shared_resources(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        (64, 64),
        RoleResourceConfig::default(),
        Arc::clone(&shared),
    );
    assert!(Arc::ptr_eq(&r1.shared_npc_res(), &r2.shared_npc_res()));
}

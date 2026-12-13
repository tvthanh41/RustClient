//! Headless GPU verification for `WorldGpuRenderer` map-transition cache pruning,
//! `clear_map_cache()`, and `spr_frame_cache` <-> `tex_cache` re-upload on eviction.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use jx2_combat::MissilePhase;
use jx2_render::{
    ActiveRegionGrid, GraphicsContext, IsometricCamera, RenderConfig, WorFile, ANI_MAGIC,
    EFFECT_3E_MAGIC_3DE, MESH_MAGIC, MIN_MESH_HEADER_SIZE, SPR_MAGIC,
};
use jx2_screens::{WorldGpuRenderer, WorldRenderInputs};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    MissileRenderDescriptor, RenderFrame, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn base_client_vfs() -> Option<Arc<VirtualFileSystem>> {
    static VFS: OnceLock<Option<Arc<VirtualFileSystem>>> = OnceLock::new();
    VFS.get_or_init(|| {
        let client_path = std::env::var_os("JX2_CLIENT_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| Path::new(REAL_CLIENT_DIR).to_path_buf());
        let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
        if !data_dir.exists() {
            return None;
        }
        let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
            if pak_path.exists() {
                let archive = PakArchive::open(&pak_path)
                    .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
                vfs.add_package(archive);
            }
        }
        Some(Arc::new(vfs))
    })
    .clone()
}

const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.04,
    g: 0.07,
    b: 0.10,
    a: 1.0,
};

fn create_offscreen_target(
    ctx: &GraphicsContext,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("world_cache_eviction_offscreen"),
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
        label: Some("world_cache_eviction_readback"),
        size: u64::from(padded_bytes_per_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("world_cache_eviction_readback_enc"),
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
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let _ = ctx.device().poll(wgpu::PollType::wait_indefinitely());

    let mapped = slice.get_mapped_range().expect("mapped readback buffer");
    let mut out = vec![0u8; (width * height * 4) as usize];
    for y in 0..height as usize {
        let src_off = y * padded_bytes_per_row as usize;
        let dst_off = y * unpadded_bytes_per_row as usize;
        out[dst_off..dst_off + unpadded_bytes_per_row as usize]
            .copy_from_slice(&mapped[src_off..src_off + unpadded_bytes_per_row as usize]);
    }
    drop(mapped);
    staging.unmap();
    out
}

fn pixel_at(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let idx = ((y * width + x) * 4) as usize;
    [
        pixels[idx],
        pixels[idx + 1],
        pixels[idx + 2],
        pixels[idx + 3],
    ]
}

fn build_solid_4x4_spr(rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&SPR_MAGIC);
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&256u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let mut palette = vec![0u8; 256 * 3];
    palette[3] = rgb[0];
    palette[4] = rgb[1];
    palette[5] = rgb[2];
    out.extend_from_slice(&palette);

    let mut frame_bytes = Vec::new();
    frame_bytes.extend_from_slice(&4u16.to_le_bytes());
    frame_bytes.extend_from_slice(&4u16.to_le_bytes());
    frame_bytes.extend_from_slice(&0i16.to_le_bytes());
    frame_bytes.extend_from_slice(&0i16.to_le_bytes());
    for _ in 0..4 {
        frame_bytes.extend_from_slice(&[4, 255, 1, 1, 1, 1]);
    }

    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(frame_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&frame_bytes);
    out
}

fn build_single_type1_3e(spr_path: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(EFFECT_3E_MAGIC_3DE);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&1000u32.to_le_bytes());
    out.extend_from_slice(&18.0f32.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let mut emitter = vec![0u8; 144];
    emitter[0] = 1;
    emitter[4..9].copy_from_slice(b"spark");
    emitter[0x44..0x44 + spr_path.len()].copy_from_slice(spr_path);
    out.extend_from_slice(&emitter);

    out.extend_from_slice(&[0u8; 24]);
    out
}

fn build_synthetic_mesh_3v_1f() -> Vec<u8> {
    let mut out = vec![0u8; MIN_MESH_HEADER_SIZE];
    out[0x54..0x58].copy_from_slice(&MESH_MAGIC.to_le_bytes());
    out[0x90..0x94].copy_from_slice(&3u32.to_le_bytes());
    out[0x94..0x98].copy_from_slice(&1u32.to_le_bytes());

    let mut curr_offset = MIN_MESH_HEADER_SIZE as u32;
    let pos_off = curr_offset as usize;
    out[0x9c..0xa0].copy_from_slice(&curr_offset.to_le_bytes());
    curr_offset += 3 * 12;

    out[0xa0..0xa4].copy_from_slice(&curr_offset.to_le_bytes());
    curr_offset += 3 * 12;

    out[0xa8..0xac].copy_from_slice(&curr_offset.to_le_bytes());
    curr_offset += 3 * 12;

    let idx_off = curr_offset as usize;
    out[0xb4..0xb8].copy_from_slice(&curr_offset.to_le_bytes());
    curr_offset += 12;

    out[0xb8..0xbc].copy_from_slice(&curr_offset.to_le_bytes());
    curr_offset += 4;

    out[0xbc..0xc0].copy_from_slice(&0u32.to_le_bytes());
    out.resize(curr_offset as usize, 0);

    let verts = [[-1.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    for (i, v) in verts.iter().enumerate() {
        let base = pos_off + i * 12;
        out[base..base + 4].copy_from_slice(&v[0].to_le_bytes());
        out[base + 4..base + 8].copy_from_slice(&v[1].to_le_bytes());
        out[base + 8..base + 12].copy_from_slice(&v[2].to_le_bytes());
    }
    for (i, idx) in [0u32, 1, 2].iter().enumerate() {
        let base = idx_off + i * 4;
        out[base..base + 4].copy_from_slice(&idx.to_le_bytes());
    }
    out
}

fn build_empty_ani() -> Vec<u8> {
    let mut out = Vec::with_capacity(12);
    out.extend_from_slice(&ANI_MAGIC.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out
}

fn build_single_type6_3e(spr_path: &[u8], mesh_path: &[u8], ani_path: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(EFFECT_3E_MAGIC_3DE);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&1000u32.to_le_bytes());
    out.extend_from_slice(&18.0f32.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let mut emitter = vec![0u8; 440];
    emitter[0] = 6;
    emitter[4..9].copy_from_slice(b"mesh6");
    emitter[0x30..0x34].copy_from_slice(&1.0f32.to_le_bytes());
    emitter[0x34..0x38].copy_from_slice(&1.0f32.to_le_bytes());
    emitter[0x44..0x44 + spr_path.len()].copy_from_slice(spr_path);
    emitter[0x90..0x90 + mesh_path.len()].copy_from_slice(mesh_path);
    emitter[0x130..0x130 + ani_path.len()].copy_from_slice(ani_path);
    out.extend_from_slice(&emitter);

    out.extend_from_slice(&[0u8; 24]);
    out
}

fn setup_synthetic_vfx_vfs() -> (std::path::PathBuf, Arc<VirtualFileSystem>) {
    static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(1);
    let temp_dir = std::env::temp_dir().join(format!(
        "jx2_world_cache_eviction_test_{}_{}",
        std::process::id(),
        NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(temp_dir.join("image/effect/sfx")).expect("create sfx dir");
    std::fs::create_dir_all(temp_dir.join("spr/missile")).expect("create spr dir");
    std::fs::write(
        temp_dir.join("spr/missile/emerald.spr"),
        build_solid_4x4_spr([0, 220, 80]),
    )
    .expect("write emerald.spr");
    std::fs::write(
        temp_dir.join("image/effect/sfx/bolt_norm.3e"),
        build_single_type1_3e(br"\spr\missile\emerald.spr"),
    )
    .expect("write bolt_norm.3e");
    std::fs::write(
        temp_dir.join("image/effect/sfx/mesh_box.mesh"),
        build_synthetic_mesh_3v_1f(),
    )
    .expect("write mesh_box.mesh");
    std::fs::write(
        temp_dir.join("image/effect/sfx/mesh_box.ani"),
        build_empty_ani(),
    )
    .expect("write mesh_box.ani");
    std::fs::write(
        temp_dir.join("image/effect/sfx/type6_mesh.3e"),
        build_single_type6_3e(
            br"\spr\missile\emerald.spr",
            br"\image\effect\sfx\mesh_box.mesh",
            br"\image\effect\sfx\mesh_box.ani",
        ),
    )
    .expect("write type6_mesh.3e");
    let vfs = Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));
    (temp_dir, vfs)
}

fn make_missile_frame() -> RenderFrame {
    let mut frame = RenderFrame::default();
    frame.missiles.push(MissileRenderDescriptor {
        def_id: 1,
        phase: MissilePhase::Fly,
        world_mps: (500, 420),
        height: 0,
        dir: 0,
        sfx_raw: b"bolt_norm.3e,bolt_crit.3e".to_vec(),
        elapsed_ms: 0.0,
        crit: false,
    });
    frame
}

fn make_mixed_type1_and_type6_frame() -> RenderFrame {
    let mut frame = make_missile_frame();
    frame.missiles.push(MissileRenderDescriptor {
        def_id: 2,
        phase: MissilePhase::Fly,
        world_mps: (520, 420),
        height: 0,
        dir: 0,
        sfx_raw: b"type6_mesh.3e".to_vec(),
        elapsed_ms: 0.0,
        crit: false,
    });
    frame
}

#[test]
fn world_renderer_map_changed_and_clear_map_cache_prune_stale_caches() {
    let Some(client_vfs) = base_client_vfs() else {
        eprintln!("Skipping test: {} not found", REAL_CLIENT_DIR);
        return;
    };
    let (temp_dir, vfs) = setup_synthetic_vfx_vfs();
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext");
    let (_target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let sim = WorldSimulation::new(client_vfs).expect("WorldSimulation");

    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    let wor = WorFile::parse(b"[MAIN]\nrect=0,0,4,4\n").expect("parse wor");
    let grid_map1 = ActiveRegionGrid::with_wor(1, b"map1".to_vec(), wor.clone());
    let grid_map2 = ActiveRegionGrid::with_wor(2, b"map2".to_vec(), wor);
    let missile_frame = make_mixed_type1_and_type6_frame();
    let empty_frame = RenderFrame::default();

    // Frame 1 on map 1 populates Type-1 & Type-6 VFX, mesh/ani, and texture caches.
    world_renderer.render_world(
        &ctx,
        &target_view,
        CLEAR_COLOR,
        &WorldRenderInputs {
            map_generation: 1,
            camera: &camera,
            region_grid: Some(&grid_map1),
            render_frame: Some(&missile_frame),
            vfs: Some(&vfs),
            sim: &sim,
            local_pos_mps: None,
            local_attacking: false,
        },
        100,
    );
    let populated = world_renderer.cache_stats_for_test();
    assert_eq!(populated.effect_3e_len, 2);
    assert_eq!(populated.spr_len, 1);
    assert_eq!(populated.spr_frame_len, 1);
    assert_eq!(populated.tex_cache_len, 1);
    assert_eq!(populated.mesh_len, 1);
    assert_eq!(populated.ani_len, 1);
    assert_eq!(populated.type6_model_len, 1);

    // Frame 2 transitions to map 2 with no missiles -> stale caches pruned.
    world_renderer.render_world(
        &ctx,
        &target_view,
        CLEAR_COLOR,
        &WorldRenderInputs {
            map_generation: 2,
            camera: &camera,
            region_grid: Some(&grid_map2),
            render_frame: Some(&empty_frame),
            vfs: Some(&vfs),
            sim: &sim,
            local_pos_mps: None,
            local_attacking: false,
        },
        200,
    );
    let after_map_change = world_renderer.cache_stats_for_test();
    assert_eq!(after_map_change.effect_3e_len, 0);
    assert_eq!(after_map_change.spr_len, 0);
    assert_eq!(after_map_change.spr_frame_len, 0);
    assert_eq!(after_map_change.tex_cache_len, 0);
    assert_eq!(after_map_change.mesh_len, 0);
    assert_eq!(after_map_change.ani_len, 0);
    assert_eq!(after_map_change.type6_model_len, 0);

    // Repopulate on map 2, then verify clear_map_cache() also prunes all stale caches.
    world_renderer.render_world(
        &ctx,
        &target_view,
        CLEAR_COLOR,
        &WorldRenderInputs {
            map_generation: 2,
            camera: &camera,
            region_grid: Some(&grid_map2),
            render_frame: Some(&missile_frame),
            vfs: Some(&vfs),
            sim: &sim,
            local_pos_mps: None,
            local_attacking: false,
        },
        300,
    );
    let repopulated = world_renderer.cache_stats_for_test();
    assert_eq!(repopulated.tex_cache_len, 1);
    assert_eq!(repopulated.mesh_len, 1);
    assert_eq!(repopulated.ani_len, 1);
    assert_eq!(repopulated.type6_model_len, 1);

    world_renderer.clear_map_cache();
    let after_clear = world_renderer.cache_stats_for_test();
    assert_eq!(after_clear.effect_3e_len, 0);
    assert_eq!(after_clear.spr_len, 0);
    assert_eq!(after_clear.spr_frame_len, 0);
    assert_eq!(after_clear.tex_cache_len, 0);
    assert_eq!(after_clear.mesh_len, 0);
    assert_eq!(after_clear.ani_len, 0);
    assert_eq!(after_clear.type6_model_len, 0);

    drop(world_renderer);
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn world_renderer_decode_cached_spr_frame_reuploads_after_tex_cache_eviction() {
    let Some(client_vfs) = base_client_vfs() else {
        eprintln!("Skipping test: {} not found", REAL_CLIENT_DIR);
        return;
    };
    let (temp_dir, vfs) = setup_synthetic_vfx_vfs();
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let sim = WorldSimulation::new(client_vfs).expect("WorldSimulation");

    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));
    let missile_frame = make_missile_frame();

    let inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&missile_frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 100);
    let px1 = pixel_at(&readback_rgba8(&ctx, &target_tex, 128, 128), 128, 64, 64);
    assert!(
        px1[1] >= 180 && px1[0] <= 40,
        "expected green missile sprite on initial render, got {px1:?}"
    );

    // Evict tex_cache while leaving spr_frame_cache populated.
    let evicted = world_renderer.evict_tex_cache_for_test(u64::MAX, 0);
    assert_eq!(evicted.len(), 1);
    let mid_stats = world_renderer.cache_stats_for_test();
    assert_eq!(mid_stats.spr_frame_len, 1);
    assert_eq!(mid_stats.tex_cache_len, 0);

    // Re-rendering the same frame must detect the evicted tex_key, re-upload, and render green (not white fallback).
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 120);
    assert_eq!(world_renderer.cache_stats_for_test().tex_cache_len, 1);
    let px2 = pixel_at(&readback_rgba8(&ctx, &target_tex, 128, 128), 128, 64, 64);
    assert!(
        px2[1] >= 180 && px2[0] <= 40,
        "expected green missile sprite after tex_cache eviction re-upload, got {px2:?}"
    );

    drop(world_renderer);
    let _ = std::fs::remove_dir_all(&temp_dir);
}

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use jx2_combat::MissilePhase;
use jx2_render::{GraphicsContext, IsometricCamera, RenderConfig, EFFECT_3E_MAGIC_3DE, SPR_MAGIC};
use jx2_screens::world_renderer::resolve_sfx_virtual_path;
use jx2_screens::{WorldGpuRenderer, WorldRenderInputs};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    MissileRenderDescriptor, RenderFrame, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 0.04,
    g: 0.07,
    b: 0.10,
    a: 1.0,
};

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

fn create_offscreen_target(
    ctx: &GraphicsContext,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("skill_vfx_gpu_offscreen_target"),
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
        label: Some("skill_vfx_gpu_readback_staging"),
        size: u64::from(padded_bytes_per_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("skill_vfx_gpu_readback_encoder"),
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
    let _ = ctx.device().poll(wgpu::PollType::wait_indefinitely());
    rx.recv()
        .expect("readback channel closed")
        .expect("readback map_async failed");

    let mapped = slice.get_mapped_range().expect("get_mapped_range failed");
    let mut out = Vec::with_capacity((unpadded_bytes_per_row * height) as usize);
    for row in 0..height as usize {
        let start = row * padded_bytes_per_row as usize;
        out.extend_from_slice(&mapped[start..start + unpadded_bytes_per_row as usize]);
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
    out.extend_from_slice(&4u16.to_le_bytes()); // width
    out.extend_from_slice(&4u16.to_le_bytes()); // height
    out.extend_from_slice(&0u16.to_le_bytes()); // center_x
    out.extend_from_slice(&0u16.to_le_bytes()); // center_y
    out.extend_from_slice(&1u16.to_le_bytes()); // frame_count
    out.extend_from_slice(&256u16.to_le_bytes()); // color_count
    out.extend_from_slice(&1u16.to_le_bytes()); // directions
    out.extend_from_slice(&1u16.to_le_bytes()); // interval
    out.extend_from_slice(&[0u8; 12]); // reserved

    let mut palette = vec![0u8; 256 * 3];
    palette[3] = rgb[0];
    palette[4] = rgb[1];
    palette[5] = rgb[2];
    out.extend_from_slice(&palette);

    let mut frame_bytes = Vec::new();
    frame_bytes.extend_from_slice(&4u16.to_le_bytes()); // fw
    frame_bytes.extend_from_slice(&4u16.to_le_bytes()); // fh
    frame_bytes.extend_from_slice(&0i16.to_le_bytes()); // ox
    frame_bytes.extend_from_slice(&0i16.to_le_bytes()); // oy
    for _ in 0..4 {
        frame_bytes.extend_from_slice(&[4, 255, 1, 1, 1, 1]);
    }

    out.extend_from_slice(&0u32.to_le_bytes()); // SPROFFS offset
    out.extend_from_slice(&(frame_bytes.len() as u32).to_le_bytes()); // SPROFFS length
    out.extend_from_slice(&frame_bytes);
    out
}

fn build_single_type1_3e(spr_path: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(EFFECT_3E_MAGIC_3DE);
    out.extend_from_slice(&0u32.to_le_bytes()); // version
    out.extend_from_slice(&1u32.to_le_bytes()); // num_emitters
    out.extend_from_slice(&1000u32.to_le_bytes()); // duration_ms
    out.extend_from_slice(&18.0f32.to_le_bytes()); // frame_rate
    out.extend_from_slice(&[0u8; 12]); // header padding to 32 bytes

    let mut emitter = vec![0u8; 144];
    emitter[0] = 1; // non-type-6 emitter
    emitter[4..9].copy_from_slice(b"spark");
    emitter[0x44..0x44 + spr_path.len()].copy_from_slice(spr_path);
    out.extend_from_slice(&emitter);

    // 6 empty keyframe track counts
    out.extend_from_slice(&[0u8; 24]);
    out
}

#[test]
fn resolve_sfx_virtual_path_handles_relative_and_comma_delimited() {
    assert_eq!(resolve_sfx_virtual_path(b"", false), None);
    assert_eq!(resolve_sfx_virtual_path(b"   \t ", true), None);

    assert_eq!(
        resolve_sfx_virtual_path(b"fireball.3e", false),
        Some(br"\image\effect\sfx\fireball.3e".to_vec())
    );
    assert_eq!(
        resolve_sfx_virtual_path(b"  fireball.3e , fireball_crit.3e  ", false),
        Some(br"\image\effect\sfx\fireball.3e".to_vec())
    );
    assert_eq!(
        resolve_sfx_virtual_path(b"  fireball.3e , fireball_crit.3e  ", true),
        Some(br"\image\effect\sfx\fireball_crit.3e".to_vec())
    );
    assert_eq!(
        resolve_sfx_virtual_path(b"fireball.3e,", true),
        Some(br"\image\effect\sfx\fireball.3e".to_vec())
    );
    assert_eq!(
        resolve_sfx_virtual_path(br"\spr\missile\cyan.spr", false),
        Some(br"\spr\missile\cyan.spr".to_vec())
    );
    assert_eq!(
        resolve_sfx_virtual_path(b"/spr/missile/cyan.spr", false),
        Some(b"/spr/missile/cyan.spr".to_vec())
    );
}

#[test]
fn headless_relative_comma_type1_3e_renders_textured_non_fallback_pixels() {
    let Some(client_vfs) = base_client_vfs() else {
        eprintln!("Skipping test: {} not found", REAL_CLIENT_DIR);
        return;
    };
    static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(1);
    let temp_dir = std::env::temp_dir().join(format!(
        "jx2_skill_vfx_gpu_test_{}_{}",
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

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let vfs = Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));
    let sim = WorldSimulation::new(client_vfs).expect("WorldSimulation must initialize");

    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    let mut frame = RenderFrame::default();
    frame.missiles.push(MissileRenderDescriptor {
        def_id: 1,
        phase: MissilePhase::Fly,
        world_mps: (500, 420),
        height: 0,
        dir: 0,
        sfx_raw: b"bolt_norm.3e,bolt_crit.3e".to_vec(),
    });

    let inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 100);

    let pixels = readback_rgba8(&ctx, &target_tex, 128, 128);
    let px = pixel_at(&pixels, 128, 64, 64);
    assert!(
        px[1] >= 180 && px[0] <= 40,
        "relative comma-delimited type-1 .3e must render green emerald.spr texture, got {px:?}"
    );

    world_renderer.clear_map_cache();
    drop(world_renderer);
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn headless_real_missle_res_3e_renders_textured_non_fallback_pixels() {
    let Some(vfs) = base_client_vfs() else {
        eprintln!("Skipping real client test: {} not found", REAL_CLIENT_DIR);
        return;
    };

    let missle_res_bytes = vfs
        .read_file_by_hash(jx2_vfs::hash_bytes(br"\settings\skill\missle_res.txt"))
        .expect("read missle_res.txt");
    let mut chosen_any_sfx: Option<Vec<u8>> = None;
    let mut chosen_non_type6_only_sfx: Option<Vec<u8>> = None;

    for line in missle_res_bytes.split(|&b| b == b'\n').skip(1) {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        for cell in line.split(|&b| b == b'\t') {
            let Some(resolved) = resolve_sfx_virtual_path(cell, false) else {
                continue;
            };
            if resolved.len() < 3 || !resolved[resolved.len() - 3..].eq_ignore_ascii_case(b".3e") {
                continue;
            }
            let Ok(bytes) = vfs.read_file_by_hash(jx2_vfs::hash_bytes(&resolved)) else {
                continue;
            };
            let Ok(fx) = jx2_render::Effect3eFile::parse(&bytes) else {
                continue;
            };
            let Some(spr_path) = fx
                .emitters
                .iter()
                .find_map(|e| e.spr_path.as_ref().filter(|p| !p.is_empty()))
            else {
                continue;
            };
            let Ok(spr_bytes) = jx2_render::read_vfs_gbk(&vfs, spr_path) else {
                continue;
            };
            let Ok(spr) = jx2_render::SprFile::parse(&spr_bytes) else {
                continue;
            };
            let Ok(frame0) = spr.decode_frame(0) else {
                continue;
            };
            let has_visible_texel = frame0.width > 0
                && frame0.height > 0
                && frame0.rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 0);
            if !has_visible_texel {
                continue;
            }

            if chosen_any_sfx.is_none() {
                chosen_any_sfx = Some(cell.to_vec());
            }
            let is_non_type6_only =
                !fx.emitters.is_empty() && fx.emitters.iter().all(|e| e.emitter_type != 6);
            if is_non_type6_only && chosen_non_type6_only_sfx.is_none() {
                chosen_non_type6_only_sfx = Some(cell.to_vec());
            }
            if chosen_any_sfx.is_some() && chosen_non_type6_only_sfx.is_some() {
                break;
            }
        }
        if chosen_any_sfx.is_some() && chosen_non_type6_only_sfx.is_some() {
            break;
        }
    }

    let sfx_raw = chosen_non_type6_only_sfx
        .or(chosen_any_sfx)
        .expect("expected at least one resolvable missle_res.txt .3e with decodable frame-0 .SPR");

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");

    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    let mut fallback_frame = RenderFrame::default();
    fallback_frame.missiles.push(MissileRenderDescriptor {
        def_id: 7,
        phase: MissilePhase::Fly,
        world_mps: (500, 420),
        height: 0,
        dir: 0,
        sfx_raw: Vec::new(),
    });
    let fallback_inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&fallback_frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &fallback_inputs, 100);
    let fallback_pixels = readback_rgba8(&ctx, &target_tex, 128, 128);

    let mut frame = RenderFrame::default();
    frame.missiles.push(MissileRenderDescriptor {
        def_id: 7,
        phase: MissilePhase::Fly,
        world_mps: (500, 420),
        height: 0,
        dir: 0,
        sfx_raw,
    });
    let inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 100);
    let pixels = readback_rgba8(&ctx, &target_tex, 128, 128);

    let clear_px = [
        (CLEAR_COLOR.r * 255.0).round() as u8,
        (CLEAR_COLOR.g * 255.0).round() as u8,
        (CLEAR_COLOR.b * 255.0).round() as u8,
        255u8,
    ];
    let has_fallback_non_clear = (48..80)
        .flat_map(|y| (48..80).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&fallback_pixels, 128, x, y) != clear_px);
    assert!(
        has_fallback_non_clear,
        "fallback reference frame must draw visible golden square"
    );
    let has_non_clear = (48..80)
        .flat_map(|y| (48..80).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&pixels, 128, x, y) != clear_px);
    assert!(
        has_non_clear,
        "real missle_res.txt .3e entry must render visible pixels"
    );
    assert_ne!(
        pixels, fallback_pixels,
        "real missle_res.txt .3e entry must render textured pixels rather than the flat golden fallback square"
    );

    world_renderer.clear_map_cache();
}

#[test]
fn headless_local_attacking_emits_no_synthetic_cyan_blade_trail() {
    let Some(vfs) = base_client_vfs() else {
        eprintln!("Skipping test: {} not found", REAL_CLIENT_DIR);
        return;
    };
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let sim = WorldSimulation::new(vfs).expect("WorldSimulation must initialize");

    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    let frame = RenderFrame::default();
    let inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: None,
        sim: &sim,
        local_pos_mps: Some((500.0, 500.0)),
        local_attacking: true,
    };

    for ts in [100, 132, 164] {
        world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, ts);
    }

    let pixels = readback_rgba8(&ctx, &target_tex, 128, 128);
    let expected_clear = [
        (CLEAR_COLOR.r * 255.0).round() as u8,
        (CLEAR_COLOR.g * 255.0).round() as u8,
        (CLEAR_COLOR.b * 255.0).round() as u8,
        255u8,
    ];
    for y in 0..128 {
        for x in 0..128 {
            let px = pixel_at(&pixels, 128, x, y);
            assert_eq!(
                px, expected_clear,
                "local_attacking must not emit synthetic cyan BladeTrail at ({x}, {y}), got {px:?}"
            );
        }
    }

    world_renderer.clear_map_cache();
}

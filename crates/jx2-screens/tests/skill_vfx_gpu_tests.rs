use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use jx2_combat::MissilePhase;
use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket, WireAttackTarget};
use jx2_render::coords::RegionCoord;
use jx2_render::{GraphicsContext, IsometricCamera, RenderConfig, EFFECT_3E_MAGIC_3DE, SPR_MAGIC};
use jx2_screens::world_renderer::resolve_sfx_virtual_path;
use jx2_screens::{WorldGpuRenderer, WorldRenderInputs};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    ActiveCastState, MissileRenderDescriptor, NpcCommand, RenderFrame, SkillEffectRenderDescriptor,
    WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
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
        elapsed_ms: 0.0,
        crit: false,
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
        sfx_raw: br"\effect\missile\missing_fly_fallback.3e".to_vec(),
        elapsed_ms: 0.0,
        crit: false,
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
        elapsed_ms: 0.0,
        crit: false,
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

fn build_two_frame_4x4_spr(rgb0: [u8; 3], rgb1: [u8; 3], interval_ticks: u16) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&SPR_MAGIC);
    out.extend_from_slice(&4u16.to_le_bytes()); // width
    out.extend_from_slice(&4u16.to_le_bytes()); // height
    out.extend_from_slice(&0u16.to_le_bytes()); // center_x
    out.extend_from_slice(&0u16.to_le_bytes()); // center_y
    out.extend_from_slice(&2u16.to_le_bytes()); // frame_count
    out.extend_from_slice(&256u16.to_le_bytes()); // color_count
    out.extend_from_slice(&1u16.to_le_bytes()); // directions
    out.extend_from_slice(&interval_ticks.to_le_bytes()); // interval
    out.extend_from_slice(&[0u8; 12]);

    let mut palette = vec![0u8; 256 * 3];
    palette[3] = rgb0[0];
    palette[4] = rgb0[1];
    palette[5] = rgb0[2];
    palette[6] = rgb1[0];
    palette[7] = rgb1[1];
    palette[8] = rgb1[2];
    out.extend_from_slice(&palette);

    let build_frame = |pal_idx: u8| -> Vec<u8> {
        let mut frame = Vec::new();
        frame.extend_from_slice(&4u16.to_le_bytes());
        frame.extend_from_slice(&4u16.to_le_bytes());
        frame.extend_from_slice(&0i16.to_le_bytes());
        frame.extend_from_slice(&0i16.to_le_bytes());
        for _ in 0..4 {
            frame.extend_from_slice(&[4, 255, pal_idx, pal_idx, pal_idx, pal_idx]);
        }
        frame
    };
    let f0 = build_frame(1);
    let f1 = build_frame(2);

    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(f0.len() as u32).to_le_bytes());
    out.extend_from_slice(&(f0.len() as u32).to_le_bytes());
    out.extend_from_slice(&(f1.len() as u32).to_le_bytes());
    out.extend_from_slice(&f0);
    out.extend_from_slice(&f1);
    out
}

fn write_empty_track_counts(out: &mut Vec<u8>) {
    out.extend_from_slice(&[0u8; 24]);
}

#[test]
fn headless_multi_emitter_3e_renders_layers_and_animates_spr_and_tracks() {
    let Some(client_vfs) = base_client_vfs() else {
        eprintln!("Skipping test: {} not found", REAL_CLIENT_DIR);
        return;
    };
    static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(100);
    let temp_dir = std::env::temp_dir().join(format!(
        "jx2_skill_vfx_multi_{}_{}",
        std::process::id(),
        NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(temp_dir.join("image/effect/sfx")).expect("create sfx dir");
    std::fs::create_dir_all(temp_dir.join("spr/missile")).expect("create spr dir");

    // Emitter 0 SPR: 2 frames (frame 0 = red, frame 1 = blue), interval = 1 tick (~55.56ms).
    std::fs::write(
        temp_dir.join("spr/missile/anim_rb.spr"),
        build_two_frame_4x4_spr([220, 20, 20], [20, 20, 220], 1),
    )
    .expect("write anim_rb.spr");
    // Emitter 1 SPR: 1 frame solid white (tinted by color/alpha tracks).
    std::fs::write(
        temp_dir.join("spr/missile/solid_w.spr"),
        build_solid_4x4_spr([240, 240, 240]),
    )
    .expect("write solid_w.spr");

    // Build 2-emitter .3e (duration = 200ms):
    // Emitter 0: base_offset = [-24, 0, 0], base_size = [12, 12], spr = \spr\missile\anim_rb.spr
    // Emitter 1: base_offset = [0, 0, 0], base_size = [12, 12], spr = \spr\missile\solid_w.spr,
    //            Track 0 (pos): [24, 0, 0] @ 0ms -> [48, 0, 0] @ 200ms,
    //            Track 1 (Y-axis rotation): 0.0 @ 0ms -> -1.5 @ 200ms (must not cull),
    //            Track 2 (color): green [0,255,0,255] @ 0ms -> yellow [0,255,255,255] @ 200ms,
    //            Track 3 (scale): [1.0, 1.0, 1.0] @ 0ms -> [1.5, 1.5, 1.5] @ 200ms,
    //            Track 4 (step visibility): 1 @ 0ms -> 1 @ 200ms.
    let mut fx_bytes = Vec::new();
    fx_bytes.extend_from_slice(EFFECT_3E_MAGIC_3DE);
    fx_bytes.extend_from_slice(&0u32.to_le_bytes()); // version
    fx_bytes.extend_from_slice(&2u32.to_le_bytes()); // num_emitters
    fx_bytes.extend_from_slice(&200u32.to_le_bytes()); // duration_ms
    fx_bytes.extend_from_slice(&18.0f32.to_le_bytes()); // frame_rate
    fx_bytes.extend_from_slice(&[0u8; 12]);

    let mut emit0 = vec![0u8; 144];
    emit0[0] = 1;
    emit0[0x24..0x28].copy_from_slice(&(-24.0f32).to_le_bytes());
    emit0[0x30..0x34].copy_from_slice(&12.0f32.to_le_bytes());
    emit0[0x34..0x38].copy_from_slice(&12.0f32.to_le_bytes());
    let spr0 = br"\spr\missile\anim_rb.spr";
    emit0[0x44..0x44 + spr0.len()].copy_from_slice(spr0);
    emit0[0x88..0x8c].copy_from_slice(&(1000.0f32 / 18.0).to_le_bytes());
    fx_bytes.extend_from_slice(&emit0);

    let mut emit1 = vec![0u8; 144];
    emit1[0] = 2;
    emit1[0x30..0x34].copy_from_slice(&12.0f32.to_le_bytes());
    emit1[0x34..0x38].copy_from_slice(&12.0f32.to_le_bytes());
    let spr1 = br"\spr\missile\solid_w.spr";
    emit1[0x44..0x44 + spr1.len()].copy_from_slice(spr1);
    fx_bytes.extend_from_slice(&emit1);

    // Emitter 0 tracks: empty.
    write_empty_track_counts(&mut fx_bytes);
    // Emitter 1 tracks: k0=2 (pos), k1=2 (Y rotation), k2=2 (color), k3=2 (scale), k4=2 (visibility), k5=0.
    for count in [2u32, 2, 2, 2, 2, 0] {
        fx_bytes.extend_from_slice(&count.to_le_bytes());
    }
    // Track 0 (pos)
    for p in [[24.0f32, 0.0, 0.0], [48.0f32, 0.0, 0.0]] {
        for c in p {
            fx_bytes.extend_from_slice(&c.to_le_bytes());
        }
    }
    fx_bytes.extend_from_slice(&0u32.to_le_bytes());
    fx_bytes.extend_from_slice(&200u32.to_le_bytes());
    // Track 1 (Y-axis rotation: 0.0 -> -1.5, must not cull emitter)
    fx_bytes.extend_from_slice(&0.0f32.to_le_bytes());
    fx_bytes.extend_from_slice(&(-1.5f32).to_le_bytes());
    fx_bytes.extend_from_slice(&0u32.to_le_bytes());
    fx_bytes.extend_from_slice(&200u32.to_le_bytes());
    // Track 2 (color: [b, g, r, a])
    fx_bytes.extend_from_slice(&[0u8, 255, 0, 255]);
    fx_bytes.extend_from_slice(&[0u8, 255, 255, 255]);
    fx_bytes.extend_from_slice(&0u32.to_le_bytes());
    fx_bytes.extend_from_slice(&200u32.to_le_bytes());
    // Track 3 (3D scale [sx, sy, sz])
    for s in [[1.0f32, 1.0, 1.0], [1.5f32, 1.5, 1.5]] {
        for c in s {
            fx_bytes.extend_from_slice(&c.to_le_bytes());
        }
    }
    fx_bytes.extend_from_slice(&0u32.to_le_bytes());
    fx_bytes.extend_from_slice(&200u32.to_le_bytes());
    // Track 4 (step visibility flag u32 != 0)
    fx_bytes.extend_from_slice(&1u32.to_le_bytes());
    fx_bytes.extend_from_slice(&1u32.to_le_bytes());
    fx_bytes.extend_from_slice(&0u32.to_le_bytes());
    fx_bytes.extend_from_slice(&200u32.to_le_bytes());

    std::fs::write(temp_dir.join("image/effect/sfx/multi.3e"), &fx_bytes).expect("write multi.3e");

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let vfs = Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));
    let sim = WorldSimulation::new(client_vfs).expect("WorldSimulation must initialize");

    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    // At elapsed_ms = 0: Emitter 0 is at x = 40 (red, frame 0); Emitter 1 at x = 88 (green).
    let mut frame_t0 = RenderFrame::default();
    frame_t0.skill_effects.push(SkillEffectRenderDescriptor {
        raw_sfx_path: b"multi.3e".to_vec(),
        world_mps: (500, 420),
        height: 0,
        elapsed_ms: 0.0,
        looping: false,
        crit: false,
        socket_world_transform: None,
        dir: 0,
        rotate_by_dir: false,
        render_below_entity: false,
    });
    let inputs_t0 = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame_t0),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_t0, 100);
    let px_t0 = readback_rgba8(&ctx, &target_tex, 128, 128);

    let clear_px = [
        (CLEAR_COLOR.r * 255.0).round() as u8,
        (CLEAR_COLOR.g * 255.0).round() as u8,
        (CLEAR_COLOR.b * 255.0).round() as u8,
        255u8,
    ];
    let left_t0 = pixel_at(&px_t0, 128, 40, 64);
    let right_start_t0 = pixel_at(&px_t0, 128, 88, 64);
    assert_eq!(
        pixel_at(&px_t0, 128, 95, 64),
        clear_px,
        "at t=0ms Track 3 scale 1.0 gives half-width 6px around x=88, so x=95 must remain clear"
    );
    assert!(
        left_t0[0] >= 180 && left_t0[2] <= 60,
        "at t=0ms emitter 0 must render SPR frame 0 (red) at x=40, got {left_t0:?}"
    );
    assert!(
        right_start_t0[1] >= 180 && right_start_t0[0] <= 60,
        "at t=0ms emitter 1 must render green at x=88 even with Track 1 rotation 0.0, got {right_start_t0:?}"
    );

    // At elapsed_ms = 200ms (one-shot):
    // - Emitter 0 SPR wraps: floor(200 / 55.556) = 3, 3 % 2 = 1 -> frame 1 (blue).
    // - Emitter 1 pos track reaches [48, 0, 0] -> x = 112 (yellow from color track),
    //   Track 1 Y-rotation (-1.5 rad) turns the type-2 vertical quad nearly edge-on horizontally,
    //   and Track 3 scale [1.5, 1.5, 1.5] expands vertical height from 12px to 18px (half-height 9px -> (112, 71) covered).
    let mut frame_t200 = RenderFrame::default();
    frame_t200.skill_effects.push(SkillEffectRenderDescriptor {
        raw_sfx_path: b"multi.3e".to_vec(),
        world_mps: (500, 420),
        height: 0,
        elapsed_ms: 200.0,
        looping: false,
        crit: false,
        socket_world_transform: None,
        dir: 0,
        rotate_by_dir: false,
        render_below_entity: false,
    });
    let inputs_t200 = WorldRenderInputs {
        render_frame: Some(&frame_t200),
        ..inputs_t0
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_t200, 300);
    let px_t200 = readback_rgba8(&ctx, &target_tex, 128, 128);

    let left_t200 = pixel_at(&px_t200, 128, 40, 64);
    let right_end_t200 = pixel_at(&px_t200, 128, 112, 64);
    let right_scaled_edge_t200 = pixel_at(&px_t200, 128, 112, 71);
    let right_old_t200 = pixel_at(&px_t200, 128, 88, 64);
    assert!(
        left_t200[2] >= 180 && left_t200[0] <= 60,
        "at t=200ms emitter 0 must advance to SPR frame 1 (blue) at x=40, got {left_t200:?}"
    );
    assert!(
        right_end_t200[0] >= 150 && right_end_t200[1] >= 180 && right_end_t200[2] <= 60,
        "at t=200ms emitter 1 tracks must move yellow quad to x=112, got {right_end_t200:?}"
    );
    assert!(
        right_scaled_edge_t200[0] >= 150
            && right_scaled_edge_t200[1] >= 180
            && right_scaled_edge_t200[2] <= 60,
        "at t=200ms Track 3 scale 1.5 must expand emitter 1 vertically to (112, 71), got {right_scaled_edge_t200:?}"
    );
    assert_ne!(
        right_old_t200, right_start_t0,
        "emitter 1 must vacate x=88 after pos track advances to x=112"
    );

    // Verify looping wraps track time back to 0 when elapsed_ms == duration_ms (200 % 200 == 0).
    let mut frame_loop = RenderFrame::default();
    frame_loop.skill_effects.push(SkillEffectRenderDescriptor {
        raw_sfx_path: b"multi.3e".to_vec(),
        world_mps: (500, 420),
        height: 0,
        elapsed_ms: 200.0,
        looping: true,
        crit: false,
        socket_world_transform: None,
        dir: 0,
        rotate_by_dir: false,
        render_below_entity: false,
    });
    let inputs_loop = WorldRenderInputs {
        render_frame: Some(&frame_loop),
        ..inputs_t0
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_loop, 350);
    let px_loop = readback_rgba8(&ctx, &target_tex, 128, 128);
    let right_loop = pixel_at(&px_loop, 128, 88, 64);
    assert!(
        right_loop[1] >= 180 && right_loop[0] <= 60,
        "looping at elapsed_ms=200ms (mod 200 == 0) must wrap emitter 1 back to green at x=88, got {right_loop:?}"
    );

    world_renderer.clear_map_cache();
    drop(world_renderer);
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn headless_track4_step_visibility_hides_before_keyframe_and_track1_rotation_does_not_cull() {
    let Some(client_vfs) = base_client_vfs() else {
        eprintln!("Skipping test: {} not found", REAL_CLIENT_DIR);
        return;
    };
    static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(200);
    let temp_dir = std::env::temp_dir().join(format!(
        "jx2_skill_vfx_track4_step_{}_{}",
        std::process::id(),
        NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(temp_dir.join("image/effect/sfx")).expect("create sfx dir");
    std::fs::create_dir_all(temp_dir.join("spr/missile")).expect("create spr dir");

    std::fs::write(
        temp_dir.join("spr/missile/delayed.spr"),
        build_solid_4x4_spr([0, 220, 80]),
    )
    .expect("write delayed.spr");

    let mut fx_bytes = Vec::new();
    fx_bytes.extend_from_slice(EFFECT_3E_MAGIC_3DE);
    fx_bytes.extend_from_slice(&0u32.to_le_bytes()); // version
    fx_bytes.extend_from_slice(&1u32.to_le_bytes()); // num_emitters
    fx_bytes.extend_from_slice(&1000u32.to_le_bytes()); // duration_ms
    fx_bytes.extend_from_slice(&18.0f32.to_le_bytes()); // frame_rate
    fx_bytes.extend_from_slice(&[0u8; 12]);

    let mut emit0 = vec![0u8; 144];
    emit0[0] = 1;
    emit0[0x30..0x34].copy_from_slice(&16.0f32.to_le_bytes());
    emit0[0x34..0x38].copy_from_slice(&16.0f32.to_le_bytes());
    let spr0 = br"\spr\missile\delayed.spr";
    emit0[0x44..0x44 + spr0.len()].copy_from_slice(spr0);
    fx_bytes.extend_from_slice(&emit0);

    // Track counts: k0=0, k1=2 (rotation -0.5 -> 0.0), k2=0, k3=0 (default scale [1,1,1]), k4=2 (0 -> 1 @ 500ms), k5=0.
    for count in [0u32, 2, 0, 0, 2, 0] {
        fx_bytes.extend_from_slice(&count.to_le_bytes());
    }
    // Track 1 (Y-axis rotation)
    fx_bytes.extend_from_slice(&(-0.5f32).to_le_bytes());
    fx_bytes.extend_from_slice(&0.0f32.to_le_bytes());
    fx_bytes.extend_from_slice(&0u32.to_le_bytes());
    fx_bytes.extend_from_slice(&1000u32.to_le_bytes());
    // Track 4 (step visibility: 0 @ 0ms, 1 @ 500ms)
    fx_bytes.extend_from_slice(&0u32.to_le_bytes());
    fx_bytes.extend_from_slice(&1u32.to_le_bytes());
    fx_bytes.extend_from_slice(&0u32.to_le_bytes());
    fx_bytes.extend_from_slice(&500u32.to_le_bytes());

    std::fs::write(temp_dir.join("image/effect/sfx/delayed.3e"), &fx_bytes)
        .expect("write delayed.3e");

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let vfs = Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));
    let sim = WorldSimulation::new(client_vfs).expect("WorldSimulation must initialize");

    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    let clear_px = [
        (CLEAR_COLOR.r * 255.0).round() as u8,
        (CLEAR_COLOR.g * 255.0).round() as u8,
        (CLEAR_COLOR.b * 255.0).round() as u8,
        255u8,
    ];

    let mut frame_250 = RenderFrame::default();
    frame_250.skill_effects.push(SkillEffectRenderDescriptor {
        raw_sfx_path: b"delayed.3e".to_vec(),
        world_mps: (500, 420),
        height: 0,
        elapsed_ms: 250.0,
        looping: false,
        crit: false,
        socket_world_transform: None,
        dir: 0,
        rotate_by_dir: false,
        render_below_entity: false,
    });
    let inputs_250 = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame_250),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_250, 100);
    let px_250 = readback_rgba8(&ctx, &target_tex, 128, 128);
    assert_eq!(
        pixel_at(&px_250, 128, 64, 64),
        clear_px,
        "at t=250ms before Track 4 keyframe 500ms, step visibility must keep emitter hidden (no linear fade-in)"
    );

    let mut frame_500 = RenderFrame::default();
    frame_500.skill_effects.push(SkillEffectRenderDescriptor {
        raw_sfx_path: b"delayed.3e".to_vec(),
        world_mps: (500, 420),
        height: 0,
        elapsed_ms: 500.0,
        looping: false,
        crit: false,
        socket_world_transform: None,
        dir: 0,
        rotate_by_dir: false,
        render_below_entity: false,
    });
    let inputs_500 = WorldRenderInputs {
        render_frame: Some(&frame_500),
        ..inputs_250
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_500, 200);
    let px_500 = readback_rgba8(&ctx, &target_tex, 128, 128);
    let center_500 = pixel_at(&px_500, 128, 64, 64);
    assert!(
        center_500[1] >= 180 && center_500[0] <= 40,
        "at t=500ms Track 4 visibility=1 must render green delayed.spr without Track 1 rotation culling, got {center_500:?}"
    );

    world_renderer.clear_map_cache();
    drop(world_renderer);
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn headless_missle_id_zero_skill_26_renders_skill_effect_pixels() {
    let Some(vfs) = base_client_vfs() else {
        eprintln!("Skipping real client test: {} not found", REAL_CLIENT_DIR);
        return;
    };
    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");

    let mut enc = ProtocolDispatcher::new();
    let sync_world = enc
        .encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }))
        .unwrap()
        .to_vec();
    let local_sync = enc
        .encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(
            S2cPlayerNormalSync {
                player_id: 0x1001,
                sex: 1,
                figure: 0,
                level: 30,
                camp: 1,
                raw_0b: 0,
                aux_0c: 0,
                exp_low: 0,
                exp_high: 0,
                stat_15: 0,
                stat_17: 0,
                stat_19: 0,
                stat_1b: 0,
                stat_1d: 0,
                field_1f: 0,
                life: 100,
                field_27: 0,
                mana: 100,
                field_2f: 0,
                attr_11_raw: 0,
                field_33: 0,
                map_x: 500,
                map_y: 420,
                state_flags: 0x0001,
                bag_silver: 0,
                storage_silver: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_field: 0,
                tong_flag: 0,
                stall_name: String::new(),
                name: "LocalHero".to_string(),
                secondary_name: String::new(),
                feature_flags: 0,
                player_word_ee: 0,
                anti_addiction: AntiAddictionState::default(),
                stat_f9: 0,
                stat_fd: 0,
                stat_101: 0,
                stat_105: 0,
                stat_109: 0,
                tong_name_id: 0,
            },
        )))
        .unwrap()
        .to_vec();
    assert!(sim.feed_network_frame(&sync_world));
    assert!(sim.feed_network_frame(&local_sync));

    let local_key = sim.world.local_player.expect("local player exists");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 500,
            target_y: 420,
            frames: Some(4),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 26,
            skill_level: 1,
            target: WireAttackTarget::EntityId(0x1001),
            release_frame: 2,
            total_frames: 4,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
    }

    sim.step_ticks(1);
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    let mut frame = sim.render_snapshot(&camera, 16.0);
    assert!(frame.missiles.is_empty(), "Skill 26 has MissleID == 0");
    assert!(
        !frame.skill_effects.is_empty(),
        "Skill 26 must emit LauncherBurstSFX_1 SkillEffectRenderDescriptor"
    );
    // Render only the skill_effects onto a clean offscreen target to isolate VFX pixels.
    frame.scene.clear();

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: Some((500.0, 420.0)),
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
    let has_vfx_pixels = pixels.as_chunks::<4>().0.iter().any(|&px| px != clear_px);
    assert!(
        has_vfx_pixels,
        "Skill 26 (金钟罩) LauncherBurstSFX_1 must render visible textured pixels"
    );

    world_renderer.clear_map_cache();
}

#[test]
fn headless_empty_fly_sfx_emits_no_quad_and_expired_one_shot_stops_rendering() {
    let Some(client_vfs) = base_client_vfs() else {
        eprintln!("Skipping test: {} not found", REAL_CLIENT_DIR);
        return;
    };
    static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(300);
    let temp_dir = std::env::temp_dir().join(format!(
        "jx2_skill_vfx_empty_and_expire_{}_{}",
        std::process::id(),
        NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(temp_dir.join("image/effect/sfx")).expect("create sfx dir");
    std::fs::create_dir_all(temp_dir.join("spr/missile")).expect("create spr dir");
    std::fs::write(
        temp_dir.join("spr/missile/solid_r.spr"),
        build_solid_4x4_spr([220, 40, 40]),
    )
    .expect("write solid_r.spr");
    std::fs::write(
        temp_dir.join("image/effect/sfx/oneshot.3e"),
        build_single_type1_3e(br"\spr\missile\solid_r.spr"),
    )
    .expect("write oneshot.3e");

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let vfs = Arc::new(VirtualFileSystem::new(&temp_dir, FindFileMode::DiskFirst));
    let sim = WorldSimulation::new(client_vfs).expect("WorldSimulation must initialize");

    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    let clear_px = [
        (CLEAR_COLOR.r * 255.0).round() as u8,
        (CLEAR_COLOR.g * 255.0).round() as u8,
        (CLEAR_COLOR.b * 255.0).round() as u8,
        255u8,
    ];

    // 1. Empty / whitespace FlySFX must emit zero fallback quads.
    let mut empty_sfx_frame = RenderFrame::default();
    empty_sfx_frame.missiles.push(MissileRenderDescriptor {
        def_id: 68,
        phase: MissilePhase::Fly,
        world_mps: (500, 420),
        height: 0,
        dir: 0,
        sfx_raw: Vec::new(),
        elapsed_ms: 0.0,
        crit: false,
    });
    empty_sfx_frame.missiles.push(MissileRenderDescriptor {
        def_id: 61,
        phase: MissilePhase::Fly,
        world_mps: (500, 420),
        height: 0,
        dir: 0,
        sfx_raw: b"   \t ".to_vec(),
        elapsed_ms: 0.0,
        crit: false,
    });
    let inputs_empty = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&empty_sfx_frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_empty, 100);
    let px_empty = readback_rgba8(&ctx, &target_tex, 128, 128);
    assert!(
        px_empty.as_chunks::<4>().0.iter().all(|&px| px == clear_px),
        "empty FlySFX must not draw yellow fallback square"
    );

    // 2. One-shot .3e (duration_ms = 1000) renders at elapsed_ms = 500.0 and stops once elapsed_ms > 1000.0.
    let mut active_frame = RenderFrame::default();
    active_frame
        .skill_effects
        .push(SkillEffectRenderDescriptor {
            raw_sfx_path: b"oneshot.3e".to_vec(),
            world_mps: (500, 420),
            height: 0,
            elapsed_ms: 500.0,
            looping: false,
            crit: false,
            socket_world_transform: None,
            dir: 0,
            rotate_by_dir: false,
            render_below_entity: false,
        });
    let inputs_active = WorldRenderInputs {
        render_frame: Some(&active_frame),
        ..inputs_empty
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_active, 200);
    let px_active = readback_rgba8(&ctx, &target_tex, 128, 128);
    assert!(
        px_active
            .as_chunks::<4>()
            .0
            .iter()
            .any(|&px| px != clear_px),
        "one-shot .3e must draw while elapsed_ms <= duration_ms"
    );

    let mut expired_frame = RenderFrame::default();
    expired_frame
        .skill_effects
        .push(SkillEffectRenderDescriptor {
            raw_sfx_path: b"oneshot.3e".to_vec(),
            world_mps: (500, 420),
            height: 0,
            elapsed_ms: 1050.0,
            looping: false,
            crit: false,
            socket_world_transform: None,
            dir: 0,
            rotate_by_dir: false,
            render_below_entity: false,
        });
    let inputs_expired = WorldRenderInputs {
        render_frame: Some(&expired_frame),
        ..inputs_empty
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_expired, 300);
    let px_expired = readback_rgba8(&ctx, &target_tex, 128, 128);
    assert!(
        px_expired
            .as_chunks::<4>()
            .0
            .iter()
            .all(|&px| px == clear_px),
        "expired one-shot .3e must stop drawing once elapsed_ms > duration_ms"
    );

    world_renderer.clear_map_cache();
    drop(world_renderer);
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn headless_tuy_quyen_112_fly_skips_yellow_square_and_vanish_308_a2_renders_until_expired() {
    let Some(vfs) = base_client_vfs() else {
        eprintln!("Skipping test: {} not found", REAL_CLIENT_DIR);
        return;
    };
    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");

    let mut enc = ProtocolDispatcher::new();
    let sync_world = enc
        .encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }))
        .unwrap()
        .to_vec();
    let local_sync = enc
        .encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(
            S2cPlayerNormalSync {
                player_id: 0x1001,
                sex: 1,
                figure: 0,
                level: 30,
                camp: 1,
                raw_0b: 0,
                aux_0c: 0,
                exp_low: 0,
                exp_high: 0,
                stat_15: 0,
                stat_17: 0,
                stat_19: 0,
                stat_1b: 0,
                stat_1d: 0,
                field_1f: 0,
                life: 100,
                field_27: 0,
                mana: 100,
                field_2f: 0,
                attr_11_raw: 0,
                field_33: 0,
                map_x: 500,
                map_y: 420,
                state_flags: 0x0001,
                bag_silver: 0,
                storage_silver: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_field: 0,
                tong_flag: 0,
                stall_name: String::new(),
                name: "LocalHero".to_string(),
                secondary_name: String::new(),
                feature_flags: 0,
                player_word_ee: 0,
                anti_addiction: AntiAddictionState::default(),
                stat_f9: 0,
                stat_fd: 0,
                stat_101: 0,
                stat_105: 0,
                stat_109: 0,
                tong_name_id: 0,
            },
        )))
        .unwrap()
        .to_vec();
    assert!(sim.feed_network_frame(&sync_world));
    assert!(sim.feed_network_frame(&local_sync));

    let local_key = sim.world.local_player.expect("local player exists");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 500,
            target_y: 420,
            frames: Some(23),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 112,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 500, y: 420 },
            release_frame: 19,
            total_frames: 23,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
    }

    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    // Tick 1: spawns Missile 68 at cast start with wait_ticks = 17.
    sim.step_ticks(1);
    assert_eq!(
        sim.world
            .missiles
            .iter()
            .next()
            .expect("missile 68")
            .1
            .wait_ticks,
        17
    );

    // Tick 17: Fly phase with empty FlySFX must emit zero fallback quads.
    sim.step_ticks(16);
    let mut fly_frame = sim.render_snapshot(&camera, 16.0);
    assert_eq!(fly_frame.missiles.len(), 1);
    assert_eq!(fly_frame.missiles[0].phase, MissilePhase::Fly);
    assert!(fly_frame.missiles[0].sfx_raw.is_empty());
    fly_frame.scene.clear();
    fly_frame.skill_effects.clear();

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let clear_px = [
        (CLEAR_COLOR.r * 255.0).round() as u8,
        (CLEAR_COLOR.g * 255.0).round() as u8,
        (CLEAR_COLOR.b * 255.0).round() as u8,
        255u8,
    ];

    let fly_inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&fly_frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: Some((500.0, 420.0)),
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &fly_inputs, 100);
    let fly_px = readback_rgba8(&ctx, &target_tex, 128, 128);
    assert!(
        fly_px.as_chunks::<4>().0.iter().all(|&px| px == clear_px),
        "Missile 68 Fly with empty FlySFX must emit zero yellow fallback quads"
    );

    // Tick 19: Missile 68 enters Vanish -> spawns `308_a2(醉拳).3e` into skill_effects at elapsed_ms = 0.0.
    sim.step_ticks(2);
    let mut vanish_frame = sim.render_snapshot(&camera, 16.0);
    let expected_vanish = sim
        .world
        .missile_table
        .get_res(68)
        .expect("Missile 68 resource")
        .vanish_sfx_raw
        .clone();
    let vanish_fx = vanish_frame
        .skill_effects
        .iter()
        .find(|fx| fx.raw_sfx_path == expected_vanish)
        .expect("308_a2(醉拳).3e must spawn on Vanish")
        .clone();
    assert_eq!(vanish_fx.elapsed_ms, 0.0);

    assert!(
        vanish_frame.missiles.is_empty(),
        "Vanish phase must not emit a duplicate MissileRenderDescriptor"
    );
    vanish_frame.scene.clear();
    vanish_frame.skill_effects = vec![vanish_fx.clone()];
    let vanish_inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&vanish_frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: Some((500.0, 420.0)),
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &vanish_inputs, 200);
    let vanish_px = readback_rgba8(&ctx, &target_tex, 128, 128);
    assert!(
        vanish_px
            .as_chunks::<4>()
            .0
            .iter()
            .any(|&px| px != clear_px),
        "308_a2(醉拳).3e at elapsed_ms = 0.0 must render visible pixels"
    );

    // Once elapsed_ms exceeds duration_ms (1200ms), one-shot .3e stops rendering cleanly.
    let resolved_vanish = resolve_sfx_virtual_path(&expected_vanish, false).expect("vanish path");
    let fx_bytes = vfs
        .read_file_by_hash(jx2_vfs::hash_bytes(&resolved_vanish))
        .expect("read 308_a2.3e");
    let parsed_fx = jx2_render::Effect3eFile::parse(&fx_bytes).expect("parse 308_a2.3e");
    let mut expired_fx = vanish_fx;
    expired_fx.elapsed_ms = parsed_fx.duration_ms as f32 + 50.0;
    vanish_frame.skill_effects = vec![expired_fx];
    let expired_inputs = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&vanish_frame),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: Some((500.0, 420.0)),
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &expired_inputs, 300);
    let expired_px = readback_rgba8(&ctx, &target_tex, 128, 128);
    assert!(
        expired_px
            .as_chunks::<4>()
            .0
            .iter()
            .all(|&px| px == clear_px),
        "308_a2(醉拳).3e must stop rendering once elapsed_ms > duration_ms"
    );

    world_renderer.clear_map_cache();
}

#[test]
fn headless_render_world_prunes_entity_and_missile_afterimages_when_has_vfx_turns_false() {
    use jx2_combat::MissileKey;
    use jx2_render::{
        BlendMode, D3dMaterial, MaterialFile, MaterialSubset, MaterialSubsetFlags, MeshFile,
        MeshId, MeshSubset, MeshVertex, SceneItem, SceneLayer, SceneMeshItem, SkeletalPose,
        TextureWrapMode, MAT4_IDENTITY,
    };
    use jx2_world::{AfterimageTargetDescriptor, MissileBlurDescriptor};

    let Some(vfs) = base_client_vfs() else {
        eprintln!("Skipping test: {} not found", REAL_CLIENT_DIR);
        return;
    };
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext initialization failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut world_renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    let vtx = |x: f32, y: f32| MeshVertex {
        position: [x, y, 0.0],
        normal: [0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        bone_indices: [0; 4],
        bone_weights: [0.0; 4],
    };
    let quad = Arc::new(MeshFile {
        id: MeshId::next(),
        vertices: vec![
            vtx(480.0, 400.0),
            vtx(520.0, 400.0),
            vtx(520.0, 440.0),
            vtx(480.0, 440.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        subsets: vec![MeshSubset {
            material_id: 0,
            index_start: 0,
            index_count: 6,
        }],
        bones: Vec::new(),
        sockets: Vec::new(),
        max_blend_weights_per_vertex: 0,
    });
    let mtl = Arc::new(MaterialFile {
        subsets: vec![MaterialSubset {
            material: D3dMaterial::default(),
            flags: MaterialSubsetFlags(0),
            stages: Vec::new(),
        }],
    });

    // Frame 1: entity with .mtl + afterimage target + missile blur -> populates afterimage trails.
    let mut frame1 = RenderFrame::default();
    frame1.scene.push(
        SceneLayer::WorldEntity,
        500.0,
        42,
        SceneItem::Mesh(SceneMeshItem {
            mesh: quad,
            pose: SkeletalPose {
                bone_palette: Vec::new(),
                socket_matrices: Vec::new(),
            },
            morph_overrides: Vec::new(),
            material: Some(mtl),
            texture_hash: None,
            subset_texture_hashes: Arc::from([None]),
            world_transform: MAT4_IDENTITY,
            blend_mode: BlendMode::Opaque,
            tint: [1.0, 1.0, 1.0, 1.0],
            depth_test: true,
            unlit: true,
            wrap_mode: TextureWrapMode::Repeat,
        }),
    );
    frame1.afterimage_targets.push(AfterimageTargetDescriptor {
        entity_dw_id: 42,
        blur_num: 3,
        blur_interval_ms: 50,
    });
    frame1.missile_blurs.push(MissileBlurDescriptor {
        missile_key: MissileKey::default(),
        def_id: 1,
        world_mps: (500, 420),
        height: 0,
        dir: 0,
        blur_num: 3,
        blur_interval_ms: 50,
        sfx_raw: Vec::new(),
        elapsed_ms: 0.0,
    });

    let inputs1 = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame1),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs1, 100);
    let px1 = readback_rgba8(&ctx, &target_tex, 128, 128);
    let clear_px = [
        (CLEAR_COLOR.r * 255.0).round() as u8,
        (CLEAR_COLOR.g * 255.0).round() as u8,
        (CLEAR_COLOR.b * 255.0).round() as u8,
        255u8,
    ];
    assert!(
        px1.as_chunks::<4>().0.iter().any(|&px| px != clear_px),
        "frame 1 must render entity/missile afterimages"
    );

    // Frame 2: cast & missile end (`frame2` has no active VFX fields at all).
    // `has_vfx` must still run pruning so `entity_afterimages` & `missile_afterimages` clear.
    let frame2 = RenderFrame::default();
    let inputs2 = WorldRenderInputs {
        render_frame: Some(&frame2),
        ..inputs1
    };
    world_renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs2, 132);
    let px2 = readback_rgba8(&ctx, &target_tex, 128, 128);
    assert!(
        px2.as_chunks::<4>().0.iter().all(|&px| px == clear_px),
        "frame 2 must prune all afterimages and leave only clear pixels when VFX end"
    );

    world_renderer.clear_map_cache();
}

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use jx2_render::{
    calculate_isometric_sort_key, decode_gbk_text, read_vfs_gbk, BlendMode, Effect3eFile,
    GraphicsContext, IsometricCamera, MeshFile, MeshId, MeshSubset, MeshVertex, RenderConfig,
    SceneLayer, SkeletalPose, EFFECT_3E_MAGIC_3DE, MAT4_IDENTITY, SPR_MAGIC,
};
use jx2_screens::world_renderer::resolve_sfx_virtual_path;
use jx2_screens::{WorldGpuRenderer, WorldRenderInputs};
use jx2_vfs::{resolve_package_ini, FindFileMode, VfsConfig, VirtualFileSystem};
use jx2_world::{RenderFrame, SkillEffectRenderDescriptor, WorldSimulation};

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
        if !client_path.exists() {
            return None;
        }
        let (_ini_path, package_ini_name) = resolve_package_ini(&client_path)?;
        let vfs = VirtualFileSystem::init_strict(VfsConfig {
            root_dir: client_path,
            package_ini_name: package_ini_name.clone(),
            find_mode: FindFileMode::PakFirst,
        })
        .unwrap_or_else(|e| panic!("cannot initialize VFS from {package_ini_name}: {e}"));
        if vfs.package_count() == 0 {
            return None;
        }
        Some(Arc::new(vfs))
    })
    .clone()
}

fn find_pak_sfx_raw(vfs: &VirtualFileSystem, needle: &str) -> Option<Vec<u8>> {
    for res_file in [
        r"\settings\skill\skill_res.txt",
        r"\settings\skill\missle_res.txt",
    ] {
        let Ok(bytes) = vfs.read_file_by_hash(jx2_vfs::hash_bytes(res_file.as_bytes())) else {
            continue;
        };
        for line in bytes.split(|&b| b == b'\n').skip(1) {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            for cell in line.split(|&b| b == b'\t') {
                for crit in [false, true] {
                    if let Some(p) = resolve_sfx_virtual_path(cell, crit) {
                        if decode_gbk_text(&p).contains(needle) {
                            return Some(p);
                        }
                    }
                }
            }
        }
    }
    None
}

fn create_offscreen_target(
    ctx: &GraphicsContext,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("skill_vfx_3d_offscreen_target"),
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
        label: Some("skill_vfx_3d_readback_staging"),
        size: u64::from(padded_bytes_per_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("skill_vfx_3d_readback_encoder"),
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

fn clear_pixel() -> [u8; 4] {
    [
        (CLEAR_COLOR.r * 255.0).round() as u8,
        (CLEAR_COLOR.g * 255.0).round() as u8,
        (CLEAR_COLOR.b * 255.0).round() as u8,
        255u8,
    ]
}

fn count_non_clear_pixels(pixels: &[u8], clear: [u8; 4]) -> usize {
    let (chunks, _) = pixels.as_chunks::<4>();
    chunks.iter().filter(|&&px| px != clear).count()
}

#[allow(clippy::too_many_arguments)]
fn render_single_sfx(
    ctx: &GraphicsContext,
    renderer: &mut WorldGpuRenderer,
    target_tex: &wgpu::Texture,
    target_view: &wgpu::TextureView,
    vfs: &Arc<VirtualFileSystem>,
    sim: &WorldSimulation,
    camera: &IsometricCamera,
    raw_sfx_path: Vec<u8>,
    elapsed_ms: f32,
) -> Vec<u8> {
    let mut frame = RenderFrame::default();
    frame.skill_effects.push(SkillEffectRenderDescriptor {
        raw_sfx_path,
        world_mps: (500, 420),
        height: 0,
        elapsed_ms,
        looping: false,
        crit: false,
        socket_world_transform: None,
        dir: 0,
        rotate_by_dir: false,
        render_below_entity: false,
    });
    let inputs = WorldRenderInputs {
        map_generation: 1,
        camera,
        region_grid: None,
        render_frame: Some(&frame),
        vfs: Some(vfs),
        sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    renderer.render_world(ctx, target_view, CLEAR_COLOR, &inputs, 100);
    readback_rgba8(
        ctx,
        target_tex,
        camera.viewport_width,
        camera.viewport_height,
    )
}

fn build_multi_frame_spr(frames_rgb: &[[u8; 3]], interval: u16) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&SPR_MAGIC);
    out.extend_from_slice(&4u16.to_le_bytes()); // width
    out.extend_from_slice(&4u16.to_le_bytes()); // height
    out.extend_from_slice(&0u16.to_le_bytes()); // center_x
    out.extend_from_slice(&0u16.to_le_bytes()); // center_y
    out.extend_from_slice(&(frames_rgb.len() as u16).to_le_bytes());
    out.extend_from_slice(&256u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // directions
    out.extend_from_slice(&interval.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let mut palette = vec![0u8; 256 * 3];
    for (idx, rgb) in frames_rgb.iter().enumerate() {
        let pal = (idx + 1) * 3;
        palette[pal] = rgb[0];
        palette[pal + 1] = rgb[1];
        palette[pal + 2] = rgb[2];
    }
    out.extend_from_slice(&palette);

    let mut frame_blobs = Vec::with_capacity(frames_rgb.len());
    let mut running_offset = 0u32;
    for idx in 0..frames_rgb.len() {
        let pal_idx = (idx + 1) as u8;
        let mut frame_bytes = Vec::new();
        frame_bytes.extend_from_slice(&4u16.to_le_bytes());
        frame_bytes.extend_from_slice(&4u16.to_le_bytes());
        frame_bytes.extend_from_slice(&0i16.to_le_bytes());
        frame_bytes.extend_from_slice(&0i16.to_le_bytes());
        for _ in 0..4 {
            frame_bytes.extend_from_slice(&[4, 255, pal_idx, pal_idx, pal_idx, pal_idx]);
        }
        out.extend_from_slice(&running_offset.to_le_bytes());
        out.extend_from_slice(&(frame_bytes.len() as u32).to_le_bytes());
        running_offset += frame_bytes.len() as u32;
        frame_blobs.push(frame_bytes);
    }
    for blob in frame_blobs {
        out.extend_from_slice(&blob);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn build_synthetic_emitter_3e(
    emitter_type: u8,
    base_size: [f32; 2],
    base_height: f32,
    seg_u: u32,
    seg_v: u32,
    flags: u32,
    tex_fps: f32,
    tex_loop: u32,
    spr_path: &[u8],
) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(EFFECT_3E_MAGIC_3DE);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&1000u32.to_le_bytes());
    out.extend_from_slice(&18.0f32.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let mut emitter = vec![0u8; 144];
    emitter[0] = emitter_type;
    emitter[4..9].copy_from_slice(b"emit0");
    emitter[0x30..0x34].copy_from_slice(&base_size[0].to_le_bytes());
    emitter[0x34..0x38].copy_from_slice(&base_size[1].to_le_bytes());
    emitter[0x38..0x3c].copy_from_slice(&base_height.to_le_bytes());
    emitter[0x3c..0x40].copy_from_slice(&seg_u.to_le_bytes());
    emitter[0x40..0x44].copy_from_slice(&seg_v.to_le_bytes());
    emitter[0x44..0x44 + spr_path.len()].copy_from_slice(spr_path);
    emitter[0x84..0x88].copy_from_slice(&flags.to_le_bytes());
    emitter[0x88..0x8c].copy_from_slice(&tex_fps.to_le_bytes());
    emitter[0x8c..0x90].copy_from_slice(&tex_loop.to_le_bytes());
    out.extend_from_slice(&emitter);
    out.extend_from_slice(&[0u8; 24]);
    out
}

#[test]
fn real_pak_type6_meshes_and_anis_all_parse() {
    let Some(vfs) = base_client_vfs() else {
        eprintln!("Skipping: real PAK client not present");
        return;
    };

    let mut fx_paths = HashSet::new();
    for res_file in [
        r"\settings\skill\skill_res.txt",
        r"\settings\skill\missle_res.txt",
    ] {
        let bytes = vfs
            .read_file_by_hash(jx2_vfs::hash_bytes(res_file.as_bytes()))
            .expect("res table readable");
        for line in bytes.split(|&b| b == b'\n').skip(1) {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            for cell in line.split(|&b| b == b'\t') {
                for crit in [false, true] {
                    if let Some(p) = resolve_sfx_virtual_path(cell, crit) {
                        if p.len() >= 3 && p[p.len() - 3..].eq_ignore_ascii_case(b".3e") {
                            fx_paths.insert(p);
                        }
                    }
                }
            }
        }
    }

    let mut mesh_ok = 0usize;
    let mut ani_ok = 0usize;
    let mut seen_meshes = HashSet::new();
    let mut seen_anis = HashSet::new();

    for p in &fx_paths {
        let Ok(bytes) = vfs.read_file_by_hash(jx2_vfs::hash_bytes(p)) else {
            continue;
        };
        let Ok(fx) = Effect3eFile::parse(&bytes) else {
            continue;
        };
        for e in &fx.emitters {
            if e.emitter_type != 6 {
                continue;
            }
            if let Some(mp) = e
                .mesh_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if seen_meshes.insert(mp.to_string()) {
                    if let Ok(mb) = read_vfs_gbk(&vfs, mp) {
                        MeshFile::parse(&mb).expect("type-6 .Mesh in PAK must parse");
                        mesh_ok += 1;
                    }
                }
            }
            if let Some(ap) = e
                .ani_path
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if seen_anis.insert(ap.to_string()) {
                    if let Ok(ab) = read_vfs_gbk(&vfs, ap) {
                        jx2_render::AnimationSetFile::parse(&ab)
                            .expect("type-6 .Ani in PAK must parse");
                        ani_ok += 1;
                    }
                }
            }
        }
    }

    assert!(
        mesh_ok >= 150,
        "expected >= 150 real PAK .Mesh assets, got {mesh_ok}"
    );
    assert!(
        ani_ok >= 50,
        "expected >= 50 real PAK .Ani assets, got {ani_ok}"
    );
}

#[test]
fn headless_308_a2_ground_circle_expands_and_fades() {
    let Some(vfs) = base_client_vfs() else {
        eprintln!("Skipping: real PAK client not present");
        return;
    };
    let sfx_308_a2 = find_pak_sfx_raw(&vfs, "308_a2").expect("308_a2 path in PAK tables");

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let mut camera = IsometricCamera::new(400, 400);
    // Zoom out (`scale = 0.4`) so the expanding XZ ground circle fits comfortably inside 400x400.
    camera.look_at(500, 500, Some(2800));

    let ctx = GraphicsContext::new_headless(400, 400, RenderConfig::default())
        .expect("headless GraphicsContext");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 400, 400);
    let mut renderer = WorldGpuRenderer::new(&ctx, (400, 400));
    let clear = clear_pixel();

    let max_horizontal_radius = |pixels: &[u8]| -> u32 {
        let mut max_dx = 0u32;
        for y in 180..220u32 {
            for x in 0..400u32 {
                let p = pixel_at(pixels, 400, x, y);
                if p != clear && p[0] > p[2].saturating_add(10) {
                    max_dx = max_dx.max(x.abs_diff(200));
                }
            }
        }
        max_dx
    };

    let px_t50 = render_single_sfx(
        &ctx,
        &mut renderer,
        &target_tex,
        &target_view,
        &vfs,
        &sim,
        &camera,
        sfx_308_a2.clone(),
        50.0,
    );
    let px_t250 = render_single_sfx(
        &ctx,
        &mut renderer,
        &target_tex,
        &target_view,
        &vfs,
        &sim,
        &camera,
        sfx_308_a2.clone(),
        250.0,
    );
    let px_t450 = render_single_sfx(
        &ctx,
        &mut renderer,
        &target_tex,
        &target_view,
        &vfs,
        &sim,
        &camera,
        sfx_308_a2,
        450.0,
    );

    let r_t50 = max_horizontal_radius(&px_t50);
    let r_t250 = max_horizontal_radius(&px_t250);
    let count_t450 = count_non_clear_pixels(&px_t450, clear);

    assert!(
        r_t50 >= 20,
        "308_a2 must have visible ground radius at t=50ms, got {r_t50}"
    );
    assert!(
        r_t250 > r_t50,
        "308_a2 ground circle radius must expand from t=50ms ({r_t50}px) to t=250ms ({r_t250}px)"
    );
    assert_eq!(
        count_t450, 0,
        "308_a2 one-shot emitters must fade to zero visible pixels by t=450ms, got {count_t450}"
    );
}

#[test]
fn headless_real_pak_type6_and_301b_308a_render_pixels() {
    let Some(vfs) = base_client_vfs() else {
        eprintln!("Skipping: real PAK client not present");
        return;
    };

    let mut targets: Vec<(&str, Vec<u8>)> = Vec::new();
    for needle in [
        "308_a(",
        "308_a2(",
        "307_a",
        "307_b",
        "301_b",
        "003_b(",
        "019_b(",
        "019_c(",
        "415_b(",
        "916_b(",
        "风雷咒_b",
    ] {
        let raw = find_pak_sfx_raw(&vfs, needle)
            .unwrap_or_else(|| panic!("expected PAK .3e matching {needle}"));
        targets.push((needle, raw));
    }

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let mut camera = IsometricCamera::new(256, 256);
    camera.look_at(500, 500, Some(5500));

    let ctx = GraphicsContext::new_headless(256, 256, RenderConfig::default())
        .expect("headless GraphicsContext");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 256, 256);
    let mut renderer = WorldGpuRenderer::new(&ctx, (256, 256));
    let clear = clear_pixel();

    for (label, raw_path) in targets {
        let px = render_single_sfx(
            &ctx,
            &mut renderer,
            &target_tex,
            &target_view,
            &vfs,
            &sim,
            &camera,
            raw_path,
            100.0,
        );
        let non_clear = count_non_clear_pixels(&px, clear);
        assert!(
            non_clear > 20,
            "{label} must render textured non-clear pixels, got {non_clear}"
        );
    }
}

#[test]
fn headless_blend_mode_depth_disable_and_tex_fps_loop_timing() {
    let Some(client_vfs) = base_client_vfs() else {
        eprintln!("Skipping: real PAK client not present");
        return;
    };
    let temp = std::env::temp_dir().join("jx2_skill_vfx_3d_tests_blend_timing");
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(temp.join(r"spr\vfx3d")).unwrap();
    std::fs::create_dir_all(temp.join(r"image\effect\sfx")).unwrap();

    // 2-frame SPR (interval = 40ms): frame 0 = red [220, 0, 0], frame 1 = blue [0, 0, 220].
    std::fs::write(
        temp.join(r"spr\vfx3d\rb_40.spr"),
        build_multi_frame_spr(&[[220, 0, 0], [0, 0, 220]], 40),
    )
    .unwrap();

    // alpha_depth.3e: type=2 vertical quad, flags=0x0 (AlphaBlend, depth_test=true).
    std::fs::write(
        temp.join(r"image\effect\sfx\alpha_depth.3e"),
        build_synthetic_emitter_3e(
            2,
            [32.0, 32.0],
            0.0,
            0,
            0,
            0x0000_0000,
            1.0,
            1,
            br"\spr\vfx3d\rb_40.spr",
        ),
    )
    .unwrap();

    // alpha_nodepth.3e: type=2 vertical quad, flags=0x10000 (AlphaBlend, depth_test=false),
    // tex_fps=1.0, tex_loop=1 -> t=0ms picks frame (0 + 1) % 2 = 1 (blue), t=40ms picks frame (1 + 1) % 2 = 0 (red).
    std::fs::write(
        temp.join(r"image\effect\sfx\alpha_nodepth.3e"),
        build_synthetic_emitter_3e(
            2,
            [32.0, 32.0],
            0.0,
            0,
            0,
            0x0001_0000,
            1.0,
            1,
            br"\spr\vfx3d\rb_40.spr",
        ),
    )
    .unwrap();

    // add_nodepth.3e: type=2 vertical quad, flags=0x10101 (Additive, depth_test=false),
    // tex_fps=1.0, tex_loop=0 -> t=0ms picks frame 0 (red [220,0,0]) added over gray [100,100,100].
    std::fs::write(
        temp.join(r"image\effect\sfx\add_nodepth.3e"),
        build_synthetic_emitter_3e(
            2,
            [32.0, 32.0],
            0.0,
            0,
            0,
            0x0001_0101,
            1.0,
            0,
            br"\spr\vfx3d\rb_40.spr",
        ),
    )
    .unwrap();

    let vfs = Arc::new(VirtualFileSystem::new(&temp, FindFileMode::DiskFirst));
    let sim = WorldSimulation::new(client_vfs).expect("WorldSimulation");
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128));

    // 3D opaque blocker covering screen [40..88, 40..88] at world_z=23.09 (NDC z < 0.4992),
    // closer than alpha_depth.3e at (500, 420, 0) (NDC z ~= 0.5).
    let blocker_mesh = Arc::new(MeshFile {
        id: MeshId::next(),
        vertices: vec![
            MeshVertex {
                position: [476.0, 452.0, 23.09],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0, 0.0],
                bone_indices: [0; 4],
                bone_weights: [0.0; 4],
            },
            MeshVertex {
                position: [524.0, 452.0, 23.09],
                normal: [0.0, 0.0, 1.0],
                uv: [1.0, 0.0],
                bone_indices: [0; 4],
                bone_weights: [0.0; 4],
            },
            MeshVertex {
                position: [524.0, 548.0, 23.09],
                normal: [0.0, 0.0, 1.0],
                uv: [1.0, 1.0],
                bone_indices: [0; 4],
                bone_weights: [0.0; 4],
            },
            MeshVertex {
                position: [476.0, 548.0, 23.09],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0, 1.0],
                bone_indices: [0; 4],
                bone_weights: [0.0; 4],
            },
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        subsets: vec![MeshSubset {
            index_start: 0,
            index_count: 6,
            material_id: 0,
        }],
        bones: Vec::new(),
        sockets: Vec::new(),
        max_blend_weights_per_vertex: 0,
    });
    let blocker_sort_key = calculate_isometric_sort_key(500.0, 23.09);

    let make_frame = |raw_sfx_path: Vec<u8>, elapsed_ms: f32| -> RenderFrame {
        let mut frame = RenderFrame::default();
        frame.scene.push_vfx_mesh(
            SceneLayer::WorldEntity,
            blocker_sort_key,
            1,
            Arc::clone(&blocker_mesh),
            SkeletalPose {
                bone_palette: Vec::new(),
                socket_matrices: Vec::new(),
            },
            None,
            MAT4_IDENTITY,
            BlendMode::Opaque,
            [106.0 / 255.0, 106.0 / 255.0, 106.0 / 255.0, 1.0],
            true,
        );
        frame.skill_effects.push(SkillEffectRenderDescriptor {
            raw_sfx_path,
            world_mps: (500, 420),
            height: 0,
            elapsed_ms,
            looping: false,
            crit: false,
            socket_world_transform: None,
            dir: 0,
            rotate_by_dir: false,
            render_below_entity: false,
        });
        frame
    };

    // Closer 3D opaque blocker writes depth z < 0.4992 vs the behind-entity 3D quad's z ~= 0.5,
    // so depth_test=true (flags=0x0) is occluded while depth_test=false (flags=0x10000) draws on top.
    let frame_depth = make_frame(b"alpha_depth.3e".to_vec(), 0.0);
    let inputs_depth = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&frame_depth),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_depth, 5);
    let px_depth = readback_rgba8(&ctx, &target_tex, 128, 128);
    let c_depth = pixel_at(&px_depth, 128, 64, 64);
    assert!(
        (80..=115).contains(&c_depth[0])
            && (80..=115).contains(&c_depth[1])
            && (80..=115).contains(&c_depth[2])
            && (i32::from(c_depth[0]) - i32::from(c_depth[2])).abs() <= 5,
        "depth_test=true (flags=0x0) behind closer 3D opaque blocker must be occluded, got {c_depth:?}"
    );

    let frame_alpha_t0 = make_frame(b"alpha_nodepth.3e".to_vec(), 0.0);
    let inputs_alpha_t0 = WorldRenderInputs {
        render_frame: Some(&frame_alpha_t0),
        ..inputs_depth
    };
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_alpha_t0, 10);
    let px_alpha_t0 = readback_rgba8(&ctx, &target_tex, 128, 128);
    let c_alpha_t0 = pixel_at(&px_alpha_t0, 128, 64, 64);
    assert!(
        c_alpha_t0[2] >= 200 && c_alpha_t0[0] <= 20,
        "depth-disabled AlphaBlend with tex_loop=1 at t=0ms must draw blue frame 1 over blocker, got {c_alpha_t0:?}"
    );

    // Advance to t=40ms (40ms / (interval=40 * tex_fps=1.0) = step 1 -> (1 + 1) % 2 = frame 0 red).
    let frame_alpha_t40 = make_frame(b"alpha_nodepth.3e".to_vec(), 40.0);
    let inputs_alpha_t40 = WorldRenderInputs {
        render_frame: Some(&frame_alpha_t40),
        ..inputs_alpha_t0
    };
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_alpha_t40, 20);
    let px_alpha_t40 = readback_rgba8(&ctx, &target_tex, 128, 128);
    let c_alpha_t40 = pixel_at(&px_alpha_t40, 128, 64, 64);
    assert!(
        c_alpha_t40[0] >= 200 && c_alpha_t40[2] <= 20,
        "at t=40ms (interval=40, tex_fps=1.0, tex_loop=1) must advance to red frame 0, got {c_alpha_t40:?}"
    );

    // Switch to Additive over the same [100, 100, 100] blocker: result must add red (~255, 100, 100).
    let frame_add = make_frame(b"add_nodepth.3e".to_vec(), 0.0);
    let inputs_add = WorldRenderInputs {
        render_frame: Some(&frame_add),
        ..inputs_alpha_t0
    };
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_add, 30);
    let px_add = readback_rgba8(&ctx, &target_tex, 128, 128);
    let c_add = pixel_at(&px_add, 128, 64, 64);
    assert!(
        c_add[0] >= 240 && c_add[1] >= 80 && c_add[2] >= 80,
        "Additive over [100,100,100] must preserve underlying G/B channels while adding red, got {c_add:?}"
    );

    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn headless_type3_sphere_and_type4_cylinder_render_non_clear_pixels() {
    let Some(client_vfs) = base_client_vfs() else {
        eprintln!("Skipping: real PAK client not present");
        return;
    };
    let temp = std::env::temp_dir().join("jx2_skill_vfx_3d_tests_primitives");
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(temp.join(r"spr\vfx3d")).unwrap();
    std::fs::create_dir_all(temp.join(r"image\effect\sfx")).unwrap();

    std::fs::write(
        temp.join(r"spr\vfx3d\cyan.spr"),
        build_multi_frame_spr(&[[0, 220, 220]], 1),
    )
    .unwrap();
    std::fs::write(
        temp.join(r"image\effect\sfx\sphere.3e"),
        build_synthetic_emitter_3e(
            3,
            [24.0, 24.0],
            0.0,
            10,
            14,
            0x0000_0000,
            1.0,
            0,
            br"\spr\vfx3d\cyan.spr",
        ),
    )
    .unwrap();
    std::fs::write(
        temp.join(r"image\effect\sfx\cylinder.3e"),
        build_synthetic_emitter_3e(
            4,
            [18.0, 26.0],
            40.0,
            12,
            1,
            0x0000_0000,
            1.0,
            0,
            br"\spr\vfx3d\cyan.spr",
        ),
    )
    .unwrap();

    let vfs = Arc::new(VirtualFileSystem::new(&temp, FindFileMode::DiskFirst));
    let sim = WorldSimulation::new(client_vfs).expect("WorldSimulation");
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, Some(5500));

    let ctx = GraphicsContext::new_headless(128, 128, RenderConfig::default())
        .expect("headless GraphicsContext");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128));
    let clear = clear_pixel();

    let px_sphere = render_single_sfx(
        &ctx,
        &mut renderer,
        &target_tex,
        &target_view,
        &vfs,
        &sim,
        &camera,
        b"sphere.3e".to_vec(),
        50.0,
    );
    let px_cyl = render_single_sfx(
        &ctx,
        &mut renderer,
        &target_tex,
        &target_view,
        &vfs,
        &sim,
        &camera,
        b"cylinder.3e".to_vec(),
        50.0,
    );

    assert!(
        count_non_clear_pixels(&px_sphere, clear) > 100,
        "type-3 sphere emitter must render > 100 non-clear pixels"
    );
    assert!(
        count_non_clear_pixels(&px_cyl, clear) > 100,
        "type-4 cylinder emitter must render > 100 non-clear pixels"
    );

    let _ = std::fs::remove_dir_all(&temp);
}

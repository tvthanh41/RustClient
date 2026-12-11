use std::f32::consts::FRAC_PI_2;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use jx2_render::{
    decode_gbk_text, BlendMode, Effect3eFile, GraphicsContext, IsometricCamera, RenderConfig,
    SceneItem, EFFECT_3E_MAGIC_3DE, MESH_MAGIC, MIN_MESH_HEADER_SIZE, SPR_MAGIC,
};
use jx2_screens::world_renderer::resolve_sfx_virtual_path;
use jx2_screens::{WorldGpuRenderer, WorldRenderInputs};
use jx2_vfs::{resolve_package_ini, FindFileMode, VfsConfig, VirtualFileSystem};
use jx2_world::{
    RenderFrame, SkillEffectRenderDescriptor, WorldSimulation,
    DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS,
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
            .map(PathBuf::from)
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

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let root = std::env::temp_dir().join(format!(
            "jx2_skill_vfx_parity_test_{tag}_{}_{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&root).expect("create temp VFS root");
        let dir = Self { root };
        dir.write(
            "settings/npcs.txt",
            b"Name\tKind\tSeriesDef\tSeriesAtk\tLifeMax\tNpcResType\tWalkSpeed\r\nSTR_G_MAN_STD\t5\t0\t0\t1000\tManStd\t8\r\n",
        );
        dir.write(
            "settings/player/player_setting.ini",
            b"[Main]\r\nWalk=8\r\nRun=16\r\n",
        );
        dir.write(
            "settings/skill/skills.txt",
            b"ID\tName\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\r\n1\tNormalAttack\t1\t20\t20\t80\t0\t0\t0\t0\t0\r\n",
        );
        dir.write(
            "settings/npcres/character_name_color.ini",
            b"[NPC]\r\nLEVEL_DIFF_1=-100,0xFFFFFFFF\r\nDEFAULT=0xFFFFFFFF\r\nTARGET=0xFFFF0000\r\n[PLAYER]\r\nFACTION_NONE=0xFFFFFFFF\r\n",
        );
        for tab in [
            "settings/npcres/人物类型.txt",
            "settings/npcres/普通npc资源.txt",
            "settings/npcres/普通npc资源信息.txt",
            "settings/npcres/基本动作表.txt",
            "settings/npcres/武器图形类型表.txt",
            "settings/npcres/无坐骑行为关联表.txt",
            "settings/npcres/有坐骑行为关联表.txt",
        ] {
            dir.write(tab, b"Name\tDir\r\n");
        }
        dir
    }

    fn write(&self, rel: &str, bytes: &[u8]) {
        let full = self.root.join(rel);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).expect("create parent dirs");
        }
        std::fs::write(&full, bytes).expect("write fixture file");
    }

    fn vfs(&self) -> Arc<VirtualFileSystem> {
        Arc::new(VirtualFileSystem::new(&self.root, FindFileMode::DiskFirst))
    }
}

impl Drop for TempVfsDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn create_offscreen_target(
    ctx: &GraphicsContext,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = ctx.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("skill_vfx_parity_offscreen_target"),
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
        label: Some("skill_vfx_parity_readback_staging"),
        size: u64::from(padded_bytes_per_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("skill_vfx_parity_readback_encoder"),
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
        .expect("readback channel")
        .expect("map_async readback");

    let mapped = slice.get_mapped_range().expect("mapped range");
    let mut out = vec![0u8; (width * height * 4) as usize];
    for row in 0..height as usize {
        let src_start = row * padded_bytes_per_row as usize;
        let dst_start = row * unpadded_bytes_per_row as usize;
        out[dst_start..dst_start + unpadded_bytes_per_row as usize]
            .copy_from_slice(&mapped[src_start..src_start + unpadded_bytes_per_row as usize]);
    }
    drop(mapped);
    staging.unmap();
    out
}

fn build_two_frame_4x4_spr(rgb0: [u8; 3], rgb1: [u8; 3], interval: u16) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&SPR_MAGIC);
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // frame_count = 2
    out.extend_from_slice(&256u16.to_le_bytes()); // color_count
    out.extend_from_slice(&1u16.to_le_bytes()); // directions
    out.extend_from_slice(&interval.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let mut palette = vec![0u8; 256 * 3];
    palette[3] = rgb0[0];
    palette[4] = rgb0[1];
    palette[5] = rgb0[2];
    palette[6] = rgb1[0];
    palette[7] = rgb1[1];
    palette[8] = rgb1[2];
    out.extend_from_slice(&palette);

    let make_frame = |pal_idx: u8| -> Vec<u8> {
        let mut f = Vec::new();
        f.extend_from_slice(&4u16.to_le_bytes());
        f.extend_from_slice(&4u16.to_le_bytes());
        f.extend_from_slice(&0i16.to_le_bytes());
        f.extend_from_slice(&0i16.to_le_bytes());
        for _ in 0..4 {
            f.extend_from_slice(&[4, 255, pal_idx, pal_idx, pal_idx, pal_idx]);
        }
        f
    };

    let f0 = make_frame(1);
    let f1 = make_frame(2);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(f0.len() as u32).to_le_bytes());
    out.extend_from_slice(&(f0.len() as u32).to_le_bytes());
    out.extend_from_slice(&(f1.len() as u32).to_le_bytes());
    out.extend_from_slice(&f0);
    out.extend_from_slice(&f1);
    out
}

fn build_synthetic_static_mesh_bytes() -> Vec<u8> {
    let num_v = 3usize;
    let num_f = 1usize;
    let mut out = vec![0u8; MIN_MESH_HEADER_SIZE];
    out[0x54..0x58].copy_from_slice(&MESH_MAGIC.to_le_bytes());
    out[0x90..0x94].copy_from_slice(&(num_v as u32).to_le_bytes());
    out[0x94..0x98].copy_from_slice(&(num_f as u32).to_le_bytes());

    let pos_off = MIN_MESH_HEADER_SIZE as u32;
    let norm_off = pos_off + (num_v * 12) as u32;
    let uv_off = norm_off + (num_v * 12) as u32;
    let idx_off = uv_off + (num_v * 12) as u32;
    let attr_off = idx_off + (num_f * 12) as u32;
    let total = attr_off + (num_f * 4) as u32;

    out[0x9c..0xa0].copy_from_slice(&pos_off.to_le_bytes());
    out[0xa0..0xa4].copy_from_slice(&norm_off.to_le_bytes());
    out[0xa8..0xac].copy_from_slice(&uv_off.to_le_bytes());
    out[0xb4..0xb8].copy_from_slice(&idx_off.to_le_bytes());
    out[0xb8..0xbc].copy_from_slice(&attr_off.to_le_bytes());
    out[0xbc..0xc0].copy_from_slice(&0u32.to_le_bytes());
    out.resize(total as usize, 0);

    let verts = [[-20.0f32, 20.0, 0.0], [20.0, 20.0, 0.0], [0.0, -20.0, 0.0]];
    for (i, v) in verts.iter().enumerate() {
        let base = pos_off as usize + i * 12;
        out[base..base + 4].copy_from_slice(&v[0].to_le_bytes());
        out[base + 4..base + 8].copy_from_slice(&v[1].to_le_bytes());
        out[base + 8..base + 12].copy_from_slice(&v[2].to_le_bytes());

        let nbase = norm_off as usize + i * 12;
        out[nbase + 8..nbase + 12].copy_from_slice(&1.0f32.to_le_bytes());
    }
    let idx_base = idx_off as usize;
    out[idx_base..idx_base + 4].copy_from_slice(&0u32.to_le_bytes());
    out[idx_base + 4..idx_base + 8].copy_from_slice(&1u32.to_le_bytes());
    out[idx_base + 8..idx_base + 12].copy_from_slice(&2u32.to_le_bytes());
    out
}

#[derive(Clone, Copy)]
struct SyntheticEmitterSpec<'a> {
    emitter_type: u8,
    color_bias: i8,
    duration_ms: u32,
    base_size: [f32; 2],
    spr_path: &'a [u8],
    mesh_path: Option<&'a [u8]>,
    flags: u32,
    tex_fps: f32,
    rot_y: Option<f32>,
    color_bgra: Option<[u8; 4]>,
    scale_xyz: Option<[f32; 3]>,
    pivot: Option<[f32; 3]>,
}

fn build_synthetic_3e(spec: SyntheticEmitterSpec<'_>) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(EFFECT_3E_MAGIC_3DE);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&spec.duration_ms.to_le_bytes());
    out.extend_from_slice(&18.0f32.to_le_bytes());
    out.extend_from_slice(&[0u8; 12]);

    let def_size = if spec.emitter_type == 6 { 440 } else { 144 };
    let mut def = vec![0u8; def_size];
    def[0x00] = spec.emitter_type;
    def[0x01] = spec.color_bias as u8;
    def[0x04..0x08].copy_from_slice(b"par\0");
    def[0x30..0x34].copy_from_slice(&spec.base_size[0].to_le_bytes());
    def[0x34..0x38].copy_from_slice(&spec.base_size[1].to_le_bytes());
    def[0x38..0x3c].copy_from_slice(&10.0f32.to_le_bytes());
    def[0x3c..0x40].copy_from_slice(&8u32.to_le_bytes());
    def[0x40..0x44].copy_from_slice(&8u32.to_le_bytes());
    let spr_len = spec.spr_path.len().min(63);
    def[0x44..0x44 + spr_len].copy_from_slice(&spec.spr_path[..spr_len]);
    def[0x84..0x88].copy_from_slice(&spec.flags.to_le_bytes());
    def[0x88..0x8c].copy_from_slice(&spec.tex_fps.to_le_bytes());
    def[0x8c..0x90].copy_from_slice(&0u32.to_le_bytes());
    if spec.emitter_type == 6 {
        if let Some(m) = spec.mesh_path {
            let m_len = m.len().min(159);
            def[0x90..0x90 + m_len].copy_from_slice(&m[..m_len]);
        }
    }
    out.extend_from_slice(&def);

    let k1 = u32::from(spec.rot_y.is_some());
    let k2 = u32::from(spec.color_bgra.is_some());
    let k3 = u32::from(spec.scale_xyz.is_some());
    let k5 = u32::from(spec.pivot.is_some());
    out.extend_from_slice(&0u32.to_le_bytes()); // k0
    out.extend_from_slice(&k1.to_le_bytes());
    out.extend_from_slice(&k2.to_le_bytes());
    out.extend_from_slice(&k3.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // k4
    out.extend_from_slice(&k5.to_le_bytes());

    if let Some(ry) = spec.rot_y {
        out.extend_from_slice(&ry.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    if let Some(bgra) = spec.color_bgra {
        out.extend_from_slice(&bgra);
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    if let Some(s) = spec.scale_xyz {
        for v in s {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    if let Some(p) = spec.pivot {
        for v in p {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    out
}

fn vec3_len(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn make_descriptor(raw_sfx_path: Vec<u8>, elapsed_ms: f32) -> SkillEffectRenderDescriptor {
    SkillEffectRenderDescriptor {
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
    }
}

#[test]
fn real_pak_306_c_renders_visible_orange_pixels() {
    let Some(vfs) = base_client_vfs() else {
        eprintln!("Skipping real PAK test: {REAL_CLIENT_DIR} not found");
        return;
    };
    let sfx_306c = find_pak_sfx_raw(&vfs, "306_c").expect("find 306_c in PAK");
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let mut camera = IsometricCamera::new(256, 256);
    camera.look_at(500, 420, None);

    let ctx =
        GraphicsContext::new_headless(256, 256, RenderConfig::default()).expect("headless gpu");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 256, 256);
    let mut renderer = WorldGpuRenderer::new(&ctx, (256, 256));

    let mut frame = RenderFrame::default();
    frame.skill_effects.push(make_descriptor(sfx_306c, 50.0));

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
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 1);

    let px = readback_rgba8(&ctx, &target_tex, 256, 256);
    let orange_count = px
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|c| c[0] > 180 && c[1] > 70 && c[2] < 80)
        .count();
    assert!(
        orange_count > 0,
        "306_c(六合拳法).3e must render visible orange pixels (R>180, G>70, B<80)"
    );
}

#[test]
fn real_pak_302_b_type6_uses_sx_sy_sx_without_z_stretch() {
    let Some(vfs) = base_client_vfs() else {
        eprintln!("Skipping real PAK test: {REAL_CLIENT_DIR} not found");
        return;
    };
    let sfx_302b = find_pak_sfx_raw(&vfs, "302_b").expect("find 302_b in PAK");
    let bytes = vfs
        .read_file_by_hash(jx2_vfs::hash_bytes(&sfx_302b))
        .expect("read 302_b.3e");
    let parsed = Effect3eFile::parse(&bytes).expect("parse 302_b.3e");
    assert!(!parsed.emitters.is_empty());

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let mut camera = IsometricCamera::new(256, 256);
    camera.look_at(500, 420, None);

    let ctx =
        GraphicsContext::new_headless(256, 256, RenderConfig::default()).expect("headless gpu");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 256, 256);
    let mut renderer = WorldGpuRenderer::new(&ctx, (256, 256));

    let mut frame = RenderFrame::default();
    frame.skill_effects.push(make_descriptor(sfx_302b, 50.0));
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

    let scene = renderer.compose_scene_queue(&ctx, &inputs, &frame);
    let mesh_items: Vec<_> = scene
        .items()
        .iter()
        .filter_map(|item| match &item.item {
            SceneItem::Mesh(m) => Some(m),
            SceneItem::Sprite(_) => None,
        })
        .collect();
    assert!(
        !mesh_items.is_empty(),
        "302_b(霸王拳).3e must emit Type-6 mesh draws"
    );
    for (idx, m) in mesh_items.iter().enumerate() {
        let sx = vec3_len([
            m.world_transform[0][0],
            m.world_transform[0][1],
            m.world_transform[0][2],
        ]);
        let sz = vec3_len([
            m.world_transform[2][0],
            m.world_transform[2][1],
            m.world_transform[2][2],
        ]);
        assert!(
            (sx - sz).abs() <= 1e-4,
            "302_b emitter {idx} must use [sx, sy, sx] (sx={sx}, sz={sz})"
        );
    }

    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs, 2);
    let px = readback_rgba8(&ctx, &target_tex, 256, 256);
    let clear_px = [
        (CLEAR_COLOR.r * 255.0).round() as u8,
        (CLEAR_COLOR.g * 255.0).round() as u8,
        (CLEAR_COLOR.b * 255.0).round() as u8,
        255u8,
    ];
    assert!(
        px.as_chunks::<4>().0.iter().any(|&c| c != clear_px),
        "302_b(霸王拳).3e must render non-background pixels"
    );
}

#[test]
fn negative_track3_scale_emitters_render_and_near_zero_culls() {
    let dir = TempVfsDir::new("neg_scale");
    dir.write(
        "image/effect/sfx/red.spr",
        &build_two_frame_4x4_spr([255, 40, 40], [40, 40, 255], 1),
    );
    dir.write(
        "image/effect/sfx/tri.mesh",
        &build_synthetic_static_mesh_bytes(),
    );

    for (name, emitter_type, scale) in [
        ("t1_neg.3e", 1u8, [-1.0f32, -1.0, 1.0]),
        ("t2_neg.3e", 2u8, [-1.0f32, -1.0, 1.0]),
        ("t3_neg.3e", 3u8, [-1.0f32, -1.0, -1.0]),
        ("t5_neg.3e", 5u8, [-1.0f32, -1.0, 1.0]),
        ("t6_neg.3e", 6u8, [-1.0f32, -1.0, 1.0]),
        ("t6_zero.3e", 6u8, [1e-7f32, 1.0, 1.0]),
    ] {
        dir.write(
            &format!("image/effect/sfx/{name}"),
            &build_synthetic_3e(SyntheticEmitterSpec {
                emitter_type,
                color_bias: 0,
                duration_ms: 500,
                base_size: [20.0, 20.0],
                spr_path: br"\image\effect\sfx\red.spr",
                mesh_path: Some(br"\image\effect\sfx\tri.mesh"),
                flags: 0,
                tex_fps: 1.0,
                rot_y: None,
                color_bgra: None,
                scale_xyz: Some(scale),
                pivot: None,
            }),
        );
    }

    let vfs = dir.vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, None);
    let ctx =
        GraphicsContext::new_headless(128, 128, RenderConfig::default()).expect("headless gpu");
    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128));

    let compose_count = |renderer: &mut WorldGpuRenderer, file: &[u8]| -> usize {
        let mut frame = RenderFrame::default();
        frame
            .skill_effects
            .push(make_descriptor(file.to_vec(), 50.0));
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
        renderer.compose_scene_queue(&ctx, &inputs, &frame).len()
    };

    for file in [
        b"t1_neg.3e".as_slice(),
        b"t2_neg.3e".as_slice(),
        b"t3_neg.3e".as_slice(),
        b"t5_neg.3e".as_slice(),
        b"t6_neg.3e".as_slice(),
    ] {
        assert_eq!(
            compose_count(&mut renderer, file),
            1,
            "{} with negative Track-3 scale must not be culled",
            String::from_utf8_lossy(file)
        );
    }
    assert_eq!(
        compose_count(&mut renderer, b"t6_zero.3e"),
        0,
        "abs(scale) <= 1e-6 must still be culled"
    );
}

#[test]
fn track5_pivot_tex_fps_zero_color_bias_bright_additive_and_long_duration() {
    assert_eq!(DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS, 180);

    let dir = TempVfsDir::new("parity_features");
    // Frame 0 = red (255, 0, 0), Frame 1 = blue (0, 0, 255).
    dir.write(
        "image/effect/sfx/rb.spr",
        &build_two_frame_4x4_spr([255, 0, 0], [0, 0, 255], 40),
    );
    dir.write(
        "image/effect/sfx/no_pivot.3e",
        &build_synthetic_3e(SyntheticEmitterSpec {
            emitter_type: 2,
            color_bias: 0,
            duration_ms: 1000,
            base_size: [20.0, 20.0],
            spr_path: br"\image\effect\sfx\rb.spr",
            mesh_path: None,
            flags: 0,
            tex_fps: 1.0,
            rot_y: Some(FRAC_PI_2),
            color_bgra: None,
            scale_xyz: None,
            pivot: None,
        }),
    );
    dir.write(
        "image/effect/sfx/with_pivot.3e",
        &build_synthetic_3e(SyntheticEmitterSpec {
            emitter_type: 2,
            color_bias: 0,
            duration_ms: 1000,
            base_size: [20.0, 20.0],
            spr_path: br"\image\effect\sfx\rb.spr",
            mesh_path: None,
            flags: 0,
            tex_fps: 1.0,
            rot_y: Some(FRAC_PI_2),
            color_bgra: None,
            scale_xyz: None,
            pivot: Some([12.0, 0.0, 0.0]),
        }),
    );
    // tex_fps == 0.0 -> duration_ms (1000) / frame_count (2) = 500ms per frame.
    // color_bias = 64 (+0.25) on base (0, 128, 128, 255) -> RGB +0.25; flags = 0x0103 (bright additive = 2x RGB).
    dir.write(
        "image/effect/sfx/tex_fps_zero_bias.3e",
        &build_synthetic_3e(SyntheticEmitterSpec {
            emitter_type: 2,
            color_bias: 64,
            duration_ms: 1000,
            base_size: [40.0, 40.0],
            spr_path: br"\image\effect\sfx\rb.spr",
            mesh_path: None,
            flags: 0x0103,
            tex_fps: 0.0,
            rot_y: None,
            color_bgra: Some([0, 128, 128, 255]),
            scale_xyz: None,
            pivot: None,
        }),
    );
    // Long duration (6000ms > 3000ms).
    dir.write(
        "image/effect/sfx/long_dur.3e",
        &build_synthetic_3e(SyntheticEmitterSpec {
            emitter_type: 2,
            color_bias: 0,
            duration_ms: 6000,
            base_size: [20.0, 20.0],
            spr_path: br"\image\effect\sfx\rb.spr",
            mesh_path: None,
            flags: 0,
            tex_fps: 0.0,
            rot_y: None,
            color_bgra: None,
            scale_xyz: None,
            pivot: None,
        }),
    );

    let vfs = dir.vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, None);
    let ctx =
        GraphicsContext::new_headless(128, 128, RenderConfig::default()).expect("headless gpu");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 128, 128);
    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128));

    let compose_one = |renderer: &mut WorldGpuRenderer, desc: SkillEffectRenderDescriptor| {
        let mut frame = RenderFrame::default();
        frame.skill_effects.push(desc);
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
        renderer.compose_scene_queue(&ctx, &inputs, &frame)
    };

    // 1. Track 5 pivot shifts world transform translation when rotated.
    let q_no_pivot = compose_one(&mut renderer, make_descriptor(b"no_pivot.3e".to_vec(), 0.0));
    let q_pivot = compose_one(
        &mut renderer,
        make_descriptor(b"with_pivot.3e".to_vec(), 0.0),
    );
    let (SceneItem::Mesh(m0), SceneItem::Mesh(m1)) =
        (&q_no_pivot.items()[0].item, &q_pivot.items()[0].item)
    else {
        panic!("expected mesh items");
    };
    assert!(
        (m0.world_transform[3][0] - m1.world_transform[3][0]).abs() > 1.0,
        "Track 5 pivot must shift world transform when emitter rotates"
    );

    // 2. color_bias (+64/256 = +0.25) and bright additive (flags & 0xff == 3 -> 2x RGB, Additive).
    let q_bias = compose_one(
        &mut renderer,
        make_descriptor(b"tex_fps_zero_bias.3e".to_vec(), 100.0),
    );
    let SceneItem::Mesh(mb) = &q_bias.items()[0].item else {
        panic!("expected mesh item");
    };
    assert_eq!(mb.blend_mode, BlendMode::Additive);
    // Base R=128/255 (~0.502) + 0.25 = ~0.752 -> * 2.0 = ~1.504; B=0 + 0.25 = 0.25 -> * 2.0 = 0.50.
    assert!(mb.tint[0] > 1.4 && mb.tint[0] < 1.6, "R={}", mb.tint[0]);
    assert!(mb.tint[2] > 0.45 && mb.tint[2] < 0.55, "B={}", mb.tint[2]);

    // 3. tex_fps == 0.0 uses duration_ms / frame_count = 500ms: t=100ms (frame 0 red) vs t=600ms (frame 1 blue).
    let mut f_red = RenderFrame::default();
    f_red
        .skill_effects
        .push(make_descriptor(b"tex_fps_zero_bias.3e".to_vec(), 100.0));
    let inputs_red = WorldRenderInputs {
        map_generation: 1,
        camera: &camera,
        region_grid: None,
        render_frame: Some(&f_red),
        vfs: Some(&vfs),
        sim: &sim,
        local_pos_mps: None,
        local_attacking: false,
    };
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_red, 10);
    let px_red = readback_rgba8(&ctx, &target_tex, 128, 128);
    assert!(
        px_red
            .as_chunks::<4>()
            .0
            .iter()
            .any(|c| c[0] > 200 && c[0] > c[2].saturating_add(50)),
        "at t=100ms (< 500ms) tex_fps=0 must show red frame 0"
    );

    let mut f_blue = RenderFrame::default();
    f_blue
        .skill_effects
        .push(make_descriptor(b"tex_fps_zero_bias.3e".to_vec(), 600.0));
    let inputs_blue = WorldRenderInputs {
        render_frame: Some(&f_blue),
        ..inputs_red
    };
    renderer.render_world(&ctx, &target_view, CLEAR_COLOR, &inputs_blue, 20);
    let px_blue = readback_rgba8(&ctx, &target_tex, 128, 128);
    assert!(
        px_blue
            .as_chunks::<4>()
            .0
            .iter()
            .any(|c| c[2] > 100 && c[2] > c[0].saturating_add(50)),
        "at t=600ms (>= 500ms) tex_fps=0 must show blue frame 1"
    );

    // 4. >3000ms duration .3e renders at 4500ms and stops after 6000ms.
    assert_eq!(
        compose_one(
            &mut renderer,
            make_descriptor(b"long_dur.3e".to_vec(), 4500.0)
        )
        .len(),
        1
    );
    assert_eq!(
        compose_one(
            &mut renderer,
            make_descriptor(b"long_dur.3e".to_vec(), 6100.0)
        )
        .len(),
        0
    );

    // 5. rotate_by_dir=false (MoveKind == 0) ignores non-zero dir.
    let mut d_zero = make_descriptor(b"no_pivot.3e".to_vec(), 0.0);
    d_zero.dir = 0;
    d_zero.rotate_by_dir = false;
    let mut d_nonrot = make_descriptor(b"no_pivot.3e".to_vec(), 0.0);
    d_nonrot.dir = 16;
    d_nonrot.rotate_by_dir = false;
    let mut d_rot = make_descriptor(b"no_pivot.3e".to_vec(), 0.0);
    d_rot.dir = 16;
    d_rot.rotate_by_dir = true;

    let q0 = compose_one(&mut renderer, d_zero);
    let q_nr = compose_one(&mut renderer, d_nonrot);
    let q_r = compose_one(&mut renderer, d_rot);
    let (SceneItem::Mesh(mz), SceneItem::Mesh(mnr), SceneItem::Mesh(mr)) = (
        &q0.items()[0].item,
        &q_nr.items()[0].item,
        &q_r.items()[0].item,
    ) else {
        panic!("expected mesh items");
    };
    assert_eq!(mz.world_transform, mnr.world_transform);
    assert_ne!(mz.world_transform, mr.world_transform);
}

#[test]
fn per_type_zero_scale_culls_only_consumed_axes() {
    let dir = TempVfsDir::new("per_type_zero_scale");
    dir.write(
        "image/effect/sfx/red.spr",
        &build_two_frame_4x4_spr([255, 40, 40], [40, 40, 255], 1),
    );
    dir.write(
        "image/effect/sfx/tri.mesh",
        &build_synthetic_static_mesh_bytes(),
    );

    struct ZeroScaleCase {
        name: &'static str,
        emitter_type: u8,
        base_size: [f32; 2],
        scale: [f32; 3],
        expected: usize,
    }

    let cases = [
        // Types 1, 2, 5, 6 do not consume sz, so sz == 0 must still emit.
        ZeroScaleCase {
            name: "t1_sz0.3e",
            emitter_type: 1,
            base_size: [20.0, 20.0],
            scale: [1.0, 1.0, 0.0],
            expected: 1,
        },
        ZeroScaleCase {
            name: "t2_sz0.3e",
            emitter_type: 2,
            base_size: [20.0, 20.0],
            scale: [1.0, 1.0, 0.0],
            expected: 1,
        },
        ZeroScaleCase {
            name: "t5_sz0.3e",
            emitter_type: 5,
            base_size: [20.0, 20.0],
            scale: [1.0, 1.0, 0.0],
            expected: 1,
        },
        ZeroScaleCase {
            name: "t6_sz0.3e",
            emitter_type: 6,
            base_size: [20.0, 20.0],
            scale: [1.0, 1.0, 0.0],
            expected: 1,
        },
        // Type 3 (sphere) consumes all 3 axes, so sz == 0 must cull.
        ZeroScaleCase {
            name: "t3_sz0.3e",
            emitter_type: 3,
            base_size: [20.0, 20.0],
            scale: [1.0, 1.0, 0.0],
            expected: 0,
        },
        // Type 4 (cylinder) allows cones (top_r == 0 or bottom_r == 0) and flat rings (half_h == 0, top_r != bottom_r).
        ZeroScaleCase {
            name: "t4_cone_top0.3e",
            emitter_type: 4,
            base_size: [20.0, 20.0],
            scale: [0.0, 1.0, 1.0],
            expected: 1,
        },
        ZeroScaleCase {
            name: "t4_cone_bot0.3e",
            emitter_type: 4,
            base_size: [20.0, 20.0],
            scale: [1.0, 0.0, 1.0],
            expected: 1,
        },
        ZeroScaleCase {
            name: "t4_flat_ring.3e",
            emitter_type: 4,
            base_size: [20.0, 10.0],
            scale: [1.0, 1.0, 0.0],
            expected: 1,
        },
        ZeroScaleCase {
            name: "t4_degen.3e",
            emitter_type: 4,
            base_size: [20.0, 20.0],
            scale: [0.0, 0.0, 1.0],
            expected: 0,
        },
        // Consumed X/Y zero scales still cull for types 1, 2, 5, 6.
        ZeroScaleCase {
            name: "t1_sx0.3e",
            emitter_type: 1,
            base_size: [20.0, 20.0],
            scale: [0.0, 1.0, 1.0],
            expected: 0,
        },
        ZeroScaleCase {
            name: "t5_sy0.3e",
            emitter_type: 5,
            base_size: [20.0, 20.0],
            scale: [1.0, 0.0, 1.0],
            expected: 0,
        },
        ZeroScaleCase {
            name: "t6_sy0.3e",
            emitter_type: 6,
            base_size: [20.0, 20.0],
            scale: [1.0, 0.0, 1.0],
            expected: 0,
        },
    ];

    for c in &cases {
        dir.write(
            &format!("image/effect/sfx/{}", c.name),
            &build_synthetic_3e(SyntheticEmitterSpec {
                emitter_type: c.emitter_type,
                color_bias: 0,
                duration_ms: 500,
                base_size: c.base_size,
                spr_path: br"\image\effect\sfx\red.spr",
                mesh_path: Some(br"\image\effect\sfx\tri.mesh"),
                flags: 0,
                tex_fps: 1.0,
                rot_y: None,
                color_bgra: None,
                scale_xyz: Some(c.scale),
                pivot: None,
            }),
        );
    }

    let vfs = dir.vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, None);
    let ctx =
        GraphicsContext::new_headless(128, 128, RenderConfig::default()).expect("headless gpu");
    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128));

    for c in &cases {
        let mut frame = RenderFrame::default();
        frame
            .skill_effects
            .push(make_descriptor(c.name.as_bytes().to_vec(), 50.0));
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
        let actual = renderer.compose_scene_queue(&ctx, &inputs, &frame).len();
        assert_eq!(
            actual, c.expected,
            "{} expected {} emitted items",
            c.name, c.expected
        );
    }
}

#[test]
fn bright_modulate2x_preserves_alpha_blend_when_high_byte_is_zero() {
    let dir = TempVfsDir::new("modulate2x_alpha");
    dir.write(
        "image/effect/sfx/rb.spr",
        &build_two_frame_4x4_spr([255, 0, 0], [0, 0, 255], 1),
    );
    // flags = 0x0003: low byte 3 (D3DTOP_MODULATE2X 2x RGB) with high byte 0 (AlphaBlend).
    dir.write(
        "image/effect/sfx/mod2x_alpha.3e",
        &build_synthetic_3e(SyntheticEmitterSpec {
            emitter_type: 2,
            color_bias: 0,
            duration_ms: 500,
            base_size: [20.0, 20.0],
            spr_path: br"\image\effect\sfx\rb.spr",
            mesh_path: None,
            flags: 0x0003,
            tex_fps: 1.0,
            rot_y: None,
            color_bgra: Some([64, 128, 192, 255]),
            scale_xyz: None,
            pivot: None,
        }),
    );

    let vfs = dir.vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let mut camera = IsometricCamera::new(128, 128);
    camera.look_at(500, 500, None);
    let ctx =
        GraphicsContext::new_headless(128, 128, RenderConfig::default()).expect("headless gpu");
    let mut renderer = WorldGpuRenderer::new(&ctx, (128, 128));

    let mut frame = RenderFrame::default();
    frame
        .skill_effects
        .push(make_descriptor(b"mod2x_alpha.3e".to_vec(), 50.0));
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
    let scene = renderer.compose_scene_queue(&ctx, &inputs, &frame);
    let SceneItem::Mesh(m) = &scene.items()[0].item else {
        panic!("expected mesh item");
    };
    assert_eq!(
        m.blend_mode,
        BlendMode::AlphaBlend,
        "flags & 0xff == 3 must not override (flags >> 8) & 0xff == 0 AlphaBlend"
    );
    // R=192/255 * 2 (~1.506), G=128/255 * 2 (~1.004), B=64/255 * 2 (~0.502).
    assert!(m.tint[0] > 1.45 && m.tint[0] < 1.55, "R={}", m.tint[0]);
    assert!(m.tint[1] > 0.95 && m.tint[1] < 1.05, "G={}", m.tint[1]);
    assert!(m.tint[2] > 0.45 && m.tint[2] < 0.55, "B={}", m.tint[2]);
}

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_render::{
    GraphicsContext, NpcResRegistry, RenderConfig, ANI_EOF_SENTINEL, ANI_MAGIC, MAT4_IDENTITY,
    MESH_MAGIC, MIN_MESH_HEADER_SIZE, MTL_MAGIC,
};
use jx2_screens::role_preview::{
    RolePreviewRenderer, RolePreviewState, RolePreviewTarget, RoleResourceConfig,
    DEFAULT_PREVIEW_YAW_RAD, ROLE_RESOURCE_INI_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const CLEAR_COLOR: wgpu::Color = wgpu::Color {
    r: 12.0 / 255.0,
    g: 24.0 / 255.0,
    b: 48.0 / 255.0,
    a: 1.0,
};

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "jx2_role_preview_test_{prefix}_{}_{id}",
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
        label: Some("role_preview_test_offscreen_target"),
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
        label: Some("role_preview_test_readback_staging"),
        size: u64::from(padded_bytes_per_row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = ctx
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("role_preview_test_readback_encoder"),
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
    let mut pixels = Vec::with_capacity((unpadded_bytes_per_row * height) as usize);
    for row in 0..height as usize {
        let start = row * padded_bytes_per_row as usize;
        let end = start + unpadded_bytes_per_row as usize;
        pixels.extend_from_slice(&mapped[start..end]);
    }
    drop(mapped);
    staging.unmap();
    pixels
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

fn is_clear_pixel(px: [u8; 4]) -> bool {
    px[0].abs_diff(12) <= 2 && px[1].abs_diff(24) <= 2 && px[2].abs_diff(48) <= 2
}

fn count_non_clear_in_rect(pixels: &[u8], width: u32, rx: u32, ry: u32, rw: u32, rh: u32) -> usize {
    let mut count = 0usize;
    for y in ry..(ry + rh) {
        for x in rx..(rx + rw) {
            if !is_clear_pixel(pixel_at(pixels, width, x, y)) {
                count += 1;
            }
        }
    }
    count
}

fn count_differing_pixels_in_rect(
    a: &[u8],
    b: &[u8],
    width: u32,
    rx: u32,
    ry: u32,
    rw: u32,
    rh: u32,
) -> usize {
    let mut diffs = 0usize;
    for y in ry..(ry + rh) {
        for x in rx..(rx + rw) {
            let pa = pixel_at(a, width, x, y);
            let pb = pixel_at(b, width, x, y);
            if pa[0].abs_diff(pb[0]) > 2 || pa[1].abs_diff(pb[1]) > 2 || pa[2].abs_diff(pb[2]) > 2 {
                diffs += 1;
            }
        }
    }
    diffs
}

/// Builds a valid binary `.mesh` containing an asymmetric skinned box centered around `y = [y_min, y_max]`.
fn build_synthetic_skinned_box_mesh(
    x_half: f32,
    y_min: f32,
    y_max: f32,
    z_half: f32,
    x_offset: f32,
) -> Vec<u8> {
    let x0 = -x_half + x_offset;
    let x1 = x_half + x_offset;
    let z0 = -z_half;
    let z1 = z_half;

    let face_defs: [([[f32; 3]; 4], [f32; 3]); 6] = [
        (
            [
                [x0, y_min, z0],
                [x1, y_min, z0],
                [x1, y_max, z0],
                [x0, y_max, z0],
            ],
            [0.0, 0.0, -1.0],
        ),
        (
            [
                [x1, y_min, z1],
                [x0, y_min, z1],
                [x0, y_max, z1],
                [x1, y_max, z1],
            ],
            [0.0, 0.0, 1.0],
        ),
        (
            [
                [x0, y_min, z1],
                [x0, y_min, z0],
                [x0, y_max, z0],
                [x0, y_max, z1],
            ],
            [-1.0, 0.0, 0.0],
        ),
        (
            [
                [x1, y_min, z0],
                [x1, y_min, z1],
                [x1, y_max, z1],
                [x1, y_max, z0],
            ],
            [1.0, 0.0, 0.0],
        ),
        (
            [
                [x0, y_max, z0],
                [x1, y_max, z0],
                [x1, y_max, z1],
                [x0, y_max, z1],
            ],
            [0.0, 1.0, 0.0],
        ),
        (
            [
                [x0, y_min, z1],
                [x1, y_min, z1],
                [x1, y_min, z0],
                [x0, y_min, z0],
            ],
            [0.0, -1.0, 0.0],
        ),
    ];

    let mut positions = Vec::with_capacity(24);
    let mut normals = Vec::with_capacity(24);
    let mut uvs = Vec::with_capacity(24);
    let mut faces = Vec::with_capacity(12);

    for (face_idx, (corners, normal)) in face_defs.iter().enumerate() {
        let base = (face_idx * 4) as u32;
        let face_uvs = [[0.0f32, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        for i in 0..4 {
            positions.push(corners[i]);
            normals.push(*normal);
            uvs.push(face_uvs[i]);
        }
        faces.push([base, base + 1, base + 2]);
        faces.push([base, base + 2, base + 3]);
    }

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
    for _ in 0..num_faces {
        out.extend_from_slice(&0u32.to_le_bytes());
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

fn build_synthetic_mtl(tex_filename: &str) -> Vec<u8> {
    let mut body = Vec::new();
    let diffuse = [1.0f32, 1.0, 1.0, 1.0];
    let ambient = [1.0f32, 1.0, 1.0, 1.0];
    let specular = [0.0f32, 0.0, 0.0, 1.0];
    let emissive = [0.0f32, 0.0, 0.0, 1.0];
    for arr in [diffuse, ambient, specular, emissive] {
        for v in arr {
            body.extend_from_slice(&v.to_le_bytes());
        }
    }
    body.extend_from_slice(&0.0f32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&1u32.to_le_bytes());

    body.extend_from_slice(&1.0f32.to_le_bytes());
    let mut map_type = [0u8; 20];
    map_type[..12].copy_from_slice(b"*MAP_DIFFUSE");
    body.extend_from_slice(&map_type);

    let mut raw_path = [0u8; 256];
    let path_str = format!(r"D:\Work\player\texture\{tex_filename}");
    let bytes = path_str.as_bytes();
    raw_path[..bytes.len()].copy_from_slice(bytes);
    body.extend_from_slice(&raw_path);
    body.extend_from_slice(&0u32.to_le_bytes());

    let total_len = (12 + body.len()) as u32;
    let mut out = Vec::with_capacity(total_len as usize);
    out.extend_from_slice(&MTL_MAGIC.to_le_bytes());
    out.extend_from_slice(&total_len.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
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

fn build_synthetic_ani(clip_name: &str) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&ANI_MAGIC.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&10u32.to_le_bytes());
    let mut name_buf = [0u8; 30];
    let nb = clip_name.as_bytes();
    name_buf[..nb.len().min(29)].copy_from_slice(&nb[..nb.len().min(29)]);
    out.extend_from_slice(&name_buf);

    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&100.0f32.to_le_bytes());

    let mut bone_name = [0u8; 30];
    bone_name[..5].copy_from_slice(b"Bip01");
    out.extend_from_slice(&bone_name);

    // Frame 0: identity, Frame 1: Y shift (+25 units) so animation advance visibly moves mesh.
    let frame0 = MAT4_IDENTITY;
    let mut frame1 = MAT4_IDENTITY;
    frame1[3][1] = 25.0;
    for m in [frame0, frame1] {
        for row in &m {
            for &v in row {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
    }
    out.extend_from_slice(&ANI_EOF_SENTINEL.to_le_bytes());
    out
}

#[test]
fn test_parse_synthetic_role_resource_ini_gbk() {
    let mut gbk_bytes = Vec::new();
    gbk_bytes.extend_from_slice(
        b"[Camera]\r\n\
Position=10,210,-420\r\n\
LookAt=5,135,2\r\n\
\r\n\
[RoleDetail]\r\n\
Height=310\r\n\
Scale=1.95\r\n\
\r\n\
[ModelPos]\r\n\
Left=370\r\n\
Top=245\r\n\
Scale=1.75\r\n\
\r\n\
[RoleAction]\r\n\
ActionNormal=",
    );
    gbk_bytes.extend_from_slice(b"\xD2\xD1\xBD\xA8\xD5\xBE\xC1\xA200\r\n");
    gbk_bytes.extend_from_slice(b"\r\n[NewRoleAction]\r\nActionNormal=");
    gbk_bytes.extend_from_slice(b"\xD0\xC2\xBD\xA8\xD5\xBE\xC1\xA200\r\n");
    gbk_bytes.extend_from_slice(b"\r\n[ManNormal]\r\nMeshBody=\\Image\\player\\");
    gbk_bytes.extend_from_slice(b"\xB1\xEA\xD7\xBC\xC4\xD0.mesh\r\nMtlBody=\\Image\\player\\");
    gbk_bytes
        .extend_from_slice(b"\xB1\xEA\xD7\xBC\xC4\xD0.mtl\r\nAniPath=\\Image\\player\\MA_STD\r\n");
    gbk_bytes.extend_from_slice(b"\r\n[ManStrong]\r\nMeshBody=\\Image\\player\\");
    gbk_bytes.extend_from_slice(b"\xBF\xFD\xCE\xE0\xC4\xD0.mesh\r\nMtlBody=\\Image\\player\\");
    gbk_bytes
        .extend_from_slice(b"\xBF\xFD\xCE\xE0\xC4\xD0.mtl\r\nAniPath=\\Image\\player\\MA_SUP\r\n");
    gbk_bytes.extend_from_slice(b"\r\n[WomanSexy]\r\nMeshBody=\\Image\\player\\");
    gbk_bytes.extend_from_slice(b"\xD0\xD4\xB8\xD0\xC5\xAE.mesh\r\nMtlBody=\\Image\\player\\");
    gbk_bytes
        .extend_from_slice(b"\xD0\xD4\xB8\xD0\xC5\xAE.mtl\r\nAniPath=\\Image\\player\\FM_SEX\r\n");
    gbk_bytes.extend_from_slice(b"\r\n[WomanAmoretto]\r\nMeshBody=\\Image\\player\\");
    gbk_bytes.extend_from_slice(b"\xBD\xBF\xD0\xA1\xC5\xAE.mesh\r\nMtlBody=\\Image\\player\\");
    gbk_bytes.extend_from_slice(b"\xBD\xBF\xD0\xA1\xC5\xAE.mtl\r\nAniPath=\\Image\\player\\FM_EFF\r\nActionNormal=custom_idle\r\n");

    let cfg = RoleResourceConfig::parse_gbk_bytes(&gbk_bytes);
    assert_eq!(cfg.camera_position, [10.0, 210.0, -420.0]);
    assert_eq!(cfg.camera_look_at, [5.0, 135.0, 2.0]);
    assert_eq!(cfg.role_detail_height, 310.0);
    assert_eq!(cfg.role_detail_scale, 1.95);
    assert_eq!(cfg.model_pos_left, 370.0);
    assert_eq!(cfg.model_pos_top, 245.0);
    assert_eq!(cfg.model_pos_scale, 1.75);
    assert_eq!(cfg.role_action_normal, "已建站立00");
    assert_eq!(cfg.new_role_action_normal, "新建站立00");

    assert_eq!(cfg.body_type(0).mesh_body, r"\Image\player\标准男.mesh");
    assert_eq!(cfg.body_type(0).mtl_body, r"\Image\player\标准男.mtl");
    assert_eq!(cfg.body_type(0).ani_path, r"\Image\player\MA_STD");
    assert_eq!(cfg.body_type(0).action_normal, "已建站立00");

    assert_eq!(cfg.body_type(1).mesh_body, r"\Image\player\魁梧男.mesh");
    assert_eq!(cfg.body_type(1).ani_path, r"\Image\player\MA_SUP");

    assert_eq!(cfg.body_type(2).mesh_body, r"\Image\player\性感女.mesh");
    assert_eq!(cfg.body_type(2).ani_path, r"\Image\player\FM_SEX");

    assert_eq!(cfg.body_type(3).mesh_body, r"\Image\player\娇小女.mesh");
    assert_eq!(cfg.body_type(3).ani_path, r"\Image\player\FM_EFF");
    assert_eq!(cfg.body_type(3).action_normal, "custom_idle");

    assert_eq!(cfg.body_type(4), cfg.body_type(0));
    assert_eq!(cfg.body_type(255), cfg.body_type(0));
}

#[test]
fn test_parse_str_bom_and_omitted_new_role_action() {
    let ini = "\u{feff}   [Camera]\nPosition=1,2,3\n[ManNormal]\nActionNormal=body_only_idle\n";
    let cfg = RoleResourceConfig::parse_str(ini);
    assert_eq!(cfg.camera_position, [1.0, 2.0, 3.0]);
    assert_eq!(cfg.body_type(0).action_normal, "body_only_idle");
    assert_eq!(
        cfg.new_role_action_normal,
        RoleResourceConfig::default().new_role_action_normal
    );
}

#[test]
fn test_role_preview_state_turns_and_advances() {
    let mut state = RolePreviewState::new();
    assert!((state.yaw_rad - DEFAULT_PREVIEW_YAW_RAD).abs() < 1e-6);
    assert_eq!(state.anim_time_s, 0.0);
    assert!(state.target.is_none());

    state.turn_left(0.25);
    assert!((state.yaw_rad - (DEFAULT_PREVIEW_YAW_RAD + 0.25)).abs() < 1e-5);
    state.turn_right(0.5);
    assert!((state.yaw_rad - (DEFAULT_PREVIEW_YAW_RAD - 0.25)).abs() < 1e-5);

    state.advance(0.16);
    state.advance(-1.0);
    assert!((state.anim_time_s - 0.16).abs() < 1e-6);
}

#[test]
fn test_headless_synthetic_role_select_and_create_role_render_and_yaw() {
    let tmp = TempDirGuard::new("synthetic_gpu");

    let leg_mesh = build_synthetic_skinned_box_mesh(16.0, 0.0, 70.0, 10.0, 0.0);
    let body_mesh = build_synthetic_skinned_box_mesh(24.0, 70.0, 140.0, 12.0, 12.0);
    let head_mesh = build_synthetic_skinned_box_mesh(14.0, 140.0, 175.0, 12.0, 0.0);
    let create_mesh = build_synthetic_skinned_box_mesh(28.0, 10.0, 170.0, 10.0, 16.0);

    tmp.write("image/player/leg0.mesh", &leg_mesh);
    tmp.write("image/player/leg0.mtl", &build_synthetic_mtl("leg0.tga"));
    tmp.write(
        "image/player/texture/leg0.tga",
        &build_synthetic_tga_rgba(4, 4, [60, 180, 240, 255]),
    );

    tmp.write("image/player/body0.mesh", &body_mesh);
    tmp.write("image/player/body0.mtl", &build_synthetic_mtl("body0.tga"));
    tmp.write(
        "image/player/texture/body0.tga",
        &build_synthetic_tga_rgba(4, 4, [240, 60, 50, 255]),
    );

    tmp.write("image/player/coat1.mesh", &body_mesh);
    tmp.write("image/player/coat1.mtl", &build_synthetic_mtl("coat1.tga"));
    tmp.write(
        "image/player/texture/coat1.tga",
        &build_synthetic_tga_rgba(4, 4, [50, 240, 80, 255]),
    );

    tmp.write("image/player/head0.mesh", &head_mesh);
    tmp.write("image/player/head0.mtl", &build_synthetic_mtl("head0.tga"));
    tmp.write(
        "image/player/texture/head0.tga",
        &build_synthetic_tga_rgba(4, 4, [245, 220, 170, 255]),
    );

    tmp.write("image/player/create0.mesh", &create_mesh);
    tmp.write(
        "image/player/create0.mtl",
        &build_synthetic_mtl("create0.tga"),
    );
    tmp.write(
        "image/player/texture/create0.tga",
        &build_synthetic_tga_rgba(4, 4, [230, 170, 50, 255]),
    );

    // Clip name intentionally differs from filename stem on idle_new to exercise fallback-to-first-clip.
    tmp.write(
        "image/player/ma_std/idle_sel.ani",
        &build_synthetic_ani("idle_sel"),
    );
    tmp.write(
        "image/player/ma_std/idle_new.ani",
        &build_synthetic_ani("fallback_first_clip"),
    );

    let vfs = VirtualFileSystem::new(&tmp.path, FindFileMode::DiskFirst);

    let mut config = RoleResourceConfig {
        model_pos_scale: 1.0,
        role_detail_scale: 1.0,
        role_action_normal: "idle_sel".to_string(),
        new_role_action_normal: "idle_new".to_string(),
        ..RoleResourceConfig::default()
    };
    config.body_types[0].mesh_body = r"\image\player\create0.mesh".to_string();
    config.body_types[0].mtl_body = r"\image\player\create0.mtl".to_string();
    config.body_types[0].ani_path = r"\image\player\ma_std".to_string();
    config.body_types[0].action_normal = "idle_sel".to_string();

    let mut npc_res = NpcResRegistry::new_empty();
    npc_res.equipment_part_rows.insert(
        "标准男主角头部.txt".to_string(),
        vec![("head0.mesh".to_string(), "head0.mtl".to_string())],
    );
    npc_res.equipment_part_rows.insert(
        "标准男主角躯体.txt".to_string(),
        vec![
            ("body0.mesh".to_string(), "body0.mtl".to_string()),
            ("coat1.mesh".to_string(), "coat1.mtl".to_string()),
        ],
    );
    npc_res.equipment_part_rows.insert(
        "标准男主角下身.txt".to_string(),
        vec![("leg0.mesh".to_string(), "leg0.mtl".to_string())],
    );

    let ctx = GraphicsContext::new_headless(256, 256, RenderConfig::default())
        .expect("headless GraphicsContext init failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 256, 256);

    let mut renderer = RolePreviewRenderer::with_resources(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        (128, 128),
        config,
        npc_res,
    );

    let viewport = [64.0, 32.0, 128.0, 192.0];

    // 1. RoleSelect target with show_coat=true (green coat1.tga) and invalid head_res_id=99 falling back to row 0.
    let mut state = RolePreviewState::new();
    state.target = Some(RolePreviewTarget::RoleSelect {
        body_type: 0,
        head_res_id: 99,
        body_res_id: 0,
        leg_res_id: 0,
        coat_head_res_id: 0,
        coat_body_res_id: 1,
        coat_leg_res_id: 0,
        show_coat: true,
    });

    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (256, 256),
        viewport,
        Some(CLEAR_COLOR),
        &vfs,
        &state,
    );
    let pixels_coat = readback_rgba8(&ctx, &target_tex, 256, 256);
    let non_clear_role = count_non_clear_in_rect(&pixels_coat, 256, 64, 32, 128, 192);
    assert!(
        non_clear_role > 50,
        "RoleSelect must draw non-clear pixels inside viewport_rect, got {non_clear_role}"
    );
    assert!(
        is_clear_pixel(pixel_at(&pixels_coat, 256, 8, 8)),
        "pixel outside viewport_rect must remain clear color"
    );

    // 2. Flipping show_coat=false switches body from green coat1.tga to red body0.tga.
    let mut state_no_coat = state.clone();
    state_no_coat.target = Some(RolePreviewTarget::RoleSelect {
        body_type: 0,
        head_res_id: 99,
        body_res_id: 0,
        leg_res_id: 0,
        coat_head_res_id: 0,
        coat_body_res_id: 1,
        coat_leg_res_id: 0,
        show_coat: false,
    });
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (256, 256),
        viewport,
        Some(CLEAR_COLOR),
        &vfs,
        &state_no_coat,
    );
    let pixels_no_coat = readback_rgba8(&ctx, &target_tex, 256, 256);
    let coat_diffs =
        count_differing_pixels_in_rect(&pixels_coat, &pixels_no_coat, 256, 64, 32, 128, 192);
    assert!(
        coat_diffs > 50,
        "toggling show_coat must change rendered torso pixels, got {coat_diffs}"
    );

    // 2b. Explicit 0xFFFF part IDs (both coat and base) fall back to row 0.
    let mut state_ffff = RolePreviewState::new();
    state_ffff.target = Some(RolePreviewTarget::RoleSelect {
        body_type: 0,
        head_res_id: u16::MAX,
        body_res_id: u16::MAX,
        leg_res_id: u16::MAX,
        coat_head_res_id: u16::MAX,
        coat_body_res_id: u16::MAX,
        coat_leg_res_id: u16::MAX,
        show_coat: true,
    });
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (256, 256),
        viewport,
        Some(CLEAR_COLOR),
        &vfs,
        &state_ffff,
    );
    let pixels_ffff = readback_rgba8(&ctx, &target_tex, 256, 256);
    let ffff_non_clear = count_non_clear_in_rect(&pixels_ffff, 256, 64, 32, 128, 192);
    assert!(
        ffff_non_clear > 50,
        "0xFFFF part IDs must fall back to row 0 and draw non-clear pixels, got {ffff_non_clear}"
    );
    let ffff_diffs =
        count_differing_pixels_in_rect(&pixels_no_coat, &pixels_ffff, 256, 64, 32, 128, 192);
    assert_eq!(
        ffff_diffs, 0,
        "0xFFFF part IDs must match row-0 fallback pixels"
    );

    // 2c. Out-of-range body_type (4) falls back to body_type 0 for RoleSelect part lookup.
    let mut state_oob_body = RolePreviewState::new();
    state_oob_body.target = Some(RolePreviewTarget::RoleSelect {
        body_type: 4,
        head_res_id: 0,
        body_res_id: 0,
        leg_res_id: 0,
        coat_head_res_id: 0,
        coat_body_res_id: 0,
        coat_leg_res_id: 0,
        show_coat: false,
    });
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (256, 256),
        viewport,
        Some(CLEAR_COLOR),
        &vfs,
        &state_oob_body,
    );
    let pixels_oob_body = readback_rgba8(&ctx, &target_tex, 256, 256);
    let oob_body_diffs =
        count_differing_pixels_in_rect(&pixels_no_coat, &pixels_oob_body, 256, 64, 32, 128, 192);
    assert_eq!(
        oob_body_diffs, 0,
        "out-of-range RoleSelect body_type=4 must fall back to body_type=0"
    );

    // 3. Advancing animation clock moves skinned mesh (frame 1 shifts +25 Y), and non-finite anim_time_s is guarded.
    let mut state_non_finite_anim = state.clone();
    state_non_finite_anim.anim_time_s = f32::INFINITY;
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (256, 256),
        viewport,
        Some(CLEAR_COLOR),
        &vfs,
        &state_non_finite_anim,
    );
    let pixels_inf_anim = readback_rgba8(&ctx, &target_tex, 256, 256);
    assert_eq!(
        count_differing_pixels_in_rect(&pixels_coat, &pixels_inf_anim, 256, 64, 32, 128, 192),
        0,
        "non-finite anim_time_s must fall back to 0.0 ms"
    );

    let mut state_anim = state.clone();
    state_anim.advance(0.1);
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (256, 256),
        viewport,
        Some(CLEAR_COLOR),
        &vfs,
        &state_anim,
    );
    let pixels_anim = readback_rgba8(&ctx, &target_tex, 256, 256);
    let anim_diffs =
        count_differing_pixels_in_rect(&pixels_coat, &pixels_anim, 256, 64, 32, 128, 192);
    assert!(
        anim_diffs > 20,
        "advancing anim_time_s must change rendered skeletal pose pixels, got {anim_diffs}"
    );

    // 4. Changing yaw_rad changes rendered RoleSelect pixels.
    state.turn_left(1.1);
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (256, 256),
        viewport,
        Some(CLEAR_COLOR),
        &vfs,
        &state,
    );
    let pixels_role_rotated = readback_rgba8(&ctx, &target_tex, 256, 256);
    let role_yaw_diffs =
        count_differing_pixels_in_rect(&pixels_coat, &pixels_role_rotated, 256, 64, 32, 128, 192);
    assert!(
        role_yaw_diffs > 20,
        "changing yaw_rad must change rendered RoleSelect pixels, got {role_yaw_diffs}"
    );

    // 5. CreateRole target & yaw rotation (also exercises fallback-to-first-clip animation).
    let mut create_state = RolePreviewState::new();
    create_state.target = Some(RolePreviewTarget::CreateRole { body_type: 0 });
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (256, 256),
        viewport,
        Some(CLEAR_COLOR),
        &vfs,
        &create_state,
    );
    let pixels_create_a = readback_rgba8(&ctx, &target_tex, 256, 256);
    let non_clear_create = count_non_clear_in_rect(&pixels_create_a, 256, 64, 32, 128, 192);
    assert!(
        non_clear_create > 50,
        "CreateRole must draw non-clear pixels inside viewport_rect, got {non_clear_create}"
    );

    create_state.turn_right(1.2);
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (256, 256),
        viewport,
        Some(CLEAR_COLOR),
        &vfs,
        &create_state,
    );
    let pixels_create_b = readback_rgba8(&ctx, &target_tex, 256, 256);
    let create_yaw_diffs =
        count_differing_pixels_in_rect(&pixels_create_a, &pixels_create_b, 256, 64, 32, 128, 192);
    assert!(
        create_yaw_diffs > 20,
        "changing yaw_rad must change rendered CreateRole pixels, got {create_yaw_diffs}"
    );
}

#[test]
fn test_headless_viewport_clamping_offscreen_and_non_finite() {
    let tmp = TempDirGuard::new("viewport_clamp");
    let create_mesh = build_synthetic_skinned_box_mesh(28.0, 10.0, 170.0, 10.0, 0.0);
    tmp.write("image/player/create0.mesh", &create_mesh);
    tmp.write(
        "image/player/create0.mtl",
        &build_synthetic_mtl("create0.tga"),
    );
    tmp.write(
        "image/player/texture/create0.tga",
        &build_synthetic_tga_rgba(4, 4, [230, 170, 50, 255]),
    );

    let vfs = VirtualFileSystem::new(&tmp.path, FindFileMode::DiskFirst);
    let mut config = RoleResourceConfig {
        role_detail_scale: 1.0,
        ..RoleResourceConfig::default()
    };
    config.body_types[0].mesh_body = r"\image\player\create0.mesh".to_string();
    config.body_types[0].mtl_body = r"\image\player\create0.mtl".to_string();
    config.body_types[0].ani_path.clear();

    let ctx = GraphicsContext::new_headless(256, 256, RenderConfig::default())
        .expect("headless GraphicsContext init failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 256, 256);

    let mut renderer = RolePreviewRenderer::with_resources(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        (256, 256),
        config,
        NpcResRegistry::new_empty(),
    );

    let mut state = RolePreviewState::new();
    state.target = Some(RolePreviewTarget::CreateRole { body_type: 0 });

    // 1. Partially off-screen negative x/y: [-64, -32, 128, 192] intersects [0..64, 0..160].
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (256, 256),
        [-64.0, -32.0, 128.0, 192.0],
        Some(CLEAR_COLOR),
        &vfs,
        &state,
    );
    let pixels_neg = readback_rgba8(&ctx, &target_tex, 256, 256);
    let inside_neg = count_non_clear_in_rect(&pixels_neg, 256, 0, 0, 64, 160);
    assert!(
        inside_neg > 20,
        "partially negative viewport must render inside [0..64, 0..160], got {inside_neg}"
    );
    assert_eq!(
        count_non_clear_in_rect(&pixels_neg, 256, 64, 0, 192, 256),
        0,
        "clamped negative-x viewport must not bleed past x=64"
    );
    assert_eq!(
        count_non_clear_in_rect(&pixels_neg, 256, 0, 160, 64, 96),
        0,
        "clamped negative-y viewport must not bleed past y=160"
    );

    // 2. Partially off-screen right/bottom overflow: [192, 128, 128, 192] intersects [192..256, 128..256].
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (256, 256),
        [192.0, 128.0, 128.0, 192.0],
        Some(CLEAR_COLOR),
        &vfs,
        &state,
    );
    let pixels_overflow = readback_rgba8(&ctx, &target_tex, 256, 256);
    let inside_overflow = count_non_clear_in_rect(&pixels_overflow, 256, 192, 128, 64, 128);
    assert!(
        inside_overflow > 20,
        "right/bottom overflow viewport must render inside [192..256, 128..256], got {inside_overflow}"
    );
    assert_eq!(
        count_non_clear_in_rect(&pixels_overflow, 256, 0, 0, 192, 256),
        0,
        "clamped overflow viewport must not bleed left of x=192"
    );
    assert_eq!(
        count_non_clear_in_rect(&pixels_overflow, 256, 192, 0, 64, 128),
        0,
        "clamped overflow viewport must not bleed above y=128"
    );

    // 3. Fully off-screen and non-finite rects with clear_color=None must be no-ops preserving target pixels.
    let empty_or_invalid_rects = [
        [-200.0, 32.0, 100.0, 128.0],
        [32.0, -200.0, 128.0, 100.0],
        [300.0, 32.0, 100.0, 128.0],
        [32.0, 300.0, 128.0, 100.0],
        [f32::NAN, 0.0, 128.0, 128.0],
        [0.0, f32::INFINITY, 128.0, 128.0],
        [0.0, 0.0, f32::NEG_INFINITY, 128.0],
    ];
    for rect in empty_or_invalid_rects {
        renderer.render_to_view(
            ctx.device(),
            ctx.queue(),
            &target_view,
            (256, 256),
            rect,
            None,
            &vfs,
            &state,
        );
    }
    let pixels_after_noop = readback_rgba8(&ctx, &target_tex, 256, 256);
    assert_eq!(
        count_differing_pixels_in_rect(&pixels_overflow, &pixels_after_noop, 256, 0, 0, 256, 256),
        0,
        "fully off-screen and non-finite rects with clear_color=None must not modify target"
    );

    // 4. Fully off-screen and non-finite rects with clear_color=Some must clear cleanly with zero draws.
    for rect in empty_or_invalid_rects {
        renderer.render_to_view(
            ctx.device(),
            ctx.queue(),
            &target_view,
            (256, 256),
            rect,
            Some(CLEAR_COLOR),
            &vfs,
            &state,
        );
        let pixels_cleared = readback_rgba8(&ctx, &target_tex, 256, 256);
        assert_eq!(
            count_non_clear_in_rect(&pixels_cleared, 256, 0, 0, 256, 256),
            0,
            "fully off-screen/non-finite rect {rect:?} must draw zero pixels"
        );
    }
}

#[test]
fn test_real_client_vfs_role_resource_and_headless_preview() {
    let client_path = std::env::var_os("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(REAL_CLIENT_DIR).to_path_buf());
    if !client_path.exists() {
        return;
    }

    let data_dir = jx2_vfs::resolve_or_default_child(&client_path, "data");
    let mut vfs = VirtualFileSystem::new(&client_path, FindFileMode::PakFirst);
    for pak_name in [
        "update_c.pak",
        "shiina.pak",
        "settings.pak",
        "image.pak",
        "update.pak",
        "resource.pak",
    ] {
        let pak_path = jx2_vfs::resolve_or_default_child(&data_dir, pak_name);
        if pak_path.exists() {
            if let Ok(archive) = PakArchive::open(&pak_path) {
                vfs.add_package(archive);
            }
        }
    }

    assert!(
        vfs.read_file_by_hash(ROLE_RESOURCE_INI_HASH).is_ok(),
        "role_resource.ini (0x9080eb56) must exist in real client VFS"
    );

    let cfg = RoleResourceConfig::from_vfs(&vfs)
        .expect("RoleResourceConfig::from_vfs must parse real role_resource.ini");
    assert_eq!(cfg.camera_position, [0.0, 200.0, -400.0]);
    assert_eq!(cfg.camera_look_at, [0.0, 130.0, 0.0]);
    assert_eq!(cfg.role_detail_height, 300.0);
    assert!((cfg.role_detail_scale - 1.9).abs() < 1e-5);
    assert_eq!(cfg.role_action_normal, "已建站立00");
    assert_eq!(cfg.new_role_action_normal, "新建站立00");
    for body_type in 0..=3 {
        assert!(!cfg.body_type(body_type).mesh_body.is_empty());
        assert!(!cfg.body_type(body_type).mtl_body.is_empty());
        assert!(!cfg.body_type(body_type).ani_path.is_empty());
        assert!(!cfg.body_type(body_type).action_normal.is_empty());
    }

    let ctx = GraphicsContext::new_headless(320, 320, RenderConfig::default())
        .expect("headless GraphicsContext init failed");
    let (target_tex, target_view) = create_offscreen_target(&ctx, 320, 320);

    let mut renderer = RolePreviewRenderer::new(
        ctx.device(),
        ctx.queue(),
        ctx.texture_format,
        (320, 320),
        &vfs,
    );

    let viewport = [64.0, 20.0, 192.0, 280.0];

    // 1. Real RoleSelect 3-part preview
    let mut sel_state = RolePreviewState::new();
    sel_state.target = Some(RolePreviewTarget::RoleSelect {
        body_type: 0,
        head_res_id: 0,
        body_res_id: 0,
        leg_res_id: 0,
        coat_head_res_id: 0,
        coat_body_res_id: 0,
        coat_leg_res_id: 0,
        show_coat: false,
    });
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (320, 320),
        viewport,
        Some(CLEAR_COLOR),
        &vfs,
        &sel_state,
    );
    let sel_a = readback_rgba8(&ctx, &target_tex, 320, 320);
    let sel_non_clear = count_non_clear_in_rect(&sel_a, 320, 64, 20, 192, 280);
    assert!(
        sel_non_clear > 100,
        "real client RoleSelect preview must draw non-clear pixels, got {sel_non_clear}"
    );
    assert!(
        is_clear_pixel(pixel_at(&sel_a, 320, 4, 4)),
        "pixel outside viewport_rect must remain clear color"
    );

    sel_state.turn_left(1.2);
    sel_state.advance(0.2);
    renderer.render_to_view(
        ctx.device(),
        ctx.queue(),
        &target_view,
        (320, 320),
        viewport,
        Some(CLEAR_COLOR),
        &vfs,
        &sel_state,
    );
    let sel_b = readback_rgba8(&ctx, &target_tex, 320, 320);
    let sel_diffs = count_differing_pixels_in_rect(&sel_a, &sel_b, 320, 64, 20, 192, 280);
    assert!(
        sel_diffs > 50,
        "rotating real RoleSelect preview must change rendered pixels, got {sel_diffs}"
    );

    // 2. Real CreateRole single-mesh preview across all 4 body types (0..=3)
    for body_type in 0..=3u8 {
        let mut create_state = RolePreviewState::new();
        create_state.target = Some(RolePreviewTarget::CreateRole { body_type });
        renderer.render_to_view(
            ctx.device(),
            ctx.queue(),
            &target_view,
            (320, 320),
            viewport,
            Some(CLEAR_COLOR),
            &vfs,
            &create_state,
        );
        let create_a = readback_rgba8(&ctx, &target_tex, 320, 320);
        let create_non_clear = count_non_clear_in_rect(&create_a, 320, 64, 20, 192, 280);
        assert!(
            create_non_clear > 100,
            "real client CreateRole body_type={body_type} must draw non-clear pixels, got {create_non_clear}"
        );

        create_state.turn_right(1.2);
        create_state.advance(0.2);
        renderer.render_to_view(
            ctx.device(),
            ctx.queue(),
            &target_view,
            (320, 320),
            viewport,
            Some(CLEAR_COLOR),
            &vfs,
            &create_state,
        );
        let create_b = readback_rgba8(&ctx, &target_tex, 320, 320);
        let create_diffs =
            count_differing_pixels_in_rect(&create_a, &create_b, 320, 64, 20, 192, 280);
        assert!(
            create_diffs > 50,
            "rotating real CreateRole body_type={body_type} must change rendered pixels, got {create_diffs}"
        );
    }
}

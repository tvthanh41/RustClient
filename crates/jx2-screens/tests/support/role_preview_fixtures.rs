use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_render::{GraphicsContext, MAT4_IDENTITY, MESH_MAGIC, MIN_MESH_HEADER_SIZE};

pub(super) struct TempDirGuard {
    pub(super) path: PathBuf,
}

impl TempDirGuard {
    pub(super) fn new(prefix: &str) -> Self {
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

    pub(super) fn write(&self, rel_path: &str, bytes: &[u8]) {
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

pub(super) fn create_offscreen_target(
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

pub(super) fn build_synthetic_skinned_box_mesh(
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

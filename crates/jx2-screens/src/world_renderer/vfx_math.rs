use super::*;

pub(crate) struct EvaluatedType6Mesh {
    pub(crate) mesh: Arc<MeshFile>,
    pub(crate) pose: SkeletalPose,
    pub(crate) morph_overrides: Vec<(u32, [f32; 3])>,
}

pub(crate) fn empty_pose() -> SkeletalPose {
    SkeletalPose {
        bone_palette: Vec::new(),
        socket_matrices: Vec::new(),
    }
}

pub(super) fn make_static_mesh(
    id: MeshId,
    vertices: Vec<MeshVertex>,
    indices: Vec<u32>,
) -> MeshFile {
    let subset = MeshSubset {
        material_id: 0,
        index_start: 0,
        index_count: indices.len() as u32,
    };
    MeshFile {
        id,
        vertices,
        indices,
        subsets: vec![subset],
        bones: Vec::new(),
        sockets: Vec::new(),
        max_blend_weights_per_vertex: 0,
    }
}

pub(super) fn static_vertex(position: [f32; 3], normal: [f32; 3], uv: [f32; 2]) -> MeshVertex {
    MeshVertex {
        position,
        normal,
        uv,
        bone_indices: [0; 4],
        bone_weights: [0.0; 4],
    }
}

pub(super) fn build_unit_quad_mesh() -> MeshFile {
    let normal = [0.0, 0.0, -1.0];
    let vertices = vec![
        static_vertex([-1.0, 1.0, 0.0], normal, [0.0, 0.0]),
        static_vertex([1.0, 1.0, 0.0], normal, [1.0, 0.0]),
        static_vertex([1.0, -1.0, 0.0], normal, [1.0, 1.0]),
        static_vertex([-1.0, -1.0, 0.0], normal, [0.0, 1.0]),
    ];
    make_static_mesh(MeshId::next(), vertices, vec![0, 1, 2, 0, 2, 3])
}

/// Unit upper hemisphere dome matching `represent3.dll 0x10010e00` (`phi in 0..=PI/2`, planar polar UVs).
pub(super) fn build_unit_sphere_mesh(stacks: u32, slices: u32) -> MeshFile {
    let mut vertices = Vec::with_capacity(((stacks + 1) * (slices + 1)) as usize);
    let mut indices = Vec::with_capacity((stacks * slices * 6) as usize);

    for i in 0..=stacks {
        let v_frac = i as f32 / stacks as f32;
        let phi = v_frac * FRAC_PI_2;
        let (sin_p, cos_p) = phi.sin_cos();
        for j in 0..=slices {
            let u_frac = j as f32 / slices as f32;
            let theta = u_frac * TAU;
            let (sin_t, cos_t) = theta.sin_cos();
            let normal = [cos_p * cos_t, sin_p, cos_p * sin_t];
            let uv = [0.5 + 0.5 * normal[0], 0.5 + 0.5 * normal[2]];
            vertices.push(static_vertex(normal, normal, uv));
        }
    }

    let stride = slices + 1;
    for i in 0..stacks {
        for j in 0..slices {
            let a = i * stride + j;
            let b = a + stride;
            let c = a + 1;
            let d = b + 1;
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }

    make_static_mesh(MeshId::next(), vertices, indices)
}

pub(super) fn build_unit_cylinder_mesh(slices: u32, norm_top: f32, norm_bottom: f32) -> MeshFile {
    let mut vertices = Vec::with_capacity(((slices + 1) * 2) as usize);
    let mut indices = Vec::with_capacity((slices * 6) as usize);

    for ring in 0..=1u32 {
        let (y, r, v) = if ring == 0 {
            (1.0, norm_top, 0.0)
        } else {
            (-1.0, norm_bottom, 1.0)
        };
        for j in 0..=slices {
            let u = j as f32 / slices as f32;
            let (sin_t, cos_t) = (u * TAU).sin_cos();
            let pos = [r * cos_t, y, r * sin_t];
            let normal = [cos_t, 0.0, sin_t];
            vertices.push(static_vertex(pos, normal, [u, v]));
        }
    }

    let stride = slices + 1;
    for j in 0..slices {
        let a = j;
        let b = j + stride;
        let c = j + 1;
        let d = b + 1;
        indices.extend_from_slice(&[a, b, c, b, d, c]);
    }

    make_static_mesh(MeshId::next(), vertices, indices)
}

pub(crate) fn build_3e_local_srt_with_pivot(
    pos: [f32; 3],
    rot_y: f32,
    x_pitch: f32,
    scale: [f32; 3],
    pivot: [f32; 3],
) -> [[f32; 4]; 4] {
    let scale_m = [
        [scale[0], 0.0, 0.0, 0.0],
        [0.0, scale[1], 0.0, 0.0],
        [0.0, 0.0, scale[2], 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let (sin_x, cos_x) = x_pitch.sin_cos();
    let rx_m = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cos_x, sin_x, 0.0],
        [0.0, -sin_x, cos_x, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let (sin_y, cos_y) = rot_y.sin_cos();
    let ry_m = [
        [cos_y, 0.0, sin_y, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sin_y, 0.0, cos_y, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    // `represent3.dll 0x100114dd..0x100115a9`: S * T(-pivot) * (Rx * Ry) * T(pos + pivot).
    let neg_pivot_m = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [-pivot[0], -pivot[1], -pivot[2], 1.0],
    ];
    let rot_xy = mat4_mul(&rx_m, &ry_m);
    let rot_pivoted = mat4_mul(&neg_pivot_m, &rot_xy);
    let mut local = mat4_mul(&scale_m, &rot_pivoted);
    local[3][0] += pos[0] + pivot[0];
    local[3][1] += pos[1] + pivot[1];
    local[3][2] += pos[2] + pivot[2];
    local
}

/// Builds the 4x4 world-space transform for an unbound `.3e` emitter with 64-direction heading `dir`.
#[must_use]
pub fn build_3e_world_transform(
    world_mps: (i32, i32),
    height: i32,
    dir: u8,
    pos: [f32; 3],
    rot_y: f32,
    x_pitch: f32,
    scale: [f32; 3],
) -> [[f32; 4]; 4] {
    build_3e_world_transform_with_pivot(
        world_mps,
        height,
        dir,
        pos,
        rot_y,
        x_pitch,
        scale,
        [0.0, 0.0, 0.0],
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_3e_world_transform_with_pivot(
    world_mps: (i32, i32),
    height: i32,
    dir: u8,
    pos: [f32; 3],
    rot_y: f32,
    x_pitch: f32,
    scale: [f32; 3],
    pivot: [f32; 3],
) -> [[f32; 4]; 4] {
    let local_srt = build_3e_local_srt_with_pivot(pos, rot_y, x_pitch, scale, pivot);
    let yaw = dir64_to_yaw_radians(dir);
    let (sin_yaw, cos_yaw) = yaw.sin_cos();
    let dir_ry_m = [
        [cos_yaw, 0.0, sin_yaw, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sin_yaw, 0.0, cos_yaw, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let inv_elev = 1.0 / Z_ELEVATION_SCREEN_FACTOR;
    let basis_m = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, inv_elev, 0.0],
        [0.0, -1.0, 0.0, 0.0],
        [world_mps.0 as f32, world_mps.1 as f32, height as f32, 1.0],
    ];
    let rotated = mat4_mul(&local_srt, &dir_ry_m);
    mat4_mul(&rotated, &basis_m)
}

/// Builds the 4x4 world transform for a socket-bound `.3e` emitter (`local_srt * RotZ(-π/2) * socket_world`).
///
/// See `docs/evidence/skill-animation-and-3e-sfx-rendering.md` (`represent3.dll 0x1001f780..0x1001f886`).
#[must_use]
pub fn build_3e_socket_world_transform(
    socket_world: [[f32; 4]; 4],
    pos: [f32; 3],
    rot_y: f32,
    x_pitch: f32,
    scale: [f32; 3],
) -> [[f32; 4]; 4] {
    build_3e_socket_world_transform_with_pivot(
        socket_world,
        pos,
        rot_y,
        x_pitch,
        scale,
        [0.0, 0.0, 0.0],
    )
}

pub(crate) fn build_3e_socket_world_transform_with_pivot(
    socket_world: [[f32; 4]; 4],
    pos: [f32; 3],
    rot_y: f32,
    x_pitch: f32,
    scale: [f32; 3],
    pivot: [f32; 3],
) -> [[f32; 4]; 4] {
    let local_srt = build_3e_local_srt_with_pivot(pos, rot_y, x_pitch, scale, pivot);
    let (sin_z, cos_z) = (-FRAC_PI_2).sin_cos();
    let rz_m = [
        [cos_z, sin_z, 0.0, 0.0],
        [-sin_z, cos_z, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let aligned = mat4_mul(&local_srt, &rz_m);
    mat4_mul(&aligned, &socket_world)
}

pub(super) fn sample_scalar_track(times: &[u32], values: &[f32], t_ms: f32, default: f32) -> f32 {
    let len = times.len().min(values.len());
    if len == 0 {
        return default;
    }
    let (i0, i1, frac) = find_keyframe_segment(times, len, t_ms);
    let a = values[i0];
    let b = values[i1];
    a + (b - a) * frac
}

#[allow(clippy::too_many_arguments)]
#[inline]
pub(crate) fn push_centered_sprite_quad(
    scene: &mut SceneQueue,
    layer: SceneLayer,
    sort_key: f64,
    entity_id: u64,
    cx: f32,
    cy: f32,
    w: f32,
    h: f32,
    color: [f32; 4],
    tex_key: u32,
    blend_mode: BlendMode,
    depth_test: bool,
    depth_z: f32,
) {
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let quad = SpriteQuad {
        x0: cx - half_w,
        y0: cy - half_h,
        x1: cx + half_w,
        y1: cy + half_h,
        u0: 0.0,
        v0: 0.0,
        u1: 1.0,
        v1: 1.0,
        color,
    };
    scene.push_sprite_with_depth_z(
        layer,
        sort_key,
        entity_id,
        quad,
        blend_mode,
        u64::from(tex_key),
        depth_test,
        depth_z,
    );
}

#[inline]
pub(crate) fn spr_frame_tex_key(spr_hash: u32, frame_idx: usize) -> u32 {
    if frame_idx == 0 {
        return spr_hash;
    }
    let mut x = spr_hash ^ ((frame_idx as u32).wrapping_mul(0x9e37_79b9));
    x ^= x >> 16;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    if x == 0 {
        1
    } else {
        x
    }
}

#[inline]
pub(crate) fn evaluate_track_time_ms(elapsed_ms: f32, duration_ms: u32, looping: bool) -> f32 {
    if duration_ms == 0 {
        return 0.0;
    }
    let dur = duration_ms as f32;
    if looping {
        elapsed_ms.max(0.0) % dur
    } else {
        elapsed_ms.clamp(0.0, dur)
    }
}

fn find_keyframe_segment(times: &[u32], len: usize, t_ms: f32) -> (usize, usize, f32) {
    if len <= 1 || t_ms <= times[0] as f32 {
        return (0, 0, 0.0);
    }
    if t_ms >= times[len - 1] as f32 {
        return (len - 1, len - 1, 0.0);
    }
    for i in 0..len - 1 {
        let t0 = times[i] as f32;
        let t1 = times[i + 1] as f32;
        if t_ms <= t1 {
            let span = t1 - t0;
            let frac = if span > 0.0 {
                ((t_ms - t0) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return (i, i + 1, frac);
        }
    }
    (len - 1, len - 1, 0.0)
}

fn find_step_keyframe_index(times: &[u32], len: usize, t_ms: f32) -> usize {
    if len <= 1 || t_ms < times[0] as f32 {
        return 0;
    }
    let mut active = 0usize;
    for (i, &t) in times[..len].iter().enumerate() {
        if t_ms >= t as f32 {
            active = i;
        } else {
            break;
        }
    }
    active
}

pub(super) fn sample_vec3_track(
    times: &[u32],
    values: &[[f32; 3]],
    t_ms: f32,
    default: [f32; 3],
) -> [f32; 3] {
    let len = times.len().min(values.len());
    if len == 0 {
        return default;
    }
    let (i0, i1, frac) = find_keyframe_segment(times, len, t_ms);
    let a = values[i0];
    let b = values[i1];
    [
        a[0] + (b[0] - a[0]) * frac,
        a[1] + (b[1] - a[1]) * frac,
        a[2] + (b[2] - a[2]) * frac,
    ]
}

pub(super) fn evaluate_emitter_color(
    tracks: &EffectKeyTracks,
    color_bias: i8,
    t_ms: f32,
) -> [f32; 4] {
    let color_len = tracks.color_times.len().min(tracks.color_values.len());
    let (rgb, color_a, has_nonzero_color_alpha) = if color_len == 0 {
        ([1.0, 1.0, 1.0], 1.0, true)
    } else {
        let (i0, i1, frac) = find_keyframe_segment(&tracks.color_times, color_len, t_ms);
        let c0 = tracks.color_values[i0];
        let c1 = tracks.color_values[i1];
        let lerp_u8 = |a: u8, b: u8| -> f32 {
            let fa = f32::from(a) / 255.0;
            let fb = f32::from(b) / 255.0;
            (fa + (fb - fa) * frac).clamp(0.0, 1.0)
        };
        let has_nonzero_a = tracks.color_values[..color_len].iter().any(|c| c[3] != 0);
        // Track 2 stores D3DCOLOR `[b, g, r, a]`.
        (
            [
                lerp_u8(c0[2], c1[2]),
                lerp_u8(c0[1], c1[1]),
                lerp_u8(c0[0], c1[0]),
            ],
            lerp_u8(c0[3], c1[3]),
            has_nonzero_a,
        )
    };

    let alpha_len = tracks
        .visibility_times
        .len()
        .min(tracks.visibility_values.len());
    let base_a = if has_nonzero_color_alpha {
        color_a
    } else {
        1.0
    };
    let final_a = if alpha_len == 0 {
        base_a
    } else {
        // Track 4 is a step-function boolean (`u32 != 0`, no interpolation).
        let idx = find_step_keyframe_index(&tracks.visibility_times, alpha_len, t_ms);
        if tracks.visibility_values[idx].to_bits() != 0 {
            base_a.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };

    let bias = f32::from(color_bias) / 256.0;
    [
        (rgb[0] + bias).clamp(0.0, 1.0),
        (rgb[1] + bias).clamp(0.0, 1.0),
        (rgb[2] + bias).clamp(0.0, 1.0),
        final_a,
    ]
}

/// Resolves a raw `missle_res.txt` / `skill_res.txt` SFX path (`z_unpacked.exe 0x0045d021..0x0045d3b5`).
///
/// Trims ASCII whitespace, splits on `,` (selecting token `1` if `crit_variant` and non-empty,
/// else token `0`), and prepends `\image\effect\sfx\` unless already rooted with `\` or `/`.
#[must_use]
pub fn resolve_sfx_virtual_path(raw: &[u8], crit_variant: bool) -> Option<Vec<u8>> {
    const SFX_PREFIX: &[u8] = b"\\image\\effect\\sfx\\";
    let trimmed = trim_ascii_ws(raw);
    if trimmed.is_empty() {
        return None;
    }

    let mut tokens = trimmed.split(|&b| b == b',');
    let tok0 = trim_ascii_ws(tokens.next().unwrap_or(&[]));
    let tok1 = tokens.next().map(trim_ascii_ws).unwrap_or(&[]);
    let selected = if crit_variant && !tok1.is_empty() {
        tok1
    } else {
        tok0
    };
    if selected.is_empty() {
        return None;
    }

    if selected.starts_with(b"\\") || selected.starts_with(b"/") {
        Some(selected.to_vec())
    } else {
        let mut out = Vec::with_capacity(SFX_PREFIX.len() + selected.len());
        out.extend_from_slice(SFX_PREFIX);
        out.extend_from_slice(selected);
        Some(out)
    }
}

#[inline]
pub(super) fn trim_ascii_ws(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !b.is_ascii_whitespace())
        .map_or(start, |idx| idx + 1);
    &bytes[start..end]
}

#[inline]
pub(super) fn raw_ends_with_ascii_ci(raw: &[u8], suffix: &[u8]) -> bool {
    raw.len() >= suffix.len() && raw[raw.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

pub(super) fn read_raw_vfs_bytes(
    vfs: &VirtualFileSystem,
    raw: &[u8],
    direct_hash: u32,
) -> Option<Vec<u8>> {
    if let Ok(bytes) = vfs.read_file_by_hash(direct_hash) {
        return Some(bytes);
    }
    if !raw.starts_with(b"\\") && !raw.starts_with(b"/") {
        let mut prefixed = Vec::with_capacity(raw.len() + 1);
        prefixed.push(b'\\');
        prefixed.extend_from_slice(raw);
        if let Ok(bytes) = vfs.read_file_by_hash(jx2_vfs::hash_bytes(&prefixed)) {
            return Some(bytes);
        }
    }
    let decoded = decode_gbk_text(raw);
    read_vfs_gbk(vfs, &decoded).ok()
}

#[inline]
pub(super) fn missile_phase_fallback_color(phase: MissilePhase) -> Option<[f32; 4]> {
    match phase {
        MissilePhase::Wait => None,
        MissilePhase::Fly => Some([1.0, 0.85, 0.25, 0.9]),
        MissilePhase::Collision => Some([1.0, 0.35, 0.15, 0.95]),
        MissilePhase::Vanish => Some([0.7, 0.9, 1.0, 0.6]),
    }
}

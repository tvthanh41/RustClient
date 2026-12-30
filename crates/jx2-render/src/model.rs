//! 3D Entity Model (`model_t`), Paperdoll Assembly, Bone Hierarchy & Socket Attachment.
//!
//! Re-engineered from `represent3.dll` (`VA 0x1001ef00..0x1002169a`).
//! Implements hardware skeletal animation pose evaluation, vertex morphing,
//! socket attachment (weapons/mounts), and synchronized multi-part Paperdoll rendering.

use std::sync::{Arc, OnceLock};

use crate::animation::{AnimationClip, AnimationSetFile, SkeletalTrack};
use crate::material::MaterialFile;
use crate::mesh::MeshFile;

/// 4x4 Identity Matrix in Direct3D row-major layout.
pub const MAT4_IDENTITY: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Multiplies two 4x4 matrices: `C = A * B`.
///
/// Follows Direct3D row-vector convention: `v_out = v_in * A * B`.
pub fn mat4_mul(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut out = [[0.0f32; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            out[r][c] =
                a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c] + a[r][3] * b[3][c];
        }
    }
    out
}

/// Inverts a 4x4 matrix; `None` when singular or non-finite (legacy `D3DXMatrixInverse`, represent3.dll `0x1000e6a8`).
#[allow(clippy::needless_range_loop)]
pub fn mat4_invert(m: &[[f32; 4]; 4]) -> Option<[[f32; 4]; 4]> {
    let mut a = *m;
    let mut inv = MAT4_IDENTITY;
    for col in 0..4 {
        let pivot = (col..4).max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()))?;
        if !a[pivot][col].is_finite() || a[pivot][col].abs() < 1e-9 {
            return None;
        }
        a.swap(col, pivot);
        inv.swap(col, pivot);
        let scale = 1.0 / a[col][col];
        for c in 0..4 {
            a[col][c] *= scale;
            inv[col][c] *= scale;
        }
        for r in 0..4 {
            if r != col {
                let f = a[r][col];
                for c in 0..4 {
                    a[r][c] -= f * a[col][c];
                    inv[r][c] -= f * inv[col][c];
                }
            }
        }
    }
    inv.iter().flatten().all(|v| v.is_finite()).then_some(inv)
}

/// Linearly interpolates between two 4x4 matrices: `(1 - t) * A + t * B`.
pub fn mat4_lerp(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4], t: f32) -> [[f32; 4]; 4] {
    let mut out = [[0.0f32; 4]; 4];
    let inv_t = 1.0 - t;
    for r in 0..4 {
        for c in 0..4 {
            out[r][c] = a[r][c] * inv_t + b[r][c] * t;
        }
    }
    out
}

#[inline]
fn mat3_det(m: &[[f32; 3]; 3]) -> f32 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

/// Converts a Direct3D row-major proper rotation matrix to a unit quaternion `[x, y, z, w]`.
fn mat3_to_quat(m: &[[f32; 3]; 3]) -> [f32; 4] {
    let tr = m[0][0] + m[1][1] + m[2][2];
    let q = if tr > 0.0 {
        let s = (1.0 + tr).max(0.0).sqrt() * 2.0;
        if s <= 1e-12 {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            [
                (m[1][2] - m[2][1]) / s,
                (m[2][0] - m[0][2]) / s,
                (m[0][1] - m[1][0]) / s,
                0.25 * s,
            ]
        }
    } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
        let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).max(0.0).sqrt() * 2.0;
        if s <= 1e-12 {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            [
                0.25 * s,
                (m[0][1] + m[1][0]) / s,
                (m[2][0] + m[0][2]) / s,
                (m[1][2] - m[2][1]) / s,
            ]
        }
    } else if m[1][1] > m[2][2] {
        let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).max(0.0).sqrt() * 2.0;
        if s <= 1e-12 {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            [
                (m[0][1] + m[1][0]) / s,
                0.25 * s,
                (m[1][2] + m[2][1]) / s,
                (m[2][0] - m[0][2]) / s,
            ]
        }
    } else {
        let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).max(0.0).sqrt() * 2.0;
        if s <= 1e-12 {
            [0.0, 0.0, 0.0, 1.0]
        } else {
            [
                (m[2][0] + m[0][2]) / s,
                (m[1][2] + m[2][1]) / s,
                0.25 * s,
                (m[0][1] - m[1][0]) / s,
            ]
        }
    };

    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len > 1e-12 {
        [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

/// Shortest-arc spherical linear interpolation between unit quaternions `[x, y, z, w]`.
fn quat_slerp(qa: [f32; 4], mut qb: [f32; 4], t: f32) -> [f32; 4] {
    let mut dot = qa[0] * qb[0] + qa[1] * qb[1] + qa[2] * qb[2] + qa[3] * qb[3];
    if dot < 0.0 {
        qb = [-qb[0], -qb[1], -qb[2], -qb[3]];
        dot = -dot;
    }

    let raw = if dot > 0.9995 {
        let inv_t = 1.0 - t;
        [
            qa[0] * inv_t + qb[0] * t,
            qa[1] * inv_t + qb[1] * t,
            qa[2] * inv_t + qb[2] * t,
            qa[3] * inv_t + qb[3] * t,
        ]
    } else {
        let theta = dot.clamp(-1.0, 1.0).acos();
        let sin_theta = theta.sin();
        let w_a = ((1.0 - t) * theta).sin() / sin_theta;
        let w_b = (t * theta).sin() / sin_theta;
        [
            qa[0] * w_a + qb[0] * w_b,
            qa[1] * w_a + qb[1] * w_b,
            qa[2] * w_a + qb[2] * w_b,
            qa[3] * w_a + qb[3] * w_b,
        ]
    };

    let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2] + raw[3] * raw[3]).sqrt();
    if len > 1e-12 {
        [raw[0] / len, raw[1] / len, raw[2] / len, raw[3] / len]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

/// Converts a unit quaternion `[x, y, z, w]` to a Direct3D row-major 3x3 rotation matrix.
fn quat_to_mat3(q: [f32; 4]) -> [[f32; 3]; 3] {
    let [x, y, z, w] = q;
    let xx = x * x;
    let yy = y * y;
    let zz = z * z;
    let xy = x * y;
    let xz = x * z;
    let yz = y * z;
    let wx = w * x;
    let wy = w * y;
    let wz = w * z;

    [
        [1.0 - 2.0 * (yy + zz), 2.0 * (xy + wz), 2.0 * (xz - wy)],
        [2.0 * (xy - wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz + wx)],
        [2.0 * (xz + wy), 2.0 * (yz - wx), 1.0 - 2.0 * (xx + yy)],
    ]
}

/// Interpolates two Direct3D row-major affine 4x4 matrices via TRS decomposition and
/// shortest-arc quaternion SLERP, falling back to `mat4_lerp` on degenerate/reflection inputs.
/// See docs/evidence/monster-model-scale-and-bone-interp-distortion.md.
pub fn mat4_interp_trs(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4], t: f32) -> [[f32; 4]; 4] {
    if !t.is_finite() {
        return mat4_lerp(a, b, t);
    }
    if t <= 1e-5 {
        return *a;
    }
    if t >= 1.0 - 1e-5 {
        return *b;
    }

    let is_valid_affine = |m: &[[f32; 4]; 4]| {
        m.iter().flatten().all(|v| v.is_finite())
            && m[0][3].abs() <= 1e-5
            && m[1][3].abs() <= 1e-5
            && m[2][3].abs() <= 1e-5
            && (m[3][3] - 1.0).abs() <= 1e-5
    };
    if !is_valid_affine(a) || !is_valid_affine(b) {
        return mat4_lerp(a, b, t);
    }

    let mut s_a = [0.0f32; 3];
    let mut s_b = [0.0f32; 3];
    let mut r_a = [[0.0f32; 3]; 3];
    let mut r_b = [[0.0f32; 3]; 3];

    for i in 0..3 {
        let la = (a[i][0] * a[i][0] + a[i][1] * a[i][1] + a[i][2] * a[i][2]).sqrt();
        let lb = (b[i][0] * b[i][0] + b[i][1] * b[i][1] + b[i][2] * b[i][2]).sqrt();
        if la <= 1e-6 || lb <= 1e-6 {
            return mat4_lerp(a, b, t);
        }
        s_a[i] = la;
        s_b[i] = lb;
        r_a[i] = [a[i][0] / la, a[i][1] / la, a[i][2] / la];
        r_b[i] = [b[i][0] / lb, b[i][1] / lb, b[i][2] / lb];
    }

    if mat3_det(&r_a) <= 1e-6 || mat3_det(&r_b) <= 1e-6 {
        return mat4_lerp(a, b, t);
    }

    let q_a = mat3_to_quat(&r_a);
    let q_b = mat3_to_quat(&r_b);
    let r_out = quat_to_mat3(quat_slerp(q_a, q_b, t));

    let inv_t = 1.0 - t;
    let mut out = [[0.0f32; 4]; 4];
    for i in 0..3 {
        let s = s_a[i] * inv_t + s_b[i] * t;
        out[i] = [r_out[i][0] * s, r_out[i][1] * s, r_out[i][2] * s, 0.0];
    }
    out[3] = [
        a[3][0] * inv_t + b[3][0] * t,
        a[3][1] * inv_t + b[3][1] * t,
        a[3][2] * inv_t + b[3][2] * t,
        1.0,
    ];
    out
}

/// Evaluated skeletal pose containing final bone skinning and socket matrices.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SkeletalPose {
    /// Palette of final bone transformation matrices for GPU vertex skinning:
    /// `M_final[i] = M_offset[i] * M_anim[i]`.
    pub bone_palette: Vec<[[f32; 4]; 4]>,
    /// Model-space matrices for each socket on the mesh:
    /// `M_socket[s] = M_local_socket[s] * unscaled(M_anim[parent_bone])`.
    pub socket_matrices: Vec<[[f32; 4]; 4]>,
}

impl SkeletalPose {
    /// Returns the model-space transformation matrix for a named socket (case-insensitive).
    pub fn find_socket_matrix(&self, mesh: &MeshFile, socket_name: &str) -> Option<[[f32; 4]; 4]> {
        let idx = mesh
            .sockets
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(socket_name))?;
        self.socket_matrices.get(idx).copied()
    }
}

/// Standalone 3D Model entity managing a Mesh, Material, and active Animation.
#[derive(Debug, Clone)]
pub struct Model3D {
    /// Mesh geometry (vertices, bones, sockets, triangles).
    pub mesh: Arc<MeshFile>,
    /// Material properties and texture stages.
    pub material: Option<Arc<MaterialFile>>,
    /// Resolved diffuse texture VFS path hash, if available.
    pub texture_hash: Option<u32>,
    /// Per-subset resolved diffuse texture VFS path hashes (indexed by material subset).
    pub subset_texture_hashes: Arc<[Option<u32>]>,
    /// Animation set file containing animation clips.
    pub anim_set: Option<Arc<AnimationSetFile>>,
    /// Currently playing animation clip name.
    pub active_clip: Option<String>,
    /// Elapsed playback time in milliseconds.
    pub elapsed_ms: f32,
    /// Playback speed percentage (default 100.0).
    pub speed_percent: f32,
    /// Whether the animation loops continuously.
    pub is_looping: bool,
    /// Whether non-looping playback has reached the end.
    pub is_finished: bool,
    /// Model-to-world transformation matrix.
    pub world_transform: [[f32; 4]; 4],
    /// Pre-bound bone map: maps `mesh.bones[i]` -> `clip.bone_names` index for O(1) pose evaluation.
    bone_map: Vec<Option<usize>>,
}

#[derive(Clone, Copy, Debug)]
enum BoneAnimState {
    Unvisited,
    Visiting,
    /// `Some(model-space animated matrix)`, or `None` when the whole parent chain is unmapped.
    Resolved(Option<[[f32; 4]; 4]>),
}

/// Reusable scratch buffer for [`Model3D::evaluate_pose_into`] bone hierarchy traversal.
#[derive(Default, Debug)]
pub struct PoseEvalScratch {
    states: Vec<BoneAnimState>,
}

/// Shared empty slice for `subset_texture_hashes` to avoid per-call `ArcInner` heap allocations.
pub(crate) fn empty_subset_texture_hashes() -> Arc<[Option<u32>]> {
    static EMPTY: OnceLock<Arc<[Option<u32>]>> = OnceLock::new();
    Arc::clone(EMPTY.get_or_init(|| Arc::from([])))
}

impl Model3D {
    /// Creates a new `Model3D` from a mesh, material, and optional animation set.
    pub fn new(
        mesh: Arc<MeshFile>,
        material: Option<Arc<MaterialFile>>,
        anim_set: Option<Arc<AnimationSetFile>>,
    ) -> Self {
        let bone_count = mesh.bones.len();
        Self {
            mesh,
            material,
            texture_hash: None,
            subset_texture_hashes: empty_subset_texture_hashes(),
            anim_set,
            active_clip: None,
            elapsed_ms: 0.0,
            speed_percent: 100.0,
            is_looping: true,
            is_finished: false,
            world_transform: MAT4_IDENTITY,
            bone_map: vec![None; bone_count],
        }
    }

    /// Sets the resolved diffuse texture VFS path hash on this model.
    pub fn with_texture_hash(mut self, hash: Option<u32>) -> Self {
        self.texture_hash = hash;
        self
    }

    /// Sets per-subset resolved diffuse texture VFS path hashes on this model.
    #[must_use]
    pub fn with_subset_texture_hashes(mut self, hashes: impl Into<Arc<[Option<u32>]>>) -> Self {
        self.subset_texture_hashes = hashes.into();
        self
    }

    /// Sets the active animation clip by name and precomputes bone mapping in O(B).
    pub fn set_clip(&mut self, clip_name: &str) -> bool {
        self.active_clip = Some(clip_name.to_string());
        self.elapsed_ms = 0.0;
        self.is_finished = false;
        self.rebind_bone_map();
        self.active_clip.is_some()
    }

    /// Sets whether the active clip loops, clearing `is_finished` when re-enabling looping.
    pub fn set_looping(&mut self, looping: bool) {
        self.is_looping = looping;
        if looping {
            self.is_finished = false;
        }
    }

    /// Snaps a one-shot clip directly to its final frame and marks playback finished (`Corpse`).
    pub fn snap_to_end(&mut self) {
        self.is_looping = false;
        if let Some(total_dur) = self.get_active_clip().map(|c| c.total_duration_ms()) {
            if total_dur.is_finite() && total_dur > 0.0 {
                self.elapsed_ms = total_dur;
            }
        }
        self.is_finished = true;
    }

    /// Rebinds the bone mapping between `self.mesh` and the currently active animation clip.
    pub fn rebind_bone_map(&mut self) {
        let bone_count = self.mesh.bones.len();
        let clip = match self.get_active_clip() {
            Some(c) => c,
            None => {
                self.bone_map.clear();
                self.bone_map.resize(bone_count, None);
                return;
            }
        };

        let new_map = if let Some(skel) = clip.as_skeletal() {
            self.mesh
                .bones
                .iter()
                .map(|bone| skel.find_bone_index(&bone.name))
                .collect()
        } else {
            vec![None; bone_count]
        };

        self.bone_map = new_map;
    }

    /// Retrieves a reference to the active `AnimationClip`.
    pub fn get_active_clip(&self) -> Option<&AnimationClip> {
        let anim_set = self.anim_set.as_ref()?;
        let clip_name = self.active_clip.as_ref()?;
        anim_set.find_clip(clip_name)
    }

    /// Advances animation playback time by `dt_ms` milliseconds.
    pub fn update(&mut self, dt_ms: f32) {
        if self.is_finished {
            return;
        }

        let clip = match self.get_active_clip() {
            Some(c) => c,
            None => return,
        };

        let total_dur = clip.total_duration_ms();
        if total_dur <= 0.0 {
            return;
        }

        let effective_speed = (self.speed_percent / 100.0).max(0.01);
        self.elapsed_ms += dt_ms * effective_speed;

        if self.elapsed_ms >= total_dur {
            if self.is_looping {
                self.elapsed_ms %= total_dur;
            } else {
                self.elapsed_ms = total_dur;
                self.is_finished = true;
            }
        }
    }

    /// Evaluates the current skeletal skinning pose and socket matrices.
    pub fn evaluate_pose(&self) -> SkeletalPose {
        let mut scratch = PoseEvalScratch::default();
        let mut out = SkeletalPose::default();
        self.evaluate_current_pose_into(&mut scratch, &mut out);
        out
    }

    pub(crate) fn evaluate_current_pose_into(
        &self,
        scratch: &mut PoseEvalScratch,
        out: &mut SkeletalPose,
    ) {
        match self.get_active_clip() {
            Some(clip) => {
                self.evaluate_pose_inner(clip, self.elapsed_ms, self.is_looping, true, scratch, out)
            }
            None => self.default_bind_pose_into(out),
        }
    }

    /// Evaluates a skeletal animation clip into `out` while reusing `scratch` and `out` buffers.
    pub fn evaluate_pose_into(
        &self,
        anim: &AnimationClip,
        time_ms: f32,
        looping: bool,
        scratch: &mut PoseEvalScratch,
        out: &mut SkeletalPose,
    ) {
        // Reuse pre-bound O(1) bone_map only when `anim` is the exact active clip; fall back otherwise.
        let use_bone_map = self
            .get_active_clip()
            .is_some_and(|c| std::ptr::eq(c, anim));
        self.evaluate_pose_inner(anim, time_ms, looping, use_bone_map, scratch, out);
    }

    fn evaluate_pose_inner(
        &self,
        anim: &AnimationClip,
        time_ms: f32,
        looping: bool,
        use_bone_map: bool,
        scratch: &mut PoseEvalScratch,
        out: &mut SkeletalPose,
    ) {
        let skel = match anim.as_skeletal() {
            Some(s) if s.num_frames > 0 && s.frame_interval > 0.0 => s,
            _ => {
                self.default_bind_pose_into(out);
                return;
            }
        };

        let bone_count = self.mesh.bones.len();
        let frames = skel.num_frames as f32;
        let interval = skel.frame_interval;
        let total_dur = frames * interval;

        let curr_time = if looping && total_dur > 0.0 {
            time_ms % total_dur
        } else {
            time_ms.min(total_dur)
        };

        let frame_f = (curr_time / interval).max(0.0);
        let frame_a = (frame_f.floor() as usize).min(skel.num_frames as usize - 1);
        let frame_b = if looping {
            (frame_a + 1) % (skel.num_frames as usize)
        } else {
            (frame_a + 1).min(skel.num_frames as usize - 1)
        };
        let t = frame_f.fract();

        // 1. Resolve model-space animated matrices for all bones (including unmapped children).
        // See docs/evidence/role-select-wire-and-3d-preview.md
        fn resolve_bone(
            model: &Model3D,
            skel: &SkeletalTrack,
            use_bone_map: bool,
            frame: (usize, usize, f32),
            states: &mut [BoneAnimState],
            i: usize,
        ) -> Option<[[f32; 4]; 4]> {
            match states[i] {
                BoneAnimState::Resolved(res) => return res,
                BoneAnimState::Visiting => return None,
                BoneAnimState::Unvisited => {}
            }
            states[i] = BoneAnimState::Visiting;

            let bone = &model.mesh.bones[i];
            let track_idx = if use_bone_map {
                model.bone_map.get(i).copied().flatten()
            } else {
                skel.find_bone_index(&bone.name)
            };
            let result = if let Some(track_idx) = track_idx {
                let (frame_a, frame_b, t) = frame;
                let m_a = skel
                    .get_bone_matrix(track_idx, frame_a)
                    .unwrap_or(bone.local_bind_matrix);
                let m_b = skel
                    .get_bone_matrix(track_idx, frame_b)
                    .unwrap_or(bone.local_bind_matrix);
                Some(mat4_interp_trs(&m_a, &m_b, t))
            } else if let Some(parent_idx) = bone.parent_index {
                if parent_idx < model.mesh.bones.len() {
                    resolve_bone(model, skel, use_bone_map, frame, states, parent_idx)
                        .map(|parent_anim_m| mat4_mul(&bone.local_bind_matrix, &parent_anim_m))
                } else {
                    None
                }
            } else {
                None
            };

            states[i] = BoneAnimState::Resolved(result);
            result
        }

        scratch.states.clear();
        scratch.states.resize(bone_count, BoneAnimState::Unvisited);
        let frame = (frame_a, frame_b, t);
        for i in 0..bone_count {
            resolve_bone(self, skel, use_bone_map, frame, &mut scratch.states, i);
        }

        let resolved_anim = |idx: usize| -> Option<[[f32; 4]; 4]> {
            match scratch.states.get(idx).copied() {
                Some(BoneAnimState::Resolved(m)) => m,
                _ => None,
            }
        };

        // 2. Evaluate final skinning bone matrices
        out.bone_palette.clear();
        out.bone_palette.reserve(bone_count);
        for (i, bone) in self.mesh.bones.iter().enumerate() {
            // M_final = M_offset * M_anim
            let final_m = match resolved_anim(i) {
                Some(anim_m) => mat4_mul(&bone.offset_matrix, &anim_m),
                None => MAT4_IDENTITY,
            };
            out.bone_palette.push(final_m);
        }

        // 3. Evaluate socket model-space matrices
        out.socket_matrices.clear();
        out.socket_matrices.reserve(self.mesh.sockets.len());
        for socket in &self.mesh.sockets {
            let parent_anim_m = socket
                .parent_bone_index
                .and_then(resolved_anim)
                .unwrap_or(MAT4_IDENTITY);

            // Legacy divides out the parent's row lengths (represent3.dll 0x1001ce94..0x1001cfc7); row 3 untouched.
            let mut parent_unscaled = parent_anim_m;
            for row in parent_unscaled.iter_mut().take(3) {
                let len = (row[0] * row[0] + row[1] * row[1] + row[2] * row[2]).sqrt();
                if len > 1e-6 {
                    row[0] /= len;
                    row[1] /= len;
                    row[2] /= len;
                }
            }
            out.socket_matrices
                .push(mat4_mul(&socket.local_matrix, &parent_unscaled));
        }
    }

    /// Evaluates interpolated vertex positions if the active clip is a Vertex Morph animation.
    pub fn evaluate_morph_positions(&self) -> Option<Vec<[f32; 3]>> {
        self.evaluate_morph_with(|_, pos| pos)
    }

    /// Evaluates `(mesh_vertex_index, position)` overrides for an active Vertex Morph clip.
    pub fn evaluate_morph_overrides(&self) -> Option<Vec<(u32, [f32; 3])>> {
        self.evaluate_morph_with(|mesh_vert_idx, pos| (mesh_vert_idx, pos))
    }

    fn evaluate_morph_with<T>(&self, mut map: impl FnMut(u32, [f32; 3]) -> T) -> Option<Vec<T>> {
        let clip = self.get_active_clip()?;
        let morph = clip.as_morph()?;

        if morph.num_frames == 0 || morph.frame_interval <= 0.0 {
            return None;
        }

        let frames = morph.num_frames as f32;
        let total_dur = frames * morph.frame_interval;
        let curr_time = if self.is_looping && total_dur > 0.0 {
            self.elapsed_ms % total_dur
        } else {
            self.elapsed_ms.min(total_dur)
        };

        let frame_f = (curr_time / morph.frame_interval).max(0.0);
        let frame_a = (frame_f.floor() as usize).min(morph.num_frames as usize - 1);
        let frame_b = if self.is_looping {
            (frame_a + 1) % (morph.num_frames as usize)
        } else {
            (frame_a + 1).min(morph.num_frames as usize - 1)
        };
        let t = frame_f.fract();
        let inv_t = 1.0 - t;

        let vert_count = morph.vertex_indices.len();
        let mut out = Vec::with_capacity(vert_count);

        for (v_idx, &mesh_vert_idx) in morph.vertex_indices.iter().enumerate() {
            let p_a = morph.get_vertex_position(v_idx, frame_a)?;
            let p_b = morph.get_vertex_position(v_idx, frame_b)?;
            let x = p_a[0] * inv_t + p_b[0] * t;
            let y = p_a[1] * inv_t + p_b[1] * t;
            let z = p_a[2] * inv_t + p_b[2] * t;
            out.push(map(mesh_vert_idx, [x, y, z]));
        }

        Some(out)
    }

    /// Computes the default un-animated bind pose into `out` while reusing its buffers.
    pub fn default_bind_pose_into(&self, out: &mut SkeletalPose) {
        out.bone_palette.clear();
        out.bone_palette
            .resize(self.mesh.bones.len(), MAT4_IDENTITY);
        out.socket_matrices.clear();
        out.socket_matrices.reserve(self.mesh.sockets.len());
        out.socket_matrices
            .extend(self.mesh.sockets.iter().map(|s| s.local_matrix));
    }

    /// Computes the default un-animated bind pose.
    pub fn default_bind_pose(&self) -> SkeletalPose {
        let mut out = SkeletalPose::default();
        self.default_bind_pose_into(&mut out);
        out
    }

    /// Computes the world-space transformation matrix for a named socket from a pre-evaluated pose.
    pub fn socket_world_matrix_from_pose(
        &self,
        pose: &SkeletalPose,
        socket_name: &str,
    ) -> Option<[[f32; 4]; 4]> {
        let local_socket = pose.find_socket_matrix(&self.mesh, socket_name)?;
        Some(mat4_mul(&local_socket, &self.world_transform))
    }

    /// Computes the world-space transformation matrix for a named socket on this model.
    pub fn get_socket_world_matrix(&self, socket_name: &str) -> Option<[[f32; 4]; 4]> {
        let pose = self.evaluate_pose();
        self.socket_world_matrix_from_pose(&pose, socket_name)
    }
}

/// Socket attachment linking a child model to a named socket on a parent model.
#[derive(Debug, Clone)]
pub struct SocketAttachment {
    /// Socket name on parent model (e.g. `"S_HR"`, `"s_hand_r"`).
    pub socket_name: String,
    /// Attached child 3D model.
    pub child_model: Model3D,
    /// Additional local transformation offset matrix.
    pub local_transform: [[f32; 4]; 4],
}

impl SocketAttachment {
    /// Creates a new socket attachment.
    pub fn new(socket_name: impl Into<String>, child_model: Model3D) -> Self {
        Self {
            socket_name: socket_name.into(),
            child_model,
            local_transform: MAT4_IDENTITY,
        }
    }

    /// Updates child world transformation given parent's socket world matrix.
    ///
    /// `M_child_world = M_child_local * M_socket_parent_world`.
    pub fn update_world_transform(&mut self, parent_socket_world: &[[f32; 4]; 4]) {
        self.child_model.world_transform = mat4_mul(&self.local_transform, parent_socket_world);
    }
}

/// Fully assembled Paperdoll player character model.
///
/// Coordinates synchronous playback across Head, Body, and Leg parts,
/// and attaches Left/Right weapons and Mount via sockets.
#[derive(Debug, Clone, Default)]
pub struct PaperdollCharacter {
    /// Head part model.
    pub head: Option<Model3D>,
    /// Body armor model (holds hand weapon sockets `S_HL` and `S_HR`).
    pub body: Option<Model3D>,
    /// Leg armor model.
    pub leg: Option<Model3D>,
    /// Mount / horse model.
    pub mount: Option<Model3D>,
    /// Left hand weapon model.
    pub left_weapon: Option<Model3D>,
    /// Right hand weapon model.
    pub right_weapon: Option<Model3D>,
    /// Root character-to-world transformation matrix.
    pub world_transform: [[f32; 4]; 4],
    /// Synchronized animation playback elapsed time in milliseconds.
    pub elapsed_ms: f32,
    /// Playback speed percentage.
    pub speed_percent: f32,
    /// Looping playback flag.
    pub is_looping: bool,
}

impl PaperdollCharacter {
    /// Creates a new empty Paperdoll character with default settings.
    pub fn new() -> Self {
        Self {
            head: None,
            body: None,
            leg: None,
            mount: None,
            left_weapon: None,
            right_weapon: None,
            world_transform: MAT4_IDENTITY,
            elapsed_ms: 0.0,
            speed_percent: 100.0,
            is_looping: true,
        }
    }

    /// Sets the character root world transformation matrix.
    pub fn set_world_transform(&mut self, transform: [[f32; 4]; 4]) {
        self.world_transform = transform;
    }

    /// Sets the animation clip across all character parts (Head, Body, Leg).
    pub fn set_clip(&mut self, clip_name: &str) {
        if let Some(h) = &mut self.head {
            h.set_clip(clip_name);
        }
        if let Some(b) = &mut self.body {
            b.set_clip(clip_name);
        }
        if let Some(l) = &mut self.leg {
            l.set_clip(clip_name);
        }
        self.elapsed_ms = 0.0;
    }

    /// Returns the duration in milliseconds of the current skeletal animation clip, if available.
    pub fn current_clip_duration_ms(&self) -> Option<f32> {
        self.body
            .as_ref()
            .and_then(|b| b.get_active_clip())
            .map(|c| c.total_duration_ms())
    }

    /// Sets looping playback across the paperdoll and its active parts (`head`, `body`, `leg`, `mount`).
    pub fn set_looping(&mut self, looping: bool) {
        self.is_looping = looping;
        for part in [
            &mut self.head,
            &mut self.body,
            &mut self.leg,
            &mut self.mount,
        ]
        .into_iter()
        .flatten()
        {
            part.set_looping(looping);
        }
    }

    /// Snaps the paperdoll and its active parts to the final frame (`Corpse`).
    pub fn snap_to_end(&mut self) {
        self.is_looping = false;
        if let Some(total_dur) = self.current_clip_duration_ms() {
            if total_dur.is_finite() && total_dur > 0.0 {
                self.elapsed_ms = total_dur;
            }
        }
        for part in [
            &mut self.head,
            &mut self.body,
            &mut self.leg,
            &mut self.mount,
        ]
        .into_iter()
        .flatten()
        {
            part.snap_to_end();
        }
    }

    /// Advances animation playback time across all parts without evaluating skeletal poses.
    pub fn advance_time(&mut self, dt_ms: f32) {
        let effective_speed = (self.speed_percent / 100.0).max(0.01);
        self.elapsed_ms += dt_ms * effective_speed;
        if !self.is_looping {
            if let Some(total_dur) = self.current_clip_duration_ms() {
                if total_dur.is_finite() && total_dur > 0.0 && self.elapsed_ms >= total_dur {
                    self.elapsed_ms = total_dur;
                }
            }
        }

        if let Some(m) = &mut self.mount {
            m.speed_percent = self.speed_percent;
            m.set_looping(self.is_looping);
            m.world_transform = self.world_transform;
            m.update(dt_ms);
        }

        for part in [&mut self.head, &mut self.body, &mut self.leg]
            .into_iter()
            .flatten()
        {
            part.elapsed_ms = self.elapsed_ms;
            part.speed_percent = self.speed_percent;
            part.set_looping(self.is_looping);
            part.update(0.0); // sync state without double-advancing elapsed_ms
        }
    }

    /// Advances animation playback time and synchronizes all part transforms and sockets.
    pub fn update(&mut self, dt_ms: f32) {
        self.advance_time(dt_ms);

        // 1. If mounted, evaluate mount pose at most once to compute rider anchor matrix
        let rider_world = if let Some(m) = &self.mount {
            if m.mesh.sockets.is_empty() {
                self.world_transform
            } else {
                let mount_pose = m.evaluate_pose();
                m.socket_world_matrix_from_pose(&mount_pose, "s_rider")
                    .or_else(|| m.socket_world_matrix_from_pose(&mount_pose, "Bone01"))
                    .unwrap_or(self.world_transform)
            }
        } else {
            self.world_transform
        };

        // 2. Apply rider_world to Head, Body, Leg
        for part in [&mut self.head, &mut self.body, &mut self.leg]
            .into_iter()
            .flatten()
        {
            part.world_transform = rider_world;
        }

        // 3. Update weapons attached to Body sockets from a single body pose evaluation
        if let Some(b) = &self.body {
            if self.right_weapon.is_some() || self.left_weapon.is_some() {
                let body_pose = (!b.mesh.sockets.is_empty()).then(|| b.evaluate_pose());
                if let Some(rw) = &mut self.right_weapon {
                    let socket_m = body_pose
                        .as_ref()
                        .and_then(|pose| {
                            b.socket_world_matrix_from_pose(pose, "S_HR")
                                .or_else(|| b.socket_world_matrix_from_pose(pose, "s_hand_r"))
                        })
                        .unwrap_or(rider_world);
                    rw.world_transform = socket_m;
                }

                if let Some(lw) = &mut self.left_weapon {
                    let socket_m = body_pose
                        .as_ref()
                        .and_then(|pose| {
                            b.socket_world_matrix_from_pose(pose, "S_HL")
                                .or_else(|| b.socket_world_matrix_from_pose(pose, "s_hand_l"))
                        })
                        .unwrap_or(rider_world);
                    lw.world_transform = socket_m;
                }
            }
        }
    }

    /// Returns references to all active 3D models in render order (Mount -> Leg -> Body -> Head -> Weapons).
    pub fn get_render_models(&self) -> Vec<&Model3D> {
        let mut models = Vec::with_capacity(6);
        if let Some(m) = &self.mount {
            models.push(m);
        }
        if let Some(l) = &self.leg {
            models.push(l);
        }
        if let Some(b) = &self.body {
            models.push(b);
        }
        if let Some(h) = &self.head {
            models.push(h);
        }
        if let Some(lw) = &self.left_weapon {
            models.push(lw);
        }
        if let Some(rw) = &self.right_weapon {
            models.push(rw);
        }
        models
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::{AnimationTrackData, SkeletalTrack};
    use crate::mesh::{BoneKind, MeshBone, MeshId, MeshSubset, MeshVertex};

    #[test]
    fn pose_eval_scratch_reuses_states_buffer_without_reallocation() {
        let bones: Vec<MeshBone> = (0..4usize)
            .map(|i| MeshBone {
                name: format!("Bone_{i}"),
                parent_name: if i > 0 {
                    format!("Bone_{}", i - 1)
                } else {
                    String::new()
                },
                parent_index: i.checked_sub(1),
                kind: BoneKind::Standard,
                local_bind_matrix: MAT4_IDENTITY,
                offset_matrix: MAT4_IDENTITY,
            })
            .collect();
        let mesh = Arc::new(MeshFile {
            id: MeshId::next(),
            vertices: vec![MeshVertex::default()],
            indices: vec![0, 0, 0],
            subsets: vec![MeshSubset {
                index_start: 0,
                index_count: 3,
                material_id: 0,
            }],
            bones,
            sockets: Vec::new(),
            max_blend_weights_per_vertex: 1,
        });
        let clip = AnimationClip {
            name: "stand".to_string(),
            anim_type: 10,
            track: AnimationTrackData::Skeletal(SkeletalTrack {
                bone_names: vec!["Bone_0".to_string()],
                num_frames: 2,
                frame_interval: 100.0,
                matrices: vec![MAT4_IDENTITY, MAT4_IDENTITY],
            }),
        };
        let anim_set = Arc::new(AnimationSetFile {
            mask: 0,
            clips: vec![clip.clone()],
        });
        let mut model = Model3D::new(mesh, None, Some(anim_set));
        assert!(model.set_clip("stand"));

        let mut scratch = PoseEvalScratch::default();
        let mut out = SkeletalPose::default();
        model.evaluate_pose_into(&clip, 0.0, true, &mut scratch, &mut out);
        let states_cap = scratch.states.capacity();
        let states_ptr = scratch.states.as_ptr();
        assert!(states_cap >= 4);

        model.evaluate_pose_into(&clip, 50.0, true, &mut scratch, &mut out);
        assert_eq!(scratch.states.capacity(), states_cap);
        assert_eq!(scratch.states.as_ptr(), states_ptr);
    }

    fn make_rot_x(deg: f32) -> [[f32; 4]; 4] {
        let (s, c) = deg.to_radians().sin_cos();
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, c, s, 0.0],
            [0.0, -s, c, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

    fn make_rot_y(deg: f32) -> [[f32; 4]; 4] {
        let (s, c) = deg.to_radians().sin_cos();
        [
            [c, 0.0, -s, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [s, 0.0, c, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

    fn make_rot_z(deg: f32) -> [[f32; 4]; 4] {
        let (s, c) = deg.to_radians().sin_cos();
        [
            [c, s, 0.0, 0.0],
            [-s, c, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

    fn row_len(row: [f32; 4]) -> f32 {
        (row[0] * row[0] + row[1] * row[1] + row[2] * row[2]).sqrt()
    }

    fn row_dot(a: [f32; 4], b: [f32; 4]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    #[test]
    fn mat4_interp_trs_preserves_orthogonality_and_length_at_90_and_150_deg() {
        let id = MAT4_IDENTITY;
        type RotationCase = (&'static str, fn(f32) -> [[f32; 4]; 4], f32);
        let cases: &[RotationCase] = &[
            ("z", make_rot_z, 90.0),
            ("z", make_rot_z, 150.0),
            ("x", make_rot_x, 150.0),
            ("y", make_rot_y, 150.0),
        ];
        for &(axis, make_rot, deg) in cases {
            let target = make_rot(deg);
            let mid = mat4_interp_trs(&id, &target, 0.5);

            for (i, row) in mid.iter().take(3).enumerate() {
                let len = row_len(*row);
                assert!(
                    (len - 1.0).abs() < 1e-4,
                    "axis={axis} deg={deg} row {i} length {len} != 1.0"
                );
            }
            for (i, j) in [(0, 1), (0, 2), (1, 2)] {
                let dot = row_dot(mid[i], mid[j]);
                assert!(
                    dot.abs() < 1e-4,
                    "axis={axis} deg={deg} dot({i}, {j}) = {dot} != 0.0"
                );
            }

            let expected = make_rot(deg * 0.5);
            for r in 0..4 {
                for c in 0..4 {
                    assert!(
                        (mid[r][c] - expected[r][c]).abs() < 1e-4,
                        "axis={axis} deg={deg} mid[{r}][{c}] = {}, expected {}",
                        mid[r][c],
                        expected[r][c]
                    );
                }
            }
        }
    }

    #[test]
    fn mat4_interp_trs_takes_shortest_arc_across_antipodal_quaternions() {
        let a = make_rot_z(-170.0);
        let b = make_rot_z(170.0);
        let mid = mat4_interp_trs(&a, &b, 0.5);

        // Shortest 20-degree arc passes through 180 deg, not 0 deg.
        let expected = make_rot_z(180.0);
        for r in 0..4 {
            for c in 0..4 {
                assert!(
                    (mid[r][c] - expected[r][c]).abs() < 1e-4,
                    "mid[{r}][{c}] = {}, expected {}",
                    mid[r][c],
                    expected[r][c]
                );
            }
        }

        // Crossing tr = 0 (-110 deg -> -130 deg) produces negative quaternion dot; must flip qb.
        let neg_a = make_rot_z(-110.0);
        let neg_b = make_rot_z(-130.0);
        let neg_mid = mat4_interp_trs(&neg_a, &neg_b, 0.5);
        let neg_expected = make_rot_z(-120.0);
        for r in 0..4 {
            for c in 0..4 {
                assert!(
                    (neg_mid[r][c] - neg_expected[r][c]).abs() < 1e-4,
                    "neg_mid[{r}][{c}] = {}, expected {}",
                    neg_mid[r][c],
                    neg_expected[r][c]
                );
            }
        }
    }

    #[test]
    fn mat4_interp_trs_interpolates_scale_and_translation_cleanly() {
        let a = MAT4_IDENTITY;
        let rot90 = make_rot_z(90.0);
        let mut b = [[0.0f32; 4]; 4];
        for i in 0..3 {
            b[i] = [rot90[i][0] * 2.0, rot90[i][1] * 2.0, rot90[i][2] * 2.0, 0.0];
        }
        b[3] = [10.0, 20.0, 30.0, 1.0];

        let mid = mat4_interp_trs(&a, &b, 0.5);
        let rot45 = make_rot_z(45.0);

        for i in 0..3 {
            let len = row_len(mid[i]);
            assert!((len - 1.5).abs() < 1e-4, "row {i} scale {len} != 1.5");
            for c in 0..3 {
                let expected = rot45[i][c] * 1.5;
                assert!(
                    (mid[i][c] - expected).abs() < 1e-4,
                    "mid[{i}][{c}] = {}, expected {expected}",
                    mid[i][c]
                );
            }
            assert_eq!(mid[i][3], 0.0);
        }

        let expected_t = [5.0, 10.0, 15.0, 1.0];
        for c in 0..4 {
            assert!(
                (mid[3][c] - expected_t[c]).abs() < 1e-4,
                "mid[3][{c}] = {}, expected {}",
                mid[3][c],
                expected_t[c]
            );
        }
    }

    #[test]
    fn mat4_interp_trs_falls_back_cleanly_on_degenerate_or_reflection_matrix() {
        let id = MAT4_IDENTITY;

        // Zero-scale matrix.
        let mut zero_scale = MAT4_IDENTITY;
        zero_scale[0][0] = 0.0;
        let res_zero = mat4_interp_trs(&zero_scale, &id, 0.5);
        assert!(res_zero.iter().flatten().all(|v| v.is_finite()));
        assert_eq!(res_zero, mat4_lerp(&zero_scale, &id, 0.5));

        // Reflection matrix (det = -1).
        let mut reflection = MAT4_IDENTITY;
        reflection[0][0] = -1.0;
        let res_refl = mat4_interp_trs(&reflection, &id, 0.5);
        assert!(res_refl.iter().flatten().all(|v| v.is_finite()));
        assert_eq!(res_refl, mat4_lerp(&reflection, &id, 0.5));

        // Non-affine column 3.
        let mut non_affine = MAT4_IDENTITY;
        non_affine[0][3] = 1.0;
        let res_non_affine = mat4_interp_trs(&non_affine, &id, 0.5);
        assert!(res_non_affine.iter().flatten().all(|v| v.is_finite()));
        assert_eq!(res_non_affine, mat4_lerp(&non_affine, &id, 0.5));

        // Fast-path endpoints.
        assert_eq!(mat4_interp_trs(&reflection, &id, 0.0), reflection);
        assert_eq!(mat4_interp_trs(&reflection, &id, 1.0), id);
    }
}

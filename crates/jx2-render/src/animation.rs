//! 3D Animation set parser (`.ani`) for Kingsoft models in `jx2-render`.
//!
//! Re-engineered from `represent3.dll` (`VA 0x100106f0`).
//! File signature: `"MINA"` (`0x414e494d` / `'ANIM'`).

use crate::error::RenderError;

/// Magic number identifying Kingsoft 3D Animation files (`"MINA"` in LE).
pub const ANI_MAGIC: u32 = 0x414e494d;

/// Minimum header size in bytes (magic, mask, num_anims).
pub const MIN_ANI_HEADER_SIZE: usize = 12;

/// End-of-file sentinel marker (`0xFFFFFFFF`).
pub const ANI_EOF_SENTINEL: u32 = 0xffff_ffff;

/// Animation track data for a skeletal hierarchy (anim_type = 10).
#[derive(Debug, Clone, PartialEq)]
pub struct SkeletalTrack {
    /// Bone identifier names in order of skeletal index.
    pub bone_names: Vec<String>,
    /// Total number of animation frames.
    pub num_frames: u32,
    /// Time duration per frame in milliseconds (e.g. 160.0ms or 111.1ms).
    pub frame_interval: f32,
    /// 4x4 transformation matrices for each bone and frame.
    ///
    /// Stored sequentially per bone:
    /// `index = bone_idx * num_frames + frame_idx`.
    pub matrices: Vec<[[f32; 4]; 4]>,
}

impl SkeletalTrack {
    /// Returns the 4x4 transformation matrix for a specific bone and frame.
    pub fn get_bone_matrix(&self, bone_idx: usize, frame_idx: usize) -> Option<[[f32; 4]; 4]> {
        if bone_idx >= self.bone_names.len() || frame_idx >= self.num_frames as usize {
            return None;
        }
        let index = bone_idx * (self.num_frames as usize) + frame_idx;
        self.matrices.get(index).copied()
    }

    /// Finds the index of a bone by its name.
    pub fn find_bone_index(&self, bone_name: &str) -> Option<usize> {
        self.bone_names.iter().position(|name| name == bone_name)
    }

    /// Total duration of the animation clip in milliseconds.
    #[inline]
    pub fn total_duration_ms(&self) -> f32 {
        self.num_frames as f32 * self.frame_interval
    }
}

/// Animation track data for vertex morphing (anim_type = 1 or 2).
#[derive(Debug, Clone, PartialEq)]
pub struct VertexMorphTrack {
    /// Mesh vertex indices affected by morph animation.
    pub vertex_indices: Vec<u32>,
    /// Total number of animation frames.
    pub num_frames: u32,
    /// Time duration per frame in milliseconds.
    pub frame_interval: f32,
    /// Displaced vertex coordinates per vertex per frame `[f32; 3]`.
    ///
    /// Indexed by `vertex_idx * num_frames + frame_idx`.
    pub positions: Vec<[f32; 3]>,
}

impl VertexMorphTrack {
    /// Returns the position of an animated vertex for a specific frame.
    pub fn get_vertex_position(&self, vertex_idx: usize, frame_idx: usize) -> Option<[f32; 3]> {
        if vertex_idx >= self.vertex_indices.len() || frame_idx >= self.num_frames as usize {
            return None;
        }
        let index = vertex_idx * (self.num_frames as usize) + frame_idx;
        self.positions.get(index).copied()
    }

    /// Total duration of the morph clip in milliseconds.
    #[inline]
    pub fn total_duration_ms(&self) -> f32 {
        self.num_frames as f32 * self.frame_interval
    }
}

/// Auxiliary motion or event track data (anim_type = 100).
#[derive(Debug, Clone, PartialEq)]
pub struct AuxiliaryTrack {
    /// Primary count parameter.
    pub count1: u32,
    /// Secondary count parameter.
    pub count2: u32,
    /// Raw payload bytes of auxiliary keyframes.
    pub raw_payload: Vec<u8>,
}

/// Dynamic payload variant for an animation clip track.
#[derive(Debug, Clone, PartialEq)]
pub enum AnimationTrackData {
    /// Skeletal bone animation track.
    Skeletal(SkeletalTrack),
    /// Per-vertex morph keyframe track.
    VertexMorph(VertexMorphTrack),
    /// Auxiliary or root motion track.
    Auxiliary(AuxiliaryTrack),
    /// Unsupported or custom animation track.
    Unknown {
        /// Native Kingsoft animation type code.
        anim_type: u32,
        /// Raw unparsed payload bytes.
        raw_data: Vec<u8>,
    },
}

/// Single named animation clip inside an `.ani` file.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimationClip {
    /// Clip identifier name (decoded from GBK, e.g. `"站立01"`, `"攻击00"`, `"空手普通站立"`).
    pub name: String,
    /// Kingsoft animation type identifier (10 = Skeletal, 1/2 = Morph, 100 = Aux).
    pub anim_type: u32,
    /// Track animation data payload.
    pub track: AnimationTrackData,
}

impl AnimationClip {
    /// Returns `true` if this clip contains skeletal bone animation.
    #[inline]
    pub fn is_skeletal(&self) -> bool {
        matches!(self.track, AnimationTrackData::Skeletal(_))
    }

    /// Returns `true` if this clip contains vertex morphing animation.
    #[inline]
    pub fn is_morph(&self) -> bool {
        matches!(self.track, AnimationTrackData::VertexMorph(_))
    }

    /// Returns the skeletal track data if this clip is skeletal.
    pub fn as_skeletal(&self) -> Option<&SkeletalTrack> {
        match &self.track {
            AnimationTrackData::Skeletal(s) => Some(s),
            _ => None,
        }
    }

    /// Returns the morph track data if this clip is vertex morph.
    pub fn as_morph(&self) -> Option<&VertexMorphTrack> {
        match &self.track {
            AnimationTrackData::VertexMorph(m) => Some(m),
            _ => None,
        }
    }

    /// Total duration of the animation clip in milliseconds.
    pub fn total_duration_ms(&self) -> f32 {
        match &self.track {
            AnimationTrackData::Skeletal(s) => s.total_duration_ms(),
            AnimationTrackData::VertexMorph(m) => m.total_duration_ms(),
            _ => 0.0,
        }
    }
}

/// Fully parsed `.ani` animation set containing multiple clips.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimationSetFile {
    /// Mask or version word from header.
    pub mask: u32,
    /// Ordered list of animation clips in this set.
    pub clips: Vec<AnimationClip>,
}

impl AnimationSetFile {
    /// Parses an `.ani` animation set file from raw bytes.
    pub fn parse(bytes: &[u8]) -> Result<Self, RenderError> {
        if bytes.len() < MIN_ANI_HEADER_SIZE {
            return Err(RenderError::InvalidAniHeader(format!(
                "File too small: {} bytes (minimum {})",
                bytes.len(),
                MIN_ANI_HEADER_SIZE
            )));
        }

        let magic = u32::from_le_bytes(
            bytes[0..4]
                .try_into()
                .map_err(|_| RenderError::InvalidAniHeader("Failed to read magic".into()))?,
        );

        if magic != ANI_MAGIC {
            return Err(RenderError::InvalidAniHeader(format!(
                "Magic mismatch: expected 0x{:08x} ('ANIM'), found 0x{:08x}",
                ANI_MAGIC, magic
            )));
        }

        let mask = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        let num_anims = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;

        let mut cursor = 12;
        let mut clips = Vec::with_capacity(num_anims);

        for clip_idx in 0..num_anims {
            // Check if reached EOF or sentinel
            if cursor + 4 <= bytes.len() {
                let check_sentinel =
                    u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap());
                if check_sentinel == ANI_EOF_SENTINEL && clip_idx > 0 {
                    cursor += 4;
                    break;
                }
            }

            if cursor + 34 > bytes.len() {
                return Err(RenderError::CorruptedAni(format!(
                    "Unexpected EOF reading clip {} header at cursor {}",
                    clip_idx, cursor
                )));
            }

            let anim_type = u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap());
            let name_bytes = &bytes[cursor + 4..cursor + 34];
            let name = decode_null_terminated_gbk(name_bytes);
            cursor += 34;

            let track = match anim_type {
                10 => {
                    // Skeletal animation
                    if cursor + 12 > bytes.len() {
                        return Err(RenderError::CorruptedAni(format!(
                            "Unexpected EOF reading skeletal header for clip '{}' at cursor {}",
                            name, cursor
                        )));
                    }

                    let num_bones =
                        u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap()) as usize;
                    let num_frames =
                        u32::from_le_bytes(bytes[cursor + 4..cursor + 8].try_into().unwrap());
                    let frame_interval =
                        f32::from_le_bytes(bytes[cursor + 8..cursor + 12].try_into().unwrap());
                    cursor += 12;

                    let bone_names_bytes_len = num_bones * 30;
                    if cursor + bone_names_bytes_len > bytes.len() {
                        return Err(RenderError::CorruptedAni(format!(
                            "Unexpected EOF reading {} bone names for clip '{}' at cursor {}",
                            num_bones, name, cursor
                        )));
                    }

                    let mut bone_names = Vec::with_capacity(num_bones);
                    for b in 0..num_bones {
                        let bn_slice = &bytes[cursor + b * 30..cursor + (b + 1) * 30];
                        bone_names.push(decode_null_terminated_gbk(bn_slice));
                    }
                    cursor += bone_names_bytes_len;

                    let total_matrices = num_bones * (num_frames as usize);
                    let matrices_bytes_len = total_matrices * 64;
                    if cursor + matrices_bytes_len > bytes.len() {
                        return Err(RenderError::CorruptedAni(format!(
                            "Unexpected EOF reading {} matrices for clip '{}' at cursor {}",
                            total_matrices, name, cursor
                        )));
                    }

                    let mut matrices = Vec::with_capacity(total_matrices);
                    for m_idx in 0..total_matrices {
                        let m_slice = &bytes[cursor + m_idx * 64..cursor + (m_idx + 1) * 64];
                        matrices.push(read_matrix4x4(m_slice));
                    }
                    cursor += matrices_bytes_len;

                    AnimationTrackData::Skeletal(SkeletalTrack {
                        bone_names,
                        num_frames,
                        frame_interval,
                        matrices,
                    })
                }
                1 | 2 => {
                    // Vertex morph animation
                    // 4 bytes padding + 12 bytes header
                    if cursor + 16 > bytes.len() {
                        return Err(RenderError::CorruptedAni(format!(
                            "Unexpected EOF reading morph header for clip '{}' at cursor {}",
                            name, cursor
                        )));
                    }
                    cursor += 4; // skip padding

                    let num_verts =
                        u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap()) as usize;
                    let num_frames =
                        u32::from_le_bytes(bytes[cursor + 4..cursor + 8].try_into().unwrap());
                    let frame_interval =
                        f32::from_le_bytes(bytes[cursor + 8..cursor + 12].try_into().unwrap());
                    cursor += 12;

                    let indices_len = num_verts * 4;
                    if cursor + indices_len > bytes.len() {
                        return Err(RenderError::CorruptedAni(format!(
                            "Unexpected EOF reading {} morph vertex indices for clip '{}'",
                            num_verts, name
                        )));
                    }

                    let mut vertex_indices = Vec::with_capacity(num_verts);
                    for v in 0..num_verts {
                        let idx = u32::from_le_bytes(
                            bytes[cursor + v * 4..cursor + (v + 1) * 4]
                                .try_into()
                                .unwrap(),
                        );
                        vertex_indices.push(idx);
                    }
                    cursor += indices_len;

                    let total_positions = num_verts * (num_frames as usize);
                    let positions_len = total_positions * 12;
                    if cursor + positions_len > bytes.len() {
                        return Err(RenderError::CorruptedAni(format!(
                            "Unexpected EOF reading {} morph positions for clip '{}'",
                            total_positions, name
                        )));
                    }

                    let mut positions = Vec::with_capacity(total_positions);
                    for p_idx in 0..total_positions {
                        let p_slice = &bytes[cursor + p_idx * 12..cursor + (p_idx + 1) * 12];
                        let x = f32::from_le_bytes(p_slice[0..4].try_into().unwrap());
                        let y = f32::from_le_bytes(p_slice[4..8].try_into().unwrap());
                        let z = f32::from_le_bytes(p_slice[8..12].try_into().unwrap());
                        positions.push([x, y, z]);
                    }
                    cursor += positions_len;

                    AnimationTrackData::VertexMorph(VertexMorphTrack {
                        vertex_indices,
                        num_frames,
                        frame_interval,
                        positions,
                    })
                }
                100 => {
                    // Auxiliary track
                    if cursor + 8 > bytes.len() {
                        return Err(RenderError::CorruptedAni(format!(
                            "Unexpected EOF reading aux header for clip '{}' at cursor {}",
                            name, cursor
                        )));
                    }
                    let count1 = u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap());
                    let count2 =
                        u32::from_le_bytes(bytes[cursor + 4..cursor + 8].try_into().unwrap());
                    cursor += 8;

                    let payload_len = 16 + (count1 as usize) * (count2 as usize) * 8;
                    if cursor + payload_len > bytes.len() {
                        return Err(RenderError::CorruptedAni(format!(
                            "Unexpected EOF reading aux payload (len {}) for clip '{}'",
                            payload_len, name
                        )));
                    }

                    let raw_payload = bytes[cursor..cursor + payload_len].to_vec();
                    cursor += payload_len;

                    AnimationTrackData::Auxiliary(AuxiliaryTrack {
                        count1,
                        count2,
                        raw_payload,
                    })
                }
                other => {
                    return Err(RenderError::CorruptedAni(format!(
                        "Unsupported animation type {} in clip '{}' at cursor {}",
                        other,
                        name,
                        cursor - 34
                    )));
                }
            };

            clips.push(AnimationClip {
                name,
                anim_type,
                track,
            });
        }

        // Consume trailing EOF sentinel (0xFFFFFFFF) if present
        if cursor + 4 <= bytes.len() {
            let trailer = u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap());
            if trailer == ANI_EOF_SENTINEL {
                cursor += 4;
            }
        }

        let _ = cursor;

        Ok(Self { mask, clips })
    }

    /// Finds an animation clip by its name.
    pub fn find_clip(&self, name: &str) -> Option<&AnimationClip> {
        self.clips.iter().find(|clip| clip.name == name)
    }

    /// Returns the total number of animation clips.
    #[inline]
    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }
}

/// Reads a 64-byte 4x4 float matrix from little-endian bytes.
fn read_matrix4x4(slice: &[u8]) -> [[f32; 4]; 4] {
    let mut m = [[0.0f32; 4]; 4];
    for (row_idx, row) in m.iter_mut().enumerate() {
        for (col_idx, item) in row.iter_mut().enumerate() {
            let offset = (row_idx * 4 + col_idx) * 4;
            *item = f32::from_le_bytes(slice[offset..offset + 4].try_into().unwrap());
        }
    }
    m
}

/// Decodes a null-terminated GBK string from binary data.
fn decode_null_terminated_gbk(bytes: &[u8]) -> String {
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let (decoded, _, _) = encoding_rs::GBK.decode(&bytes[..len]);
    decoded.trim().to_string()
}


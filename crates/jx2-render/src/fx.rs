//! Visual Effects: 3D Particle/Billboard Systems (`.3e`), Catmull-Rom Weapon Trails (`.blade`) & Afterimages.
//!
//! Re-engineered from Kingsoft's `represent3.dll`:
//! - `effect_media_t` (`VA 0x10011750..0x10011be9`): Parses 3D particle & sprite billboard `.3e` files
//!   (supporting `"3de\0"` and `"a3de"` formats with up to 6 keyframe parameter tracks).
//! - `blade_media_t` (`VA 0x10012df0..0x10013075` & `VA 0x100216a0..0x10021f80`): Parses `.blade`
//!   weapon trails (INI and binary `0x78965434`) and performs 4-point Catmull-Rom midpoint ribbon subdivision.
//! - `AfterimageTrail` (`VA 0x100282b4..0x10028710`): Circular history buffer with linear alpha fade
//!   `alpha = (i + 1) * 255 / (count + 1)`.

use crate::error::RenderError;
use crate::npcres::decode_gbk_text;
use crate::scene_queue::BlendMode;

/// Magic header constant for standard `.3e` effect files: ASCII `"3de\0"` (`0x00656433`).
pub const EFFECT_3E_MAGIC_3DE: &[u8; 4] = b"3de\0";

/// Magic header constant for extended `.3e` effect files: ASCII `"a3de"` (`0x65643361`).
pub const EFFECT_3E_MAGIC_A3DE: &[u8; 4] = b"a3de";

/// Minimum header size for `"3de\0"` files (32 bytes = 0x20).
pub const MIN_3E_HEADER_SIZE: usize = 32;

/// Extended header size for `"a3de"` files (256 bytes = 0x100).
pub const EXTENDED_3E_HEADER_SIZE: usize = 256;

/// Magic constant for binary `.blade` weapon trails (`0x78965434`).
pub const BLADE_BINARY_MAGIC: u32 = 0x78965434;

/// 6 Keyframe tracks for an emitter in a `.3e` effect file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EffectKeyTracks {
    /// Track 0: Position keys `(timestamp_ms, [x, y, z])`.
    pub pos_times: Vec<u32>,
    pub pos_values: Vec<[f32; 3]>,

    /// Track 1: Y-rotation keys `(timestamp_ms, radians)`.
    pub rotation_y_times: Vec<u32>,
    pub rotation_y_values: Vec<f32>,

    /// Track 2: Color keys `(timestamp_ms, [b, g, r, a])`.
    pub color_times: Vec<u32>,
    pub color_values: Vec<[u8; 4]>,

    /// Track 3: 3D scale keys `(timestamp_ms, [sx, sy, sz])`.
    pub scale_xyz_times: Vec<u32>,
    pub scale_xyz_values: Vec<[f32; 3]>,

    /// Track 4: Step visibility keys `(timestamp_ms, non-zero = visible)`.
    pub visibility_times: Vec<u32>,
    pub visibility_values: Vec<f32>,

    /// Track 5: Rotation pivot keys for emitter types `1, 2` `(timestamp_ms, [px, py, pz])`.
    pub rotation_pivot_times: Vec<u32>,
    pub rotation_pivot_values: Vec<[f32; 3]>,
}

/// Definition of an individual emitter within a `.3e` effect file.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectEmitterDef {
    /// Emitter type (`1..=5` = primitive/billboard emitters; `6` = 3D mesh/sprite emitter).
    pub emitter_type: u8,
    /// Signed color bias at `+0x01` (`color_bias as f32 / 256.0` added to RGB channels; `represent3.dll 0x1001271e`).
    pub color_bias: i8,
    /// Emitter name decoded from GBK string at `+0x04`.
    pub name: String,
    /// Base position offset `[x, y, z]` at `+0x24`.
    pub base_offset: [f32; 3],
    /// Base `[width, height]` scale factors at `+0x30`.
    pub base_size: [f32; 2],
    /// Base height / depth at `+0x38` (cylinder height for emitter type `4`).
    pub base_height: f32,
    /// Primitive U-segment count at `+0x3c` (sphere rings / cylinder radial segments).
    pub seg_u: u32,
    /// Primitive V-segment count at `+0x40` (sphere slices).
    pub seg_v: u32,
    /// Optional virtual path to 2D Sprite `.spr` at `+0x44` (present for all types `1..=6`).
    pub spr_path: Option<String>,
    /// Emitter flags / blend mode at `+0x84`.
    pub flags: u32,
    /// Texture animation frame rate (`tex_fps`) at `+0x88`.
    pub tex_fps: f32,
    /// Texture animation loop/offset parameter (`tex_loop`) at `+0x8c`.
    pub tex_loop: u32,
    /// Optional 3D `.Mesh` virtual path at `+0x90` (present when `emitter_type == 6`).
    pub mesh_path: Option<String>,
    /// Optional `.Ani` virtual path at `+0x130` (present when `emitter_type == 6`).
    pub ani_path: Option<String>,
    /// Animated keyframe tracks for this emitter.
    pub tracks: EffectKeyTracks,
}

impl EffectEmitterDef {
    /// Blend mode decoded from `+0x84` (`represent3.dll 0x100202a0`): `(flags >> 8) & 0xff == 0` -> `AlphaBlend`, else `Additive`.
    #[inline]
    #[must_use]
    pub const fn blend_mode(&self) -> BlendMode {
        if (self.flags >> 8) & 0xff == 0 {
            BlendMode::AlphaBlend
        } else {
            BlendMode::Additive
        }
    }

    /// Depth test enable decoded from `+0x84` (`represent3.dll 0x1002040d`): disabled when `(flags >> 16) & 0xff == 1`.
    #[inline]
    #[must_use]
    pub const fn depth_test_enabled(&self) -> bool {
        ((self.flags >> 16) & 0xff) != 1
    }

    /// Bright additive TSS mode (`D3DTOP_MODULATE2X`) decoded from `+0x84` (`represent3.dll 0x100202b2..0x10020395`).
    #[inline]
    #[must_use]
    pub const fn is_bright_additive(&self) -> bool {
        (self.flags & 0xff) == 3
    }
}

fn read_nul_gbk_string(slice: &[u8]) -> Option<String> {
    let len = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let decoded = decode_gbk_text(&slice[..len]);
    if decoded.is_empty() {
        None
    } else {
        Some(decoded)
    }
}

/// Parsed `.3e` Visual Effect asset (`effect_media_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Effect3eFile {
    /// File format version (typically 0 for `"3de\0"`, $\le 3$ for `"a3de"`).
    pub version: u32,
    /// Total effect playback duration in milliseconds.
    pub duration_ms: u32,
    /// Simulation frame rate (FPS).
    pub frame_rate: f32,
    /// List of emitters contained in this effect.
    pub emitters: Vec<EffectEmitterDef>,
}

impl Effect3eFile {
    /// Parses a `.3e` file from raw binary slice.
    pub fn parse(bytes: &[u8]) -> Result<Self, RenderError> {
        if bytes.len() < MIN_3E_HEADER_SIZE {
            return Err(RenderError::InvalidEffectHeader(format!(
                "3e effect file too short: {} bytes (expected at least {})",
                bytes.len(),
                MIN_3E_HEADER_SIZE
            )));
        }

        let magic = &bytes[0..4];
        let header_size = if magic == EFFECT_3E_MAGIC_3DE {
            MIN_3E_HEADER_SIZE
        } else if magic == EFFECT_3E_MAGIC_A3DE {
            if bytes.len() < EXTENDED_3E_HEADER_SIZE {
                return Err(RenderError::InvalidEffectHeader(format!(
                    "a3de file too short for extended header: {} bytes",
                    bytes.len()
                )));
            }
            EXTENDED_3E_HEADER_SIZE
        } else {
            return Err(RenderError::InvalidEffectHeader(format!(
                "Invalid 3e magic signature: {:?} (expected {:?} or {:?})",
                magic, EFFECT_3E_MAGIC_3DE, EFFECT_3E_MAGIC_A3DE
            )));
        };

        let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        let num_emitters = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let duration_ms = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
        let frame_rate = f32::from_le_bytes(bytes[16..20].try_into().unwrap());

        let mut offset = header_size;
        let mut emitter_headers = Vec::with_capacity(num_emitters);

        // 1. Read Emitter Definition Headers
        for i in 0..num_emitters {
            if offset >= bytes.len() {
                return Err(RenderError::CorruptedEffect(format!(
                    "Unexpected EOF while reading emitter definition {} at offset {}",
                    i, offset
                )));
            }

            let emitter_type = bytes[offset];
            let def_size = if emitter_type == 6 { 440 } else { 144 };
            if offset + def_size > bytes.len() {
                return Err(RenderError::CorruptedEffect(format!(
                    "Emitter definition {} exceeds buffer bounds (offset {} + sz {} > {})",
                    i,
                    offset,
                    def_size,
                    bytes.len()
                )));
            }

            let def = &bytes[offset..offset + def_size];
            let read_f32 =
                |rel: usize| -> f32 { f32::from_le_bytes(def[rel..rel + 4].try_into().unwrap()) };
            let read_u32 =
                |rel: usize| -> u32 { u32::from_le_bytes(def[rel..rel + 4].try_into().unwrap()) };

            let color_bias = def[0x01] as i8;
            let name = read_nul_gbk_string(&def[0x04..0x24]).unwrap_or_default();
            let base_offset = [read_f32(0x24), read_f32(0x28), read_f32(0x2c)];
            let base_size = [read_f32(0x30), read_f32(0x34)];
            let base_height = read_f32(0x38);
            let seg_u = read_u32(0x3c);
            let seg_v = read_u32(0x40);
            // `represent3.dll 0x10012aef..0x10012aff` loads `+0x44` `.SPR` for all emitter types 1..=6.
            let spr_path = read_nul_gbk_string(&def[0x44..0x84]);
            let flags = read_u32(0x84);
            let tex_fps = read_f32(0x88);
            let tex_loop = read_u32(0x8c);
            let (mesh_path, ani_path) = if emitter_type == 6 {
                (
                    read_nul_gbk_string(&def[0x90..0x130]),
                    read_nul_gbk_string(&def[0x130..0x1b8]),
                )
            } else {
                (None, None)
            };

            emitter_headers.push((
                emitter_type,
                color_bias,
                name,
                base_offset,
                base_size,
                base_height,
                seg_u,
                seg_v,
                spr_path,
                flags,
                tex_fps,
                tex_loop,
                mesh_path,
                ani_path,
            ));
            offset += def_size;
        }

        // 2. Read Keyframe Tracks for Each Emitter
        let mut emitters = Vec::with_capacity(num_emitters);
        for (
            i,
            (
                emitter_type,
                color_bias,
                name,
                base_offset,
                base_size,
                base_height,
                seg_u,
                seg_v,
                spr_path,
                flags,
                tex_fps,
                tex_loop,
                mesh_path,
                ani_path,
            ),
        ) in emitter_headers.into_iter().enumerate()
        {
            if offset + 24 > bytes.len() {
                return Err(RenderError::CorruptedEffect(format!(
                    "Unexpected EOF while reading track header for emitter {} at offset {}",
                    i, offset
                )));
            }

            let k0 = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
            let k1 = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()) as usize;
            let k2 =
                u32::from_le_bytes(bytes[offset + 8..offset + 12].try_into().unwrap()) as usize;
            let k3 =
                u32::from_le_bytes(bytes[offset + 12..offset + 16].try_into().unwrap()) as usize;
            let k4 =
                u32::from_le_bytes(bytes[offset + 16..offset + 20].try_into().unwrap()) as usize;
            let k5 =
                u32::from_le_bytes(bytes[offset + 20..offset + 24].try_into().unwrap()) as usize;
            offset += 24;

            // Track 0: Position keys (k0 * 12B values + k0 * 4B times = k0 * 16B)
            let mut pos_values = Vec::with_capacity(k0);
            for _ in 0..k0 {
                if offset + 12 > bytes.len() {
                    return Err(RenderError::CorruptedEffect(
                        "EOF in track 0 pos values".into(),
                    ));
                }
                let x = f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
                let y = f32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap());
                let z = f32::from_le_bytes(bytes[offset + 8..offset + 12].try_into().unwrap());
                pos_values.push([x, y, z]);
                offset += 12;
            }
            let mut pos_times = Vec::with_capacity(k0);
            for _ in 0..k0 {
                if offset + 4 > bytes.len() {
                    return Err(RenderError::CorruptedEffect(
                        "EOF in track 0 pos times".into(),
                    ));
                }
                pos_times.push(u32::from_le_bytes(
                    bytes[offset..offset + 4].try_into().unwrap(),
                ));
                offset += 4;
            }

            // Track 1: Y-rotation keys (k1 * 4B values + k1 * 4B times = k1 * 8B)
            let mut rotation_y_values = Vec::with_capacity(k1);
            for _ in 0..k1 {
                if offset + 4 > bytes.len() {
                    return Err(RenderError::CorruptedEffect(
                        "EOF in track 1 rotation_y values".into(),
                    ));
                }
                rotation_y_values.push(f32::from_le_bytes(
                    bytes[offset..offset + 4].try_into().unwrap(),
                ));
                offset += 4;
            }
            let mut rotation_y_times = Vec::with_capacity(k1);
            for _ in 0..k1 {
                if offset + 4 > bytes.len() {
                    return Err(RenderError::CorruptedEffect(
                        "EOF in track 1 rotation_y times".into(),
                    ));
                }
                rotation_y_times.push(u32::from_le_bytes(
                    bytes[offset..offset + 4].try_into().unwrap(),
                ));
                offset += 4;
            }

            // Track 2: Color keys (k2 * 4B values + k2 * 4B times = k2 * 8B)
            let mut color_values = Vec::with_capacity(k2);
            for _ in 0..k2 {
                if offset + 4 > bytes.len() {
                    return Err(RenderError::CorruptedEffect(
                        "EOF in track 2 color values".into(),
                    ));
                }
                color_values.push([
                    bytes[offset],
                    bytes[offset + 1],
                    bytes[offset + 2],
                    bytes[offset + 3],
                ]);
                offset += 4;
            }
            let mut color_times = Vec::with_capacity(k2);
            for _ in 0..k2 {
                if offset + 4 > bytes.len() {
                    return Err(RenderError::CorruptedEffect(
                        "EOF in track 2 color times".into(),
                    ));
                }
                color_times.push(u32::from_le_bytes(
                    bytes[offset..offset + 4].try_into().unwrap(),
                ));
                offset += 4;
            }

            // Track 3: 3D scale keys (k3 * 12B values + k3 * 4B times = k3 * 16B)
            let mut scale_xyz_values = Vec::with_capacity(k3);
            for _ in 0..k3 {
                if offset + 12 > bytes.len() {
                    return Err(RenderError::CorruptedEffect(
                        "EOF in track 3 scale_xyz values".into(),
                    ));
                }
                let sx = f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
                let sy = f32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap());
                let sz = f32::from_le_bytes(bytes[offset + 8..offset + 12].try_into().unwrap());
                scale_xyz_values.push([sx, sy, sz]);
                offset += 12;
            }
            let mut scale_xyz_times = Vec::with_capacity(k3);
            for _ in 0..k3 {
                if offset + 4 > bytes.len() {
                    return Err(RenderError::CorruptedEffect(
                        "EOF in track 3 scale_xyz times".into(),
                    ));
                }
                scale_xyz_times.push(u32::from_le_bytes(
                    bytes[offset..offset + 4].try_into().unwrap(),
                ));
                offset += 4;
            }

            // Track 4: Step visibility keys (k4 * 4B values + k4 * 4B times = k4 * 8B)
            let mut visibility_values = Vec::with_capacity(k4);
            for _ in 0..k4 {
                if offset + 4 > bytes.len() {
                    return Err(RenderError::CorruptedEffect(
                        "EOF in track 4 visibility values".into(),
                    ));
                }
                visibility_values.push(f32::from_le_bytes(
                    bytes[offset..offset + 4].try_into().unwrap(),
                ));
                offset += 4;
            }
            let mut visibility_times = Vec::with_capacity(k4);
            for _ in 0..k4 {
                if offset + 4 > bytes.len() {
                    return Err(RenderError::CorruptedEffect(
                        "EOF in track 4 visibility times".into(),
                    ));
                }
                visibility_times.push(u32::from_le_bytes(
                    bytes[offset..offset + 4].try_into().unwrap(),
                ));
                offset += 4;
            }

            // Track 5: Rotation pivot keys (k5 * 12B values + k5 * 4B times = k5 * 16B)
            let mut rotation_pivot_values = Vec::with_capacity(k5);
            for _ in 0..k5 {
                if offset + 12 > bytes.len() {
                    return Err(RenderError::CorruptedEffect(
                        "EOF in track 5 rotation_pivot values".into(),
                    ));
                }
                let p0 = f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
                let p1 = f32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap());
                let p2 = f32::from_le_bytes(bytes[offset + 8..offset + 12].try_into().unwrap());
                rotation_pivot_values.push([p0, p1, p2]);
                offset += 12;
            }
            let mut rotation_pivot_times = Vec::with_capacity(k5);
            for _ in 0..k5 {
                if offset + 4 > bytes.len() {
                    return Err(RenderError::CorruptedEffect(
                        "EOF in track 5 rotation_pivot times".into(),
                    ));
                }
                rotation_pivot_times.push(u32::from_le_bytes(
                    bytes[offset..offset + 4].try_into().unwrap(),
                ));
                offset += 4;
            }

            let tracks = EffectKeyTracks {
                pos_times,
                pos_values,
                rotation_y_times,
                rotation_y_values,
                color_times,
                color_values,
                scale_xyz_times,
                scale_xyz_values,
                visibility_times,
                visibility_values,
                rotation_pivot_times,
                rotation_pivot_values,
            };

            emitters.push(EffectEmitterDef {
                emitter_type,
                color_bias,
                name,
                base_offset,
                base_size,
                base_height,
                seg_u,
                seg_v,
                spr_path,
                flags,
                tex_fps,
                tex_loop,
                mesh_path,
                ani_path,
                tracks,
            });
        }

        Ok(Self {
            version,
            duration_ms,
            frame_rate,
            emitters,
        })
    }
}

/// 3D Sample along a weapon blade containing tip and base positions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BladeSample {
    /// World or model-space 3D tip position `[X, Y, Z]`.
    pub tip: [f32; 3],
    /// World or model-space 3D base/hilt position `[X, Y, Z]`.
    pub base: [f32; 3],
    /// Timestamp in milliseconds when this sample was recorded.
    pub timestamp_ms: f32,
}

impl BladeSample {
    /// Creates a new blade sample.
    #[inline]
    pub const fn new(tip: [f32; 3], base: [f32; 3], timestamp_ms: f32) -> Self {
        Self {
            tip,
            base,
            timestamp_ms,
        }
    }
}

/// GPU Vertex format for blade ribbon triangle strip mesh.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct BladeRibbonVertex {
    /// 3D Position `[X, Y, Z]`.
    pub position: [f32; 3],
    /// Texture coordinate `[U, V]`.
    pub uv: [f32; 2],
    /// Vertex color tint `[R, G, B, A]`.
    pub color: [f32; 4],
}

impl BladeRibbonVertex {
    /// Creates a new blade ribbon vertex.
    #[inline]
    pub const fn new(position: [f32; 3], uv: [f32; 2], color: [f32; 4]) -> Self {
        Self {
            position,
            uv,
            color,
        }
    }

    /// WGPU Vertex Buffer Layout descriptor for `BladeRibbonVertex`.
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // location 0: position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // location 1: uv
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // location 2: color
                wgpu::VertexAttribute {
                    offset: 20,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

/// Computes the Catmull-Rom spline midpoint between `p1` and `p2`, given neighbor points `p0` and `p3`:
/// `P_mid = -0.0625 * p0 + 0.5625 * p1 + 0.5625 * p2 - 0.0625 * p3`.
///
/// Matches the exact floating-point filter constants at `VA 0x10117c00` in `represent3.dll`.
#[inline]
pub fn catmull_rom_midpoint(p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], p3: [f32; 3]) -> [f32; 3] {
    [
        -0.0625 * p0[0] + 0.5625 * p1[0] + 0.5625 * p2[0] - 0.0625 * p3[0],
        -0.0625 * p0[1] + 0.5625 * p1[1] + 0.5625 * p2[1] - 0.0625 * p3[1],
        -0.0625 * p0[2] + 0.5625 * p1[2] + 0.5625 * p2[2] - 0.0625 * p3[2],
    ]
}

/// VFS prefix for `.blade` files (`z_unpacked.exe 0x00865288`).
pub const BLADE_DIR_PREFIX: &str = r"\image\effect\blade\blade\";
/// VFS prefix for blade `.ani` files (`z_unpacked.exe 0x008652a4`).
pub const BLADE_ANI_DIR_PREFIX: &str = r"\image\effect\blade\ani\";
/// VFS prefix for blade `.mtl` files (`z_unpacked.exe 0x008652c0`).
pub const BLADE_MTL_DIR_PREFIX: &str = r"\image\effect\blade\mtl\";
/// VFS path for weather particle/audio definitions (`z_unpacked.exe 0x004e0910`).
pub const WEATHER_INI_PATH: &str = r"\settings\weather\weather.ini";

fn resolve_blade_prefixed_path(raw: &str, prefix: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('\\') || trimmed.starts_with('/') {
        Some(trimmed.replace('/', "\\"))
    } else {
        Some(format!("{prefix}{}", trimmed.replace('/', "\\")))
    }
}

/// Resolves a `SkillResourceEntry.blade` cell into its full VFS path under `\image\effect\blade\blade\`.
#[must_use]
pub fn resolve_blade_path(raw: &str) -> Option<String> {
    resolve_blade_prefixed_path(raw, BLADE_DIR_PREFIX)
}

/// Resolves a `SkillResourceEntry.blade_ani` cell into its full VFS path under `\image\effect\blade\ani\`.
#[must_use]
pub fn resolve_blade_ani_path(raw: &str) -> Option<String> {
    resolve_blade_prefixed_path(raw, BLADE_ANI_DIR_PREFIX)
}

/// Resolves a `SkillResourceEntry.blade_mtl` cell into its full VFS path under `\image\effect\blade\mtl\`.
#[must_use]
pub fn resolve_blade_mtl_path(raw: &str) -> Option<String> {
    resolve_blade_prefixed_path(raw, BLADE_MTL_DIR_PREFIX)
}

/// Configuration settings for a weapon blade trail (`.blade`).
#[derive(Debug, Clone, PartialEq)]
pub struct BladeTrailConfig {
    /// Duration in milliseconds before trail segments fade out completely (default 200.0ms).
    pub lifetime_ms: f32,
    /// Texture virtual path.
    pub texture_path: String,
    /// Base tint color multiplier `[R, G, B, A]`.
    pub color: [f32; 4],
}

impl Default for BladeTrailConfig {
    fn default() -> Self {
        Self {
            lifetime_ms: 200.0,
            texture_path: String::new(),
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }
}

impl BladeTrailConfig {
    /// Parses a text INI format `.blade` file (`[Main]` section).
    pub fn parse_ini(bytes: &[u8]) -> Result<Self, RenderError> {
        let text = decode_gbk_text(bytes);
        let mut config = Self::default();
        let mut in_main = false;

        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with("//") {
                continue;
            }
            if trimmed.starts_with('[') {
                if let Some(close) = trimmed.find(']') {
                    let sec = &trimmed[1..close];
                    in_main = sec.eq_ignore_ascii_case("Main");
                }
                continue;
            }
            if !in_main {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                let key = k.trim();
                let val = v.trim();
                if key.eq_ignore_ascii_case("LifeTime") {
                    if let Ok(ms) = val.parse::<f32>() {
                        config.lifetime_ms = ms.max(10.0);
                    }
                } else if key.eq_ignore_ascii_case("Texture") {
                    config.texture_path = val.to_string();
                }
            }
        }

        Ok(config)
    }
}

/// Parsed binary format `.blade` frame (`represent3.dll 0x100130b0..0x100131f2`, stride `0x94`).
/// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.2.
#[derive(Debug, Clone, PartialEq)]
pub struct BladeBinaryFrame {
    pub time_or_flag: u32,
    pub tip: [f32; 3],
    pub base: [f32; 3],
}

/// Binary weapon trail animation keyframes (`0x78965434`).
#[derive(Debug, Clone, PartialEq)]
pub struct BladeBinaryFile {
    pub frames: Vec<BladeBinaryFrame>,
}

impl BladeBinaryFile {
    /// Parses binary `.blade` bytes (`+0x00` magic, `+0x08` num_frames, `+0x0c` data_offset, stride `0x94`).
    /// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.2.
    pub fn parse(bytes: &[u8]) -> Result<Self, RenderError> {
        const HEADER_MIN: usize = 0x10;
        const FRAME_STRIDE: usize = 0x94;
        if bytes.len() < HEADER_MIN {
            return Err(RenderError::InvalidBladeFormat(format!(
                "Blade binary file too short: {} bytes",
                bytes.len()
            )));
        }

        let magic = u32::from_le_bytes(bytes[0x00..0x04].try_into().unwrap());
        if magic != BLADE_BINARY_MAGIC {
            return Err(RenderError::InvalidBladeFormat(format!(
                "Invalid blade magic: 0x{:08x} (expected 0x{:08x})",
                magic, BLADE_BINARY_MAGIC
            )));
        }

        let num_frames = u32::from_le_bytes(bytes[0x08..0x0c].try_into().unwrap()) as usize;
        let data_offset = u32::from_le_bytes(bytes[0x0c..0x10].try_into().unwrap()) as usize;
        if data_offset < HEADER_MIN || data_offset > bytes.len() {
            return Err(RenderError::InvalidBladeFormat(format!(
                "Invalid blade data_offset: 0x{:x} (len {})",
                data_offset,
                bytes.len()
            )));
        }
        let needed = num_frames
            .checked_mul(FRAME_STRIDE)
            .and_then(|n| data_offset.checked_add(n))
            .ok_or_else(|| RenderError::InvalidBladeFormat("Blade frame table overflow".into()))?;
        if needed > bytes.len() {
            return Err(RenderError::InvalidBladeFormat(format!(
                "EOF in blade frame table: need {} bytes, have {}",
                needed,
                bytes.len()
            )));
        }

        let mut offset = data_offset;
        let mut frames = Vec::with_capacity(num_frames);
        for _ in 0..num_frames {
            let time_or_flag = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
            let tip = [
                f32::from_le_bytes(bytes[offset + 0x28..offset + 0x2c].try_into().unwrap()),
                f32::from_le_bytes(bytes[offset + 0x2c..offset + 0x30].try_into().unwrap()),
                f32::from_le_bytes(bytes[offset + 0x30..offset + 0x34].try_into().unwrap()),
            ];
            let base = [
                f32::from_le_bytes(bytes[offset + 0x34..offset + 0x38].try_into().unwrap()),
                f32::from_le_bytes(bytes[offset + 0x38..offset + 0x3c].try_into().unwrap()),
                f32::from_le_bytes(bytes[offset + 0x3c..offset + 0x40].try_into().unwrap()),
            ];
            frames.push(BladeBinaryFrame {
                time_or_flag,
                tip,
                base,
            });
            offset += FRAME_STRIDE;
        }
        Ok(Self { frames })
    }
}

/// Weapon blade trail ribbon controller (`blade_media_t`).
///
/// Records successive sword tip and base samples, performs Catmull-Rom midpoint smoothing,
/// and constructs a triangle mesh with linear alpha decay along the ribbon.
#[derive(Debug, Clone)]
pub struct BladeTrail {
    /// Configuration properties (lifetime, texture path, tint).
    pub config: BladeTrailConfig,
    /// Recorded history samples.
    samples: Vec<BladeSample>,
    /// Number of Catmull-Rom midpoint subdivision iterations (default: 1).
    pub subdivision_steps: usize,
}

impl BladeTrail {
    /// Creates a new blade trail controller with default settings.
    pub fn new(config: BladeTrailConfig) -> Self {
        Self {
            config,
            samples: Vec::with_capacity(32),
            subdivision_steps: 1,
        }
    }

    /// Creates a blade trail controller with explicit subdivision depth.
    pub fn with_subdivision(config: BladeTrailConfig, subdivision_steps: usize) -> Self {
        Self {
            config,
            samples: Vec::with_capacity(32),
            subdivision_steps,
        }
    }

    /// Clears all recorded samples.
    pub fn clear(&mut self) {
        self.samples.clear();
    }

    /// Appends a new blade sample at the current animation time.
    pub fn push_sample(&mut self, tip: [f32; 3], base: [f32; 3], timestamp_ms: f32) {
        self.samples.push(BladeSample::new(tip, base, timestamp_ms));
    }

    /// Returns a slice of recorded raw samples.
    pub fn samples(&self) -> &[BladeSample] {
        &self.samples
    }

    /// Prunes expired samples older than `current_time_ms - lifetime_ms`.
    pub fn update(&mut self, current_time_ms: f32) {
        let min_time = current_time_ms - self.config.lifetime_ms;
        self.samples.retain(|s| s.timestamp_ms >= min_time);
    }

    /// Applies 4-point Catmull-Rom midpoint subdivision to the sample history.
    pub fn subdivide_samples(&self) -> Vec<BladeSample> {
        let count = self.samples.len();
        if count < 2 {
            return self.samples.clone();
        }

        let mut current = self.samples.clone();

        for _ in 0..self.subdivision_steps {
            let n = current.len();
            if n < 2 {
                break;
            }

            let mut next = Vec::with_capacity(n * 2 - 1);

            for i in 0..n - 1 {
                next.push(current[i]);

                let p0 = if i > 0 { current[i - 1] } else { current[i] };
                let p1 = current[i];
                let p2 = current[i + 1];
                let p3 = if i + 2 < n {
                    current[i + 2]
                } else {
                    current[i + 1]
                };

                let mid_tip = catmull_rom_midpoint(p0.tip, p1.tip, p2.tip, p3.tip);
                let mid_base = catmull_rom_midpoint(p0.base, p1.base, p2.base, p3.base);
                let mid_time = 0.5 * (p1.timestamp_ms + p2.timestamp_ms);

                next.push(BladeSample::new(mid_tip, mid_base, mid_time));
            }

            if let Some(&last) = current.last() {
                next.push(last);
            }

            current = next;
        }

        current
    }

    /// Generates a triangulated ribbon mesh (`TriangleList`) with UV coordinates and linear alpha fading.
    pub fn generate_ribbon_mesh(&self, current_time_ms: f32) -> Vec<BladeRibbonVertex> {
        let points = self.subdivide_samples();
        let count = points.len();
        if count < 2 {
            return Vec::new();
        }

        // Each segment generates 2 triangles (6 vertices)
        let mut vertices = Vec::with_capacity((count - 1) * 6);
        let lifetime = self.config.lifetime_ms.max(1.0);

        for i in 0..count - 1 {
            let p0 = &points[i];
            let p1 = &points[i + 1];

            let u0 = i as f32 / (count - 1) as f32;
            let u1 = (i + 1) as f32 / (count - 1) as f32;

            let age0 = (current_time_ms - p0.timestamp_ms).max(0.0);
            let age1 = (current_time_ms - p1.timestamp_ms).max(0.0);

            let alpha0 = (1.0 - (age0 / lifetime)).clamp(0.0, 1.0) * self.config.color[3];
            let alpha1 = (1.0 - (age1 / lifetime)).clamp(0.0, 1.0) * self.config.color[3];

            let color0 = [
                self.config.color[0],
                self.config.color[1],
                self.config.color[2],
                alpha0,
            ];
            let color1 = [
                self.config.color[0],
                self.config.color[1],
                self.config.color[2],
                alpha1,
            ];

            let v_tip0 = BladeRibbonVertex::new(p0.tip, [u0, 0.0], color0);
            let v_base0 = BladeRibbonVertex::new(p0.base, [u0, 1.0], color0);
            let v_tip1 = BladeRibbonVertex::new(p1.tip, [u1, 0.0], color1);
            let v_base1 = BladeRibbonVertex::new(p1.base, [u1, 1.0], color1);

            // Triangle 1: (v_tip0, v_base0, v_tip1)
            vertices.push(v_tip0);
            vertices.push(v_base0);
            vertices.push(v_tip1);

            // Triangle 2: (v_tip1, v_base0, v_base1)
            vertices.push(v_tip1);
            vertices.push(v_base0);
            vertices.push(v_base1);
        }

        vertices
    }
}

/// A snapshot stored within an `AfterimageTrail`.
#[derive(Debug, Clone, PartialEq)]
pub struct AfterimageSnapshot<T> {
    /// Captured model or entity state (e.g. `SkeletalPose`, `world_transform`, or custom mesh payload).
    pub state: T,
    /// Timestamp in milliseconds when snapshot was recorded.
    pub timestamp_ms: f32,
}

/// General-purpose circular buffer managing motion blur afterimages (`model_t` & `effect_t`).
///
/// Implements the exact linear alpha decay formula from `represent3.dll` (`VA 0x1002863e`):
/// `alpha_i = (i + 1) * 255 / (count + 1)`.
#[derive(Debug, Clone, PartialEq)]
pub struct AfterimageTrail<T> {
    snapshots: Vec<AfterimageSnapshot<T>>,
    /// Maximum number of active ghost snapshots retained (default: 5).
    pub max_snapshots: usize,
    /// Minimum time interval in milliseconds between consecutive snapshots (default: 40.0ms).
    pub interval_ms: f32,
    /// Timestamp when last snapshot was captured.
    pub last_snapshot_time_ms: f32,
}

impl<T: Clone> AfterimageTrail<T> {
    /// Creates a new afterimage trail manager.
    pub fn new(max_snapshots: usize, interval_ms: f32) -> Self {
        Self {
            snapshots: Vec::with_capacity(max_snapshots),
            max_snapshots: max_snapshots.max(1),
            interval_ms: interval_ms.max(1.0),
            last_snapshot_time_ms: -100_000.0,
        }
    }

    /// Records a new snapshot if the elapsed time since last snapshot exceeds `interval_ms`.
    ///
    /// Returns `true` if a snapshot was captured.
    pub fn push_snapshot(&mut self, state: T, current_time_ms: f32) -> bool {
        if current_time_ms - self.last_snapshot_time_ms < self.interval_ms {
            return false;
        }

        self.last_snapshot_time_ms = current_time_ms;
        if self.snapshots.len() >= self.max_snapshots {
            self.snapshots.remove(0);
        }

        self.snapshots.push(AfterimageSnapshot {
            state,
            timestamp_ms: current_time_ms,
        });

        true
    }

    /// Number of active snapshots in the buffer.
    #[inline]
    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    /// Returns true if no snapshots are currently stored.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }

    /// Clears all snapshots and resets timer.
    pub fn clear(&mut self) {
        self.snapshots.clear();
        self.last_snapshot_time_ms = -100_000.0;
    }

    /// Prunes snapshots older than `current_time_ms - lifetime_ms`.
    pub fn update(&mut self, current_time_ms: f32, lifetime_ms: f32) {
        let min_time = current_time_ms - lifetime_ms;
        self.snapshots.retain(|s| s.timestamp_ms >= min_time);
    }

    /// Calculates the discrete alpha `[0..255]` of snapshot `i` (`0..count` from oldest to newest)
    /// using Kingsoft's formula: `((i + 1) * 255) / (count + 1)`.
    #[inline]
    pub fn snapshot_alpha_u8(i: usize, count: usize) -> u8 {
        if count == 0 {
            return 0;
        }
        (((i + 1) * 255) / (count + 1)) as u8
    }

    /// Calculates the normalized alpha `[0.0..1.0]` of snapshot `i`.
    #[inline]
    pub fn snapshot_alpha_f32(i: usize, count: usize) -> f32 {
        Self::snapshot_alpha_u8(i, count) as f32 / 255.0
    }

    /// Iterates over active snapshots paired with their computed alpha `[0.0..1.0]`.
    pub fn iter_with_alpha(&self) -> impl Iterator<Item = (&T, f32)> {
        let count = self.snapshots.len();
        self.snapshots.iter().enumerate().map(move |(i, s)| {
            let alpha = Self::snapshot_alpha_f32(i, count);
            (&s.state, alpha)
        })
    }
}

/// Legacy weather class (`z_unpacked.exe`: `KWeatherRain` `0x5e3f84`, `KWeatherSnow` `0x5e4ade`).
/// See `docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md` §3.5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WeatherKind {
    #[default]
    None,
    Rain,
    Snow,
}

/// Parsed `[Weather{:03}]` entry from `\settings\weather\weather.ini`.
#[derive(Debug, Clone, PartialEq)]
pub struct WeatherConfig {
    pub kind: WeatherKind,
    pub weather_id: u8,
    pub life_time_min: f32,
    pub life_time_max: f32,
    pub particle_num: u32,
    pub down_speed: f32,
    pub wind_speed: f32,
    pub flare_time: f32,
    pub len_rate: f32,
}

impl Default for WeatherConfig {
    fn default() -> Self {
        Self {
            kind: WeatherKind::Rain,
            weather_id: 0xff,
            life_time_min: 1000.0,
            life_time_max: 2000.0,
            particle_num: 0,
            down_speed: 350.0,
            wind_speed: -80.0,
            flare_time: 0.0,
            len_rate: 1.0,
        }
    }
}

/// Table of `[Weather{:03}]` definitions parsed from `\settings\weather\weather.ini`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WeatherTable {
    entries: std::collections::HashMap<u8, WeatherConfig>,
}

impl WeatherTable {
    /// Parses `\settings\weather\weather.ini` bytes (`[Weather000]`..`[Weather254]`).
    pub fn parse_ini(bytes: &[u8]) -> Self {
        let text = decode_gbk_text(bytes);
        let mut entries = std::collections::HashMap::new();
        let mut rain_only_keys = std::collections::HashSet::<u8>::new();
        let mut snow_life_keys = std::collections::HashSet::<u8>::new();
        let mut current_id: Option<u8> = None;

        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
                continue;
            }
            if line.starts_with('[') {
                current_id = None;
                if let Some(close) = line.find(']') {
                    let sec = line[1..close].trim();
                    if let Some(suffix) = sec
                        .strip_prefix("Weather")
                        .or_else(|| sec.strip_prefix("weather"))
                        .or_else(|| sec.strip_prefix("WEATHER"))
                    {
                        if let Ok(id) = suffix.trim().parse::<u8>() {
                            if id < 0xff {
                                current_id = Some(id);
                                entries.entry(id).or_insert_with(|| WeatherConfig {
                                    weather_id: id,
                                    ..WeatherConfig::default()
                                });
                            }
                        }
                    }
                }
                continue;
            }
            let Some(id) = current_id else {
                continue;
            };
            let Some((raw_key, raw_val)) = line.split_once('=') else {
                continue;
            };
            let key = raw_key.trim();
            let val = raw_val
                .split(';')
                .next()
                .unwrap_or("")
                .split("//")
                .next()
                .unwrap_or("")
                .trim();
            let Some(cfg) = entries.get_mut(&id) else {
                continue;
            };
            if key.eq_ignore_ascii_case("LifeTimeMin") {
                rain_only_keys.insert(id);
                if let Ok(v) = val.parse::<f32>() {
                    cfg.life_time_min = v;
                }
            } else if key.eq_ignore_ascii_case("LifeTimeMax") {
                rain_only_keys.insert(id);
                if let Ok(v) = val.parse::<f32>() {
                    cfg.life_time_max = v;
                }
            } else if key.eq_ignore_ascii_case("LifeTime") {
                snow_life_keys.insert(id);
                if let Ok(v) = val.parse::<f32>() {
                    cfg.life_time_min = v;
                    cfg.life_time_max = v;
                }
            } else if key.eq_ignore_ascii_case("ParticleNum") {
                if let Ok(v) = val.parse::<u32>() {
                    cfg.particle_num = v;
                }
            } else if key.eq_ignore_ascii_case("DownSpeed") {
                if let Ok(v) = val.parse::<f32>() {
                    cfg.down_speed = v;
                }
            } else if key.eq_ignore_ascii_case("WindSpeed") {
                if let Ok(v) = val.parse::<f32>() {
                    cfg.wind_speed = v;
                }
            } else if key.eq_ignore_ascii_case("FlareTime") {
                rain_only_keys.insert(id);
                if let Ok(v) = val.parse::<f32>() {
                    cfg.flare_time = v;
                }
            } else if key.eq_ignore_ascii_case("LenRate") {
                rain_only_keys.insert(id);
                if let Ok(v) = val.parse::<f32>() {
                    cfg.len_rate = v;
                }
            }
        }

        for (&id, cfg) in &mut entries {
            cfg.kind = if cfg.particle_num == 0 {
                WeatherKind::None
            } else if snow_life_keys.contains(&id) && !rain_only_keys.contains(&id) {
                WeatherKind::Snow
            } else {
                WeatherKind::Rain
            };
        }

        Self { entries }
    }

    #[must_use]
    pub fn get(&self, weather_id: u8) -> Option<&WeatherConfig> {
        if weather_id == 0xff {
            return None;
        }
        self.entries.get(&weather_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_catmull_rom_midpoint_constants() {
        let p0 = [0.0f32, 0.0, 0.0];
        let p1 = [10.0f32, 10.0, 10.0];
        let p2 = [20.0f32, 20.0, 20.0];
        let p3 = [30.0f32, 30.0, 30.0];

        // For linear collinear points, midpoint between p1 and p2 must be exactly [15, 15, 15]
        let mid = catmull_rom_midpoint(p0, p1, p2, p3);
        assert!((mid[0] - 15.0).abs() < 1e-5);
        assert!((mid[1] - 15.0).abs() < 1e-5);
        assert!((mid[2] - 15.0).abs() < 1e-5);

        // Constant identical points: sum of weights = -0.0625 + 0.5625 + 0.5625 - 0.0625 = 1.0
        let c = [42.0f32, -18.5, 99.1];
        let mid_c = catmull_rom_midpoint(c, c, c, c);
        assert!((mid_c[0] - c[0]).abs() < 1e-5);
        assert!((mid_c[1] - c[1]).abs() < 1e-5);
        assert!((mid_c[2] - c[2]).abs() < 1e-5);
    }

    #[test]
    fn test_blade_ini_parse() {
        let ini_text = b"[Main]\nLifeTime=250.5\nTexture=\\image\\effect\\blade.spr\n";
        let config = BladeTrailConfig::parse_ini(ini_text).expect("Parse blade INI");
        assert_eq!(config.lifetime_ms, 250.5);
        assert_eq!(config.texture_path, r"\image\effect\blade.spr");
    }

    #[test]
    fn test_blade_binary_synthetic_parse() {
        let mut bytes = Vec::new();
        // 0x00..0x04: magic
        bytes.extend_from_slice(&BLADE_BINARY_MAGIC.to_le_bytes());
        // 0x04..0x08: reserved
        bytes.extend_from_slice(&[0u8; 4]);
        // 0x08..0x0c: num_frames = 2
        bytes.extend_from_slice(&2u32.to_le_bytes());
        // 0x0c..0x10: data_offset = 0x20
        bytes.extend_from_slice(&0x20u32.to_le_bytes());
        // 0x10..0x20: 16 bytes header padding
        bytes.extend_from_slice(&[0u8; 16]);

        // Frame 0: 0x94 (148) bytes
        let mut frame0 = [0u8; 0x94];
        frame0[0x00..0x04].copy_from_slice(&123u32.to_le_bytes());
        frame0[0x28..0x2c].copy_from_slice(&10.0f32.to_le_bytes());
        frame0[0x2c..0x30].copy_from_slice(&20.0f32.to_le_bytes());
        frame0[0x30..0x34].copy_from_slice(&30.0f32.to_le_bytes());
        frame0[0x34..0x38].copy_from_slice(&1.0f32.to_le_bytes());
        frame0[0x38..0x3c].copy_from_slice(&2.0f32.to_le_bytes());
        frame0[0x3c..0x40].copy_from_slice(&3.0f32.to_le_bytes());
        bytes.extend_from_slice(&frame0);

        // Frame 1: 0x94 (148) bytes
        let mut frame1 = [0u8; 0x94];
        frame1[0x00..0x04].copy_from_slice(&456u32.to_le_bytes());
        frame1[0x28..0x2c].copy_from_slice(&50.0f32.to_le_bytes());
        frame1[0x2c..0x30].copy_from_slice(&60.0f32.to_le_bytes());
        frame1[0x30..0x34].copy_from_slice(&70.0f32.to_le_bytes());
        bytes.extend_from_slice(&frame1);

        let binary = BladeBinaryFile::parse(&bytes).expect("Parse synthetic blade binary");
        assert_eq!(binary.frames.len(), 2);
        assert_eq!(binary.frames[0].time_or_flag, 123);
        assert_eq!(binary.frames[0].tip, [10.0, 20.0, 30.0]);
        assert_eq!(binary.frames[0].base, [1.0, 2.0, 3.0]);
        assert_eq!(binary.frames[1].time_or_flag, 456);
        assert_eq!(binary.frames[1].tip, [50.0, 60.0, 70.0]);
    }

    #[test]
    fn test_blade_trail_subdivision_and_mesh() {
        let config = BladeTrailConfig {
            lifetime_ms: 200.0,
            texture_path: "blade.spr".into(),
            color: [1.0, 1.0, 0.5, 1.0],
        };
        let mut trail = BladeTrail::new(config);

        // Push 3 samples
        trail.push_sample([0.0, 0.0, 0.0], [0.0, 0.0, -10.0], 100.0);
        trail.push_sample([10.0, 10.0, 0.0], [10.0, 10.0, -10.0], 150.0);
        trail.push_sample([25.0, 25.0, 0.0], [25.0, 25.0, -10.0], 200.0);

        let subdivided = trail.subdivide_samples();
        // With 1 subdivision step: 3 original samples -> 3 + 2 midpoints = 5 samples
        assert_eq!(subdivided.len(), 5);

        // Generate ribbon mesh at current_time_ms = 220.0
        let mesh = trail.generate_ribbon_mesh(220.0);
        // 4 segments * 6 vertices = 24 vertices
        assert_eq!(mesh.len(), 24);

        // Verify vertex layout descriptor
        assert_eq!(std::mem::size_of::<BladeRibbonVertex>(), 36);
        let _desc = BladeRibbonVertex::desc();
    }

    #[test]
    fn test_afterimage_trail_circular_buffer_and_alpha() {
        // Capacity 3, interval 50ms
        let mut trail = AfterimageTrail::<i32>::new(3, 50.0);

        assert!(trail.push_snapshot(100, 0.0));
        // Too soon (30ms < 50ms) -> must reject
        assert!(!trail.push_snapshot(101, 30.0));
        assert_eq!(trail.len(), 1);

        // 60ms >= 50ms -> accept
        assert!(trail.push_snapshot(102, 60.0));
        assert_eq!(trail.len(), 2);

        // 120ms -> accept
        assert!(trail.push_snapshot(103, 120.0));
        assert_eq!(trail.len(), 3);

        // 180ms -> accept and discard oldest (100)
        assert!(trail.push_snapshot(104, 180.0));
        assert_eq!(trail.len(), 3);

        // Verify alpha values: count = 3
        // i = 0: (1 * 255) / 4 = 63
        // i = 1: (2 * 255) / 4 = 127
        // i = 2: (3 * 255) / 4 = 191
        assert_eq!(AfterimageTrail::<i32>::snapshot_alpha_u8(0, 3), 63);
        assert_eq!(AfterimageTrail::<i32>::snapshot_alpha_u8(1, 3), 127);
        assert_eq!(AfterimageTrail::<i32>::snapshot_alpha_u8(2, 3), 191);

        let active: Vec<(&i32, f32)> = trail.iter_with_alpha().collect();
        assert_eq!(active.len(), 3);
        assert_eq!(*active[0].0, 102);
        assert_eq!(*active[1].0, 103);
        assert_eq!(*active[2].0, 104);
        assert!((active[0].1 - (63.0 / 255.0)).abs() < 1e-4);
        assert!((active[1].1 - (127.0 / 255.0)).abs() < 1e-4);
        assert!((active[2].1 - (191.0 / 255.0)).abs() < 1e-4);
    }

    #[test]
    fn test_3e_emitter_segments_flags_and_tex_timing_fields() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(EFFECT_3E_MAGIC_3DE);
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&1200u32.to_le_bytes());
        bytes.extend_from_slice(&18.0f32.to_le_bytes());
        bytes.extend_from_slice(&[0u8; 12]);

        let mut e0 = vec![0u8; 144];
        e0[0] = 3;
        e0[0x38..0x3c].copy_from_slice(&60.0f32.to_le_bytes());
        e0[0x3c..0x40].copy_from_slice(&12u32.to_le_bytes());
        e0[0x40..0x44].copy_from_slice(&16u32.to_le_bytes());
        e0[0x84..0x88].copy_from_slice(&0x0000_0003u32.to_le_bytes()); // AlphaBlend + depth on
        e0[0x88..0x8c].copy_from_slice(&24.0f32.to_le_bytes());
        e0[0x8c..0x90].copy_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&e0);

        let mut e1 = vec![0u8; 440];
        e1[0] = 6;
        e1[0x3c..0x40].copy_from_slice(&8u32.to_le_bytes());
        e1[0x40..0x44].copy_from_slice(&10u32.to_le_bytes());
        e1[0x84..0x88].copy_from_slice(&0x0001_0101u32.to_le_bytes()); // Additive + depth off
        e1[0x88..0x8c].copy_from_slice(&15.0f32.to_le_bytes());
        e1[0x8c..0x90].copy_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&e1);

        bytes.extend_from_slice(&[0u8; 24]);
        bytes.extend_from_slice(&[0u8; 24]);

        let parsed = Effect3eFile::parse(&bytes).expect("parse 3e");
        assert_eq!(parsed.emitters.len(), 2);
        assert_eq!(parsed.emitters[0].base_height, 60.0);
        assert_eq!(parsed.emitters[0].seg_u, 12);
        assert_eq!(parsed.emitters[0].seg_v, 16);
        assert_eq!(parsed.emitters[0].tex_fps, 24.0);
        assert_eq!(parsed.emitters[0].tex_loop, 1);
        assert_eq!(parsed.emitters[0].blend_mode(), BlendMode::AlphaBlend);
        assert!(parsed.emitters[0].depth_test_enabled());

        assert_eq!(parsed.emitters[1].seg_u, 8);
        assert_eq!(parsed.emitters[1].seg_v, 10);
        assert_eq!(parsed.emitters[1].tex_fps, 15.0);
        assert_eq!(parsed.emitters[1].tex_loop, 2);
        assert_eq!(parsed.emitters[1].blend_mode(), BlendMode::Additive);
        assert!(!parsed.emitters[1].depth_test_enabled());
    }

    #[test]
    fn test_blade_paths_and_weather_ini_parse() {
        assert_eq!(
            resolve_blade_path("sword01.blade").as_deref(),
            Some(r"\image\effect\blade\blade\sword01.blade")
        );
        assert_eq!(
            resolve_blade_ani_path("sword01.ani").as_deref(),
            Some(r"\image\effect\blade\ani\sword01.ani")
        );
        assert_eq!(
            resolve_blade_mtl_path("sword01.mtl").as_deref(),
            Some(r"\image\effect\blade\mtl\sword01.mtl")
        );
        assert_eq!(resolve_blade_path("   "), None);

        let ini = b"[Weather000]\nParticleNum=0\n[Weather001]\nLifeTimeMin=500\nLifeTimeMax=1200\nParticleNum=180\nDownSpeed=420.5\nWindSpeed=-95.0\nFlareTime=1500\nLenRate=1.5\n";
        let table = WeatherTable::parse_ini(ini);
        assert!(table.get(0xff).is_none());
        assert_eq!(table.get(0).unwrap().particle_num, 0);
        let w1 = table.get(1).expect("Weather001");
        assert_eq!(w1.particle_num, 180);
        assert!((w1.down_speed - 420.5).abs() < 1e-4);
        assert!((w1.wind_speed - (-95.0)).abs() < 1e-4);
        assert!((w1.len_rate - 1.5).abs() < 1e-4);
    }
}

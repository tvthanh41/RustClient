//! Material parser (`.mtl`) for Kingsoft 3D meshes in `jx2-render`.
//!
//! Re-engineered from `represent3.dll` (`VA 0x1000f8c0`).
//! File signature: `"LTAM"` (`0x4d41544c` / `'MATL'`).

use crate::error::RenderError;

/// Magic number identifying Kingsoft 3D Material files (`"LTAM"` in LE).
pub const MTL_MAGIC: u32 = 0x4d41544c;

/// Minimum header size in bytes (magic, length, num_subsets).
pub const MIN_MTL_HEADER_SIZE: usize = 12;

/// Material subset flags controlling D3D render states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MaterialSubsetFlags(pub u32);

impl MaterialSubsetFlags {
    /// Render back-facing triangles (disable backface culling).
    pub const TWO_SIDED: u32 = 0x0001;
    /// Enable vertex/face lighting calculations.
    pub const LIGHTING: u32 = 0x0002;
    /// Alpha testing enabled (cutout threshold).
    pub const ALPHA_TEST: u32 = 0x0008;
    /// Additive blending enabled (SRC_ALPHA, ONE).
    pub const ADDITIVE_BLEND: u32 = 0x0001_0000;

    /// Returns `true` if backface culling is disabled.
    #[inline]
    pub fn is_two_sided(self) -> bool {
        (self.0 & Self::TWO_SIDED) != 0
    }

    /// Returns `true` if dynamic/ambient lighting is enabled.
    #[inline]
    pub fn is_lighting_enabled(self) -> bool {
        (self.0 & Self::LIGHTING) != 0
    }

    /// Returns `true` if alpha testing (cutout) is enabled.
    #[inline]
    pub fn is_alpha_test(self) -> bool {
        (self.0 & Self::ALPHA_TEST) != 0
    }

    /// Returns `true` if additive blending (effects/glow) is enabled.
    #[inline]
    pub fn is_additive_blend(self) -> bool {
        (self.0 & Self::ADDITIVE_BLEND) != 0
    }
}

/// Standard Direct3D 8/9 Material property block (68 bytes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct D3dMaterial {
    /// Diffuse reflection color (RGBA).
    pub diffuse: [f32; 4],
    /// Ambient reflection color (RGBA).
    pub ambient: [f32; 4],
    /// Specular reflection color (RGBA).
    pub specular: [f32; 4],
    /// Self-emissive light color (RGBA).
    pub emissive: [f32; 4],
    /// Specular highlight sharpness power.
    pub power: f32,
}

impl Default for D3dMaterial {
    fn default() -> Self {
        Self {
            diffuse: [1.0, 1.0, 1.0, 1.0],
            ambient: [1.0, 1.0, 1.0, 1.0],
            specular: [0.0, 0.0, 0.0, 1.0],
            emissive: [0.0, 0.0, 0.0, 1.0],
            power: 0.0,
        }
    }
}

/// Texture stage within a material subset.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialTextureStage {
    /// Stage blend factor / weight (typically 1.0).
    pub blend_weight: f32,
    /// Texture slot map type (e.g. `"*MAP_DIFFUSE"`, `"*MAP_OPACITY"`).
    pub map_type: String,
    /// Raw workstation path recorded in 3ds Max export (e.g. `"D:\Work\enemy\texture\mon.tga"`).
    pub raw_texture_path: String,
    /// Extracted texture filename (e.g. `"mon.tga"`).
    pub texture_filename: String,
}

/// Material subset specifying shader properties and textures for a mesh section.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialSubset {
    /// Direct3D material properties.
    pub material: D3dMaterial,
    /// Render state flags.
    pub flags: MaterialSubsetFlags,
    /// Texture stages associated with this subset.
    pub stages: Vec<MaterialTextureStage>,
}

impl MaterialSubset {
    /// Returns `true` if backface culling is disabled.
    #[inline]
    pub fn is_two_sided(&self) -> bool {
        self.flags.is_two_sided()
    }

    /// Returns `true` if dynamic/ambient lighting is enabled.
    #[inline]
    pub fn is_lighting_enabled(&self) -> bool {
        self.flags.is_lighting_enabled()
    }

    /// Returns `true` if alpha testing (cutout) is enabled.
    #[inline]
    pub fn is_alpha_test(&self) -> bool {
        self.flags.is_alpha_test()
    }

    /// Returns `true` if additive blending (effects/glow) is enabled.
    #[inline]
    pub fn is_additive_blend(&self) -> bool {
        self.flags.is_additive_blend()
    }

    /// `true` when any stage's `map_type` ends with `MAP_OPACITY`.
    #[must_use]
    pub fn has_opacity_stage(&self) -> bool {
        self.stages
            .iter()
            .any(|s| s.map_type.to_ascii_uppercase().ends_with("MAP_OPACITY"))
    }

    /// Stage bound as the subset's color map: empty/`*MAP_DIFFUSE`, else `*MAP_OPACITY`, else the first named stage.
    ///
    /// Legacy loads stage 0 regardless of `map_type` (represent3.dll `0x1000fa7c..0x1000fb5b`).
    #[must_use]
    pub fn primary_texture_stage(&self) -> Option<&MaterialTextureStage> {
        let named = || {
            self.stages
                .iter()
                .filter(|s| !s.texture_filename.is_empty())
        };
        named()
            .find(|s| {
                s.map_type.is_empty() || s.map_type.to_ascii_uppercase().ends_with("MAP_DIFFUSE")
            })
            .or_else(|| named().find(|s| s.map_type.to_ascii_uppercase().ends_with("MAP_OPACITY")))
            .or_else(|| named().next())
    }
}

/// Writes `opacity` red channel into `diffuse` alpha when every diffuse alpha is `255` and dimensions match.
pub fn apply_opacity_mask_if_opaque(
    diffuse: &mut [u8],
    diffuse_dims: (u32, u32),
    opacity: &[u8],
    opacity_dims: (u32, u32),
) {
    if diffuse_dims != opacity_dims
        || diffuse.len() != opacity.len()
        || diffuse.as_chunks::<4>().0.iter().any(|px| px[3] != 255)
    {
        return;
    }
    for (d, o) in diffuse
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(opacity.as_chunks::<4>().0)
    {
        d[3] = o[0];
    }
}

/// Fully parsed `.mtl` material file containing one or more subsets.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialFile {
    /// Material subsets corresponding to mesh subsets.
    pub subsets: Vec<MaterialSubset>,
}

impl MaterialFile {
    /// Parses a 3D Material (`.mtl`) file from raw binary bytes.
    pub fn parse(bytes: &[u8]) -> Result<Self, RenderError> {
        if bytes.len() < MIN_MTL_HEADER_SIZE {
            return Err(RenderError::InvalidMtlHeader(format!(
                "File too small: {} bytes (minimum {})",
                bytes.len(),
                MIN_MTL_HEADER_SIZE
            )));
        }

        let magic = u32::from_le_bytes(
            bytes[0..4]
                .try_into()
                .map_err(|_| RenderError::InvalidMtlHeader("Failed to read magic".into()))?,
        );

        if magic != MTL_MAGIC {
            return Err(RenderError::InvalidMtlHeader(format!(
                "Magic mismatch: expected 0x{:08x} ('MATL'), found 0x{:08x}",
                MTL_MAGIC, magic
            )));
        }

        // bytes[4..8] stores an in-memory block size that can exceed the serialized file length.
        // See docs/evidence/role-select-wire-and-3d-preview.md
        let num_subsets = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;

        let mut cursor = 12;
        let mut subsets = Vec::with_capacity(num_subsets);

        for subset_idx in 0..num_subsets {
            // Material (68 bytes) + flags (4 bytes) = 72 bytes
            if cursor + 72 > bytes.len() {
                return Err(RenderError::CorruptedMtl(format!(
                    "Unexpected EOF reading subset {} header at cursor {}",
                    subset_idx, cursor
                )));
            }

            let material = read_d3d_material(&bytes[cursor..cursor + 68]);
            let flags_val = u32::from_le_bytes(bytes[cursor + 68..cursor + 72].try_into().unwrap());
            let flags = MaterialSubsetFlags(flags_val);
            cursor += 72;

            // Subset render ops
            if cursor + 4 > bytes.len() {
                return Err(RenderError::CorruptedMtl(format!(
                    "Unexpected EOF reading subset {} num_ops at cursor {}",
                    subset_idx, cursor
                )));
            }
            let num_ops =
                u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap()) as usize;
            cursor += 4;

            for op_idx in 0..num_ops {
                if cursor + 4 > bytes.len() {
                    return Err(RenderError::CorruptedMtl(format!(
                        "Unexpected EOF reading subset {} op {} type at cursor {}",
                        subset_idx, op_idx, cursor
                    )));
                }
                let op_type = u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap());
                cursor += 4;
                let op_payload_size = get_op_payload_size(op_type).ok_or_else(|| {
                    RenderError::CorruptedMtl(format!(
                        "Unknown subset op_type 0x{:x} at offset {}",
                        op_type,
                        cursor - 4
                    ))
                })?;
                if cursor + op_payload_size > bytes.len() {
                    return Err(RenderError::CorruptedMtl(format!(
                        "Unexpected EOF reading subset {} op {} payload (size {})",
                        subset_idx, op_idx, op_payload_size
                    )));
                }
                cursor += op_payload_size;
            }

            // Texture stages
            if cursor + 4 > bytes.len() {
                return Err(RenderError::CorruptedMtl(format!(
                    "Unexpected EOF reading subset {} num_stages at cursor {}",
                    subset_idx, cursor
                )));
            }
            let num_stages =
                u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap()) as usize;
            cursor += 4;

            let mut stages = Vec::with_capacity(num_stages);
            for stage_idx in 0..num_stages {
                // blend_weight (4) + map_type (20) + raw_texture_path (256) = 280 bytes
                if cursor + 280 > bytes.len() {
                    return Err(RenderError::CorruptedMtl(format!(
                        "Unexpected EOF reading subset {} stage {} header at cursor {}",
                        subset_idx, stage_idx, cursor
                    )));
                }

                let blend_weight =
                    f32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap());
                let map_type_bytes = &bytes[cursor + 4..cursor + 24];
                let map_type = decode_null_terminated_ascii(map_type_bytes);

                let raw_path_bytes = &bytes[cursor + 24..cursor + 280];
                let raw_texture_path = decode_null_terminated_gbk(raw_path_bytes);
                let texture_filename = extract_filename(&raw_texture_path);

                cursor += 280;

                // Stage ops
                if cursor + 4 > bytes.len() {
                    return Err(RenderError::CorruptedMtl(format!(
                        "Unexpected EOF reading subset {} stage {} num_ops at cursor {}",
                        subset_idx, stage_idx, cursor
                    )));
                }
                let num_stage_ops =
                    u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap()) as usize;
                cursor += 4;

                for stage_op_idx in 0..num_stage_ops {
                    if cursor + 4 > bytes.len() {
                        return Err(RenderError::CorruptedMtl(format!(
                            "Unexpected EOF reading subset {} stage {} op {} type at cursor {}",
                            subset_idx, stage_idx, stage_op_idx, cursor
                        )));
                    }
                    let op_type = u32::from_le_bytes(bytes[cursor..cursor + 4].try_into().unwrap());
                    cursor += 4;
                    let op_payload_size = get_op_payload_size(op_type).ok_or_else(|| {
                        RenderError::CorruptedMtl(format!(
                            "Unknown stage op_type 0x{:x} at offset {}",
                            op_type,
                            cursor - 4
                        ))
                    })?;
                    if cursor + op_payload_size > bytes.len() {
                        return Err(RenderError::CorruptedMtl(format!(
                            "Unexpected EOF reading subset {} stage {} op {} payload (size {})",
                            subset_idx, stage_idx, stage_op_idx, op_payload_size
                        )));
                    }
                    cursor += op_payload_size;
                }

                stages.push(MaterialTextureStage {
                    blend_weight,
                    map_type,
                    raw_texture_path,
                    texture_filename,
                });
            }

            subsets.push(MaterialSubset {
                material,
                flags,
                stages,
            });
        }

        Ok(Self { subsets })
    }

    /// Returns the number of material subsets.
    #[inline]
    pub fn subset_count(&self) -> usize {
        self.subsets.len()
    }
}

/// Reads a 68-byte D3D Material struct.
fn read_d3d_material(slice: &[u8]) -> D3dMaterial {
    let mut diffuse = [0.0f32; 4];
    for (i, val) in diffuse.iter_mut().enumerate() {
        *val = f32::from_le_bytes(slice[i * 4..(i + 1) * 4].try_into().unwrap());
    }

    let mut ambient = [0.0f32; 4];
    for (i, val) in ambient.iter_mut().enumerate() {
        *val = f32::from_le_bytes(slice[16 + i * 4..16 + (i + 1) * 4].try_into().unwrap());
    }

    let mut specular = [0.0f32; 4];
    for (i, val) in specular.iter_mut().enumerate() {
        *val = f32::from_le_bytes(slice[32 + i * 4..32 + (i + 1) * 4].try_into().unwrap());
    }

    let mut emissive = [0.0f32; 4];
    for (i, val) in emissive.iter_mut().enumerate() {
        *val = f32::from_le_bytes(slice[48 + i * 4..48 + (i + 1) * 4].try_into().unwrap());
    }

    let power = f32::from_le_bytes(slice[64..68].try_into().unwrap());

    D3dMaterial {
        diffuse,
        ambient,
        specular,
        emissive,
        power,
    }
}

/// Returns the payload byte size for a render operation type in `represent3.dll`.
fn get_op_payload_size(op_type: u32) -> Option<usize> {
    match op_type {
        0x65 => Some(8),
        0x69 => Some(16),
        0xca => Some(96),
        0x3e8 => Some(56),
        0x3e9 => Some(8),
        0x3ea => Some(72),
        0x3ec => Some(92),
        _ => None,
    }
}

/// Decodes a null-terminated ASCII string.
fn decode_null_terminated_ascii(bytes: &[u8]) -> String {
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..len]).trim().to_string()
}

/// Decodes a null-terminated GBK string from binary data.
fn decode_null_terminated_gbk(bytes: &[u8]) -> String {
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let (decoded, _, _) = encoding_rs::GBK.decode(&bytes[..len]);
    decoded.trim().to_string()
}

/// Extracts the filename from a raw workstation path (supporting both Windows and Unix slashes).
pub fn extract_filename(raw_path: &str) -> String {
    let normalized = raw_path.replace('/', "\\");
    let parts: Vec<&str> = normalized.split('\\').filter(|s| !s.is_empty()).collect();
    parts.last().copied().unwrap_or("").trim().to_string()
}

/// Generates candidate VFS virtual paths for a texture referenced by an `.mtl` file.
///
/// Order of candidates:
/// 1. `<mtl_dir>\texture\<filename>` (standard JX2 pattern, e.g. `\image\enemy\001\texture\mon_tex001a.tga`)
/// 2. `<mtl_dir>\<filename>`
/// 3. `<mtl_dir>\tex\<filename>`
pub fn candidate_texture_virtual_paths(
    mtl_virtual_path: &str,
    stage: &MaterialTextureStage,
) -> Vec<String> {
    let filename = if !stage.texture_filename.is_empty() {
        &stage.texture_filename
    } else {
        return Vec::new();
    };

    let normalized = mtl_virtual_path.replace('/', "\\");
    let trimmed = normalized.trim_matches('\\');
    let parent_dir = if let Some(idx) = trimmed.rfind('\\') {
        format!("\\{}", &trimmed[..idx])
    } else {
        String::new()
    };

    let mut candidates = Vec::with_capacity(3);

    // 1. <parent>\texture\<filename>
    candidates.push(format!(r"{}\texture\{}", parent_dir, filename));
    // 2. <parent>\<filename>
    candidates.push(format!(r"{}\{}", parent_dir, filename));
    // 3. <parent>\tex\<filename>
    candidates.push(format!(r"{}\tex\{}", parent_dir, filename));

    candidates
}

/// Resolves the default VFS virtual path for a texture in standard JX2 format.
pub fn resolve_texture_virtual_path(
    mtl_virtual_path: &str,
    stage: &MaterialTextureStage,
) -> String {
    let candidates = candidate_texture_virtual_paths(mtl_virtual_path, stage);
    candidates
        .into_iter()
        .next()
        .unwrap_or_else(|| stage.texture_filename.clone())
}

/// Computes the canonical cache key for a material subset's diffuse + optional opacity texture pair.
#[must_use]
pub fn subset_texture_cache_key(diffuse_path: &str, opacity_path: Option<&str>) -> u32 {
    match opacity_path {
        Some(op) if !op.eq_ignore_ascii_case(diffuse_path) => {
            crate::npcres::hash_gbk_path(&format!("{diffuse_path}|{op}"))
        }
        _ => crate::npcres::hash_gbk_path(diffuse_path),
    }
}

/// Resolves `(diffuse_path, opacity_path)` for a material subset against `vfs`.
#[must_use]
pub fn resolve_subset_texture_paths(
    vfs: &jx2_vfs::VirtualFileSystem,
    mtl_path: &str,
    subset: &MaterialSubset,
) -> Option<(String, Option<String>)> {
    let diffuse_stage = subset.primary_texture_stage()?;
    let diffuse_path = candidate_texture_virtual_paths(mtl_path, diffuse_stage)
        .into_iter()
        .find(|p| crate::npcres::vfs_gbk_exists(vfs, p))?;
    let opacity_path = subset.stages.iter().find_map(|s| {
        if s.texture_filename.is_empty()
            || !s.map_type.to_ascii_uppercase().ends_with("MAP_OPACITY")
            || s.texture_filename
                .eq_ignore_ascii_case(&diffuse_stage.texture_filename)
        {
            return None;
        }
        candidate_texture_virtual_paths(mtl_path, s)
            .into_iter()
            .find(|p| {
                !p.eq_ignore_ascii_case(&diffuse_path) && crate::npcres::vfs_gbk_exists(vfs, p)
            })
    });
    Some((diffuse_path, opacity_path))
}

/// Decodes a subset's diffuse TGA and applies its optional opacity mask TGA when opaque.
#[must_use]
pub fn decode_subset_texture_rgba(
    vfs: &jx2_vfs::VirtualFileSystem,
    diffuse_path: &str,
    opacity_path: Option<&str>,
) -> Option<crate::DecodedImage> {
    let diffuse_bytes = crate::npcres::read_vfs_gbk(vfs, diffuse_path).ok()?;
    let mut diffuse_img = crate::decode_tga(&diffuse_bytes).ok()?;
    if diffuse_img.width == 0 || diffuse_img.height == 0 || diffuse_img.rgba.is_empty() {
        return None;
    }
    if let Some(opacity_path) = opacity_path {
        if let Some(opacity_img) = crate::npcres::read_vfs_gbk(vfs, opacity_path)
            .ok()
            .and_then(|bytes| crate::decode_tga(&bytes).ok())
        {
            apply_opacity_mask_if_opaque(
                &mut diffuse_img.rgba,
                (diffuse_img.width, diffuse_img.height),
                &opacity_img.rgba,
                (opacity_img.width, opacity_img.height),
            );
        }
    }
    Some(diffuse_img)
}

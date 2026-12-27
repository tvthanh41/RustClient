//! Error types for `jx2-render`.

use thiserror::Error;

/// Central error type for rendering, map parsing, and scene management.
#[derive(Debug, Error)]
pub enum RenderError {
    /// Virtual File System error.
    #[error("VFS error: {0}")]
    Vfs(#[from] jx2_vfs::VfsError),

    /// Map list configuration parse error.
    #[error("Map list parse error: {0}")]
    MapListParseError(String),

    /// World descriptor (.wor) parse error.
    #[error("Wor file parse error: {0}")]
    WorParseError(String),

    /// Region binary data format or offset validation error.
    #[error("Invalid region format: {0}")]
    InvalidRegionFormat(String),

    /// Specified region coordinate was not found in the world map.
    #[error("Region coordinate ({0}, {1}) not found in map")]
    RegionNotFound(i32, i32),

    /// Generic data conversion error.
    #[error("Data error: {0}")]
    Data(#[from] jx2_data::DataError),

    /// WGPU surface error.
    #[error("Surface error: {0}")]
    Surface(String),

    /// No suitable graphics adapter found.
    #[error("Failed to request WGPU graphics adapter")]
    NoAdapterFound,

    /// Graphics device request failure.
    #[error("Failed to request WGPU graphics device: {0}")]
    DeviceRequestFailed(String),

    /// Surface creation failure.
    #[error("Surface creation failed: {0}")]
    SurfaceCreationFailed(String),

    /// Texture atlas has run out of space.
    #[error("Texture atlas is full, cannot allocate {requested_w}x{requested_h}")]
    AtlasFull { requested_w: u32, requested_h: u32 },

    /// Invalid tile pixel buffer dimensions or length.
    #[error("Invalid tile dimensions or buffer length: {0}")]
    InvalidTileBuffer(String),

    /// Invalid Sprite (.spr) header or signature.
    #[error("Invalid SPR header: {0}")]
    InvalidSprHeader(String),

    /// Corrupted SPR frame data or truncated RLE stream.
    #[error("Corrupted SPR frame: {0}")]
    CorruptedSprFrame(String),

    /// SPR frame index out of bounds.
    #[error("SPR frame index {index} out of bounds (count: {count})")]
    SprFrameIndexOutOfBounds { index: usize, count: usize },

    /// Unsupported SPR format variant.
    #[error("Unsupported SPR format: {0}")]
    UnsupportedSprFormat(String),

    /// Invalid 3D Mesh (.mesh) header or signature.
    #[error("Invalid Mesh header: {0}")]
    InvalidMeshHeader(String),

    /// Corrupted 3D Mesh data or out-of-bounds offset.
    #[error("Corrupted Mesh data: {0}")]
    CorruptedMesh(String),

    /// Invalid 3D Material (.mtl) header or signature.
    #[error("Invalid Material header: {0}")]
    InvalidMtlHeader(String),

    /// Corrupted 3D Material (.mtl) data or truncated block.
    #[error("Corrupted Material data: {0}")]
    CorruptedMtl(String),

    /// Invalid 3D Animation (.ani) header or signature.
    #[error("Invalid Animation header: {0}")]
    InvalidAniHeader(String),

    /// Corrupted 3D Animation (.ani) data or truncated block.
    #[error("Corrupted Animation data: {0}")]
    CorruptedAni(String),

    /// NPC resource table configuration parse or lookup error.
    #[error("NPC resource error: {0}")]
    NpcResError(String),

    /// Invalid 3D Effect (.3e) header or signature.
    #[error("Invalid Effect header: {0}")]
    InvalidEffectHeader(String),

    /// Corrupted 3D Effect (.3e) data or truncated block.
    #[error("Corrupted Effect data: {0}")]
    CorruptedEffect(String),

    /// Invalid or corrupted weapon blade trail (.blade) format.
    #[error("Invalid Blade format: {0}")]
    InvalidBladeFormat(String),

    /// Corrupted image or texture data.
    #[error("Corrupted texture: {0}")]
    CorruptedTexture(String),

    /// Unsupported texture format or bit depth.
    #[error("Unsupported texture format: {0}")]
    UnsupportedTextureFormat(String),

    /// Không nạp/giải mã được font chữ cho text renderer.
    #[error("Text font error: {0}")]
    TextFont(String),

    /// Lỗi khởi tạo pipeline văn bản (thiết bị/bind group/shader).
    #[error("Text pipeline error: {0}")]
    TextPipeline(String),

    /// Framebuffer screenshot readback failed.
    #[error("Screenshot capture error: {0}")]
    Screenshot(String),
}

impl From<jx2_text::TextError> for RenderError {
    fn from(err: jx2_text::TextError) -> Self {
        RenderError::TextFont(err.to_string())
    }
}

//! Decode and cache UI sprite and JPEG frames from ordered PAK archives.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use jx2_render::spr::{DecodedSprFrame, SprFile};
use jx2_vfs::PakArchive;
use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

use crate::render::draw_list::SpriteKey;

/// Lỗi khi nạp nguồn sprite.
#[derive(Debug, thiserror::Error)]
pub enum SpriteError {
    /// Không mở được gói PAK.
    #[error("không mở được gói {path}: {source}")]
    Pak {
        /// Đường dẫn gói.
        path: String,
        /// Lỗi gốc.
        source: jx2_vfs::VfsError,
    },
}

/// Nguồn cung cấp khung sprite đã giải mã.
pub trait SpriteSource {
    /// Trả khung đã giải mã nếu tìm thấy đường dẫn trong các gói đã nạp.
    fn frame(&mut self, key: SpriteKey) -> Option<DecodedSprFrame>;

    /// `true` nếu mã băm có trong bất kỳ gói nào (không giải mã).
    fn contains(&self, hash: u32) -> bool;
}

/// Look up the canvas dimensions used for layout and hit testing.
///
/// Tương ứng `GetImageParam` trong `KWndImage::Init` (`z_unpacked.exe`
/// `VA 0x006910dc..0x0069113b`): client gốc điền `m_Width`/`m_Height` của widget
/// ngay trên CPU khi một trục bằng 0, nhờ đó layout, hit-test và bước vẽ dùng
/// **cùng một** kích thước. Bản Rust phải làm điều tương tự trên [`crate::tree::UiTree`]
/// — xem `UiTree::resolve_natural_sizes`.
pub trait SpriteDimensions {
    /// Return `(width, height)` for a supported image, if available.
    fn canvas_size(&mut self, hash: u32) -> Option<(u16, u16)>;

    /// Samples pixel alpha (`0..=255`) for `KWndImage::PtInWindow` (`0x00691230..0x0069129d`, `Trans != 0`).
    /// See docs/evidence/kwnd-widget-framework-and-layout-parity.md (§2.5).
    fn pixel_alpha(&mut self, key: SpriteKey, x: i32, y: i32) -> Option<u8> {
        let _ = (key, x, y);
        None
    }
}

#[derive(Clone)]
enum ImageAsset {
    Sprite(Arc<SprFile>),
    Jpeg(Arc<DecodedSprFrame>),
}

pub struct PakSpriteSource {
    paks: Vec<PakArchive>,
    cache: HashMap<u32, Option<ImageAsset>>,
    frames: HashMap<SpriteKey, Option<DecodedSprFrame>>,
    hits: usize,
    misses: usize,
}

impl PakSpriteSource {
    /// Loads PAK archives listed in `EopiVip.ini`/`package.ini` under `data_dir` or its
    /// parent directory in numeric slot order.
    /// See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §2.2.
    pub fn from_data_dir(data_dir: &Path) -> Result<Self, SpriteError> {
        let mut paths = jx2_vfs::resolve_pak_paths_from_ini(data_dir);
        if paths.is_empty() {
            if let Some(parent) = data_dir.parent() {
                paths = jx2_vfs::resolve_pak_paths_from_ini(parent);
            }
        }
        Self::from_pak_paths(&paths)
    }

    /// Open explicitly supplied archives in descending priority order.
    pub fn from_pak_paths<P: AsRef<Path>>(paths: &[P]) -> Result<Self, SpriteError> {
        let paks = paths
            .iter()
            .map(|path| Self::open_archive(path.as_ref()))
            .collect::<Result<_, _>>()?;
        Ok(Self::new(paks))
    }

    fn open_archive(path: &Path) -> Result<PakArchive, SpriteError> {
        PakArchive::open(path).map_err(|source| SpriteError::Pak {
            path: path.display().to_string(),
            source,
        })
    }

    /// Nạp từ danh sách gói có sẵn (dùng cho test).
    pub fn from_archives(paks: Vec<(&'static str, PakArchive)>) -> Self {
        Self::new(paks.into_iter().map(|(_, archive)| archive).collect())
    }

    fn new(paks: Vec<PakArchive>) -> Self {
        Self {
            paks,
            cache: HashMap::new(),
            frames: HashMap::new(),
            hits: 0,
            misses: 0,
        }
    }

    /// Read the same ordered archives used for image lookup.
    pub fn archives(&self) -> &[PakArchive] {
        &self.paks
    }

    /// Số gói đã nạp.
    pub fn pak_count(&self) -> usize {
        self.paks.len()
    }

    /// Số lần tìm thấy / không tìm thấy (thống kê).
    pub fn hit_miss(&self) -> (usize, usize) {
        (self.hits, self.misses)
    }

    /// Số sprite đã parse được (cache).
    pub fn cached_sprites(&self) -> usize {
        self.cache
            .values()
            .filter(|entry| matches!(entry, Some(ImageAsset::Sprite(_))))
            .count()
    }

    fn load(&mut self, hash: u32) -> Option<ImageAsset> {
        if let Some(entry) = self.cache.get(&hash) {
            return entry.clone();
        }
        let mut loaded = None;
        for archive in &self.paks {
            let Ok(bytes) = archive.read_file_by_hash(hash) else {
                continue;
            };
            loaded = if bytes.starts_with(&[0xFF, 0xD8]) {
                decode_jpeg(&bytes).map(|frame| ImageAsset::Jpeg(Arc::new(frame)))
            } else {
                SprFile::parse(&bytes)
                    .ok()
                    .map(|sprite| ImageAsset::Sprite(Arc::new(sprite)))
            };
            if loaded.is_some() {
                break;
            }
        }
        self.cache.insert(hash, loaded.clone());
        loaded
    }
}

fn decode_jpeg(bytes: &[u8]) -> Option<DecodedSprFrame> {
    let limit = super::atlas::DEFAULT_ATLAS_SIZE as usize;
    let options = DecoderOptions::default()
        .set_max_width(limit)
        .set_max_height(limit)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let pixels = decoder.decode().ok()?;
    let info = decoder.info()?;
    let rgba = if decoder.output_colorspace()? == ColorSpace::Luma {
        pixels
            .iter()
            .flat_map(|&gray| [gray, gray, gray, 255])
            .collect()
    } else if decoder.output_colorspace()? == ColorSpace::RGB {
        pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255])
            .collect()
    } else {
        return None;
    };
    Some(DecodedSprFrame {
        width: info.width,
        height: info.height,
        offset_x: 0,
        offset_y: 0,
        rgba,
    })
}

impl SpriteSource for PakSpriteSource {
    fn frame(&mut self, key: SpriteKey) -> Option<DecodedSprFrame> {
        if let Some(entry) = self.frames.get(&key) {
            return entry.clone();
        }
        let decoded = self.load(key.hash).and_then(|asset| {
            let sprite = match asset {
                ImageAsset::Jpeg(frame) => return Some((*frame).clone()),
                ImageAsset::Sprite(sprite) => sprite,
            };
            if sprite.is_dds_spr() {
                // Sprite DDS cần texture ngoài — chưa hỗ trợ (ghi nhận ở Task-10-04).
                return None;
            }
            let count = sprite.frame_count();
            if count == 0 {
                return None;
            }
            // `Frame` vượt số khung ⇒ kẹp về khung cuối (dữ liệu thật có `Frame=255`).
            let index = (key.frame as usize).min(count - 1);
            sprite.decode_frame(index).ok()
        });
        match &decoded {
            Some(_) => self.hits += 1,
            None => self.misses += 1,
        }
        self.frames.insert(key, decoded.clone());
        decoded
    }

    fn contains(&self, hash: u32) -> bool {
        self.paks.iter().any(|archive| archive.contains_hash(hash))
    }
}

impl SpriteDimensions for PakSpriteSource {
    fn canvas_size(&mut self, hash: u32) -> Option<(u16, u16)> {
        let sprite = match self.load(hash)? {
            ImageAsset::Jpeg(frame) => return Some((frame.width, frame.height)),
            ImageAsset::Sprite(sprite) => sprite,
        };
        let size = if sprite.is_dds_spr() {
            // DDS-atlas: `header.width/height` là kích thước **atlas**, còn kích thước
            // của một khung nằm trong metadata khung (`SprDdsFrameMeta`).
            let frame = sprite.dds_frames().first()?;
            (frame.width, frame.height)
        } else {
            (sprite.header.width, sprite.header.height)
        };
        if size.0 == 0 || size.1 == 0 {
            return None;
        }
        Some(size)
    }

    fn pixel_alpha(&mut self, key: SpriteKey, x: i32, y: i32) -> Option<u8> {
        let frame = self.frame(key)?;
        let fx = x - i32::from(frame.offset_x);
        let fy = y - i32::from(frame.offset_y);
        if fx < 0 || fy < 0 || fx >= i32::from(frame.width) || fy >= i32::from(frame.height) {
            return Some(0);
        }
        let idx = (fy as usize * usize::from(frame.width) + fx as usize) * 4 + 3;
        frame.rgba.get(idx).copied()
    }
}

/// Chia sẻ **một** nguồn sprite cho cả nạp khung (atlas) và tra kích thước.
///
/// Nhờ vậy shell và tầng vẽ đọc cùng một cache `.spr` — không có hai nguồn sự thật
/// về kích thước (đúng [`SpriteDimensions`]).
impl<T: SpriteSource> SpriteSource for std::rc::Rc<std::cell::RefCell<T>> {
    fn frame(&mut self, key: SpriteKey) -> Option<DecodedSprFrame> {
        self.borrow_mut().frame(key)
    }

    fn contains(&self, hash: u32) -> bool {
        self.borrow().contains(hash)
    }
}

impl<T: SpriteDimensions> SpriteDimensions for std::rc::Rc<std::cell::RefCell<T>> {
    fn canvas_size(&mut self, hash: u32) -> Option<(u16, u16)> {
        self.borrow_mut().canvas_size(hash)
    }

    fn pixel_alpha(&mut self, key: SpriteKey, x: i32, y: i32) -> Option<u8> {
        self.borrow_mut().pixel_alpha(key, x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_dir_yields_no_paks() {
        let source = PakSpriteSource::from_data_dir(Path::new("Z:\\khong-ton-tai")).unwrap();
        assert_eq!(source.pak_count(), 0);
    }
}

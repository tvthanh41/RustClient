//! Nạp và giải mã sprite `.spr` cho giao diện, có cache theo mã băm.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use jx2_render::spr::{DecodedSprFrame, SprFile};
use jx2_vfs::PakArchive;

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

/// Tra cứu **kích thước canvas** của `.spr` mà không giải mã pixel.
///
/// Tương ứng `GetImageParam` trong `KWndImage::Init` (`z_unpacked.exe`
/// `VA 0x006910dc..0x0069113b`): client gốc điền `m_Width`/`m_Height` của widget
/// ngay trên CPU khi một trục bằng 0, nhờ đó layout, hit-test và bước vẽ dùng
/// **cùng một** kích thước. Bản Rust phải làm điều tương tự trên [`crate::tree::UiTree`]
/// — xem `UiTree::resolve_natural_sizes`.
pub trait SpriteDimensions {
    /// Kích thước canvas `(width, height)` của sprite theo mã băm đường dẫn.
    ///
    /// `None` nếu không tìm thấy `.spr` hoặc header không hợp lệ.
    fn canvas_size(&mut self, hash: u32) -> Option<(u16, u16)>;
}

/// Nạp sprite từ các gói PAK của client (`uimage.pak` là nguồn chính của UI).
///
/// Thứ tự tìm kiếm theo **quy ước ưu tiên** của client (ghi đè về sau):
/// `uimage.pak` → `image.pak` → `spr.pak` → `ui.pak` → `resource.pak`.
pub struct PakSpriteSource {
    paks: Vec<(&'static str, PakArchive)>,
    cache: HashMap<u32, Option<Arc<SprFile>>>,
    frames: HashMap<SpriteKey, Option<DecodedSprFrame>>,
    hits: usize,
    misses: usize,
}

impl PakSpriteSource {
    /// Tên các gói cần nạp, theo thứ tự ưu tiên.
    pub const PAK_NAMES: [&'static str; 5] = [
        "uimage.pak",
        "image.pak",
        "spr.pak",
        "ui.pak",
        "resource.pak",
    ];

    /// Nạp các gói có mặt trong thư mục `data`.
    ///
    /// # Lỗi
    /// Chỉ trả lỗi khi một gói **tồn tại** nhưng không mở được; gói thiếu thì bỏ qua.
    pub fn from_data_dir(data_dir: &Path) -> Result<Self, SpriteError> {
        let mut paks = Vec::new();
        for name in Self::PAK_NAMES {
            let path = data_dir.join(name);
            if !path.exists() {
                continue;
            }
            let archive = PakArchive::open(&path).map_err(|source| SpriteError::Pak {
                path: path.display().to_string(),
                source,
            })?;
            paks.push((name, archive));
        }
        Ok(Self {
            paks,
            cache: HashMap::new(),
            frames: HashMap::new(),
            hits: 0,
            misses: 0,
        })
    }

    /// Creates a sprite source from open archives in search order.
    pub fn from_archives(paks: Vec<(&'static str, PakArchive)>) -> Self {
        Self {
            paks,
            cache: HashMap::new(),
            frames: HashMap::new(),
            hits: 0,
            misses: 0,
        }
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
        self.cache.values().filter(|entry| entry.is_some()).count()
    }

    fn load(&mut self, hash: u32) -> Option<Arc<SprFile>> {
        if let Some(entry) = self.cache.get(&hash) {
            return entry.clone();
        }
        let mut loaded = None;
        for (_, archive) in &self.paks {
            let Ok(bytes) = archive.read_file_by_hash(hash) else {
                continue;
            };
            if let Ok(sprite) = SprFile::parse(&bytes) {
                loaded = Some(Arc::new(sprite));
                break;
            }
        }
        self.cache.insert(hash, loaded.clone());
        loaded
    }
    /// Checks whether a frame can be decoded, sharing the cache used by atlas uploads.
    pub fn has_frame(&mut self, key: SpriteKey) -> bool {
        self.cached_frame(key).is_some()
    }

    fn cached_frame(&mut self, key: SpriteKey) -> Option<&DecodedSprFrame> {
        if !self.frames.contains_key(&key) {
            let decoded = self.decode(key);
            match &decoded {
                Some(_) => self.hits += 1,
                None => self.misses += 1,
            }
            self.frames.insert(key, decoded);
        }
        self.frames.get(&key).and_then(Option::as_ref)
    }

    fn decode(&mut self, key: SpriteKey) -> Option<DecodedSprFrame> {
        let sprite = self.load(key.hash);
        sprite.and_then(|sprite| {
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
        })
    }
}

impl SpriteSource for PakSpriteSource {
    fn frame(&mut self, key: SpriteKey) -> Option<DecodedSprFrame> {
        self.cached_frame(key).cloned()
    }

    fn contains(&self, hash: u32) -> bool {
        self.paks
            .iter()
            .any(|(_, archive)| archive.contains_hash(hash))
    }
}

impl SpriteDimensions for PakSpriteSource {
    fn canvas_size(&mut self, hash: u32) -> Option<(u16, u16)> {
        let sprite = self.load(hash)?;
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

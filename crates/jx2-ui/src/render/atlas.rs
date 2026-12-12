//! Atlas sprite cho giao diện: đóng gói nhiều khung `.spr` vào một texture RGBA.
//!
//! Lý do: một cửa sổ DawnUI có thể dùng vài chục sprite khác nhau (nền, viền, 5 nút).
//! Nếu mỗi sprite là một texture riêng thì mỗi sprite là một draw call và một bind
//! group. Đóng gói vào atlas cho phép **một draw call** cho mọi sprite cùng vùng cắt.
//!
//! Bộ đóng gói dùng **shelf packing** (kệ ngang) — đơn giản, tuyến tính, phù hợp
//! kích thước sprite UI (17×17 … 275×392). Khung không lọt atlas được báo là
//! `overflow` thay vì panic.

use std::collections::{BTreeSet, HashMap};

use jx2_render::spr::DecodedSprFrame;

use crate::render::draw_list::SpriteKey;

/// Kích thước atlas mặc định (pixel).
pub const DEFAULT_ATLAS_SIZE: u32 = 4096;

/// Vùng UV + kích thước của một khung trong atlas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtlasEntry {
    /// UV `[u0, v0, u1, v1]` đã chuẩn hoá.
    pub uv: [f32; 4],
    /// Rộng nguồn (px) — kích thước **sau khi cắt rìa trong suốt**.
    pub width: u32,
    /// Cao nguồn (px) — kích thước **sau khi cắt rìa trong suốt**.
    pub height: u32,
    /// Lệch của khung đã cắt so với canvas `.spr` gốc.
    ///
    /// Cần để vẽ sprite **không co giãn** đúng vị trí: `RU_T_IMAGE` của
    /// `KWndImage::PaintWindow` vẽ khung tại `(abs_x, abs_y)` của canvas, nên khung
    /// đã cắt rìa phải cộng bù `(offset_x, offset_y)` — nếu không, frame
    /// hover/down có rìa trong suốt sẽ giật lệch về góc trái trên.
    pub offset_x: i16,
    /// Lệch dọc của khung đã cắt so với canvas `.spr` gốc.
    pub offset_y: i16,
}

/// Sub-rectangle of [`UiSpriteAtlas`] pixels modified since the last GPU upload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtlasDirtyRect {
    /// Left pixel coordinate in the atlas.
    pub x: u32,
    /// Top pixel coordinate in the atlas.
    pub y: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// Atlas sprite (CPU): pixel RGBA + bảng UV.
#[derive(Debug, Clone)]
pub struct UiSpriteAtlas {
    size: u32,
    pixels: Vec<u8>,
    entries: HashMap<SpriteKey, AtlasEntry>,
    overflow: Vec<SpriteKey>,
    shelves: Vec<Shelf>,
    cursor_y: u32,
    padding: u32,
    dirty_rects: Vec<AtlasDirtyRect>,
    full_upload_needed: bool,
}

#[derive(Debug, Clone, Copy)]
struct Shelf {
    y: u32,
    height: u32,
    cursor_x: u32,
}

impl UiSpriteAtlas {
    /// Tạo atlas rỗng kích thước `size × size`.
    ///
    /// Luôn đóng gói sẵn **một pixel trắng** dưới khoá [`SpriteKey::SOLID`] để tầng
    /// vẽ có thể phát quad đặc (caret, nền vùng chọn) mà không cần texture khác.
    pub fn new(size: u32) -> Self {
        let size = size.max(64);
        let mut atlas = Self {
            size,
            pixels: vec![0u8; (size as usize) * (size as usize) * 4],
            entries: HashMap::new(),
            overflow: Vec::new(),
            shelves: Vec::new(),
            cursor_y: 0,
            padding: 1,
            dirty_rects: Vec::new(),
            full_upload_needed: true,
        };
        let white = DecodedSprFrame {
            width: 1,
            height: 1,
            offset_x: 0,
            offset_y: 0,
            rgba: vec![255, 255, 255, 255],
        };
        atlas.insert(SpriteKey::SOLID, &white);
        atlas
    }

    /// Kích thước cạnh atlas.
    pub fn size(&self) -> u32 {
        self.size
    }

    /// Dữ liệu RGBA (`size * size * 4` byte).
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Số khung đã đóng gói.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Không có khung nào.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Các khung không lọt atlas (cần texture riêng hoặc atlas lớn hơn).
    pub fn overflow(&self) -> &[SpriteKey] {
        &self.overflow
    }

    /// Pending dirty sub-rectangles queued since the last GPU upload.
    pub fn dirty_rects(&self) -> &[AtlasDirtyRect] {
        &self.dirty_rects
    }

    /// Returns `true` when the entire atlas texture must be uploaded (initial creation or rebuild).
    pub fn needs_full_upload(&self) -> bool {
        self.full_upload_needed
    }

    /// Drains and returns all pending dirty sub-rectangles.
    pub fn drain_dirty_rects(&mut self) -> Vec<AtlasDirtyRect> {
        std::mem::take(&mut self.dirty_rects)
    }

    /// Marks the atlas clean after a full GPU texture upload.
    pub fn clear_dirty(&mut self) {
        self.full_upload_needed = false;
        self.dirty_rects.clear();
    }

    /// UV của một khung.
    pub fn entry(&self, key: SpriteKey) -> Option<AtlasEntry> {
        self.entries.get(&key).copied()
    }

    /// Đóng gói một khung; trả `None` nếu đã có hoặc không đủ chỗ.
    pub fn insert(&mut self, key: SpriteKey, frame: &DecodedSprFrame) -> Option<AtlasEntry> {
        if let Some(entry) = self.entries.get(&key) {
            return Some(*entry);
        }
        let width = frame.width as u32;
        let height = frame.height as u32;
        if width == 0 || height == 0 || frame.rgba.len() < (width * height * 4) as usize {
            self.overflow.push(key);
            return None;
        }
        let (x, y) = match self.allocate(width, height) {
            Some(position) => position,
            None => {
                self.overflow.push(key);
                return None;
            }
        };

        let size = self.size as usize;
        for row in 0..height as usize {
            let src = row * width as usize * 4;
            let dst = ((y as usize + row) * size + x as usize) * 4;
            let len = width as usize * 4;
            self.pixels[dst..dst + len].copy_from_slice(&frame.rgba[src..src + len]);
        }

        let entry = AtlasEntry {
            uv: [
                x as f32 / self.size as f32,
                y as f32 / self.size as f32,
                (x + width) as f32 / self.size as f32,
                (y + height) as f32 / self.size as f32,
            ],
            width,
            height,
            offset_x: frame.offset_x,
            offset_y: frame.offset_y,
        };
        self.dirty_rects.push(AtlasDirtyRect {
            x,
            y,
            width,
            height,
        });
        self.entries.insert(key, entry);
        Some(entry)
    }

    /// Nạp một tập khung từ nguồn sprite; trả về số khung thêm mới.
    pub fn fill_from<S: super::sprites::SpriteSource>(
        &mut self,
        source: &mut S,
        keys: &[SpriteKey],
    ) -> usize {
        let mut added = 0usize;
        for key in keys {
            if self.entries.contains_key(key) {
                continue;
            }
            if let Some(frame) = source.frame(*key) {
                if self.insert(*key, &frame).is_some() {
                    added += 1;
                }
            }
        }
        added
    }

    /// Các khung đã có trong atlas.
    pub fn keys(&self) -> BTreeSet<SpriteKey> {
        self.entries.keys().copied().collect()
    }

    fn allocate(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        let max = self.size.saturating_sub(self.padding);
        if width > max || height > max {
            return None;
        }

        // 1. Kệ đã mở còn chỗ và đủ cao.
        let mut best: Option<usize> = None;
        let mut waste = u32::MAX;
        for (index, shelf) in self.shelves.iter().enumerate() {
            if height <= shelf.height && shelf.cursor_x + width <= max {
                let candidate = shelf.height - height;
                if candidate < waste {
                    waste = candidate;
                    best = Some(index);
                }
            }
        }
        if let Some(index) = best {
            let shelf = &mut self.shelves[index];
            let x = shelf.cursor_x;
            let y = shelf.y;
            shelf.cursor_x = x + width + self.padding;
            return Some((x, y));
        }

        // 2. Mở kệ mới.
        let y = self.cursor_y;
        if y + height > self.size {
            return None;
        }
        self.shelves.push(Shelf {
            y,
            height,
            cursor_x: width + self.padding,
        });
        self.cursor_y = y + height + self.padding;
        Some((0, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(width: u16, height: u16) -> DecodedSprFrame {
        DecodedSprFrame {
            width,
            height,
            offset_x: 0,
            offset_y: 0,
            rgba: vec![255u8; width as usize * height as usize * 4],
        }
    }

    #[test]
    fn packs_frames_and_returns_uv() {
        let mut atlas = UiSpriteAtlas::new(256);
        let entry = atlas.insert(SpriteKey::new(1, 0), &frame(10, 10)).unwrap();
        assert!(entry.uv[0] >= 0.0 && entry.uv[2] <= 1.0);
        assert_eq!(entry.width, 10);
        assert_eq!(atlas.len(), 2, "khung + pixel trắng SOLID");
        // Pixel đã được ghi (RGBA trắng đục ở góc).
        let index = (entry.uv[1] * 256.0) as usize * 256 * 4 + (entry.uv[0] * 256.0) as usize * 4;
        assert_eq!(&atlas.pixels()[index..index + 4], &[255, 255, 255, 255]);
    }

    #[test]
    fn trim_offsets_are_preserved_for_unstretched_drawing() {
        let mut atlas = UiSpriteAtlas::new(128);
        let mut trimmed = frame(4, 3);
        trimmed.offset_x = 5;
        trimmed.offset_y = -2;
        let entry = atlas
            .insert(SpriteKey::new(9, 0), &trimmed)
            .expect("khung nhỏ phải lọt atlas");
        assert_eq!(
            (entry.offset_x, entry.offset_y),
            (5, -2),
            "offset cắt rìa phải sống sót qua atlas"
        );
        assert_eq!((entry.width, entry.height), (4, 3));
    }

    #[test]
    fn duplicate_insert_is_idempotent() {
        let mut atlas = UiSpriteAtlas::new(128);
        let first = atlas.insert(SpriteKey::new(7, 0), &frame(8, 8)).unwrap();
        let second = atlas.insert(SpriteKey::new(7, 0), &frame(8, 8)).unwrap();
        assert_eq!(first, second);
        assert_eq!(atlas.len(), 2, "khung + pixel trắng SOLID");
    }

    #[test]
    fn oversized_frame_goes_to_overflow_not_panic() {
        let mut atlas = UiSpriteAtlas::new(64);
        assert!(atlas
            .insert(SpriteKey::new(1, 0), &frame(100, 100))
            .is_none());
        assert_eq!(atlas.overflow().len(), 1);
        assert_eq!(atlas.len(), 1, "chỉ còn pixel trắng SOLID");
        assert!(atlas.entry(SpriteKey::SOLID).is_some());
    }

    #[test]
    fn many_frames_fill_atlas_then_overflow() {
        let mut atlas = UiSpriteAtlas::new(64);
        let mut packed = 0;
        for index in 0..200u32 {
            if atlas
                .insert(SpriteKey::new(index, 0), &frame(16, 16))
                .is_some()
            {
                packed += 1;
            }
        }
        assert!(packed > 0);
        assert_eq!(packed + atlas.overflow().len(), 200);
    }
}

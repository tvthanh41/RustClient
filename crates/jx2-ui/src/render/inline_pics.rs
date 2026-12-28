use std::collections::HashMap;

use jx2_text::{decode_gbk_lossy, InlinePicMetrics};
use jx2_vfs::Vfs;

use super::draw_list::SpriteKey;
use super::sprites::SpriteDimensions;

/// Legacy VFS hash of the GBK path `\ui\表情大全.ini`.
pub const INLINE_PIC_INI_HASH: u32 = 0x02a3_9b43;
pub const DYNAMIC_PIC_BASE_INDEX: u16 = 0x1000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InlinePicEntry {
    /// Decoded UTF-8 sprite path for diagnostics.
    pub spr: String,
    pub spr_gbk: Vec<u8>,
    pub frame: Option<u16>,
}

impl InlinePicEntry {
    #[must_use]
    pub fn sprite_key(&self) -> SpriteKey {
        SpriteKey::from_path_bytes(&self.spr_gbk, self.frame.unwrap_or(0))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InlinePicAtlas {
    entries: Vec<InlinePicEntry>,
    dynamic: Vec<InlinePicEntry>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct InlinePicSizeTable {
    sizes: HashMap<u16, (f32, f32)>,
}

impl InlinePicSizeTable {
    pub fn insert(&mut self, index: u16, width: f32, height: f32) {
        self.sizes.insert(index, (width, height));
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sizes.is_empty()
    }
}

impl InlinePicMetrics for InlinePicSizeTable {
    fn pic_size(&self, index: u16) -> Option<(f32, f32)> {
        self.sizes.get(&index).copied()
    }
}

impl InlinePicAtlas {
    /// Stops at the first missing sprite to preserve the legacy contiguous index mapping.
    #[must_use]
    pub fn parse_ini_bytes(bytes: &[u8]) -> Self {
        let mut sections: HashMap<&[u8], HashMap<&[u8], &[u8]>> = HashMap::new();
        let mut current: &[u8] = b"";
        for raw_line in bytes.split(|&byte| byte == b'\n') {
            let line = raw_line.trim_ascii();
            if line.is_empty() || matches!(line[0], b';' | b'#') {
                continue;
            }
            if let Some(section) = line
                .strip_prefix(b"[")
                .and_then(|line| line.strip_suffix(b"]"))
            {
                current = section.trim_ascii();
            } else if let Some(eq) = line.iter().position(|&byte| byte == b'=') {
                sections
                    .entry(current)
                    .or_default()
                    .insert(line[..eq].trim_ascii(), line[eq + 1..].trim_ascii());
            }
        }
        let count = sections
            .get(b"List".as_slice())
            .and_then(|section| section.get(b"Count".as_slice()))
            .and_then(|value| std::str::from_utf8(value).ok())
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(0)
            .min(usize::from(DYNAMIC_PIC_BASE_INDEX));
        let mut entries = Vec::with_capacity(count);
        for number in 1..=count {
            let Some(section) = sections.get(format!("Face{number}").as_bytes()) else {
                break;
            };
            let Some(&sprite) = section
                .get(b"Spr".as_slice())
                .filter(|value| !value.is_empty())
            else {
                break;
            };
            let frame = section
                .get(b"Frame".as_slice())
                .and_then(|value| std::str::from_utf8(value).ok())
                .and_then(|value| value.parse::<u16>().ok());
            entries.push(InlinePicEntry {
                spr: decode_gbk_lossy(sprite).into_owned(),
                spr_gbk: sprite.to_vec(),
                frame,
            });
        }
        Self {
            entries,
            dynamic: Vec::new(),
        }
    }

    #[must_use]
    pub fn parse_ini(text: &str) -> Self {
        Self::parse_ini_bytes(text.as_bytes())
    }

    #[must_use]
    pub fn load_from_vfs(vfs: &Vfs) -> Option<Self> {
        vfs.read_file_by_hash(INLINE_PIC_INI_HASH)
            .ok()
            .map(|bytes| Self::parse_ini_bytes(&bytes))
    }

    /// # Panics
    /// Panics if every dynamic index is occupied.
    pub fn push_dynamic(&mut self, entry: InlinePicEntry) -> u16 {
        let index = u16::try_from(usize::from(DYNAMIC_PIC_BASE_INDEX) + self.dynamic.len())
            .expect("inline picture dynamic indices exhausted");
        self.dynamic.push(entry);
        index
    }

    #[must_use]
    pub fn static_len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn resolve(&self, index: u16) -> Option<(&InlinePicEntry, bool)> {
        if index < DYNAMIC_PIC_BASE_INDEX {
            self.entries
                .get(usize::from(index))
                .map(|entry| (entry, false))
        } else {
            self.dynamic
                .get(usize::from(index - DYNAMIC_PIC_BASE_INDEX))
                .map(|entry| (entry, true))
        }
    }

    pub fn measure_sizes(&self, dims: &mut dyn SpriteDimensions) -> InlinePicSizeTable {
        let mut table = InlinePicSizeTable::default();
        let static_entries = (0..DYNAMIC_PIC_BASE_INDEX).zip(&self.entries);
        let dynamic_entries = (DYNAMIC_PIC_BASE_INDEX..=u16::MAX).zip(&self.dynamic);
        for (index, entry) in static_entries.chain(dynamic_entries) {
            if let Some((width, height)) = dims.canvas_size(entry.sprite_key().hash) {
                if width > 0 && height > 0 {
                    table.insert(index, f32::from(width), f32::from(height));
                }
            }
        }
        table
    }
}

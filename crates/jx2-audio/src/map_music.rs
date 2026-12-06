//! Bảng `map → nhạc nền` — đọc `\settings\music_list.ini` (dữ liệu gốc, không suy đoán).
//!
//! Bằng chứng (`docs/tasks/FEAT-09/RE-FINDINGS.md` §8.1): tệp hash `b5e0487a`, 8.337 byte,
//! có trong **cả** `settings.pak` và `settings_c.pak`, gồm 2 section:
//!
//! ```ini
//! [LIST]
//! Music_001=music\xiong22k.mp3
//! Music_055=music\越语三生三世.mp3
//!
//! [MAP]
//! Map_100=2          ; → Music_002 (music\xiangcun22k.mp3)
//! ```
//!
//! **Hash phải tính trên byte gốc** vì tên tệp có thể là GBK (giống `sound_list.txt`) và đường dẫn
//! trong `[LIST]` **không có** dấu `\` đầu — phải thêm vào trước khi băm để khớp PAK.

use std::collections::{BTreeMap, HashMap};

use jx2_vfs::{hash_bytes, VfsError, VirtualFileSystem};

use crate::{bgm::normalize_raw_path, error::AudioError};

/// Đường dẫn ảo của bảng nhạc nền.
pub const MUSIC_LIST_PATH: &str = r"\settings\music_list.ini";

/// Một bài nhạc trong `[LIST]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicEntry {
    /// Chỉ số (`Music_<index>`).
    pub index: u32,
    /// Đường dẫn hiển thị (có dấu `\` đầu; tên CJK/GBK có thể bị thay thế khi hiển thị).
    pub path: String,
    /// Byte gốc của đường dẫn (đã thêm `\` đầu) — dùng để tra PAK.
    pub raw_path: Vec<u8>,
    /// Hash `g_FileNameHash` của `raw_path`.
    pub hash: u32,
}

/// Bảng map → nhạc nền.
#[derive(Debug, Default)]
pub struct MusicTable {
    entries: HashMap<u32, MusicEntry>,
    map: HashMap<u32, u32>,
}

impl MusicTable {
    /// Phân tích nội dung `music_list.ini` ở mức byte (khoan dung với dòng lạ).
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Self {
        let mut table = Self::default();
        let mut section = String::new();

        for raw_line in bytes.split(|&b| b == b'\n') {
            let line = trim_ascii(raw_line);
            if line.is_empty() || line[0] == b';' || line[0] == b'#' {
                continue;
            }
            if line[0] == b'[' && line.ends_with(b"]") {
                section = String::from_utf8_lossy(&line[1..line.len() - 1])
                    .trim()
                    .to_ascii_uppercase();
                continue;
            }
            let Some(eq) = line.iter().position(|&b| b == b'=') else {
                continue;
            };
            let key = String::from_utf8_lossy(trim_ascii(&line[..eq]))
                .trim()
                .to_ascii_lowercase();
            let value = trim_ascii(&line[eq + 1..]);
            if value.is_empty() {
                continue;
            }

            match section.as_str() {
                "LIST" => {
                    let Some(index) = key
                        .strip_prefix("music_")
                        .and_then(|rest| rest.trim().parse::<u32>().ok())
                    else {
                        continue;
                    };
                    let raw_path = normalize_raw_path(value);
                    let hash = hash_bytes(&raw_path);
                    table.entries.insert(
                        index,
                        MusicEntry {
                            index,
                            path: String::from_utf8_lossy(&raw_path).to_string(),
                            raw_path,
                            hash,
                        },
                    );
                }
                "MAP" => {
                    let Some(map_id) = key
                        .strip_prefix("map_")
                        .and_then(|rest| rest.trim().parse::<u32>().ok())
                    else {
                        continue;
                    };
                    let Some(index) = std::str::from_utf8(value)
                        .ok()
                        .and_then(|text| text.trim().parse::<u32>().ok())
                    else {
                        continue;
                    };
                    table.map.insert(map_id, index);
                }
                _ => {}
            }
        }
        table
    }

    /// Đọc bảng từ VFS.
    ///
    /// # Lỗi
    /// [`AudioError::NotFound`] nếu thiếu `\settings\music_list.ini`.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, AudioError> {
        match vfs.read(MUSIC_LIST_PATH) {
            Ok(bytes) => Ok(Self::parse(&bytes)),
            Err(VfsError::FileNotFound(_)) => Err(AudioError::NotFound {
                path: MUSIC_LIST_PATH.to_string(),
            }),
            Err(other) => Err(AudioError::Vfs(other)),
        }
    }

    /// Số bài trong `[LIST]`.
    #[must_use]
    pub fn list_len(&self) -> usize {
        self.entries.len()
    }

    /// Số dòng trong `[MAP]`.
    #[must_use]
    pub fn map_len(&self) -> usize {
        self.map.len()
    }

    /// Bảng rỗng?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.map.is_empty()
    }

    /// Chỉ số nhạc của một bản đồ (`Map_<id>=<index>`).
    #[must_use]
    pub fn map_index(&self, map_id: u32) -> Option<u32> {
        self.map.get(&map_id).copied()
    }

    /// Duyệt mọi `map_id` có trong `[MAP]`.
    pub fn map_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.map.keys().copied()
    }

    /// Duyệt mọi chỉ số có trong `[LIST]`.
    pub fn list_indices(&self) -> impl Iterator<Item = u32> + '_ {
        self.entries.keys().copied()
    }

    /// Bài nhạc của một bản đồ (đã resolve qua `[LIST]`).
    #[must_use]
    pub fn music_for_map(&self, map_id: u32) -> Option<&MusicEntry> {
        let index = self.map_index(map_id)?;
        self.entries.get(&index)
    }
}

/// Raw GBK path for `\ui\杂烩.ini` (`0x7a1db3e6`, `z_unpacked.exe:0x0065867f`).
const TITLE_MUSIC_INI_RAW_PATH: &[u8] = b"\\ui\\\xd4\xd3\xbb\xe2.ini";

/// Title/login/character-select BGM list parsed from `[JustLaunched]` in `\ui\杂烩.ini`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TitleMusicConfig {
    tracks: Vec<Vec<u8>>,
}

impl TitleMusicConfig {
    /// Parse raw INI bytes for `[JustLaunched]` `TitleMusicCount` and `TitleMusic_%d` entries.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Self {
        let mut in_just_launched = false;
        let mut declared_count: Option<usize> = None;
        let mut entries: BTreeMap<usize, Vec<u8>> = BTreeMap::new();

        for raw_line in bytes.split(|&b| b == b'\n') {
            let line = trim_ascii(raw_line);
            if line.is_empty() || line[0] == b';' || line[0] == b'#' {
                continue;
            }
            if line[0] == b'[' && line.ends_with(b"]") {
                let sec = String::from_utf8_lossy(&line[1..line.len() - 1]);
                in_just_launched = sec.trim().eq_ignore_ascii_case("JustLaunched");
                continue;
            }
            if !in_just_launched {
                continue;
            }
            let Some(eq) = line.iter().position(|&b| b == b'=') else {
                continue;
            };
            let key = String::from_utf8_lossy(trim_ascii(&line[..eq]))
                .trim()
                .to_ascii_lowercase();
            let value = trim_ascii(&line[eq + 1..]);

            if key == "titlemusiccount" {
                if let Some(count) = std::str::from_utf8(value)
                    .ok()
                    .and_then(|s| s.trim().parse::<usize>().ok())
                {
                    declared_count = Some(count);
                }
            } else if let Some(idx) = key
                .strip_prefix("titlemusic_")
                .and_then(|rest| rest.trim().parse::<usize>().ok())
            {
                if !value.is_empty() {
                    entries.insert(idx, normalize_raw_path(value));
                }
            }
        }

        let tracks = match declared_count {
            Some(count) => (0..count).filter_map(|i| entries.remove(&i)).collect(),
            None => entries.into_values().collect(),
        };
        Self { tracks }
    }

    /// Load `\ui\杂烩.ini` from VFS using raw GBK bytes (`0x7a1db3e6`).
    pub fn load_from_vfs(vfs: &VirtualFileSystem) -> Result<Self, AudioError> {
        let hash = hash_bytes(TITLE_MUSIC_INI_RAW_PATH);
        match vfs.read_file_by_hash(hash) {
            Ok(bytes) => Ok(Self::parse(&bytes)),
            Err(VfsError::FileNotFound(_)) => Err(AudioError::NotFound {
                path: String::from_utf8_lossy(TITLE_MUSIC_INI_RAW_PATH).into_owned(),
            }),
            Err(other) => Err(AudioError::Vfs(other)),
        }
    }

    /// Normalized raw GBK track paths configured under `[JustLaunched]`.
    #[must_use]
    pub fn tracks(&self) -> &[Vec<u8>] {
        &self.tracks
    }
}

fn trim_ascii(mut bytes: &[u8]) -> &[u8] {
    while let [first, rest @ ..] = bytes {
        if first.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    while let [rest @ .., last] = bytes {
        if last.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "[LIST]\r\n\
Music_001=music\\xiong22k.mp3\r\n\
Music_002=music\\xiangcun22k.mp3\r\n\
\r\n\
[MAP]\r\n\
;100=江南区\\泉州\r\n\
Map_100=2\r\n\
Map_152=35\r\n";

    #[test]
    fn parses_list_and_map() {
        let table = MusicTable::parse(SAMPLE.as_bytes());
        assert_eq!(table.list_len(), 2);
        assert_eq!(table.map_len(), 2);
        assert_eq!(table.map_index(100), Some(2));
        let entry = table.music_for_map(100).expect("có nhạc");
        assert_eq!(entry.path, r"\music\xiangcun22k.mp3");
        assert_eq!(entry.index, 2);
    }

    #[test]
    fn map_to_missing_index_is_none() {
        let table = MusicTable::parse(SAMPLE.as_bytes());
        assert!(
            table.music_for_map(152).is_none(),
            "index 35 không có trong LIST"
        );
        assert!(table.music_for_map(999).is_none(), "map không tồn tại");
    }

    #[test]
    fn leading_backslash_is_added_and_hash_matches_pak_convention() {
        let table = MusicTable::parse(b"[LIST]\nMusic_002=music\\xiangcun22k.mp3\n");
        let entry = table.entries.get(&2).expect("entry");
        // Hash phải khớp hash của đường dẫn ảo có `\` đầu (đã đối chứng với music.pak: 0x485e8b72).
        assert_eq!(entry.hash, 0x485e_8b72);
        assert_eq!(entry.raw_path, br"\music\xiangcun22k.mp3");
    }

    #[test]
    fn gbk_names_keep_raw_bytes() {
        // "011-野花-背景音乐.mp3" mã hoá GBK ở phần CJK (phải nằm trong section [LIST]).
        let mut payload = b"[LIST]\nMusic_012=music\\011-".to_vec();
        payload.extend_from_slice(&[0xD2, 0xB0, 0xBB, 0xA8]); // 野花 (GBK)
        payload.extend_from_slice(b"-bg.mp3");
        let table = MusicTable::parse(&payload);
        let entry = table.entries.get(&12).expect("entry");
        assert!(entry.raw_path.starts_with(br"\music\"));
        assert!(entry
            .raw_path
            .windows(4)
            .any(|w| w == [0xD2, 0xB0, 0xBB, 0xA8]));
        assert_eq!(entry.hash, hash_bytes(&entry.raw_path));
    }

    #[test]
    fn ignores_malformed_lines() {
        let table = MusicTable::parse(b"no-equals\n[LIST]\nMusic_abc=x.mp3\nMusic_001=\n[Map\n");
        assert!(table.is_empty());
    }

    #[test]
    fn ambient_marker_in_comments_is_ignored() {
        let table = MusicTable::parse(b"[LIST]\n;Music_001=music\\a.mp3\nMusic_002=music\\b.mp3\n");
        assert_eq!(table.list_len(), 1);
        assert!(table.entries.contains_key(&2));
    }
}

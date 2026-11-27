use std::collections::HashMap;

use jx2_data::encoding::decode_text;
use jx2_data::DataError;
use jx2_vfs::VirtualFileSystem;

use crate::error::CombatError;

const SKILL_STATE_TITLES_WIN: &str = "\\settings\\skill\\skill_state_titles.txt";
const SKILL_STATE_TITLES_UNIX: &str = "settings/skill/skill_state_titles.txt";

/// Optional skill-status title table parsed from `\settings\skill\skill_state_titles.txt`.
///
/// Legacy anchor: `0x0046dfeb` (`0x0046e0d8..0x0046e172` indexes titles by
/// `((SkillLevel as u32) << 16) + (SkillID as u32)`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillStateTitleTable {
    titles: HashMap<u32, String>,
}

struct HeaderColumns {
    skill_id: usize,
    skill_level: usize,
    title: usize,
}

impl HeaderColumns {
    fn from_header_line(header_line: &[u8]) -> Option<Self> {
        let mut skill_id = None;
        let mut skill_level = None;
        let mut title = None;

        for (idx, cell) in header_line.split(|&b| b == b'\t').enumerate() {
            let name = String::from_utf8_lossy(cell);
            match name.trim() {
                "SkillID" => skill_id = Some(idx),
                "SkillLevel" => skill_level = Some(idx),
                "Title" => title = Some(idx),
                _ => {}
            }
        }

        Some(Self {
            skill_id: skill_id?,
            skill_level: skill_level?,
            title: title?,
        })
    }
}

impl SkillStateTitleTable {
    /// Computes the `(SkillLevel << 16) + SkillID` lookup key (`0x0046e0d8..0x0046e172`).
    #[must_use]
    pub const fn make_key(skill_id: u16, skill_level: u16) -> u32 {
        ((skill_level as u32) << 16) + (skill_id as u32)
    }

    /// Loads `\settings\skill\skill_state_titles.txt` from `vfs`, returning an empty table
    /// if the optional file is absent.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, CombatError> {
        let bytes = match super::load_tab_bytes_with_fallback(
            vfs,
            SKILL_STATE_TITLES_WIN,
            SKILL_STATE_TITLES_UNIX,
        ) {
            Ok(bytes) => bytes,
            Err(CombatError::Data(DataError::FileNotFound(_))) => return Ok(Self::default()),
            Err(err) => return Err(err),
        };
        Ok(Self::parse_raw_bytes(&bytes))
    }

    /// Parses raw `\settings\skill\skill_state_titles.txt` bytes into a `SkillStateTitleTable`.
    #[must_use]
    pub fn parse_raw_bytes(bytes: &[u8]) -> Self {
        let mut lines = bytes.split(|&b| b == b'\n');
        let Some(header_line) = lines.find_map(|raw| {
            let trimmed = trim_cr(raw);
            (!trimmed.is_empty()).then_some(trimmed)
        }) else {
            return Self::default();
        };

        let Some(cols) = HeaderColumns::from_header_line(header_line) else {
            return Self::default();
        };

        let mut titles = HashMap::new();
        for raw in lines {
            let line = trim_cr(raw);
            if line.is_empty() {
                continue;
            }
            let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
            let Some(skill_id) = parse_cell_u16(&cells, cols.skill_id) else {
                continue;
            };
            let Some(skill_level) = parse_cell_u16(&cells, cols.skill_level) else {
                continue;
            };
            let Some(raw_title) = cells.get(cols.title).copied() else {
                continue;
            };
            let trimmed_title = trim_ascii_whitespace(raw_title);
            if trimmed_title.is_empty() {
                continue;
            }
            let decoded = decode_text(trimmed_title);
            if !decoded.is_empty() {
                titles.insert(Self::make_key(skill_id, skill_level), decoded);
            }
        }

        Self { titles }
    }

    /// Inserts or replaces a title entry for `(skill_id, skill_level)`.
    pub fn insert(&mut self, skill_id: u16, skill_level: u16, title: impl Into<String>) {
        self.titles
            .insert(Self::make_key(skill_id, skill_level), title.into());
    }

    /// Looks up a title by `(skill_id, skill_level)`.
    #[must_use]
    pub fn get(&self, skill_id: u16, skill_level: u16) -> Option<&str> {
        self.get_by_key(Self::make_key(skill_id, skill_level))
    }

    /// Looks up a title by precomputed `((skill_level as u32) << 16) + (skill_id as u32)` key.
    #[must_use]
    pub fn get_by_key(&self, key: u32) -> Option<&str> {
        self.titles.get(&key).map(String::as_str)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.titles.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.titles.is_empty()
    }
}

fn parse_cell_u16(cells: &[&[u8]], idx: usize) -> Option<u16> {
    let raw = cells.get(idx)?;
    let s = String::from_utf8_lossy(raw);
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<u16>().ok()
}

#[inline]
fn trim_cr(bytes: &[u8]) -> &[u8] {
    if let Some(&b'\r') = bytes.last() {
        &bytes[..bytes.len() - 1]
    } else {
        bytes
    }
}

#[inline]
fn trim_ascii_whitespace(mut bytes: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = bytes.split_first() {
        if first.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    while let Some((&last, rest)) = bytes.split_last() {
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

    #[test]
    fn parses_skill_state_titles_and_keys_by_level_and_id() {
        let tsv = b"SkillID\tSkillLevel\tTitle\n\
            12\t3\tFrost Armor\n\
            12\t4\tGreater Frost\n\
            invalid\t1\tIgnored\n";
        let table = SkillStateTitleTable::parse_raw_bytes(tsv);
        assert_eq!(table.len(), 2);
        assert_eq!(table.get(12, 3), Some("Frost Armor"));
        assert_eq!(table.get(12, 4), Some("Greater Frost"));
        assert_eq!(table.get_by_key((3u32 << 16) + 12u32), Some("Frost Armor"));
        assert_eq!(table.get(12, 1), None);
    }

    #[test]
    fn missing_file_returns_empty_default() {
        let vfs = VirtualFileSystem::new(std::env::temp_dir(), jx2_vfs::FindFileMode::DiskFirst);
        let table = SkillStateTitleTable::from_vfs(&vfs).expect("optional file must not fail");
        assert!(table.is_empty());
    }
}

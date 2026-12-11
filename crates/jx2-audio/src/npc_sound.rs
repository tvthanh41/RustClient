//! Character, monster, and NPC action sound table (`\settings\music\人物动作声音表.txt`).
//! See docs/evidence/combat-skill-and-npc-action-sfx.md.

use jx2_vfs::{VfsError, VirtualFileSystem};

use crate::error::AudioError;

/// Number of `LogicalAction` sound columns per row (`0..=14`).
pub const NPC_ACTION_SOUND_COLUMNS: usize = 15;

/// Raw GBK path for `\settings\music\人物动作声音表.txt`.
pub const NPC_ACTION_SOUND_TABLE_RAW_PATH: &[u8] =
    b"\\settings\\music\\\xc8\xcb\xce\xef\xb6\xaf\xd7\xf7\xc9\xf9\xd2\xf4\xb1\xed.txt";

/// Precomputed `g_FileNameHash` for `\settings\music\人物动作声音表.txt` in `settings.pak`.
pub const NPC_ACTION_SOUND_TABLE_HASH: u32 = 0x5542_078b;

const SOUND_PREFIX: &[u8] = b"\\Sound\\";

/// Action SFX lookup table indexed by `(row_idx, LogicalAction 0..=14)`.
///
/// Rows `0..=3` are the 4 player body types; rows `4..` are NPCs/monsters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NpcActionSoundTable {
    rows: Vec<[Vec<u8>; NPC_ACTION_SOUND_COLUMNS]>,
}

impl NpcActionSoundTable {
    /// Parses raw GBK TSV bytes of `\settings\music\人物动作声音表.txt`.
    ///
    /// Skips the header row and reads 15 `LogicalAction` columns (`cells[1..=15]`) per data row.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Self {
        let mut lines = bytes.split(|&b| b == b'\n');
        if lines.next().is_none() {
            return Self::default();
        }

        let mut rows = Vec::new();
        for raw_line in lines {
            let line = trim_cr(raw_line);
            if line.is_empty() {
                continue;
            }
            let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
            let row: [Vec<u8>; NPC_ACTION_SOUND_COLUMNS] = std::array::from_fn(|action_idx| {
                cells
                    .get(action_idx + 1)
                    .copied()
                    .map(trim_ascii_whitespace)
                    .filter(|raw| !raw.is_empty())
                    .map(|raw| raw.to_vec())
                    .unwrap_or_default()
            });
            rows.push(row);
        }

        Self { rows }
    }

    /// Loads `\settings\music\人物动作声音表.txt` from VFS by its GBK hash (`0x5542078b`).
    pub fn load_from_vfs(vfs: &VirtualFileSystem) -> Result<Self, AudioError> {
        match vfs.read_file_by_hash(NPC_ACTION_SOUND_TABLE_HASH) {
            Ok(bytes) => Ok(Self::parse(&bytes)),
            Err(VfsError::FileNotFound(_)) => Err(AudioError::NotFound {
                path: String::from_utf8_lossy(NPC_ACTION_SOUND_TABLE_RAW_PATH).into_owned(),
            }),
            Err(other) => Err(AudioError::Vfs(other)),
        }
    }

    /// Resolves the raw GBK VFS path (`\Sound\<cell>`) for `(row_idx, action_idx)`.
    #[must_use]
    pub fn action_sound_raw(&self, row_idx: usize, action_idx: usize) -> Option<Vec<u8>> {
        let cell = self.rows.get(row_idx)?.get(action_idx)?;
        if cell.is_empty() {
            return None;
        }
        if cell.len() >= SOUND_PREFIX.len()
            && (cell[..SOUND_PREFIX.len()].eq_ignore_ascii_case(SOUND_PREFIX)
                || cell[..SOUND_PREFIX.len()].eq_ignore_ascii_case(b"/sound/"))
        {
            return Some(cell.clone());
        }
        let trimmed = cell
            .strip_prefix(b"\\")
            .or_else(|| cell.strip_prefix(b"/"))
            .unwrap_or(cell);
        if trimmed.is_empty() {
            return None;
        }
        let mut out = Vec::with_capacity(SOUND_PREFIX.len() + trimmed.len());
        out.extend_from_slice(SOUND_PREFIX);
        out.extend_from_slice(trimmed);
        Some(out)
    }

    /// Number of parsed body/NPC rows (excluding the header row).
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether no data rows were parsed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

#[inline]
fn trim_cr(bytes: &[u8]) -> &[u8] {
    bytes.strip_suffix(b"\r").unwrap_or(bytes)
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

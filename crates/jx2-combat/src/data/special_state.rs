use std::collections::HashMap;

use jx2_data::DataError;
use jx2_vfs::VirtualFileSystem;

use crate::error::CombatError;

const SPECIAL_STATE_CONFIG_WIN: &str = "\\settings\\skill\\special_state_config.txt";
const SPECIAL_STATE_CONFIG_UNIX: &str = "settings/skill/special_state_config.txt";

/// One attribute slot inside a `special_state_config.txt` row (`0x00491610`, 0x0c-byte record).
/// `attribute` is exposed as `public API for FEAT-13`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpecialStateAttrib {
    pub attribute: String,
    pub value: i32,
    pub probability: u16,
    pub enhance_mask: u16,
}

/// One 1-based special-state row from `\settings\skill\special_state_config.txt` (`0x00491610`).
/// `event_type` (string per `0x00491821`) and `target_type` are exposed as `public API for FEAT-13`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpecialStateEntry {
    pub event_type: String,
    pub target_type: i32,
    pub duration: i32,
    pub time_enhance: bool,
    pub attribs: Vec<SpecialStateAttrib>,
}

/// Optional special-state config table (`0xa64ed0`, `0x00491610`) for `&ss_` tooltip resolution.
/// See docs/evidence/combat-modifiers-chaining-pk-and-proc-lua-parity.md §7.2 & Addendum #6.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpecialStateTable {
    entries: Vec<SpecialStateEntry>, // index 0 is unused sentinel; 1-based state_id maps directly
}

impl SpecialStateTable {
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, CombatError> {
        let bytes = match super::load_tab_bytes_with_fallback(
            vfs,
            SPECIAL_STATE_CONFIG_WIN,
            SPECIAL_STATE_CONFIG_UNIX,
        ) {
            Ok(bytes) => bytes,
            Err(CombatError::Data(DataError::FileNotFound(_))) => return Ok(Self::default()),
            Err(err) => return Err(err),
        };
        Ok(Self::parse_raw_bytes(&bytes))
    }

    #[must_use]
    pub fn parse_raw_bytes(bytes: &[u8]) -> Self {
        let mut lines = bytes
            .split(|&b| b == b'\n')
            .map(|l| l.strip_suffix(b"\r").unwrap_or(l));
        let Some(header) = lines.find(|l| !l.is_empty()) else {
            return Self::default();
        };
        let cols: HashMap<String, usize> = header
            .split(|&b| b == b'\t')
            .enumerate()
            .map(|(i, c)| (String::from_utf8_lossy(c).trim().to_owned(), i))
            .collect();
        let mut entries = vec![SpecialStateEntry::default()];
        for line in lines.filter(|l| !l.is_empty()) {
            let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
            let count = cell_i32(&cells, cols.get("AttributeCount")).max(0) as usize;
            let mut attribs = Vec::with_capacity(count);
            for i in 0..count {
                attribs.push(SpecialStateAttrib {
                    attribute: cell_str(&cells, cols.get(&format!("Attribute_{i}"))),
                    value: cell_i32(&cells, cols.get(&format!("Value_{i}"))),
                    probability: cell_u16(&cells, cols.get(&format!("Probability_{i}"))),
                    enhance_mask: cell_u16(&cells, cols.get(&format!("Enhance_{i}"))),
                });
            }
            entries.push(SpecialStateEntry {
                event_type: cell_str(&cells, cols.get("EventType")),
                target_type: cell_i32(&cells, cols.get("TargetType")),
                duration: cell_i32(&cells, cols.get("Time")),
                time_enhance: cell_i32(&cells, cols.get("TimeEnhance")) != 0,
                attribs,
            });
        }
        Self { entries }
    }

    #[must_use]
    pub fn get(&self, state_id: u16) -> Option<&SpecialStateEntry> {
        (state_id != 0)
            .then(|| self.entries.get(usize::from(state_id)))
            .flatten()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len().saturating_sub(1)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Resolves `&ss_t` duration (`0x00492350`); scales `duration * param_hi16 / 100` when `time_enhance && param_hi16 > 0`.
    #[must_use]
    pub fn resolve_duration(&self, state_id: u16, param_hi16: i32) -> Option<i32> {
        let entry = self.get(state_id)?;
        let dur = if param_hi16 > 0 && entry.time_enhance {
            entry.duration.wrapping_mul(param_hi16) / 100
        } else {
            entry.duration
        };
        Some(dur)
    }

    /// Resolves `&ss_<0..9>` (`val`) and `&ss_<0..9>p` (`prob`) with `Enhance_i` bitmask (`0x004922b0`, `0x00492100`).
    #[must_use]
    pub fn resolve_attribute(
        &self,
        state_id: u16,
        param_hi16: i32,
        index: usize,
    ) -> Option<(i32, i32)> {
        let attr = self.get(state_id)?.attribs.get(index)?;
        Some(apply_enhance(
            attr.value,
            i32::from(attr.probability),
            attr.enhance_mask,
            param_hi16,
        ))
    }
}

fn apply_enhance(mut val: i32, mut prob: i32, enhance_mask: u16, param_hi16: i32) -> (i32, i32) {
    if param_hi16 <= 0 {
        return (val, prob);
    }
    if (enhance_mask & 0x1) != 0 {
        prob = prob.wrapping_mul(param_hi16) / 100;
    }
    if (enhance_mask & 0x2) != 0 {
        val = val.wrapping_mul(param_hi16) / 100;
    } else if (enhance_mask & 0x4) != 0 {
        val = (val & !0xFFFF).wrapping_add((val & 0xFFFF).wrapping_mul(param_hi16) / 100);
    } else if (enhance_mask & 0x8) != 0 {
        let hi = (((val as u32 & 0xFFFF_0000).wrapping_mul(param_hi16 as u32)) / 100) & 0xFFFF_0000;
        val = ((val as u32 & 0xFFFF).wrapping_add(hi)) as i32;
    }
    (val, prob)
}

fn cell_str(cells: &[&[u8]], col: Option<&usize>) -> String {
    col.and_then(|&i| cells.get(i))
        .map(|c| String::from_utf8_lossy(c).trim().to_owned())
        .unwrap_or_default()
}

fn cell_i32(cells: &[&[u8]], col: Option<&usize>) -> i32 {
    cell_str(cells, col).parse::<i32>().unwrap_or(0)
}

fn cell_u16(cells: &[&[u8]], col: Option<&usize>) -> u16 {
    cell_str(cells, col).parse::<u16>().unwrap_or(0)
}

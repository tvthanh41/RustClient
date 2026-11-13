use std::collections::HashMap;

use jx2_vfs::VirtualFileSystem;

use crate::error::WorldError;

/// Canonical `skills.txt` gate row validated by `KSkillManager::Init` (`VA 0x0046c010`)
/// and queried by `KSkillManager::GetSkill` (`VA 0x0046ce80`, `bIsLifeSkill == 0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillDef {
    pub id: u16,
    pub skill_type: i32,
    pub max_level: i32,
    pub max_expand_level: i32,
}

/// Active skill table parsed from `\settings\skill\skills.txt`.
#[derive(Debug, Clone, Default)]
pub struct SkillTable {
    skills: HashMap<u16, SkillDef>,
}

impl SkillTable {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            skills: HashMap::new(),
        }
    }

    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, WorldError> {
        let bytes = vfs
            .read_file("\\settings\\skill\\skills.txt")
            .or_else(|_| vfs.read_file("settings/skill/skills.txt"))?;
        Ok(Self::parse(&bytes))
    }

    /// Parses `\settings\skill\skills.txt` using `KSkillManager::Init` acceptance bounds:
    /// `0 < ID < 0x10000` and `-2 < (Type % 100) < 51`.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Self {
        let mut lines = bytes.split(|&b| b == b'\n');
        let Some(header_line) = lines.find_map(|raw| {
            let trimmed = trim_cr(raw);
            (!trimmed.is_empty()).then_some(trimmed)
        }) else {
            return Self::empty();
        };

        let mut col_id = None;
        let mut col_type = None;
        let mut col_max_level = None;
        let mut col_max_expand_level = None;

        for (idx, cell) in header_line.split(|&b| b == b'\t').enumerate() {
            let name = String::from_utf8_lossy(cell);
            match name.trim() {
                "ID" => col_id = Some(idx),
                "Type" => col_type = Some(idx),
                "MaxLevel" => col_max_level = Some(idx),
                "MaxExpandLevel" => col_max_expand_level = Some(idx),
                _ => {}
            }
        }

        let Some(col_id) = col_id else {
            return Self::empty();
        };

        let mut skills = HashMap::new();
        for raw in lines {
            let line = trim_cr(raw);
            if line.is_empty() {
                continue;
            }
            let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
            let id = parse_cell_i32(&cells, col_id, -1);
            let skill_type = col_type.map_or(-2, |idx| parse_cell_i32(&cells, idx, -2));
            let type_mod = skill_type % 100;
            if id <= 0 || id >= 0x10000 || type_mod <= -2 || type_mod >= 51 {
                continue;
            }

            let max_level = col_max_level.map_or(20, |idx| parse_cell_i32(&cells, idx, 20));
            let max_expand_level = col_max_expand_level
                .map_or(max_level, |idx| parse_cell_i32(&cells, idx, max_level));
            let id_u16 = id as u16;
            skills.insert(
                id_u16,
                SkillDef {
                    id: id_u16,
                    skill_type,
                    max_level,
                    max_expand_level,
                },
            );
        }

        Self { skills }
    }

    pub fn insert(&mut self, skill: SkillDef) {
        self.skills.insert(skill.id, skill);
    }

    #[must_use]
    pub fn get(&self, id: u16) -> Option<&SkillDef> {
        self.skills.get(&id)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.skills.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }

    /// Replicates `KSkillManager::GetSkill(skill_id, skill_level, bIsLifeSkill=0, -1) != NULL`
    /// (`VA 0x0046d118..0x0046d158`): requires a loaded skill with `1 <= skill_level <= MaxExpandLevel`.
    #[must_use]
    pub fn is_valid_skill_level(&self, skill_id: u16, skill_level: u8) -> bool {
        if skill_id == 0 || skill_level == 0 {
            return false;
        }
        self.skills
            .get(&skill_id)
            .is_some_and(|def| i32::from(skill_level) <= def.max_expand_level)
    }
}

fn parse_cell_i32(cells: &[&[u8]], idx: usize, default: i32) -> i32 {
    let Some(raw) = cells.get(idx) else {
        return default;
    };
    let s = String::from_utf8_lossy(raw);
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return default;
    }
    trimmed.parse::<i32>().unwrap_or(default)
}

#[inline]
fn trim_cr(bytes: &[u8]) -> &[u8] {
    if let Some(&b'\r') = bytes.last() {
        &bytes[..bytes.len() - 1]
    } else {
        bytes
    }
}

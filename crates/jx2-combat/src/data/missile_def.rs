use std::collections::HashMap;

use jx2_vfs::VirtualFileSystem;

use crate::error::CombatError;

const MISSLES_TXT_WIN: &str = "\\settings\\skill\\missles.txt";
const MISSLES_TXT_UNIX: &str = "settings/skill/missles.txt";
const MISSLE_RES_TXT_WIN: &str = "\\settings\\skill\\missle_res.txt";
const MISSLE_RES_TXT_UNIX: &str = "settings/skill/missle_res.txt";

/// Canonical missile definition row parsed from `\settings\skill\missles.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissileDef {
    pub id: u16,
    pub name_raw: Vec<u8>,
    pub missile_type: i32,
    pub lifetime: i32,
    pub height: i32,
    pub speed: i32,
    pub z_speed: i32,
    pub z_acceleration: i32,
    pub collid_range_w: i32,
    pub collid_range_h: i32,
    pub damage_range_w: i32,
    pub damage_range_h: i32,
    pub param1: i32,
    pub param2: i32,
    pub auto_explode: i32,
    pub move_kind: i32,
    pub damage_num_limit: i32,
}

/// Presentation resource row parsed from `\settings\skill\missle_res.txt`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MissileResDef {
    pub id: u16,
    pub fly_sfx_raw: Vec<u8>,
    pub collision_sfx_raw: Vec<u8>,
    pub vanish_sfx_raw: Vec<u8>,
    pub fly_sound_raw: Vec<u8>,
    pub collision_sound_raw: Vec<u8>,
    pub vanish_sound_raw: Vec<u8>,
    pub blur_num: i32,
    pub blur_interval: i32,
    pub light_radius: i32,
    pub light_color_raw: Vec<u8>,
}

/// Loads missile definitions and their independently indexed presentation resources. Legacy anchor: 0x0046ad30.
#[derive(Debug, Clone, Default)]
pub struct MissileTable {
    defs: HashMap<u16, MissileDef>,
    resources: HashMap<u16, MissileResDef>,
}

struct DefHeaderColumns {
    id: usize,
    name: Option<usize>,
    missile_type: Option<usize>,
    lifetime: Option<usize>,
    height: Option<usize>,
    speed: Option<usize>,
    z_speed: Option<usize>,
    z_acceleration: Option<usize>,
    collid_range_w: Option<usize>,
    collid_range_h: Option<usize>,
    damage_range_w: Option<usize>,
    damage_range_h: Option<usize>,
    param1: Option<usize>,
    param2: Option<usize>,
    auto_explode: Option<usize>,
    move_kind: Option<usize>,
    damage_num_limit: Option<usize>,
}

impl DefHeaderColumns {
    fn from_header_line(header_line: &[u8]) -> Option<Self> {
        let mut id = None;
        let mut name = None;
        let mut missile_type = None;
        let mut lifetime = None;
        let mut height = None;
        let mut speed = None;
        let mut z_speed = None;
        let mut z_acceleration = None;
        let mut collid_range_w = None;
        let mut collid_range_h = None;
        let mut damage_range_w = None;
        let mut damage_range_h = None;
        let mut param1 = None;
        let mut param2 = None;
        let mut auto_explode = None;
        let mut move_kind = None;
        let mut damage_num_limit = None;

        for (idx, cell) in header_line.split(|&b| b == b'\t').enumerate() {
            let col = String::from_utf8_lossy(cell);
            match col.trim() {
                "ID" => id = Some(idx),
                "Name" => name = Some(idx),
                "Type" => missile_type = Some(idx),
                "LifeTime" => lifetime = Some(idx),
                "Height" => height = Some(idx),
                "Speed" => speed = Some(idx),
                "ZSpeed" => z_speed = Some(idx),
                "ZAcceleration" => z_acceleration = Some(idx),
                "CollidRangeW" => collid_range_w = Some(idx),
                "CollidRangeH" => collid_range_h = Some(idx),
                "DamageRangeW" => damage_range_w = Some(idx),
                "DamageRangeH" => damage_range_h = Some(idx),
                "Param1" => param1 = Some(idx),
                "Param2" => param2 = Some(idx),
                "AutoExplode" => auto_explode = Some(idx),
                "MoveKind" => move_kind = Some(idx),
                "DamageNumLimit" => damage_num_limit = Some(idx),
                _ => {}
            }
        }

        Some(Self {
            id: id?,
            name,
            missile_type,
            lifetime,
            height,
            speed,
            z_speed,
            z_acceleration,
            collid_range_w,
            collid_range_h,
            damage_range_w,
            damage_range_h,
            param1,
            param2,
            auto_explode,
            move_kind,
            damage_num_limit,
        })
    }
}

struct ResHeaderColumns {
    id: usize,
    fly_sfx: Option<usize>,
    collision_sfx: Option<usize>,
    vanish_sfx: Option<usize>,
    fly_sound: Option<usize>,
    collision_sound: Option<usize>,
    vanish_sound: Option<usize>,
    blur_num: Option<usize>,
    blur_interval: Option<usize>,
    light_radius: Option<usize>,
    light_color: Option<usize>,
}

impl ResHeaderColumns {
    fn from_header_line(header_line: &[u8]) -> Option<Self> {
        let mut id = None;
        let mut fly_sfx = None;
        let mut collision_sfx = None;
        let mut vanish_sfx = None;
        let mut fly_sound = None;
        let mut collision_sound = None;
        let mut vanish_sound = None;
        let mut blur_num = None;
        let mut blur_interval = None;
        let mut light_radius = None;
        let mut light_color = None;

        for (idx, cell) in header_line.split(|&b| b == b'\t').enumerate() {
            let col = String::from_utf8_lossy(cell);
            match col.trim() {
                "ID" => id = Some(idx),
                "FlySFX" => fly_sfx = Some(idx),
                "CollisionSFX" => collision_sfx = Some(idx),
                "VanishSFX" => vanish_sfx = Some(idx),
                "FlySound" => fly_sound = Some(idx),
                "CollisionSound" => collision_sound = Some(idx),
                "VanishSound" => vanish_sound = Some(idx),
                "BlurNum" => blur_num = Some(idx),
                "BlurInterval" => blur_interval = Some(idx),
                "LightRadius" => light_radius = Some(idx),
                "LightColor" => light_color = Some(idx),
                _ => {}
            }
        }

        Some(Self {
            id: id?,
            fly_sfx,
            collision_sfx,
            vanish_sfx,
            fly_sound,
            collision_sound,
            vanish_sound,
            blur_num,
            blur_interval,
            light_radius,
            light_color,
        })
    }
}

impl MissileTable {
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Loads `\settings\skill\missles.txt` and `\settings\skill\missle_res.txt` from `vfs`.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Result<Self, CombatError> {
        let def_bytes = vfs
            .read_file(MISSLES_TXT_WIN)
            .or_else(|_| vfs.read_file(MISSLES_TXT_UNIX))?;
        let res_bytes = vfs
            .read_file(MISSLE_RES_TXT_WIN)
            .or_else(|_| vfs.read_file(MISSLE_RES_TXT_UNIX))?;
        Self::parse(&def_bytes, &res_bytes)
    }

    /// Parses both `missles.txt` and `missle_res.txt` byte payloads.
    pub fn parse(defs_bytes: &[u8], res_bytes: &[u8]) -> Result<Self, CombatError> {
        let defs = Self::parse_defs(defs_bytes)?;
        let resources = Self::parse_resources(res_bytes)?;
        Ok(Self { defs, resources })
    }

    /// Parses `\settings\skill\missles.txt`; valid IDs are `1..=65535`, last duplicate row wins.
    pub fn parse_defs(bytes: &[u8]) -> Result<HashMap<u16, MissileDef>, CombatError> {
        let mut lines = bytes.split(|&b| b == b'\n');
        let Some(header_line) = lines.find_map(|raw| {
            let trimmed = trim_cr(raw);
            (!trimmed.is_empty()).then_some(trimmed)
        }) else {
            return Err(CombatError::MalformedMissileTable {
                reason: "missing missles.txt header".to_string(),
            });
        };

        let Some(cols) = DefHeaderColumns::from_header_line(header_line) else {
            return Err(CombatError::MalformedMissileTable {
                reason: "missles.txt header missing ID column".to_string(),
            });
        };

        let mut defs = HashMap::new();

        for (row_idx, raw) in lines.enumerate() {
            let line = trim_cr(raw);
            if line.is_empty() {
                continue;
            }
            let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
            let raw_id = parse_cell_i32(&cells, cols.id, -1);
            let id = parse_valid_id(raw_id, "missles.txt", row_idx + 2)?;

            let def = MissileDef {
                id,
                name_raw: read_raw_cell(&cells, cols.name),
                missile_type: read_i32_cell(&cells, cols.missile_type, 0),
                lifetime: read_i32_cell(&cells, cols.lifetime, 0),
                height: read_i32_cell(&cells, cols.height, 0),
                speed: read_i32_cell(&cells, cols.speed, 0),
                z_speed: read_i32_cell(&cells, cols.z_speed, 0),
                z_acceleration: read_i32_cell(&cells, cols.z_acceleration, 0),
                collid_range_w: read_i32_cell(&cells, cols.collid_range_w, 0),
                collid_range_h: read_i32_cell(&cells, cols.collid_range_h, 0),
                damage_range_w: read_i32_cell(&cells, cols.damage_range_w, 0),
                damage_range_h: read_i32_cell(&cells, cols.damage_range_h, 0),
                param1: read_i32_cell(&cells, cols.param1, 0),
                param2: read_i32_cell(&cells, cols.param2, 0),
                auto_explode: read_i32_cell(&cells, cols.auto_explode, 0),
                move_kind: read_i32_cell(&cells, cols.move_kind, 0),
                damage_num_limit: read_i32_cell(&cells, cols.damage_num_limit, -1),
            };
            defs.insert(id, def);
        }

        Ok(defs)
    }

    /// Parses `\settings\skill\missle_res.txt`; rows with IDs outside `1..=65535` are skipped, first duplicate row wins.
    pub fn parse_resources(bytes: &[u8]) -> Result<HashMap<u16, MissileResDef>, CombatError> {
        let mut lines = bytes.split(|&b| b == b'\n');
        let Some(header_line) = lines.find_map(|raw| {
            let trimmed = trim_cr(raw);
            (!trimmed.is_empty()).then_some(trimmed)
        }) else {
            return Err(CombatError::MalformedMissileTable {
                reason: "missing missle_res.txt header".to_string(),
            });
        };

        let Some(cols) = ResHeaderColumns::from_header_line(header_line) else {
            return Err(CombatError::MalformedMissileTable {
                reason: "missle_res.txt header missing ID column".to_string(),
            });
        };

        let mut resources = HashMap::new();

        for raw in lines {
            let line = trim_cr(raw);
            if line.is_empty() {
                continue;
            }
            let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
            let raw_id = parse_cell_i32(&cells, cols.id, -1);
            let Some(id) = try_parse_valid_id(raw_id) else {
                continue;
            };

            resources.entry(id).or_insert_with(|| MissileResDef {
                id,
                fly_sfx_raw: read_raw_cell(&cells, cols.fly_sfx),
                collision_sfx_raw: read_raw_cell(&cells, cols.collision_sfx),
                vanish_sfx_raw: read_raw_cell(&cells, cols.vanish_sfx),
                fly_sound_raw: read_raw_cell(&cells, cols.fly_sound),
                collision_sound_raw: read_raw_cell(&cells, cols.collision_sound),
                vanish_sound_raw: read_raw_cell(&cells, cols.vanish_sound),
                blur_num: read_i32_cell(&cells, cols.blur_num, 0),
                blur_interval: read_i32_cell(&cells, cols.blur_interval, 0),
                light_radius: read_i32_cell(&cells, cols.light_radius, 0),
                light_color_raw: read_raw_cell(&cells, cols.light_color),
            });
        }

        Ok(resources)
    }

    #[must_use]
    pub fn get_def(&self, id: u16) -> Option<&MissileDef> {
        self.defs.get(&id)
    }

    #[must_use]
    pub fn get_res(&self, id: u16) -> Option<&MissileResDef> {
        self.resources.get(&id)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.defs.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }

    #[must_use]
    pub fn res_len(&self) -> usize {
        self.resources.len()
    }
}

fn try_parse_valid_id(raw_id: i32) -> Option<u16> {
    (1..=65535).contains(&raw_id).then_some(raw_id as u16)
}

fn parse_valid_id(raw_id: i32, table_name: &str, line_number: usize) -> Result<u16, CombatError> {
    try_parse_valid_id(raw_id).ok_or_else(|| CombatError::MalformedMissileTable {
        reason: format!("invalid ID {raw_id} in {table_name} at line {line_number}"),
    })
}

fn read_raw_cell(cells: &[&[u8]], col: Option<usize>) -> Vec<u8> {
    col.and_then(|idx| cells.get(idx).copied())
        .map(|raw| trim_ascii_whitespace(raw).to_vec())
        .unwrap_or_default()
}

fn read_i32_cell(cells: &[&[u8]], col: Option<usize>, default: i32) -> i32 {
    col.map_or(default, |idx| parse_cell_i32(cells, idx, default))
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

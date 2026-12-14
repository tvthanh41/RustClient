//! Map data parsers for `map_list.ini`, world descriptors (`.wor`), and binary region files (`Region_C.dat` / `Region_S.dat`).
//!
//! Reconstructs the exact binary data parsing routines of Kingsoft JX2 (2021):
//! - `\maps\map_list.ini` (`KSubWorld::LoadMap` at `VA 0x006da5a6..0x006dad9a`)
//! - `\maps\<map_folder>.wor` (`VA 0x006da6b6..0x006da920`)
//! - `\maps\<map_folder>\v_%03d\%03d_Region_C.dat` & `Region_S.dat` (`KRegion::Load` at `VA 0x006cdf44..0x006ce670`)

use crate::atlas::TileAtlasKey;
use crate::coords::RegionCoord;
use crate::error::RenderError;
use std::collections::BTreeMap;

/// Individual map entry in `\maps\map_list.ini`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapListEntry {
    /// Numerical Map ID (e.g. 100 for Tuyền Châu).
    pub id: u32,
    /// Raw GBK directory bytes (e.g. `江南区\泉州` in GBK).
    ///
    /// Preserved as raw bytes to ensure 100% hash matching in `jx2_vfs`.
    pub folder_raw_bytes: Vec<u8>,
    /// Decoded UTF-8 map name from TCVN3 (e.g. "Tuyền Châu" from `TuyÒn Ch©u`).
    pub name_utf8: String,
    /// Optional Area ID (from `<id>_Area=`).
    pub area: Option<i32>,
    /// Optional Map Position coordinates (from `<id>_MapPos=x,y`).
    pub map_pos: Option<(i32, i32)>,
}

impl MapListEntry {
    /// Constructs the VFS virtual path bytes for the world descriptor file:
    /// `\maps\<folder_raw_bytes>.wor`.
    pub fn wor_file_path_bytes(&self) -> Vec<u8> {
        let mut path = Vec::with_capacity(16 + self.folder_raw_bytes.len());
        path.extend_from_slice(b"\\maps\\");
        path.extend_from_slice(&self.folder_raw_bytes);
        path.extend_from_slice(b".wor");
        path
    }

    /// Constructs the VFS virtual path bytes for `\maps\<folder_raw_bytes>.ini`.
    pub fn ini_file_path_bytes(&self) -> Vec<u8> {
        let mut path = Vec::with_capacity(16 + self.folder_raw_bytes.len());
        path.extend_from_slice(b"\\maps\\");
        path.extend_from_slice(&self.folder_raw_bytes);
        path.extend_from_slice(b".ini");
        path
    }

    /// Constructs the VFS virtual path bytes for a Client Region file:
    /// `\maps\<folder_raw_bytes>\v_{ry:03}\{rx:03}_Region_C.dat`.
    pub fn region_c_path_bytes(&self, rx: i32, ry: i32) -> Vec<u8> {
        let mut path = Vec::with_capacity(32 + self.folder_raw_bytes.len());
        path.extend_from_slice(b"\\maps\\");
        path.extend_from_slice(&self.folder_raw_bytes);
        let sub = format!("\\v_{:03}\\{:03}_Region_C.dat", ry, rx);
        path.extend_from_slice(sub.as_bytes());
        path
    }

    /// Constructs the VFS virtual path bytes for a Server Region file:
    /// `\maps\<folder_raw_bytes>\v_{ry:03}\{rx:03}_Region_S.dat`.
    pub fn region_s_path_bytes(&self, rx: i32, ry: i32) -> Vec<u8> {
        let mut path = Vec::with_capacity(32 + self.folder_raw_bytes.len());
        path.extend_from_slice(b"\\maps\\");
        path.extend_from_slice(&self.folder_raw_bytes);
        let sub = format!("\\v_{:03}\\{:03}_Region_S.dat", ry, rx);
        path.extend_from_slice(sub.as_bytes());
        path
    }
}

/// Collection of all map definitions parsed from `\maps\map_list.ini`.
#[derive(Debug, Clone, Default)]
pub struct MapList {
    /// World Map overview image path (from `WorldMapImage=`).
    pub world_map_image_bytes: Option<Vec<u8>>,
    /// Map entries keyed by numerical Map ID.
    pub entries: BTreeMap<u32, MapListEntry>,
}

impl MapList {
    /// Parses `\maps\map_list.ini` from raw bytes.
    ///
    /// Preserves raw GBK path bytes while decoding TCVN3 name strings to UTF-8.
    pub fn parse(raw_bytes: &[u8]) -> Result<Self, RenderError> {
        let mut map_list = Self::default();
        let mut in_list_section = false;

        // Split into lines by \n, strip \r
        for raw_line in raw_bytes.split(|&b| b == b'\n') {
            let line = trim_bytes(raw_line);
            if line.is_empty() || line.starts_with(b";") || line.starts_with(b"//") {
                continue;
            }

            // Check Section Header [Section]
            if line.starts_with(b"[") {
                if let Some(close_idx) = line.iter().position(|&b| b == b']') {
                    let section_name = trim_bytes(&line[1..close_idx]);
                    in_list_section = section_name.eq_ignore_ascii_case(b"List");
                }
                continue;
            }

            if !in_list_section {
                continue;
            }

            // Key = Value
            let eq_pos = match line.iter().position(|&b| b == b'=') {
                Some(pos) => pos,
                None => continue,
            };

            let key = trim_bytes(&line[..eq_pos]);
            let val = trim_bytes(&line[eq_pos + 1..]);

            if key.eq_ignore_ascii_case(b"WorldMapImage") {
                map_list.world_map_image_bytes = Some(val.to_vec());
                continue;
            }

            // Key patterns:
            // 1. <id> (e.g. "100") -> folder_raw_bytes
            // 2. <id>_name (e.g. "100_name") -> name_utf8
            // 3. <id>_Area (e.g. "100_Area") -> area
            // 4. <id>_MapPos (e.g. "100_MapPos") -> map_pos
            if let Ok(key_str) = std::str::from_utf8(key) {
                if let Ok(id) = key_str.parse::<u32>() {
                    let entry = map_list.entries.entry(id).or_insert_with(|| MapListEntry {
                        id,
                        folder_raw_bytes: Vec::new(),
                        name_utf8: String::new(),
                        area: None,
                        map_pos: None,
                    });
                    entry.folder_raw_bytes = val.to_vec();
                } else if let Some(prefix) = key_str.strip_suffix("_name") {
                    if let Ok(id) = prefix.parse::<u32>() {
                        let entry = map_list.entries.entry(id).or_insert_with(|| MapListEntry {
                            id,
                            folder_raw_bytes: Vec::new(),
                            name_utf8: String::new(),
                            area: None,
                            map_pos: None,
                        });
                        entry.name_utf8 = jx2_data::tcvn3_to_utf8(val);
                    }
                } else if let Some(prefix) = key_str.strip_suffix("_Area") {
                    if let Ok(id) = prefix.parse::<u32>() {
                        if let Ok(val_str) = std::str::from_utf8(val) {
                            if let Ok(area_val) = val_str.trim().parse::<i32>() {
                                let entry =
                                    map_list.entries.entry(id).or_insert_with(|| MapListEntry {
                                        id,
                                        folder_raw_bytes: Vec::new(),
                                        name_utf8: String::new(),
                                        area: None,
                                        map_pos: None,
                                    });
                                entry.area = Some(area_val);
                            }
                        }
                    }
                } else if let Some(prefix) = key_str.strip_suffix("_MapPos") {
                    if let Ok(id) = prefix.parse::<u32>() {
                        if let Ok(val_str) = std::str::from_utf8(val) {
                            let parts: Vec<&str> = val_str.split(',').collect();
                            if parts.len() >= 2 {
                                if let (Ok(x), Ok(y)) = (
                                    parts[0].trim().parse::<i32>(),
                                    parts[1].trim().parse::<i32>(),
                                ) {
                                    let entry = map_list.entries.entry(id).or_insert_with(|| {
                                        MapListEntry {
                                            id,
                                            folder_raw_bytes: Vec::new(),
                                            name_utf8: String::new(),
                                            area: None,
                                            map_pos: None,
                                        }
                                    });
                                    entry.map_pos = Some((x, y));
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(map_list)
    }

    /// Finds a map definition by its numerical Map ID.
    #[inline]
    pub fn get(&self, id: u32) -> Option<&MapListEntry> {
        self.entries.get(&id)
    }

    /// Total number of maps defined in the list.
    #[inline]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no maps are loaded.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// World descriptor configuration parsed from `\maps\<map_folder>.wor`.
#[derive(Debug, Clone, PartialEq)]
pub struct WorFile {
    /// Left region bound.
    pub rect_left: i32,
    /// Top region bound.
    pub rect_top: i32,
    /// Right region bound (inclusive).
    pub rect_right: i32,
    /// Bottom region bound (inclusive).
    pub rect_bottom: i32,
    /// Whether the map is an indoor environment (`1` = indoor, `0` = outdoor).
    pub is_indoor: bool,
    /// Ambient light color `[R, G, B, A]`.
    pub ambient_color: [u8; 4],
    /// Wind speed vector `[fx, fy, fz]`.
    pub wind_speed: [f32; 3],
}

impl WorFile {
    /// Parses a `.wor` file from raw byte slice.
    pub fn parse(raw_bytes: &[u8]) -> Result<Self, RenderError> {
        let mut rect_left = 0;
        let mut rect_top = 0;
        let mut rect_right = 0;
        let mut rect_bottom = 0;
        let mut is_indoor = false;
        let mut ambient_color = [255, 255, 255, 255];
        let mut wind_speed = [0.0f32, 0.0f32, 0.0f32];
        let mut in_main_section = false;

        for raw_line in raw_bytes.split(|&b| b == b'\n') {
            let line = trim_bytes(raw_line);
            if line.is_empty() || line.starts_with(b";") || line.starts_with(b"//") {
                continue;
            }

            if line.starts_with(b"[") {
                if let Some(close_idx) = line.iter().position(|&b| b == b']') {
                    let section = trim_bytes(&line[1..close_idx]);
                    in_main_section = section.eq_ignore_ascii_case(b"MAIN");
                }
                continue;
            }

            if !in_main_section {
                continue;
            }

            let eq_pos = match line.iter().position(|&b| b == b'=') {
                Some(pos) => pos,
                None => continue,
            };

            let key = trim_bytes(&line[..eq_pos]);
            let val = trim_bytes(&line[eq_pos + 1..]);

            if key.eq_ignore_ascii_case(b"rect") {
                if let Ok(val_str) = std::str::from_utf8(val) {
                    let parts: Vec<&str> = val_str.split(',').collect();
                    if parts.len() >= 4 {
                        rect_left = parts[0].trim().parse().unwrap_or(0);
                        rect_top = parts[1].trim().parse().unwrap_or(0);
                        rect_right = parts[2].trim().parse().unwrap_or(0);
                        rect_bottom = parts[3].trim().parse().unwrap_or(0);
                    }
                }
            } else if key.eq_ignore_ascii_case(b"IsInDoor") {
                if let Ok(val_str) = std::str::from_utf8(val) {
                    let n: i32 = val_str.trim().parse().unwrap_or(0);
                    is_indoor = n != 0;
                }
            } else if key.eq_ignore_ascii_case(b"color") {
                if let Ok(val_str) = std::str::from_utf8(val) {
                    let parts: Vec<&str> = val_str.split(',').collect();
                    if parts.len() >= 4 {
                        let r: u8 = parts[0].trim().parse().unwrap_or(255);
                        let g: u8 = parts[1].trim().parse().unwrap_or(255);
                        let b: u8 = parts[2].trim().parse().unwrap_or(255);
                        let a: u8 = parts[3].trim().parse().unwrap_or(255);
                        ambient_color = [r, g, b, a];
                    }
                }
            } else if key.eq_ignore_ascii_case(b"windspeed") {
                if let Ok(val_str) = std::str::from_utf8(val) {
                    let parts: Vec<&str> = val_str.split(',').collect();
                    if parts.len() >= 3 {
                        let x: f32 = parts[0].trim().parse().unwrap_or(0.0);
                        let y: f32 = parts[1].trim().parse().unwrap_or(0.0);
                        let z: f32 = parts[2].trim().parse().unwrap_or(0.0);
                        wind_speed = [x, y, z];
                    }
                }
            }
        }

        Ok(WorFile {
            rect_left,
            rect_top,
            rect_right,
            rect_bottom,
            is_indoor,
            ambient_color,
            wind_speed,
        })
    }

    /// Region width in number of regions: `(rect_right - rect_left + 1)`.
    #[inline]
    pub fn region_width(&self) -> i32 {
        self.rect_right - self.rect_left + 1
    }

    /// Region height in number of regions: `(rect_bottom - rect_top + 1)`.
    #[inline]
    pub fn region_height(&self) -> i32 {
        self.rect_bottom - self.rect_top + 1
    }

    /// Total count of regions in this world.
    #[inline]
    pub fn total_regions(&self) -> usize {
        (self.region_width().max(0) as usize) * (self.region_height().max(0) as usize)
    }

    /// Checks whether a given region coordinate lies within the world boundary.
    #[inline]
    pub fn contains_region(&self, coord: RegionCoord) -> bool {
        coord.rx >= self.rect_left
            && coord.rx <= self.rect_right
            && coord.ry >= self.rect_top
            && coord.ry <= self.rect_bottom
    }
}

fn parse_atoi_prefix(bytes: &[u8]) -> Option<i32> {
    let s = trim_bytes(bytes);
    if s.is_empty() {
        return None;
    }
    let sign_len = usize::from(matches!(s[0], b'+' | b'-'));
    let mut idx = sign_len;
    while idx < s.len() && s[idx].is_ascii_digit() {
        idx += 1;
    }
    if idx == sign_len {
        return None;
    }
    std::str::from_utf8(&s[..idx]).ok()?.parse::<i32>().ok()
}

/// Parses `[Main] MapLTRegionIndex=lt_rx,lt_ry` from `\maps\<folder>.ini`.
/// Legacy anchor: `z_unpacked.exe 0x005dc0bc..0x005dc1b2` (`KIniFile::GetInteger2`).
/// See docs/evidence/minimap-origin-mapltregionindex-and-bounds.md.
pub fn parse_map_lt_region_index(raw_bytes: &[u8]) -> Option<(i32, i32)> {
    let mut in_main = false;
    for raw_line in raw_bytes.split(|&b| b == b'\n') {
        let line = trim_bytes(raw_line);
        if line.is_empty() || line.starts_with(b";") || line.starts_with(b"//") {
            continue;
        }
        if line.starts_with(b"[") {
            if let Some(close) = line.iter().position(|&b| b == b']') {
                in_main = trim_bytes(&line[1..close]).eq_ignore_ascii_case(b"Main");
            }
            continue;
        }
        if !in_main {
            continue;
        }
        let Some(eq_pos) = line.iter().position(|&b| b == b'=') else {
            continue;
        };
        if !trim_bytes(&line[..eq_pos]).eq_ignore_ascii_case(b"MapLTRegionIndex") {
            continue;
        }
        let mut parts = line[eq_pos + 1..].split(|&b| b == b',');
        let lt_rx = parse_atoi_prefix(parts.next()?)?;
        if lt_rx == -1 {
            return None;
        }
        let lt_ry = parse_atoi_prefix(parts.next()?)?;
        return Some((lt_rx, lt_ry));
    }
    None
}

/// Sub-cell diagonal geometry (`nKind = (raw >> 4) & 0x0F`, `z_unpacked.exe` `VA 0x005e1598`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObstacleShape {
    Full,
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

impl ObstacleShape {
    /// Decodes `(raw >> 4) & 0x0F` (`VA 0x005e1598`); values `>= 6` fail closed to `Full`.
    #[inline]
    pub const fn from_raw(raw: i32) -> Self {
        match (raw >> 4) & 0x0F {
            0 | 1 => Self::Full,
            2 => Self::LeftTop,
            3 => Self::RightTop,
            4 => Self::LeftBottom,
            5 => Self::RightBottom,
            _ => Self::Full,
        }
    }

    /// Returns `true` if sub-cell pixel `(off_x, off_y)` in `0..=31` is blocked (`VA 0x005e1540..0x005e1598`).
    #[inline]
    pub const fn blocks_subcell(self, off_x: i32, off_y: i32) -> bool {
        match self {
            Self::Full => true,
            Self::LeftTop => off_x + off_y <= 32,
            Self::RightTop => off_x >= off_y,
            Self::LeftBottom => off_x <= off_y,
            Self::RightBottom => off_x + off_y >= 32,
        }
    }
}

/// Cell passage rules (`nType = raw & 0x0F`, `VA 0x005e14a0`, `0x004a45d7`, `0x005e8c08..0x005e8c12`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObstacleKind {
    None,
    Normal,
    Fly,
    Jump,
    JumpFly,
    Monster,
    Other(i32),
}

impl ObstacleKind {
    /// Decodes low nibble `val & 0x0F` (`VA 0x005e14a0`).
    #[inline]
    pub const fn from_raw(val: i32) -> Self {
        match val & 0x0F {
            0 => Self::None,
            1 => Self::Normal,
            2 => Self::Fly,
            3 => Self::Jump,
            4 => Self::JumpFly,
            5 => Self::Monster,
            other => Self::Other(other),
        }
    }

    /// Encodes back to low-nibble `nType` (`0..=15`).
    #[inline]
    pub const fn to_n_type(&self) -> u8 {
        match *self {
            Self::None => 0,
            Self::Normal => 1,
            Self::Fly => 2,
            Self::Jump => 3,
            Self::JumpFly => 4,
            Self::Monster => 5,
            Self::Other(v) => (v & 0x0F) as u8,
        }
    }

    /// Walkable only when `None` (`nType == 0`).
    #[inline]
    pub const fn is_walkable(&self) -> bool {
        matches!(self, Self::None)
    }

    /// Jumpable unless `Normal` or unknown (`VA 0x004a45d7`: `cmp 1`).
    #[inline]
    pub const fn is_jumpable(&self) -> bool {
        matches!(
            self,
            Self::None | Self::Fly | Self::Jump | Self::JumpFly | Self::Monster
        )
    }

    /// Projectile-passable unless `Normal`, `Jump`, or unknown (`VA 0x005e8c08..0x005e8c12`: `cmp 1`/`cmp 3`).
    #[inline]
    pub const fn is_projectile_passable(&self) -> bool {
        matches!(self, Self::None | Self::Fly | Self::JumpFly | Self::Monster)
    }
}

/// Evaluates `ObstacleKind` + `ObstacleShape` at sub-cell `(off_x, off_y)` in `0..=31` (`VA 0x005e14a0..0x005e1598`).
#[inline]
pub const fn decode_raw_obstacle_at_subcell(raw: i32, off_x: i32, off_y: i32) -> ObstacleKind {
    let kind = ObstacleKind::from_raw(raw);
    if matches!(kind, ObstacleKind::None) {
        return ObstacleKind::None;
    }
    if ObstacleShape::from_raw(raw).blocks_subcell(off_x, off_y) {
        kind
    } else {
        ObstacleKind::None
    }
}

/// Trap trigger cell definition in Section 1 (`VA 0x006ce362`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TrapCell {
    /// Horizontal cell index `[0..15]`.
    pub cell_x: u8,
    /// Vertical cell index `[0..31]`.
    pub cell_y: u8,
    /// Width of trap trigger span along X axis.
    pub width: u8,
    /// Server/Client script trigger ID.
    pub script_id: u32,
}

/// 8x8 Ground tile reference in Section 4.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GroundTileRef {
    /// Horizontal tile coordinate within Region (`0, 2, 4, 6, 8, 10, 12, 14`).
    pub tile_x: u16,
    /// Vertical tile coordinate within Region (`0, 2, 4, 6, 8, 10, 12, 14`).
    pub tile_y: u16,
    /// Sprite frame index within the tile texture package.
    pub frame_index: u16,
    /// Raw GBK path bytes to the tile `.spr` file.
    pub spr_path_bytes: Vec<u8>,
    /// Precomputed atlas key derived from `spr_path_bytes` and `frame_index`.
    pub atlas_key: TileAtlasKey,
}

impl GroundTileRef {
    /// Constructs a ground tile reference with its precomputed `TileAtlasKey`.
    pub fn new(tile_x: u16, tile_y: u16, frame_index: u16, spr_path_bytes: Vec<u8>) -> Self {
        let atlas_key = TileAtlasKey::from_path_bytes(&spr_path_bytes, frame_index);
        Self {
            tile_x,
            tile_y,
            frame_index,
            spr_path_bytes,
            atlas_key,
        }
    }
}

/// Ground overlay object in Section 4 (flat surface stones, grass, pavement).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GroundObjectRef {
    /// World Map Pixel Space X position.
    pub world_mps_x: u32,
    /// World Map Pixel Space Y position.
    pub world_mps_y: u32,
    /// Raw GBK path bytes to the sprite file.
    pub spr_path_bytes: Vec<u8>,
    /// Sprite display width in pixels.
    pub width: u16,
    /// Sprite display height in pixels.
    pub height: u16,
    /// Sprite animation frame index.
    pub frame_index: u16,
    /// Rendering style flags.
    pub style: u16,
    /// Depth sort order modifier.
    pub sort_order: i16,
    /// Precomputed atlas key derived from `spr_path_bytes` and `frame_index`.
    pub atlas_key: TileAtlasKey,
}

/// Buildin 2.5D scene object in Section 5 (`KIpotBuildinObj`, 228 bytes per record: trees, houses, shops, walls).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BuildinObjectRef {
    /// Object kind / flags (`+0x00`, e.g., `0x3` for foliage/tree, `0x117` for sliced building wall).
    pub kind: u32,
    /// Top-left World MPS X position (`+0x04`).
    pub x1: i32,
    /// Top-left World MPS Y position (`+0x08`).
    pub y1: i32,
    /// Top-left World MPS Z elevation (`+0x0C`).
    pub z1: i32,
    /// Sprite display width in screen pixels (`+0x34`).
    pub width: u16,
    /// Sprite display height in screen pixels (`+0x36`).
    pub height: u16,
    /// Raw GBK path bytes to the `.spr` file (`+0x38..0xB8`).
    pub spr_path_bytes: Vec<u8>,
    /// Sprite frame index (`+0xBC`).
    pub frame_index: u16,
    /// Total sprite frames in set (`+0xBE`).
    pub frame_count: u16,
    /// Ground footprint sort anchor 1 X (`+0xC4`).
    pub sort_x1: i32,
    /// Ground footprint sort anchor 1 Y (`+0xC8`).
    pub sort_y1: i32,
    /// Ground footprint sort anchor 1 Z (`+0xCC`).
    pub sort_z1: i32,
    /// Ground footprint sort anchor 2 X (`+0xD0`).
    pub sort_x2: i32,
    /// Ground footprint sort anchor 2 Y (`+0xD4`).
    pub sort_y2: i32,
    /// Ground footprint sort anchor 2 Z (`+0xD8`).
    pub sort_z2: i32,
    /// Precomputed atlas key derived from `spr_path_bytes` and `frame_index`.
    pub atlas_key: TileAtlasKey,
}

impl BuildinObjectRef {
    /// Returns the projected ground-plane `WorldMpsCoord` for the top-left corner of this sprite.
    ///
    /// In Section 5 (`KIpotBuildinObj`), `z1` is projected onto `MPS_Y` via `((z1 * 887) >> 9)`
    /// before isometric 2:1 vertical foreshortening.
    #[inline]
    pub fn top_left_mps(&self) -> crate::coords::WorldMpsCoord {
        let projected_mps_y = self.y1 - ((self.z1 * 887) >> 9);
        crate::coords::WorldMpsCoord::new(self.x1, projected_mps_y, 0)
    }

    /// Representative World MPS Y coordinate for isometric back-to-front depth sorting.
    #[inline]
    pub fn sort_mps_y(&self) -> i32 {
        if self.sort_y2 != 0 && self.sort_y1 != 0 {
            (self.sort_y1 + self.sort_y2) / 2
        } else if self.sort_y1 != 0 {
            self.sort_y1
        } else {
            self.y1
        }
    }

    /// Representative World MPS X coordinate for isometric depth tie-breaking.
    #[inline]
    pub fn sort_mps_x(&self) -> i32 {
        if self.sort_x2 != 0 && self.sort_x1 != 0 {
            (self.sort_x1 + self.sort_x2) / 2
        } else if self.sort_x1 != 0 {
            self.sort_x1
        } else {
            self.x1
        }
    }
}

/// Comprehensive decoded data of a single `512 x 1024` MPS Region.
#[derive(Debug, Clone)]
pub struct RegionData {
    /// Owning region coordinate.
    pub coord: RegionCoord,
    /// True if the region is empty (file size <= 51 bytes or unpopulated).
    pub is_empty: bool,
    /// 16x32 Obstacle matrix from Section 0 (`m_Obstacle[16][32]`).
    pub obstacles: Box<[[i32; 32]; 16]>,
    /// Trap cells from Section 1.
    pub traps: Vec<TrapCell>,
    /// 8x8 Ground tiles from Section 4.
    pub ground_tiles: Vec<GroundTileRef>,
    /// Ground overlay objects from Section 4.
    pub ground_objects: Vec<GroundObjectRef>,
    /// Total count of buildin scene objects in Section 5.
    pub buildin_object_count: u32,
    /// Decoded buildin scene objects from Section 5 (trees, buildings, walls).
    pub buildin_objects: Vec<BuildinObjectRef>,
}

impl RegionData {
    /// Constructs an empty region with zero obstacles and no tiles/objects (`VA 0x006cdfdf`).
    pub fn empty(coord: RegionCoord) -> Self {
        Self {
            coord,
            is_empty: true,
            obstacles: Box::new([[0i32; 32]; 16]),
            traps: Vec::new(),
            ground_tiles: Vec::new(),
            ground_objects: Vec::new(),
            buildin_object_count: 0,
            buildin_objects: Vec::new(),
        }
    }

    /// Parses a Region binary file (`Region_C.dat` or `Region_S.dat`) from raw bytes.
    pub fn parse(coord: RegionCoord, bytes: &[u8]) -> Result<Self, RenderError> {
        // Empty region check: <= 51 bytes (0x33)
        if bytes.len() <= 51 {
            return Ok(Self::empty(coord));
        }

        let dw_max_count =
            u32::from_le_bytes(bytes[0..4].try_into().map_err(|_| {
                RenderError::InvalidRegionFormat("Failed reading dwMaxCount".into())
            })?) as usize;

        if dw_max_count == 0 {
            return Ok(Self::empty(coord));
        }

        let header_size = 4 + dw_max_count * 8;
        if bytes.len() < header_size {
            return Err(RenderError::InvalidRegionFormat(format!(
                "File size {} too small for header size {}",
                bytes.len(),
                header_size
            )));
        }

        // Parse section table
        struct SectionHeader {
            offset: usize,
            length: usize,
        }

        let mut sections = Vec::with_capacity(dw_max_count);
        for i in 0..dw_max_count {
            let base = 4 + i * 8;
            let data_offset =
                u32::from_le_bytes(bytes[base..base + 4].try_into().unwrap()) as usize;
            let data_length =
                u32::from_le_bytes(bytes[base + 4..base + 8].try_into().unwrap()) as usize;
            sections.push(SectionHeader {
                offset: header_size + data_offset,
                length: data_length,
            });
        }

        let mut obstacles = Box::new([[0i32; 32]; 16]);
        let mut traps = Vec::new();
        let mut ground_tiles = Vec::new();
        let mut ground_objects = Vec::new();
        let mut buildin_object_count = 0;
        let mut buildin_objects = Vec::new();

        // Section 0: Obstacle Matrix (16 x 32 cells = 512 entries * 4 bytes = 2048 bytes)
        if let Some(sec0) = sections.first() {
            if sec0.length > 0 {
                let sec_end = sec0.offset.checked_add(sec0.length).ok_or_else(|| {
                    RenderError::InvalidRegionFormat("Section 0 offset overflow".into())
                })?;
                if sec_end <= bytes.len() && sec0.length >= 2048 {
                    let sec_bytes = &bytes[sec0.offset..sec_end];
                    for x in 0..16 {
                        for y in 0..32 {
                            let idx = (x * 32 + y) * 4;
                            let val =
                                i32::from_le_bytes(sec_bytes[idx..idx + 4].try_into().unwrap());
                            obstacles[x][y] = val;
                        }
                    }
                }
            }
        }

        // Section 1: Trap Matrix
        if sections.len() > 1 {
            let sec1 = &sections[1];
            if sec1.length > 0 {
                let sec_end = sec1.offset.checked_add(sec1.length).ok_or_else(|| {
                    RenderError::InvalidRegionFormat("Section 1 offset overflow".into())
                })?;
                if sec_end <= bytes.len() && sec1.length >= 12 {
                    let sec_bytes = &bytes[sec1.offset..sec_end];
                    let trap_count =
                        u32::from_le_bytes(sec_bytes[0..4].try_into().unwrap()) as usize;
                    for i in 0..trap_count {
                        let rec_offset = 12 + i * 8;
                        if rec_offset + 8 <= sec_bytes.len() {
                            let cell_x = sec_bytes[rec_offset];
                            let cell_y = sec_bytes[rec_offset + 1];
                            let width = sec_bytes[rec_offset + 2];
                            let script_id = u32::from_le_bytes(
                                sec_bytes[rec_offset + 4..rec_offset + 8]
                                    .try_into()
                                    .unwrap(),
                            );
                            traps.push(TrapCell {
                                cell_x,
                                cell_y,
                                width,
                                script_id,
                            });
                        }
                    }
                }
            }
        }

        // Section 4: Ground Tiles 8x8 & Ground Objects (Client specific)
        if sections.len() > 4 {
            let sec4 = &sections[4];
            if sec4.length > 0 {
                let sec_end = sec4.offset.checked_add(sec4.length).ok_or_else(|| {
                    RenderError::InvalidRegionFormat("Section 4 offset overflow".into())
                })?;
                if sec_end <= bytes.len() && sec4.length >= 12 {
                    let sec_bytes = &bytes[sec4.offset..sec_end];
                    let num_ground_tiles =
                        u32::from_le_bytes(sec_bytes[0..4].try_into().unwrap()) as usize;
                    let num_ground_objs =
                        u32::from_le_bytes(sec_bytes[4..8].try_into().unwrap()) as usize;
                    let ground_objs_offset =
                        u32::from_le_bytes(sec_bytes[8..12].try_into().unwrap()) as usize;

                    // Parse Ground Tiles
                    let mut cursor = 12;
                    let tiles_end = ground_objs_offset.min(sec_bytes.len());
                    for _ in 0..num_ground_tiles {
                        if cursor + 8 > tiles_end {
                            break;
                        }
                        let tile_x =
                            u16::from_le_bytes(sec_bytes[cursor..cursor + 2].try_into().unwrap());
                        let tile_y = u16::from_le_bytes(
                            sec_bytes[cursor + 2..cursor + 4].try_into().unwrap(),
                        );
                        let frame_index = u16::from_le_bytes(
                            sec_bytes[cursor + 4..cursor + 6].try_into().unwrap(),
                        );
                        let path_len = u16::from_le_bytes(
                            sec_bytes[cursor + 6..cursor + 8].try_into().unwrap(),
                        ) as usize;
                        cursor += 8;

                        if cursor + path_len > tiles_end {
                            break;
                        }
                        let raw_path = &sec_bytes[cursor..cursor + path_len];
                        let spr_path = if raw_path.ends_with(b"\0") {
                            &raw_path[..raw_path.len() - 1]
                        } else {
                            raw_path
                        };

                        ground_tiles.push(GroundTileRef::new(
                            tile_x,
                            tile_y,
                            frame_index,
                            spr_path.to_vec(),
                        ));
                        cursor += path_len;
                    }

                    // Parse Ground Overlay Objects (fixed 146 bytes per record)
                    for obj_idx in 0..num_ground_objs {
                        let obj_start = ground_objs_offset + obj_idx * 146;
                        if obj_start + 146 <= sec_bytes.len() {
                            let world_mps_x = u32::from_le_bytes(
                                sec_bytes[obj_start..obj_start + 4].try_into().unwrap(),
                            );
                            let world_mps_y = u32::from_le_bytes(
                                sec_bytes[obj_start + 4..obj_start + 8].try_into().unwrap(),
                            );
                            let raw_buf = &sec_bytes[obj_start + 8..obj_start + 136];
                            let path_len = raw_buf
                                .iter()
                                .position(|&b| b == 0)
                                .unwrap_or(raw_buf.len());
                            let spr_path_bytes = raw_buf[..path_len].to_vec();

                            let width = u16::from_le_bytes(
                                sec_bytes[obj_start + 136..obj_start + 138]
                                    .try_into()
                                    .unwrap(),
                            );
                            let height = u16::from_le_bytes(
                                sec_bytes[obj_start + 138..obj_start + 140]
                                    .try_into()
                                    .unwrap(),
                            );
                            let frame_index = u16::from_le_bytes(
                                sec_bytes[obj_start + 140..obj_start + 142]
                                    .try_into()
                                    .unwrap(),
                            );
                            let style = u16::from_le_bytes(
                                sec_bytes[obj_start + 142..obj_start + 144]
                                    .try_into()
                                    .unwrap(),
                            );
                            let sort_order = i16::from_le_bytes(
                                sec_bytes[obj_start + 144..obj_start + 146]
                                    .try_into()
                                    .unwrap(),
                            );

                            let atlas_key =
                                TileAtlasKey::from_path_bytes(&spr_path_bytes, frame_index);
                            ground_objects.push(GroundObjectRef {
                                world_mps_x,
                                world_mps_y,
                                spr_path_bytes,
                                width,
                                height,
                                frame_index,
                                style,
                                sort_order,
                                atlas_key,
                            });
                        }
                    }
                }
            }
        }

        // Section 5: Buildin Scene Objects (16-byte header + count * 228 bytes)
        if sections.len() > 5 {
            let sec5 = &sections[5];
            if sec5.length >= 4 {
                let sec_end = sec5
                    .offset
                    .checked_add(sec5.length)
                    .unwrap_or(bytes.len())
                    .min(bytes.len());
                if sec5.offset + 4 <= sec_end {
                    let sec_bytes = &bytes[sec5.offset..sec_end];
                    buildin_object_count = u32::from_le_bytes(sec_bytes[0..4].try_into().unwrap());
                    if sec_bytes.len() >= 16 {
                        for obj_idx in 0..(buildin_object_count as usize) {
                            let rec_start = 16 + obj_idx * 228;
                            if rec_start + 228 > sec_bytes.len() {
                                break;
                            }
                            let rec = &sec_bytes[rec_start..rec_start + 228];
                            let kind = u32::from_le_bytes(rec[0..4].try_into().unwrap());
                            let x1 = i32::from_le_bytes(rec[4..8].try_into().unwrap());
                            let y1 = i32::from_le_bytes(rec[8..12].try_into().unwrap());
                            let z1 = i32::from_le_bytes(rec[12..16].try_into().unwrap());
                            let width = u16::from_le_bytes(rec[52..54].try_into().unwrap());
                            let height = u16::from_le_bytes(rec[54..56].try_into().unwrap());

                            let raw_path = &rec[56..184];
                            let path_len = raw_path
                                .iter()
                                .position(|&b| b == 0)
                                .unwrap_or(raw_path.len());
                            let spr_path_bytes = raw_path[..path_len].to_vec();

                            let frame_index = u16::from_le_bytes(rec[188..190].try_into().unwrap());
                            let frame_count = u16::from_le_bytes(rec[190..192].try_into().unwrap());

                            let sort_x1 = i32::from_le_bytes(rec[196..200].try_into().unwrap());
                            let sort_y1 = i32::from_le_bytes(rec[200..204].try_into().unwrap());
                            let sort_z1 = i32::from_le_bytes(rec[204..208].try_into().unwrap());
                            let sort_x2 = i32::from_le_bytes(rec[208..212].try_into().unwrap());
                            let sort_y2 = i32::from_le_bytes(rec[212..216].try_into().unwrap());
                            let sort_z2 = i32::from_le_bytes(rec[216..220].try_into().unwrap());

                            if !spr_path_bytes.is_empty() && width > 0 && height > 0 {
                                let atlas_key =
                                    TileAtlasKey::from_path_bytes(&spr_path_bytes, frame_index);
                                buildin_objects.push(BuildinObjectRef {
                                    kind,
                                    x1,
                                    y1,
                                    z1,
                                    width,
                                    height,
                                    spr_path_bytes,
                                    frame_index,
                                    frame_count,
                                    sort_x1,
                                    sort_y1,
                                    sort_z1,
                                    sort_x2,
                                    sort_y2,
                                    sort_z2,
                                    atlas_key,
                                });
                            }
                        }
                    }
                }
            }
        }

        Ok(Self {
            coord,
            is_empty: false,
            obstacles,
            traps,
            ground_tiles,
            ground_objects,
            buildin_object_count,
            buildin_objects,
        })
    }

    /// Queries the obstacle flag for a specific cell in `[0..16, 0..32]`.
    #[inline]
    pub fn get_obstacle(&self, cell_x: usize, cell_y: usize) -> ObstacleKind {
        if cell_x < 16 && cell_y < 32 {
            ObstacleKind::from_raw(self.obstacles[cell_x][cell_y])
        } else {
            ObstacleKind::Normal
        }
    }

    /// Queries the obstacle flag at a specific sub-cell `(off_x, off_y)` in `[0..=31]`.
    #[inline]
    pub fn get_obstacle_at_subcell(
        &self,
        cell_x: usize,
        cell_y: usize,
        off_x: i32,
        off_y: i32,
    ) -> ObstacleKind {
        if cell_x < 16 && cell_y < 32 {
            decode_raw_obstacle_at_subcell(self.obstacles[cell_x][cell_y], off_x, off_y)
        } else {
            ObstacleKind::Normal
        }
    }

    /// Queries the raw integer obstacle flag for a specific cell.
    #[inline]
    pub fn get_raw_obstacle(&self, cell_x: usize, cell_y: usize) -> i32 {
        if cell_x < 16 && cell_y < 32 {
            self.obstacles[cell_x][cell_y]
        } else {
            1 // Full block
        }
    }

    /// Finds any trap script ID triggered at cell `(cell_x, cell_y)`.
    pub fn get_trap(&self, cell_x: u8, cell_y: u8) -> Option<u32> {
        for trap in &self.traps {
            if trap.cell_y == cell_y
                && cell_x >= trap.cell_x
                && cell_x < trap.cell_x.saturating_add(trap.width)
            {
                return Some(trap.script_id);
            }
        }
        None
    }
}

/// Helper function to trim ASCII whitespace and CRLF from byte slices.
#[inline]
fn trim_bytes(mut bytes: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = bytes.split_first() {
        if first == b' ' || first == b'\t' || first == b'\r' || first == b'\n' {
            bytes = rest;
        } else {
            break;
        }
    }
    while let Some((&last, rest)) = bytes.split_last() {
        if last == b' ' || last == b'\t' || last == b'\r' || last == b'\n' {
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
    fn test_map_list_parse_synthetic() {
        let raw = b"[List]\nWorldMapImage=\\Spr\\Ui3\\map.jpg\n100=\xbd\xad\xc4\xcf\xc7\xf8\\\xc8\xaa\xd6\xdd\n100_name=Tuy\xd2n Ch\xa9u\n100_Area=10\n100_MapPos=500,600\n";
        let map_list = MapList::parse(raw).expect("parse map list");
        assert_eq!(map_list.len(), 1);

        let entry = map_list.get(100).expect("entry 100");
        assert_eq!(entry.id, 100);
        assert_eq!(
            entry.folder_raw_bytes,
            b"\xbd\xad\xc4\xcf\xc7\xf8\\\xc8\xaa\xd6\xdd"
        );
        assert_eq!(entry.name_utf8, "Tuyền Châu");
        assert_eq!(entry.area, Some(10));
        assert_eq!(entry.map_pos, Some((500, 600)));

        assert_eq!(
            entry.wor_file_path_bytes(),
            b"\\maps\\\xbd\xad\xc4\xcf\xc7\xf8\\\xc8\xaa\xd6\xdd.wor"
        );
        assert_eq!(
            entry.ini_file_path_bytes(),
            b"\\maps\\\xbd\xad\xc4\xcf\xc7\xf8\\\xc8\xaa\xd6\xdd.ini"
        );
        assert_eq!(
            entry.region_c_path_bytes(80, 85),
            b"\\maps\\\xbd\xad\xc4\xcf\xc7\xf8\\\xc8\xaa\xd6\xdd\\v_085\\080_Region_C.dat"
        );
    }

    #[test]
    fn test_wor_parse_synthetic() {
        let raw = b"[MAIN]\nrect=76,85,105,102\nIsInDoor=0\ncolor=255,255,255,255\nwindspeed=0.100000,0.020000,0.000000\n";
        let wor = WorFile::parse(raw).expect("parse wor");
        assert_eq!(wor.rect_left, 76);
        assert_eq!(wor.rect_top, 85);
        assert_eq!(wor.rect_right, 105);
        assert_eq!(wor.rect_bottom, 102);
        assert!(!wor.is_indoor);
        assert_eq!(wor.region_width(), 30);
        assert_eq!(wor.region_height(), 18);
        assert_eq!(wor.total_regions(), 540);
        assert!(wor.contains_region(RegionCoord::new(80, 85)));
        assert!(!wor.contains_region(RegionCoord::new(50, 85)));
    }

    #[test]
    fn test_region_data_empty() {
        let coord = RegionCoord::new(1, 1);
        let empty_short = RegionData::parse(coord, &[0u8; 30]).expect("parse short");
        assert!(empty_short.is_empty);
        assert_eq!(empty_short.get_obstacle(0, 0), ObstacleKind::None);
        assert_eq!(empty_short.get_obstacle(16, 0), ObstacleKind::Normal);
        assert_eq!(
            empty_short.get_obstacle_at_subcell(0, 0, 16, 16),
            ObstacleKind::None
        );
        assert_eq!(
            empty_short.get_obstacle_at_subcell(0, 32, 16, 16),
            ObstacleKind::Normal
        );
    }

    #[test]
    fn test_obstacle_kind_from_raw_and_to_n_type() {
        assert_eq!(ObstacleKind::from_raw(0x00), ObstacleKind::None);
        assert_eq!(ObstacleKind::from_raw(0x00).to_n_type(), 0);

        // 0x11..=0x54 low-nibble decoding
        assert_eq!(ObstacleKind::from_raw(0x11), ObstacleKind::Normal);
        assert_eq!(ObstacleKind::from_raw(0x21), ObstacleKind::Normal);
        assert_eq!(ObstacleKind::from_raw(0x12), ObstacleKind::Fly);
        assert_eq!(ObstacleKind::from_raw(0x52), ObstacleKind::Fly);
        assert_eq!(ObstacleKind::from_raw(0x13), ObstacleKind::Jump);
        assert_eq!(ObstacleKind::from_raw(0x14), ObstacleKind::JumpFly);
        assert_eq!(ObstacleKind::from_raw(0x54), ObstacleKind::JumpFly);
        assert_eq!(ObstacleKind::from_raw(0x05), ObstacleKind::Monster);
        assert_eq!(ObstacleKind::from_raw(0x16), ObstacleKind::Other(6));

        for raw in 0x11..=0x54 {
            let kind = ObstacleKind::from_raw(raw);
            assert_eq!(kind.to_n_type(), (raw & 0x0F) as u8);
        }
        assert_eq!(ObstacleKind::Jump.to_n_type(), 3);
        assert_eq!(ObstacleKind::Monster.to_n_type(), 5);
        assert_eq!(ObstacleKind::Other(6).to_n_type(), 6);
    }

    #[test]
    fn test_obstacle_kind_passage_matrix() {
        // (kind, walkable, jumpable, projectile_passable)
        let cases = [
            (ObstacleKind::None, true, true, true),
            (ObstacleKind::Normal, false, false, false),
            (ObstacleKind::Fly, false, true, true),
            (ObstacleKind::Jump, false, true, false),
            (ObstacleKind::JumpFly, false, true, true),
            (ObstacleKind::Monster, false, true, true),
            (ObstacleKind::Other(6), false, false, false),
        ];

        for (kind, walk, jump, proj) in cases {
            assert_eq!(kind.is_walkable(), walk, "is_walkable for {:?}", kind);
            assert_eq!(kind.is_jumpable(), jump, "is_jumpable for {:?}", kind);
            assert_eq!(
                kind.is_projectile_passable(),
                proj,
                "is_projectile_passable for {:?}",
                kind
            );
        }
    }

    #[test]
    fn test_obstacle_shape_from_raw_and_boundary_edges() {
        assert_eq!(ObstacleShape::from_raw(0x01), ObstacleShape::Full);
        assert_eq!(ObstacleShape::from_raw(0x11), ObstacleShape::Full);
        assert_eq!(ObstacleShape::from_raw(0x21), ObstacleShape::LeftTop);
        assert_eq!(ObstacleShape::from_raw(0x31), ObstacleShape::RightTop);
        assert_eq!(ObstacleShape::from_raw(0x41), ObstacleShape::LeftBottom);
        assert_eq!(ObstacleShape::from_raw(0x51), ObstacleShape::RightBottom);
        assert_eq!(ObstacleShape::from_raw(0x61), ObstacleShape::Full);

        // Full: all corners blocked
        for &(x, y) in &[(0, 0), (31, 0), (0, 31), (31, 31)] {
            assert!(ObstacleShape::Full.blocks_subcell(x, y));
        }

        // LeftTop: off_x + off_y <= 32
        assert!(ObstacleShape::LeftTop.blocks_subcell(0, 0));
        assert!(ObstacleShape::LeftTop.blocks_subcell(31, 0));
        assert!(ObstacleShape::LeftTop.blocks_subcell(0, 31));
        assert!(ObstacleShape::LeftTop.blocks_subcell(16, 16)); // 32 <= 32
        assert!(ObstacleShape::LeftTop.blocks_subcell(15, 16)); // 31 <= 32
        assert!(!ObstacleShape::LeftTop.blocks_subcell(16, 17)); // 33 > 32
        assert!(!ObstacleShape::LeftTop.blocks_subcell(31, 31));

        // RightTop: off_x >= off_y
        assert!(ObstacleShape::RightTop.blocks_subcell(0, 0));
        assert!(ObstacleShape::RightTop.blocks_subcell(31, 0));
        assert!(ObstacleShape::RightTop.blocks_subcell(16, 16));
        assert!(ObstacleShape::RightTop.blocks_subcell(31, 31));
        assert!(!ObstacleShape::RightTop.blocks_subcell(0, 31));
        assert!(!ObstacleShape::RightTop.blocks_subcell(15, 16));

        // LeftBottom: off_x <= off_y
        assert!(ObstacleShape::LeftBottom.blocks_subcell(0, 0));
        assert!(ObstacleShape::LeftBottom.blocks_subcell(0, 31));
        assert!(ObstacleShape::LeftBottom.blocks_subcell(16, 16));
        assert!(ObstacleShape::LeftBottom.blocks_subcell(31, 31));
        assert!(!ObstacleShape::LeftBottom.blocks_subcell(31, 0));
        assert!(!ObstacleShape::LeftBottom.blocks_subcell(17, 16));

        // RightBottom: off_x + off_y >= 32
        assert!(!ObstacleShape::RightBottom.blocks_subcell(0, 0));
        assert!(!ObstacleShape::RightBottom.blocks_subcell(31, 0));
        assert!(!ObstacleShape::RightBottom.blocks_subcell(0, 31));
        assert!(!ObstacleShape::RightBottom.blocks_subcell(15, 16)); // 31 < 32
        assert!(ObstacleShape::RightBottom.blocks_subcell(16, 16)); // 32 >= 32
        assert!(ObstacleShape::RightBottom.blocks_subcell(16, 17)); // 33 >= 32
        assert!(ObstacleShape::RightBottom.blocks_subcell(31, 31));
    }

    #[test]
    fn test_decode_raw_obstacle_at_subcell() {
        assert_eq!(
            decode_raw_obstacle_at_subcell(0x21, 0, 0),
            ObstacleKind::Normal
        );
        assert_eq!(
            decode_raw_obstacle_at_subcell(0x21, 31, 31),
            ObstacleKind::None
        );
        assert_eq!(
            decode_raw_obstacle_at_subcell(0x52, 31, 31),
            ObstacleKind::Fly
        );
        assert_eq!(
            decode_raw_obstacle_at_subcell(0x52, 0, 0),
            ObstacleKind::None
        );
        assert_eq!(
            decode_raw_obstacle_at_subcell(0x20, 0, 0),
            ObstacleKind::None
        );
    }

    #[test]
    fn parse_map_lt_region_index_reads_standard_and_gbk_commented_ini() {
        let standard = b"[Main]\r\n;GBK\xb5\xd8\xcd\xbc\r\nMapLTRegionIndex=96,92\r\n";
        assert_eq!(parse_map_lt_region_index(standard), Some((96, 92)));

        let lowercase = b"[main]\nmapltregionindex = 100 , 85 \n";
        assert_eq!(parse_map_lt_region_index(lowercase), Some((100, 85)));
    }

    #[test]
    fn parse_map_lt_region_index_handles_trailing_semicolon_and_four_values() {
        let trailing_semicolon = b"[Main]\r\nMapLTRegionIndex=95,96;\r\n";
        assert_eq!(
            parse_map_lt_region_index(trailing_semicolon),
            Some((95, 96))
        );

        let four_values = b"[Main]\r\nMapLTRegionIndex=93,98,118,114\r\n";
        assert_eq!(parse_map_lt_region_index(four_values), Some((93, 98)));
    }

    #[test]
    fn parse_map_lt_region_index_rejects_missing_or_sentinel() {
        assert_eq!(
            parse_map_lt_region_index(b"[Main]\r\nOtherKey=1,2\r\n"),
            None
        );
        assert_eq!(
            parse_map_lt_region_index(b"[Other]\r\nMapLTRegionIndex=96,92\r\n"),
            None
        );
        assert_eq!(
            parse_map_lt_region_index(b"[Main]\r\nMapLTRegionIndex=-1,92\r\n"),
            None
        );
        assert_eq!(
            parse_map_lt_region_index(b"[Main]\r\nMapLTRegionIndex=abc,92\r\n"),
            None
        );
        assert_eq!(
            parse_map_lt_region_index(b"[Main]\r\nMapLTRegionIndex=96,abc\r\n"),
            None
        );
        assert_eq!(
            parse_map_lt_region_index(b"[Main]\r\nMapLTRegionIndex=96\r\n"),
            None
        );
    }
}

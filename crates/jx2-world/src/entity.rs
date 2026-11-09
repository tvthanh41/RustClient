use jx2_render::coords::{map_to_mps, MapCellCoord, WorldMpsCoord};
use slotmap::new_key_type;

new_key_type! {
    /// Generational unique identifier for an entity in the client world simulation.
    pub struct EntityKey;
}

/// NPC category mapped from `Loại hình NPC` column and legacy `KNpc::m_Kind` (`+0x108`).
///
/// Preserves Kingsoft 16x16 relation matrix indices (0..15) as well as arbitrary raw kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcKind {
    CombatNpc,  // 0
    Kind1,      // 1
    Kind2,      // 2 (shipped in npcs.txt)
    MonsterLow, // 3
    Monster,    // 4
    Player,     // 5
    Dialoger,   // 6
    Pet,        // 7
    Guard,      // 8
    Kind9,      // 9
    Kind10,     // 10 (shipped in npcs.txt)
    Kind11,     // 11 (shipped in npcs.txt)
    Kind12,     // 12
    Kind13,     // 13
    Kind14,     // 14 (shipped in npcs.txt)
    Kind15,     // 15
    Other(u8),
    Unknown,
}

impl NpcKind {
    /// Converts a raw integer kind from `npcs.txt` or binary `m_Kind`.
    pub fn from_raw(val: i32) -> Self {
        match val {
            0 => Self::CombatNpc,
            1 => Self::Kind1,
            2 => Self::Kind2,
            3 => Self::MonsterLow,
            4 => Self::Monster,
            5 => Self::Player,
            6 => Self::Dialoger,
            7 => Self::Pet,
            8 => Self::Guard,
            9 => Self::Kind9,
            10 => Self::Kind10,
            11 => Self::Kind11,
            12 => Self::Kind12,
            13 => Self::Kind13,
            14 => Self::Kind14,
            15 => Self::Kind15,
            x if (0..=255).contains(&x) => Self::Other(x as u8),
            _ => Self::Unknown,
        }
    }

    /// Returns the raw integer representation.
    pub fn to_raw(self) -> i32 {
        match self {
            Self::CombatNpc => 0,
            Self::Kind1 => 1,
            Self::Kind2 => 2,
            Self::MonsterLow => 3,
            Self::Monster => 4,
            Self::Player => 5,
            Self::Dialoger => 6,
            Self::Pet => 7,
            Self::Guard => 8,
            Self::Kind9 => 9,
            Self::Kind10 => 10,
            Self::Kind11 => 11,
            Self::Kind12 => 12,
            Self::Kind13 => 13,
            Self::Kind14 => 14,
            Self::Kind15 => 15,
            Self::Other(x) => x as i32,
            Self::Unknown => -1,
        }
    }

    /// Returns the 0..16 index for Kingsoft's `g_RelationTable[kind * 16 + target_kind]` if valid.
    pub fn relation_index(self) -> Option<usize> {
        let raw = self.to_raw();
        if (0..16).contains(&raw) {
            Some(raw as usize)
        } else {
            None
        }
    }
}

/// Five-Elements element series (Ngũ hành) mapped from `Ngũ hành phòng ngự` / `Ngũ hành tấn công`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FiveElementSeries {
    #[default]
    Metal = 0,
    Wood = 1,
    Water = 2,
    Fire = 3,
    Earth = 4,
    Unknown = 0xFF,
}

impl FiveElementSeries {
    /// Converts a raw integer series from `npcs.txt` or binary `m_Series`.
    pub fn from_raw(val: i32) -> Self {
        match val {
            0 => Self::Metal,
            1 => Self::Wood,
            2 => Self::Water,
            3 => Self::Fire,
            4 => Self::Earth,
            _ => Self::Unknown,
        }
    }

    /// Returns the raw integer representation.
    pub fn to_raw(self) -> i32 {
        match self {
            Self::Metal => 0,
            Self::Wood => 1,
            Self::Water => 2,
            Self::Fire => 3,
            Self::Earth => 4,
            Self::Unknown => 0xFF,
        }
    }
}

/// Template data loaded from `\settings\npcs.txt` for an NPC archetype.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcTemplate {
    pub template_id: u16,
    pub name: String,
    pub kind: NpcKind,
    /// Defensive five-element series mapped from Col 2 (`Ngũ hành phòng ngự`).
    pub series_def: FiveElementSeries,
    /// Offensive five-element series mapped from Col 3 (`Ngũ hành tấn công`), consumed in FEAT-13 combat calculations.
    pub series_atk: FiveElementSeries,
    pub life_max: u32,
    pub walk_speed: u16,
    pub npc_res_type: String,
    pub replace_res: String,
}

/// Visual equipment state for paperdoll composition.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntityEquipment {
    /// Raw `0x24` equipment words until slot semantics are mapped (// TODO(FEAT-11-05A)).
    pub raw: [i16; 7],
    pub is_riding: bool,
}

/// Client-side simulation state of a world entity (NPC, Player, Monster, Dialoger, etc.).
#[derive(Debug, Clone)]
pub struct WorldEntity {
    pub key: EntityKey,
    pub dw_id: u32,
    pub template_id: u16,
    pub level: u16,
    pub kind: NpcKind,
    pub series: FiveElementSeries,
    pub camp: u8,
    pub current_camp: u8,
    pub name: String,
    pub title: String,
    pub tong_name: String,
    pub tong_title: String,
    pub stall_name: String,
    pub npc_res_type: String,
    pub walk_speed: u16,
    pub run_speed: u16,
    pub jump_speed: u16,
    /// Authoritative health value in FEAT-11: percent (0..=100).
    pub life_percent: u8,
    pub equipment: EntityEquipment,
    /// Facing direction (0..=63), filled by Task-11-03.
    pub dir: u8,
    /// Ground elevation and overhead height offset, filled by Task-11-02/06.
    pub map_z: i32,
    pub stature_offset: i32,
    /// FSM fields are filled by Task-11-03.
    pub doing: u8,
    pub cur_frame: u32,
    pub total_frames: u32,
    pub target_mps: Option<(i32, i32)>,
    /// Detailed spatial coordinate inside the world grid (Region, Cell, subcell Q22.10 offset).
    pub spatial: MapCellCoord,
    /// Pool slot index (`0..=14`) of the `KRegion` that currently owns this entity,
    /// or `None` while the entity is detached from every loaded region.
    pub region_slot: Option<usize>,
    pub last_active_tick: Option<u64>,
}

impl WorldEntity {
    /// Returns the continuous Map Pixel Space (MPS) coordinate derived from `self.spatial`.
    #[inline]
    pub fn mps_pos(&self) -> WorldMpsCoord {
        map_to_mps(&self.spatial)
    }
}

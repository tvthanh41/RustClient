use slotmap::new_key_type;

new_key_type! {
    /// Generational unique identifier for an entity in the client world simulation.
    pub struct EntityKey;
}

/// NPC category mapped from `Loại hình NPC` column and legacy `KNpc::m_Kind` (`+0x108`).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcKind {
    CombatNpc = 0,
    MonsterLow = 3,
    Monster = 4,
    Player = 5,
    Dialoger = 6,
    Pet = 7,
    Guard = 8,
    Unknown = 0xFF,
}

impl NpcKind {
    /// Converts a raw integer kind from `npcs.txt` or binary `m_Kind`.
    pub fn from_raw(val: i32) -> Self {
        match val {
            0 => Self::CombatNpc,
            3 => Self::MonsterLow,
            4 => Self::Monster,
            5 => Self::Player,
            6 => Self::Dialoger,
            7 => Self::Pet,
            8 => Self::Guard,
            _ => Self::Unknown,
        }
    }

    /// Returns the raw integer representation.
    pub fn to_raw(self) -> i32 {
        match self {
            Self::CombatNpc => 0,
            Self::MonsterLow => 3,
            Self::Monster => 4,
            Self::Player => 5,
            Self::Dialoger => 6,
            Self::Pet => 7,
            Self::Guard => 8,
            Self::Unknown => 0xFF,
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
    pub series_def: FiveElementSeries,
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
    /// Initial MPS position from `0x24`/`0x25`; Task-11-02 replaces this with `spatial`.
    pub spawn_mps: Option<(i32, i32)>,
    pub last_active_tick: Option<u64>,
}

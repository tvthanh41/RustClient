use std::collections::HashMap;

use jx2_data::{decode_text, load_tab_bytes_from_vfs, tcvn3_to_utf8, DataError, IniDocument};
use jx2_vfs::Vfs;

use crate::catalog::{parse_c_atoi, parse_i32_pair_bytes};
use crate::ItemKey;

pub const WEAPON_ENHANCE_TAB_PATH: &str = r"\settings\item\enhance\weapon_enhance.txt";
pub const CAP_ENHANCE_TAB_PATH: &str = r"\settings\item\enhance\cap_enhance.txt";
pub const CLOTH_ENHANCE_TAB_PATH: &str = r"\settings\item\enhance\cloth_enhance.txt";
pub const SHOE_ENHANCE_TAB_PATH: &str = r"\settings\item\enhance\shoe_enhance.txt";
pub const CAPE_ENHANCE_TAB_PATH: &str = r"\settings\item\enhance\cape_enhance.txt";
pub const BADGE_ENHANCE_TAB_PATH: &str = r"\settings\item\enhance\badge_enhance.txt";
pub const FOOT_ENHANCE_TAB_PATH: &str = r"\settings\item\enhance\foot_enhance.txt";
pub const LUCKY_ENHANCE_TAB_PATH: &str = r"\settings\item\enhance\lucky_enhance.txt";
pub const ARMORY_ADVANCE_TAB_PATH: &str = r"\settings\item\enhance\armory_advance.txt";
pub const ARMORY_LEVEL_TAB_PATH: &str = r"\settings\item\enhance\armory_level.txt";
pub const ARMORY_QUALITY_TAB_PATH: &str = r"\settings\item\enhance\armory_quality.txt";
pub const ARMORY_REBUILD_TAB_PATH: &str = r"\settings\item\enhance\armory_rebuild.txt";
pub const CUT_BLOCK_LEVEL_TAB_PATH: &str = r"\settings\item\enhance\cut_block_level.txt";
pub const PET_SWORD_LEVEL_TAB_PATH: &str = r"\settings\item\enhance\pet_sword_level.txt";

pub const BA_GUA_ATTR_ACTIVE_TAB_PATH: &str = r"\settings\item\ba_gua_attr_active.txt";
pub const BA_GUA_SUIT_TAB_PATH: &str = r"\settings\item\ba_gua_suit.txt";
pub const BA_GUA_SUIT_RAW_STONE_TAB_PATH: &str = r"\settings\item\ba_gua_suit_raw_stone.txt";
pub const BA_GUA_SUIT_SCATTER_TAB_PATH: &str = r"\settings\item\ba_gua_suit_scatter.txt";
pub const BA_GUA_SUIT_TAKE_OUT_RATE_TAB_PATH: &str =
    r"\settings\item\ba_gua_suit_take_out_rate.txt";
pub const LINGSHI_ATTR_TAB_PATH: &str = r"\settings\item\lingshiattr.txt";
pub const STONELIM_TAB_PATH: &str = r"\settings\item\stonelim.txt";
pub const EPURATE_ODDS_TAB_PATH: &str = r"\settings\item\epurate_odds.txt";
pub const EPURATE_TYPE_TAB_PATH: &str = r"\settings\item\epurate_type.txt";
pub const TWIN_DIAGRAM_TAB_PATH: &str = r"\settings\item\twin_diagram.txt";

pub const ITEM_GEM_TAB_PATH: &str = r"\settings\item\gem\item_gem.txt";
pub const COMMON_ENHANCE_GEM_TAB_PATH: &str = r"\settings\item\gem\common_enhance_gem.txt";
pub const COMMON_ENHANCE_EMBROIDERY_TAB_PATH: &str =
    r"\settings\item\common_enhance_embroidery.txt";
pub const COMMON_ENHANCE_UNBIND_TAB_PATH: &str = r"\settings\item\common_enhance_unbind.txt";
pub const ATTR_TRANSFORM_TAB_PATH: &str = r"\settings\item\attrtransform.txt";
pub const SUIT_NAME_TAB_PATH: &str = r"\settings\item\suit_name.txt";
pub const SUIT_ATTRIBUTE_TAB_PATH: &str = r"\settings\item\suit_attribute.txt";
pub const MAGICDESC_INI_PATH: &str = r"\settings\magicdesc.ini";

pub const ITEM_WEAPON_EFFECT_TAB_PATH: &str = r"\settings\item\weapon_effect.txt";
pub const WEAPON_EFFECT_TAB_PATH: &str = r"\settings\weaponeffect\weapon_effect.txt";
pub const WEAPON_EFFECT_ACTIVE_INFO_TAB_PATH: &str =
    r"\settings\weaponeffect\weapon_effect_active_info.txt";
pub const WEAPON_EFFECT_ATTRIBUTE_TAB_PATH: &str =
    r"\settings\weaponeffect\weapon_effect_attribute.txt";
pub const WEAPON_EFFECT_ATTRIBUTE_MATCH_TAB_PATH: &str =
    r"\settings\weaponeffect\weapon_effect_attribute_match_table.txt";
pub const WEAPON_EFFECT_DISPLAY_INFO_TAB_PATH: &str =
    r"\settings\weaponeffect\weapon_effect_display_info.txt";

#[derive(Debug, thiserror::Error)]
pub enum EnhanceCatalogError {
    #[error("cannot load enhancement table {path}: {source}")]
    Table {
        path: &'static str,
        #[source]
        source: DataError,
    },
    #[error("invalid schema in {path}: {reason}")]
    Schema { path: &'static str, reason: String },
}

pub(crate) enum EnhanceTableLoadError {
    Table {
        path: &'static str,
        source: DataError,
    },
    Schema {
        path: &'static str,
        row: Option<usize>,
        column: &'static str,
        reason: String,
    },
}

impl From<EnhanceTableLoadError> for EnhanceCatalogError {
    fn from(err: EnhanceTableLoadError) -> Self {
        match err {
            EnhanceTableLoadError::Table { path, source } => Self::Table { path, source },
            EnhanceTableLoadError::Schema { path, reason, .. } => Self::Schema { path, reason },
        }
    }
}

/// Equipment enhancement category mapped to `\settings\item\enhance\*_enhance.txt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EquipEnhanceKind {
    Weapon,
    Cap,
    Cloth,
    Shoe,
    Cape,
    Badge,
    Foot,
}

impl EquipEnhanceKind {
    #[must_use]
    pub const fn table_path(self) -> &'static str {
        match self {
            Self::Weapon => WEAPON_ENHANCE_TAB_PATH,
            Self::Cap => CAP_ENHANCE_TAB_PATH,
            Self::Cloth => CLOTH_ENHANCE_TAB_PATH,
            Self::Shoe => SHOE_ENHANCE_TAB_PATH,
            Self::Cape => CAPE_ENHANCE_TAB_PATH,
            Self::Badge => BADGE_ENHANCE_TAB_PATH,
            Self::Foot => FOOT_ENHANCE_TAB_PATH,
        }
    }

    #[must_use]
    pub const fn for_item_key(key: ItemKey) -> Option<Self> {
        if key.genre != 0 {
            return None;
        }
        match key.detail {
            0..=14 => Some(Self::Weapon),
            100 => Some(Self::Cap),
            101 => Some(Self::Cloth),
            103 => Some(Self::Shoe),
            152 => Some(Self::Cape),
            153 => Some(Self::Badge),
            154 => Some(Self::Foot),
            _ => None,
        }
    }
}

/// Verified `KUiEnhanceItem` `C2S 0x26` sub-opcode routing (`z_unpacked.exe 0x005082d0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnhanceActionMode {
    NormalEnhance,
    Mode1,
    Mode2,
    Mode3,
    Neg1,
    Neg3,
    Neg4,
}

impl EnhanceActionMode {
    #[must_use]
    pub const fn mode_code(self) -> i8 {
        match self {
            Self::NormalEnhance => 0,
            Self::Mode1 => 1,
            Self::Mode2 => 2,
            Self::Mode3 => 3,
            Self::Neg1 => -1,
            Self::Neg3 => -3,
            Self::Neg4 => -4,
        }
    }

    #[must_use]
    pub const fn from_mode_code(mode: i8) -> Option<Self> {
        match mode {
            0 => Some(Self::NormalEnhance),
            1 => Some(Self::Mode1),
            2 => Some(Self::Mode2),
            3 => Some(Self::Mode3),
            -1 => Some(Self::Neg1),
            -3 => Some(Self::Neg3),
            -4 => Some(Self::Neg4),
            _ => None,
        }
    }

    /// Returns the `C2S 0x26` (`C2sNotify`) sub-opcode verified at `0x005082d0` (never `0x1f`).
    #[must_use]
    pub const fn notify_sub_opcode(self) -> u8 {
        match self {
            Self::NormalEnhance => 0x0f,
            Self::Mode1 => 0x2b,
            Self::Mode2 => 0x2c,
            Self::Mode3 => 0x4c,
            Self::Neg1 => 0x2d,
            Self::Neg3 => 0x48,
            Self::Neg4 => 0x49,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnhanceMaterialReq {
    pub key: ItemKey,
    pub count: u32,
}

/// Full enhancement row from `\settings\item\enhance\*_enhance.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnhanceStepRow {
    pub level: u8,
    pub out_enhance: i32,
    pub inter_enhance: i32,
    pub success_odd_1: u16,
    pub success_odd_2: u16,
    pub material_1: Option<EnhanceMaterialReq>,
    pub material_2: Option<EnhanceMaterialReq>,
    pub need_fee_copper: u32,
    pub safe_item: Option<EnhanceMaterialReq>,
    pub enhance_attr: Option<String>,
}

/// Row from `\settings\item\enhance\lucky_enhance.txt`.
#[derive(Debug, Clone, PartialEq)]
pub struct LuckyEnhanceRow {
    pub from_min_level: Option<u8>,
    pub from_max_level: Option<u8>,
    pub to_min_level: Option<u8>,
    pub to_max_level: Option<u8>,
    pub soul_locked: bool,
    pub to_enhance_level: u8,
    pub chance_percent: f32,
    pub material_1: Option<EnhanceMaterialReq>,
    pub material_2: Option<EnhanceMaterialReq>,
}

/// Generic `(G, D, P)` pattern from `0;-1;-1`-style columns (`-1` acts as wildcard).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GdpPattern {
    pub genre: i32,
    pub detail: i32,
    pub particular: i32,
}

impl GdpPattern {
    #[must_use]
    pub fn parse(cell: &[u8]) -> Option<Self> {
        let s = std::str::from_utf8(cell.trim_ascii()).ok()?;
        if s.is_empty() {
            return None;
        }
        let mut parts = s.split(';');
        let genre = parts.next()?.trim().parse::<i32>().ok()?;
        let detail = parts.next()?.trim().parse::<i32>().ok()?;
        let particular = parts.next()?.trim().parse::<i32>().ok()?;
        Some(Self {
            genre,
            detail,
            particular,
        })
    }

    #[must_use]
    pub const fn matches(&self, key: ItemKey) -> bool {
        (self.genre < 0 || self.genre == key.genre as i32)
            && (self.detail < 0 || self.detail == key.detail as i32)
            && (self.particular < 0 || self.particular == key.particular as i32)
    }
}

/// Row from `\settings\item\enhance\armory_*.txt`, `cut_block_level.txt`, or `pet_sword_level.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmoryStepRow {
    pub enhance_level: u8,
    pub success_probability: u16,
    pub item_gdp: Option<GdpPattern>,
    pub stuff_1: Option<(GdpPattern, u32)>,
    pub stuff_2: Option<(GdpPattern, u32)>,
    pub stuff_3: Option<(GdpPattern, u32)>,
    pub award_gdp: Option<GdpPattern>,
}

/// Row from `\settings\item\ba_gua_attr_active.txt` or `ba_gua_suit_scatter.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LingqiBandRates {
    pub value_min: i32,
    pub value_max: i32,
    pub rates: Vec<u32>,
}

/// Slot specification inside a Bagua suit (`ba_gua_suit.txt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaguaSuitPart {
    pub x: i32,
    pub y: i32,
    pub genre: i32,
    pub detail_range: Option<(i32, i32)>,
    pub particular_range: Option<(i32, i32)>,
    pub gua: i32,
}

/// Row from `\settings\item\ba_gua_suit.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaguaSuitDef {
    pub suit_id: u32,
    pub name: String,
    pub description: String,
    pub pack_item: Option<ItemKey>,
    pub parts: Vec<BaguaSuitPart>,
    pub lingqi_min: i32,
    pub lingqi_max: i32,
}

/// Row from `\settings\item\ba_gua_suit_raw_stone.txt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BaguaRawStoneRow {
    pub item: ItemKey,
    pub position: u8,
    pub max_level: u8,
    pub price: u32,
}

/// Row from `\settings\item\ba_gua_suit_take_out_rate.txt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BaguaTakeOutRateRow {
    pub value_min: i32,
    pub value_max: i32,
    pub success_rate: u16,
}

/// One level entry inside `\settings\item\lingshiattr.txt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LingShiLevelSpec {
    pub level: u8,
    pub rate: u32,
    pub ling_range: (i32, i32),
    pub price: u32,
}

/// Row from `\settings\item\lingshiattr.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LingShiAttrRow {
    pub attr_id: u32,
    pub position: u8,
    pub quality: u8,
    pub levels: Vec<LingShiLevelSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoneLimitRow {
    pub index: u32,
    pub allow: String,
    pub disallow: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpurateOddsRow {
    pub kind_name: String,
    pub odds: [Option<u32>; 5],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpurateTypeRow {
    pub kind_name: String,
    pub genre: Option<u8>,
    pub sub: Option<u8>,
    pub details: [Option<u16>; 6],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TwinDiagramRow {
    pub index: u32,
    pub outer_gua: u8,
    pub inner_gua: u8,
    pub attr_id: u32,
}

/// Row from `\settings\item\gem\item_gem.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GemDef {
    pub gem_id: u32,
    pub gem_type: u16,
    pub level: u8,
    pub item_key: ItemKey,
    pub name: String,
    pub need_trans_level: u16,
    pub attr_part: [(u32, u8); 4],
    pub consume_cnt_remove: u32,
}

/// Row from `\settings\item\gem\common_enhance_gem.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonEnhanceGemRow {
    pub enhance_id: u32,
    pub success_rate: u16,
    pub item_count: u32,
    pub item_g: i32,
    pub item_d: i32,
    pub item_p_range: Option<(i32, i32)>,
    pub gem_op: u8,
    pub gem_socket: u8,
    pub need_money: u32,
    pub stuffs: Vec<(GdpPattern, u32, String)>,
}

/// Row from `\settings\item\common_enhance_embroidery.txt` or `common_enhance_unbind.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonEnhanceSimpleRow {
    pub enhance_id: u32,
    pub success_rate: u16,
    pub kind_tag: String,
    pub item_count: u32,
    pub item_gdp: Option<GdpPattern>,
    pub need_money: u32,
    pub stuffs: Vec<(GdpPattern, u32, String)>,
}

/// Row from `\settings\item\attrtransform.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttrTransformRow {
    pub old_attr: u32,
    pub new_attr: u32,
    pub level_values: [i32; 7],
}

/// Row from `\settings\item\suit_attribute.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuitAttributeEntry {
    pub equip_id: u32,
    pub equip_name: String,
    pub attrs: [(u32, u16); 8],
    pub color_tag: String,
}

/// Optional `\settings\magicdesc.ini` lookup table (empty when absent from client VFS).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MagicDescCatalog {
    entries: HashMap<String, String>,
}

impl MagicDescCatalog {
    #[must_use]
    pub fn from_ini_bytes(bytes: &[u8]) -> Self {
        let text = decode_text(bytes);
        let Ok(ini) = IniDocument::parse(&text) else {
            return Self::default();
        };
        let mut entries = HashMap::new();
        for (_sec, kvs) in ini.sections() {
            for (k, v) in kvs {
                entries.insert(k.to_ascii_lowercase(), v.clone());
            }
        }
        Self { entries }
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .get(&key.to_ascii_lowercase())
            .map(String::as_str)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Row from `\settings\item\weapon_effect.txt`.
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponEffectLegacyRow {
    pub id: u32,
    pub name: String,
    pub fx: f32,
    pub fy: f32,
    pub fz: f32,
    pub element_paths: [String; 5],
}

/// Row from `\settings\weaponeffect\weapon_effect.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponEffectInfo {
    pub id: u32,
    pub name: String,
    pub level: u16,
    pub condition: String,
    pub cooldown_secs: u32,
    pub check_display_cycle: u32,
    pub check_expired_cycle: u32,
    pub active_sound_male: String,
    pub active_sound_female: String,
    pub active_effect: String,
    pub active_effect_pos: i32,
}

/// Row from `\settings\weaponeffect\weapon_effect_active_info.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponEffectActiveInfo {
    pub weapon_detail_type: u16,
    pub active_ani_on_horse: String,
    pub active_ani_not_on_horse: String,
    pub active_sound_delay: u32,
    pub active_effect_delay: u32,
}

/// Row from `\settings\weaponeffect\weapon_effect_attribute.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponEffectAttributeRow {
    pub max_level: u8,
    pub attributes: [Option<(String, String)>; 3],
    pub description: String,
}

/// Row from `\settings\weaponeffect\weapon_effect_attribute_match_table.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponEffectMatchRow {
    pub weapon_effect_id: u32,
    pub pairs: Vec<(u32, u32)>,
}

/// Row from `\settings\weaponeffect\weapon_effect_display_info.txt`.
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponEffectDisplayRow {
    pub weapon_effect_id: u32,
    pub weapon_id: u32,
    pub effect_left: String,
    pub left_offset: [f32; 3],
    pub effect_right: String,
    pub right_offset: [f32; 3],
}

/// Aggregated enhancement, Bagua/LingShi, Gem, Suit, MagicDesc (optional), and WeaponEffect tables.
#[derive(Debug, Clone, Default)]
pub struct EnhanceCatalog {
    pub equip_enhance: HashMap<EquipEnhanceKind, HashMap<u8, EnhanceStepRow>>,
    pub lucky_enhance: Vec<LuckyEnhanceRow>,
    pub armory_advance: Vec<ArmoryStepRow>,
    pub armory_level: Vec<ArmoryStepRow>,
    pub armory_quality: Vec<ArmoryStepRow>,
    pub armory_rebuild: Vec<ArmoryStepRow>,
    pub cut_block_level: Vec<ArmoryStepRow>,
    pub pet_sword_level: Vec<ArmoryStepRow>,
    pub ba_gua_attr_active: Vec<LingqiBandRates>,
    pub ba_gua_suits: HashMap<u32, BaguaSuitDef>,
    pub ba_gua_raw_stones: Vec<BaguaRawStoneRow>,
    pub ba_gua_scatter: Vec<LingqiBandRates>,
    pub ba_gua_take_out_rates: Vec<BaguaTakeOutRateRow>,
    pub lingshi_attrs: Vec<LingShiAttrRow>,
    pub stonelim: Vec<StoneLimitRow>,
    pub epurate_odds: Vec<EpurateOddsRow>,
    pub epurate_types: Vec<EpurateTypeRow>,
    pub twin_diagrams: Vec<TwinDiagramRow>,
    pub gems: HashMap<u32, GemDef>,
    pub gems_by_key: HashMap<ItemKey, u32>,
    pub common_enhance_gem: Vec<CommonEnhanceGemRow>,
    pub common_enhance_embroidery: Vec<CommonEnhanceSimpleRow>,
    pub common_enhance_unbind: Vec<CommonEnhanceSimpleRow>,
    pub attr_transforms: Vec<AttrTransformRow>,
    pub suit_names: HashMap<u32, String>,
    pub suit_attributes: HashMap<u32, SuitAttributeEntry>,
    pub magic_desc: Option<MagicDescCatalog>,
    pub legacy_weapon_effects: HashMap<u32, WeaponEffectLegacyRow>,
    pub weapon_effects: HashMap<u32, WeaponEffectInfo>,
    pub weapon_effect_active_info: HashMap<u16, WeaponEffectActiveInfo>,
    pub weapon_effect_attributes: Vec<WeaponEffectAttributeRow>,
    pub weapon_effect_matches: HashMap<u32, WeaponEffectMatchRow>,
    pub weapon_effect_displays: HashMap<(u32, u32), WeaponEffectDisplayRow>,
}

impl EnhanceCatalog {
    /// Loads all enhancement, Bagua, Gem, Suit, optional `magicdesc.ini`, and WeaponEffect tables from `Vfs`.
    /// Missing tables (`DataError::FileNotFound`) are skipped gracefully; decrypt/schema failures return `Err`.
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, EnhanceCatalogError> {
        let mut catalog = Self::default();

        for kind in [
            EquipEnhanceKind::Weapon,
            EquipEnhanceKind::Cap,
            EquipEnhanceKind::Cloth,
            EquipEnhanceKind::Shoe,
            EquipEnhanceKind::Cape,
            EquipEnhanceKind::Badge,
            EquipEnhanceKind::Foot,
        ] {
            if let Some(rows) = load_equip_enhance_kind(vfs, kind, false)? {
                catalog.equip_enhance.insert(kind, rows);
            }
        }
        if let Some(bytes) = load_optional(vfs, LUCKY_ENHANCE_TAB_PATH)? {
            catalog.lucky_enhance = parse_lucky_enhance(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, ARMORY_ADVANCE_TAB_PATH)? {
            catalog.armory_advance = parse_armory_steps(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, ARMORY_LEVEL_TAB_PATH)? {
            catalog.armory_level = parse_armory_steps(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, ARMORY_QUALITY_TAB_PATH)? {
            catalog.armory_quality = parse_armory_steps(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, ARMORY_REBUILD_TAB_PATH)? {
            catalog.armory_rebuild = parse_armory_steps(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, CUT_BLOCK_LEVEL_TAB_PATH)? {
            catalog.cut_block_level = parse_armory_steps(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, PET_SWORD_LEVEL_TAB_PATH)? {
            catalog.pet_sword_level = parse_armory_steps(&bytes);
        }

        if let Some(bytes) = load_optional(vfs, BA_GUA_ATTR_ACTIVE_TAB_PATH)? {
            catalog.ba_gua_attr_active = parse_lingqi_band_rates(&bytes, false);
        }
        if let Some(bytes) = load_optional(vfs, BA_GUA_SUIT_TAB_PATH)? {
            catalog.ba_gua_suits = parse_bagua_suits(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, BA_GUA_SUIT_RAW_STONE_TAB_PATH)? {
            catalog.ba_gua_raw_stones = parse_bagua_raw_stones(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, BA_GUA_SUIT_SCATTER_TAB_PATH)? {
            catalog.ba_gua_scatter = parse_lingqi_band_rates(&bytes, true);
        }
        if let Some(bytes) = load_optional(vfs, BA_GUA_SUIT_TAKE_OUT_RATE_TAB_PATH)? {
            catalog.ba_gua_take_out_rates = parse_bagua_take_out_rates(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, LINGSHI_ATTR_TAB_PATH)? {
            catalog.lingshi_attrs = parse_lingshi_attrs(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, STONELIM_TAB_PATH)? {
            catalog.stonelim = parse_stonelim(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, EPURATE_ODDS_TAB_PATH)? {
            catalog.epurate_odds = parse_epurate_odds(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, EPURATE_TYPE_TAB_PATH)? {
            catalog.epurate_types = parse_epurate_types(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, TWIN_DIAGRAM_TAB_PATH)? {
            catalog.twin_diagrams = parse_twin_diagrams(&bytes);
        }

        if let Some(bytes) = load_optional(vfs, ITEM_GEM_TAB_PATH)? {
            for gem in parse_item_gems(&bytes) {
                catalog.gems_by_key.insert(gem.item_key, gem.gem_id);
                catalog.gems.insert(gem.gem_id, gem);
            }
        }
        if let Some(bytes) = load_optional(vfs, COMMON_ENHANCE_GEM_TAB_PATH)? {
            catalog.common_enhance_gem = parse_common_enhance_gem(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, COMMON_ENHANCE_EMBROIDERY_TAB_PATH)? {
            catalog.common_enhance_embroidery = parse_common_enhance_simple(&bytes, false);
        }
        if let Some(bytes) = load_optional(vfs, COMMON_ENHANCE_UNBIND_TAB_PATH)? {
            catalog.common_enhance_unbind = parse_common_enhance_simple(&bytes, true);
        }
        if let Some(bytes) = load_optional(vfs, ATTR_TRANSFORM_TAB_PATH)? {
            catalog.attr_transforms = parse_attr_transforms(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, SUIT_NAME_TAB_PATH)? {
            catalog.suit_names = parse_suit_names(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, SUIT_ATTRIBUTE_TAB_PATH)? {
            catalog.suit_attributes = parse_suit_attributes(&bytes);
        }

        // `\settings\magicdesc.ini` is explicitly optional when absent from client VFS.
        catalog.magic_desc =
            load_optional_magic_desc(vfs).map_err(|source| EnhanceCatalogError::Table {
                path: MAGICDESC_INI_PATH,
                source,
            })?;

        if let Some(bytes) = load_optional(vfs, ITEM_WEAPON_EFFECT_TAB_PATH)? {
            catalog.legacy_weapon_effects = parse_legacy_weapon_effects(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, WEAPON_EFFECT_TAB_PATH)? {
            catalog.weapon_effects = parse_weapon_effects(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, WEAPON_EFFECT_ACTIVE_INFO_TAB_PATH)? {
            catalog.weapon_effect_active_info = parse_weapon_effect_active_info(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, WEAPON_EFFECT_ATTRIBUTE_TAB_PATH)? {
            catalog.weapon_effect_attributes = parse_weapon_effect_attributes(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, WEAPON_EFFECT_ATTRIBUTE_MATCH_TAB_PATH)? {
            catalog.weapon_effect_matches = parse_weapon_effect_matches(&bytes);
        }
        if let Some(bytes) = load_optional(vfs, WEAPON_EFFECT_DISPLAY_INFO_TAB_PATH)? {
            catalog.weapon_effect_displays = parse_weapon_effect_displays(&bytes);
        }

        Ok(catalog)
    }

    #[must_use]
    pub fn enhance_step(&self, key: ItemKey, next_level: u8) -> Option<&EnhanceStepRow> {
        let kind = EquipEnhanceKind::for_item_key(key)?;
        self.equip_enhance.get(&kind)?.get(&next_level)
    }

    #[must_use]
    pub fn enhance_step_by_kind(
        &self,
        kind: EquipEnhanceKind,
        next_level: u8,
    ) -> Option<&EnhanceStepRow> {
        self.equip_enhance.get(&kind)?.get(&next_level)
    }

    #[must_use]
    pub fn gem_by_key(&self, key: ItemKey) -> Option<&GemDef> {
        let id = self.gems_by_key.get(&key)?;
        self.gems.get(id)
    }

    #[must_use]
    pub fn suit_name(&self, suit_id: u32) -> Option<&str> {
        self.suit_names.get(&suit_id).map(String::as_str)
    }
}

fn load_optional(vfs: &Vfs, path: &'static str) -> Result<Option<Vec<u8>>, EnhanceCatalogError> {
    match load_tab_bytes_from_vfs(vfs, path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(DataError::FileNotFound(_)) => Ok(None),
        Err(source) => Err(EnhanceCatalogError::Table { path, source }),
    }
}

/// Single-source VFS loader for `*_enhance.txt` (`docs/evidence/enhance-bagua-gem-equipfeed-parity.md` §2).
pub(crate) fn load_equip_enhance_kind(
    vfs: &Vfs,
    kind: EquipEnhanceKind,
    strict: bool,
) -> Result<Option<HashMap<u8, EnhanceStepRow>>, EnhanceTableLoadError> {
    let path = kind.table_path();
    match load_tab_bytes_from_vfs(vfs, path) {
        Ok(bytes) => parse_equip_enhance_table_inner(&bytes, path, strict).map(Some),
        Err(DataError::FileNotFound(_)) => Ok(None),
        Err(source) => Err(EnhanceTableLoadError::Table { path, source }),
    }
}

/// Single-source VFS loader for optional `\settings\magicdesc.ini` (`docs/evidence/enhance-bagua-gem-equipfeed-parity.md` §2).
pub(crate) fn load_optional_magic_desc(vfs: &Vfs) -> Result<Option<MagicDescCatalog>, DataError> {
    match load_tab_bytes_from_vfs(vfs, MAGICDESC_INI_PATH) {
        Ok(bytes) => Ok(Some(MagicDescCatalog::from_ini_bytes(&bytes))),
        Err(DataError::FileNotFound(_)) => Ok(None),
        Err(source) => Err(source),
    }
}

fn split_tsv_lines(bytes: &[u8]) -> impl Iterator<Item = Vec<&[u8]>> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    bytes
        .split(|&b| b == b'\n')
        .map(|raw| raw.strip_suffix(b"\r").unwrap_or(raw))
        .filter(|line| !line.trim_ascii().is_empty())
        .map(|line| line.split(|&b| b == b'\t').collect())
}

fn header_index_map(header: &[&[u8]]) -> HashMap<String, usize> {
    let mut map = HashMap::with_capacity(header.len());
    for (idx, col) in header.iter().enumerate() {
        let name = tcvn3_to_utf8(col.trim_ascii()).trim().to_string();
        if !name.is_empty() {
            map.entry(name).or_insert(idx);
        }
    }
    map
}

fn cell_opt<'a>(row: &'a [&'a [u8]], map: &HashMap<String, usize>, col: &str) -> Option<&'a [u8]> {
    let idx = *map.get(col)?;
    row.get(idx).copied().map(<[u8]>::trim_ascii)
}

fn cell_i32(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> Option<i32> {
    let b = cell_opt(row, map, col).filter(|c| !c.is_empty())?;
    std::str::from_utf8(b).ok()?.parse::<i32>().ok()
}

fn cell_u32(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> Option<u32> {
    cell_i32(row, map, col).and_then(|v| u32::try_from(v).ok())
}

fn cell_u16(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> Option<u16> {
    cell_i32(row, map, col).and_then(|v| u16::try_from(v).ok())
}

fn cell_u8(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> Option<u8> {
    cell_i32(row, map, col).and_then(|v| u8::try_from(v).ok())
}

fn cell_str_tcvn3(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> String {
    cell_opt(row, map, col)
        .map(|b| tcvn3_to_utf8(b).trim().to_string())
        .unwrap_or_default()
}

fn cell_str_auto(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> String {
    cell_opt(row, map, col)
        .map(|b| decode_text(b).trim().to_string())
        .unwrap_or_default()
}

fn parse_material_req(
    row: &[&[u8]],
    map: &HashMap<String, usize>,
    g_col: &str,
    d_col: &str,
    p_col: &str,
    num_col: &str,
) -> Option<EnhanceMaterialReq> {
    let g = cell_u8(row, map, g_col)?;
    let d = cell_u8(row, map, d_col)?;
    let p = cell_u16(row, map, p_col)?;
    let count = cell_u32(row, map, num_col).unwrap_or(0);
    if count == 0 {
        return None;
    }
    Some(EnhanceMaterialReq {
        key: ItemKey {
            genre: g,
            detail: d,
            particular: p,
        },
        count,
    })
}

fn strict_cell_i32(
    row: &[&[u8]],
    map: &HashMap<String, usize>,
    path: &'static str,
    row_idx: usize,
    column: &'static str,
) -> Result<i32, EnhanceTableLoadError> {
    let Some(raw_bytes) = cell_opt(row, map, column) else {
        return Err(EnhanceTableLoadError::Schema {
            path,
            row: Some(row_idx + 1),
            column,
            reason: "missing cell".to_owned(),
        });
    };
    let raw = std::str::from_utf8(raw_bytes).map_err(|err| EnhanceTableLoadError::Schema {
        path,
        row: Some(row_idx + 1),
        column,
        reason: format!("invalid utf-8: {err}"),
    })?;
    if raw.is_empty() {
        return Err(EnhanceTableLoadError::Schema {
            path,
            row: Some(row_idx + 1),
            column,
            reason: "empty cell".to_owned(),
        });
    }
    raw.parse::<i32>()
        .map_err(|err| EnhanceTableLoadError::Schema {
            path,
            row: Some(row_idx + 1),
            column,
            reason: format!("invalid integer '{raw}': {err}"),
        })
}

fn parse_equip_enhance_table_inner(
    bytes: &[u8],
    path: &'static str,
    strict: bool,
) -> Result<HashMap<u8, EnhanceStepRow>, EnhanceTableLoadError> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Err(EnhanceTableLoadError::Schema {
            path,
            row: None,
            column: "EnhanceNum",
            reason: "empty table".to_owned(),
        });
    };
    let map = header_index_map(&header);
    if strict {
        for column in ["EnhanceNum", "OutEnhance", "InterEnhance"] {
            if !map.contains_key(column) {
                return Err(EnhanceTableLoadError::Schema {
                    path,
                    row: None,
                    column,
                    reason: "missing column".to_owned(),
                });
            }
        }
    } else if !map.contains_key("EnhanceNum") {
        return Err(EnhanceTableLoadError::Schema {
            path,
            row: None,
            column: "EnhanceNum",
            reason: "missing EnhanceNum column".to_owned(),
        });
    }

    let mut out = HashMap::new();
    for (row_idx, row) in rows.enumerate() {
        let (level, out_enhance, inter_enhance) = if strict {
            let level_raw = strict_cell_i32(&row, &map, path, row_idx, "EnhanceNum")?;
            let level = u8::try_from(level_raw)
                .ok()
                .filter(|&v| v >= 1)
                .ok_or_else(|| EnhanceTableLoadError::Schema {
                    path,
                    row: Some(row_idx + 1),
                    column: "EnhanceNum",
                    reason: format!("EnhanceNum {level_raw} outside 1..=255"),
                })?;
            let out_enhance = strict_cell_i32(&row, &map, path, row_idx, "OutEnhance")?;
            let inter_enhance = strict_cell_i32(&row, &map, path, row_idx, "InterEnhance")?;
            if out.contains_key(&level) {
                return Err(EnhanceTableLoadError::Schema {
                    path,
                    row: Some(row_idx + 1),
                    column: "EnhanceNum",
                    reason: format!("duplicate EnhanceNum {level}"),
                });
            }
            (level, out_enhance, inter_enhance)
        } else {
            let Some(level) = cell_u8(&row, &map, "EnhanceNum").filter(|&v| v >= 1) else {
                continue;
            };
            let out_enhance = cell_i32(&row, &map, "OutEnhance").unwrap_or(0);
            let inter_enhance = cell_i32(&row, &map, "InterEnhance").unwrap_or(0);
            (level, out_enhance, inter_enhance)
        };
        let success_odd_1 = cell_u16(&row, &map, "SucessOdd1").unwrap_or(0);
        let success_odd_2 = cell_u16(&row, &map, "SucessOdd2").unwrap_or(0);
        let material_1 = parse_material_req(
            &row,
            &map,
            "NeedItem1Gene",
            "NeedItem1Sub",
            "NeedItem1Detail",
            "NeedItem1Num",
        );
        let material_2 = parse_material_req(
            &row,
            &map,
            "NeedItem2Gene",
            "NeedItem2Sub",
            "NeedItem2Detail",
            "NeedItem2Num",
        );
        let need_fee_copper = cell_u32(&row, &map, "NeedFee").unwrap_or(0);
        let safe_item = parse_material_req(
            &row,
            &map,
            "SafeItemGene",
            "SafeItemSub",
            "SafeItemDetail",
            "SafeItemNum",
        );
        let enhance_attr =
            Some(cell_str_tcvn3(&row, &map, "EnhanceAttr")).filter(|s| !s.is_empty());

        out.entry(level).or_insert(EnhanceStepRow {
            level,
            out_enhance,
            inter_enhance,
            success_odd_1,
            success_odd_2,
            material_1,
            material_2,
            need_fee_copper,
            safe_item,
            enhance_attr,
        });
    }
    Ok(out)
}

fn parse_lucky_enhance(bytes: &[u8]) -> Vec<LuckyEnhanceRow> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        if row
            .iter()
            .find(|c| !c.trim_ascii().is_empty())
            .is_some_and(|c| c.trim_ascii().starts_with(b"#"))
        {
            continue;
        }
        let Some(to_enhance_level) = cell_u8(&row, &map, "ToEnhanceLevel") else {
            continue;
        };
        let chance_percent = cell_opt(&row, &map, "Chance")
            .and_then(|b| std::str::from_utf8(b).ok())
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(0.0);
        let material_1 = parse_material_req(
            &row,
            &map,
            "Material1Main",
            "Material1Sub1",
            "Material1Sub2",
            "Material1Cost",
        );
        let material_2 = parse_material_req(
            &row,
            &map,
            "Material2Main",
            "Material2Sub1",
            "Material2Sub2",
            "Material2Cost",
        );
        out.push(LuckyEnhanceRow {
            from_min_level: cell_u8(&row, &map, "FromMinEnhanceLevel"),
            from_max_level: cell_u8(&row, &map, "FromMaxEnhanceLevel"),
            to_min_level: cell_u8(&row, &map, "ToMinEnhanceLevel"),
            to_max_level: cell_u8(&row, &map, "ToMaxEnhanceLevel"),
            soul_locked: cell_i32(&row, &map, "SoulLocked").unwrap_or(0) != 0,
            to_enhance_level,
            chance_percent,
            material_1,
            material_2,
        });
    }
    out
}

fn parse_percent_u16(cell: Option<&[u8]>) -> u16 {
    let Some(raw) = cell else {
        return 0;
    };
    let s = std::str::from_utf8(raw)
        .unwrap_or("")
        .trim()
        .trim_end_matches('%');
    s.parse::<u16>().unwrap_or(0)
}

fn parse_armory_steps(bytes: &[u8]) -> Vec<ArmoryStepRow> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        let enhance_level = cell_u8(&row, &map, "EnhanceLevel").or_else(|| {
            row.first()
                .and_then(|c| std::str::from_utf8(c.trim_ascii()).ok()?.parse().ok())
        });
        let Some(enhance_level) = enhance_level else {
            continue;
        };
        let success_probability = parse_percent_u16(cell_opt(&row, &map, "SuccessProbability"));
        let item_gdp = cell_opt(&row, &map, "Item_GDP").and_then(GdpPattern::parse);
        let parse_stuff = |need_col: &str, cnt_col: &str, gdp_col: &str| {
            let need = cell_i32(&row, &map, need_col).unwrap_or(0);
            let cnt = cell_u32(&row, &map, cnt_col).unwrap_or(0);
            if need <= 0 || cnt == 0 {
                return None;
            }
            let gdp = cell_opt(&row, &map, gdp_col).and_then(GdpPattern::parse)?;
            Some((gdp, cnt))
        };
        let award_gdp = cell_opt(&row, &map, "Award_GDP")
            .or_else(|| cell_opt(&row, &map, "AwardItem"))
            .and_then(GdpPattern::parse);
        out.push(ArmoryStepRow {
            enhance_level,
            success_probability,
            item_gdp,
            stuff_1: parse_stuff("Stuff_1_Need", "Stuff_1_Count", "Stuff_1_GDP"),
            stuff_2: parse_stuff("Stuff_2_Need", "Stuff_2_Count", "Stuff_2_GDP"),
            stuff_3: parse_stuff("Stuff_3_Need", "Stuff_3_Count", "Stuff_3_GDP"),
            award_gdp,
        });
    }
    out
}

fn parse_lingqi_band_rates(bytes: &[u8], strip_percent: bool) -> Vec<LingqiBandRates> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        let (Some(value_min), Some(value_max)) = (
            cell_i32(&row, &map, "ValueMin"),
            cell_i32(&row, &map, "ValueMax"),
        ) else {
            continue;
        };
        let mut rates = Vec::new();
        for (col_idx, cell) in row.iter().enumerate() {
            if header.get(col_idx).is_some_and(|h| {
                let name = h.trim_ascii();
                name == b"ValueMin" || name == b"ValueMax"
            }) {
                continue;
            }
            let s = std::str::from_utf8(cell.trim_ascii()).unwrap_or("");
            let s = if strip_percent {
                s.trim_end_matches('%')
            } else {
                s
            };
            rates.push(s.parse::<u32>().unwrap_or(0));
        }
        out.push(LingqiBandRates {
            value_min,
            value_max,
            rates,
        });
    }
    out
}

fn parse_bagua_suits(bytes: &[u8]) -> HashMap<u32, BaguaSuitDef> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return HashMap::new();
    };
    let map = header_index_map(&header);
    let mut out = HashMap::new();
    for row in rows {
        let Some(suit_id) = cell_u32(&row, &map, "SuitID") else {
            continue;
        };
        let name = cell_str_tcvn3(&row, &map, "Name");
        let description = cell_str_tcvn3(&row, &map, "Description");
        let pack_item = match (
            cell_u8(&row, &map, "PackItemGenre"),
            cell_u8(&row, &map, "PackItemDetail"),
            cell_u16(&row, &map, "PackItemParticular"),
        ) {
            (Some(genre), Some(detail), Some(particular)) => Some(ItemKey {
                genre,
                detail,
                particular,
            }),
            _ => None,
        };
        let mut parts = Vec::new();
        for idx in 1..=6 {
            let Some(genre) = cell_i32(&row, &map, &format!("Item{idx}Genre")) else {
                continue;
            };
            let x = cell_i32(&row, &map, &format!("Item{idx}X")).unwrap_or(0);
            let y = cell_i32(&row, &map, &format!("Item{idx}Y")).unwrap_or(0);
            let detail_range =
                cell_opt(&row, &map, &format!("Item{idx}Detail")).and_then(parse_i32_pair_bytes);
            let particular_range = cell_opt(&row, &map, &format!("Item{idx}Particular"))
                .and_then(parse_i32_pair_bytes);
            let gua = cell_i32(&row, &map, &format!("Item{idx}Gua")).unwrap_or(0);
            parts.push(BaguaSuitPart {
                x,
                y,
                genre,
                detail_range,
                particular_range,
                gua,
            });
        }
        let lingqi_min = cell_i32(&row, &map, "LingqiMin").unwrap_or(0);
        let lingqi_max = cell_i32(&row, &map, "LingqiMax").unwrap_or(0);
        out.entry(suit_id).or_insert(BaguaSuitDef {
            suit_id,
            name,
            description,
            pack_item,
            parts,
            lingqi_min,
            lingqi_max,
        });
    }
    out
}

fn parse_bagua_raw_stones(bytes: &[u8]) -> Vec<BaguaRawStoneRow> {
    let mut rows = split_tsv_lines(bytes);
    let _header = rows.next();
    let mut out = Vec::new();
    for row in rows {
        if row.len() < 6 {
            continue;
        }
        let (Some(g), Some(d), Some(p), Some(pos), Some(max_lv), Some(price)) = (
            std::str::from_utf8(row[0].trim_ascii())
                .ok()
                .and_then(|s| s.parse::<u8>().ok()),
            std::str::from_utf8(row[1].trim_ascii())
                .ok()
                .and_then(|s| s.parse::<u8>().ok()),
            std::str::from_utf8(row[2].trim_ascii())
                .ok()
                .and_then(|s| s.parse::<u16>().ok()),
            std::str::from_utf8(row[3].trim_ascii())
                .ok()
                .and_then(|s| s.parse::<u8>().ok()),
            std::str::from_utf8(row[4].trim_ascii())
                .ok()
                .and_then(|s| s.parse::<u8>().ok()),
            std::str::from_utf8(row[5].trim_ascii())
                .ok()
                .and_then(|s| s.parse::<u32>().ok()),
        ) else {
            continue;
        };
        out.push(BaguaRawStoneRow {
            item: ItemKey {
                genre: g,
                detail: d,
                particular: p,
            },
            position: pos,
            max_level: max_lv,
            price,
        });
    }
    out
}

fn parse_bagua_take_out_rates(bytes: &[u8]) -> Vec<BaguaTakeOutRateRow> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        let (Some(value_min), Some(value_max)) = (
            cell_i32(&row, &map, "ValueMin"),
            cell_i32(&row, &map, "ValueMax"),
        ) else {
            continue;
        };
        let success_rate = cell_u16(&row, &map, "SuccessRate").unwrap_or(0);
        out.push(BaguaTakeOutRateRow {
            value_min,
            value_max,
            success_rate,
        });
    }
    out
}

fn parse_lingshi_attrs(bytes: &[u8]) -> Vec<LingShiAttrRow> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let pos_col = header
        .iter()
        .position(|h| tcvn3_to_utf8(h).trim().starts_with("Po"))
        .unwrap_or(1);
    let mut out = Vec::new();
    for row in rows {
        let Some(attr_id) = cell_u32(&row, &map, "ID") else {
            continue;
        };
        let position = row
            .get(pos_col)
            .and_then(|b| std::str::from_utf8(b.trim_ascii()).ok())
            .and_then(|s| s.parse::<u8>().ok())
            .unwrap_or(0);
        let quality = cell_u8(&row, &map, "pinzhi").unwrap_or(0);
        let mut levels = Vec::new();
        for lv in 1u8..=7 {
            let rate = cell_u32(&row, &map, &format!("LV{lv}_Rate")).unwrap_or(0);
            let ling_range = cell_opt(&row, &map, &format!("LV{lv}_Ling"))
                .and_then(parse_i32_pair_bytes)
                .unwrap_or((0, 0));
            let price = cell_u32(&row, &map, &format!("LV{lv}_Price")).unwrap_or(0);
            if rate > 0 || ling_range != (0, 0) || price > 0 {
                levels.push(LingShiLevelSpec {
                    level: lv,
                    rate,
                    ling_range,
                    price,
                });
            }
        }
        out.push(LingShiAttrRow {
            attr_id,
            position,
            quality,
            levels,
        });
    }
    out
}

fn parse_stonelim(bytes: &[u8]) -> Vec<StoneLimitRow> {
    let mut rows = split_tsv_lines(bytes);
    let _header = rows.next();
    let mut out = Vec::new();
    for row in rows {
        let Some(index) = row
            .first()
            .and_then(|b| std::str::from_utf8(b.trim_ascii()).ok())
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        let allow = row
            .get(1)
            .map(|b| tcvn3_to_utf8(b).trim().to_string())
            .unwrap_or_default();
        let disallow = row
            .get(2)
            .map(|b| tcvn3_to_utf8(b).trim().to_string())
            .unwrap_or_default();
        out.push(StoneLimitRow {
            index,
            allow,
            disallow,
        });
    }
    out
}

fn parse_epurate_odds(bytes: &[u8]) -> Vec<EpurateOddsRow> {
    let mut rows = split_tsv_lines(bytes);
    let _header = rows.next();
    let mut out = Vec::new();
    for row in rows {
        let kind_name = row
            .first()
            .map(|b| tcvn3_to_utf8(b).trim().to_string())
            .unwrap_or_default();
        if kind_name.is_empty() {
            continue;
        }
        let odds = std::array::from_fn(|i| {
            row.get(1 + i)
                .and_then(|b| std::str::from_utf8(b.trim_ascii()).ok())
                .and_then(|s| s.parse::<u32>().ok())
        });
        out.push(EpurateOddsRow { kind_name, odds });
    }
    out
}

fn parse_epurate_types(bytes: &[u8]) -> Vec<EpurateTypeRow> {
    let mut rows = split_tsv_lines(bytes);
    let _header = rows.next();
    let mut out = Vec::new();
    for row in rows {
        let kind_name = row
            .first()
            .map(|b| tcvn3_to_utf8(b).trim().to_string())
            .unwrap_or_default();
        if kind_name.is_empty() {
            continue;
        }
        let parse_col_u8 = |idx: usize| {
            row.get(idx)
                .and_then(|b| std::str::from_utf8(b.trim_ascii()).ok())
                .and_then(|s| s.parse::<u8>().ok())
        };
        let details = std::array::from_fn(|i| {
            row.get(3 + i)
                .and_then(|b| std::str::from_utf8(b.trim_ascii()).ok())
                .and_then(|s| s.parse::<u16>().ok())
        });
        out.push(EpurateTypeRow {
            kind_name,
            genre: parse_col_u8(1),
            sub: parse_col_u8(2),
            details,
        });
    }
    out
}

fn parse_twin_diagrams(bytes: &[u8]) -> Vec<TwinDiagramRow> {
    let mut rows = split_tsv_lines(bytes);
    let _header = rows.next();
    let mut out = Vec::new();
    for row in rows {
        if row.len() < 4 {
            continue;
        }
        let (Some(index), Some(outer_gua), Some(inner_gua), Some(attr_id)) = (
            std::str::from_utf8(row[0].trim_ascii())
                .ok()
                .and_then(|s| s.parse::<u32>().ok()),
            std::str::from_utf8(row[1].trim_ascii())
                .ok()
                .and_then(|s| s.parse::<u8>().ok()),
            std::str::from_utf8(row[2].trim_ascii())
                .ok()
                .and_then(|s| s.parse::<u8>().ok()),
            std::str::from_utf8(row[3].trim_ascii())
                .ok()
                .and_then(|s| s.parse::<u32>().ok()),
        ) else {
            continue;
        };
        out.push(TwinDiagramRow {
            index,
            outer_gua,
            inner_gua,
            attr_id,
        });
    }
    out
}

fn parse_item_gems(bytes: &[u8]) -> Vec<GemDef> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        let Some(gem_id) = cell_u32(&row, &map, "gem_id") else {
            continue;
        };
        let (Some(genre), Some(detail), Some(particular)) = (
            cell_u8(&row, &map, "g"),
            cell_u8(&row, &map, "d"),
            cell_u16(&row, &map, "p"),
        ) else {
            continue;
        };
        let attr_part = std::array::from_fn(|idx| {
            let n = idx + 1;
            (
                cell_u32(&row, &map, &format!("attr_part{n}")).unwrap_or(0),
                cell_u8(&row, &map, &format!("attr_lv_part{n}")).unwrap_or(0),
            )
        });
        out.push(GemDef {
            gem_id,
            gem_type: cell_u16(&row, &map, "type").unwrap_or(0),
            level: cell_u8(&row, &map, "level").unwrap_or(0),
            item_key: ItemKey {
                genre,
                detail,
                particular,
            },
            name: cell_str_tcvn3(&row, &map, "name"),
            need_trans_level: cell_u16(&row, &map, "need_trans_level").unwrap_or(0),
            attr_part,
            consume_cnt_remove: cell_u32(&row, &map, "consume_cnt_remove").unwrap_or(0),
        });
    }
    out
}

fn parse_common_enhance_gem(bytes: &[u8]) -> Vec<CommonEnhanceGemRow> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        let Some(enhance_id) = cell_u32(&row, &map, "EnhanceID") else {
            continue;
        };
        let mut stuffs = Vec::new();
        for idx in 1..=4 {
            let need = cell_i32(&row, &map, &format!("Stuff_{idx}_Need")).unwrap_or(0);
            let cnt = cell_u32(&row, &map, &format!("Stuff_{idx}_Count")).unwrap_or(0);
            if need > 0 && cnt > 0 {
                if let Some(gdp) =
                    cell_opt(&row, &map, &format!("Stuff_{idx}_GDP")).and_then(GdpPattern::parse)
                {
                    let name = cell_str_tcvn3(&row, &map, &format!("StuffName_{idx}"));
                    stuffs.push((gdp, cnt, name));
                }
            }
        }
        out.push(CommonEnhanceGemRow {
            enhance_id,
            success_rate: cell_u16(&row, &map, "SuccessRate").unwrap_or(0),
            item_count: cell_u32(&row, &map, "Item_Count").unwrap_or(1),
            item_g: cell_i32(&row, &map, "Item_G").unwrap_or(-1),
            item_d: cell_i32(&row, &map, "Item_D").unwrap_or(-1),
            item_p_range: cell_opt(&row, &map, "Item_P").and_then(parse_i32_pair_bytes),
            gem_op: cell_u8(&row, &map, "Gem_Op").unwrap_or(0),
            gem_socket: cell_u8(&row, &map, "Gem_Socket").unwrap_or(0),
            need_money: cell_u32(&row, &map, "NeedMoney").unwrap_or(0),
            stuffs,
        });
    }
    out
}

fn parse_common_enhance_simple(bytes: &[u8], has_type: bool) -> Vec<CommonEnhanceSimpleRow> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        let Some(enhance_id) = cell_u32(&row, &map, "EnhanceID") else {
            continue;
        };
        let mut stuffs = Vec::new();
        for idx in 1..=4 {
            let need = cell_i32(&row, &map, &format!("Stuff_{idx}_Need")).unwrap_or(0);
            let cnt = cell_u32(&row, &map, &format!("Stuff_{idx}_Count")).unwrap_or(0);
            if need > 0 && cnt > 0 {
                if let Some(gdp) =
                    cell_opt(&row, &map, &format!("Stuff_{idx}_GDP")).and_then(GdpPattern::parse)
                {
                    let name = cell_str_tcvn3(&row, &map, &format!("StuffName_{idx}"));
                    stuffs.push((gdp, cnt, name));
                }
            }
        }
        out.push(CommonEnhanceSimpleRow {
            enhance_id,
            success_rate: cell_u16(&row, &map, "SuccessRate").unwrap_or(0),
            kind_tag: if has_type {
                cell_str_tcvn3(&row, &map, "_type")
            } else {
                String::new()
            },
            item_count: cell_u32(&row, &map, "Item_Count").unwrap_or(1),
            item_gdp: cell_opt(&row, &map, "Item_GDP").and_then(GdpPattern::parse),
            need_money: cell_u32(&row, &map, "NeedMoney").unwrap_or(0),
            stuffs,
        });
    }
    out
}

fn parse_attr_transforms(bytes: &[u8]) -> Vec<AttrTransformRow> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        let (Some(old_attr), Some(new_attr)) = (
            cell_u32(&row, &map, "OldAttr"),
            cell_u32(&row, &map, "NewAttr"),
        ) else {
            continue;
        };
        let level_values =
            std::array::from_fn(|i| cell_i32(&row, &map, &format!("LV{}", i + 1)).unwrap_or(0));
        out.push(AttrTransformRow {
            old_attr,
            new_attr,
            level_values,
        });
    }
    out
}

fn parse_suit_names(bytes: &[u8]) -> HashMap<u32, String> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return HashMap::new();
    };
    let map = header_index_map(&header);
    let mut out = HashMap::new();
    for row in rows {
        let Some(id) = cell_u32(&row, &map, "ID") else {
            continue;
        };
        let name = cell_str_tcvn3(&row, &map, "Name");
        out.entry(id).or_insert(name);
    }
    out
}

fn parse_suit_attributes(bytes: &[u8]) -> HashMap<u32, SuitAttributeEntry> {
    let mut rows = split_tsv_lines(bytes);
    let _header = rows.next();
    let mut out = HashMap::new();
    for row in rows {
        let Some(equip_id) = row
            .first()
            .and_then(|b| std::str::from_utf8(b.trim_ascii()).ok())
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        let equip_name = row
            .get(1)
            .map(|b| tcvn3_to_utf8(b).trim().to_string())
            .unwrap_or_default();
        let attrs = std::array::from_fn(|i| {
            let id = row
                .get(2 + i * 2)
                .map(|b| parse_c_atoi(b))
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(0);
            let lv = row
                .get(3 + i * 2)
                .map(|b| parse_c_atoi(b))
                .and_then(|v| u16::try_from(v).ok())
                .unwrap_or(0);
            (id, lv)
        });
        let color_tag = row
            .get(18)
            .map(|b| tcvn3_to_utf8(b).trim().to_string())
            .unwrap_or_default();
        out.entry(equip_id).or_insert(SuitAttributeEntry {
            equip_id,
            equip_name,
            attrs,
            color_tag,
        });
    }
    out
}

fn parse_f32_cell(row: &[&[u8]], map: &HashMap<String, usize>, col: &str) -> f32 {
    cell_opt(row, map, col)
        .and_then(|b| std::str::from_utf8(b).ok())
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(0.0)
}

fn parse_legacy_weapon_effects(bytes: &[u8]) -> HashMap<u32, WeaponEffectLegacyRow> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return HashMap::new();
    };
    let map = header_index_map(&header);
    let mut out = HashMap::new();
    for row in rows {
        let Some(id) = cell_u32(&row, &map, "ID") else {
            continue;
        };
        let element_paths = std::array::from_fn(|i| {
            row.get(5 + i)
                .map(|b| decode_text(b).trim().to_string())
                .unwrap_or_default()
        });
        out.entry(id).or_insert(WeaponEffectLegacyRow {
            id,
            name: cell_str_tcvn3(&row, &map, "Name"),
            fx: parse_f32_cell(&row, &map, "FX"),
            fy: parse_f32_cell(&row, &map, "FY"),
            fz: parse_f32_cell(&row, &map, "FZ"),
            element_paths,
        });
    }
    out
}

fn parse_weapon_effects(bytes: &[u8]) -> HashMap<u32, WeaponEffectInfo> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return HashMap::new();
    };
    let map = header_index_map(&header);
    let mut out = HashMap::new();
    for row in rows {
        let Some(id) = cell_u32(&row, &map, "ID") else {
            continue;
        };
        out.entry(id).or_insert(WeaponEffectInfo {
            id,
            name: cell_str_tcvn3(&row, &map, "Name"),
            level: cell_u16(&row, &map, "Level").unwrap_or(0),
            condition: cell_str_tcvn3(&row, &map, "Condition"),
            cooldown_secs: cell_u32(&row, &map, "ColdDown").unwrap_or(0),
            check_display_cycle: cell_u32(&row, &map, "CheckDisplayCycle").unwrap_or(0),
            check_expired_cycle: cell_u32(&row, &map, "CheckExpiredCycle").unwrap_or(0),
            active_sound_male: cell_str_auto(&row, &map, "ActiveSoundMale"),
            active_sound_female: cell_str_auto(&row, &map, "ActiveSoundFemale"),
            active_effect: cell_str_auto(&row, &map, "ActiveEffect"),
            active_effect_pos: cell_i32(&row, &map, "ActiveEffectPos").unwrap_or(0),
        });
    }
    out
}

fn parse_weapon_effect_active_info(bytes: &[u8]) -> HashMap<u16, WeaponEffectActiveInfo> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return HashMap::new();
    };
    let map = header_index_map(&header);
    let mut out = HashMap::new();
    for row in rows {
        let Some(weapon_detail_type) = cell_u16(&row, &map, "WeaponDetailType") else {
            continue;
        };
        out.entry(weapon_detail_type)
            .or_insert(WeaponEffectActiveInfo {
                weapon_detail_type,
                active_ani_on_horse: cell_str_auto(&row, &map, "ActiveAniOnHorse"),
                active_ani_not_on_horse: cell_str_auto(&row, &map, "ActiveAniNotOnHorse"),
                active_sound_delay: cell_u32(&row, &map, "ActiveSoundDelay").unwrap_or(0),
                active_effect_delay: cell_u32(&row, &map, "ActiveEffectDelay").unwrap_or(0),
            });
    }
    out
}

fn parse_weapon_effect_attributes(bytes: &[u8]) -> Vec<WeaponEffectAttributeRow> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return Vec::new();
    };
    let map = header_index_map(&header);
    let mut out = Vec::new();
    for row in rows {
        let Some(max_level) = cell_u8(&row, &map, "MaxLevel") else {
            continue;
        };
        let attributes = std::array::from_fn(|i| {
            let n = i + 1;
            let key = cell_str_auto(&row, &map, &format!("Attribute_{n}"));
            if key.is_empty() {
                None
            } else {
                Some((key, cell_str_auto(&row, &map, &format!("Value_{n}"))))
            }
        });
        out.push(WeaponEffectAttributeRow {
            max_level,
            attributes,
            description: cell_str_tcvn3(&row, &map, "Description"),
        });
    }
    out
}

fn parse_weapon_effect_matches(bytes: &[u8]) -> HashMap<u32, WeaponEffectMatchRow> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return HashMap::new();
    };
    let map = header_index_map(&header);
    let mut out = HashMap::new();
    for row in rows {
        let Some(weapon_effect_id) = cell_u32(&row, &map, "WeaponEffectId") else {
            continue;
        };
        let mut pairs = Vec::new();
        for idx in 1..=9 {
            let s = cell_str_auto(&row, &map, &format!("Attribute_{idx}"));
            if let Some((a, b)) = s.split_once(',') {
                if let (Ok(aid), Ok(lv)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>()) {
                    pairs.push((aid, lv));
                }
            }
        }
        out.entry(weapon_effect_id).or_insert(WeaponEffectMatchRow {
            weapon_effect_id,
            pairs,
        });
    }
    out
}

fn parse_weapon_effect_displays(bytes: &[u8]) -> HashMap<(u32, u32), WeaponEffectDisplayRow> {
    let mut rows = split_tsv_lines(bytes);
    let Some(header) = rows.next() else {
        return HashMap::new();
    };
    let map = header_index_map(&header);
    let mut out = HashMap::new();
    for row in rows {
        let (Some(weapon_effect_id), Some(weapon_id)) = (
            cell_u32(&row, &map, "WeaponEffectId"),
            cell_u32(&row, &map, "WeaponId"),
        ) else {
            continue;
        };
        out.entry((weapon_effect_id, weapon_id))
            .or_insert(WeaponEffectDisplayRow {
                weapon_effect_id,
                weapon_id,
                effect_left: cell_str_auto(&row, &map, "WeaponEffectFile_left"),
                left_offset: [
                    parse_f32_cell(&row, &map, "fx_left"),
                    parse_f32_cell(&row, &map, "fy_left"),
                    parse_f32_cell(&row, &map, "fz_left"),
                ],
                effect_right: cell_str_auto(&row, &map, "WeaponEffectFile_right"),
                right_offset: [
                    parse_f32_cell(&row, &map, "fx_right"),
                    parse_f32_cell(&row, &map, "fy_right"),
                    parse_f32_cell(&row, &map, "fz_right"),
                ],
            });
    }
    out
}

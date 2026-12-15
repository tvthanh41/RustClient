use crate::catalog::{parse_c_atoi, parse_i32_pair_bytes};
use crate::enhance::{
    EquipEnhanceKind, MagicDescCatalog, BADGE_ENHANCE_TAB_PATH, CAPE_ENHANCE_TAB_PATH,
    CAP_ENHANCE_TAB_PATH, CLOTH_ENHANCE_TAB_PATH, FOOT_ENHANCE_TAB_PATH, MAGICDESC_INI_PATH,
    SHOE_ENHANCE_TAB_PATH,
};
use crate::{ItemInstance, ItemTemplate};
use jx2_data::{load_tab_bytes_from_vfs, load_tab_from_vfs, tcvn3_to_utf8, DataError, TabDocument};
use jx2_vfs::Vfs;
use std::collections::HashMap;

const ITEM_ATTRIBUTE_TABLE_PATH: &str = r"\settings\item\item_attribute.txt";
const WEAPON_ENHANCE_TABLE_PATH: &str = r"\settings\item\enhance\weapon_enhance.txt";
const LEGACY_ENHANCE_CAP: u8 = 15;
const SUB_EFFECT_COUNT: usize = 3;
const SUB_EFFECT_COL_BASE: usize = 8;
const SUB_EFFECT_COL_STRIDE: usize = 4;
const DESC_TEMPLATE_COL: usize = 20;
const DESC_TEMPLATE_COL_54: usize = 44;
const UPDATE_C_ATTRIBUTE_COLS: usize = 54;
const DESC_TEMPLATE_HEADER: &str = "Miêu tả";
const MIN_FULL_ATTRIBUTE_COLS: usize = 30;

/// Errors returned when loading or validating item attribute tables.
#[derive(Debug, thiserror::Error)]
pub enum ItemAttributeTableError {
    #[error("cannot load item attribute table {path}: {source}")]
    Table {
        path: &'static str,
        #[source]
        source: DataError,
    },
    #[error("invalid schema in {path} (row {row:?}, column {column}): {reason}")]
    Schema {
        path: &'static str,
        row: Option<usize>,
        column: &'static str,
        reason: String,
    },
}

/// Contains the two raw enhancement terms from one weapon-table row (0x00560e90).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponEnhancementRow {
    pub out_enhance: i32,
    pub inter_enhance: i32,
}

#[derive(Debug, Clone)]
struct ItemAttributeSubEffect {
    trigger: i32,
    key: String,
    base: i32,
    step: i32,
}

#[derive(Debug, Clone)]
struct ItemAttributeEntry {
    sub_effects: [Option<ItemAttributeSubEffect>; SUB_EFFECT_COUNT],
    min_lv: i32,
    max_lv: i32,
    is_fixed: bool,
    desc_template: Option<String>,
}

/// Loaded item attribute and weapon/armor enhancement tables.
#[derive(Debug, Clone)]
pub struct ItemAttributeTables {
    item_attributes: HashMap<u16, ItemAttributeEntry>,
    weapon_enhance: HashMap<u8, WeaponEnhancementRow>,
    armor_enhance: HashMap<EquipEnhanceKind, HashMap<u8, WeaponEnhancementRow>>,
    magic_desc: Option<MagicDescCatalog>,
}

impl ItemAttributeTables {
    /// Loads item attribute and weapon enhancement tables from the selected VFS (0x0052be72, 0x00560e90).
    /// Armor/accessory enhance tables and `\settings\magicdesc.ini` are loaded optionally when present.
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, ItemAttributeTableError> {
        let item_attr_bytes =
            load_tab_bytes_from_vfs(vfs, ITEM_ATTRIBUTE_TABLE_PATH).map_err(|source| {
                ItemAttributeTableError::Table {
                    path: ITEM_ATTRIBUTE_TABLE_PATH,
                    source,
                }
            })?;
        let weapon_doc = load_tab_from_vfs(vfs, WEAPON_ENHANCE_TABLE_PATH).map_err(|source| {
            ItemAttributeTableError::Table {
                path: WEAPON_ENHANCE_TABLE_PATH,
                source,
            }
        })?;

        let item_attributes = parse_item_attribute_table_bytes(&item_attr_bytes)?;
        let weapon_enhance =
            parse_weapon_enhance_table_for(&weapon_doc, WEAPON_ENHANCE_TABLE_PATH)?;

        let mut armor_enhance = HashMap::new();
        for (kind, path) in [
            (EquipEnhanceKind::Cap, CAP_ENHANCE_TAB_PATH),
            (EquipEnhanceKind::Cloth, CLOTH_ENHANCE_TAB_PATH),
            (EquipEnhanceKind::Shoe, SHOE_ENHANCE_TAB_PATH),
            (EquipEnhanceKind::Cape, CAPE_ENHANCE_TAB_PATH),
            (EquipEnhanceKind::Badge, BADGE_ENHANCE_TAB_PATH),
            (EquipEnhanceKind::Foot, FOOT_ENHANCE_TAB_PATH),
        ] {
            match load_tab_from_vfs(vfs, path) {
                Ok(doc) => {
                    armor_enhance.insert(kind, parse_weapon_enhance_table_for(&doc, path)?);
                }
                Err(DataError::FileNotFound(_)) => {}
                Err(source) => return Err(ItemAttributeTableError::Table { path, source }),
            }
        }

        let magic_desc = match load_tab_bytes_from_vfs(vfs, MAGICDESC_INI_PATH) {
            Ok(bytes) => Some(MagicDescCatalog::from_ini_bytes(&bytes)),
            Err(DataError::FileNotFound(_)) => None,
            Err(source) => {
                return Err(ItemAttributeTableError::Table {
                    path: MAGICDESC_INI_PATH,
                    source,
                })
            }
        };

        Ok(Self {
            item_attributes,
            weapon_enhance,
            armor_enhance,
            magic_desc,
        })
    }

    /// Returns the raw enhancement row for `level` when within the legacy `1..=15` cap (0x00561098, 0x0084ea6d).
    #[must_use]
    pub fn weapon_enhancement(&self, level: u8) -> Option<WeaponEnhancementRow> {
        if level == 0 || level > LEGACY_ENHANCE_CAP {
            return None;
        }
        self.weapon_enhance.get(&level).copied()
    }

    /// Returns the raw enhancement row for `kind` and `level` (`1..=15`).
    #[must_use]
    pub fn equip_enhancement(
        &self,
        kind: EquipEnhanceKind,
        level: u8,
    ) -> Option<WeaponEnhancementRow> {
        if level == 0 || level > LEGACY_ENHANCE_CAP {
            return None;
        }
        match kind {
            EquipEnhanceKind::Weapon => self.weapon_enhance.get(&level).copied(),
            other => self.armor_enhance.get(&other)?.get(&level).copied(),
        }
    }

    /// Returns the optional `\settings\magicdesc.ini` catalog when present in VFS.
    #[must_use]
    pub fn magic_desc(&self) -> Option<&MagicDescCatalog> {
        self.magic_desc.as_ref()
    }
}

fn parse_item_attribute_table_bytes(
    bytes: &[u8],
) -> Result<HashMap<u16, ItemAttributeEntry>, ItemAttributeTableError> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let mut lines = bytes
        .split(|&b| b == b'\n')
        .map(|raw| raw.strip_suffix(b"\r").unwrap_or(raw))
        .filter(|line| !line.is_empty());

    let Some(header_line) = lines.next() else {
        return Err(ItemAttributeTableError::Schema {
            path: ITEM_ATTRIBUTE_TABLE_PATH,
            row: None,
            column: "ID",
            reason: "missing column".into(),
        });
    };

    let header_cols: Vec<&[u8]> = header_line.split(|&b| b == b'\t').collect();
    let col_count = header_cols.len();
    let id_col = header_cols
        .iter()
        .position(|col| col.trim_ascii() == b"ID")
        .ok_or_else(|| ItemAttributeTableError::Schema {
            path: ITEM_ATTRIBUTE_TABLE_PATH,
            row: None,
            column: "ID",
            reason: "missing column".into(),
        })?;

    // Header-name lookup is the single source of truth (col 20 in settings.pak/shiina.pak, col 44 in 54-col update_c.pak).
    let desc_template_col = header_cols
        .iter()
        .position(|col| tcvn3_to_utf8(col).trim() == DESC_TEMPLATE_HEADER)
        .unwrap_or(if col_count == UPDATE_C_ATTRIBUTE_COLS {
            DESC_TEMPLATE_COL_54
        } else {
            DESC_TEMPLATE_COL
        });

    let (level_range_col, is_fixed_col) = if col_count >= MIN_FULL_ATTRIBUTE_COLS {
        (Some(col_count - 2), Some(col_count - 1))
    } else {
        (None, None)
    };
    let mut entries = HashMap::new();

    for line in lines {
        let cols: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        let Some(id_raw) = cols
            .get(id_col)
            .and_then(|b| std::str::from_utf8(b.trim_ascii()).ok())
        else {
            continue;
        };
        if id_raw.is_empty() {
            continue;
        }
        let Ok(id_val) = id_raw.parse::<i32>() else {
            continue;
        };
        let Ok(id) = u16::try_from(id_val) else {
            continue;
        };

        let (raw_min, raw_max) = level_range_col
            .and_then(|col| cols.get(col))
            .and_then(|b| parse_i32_pair_bytes(b))
            .unwrap_or((0, 0));
        // Clamp matches z_unpacked.exe 0x0052c156..0x0052c1b3.
        let min_lv = if (1..=7).contains(&raw_min) {
            raw_min
        } else {
            1
        };
        let max_lv = raw_max.clamp(7, 100);
        let is_fixed = is_fixed_col
            .and_then(|col| cols.get(col))
            .map(|b| parse_c_atoi(b))
            .is_some_and(|v| v != 0);

        let sub_effects = std::array::from_fn(|k| {
            let base_col = SUB_EFFECT_COL_BASE + k * SUB_EFFECT_COL_STRIDE;
            let key_bytes = cols.get(base_col + 2)?.trim_ascii();
            if key_bytes.is_empty() {
                return None;
            }
            let key = String::from_utf8_lossy(key_bytes).into_owned();
            let trigger = cols.get(base_col + 1).map(|b| parse_c_atoi(b)).unwrap_or(0);
            let (base, step) = cols
                .get(base_col + 3)
                .and_then(|b| parse_i32_pair_bytes(b))
                .unwrap_or((0, 0));
            Some(ItemAttributeSubEffect {
                trigger,
                key,
                base,
                step,
            })
        });

        let desc_template = cols
            .get(desc_template_col)
            .map(|b| tcvn3_to_utf8(b).trim().to_string())
            .filter(|s| !s.is_empty());

        // First-wins matches legacy std::map insertion at 0x0052c02a.
        entries.entry(id).or_insert(ItemAttributeEntry {
            sub_effects,
            min_lv,
            max_lv,
            is_fixed,
            desc_template,
        });
    }

    Ok(entries)
}

fn require_column(
    doc: &TabDocument,
    path: &'static str,
    column: &'static str,
) -> Result<usize, ItemAttributeTableError> {
    doc.find_column(column)
        .ok_or_else(|| ItemAttributeTableError::Schema {
            path,
            row: None,
            column,
            reason: "missing column".to_string(),
        })
}

fn parse_cell_i32(
    doc: &TabDocument,
    path: &'static str,
    row_idx: usize,
    col_idx: usize,
    column: &'static str,
) -> Result<i32, ItemAttributeTableError> {
    let raw = doc
        .get_str(row_idx, col_idx)
        .map(str::trim)
        .ok_or_else(|| ItemAttributeTableError::Schema {
            path,
            row: Some(row_idx + 1),
            column,
            reason: "missing cell".to_string(),
        })?;
    if raw.is_empty() {
        return Err(ItemAttributeTableError::Schema {
            path,
            row: Some(row_idx + 1),
            column,
            reason: "empty cell".to_string(),
        });
    }
    raw.parse::<i32>()
        .map_err(|err| ItemAttributeTableError::Schema {
            path,
            row: Some(row_idx + 1),
            column,
            reason: format!("invalid integer '{raw}': {err}"),
        })
}

fn parse_weapon_enhance_table_for(
    doc: &TabDocument,
    path: &'static str,
) -> Result<HashMap<u8, WeaponEnhancementRow>, ItemAttributeTableError> {
    let enhance_col = require_column(doc, path, "EnhanceNum")?;
    let out_col = require_column(doc, path, "OutEnhance")?;
    let inter_col = require_column(doc, path, "InterEnhance")?;

    let mut rows = HashMap::with_capacity(doc.row_count());
    for row_idx in 0..doc.row_count() {
        let level_raw = parse_cell_i32(doc, path, row_idx, enhance_col, "EnhanceNum")?;
        let level = u8::try_from(level_raw)
            .ok()
            .filter(|&v| v >= 1)
            .ok_or_else(|| ItemAttributeTableError::Schema {
                path,
                row: Some(row_idx + 1),
                column: "EnhanceNum",
                reason: format!("EnhanceNum {level_raw} outside 1..=255"),
            })?;

        let out_enhance = parse_cell_i32(doc, path, row_idx, out_col, "OutEnhance")?;
        let inter_enhance = parse_cell_i32(doc, path, row_idx, inter_col, "InterEnhance")?;

        if rows
            .insert(
                level,
                WeaponEnhancementRow {
                    out_enhance,
                    inter_enhance,
                },
            )
            .is_some()
        {
            return Err(ItemAttributeTableError::Schema {
                path,
                row: Some(row_idx + 1),
                column: "EnhanceNum",
                reason: format!("duplicate EnhanceNum {level}"),
            });
        }
    }

    Ok(rows)
}

/// Evaluation context passed when resolving an item's attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemAttributeContext {
    pub equipped: bool,
    pub trigger_active: Option<bool>,
}

/// Serviceability derived from an item's current durability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurabilityCondition {
    Unknown,
    Serviceable,
    Broken,
}

/// Resolved durability state for an item instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemDurability {
    Unknown,
    Known {
        current: u16,
        maximum: u16,
        condition: DurabilityCondition,
    },
}

/// Activation state of a resolved item affix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemAffixState {
    Unknown,
    Inactive,
    Active,
}

/// One resolved affix line on an item instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedItemAffix {
    pub name: String,
    pub value: i32,
    pub state: ItemAffixState,
}

/// One localized affix line resolved from an `item_attribute.txt` slot (`0x00430080..0x00431580`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormattedItemAffix {
    pub text: String,
    pub state: ItemAffixState,
}

/// Substitutes `/1`, `/2`, `/3` in an `item_attribute.txt` `Miêu tả` template; a missing value leaves its placeholder untouched.
#[must_use]
pub fn format_attribute_template(template: &str, values: &[i32]) -> String {
    let mut out = template.to_string();
    for (idx, tag) in ["/1", "/2", "/3"].into_iter().enumerate() {
        if let Some(&val) = values.get(idx) {
            out = out.replace(tag, &val.to_string());
        }
    }
    out.trim().to_string()
}

/// Resolved equipped damage contribution for a weapon item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquippedDamage {
    Unknown,
    Disabled,
    Active {
        outer: (i32, i32),
        inner: (i32, i32),
    },
}

/// Gu insect (`genre=2, detail=0x10`) decoded fields (`z_unpacked.exe 0x004e6a58..0x004e6afc`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuItemAttributes {
    pub lifespan: i16,
    pub hunger: i16,
    pub stats: [u16; 4],
    pub packed_params: [u8; 4],
}

/// Pet (`genre=2, detail=0x14`) decoded fields (`z_unpacked.exe 0x004e6b32..0x004e6bd0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PetItemAttributes {
    pub exp_or_dur: u16,
    pub skill: u16,
    pub tier: u8,
    pub param_60: u8,
    pub param_64: u16,
}

/// Aggregated attribute resolution result for an item instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedItemAttributes {
    pub durability: ItemDurability,
    pub enhancement_level: Option<u8>,
    pub affixes: Vec<ResolvedItemAffix>,
    pub formatted_affixes: Vec<FormattedItemAffix>,
    pub equipped_damage: EquippedDamage,
    pub luck: Option<u32>,
    pub expire_time: Option<u32>,
    pub has_expire_flag: bool,
    pub generator_param: Option<[u8; 28]>,
    pub random_seed: Option<u32>,
    pub extra_param: Option<[u8; 6]>,
    pub lingqi: Option<u16>,
    pub max_lingqi: Option<u16>,
    pub lingshi_max_dur: Option<u16>,
    pub bagua_suit_id: Option<u32>,
    pub armory_param: Option<u32>,
    pub gu: Option<GuItemAttributes>,
    pub pet: Option<PetItemAttributes>,
}

/// Applies iterative compounding weapon enhancement over levels 1..=enhance.min(15) (0x00564070).
#[must_use]
pub fn calc_weapon_enhanced_damage(
    base_min: i32,
    base_max: i32,
    enhance: u8,
    tables: &ItemAttributeTables,
) -> (i32, i32) {
    apply_weapon_enhancement_loop(base_min, base_max, enhance, tables, |row| row.out_enhance)
}

fn calc_weapon_enhanced_pair(
    base_outer: (i32, i32),
    base_inner: (i32, i32),
    enhance: u8,
    tables: &ItemAttributeTables,
) -> ((i32, i32), (i32, i32)) {
    let outer = apply_weapon_enhancement_loop(base_outer.0, base_outer.1, enhance, tables, |row| {
        row.out_enhance
    });
    let inner = apply_weapon_enhancement_loop(base_inner.0, base_inner.1, enhance, tables, |row| {
        row.inter_enhance
    });
    (outer, inner)
}

fn apply_weapon_enhancement_loop(
    base_min: i32,
    base_max: i32,
    enhance: u8,
    tables: &ItemAttributeTables,
    pct_fn: impl Fn(WeaponEnhancementRow) -> i32,
) -> (i32, i32) {
    let mut lo = base_min;
    let mut hi = base_max;
    for lv in 1..=enhance.min(LEGACY_ENHANCE_CAP) {
        let Some(row) = tables.weapon_enhancement(lv) else {
            break;
        };
        let pct = pct_fn(row);
        if hi > 0 {
            let add_hi = (pct * hi) / 100;
            hi += if add_hi > 0 { add_hi } else { 1 };
        }
        if lo > 0 {
            let add_lo = (pct * lo) / 100;
            lo += if add_lo > 0 { add_lo } else { 1 };
        }
    }
    (lo, hi)
}

// See docs/evidence/item-attributes-and-durability.md (Shiina.dll!g_Random at 0x100da750).
struct ShiinaRng {
    seed: u32,
}

impl ShiinaRng {
    fn new(seed: u32) -> Self {
        Self { seed }
    }

    fn next(&mut self, max_val: u32) -> u32 {
        if max_val == 0 {
            return 0;
        }
        self.seed = self.seed.wrapping_mul(0x0f25).wrapping_add(0x7385);
        self.seed % max_val
    }
}

fn eval_curve(base: i32, step: i32, min_lv: i32, lv: i32) -> i32 {
    if lv < min_lv {
        0
    } else {
        base + (lv - min_lv) * step
    }
}

fn compute_affix_value(
    sub: &ItemAttributeSubEffect,
    min_lv: i32,
    is_fixed: bool,
    magic_level: i32,
    rng: &mut ShiinaRng,
) -> i32 {
    let hi = eval_curve(sub.base, sub.step, min_lv, magic_level);
    let lo = if magic_level <= 1 {
        hi / 2
    } else {
        eval_curve(sub.base, sub.step, min_lv, magic_level - 1)
    };
    if is_fixed {
        (hi / 10).max(1)
    } else {
        let max_val = u32::try_from(hi.saturating_sub(lo)).unwrap_or(0);
        let r = rng.next(max_val) as i32;
        ((lo + r) / 10 + 1).max(1)
    }
}

fn resolve_affix_state(
    context: ItemAttributeContext,
    condition: DurabilityCondition,
    trigger: i32,
) -> ItemAffixState {
    if !context.equipped || condition == DurabilityCondition::Broken {
        ItemAffixState::Inactive
    } else if trigger == 0 || context.trigger_active == Some(true) {
        ItemAffixState::Active
    } else if context.trigger_active.is_none() {
        ItemAffixState::Unknown
    } else {
        ItemAffixState::Inactive
    }
}

fn read_u16_le(fields: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([fields[offset], fields[offset + 1]])
}

fn read_u32_le(fields: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        fields[offset],
        fields[offset + 1],
        fields[offset + 2],
        fields[offset + 3],
    ])
}

/// Resolves verified item durability, enhancement, affixes, and weapon damage (0x00503af0).
#[must_use]
pub fn resolve_item_attributes(
    tables: &ItemAttributeTables,
    template: Option<&ItemTemplate>,
    item: &ItemInstance,
    context: ItemAttributeContext,
) -> ResolvedItemAttributes {
    let Some(details) = &item.details else {
        return ResolvedItemAttributes {
            durability: ItemDurability::Unknown,
            enhancement_level: None,
            affixes: Vec::new(),
            formatted_affixes: Vec::new(),
            equipped_damage: if context.equipped {
                EquippedDamage::Unknown
            } else {
                EquippedDamage::Disabled
            },
            luck: None,
            expire_time: None,
            has_expire_flag: false,
            generator_param: None,
            random_seed: None,
            extra_param: None,
            lingqi: None,
            max_lingqi: None,
            lingshi_max_dur: None,
            bagua_suit_id: None,
            armory_param: None,
            gu: None,
            pet: None,
        };
    };

    let fields = &details.fields;
    let luck = Some(read_u32_le(fields, 0x05));
    let flags = read_u32_le(fields, 0x15);
    let identified = (flags & 0x1) != 0;
    let enhance = fields[0x19];
    let enhancement_level = if identified && enhance > 0 {
        Some(enhance)
    } else {
        None
    };
    let expire_raw = read_u32_le(fields, 0x22);
    let has_expire_flag = expire_raw != 0;
    let expire_time = has_expire_flag.then_some(expire_raw);
    let mut generator_param_bytes = [0u8; 28];
    generator_param_bytes.copy_from_slice(&fields[0x2b..0x47]);
    let random_seed = Some(read_u32_le(fields, 0x47));
    let mut extra_param_bytes = [0u8; 6];
    extra_param_bytes.copy_from_slice(&fields[0x4b..0x51]);

    // Books (`0/0x6b`, `0/0x70`) reuse fields[0x09..0x15] for affinities/pages/skill level and
    // fields[0x1a..0x22] for socketed `yếu quyết` particulars; see docs/evidence/f5-book-appendices-and-subbook.md.
    let is_book = item.key.genre == 0 && matches!(item.key.detail, 0x6b | 0x70);
    let is_armory = item.key.genre == 0 && matches!(item.key.detail, 0x71..=0x75);
    let is_gu = item.key.genre == 2 && item.key.detail == 0x10;
    let is_lingshi = item.key.genre == 2 && item.key.detail == 0x12;
    let is_pet = item.key.genre == 2 && item.key.detail == 0x14;

    let (durability, condition) = if is_armory {
        let maximum = read_u16_le(fields, 0x1a);
        let current = maximum;
        let condition = if current == 0 {
            DurabilityCondition::Broken
        } else {
            DurabilityCondition::Serviceable
        };
        (
            ItemDurability::Known {
                current,
                maximum,
                condition,
            },
            condition,
        )
    } else if item.key.genre == 0 && !is_book {
        let maximum = read_u16_le(fields, 0x1a);
        let current = read_u16_le(fields, 0x1c);
        let condition = if current == 0 {
            DurabilityCondition::Broken
        } else {
            DurabilityCondition::Serviceable
        };
        (
            ItemDurability::Known {
                current,
                maximum,
                condition,
            },
            condition,
        )
    } else {
        (ItemDurability::Unknown, DurabilityCondition::Serviceable)
    };

    let mut affixes = Vec::new();
    let mut formatted_affixes = Vec::new();
    if identified && !is_book && !is_gu && !is_lingshi {
        for i in 0..3 {
            let raw_id = read_u16_le(fields, 0x09 + i * 2);
            let raw_lv = read_u16_le(fields, 0x0f + i * 2);
            let magic_id = raw_id & 0x3fff;
            if magic_id == 0 || magic_id == 0x3fff {
                continue;
            }
            let Some(entry) = tables.item_attributes.get(&magic_id) else {
                continue;
            };
            let magic_level = i32::from(raw_lv >> 11);
            if magic_level < 1 || magic_level > entry.max_lv {
                continue;
            }
            let magic_value_seed = u32::from(raw_lv & 0x7ff);
            let mut rng = ShiinaRng::new(magic_value_seed);

            let mut slot_values = Vec::new();
            let mut slot_states = Vec::new();
            let mut slot_fallbacks = Vec::new();
            for sub in entry.sub_effects.iter().flatten() {
                let value =
                    compute_affix_value(sub, entry.min_lv, entry.is_fixed, magic_level, &mut rng);
                let state = resolve_affix_state(context, condition, sub.trigger);
                affixes.push(ResolvedItemAffix {
                    name: sub.key.clone(),
                    value,
                    state,
                });
                slot_values.push(value);
                slot_states.push(state);
                slot_fallbacks.push((&sub.key, value, state));
            }

            if !slot_values.is_empty() {
                if let Some(tpl) = entry.desc_template.as_deref() {
                    let state = if slot_states.iter().all(|&s| s == ItemAffixState::Active) {
                        ItemAffixState::Active
                    } else if slot_states.contains(&ItemAffixState::Inactive) {
                        ItemAffixState::Inactive
                    } else {
                        ItemAffixState::Unknown
                    };
                    formatted_affixes.push(FormattedItemAffix {
                        text: format_attribute_template(tpl, &slot_values),
                        state,
                    });
                } else {
                    for (key, val, state) in slot_fallbacks {
                        let text = if val < 0 {
                            format!("{key}: {val}")
                        } else {
                            format!("{key}: +{val}")
                        };
                        formatted_affixes.push(FormattedItemAffix { text, state });
                    }
                }
            }
        }
    }

    let base_damage = template.and_then(|t| match (t.outer_damage(), t.inner_damage()) {
        (None, None) => None,
        (outer, inner) => Some((outer.unwrap_or((0, 0)), inner.unwrap_or((0, 0)))),
    });

    let equipped_damage = if !context.equipped
        || condition == DurabilityCondition::Broken
        || !(item.key.genre == 0 && item.key.detail < 15)
    {
        EquippedDamage::Disabled
    } else if let Some((base_outer, base_inner)) = base_damage {
        let (outer, inner) = calc_weapon_enhanced_pair(
            base_outer,
            base_inner,
            enhancement_level.unwrap_or(0),
            tables,
        );
        EquippedDamage::Active { outer, inner }
    } else {
        EquippedDamage::Unknown
    };

    let mut lingqi = None;
    let mut max_lingqi = None;
    let mut lingshi_max_dur = None;
    let mut bagua_suit_id = None;
    let mut armory_param = None;
    let mut gu = None;
    let mut pet = None;

    if is_gu {
        gu = Some(GuItemAttributes {
            lifespan: i16::from_le_bytes([fields[0x09], fields[0x0a]]),
            hunger: i16::from_le_bytes([fields[0x0b], fields[0x0c]]),
            stats: [
                read_u16_le(fields, 0x0d),
                read_u16_le(fields, 0x0f),
                read_u16_le(fields, 0x11),
                read_u16_le(fields, 0x13),
            ],
            packed_params: [fields[0x1b], fields[0x1a], fields[0x1d], fields[0x1c]],
        });
    } else if is_lingshi {
        lingqi = Some(read_u16_le(fields, 0x1e));
        max_lingqi = Some(1);
        lingshi_max_dur = Some(1);
    } else if is_pet {
        pet = Some(PetItemAttributes {
            exp_or_dur: read_u16_le(fields, 0x1c),
            skill: read_u16_le(fields, 0x1a),
            tier: fields[0x1f],
            param_60: fields[0x1e],
            param_64: read_u16_le(fields, 0x20),
        });
    } else if is_armory {
        armory_param = Some(u32::from(read_u16_le(fields, 0x1c)));
    } else if !is_book {
        // Wire bit 0x10000 maps to internal 0x200000; internal 0x10000 is the composite sub-item container flag.
        if item.attached_sub_items().is_empty() {
            lingqi = Some(read_u16_le(fields, 0x1e));
            max_lingqi = Some(read_u16_le(fields, 0x20));
        } else {
            bagua_suit_id = Some(read_u32_le(fields, 0x1e));
        }
    }

    ResolvedItemAttributes {
        durability,
        enhancement_level,
        affixes,
        formatted_affixes,
        equipped_damage,
        luck,
        expire_time,
        has_expire_flag,
        generator_param: Some(generator_param_bytes),
        random_seed,
        extra_param: Some(extra_param_bytes),
        lingqi,
        max_lingqi,
        lingshi_max_dur,
        bagua_suit_id,
        armory_param,
        gu,
        pet,
    }
}

use jx2_data::{load_tab_from_vfs, DataError, TabDocument};
use jx2_vfs::Vfs;
use std::collections::HashMap;

const ITEM_ATTRIBUTE_TABLE_PATH: &str = r"\settings\item\item_attribute.txt";
const WEAPON_ENHANCE_TABLE_PATH: &str = r"\settings\item\enhance\weapon_enhance.txt";
const LEGACY_ENHANCE_CAP: u8 = 15;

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

/// Loaded item attribute and weapon enhancement tables.
#[derive(Debug, Clone)]
pub struct ItemAttributeTables {
    #[allow(dead_code)] // Consumed by TASK-14-05-02 attribute resolution.
    item_attribute: TabDocument,
    weapon_enhance: HashMap<u8, WeaponEnhancementRow>,
}

impl ItemAttributeTables {
    /// Loads item attribute and weapon enhancement tables from the selected VFS (0x0052be72, 0x00560e90).
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, ItemAttributeTableError> {
        let item_attribute =
            load_tab_from_vfs(vfs, ITEM_ATTRIBUTE_TABLE_PATH).map_err(|source| {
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

        let weapon_enhance = parse_weapon_enhance_table(&weapon_doc)?;
        Ok(Self {
            item_attribute,
            weapon_enhance,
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

fn parse_weapon_enhance_table(
    doc: &TabDocument,
) -> Result<HashMap<u8, WeaponEnhancementRow>, ItemAttributeTableError> {
    let enhance_col = require_column(doc, WEAPON_ENHANCE_TABLE_PATH, "EnhanceNum")?;
    let out_col = require_column(doc, WEAPON_ENHANCE_TABLE_PATH, "OutEnhance")?;
    let inter_col = require_column(doc, WEAPON_ENHANCE_TABLE_PATH, "InterEnhance")?;

    let mut rows = HashMap::with_capacity(doc.row_count());
    for row_idx in 0..doc.row_count() {
        let level_raw = parse_cell_i32(
            doc,
            WEAPON_ENHANCE_TABLE_PATH,
            row_idx,
            enhance_col,
            "EnhanceNum",
        )?;
        let level = u8::try_from(level_raw)
            .ok()
            .filter(|&v| v >= 1)
            .ok_or_else(|| ItemAttributeTableError::Schema {
                path: WEAPON_ENHANCE_TABLE_PATH,
                row: Some(row_idx + 1),
                column: "EnhanceNum",
                reason: format!("EnhanceNum {level_raw} outside 1..=255"),
            })?;

        let out_enhance = parse_cell_i32(
            doc,
            WEAPON_ENHANCE_TABLE_PATH,
            row_idx,
            out_col,
            "OutEnhance",
        )?;
        let inter_enhance = parse_cell_i32(
            doc,
            WEAPON_ENHANCE_TABLE_PATH,
            row_idx,
            inter_col,
            "InterEnhance",
        )?;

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
                path: WEAPON_ENHANCE_TABLE_PATH,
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

/// Resolved equipped damage contribution for a weapon item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquippedDamage {
    Unknown,
    Disabled,
    Active { outer: i32, inner: i32 },
}

/// Aggregated attribute resolution result for an item instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedItemAttributes {
    pub durability: ItemDurability,
    pub enhancement_level: Option<u8>,
    pub affixes: Vec<ResolvedItemAffix>,
    pub equipped_damage: EquippedDamage,
}

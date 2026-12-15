use jx2_data::{load_tab_bytes_from_vfs, tcvn3_to_utf8, DataError};
use jx2_vfs::Vfs;
use std::collections::HashMap;

const T1_ITEM_TABLE_PATHS: [&str; 29] = [
    r"\settings\item\book.txt",
    r"\settings\item\cloth.txt",
    r"\settings\item\cap.txt",
    r"\settings\item\weapon.txt",
    r"\settings\item\shoe.txt",
    r"\settings\item\horse.txt",
    r"\settings\item\usable.txt",
    r"\settings\item\other.txt",
    r"\settings\item\stone.txt",
    r"\settings\item\ring.txt",
    r"\settings\item\fu.txt",
    r"\settings\item\quest.txt",
    r"\settings\item\jue.txt",
    r"\settings\item\gu_matrix.txt",
    r"\settings\item\gu_insect.txt",
    r"\settings\item\pet_book.txt",
    r"\settings\item\cixiu.txt",
    r"\settings\item\pet.txt",
    r"\settings\item\cape.txt",
    r"\settings\item\foot.txt",
    r"\settings\item\badge.txt",
    r"\settings\item\gem.txt",
    r"\settings\item\skill_app.txt",
    r"\settings\item\gang_tokens.txt",
    r"\settings\item\ornament.txt",
    r"\settings\item\armory.txt",
    r"\settings\item\plate_item.txt",
    r"\settings\item\activity_item.txt",
    r"\settings\item\left_pearl.txt",
];

/// Identifies a template across item table families (legacy 0x004c5f94).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ItemKey {
    pub genre: u8,
    pub detail: u8,
    pub particular: u16,
}

/// Identifies the catalog source that failed to load or parse.
#[derive(Debug, thiserror::Error)]
pub enum ItemCatalogError {
    #[error("cannot load item catalog table {path}: {source}")]
    Table {
        path: String,
        #[source]
        source: DataError,
    },
    #[error("invalid item catalog row {path}:{line} ({reason})")]
    Row {
        path: String,
        line: usize,
        reason: String,
    },
}

/// Parsed item template fields from the legacy item tables.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ItemTemplate {
    name: String,
    weight: Option<i32>,
    price: Option<i32>,
    durability: Option<i32>,
    required_level: Option<i32>,
    stack_cap: Option<u16>,
    outer_damage: Option<(i32, i32)>,
    inner_damage: Option<(i32, i32)>,
    defense: Option<(i32, i32)>,
    description: Option<String>,
    resource_path: Option<Vec<u8>>,
    required_sex: Option<i16>,
    required_figure: i16,
    require_non_novice_or_horse_kind: i16,
    required_route: Option<i16>,
    costume_faction_type: Option<i32>,
    miji_skill_id: Option<i32>,
    miji_secondary_skill_id: Option<i32>,
    addenda_id: Option<i32>,
    sub_book_article: Option<String>,
    pearl_group_5c: Option<i32>,
    pearl_special_64: Option<u16>,
    pearl_type_60: Option<i32>,
    restores_life: bool,
    restores_mana: bool,
    has_script: bool,
    consumable_duration_secs: Option<i32>,
    script_path: Option<String>,
    trade_flag_raw: Option<i32>,
    drop_flag_raw: Option<i32>,
}

impl ItemTemplate {
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn weight(&self) -> Option<i32> {
        self.weight
    }

    #[must_use]
    pub fn price(&self) -> Option<i32> {
        self.price
    }

    #[must_use]
    pub fn durability(&self) -> Option<i32> {
        self.durability
    }

    #[must_use]
    pub fn required_level(&self) -> Option<i32> {
        self.required_level
    }

    #[must_use]
    pub fn stack_cap(&self) -> Option<u16> {
        self.stack_cap
    }

    #[must_use]
    pub fn outer_damage(&self) -> Option<(i32, i32)> {
        self.outer_damage
    }

    #[must_use]
    pub fn inner_damage(&self) -> Option<(i32, i32)> {
        self.inner_damage
    }

    /// Armor `(outer, inner)` defense from `col[8]` (`cap.txt`, `cloth.txt`, `shoe.txt` only).
    /// See `docs/evidence/item-tooltip-formatting.md`.
    #[must_use]
    pub fn defense(&self) -> Option<(i32, i32)> {
        self.defense
    }

    /// Flavor text (`Thuyết minh`) from `col[20]`, TCVN3-decoded.
    /// See `docs/evidence/item-tooltip-formatting.md`.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    #[must_use]
    pub fn resource_path(&self) -> Option<&[u8]> {
        self.resource_path.as_deref()
    }

    #[must_use]
    pub fn required_sex(&self) -> Option<i16> {
        self.required_sex
    }

    #[must_use]
    pub fn required_figure(&self) -> i16 {
        self.required_figure
    }

    #[must_use]
    pub fn require_non_novice_or_horse_kind(&self) -> i16 {
        self.require_non_novice_or_horse_kind
    }

    #[must_use]
    pub fn required_route(&self) -> Option<i16> {
        self.required_route
    }

    #[must_use]
    pub fn costume_faction_type(&self) -> Option<i32> {
        self.costume_faction_type
    }

    #[must_use]
    pub fn miji_skill_id(&self) -> Option<i32> {
        self.miji_skill_id
    }

    /// Secondary book skill ID from the second semicolon-delimited token in `book.txt` `col[7]`.
    /// See `docs/evidence/book-skill-activation-and-max-level.md`.
    #[must_use]
    pub fn miji_secondary_skill_id(&self) -> Option<i32> {
        self.miji_secondary_skill_id
    }

    /// `AddendaId` from `jue.txt` `col[7]` (`0x004c785f`), used for socketed book appendices.
    #[must_use]
    pub fn addenda_id(&self) -> Option<i32> {
        self.addenda_id
    }

    /// Sub-Book background article from `book.txt` `col[29]` on `(0, 0x70)` (`0x004c76c2`).
    #[must_use]
    pub fn sub_book_article(&self) -> Option<&str> {
        self.sub_book_article.as_deref()
    }

    #[must_use]
    pub fn pearl_group_5c(&self) -> Option<i32> {
        self.pearl_group_5c
    }

    #[must_use]
    pub fn pearl_special_64(&self) -> Option<u16> {
        self.pearl_special_64
    }

    #[must_use]
    pub fn pearl_type_60(&self) -> Option<i32> {
        self.pearl_type_60
    }

    /// True when a `(genre=1, detail=0)` consumable carries a life-restore attribute
    /// in `usable.txt` cols `7, 9, 11, 13` (0-based).
    /// See `docs/evidence/client-automation-and-pickup-seam.md` Addendum (2026-12-06).
    #[must_use]
    pub fn restores_life(&self) -> bool {
        self.restores_life
    }

    /// True when a `(genre=1, detail=0)` consumable carries a mana-restore attribute
    /// in `usable.txt` cols `7, 9, 11, 13` (0-based).
    /// See `docs/evidence/client-automation-and-pickup-seam.md` Addendum (2026-12-06).
    #[must_use]
    pub fn restores_mana(&self) -> bool {
        self.restores_mana
    }

    /// True when table column 23 (0-based) names a script (`[item+0xba4] != 0`, `0x004cff10`).
    /// See `docs/evidence/item-right-click-and-msgsel-dialog.md` §1.
    #[must_use]
    pub fn has_script(&self) -> bool {
        self.has_script
    }

    /// Script path from `col[23]` when present (`[item+0xba4]`, `0x004cff10`).
    #[must_use]
    pub fn script_path(&self) -> Option<&str> {
        self.script_path.as_deref()
    }

    /// Positive consumable effect duration in whole seconds from `usable.txt` `col[15]` (`genre == 1`).
    /// See `docs/evidence/item-tooltip-formatting.md`.
    #[must_use]
    pub fn consumable_duration_secs(&self) -> Option<i32> {
        self.consumable_duration_secs
    }

    /// Raw trade/sell flag parsed from `col[25]` (`[item+0xba8]`, `0x004064c0` / `0x004c75e6`).
    /// See `docs/evidence/item-tooltip-formatting.md`.
    #[must_use]
    pub fn trade_flag_raw(&self) -> Option<i32> {
        self.trade_flag_raw
    }

    /// Raw drop flag parsed from `col[26]` (`[item+0xbac]`, `0x004c7632`).
    /// See `docs/evidence/item-tooltip-formatting.md`.
    #[must_use]
    pub fn drop_flag_raw(&self) -> Option<i32> {
        self.drop_flag_raw
    }
}

/// Composite-key catalog of core item templates loaded from VFS tables.
#[derive(Clone, Debug, Default)]
pub struct ItemCatalog {
    templates: HashMap<ItemKey, ItemTemplate>,
}

impl ItemCatalog {
    /// Loads all 29 T1 non-surface item tables from VFS (`surface.txt` excluded).
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, ItemCatalogError> {
        let mut templates = HashMap::new();

        for path in T1_ITEM_TABLE_PATHS {
            let bytes = match load_tab_bytes_from_vfs(vfs, path) {
                Ok(raw) => raw,
                Err(DataError::FileNotFound(_)) => continue,
                Err(source) => {
                    return Err(ItemCatalogError::Table {
                        path: path.to_string(),
                        source,
                    });
                }
            };

            parse_table_into(&bytes, &mut templates);
        }

        Ok(Self { templates })
    }

    /// Looks up a template by the full key admitted at legacy 0x004c8250.
    #[must_use]
    pub fn get(&self, key: ItemKey) -> Option<&ItemTemplate> {
        self.templates.get(&key)
    }

    /// Parses one raw TSV item table into the catalog (preserving first-wins insertion).
    pub fn parse_table_bytes(&mut self, bytes: &[u8]) {
        parse_table_into(bytes, &mut self.templates);
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.templates.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }
}

fn parse_table_into(bytes: &[u8], templates: &mut HashMap<ItemKey, ItemTemplate>) {
    for (idx, raw_line) in bytes.split(|&b| b == b'\n').enumerate() {
        let line_num = idx + 1;
        if line_num == 1 {
            continue;
        }

        let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        if line.is_empty() {
            continue;
        }

        let cols: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
        if cols.len() < 4 || cols[0..4].iter().any(|cell| cell.is_empty()) {
            continue;
        }

        let genre = parse_c_atoi(cols[1]) as u8;
        let detail = parse_c_atoi(cols[2]) as u8;
        let particular = parse_c_atoi(cols[3]) as u16;
        let key = ItemKey {
            genre,
            detail,
            particular,
        };

        // First-wins insertion matches legacy std::_Tree::insert at 0x004c8250.
        if templates.contains_key(&key) {
            continue;
        }

        let name = tcvn3_to_utf8(cols[0]);
        let weight = parse_optional_int(cols.get(4).copied());
        let price = parse_optional_int(cols.get(5).copied());

        let (durability, required_level, stack_cap) = match (genre, detail) {
            (0, 0x7a) => (Some(100), parse_optional_int(cols.get(14).copied()), None),
            (0, 0x71..=0x74) => (None, parse_optional_int(cols.get(14).copied()), None),
            (0, 0x6b | 0x70) => (
                None,
                parse_optional_int(cols.get(24).copied()).map(|v| i32::from(v as i16)),
                None,
            ),
            (0, 0x77..=0x79) => (None, None, None),
            (0, _) => (
                parse_optional_int(cols.get(7).copied()),
                parse_optional_int(cols.get(14).copied()),
                None,
            ),
            (1, _) | (2, _) => {
                let cap = parse_optional_int(cols.get(6).copied())
                    .filter(|&v| v > 0)
                    .map(|v| u16::try_from(v).unwrap_or(u16::MAX));
                (None, None, cap)
            }
            _ => (None, None, None),
        };

        let (outer_damage, inner_damage) = if genre == 0 && detail < 15 {
            (
                parse_optional_range(cols.get(9).copied()),
                parse_optional_range(cols.get(10).copied()),
            )
        } else {
            (None, None)
        };

        // Defense is armor-only (`cap`/`cloth`/`shoe`); see docs/evidence/item-tooltip-formatting.md.
        let defense = if genre == 0 && matches!(detail, 100 | 101 | 103) {
            parse_optional_range(cols.get(8).copied())
        } else {
            None
        };
        // Flavor text col[20] (`Thuyết minh`) is loaded unconditionally across all 29 item tables; see docs/evidence/item-tooltip-formatting.md.
        let description = cols
            .get(20)
            .map(|c| tcvn3_to_utf8(c).trim().to_string())
            .filter(|s| !s.is_empty());

        let resource_path = cols
            .get(18)
            .copied()
            .filter(|c| !c.is_empty())
            .map(<[u8]>::to_vec);

        let mut required_sex = None;
        let mut required_figure: i16 = -1;
        let mut require_non_novice_or_horse_kind: i16 = 0;
        let mut required_route = None;
        let mut costume_faction_type = None;
        let mut miji_skill_id = None;
        let mut miji_secondary_skill_id = None;
        let mut addenda_id = None;
        let mut sub_book_article = None;
        let mut pearl_group_5c = None;
        let mut pearl_special_64 = None;
        let mut pearl_type_60 = None;

        match (genre, detail) {
            (0, 0x6b | 0x70) => {
                required_sex = Some(0);
                required_figure = -1;
                required_route = parse_optional_int(cols.get(27).copied()).map(|v| v as i16);
                let (primary, secondary) = parse_book_skill_ids(cols.get(7).copied());
                miji_skill_id = primary;
                miji_secondary_skill_id = secondary;
                if detail == 0x70 {
                    sub_book_article = cols
                        .get(29)
                        .map(|c| tcvn3_to_utf8(c).trim().to_string())
                        .filter(|s| !s.is_empty());
                }
            }
            (0, 0x7a) => {
                pearl_group_5c = parse_optional_int(cols.get(8).copied());
                pearl_special_64 = parse_optional_int(cols.get(10).copied()).map(|v| v as u16);
                pearl_type_60 = parse_optional_int(cols.get(13).copied());
                required_sex = parse_optional_int(cols.get(15).copied()).map(|v| v as i16);
                required_figure = parse_required_figure(cols.get(16).copied());
                require_non_novice_or_horse_kind = parse_non_novice_flag(&cols);
                required_route = parse_optional_int(cols.get(27).copied()).map(|v| v as i16);
            }
            (0, _) => {
                costume_faction_type = parse_optional_int(cols.get(13).copied());
                required_sex = parse_optional_int(cols.get(15).copied()).map(|v| v as i16);
                required_figure = parse_required_figure(cols.get(16).copied());
                require_non_novice_or_horse_kind = match detail {
                    0x69 => parse_optional_int(cols.get(17).copied()).unwrap_or(0) as i16,
                    0x71..=0x74 | 0x77..=0x79 => 0,
                    _ => parse_non_novice_flag(&cols),
                };
                required_route = parse_optional_int(cols.get(27).copied()).map(|v| v as i16);
            }
            (2, 0x06) => {
                required_route = parse_optional_int(cols.get(27).copied()).map(|v| v as i16);
                addenda_id = parse_optional_int(cols.get(7).copied());
            }
            _ => {}
        }

        let restores_life = genre == 1
            && detail == 0
            && [7usize, 9, 11, 13].into_iter().any(|idx| {
                cols.get(idx).is_some_and(|cell| {
                    let attr = std::str::from_utf8(cell).unwrap_or("").trim();
                    attr.eq_ignore_ascii_case("state_life_restore_per8f")
                        || attr.eq_ignore_ascii_case("state_life_per_per8f")
                        || attr.eq_ignore_ascii_case("imme_life_percent_add")
                })
            });

        let restores_mana = genre == 1
            && detail == 0
            && [7usize, 9, 11, 13].into_iter().any(|idx| {
                cols.get(idx).is_some_and(|cell| {
                    let attr = std::str::from_utf8(cell).unwrap_or("").trim();
                    attr.eq_ignore_ascii_case("state_neili_restore_per8f")
                        || attr.eq_ignore_ascii_case("state_neili_per_per8f")
                        || attr.eq_ignore_ascii_case("imme_mana_percent_add")
                })
            });

        let script_path = cols
            .get(23)
            .map(|c| c.trim_ascii())
            .filter(|c| !c.is_empty())
            .map(|c| jx2_data::decode_text(c).trim().to_string())
            .filter(|s| !s.is_empty());
        let has_script = script_path.is_some();
        // Consumable duration col[15] is loaded only for genre == 1 (`0x004c711c..0x004c7161`).
        let consumable_duration_secs = if genre == 1 {
            parse_optional_int(cols.get(15).copied()).filter(|&secs| secs > 0)
        } else {
            None
        };
        // Book initializer (`0x004cffbf..0x004d0011`, `0x004d000a`) zeroes `[item+0xba8]`.
        let trade_flag_raw = if genre == 0 && matches!(detail, 0x6b | 0x70) {
            Some(0)
        } else {
            cols.get(25).copied().map(parse_packed_flag_pair)
        };
        let drop_flag_raw = cols
            .get(26)
            .copied()
            .map(|c| parse_optional_int(Some(c)).unwrap_or(0));

        templates.insert(
            key,
            ItemTemplate {
                name,
                weight,
                price,
                durability,
                required_level,
                stack_cap,
                outer_damage,
                inner_damage,
                defense,
                description,
                resource_path,
                required_sex,
                required_figure,
                require_non_novice_or_horse_kind,
                required_route,
                costume_faction_type,
                miji_skill_id,
                miji_secondary_skill_id,
                addenda_id,
                sub_book_article,
                pearl_group_5c,
                pearl_special_64,
                pearl_type_60,
                restores_life,
                restores_mana,
                has_script,
                consumable_duration_secs,
                script_path,
                trade_flag_raw,
                drop_flag_raw,
            },
        );
    }
}

fn parse_required_figure(cell: Option<&[u8]>) -> i16 {
    parse_optional_int(cell).unwrap_or(0).wrapping_sub(1) as i16
}

fn parse_non_novice_flag(cols: &[&[u8]]) -> i16 {
    i16::from(cols.get(17).is_some_and(|c| !c.is_empty()))
}

// Parses both semicolon-delimited book skill IDs from `book.txt` `col[7]` (`0x004c6232..0x004c6340`).
// See `docs/evidence/book-skill-activation-and-max-level.md`.
fn parse_book_skill_ids(cell: Option<&[u8]>) -> (Option<i32>, Option<i32>) {
    let Some(bytes) = cell else {
        return (None, None);
    };
    let mut parts = bytes.split(|&b| b == b';');
    let primary = parts
        .next()
        .map(<[u8]>::trim_ascii)
        .filter(|part| !part.is_empty())
        .map(parse_c_atoi);
    let secondary = parts
        .next()
        .map(<[u8]>::trim_ascii)
        .filter(|part| !part.is_empty())
        .map(parse_c_atoi);
    (primary, secondary)
}

fn parse_optional_range(cell: Option<&[u8]>) -> Option<(i32, i32)> {
    parse_i32_pair_bytes(cell?)
}

fn parse_optional_int(cell: Option<&[u8]>) -> Option<i32> {
    cell.filter(|c| !c.is_empty()).map(parse_c_atoi)
}

// Legacy packed `a;b` parser at `0x004064c0` used for `col[25]` (`[item+0xba8]`).
// See `docs/evidence/item-tooltip-formatting.md`.
fn parse_packed_flag_pair(cell: &[u8]) -> i32 {
    if let Some(semi) = cell.iter().position(|&b| b == b';') {
        let p1 = cell[..semi].strip_prefix(b"\"").unwrap_or(&cell[..semi]);
        let a = parse_c_atoi(p1);
        let p2_raw = &cell[semi + 1..];
        if p2_raw.len() >= 8 {
            return 0;
        }
        let p2 = p2_raw.strip_suffix(b"\"").unwrap_or(p2_raw);
        let b = parse_c_atoi(p2);
        (b.wrapping_shl(16)).wrapping_add(a)
    } else if cell.len() < 8 {
        parse_c_atoi(cell)
    } else {
        0
    }
}

pub(crate) fn parse_i32_pair_bytes(bytes: &[u8]) -> Option<(i32, i32)> {
    let raw = bytes.trim_ascii();
    if raw.is_empty() {
        return None;
    }
    if let Some(pos) = raw.iter().position(|&b| b == b';') {
        Some((parse_c_atoi(&raw[..pos]), parse_c_atoi(&raw[pos + 1..])))
    } else {
        let val = parse_c_atoi(raw);
        Some((val, val))
    }
}

pub(crate) fn parse_c_atoi(bytes: &[u8]) -> i32 {
    let mut idx = 0;
    while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
        idx += 1;
    }
    if idx >= bytes.len() {
        return 0;
    }
    let negative = match bytes[idx] {
        b'-' => {
            idx += 1;
            true
        }
        b'+' => {
            idx += 1;
            false
        }
        _ => false,
    };
    let mut acc: i64 = 0;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        acc = acc
            .wrapping_mul(10)
            .wrapping_add(i64::from(bytes[idx] - b'0'));
        idx += 1;
    }
    let signed = if negative { acc.wrapping_neg() } else { acc };
    signed as i32
}

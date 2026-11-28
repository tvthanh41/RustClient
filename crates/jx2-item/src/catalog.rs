use jx2_data::{load_tab_bytes_from_vfs, tcvn3_to_utf8, DataError};
use jx2_vfs::Vfs;
use std::collections::HashMap;

const CORE_ITEM_TABLES: [&str; 4] = [
    r"\settings\item\weapon.txt",
    r"\settings\item\cloth.txt",
    r"\settings\item\ring.txt",
    r"\settings\item\usable.txt",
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
    resource_path: Option<Vec<u8>>,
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
    pub fn resource_path(&self) -> Option<&[u8]> {
        self.resource_path.as_deref()
    }
}

/// Composite-key catalog of core item templates loaded from VFS tables.
#[derive(Clone, Debug, Default)]
pub struct ItemCatalog {
    templates: HashMap<ItemKey, ItemTemplate>,
}

impl ItemCatalog {
    /// Loads the four core item tables (`weapon.txt`, `cloth.txt`, `ring.txt`, `usable.txt`) from VFS.
    pub fn from_vfs(vfs: &Vfs) -> Result<Self, ItemCatalogError> {
        let mut templates = HashMap::new();

        for path in CORE_ITEM_TABLES {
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

        let (durability, required_level, stack_cap) = match genre {
            0 => (
                parse_optional_int(cols.get(7).copied()),
                parse_optional_int(cols.get(14).copied()),
                None,
            ),
            1 => {
                let cap = parse_optional_int(cols.get(6).copied())
                    .filter(|&v| v > 0)
                    .map(|v| v as u16);
                (None, None, cap)
            }
            _ => (None, None, None),
        };

        let resource_path = cols
            .get(18)
            .copied()
            .filter(|c| !c.is_empty())
            .map(<[u8]>::to_vec);

        templates.insert(
            key,
            ItemTemplate {
                name,
                weight,
                price,
                durability,
                required_level,
                stack_cap,
                resource_path,
            },
        );
    }
}

fn parse_optional_int(cell: Option<&[u8]>) -> Option<i32> {
    cell.filter(|c| !c.is_empty()).map(parse_c_atoi)
}

fn parse_c_atoi(bytes: &[u8]) -> i32 {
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

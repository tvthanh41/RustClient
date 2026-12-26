use jx2_data::{load_tab_from_vfs, TabDocument};
use jx2_world::{CharmState, FairState};

/// See docs/evidence/character-progression-systems-parity.md (§3).
pub const FAIR_TABLE_PATH: &str = r"\settings\fair.txt";
pub const FAIR_STAR_TABLE_PATH: &str = r"\settings\fair_star.txt";
pub const CHARM_LEVEL_TABLE_PATH: &str = r"\settings\player\charm_level.txt";
pub const CHARM_RANK_TABLE_PATH: &str = r"\settings\player\charm_rank.txt";

fn lookup_row_by_col0(doc: &TabDocument, key: i32) -> Option<Vec<String>> {
    for row in 0..doc.row_count() {
        if doc.get_int(row, 0) == Some(key) {
            return Some(
                (0..doc.col_count())
                    .map(|c| doc.get_str(row, c).unwrap_or("").to_string())
                    .collect(),
            );
        }
    }
    None
}

#[derive(Debug, Clone, Default)]
pub struct FairCatalog {
    fair_table: TabDocument,
    fair_star_table: TabDocument,
}

impl FairCatalog {
    #[must_use]
    pub fn from_tabs(fair_table: TabDocument, fair_star_table: TabDocument) -> Self {
        Self {
            fair_table,
            fair_star_table,
        }
    }

    #[must_use]
    pub fn from_vfs_optional(vfs: &jx2_vfs::Vfs) -> Self {
        Self {
            fair_table: load_tab_from_vfs(vfs, FAIR_TABLE_PATH).unwrap_or_default(),
            fair_star_table: load_tab_from_vfs(vfs, FAIR_STAR_TABLE_PATH).unwrap_or_default(),
        }
    }

    #[must_use]
    pub fn row_counts(&self) -> (usize, usize) {
        (
            self.fair_table.row_count(),
            self.fair_star_table.row_count(),
        )
    }

    #[must_use]
    pub fn level_row(&self, level: i32) -> Option<Vec<String>> {
        lookup_row_by_col0(&self.fair_table, level)
    }

    #[must_use]
    pub fn star_row(&self, star: i32) -> Option<Vec<String>> {
        lookup_row_by_col0(&self.fair_star_table, star)
    }
}

#[derive(Debug, Clone, Default)]
pub struct CharmCatalog {
    level_table: TabDocument,
    rank_table: TabDocument,
}

impl CharmCatalog {
    #[must_use]
    pub fn from_tabs(level_table: TabDocument, rank_table: TabDocument) -> Self {
        Self {
            level_table,
            rank_table,
        }
    }

    #[must_use]
    pub fn from_vfs_optional(vfs: &jx2_vfs::Vfs) -> Self {
        Self {
            level_table: load_tab_from_vfs(vfs, CHARM_LEVEL_TABLE_PATH).unwrap_or_default(),
            rank_table: load_tab_from_vfs(vfs, CHARM_RANK_TABLE_PATH).unwrap_or_default(),
        }
    }

    #[must_use]
    pub fn row_counts(&self) -> (usize, usize) {
        (self.level_table.row_count(), self.rank_table.row_count())
    }

    #[must_use]
    pub fn level_row(&self, level: u32) -> Option<Vec<String>> {
        i32::try_from(level)
            .ok()
            .and_then(|k| lookup_row_by_col0(&self.level_table, k))
    }

    #[must_use]
    pub fn rank_row(&self, rank: u32) -> Option<Vec<String>> {
        i32::try_from(rank)
            .ok()
            .and_then(|k| lookup_row_by_col0(&self.rank_table, k))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FairView {
    pub state: FairState,
    pub level_row: Option<Vec<String>>,
    pub star_row: Option<Vec<String>>,
    pub fair_table_rows: usize,
    pub fair_star_table_rows: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharmView {
    pub state: CharmState,
    pub level_row: Option<Vec<String>>,
    pub rank_row: Option<Vec<String>>,
    pub level_table_rows: usize,
    pub rank_table_rows: usize,
}

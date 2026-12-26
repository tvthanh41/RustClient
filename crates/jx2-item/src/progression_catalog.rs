use std::collections::BTreeMap;

use jx2_data::{load_tab_bytes_from_vfs, tcvn3_to_utf8};
use jx2_vfs::Vfs;

use crate::{
    GuCatalog, GuMatrixTitleRow, GuSetting, ItemKey, LeftPearlAttrRow, LeftPearlDisassemblyRow,
    LeftPearlQuenchRow, LeftPearlRuleCatalog, LeftPearlSuitRow, PetCatalog, PetFeedInteractiveRow,
    PetFeedRow, PetLevelUpRow, PetSettings,
};

// See docs/evidence/character-progression-systems-parity.md (§3, Addendum 2026-12-18).
pub const FACTION_BOUNCE_PATH: &str = r"\settings\player\faction_bounce.txt"; // 0x84f762fc
pub const LIFE_LEVEL_INC_PATH: &str = r"\settings\player\life_level_inc.txt"; // 0x2e8dac0f
pub const MUTI_EXP_INFO_PATH: &str = r"\settings\player\muti_exp_info.txt"; // 0xbb325747
pub const REPUTATION_PATH: &str = r"\settings\player\reputation.txt"; // 0x6d556177
pub const REPUTATION_LEVEL_LIMIT_PATH: &str = r"\settings\player\reputationlevellimit.txt"; // 0x2f31d345
pub const ROUTE_UNIFORM_PATH: &str = r"\settings\player\route_uniform.txt"; // 0xa2a60a28
pub const XVX_RANK_PATH: &str = r"\settings\player\xvx_rank.txt"; // 0x8b18ca53

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactionBounceRow {
    pub level: i32,
    pub bonuses: Vec<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LifeLevelIncRow {
    pub level: i32,
    pub none_life: i32,
    pub none_mana: i32,
    pub scholar_life: i32,
    pub scholar_mana: i32,
    pub hero_life: i32,
    pub hero_mana: i32,
    pub hermit_life: i32,
    pub hermit_mana: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MutiExpInfoRow {
    pub level: i32,
    pub exp: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReputationRow {
    pub rank: usize,
    pub title: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReputationLevelLimitRow {
    pub level: i32,
    /// `None` on levels 81..=99 where the cell is blank in the PAK table.
    pub max_reputation: Option<i32>,
    /// `None` on levels 76..=99 where the cell is blank in the PAK table.
    pub max_faction_reputation: Option<i32>,
    pub daily_faction_normal: i32,
    pub daily_faction_high: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteUniformRow {
    pub route_id: usize,
    pub route_name: String,
    pub part_ids: Vec<Option<i32>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XvxRankRow {
    pub rank_type: i32,
    pub record: String,
    pub record_param: String,
    pub callback_file: String,
    pub callback_func: String,
    pub max_rank_count: i32,
    pub update_interval: i32,
    pub is_global_rank: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerRankCatalog {
    faction_bounce: BTreeMap<i32, FactionBounceRow>,
    life_level_inc: BTreeMap<i32, LifeLevelIncRow>,
    muti_exp_info: BTreeMap<i32, MutiExpInfoRow>,
    reputation: Vec<ReputationRow>,
    reputation_level_limit: BTreeMap<i32, ReputationLevelLimitRow>,
    route_uniform: Vec<RouteUniformRow>,
    xvx_rank: BTreeMap<i32, XvxRankRow>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgressionCatalog {
    pub pet: PetCatalog,
    pub gu: GuCatalog,
    pub left_pearl: LeftPearlRuleCatalog,
    pub player_rank: PlayerRankCatalog,
}

impl PlayerRankCatalog {
    #[must_use]
    pub fn load_from_vfs(vfs: &Vfs) -> Self {
        let faction_bounce = load_tab_bytes_from_vfs(vfs, FACTION_BOUNCE_PATH)
            .map(|b| parse_faction_bounce(&b))
            .unwrap_or_default();
        let life_level_inc = load_tab_bytes_from_vfs(vfs, LIFE_LEVEL_INC_PATH)
            .map(|b| parse_life_level_inc(&b))
            .unwrap_or_default();
        let muti_exp_info = load_tab_bytes_from_vfs(vfs, MUTI_EXP_INFO_PATH)
            .map(|b| parse_muti_exp_info(&b))
            .unwrap_or_default();
        let reputation = load_tab_bytes_from_vfs(vfs, REPUTATION_PATH)
            .map(|b| parse_reputation(&b))
            .unwrap_or_default();
        let reputation_level_limit = load_tab_bytes_from_vfs(vfs, REPUTATION_LEVEL_LIMIT_PATH)
            .map(|b| parse_reputation_level_limit(&b))
            .unwrap_or_default();
        let route_uniform = load_tab_bytes_from_vfs(vfs, ROUTE_UNIFORM_PATH)
            .map(|b| parse_route_uniform(&b))
            .unwrap_or_default();
        let xvx_rank = load_tab_bytes_from_vfs(vfs, XVX_RANK_PATH)
            .map(|b| parse_xvx_rank(&b))
            .unwrap_or_default();

        Self {
            faction_bounce,
            life_level_inc,
            muti_exp_info,
            reputation,
            reputation_level_limit,
            route_uniform,
            xvx_rank,
        }
    }

    #[must_use]
    pub fn faction_bounce(&self, level: i32) -> Option<&FactionBounceRow> {
        self.faction_bounce.get(&level)
    }

    #[must_use]
    pub fn life_level_inc(&self, level: i32) -> Option<&LifeLevelIncRow> {
        self.life_level_inc.get(&level)
    }

    #[must_use]
    pub fn muti_exp_info(&self, level: i32) -> Option<&MutiExpInfoRow> {
        self.muti_exp_info.get(&level)
    }

    #[must_use]
    pub fn reputation(&self, rank: usize) -> Option<&ReputationRow> {
        self.reputation.get(rank)
    }

    #[must_use]
    pub fn reputation_level_limit(&self, level: i32) -> Option<&ReputationLevelLimitRow> {
        self.reputation_level_limit.get(&level)
    }

    #[must_use]
    pub fn route_uniform(&self, route_id: usize) -> Option<&RouteUniformRow> {
        self.route_uniform.get(route_id)
    }

    #[must_use]
    pub fn xvx_rank(&self, rank_type: i32) -> Option<&XvxRankRow> {
        self.xvx_rank.get(&rank_type)
    }
}

impl ProgressionCatalog {
    #[must_use]
    pub fn load_from_vfs(vfs: &Vfs) -> Self {
        Self {
            pet: PetCatalog::load_from_vfs(vfs),
            gu: GuCatalog::load_from_vfs(vfs),
            left_pearl: LeftPearlRuleCatalog::load_from_vfs(vfs),
            player_rank: PlayerRankCatalog::load_from_vfs(vfs),
        }
    }

    #[must_use]
    pub fn pet_feed_effect(&self, key: ItemKey) -> Option<&PetFeedRow> {
        self.pet.feed_effect(key)
    }

    #[must_use]
    pub fn pet_feed_interactive(&self, id: i32) -> Option<&PetFeedInteractiveRow> {
        self.pet.feed_interactive(id)
    }

    #[must_use]
    pub fn pet_level_up(&self, level: i32) -> Option<&PetLevelUpRow> {
        self.pet.level_up(level)
    }

    #[must_use]
    pub fn pet_level_up_exp(&self, level: i32, sub_type: usize) -> Option<i32> {
        self.pet.level_up_exp(level, sub_type)
    }

    #[must_use]
    pub fn pet_settings(&self) -> &PetSettings {
        self.pet.settings()
    }

    #[must_use]
    pub fn pet_attenuation_for_vitality(&self, vitality: i32) -> Option<i32> {
        self.pet.attenuation_for_vitality(vitality)
    }

    #[must_use]
    pub fn pet_book_consume_speed(&self, level: i32) -> Option<i32> {
        self.pet.book_consume_speed(level)
    }

    #[must_use]
    pub fn pet_compose_rate(&self, total_level: i32, target_level: u8) -> Option<i32> {
        self.pet.compose_rate(total_level, target_level)
    }

    #[must_use]
    pub fn pet_compose_rate_level(&self, target_level: u8, pet_id: u32) -> Option<i32> {
        self.pet.compose_rate_level(target_level, pet_id)
    }

    #[must_use]
    pub fn gu_setting(&self) -> &GuSetting {
        self.gu.setting()
    }

    #[must_use]
    pub fn gu_matrix_title_for_life(&self, life: i32) -> Option<&GuMatrixTitleRow> {
        self.gu.matrix_title_for_life(life)
    }

    #[must_use]
    pub fn left_pearl_suit(&self, suit_id: i32, suit_lv: i32) -> Option<&LeftPearlSuitRow> {
        self.left_pearl.suit(suit_id, suit_lv)
    }

    #[must_use]
    pub fn left_pearl_attr(&self, attr_id: i32) -> Option<&LeftPearlAttrRow> {
        self.left_pearl.attr(attr_id)
    }

    #[must_use]
    pub fn left_pearl_quench(&self, quench_num: i32) -> Option<&LeftPearlQuenchRow> {
        self.left_pearl.quench(quench_num)
    }

    #[must_use]
    pub fn left_pearl_quench_max(&self, pearl_level: i32) -> Option<i32> {
        self.left_pearl.quench_max(pearl_level)
    }

    #[must_use]
    pub fn left_pearl_disassembly(
        &self,
        quench_num: i32,
        pearl_level: i32,
    ) -> Option<&LeftPearlDisassemblyRow> {
        self.left_pearl.disassembly(quench_num, pearl_level)
    }

    #[must_use]
    pub fn left_pearl_disassembly_whitelisted(&self, key: ItemKey) -> bool {
        self.left_pearl.is_disassembly_whitelisted(key)
    }

    #[must_use]
    pub fn faction_bounce(&self, level: i32) -> Option<&FactionBounceRow> {
        self.player_rank.faction_bounce(level)
    }

    #[must_use]
    pub fn life_level_inc(&self, level: i32) -> Option<&LifeLevelIncRow> {
        self.player_rank.life_level_inc(level)
    }

    #[must_use]
    pub fn muti_exp_info(&self, level: i32) -> Option<&MutiExpInfoRow> {
        self.player_rank.muti_exp_info(level)
    }

    #[must_use]
    pub fn reputation(&self, rank: usize) -> Option<&ReputationRow> {
        self.player_rank.reputation(rank)
    }

    #[must_use]
    pub fn reputation_level_limit(&self, level: i32) -> Option<&ReputationLevelLimitRow> {
        self.player_rank.reputation_level_limit(level)
    }

    #[must_use]
    pub fn route_uniform(&self, route_id: usize) -> Option<&RouteUniformRow> {
        self.player_rank.route_uniform(route_id)
    }

    #[must_use]
    pub fn xvx_rank(&self, rank_type: i32) -> Option<&XvxRankRow> {
        self.player_rank.xvx_rank(rank_type)
    }
}

fn non_empty_lines(bytes: &[u8], skip_headers: usize) -> impl Iterator<Item = &[u8]> {
    bytes
        .split(|&b| b == b'\n')
        .skip(skip_headers)
        .filter_map(|raw_line| {
            let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
            if line.iter().all(|b| b.is_ascii_whitespace()) {
                None
            } else {
                Some(line)
            }
        })
}

fn tsv_rows(bytes: &[u8], skip_headers: usize) -> impl Iterator<Item = Vec<&[u8]>> {
    non_empty_lines(bytes, skip_headers).map(|line| line.split(|&b| b == b'\t').collect())
}

fn parse_cell<T: std::str::FromStr>(cols: &[&[u8]], idx: usize) -> Option<T> {
    let raw = cols.get(idx)?;
    std::str::from_utf8(raw).ok()?.trim().parse::<T>().ok()
}

fn decode_cell(cols: &[&[u8]], idx: usize) -> String {
    cols.get(idx)
        .map(|raw| tcvn3_to_utf8(raw))
        .unwrap_or_default()
}

fn parse_faction_bounce(bytes: &[u8]) -> BTreeMap<i32, FactionBounceRow> {
    let mut out = BTreeMap::new();
    for cols in tsv_rows(bytes, 1) {
        let Some(level) = parse_cell::<i32>(&cols, 0) else {
            continue;
        };
        let bonuses = cols
            .iter()
            .skip(1)
            .map(|raw| {
                std::str::from_utf8(raw)
                    .ok()
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(0)
            })
            .collect();
        out.insert(level, FactionBounceRow { level, bonuses });
    }
    out
}

fn parse_life_level_inc(bytes: &[u8]) -> BTreeMap<i32, LifeLevelIncRow> {
    let mut out = BTreeMap::new();
    for cols in tsv_rows(bytes, 1) {
        let Some(level) = parse_cell::<i32>(&cols, 0) else {
            continue;
        };
        out.insert(
            level,
            LifeLevelIncRow {
                level,
                none_life: parse_cell::<i32>(&cols, 1).unwrap_or(0),
                none_mana: parse_cell::<i32>(&cols, 2).unwrap_or(0),
                scholar_life: parse_cell::<i32>(&cols, 3).unwrap_or(0),
                scholar_mana: parse_cell::<i32>(&cols, 4).unwrap_or(0),
                hero_life: parse_cell::<i32>(&cols, 5).unwrap_or(0),
                hero_mana: parse_cell::<i32>(&cols, 6).unwrap_or(0),
                hermit_life: parse_cell::<i32>(&cols, 7).unwrap_or(0),
                hermit_mana: parse_cell::<i32>(&cols, 8).unwrap_or(0),
            },
        );
    }
    out
}

fn parse_muti_exp_info(bytes: &[u8]) -> BTreeMap<i32, MutiExpInfoRow> {
    let mut out = BTreeMap::new();
    for cols in tsv_rows(bytes, 1) {
        let Some(level) = parse_cell::<i32>(&cols, 0) else {
            continue;
        };
        let exp = parse_cell::<i32>(&cols, 1).unwrap_or(0);
        out.insert(level, MutiExpInfoRow { level, exp });
    }
    out
}

fn parse_reputation(bytes: &[u8]) -> Vec<ReputationRow> {
    // No header row: every non-empty line at 0-based index is a TCVN3 rank title.
    non_empty_lines(bytes, 0)
        .enumerate()
        .map(|(rank, line)| ReputationRow {
            rank,
            title: tcvn3_to_utf8(line),
        })
        .collect()
}

fn parse_reputation_level_limit(bytes: &[u8]) -> BTreeMap<i32, ReputationLevelLimitRow> {
    let mut out = BTreeMap::new();
    for cols in tsv_rows(bytes, 1) {
        let Some(level) = parse_cell::<i32>(&cols, 0) else {
            continue;
        };
        out.insert(
            level,
            ReputationLevelLimitRow {
                level,
                max_reputation: parse_cell::<i32>(&cols, 1),
                max_faction_reputation: parse_cell::<i32>(&cols, 2),
                daily_faction_normal: parse_cell::<i32>(&cols, 3).unwrap_or(0),
                daily_faction_high: parse_cell::<i32>(&cols, 4).unwrap_or(0),
            },
        );
    }
    out
}

fn parse_route_uniform(bytes: &[u8]) -> Vec<RouteUniformRow> {
    tsv_rows(bytes, 1)
        .enumerate()
        .map(|(route_id, cols)| RouteUniformRow {
            route_id,
            route_name: decode_cell(&cols, 0),
            part_ids: cols
                .iter()
                .skip(1)
                .map(|raw| {
                    std::str::from_utf8(raw)
                        .ok()
                        .and_then(|s| s.trim().parse::<i32>().ok())
                })
                .collect(),
        })
        .collect()
}

fn parse_xvx_rank(bytes: &[u8]) -> BTreeMap<i32, XvxRankRow> {
    let mut out = BTreeMap::new();
    for cols in tsv_rows(bytes, 1) {
        let Some(rank_type) = parse_cell::<i32>(&cols, 0) else {
            continue;
        };
        let is_global_rank = cols
            .get(7)
            .and_then(|raw| std::str::from_utf8(raw).ok())
            .is_some_and(|s| s.trim() == "1");
        out.insert(
            rank_type,
            XvxRankRow {
                rank_type,
                record: decode_cell(&cols, 1),
                record_param: decode_cell(&cols, 2),
                callback_file: decode_cell(&cols, 3),
                callback_func: decode_cell(&cols, 4),
                max_rank_count: parse_cell::<i32>(&cols, 5).unwrap_or(0),
                update_interval: parse_cell::<i32>(&cols, 6).unwrap_or(0),
                is_global_rank,
            },
        );
    }
    out
}

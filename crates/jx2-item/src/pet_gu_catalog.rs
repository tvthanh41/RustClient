use std::collections::{BTreeMap, HashMap};

use jx2_data::{load_tab_bytes_from_vfs, tcvn3_to_utf8, IniDocument};
use jx2_vfs::Vfs;

use crate::ItemKey;

// See docs/evidence/character-progression-systems-parity.md (§3, Addendum 2026-12-18).
pub const PET_FEED_PATH: &str = r"\settings\item\pet_feed.txt"; // 0x78bfb7dd
pub const PET_FEED_INTERACTIVE_PATH: &str = r"\settings\item\pet_feed_interactive.txt"; // 0x9de42b4f
pub const PET_LEVEL_UP_PATH: &str = r"\settings\item\pet_level_up.txt"; // 0xee853607
pub const PET_SETTINGS_PATH: &str = r"\settings\item\pet_settings.ini"; // 0x6b950cdb
pub const PET_BOOK_CONSUME_SPEED_PATH: &str = r"\settings\player\pet\pet_book_consume_speed.txt"; // 0x67e3932f
pub const PET_COMPOSE_RATE_PATH: &str = r"\settings\player\pet\pet_compose_rate.txt"; // 0xecd29c89
pub const PET_COMPOSE_RATE_LEVEL_PATH: &str = r"\settings\player\pet\pet_compose_rate_level.txt"; // 0xffc70afe
pub const GU_SETTING_PATH: &str = r"\settings\item\gu_setting.ini"; // 0xa50c1a0c
pub const GU_MATRIX_TITLE_PATH: &str = r"\settings\item\gu_matrix_title.txt"; // 0x171518ca (settings.pak)

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetFeedRow {
    pub item_key: ItemKey,
    pub name: String,
    pub vitality: i32,
    pub interactive_1: Option<i32>,
    pub probability_1: i32,
    pub interactive_2: Option<i32>,
    pub probability_2: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetFeedInteractiveRow {
    pub id: i32,
    pub ani: String,
    pub ani_speed: i32,
    pub effect: String,
    pub effect_pos: String,
    pub effect_wait_time: i32,
    pub sound: String,
    pub sound_wait_time: i32,
    pub word: String,
    pub word_wait_time: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetLevelUpRow {
    pub level: i32,
    pub exp_by_sub_type: Vec<i32>, // 0-indexed for 1-based sub-types 1..=N
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PetSettings {
    pub vitality_decrease_speed: i32,
    pub exp_increase_speed: i32,
    pub max_distance: i32,
    pub max_distance_when_burst_skill: i32,
    pub expend_item_count_per_exp: i32,
    pub train_items: Vec<ItemKey>,
    pub vitality_attenuation: Vec<(i32, i32)>, // (vitality_threshold, attenuation_pct)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PetCatalog {
    feed: HashMap<ItemKey, PetFeedRow>,
    feed_interactive: BTreeMap<i32, PetFeedInteractiveRow>,
    level_up: BTreeMap<i32, PetLevelUpRow>,
    settings: PetSettings,
    book_consume_speed: BTreeMap<i32, i32>,
    compose_rate: BTreeMap<i32, [i32; 10]>,
    compose_rate_level: BTreeMap<(u8, u32), i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuSetting {
    pub init_life: i32,
    pub init_vitality: i32,
    pub init_gu_poison: i32,
    pub init_gu_blood: i32,
    pub init_gu_magic: i32,
    pub init_gu_evil: i32,
    pub init_poison_insect_produce_p: i32,
    pub init_blood_insect_produce_p: i32,
    pub init_magic_insect_produce_p: i32,
    pub init_evil_insect_produce_p: i32,
    pub init_produce_interval: i32,
    pub vitality_lvl_interval: i32,
    pub produce_delay_per_vitality_lvl: i32,
    pub life_reduce_interval: i32,
    pub vitality_reduce_interval: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuMatrixTitleRow {
    pub title: String,
    pub min_life: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuCatalog {
    setting: GuSetting,
    matrix_titles: Vec<GuMatrixTitleRow>, // sorted ascending by min_life
}

impl PetCatalog {
    #[must_use]
    pub fn load_from_vfs(vfs: &Vfs) -> Self {
        let feed = load_tab_bytes_from_vfs(vfs, PET_FEED_PATH)
            .map(|b| parse_pet_feed(&b))
            .unwrap_or_default();
        let feed_interactive = load_tab_bytes_from_vfs(vfs, PET_FEED_INTERACTIVE_PATH)
            .map(|b| parse_pet_feed_interactive(&b))
            .unwrap_or_default();
        let level_up = load_tab_bytes_from_vfs(vfs, PET_LEVEL_UP_PATH)
            .map(|b| parse_pet_level_up(&b))
            .unwrap_or_default();
        let settings = vfs
            .read(PET_SETTINGS_PATH)
            .ok()
            .and_then(|b| IniDocument::parse(&String::from_utf8_lossy(&b)).ok())
            .map(|ini| parse_pet_settings(&ini))
            .unwrap_or_default();
        let book_consume_speed = load_tab_bytes_from_vfs(vfs, PET_BOOK_CONSUME_SPEED_PATH)
            .map(|b| parse_pet_book_consume_speed(&b))
            .unwrap_or_default();
        let compose_rate = load_tab_bytes_from_vfs(vfs, PET_COMPOSE_RATE_PATH)
            .map(|b| parse_pet_compose_rate(&b))
            .unwrap_or_default();
        let compose_rate_level = load_tab_bytes_from_vfs(vfs, PET_COMPOSE_RATE_LEVEL_PATH)
            .map(|b| parse_pet_compose_rate_level(&b))
            .unwrap_or_default();

        Self {
            feed,
            feed_interactive,
            level_up,
            settings,
            book_consume_speed,
            compose_rate,
            compose_rate_level,
        }
    }

    #[must_use]
    pub fn feed_effect(&self, key: ItemKey) -> Option<&PetFeedRow> {
        self.feed.get(&key)
    }

    #[must_use]
    pub fn feed_interactive(&self, id: i32) -> Option<&PetFeedInteractiveRow> {
        self.feed_interactive.get(&id)
    }

    #[must_use]
    pub fn level_up(&self, level: i32) -> Option<&PetLevelUpRow> {
        self.level_up.get(&level)
    }

    #[must_use]
    pub fn level_up_exp(&self, level: i32, sub_type: usize) -> Option<i32> {
        if sub_type == 0 {
            return None;
        }
        self.level_up
            .get(&level)?
            .exp_by_sub_type
            .get(sub_type - 1)
            .copied()
    }

    #[must_use]
    pub fn settings(&self) -> &PetSettings {
        &self.settings
    }

    #[must_use]
    pub fn attenuation_for_vitality(&self, vitality: i32) -> Option<i32> {
        if self.settings.vitality_attenuation.is_empty() {
            return None;
        }
        self.settings
            .vitality_attenuation
            .iter()
            .find(|(thresh, _)| vitality <= *thresh)
            .map(|(_, att)| *att)
            .or_else(|| {
                self.settings
                    .vitality_attenuation
                    .last()
                    .map(|(_, att)| *att)
            })
    }

    #[must_use]
    pub fn book_consume_speed(&self, level: i32) -> Option<i32> {
        self.book_consume_speed.get(&level).copied()
    }

    #[must_use]
    pub fn compose_rate(&self, total_level: i32, target_level: u8) -> Option<i32> {
        if !(1..=10).contains(&target_level) {
            return None;
        }
        self.compose_rate
            .get(&total_level)
            .map(|rates| rates[(target_level - 1) as usize])
    }

    #[must_use]
    pub fn compose_rate_level(&self, target_level: u8, pet_id: u32) -> Option<i32> {
        self.compose_rate_level
            .get(&(target_level, pet_id))
            .copied()
    }
}

impl GuCatalog {
    #[must_use]
    pub fn load_from_vfs(vfs: &Vfs) -> Self {
        let setting = vfs
            .read(GU_SETTING_PATH)
            .ok()
            .and_then(|b| IniDocument::parse(&String::from_utf8_lossy(&b)).ok())
            .map(|ini| parse_gu_setting(&ini))
            .unwrap_or_default();
        let matrix_titles = load_tab_bytes_from_vfs(vfs, GU_MATRIX_TITLE_PATH)
            .map(|b| parse_gu_matrix_titles(&b))
            .unwrap_or_default();

        Self {
            setting,
            matrix_titles,
        }
    }

    #[must_use]
    pub fn setting(&self) -> &GuSetting {
        &self.setting
    }

    #[must_use]
    pub fn matrix_title_for_life(&self, life: i32) -> Option<&GuMatrixTitleRow> {
        self.matrix_titles.iter().rfind(|row| row.min_life <= life)
    }
}

fn tsv_rows(bytes: &[u8], skip_headers: usize) -> impl Iterator<Item = Vec<&[u8]>> {
    bytes
        .split(|&b| b == b'\n')
        .skip(skip_headers)
        .filter_map(|raw_line| {
            let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
            if line.iter().all(|b| b.is_ascii_whitespace()) {
                return None;
            }
            Some(line.split(|&b| b == b'\t').collect())
        })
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

fn parse_item_key_csv(raw: &str) -> Option<ItemKey> {
    let mut parts = raw.split(',').map(str::trim);
    let genre = parts.next()?.parse::<u8>().ok()?;
    let detail = parts.next()?.parse::<u8>().ok()?;
    let particular = parts.next()?.parse::<u16>().ok()?;
    Some(ItemKey {
        genre,
        detail,
        particular,
    })
}

fn parse_csv_i32_list(raw: &str) -> Vec<i32> {
    raw.split(',')
        .filter_map(|part| {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                None
            } else {
                trimmed.parse::<i32>().ok()
            }
        })
        .collect()
}

fn parse_pet_feed(bytes: &[u8]) -> HashMap<ItemKey, PetFeedRow> {
    let mut out = HashMap::new();
    for cols in tsv_rows(bytes, 1) {
        let (Some(genre), Some(detail), Some(particular)) = (
            parse_cell::<u8>(&cols, 0),
            parse_cell::<u8>(&cols, 1),
            parse_cell::<u16>(&cols, 2),
        ) else {
            continue;
        };
        let item_key = ItemKey {
            genre,
            detail,
            particular,
        };
        out.insert(
            item_key,
            PetFeedRow {
                item_key,
                name: decode_cell(&cols, 3),
                vitality: parse_cell::<i32>(&cols, 4).unwrap_or(0),
                interactive_1: parse_cell::<i32>(&cols, 5),
                probability_1: parse_cell::<i32>(&cols, 6).unwrap_or(0),
                interactive_2: parse_cell::<i32>(&cols, 7),
                probability_2: parse_cell::<i32>(&cols, 8).unwrap_or(0),
            },
        );
    }
    out
}

fn parse_pet_feed_interactive(bytes: &[u8]) -> BTreeMap<i32, PetFeedInteractiveRow> {
    let mut out = BTreeMap::new();
    for cols in tsv_rows(bytes, 1) {
        let Some(id) = parse_cell::<i32>(&cols, 0) else {
            continue;
        };
        // Real PAK rows 0..=3 have empty "" in cols 5 & 7; default blank numeric cells to 0.
        out.insert(
            id,
            PetFeedInteractiveRow {
                id,
                ani: decode_cell(&cols, 1),
                ani_speed: parse_cell::<i32>(&cols, 2).unwrap_or(0),
                effect: decode_cell(&cols, 3),
                effect_pos: decode_cell(&cols, 4),
                effect_wait_time: parse_cell::<i32>(&cols, 5).unwrap_or(0),
                sound: decode_cell(&cols, 6),
                sound_wait_time: parse_cell::<i32>(&cols, 7).unwrap_or(0),
                word: decode_cell(&cols, 8),
                word_wait_time: parse_cell::<i32>(&cols, 9).unwrap_or(0),
            },
        );
    }
    out
}

fn parse_pet_level_up(bytes: &[u8]) -> BTreeMap<i32, PetLevelUpRow> {
    let mut out = BTreeMap::new();
    for cols in tsv_rows(bytes, 1) {
        let Some(level) = parse_cell::<i32>(&cols, 0) else {
            continue;
        };
        let exp_by_sub_type = cols
            .iter()
            .skip(1)
            .map(|raw| {
                std::str::from_utf8(raw)
                    .ok()
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(0)
            })
            .collect();
        out.insert(
            level,
            PetLevelUpRow {
                level,
                exp_by_sub_type,
            },
        );
    }
    out
}

fn parse_pet_settings(ini: &IniDocument) -> PetSettings {
    let mut train_items = Vec::new();
    for key in ["Item_1", "Item_2", "Item_3"] {
        if let Some(raw) = ini.get("Main", key) {
            if let Some(item_key) = parse_item_key_csv(raw) {
                train_items.push(item_key);
            }
        }
    }

    let vitality = ini
        .get("Vitality2Attenuation", "Vitality")
        .map(parse_csv_i32_list)
        .unwrap_or_default();
    let attenuation = ini
        .get("Vitality2Attenuation", "Attenuation")
        .map(parse_csv_i32_list)
        .unwrap_or_default();
    let vitality_attenuation = vitality.into_iter().zip(attenuation).collect();

    PetSettings {
        vitality_decrease_speed: ini.get_int_default("Main", "VitalityDecreaseSpeed", 0),
        exp_increase_speed: ini.get_int_default("Main", "ExpIncreaseSpeed", 0),
        max_distance: ini.get_int_default("Main", "MaxDistance", 0),
        max_distance_when_burst_skill: ini.get_int_default("Main", "MaxDistanceWhenBurstSkill", 0),
        expend_item_count_per_exp: ini.get_int_default("Main", "ExpendItemCountPerExp", 0),
        train_items,
        vitality_attenuation,
    }
}

fn parse_pet_book_consume_speed(bytes: &[u8]) -> BTreeMap<i32, i32> {
    let mut out = BTreeMap::new();
    for cols in tsv_rows(bytes, 1) {
        if let (Some(level), Some(seconds)) =
            (parse_cell::<i32>(&cols, 0), parse_cell::<i32>(&cols, 1))
        {
            out.insert(level, seconds);
        }
    }
    out
}

fn parse_pet_compose_rate(bytes: &[u8]) -> BTreeMap<i32, [i32; 10]> {
    let mut out = BTreeMap::new();
    // Skip 2 header rows (column names + 10000based scale row).
    for cols in tsv_rows(bytes, 2) {
        let Some(total_level) = parse_cell::<i32>(&cols, 0) else {
            continue;
        };
        let mut rates = [0i32; 10];
        for (idx, rate) in rates.iter_mut().enumerate() {
            *rate = parse_cell::<i32>(&cols, idx + 1).unwrap_or(0);
        }
        out.insert(total_level, rates);
    }
    out
}

fn parse_pet_compose_rate_level(bytes: &[u8]) -> BTreeMap<(u8, u32), i32> {
    let mut out = BTreeMap::new();
    // Skip 2 header rows (column names + 10000based scale row).
    for cols in tsv_rows(bytes, 2) {
        for lv in 1u8..=10 {
            let base = usize::from(lv - 1) * 2;
            if let (Some(pet_id), Some(rate)) = (
                parse_cell::<u32>(&cols, base),
                parse_cell::<i32>(&cols, base + 1),
            ) {
                out.insert((lv, pet_id), rate);
            }
        }
    }
    out
}

fn parse_gu_setting(ini: &IniDocument) -> GuSetting {
    GuSetting {
        init_life: ini.get_int_default("GuMatrix", "InitLife", 0),
        init_vitality: ini.get_int_default("GuMatrix", "InitVitality", 0),
        init_gu_poison: ini.get_int_default("GuMatrix", "InitGuPoison", 0),
        init_gu_blood: ini.get_int_default("GuMatrix", "InitGuBlood", 0),
        init_gu_magic: ini.get_int_default("GuMatrix", "InitGuMagic", 0),
        init_gu_evil: ini.get_int_default("GuMatrix", "InitGuEvil", 0),
        init_poison_insect_produce_p: ini.get_int_default(
            "GuMatrix",
            "InitPoisonInsectProduceP",
            0,
        ),
        init_blood_insect_produce_p: ini.get_int_default("GuMatrix", "InitBloodInsectProduceP", 0),
        init_magic_insect_produce_p: ini.get_int_default("GuMatrix", "InitMagicInsectProduceP", 0),
        init_evil_insect_produce_p: ini.get_int_default("GuMatrix", "InitEvilInsectProduceP", 0),
        init_produce_interval: ini.get_int_default("GuMatrix", "InitProduceInterval", 0),
        vitality_lvl_interval: ini.get_int_default("GuMatrix", "VitalityLvlInterval", 0),
        produce_delay_per_vitality_lvl: ini.get_int_default(
            "GuMatrix",
            "ProduceDelayPerVitalityLvl",
            0,
        ),
        life_reduce_interval: ini.get_int_default("GuMatrix", "LifeReduceInterval", 0),
        vitality_reduce_interval: ini.get_int_default("GuMatrix", "VitalityReduceInterval", 0),
    }
}

fn parse_gu_matrix_titles(bytes: &[u8]) -> Vec<GuMatrixTitleRow> {
    let mut rows = Vec::new();
    for cols in tsv_rows(bytes, 1) {
        let Some(min_life) = parse_cell::<i32>(&cols, 1) else {
            continue;
        };
        rows.push(GuMatrixTitleRow {
            title: decode_cell(&cols, 0),
            min_life,
        });
    }
    rows.sort_by_key(|row| row.min_life);
    rows
}

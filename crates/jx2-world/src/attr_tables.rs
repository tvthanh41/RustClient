//! Client-side Dodge/Accuracy (`z_unpacked.exe 0x516260`, `0x5165e0`) and level EXP (`0x5fe400`).

use jx2_vfs::VirtualFileSystem;

const DODGE_DEFAULT: [i32; 7] = [10000, 400, 0, 180, 0, 20, 300];
const HIT_DEFAULT: [i32; 7] = [8500, 300, 100, 100, 20, 20, 80];
const PARA_NAMES: [&str; 7] = [
    "TransLife",
    "Level",
    "Strength",
    "Desterity",
    "Energy",
    "Vitality",
    "Observe",
];

fn read_either(vfs: &VirtualFileSystem, backslash: &str, slash: &str) -> Option<Vec<u8>> {
    vfs.read_file(backslash)
        .or_else(|_| vfs.read_file(slash))
        .ok()
}

/// Parses a leading signed decimal integer like C `atoi` (stopping at `;` or non-digits).
fn parse_ini_int(doc: &jx2_data::IniDocument, section: &str, key: &str) -> Option<i32> {
    let raw = doc.get(section, key)?.trim_start();
    let (sign_len, rest) = match raw.as_bytes().first() {
        Some(b'+' | b'-') => (1, &raw[1..]),
        _ => (0, raw),
    };
    let digits_len = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits_len == 0 {
        return None;
    }
    raw[..sign_len + digits_len].parse::<i32>().ok()
}

/// Coefficients `[TransLife, Level, Str, Dex, Eng, Vit, Ins]` for Dodge and Accuracy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalCombatFormulaConfig {
    pub dodge: [i32; 7],
    pub hit: [i32; 7],
}

impl Default for GlobalCombatFormulaConfig {
    fn default() -> Self {
        Self {
            dodge: DODGE_DEFAULT,
            hit: HIT_DEFAULT,
        }
    }
}

impl GlobalCombatFormulaConfig {
    /// A missing file or key falls back to the verified defaults.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Self {
        let mut cfg = Self::default();
        let Some(bytes) = read_either(
            vfs,
            "\\settings\\datacfg\\gblvar_cfg.ini",
            "settings/datacfg/gblvar_cfg.ini",
        ) else {
            return cfg;
        };
        let Ok(doc) = jx2_data::IniDocument::parse(&String::from_utf8_lossy(&bytes)) else {
            return cfg;
        };
        for (i, name) in PARA_NAMES.iter().enumerate() {
            if let Some(v) =
                parse_ini_int(&doc, "GlovalVariable", &format!("gblvar{name}2DogePara"))
            {
                cfg.dodge[i] = v;
            }
            if let Some(v) = parse_ini_int(&doc, "GlovalVariable", &format!("gblvar{name}2HitPara"))
            {
                cfg.hit[i] = v;
            }
        }
        cfg
    }

    /// Per-term `f32` accumulation, then the flat bonus, then `as i32` (`0x516466..0x516595`).
    #[must_use]
    pub fn eval(paras: &[i32; 7], reborn: u8, level: u16, stats: [i32; 5], bonus: i32) -> i32 {
        let inputs = [
            i32::from(reborn),
            i32::from(level) + 1,
            stats[0],
            stats[1],
            stats[2],
            stats[3],
            stats[4],
        ];
        let acc = inputs.iter().zip(paras).fold(0.0f32, |acc, (input, para)| {
            acc + (f64::from(input.wrapping_mul(*para)) / 100.0) as f32
        });
        (acc + bonus as f32) as i32
    }

    /// `stats` is `[Str, Dex, Eng, Vit, Ins]` (wire order).
    #[must_use]
    pub fn dodge(&self, reborn: u8, level: u16, stats: [i32; 5], bonus: i32) -> i32 {
        Self::eval(&self.dodge, reborn, level, stats, bonus)
    }

    #[must_use]
    pub fn accuracy(&self, reborn: u8, level: u16, stats: [i32; 5], bonus: i32) -> i32 {
        Self::eval(&self.hit, reborn, level, stats, bonus)
    }
}

/// `uplevel.txt`: EXP needed per level, `high * 2_000_000_000 + low`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LevelExpTable {
    rows: Vec<Vec<i32>>,
}

impl LevelExpTable {
    /// A missing file yields an empty table (every lookup is `None`).
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Self {
        let Some(bytes) = read_either(vfs, "\\settings\\uplevel.txt", "settings/uplevel.txt")
        else {
            return Self::default();
        };
        let parse = |c: &[u8]| {
            std::str::from_utf8(c)
                .ok()
                .and_then(|s| s.trim().parse::<i32>().ok())
                .unwrap_or(0)
        };
        let rows = bytes
            .split(|&b| b == b'\n')
            .map(|line| line.split(|&b| b == b'\t').map(parse).collect())
            .collect();
        Self { rows }
    }

    /// 0-based line `level + 1` (1-based line `level + 2`), `level` in `1..=99`,
    /// `reborn_hi` in `0..=5` (`0` for Reborn 0..=5, `1..=5` for Reborn 6..=10; `0x00495ed0 -> 0x0053d730`).
    #[must_use]
    pub fn next_level_exp(&self, level: u16, reborn_hi: u8) -> Option<i64> {
        if !(1..=99).contains(&level) || reborn_hi > 5 {
            return None;
        }
        let row = self.rows.get(usize::from(level) + 1)?;
        let low_col = 1 + usize::from(reborn_hi) * 4;
        let low = i64::from(*row.get(low_col)?);
        let high = i64::from(*row.get(low_col + 1)?);
        high.checked_mul(2_000_000_000)?.checked_add(low)
    }
}

/// Sentinel `(genre, detail)` selecting custom nickname display instead of a `title.txt` row (`0x004e9916`).
pub const SHOW_NICKNAME_TITLE_KEY: (u8, u16) = (0xff, 0xffff);
/// Display label appended at the end of F3 Tab 1 `TitleList` (`0x00414e50`).
pub const SHOW_NICKNAME_TITLE_LABEL: &str = "<Hiển thị biệt hiệu>";

/// `\settings\player\title.txt` lookup table (`(GENRE, DETAIL_TYPE) -> CONTENT`, `0x005b1c50`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerTitleTable {
    titles: std::collections::HashMap<(u8, u16), String>,
}

impl PlayerTitleTable {
    /// Missing file yields an empty table.
    pub fn from_vfs(vfs: &VirtualFileSystem) -> Self {
        let Some(bytes) = read_either(
            vfs,
            "\\settings\\player\\title.txt",
            "settings/player/title.txt",
        ) else {
            return Self::default();
        };
        Self::parse_raw_bytes(&bytes)
    }

    #[must_use]
    pub fn parse_raw_bytes(bytes: &[u8]) -> Self {
        let mut lines = bytes.split(|&b| b == b'\n');
        let Some(header_line) = lines.find_map(|raw| {
            let line = raw.strip_suffix(b"\r").unwrap_or(raw);
            let trimmed = line.strip_prefix(b"\xef\xbb\xbf").unwrap_or(line);
            (!trimmed.is_empty()).then_some(trimmed)
        }) else {
            return Self::default();
        };

        let mut genre_col = None;
        let mut detail_col = None;
        let mut content_col = None;
        for (idx, cell) in header_line.split(|&b| b == b'\t').enumerate() {
            match String::from_utf8_lossy(cell).trim() {
                "GENRE" => genre_col = Some(idx),
                "DETAIL_TYPE" => detail_col = Some(idx),
                "CONTENT" => content_col = Some(idx),
                _ => {}
            }
        }
        let (Some(genre_col), Some(detail_col), Some(content_col)) =
            (genre_col, detail_col, content_col)
        else {
            return Self::default();
        };

        let mut titles = std::collections::HashMap::new();
        for raw in lines {
            let line = raw.strip_suffix(b"\r").unwrap_or(raw);
            if line.is_empty() {
                continue;
            }
            let cells: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
            let Some(genre) = cells
                .get(genre_col)
                .and_then(|c| std::str::from_utf8(c).ok())
                .and_then(|s| s.trim().parse::<u8>().ok())
            else {
                continue;
            };
            let Some(detail) = cells
                .get(detail_col)
                .and_then(|c| std::str::from_utf8(c).ok())
                .and_then(|s| s.trim().parse::<u16>().ok())
            else {
                continue;
            };
            let Some(raw_content) = cells.get(content_col).copied() else {
                continue;
            };
            let trimmed = trim_ascii_whitespace(raw_content);
            if trimmed.is_empty() {
                continue;
            }
            let content = jx2_data::encoding::decode_text(trimmed);
            if !content.is_empty() {
                titles.insert((genre, detail), content);
            }
        }
        Self { titles }
    }

    #[must_use]
    pub fn get(&self, genre: u8, detail: u16) -> Option<&str> {
        if (genre, detail) == SHOW_NICKNAME_TITLE_KEY {
            return None;
        }
        self.titles.get(&(genre, detail)).map(String::as_str)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.titles.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.titles.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = ((u8, u16), &str)> + '_ {
        self.titles.iter().map(|(&k, v)| (k, v.as_str()))
    }
}

fn trim_ascii_whitespace(mut bytes: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = bytes.split_first() {
        if first.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    while let Some((&last, rest)) = bytes.split_last() {
        if last.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

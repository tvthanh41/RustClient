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
// TODO(FEAT-22-30-03): stored on `WorldState` and read by `local_combat_attributes`.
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
// TODO(FEAT-22-30-03): stored on `WorldState` and read by `local_next_level_exp`.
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

    /// 0-based line `level + 1` (1-based line `level + 2`), `level` in `1..=99`, `reborn` in `0..=5`.
    #[must_use]
    pub fn next_level_exp(&self, level: u16, reborn: u8) -> Option<i64> {
        if !(1..=99).contains(&level) || reborn > 5 {
            return None;
        }
        let row = self.rows.get(usize::from(level) + 1)?;
        let low_col = 1 + usize::from(reborn) * 4;
        let low = i64::from(*row.get(low_col)?);
        let high = i64::from(*row.get(low_col + 1)?);
        high.checked_mul(2_000_000_000)?.checked_add(low)
    }
}

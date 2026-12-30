use std::collections::HashMap;

use jx2_data::TabDocument;

use super::decode_gbk_text;

/// Virtual path to `\settings\npcres\DecorateModelInfo.ini` (`z_unpacked.exe 0x004732d0`).
pub const DECORATE_MODEL_INFO_INI_PATH: &str = r"\settings\npcres\DecorateModelInfo.ini";

pub const NPC_BLOOD_TABLE_PATH: &str = r"\settings\npcres\冒血相关.txt";
pub const NPC_ACTION_ID_TABLE_PATH: &str = r"\settings\npcres\动作编号表.txt";
pub const NPC_TRANSFORM_ACTION_TABLE_PATH: &str = r"\settings\npcres\变身后动作表.txt";
pub const NPC_COMMON_ANIM_TABLE_PATH: &str = r"\settings\npcres\图形常用动画名称.txt";
pub const NPC_STALL_MODEL_LEVEL_TABLE_PATH: &str = r"\settings\npcres\摆摊模型级别表.txt";
pub const NPC_WUXING_TABLE_PATH: &str = r"\settings\npc_wuxing.txt";

/// Floating blood/damage/exp popup motion parameters (`\settings\npcres\冒血相关.txt`).
/// See docs/evidence/world-entity-sync-fsm-and-tables-parity.md (§6, Addendum 2026-12-18).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BloodPopConfig {
    pub time: i32,
    pub speed: i32,
    pub acc_start_time: i32,
    pub acc_time: i32,
    pub acc: i32,
    pub dir: i32,
    pub h_offset: i32,
    pub x_offset: i32,
    pub alpha_start_time: i32,
    pub alpha_time: i32,
    pub alpha: i32,
}

/// One body-type stall model triple (`\settings\npcres\摆摊模型级别表.txt`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StallModelEntry {
    pub mesh: String,
    pub mtl: String,
    pub ani_dir: String,
}

/// Five-element attack/defense % modifiers (`[Kim, Mộc, Thủy, Hỏa, Thổ]`, `\settings\npc_wuxing.txt`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NpcWuxingEntry {
    pub attack_pct: [i16; 5],
    pub defense_pct: [i16; 5],
}

/// Parses `\settings\npcres\冒血相关.txt` INI sections (first-section-wins, case-insensitive keys, `;`/`//` comments stripped, missing/invalid ints default to `0`).
#[must_use]
pub fn parse_blood_pop_configs(bytes: &[u8]) -> HashMap<String, BloodPopConfig> {
    let text = decode_gbk_text(bytes);
    let mut out = HashMap::new();
    let mut current: Option<(String, BloodPopConfig)> = None;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') {
            if let Some((sec, cfg)) = current.take() {
                out.entry(sec).or_insert(cfg);
            }
            if let Some(close) = line.find(']') {
                let sec = line[1..close].trim();
                if !sec.is_empty() {
                    current = Some((sec.to_string(), BloodPopConfig::default()));
                }
            }
            continue;
        }
        let Some((_, cfg)) = current.as_mut() else {
            continue;
        };
        let Some((raw_k, raw_v)) = line.split_once('=') else {
            continue;
        };
        let key = raw_k.trim();
        let val = raw_v
            .split(';')
            .next()
            .unwrap_or("")
            .split("//")
            .next()
            .unwrap_or("")
            .trim();
        let Ok(v) = val.parse::<i32>() else {
            continue;
        };
        if key.eq_ignore_ascii_case("Time") {
            cfg.time = v;
        } else if key.eq_ignore_ascii_case("Speed") {
            cfg.speed = v;
        } else if key.eq_ignore_ascii_case("AccStartTime") {
            cfg.acc_start_time = v;
        } else if key.eq_ignore_ascii_case("AccTime") {
            cfg.acc_time = v;
        } else if key.eq_ignore_ascii_case("Acc") {
            cfg.acc = v;
        } else if key.eq_ignore_ascii_case("Dir") {
            cfg.dir = v;
        } else if key.eq_ignore_ascii_case("HOffset") {
            cfg.h_offset = v;
        } else if key.eq_ignore_ascii_case("XOffset") {
            cfg.x_offset = v;
        } else if key.eq_ignore_ascii_case("AlphaStartTime") {
            cfg.alpha_start_time = v;
        } else if key.eq_ignore_ascii_case("AlphaTime") {
            cfg.alpha_time = v;
        } else if key.eq_ignore_ascii_case("Alpha") {
            cfg.alpha = v;
        }
    }
    if let Some((sec, cfg)) = current.take() {
        out.entry(sec).or_insert(cfg);
    }
    out
}

/// Maps 1-based `CharacterTypeEntry::shadow_size` (`1..=5`) to its `shadow_*.ini` VFS path.
#[must_use]
pub const fn shadow_ini_path_for_size(shadow_size: u32) -> Option<&'static str> {
    match shadow_size {
        1 => Some(r"\settings\npcres\shadow_s.ini"),
        2 => Some(r"\settings\npcres\shadow_m.ini"),
        3 => Some(r"\settings\npcres\shadow_l.ini"),
        4 => Some(r"\settings\npcres\shadow_xl.ini"),
        5 => Some(r"\settings\npcres\shadow_long.ini"),
        _ => None,
    }
}

/// Parsed `[Board]` + `[FileNames]` entity ground-shadow config (`shadow_*.ini`).
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowConfig {
    pub shadow_type: u32,
    pub size: f32,
    pub rotation: f32,
    /// ARGB bytes `[A, R, G, B]`.
    pub color: [u8; 4],
    pub file_name: String,
}

impl ShadowConfig {
    /// Legacy default ground-shadow geometry/color per `shadow_size` (`1..=5`).
    #[must_use]
    pub fn default_for_size(shadow_size: u32) -> Option<Self> {
        let size = match shadow_size {
            1 => 25.0,
            2 => 50.0,
            3 => 100.0,
            4 => 150.0,
            5 => 80.0,
            _ => return None,
        };
        Some(Self {
            shadow_type: 1,
            size,
            rotation: 0.0,
            color: [128, 0, 0, 0],
            file_name: r"\image\player\Texture\Shadow.png".to_string(),
        })
    }

    /// Parses a `shadow_*.ini` file (`[Board]` + `[FileNames]`).
    pub fn parse_ini(bytes: &[u8], shadow_size: u32) -> Self {
        let mut cfg = Self::default_for_size(shadow_size).unwrap_or(Self {
            shadow_type: 1,
            size: 50.0,
            rotation: 0.0,
            color: [128, 0, 0, 0],
            file_name: r"\image\player\Texture\Shadow.png".to_string(),
        });
        let text = decode_gbk_text(bytes);
        let mut section = String::new();

        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
                continue;
            }
            if line.starts_with('[') {
                if let Some(close) = line.find(']') {
                    section = line[1..close].trim().to_ascii_lowercase();
                }
                continue;
            }
            let Some((raw_k, raw_v)) = line.split_once('=') else {
                continue;
            };
            let key = raw_k.trim();
            let val = raw_v
                .split(';')
                .next()
                .unwrap_or("")
                .split("//")
                .next()
                .unwrap_or("")
                .trim();

            if section == "board" {
                if key.eq_ignore_ascii_case("Type") {
                    if let Ok(v) = val.parse::<u32>() {
                        cfg.shadow_type = v;
                    }
                } else if key.eq_ignore_ascii_case("Size") {
                    if let Ok(v) = val.parse::<f32>() {
                        if v.is_finite() && v > 0.0 {
                            cfg.size = v;
                        }
                    }
                } else if key.eq_ignore_ascii_case("Rotation") {
                    if let Ok(v) = val.parse::<f32>() {
                        if v.is_finite() {
                            cfg.rotation = v;
                        }
                    }
                } else if key.eq_ignore_ascii_case("Color") {
                    let parts: Vec<u8> = val
                        .split(',')
                        .filter_map(|p| p.trim().parse::<u8>().ok())
                        .collect();
                    if parts.len() >= 4 {
                        cfg.color = [parts[0], parts[1], parts[2], parts[3]];
                    } else if parts.len() == 3 {
                        cfg.color = [255, parts[0], parts[1], parts[2]];
                    }
                }
            } else if section == "filenames"
                && key.eq_ignore_ascii_case("FileName0")
                && !val.is_empty()
            {
                cfg.file_name = val.to_string();
            }
        }
        cfg
    }
}

/// Optional decorate-model entry parsed from `\settings\npcres\DecorateModelInfo.ini`.
#[derive(Debug, Clone, PartialEq)]
pub struct DecorateModelEntry {
    pub section_name: String,
    pub trans: [f32; 9],
    pub slot_name: String,
    pub mesh_name: String,
    pub mtl_name: String,
    pub ani_name: String,
}

/// Parses `\settings\npcres\DecorateModelInfo.ini` (accepts both legacy `SoltName` and `SlotName`).
#[must_use]
pub fn parse_decorate_model_info_ini(bytes: &[u8]) -> HashMap<String, DecorateModelEntry> {
    let text = decode_gbk_text(bytes);
    let mut out = HashMap::new();
    let mut current: Option<DecorateModelEntry> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') {
            if let Some(prev) = current.take() {
                if !prev.section_name.is_empty() {
                    out.insert(prev.section_name.clone(), prev);
                }
            }
            if let Some(close) = line.find(']') {
                let sec = line[1..close].trim();
                if !sec.is_empty() {
                    current = Some(DecorateModelEntry {
                        section_name: sec.to_string(),
                        trans: [0.0; 9],
                        slot_name: String::new(),
                        mesh_name: String::new(),
                        mtl_name: String::new(),
                        ani_name: String::new(),
                    });
                }
            }
            continue;
        }
        let Some(entry) = current.as_mut() else {
            continue;
        };
        let Some((raw_k, raw_v)) = line.split_once('=') else {
            continue;
        };
        let key = raw_k.trim();
        let val = raw_v.trim();
        if key.eq_ignore_ascii_case("Trans") {
            for (i, part) in val.split(',').take(9).enumerate() {
                if let Ok(v) = part.trim().parse::<f32>() {
                    entry.trans[i] = v;
                }
            }
        } else if key.eq_ignore_ascii_case("SoltName") || key.eq_ignore_ascii_case("SlotName") {
            entry.slot_name = val.to_string();
        } else if key.eq_ignore_ascii_case("MeshName") {
            entry.mesh_name = val.to_string();
        } else if key.eq_ignore_ascii_case("MtlName") {
            entry.mtl_name = val.to_string();
        } else if key.eq_ignore_ascii_case("AniName") {
            entry.ani_name = val.to_string();
        }
    }

    if let Some(prev) = current.take() {
        if !prev.section_name.is_empty() {
            out.insert(prev.section_name.clone(), prev);
        }
    }

    out
}

/// Virtual path to `\settings\color_adjustment.ini` (`0x915953a5`, loader `0x4044af`).
/// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.10.
pub const COLOR_ADJUSTMENT_INI_PATH: &str = r"\settings\color_adjustment.ini";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatusTintKind {
    #[default]
    None,
    Palsy,
    Fetter,
    Poison,
    MoveSlow,
    AttackSlow,
    OverLap,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColorAdjustmentTable {
    pub none: [f32; 3],
    pub palsy: [f32; 3],
    pub fetter: [f32; 3],
    pub poison: [f32; 3],
    pub move_slow: [f32; 3],
    pub attack_slow: [f32; 3],
    pub overlap: [f32; 3],
}

impl Default for ColorAdjustmentTable {
    fn default() -> Self {
        Self {
            none: [1.0, 1.0, 1.0],
            palsy: [0.0, 0.5, 0.0],
            fetter: [0.5, 0.5, 0.0],
            poison: [0.0, 0.5, 0.0],
            move_slow: [0.0, 0.0, 0.5],
            attack_slow: [0.5, 0.0, 0.5],
            overlap: [0.5, 0.5, 0.5],
        }
    }
}

impl ColorAdjustmentTable {
    /// Parses `R,G,B` integers divided by `256.0` (clamped `[0.0, 1.0]`).
    #[must_use]
    pub fn parse_ini(bytes: &[u8]) -> Self {
        let mut table = Self::default();
        for raw_line in decode_gbk_text(bytes).lines() {
            let line = raw_line.trim();
            if line.is_empty()
                || line.starts_with('[')
                || line.starts_with(';')
                || line.starts_with("//")
            {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let nums: Vec<f32> = v
                .split(',')
                .take(3)
                .filter_map(|p| p.trim().parse::<f32>().ok())
                .collect();
            if nums.len() != 3 {
                continue;
            }
            let rgb = [
                (nums[0] / 256.0).clamp(0.0, 1.0),
                (nums[1] / 256.0).clamp(0.0, 1.0),
                (nums[2] / 256.0).clamp(0.0, 1.0),
            ];
            match k.trim().to_ascii_lowercase().as_str() {
                "none" => table.none = rgb,
                "palsy" => table.palsy = rgb,
                "fetter" => table.fetter = rgb,
                "poison" => table.poison = rgb,
                "moveslow" => table.move_slow = rgb,
                "attackslow" => table.attack_slow = rgb,
                "overlap" => table.overlap = rgb,
                _ => {}
            }
        }
        table
    }

    #[must_use]
    pub const fn tint_rgba(&self, kind: StatusTintKind) -> [f32; 4] {
        let rgb = match kind {
            StatusTintKind::None => self.none,
            StatusTintKind::Palsy => self.palsy,
            StatusTintKind::Fetter => self.fetter,
            StatusTintKind::Poison => self.poison,
            StatusTintKind::MoveSlow => self.move_slow,
            StatusTintKind::AttackSlow => self.attack_slow,
            StatusTintKind::OverLap => self.overlap,
        };
        [rgb[0], rgb[1], rgb[2], 1.0]
    }
}

/// Virtual path to `\settings\npcres\DecorateEffectInfo.ini` (`0xfddb46aa`).
/// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.3.
pub const DECORATE_EFFECT_INFO_INI_PATH: &str = r"\settings\npcres\DecorateEffectInfo.ini";

/// Decorate `.3e` effect entry parsed from `\settings\npcres\DecorateEffectInfo.ini`.
#[derive(Debug, Clone, PartialEq)]
pub struct DecorateEffectEntry {
    pub section_name: String,
    pub trans_scale: [f32; 3],
    /// Rotation XYZ in legacy 180-degree units (`angle_rad = rot * PI`).
    pub trans_rot: [f32; 3],
    pub trans_translate: [f32; 3],
    pub slot_name: String,
    pub effect_name: String,
}

/// Builds a row-major 4×4 local transform (Direct3D row-vector convention, translation in row 3)
/// from legacy `Trans` (9 floats: scale, rot in 180° units, translate).
/// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.3.
#[must_use]
pub fn decorate_trans_matrix(
    scale: [f32; 3],
    rot_180: [f32; 3],
    translate: [f32; 3],
) -> [[f32; 4]; 4] {
    let sx = if scale[0].abs() > 1e-6 { scale[0] } else { 1.0 };
    let sy = if scale[1].abs() > 1e-6 { scale[1] } else { 1.0 };
    let sz = if scale[2].abs() > 1e-6 { scale[2] } else { 1.0 };
    let (rx, ry, rz) = (
        rot_180[0] * std::f32::consts::PI,
        rot_180[1] * std::f32::consts::PI,
        rot_180[2] * std::f32::consts::PI,
    );
    let (cx, sxr) = (rx.cos(), rx.sin());
    let (cy, syr) = (ry.cos(), ry.sin());
    let (cz, szr) = (rz.cos(), rz.sin());
    // Direct3D row-vector SRT: Scale * Rx * Ry * Rz + Translate (translation in row 3)
    [
        [cy * cz * sx, cy * szr * sx, -syr * sx, 0.0],
        [
            (sxr * syr * cz - cx * szr) * sy,
            (sxr * syr * szr + cx * cz) * sy,
            sxr * cy * sy,
            0.0,
        ],
        [
            (cx * syr * cz + sxr * szr) * sz,
            (cx * syr * szr - sxr * cz) * sz,
            cx * cy * sz,
            0.0,
        ],
        [translate[0], translate[1], translate[2], 1.0],
    ]
}

/// Parses `\settings\npcres\DecorateEffectInfo.ini` (accepts `SoltName` and `SlotName`).
/// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.3.
#[must_use]
pub fn parse_decorate_effect_info_ini(bytes: &[u8]) -> HashMap<String, DecorateEffectEntry> {
    let text = decode_gbk_text(bytes);
    let mut out = HashMap::new();
    let mut current: Option<DecorateEffectEntry> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') {
            if let Some(prev) = current.take() {
                if !prev.section_name.is_empty() {
                    out.insert(prev.section_name.clone(), prev);
                }
            }
            if let Some(close) = line.find(']') {
                let sec = line[1..close].trim();
                if !sec.is_empty() {
                    current = Some(DecorateEffectEntry {
                        section_name: sec.to_string(),
                        trans_scale: [1.0; 3],
                        trans_rot: [0.0; 3],
                        trans_translate: [0.0; 3],
                        slot_name: String::new(),
                        effect_name: String::new(),
                    });
                }
            }
            continue;
        }
        let Some(entry) = current.as_mut() else {
            continue;
        };
        let Some((raw_k, raw_v)) = line.split_once('=') else {
            continue;
        };
        let key = raw_k.trim();
        let val = raw_v.trim();
        if key.eq_ignore_ascii_case("Trans") {
            for (i, part) in val.split(',').take(9).enumerate() {
                if let Ok(v) = part.trim().parse::<f32>() {
                    match i {
                        0..=2 => entry.trans_scale[i] = v,
                        3..=5 => entry.trans_rot[i - 3] = v,
                        6..=8 => entry.trans_translate[i - 6] = v,
                        _ => {}
                    }
                }
            }
        } else if key.eq_ignore_ascii_case("SoltName") || key.eq_ignore_ascii_case("SlotName") {
            entry.slot_name = val.to_string();
        } else if key.eq_ignore_ascii_case("EffectName") {
            entry.effect_name = val.to_string();
        }
    }

    if let Some(prev) = current.take() {
        if !prev.section_name.is_empty() {
            out.insert(prev.section_name.clone(), prev);
        }
    }
    out
}

/// Encodes a UTF-8 string into GBK (Codepage 936) bytes for legacy PAK/SFX path matching.
#[must_use]
pub fn encode_gbk_bytes(text: &str) -> Vec<u8> {
    encoding_rs::GBK.encode(text).0.into_owned()
}

pub const WEAPON_EFFECT_ACTIVE_INFO_PATH: &str =
    r"\settings\weaponeffect\weapon_effect_active_info.txt";
/// Virtual path to optional `\\settings\\portrait.ini` (`0x650416`, caller `0x622f46`).
/// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §7.2.
pub const PORTRAIT_INI_PATH: &str = r"\settings\portrait.ini";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponEffectActiveEntry {
    pub weapon_detail_type: i32,
    pub active_ani_on_horse: String,
    pub active_ani_not_on_horse: String,
    pub active_sound_delay: u32,
    pub active_effect_delay: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PortraitConfig {
    pub count: usize,
    pub width: u32,
    pub height: u32,
    pub images: Vec<String>,
}

/// Parses `weapon_effect_active_info.txt` (`0x5c150e`); duplicate `WeaponDetailType` rows keep first entry.
/// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §4.1.
#[must_use]
pub fn parse_weapon_effect_active_info(bytes: &[u8]) -> HashMap<i32, WeaponEffectActiveEntry> {
    let Ok(tab) = TabDocument::parse(&decode_gbk_text(bytes)) else {
        return HashMap::new();
    };
    let mut out = HashMap::new();
    for row in 0..tab.row_count() {
        let Some(detail_type) = tab
            .get_str_by_name(row, "WeaponDetailType")
            .and_then(|s| s.trim().parse::<i32>().ok())
        else {
            continue;
        };
        let col_str = |name| {
            tab.get_str_by_name(row, name)
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };
        let col_u32 = |name| {
            tab.get_str_by_name(row, name)
                .and_then(|s| s.trim().parse::<u32>().ok())
                .unwrap_or(0)
        };
        out.entry(detail_type)
            .or_insert_with(|| WeaponEffectActiveEntry {
                weapon_detail_type: detail_type,
                active_ani_on_horse: col_str("ActiveAniOnHorse"),
                active_ani_not_on_horse: col_str("ActiveAniNotOnHorse"),
                active_sound_delay: col_u32("ActiveSoundDelay"),
                active_effect_delay: col_u32("ActiveEffectDelay"),
            });
    }
    out
}

/// Parses `\\settings\\portrait.ini` (`0x650416`): `[Main]` `Count`/`Width`/`Height` and `[1]..[Count]` `Image=`.
/// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §7.2.
#[must_use]
pub fn parse_portrait_ini(bytes: &[u8]) -> PortraitConfig {
    let mut cfg = PortraitConfig::default();
    let mut section_images: HashMap<usize, String> = HashMap::new();
    let mut current_section = String::new();
    for line in decode_gbk_text(bytes).lines().map(str::trim) {
        if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') {
            if let Some(close) = line.find(']') {
                current_section = line[1..close].trim().to_string();
            }
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (key, val) = (k.trim(), v.trim());
        if current_section.eq_ignore_ascii_case("Main") {
            if key.eq_ignore_ascii_case("Count") {
                cfg.count = val.parse().unwrap_or(0);
            } else if key.eq_ignore_ascii_case("Width") {
                cfg.width = val.parse().unwrap_or(0);
            } else if key.eq_ignore_ascii_case("Height") {
                cfg.height = val.parse().unwrap_or(0);
            }
        } else if key.eq_ignore_ascii_case("Image") {
            if let Ok(idx) = current_section.parse::<usize>() {
                if idx >= 1 {
                    section_images.insert(idx, val.to_string());
                }
            }
        }
    }
    cfg.images = (1..=cfg.count)
        .map(|idx| section_images.remove(&idx).unwrap_or_default())
        .collect();
    cfg
}

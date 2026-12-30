use jx2_protocol::npc::NpcMinFlags;
use jx2_protocol::player::AntiAddictionState;
use jx2_render::coords::{map_to_mps, MapCellCoord, WorldMpsCoord};
use jx2_render::PlayerEquipmentIds;
use slotmap::new_key_type;

use crate::action_duration::{
    resolve_action_duration_with_ankylose_rate, ActionDurationTable, DurationPreparation,
    ResolvedActionDuration, NPC_DOING_STATE_COUNT,
};
use crate::fsm::{can_change_doing_for_entity, NpcCommand, NpcDoing};
use crate::movement::dir64_from_delta;
use crate::visual_action::VisualClipMetadata;

new_key_type! {
    /// Generational unique identifier for an entity in the client world simulation.
    pub struct EntityKey;
}

/// NPC category mapped from `Loại hình NPC` column and legacy NPC kind values.
///
/// Preserves 16x16 relation matrix indices (0..15) as well as arbitrary raw kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcKind {
    CombatNpc,  // 0
    Kind1,      // 1
    Kind2,      // 2 (shipped in npcs.txt)
    MonsterLow, // 3
    Monster,    // 4
    Player,     // 5
    Dialoger,   // 6
    Pet,        // 7
    Guard,      // 8
    Kind9,      // 9
    Kind10,     // 10 (shipped in npcs.txt)
    Kind11,     // 11 (shipped in npcs.txt)
    Kind12,     // 12
    Kind13,     // 13
    Kind14,     // 14 (shipped in npcs.txt)
    Kind15,     // 15
    Other(u8),
    Unknown,
}

impl NpcKind {
    /// Converts a raw integer kind from `npcs.txt` or binary `m_Kind`.
    pub fn from_raw(val: i32) -> Self {
        match val {
            0 => Self::CombatNpc,
            1 => Self::Kind1,
            2 => Self::Kind2,
            3 => Self::MonsterLow,
            4 => Self::Monster,
            5 => Self::Player,
            6 => Self::Dialoger,
            7 => Self::Pet,
            8 => Self::Guard,
            9 => Self::Kind9,
            10 => Self::Kind10,
            11 => Self::Kind11,
            12 => Self::Kind12,
            13 => Self::Kind13,
            14 => Self::Kind14,
            15 => Self::Kind15,
            x if (0..=255).contains(&x) => Self::Other(x as u8),
            _ => Self::Unknown,
        }
    }

    /// Returns the raw integer representation.
    pub fn to_raw(self) -> i32 {
        match self {
            Self::CombatNpc => 0,
            Self::Kind1 => 1,
            Self::Kind2 => 2,
            Self::MonsterLow => 3,
            Self::Monster => 4,
            Self::Player => 5,
            Self::Dialoger => 6,
            Self::Pet => 7,
            Self::Guard => 8,
            Self::Kind9 => 9,
            Self::Kind10 => 10,
            Self::Kind11 => 11,
            Self::Kind12 => 12,
            Self::Kind13 => 13,
            Self::Kind14 => 14,
            Self::Kind15 => 15,
            Self::Other(x) => x as i32,
            Self::Unknown => -1,
        }
    }

    /// Returns the 0..16 index for Kingsoft's `g_RelationTable[kind * 16 + target_kind]` if valid.
    pub fn relation_index(self) -> Option<usize> {
        let raw = self.to_raw();
        if (0..16).contains(&raw) {
            Some(raw as usize)
        } else {
            None
        }
    }
}

/// Five-Elements element series (Ngũ hành) mapped from `Ngũ hành phòng ngự` / `Ngũ hành tấn công`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FiveElementSeries {
    #[default]
    Metal = 0,
    Wood = 1,
    Water = 2,
    Fire = 3,
    Earth = 4,
    Unknown = 0xFF,
}

impl FiveElementSeries {
    /// Converts a raw integer series from `npcs.txt` or binary `m_Series`.
    pub fn from_raw(val: i32) -> Self {
        match val {
            0 => Self::Metal,
            1 => Self::Wood,
            2 => Self::Water,
            3 => Self::Fire,
            4 => Self::Earth,
            _ => Self::Unknown,
        }
    }

    /// Returns the raw integer representation.
    pub fn to_raw(self) -> i32 {
        match self {
            Self::Metal => 0,
            Self::Wood => 1,
            Self::Water => 2,
            Self::Fire => 3,
            Self::Earth => 4,
            Self::Unknown => 0xFF,
        }
    }
}

/// Template data loaded from `\settings\npcs.txt` for an NPC archetype.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcTemplate {
    pub template_id: u16,
    pub name: String,
    pub kind: NpcKind,
    /// Defensive five-element series mapped from Col 2 (`Ngũ hành phòng ngự`).
    pub series_def: FiveElementSeries,
    /// Offensive five-element series mapped from Col 3 (`Ngũ hành tấn công`), consumed in FEAT-13 combat calculations.
    pub series_atk: FiveElementSeries,
    pub life_max: u32,
    pub walk_speed: u16,
    /// Reaction frame budgets from `npcs.txt` 0-based columns `6`, `7`, `8` (see docs/evidence/s2c-0x26-combat-reaction-rubberbanding.md).
    pub hurt_frames: i8,
    pub dodge_frames: i8,
    pub block_frames: i8,
    pub npc_res_type: String,
    pub replace_res: String,
}

/// Visual equipment state for paperdoll composition.
///
/// Holds appearance slot words and auxiliary indices decoded from entity sync packets.
/// Detailed item-type semantics are handled in FEAT-11-05A / FEAT-16.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntityEquipment {
    /// Raw appearance/slot words (slots 0..=4; slot-to-item mapping deferred).
    pub slots_19_21: [i16; 5],
    /// Packed appearance word (base index in bits 0..=10, sub-index in bits 11..=15).
    pub packed_23: u16,
    /// Appearance parameter word.
    pub param_25: i16,
    /// Equipment byte.
    pub equip_byte_27: u8,
    /// Equipment slot words.
    pub equip_word_28: i16,
    pub equip_word_2a: i16,
    pub equip_word_2c: i16,
    /// Six auxiliary appearance slot words.
    pub extra_slots: [u16; 6],
    pub is_riding: bool,
    /// Wire appearance row ids (`S2C 0x34` tags `0x00..=0x09`, `S2C 0x24` kind 5); `is_riding` is governed by `WorldEntity::set_riding` (keeping `ids.horse` intact across dismount/remount).
    pub ids: PlayerEquipmentIds,
}

/// Gameplay mirror of player normal sync fields.
///
/// Holds decoded values from player sync packets without maintaining secondary decode paths.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlayerNormalSyncMirror {
    /// Raw attribute-2 payload dword.
    /// `TODO(FEAT-14-ATTRS)`: FEAT-14 attribute container.
    pub attr_2_payload: u32,
    /// Raw attribute-3 payload dword.
    /// `TODO(FEAT-14-ATTRS)`: FEAT-14 attribute container.
    pub attr_3_payload: u32,
    /// Global feature flags word.
    /// `TODO(FEAT-13-COMBAT)`: global feature-flag consumer (`ds:0x9be5f9..0x9be614`).
    pub feature_flags: u16,
    /// Player state word (`[player+0x6660]`).
    pub player_word_ee: u16,
    /// Anti-addiction / playtime fatigue block (`S2C 0x23 +0xf0..+0xf9`).
    /// See `docs/evidence/trade-stall-screen-contract.md` §2.1.
    pub anti_addiction: AntiAddictionState,
    /// Stat dword. `TODO(FEAT-14-ATTRS)`: FEAT-14 stat panel.
    pub stat_f9: u32,
    /// Stat dword (net value of sequential writes). `TODO(FEAT-14-ATTRS)`: FEAT-14 stat panel.
    pub stat_d4: u32,
    /// Stat dword (net value of sequential writes). `TODO(FEAT-14-ATTRS)`: FEAT-14 stat panel.
    pub stat_d8: u32,
    /// Current character experience from `S2C 0x23` (`exp_high << 32 | exp_low`).
    pub experience: u64,
}

/// Active skill cast state tracked across `Attack` -> `Cast` -> `Stand` tick stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveCastState {
    pub skill_id: u16,
    pub skill_level: u8,
    pub target: jx2_protocol::WireAttackTarget,
    pub release_frame: u32,
    pub total_frames: u32,
    pub released: bool,
    pub cooldown_delay_ticks: i32,
    pub cast_seq: u32,
    pub chain_depth: u8,
}

/// 3-phase `Special1 -> Special2 -> Special3` leap trajectory (`0x004aa380..0x004aa613`).
/// See `docs/evidence/khinh-cong-leap-trajectory.md` §2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeapTrajectoryState {
    pub skill_id: u16,
    pub skill_level: u8,
    pub skill_type: i32,
    pub dir64: u8,
    pub speed: i32,
    pub up_frames: u16,
    pub mid_frames: u16,
    pub down_frames: u16,
    pub target_mps: (i32, i32),
}

/// Active `Type == 20` (`KSkill::OnRush`) dash state during `NpcDoing::Attack`.
/// See `docs/evidence/rush-skill-type20-and-following-skill-chain.md` §2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RushState {
    pub speed_mps_per_tick: i32,
    pub allow_pass_target: bool,
    pub target_mps: (i32, i32),
}

/// Computes the legacy 3-phase leap partition (`KNpc::InitLeapTrajectory`, `0x004aa380..0x004aa613`).
/// Returns `None` when `speed <= 0`. See `docs/evidence/khinh-cong-leap-trajectory.md` §2.
#[must_use]
pub fn compute_leap_trajectory(
    skill_id: u16,
    skill_level: u8,
    skill_type: i32,
    origin_mps: (i32, i32),
    target_mps: (i32, i32),
    up_down_frames: (i32, i32),
    speed: i32,
) -> Option<LeapTrajectoryState> {
    if speed <= 0 {
        return None;
    }
    let (up_frames, down_frames) = up_down_frames;
    let dx = i64::from(target_mps.0) - i64::from(origin_mps.0);
    let dy = i64::from(target_mps.1) - i64::from(origin_mps.1);
    let dist = ((dx * dx + dy * dy) as f64).sqrt() as i64;
    let speed_i64 = i64::from(speed);
    let threshold = i64::from(up_frames.saturating_sub(5).max(0)) * speed_i64
        + i64::from(down_frames.saturating_sub(5).max(0)) * speed_i64;
    let (up, mid, down) = if dist <= threshold {
        let half = dist / (2 * speed_i64) + 5;
        let half_u16 = u16::try_from(half.max(1)).unwrap_or(u16::MAX);
        (half_u16, 0u16, half_u16)
    } else {
        let mid_raw = (dist - threshold) / speed_i64 + 1;
        let up_u16 = u16::try_from(up_frames.max(1)).unwrap_or(u16::MAX);
        let mid_u16 = u16::try_from(mid_raw.max(1)).unwrap_or(u16::MAX);
        let down_u16 = u16::try_from(down_frames.max(1)).unwrap_or(u16::MAX);
        (up_u16, mid_u16, down_u16)
    };
    let dir64 = dir64_from_delta(target_mps.0 - origin_mps.0, target_mps.1 - origin_mps.1);
    Some(LeapTrajectoryState {
        skill_id,
        skill_level,
        skill_type,
        dir64,
        speed,
        up_frames: up,
        mid_frames: mid,
        down_frames: down,
        target_mps,
    })
}

/// Generation-safe link to an owning or linked world entity.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LinkedEntityRef {
    /// Server entity ID (`u32`). `0` means unset.
    pub dw_id: u32,
    /// Resolved generational `EntityKey`; `None` means unresolved at the last authoritative refresh.
    pub key: Option<EntityKey>,
}

/// Overhead quest state marker attached to dialogue/quest NPCs (`0x0045c6c7..0x0045c7f8`).
/// See `docs/evidence/quest-markers-and-crossmap-seam.md` §3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NpcQuestMarker {
    Accept,
    TurnIn,
}

impl NpcQuestMarker {
    pub const ACCEPT_SFX_ID: u16 = 906;
    pub const TURN_IN_SFX_ID: u16 = 907;
    pub const ACCEPT_SFX_PATH: &'static str = r"\Image\effect\sfx\其他\接任务状态.3e";
    pub const TURN_IN_SFX_PATH: &'static str = r"\Image\effect\sfx\其他\完成任务状态.3e";

    #[must_use]
    pub const fn sfx_id(self) -> u16 {
        match self {
            Self::Accept => Self::ACCEPT_SFX_ID,
            Self::TurnIn => Self::TURN_IN_SFX_ID,
        }
    }

    #[must_use]
    pub const fn sfx_path(self) -> &'static str {
        match self {
            Self::Accept => Self::ACCEPT_SFX_PATH,
            Self::TurnIn => Self::TURN_IN_SFX_PATH,
        }
    }
}

/// Server-effective damage bounds (`KNpc+0x36c..+0x378`, `S2C 0x34` tags `0x24..=0x2b`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EffectiveDamageSync {
    pub outer_min: Option<i32>,
    pub outer_max: Option<i32>,
    pub inner_min: Option<i32>,
    pub inner_max: Option<i32>,
}

/// F3 combat attributes from `S2C 0x34` (`z_unpacked.exe 0x508bf8..0x50a4c5`); see
/// docs/evidence/f3-attribute-pad-and-hud-zorder.md Addendum 2 §1.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CombatAttrSync {
    pub fixed_damage: i32,
    pub outer_def_pct: i32,
    pub outer_def_flat: i32,
    pub inner_def_pct: i32,
    pub inner_def_flat: i32,
    pub fatal_strike: i32,
    pub crit_rate: i32,
    pub crit_def: i32,
    pub crit_dmg_bonus: i32,
    pub crit_dmg_red: i32,
    pub armor_pierce: i32,
    pub dmg_negation: i32,
    pub cast_speed: i32,
    pub attack_speed: i32,
    pub dodge_bonus: i32,
    pub accuracy_bonus: i32,
    pub element_attack: [i32; 5],
    pub element_defend: [i32; 5],
    pub walk_speed_attr: Option<u8>,
    pub run_speed_attr: Option<u8>,
}

/// Server-confirmed character stats and equip modifiers (`S2C 0x23` + `S2C 0x34`).
/// See `docs/evidence/character-equip-and-stat-actions.md` §1.2, §2.1.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CharacterStatSync {
    pub unspent_stat_points: Option<i32>, // S2C 0x34 tag 0x1a (local player only, 0x005090e9)
    pub confirmed_base: [i32; 5], // [Str, Dex, Eng, Vit, Ins] — 0x23 +0x15..+0x1d & 0x34 0x2f..=0x33
    pub effective: [i32; 5], // [Str, Dex, Eng, Vit, Ins] — 0x23 +0x15..+0x1d & 0x34 0x34..=0x38
    pub allowed_weapon_mask: u32, // S2C 0x34 tag 0x48 (KNpc.attr[0x33], 0x005099d5)
    pub equip_level_reduction: i16, // S2C 0x34 tag 0x4f (KNpc.attr[0xe4], 0x00509ace)
    pub external_injury: i32, // GetData(1)+0x30 (0x00733900)
    pub internal_injury: i32, // GetData(1)+0x34 (0x00733900)
    pub combat_attrs: CombatAttrSync,
    /// Legacy `[KNpc+0x3428]` recovery/ankylose speed rate (`100` / `<= 0` = `1.0x`).
    pub ankylose_speed_rate: i32,
    /// Local player faction byte synced by `S2C 0x41` (`0x004eb3c0 -> 0x004abf00`).
    pub faction: u8,
}

/// Authoritative local absolute vitals from `S2C 0x23` + `S2C 0x34` tags `0x10..=0x19`.
/// See `docs/evidence/kobj-mana-pk-runtime-sync.md` §2.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LocalVitalSync {
    pub life: Option<i32>,
    pub max_life: Option<i32>,
    pub mana: Option<i32>,
    pub max_mana: Option<i32>,
    pub stamina: Option<i16>,
    pub max_stamina: Option<i16>,
}

/// Default lifetime in 18 TPS ticks for an overhead chat bubble (`5s * 18 TPS`, `0x004f9202`).
pub const DEFAULT_CHAT_BUBBLE_TICKS: u32 = 90;

/// Transient overhead chat bubble attached to a live player entity on `Nearby` chat arrival.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityChatBubble {
    pub text: String,
    pub spawn_tick: u64,
    pub duration_ticks: u32,
}

/// Client-side simulation state of a world entity (NPC, Player, Monster, Dialoger, etc.).
#[derive(Debug, Clone)]
pub struct WorldEntity {
    pub key: EntityKey,
    pub dw_id: u32,
    pub template_id: u16,
    pub level: u16,
    /// Raw sex byte: wire `1 = male`, `2 = female`.
    /// Consumed by `player_visual::select_player_body` and `render_bridge::VisualRequestKey::from_entity`.
    pub sex: u8,
    /// Raw body-figure selector (0..=3).
    /// Consumed by `player_visual::select_player_body` and `render_bridge::VisualRequestKey::from_entity`.
    pub figure: u8,
    pub kind: NpcKind,
    pub series: FiveElementSeries,
    /// Relation camp, rewritten by `0x25` (`flags1 & 7`) and `0x6d` (`value3`); see docs/evidence/f5-route-sync-and-chat-sysmsg.md §1.
    pub camp: u8,
    /// Skill-tree route (`KNpc+0xaa`), written only by `0x23 +0x0a` and `0x24 +0x42`; see docs/evidence/f5-route-sync-and-chat-sysmsg.md §1.
    pub route: u8,
    /// Current camp identifier (`KNpc+0xab`), consumed by
    /// `overhead_color::NameColorPalette::resolve_name_color` (`0x004f9edc`).
    pub current_camp: u8,
    pub name: String,
    /// `0x24 +0x10b` (`KNpc+0x33f4`): NPC model resource override (`0x004e3228 -> 0x004f6900`).
    /// Never rendered as an overhead nameplate title (`docs/evidence/overhead-nameplate-and-stall-draw.md` claim 11).
    /// Consumed by `render_bridge::VisualRequestKey::from_entity` via `NpcTemplateTable::res_type_override`.
    pub title: String,
    pub tong_name: String,
    pub tong_title: String,
    /// Guild figure / emblem (`KNpc+0x25c`), written by `0x23` (`+0x87`), `0x24` (`kind == 5`),
    /// `0x65` (`+0x05`), and `0x62` sub `0x28` (`+0x57`).
    pub tong_figure: u32,
    /// Guild flag (`KNpc+0x260`), written by `0x23` (`+0x8b`), `0x24` (`kind == 5`),
    /// `0x65` (`+0x0d`), and `0x62` sub `0x28` (`+0x52`).
    pub tong_flag: u8,
    /// `0x23 +0x8c` / `0x24 +0xeb` (`KNpc+0x1ec`, len `+0x20c`): custom overhead text title drawn
    /// when `custom_text_title_enabled` is true (`0x004faece..0x004faf38`). Wire field name retained per `U-7-5`.
    pub stall_name: String,
    /// `0x23 +0xcc` / `0x24 +0xcb` (`KNpc+0x2ac`, writer `0x004abc00`, U-7 resolved): overhead stall
    /// banner text read by `0x004abba0` and drawn by `0x004f98d0` when `stall_state > 0`. Wire field name retained per `U-7-5`.
    pub secondary_name: String,
    /// `KNpc+0x2a8` stall state (`0x004abb50`/`0x004abb70`), written by `0x25` `flags1` `hint == 1`
    /// (`0x004e4ad2..0x004e4aea`). Nonzero enables stall banner rendering (`0x004f98d0`).
    pub stall_state: u8,
    /// Mirrors `KNpc+0x1d8 == -1` (`0x004e38f5..0x004e3926`): true on kind-5 `0x24` when
    /// `(tong_banner_raw & 0x00ff_ffff) == 0x00ff_ffff`, enabling custom text title (`+0x1ec`).
    pub custom_text_title_enabled: bool,
    pub npc_res_type: String,
    pub walk_speed: u16,
    pub run_speed: u16,
    pub jump_speed: u16,
    /// Authoritative health value in FEAT-11: percent (0..=100).
    pub life_percent: u8,
    pub equipment: EntityEquipment,
    /// Facing direction (0..=63).
    pub dir: u8,
    /// Impulse displacement speed for KnockBack/forced movement.
    pub knockback_speed: u16,
    /// Ground elevation and overhead height offset.
    pub map_z: i32,
    pub stature_offset: i32,
    /// Current state and animation frame.
    pub doing: NpcDoing,
    pub cur_frame: u32,
    /// Frame budget of the current state in 18 TPS simulation ticks.
    pub total_frames: u32,
    /// Immutable clip-derived frame budgets per `NpcDoing`.
    /// Prepared by `WorldSimulation::feed_network_frame` via `WorldRenderBridge::prepare_entity_durations`.
    pub action_durations: ActionDurationTable,
    /// Diagnostic counter for commands resolved using fallback frame timing.
    pub duration_fallbacks: u32,
    pub target_mps: Option<(i32, i32)>,
    /// Detailed spatial coordinate inside the world grid (Region, Cell, subcell Q22.10 offset).
    pub spatial: MapCellCoord,
    /// Pool slot index (`0..=14`) of the `KRegion` that currently owns this entity.
    pub region_slot: Option<usize>,
    pub last_active_tick: Option<u64>,
    /// Raw entity flags word mirrored from entity sync.
    pub entity_flags: u32,
    /// Alternate part-slot selector bit mirrored from `0x23` mask `0x1000` (`KNpc+0x3a18`,
    /// `0x0050ac49..0x0050ac90 -> 0x004fc9d0 -> 0x005f1cc0`).
    ///
    /// Does **not** hide model or overhead paint eligibility.
    /// `TODO(FEAT-14-EQUIP)`: alternate part-slot selection consumer (`U-8-3`).
    pub hidden_by_state_flag: bool,
    /// Attribute c1 word from sync packets (e.g. forced snap movement).
    pub attr_c1: u16,
    /// Attribute c2 word cleared on death.
    /// `TODO(FEAT-13-BUFFS)`: consumed by the FEAT-13 status/buff layer.
    pub attr_c2: u16,
    /// Miscellaneous status flag word.
    /// `TODO(FEAT-13-BUFFS)`: consumed by the FEAT-13 status/buff layer.
    pub misc_flags_f0: u32,
    /// Client-side lifetime in simulation ticks for transient entities (duration_s * 18).
    pub duration_ticks: u32,
    /// Raw state flags from `0x6d` minimal sync packets.
    ///
    /// Remains opaque to visibility culling (`visibility::evaluate_entity_visibility`).
    /// `TODO(FEAT-13-BUFFS)`: audit remaining raw `min_flags` bits (`docs/evidence/npc-duration-and-cooldown-audit.md`).
    pub min_flags: NpcMinFlags,
    /// Subworld index (negative indicates detached).
    /// `TODO(FEAT-11-02B)`: detached subworld producer support.
    pub subworld_index: i32,
    /// Concealment/visibility mode nibble (`KNpc+0xf8`, `0x004ae240..0x004ae261`).
    ///
    /// Consumed by `visibility::can_see_concealed` under `mode_fallback_allowed` (`0x004ae2b0`).
    pub mode_val: u8,
    /// Doing state hint and auxiliary payload from `0x25` `flags1`.
    ///
    /// Hint `1` updates `stall_state` (`KNpc+0x2a8`); hint `2` updates `aux_33dc` (`KNpc+0x33dc`).
    /// Remains opaque to visibility culling (`visibility::evaluate_entity_visibility`).
    /// `TODO(FEAT-14-EQUIP)`: audit remaining hint cases beyond stall (`1`) and `aux_33dc` (`2`) (`docs/evidence/npc-duration-and-cooldown-audit.md`).
    pub doing_hint: u8,
    pub hint_value: u8,
    /// Auxiliary sync state word (`KNpc+0x33dc`, written under `0x25` hint `2` with `0x8000` flag).
    ///
    /// Remains opaque to visibility culling (`visibility::evaluate_entity_visibility`).
    /// `TODO(FEAT-14-EQUIP)`: part-pass floor `min_slot` under `entity_flags & 0x8000` (`0x004f7055`, `U-8-2`, `docs/evidence/npc-duration-and-cooldown-audit.md`).
    pub aux_33dc: u32,
    /// Initial command id and raw `[param_x, param_y, param_z, extra, reserved]` parameters
    /// from `S2C 0x24` (`0x004e3662..0x004e36f7`).
    pub initial_command_id: u8,
    pub initial_command_params: [i32; 5],
    /// Last skill id and level decoded from attack/skill command.
    /// `TODO(FEAT-13-SKILLS)`: consumed by FEAT-13 combat/skill layer.
    pub last_skill_id: u16,
    pub last_skill_level: u8,
    /// Last typed attack target decoded from `S2cNpcCommandSync::decode_attack`.
    pub last_attack_target: Option<jx2_protocol::WireAttackTarget>,
    /// Player normal sync tail mirror; replaced on each player sync packet.
    pub player_normal_sync_mirror: PlayerNormalSyncMirror,
    /// Master entity identity and resolved slot key.
    pub master: LinkedEntityRef,
    /// Linked entity identity and resolved slot key.
    pub linked: LinkedEntityRef,
    /// Raw NPC +0xb0: base construction/reset writes zero at VA 0x0048eec5.
    /// Supported fresh spawns start at Some(0); None represents unobserved external input.
    /// Packet 0x24 writes at VA 0x004e3740; 0x89 writes at VA 0x004ed547, including zero.
    pub custom_camp: Option<u32>,
    /// Signed `KNpc+0x210` byte (`tt` in `GetRelation` `0x00493c37`; written by `0x23` `+0x0c`,
    /// kind-5 `0x24` `+0x57`, and `0x34` tag `0x50`). Consumed by rows 10–12 in `relation.rs`.
    pub relation_byte_210: Option<i8>,
    /// Signed `KNpc+0x211` mode nibble (`mv`/`mt` in `0x00493c37`; written by kind-5 `0x24`
    /// `+0x58 & 0xf` and `0x34` tag `0x52` low nibble). Consumed by rows 10–12 in `relation.rs`.
    pub relation_mode_211: Option<i8>,
    /// Signed `KNpc+0x212` submode nibble (`sv`/`st` in `0x00493c37`; written by kind-5 `0x24`
    /// `+0x58 >> 4` and `0x34` tag `0x52` high nibble). Consumed by rows 10–12 in `relation.rs`.
    pub relation_submode_212: Option<i8>,
    /// Authoritative `KNpc+0x264` DWORD (`gv`/`gt` in `0x00493c37`; written by `0x23` `+0x10d`,
    /// kind-5 `0x24` `+0x7a`, and `0x65` `+0x09`). Replaces `PlayerNormalSyncMirror::tong_name_id`
    /// and is consumed by rows 10–12 in `relation.rs`.
    pub tong_name_id: Option<u32>,
    /// Per-entity local wall-following avoidance state (`KNpc+0xd4`, `VA 0x005b05f0`).
    pub local_path_finder: jx2_nav::LocalPathFinder,
    /// Player walk/run state; written only by `WorldEntity::set_run_mode`.
    pub run_mode: bool,
    /// Immobilize root gate (`attr 0xa8 & 2`, `VA 0x004a60f9`; distinct from `attr_c1` concealment).
    pub immobilize_root: bool,
    /// Allows multi-step speed > 32 MPS without clamping to 31 (`attr 0x177 != 0`, `VA 0x004a5875`).
    pub allow_high_speed: bool,
    /// Active skill cast state driving `Attack` -> `Cast` -> `Stand` transitions.
    pub active_cast: Option<ActiveCastState>,
    /// Active 3-phase leap trajectory (`Special1 -> Special2 -> Special3`).
    pub leap: Option<LeapTrajectoryState>,
    /// Active `Type == 20` rush dash state (`NpcDoing::Attack`).
    pub rush: Option<RushState>,
    /// Monotonic per-entity counter incremented on each cast start.
    pub cast_seq_counter: u32,
    /// Circular 20-slot overhead numeric feedback queue (`0x35..0x37`, legacy anchor `0x004f7cb0`).
    pub overhead_feedback: jx2_combat::OverheadFeedbackQueue,
    /// Server-effective outer/inner damage bounds mirrored from `S2C 0x34` tags `0x24..=0x2b`.
    pub effective_damage: EffectiveDamageSync,
    /// Server-confirmed base/effective stats, unspent points, and equip modifiers (`S2C 0x23` + `S2C 0x34`).
    pub stat_sync: CharacterStatSync,
    /// Authoritative local absolute vitals (`S2C 0x23` + `S2C 0x34` tags `0x10..=0x19`).
    pub vital_sync: LocalVitalSync,
    /// Overhead NPC quest marker (`!` SFX 906 / `?` SFX 907) evaluated from `client_trigger.txt`.
    pub quest_marker: Option<NpcQuestMarker>,
    /// Transient overhead chat bubble from `Nearby` chat arrival (`0x004f91c0`).
    pub chat_bubble: Option<EntityChatBubble>,
    /// Reputation (`Danh vọng`, `S2C 0x34` tags `0x1c`/`0x1d`, `0x00508d6c`).
    pub reputation: i32,
    /// Charm (`Sức quyến rũ`, `S2C 0xa4` `+0x15..+0x19`, `0x004ee390`).
    pub charm: i32,
    /// High-tier reborn byte (`KPlayer+0x1c8`, `S2C 0x87` `pkt[1]`, `0x004ed440`).
    pub reborn_hi: u8,
    /// High-tier cultural byte (`KPlayer+0x1c9`, `S2C 0x87` `pkt[2]`, `0x004ed440`).
    pub cultural_hi: u8,
    /// Owned player titles (`(genre, detail)`) synced by `S2C 0x32` sub `0x0f`/`0x10`.
    pub owned_titles: Vec<(u8, u16)>,
    /// Active title `(genre, detail)` synced by `S2C 0x33` sub `0x00`.
    pub active_title: Option<(u8, u16)>,
    /// Legacy [KNpc+0x3424] (m_nBurstSpeedRate, 100 = 1.0x). See docs/evidence/missile-wait-time-attack-speed-scaling.md §2.2.
    pub burst_speed_rate: i32,
    /// Account Gold Coin (`IB Xu`, `KPlayer+0x65e4`) merged from `S2C 0x34` tags `0x59` (lo16, `0x00509c72`) and `0x5a` (hi16, `0x00509cd2`).
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.3 (consumed by `TASK-14-09-03`).
    pub ib_gold_coin: u32,
    /// `CollectionCoin` (`Get/SetCollectionCoin`, `0x0048ad70`/`0x0048ad90`) merged from `S2C 0x34` tags `0x5b` (lo16, `0x00509d35`) and `0x5c` (hi16, `0x00509daf`).
    /// See `docs/evidence/ibshop-end-to-end-parity.md` §2.3 (public library API for `TASK-14-09-03`).
    pub collection_coin: u32,
    /// `[npc+0x35e0]::0x51a6a0(0, v & 0x7ff, v >> 11)` from `S2C 0x34` tag `0x41`.
    /// See `docs/evidence/server-driven-ui-and-s2c-multiplexers.md` §5.
    /// TODO(FEAT-05-15-03): downstream `[npc+0x35e0]` consumer.
    pub npc_35e0_params: (u16, u16, u16),
    /// `KPlayer+0x1519c` (`GetGameData` idx `0x00`) merged from `S2C 0x34` tags `0x46` (hi16) / `0x47` (lo16).
    /// TODO(FEAT-05-15-03): downstream `GetGameData(0x00)` consumer.
    pub player_data_1519c: u32,
    /// `KPlayer+0x6668` (`GetGameData` idx `0x01`) merged from `S2C 0x34` tags `0x5f` (hi16) / `0x60` (lo16).
    /// TODO(FEAT-05-15-03): downstream `GetGameData(0x01)` consumer.
    pub player_data_6668: u32,
    /// `KPlayer+0x6674` (`GetGameData` idx `0x11`) from `S2C 0x34` tag `0x61`.
    /// TODO(FEAT-05-15-03): downstream `GetGameData(0x11)` consumer.
    pub player_data_6674: u32,
    /// `KPlayer+0x200` from `S2C 0x34` tag `0x69`.
    /// TODO(FEAT-05-15-03): downstream `KPlayer+0x200` consumer.
    pub player_field_200: i32,
    /// `KNpc+0x3a1c` boolean flag (`v > 0`) from `S2C 0x34` tag `0x80`.
    /// TODO(FEAT-05-15-03): downstream `KNpc+0x3a1c` consumer.
    pub npc_flag_3a1c: bool,
    /// `KNpc+0x3a20` (`GetGameData` idx `0x2b`) from `S2C 0x34` tag `0x81`.
    /// TODO(FEAT-05-15-03): downstream `GetGameData(0x2b)` consumer.
    pub npc_field_3a20: i32,
}

impl WorldEntity {
    pub(crate) fn new_baseline(dw_id: u32) -> Self {
        Self {
            key: EntityKey::default(),
            dw_id,
            template_id: 0,
            level: 0,
            sex: 0,
            figure: 0,
            kind: NpcKind::CombatNpc,
            series: Default::default(),
            camp: 0,
            route: 0,
            current_camp: 0,
            name: String::new(),
            title: String::new(),
            tong_name: String::new(),
            tong_title: String::new(),
            tong_figure: 0,
            tong_flag: 0,
            stall_name: String::new(),
            secondary_name: String::new(),
            stall_state: 0,
            custom_text_title_enabled: false,
            npc_res_type: String::new(),
            walk_speed: 0,
            run_speed: 0,
            jump_speed: 0,
            life_percent: 100,
            equipment: EntityEquipment::default(),
            dir: 0,
            knockback_speed: 0,
            map_z: 0,
            stature_offset: 0,
            doing: NpcDoing::Stand,
            cur_frame: 0,
            total_frames: 0,
            action_durations: Default::default(),
            duration_fallbacks: 0,
            target_mps: None,
            spatial: jx2_render::coords::mps_to_map(WorldMpsCoord::new_2d(0, 0)),
            region_slot: None,
            last_active_tick: None,
            entity_flags: 0,
            hidden_by_state_flag: false,
            attr_c1: 0,
            attr_c2: 0,
            misc_flags_f0: 0,
            duration_ticks: 0,
            min_flags: Default::default(),
            subworld_index: 0,
            mode_val: 0,
            doing_hint: 0,
            hint_value: 0,
            aux_33dc: 0,
            initial_command_id: 0,
            initial_command_params: [0; 5],
            last_skill_id: 0,
            last_skill_level: 0,
            last_attack_target: None,
            player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
            master: Default::default(),
            linked: Default::default(),
            custom_camp: Some(0),
            relation_byte_210: None,
            relation_mode_211: None,
            relation_submode_212: None,
            tong_name_id: None,
            local_path_finder: Default::default(),
            run_mode: false,
            immobilize_root: false,
            allow_high_speed: false,
            active_cast: None,
            leap: None,
            rush: None,
            cast_seq_counter: 0,
            overhead_feedback: Default::default(),
            effective_damage: Default::default(),
            stat_sync: Default::default(),
            vital_sync: Default::default(),
            quest_marker: None,
            chat_bubble: None,
            reputation: 0,
            charm: 0,
            reborn_hi: 0,
            cultural_hi: 0,
            owned_titles: Vec::new(),
            active_title: None,
            burst_speed_rate: 100,
            ib_gold_coin: 0,
            collection_coin: 0,
            npc_35e0_params: (0, 0, 0),
            player_data_1519c: 0,
            player_data_6668: 0,
            player_data_6674: 0,
            player_field_200: 0,
            npc_flag_3a1c: false,
            npc_field_3a20: 0,
        }
    }

    /// Server `KNpc` flag `0x100` = `bRunMode` (`C2S 0x24` cmd 3/4, `S2C 0x23 +0x3d` bit `0x0004`).
    pub const ENTITY_FLAG_RUN_MODE: u32 = 0x100;
    /// Server `KNpc` flag `0x2` = `bRideHorse` (`S2C 0x34` tag `0x1e`, `S2C 0x23 +0x3d` bit `0x0008`, `S2C 0x27` cmd `5 | 6`).
    pub const ENTITY_FLAG_RIDE_HORSE: u32 = 0x2;

    /// Allocates the next monotonic non-zero cast sequence number for this entity.
    pub fn allocate_cast_seq(&mut self) -> u32 {
        self.cast_seq_counter = self.cast_seq_counter.wrapping_add(1).max(1);
        self.cast_seq_counter
    }

    /// Legacy `0x0050ab70` (`S2C 0x34` tag `0x1e`) keeps `KNpc+0x2f0` (`Flag 0x2`) and visual mount state unified; see docs/evidence/mount-sync-skillbar-and-cast-gates.md §1.
    pub fn set_riding(&mut self, riding: bool) {
        self.equipment.is_riding = riding;
        if riding {
            self.entity_flags |= Self::ENTITY_FLAG_RIDE_HORSE;
        } else {
            self.entity_flags &= !Self::ENTITY_FLAG_RIDE_HORSE;
        }
    }

    /// Single writer for run mode: keeps `run_mode`, the raw flag mirror, and active `Walk`/`Run` doing in step.
    pub fn set_run_mode(&mut self, running: bool) {
        self.run_mode = running;
        if running {
            self.entity_flags |= Self::ENTITY_FLAG_RUN_MODE;
        } else {
            self.entity_flags &= !Self::ENTITY_FLAG_RUN_MODE;
        }
        if matches!(self.doing, NpcDoing::Walk | NpcDoing::Run) {
            self.doing = if running {
                NpcDoing::Run
            } else {
                NpcDoing::Walk
            };
        }
    }

    /// Returns the continuous Map Pixel Space (MPS) coordinate derived from `self.spatial`.
    #[inline]
    pub fn mps_pos(&self) -> WorldMpsCoord {
        map_to_mps(&self.spatial)
    }

    /// Prepares deterministic action durations from immutable clip metadata.
    ///
    /// Consumes a complete slice of [`VisualClipMetadata`] snapshots and replaces
    /// the active action duration table. Running states retain their current frame
    /// budget; subsequent commands use the updated durations.
    pub fn prepare_action_durations(
        &mut self,
        clips: &[VisualClipMetadata],
    ) -> DurationPreparation {
        self.action_durations = ActionDurationTable::from_clips(clips);
        let prepared_states = self.action_durations.prepared_states();
        DurationPreparation {
            prepared_states,
            unresolved_states: NPC_DOING_STATE_COUNT.saturating_sub(prepared_states),
        }
    }

    /// Unpacks `(mantle_res_id, mantle_level)` from `equipment.packed_23` (`S2C 0x24` `0x004e3403`).
    #[must_use]
    pub const fn decoded_mantle(&self) -> Option<(u16, u8)> {
        if self.equipment.packed_23 == 0 {
            return None;
        }
        let raw = self.equipment.packed_23 as i16 as i32;
        let res_id = (raw & 0x7ff) as u16;
        let level = ((raw & 0xf800) >> 11) as u8;
        Some((res_id, level))
    }

    /// Applies duration precedence for a command: explicit wire value, prepared clip metadata
    /// (scaled by `ankylose_speed_rate`), or tracked fallback.
    pub fn resolve_command_duration(
        &mut self,
        doing: NpcDoing,
        explicit: Option<u16>,
    ) -> ResolvedActionDuration {
        let resolved = resolve_action_duration_with_ankylose_rate(
            &self.action_durations,
            doing,
            explicit,
            self.stat_sync.ankylose_speed_rate,
        );
        if resolved.is_fallback() {
            self.duration_fallbacks = self.duration_fallbacks.saturating_add(1);
        }
        resolved
    }

    /// Applies an [`NpcCommand`] to this entity, checking [`can_change_doing_for_entity`] priority guards.
    ///
    /// Returns `true` if the command was accepted, or `false` if rejected by state priority guards.
    pub fn apply_command_with_scope(&mut self, cmd: NpcCommand, is_local: bool) -> bool {
        let target_active = self.target_mps.is_some();
        if !can_change_doing_for_entity(
            self.doing,
            self.cur_frame,
            self.total_frames,
            target_active,
            is_local,
            &cmd,
        ) {
            return false;
        }

        let cur_mps = self.mps_pos();
        // Pre-validate leap trajectory before clearing active state so `speed <= 0` rejects cleanly.
        let prepared_leap = if let NpcCommand::Leap {
            skill_id,
            skill_level,
            skill_type,
            target_x,
            target_y,
            up_frames,
            down_frames,
            speed,
        } = cmd
        {
            match compute_leap_trajectory(
                skill_id,
                skill_level,
                skill_type,
                (cur_mps.x, cur_mps.y),
                (target_x, target_y),
                (up_frames, down_frames),
                speed,
            ) {
                Some(traj) => Some(traj),
                None => return false,
            }
        } else {
            None
        };

        // Clear any pending active cast, leap, or rush when an interrupting or replacement command is accepted.
        self.active_cast = None;
        self.leap = None;
        self.rush = None;

        match cmd {
            NpcCommand::None => {
                self.doing = NpcDoing::None;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.total_frames = 0;
                self.last_attack_target = None;
                self.local_path_finder.reset();
            }
            NpcCommand::Action { doing, frames } => {
                self.doing = doing;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                if matches!(
                    doing,
                    NpcDoing::None | NpcDoing::Stand | NpcDoing::Death | NpcDoing::Corpse
                ) {
                    self.last_attack_target = None;
                }
                // No `.max(1)` here: an explicit `Some(0)` keeps its previous
                // meaning. Only `None` consults the duration precedence.
                let resolved = self.resolve_command_duration(doing, frames);
                self.total_frames = resolved.frames;
            }
            NpcCommand::Stand => {
                self.doing = NpcDoing::Stand;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.total_frames = 0;
                self.last_attack_target = None;
                self.local_path_finder.reset();
            }
            NpcCommand::Walk {
                target_mps_x,
                target_mps_y,
            } => {
                if cur_mps.x == target_mps_x && cur_mps.y == target_mps_y {
                    self.doing = NpcDoing::Stand;
                    self.target_mps = None;
                    self.last_attack_target = None;
                } else {
                    self.doing = NpcDoing::Walk;
                    self.target_mps = Some((target_mps_x, target_mps_y));
                    self.dir = dir64_from_delta(target_mps_x - cur_mps.x, target_mps_y - cur_mps.y);
                }
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.total_frames = 0;
                self.local_path_finder.reset();
            }
            NpcCommand::Run {
                target_mps_x,
                target_mps_y,
            } => {
                if cur_mps.x == target_mps_x && cur_mps.y == target_mps_y {
                    self.doing = NpcDoing::Stand;
                    self.target_mps = None;
                    self.last_attack_target = None;
                } else {
                    self.doing = NpcDoing::Run;
                    self.target_mps = Some((target_mps_x, target_mps_y));
                    self.dir = dir64_from_delta(target_mps_x - cur_mps.x, target_mps_y - cur_mps.y);
                }
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.total_frames = 0;
                self.local_path_finder.reset();
            }
            NpcCommand::Jump {
                target_mps_x,
                target_mps_y,
            } => {
                if cur_mps.x == target_mps_x && cur_mps.y == target_mps_y {
                    self.doing = NpcDoing::Stand;
                    self.target_mps = None;
                    self.last_attack_target = None;
                } else {
                    self.doing = NpcDoing::Jump;
                    self.target_mps = Some((target_mps_x, target_mps_y));
                    self.dir = dir64_from_delta(target_mps_x - cur_mps.x, target_mps_y - cur_mps.y);
                }
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.total_frames = 0;
            }
            NpcCommand::Attack {
                target_x,
                target_y,
                frames,
            } => {
                self.doing = NpcDoing::Attack;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.dir = dir64_from_delta(target_x - cur_mps.x, target_y - cur_mps.y);
                self.cur_frame = 0;
                let resolved = self.resolve_command_duration(self.doing, frames);
                self.total_frames = resolved.frames.max(1);
            }
            NpcCommand::Cast {
                skill_id: _,
                skill_level: _,
                target_x,
                target_y,
                frames,
            } => {
                self.doing = NpcDoing::Cast;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.dir = dir64_from_delta(target_x - cur_mps.x, target_y - cur_mps.y);
                self.cur_frame = 0;
                let resolved = self.resolve_command_duration(self.doing, frames);
                self.total_frames = resolved.frames.max(1);
            }
            NpcCommand::Leap { .. } => {
                let traj = prepared_leap.expect("leap trajectory validated above");
                self.doing = NpcDoing::Special1;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.dir = traj.dir64;
                self.cur_frame = 0;
                self.total_frames = u32::from(traj.up_frames).max(1);
                self.last_skill_id = traj.skill_id;
                self.last_skill_level = traj.skill_level;
                self.leap = Some(traj);
                self.local_path_finder.reset();
            }
            NpcCommand::Hurt { frames } => {
                self.doing = NpcDoing::Hurt;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.total_frames = frames.max(1);
            }
            NpcCommand::Death { frames } => {
                self.doing = NpcDoing::Death;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.last_attack_target = None;
                self.quest_marker = None;
                let resolved = self.resolve_command_duration(self.doing, frames);
                self.total_frames = resolved.frames.max(1);
            }
            NpcCommand::Corpse { frames } => {
                self.doing = NpcDoing::Corpse;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                self.last_attack_target = None;
                self.quest_marker = None;
                let resolved = self.resolve_command_duration(self.doing, frames);
                self.total_frames = resolved.frames;
            }
            NpcCommand::Knockdown { frames } => {
                self.doing = NpcDoing::Knockdown;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                let resolved = self.resolve_command_duration(self.doing, frames);
                self.total_frames = resolved.frames.max(1);
            }
            NpcCommand::Revive { frames } => {
                self.doing = NpcDoing::Revive;
                self.target_mps = None;
                self.knockback_speed = 0;
                self.cur_frame = 0;
                let resolved = self.resolve_command_duration(self.doing, frames);
                self.total_frames = resolved.frames.max(1);
            }
            NpcCommand::KnockBack {
                target_mps_x,
                target_mps_y,
                speed,
            } => {
                self.doing = NpcDoing::KnockBack;
                self.target_mps = Some((target_mps_x, target_mps_y));
                self.knockback_speed = speed;
                self.dir = dir64_from_delta(target_mps_x - cur_mps.x, target_mps_y - cur_mps.y);
                self.cur_frame = 0;
                self.total_frames = 0;
            }
        }
        true
    }

    /// Local-entity shorthand for [`Self::apply_command_with_scope`] (`is_local = true`).
    pub fn apply_command(&mut self, cmd: NpcCommand) -> bool {
        self.apply_command_with_scope(cmd, true)
    }
}

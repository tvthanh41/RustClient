//! Character Finite State Machine (`NpcDoing`, `NpcCommand` & State Priority Guards).
//!
//! Reconstructs the 29-state character FSM (`0..28`) and dispatch guards from Kingsoft's JX2 (2021):
//! - State Dispatch Table: `VA 0x008733f8` (file offset `0x4727f8`) in `z_unpacked.exe`.
//! - State Priority Guards: `CanChangeDoing` at `VA 0x0049ee20`.
//! - Action Mapping: `KNpc::Paint` Doing -> `LogicalAction` at `VA 0x004a2574`.

use jx2_render::LogicalAction;

/// Authoritative 29-state character finite state machine (`0..28`).
///
/// Grounded in Kingsoft Client 2021 `z_unpacked.exe` (`VA 0x008733f8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum NpcDoing {
    #[default]
    None = 0,
    Stand = 1,
    Walk = 2,
    Run = 3,
    Jump = 4,
    Skill = 5,
    Magic = 6,
    Attack = 7,
    Sit = 8,
    Hurt = 9,
    Death = 10,
    Defense = 11,
    Idle = 12,
    SpecialSkill = 13,
    Special1 = 14,
    Special2 = 15,
    Special3 = 16,
    RunAttack = 17,
    ManyAttack = 18,
    JumpAttack = 19,
    Revive = 20,
    Stall = 21,
    MovePos = 22,
    KnockBack = 23,
    Drag = 24,
    Special4 = 25,
    None2 = 26,
    RunAttackMagic = 27,
    Pet = 28,
}

impl NpcDoing {
    /// Converts a raw wire integer to `NpcDoing`.
    ///
    /// Unknown values (`> 28`) safely map to `NpcDoing::Stand`.
    pub fn from_u8(val: u8) -> Self {
        match val {
            0 => Self::None,
            1 => Self::Stand,
            2 => Self::Walk,
            3 => Self::Run,
            4 => Self::Jump,
            5 => Self::Skill,
            6 => Self::Magic,
            7 => Self::Attack,
            8 => Self::Sit,
            9 => Self::Hurt,
            10 => Self::Death,
            11 => Self::Defense,
            12 => Self::Idle,
            13 => Self::SpecialSkill,
            14 => Self::Special1,
            15 => Self::Special2,
            16 => Self::Special3,
            17 => Self::RunAttack,
            18 => Self::ManyAttack,
            19 => Self::JumpAttack,
            20 => Self::Revive,
            21 => Self::Stall,
            22 => Self::MovePos,
            23 => Self::KnockBack,
            24 => Self::Drag,
            25 => Self::Special4,
            26 => Self::None2,
            27 => Self::RunAttackMagic,
            28 => Self::Pet,
            _ => Self::Stand,
        }
    }

    /// Returns the raw integer value (`0..=28`).
    #[inline]
    pub fn to_u8(self) -> u8 {
        self as u8
    }

    /// Maps all 29 game simulation states (`NpcDoing`) exhaustively onto the 15
    /// physical animation actions (`LogicalAction`) in `jx2_render::npcres`.
    ///
    /// Approximate action mappings:
    /// - `Jump` maps to `LogicalAction::Run` (no discrete jumping animation clip; see `TODO(FEAT-11-06-ANIM)`).
    /// - `Sit`, `Stall`, `Idle`, and `Pet` map to `LogicalAction::NormalStand` (no discrete sitting/stall clip; see `TODO(FEAT-11-06-ANIM)`).
    /// - `Skill`, `Magic`, `SpecialSkill`, `RunAttack`, and `RunAttackMagic` map to `LogicalAction::Attack1` (see `TODO(FEAT-11-06-ANIM)`).
    /// - `MovePos` maps to `LogicalAction::Run`.
    /// - `Drag` maps to `LogicalAction::Knockback`.
    ///
    /// Note: Mount/dismount is a model swap (`KNpcRes`), not a distinct `LogicalAction`,
    /// and is handled in Task-11-06.
    #[inline]
    pub fn to_logical_action(self) -> LogicalAction {
        match self {
            Self::None | Self::None2 => LogicalAction::NormalStand,
            Self::Stand => LogicalAction::NormalStand,
            Self::Walk => LogicalAction::Walk,
            Self::Run => LogicalAction::Run,
            Self::Jump => LogicalAction::Run,
            Self::Skill
            | Self::Magic
            | Self::SpecialSkill
            | Self::RunAttack
            | Self::RunAttackMagic => LogicalAction::Attack1,
            Self::Attack => LogicalAction::Attack1,
            Self::ManyAttack => LogicalAction::Attack2,
            Self::Special1
            | Self::Special2
            | Self::Special3
            | Self::Special4
            | Self::JumpAttack => LogicalAction::CritAttack,
            Self::Sit | Self::Stall | Self::Idle | Self::Pet => LogicalAction::NormalStand,
            Self::Hurt => LogicalAction::Hurt,
            Self::Death => LogicalAction::Death,
            Self::Defense => LogicalAction::Block,
            Self::Revive => LogicalAction::GetUp,
            Self::MovePos => LogicalAction::Run,
            Self::KnockBack | Self::Drag => LogicalAction::Knockback,
        }
    }
}

impl From<NpcDoing> for u8 {
    #[inline]
    fn from(doing: NpcDoing) -> Self {
        doing as u8
    }
}

impl PartialEq<u8> for NpcDoing {
    #[inline]
    fn eq(&self, other: &u8) -> bool {
        (*self as u8) == *other
    }
}

impl PartialEq<NpcDoing> for u8 {
    #[inline]
    fn eq(&self, other: &NpcDoing) -> bool {
        *self == (*other as u8)
    }
}

/// Commands dispatched to an entity to trigger actions or state transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NpcCommand {
    Stand,
    Walk {
        target_mps_x: i32,
        target_mps_y: i32,
    },
    Run {
        target_mps_x: i32,
        target_mps_y: i32,
    },
    Jump {
        target_mps_x: i32,
        target_mps_y: i32,
    },
    Sit,
    Skill {
        skill_id: u16,
        skill_level: u8,
        target_x: i32,
        target_y: i32,
    },
    Attack {
        target_x: i32,
        target_y: i32,
    },
    Magic {
        target_x: i32,
        target_y: i32,
    },
    Hurt {
        frames: u16,
    },
    Death,
    Revive,
    KnockBack {
        target_mps_x: i32,
        target_mps_y: i32,
        speed: u16,
    },
}

/// Authoritative state priority guard checking whether an incoming command
/// can interrupt the active state (`CanChangeDoing` at `VA 0x0049ee20` / `VA 0x00875200`).
pub fn can_change_doing(
    current_doing: NpcDoing,
    cur_frame: u32,
    total_frames: u32,
    cmd: &NpcCommand,
) -> bool {
    // Death is absolute terminal state: blocks ALL commands except Revive.
    if current_doing == NpcDoing::Death {
        return matches!(cmd, NpcCommand::Revive);
    }

    // Death command always interrupts any non-death state.
    if matches!(cmd, NpcCommand::Death) {
        return true;
    }

    // While Hurt is actively staggering the entity (cur_frame < total_frames):
    // voluntary actions (Walk, Run, Jump, Sit, Attack, Skill, Magic, Stand) are blocked.
    // KnockBack can still displace the entity, and Revive is allowed.
    if current_doing == NpcDoing::Hurt && cur_frame < total_frames.max(1) {
        return matches!(
            cmd,
            NpcCommand::Hurt { .. } | NpcCommand::KnockBack { .. } | NpcCommand::Revive
        );
    }

    // Skill, Magic, and SpecialSkill casting cannot be interrupted by Hurt (poise at VA 0x0049ee48..0x0049ee5b)
    // or voluntary movement/actions while active.
    if (current_doing == NpcDoing::Skill
        || current_doing == NpcDoing::Magic
        || current_doing == NpcDoing::SpecialSkill)
        && cur_frame < total_frames.max(1)
    {
        return matches!(cmd, NpcCommand::KnockBack { .. });
    }

    // Forced movement (KnockBack, Drag) cannot be interrupted by voluntary commands while active.
    if (current_doing == NpcDoing::KnockBack || current_doing == NpcDoing::Drag)
        && cur_frame < total_frames.max(1)
    {
        return false;
    }

    // Jump cannot be interrupted by voluntary commands while in the air.
    if current_doing == NpcDoing::Jump && cur_frame < total_frames.max(1) {
        return matches!(cmd, NpcCommand::KnockBack { .. });
    }

    true
}

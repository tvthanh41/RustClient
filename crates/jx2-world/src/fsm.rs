//! Character Finite State Machine (`NpcDoing`, `NpcCommand` & State Priority Guards).
//!
//! Reconstructs the 29-state character FSM (`0..28`) and dispatch guards from Kingsoft's JX2 (2021):
//! - State Dispatch Table: `VA 0x008733f8` (file offset `0x4733f8`) in `z_unpacked.exe`.
//! - State Priority Guards: `CanChangeDoing` at `VA 0x0049ee20..0x0049ee75`.
//! - Paint Handler Grouping: `KNpc::Paint` 29-entry switch table at `VA 0x004a2574`.

use jx2_render::LogicalAction;

/// Default fallback action duration (18 ticks = 1.0 s at 18 TPS) used only when a command
/// carries no explicit duration and no verified clip metadata was prepared.
///
/// Resource-derived budgets live in [`crate::action_duration`] (`TASK-11-06-04`): preparation
/// converts the selected clip's duration into 18 TPS ticks and every use of this constant is
/// counted in `WorldEntity::duration_fallbacks`, so an unprepared entity is observable.
///
/// TODO(FEAT-11-06-04): confirm the `KNpc+0x391c..+0x391e` legacy frame scaling against a
/// concrete `KNpcRes` action entry before claiming tick-for-tick legacy parity.
pub const DEFAULT_UNLINKED_ACTION_FRAMES: u16 = 18;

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

    /// Semantic mapping from the 29 game simulation states (`NpcDoing`) to physical
    /// animation actions (`LogicalAction`) in `jx2_render::npcres`.
    ///
    /// This is a client gameplay-to-animation approximation informed by shared paint-handler
    /// targets in the `KNpc::Paint` switch table at `VA 0x004a2574` in `z_unpacked.exe`:
    /// - Entry 7 (`Attack`) and Entry 8 (`Sit`) share handler `0x004a1827` -> `LogicalAction::Attack1`.
    /// - Entry 20 (`Revive`) and Entry 22 (`MovePos`) share handler `0x004a1567` -> `LogicalAction::GetUp`.
    /// - Entry 23 (`KnockBack`) and Entry 24 (`Drag`) share handler `0x004a15fc` -> `LogicalAction::Knockback`.
    /// - Entry 13 (`SpecialSkill`) and Entry 27 (`RunAttackMagic`) share handler `0x004a1697` -> `LogicalAction::Attack1`.
    /// - Entry 18 (`ManyAttack`) and Entry 26 (`None2`) share handler `0x004a21c0` -> `LogicalAction::Attack2`.
    /// - `Jump` maps to `LogicalAction::Run` as an approximation; its switch
    ///   destination `0x004a14e8` differs from Run's `0x004a14b5`.
    /// - `Stall`, `Idle`, and `Pet` map to `LogicalAction::NormalStand`.
    ///
    /// This enum value is the metadata key: `TASK-11-06-04` converts each action's real clip
    /// duration into FSM ticks in [`crate::action_duration`], and clip selection itself stays
    /// in [`crate::visual_action`]. Verified visual parity of these mappings is still open
    /// (`TODO(FEAT-11-06-ANIM)`).
    #[inline]
    pub fn to_logical_action(self) -> LogicalAction {
        match self {
            Self::None => LogicalAction::NormalStand,
            Self::Stand => LogicalAction::NormalStand,
            Self::Walk => LogicalAction::Walk,
            Self::Run => LogicalAction::Run,
            Self::Jump => LogicalAction::Run,
            Self::Skill
            | Self::Magic
            | Self::SpecialSkill
            | Self::RunAttack
            | Self::RunAttackMagic => LogicalAction::Attack1,
            Self::Attack | Self::Sit => LogicalAction::Attack1, // 0x004a1827 shared handler
            Self::ManyAttack | Self::None2 => LogicalAction::Attack2, // 0x004a21c0 shared handler
            Self::Special1
            | Self::Special2
            | Self::Special3
            | Self::Special4
            | Self::JumpAttack => LogicalAction::CritAttack,
            Self::Stall | Self::Idle | Self::Pet => LogicalAction::NormalStand,
            Self::Hurt => LogicalAction::Hurt,
            Self::Death => LogicalAction::Death,
            Self::Defense => LogicalAction::Block,
            Self::Revive | Self::MovePos => LogicalAction::GetUp, // 0x004a1567 shared handler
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
    /// `SendCommand` id `1`: the handler sets `m_Doing = 0` (no action).
    None,
    /// Applies an evidenced `SendCommand` handler state without inventing a movement
    /// target (used by `0x26` command ids whose parameters are animation/duration data,
    /// not MPS targets).
    ///
    /// `frames: None` means "no explicit wire duration": the entity resolves the
    /// budget from prepared clip metadata, falling back to
    /// [`DEFAULT_UNLINKED_ACTION_FRAMES`] (`TASK-11-06-04`). `Some(n)` is always
    /// authoritative.
    Action {
        doing: NpcDoing,
        frames: Option<u16>,
    },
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
        frames: Option<u16>,
    },
    Attack {
        target_x: i32,
        target_y: i32,
        frames: Option<u16>,
    },
    Magic {
        target_x: i32,
        target_y: i32,
        frames: Option<u16>,
    },
    Hurt {
        /// Full 32-bit `param_y` from the client (`[+0x38f4]`).
        frames: u32,
    },
    Death {
        frames: Option<u16>,
    },
    Revive {
        frames: Option<u16>,
    },
    KnockBack {
        target_mps_x: i32,
        target_mps_y: i32,
        speed: u16,
    },
}

/// Authoritative state priority guard checking whether an incoming command
/// can interrupt the active state (`CanChangeDoing` at `VA 0x0049ee20..0x0049ee75`).
///
/// Grounded in disassembly of `z_unpacked.exe`:
/// - `Death` is absolute terminal state: blocks ALL commands except `Revive`.
/// - `Death` command always interrupts any non-death state (`VA 0x0049ee64`).
/// - `Skill` (`m_Doing == 5`) at `VA 0x0049ee3f`: permits ONLY `Hurt` (`cmd == Hurt`),
///   rejecting voluntary actions, knockback, and displacement (`VA 0x0049ee48..0x0049ee5d`).
/// - `Magic` (`m_Doing == 6`) at `VA 0x0049ee54`: completely uninterruptible during cast
///   (`VA 0x0049ee5d` unconditionally returns 0).
/// - `Hurt` (`m_Doing == 9`): while actively staggering (`cur_frame < total_frames`),
///   voluntary movement/attack commands are blocked.
/// - Forced movement (`KnockBack`, `Drag`, `Jump`): while displacement is active
///   (`target_mps_active`), voluntary movement commands are blocked.
pub fn can_change_doing(
    current_doing: NpcDoing,
    cur_frame: u32,
    total_frames: u32,
    target_mps_active: bool,
    cmd: &NpcCommand,
) -> bool {
    // Death is absolute terminal state: blocks ALL commands except Revive.
    if current_doing == NpcDoing::Death {
        return matches!(cmd, NpcCommand::Revive { .. });
    }

    // Skill casting (m_Doing == 5) at VA 0x0049ee3f..0x0049ee4c:
    // allows ONLY Hurt (cmd == 9), and rejects everything else (including Death and KnockBack).
    if current_doing == NpcDoing::Skill && cur_frame < total_frames.max(1) {
        return matches!(cmd, NpcCommand::Hurt { .. });
    }

    // Magic casting (m_Doing == 6) at VA 0x0049ee4e..0x0049ee5f:
    // unconditionally returns 0 (uninterruptible by damage, death, knockback, or voluntary commands).
    if current_doing == NpcDoing::Magic && cur_frame < total_frames.max(1) {
        return false;
    }

    // Death (cmd 8) and Hurt (cmd 9) unconditionally interrupt all other states (VA 0x0049ee64..0x0049ee70).
    if matches!(cmd, NpcCommand::Death { .. } | NpcCommand::Hurt { .. }) {
        return true;
    }

    // While Hurt is actively staggering the entity (cur_frame < total_frames):
    // voluntary actions (Walk, Run, Jump, Sit, Attack, Skill, Magic, Stand) are blocked.
    // Consecutive Hurt is handled above; KnockBack and Revive are allowed.
    if current_doing == NpcDoing::Hurt && cur_frame < total_frames.max(1) {
        return matches!(
            cmd,
            NpcCommand::KnockBack { .. } | NpcCommand::Revive { .. }
        );
    }

    // Forced movement (KnockBack, Drag) cannot be interrupted by voluntary commands while in flight.
    if (current_doing == NpcDoing::KnockBack || current_doing == NpcDoing::Drag)
        && target_mps_active
    {
        return matches!(cmd, NpcCommand::Hurt { .. } | NpcCommand::KnockBack { .. });
    }

    // Jump cannot be interrupted by voluntary commands while in the air.
    if current_doing == NpcDoing::Jump && target_mps_active {
        return matches!(cmd, NpcCommand::Hurt { .. } | NpcCommand::KnockBack { .. });
    }

    true
}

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
/// TODO(FEAT-11-06-09): confirm the `KNpc+0x391c..+0x391e` legacy frame scaling against a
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
    /// Dying state (`SendCommand(8)` at `VA 0x004a2a60`, `[+0x38f4] = 0x36`;
    /// `KNpc::Paint` `0x004a151b` -> `0xa` `死亡`). Only `cmd 9` (`Corpse`) exits.
    Death = 5,
    /// Corpse / post-death wait state (`SendCommand(9)` at `VA 0x004a3f30`;
    /// `KNpc::Paint` `0x004a153d` -> `0xa` `死亡`; `CanChangeDoing` rejects all
    /// external commands until internal `OnDoing(6)` revive completes).
    Corpse = 6,
    /// Attack/skill windup (`SendCommand(3/0x19)` -> `0x004a3d00`, transitions
    /// into `Cast` (`8`) via `0x004a6b32`; `KNpc::Paint` `0x004a1827` -> `0xc` `攻击1`).
    Attack = 7,
    /// Skill cast release (`0x004a3e50`, `KSkill::Cast`; `KNpc::Paint` shares
    /// `0x004a1827` -> `0xc` `攻击1`). Previously mislabeled `Sit`.
    Cast = 8,
    /// Hurt stagger (`SendCommand(10)` at `VA 0x004a3ff0`; `KNpc::Paint`
    /// `0x004a2058` -> `0x5` `被击`).
    Hurt = 9,
    /// Knockdown (`SendCommand(11)` at `VA 0x004a4040`, `[+0x38f4] = 0x36`;
    /// `KNpc::Paint` `0x004a207a` -> `0x9` `击倒`). Transitions through `GetUp` (`11`)
    /// when `[+0x33a0] == 0xb`. Previously mislabeled `Death`.
    Knockdown = 10,
    /// Getting up from knockdown (`0x004a40b0`, `[+0x38f4] = 0x1b`; `KNpc::Paint`
    /// `0x004a209c` -> `0xb` `爬起`). Previously mislabeled `Defense`.
    GetUp = 11,
    /// Secondary hurt/flinch (`0x004a56e0`, `[+0x38f4] = (i16)[+0x3902]`; `KNpc::Paint`
    /// `0x004a20be` -> `0x5` `被击`). Previously mislabeled `Idle`.
    Hurt2 = 12,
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
            5 => Self::Death,
            6 => Self::Corpse,
            7 => Self::Attack,
            8 => Self::Cast,
            9 => Self::Hurt,
            10 => Self::Knockdown,
            11 => Self::GetUp,
            12 => Self::Hurt2,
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
    /// Grounded in `KNpc::Paint` (`VA 0x004a2574`) and `\settings\npcres\基本动作表.txt`:
    /// - Entry 5 (`Death`) and Entry 6 (`Corpse`) set `0xa` (`死亡`) -> `LogicalAction::Death`.
    /// - Entry 7 (`Attack`) and Entry 8 (`Cast`) share handler `0x004a1827` (`0xc` `攻击1`) -> `LogicalAction::Attack1`.
    /// - Entry 9 (`Hurt`, `0x004a2058`) and Entry 12 (`Hurt2`, `0x004a20be`) set `0x5` (`被击`) -> `LogicalAction::Hurt`.
    /// - Entry 10 (`Knockdown`, `0x004a207a`) sets `0x9` (`击倒`) -> `LogicalAction::Knockdown`.
    /// - Entry 11 (`GetUp`, `0x004a209c`) sets `0xb` (`爬起`) -> `LogicalAction::GetUp`.
    /// - Entry 20 (`Revive`) and Entry 22 (`MovePos`) share handler `0x004a1567` -> `LogicalAction::GetUp`.
    /// - Entry 23 (`KnockBack`) and Entry 24 (`Drag`) share handler `0x004a15fc` -> `LogicalAction::Knockback`.
    /// - Entry 13 (`SpecialSkill`) and Entry 27 (`RunAttackMagic`) share handler `0x004a1697` -> `LogicalAction::Attack1`.
    /// - Entry 18 (`ManyAttack`) and Entry 26 (`None2`) share handler `0x004a21c0` -> `LogicalAction::Attack2`.
    /// - `Jump` maps to `LogicalAction::Run` as an approximation; its switch
    ///   destination `0x004a14e8` differs from Run's `0x004a14b5`.
    /// - `Stall` and `Pet` map to `LogicalAction::NormalStand`.
    ///
    /// This enum value is the metadata key: `TASK-11-06-04` converts each action's real clip
    /// duration into FSM ticks in [`crate::action_duration`], and clip selection itself stays
    /// in [`crate::visual_action`]. Full visual parity for states `13..=28` stays open
    /// (`TODO(FEAT-11-06-ANIM)`).
    #[inline]
    pub fn to_logical_action(self) -> LogicalAction {
        match self {
            Self::None => LogicalAction::NormalStand,
            Self::Stand => LogicalAction::NormalStand,
            Self::Walk => LogicalAction::Walk,
            Self::Run => LogicalAction::Run,
            Self::Jump => LogicalAction::Run,
            Self::Death | Self::Corpse => LogicalAction::Death,
            Self::Attack
            | Self::Cast
            | Self::SpecialSkill
            | Self::RunAttack
            | Self::RunAttackMagic => LogicalAction::Attack1,
            Self::ManyAttack | Self::None2 => LogicalAction::Attack2,
            Self::Special1
            | Self::Special2
            | Self::Special3
            | Self::Special4
            | Self::JumpAttack => LogicalAction::CritAttack,
            Self::Stall | Self::Pet => LogicalAction::NormalStand,
            Self::Hurt | Self::Hurt2 => LogicalAction::Hurt,
            Self::Knockdown => LogicalAction::Knockdown,
            Self::GetUp | Self::Revive | Self::MovePos => LogicalAction::GetUp,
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
    /// `SendCommand(8)` (`FUN_004a2a60`): enters `NpcDoing::Death (5)`.
    Death {
        frames: Option<u16>,
    },
    /// `SendCommand(9)` (`FUN_004a3f30`): enters `NpcDoing::Corpse (6)`.
    Corpse {
        frames: Option<u16>,
    },
    Attack {
        target_x: i32,
        target_y: i32,
        frames: Option<u16>,
    },
    /// `KSkill::Cast` execution (`0x004a3e50`): enters `NpcDoing::Cast (8)`.
    Cast {
        skill_id: u16,
        skill_level: u8,
        target_x: i32,
        target_y: i32,
        frames: Option<u16>,
    },
    Hurt {
        /// Full 32-bit `param_y` from the client (`[+0x38f4]`).
        frames: u32,
    },
    /// `SendCommand(11)` (`FUN_004a4040`): enters `NpcDoing::Knockdown (10)`.
    Knockdown {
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
/// - `Death` (`m_Doing == 5`, `VA 0x0049ee3f..0x0049ee4c`): permits ONLY `Corpse` (`cmd == 9`),
///   rejecting all other commands (including repeated `Death`, `Hurt`, `Knockdown`, moves).
/// - `Corpse` (`m_Doing == 6`, `VA 0x0049ee4e..0x0049ee5d`): unconditionally returns `false`;
///   exits only via internal `OnDoing(6)` completion (`VA 0x004a6ca0`).
/// - `Death` (`cmd 8`) and `Corpse` (`cmd 9`) unconditionally return `true` from any other state
///   (`VA 0x0049ee64..0x0049ee75`).
/// - `Hurt` (`cmd 10`) and `Knockdown` (`cmd 11`) interrupt active non-terminal states.
/// - Stagger/recovery states (`Hurt`, `Knockdown`, `GetUp`, `Hurt2`): while active
///   (`cur_frame < total_frames.max(1)`), voluntary movement/attack commands are blocked.
/// - Forced movement (`KnockBack`, `Drag`, `Jump`): while displacement is active
///   (`target_mps_active`), voluntary movement commands are blocked.
pub fn can_change_doing(
    current_doing: NpcDoing,
    cur_frame: u32,
    total_frames: u32,
    target_mps_active: bool,
    cmd: &NpcCommand,
) -> bool {
    let is_death_cmd = matches!(
        cmd,
        NpcCommand::Death { .. }
            | NpcCommand::Action {
                doing: NpcDoing::Death,
                ..
            }
    );
    let is_corpse_cmd = matches!(
        cmd,
        NpcCommand::Corpse { .. }
            | NpcCommand::Action {
                doing: NpcDoing::Corpse,
                ..
            }
    );

    // VA 0x0049ee3f..0x0049ee4c: when m_Doing == 5 (Death), ONLY cmd 9 (Corpse) returns 1.
    if current_doing == NpcDoing::Death {
        return is_corpse_cmd;
    }

    // VA 0x0049ee4e..0x0049ee5d: when m_Doing == 6 (Corpse), CanChangeDoing always returns 0.
    if current_doing == NpcDoing::Corpse {
        return false;
    }

    // VA 0x0049ee64..0x0049ee75: cmd 8 (Death) and cmd 9 (Corpse) always return 1
    // from any state outside {5, 6}.
    if is_death_cmd || is_corpse_cmd {
        return true;
    }

    // Incoming Hurt (cmd 10) / Knockdown (cmd 11) interrupt other active states.
    if matches!(
        cmd,
        NpcCommand::Hurt { .. }
            | NpcCommand::Knockdown { .. }
            | NpcCommand::Action {
                doing: NpcDoing::Hurt | NpcDoing::Knockdown,
                ..
            }
    ) {
        return true;
    }

    // While actively staggered, knocked down, or getting up, voluntary movement/attack
    // commands are blocked until recovery finishes.
    if matches!(
        current_doing,
        NpcDoing::Hurt | NpcDoing::Knockdown | NpcDoing::GetUp | NpcDoing::Hurt2
    ) && cur_frame < total_frames.max(1)
    {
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

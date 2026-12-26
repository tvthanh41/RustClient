//! Character Finite State Machine (`NpcDoing`, `NpcCommand` & State Priority Guards).
//!
//! Provides the 31-state character FSM (`0..=30`), command definitions, and state priority guards.

use jx2_render::LogicalAction;

/// Default fallback action duration (18 ticks = 1.0 s at 18 TPS) used only when a command
/// carries no explicit duration and no verified clip metadata was prepared.
///
/// Legacy `+0x391c..+0x391e` (`0x004aa380`) is `ISkill` 3-phase leap timing
/// (`docs/evidence/npc-duration-and-cooldown-audit.md`); skill-parameterized durations are
/// tracked under `TODO(FEAT-13-SKILLS)`.
pub const DEFAULT_UNLINKED_ACTION_FRAMES: u16 = 18;

/// 31-state character finite state machine (`0..=30`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum NpcDoing {
    #[default]
    None = 0,
    Stand = 1,
    Walk = 2,
    Run = 3,
    Jump = 4,
    /// Dying state. Only `Corpse` command exits.
    Death = 5,
    /// Corpse / post-death wait state. Rejects external commands until revive completes.
    Corpse = 6,
    /// Attack/skill windup. Transitions into `Cast`.
    Attack = 7,
    /// Skill cast release.
    Cast = 8,
    /// Hurt stagger.
    Hurt = 9,
    /// Knockdown state.
    Knockdown = 10,
    /// Getting up from knockdown.
    GetUp = 11,
    /// Secondary hurt/flinch.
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
    /// Stationary combat block/defend reaction (`S2C 0x26` cmd 6, legacy `m_Doing == 3`).
    Block = 29,
    /// Stationary combat dodge reaction (`S2C 0x26` cmd 7, legacy `m_Doing == 4`).
    Dodge = 30,
}

impl NpcDoing {
    /// Legacy `m_Doing == 0x19` (`KNpc::DoRide`, `0x004a4cf5`).
    pub const RIDE: Self = Self::Special4;

    /// Converts a raw wire integer to `NpcDoing`.
    ///
    /// Unknown values (`> 30`) safely map to `NpcDoing::Stand`.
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
            29 => Self::Block,
            30 => Self::Dodge,
            _ => Self::Stand,
        }
    }

    /// Returns the raw integer value (`0..=30`).
    #[inline]
    pub fn to_u8(self) -> u8 {
        self as u8
    }

    /// Semantic mapping from the 29 game simulation states (`NpcDoing`) to physical
    /// animation actions (`LogicalAction`) in `jx2_render::npcres`.
    ///
    /// - Entry 5 (`Death`) and Entry 6 (`Corpse`) map to `LogicalAction::Death`.
    /// - Entry 7 (`Attack`) and Entry 8 (`Cast`) map to `LogicalAction::Attack1`.
    /// - Entry 9 (`Hurt`) and Entry 12 (`Hurt2`) map to `LogicalAction::Hurt`.
    /// - Entry 10 (`Knockdown`) maps to `LogicalAction::Knockdown`.
    ///
    /// Maps remaining `KNpc::Paint` switch entries (`0x004a2574`) onto their fallback `LogicalAction`:
    /// - `SpecialSkill` (`13`), `RunAttack` (`17`), `RunAttackMagic` (`27`), and `Pet` (`28`) call `0x463760` (`0x4ae9a0(0)`); `Attack1`/`NormalStand` are static fallbacks.
    /// - `Special1..=Special3` (`14..=16`) call `0x463760` (`0x004a1753`/`0x004a17b1`/`0x004a17c9`); `CritAttack` is the fallback when `active_cast` is `None`.
    /// - `JumpAttack` (`19` at `0x004a20e0 -> 0x004fb690`) maps to `LogicalAction::CritAttack`; `Special4` (`25` at `0x004a2139`) loops via `0x4ae9a0(1)`.
    /// - `Stall` (`21` at `0x004a112f`) loops via `0x4ae9a0(1)`; `Pet` (`28` at `0x004a2156`) uses `0x4ae9a0(0)` with `LogicalAction::NormalStand` fallback.
    /// - `GetUp` (`11` at `0x004a209c`), `Revive` (`20` at `0x004a1567`), and `MovePos` (`22` at `0x004a1567`) map to `LogicalAction::GetUp`; `20/22` call `0x46ce80 + 0x4ae9a0(1)`.
    /// - `KnockBack` (`23` at `0x004a15fc`) and `Drag` (`24` at `0x004a15fc`) call `0x46ce80 + 0x4ae9a0(1)` with `LogicalAction::Knockback` fallback.
    /// - `ManyAttack` (`18` at `0x004a21c0`) and `None2` (`26` at `0x004a21c0`) are flag-only `0x4a21c0` mapping to `LogicalAction::Attack2`.
    /// - `Jump` maps to `LogicalAction::Run` as an approximation.
    ///
    /// This enum value is the metadata key: clip durations convert into FSM ticks
    /// in [`crate::action_duration`].
    #[inline]
    pub const fn to_logical_action(self) -> LogicalAction {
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
            Self::Block => LogicalAction::Block,
            Self::Dodge => LogicalAction::Dodge,
            Self::Knockdown => LogicalAction::Knockdown,
            Self::GetUp | Self::Revive | Self::MovePos => LogicalAction::GetUp,
            Self::KnockBack | Self::Drag => LogicalAction::Knockback,
        }
    }

    /// Returns `true` when this state enters at the end of its clip (`start_progress = 1.0`).
    /// See `docs/evidence/npc-animation-loop-and-playback.md` (`m_Doing == 6` `0x004a153d..0x004a155c`).
    #[must_use]
    pub const fn starts_at_action_end(self) -> bool {
        matches!(self, Self::Corpse)
    }

    /// Returns `true` when `KNpc::Paint` (`0x004a2574`) passes `1` (looping) to `KNpcRes::0x4ae9a0`.
    /// See docs/evidence/world-entity-sync-fsm-and-tables-parity.md (§3, Addendum 2026-12-18).
    #[must_use]
    pub const fn is_looping_paint(self) -> bool {
        match self {
            Self::Revive
            | Self::Stall
            | Self::MovePos
            | Self::KnockBack
            | Self::Drag
            | Self::Special4 => true,
            Self::Pet => false,
            _ => self.to_logical_action().is_looping(),
        }
    }

    /// Returns `true` when this state blocks voluntary client `MoveTo` commands
    /// (`KNpc::SendClientCommand`, `VA 0x0049d1db` & `0x0049d35b`, and
    /// `KNpc::CanExecuteCommand`, `VA 0x004a05b3`).
    ///
    /// `Walk`, `Run`, `Block`, and `Dodge` allow voluntary movement immediately;
    /// `Jump`, `Hurt`, death/stagger/combat/stall/forced-move states block it.
    #[inline]
    pub const fn blocks_client_move(self) -> bool {
        !matches!(
            self,
            Self::None
                | Self::Stand
                | Self::Walk
                | Self::Run
                | Self::None2
                | Self::Block
                | Self::Dodge
        )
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
    /// [`DEFAULT_UNLINKED_ACTION_FRAMES`]. `Some(n)` is always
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
    /// `SendCommand(8)`: enters `NpcDoing::Death (5)`.
    Death {
        frames: Option<u16>,
    },
    /// `SendCommand(9)`: enters `NpcDoing::Corpse (6)`.
    Corpse {
        frames: Option<u16>,
    },
    Attack {
        target_x: i32,
        target_y: i32,
        frames: Option<u16>,
    },
    /// `KSkill::Cast` execution: enters `NpcDoing::Cast (8)`.
    Cast {
        skill_id: u16,
        skill_level: u8,
        target_x: i32,
        target_y: i32,
        frames: Option<u16>,
    },
    /// 3-phase `Special1 -> Special2 -> Special3` leap (`skill_type == 7 | 14`, `0x004aa380`).
    Leap {
        skill_id: u16,
        skill_level: u8,
        skill_type: i32,
        target_x: i32,
        target_y: i32,
        up_frames: i32,
        down_frames: i32,
        speed: i32,
    },
    Hurt {
        /// Full 32-bit `param_y` frame duration parameter.
        frames: u32,
    },
    /// `SendCommand(11)`: enters `NpcDoing::Knockdown (10)`.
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

/// State priority guard checking whether an incoming command can interrupt the active state:
/// - `Death` permits ONLY `Corpse` (`cmd 9`), rejecting all other commands.
/// - `Corpse` unconditionally returns `false` (exits only via internal revive).
/// - `Death` (`cmd 8`) and `Corpse` (`cmd 9`) unconditionally return `true` from any other state.
/// - `Hurt` (`cmd 5`/`10`) and `Knockdown` (`cmd 11`) interrupt active non-terminal states.
/// - `Block` (`cmd 6`) and `Dodge` (`cmd 7`) are accepted only from `Stand`, and do not block
///   subsequent outgoing commands while active.
/// - Active `Cast` (`cur_frame < total_frames.max(1)`) rejects `NpcCommand::Attack` and
///   `NpcCommand::Leap` for all entities; active `Attack` rejects overlapping `NpcCommand::Attack`
///   and `NpcCommand::Leap` for local entities (`is_local = true`).
/// - Stagger/recovery states (`Hurt`, `Knockdown`, `GetUp`, `Hurt2`): while active
///   (`cur_frame < total_frames.max(1)`), voluntary movement/attack commands are blocked.
/// - Forced movement (`KnockBack`, `Drag`, `Jump`): while displacement is active
///   (`target_mps_active`), voluntary movement commands are blocked.
pub fn can_change_doing_for_entity(
    current_doing: NpcDoing,
    cur_frame: u32,
    total_frames: u32,
    target_mps_active: bool,
    is_local: bool,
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

    // When Death, ONLY Corpse command is permitted.
    if current_doing == NpcDoing::Death {
        return is_corpse_cmd;
    }

    // When Corpse, external commands cannot interrupt.
    if current_doing == NpcDoing::Corpse {
        return false;
    }

    // Death and Corpse commands always interrupt from any other state.
    if is_death_cmd || is_corpse_cmd {
        return true;
    }

    // Incoming Hurt (cmd 5/10) / Knockdown (cmd 11) interrupt other active states (`0x0049f44d`).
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

    // Incoming Block (cmd 6) / Dodge (cmd 7) are accepted only from Stand (`0x0049f053`).
    // See docs/evidence/s2c-0x26-combat-reaction-rubberbanding.md.
    if matches!(
        cmd,
        NpcCommand::Action {
            doing: NpcDoing::Block | NpcDoing::Dodge,
            ..
        }
    ) {
        return current_doing == NpcDoing::Stand;
    }

    // Cast blocks Attack/Leap for all entities (`0x004a0090..0x004a0106`);
    // Attack blocks overlapping Attack/Leap for the local player only (`0x004a037c..0x004a03c0`).
    if cur_frame < total_frames.max(1)
        && matches!(cmd, NpcCommand::Attack { .. } | NpcCommand::Leap { .. })
        && (current_doing == NpcDoing::Cast || (is_local && current_doing == NpcDoing::Attack))
    {
        return false;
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

/// Local-entity shorthand for [`can_change_doing_for_entity`] (`is_local = true`).
pub fn can_change_doing(
    current_doing: NpcDoing,
    cur_frame: u32,
    total_frames: u32,
    target_mps_active: bool,
    cmd: &NpcCommand,
) -> bool {
    can_change_doing_for_entity(
        current_doing,
        cur_frame,
        total_frames,
        target_mps_active,
        true,
        cmd,
    )
}

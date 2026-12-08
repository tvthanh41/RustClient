//! Client movement command emission (`KNpc::SendClientCommand`, `VA 0x0049d170..0x0049eb6d`
//! -> `C2S 0x23` `VA 0x005078d0`).

use jx2_protocol::{C2sNpcCommandSync, NpcCommandKind};

/// Minimum simulation-tick interval between consecutive outbound movement commands
/// (`KNpc+0x3914` at `VA 0x0049d226` / `0x004eed00`).
pub const MOVE_CMD_DEBOUNCE_TICKS: u64 = 2;

/// Per-axis MPS tolerance for suppressing duplicate move commands to the same target.
pub const DUPLICATE_TARGET_TOLERANCE_MPS: u32 = 4;

/// Reason a client `MoveTo` command was suppressed before emission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveBlockReason {
    /// Entity is in a doing state that blocks voluntary movement (`VA 0x0049d1db`, `0x0049d35b`).
    BlockedDoingState,
    /// Entity is rooted or movement-locked (`attr 0xa8 & 2` or `attr 0xc2 & 1`, `VA 0x0049d46d`).
    Immobilized,
    /// Fewer than [`MOVE_CMD_DEBOUNCE_TICKS`] ticks elapsed since the previous emitted command.
    Debounced,
    /// Entity is already moving to a previously emitted target within [`DUPLICATE_TARGET_TOLERANCE_MPS`] on both axes.
    DuplicateTarget,
}

/// Snapshot of local-player state evaluated by [`MovementCommandEmitter::try_emit_move_to`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveEmitRequest {
    pub target_mps: (i32, i32),
    /// Current map ID; masked to `u16` on the wire (`SO2GameSvrD 0x00663cab`).
    pub subworld_id: i32,
    pub loop_rate: u64,
    /// `true` when the entity's `NpcDoing` blocks voluntary movement (`NpcDoing::blocks_client_move`).
    pub doing_blocked: bool,
    /// `true` when the entity is immobilized (`immobilize_root || (attr_c2 & 1) != 0`).
    pub immobilized: bool,
    /// `true` when the entity is currently executing `Walk` or `Run`.
    pub is_moving: bool,
}

/// Stateful client `MoveTo` (`C2S 0x23`) emitter enforcing 2-tick debounce and duplicate-target suppression.
#[derive(Debug, Clone, Default)]
pub struct MovementCommandEmitter {
    last_sent_tick: Option<u64>,
    last_target_mps: Option<(i32, i32)>,
}

impl MovementCommandEmitter {
    /// Creates a new emitter with no previously emitted tick or target.
    #[inline]
    pub const fn new() -> Self {
        Self {
            last_sent_tick: None,
            last_target_mps: None,
        }
    }

    /// Clears the recorded last-sent tick and target so the next command is not debounced or suppressed.
    #[inline]
    pub fn reset(&mut self) {
        self.last_sent_tick = None;
        self.last_target_mps = None;
    }

    /// Returns the `loop_rate` tick at which the most recent command was emitted, if any.
    #[inline]
    pub const fn last_sent_tick(&self) -> Option<u64> {
        self.last_sent_tick
    }

    /// Returns the target MPS coordinate of the most recent emitted command, if any.
    #[inline]
    pub const fn last_target_mps(&self) -> Option<(i32, i32)> {
        self.last_target_mps
    }

    /// Returns `true` when fewer than [`MOVE_CMD_DEBOUNCE_TICKS`] ticks have elapsed since `last_sent_tick`.
    #[inline]
    pub const fn is_debounced(&self, loop_rate: u64) -> bool {
        matches!(
            self.last_sent_tick,
            Some(prev) if loop_rate.saturating_sub(prev) < MOVE_CMD_DEBOUNCE_TICKS
        )
    }

    /// Evaluates `req` against doing-state, immobilization, 2-tick debounce, and duplicate-target guards,
    /// returning a [`C2sNpcCommandSync`] (`0x23`, `MoveTo`) packet when emission is permitted.
    pub fn try_emit_move_to(
        &mut self,
        req: MoveEmitRequest,
    ) -> Result<C2sNpcCommandSync, MoveBlockReason> {
        if req.doing_blocked {
            return Err(MoveBlockReason::BlockedDoingState);
        }
        if req.immobilized {
            return Err(MoveBlockReason::Immobilized);
        }
        if self.is_debounced(req.loop_rate) {
            return Err(MoveBlockReason::Debounced);
        }
        if req.is_moving {
            if let Some((px, py)) = self.last_target_mps {
                if req.target_mps.0.abs_diff(px) <= DUPLICATE_TARGET_TOLERANCE_MPS
                    && req.target_mps.1.abs_diff(py) <= DUPLICATE_TARGET_TOLERANCE_MPS
                {
                    return Err(MoveBlockReason::DuplicateTarget);
                }
            }
        }

        self.last_sent_tick = Some(req.loop_rate);
        self.last_target_mps = Some(req.target_mps);

        Ok(C2sNpcCommandSync::new(
            NpcCommandKind::MoveTo,
            req.target_mps.0,
            req.target_mps.1,
            req.subworld_id & 0xFFFF,
            0,
            0,
        ))
    }
}

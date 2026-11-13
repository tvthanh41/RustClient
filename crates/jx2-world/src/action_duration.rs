//! Deterministic FSM action durations (`TASK-11-06-04`).
//!
//! This module owns **one** thing: the immutable per-entity frame budget that
//! the pure simulation consumes when a command has no explicit wire duration.
//! It converts already-verified clip metadata from
//! [`crate::visual_action::VisualClipMetadata`] (`TASK-11-06-03`) into 18 TPS
//! simulation ticks. It never owns a renderer, a GPU model, or elapsed time:
//! the same command must finish on the same tick whether the entity is
//! visible, off-window, never rendered, or rendered at a different cadence.
//!
//! # Legacy evidence (`KNpc+0x38f4` = `m_TotalFrames`)
//!
//! Re-disassembled on `2026-11-12` from the canonical
//! `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` bytes,
//! `SHA-256 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`,
//! private-server repack — not proof of official VNG rules):
//!
//! - `objdump -D -M intel --start-address=0x0049b000 --stop-address=0x004a6000`
//!   finds every `+0x38f4` write in that range. The constant writers are
//!   `0x004a2e7d` (`0x36` = 54, cmd 8), `0x004a4058` (`0x36`, cmd 11),
//!   `0x004a40ba` (`0x1b` = 27), plus zero-resets; the rest copy a value.
//! - `0x004a08c3` / `0x004a0933` compare `cur_frame` against `[npc+0x38f4]`,
//!   so the field is a **frame budget compared once per simulation tick**, not
//!   a millisecond timer.
//! - The command-14/15/16 handlers (`0x004a46ce`, `0x004a472a`, `0x004a4800`)
//!   read one **byte** from `npc+0x391c` / `+0x391d` / `+0x391e` into
//!   `[npc+0x38f4]`; those three bytes have exactly one writer, at
//!   `0x004aa5a9` / `0x004aa5b5` / `0x004aa5c1`, inside a routine that scales
//!   `KNpcRes` action slots (`0x422de0` index resolution, `0x4afbc0` direction
//!   index) by `(frame_index - 5)` and `idiv 2 * interval`. So the legacy
//!   budget is a **resource-derived frame count per action**, never a clock
//!   read and never a render call.
//!
//! # Known deviation (tracked, not hidden)
//!
//! The legacy budget is a frame count; this module converts the selected
//! clip's **duration** (ms, scaled by `speed_percent`) into ticks. The two
//! agree in shape (resource-derived, deterministic, tick-quantised) but the
//! exact frame→tick equivalence for the `0x391c..0x391e` scaling has not been
//! proven, so no parity claim is made. Explicit wire durations always win
//! (command-8 `0x36`, command-11 `0x36`, command-10 full-width `param_y`),
//! which is the verified precedence.
//!
//! `TODO(FEAT-11-06-09)`: confirm the `0x391c..0x391e` scaling against a
//! concrete `KNpcRes` action entry before any tick-for-tick parity claim.

use crate::fsm::{NpcDoing, DEFAULT_UNLINKED_ACTION_FRAMES};
use crate::sync::TICKS_PER_SECOND;
use crate::visual_action::VisualClipMetadata;

/// Duration of one simulation tick in milliseconds (`1000 / 18 TPS`).
///
/// Derived from the authoritative [`TICKS_PER_SECOND`] rate owner, never a
/// second hard-coded `18`.
pub const SIMULATION_TICK_MS: f32 = 1000.0 / TICKS_PER_SECOND as f32;

/// Number of `NpcDoing` states (`0..=28`) the table is keyed by.
pub const NPC_DOING_STATE_COUNT: usize = 29;

/// Where one resolved action frame budget came from.
///
/// This is a provenance label for diagnostics/tests, not a second timing
/// source: the budget itself is only ever the `total_frames` value on the
/// entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionDurationSource {
    /// An explicit wire/command value won (command 8/11 `0x36`, command 10
    /// full-width `param_y`, or an explicit `frames` payload).
    Explicit,
    /// Clip duration converted to 18 TPS ticks (`KNpcRes` resource facts).
    ClipMetadata,
    /// No explicit value and no verified metadata: the tracked 18-tick
    /// [`DEFAULT_UNLINKED_ACTION_FRAMES`] fallback.
    FallbackUnlinked,
}

/// Immutable per-entity action frame budget, keyed by simulation state.
///
/// Built only from [`VisualClipMetadata`] via [`Self::from_clips`]; it is a
/// plain snapshot with no clock and no renderer handle. One table per
/// entity, replaced (never accumulated) when the resource identity changes.
///
/// `Hurt` keeps an entry like every other state, but `NpcCommand::Hurt`
/// always carries the full-width wire dword, so its entry is informational
/// and never consulted (verified legacy precedence, `VA 0x004a4011`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionDurationTable {
    frames: [Option<u16>; NPC_DOING_STATE_COUNT],
}

impl Default for ActionDurationTable {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionDurationTable {
    /// Empty table: every action stays unresolved.
    pub const fn new() -> Self {
        Self {
            frames: [None; NPC_DOING_STATE_COUNT],
        }
    }

    /// Builds the table from immutable clip metadata.
    ///
    /// Every table slot is `NpcDoing::from_u8(i)` (discriminant order) and its
    /// value comes from the entry whose [`VisualClipMetadata::action`] equals
    /// [`NpcDoing::to_logical_action`] for that state, so the mapping is not
    /// duplicated here. States that share one logical action
    /// (`Attack`/`Cast`/`SpecialSkill`/...) therefore share one budget, which
    /// is exactly what the action inventory says. The first matching metadata
    /// wins per action; clip selection itself belongs to `TASK-11-06-08`.
    pub fn from_clips(clips: &[VisualClipMetadata]) -> Self {
        let mut table = Self::new();
        for state in 0..NPC_DOING_STATE_COUNT {
            let doing = NpcDoing::from_u8(state as u8);
            let action = doing.to_logical_action();
            if let Some(ticks) = clips
                .iter()
                .filter(|clip| clip.action == action)
                .find_map(ticks_from_clip_metadata)
            {
                table.frames[state] = Some(ticks);
            }
        }
        table
    }

    /// Prepared frame budget for one state, or `None` when the resource facts
    /// for its action are unavailable or unusable.
    #[inline]
    pub fn frames_for(&self, doing: NpcDoing) -> Option<u16> {
        self.frames[doing.to_u8() as usize]
    }

    /// Number of prepared states (`0..=29`).
    pub fn prepared_states(&self) -> usize {
        self.frames.iter().filter(|slot| slot.is_some()).count()
    }
}

/// Converts one verified clip's timing into an 18 TPS frame budget.
///
/// Policy (single source of truth for the conversion):
/// - `speed_percent` scales the clip: `effective_ms = total_duration_ms * 100 / speed`.
///   A zero speed (or a non-finite/zero scaled duration) is unusable → `None`.
/// - Ticks are quantised **up** (`ceil`) so a command never ends before its
///   clip would, with a floor of `1` tick (a command must occupy at least one
///   tick).
/// - The result is saturated at `u16::MAX` instead of wrapping or narrowing;
///   the caller widens to the entity's `u32` frame budget.
/// - `num_frames` is deliberately not used as the budget: it is the clip's
///   authored frame count, whose per-frame interval is not the simulation
///   tick, and the legacy frame→tick equivalence is unproven (module docs).
pub fn ticks_from_clip_metadata(meta: &VisualClipMetadata) -> Option<u16> {
    if meta.speed_percent == 0 {
        return None;
    }
    let duration_ms = meta.total_duration_ms;
    if !duration_ms.is_finite() || duration_ms <= 0.0 {
        return None;
    }
    // Widened to `f64` before scaling so a huge-but-finite `f32` duration
    // saturates instead of overflowing to infinity and being discarded.
    let effective_ms = f64::from(duration_ms) * 100.0 / f64::from(meta.speed_percent);
    if !effective_ms.is_finite() || effective_ms <= 0.0 {
        return None;
    }
    let ticks = (effective_ms / f64::from(SIMULATION_TICK_MS)).ceil();
    if !ticks.is_finite() || ticks < 1.0 {
        return None;
    }
    Some(ticks.min(f64::from(u16::MAX)) as u16)
}

/// Resolved frame budget for one command plus its provenance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedActionDuration {
    /// Frame budget in 18 TPS ticks; an explicit zero is preserved.
    pub frames: u32,
    /// Which precedence step produced [`Self::frames`].
    pub source: ActionDurationSource,
}

impl ResolvedActionDuration {
    /// `true` when the tracked 18-tick fallback was used.
    #[inline]
    pub fn is_fallback(self) -> bool {
        self.source == ActionDurationSource::FallbackUnlinked
    }
}

/// Applies the verified duration precedence for one command.
///
/// 1. An explicit u16 value (`Some`) wins and is widened verbatim, including
///    command-8/11 `0x36`. Full-width command-10 Hurt bypasses this resolver
///    in [`crate::WorldEntity::apply_command`].
/// 2. Otherwise the prepared [`ActionDurationTable`] entry for the command's
///    state wins (clip-derived ticks).
/// 3. Otherwise the tracked [`DEFAULT_UNLINKED_ACTION_FRAMES`] fallback is
///    used and reported as [`ActionDurationSource::FallbackUnlinked`] so
///    missing preparation stays observable.
pub fn resolve_action_duration(
    table: &ActionDurationTable,
    doing: NpcDoing,
    explicit: Option<u16>,
) -> ResolvedActionDuration {
    if let Some(frames) = explicit {
        return ResolvedActionDuration {
            frames: u32::from(frames),
            source: ActionDurationSource::Explicit,
        };
    }
    match table.frames_for(doing) {
        Some(frames) => ResolvedActionDuration {
            frames: u32::from(frames),
            source: ActionDurationSource::ClipMetadata,
        },
        None => ResolvedActionDuration {
            frames: u32::from(DEFAULT_UNLINKED_ACTION_FRAMES),
            source: ActionDurationSource::FallbackUnlinked,
        },
    }
}

/// Outcome of preparing one entity's duration metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DurationPreparation {
    /// States that received a clip-derived budget.
    pub prepared_states: usize,
    /// States without verified clip timing (tracked fallback at command time).
    pub unresolved_states: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_render::LogicalAction;

    fn meta(
        action: LogicalAction,
        frames: u32,
        interval_ms: f32,
        speed: u32,
    ) -> VisualClipMetadata {
        VisualClipMetadata {
            action,
            clip_name: "clip".to_string(),
            num_frames: frames,
            frame_interval_ms: interval_ms,
            total_duration_ms: frames as f32 * interval_ms,
            speed_percent: speed,
        }
    }

    #[test]
    fn tick_conversion_rounds_up_with_floor_one() {
        // 2 x 160 = 320ms -> 5.76 -> 6 ticks.
        assert_eq!(
            ticks_from_clip_metadata(&meta(LogicalAction::Hurt, 2, 160.0, 100)),
            Some(6)
        );
        // 8 x 160 = 1280ms -> 23.04 -> 24 ticks.
        assert_eq!(
            ticks_from_clip_metadata(&meta(LogicalAction::Attack1, 8, 160.0, 100)),
            Some(24)
        );
        // A sub-tick clip still occupies one tick.
        assert_eq!(
            ticks_from_clip_metadata(&meta(LogicalAction::Hurt, 1, 40.0, 100)),
            Some(1)
        );
    }

    #[test]
    fn tick_conversion_applies_speed_and_rejects_unusable_input() {
        // 200% speed halves the duration (16 x 160 = 2560ms -> 1280ms -> 24 ticks).
        assert_eq!(
            ticks_from_clip_metadata(&meta(LogicalAction::Walk, 16, 160.0, 200)),
            Some(24)
        );
        assert_eq!(
            ticks_from_clip_metadata(&meta(LogicalAction::Walk, 16, 160.0, 0)),
            None
        );
        let mut zero = meta(LogicalAction::Walk, 4, 160.0, 100);
        zero.total_duration_ms = 0.0;
        assert_eq!(ticks_from_clip_metadata(&zero), None);
        let mut nan = meta(LogicalAction::Walk, 4, 160.0, 100);
        nan.total_duration_ms = f32::NAN;
        assert_eq!(ticks_from_clip_metadata(&nan), None);
    }

    #[test]
    fn tick_conversion_saturates_instead_of_wrapping() {
        assert_eq!(
            ticks_from_clip_metadata(&meta(LogicalAction::Death, 1, f32::MAX, 100)),
            Some(u16::MAX)
        );
    }

    #[test]
    fn table_shares_one_budget_per_logical_action() {
        let table = ActionDurationTable::from_clips(&[meta(LogicalAction::Attack1, 8, 160.0, 100)]);
        for doing in [
            NpcDoing::Attack,
            NpcDoing::Cast,
            NpcDoing::SpecialSkill,
            NpcDoing::RunAttack,
            NpcDoing::RunAttackMagic,
        ] {
            assert_eq!(table.frames_for(doing), Some(24), "{doing:?}");
        }
        assert_eq!(table.frames_for(NpcDoing::Hurt), None);
        assert_eq!(table.frames_for(NpcDoing::Hurt2), None);
        // `Attack1` is shared by Attack/Cast/SpecialSkill/RunAttack/RunAttackMagic.
        assert_eq!(table.prepared_states(), 5);
        assert_eq!(table.frames_for(NpcDoing::Death), None);
        assert_eq!(table.frames_for(NpcDoing::Corpse), None);
    }

    #[test]
    fn precedence_prefers_explicit_then_metadata_then_tracked_fallback() {
        let table = ActionDurationTable::from_clips(&[meta(LogicalAction::Hurt, 2, 160.0, 100)]);
        assert_eq!(
            resolve_action_duration(&table, NpcDoing::Hurt, Some(0x36)),
            ResolvedActionDuration {
                frames: 0x36,
                source: ActionDurationSource::Explicit
            }
        );
        assert_eq!(
            resolve_action_duration(&table, NpcDoing::Hurt, None),
            ResolvedActionDuration {
                frames: 6,
                source: ActionDurationSource::ClipMetadata
            }
        );
        let fallback = resolve_action_duration(&table, NpcDoing::Death, None);
        assert_eq!(fallback.frames, u32::from(DEFAULT_UNLINKED_ACTION_FRAMES));
        assert!(fallback.is_fallback());
    }
}

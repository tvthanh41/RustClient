//! Composition root connecting [`GameLoop`] to [`WorldSimulation`].
//!
//! Public API for `FEAT-12`/`FEAT-13` and the future `jx2-app` `main` loop
//! (`docs/ENGINEERING_QUALITY_GATE.md` §6): owns the sole timing accumulator (`GameLoop`),
//! executes fixed 18 TPS simulation steps, and produces one CPU [`RenderFrame`] per frame.
//! GPU upload and sub-tick interpolation remain outside `FEAT-11`.

use std::time::{Duration, Instant};

use jx2_render::coords::IsometricCamera;
use jx2_world::{RenderFrame, WorldSimulation};

use crate::game_loop::{GameLoop, StepInfo};

/// Upper bound on visual frame delta passed to `WorldSimulation::render_snapshot` (ms).
///
/// Leaves normal frame deltas (`<= 250 ms`) untouched while preventing multi-second stalls
/// from advancing visual playback across seconds in a single frame.
pub const MAX_VISUAL_FRAME_DELTA_MS: f32 = 250.0;

/// Public client composition root pairing [`GameLoop`] with [`WorldSimulation`].
pub struct GameSession {
    pub game_loop: GameLoop,
    pub sim: WorldSimulation,
}

impl GameSession {
    /// Creates a session using the default 60 FPS / 18 TPS [`GameLoop`].
    pub fn new(sim: WorldSimulation) -> Self {
        Self::with_game_loop(GameLoop::default(), sim)
    }

    /// Creates a session with an explicitly configured [`GameLoop`].
    pub fn with_game_loop(game_loop: GameLoop, sim: WorldSimulation) -> Self {
        Self { game_loop, sim }
    }

    /// Advances the wall-clock [`GameLoop`], runs pending 18 TPS simulation ticks, and returns
    /// one single-advance [`RenderFrame`].
    pub fn update(&mut self, camera: &IsometricCamera) -> RenderFrame {
        let step = self.game_loop.update();
        self.step_and_render(step, camera)
    }

    /// Deterministic headless/test variant using [`GameLoop::update_simulated`].
    pub fn update_simulated(
        &mut self,
        delta: Duration,
        now: Instant,
        camera: &IsometricCamera,
    ) -> RenderFrame {
        let step = self.game_loop.update_simulated(delta, now);
        self.step_and_render(step, camera)
    }

    fn step_and_render(&mut self, step: StepInfo, camera: &IsometricCamera) -> RenderFrame {
        self.sim.step_ticks(step.ticks);
        let frame_dt_ms = (step.frame_delta.as_secs_f32() * 1000.0).min(MAX_VISUAL_FRAME_DELTA_MS);
        self.sim.render_snapshot(camera, frame_dt_ms)
    }
}

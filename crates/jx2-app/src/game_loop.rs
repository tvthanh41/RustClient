//! Dual-Rate Game Loop Engine for JX2 Client.
//!
//! Separates fixed-frequency logic simulation (18 TPS standard from Kingsoft Dawn Engine)
//! from variable-frequency graphics rendering (60 - 240+ FPS) using a sub-tick accumulator
//! and time interpolation alpha.

use std::time::{Duration, Instant};

use crate::timer::{FramePacer, RollingCounter};

/// Standard logic simulation frequency for JX2 (18 ticks per second).
pub const LOGIC_TPS: u32 = 18;

/// Nanosecond duration of a single logic tick: 1,000,000,000 / 18 ≈ 55,555,556 ns (55.555556 ms).
pub const TICK_DURATION: Duration = Duration::from_nanos(1_000_000_000 / LOGIC_TPS as u64);

/// Maximum logic ticks allowed in a single frame to prevent the "Spiral of Death"
/// when an unexpected lag spike or window drag occurs.
pub const DEFAULT_MAX_TICKS_PER_FRAME: u32 = 5;

/// Output of a single game loop update, indicating how many logic ticks to simulate
/// and the sub-tick interpolation alpha for rendering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepInfo {
    /// Number of fixed logic ticks (0 or more, capped at `max_ticks_per_frame`) to execute.
    pub ticks: u32,
    /// Sub-tick interpolation factor in `[0.0, 1.0)` for rendering between previous and current states.
    pub alpha: f32,
    /// Exact elapsed duration measured by `update` or passed to `update_simulated`.
    pub frame_delta: Duration,
}

/// Dual-rate game loop controller.
#[derive(Debug)]
pub struct GameLoop {
    tick_duration: Duration,
    max_ticks_per_frame: u32,
    accumulator: Duration,
    last_frame_instant: Instant,
    total_ticks: u64,
    total_frames: u64,
    pacer: FramePacer,
    fps_counter: RollingCounter,
    tps_counter: RollingCounter,
    last_alpha: f32,
}

impl Default for GameLoop {
    fn default() -> Self {
        Self::new(60)
    }
}

impl GameLoop {
    /// Creates a new game loop with a target rendering FPS.
    pub fn new(target_fps: u32) -> Self {
        Self::with_options(TICK_DURATION, DEFAULT_MAX_TICKS_PER_FRAME, target_fps)
    }

    /// Creates a game loop with custom tick duration and max ticks per frame.
    pub fn with_options(
        tick_duration: Duration,
        max_ticks_per_frame: u32,
        target_fps: u32,
    ) -> Self {
        Self {
            tick_duration,
            max_ticks_per_frame,
            accumulator: Duration::ZERO,
            last_frame_instant: Instant::now(),
            total_ticks: 0,
            total_frames: 0,
            pacer: FramePacer::new(target_fps),
            fps_counter: RollingCounter::default(),
            tps_counter: RollingCounter::default(),
            last_alpha: 0.0,
        }
    }

    /// Advances the game loop clock and returns a `StepInfo` describing how many logic ticks
    /// must be run and what alpha factor to render with.
    ///
    /// This is the idiomatic, borrow-checker friendly API that avoids closure conflicts.
    pub fn update(&mut self) -> StepInfo {
        self.pacer.begin_frame();
        let now = Instant::now();
        let delta = now.duration_since(self.last_frame_instant);
        self.last_frame_instant = now;
        self.update_simulated(delta, now)
    }

    /// Advances the loop with a simulated delta time and timestamp.
    ///
    /// Essential for deterministic unit testing and headless validation without waiting on wall clocks.
    pub fn update_simulated(&mut self, delta: Duration, now: Instant) -> StepInfo {
        self.accumulator += delta;

        let mut ticks = 0;
        while self.accumulator >= self.tick_duration && ticks < self.max_ticks_per_frame {
            self.accumulator -= self.tick_duration;
            ticks += 1;
            self.total_ticks += 1;
            self.tps_counter.record(now);
        }

        // Spiral of Death protection: if accumulator still exceeds tick_duration after hitting
        // the max_ticks limit, drop the accumulated time debt so the game doesn't crawl permanently.
        if self.accumulator >= self.tick_duration {
            self.accumulator = Duration::ZERO;
        }

        // Calculate interpolation alpha in [0.0, 1.0)
        let alpha = (self.accumulator.as_secs_f64() / self.tick_duration.as_secs_f64()) as f32;
        let alpha = alpha.clamp(0.0, 0.999999);
        self.last_alpha = alpha;

        self.total_frames += 1;
        self.fps_counter.record(now);

        StepInfo {
            ticks,
            alpha,
            frame_delta: delta,
        }
    }

    /// Marks the end of a render frame, applying frame pacing and sleeping/yielding if ahead of target FPS.
    pub fn end_frame(&mut self) {
        self.pacer.end_frame();
    }

    /// Convenience method for running step with closures.
    pub fn step<F, R>(&mut self, mut on_tick: F, mut on_render: R)
    where
        F: FnMut(),
        R: FnMut(f32),
    {
        let info = self.update();
        for _ in 0..info.ticks {
            on_tick();
        }
        on_render(info.alpha);
        self.end_frame();
    }

    /// Convenience method for running step with simulated delta and closures.
    pub fn step_simulated<F, R>(
        &mut self,
        delta: Duration,
        simulated_now: Instant,
        mut on_tick: F,
        mut on_render: R,
    ) where
        F: FnMut(),
        R: FnMut(f32),
    {
        let info = self.update_simulated(delta, simulated_now);
        for _ in 0..info.ticks {
            on_tick();
        }
        on_render(info.alpha);
    }

    /// Returns the most recently calculated sub-tick interpolation alpha in `[0.0, 1.0)`.
    pub fn alpha(&self) -> f32 {
        self.last_alpha
    }

    /// Returns the total number of fixed logic ticks executed so far.
    pub fn total_ticks(&self) -> u64 {
        self.total_ticks
    }

    /// Returns the total number of rendered frames executed so far.
    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    /// Returns the current rolling frames per second (FPS).
    pub fn current_fps(&mut self) -> f64 {
        self.fps_counter.rate(Instant::now())
    }

    /// Returns the current rolling ticks per second (TPS).
    pub fn current_tps(&mut self) -> f64 {
        self.tps_counter.rate(Instant::now())
    }

    /// Returns the remaining accumulator duration for the current frame.
    pub fn accumulator(&self) -> Duration {
        self.accumulator
    }

    /// Resets the game loop state.
    pub fn reset(&mut self) {
        self.accumulator = Duration::ZERO;
        self.last_frame_instant = Instant::now();
        self.total_ticks = 0;
        self.total_frames = 0;
        self.last_alpha = 0.0;
        self.fps_counter.reset();
        self.tps_counter.reset();
    }
}

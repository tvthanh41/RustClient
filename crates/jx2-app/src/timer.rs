//! High-precision timing utilities, frame pacing, and rolling average rate counters.

use std::collections::VecDeque;
use std::thread;
use std::time::{Duration, Instant};

/// A rolling window event counter to measure real-time rates (such as FPS and TPS).
#[derive(Debug, Clone)]
pub struct RollingCounter {
    window_duration: Duration,
    timestamps: VecDeque<Instant>,
}

impl Default for RollingCounter {
    fn default() -> Self {
        Self::new(Duration::from_secs(1))
    }
}

impl RollingCounter {
    /// Creates a rolling counter with a specified duration window (usually 1 second).
    pub fn new(window_duration: Duration) -> Self {
        Self {
            window_duration,
            timestamps: VecDeque::with_capacity(256),
        }
    }

    /// Records an occurrence of an event at a given timestamp.
    pub fn record(&mut self, now: Instant) {
        self.timestamps.push_back(now);
        self.cleanup(now);
    }

    /// Cleans up timestamps older than the rolling window duration.
    fn cleanup(&mut self, now: Instant) {
        let threshold = now.checked_sub(self.window_duration).unwrap_or(now);
        while let Some(&front) = self.timestamps.front() {
            if front < threshold {
                self.timestamps.pop_front();
            } else {
                break;
            }
        }
    }

    /// Returns the number of recorded events in the rolling window.
    pub fn count(&mut self, now: Instant) -> usize {
        self.cleanup(now);
        self.timestamps.len()
    }

    /// Returns the rate of events per second in the rolling window.
    pub fn rate(&mut self, now: Instant) -> f64 {
        let count = self.count(now);
        if count == 0 {
            return 0.0;
        }

        if let (Some(&first), Some(&last)) = (self.timestamps.front(), self.timestamps.back()) {
            let duration = last.duration_since(first).as_secs_f64();
            if duration > 0.0 {
                (count as f64 - 1.0) / duration
            } else {
                count as f64
            }
        } else {
            0.0
        }
    }

    /// Clears all recorded timestamps.
    pub fn reset(&mut self) {
        self.timestamps.clear();
    }
}

/// A precision frame pacer that limits rendering framerate and yields CPU when running above target FPS.
#[derive(Debug, Clone)]
pub struct FramePacer {
    target_fps: u32,
    target_frame_duration: Option<Duration>,
    last_frame_start: Option<Instant>,
}

impl FramePacer {
    /// Creates a new frame pacer for a target FPS (0 for uncapped).
    pub fn new(target_fps: u32) -> Self {
        let target_frame_duration = if target_fps > 0 {
            Some(Duration::from_nanos(1_000_000_000 / target_fps as u64))
        } else {
            None
        };

        Self {
            target_fps,
            target_frame_duration,
            last_frame_start: None,
        }
    }

    /// Marks the start of a new frame.
    pub fn begin_frame(&mut self) {
        self.last_frame_start = Some(Instant::now());
    }

    /// Called at the end of a frame to sleep or yield if we are running ahead of the target frame rate.
    pub fn end_frame(&mut self) {
        if let (Some(target), Some(start)) = (self.target_frame_duration, self.last_frame_start) {
            let elapsed = start.elapsed();
            if elapsed < target {
                let remaining = target - elapsed;
                // If remaining time is longer than 2ms, do coarse sleep first, then spin-yield for microsecond accuracy
                if remaining > Duration::from_millis(2) {
                    thread::sleep(remaining - Duration::from_millis(1));
                }
                while start.elapsed() < target {
                    thread::yield_now();
                }
            }
        }
        self.last_frame_start = Some(Instant::now());
    }

    /// Updates the target FPS at runtime.
    pub fn set_target_fps(&mut self, target_fps: u32) {
        self.target_fps = target_fps;
        self.target_frame_duration = if target_fps > 0 {
            Some(Duration::from_nanos(1_000_000_000 / target_fps as u64))
        } else {
            None
        };
    }

    /// Returns the current target FPS.
    pub fn target_fps(&self) -> u32 {
        self.target_fps
    }
}


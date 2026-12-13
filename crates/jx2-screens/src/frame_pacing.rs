use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct FramePacer {
    paint_fps: u32,
    next_redraw_at: Instant,
    pending_discrete_input: bool,
}

#[must_use]
pub fn frame_interval_for_paint_fps(paint_fps: u32) -> Option<Duration> {
    if paint_fps == 0 {
        None // Matches AppConfig (`0 = Uncapped`, non-zero clamped `[15, 360]`).
    } else {
        Some(Duration::from_secs_f64(
            1.0 / f64::from(paint_fps.clamp(15, 360)),
        ))
    }
}

impl FramePacer {
    #[must_use]
    pub fn new(paint_fps: u32, now: Instant) -> Self {
        Self {
            paint_fps,
            next_redraw_at: now,
            pending_discrete_input: false,
        }
    }

    /// Marks discrete UI input for an immediate redraw while coalescing `CursorMoved`.
    pub fn note_input_event(&mut self, is_cursor_moved: bool, redraw_or_consumed: bool) {
        if !is_cursor_moved && redraw_or_consumed {
            self.pending_discrete_input = true;
        }
    }

    pub fn poll_redraw(&mut self, now: Instant) -> (bool, Instant) {
        let Some(interval) = frame_interval_for_paint_fps(self.paint_fps) else {
            self.pending_discrete_input = false;
            self.next_redraw_at = now;
            return (true, now);
        };
        if now >= self.next_redraw_at {
            // Advance by one interval to hold cadence phase; rebase only after a full-interval stall.
            let candidate = self.next_redraw_at + interval;
            let next = if candidate <= now {
                now + interval
            } else {
                candidate
            };
            self.next_redraw_at = next;
            self.pending_discrete_input = false;
            (true, next)
        } else if self.pending_discrete_input {
            let next = now + interval;
            self.next_redraw_at = next;
            self.pending_discrete_input = false;
            (true, next)
        } else {
            (false, self.next_redraw_at)
        }
    }
}

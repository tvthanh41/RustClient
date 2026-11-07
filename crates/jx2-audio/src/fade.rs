//! Fade & crossfade — **cải tiến chủ động**: bản gốc `sound.dll` không có fade
//! (`KMusic::SetVolume` đặt giá trị tuyệt đối, `StopMusic` dừng ngay).
//!
//! Xem `docs/tasks/FEAT-09/RE-FINDINGS.md` §10 (bảng đính chính so với tài liệu cũ).
//!
//! Toán ở đây là **hàm thuần**, không phụ thuộc backend ⇒ test được 100% offline.
//! Bộ đếm thời gian dùng `Duration` (không dùng `f32`) để `is_done()` chính xác tuyệt đối,
//! tránh lỗi cộng dồn dấu phẩy động khi test với `100 × 1 ms`.

use std::time::Duration;

/// Thời gian crossfade mặc định khi chuyển bản đồ/nhạc.
pub const DEFAULT_CROSSFADE: Duration = Duration::from_millis(1_500);

/// Một lần chuyển tuyến tính từ `from` tới `to`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fade {
    from: f32,
    to: f32,
    duration: Duration,
    elapsed: Duration,
}

impl Fade {
    /// Tạo fade `from → to` trong `duration`.
    #[must_use]
    pub fn new(from: f32, to: f32, duration: Duration) -> Self {
        Self {
            from,
            to,
            duration,
            elapsed: Duration::ZERO,
        }
    }

    /// Giá trị hiện tại.
    #[must_use]
    pub fn value(&self) -> f32 {
        self.from + (self.to - self.from) * self.fraction()
    }

    /// Tiến thời gian và trả giá trị mới.
    pub fn progress(&mut self, dt: Duration) -> f32 {
        self.elapsed = (self.elapsed + dt).min(self.duration);
        self.value()
    }

    /// Đã xong chưa (chính xác theo `Duration`).
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.elapsed >= self.duration
    }

    /// Phần trăm hoàn thành `0..=1`.
    #[must_use]
    pub fn fraction(&self) -> f32 {
        if self.duration.is_zero() {
            1.0
        } else {
            (self.elapsed.as_secs_f64() / self.duration.as_secs_f64()).clamp(0.0, 1.0) as f32
        }
    }
}

/// Crossfade tuyến tính giữa **hai** track.
///
/// Bất biến quan trọng: `gain_old + gain_new == 1.0` tại mọi thời điểm (AC-4) — tuyến tính
/// giữ tổng gain không đổi nên không bị "lõm" âm lượng khi chuyển bài.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossfade {
    duration: Duration,
    elapsed: Duration,
}

impl Crossfade {
    /// Tạo crossfade trong `duration` (0 ⇒ chuyển ngay).
    #[must_use]
    pub fn new(duration: Duration) -> Self {
        Self {
            duration,
            elapsed: Duration::ZERO,
        }
    }

    /// Tiến thời gian, trả `(gain_bài_cũ, gain_bài_mới)`.
    pub fn progress(&mut self, dt: Duration) -> (f32, f32) {
        self.elapsed = (self.elapsed + dt).min(self.duration);
        let t = self.fraction();
        (1.0 - t, t)
    }

    /// Đã xong chưa.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.elapsed >= self.duration
    }

    /// Phần trăm hoàn thành `0..=1`.
    #[must_use]
    pub fn fraction(&self) -> f32 {
        if self.duration.is_zero() {
            1.0
        } else {
            (self.elapsed.as_secs_f64() / self.duration.as_secs_f64()).clamp(0.0, 1.0) as f32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_is_linear_and_monotonic() {
        let mut fade = Fade::new(1.0, 0.0, Duration::from_millis(100));
        let mut previous = fade.value();
        assert!((previous - 1.0).abs() < 1e-6);
        for _ in 0..10 {
            let value = fade.progress(Duration::from_millis(10));
            assert!(value <= previous + 1e-6, "phải đơn điệu");
            previous = value;
        }
        assert!(fade.is_done(), "10 × 10 ms phải kết thúc đúng hạn");
        assert!((fade.value() - 0.0).abs() < 1e-6);
    }

    #[test]
    fn zero_duration_finishes_immediately() {
        let fade = Fade::new(0.0, 1.0, Duration::ZERO);
        assert!(fade.is_done());
        assert!((fade.value() - 1.0).abs() < 1e-6);

        let mut cross = Crossfade::new(Duration::ZERO);
        let (old, new) = cross.progress(Duration::from_millis(16));
        assert!((old - 0.0).abs() < 1e-6);
        assert!((new - 1.0).abs() < 1e-6);
        assert!(cross.is_done());
    }

    #[test]
    fn crossfade_keeps_total_gain_constant() {
        let mut cross = Crossfade::new(DEFAULT_CROSSFADE);
        let step = Duration::from_millis(15);
        for i in 0..=100 {
            let (old, new) = cross.progress(step);
            let total = old + new;
            assert!(
                (total - 1.0).abs() < 0.02,
                "tổng gain lệch ở bước {i}: {total}"
            );
            assert!((0.0..=1.0).contains(&old) && (0.0..=1.0).contains(&new));
        }
        assert!(cross.is_done());
    }

    #[test]
    fn crossfade_starts_with_old_track_full() {
        let mut cross = Crossfade::new(Duration::from_millis(1_000));
        let (old, new) = cross.progress(Duration::ZERO);
        assert!((old - 1.0).abs() < 1e-6);
        assert!((new - 0.0).abs() < 1e-6);
    }

    #[test]
    fn overshoot_is_clamped() {
        let mut fade = Fade::new(0.0, 1.0, Duration::from_millis(50));
        let value = fade.progress(Duration::from_secs(10));
        assert!((value - 1.0).abs() < 1e-6);
        assert!(fade.is_done());
    }
}

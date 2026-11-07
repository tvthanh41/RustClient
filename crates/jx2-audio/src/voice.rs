//! Giới hạn số voice đồng thời — tái tạo chính sách của `sound.dll`.
//!
//! **Bằng chứng gốc** (`docs/tasks/FEAT-09/RE-FINDINGS.md` §4.1–§4.2):
//! - Mỗi tên âm thanh có đúng **3 `IDirectSoundBuffer`** (`DuplicateSoundBuffer` × 2); hết buffer
//!   thì engine log `"SoundShell\tCan't get free buffer!"` và **không phát**.
//! - Không có giới hạn tổng trong DLL ⇒ bản Rust thêm **trần toàn cục 32 voice** (hiện đại hoá:
//!   tránh méo tiếng khi hàng chục quái cùng đánh một lúc) và dùng **voice stealing** thay vì
//!   bỏ im lặng.
//!
//! Module này **không phụ thuộc backend**: chỉ đếm và quyết định, nên test được offline 100%.

use std::collections::HashMap;

/// Kết quả xin một voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcquireOutcome {
    /// Được cấp voice mới.
    Acquired,
    /// Đã đạt giới hạn theo **tên** (mặc định 3 — đúng bản gốc).
    NameLimitReached,
    /// Đã đạt giới hạn **toàn cục** (mặc định 32).
    GlobalLimitReached,
}

/// Bộ đếm voice theo tên (khoá là hash đường dẫn ảo) và toàn cục.
#[derive(Debug, Clone)]
pub struct VoiceLimiter {
    per_name: HashMap<u32, u8>,
    per_name_limit: u8,
    total: u16,
    global_limit: u16,
}

impl VoiceLimiter {
    /// Tạo bộ đếm. `per_name_limit = 3` và `global_limit = 32` là giá trị mặc định của FEAT-09.
    #[must_use]
    pub fn new(per_name_limit: u8, global_limit: u16) -> Self {
        Self {
            per_name: HashMap::new(),
            per_name_limit: per_name_limit.max(1),
            total: 0,
            global_limit: global_limit.max(1),
        }
    }

    /// Giới hạn voice cho mỗi tên.
    #[must_use]
    pub fn per_name_limit(&self) -> u8 {
        self.per_name_limit
    }

    /// Giới hạn voice toàn cục.
    #[must_use]
    pub fn global_limit(&self) -> u16 {
        self.global_limit
    }

    /// Số voice đang phát của một tên.
    #[must_use]
    pub fn count_for(&self, key: u32) -> u8 {
        self.per_name.get(&key).copied().unwrap_or(0)
    }

    /// Tổng số voice đang phát.
    #[must_use]
    pub fn total(&self) -> u16 {
        self.total
    }

    /// Tổng số voice ghi nhận được (dùng cho assert bất biến trong test).
    #[must_use]
    pub fn summed(&self) -> u32 {
        self.per_name.values().map(|&c| u32::from(c)).sum()
    }

    /// Xin một voice cho `key`.
    pub fn try_acquire(&mut self, key: u32) -> AcquireOutcome {
        let current = self.count_for(key);
        if current >= self.per_name_limit {
            return AcquireOutcome::NameLimitReached;
        }
        if self.total >= self.global_limit {
            return AcquireOutcome::GlobalLimitReached;
        }
        self.per_name.insert(key, current + 1);
        self.total += 1;
        debug_assert_eq!(
            u32::from(self.total),
            self.summed(),
            "bất biến: tổng phải bằng tổng theo tên"
        );
        AcquireOutcome::Acquired
    }

    /// Ghi nhận một voice đã kết thúc.
    pub fn release(&mut self, key: u32) {
        if let Some(count) = self.per_name.get_mut(&key) {
            if *count <= 1 {
                self.per_name.remove(&key);
            } else {
                *count -= 1;
            }
            self.total = self.total.saturating_sub(1);
        }
    }

    /// Xoá toàn bộ (dùng cho `stop_all`).
    pub fn clear(&mut self) {
        self.per_name.clear();
        self.total = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn per_name_limit_is_three_like_original() {
        let mut limiter = VoiceLimiter::new(3, 32);
        assert_eq!(limiter.try_acquire(7), AcquireOutcome::Acquired);
        assert_eq!(limiter.try_acquire(7), AcquireOutcome::Acquired);
        assert_eq!(limiter.try_acquire(7), AcquireOutcome::Acquired);
        assert_eq!(limiter.try_acquire(7), AcquireOutcome::NameLimitReached);
        assert_eq!(limiter.count_for(7), 3);
        assert_eq!(limiter.total(), 3);
    }

    #[test]
    fn global_limit_is_enforced() {
        let mut limiter = VoiceLimiter::new(3, 4);
        for key in 0..4u32 {
            assert_eq!(limiter.try_acquire(key), AcquireOutcome::Acquired);
        }
        assert_eq!(limiter.try_acquire(99), AcquireOutcome::GlobalLimitReached);
        assert_eq!(limiter.total(), 4);
    }

    #[test]
    fn release_frees_capacity_and_keeps_invariants() {
        let mut limiter = VoiceLimiter::new(3, 4);
        assert_eq!(limiter.try_acquire(1), AcquireOutcome::Acquired);
        assert_eq!(limiter.try_acquire(1), AcquireOutcome::Acquired);
        limiter.release(1);
        assert_eq!(limiter.count_for(1), 1);
        assert_eq!(limiter.total(), 1);
        // Giải phóng thừa không được làm âm bộ đếm.
        limiter.release(1);
        limiter.release(1);
        assert_eq!(limiter.count_for(1), 0);
        assert_eq!(limiter.total(), 0);
    }

    #[test]
    fn stress_ten_thousand_cycles_keeps_invariants() {
        let mut limiter = VoiceLimiter::new(3, 32);
        let mut acquired = 0u64;
        let mut released = 0u64;
        for i in 0..10_000u32 {
            let key = i % 50;
            if limiter.try_acquire(key) == AcquireOutcome::Acquired {
                acquired += 1;
                if i % 3 == 0 {
                    limiter.release(key);
                    released += 1;
                }
            }
            assert_eq!(
                u32::from(limiter.total()),
                limiter.summed(),
                "tổng phải bằng tổng theo tên"
            );
            assert!(limiter.total() <= 32);
        }
        limiter.clear();
        assert_eq!(limiter.total(), 0);
        assert_eq!(limiter.summed(), 0);
        assert!(acquired >= released);
    }

    #[test]
    fn zero_limits_are_clamped_to_one() {
        let limiter = VoiceLimiter::new(0, 0);
        assert_eq!(limiter.per_name_limit(), 1);
        assert_eq!(limiter.global_limit(), 1);
    }
}

//! Không gian hoá âm thanh 2D — **thiết kế riêng của bản Rust** (`inferred`).
//!
//! Kết quả RE (`docs/tasks/FEAT-09/RE-FINDINGS.md` §7): `sound.dll` **không** có toạ độ, không
//! `DSBCAPS_CTRL3D`; nó chỉ nhận **`pan` (`-10000..10000`)** và **`volume` (`-10000..0`)**.
//! Công thức khoảng cách nằm trong `z.exe` (bị Enigma) nên **chưa xác định**.
//!
//! Vì vậy module này tự định nghĩa mô hình 2.5D:
//! - **Pan** theo trục ngang màn hình (`dx`), không dùng `dy` (game isometric nhìn xuống).
//! - **Suy giảm** theo khoảng cách Euclid, tuyến tính tới `max_distance` rồi **cull**.
//! - **Constant-power panning** (`cos/sin`) để không bị "lõm" âm lượng khi nguồn đi qua giữa.
//!
//! Toàn bộ là **hàm thuần** ⇒ test được 100% offline, không cần thiết bị âm thanh.

use std::f32::consts::FRAC_PI_4;

/// Maximum audible distance in MPS (legacy `0x1388` = `5000.0`; see docs/evidence/audio-director-bus-and-positional-sfx.md).
pub const DEFAULT_MAX_DISTANCE: f32 = 5000.0;

/// Hard-left/right pan radius in MPS (`pan = clamp(dx * 5, -10000, 10000)`; see docs/evidence/audio-director-bus-and-positional-sfx.md).
pub const DEFAULT_PAN_RADIUS: f32 = 2000.0;

/// Kiểu suy giảm theo khoảng cách.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rolloff {
    /// Tuyến tính: `1 - d/max` (mặc định, dễ đoán và dễ test).
    #[default]
    Linear,
    /// Nghịch đảo: `1 / (1 + d/max)` — xa vẫn còn nghe rõ hơn.
    Inverse,
}

/// Tham số không gian hoá.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialConfig {
    /// Khoảng cách tối đa (đơn vị bản đồ). `<= 0` ⇒ mọi nguồn đều bị cull.
    pub max_distance: f32,
    /// Bán kính pan (đơn vị bản đồ). `<= 0` ⇒ không pan (luôn giữa).
    pub pan_radius: f32,
    /// Kiểu suy giảm.
    pub rolloff: Rolloff,
}

impl Default for SpatialConfig {
    fn default() -> Self {
        Self {
            max_distance: DEFAULT_MAX_DISTANCE,
            pan_radius: DEFAULT_PAN_RADIUS,
            rolloff: Rolloff::Linear,
        }
    }
}

impl SpatialConfig {
    /// Cấu hình cho tiếng môi trường: không cull (nghe trong cả vùng).
    #[must_use]
    pub fn ambient() -> Self {
        Self {
            max_distance: f32::INFINITY,
            ..Self::default()
        }
    }
}

/// Người nghe (thường là nhân vật chính / tâm camera).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Listener {
    /// Toạ độ X thế giới.
    pub x: f32,
    /// Toạ độ Y thế giới.
    pub y: f32,
}

impl Listener {
    /// Tạo người nghe tại `(x, y)`.
    #[must_use]
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Kết quả tính toán không gian cho một nguồn âm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialGain {
    /// Gain tai trái (`0..=1`).
    pub left: f32,
    /// Gain tai phải (`0..=1`).
    pub right: f32,
    /// Gain tổng (constant-power: `sqrt(left² + right²)`).
    pub gain: f32,
    /// Pan `-1..=1` (âm = trái) — dùng cho `kira` `.panning()`.
    pub pan: f32,
    /// `true` nếu ngoài tầm nghe ⇒ **không phát**.
    pub culled: bool,
}

impl SpatialGain {
    /// Không phát gì.
    pub const SILENT: Self = Self {
        left: 0.0,
        right: 0.0,
        gain: 0.0,
        pan: 0.0,
        culled: true,
    };
}

/// Tính gain trái/phải cho một nguồn âm tại `(x, y)` so với `listener`.
///
/// # Bất biến
/// - `left² + right² ≈ gain²` (constant-power) khi không bị cull.
/// - Nguồn trùng người nghe ⇒ `pan = 0`, `left = right = gain/√2`.
/// - `d >= max_distance` ⇒ `culled = true`, mọi gain = 0.
/// - Toạ độ không hữu hạn (NaN/Inf) ⇒ cull (không để NaN lan vào mixer).
#[must_use]
pub fn compute(listener: Listener, x: f32, y: f32, config: &SpatialConfig) -> SpatialGain {
    let dx = x - listener.x;
    let dy = y - listener.y;

    // Chặn toạ độ/tham số không hữu hạn (`max_distance = +∞` vẫn hợp lệ cho ambient).
    if !dx.is_finite()
        || !dy.is_finite()
        || config.max_distance.is_nan()
        || config.pan_radius.is_nan()
    {
        return SpatialGain::SILENT;
    }

    let distance = (dx * dx + dy * dy).sqrt();
    if !distance.is_finite() {
        return SpatialGain::SILENT;
    }

    // Suy giảm theo khoảng cách.
    let gain = if config.max_distance <= 0.0 || distance >= config.max_distance {
        return SpatialGain::SILENT;
    } else {
        match config.rolloff {
            Rolloff::Linear => 1.0 - distance / config.max_distance,
            Rolloff::Inverse => 1.0 / (1.0 + distance / config.max_distance),
        }
    };
    let gain = gain.clamp(0.0, 1.0);

    // Pan theo trục ngang.
    let pan = if config.pan_radius <= 0.0 {
        0.0
    } else {
        (dx / config.pan_radius).clamp(-1.0, 1.0)
    };

    // Constant-power panning: pan=-1 → trái, 0 → giữa, +1 → phải.
    let angle = (pan + 1.0) * FRAC_PI_4;
    let left = angle.cos() * gain;
    let right = angle.sin() * gain;

    SpatialGain {
        left,
        right,
        gain,
        pan,
        culled: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> SpatialConfig {
        SpatialConfig::default()
    }

    #[test]
    fn source_on_left_is_louder_on_left() {
        let g = compute(Listener::new(0.0, 0.0), -DEFAULT_PAN_RADIUS, 0.0, &cfg());
        // At pan radius, distance = 2000 => gain = 1 - 2000/5000 = 0.6.
        let expected = 1.0 - DEFAULT_PAN_RADIUS / DEFAULT_MAX_DISTANCE;
        assert!((g.pan + 1.0).abs() < 1e-6, "pan phải là -1");
        assert!(
            (g.left - expected).abs() < 1e-5,
            "tai trái = {expected}, thực tế {}",
            g.left
        );
        assert!(g.right.abs() < 1e-6, "tai phải = 0, thực tế {}", g.right);
        assert!(!g.culled);
    }

    #[test]
    fn source_on_right_is_louder_on_right() {
        let g = compute(Listener::new(0.0, 0.0), DEFAULT_PAN_RADIUS, 0.0, &cfg());
        let expected = 1.0 - DEFAULT_PAN_RADIUS / DEFAULT_MAX_DISTANCE;
        assert!((g.pan - 1.0).abs() < 1e-6);
        assert!((g.right - expected).abs() < 1e-5);
        assert!(g.left.abs() < 1e-6);
    }

    #[test]
    fn source_at_listener_is_centered() {
        let g = compute(Listener::new(10.0, 20.0), 10.0, 20.0, &cfg());
        assert!((g.pan).abs() < 1e-6);
        assert!((g.gain - 1.0).abs() < 1e-6);
        assert!((g.left - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4);
        assert!((g.right - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4);
    }

    #[test]
    fn constant_power_invariant_holds() {
        let config = cfg();
        for i in 0..100 {
            let angle = i as f32 * 0.37;
            let distance = (i as f32) * 7.9;
            let x = distance * angle.cos();
            let y = distance * angle.sin();
            let g = compute(Listener::new(0.0, 0.0), x, y, &config);
            if g.culled {
                continue;
            }
            let energy = g.left * g.left + g.right * g.right;
            assert!(
                (energy - g.gain * g.gain).abs() < 1e-4,
                "bước {i}: left²+right² = {energy}, gain² = {}",
                g.gain * g.gain
            );
        }
    }

    #[test]
    fn distance_falloff_is_linear_and_reaches_zero() {
        let config = cfg();
        let half = DEFAULT_MAX_DISTANCE / 2.0;
        let g = compute(Listener::new(0.0, 0.0), half, 0.0, &config);
        assert!((g.gain - 0.5).abs() < 1e-6, "giữa tầm phải còn 0.5");

        let g = compute(Listener::new(0.0, 0.0), DEFAULT_MAX_DISTANCE, 0.0, &config);
        assert!(g.culled);
        assert_eq!(g.gain, 0.0);

        let g = compute(Listener::new(0.0, 0.0), 10_000.0, 0.0, &config);
        assert!(g.culled);
    }

    #[test]
    fn inverse_rolloff_is_monotonic() {
        let config = SpatialConfig {
            rolloff: Rolloff::Inverse,
            ..SpatialConfig::default()
        };
        let mut previous = f32::MAX;
        for i in 0..20 {
            let g = compute(Listener::new(0.0, 0.0), i as f32 * 10.0, 0.0, &config);
            assert!(g.gain <= previous + 1e-6, "phải giảm dần");
            previous = g.gain;
        }
    }

    #[test]
    fn invalid_coordinates_are_culled() {
        let config = cfg();
        assert!(compute(Listener::new(0.0, 0.0), f32::NAN, 0.0, &config).culled);
        assert!(compute(Listener::new(0.0, 0.0), 0.0, f32::INFINITY, &config).culled);
        assert!(compute(Listener::new(f32::NAN, 0.0), 0.0, 0.0, &config).culled);
    }

    #[test]
    fn zero_pan_radius_disables_panning() {
        let config = SpatialConfig {
            pan_radius: 0.0,
            ..SpatialConfig::default()
        };
        let g = compute(Listener::new(0.0, 0.0), 400.0, 0.0, &config);
        assert!(g.pan.abs() < 1e-6, "pan_radius = 0 ⇒ không pan");
        assert!((g.left - g.right).abs() < 1e-6);
    }

    #[test]
    fn ambient_config_never_culls() {
        let config = SpatialConfig::ambient();
        let g = compute(Listener::new(0.0, 0.0), 100_000.0, 0.0, &config);
        assert!(!g.culled, "môi trường không bị cull");
        assert!(g.gain > 0.0);
    }
}

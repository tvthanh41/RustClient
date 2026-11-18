//! Bộ trộn âm lượng 4 bus — phần **sound.dll không có** (client gốc tự nhân gain).
//!
//! Cơ sở từ dữ liệu gốc (`docs/tasks/FEAT-09/RE-FINDINGS.md` §8.5):
//! UI tuỳ chọn (`ui.pak` hash `a6e77a63`) có **hai slider độc lập** `ScrollMusic`/`ScrollSound`
//! với `Min=0`, `Max=100` ⇒ thang âm lượng gốc là **0..100 nguyên**.
//!
//! Thiết kế Rust thêm: bus `Master` + `Ambient`, đường cong cảm nhận `(v/100)²`, và ramp
//! (chống "click" khi kéo slider) — tất cả là **cải tiến chủ động**, không phải hành vi gốc.

use std::time::Duration;

/// Số bus.
pub const BUS_COUNT: usize = 4;

/// Thời gian ramp mặc định khi đổi âm lượng (chống click).
pub const DEFAULT_RAMP: Duration = Duration::from_millis(40);

/// Giới hạn tối đa mỗi lần cập nhật để lag không làm ramp "nhảy cóc".
const MAX_STEP: Duration = Duration::from_millis(100);

/// Các bus âm thanh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bus {
    /// Tổng — nhân lên mọi bus khác.
    Master = 0,
    /// Nhạc nền.
    Music = 1,
    /// Hiệu ứng.
    Sfx = 2,
    /// Âm thanh môi trường (chim/nước… — FEAT-09/04 dùng).
    Ambient = 3,
}

impl Bus {
    /// Tất cả bus theo thứ tự chỉ số.
    pub const ALL: [Bus; BUS_COUNT] = [Bus::Master, Bus::Music, Bus::Sfx, Bus::Ambient];

    /// Chỉ số trong mảng.
    #[must_use]
    pub fn index(self) -> usize {
        self as usize
    }

    /// Tên hiển thị (dùng cho log/INI).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Bus::Master => "Master",
            Bus::Music => "Music",
            Bus::Sfx => "Sfx",
            Bus::Ambient => "Ambient",
        }
    }
}

/// Cấu hình âm lượng (đơn vị 0..=100 như UI gốc).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MixerConfig {
    /// Âm lượng tổng.
    pub master: u8,
    /// Âm lượng nhạc nền.
    pub music: u8,
    /// Âm lượng hiệu ứng.
    pub sfx: u8,
    /// Âm lượng môi trường.
    pub ambient: u8,
    /// Tắt tiếng nhạc nền (giữ nguyên giá trị slider).
    pub music_muted: bool,
    /// Tắt tiếng hiệu ứng.
    pub sfx_muted: bool,
    /// Tắt tiếng môi trường.
    pub ambient_muted: bool,
}

impl Default for MixerConfig {
    fn default() -> Self {
        // Giá trị mặc định hợp lý khi chưa có `UserData\audio.ini`.
        Self {
            master: 100,
            music: 70,
            sfx: 85,
            ambient: 60,
            music_muted: false,
            sfx_muted: false,
            ambient_muted: false,
        }
    }
}

impl MixerConfig {
    /// Âm lượng của một bus.
    #[must_use]
    pub fn volume(&self, bus: Bus) -> u8 {
        match bus {
            Bus::Master => self.master,
            Bus::Music => self.music,
            Bus::Sfx => self.sfx,
            Bus::Ambient => self.ambient,
        }
    }

    /// Đặt âm lượng (tự kẹp `0..=100`).
    pub fn set_volume(&mut self, bus: Bus, value: u8) {
        let value = value.min(100);
        match bus {
            Bus::Master => self.master = value,
            Bus::Music => self.music = value,
            Bus::Sfx => self.sfx = value,
            Bus::Ambient => self.ambient = value,
        }
    }

    /// Bus có đang bị tắt tiếng không (`Master` luôn `false`).
    #[must_use]
    pub fn muted(&self, bus: Bus) -> bool {
        match bus {
            Bus::Master => false,
            Bus::Music => self.music_muted,
            Bus::Sfx => self.sfx_muted,
            Bus::Ambient => self.ambient_muted,
        }
    }

    /// Bật/tắt tiếng một bus (không đổi giá trị slider).
    pub fn set_muted(&mut self, bus: Bus, muted: bool) {
        match bus {
            Bus::Master => {}
            Bus::Music => self.music_muted = muted,
            Bus::Sfx => self.sfx_muted = muted,
            Bus::Ambient => self.ambient_muted = muted,
        }
    }
}

/// Đường cong âm lượng: `(v/100)²`.
///
/// Bình phương cho cảm giác "tuyến tính theo cảm nhận" và tránh hiện tượng nửa thang đã quá to.
#[must_use]
pub fn slider_to_gain(value: u8) -> f32 {
    let v = f32::from(value.min(100)) / 100.0;
    v * v
}

/// Đổi gain tuyến tính `0.0..=1.0` sang đơn vị `DirectSound` (`-10000..0`, 1/100 dB).
///
/// Dùng để đối chiếu số đo với bản gốc (`volume <= -10000` ⇒ im lặng).
#[must_use]
pub fn gain_to_ds_volume(gain: f32) -> i32 {
    if !gain.is_finite() || gain <= 0.0 {
        return -10_000;
    }
    let db = 20.0 * gain.min(1.0).log10();
    ((db * 100.0).round() as i32).clamp(-10_000, 0)
}

/// Bộ trộn âm lượng có ramp.
#[derive(Debug, Clone)]
pub struct Mixer {
    config: MixerConfig,
    current: [f32; BUS_COUNT],
    ramp_from: [f32; BUS_COUNT],
    target: [f32; BUS_COUNT],
    elapsed: [f32; BUS_COUNT],
    ramp_secs: f32,
}

impl Mixer {
    /// Tạo mixer từ cấu hình (áp dụng ngay, không ramp).
    #[must_use]
    pub fn new(config: MixerConfig) -> Self {
        let mut mixer = Self {
            config,
            current: [0.0; BUS_COUNT],
            ramp_from: [0.0; BUS_COUNT],
            target: [0.0; BUS_COUNT],
            elapsed: [0.0; BUS_COUNT],
            ramp_secs: DEFAULT_RAMP.as_secs_f32(),
        };
        for bus in Bus::ALL {
            let gain = mixer.config_gain(bus);
            mixer.current[bus.index()] = gain;
            mixer.ramp_from[bus.index()] = gain;
            mixer.target[bus.index()] = gain;
            mixer.elapsed[bus.index()] = mixer.ramp_secs;
        }
        mixer
    }

    /// Tạo mixer với thời gian ramp tuỳ chỉnh.
    #[must_use]
    pub fn with_ramp(config: MixerConfig, ramp: Duration) -> Self {
        let mut mixer = Self::new(config);
        mixer.ramp_secs = ramp.as_secs_f32();
        mixer
    }

    /// Cấu hình hiện tại.
    #[must_use]
    pub fn config(&self) -> &MixerConfig {
        &self.config
    }

    /// Gain hiện tại (đã ramp) của một bus, **chưa** nhân Master.
    #[must_use]
    pub fn gain(&self, bus: Bus) -> f32 {
        self.current[bus.index()]
    }

    /// Gain đích của một bus.
    #[must_use]
    pub fn target(&self, bus: Bus) -> f32 {
        self.target[bus.index()]
    }

    /// Gain hiệu dụng (đã nhân Master) — dùng trực tiếp khi phát.
    #[must_use]
    pub fn effective(&self, bus: Bus) -> f32 {
        if bus == Bus::Master {
            self.gain(Bus::Master)
        } else {
            self.gain(bus) * self.gain(Bus::Master)
        }
    }

    /// Có bus nào đang ramp không.
    #[must_use]
    pub fn is_ramping(&self) -> bool {
        (0..BUS_COUNT).any(|i| self.elapsed[i] < self.ramp_secs)
    }

    /// Đặt âm lượng một bus (bắt đầu ramp).
    pub fn set(&mut self, bus: Bus, value: u8) {
        self.config.set_volume(bus, value);
        self.retarget(bus);
    }

    /// Bật/tắt tiếng một bus (bắt đầu ramp).
    pub fn set_muted(&mut self, bus: Bus, muted: bool) {
        self.config.set_muted(bus, muted);
        self.retarget(bus);
    }

    /// Áp toàn bộ cấu hình (dùng khi nạp từ `audio.ini`), có ramp.
    pub fn apply_config(&mut self, config: MixerConfig) {
        self.config = config;
        for bus in Bus::ALL {
            self.retarget(bus);
        }
    }

    /// Tiến ramp theo thời gian.
    pub fn update(&mut self, dt: Duration) {
        let dt = dt.min(MAX_STEP).as_secs_f32();
        if self.ramp_secs <= 0.0 {
            self.current = self.target;
            self.elapsed = [0.0; BUS_COUNT];
            return;
        }
        for i in 0..BUS_COUNT {
            if self.elapsed[i] >= self.ramp_secs {
                self.current[i] = self.target[i];
                continue;
            }
            self.elapsed[i] += dt;
            let t = (self.elapsed[i] / self.ramp_secs).clamp(0.0, 1.0);
            self.current[i] = self.ramp_from[i] + (self.target[i] - self.ramp_from[i]) * t;
            if t >= 1.0 {
                self.current[i] = self.target[i];
            }
        }
    }

    /// Gain đích theo cấu hình (đã tính mute).
    fn config_gain(&self, bus: Bus) -> f32 {
        if self.config.muted(bus) {
            0.0
        } else {
            slider_to_gain(self.config.volume(bus))
        }
    }

    fn retarget(&mut self, bus: Bus) {
        let i = bus.index();
        self.ramp_from[i] = self.current[i];
        self.target[i] = self.config_gain(bus);
        self.elapsed[i] = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_is_quadratic() {
        assert!((slider_to_gain(0) - 0.0).abs() < 1e-9);
        assert!((slider_to_gain(50) - 0.25).abs() < 1e-6);
        assert!((slider_to_gain(100) - 1.0).abs() < 1e-9);
        assert!(
            (slider_to_gain(255) - 1.0).abs() < 1e-9,
            "phải kẹp 255 → 100"
        );
    }

    #[test]
    fn ds_volume_matches_directsound_units() {
        assert_eq!(gain_to_ds_volume(1.0), 0);
        assert_eq!(gain_to_ds_volume(0.0), -10_000);
        assert_eq!(gain_to_ds_volume(-1.0), -10_000);
        assert_eq!(gain_to_ds_volume(f32::NAN), -10_000);
        assert_eq!(gain_to_ds_volume(0.5), -602, "-6.02 dB ⇒ -602");
    }

    #[test]
    fn master_multiplies_other_buses() {
        let mut mixer = Mixer::new(MixerConfig {
            master: 100,
            music: 100,
            sfx: 50,
            ambient: 0,
            ..Default::default()
        });
        mixer.update(Duration::from_secs(1));
        assert!((mixer.effective(Bus::Music) - 1.0).abs() < 1e-6);
        assert!((mixer.effective(Bus::Sfx) - 0.25).abs() < 1e-6);
        assert!((mixer.effective(Bus::Ambient) - 0.0).abs() < 1e-9);

        mixer.set(Bus::Master, 50);
        mixer.update(Duration::from_secs(1));
        assert!((mixer.effective(Bus::Music) - 0.25).abs() < 1e-6);
        assert!((mixer.effective(Bus::Master) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn mute_zeroes_target_but_keeps_slider() {
        let mut mixer = Mixer::new(MixerConfig::default());
        mixer.update(Duration::from_secs(1));
        let before = mixer.config().volume(Bus::Music);

        mixer.set_muted(Bus::Music, true);
        mixer.update(Duration::from_secs(1));
        assert!((mixer.gain(Bus::Music) - 0.0).abs() < 1e-9);
        assert_eq!(mixer.config().volume(Bus::Music), before, "phải giữ slider");

        mixer.set_muted(Bus::Music, false);
        mixer.update(Duration::from_secs(1));
        assert!((mixer.gain(Bus::Music) - slider_to_gain(before)).abs() < 1e-6);
    }

    #[test]
    fn ramp_converges_without_overshoot() {
        let mut mixer = Mixer::with_ramp(MixerConfig::default(), Duration::from_millis(40));
        let mut previous = mixer.gain(Bus::Music);
        mixer.set(Bus::Music, 0);
        for _ in 0..10 {
            mixer.update(Duration::from_millis(4));
            let now = mixer.gain(Bus::Music);
            assert!(now <= previous + 1e-6, "ramp phải đơn điệu giảm");
            assert!(now >= 0.0, "không được âm");
            previous = now;
        }
        assert!((mixer.gain(Bus::Music) - 0.0).abs() < 1e-9);
        assert!(!mixer.is_ramping());
    }

    #[test]
    fn long_run_never_produces_nan() {
        let mut mixer = Mixer::new(MixerConfig::default());
        for i in 0..10_000u32 {
            if i % 97 == 0 {
                mixer.set(Bus::Sfx, (i % 101) as u8);
            }
            mixer.update(Duration::from_millis(16));
            for bus in Bus::ALL {
                let g = mixer.effective(bus);
                assert!(g.is_finite() && (0.0..=1.0).contains(&g), "gain lỗi: {g}");
            }
        }
    }
}

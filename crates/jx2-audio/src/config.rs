//! Lưu/đọc cấu hình âm lượng — **vị trí lưu là quyết định thiết kế**, không phải hành vi gốc.
//!
//! Kết quả RE (`docs/tasks/FEAT-09/RE-FINDINGS.md` §8.6): **không** tìm thấy khoá âm lượng nào
//! trong `config.ini`, `uiCommon.ini` (chỉ có `option_00..option_10` chung chung) hay `UiConfig.ini`.
//! Bản gốc nhiều khả năng lưu trong registry hoặc trong bảng option nhị phân hoá — chưa chứng minh được.
//!
//! Vì vậy FEAT-09 định nghĩa nơi lưu riêng: **`UserData\audio.ini`**, cùng cấp `uiCommon.ini`.
//! Ghi **atomic** (tmp + rename) và **debounce 1 giây** để kéo slider không spam đĩa.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use jx2_data::IniDocument;

use crate::mixer::{Bus, MixerConfig};

/// Đường dẫn tương đối so với thư mục game.
pub const CONFIG_RELATIVE_PATH: &str = r"UserData\audio.ini";

/// Section chứa âm lượng.
pub const SECTION_VOLUME: &str = "Volume";

/// Section chứa trạng thái tắt tiếng.
pub const SECTION_MUTE: &str = "Mute";

/// Thời gian gom thay đổi trước khi ghi đĩa.
pub const DEFAULT_DEBOUNCE: Duration = Duration::from_secs(1);

/// Đường dẫn tuyệt đối của `audio.ini` trong thư mục game `root`.
#[must_use]
pub fn config_path(root: &Path) -> PathBuf {
    let user_dir = jx2_vfs::resolve_or_default_child(root, "UserData");
    jx2_vfs::resolve_or_default_child(&user_dir, "audio.ini")
}

/// Phân tích nội dung `audio.ini`; **khoan dung**: thiếu khoá/giá trị lạ ⇒ dùng mặc định.
#[must_use]
pub fn parse_ini(text: &str) -> MixerConfig {
    let mut config = MixerConfig::default();
    let doc = match IniDocument::parse(text) {
        Ok(doc) => doc,
        Err(err) => {
            tracing::warn!(error = %err, "audio.ini không hợp lệ, dùng cấu hình mặc định");
            return config;
        }
    };

    for bus in [Bus::Master, Bus::Music, Bus::Sfx, Bus::Ambient] {
        if let Some(value) = doc.get_u32(SECTION_VOLUME, bus.name()) {
            config.set_volume(bus, value.min(100) as u8);
        }
        if let Some(muted) = doc.get_bool(SECTION_MUTE, bus.name()) {
            config.set_muted(bus, muted);
        }
    }
    config
}

/// Sinh nội dung `audio.ini`.
#[must_use]
pub fn to_ini(config: &MixerConfig) -> String {
    let mut doc = IniDocument::new();
    for bus in [Bus::Master, Bus::Music, Bus::Sfx, Bus::Ambient] {
        doc.set(SECTION_VOLUME, bus.name(), config.volume(bus).to_string());
    }
    for bus in [Bus::Music, Bus::Sfx, Bus::Ambient] {
        doc.set(
            SECTION_MUTE,
            bus.name(),
            if config.muted(bus) { "1" } else { "0" },
        );
    }
    doc.save_to_string()
}

/// Đọc cấu hình từ `root`; lỗi/thiếu ⇒ mặc định.
#[must_use]
pub fn load(root: &Path) -> MixerConfig {
    match fs::read_to_string(config_path(root)) {
        Ok(text) => parse_ini(&text),
        Err(err) => {
            if err.kind() != io::ErrorKind::NotFound {
                tracing::warn!(error = %err, "không đọc được audio.ini, dùng mặc định");
            }
            MixerConfig::default()
        }
    }
}

/// Ghi cấu hình **atomic** (ghi `.tmp` rồi đổi tên) vào `root\UserData\audio.ini`.
///
/// # Lỗi
/// Lỗi I/O khi tạo thư mục/ghi/đổi tên.
pub fn save(config: &MixerConfig, root: &Path) -> io::Result<()> {
    save_to_path(&config_path(root), config)
}

/// Ghi cấu hình atomic vào một đường dẫn tệp cụ thể.
///
/// # Lỗi
/// Lỗi I/O khi tạo thư mục/ghi/đổi tên.
pub fn save_to_path(path: &Path, config: &MixerConfig) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("ini.tmp");
    fs::write(&tmp, to_ini(config))?;
    fs::rename(&tmp, path)
}

/// Bộ đệm ghi có debounce.
#[derive(Debug)]
pub struct ConfigStore {
    path: PathBuf,
    current: MixerConfig,
    dirty: bool,
    idle: Duration,
    debounce: Duration,
    writes: u32,
    failures: u32,
}

impl ConfigStore {
    /// Nạp từ `root` (hoặc mặc định) với debounce cho trước.
    #[must_use]
    pub fn load(root: &Path, debounce: Duration) -> Self {
        Self {
            path: config_path(root),
            current: load(root),
            dirty: false,
            idle: Duration::ZERO,
            debounce,
            writes: 0,
            failures: 0,
        }
    }

    /// Tạo store với đường dẫn tuỳ ý (dùng cho test).
    #[must_use]
    pub fn with_path(path: impl Into<PathBuf>, current: MixerConfig, debounce: Duration) -> Self {
        Self {
            path: path.into(),
            current,
            dirty: false,
            idle: Duration::ZERO,
            debounce,
            writes: 0,
            failures: 0,
        }
    }

    /// Cấu hình hiện tại.
    #[must_use]
    pub fn current(&self) -> MixerConfig {
        self.current
    }

    /// Đường dẫn tệp.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Có thay đổi chưa ghi không.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Số lần ghi thành công.
    #[must_use]
    pub fn writes(&self) -> u32 {
        self.writes
    }

    /// Số lần ghi lỗi.
    #[must_use]
    pub fn failures(&self) -> u32 {
        self.failures
    }

    /// Ghi nhận thay đổi (reset bộ đếm debounce).
    pub fn mark(&mut self, config: MixerConfig) {
        if config != self.current {
            self.current = config;
            self.dirty = true;
        }
        self.idle = Duration::ZERO;
    }

    /// Tiến thời gian; ghi đĩa nếu đã "im lặng" đủ `debounce`.
    pub fn update(&mut self, dt: Duration) -> Option<io::Result<()>> {
        self.idle = self.idle.saturating_add(dt);
        if self.dirty && self.idle >= self.debounce {
            return Some(self.flush());
        }
        None
    }

    /// Ghi ngay (dùng khi thoát game). Không ghi nếu không có thay đổi.
    pub fn flush(&mut self) -> io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let result = save_to_path(&self.path, &self.current);
        match &result {
            Ok(()) => {
                self.dirty = false;
                self.idle = Duration::ZERO;
                self.writes += 1;
            }
            Err(err) => {
                self.failures += 1;
                tracing::warn!(error = %err, "ghi audio.ini thất bại");
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_keeps_values() {
        let config = MixerConfig {
            master: 90,
            music: 42,
            sfx: 77,
            ambient: 13,
            music_muted: true,
            sfx_muted: false,
            ambient_muted: true,
        };
        let parsed = parse_ini(&to_ini(&config));
        assert_eq!(parsed, config);
    }

    #[test]
    fn corrupted_text_falls_back_to_defaults() {
        let config = parse_ini("\u{0}\u{1}\u{2} not an ini at all %%%");
        assert_eq!(config, MixerConfig::default());
    }

    #[test]
    fn missing_section_falls_back_per_bus() {
        let text = "[Volume]\r\nMusic=50\r\n";
        let config = parse_ini(text);
        assert_eq!(config.music, 50);
        assert_eq!(config.sfx, MixerConfig::default().sfx);
        assert_eq!(config.master, MixerConfig::default().master);
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let text = "[Volume]\r\nMaster=255\r\nMusic=9999\r\nSfx=abc\r\n";
        let config = parse_ini(text);
        assert_eq!(config.master, 100);
        assert_eq!(config.music, 100);
        assert_eq!(
            config.sfx,
            MixerConfig::default().sfx,
            "giá trị lỗi ⇒ mặc định"
        );
    }

    #[test]
    fn debounce_writes_once_after_quiet_period() {
        let mut store = ConfigStore::with_path(
            std::env::temp_dir()
                .join("jx2_audio_debounce_test")
                .join("audio.ini"),
            MixerConfig::default(),
            DEFAULT_DEBOUNCE,
        );

        // 60 lần đổi trong ~1 giây (mô phỏng kéo slider) ⇒ chưa ghi lần nào.
        for i in 0..60u32 {
            let mut config = MixerConfig::default();
            config.set_volume(Bus::Music, (i % 100) as u8);
            store.mark(config);
            assert!(store.update(Duration::from_millis(16)).is_none());
        }
        assert_eq!(store.writes(), 0, "chưa được ghi khi còn đang đổi");

        // Im lặng đủ 1 giây ⇒ ghi đúng 1 lần.
        assert!(store.update(Duration::from_secs(1)).is_some());
        assert_eq!(store.writes(), 1);
        assert!(!store.is_dirty());
    }
}

//! Kênh phát âm thanh giao diện — tách rời khỏi `jx2-audio` để test không cần thiết bị.
//!
//! Tên file SFX mặc định cho click/hover **chưa xác định** (U7): dữ liệu layout chỉ
//! khai báo `[Sound]` với `CoureSound`/`ResultSound`/`SuccessSound`, không có tên
//! click. Vì vậy tầng này phát **ý định** ([`SfxName`]) và để tầng trên (demo/shell,
//! Task-10-10) ánh xạ sang file thật qua [`SfxSink`].

use std::sync::Arc;

/// Âm thanh giao diện cần phát.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SfxName {
    /// Nhấn/nhả nút thành công.
    Click,
    /// Chuột vào nút.
    Hover,
    /// File cụ thể (từ `[Sound]` của layout hoặc khoá riêng).
    Custom(Arc<str>),
}

impl SfxName {
    /// Tạo từ đường dẫn trong dữ liệu.
    pub fn custom(name: impl Into<Arc<str>>) -> Self {
        Self::Custom(name.into())
    }
}

/// Nơi nhận yêu cầu phát âm thanh.
pub trait SfxSink {
    /// Phát một hiệu ứng.
    fn play(&mut self, name: &SfxName);
}

/// Không phát gì (mặc định cho test/headless).
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopSfx;

impl SfxSink for NoopSfx {
    fn play(&mut self, _name: &SfxName) {}
}

/// Ghi lại mọi yêu cầu phát — dùng cho test và cho demo hiển thị log.
#[derive(Debug, Clone, Default)]
pub struct RecordingSfx {
    events: Vec<SfxName>,
}

impl RecordingSfx {
    /// Danh sách đã ghi.
    pub fn events(&self) -> &[SfxName] {
        &self.events
    }

    /// Số lần phát một loại âm thanh.
    pub fn count(&self, name: &SfxName) -> usize {
        self.events.iter().filter(|event| *event == name).count()
    }

    /// Số lần phát click.
    pub fn clicks(&self) -> usize {
        self.count(&SfxName::Click)
    }

    /// Số lần phát hover.
    pub fn hovers(&self) -> usize {
        self.count(&SfxName::Hover)
    }

    /// Xoá log.
    pub fn clear(&mut self) {
        self.events.clear();
    }
}

impl SfxSink for RecordingSfx {
    fn play(&mut self, name: &SfxName) {
        self.events.push(name.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_sink_counts_events() {
        let mut sink = RecordingSfx::default();
        sink.play(&SfxName::Click);
        sink.play(&SfxName::Hover);
        sink.play(&SfxName::Click);
        assert_eq!(sink.clicks(), 2);
        assert_eq!(sink.hovers(), 1);
        assert_eq!(sink.events().len(), 3);
        sink.clear();
        assert_eq!(sink.events().len(), 0);
    }

    #[test]
    fn noop_sink_ignores() {
        let mut sink = NoopSfx;
        sink.play(&SfxName::Click);
    }
}

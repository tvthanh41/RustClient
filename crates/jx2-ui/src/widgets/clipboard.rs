//! Bàn giao tiếp clipboard — tách khỏi crate đồ hoạ để test không cần hệ thống.
//!
//! Giống [`crate::audio::SfxSink`]: tầng logic chỉ nói **ý định** (copy/cut/paste),
//! tầng ứng dụng (demo/shell) nối vào clipboard thật của OS.

/// Nơi đọc/ghi clipboard.
pub trait ClipboardSink {
    /// Đọc văn bản hiện có.
    fn get(&mut self) -> Option<String>;
    /// Ghi văn bản.
    fn set(&mut self, text: &str);
}

/// Clipboard rỗng — mọi thao tác không làm gì (mặc định cho test/headless).
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopClipboard;

impl ClipboardSink for NoopClipboard {
    fn get(&mut self) -> Option<String> {
        None
    }

    fn set(&mut self, _text: &str) {}
}

/// Clipboard trong bộ nhớ — dùng cho test và cho demo không cần OS.
#[derive(Debug, Clone, Default)]
pub struct MemoryClipboard {
    content: Option<String>,
}

impl MemoryClipboard {
    /// Tạo clipboard chứa sẵn nội dung.
    pub fn with(content: impl Into<String>) -> Self {
        Self {
            content: Some(content.into()),
        }
    }

    /// Nội dung hiện tại.
    pub fn content(&self) -> Option<&str> {
        self.content.as_deref()
    }
}

impl ClipboardSink for MemoryClipboard {
    fn get(&mut self) -> Option<String> {
        self.content.clone()
    }

    fn set(&mut self, text: &str) {
        self.content = Some(text.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_clipboard_round_trip() {
        let mut clipboard = MemoryClipboard::default();
        assert!(clipboard.get().is_none());
        clipboard.set("Xin chào");
        assert_eq!(clipboard.get().as_deref(), Some("Xin chào"));
        assert_eq!(clipboard.content(), Some("Xin chào"));
    }

    #[test]
    fn noop_clipboard_never_returns() {
        let mut clipboard = NoopClipboard;
        clipboard.set("abc");
        assert!(clipboard.get().is_none());
    }
}

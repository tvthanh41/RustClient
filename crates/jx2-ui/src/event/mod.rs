//! Mô hình sự kiện giao diện và kết quả điều phối.
//!
//! `jx2-ui` dùng sự kiện riêng (không phụ thuộc `winit` ở tầng logic) và có hàm
//! chuyển đổi từ [`jx2_app::input::InputEvent`] của tầng ứng dụng.

use jx2_app::input::InputEvent;

pub use jx2_app::input::{Modifiers, MouseButton};
use jx2_app::keycodes::KeyCode;

use crate::geometry::PointI;
use crate::tree::WidgetId;

pub mod window_drag;

pub use window_drag::WindowDrag;

/// Một sự kiện người dùng đã được chuẩn hoá cho DawnUI.
#[derive(Debug, Clone, PartialEq)]
pub enum UiEvent {
    /// Chuột di chuyển tới vị trí (pixel logic).
    MouseMove {
        /// Toạ độ con trỏ.
        pos: PointI,
    },
    /// Nhấn nút chuột.
    MouseDown {
        /// Toạ độ con trỏ.
        pos: PointI,
        /// Nút được nhấn.
        button: MouseButton,
    },
    /// Nhả nút chuột.
    MouseUp {
        /// Toạ độ con trỏ.
        pos: PointI,
        /// Nút được nhả.
        button: MouseButton,
    },
    /// Cuộn chuột tại vị trí con trỏ.
    Wheel {
        /// Toạ độ con trỏ (bắt buộc — `InputEvent` gốc không kèm vị trí).
        pos: PointI,
        /// Số bước cuộn (+ lên/xuống tuỳ trục).
        delta: i32,
    },
    /// Sự kiện bàn phím.
    Key {
        /// Mã phím.
        code: KeyCode,
        /// `true` = nhấn, `false` = nhả.
        pressed: bool,
        /// Có phải lặp do giữ phím hay không.
        repeat: bool,
        /// Trạng thái phím bổ trợ tại thời điểm sự kiện (Shift/Ctrl/Alt).
        modifiers: Modifiers,
    },
    /// Chuỗi ký tự đã hoàn tất (IME commit hoặc ký tự đơn).
    TextInput(String),
    /// Active IME preedit composition string and optional byte-range cursor.
    ImePreedit {
        /// Current composition text.
        text: String,
        /// Optional selection/cursor byte range within `text`.
        cursor: Option<(usize, usize)>,
    },
    /// Cửa sổ/cây mất focus — phải huỷ kéo, bỏ giữ chuột.
    FocusLost,
}

impl UiEvent {
    /// Toạ độ con trỏ của sự kiện (nếu có).
    pub fn position(&self) -> Option<PointI> {
        match self {
            Self::MouseMove { pos }
            | Self::MouseDown { pos, .. }
            | Self::MouseUp { pos, .. }
            | Self::Wheel { pos, .. } => Some(*pos),
            Self::Key { .. } | Self::TextInput(_) | Self::ImePreedit { .. } | Self::FocusLost => {
                None
            }
        }
    }

    /// Chuyển từ sự kiện của tầng ứng dụng.
    ///
    /// `cursor` là vị trí con trỏ logic hiện tại — cần cho `MouseWheel` vì
    /// [`InputEvent::MouseWheel`] không mang theo toạ độ. Phím bổ trợ dùng mặc định
    /// (không nhấn) — dùng [`UiEvent::from_input_with_modifiers`] khi cần Shift/Ctrl.
    pub fn from_input(event: &InputEvent, cursor: PointI) -> Option<Self> {
        Self::from_input_with_modifiers(event, cursor, Modifiers::default())
    }

    /// Như [`UiEvent::from_input`] nhưng kèm trạng thái phím bổ trợ hiện tại.
    pub fn from_input_with_modifiers(
        event: &InputEvent,
        cursor: PointI,
        modifiers: Modifiers,
    ) -> Option<Self> {
        match event {
            InputEvent::KeyDown { code, is_repeat } => Some(Self::Key {
                code: *code,
                pressed: true,
                repeat: *is_repeat,
                modifiers,
            }),
            InputEvent::KeyUp { code } => Some(Self::Key {
                code: *code,
                pressed: false,
                repeat: false,
                modifiers,
            }),
            InputEvent::CharReceived(ch) => Some(Self::TextInput(ch.to_string())),
            InputEvent::ImeCommit(text) => Some(Self::TextInput(text.clone())),
            InputEvent::ImePreedit(text, cursor) => Some(Self::ImePreedit {
                text: text.clone(),
                cursor: *cursor,
            }),
            InputEvent::MouseMove { logical, .. } => Some(Self::MouseMove {
                pos: PointI::from(*logical),
            }),
            InputEvent::MouseDown { button, logical } => Some(Self::MouseDown {
                pos: PointI::from(*logical),
                button: *button,
            }),
            InputEvent::MouseUp { button, logical } => Some(Self::MouseUp {
                pos: PointI::from(*logical),
                button: *button,
            }),
            InputEvent::MouseWheel { delta_y, .. } => Some(Self::Wheel {
                pos: cursor,
                delta: delta_y.round() as i32,
            }),
            InputEvent::WindowFocusChanged(false) => Some(Self::FocusLost),
            InputEvent::WindowFocusChanged(true) | InputEvent::WindowResized { .. } => None,
        }
    }
}

/// Phản hồi của một widget với sự kiện.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UiResponse {
    /// Sự kiện đã được xử lý (dừng nổi bọt).
    pub consumed: bool,
}

impl UiResponse {
    /// Widget bỏ qua sự kiện.
    pub const UNHANDLED: Self = Self { consumed: false };
    /// Widget đã xử lý sự kiện.
    pub const HANDLED: Self = Self { consumed: true };
}

impl From<bool> for UiResponse {
    fn from(consumed: bool) -> Self {
        Self { consumed }
    }
}

/// Hành động do UI phát ra để tầng trên thực thi (mở màn hình, phát âm thanh…).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiAction {
    /// Mở một màn hình theo tên (`Open("help")`).
    OpenScreen(String),
    /// Phát hiệu ứng âm thanh UI.
    PlaySound(String),
    /// Yêu cầu chạy script (Lua) — FEAT-18 thực thi.
    RunScript(String),
    /// Nội dung ô nhập đã được xác nhận (Enter/blur).
    TextCommitted { widget: WidgetId, text: String },
    /// Chuyển trang/tab.
    PageChanged(usize),
}

/// Kết quả điều phối một sự kiện trong cây.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DispatchResult {
    /// Widget đích (sâu nhất nhận sự kiện).
    pub target: Option<WidgetId>,
    /// Đường đi từ gốc tới đích (pha capture).
    pub capture_path: Vec<WidgetId>,
    /// Đường đi từ đích lên gốc (pha bubble).
    pub bubble_path: Vec<WidgetId>,
    /// Sự kiện đã bị tiêu thụ hay chưa.
    pub consumed: bool,
    /// Hành động phát sinh.
    pub actions: Vec<UiAction>,
}

impl DispatchResult {
    /// Sự kiện có đích xử lý hay không.
    pub fn has_target(&self) -> bool {
        self.target.is_some()
    }
}

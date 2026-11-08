//! Bộ điều khiển (control behavior) của DawnUI — nơi tập trung **mọi quy tắc đọc
//! thuộc tính theo từng lớp**, để `draw_list` và các task sau (button, edit, list…)
//! không phải lặp lại logic.
//!
//! Mỗi lớp widget được ánh xạ sang một [`Behavior`]. Task-10-05 cài đặt nhóm
//! **hình ảnh** và **văn bản**; các nhóm khác được khai báo trước để task sau chỉ
//! việc bổ sung module tương ứng.

pub mod button;
pub mod clipboard;
pub mod edit;
pub mod image;
pub mod registry;
pub mod rich_text;
pub mod text;
pub mod tooltip;

pub use button::{
    button_spec, is_checked, visual_state, ButtonLabel, ButtonSpec, ButtonVisual,
    DEFAULT_HOLD_INTERVAL_MS,
};
pub use clipboard::{ClipboardSink, MemoryClipboard, NoopClipboard};
pub use edit::{
    edit_spec, CaretBlink, EditInteraction, EditOverlay, EditResult, EditSpec, EditText, EditType,
    FixedMetrics, TextMetrics, CARET_BLINK_MS, PASSWORD_MASK,
};
pub use image::{
    frame_for_state, image_spec, moving_frame_at, moving_image_spec, ImageSpec, MovingImageSpec,
};
pub use registry::{
    behavior_for, is_button_class, is_interactive_class, is_sprite_class, Behavior,
};
pub use rich_text::{rich_text_spec, RichSpec};
pub use text::{apply_max_len, apply_password, text_spec, TextSpec};
pub use tooltip::{place_tooltip, TooltipManager, DEFAULT_TOOLTIP_DELAY_MS};

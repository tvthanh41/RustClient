//! Tầng dữ liệu layout DawnUI: model, parser INI và loader từ PAK/VFS.
//!
//! Thứ tự đọc gợi ý:
//! 1. [`model::LayoutDoc`] — kết quả parse của một file layout.
//! 2. [`ini::parse_layout`] — parser thuần (không I/O), dùng trong test.
//! 3. [`loader`] — nạp từ `ui.pak` qua `jx2-vfs`.

pub mod ini;
pub mod loader;
pub mod model;
pub mod warning;

pub use ini::parse_layout;
pub use loader::{
    load_all_layouts_from_pak, load_layout, load_layout_from_pak, summarize, LayoutSetStats,
};
pub use model::{LayoutDoc, LayoutStats, PropEntry, PropertyBag, RawValue, WidgetDef, WndClass};
pub use warning::LayoutWarning;

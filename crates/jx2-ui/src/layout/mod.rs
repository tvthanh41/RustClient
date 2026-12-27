//! Tầng dữ liệu layout DawnUI: model, parser INI, loader từ PAK/VFS và layout engine.
//!
//! Thứ tự đọc gợi ý:
//! 1. [`model::LayoutDoc`] — kết quả parse của một file layout.
//! 2. [`ini::parse_layout`] — parser thuần (không I/O), dùng trong test.
//! 3. [`loader`] — nạp từ `ui.pak` qua `jx2-vfs`.
//! 4. [`engine`] — bố trí `Dock`/`Stack`/`Canvas` trên [`crate::tree::UiTree`].

pub mod engine;
pub mod ini;
pub mod loader;
pub mod model;
pub mod warning;

pub use engine::{
    apply_layout, apply_resolution_overrides, DockSide, Edges, HAlign, LayoutConfig, LayoutMode,
    LayoutReport, LayoutViewport, Orientation, VAlign,
};
pub use ini::parse_layout;
pub use loader::{
    is_untyped_layout, load_all_layouts_from_pak, load_layout, load_layout_from_pak, summarize,
    LayoutSetStats,
};
pub use model::{LayoutDoc, LayoutStats, PropEntry, PropertyBag, RawValue, WidgetDef, WndClass};
pub use warning::LayoutWarning;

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
pub mod jigsaw;
pub mod list;
pub mod menus;
pub mod model_view;
pub mod object_matrix;
pub mod page_set;
pub mod progress;
pub mod quickbar;
pub mod registry;
pub mod rich_text;
pub mod scroll;
pub mod text;
pub mod tooltip;

pub use button::{
    button_spec, is_checked, visual_state, ButtonLabel, ButtonSpec, ButtonVisual,
    DEFAULT_HOLD_INTERVAL_MS,
};
pub use clipboard::{ClipboardSink, MemoryClipboard, NoopClipboard};
pub use edit::{
    edit_spec, CaretBlink, EditInteraction, EditOverlay, EditPreeditOverlay, EditResult, EditSpec,
    EditText, EditType, FixedMetrics, TextMetrics, CARET_BLINK_MS, PASSWORD_MASK,
};
pub use image::{
    frame_for_state, image_spec, moving_frame_at, moving_image_spec, tint_of, ImageSpec,
    MovingImageSpec,
};
pub use jigsaw::{jigsaw_spec, parse_segment, JigsawSpec};
pub use list::{grid_cell_rect, list_spec, ListModel, ListRow, ListSource, ListSpec};
pub use menus::{
    clamp_popup_rect, drop_down_list_spec, popup_button_menu_spec, tree_list_spec,
    DropDownListModel, DropDownListSpec, PopupButtonMenuModel, PopupButtonMenuSpec, PopupMenuItem,
    TreeListModel, TreeListSpec, TreeNode,
};
pub use model_view::{
    effect_view_spec, model_view_spec, EffectViewSpec, EffectViewState, ModelViewSpec,
    ModelViewState,
};
pub use object_matrix::{matrix_cells, matrix_spec, MatrixCell, MatrixGeometry, MatrixSpec};
pub use page_set::{page_spec, PageSetModel, PageSpec};
pub use progress::{progress_spec, progress_state_from_props, ProgressSpec, ProgressState};
pub use quickbar::QuickBarHudModel;
pub use registry::{
    behavior_for, is_button_class, is_interactive_class, is_sprite_class, Behavior,
};
pub use rich_text::{link_target_script, rich_text_spec, RichSpec};
pub use scroll::{
    scroll_bar_spec, scroll_panel_spec, scroll_target_for, ScrollAxis, ScrollBarSpec, ScrollModel,
    ScrollPanelSpec, DEFAULT_WHEEL_DELTA, MIN_THUMB_LEN,
};
pub use text::{apply_max_len, apply_password, text_spec, TextSpec};
pub use tooltip::{place_tooltip, TooltipManager, DEFAULT_TOOLTIP_DELAY_MS};

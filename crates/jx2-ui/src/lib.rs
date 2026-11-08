//! # jx2-ui — Khung Giao Diện DawnUI (KWnd) cho client Võ Lâm Truyền Kỳ 2
//!
//! Tái tạo bộ khung giao diện độc quyền **DawnUI** của Kingsoft (57 lớp `KWnd*`
//! kế thừa `KWndWindow`) bằng Rust an toàn kiểu và không phụ thuộc con trỏ thô.
//!
//! ## Trạng thái triển khai (FEAT-10)
//!
//! | Task | Nội dung | Trạng thái |
//! | :--- | :--- | :--- |
//! | Task-10-01 | Crate skeleton + **parser layout INI** + loader `ui.pak` | ✅ |
//! | Task-10-02 | **Widget tree, hit-test, input routing, kéo cửa sổ** | ✅ |
//! | Task-10-03 | **Layout engine** (`Dock`/`Stack`/`Canvas`, đa độ phân giải) | ✅ |
//! | Task-10-04 | **Render pipeline UI** (draw list, atlas sprite, batch WGPU, chữ) | ✅ |
//! | Task-10-05 | **Nhóm control ảnh + chữ** (`widgets`: `Image`, `MovingImage`, `Text`, `RichText`) | ✅ |
//! | Task-10-06…09 | Các nhóm control còn lại (button, edit, scroll/list, matrix) | chưa |
//! | Task-10-10 | `DawnUiShell` + demo + đối soát ảnh | chưa |
//!
//! ## Nguồn dữ liệu
//!
//! Toàn bộ giao diện nằm trong `data\ui.pak` (491 entry, **221 entry là layout**).
//! Định dạng là INI dạng section:
//!
//! ```text
//! [Main]
//! ._WndType=WndImage
//! Left=1
//! Top=56
//! Width=232
//! Height=391
//! Image=\UImage\第三版\t通用\t图素\x小面版底图.spr
//! Trans=0
//! UseLayout=1
//!
//! [BtnClose]
//! ._WndType=WndButton
//! ._Parent=Main
//! Left=207
//! ```
//!
//! Quy ước tiền tố khoá (đo trên dữ liệu thật):
//! - `.` — thuộc tính engine (`._WndType`, `._Parent`, `._prototype`, `._Comment`)
//! - `$` — chuỗi hiển thị, cần giải mã GBK/TCVN3 (`$Text`, `$Tip`, `$Label`)
//! - `_` — tham số riêng của control (`_XOffset`, `_ImageSpeed`)
//! - `#` — khoá bị vô hiệu, parser bỏ qua
//!
//! ## Ví dụ
//!
//! ```no_run
//! use jx2_ui::{load_layout_from_pak, summarize};
//! use jx2_vfs::PakArchive;
//!
//! let pak = PakArchive::open(r"D:\Games\Volam\Client-2021-Offline-Original\data\ui.pak")?;
//! let layouts = jx2_ui::load_all_layouts_from_pak(&pak);
//! println!("{:?}", summarize(&layouts));
//!
//! // Nạp một layout cụ thể theo mã băm entry.
//! let doc = load_layout_from_pak(&pak, 0x002f_184f)?;
//! for section in &doc.sections {
//!     println!("{} -> {}", section.name, section.class);
//! }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Tài liệu nghiên cứu đầy đủ: `docs/tasks/FEAT-10/RE-FINDINGS.md`.

pub mod audio;
pub mod drag_drop;
pub mod error;
pub mod event;
pub mod geometry;
pub mod interaction;
pub mod layout;
pub mod render;
pub mod script_action;
pub mod tree;
pub mod widgets;

pub use audio::{NoopSfx, RecordingSfx, SfxName, SfxSink};
pub use drag_drop::{
    DragIcon, DragManager, DragPhase, DropResult, DropTarget, SlotRef, DRAG_THRESHOLD, GHOST_ALPHA,
};
pub use error::UiError;
pub use event::{
    DispatchResult, Modifiers, MouseButton, UiAction, UiEvent, UiResponse, WindowDrag,
};
pub use geometry::{PointI, RectI};
pub use interaction::{ButtonInteraction, InteractionResult};
pub use layout::{
    apply_layout, apply_resolution_overrides, ini::parse_layout, load_all_layouts_from_pak,
    load_layout, load_layout_from_pak, summarize, DockSide, Edges, HAlign, LayoutConfig, LayoutDoc,
    LayoutMode, LayoutReport, LayoutSetStats, LayoutStats, LayoutViewport, LayoutWarning,
    Orientation, PropEntry, PropertyBag, RawValue, VAlign, WidgetDef, WndClass,
};
pub use render::{
    build_draw_list, build_draw_list_at, collect_sprite_keys, Batch, DrawItem, DrawList, DrawStats,
    PakSpriteSource, PreparedDraw, RenderStats, SpriteError, SpriteKey, SpriteSource, UiQuad,
    UiRenderer, UiSpriteAtlas, UiTextCmd, UiVertex,
};
pub use script_action::{parse_script, ScriptAction};
pub use tree::{UiTree, Widget, WidgetArena, WidgetFlags, WidgetId, WidgetState};
pub use widgets::{
    behavior_for, button_spec, image_spec, moving_image_spec, rich_text_spec, text_spec, Behavior,
    ButtonSpec, ButtonVisual, TooltipManager,
};

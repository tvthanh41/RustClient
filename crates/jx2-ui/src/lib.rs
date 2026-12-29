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
//! | Task-10-05 | **Nhóm control ảnh + chữ** (`Image`, `MovingImage`, `Text`, `RichText`) | ✅ |
//! | Task-10-06 | **Button** (hover/press/check, script, tooltip, âm thanh) | ✅ |
//! | Task-10-07 | **`WndEdit`** (caret, chọn khối, `MaxLen`, `Password`, `Type`, IME) | ✅ |
//! | Task-10-08 | **Cuộn + danh sách** (`ScrollBar`/`ScrollPanel`/`List1..3`) | ✅ |
//! | Task-10-09 | **Lưới ô, kéo–thả, tab, ghép mảnh** | ✅ |
//! | Task-10-10 | **`DawnUiShell`** + nạp màn hình + demo đối soát | ✅ |
//!
//! ## Kiến trúc crate & phụ thuộc (AC-8)
//!
//! ```text
//!                 jx2-vfs ──────┐ (ui.pak, ảnh, font)
//!                 jx2-text ─────┤ (ASF font, layout chữ, decode_mixed)
//!                 jx2-render ───┤ (wgpu device/queue, texture)
//!                 jx2-app ──────┘ (InputEvent, KeyCode, Modifiers)
//!                        │
//!                        ▼
//!  ┌──────────────── jx2-ui ────────────────────────────────────────┐
//!  │ layout/   parser INI + engine Dock/Stack/Canvas               │
//!  │ tree/     arena WidgetId, hit_test(_interactive), dispatch     │
//!  │ widgets/  button · edit · scroll · list · object_matrix ·      │
//!  │           jigsaw · page_set · image · text · rich_text ·       │
//!  │           tooltip · clipboard · registry                       │
//!  │ render/   draw_list → atlas → UiRenderer (wgpu)                │
//!  │ shell/    DawnUiShell · LayoutLoader · ScreenId · cursor          │
//!  │ drag_drop/ SlotRef · DragManager · DropTarget                  │
//!  └───────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Dùng cho FEAT-15 (danh sách server, bảng xếp hạng, shop, kho)
//!
//! ```no_run
//! use jx2_ui::{DawnUiShell, LayoutLoader, UiEvent, PointI};
//! # fn demo(pak: &jx2_vfs::PakArchive) {
//! let loader = LayoutLoader::from_pak(pak);
//! let mut shell = DawnUiShell::new(
//!     loader,
//!     (1280, 720),
//!     Box::new(jx2_ui::widgets::MemoryClipboard::default()),
//! );
//! shell.open_modal(0x76CB_E8C8);                       // mở bảng xếp hạng
//! let _ = shell.handle(&UiEvent::MouseMove { pos: PointI::new(80, 120) }, 0);
//! let draw_list = shell.draw_list(0);                  // đưa cho UiRenderer
//! # let _ = draw_list;
//! # }
//! ```
//!
//! Quy ước: `WidgetId` **chỉ duy nhất trong một cây** ⇒ màn hình được định danh bằng
//! `shell::modal::ScreenId`, không phải widget gốc.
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
pub mod item_screen;
pub mod layout;
pub mod render;
pub mod script_action;
pub mod shell;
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
pub use item_screen::{
    bind_legacy_f3_widgets, bind_legacy_f4_lock_op_widgets, bind_legacy_f4_sort_prompt,
    bind_legacy_f4_widgets, build_item_tooltip_lines, build_item_tooltip_lines_for_session,
    compose_legacy_f3_layout, draw_item_tooltip_lines, ext_bag_visible_rows, f3_equip_slot_at,
    f3_paperdoll_rect, f3_pet_view_rect, f4_bag_cell_at, f4_bag_cell_at_for_page,
    is_f3_screen_hash, is_f4_primary_hash, is_f4_screen_hash, item_screen_layouts,
    measure_tooltip_lines_size, prepare_legacy_f4_layout, ItemScreenController, ItemScreenInput,
    ItemTooltipInput, StatAllocationAction, StatAllocationDraft, TooltipLine, TooltipSpan,
    DEFAULT_STAT_CAP, F3_EQUIPMENT_HASH, F4_INVENTORY_HASH, FATIGUE_LOCK_SECS,
    LEGACY_F3_EQUIP_HASH, LEGACY_F3_FRAME_HASH, LEGACY_F3_TAB1_BASE_INFO_HASH,
    LEGACY_F3_TAB2_PET_HASH, LEGACY_F3_TAB3_MASTER_PRENTICE_HASH, LEGACY_F3_TAB4_MARRIAGE_HASH,
    LEGACY_F4_EXT_BAG_HASH, LEGACY_F4_INVENTORY_HASH, LEGACY_F4_LOCK_OP_HASH, LEGACY_PROMPT_HASH,
    SCRIPT_F3_CLOSE, SCRIPT_F3_FORCE_UNLOCK, SCRIPT_F3_ITEM_UNLOCKING, SCRIPT_F3_TAB_0,
    SCRIPT_F3_TAB_1, SCRIPT_F3_TAB_2, SCRIPT_F3_TAB_3, SCRIPT_F3_TAB_4, SCRIPT_F3_TITLE_DROPDOWN,
    SCRIPT_F3_TOGGLE_COAT, SCRIPT_F3_TURN_LEFT, SCRIPT_F3_TURN_RIGHT, SCRIPT_F4_CLOSE,
    SCRIPT_F4_EXT_CLOSE, SCRIPT_F4_EXT_NEXT_PAGE, SCRIPT_F4_EXT_PREV_PAGE, SCRIPT_F4_EX_BAG,
    SCRIPT_F4_LOCK, SCRIPT_F4_LOCK_OP_CLOSE, SCRIPT_F4_LOCK_OP_CONFIRM_UNLOCK,
    SCRIPT_F4_LOCK_OP_UNLOCK, SCRIPT_F4_OPEN_F3, SCRIPT_F4_PASSWORD, SCRIPT_F4_SEPARATE_ITEM,
    SCRIPT_F4_SORT, SCRIPT_F4_SORT_CANCEL, SCRIPT_F4_SORT_CONFIRM, SCRIPT_F4_STALL,
};
pub use layout::{
    apply_layout, apply_resolution_overrides, ini::parse_layout, is_untyped_layout,
    load_all_layouts_from_pak, load_layout, load_layout_from_pak, summarize, DockSide, Edges,
    HAlign, LayoutConfig, LayoutDoc, LayoutMode, LayoutReport, LayoutSetStats, LayoutStats,
    LayoutViewport, LayoutWarning, Orientation, PropEntry, PropertyBag, RawValue, VAlign,
    WidgetDef, WndClass,
};
pub use render::{
    append_open_popups, build_draw_list, build_draw_list_at, build_draw_list_with_inline_pics,
    collect_sprite_keys, cooldown_sweep_fan_points, Batch, BatchSource, DrawItem, DrawList,
    DrawStats, ExternalTextureId, InlinePicAtlas, InlinePicEntry, InlinePicSizeTable,
    PakSpriteSource, PreparedDraw, RenderStats, SpriteError, SpriteKey, SpriteSource,
    UiCooldownSweep, UiQuad, UiRenderer, UiSpriteAtlas, UiTextCmd, UiVertex,
    DYNAMIC_PIC_BASE_INDEX, DYNAMIC_VIEW_TEXTURE_ID_BASE, F3_PAPERDOLL_TEXTURE_ID,
    F3_PET_VIEW_TEXTURE_ID, IB_PREVIEW_TEXTURE_ID, INLINE_PIC_INI_HASH,
};
pub use script_action::{parse_script, ScriptAction};
pub use shell::{
    cursor::CursorKind, loader::LayoutLoader, modal::ScreenId, DawnUiShell, DynamicTooltipFn,
    OpenScreen, PageSetBinding, ScreenLayer, ShellResult, TooltipContext, DEFAULT_CHAR_WIDTH,
};
pub use tree::{
    FadeOutTextState, ImageEffectState, ReparentFrame, UiTree, Widget, WidgetArena, WidgetFlags,
    WidgetId, WidgetState,
};
pub use widgets::{
    behavior_for, button_spec, clamp_popup_rect, drop_down_list_spec, effect_view_spec,
    grid_cell_rect, image_spec, list_spec, model_view_spec, moving_image_spec,
    popup_button_menu_spec, progress_spec, rich_text_spec, text_spec, tree_list_spec, Behavior,
    ButtonSpec, ButtonVisual, DropDownListModel, DropDownListSpec, EffectViewSpec, EffectViewState,
    ListModel, ListRow, ListSpec, ModelViewSpec, ModelViewState, PopupButtonMenuModel,
    PopupButtonMenuSpec, PopupMenuItem, ProgressSpec, ProgressState, QuickBarHudModel,
    TooltipManager, TreeListModel, TreeListSpec, TreeNode,
};

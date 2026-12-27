//! Layout engine của DawnUI — mô hình **WPF panel** (Dock / Stack / Canvas).
//!
//! ## Căn cứ thiết kế
//! Dữ liệu thật dùng đúng bộ khoá của WPF: `LayOut_Type` (`Dock`/`Stack`/`Canvas`),
//! `LayOut_Dock` (`Top`/`Left`/`Right`/`Bottom`), `LayOut_Orientation`, `LayOut_Padding`,
//! `LayOut_Margin`, `LayOut_HAlignment`/`LayOut_VAlignment` (`Left`/`Center`/`Right`/`Stretch`),
//! `LayOut_LastChildFill`. Vì vậy engine bám sát ngữ nghĩa panel của WPF:
//!
//! - **Thickness** `Padding`/`Margin` theo thứ tự `Left, Top, Right, Bottom` (giả thuyết
//!   **U9**, chưa có ảnh đối chứng; xem `docs/tasks/FEAT-10/RE-FINDINGS.md` §10).
//! - `Dock`: mỗi con chiếm một cạnh của vùng còn lại (mặc định `Top`), con cuối có thể
//!   lấp phần còn lại khi `LayOut_LastChildFill=1`.
//! - `Stack`: xếp theo `LayOut_Orientation` (mặc định `Vertical`), canh lề trục phụ.
//! - `Canvas`: giữ `Left`/`Top` của con, cộng gốc `Padding` và `Margin`.
//! - `LayOut_Type` vắng mặt ⇒ chế độ **Absolute** (giữ nguyên toạ độ INI). Đo được:
//!   62 section có `LayOut_Type`, 45 section chỉ có `UseLayout=1` (cờ này **không** bật
//!   layout engine — xem §3 của task).
//!
//! ## Canh lề kế thừa
//! Container thường khai báo `LayOut_HAlignment`/`LayOut_VAlignment` cho **con**
//! (ví dụ `[Main]` đặt `Stretch` còn các con không khai báo). Vì vậy khi con không có
//! khoá riêng, engine dùng canh lề của cha làm mặc định.
//!
//! ## Đa độ phân giải
//! `Left_1024`/`Left_1280`/`Left_1920` (và `Top_*`) ghi đè toạ độ theo bề rộng
//! viewport; chọn mốc lớn nhất không vượt viewport, nếu không có thì mốc nhỏ nhất.

use std::collections::HashMap;

use crate::geometry::RectI;
use crate::layout::PropertyBag;
use crate::tree::{UiTree, WidgetFlags, WidgetId};

/// Kích thước viewport logic (pixel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LayoutViewport {
    /// Chiều rộng.
    pub width: i32,
    /// Chiều cao.
    pub height: i32,
}

impl LayoutViewport {
    /// Tạo viewport.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// Cách bố trí con của một widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LayoutMode {
    /// Không có `LayOut_Type` — giữ toạ độ INI.
    #[default]
    Absolute,
    /// `LayOut_Type=Dock`.
    Dock,
    /// `LayOut_Type=Stack`.
    Stack,
    /// `LayOut_Type=Canvas`.
    Canvas,
}

/// Hướng xếp của `Stack`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Orientation {
    /// Xếp dọc (mặc định).
    #[default]
    Vertical,
    /// Xếp ngang.
    Horizontal,
}

/// Canh lề ngang của con trong ô được chia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HAlign {
    /// Sát trái.
    Left,
    /// Giữa.
    Center,
    /// Sát phải.
    Right,
    /// Giãn hết bề ngang (mặc định — khớp dữ liệu: `Stretch` 119/132).
    #[default]
    Stretch,
}

/// Canh lề dọc của con trong ô được chia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VAlign {
    /// Sát trên.
    Top,
    /// Giữa.
    Center,
    /// Sát dưới.
    Bottom,
    /// Giãn hết chiều cao (mặc định).
    #[default]
    Stretch,
}

/// Cạnh neo của `Dock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockSide {
    /// Neo trên (mặc định; dữ liệu: 21/54).
    #[default]
    Top,
    /// Neo trái.
    Left,
    /// Neo phải.
    Right,
    /// Neo dưới.
    Bottom,
}

/// Bốn lề theo thứ tự `Left, Top, Right, Bottom` (Thickness kiểu WPF — U9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Edges {
    /// Lề trái.
    pub left: i32,
    /// Lề trên.
    pub top: i32,
    /// Lề phải.
    pub right: i32,
    /// Lề dưới.
    pub bottom: i32,
}

impl Edges {
    /// Không lề.
    pub const ZERO: Self = Self {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };

    /// Đọc từ CSV (`LayOut_Padding`/`LayOut_Margin`).
    ///
    /// Dữ liệu thật **luôn có 4 số**; quy tắc mở rộng cho 1–3 số:
    /// 1 ⇒ cả 4 cạnh; 2 ⇒ (ngang, dọc); 3 ⇒ (trái/phải, trên, dưới).
    pub fn from_csv(values: &[i32]) -> Self {
        match values {
            [all] => Self {
                left: *all,
                top: *all,
                right: *all,
                bottom: *all,
            },
            [horizontal, vertical] => Self {
                left: *horizontal,
                top: *vertical,
                right: *horizontal,
                bottom: *vertical,
            },
            [horizontal, top, bottom] => Self {
                left: *horizontal,
                top: *top,
                right: *horizontal,
                bottom: *bottom,
            },
            [left, top, right, bottom, ..] => Self {
                left: *left,
                top: *top,
                right: *right,
                bottom: *bottom,
            },
            [] => Self::ZERO,
        }
    }

    /// Tổng lề ngang.
    pub const fn horizontal(&self) -> i32 {
        self.left.saturating_add(self.right)
    }

    /// Tổng lề dọc.
    pub const fn vertical(&self) -> i32 {
        self.top.saturating_add(self.bottom)
    }
}

/// Cấu hình bố trí đọc từ thuộc tính của một widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutConfig {
    /// Chế độ bố trí con.
    pub mode: LayoutMode,
    /// Cờ `UseLayout` (đo được: **không** bật engine — chỉ ghi nhận).
    pub use_layout: bool,
    /// Hướng xếp của `Stack`.
    pub orientation: Orientation,
    /// Lề trong của container.
    pub padding: Edges,
    /// Canh lề ngang mặc định cho con.
    pub h_align: HAlign,
    /// Canh lề dọc mặc định cho con.
    pub v_align: VAlign,
    /// Con cuối lấp phần còn lại (`Dock`).
    pub last_child_fill: bool,
    /// Bật `AutoAglin` (chỉ áp dụng khi cha ở chế độ Absolute).
    pub auto_align: bool,
    /// `XAglinType` 0..3 (U10).
    pub x_aglin: Option<u8>,
    /// `YAglinType` 0..3 (U10).
    pub y_aglin: Option<u8>,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            mode: LayoutMode::Absolute,
            use_layout: false,
            orientation: Orientation::Vertical,
            padding: Edges::ZERO,
            h_align: HAlign::Stretch,
            v_align: VAlign::Stretch,
            last_child_fill: false,
            auto_align: false,
            x_aglin: None,
            y_aglin: None,
        }
    }
}

impl LayoutConfig {
    /// Đọc cấu hình từ thuộc tính layout của widget.
    pub fn from_props(props: &PropertyBag) -> Self {
        let mut config = Self {
            use_layout: props.get_bool("UseLayout").unwrap_or(false),
            last_child_fill: props.get_bool("LayOut_LastChildFill").unwrap_or(false),
            auto_align: props.get_bool("AutoAglin").unwrap_or(false),
            x_aglin: props
                .get_i32("XAglinType")
                .map(|value| value.clamp(0, 3) as u8),
            y_aglin: props
                .get_i32("YAglinType")
                .map(|value| value.clamp(0, 3) as u8),
            ..Self::default()
        };

        if let Some(text) = props.get_text("LayOut_Type") {
            config.mode = match text.trim().to_ascii_lowercase().as_str() {
                "dock" => LayoutMode::Dock,
                "stack" => LayoutMode::Stack,
                "canvas" => LayoutMode::Canvas,
                _ => LayoutMode::Absolute,
            };
        }

        if let Some(text) = props.get_text("LayOut_Orientation") {
            config.orientation = match text.trim().to_ascii_lowercase().as_str() {
                "horizontal" => Orientation::Horizontal,
                _ => Orientation::Vertical,
            };
        }

        if let Some(values) = props.get_csv("LayOut_Padding") {
            config.padding = Edges::from_csv(&values);
        }

        if let Some(text) = props.get_text("LayOut_HAlignment") {
            config.h_align = parse_h_align(text.trim());
        }
        if let Some(text) = props.get_text("LayOut_VAlignment") {
            config.v_align = parse_v_align(text.trim());
        }

        config
    }
}

fn parse_h_align(text: &str) -> HAlign {
    match text.to_ascii_lowercase().as_str() {
        "left" | "0" => HAlign::Left,
        "center" | "1" => HAlign::Center,
        "right" | "2" => HAlign::Right,
        _ => HAlign::Stretch,
    }
}

fn parse_v_align(text: &str) -> VAlign {
    match text.to_ascii_lowercase().as_str() {
        "top" | "0" => VAlign::Top,
        "center" | "1" => VAlign::Center,
        "bottom" | "2" => VAlign::Bottom,
        _ => VAlign::Stretch,
    }
}

fn parse_dock(text: &str) -> DockSide {
    match text.to_ascii_lowercase().as_str() {
        "left" => DockSide::Left,
        "right" => DockSide::Right,
        "bottom" => DockSide::Bottom,
        _ => DockSide::Top,
    }
}

/// Thống kê một lượt bố trí.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LayoutReport {
    /// Số widget được duyệt.
    pub nodes: usize,
    /// Số container có layout engine (có `LayOut_Type`).
    pub containers: usize,
    /// Số widget có toạ độ bị ghi đè theo độ phân giải.
    pub resolution_overrides: usize,
    /// Viewport đã dùng.
    pub viewport: LayoutViewport,
}

/// Chạy layout engine cho toàn cây rồi tính lại toạ độ tuyệt đối/clip.
pub fn apply_layout(tree: &mut UiTree, viewport: LayoutViewport) -> LayoutReport {
    tree.select_resolution_variants(viewport);
    let overrides = apply_resolution_overrides(tree, viewport.width);

    let stale: Vec<WidgetId> = tree
        .last_sizes()
        .keys()
        .copied()
        .filter(|id| tree.widget(*id).is_none())
        .collect();
    for id in stale {
        tree.forget_size(id);
    }

    let roots: Vec<WidgetId> = tree.roots().to_vec();
    for &root in &roots {
        let root_size = tree
            .widget(root)
            .map(|w| (w.local.width, w.local.height))
            .unwrap_or((viewport.width, viewport.height));
        measure_node(tree, root, root_size);
    }

    let mut report = LayoutReport {
        viewport,
        resolution_overrides: overrides,
        ..LayoutReport::default()
    };
    for root in roots {
        auto_align_widget(tree, root, viewport);
        layout_node(tree, root, &mut report);
    }

    tree.reflow();

    let sizes: Vec<(WidgetId, (i32, i32))> = tree
        .arena()
        .iter()
        .map(|widget| (widget.id, (widget.local.width, widget.local.height)))
        .collect();
    for (id, size) in sizes {
        tree.record_size(id, size);
    }
    tree.set_last_viewport(viewport);
    report
}

/// Pha 1 (Measure Pass): Tính kích thước mong muốn (`desired_size`) Bottom-Up.
///
/// Duyệt đệ quy từ lá lên gốc:
/// 1. Nếu widget có cờ `DATA_SECTION` (thuần cấu hình/dữ liệu cho Lua) -> trả về `(0, 0)`.
/// 2. Đo đệ quy các con trước: `measure_node(tree, child, inner_available)`.
/// 3. Tính `desired_size` theo `LayoutMode` của container (`Dock`, `Stack`, `Canvas`, `Absolute`):
///    - `Dock`: cộng dồn bề dày của các con Top/Bottom vào chiều cao, Left/Right vào chiều rộng.
///    - `Stack`: cộng dồn theo trục chính (Vertical/Horizontal), lấy max theo trục phụ.
///    - `Canvas`/`Absolute`: bao trùm toạ độ và kích thước các con (bounding box).
/// 4. Nếu widget chưa có kích thước (`local.width == 0` hoặc `local.height == 0`), cập nhật
///    từ `desired_size` (hoặc kế thừa từ `available` nếu là container ảo/layout chính dưới `[Main]`).
pub fn measure_node(tree: &mut UiTree, id: WidgetId, available: (i32, i32)) -> (i32, i32) {
    let Some(widget) = tree.widget(id) else {
        return (0, 0);
    };

    if widget.flags.contains(WidgetFlags::DATA_SECTION) {
        if let Some(w) = tree.widget_mut(id) {
            w.desired_size = (0, 0);
        }
        return (0, 0);
    }

    let config = LayoutConfig::from_props(&widget.props);
    let padding = config.padding;
    let inner_available = (
        available.0.saturating_sub(padding.horizontal()).max(0),
        available.1.saturating_sub(padding.vertical()).max(0),
    );

    let children: Vec<WidgetId> = tree.children(id).map(|c| c.id).collect();
    let mut measured_children: Vec<(WidgetId, (i32, i32))> = Vec::with_capacity(children.len());

    for child in children {
        let child_desired = measure_node(tree, child, inner_available);
        measured_children.push((child, child_desired));
    }

    let widget = tree.widget(id).unwrap();
    let mut desired = (widget.local.width, widget.local.height);
    let has_content_children = measured_children.iter().any(|&(child, _)| {
        tree.widget(child)
            .is_some_and(|cw| !cw.flags.contains(WidgetFlags::DATA_SECTION))
    });

    if !has_content_children {
        if desired.1 == 0 && widget.image_path().is_none() {
            if let Some(spec) = crate::widgets::text::text_spec(widget) {
                desired.1 = i32::from(spec.font) + spec.row_space.max(0);
            }
        }
        if matches!(
            widget.class,
            crate::layout::WndClass::Jigsaw
                | crate::layout::WndClass::Jigsaw2
                | crate::layout::WndClass::WndJigsawSingle
        ) && (desired.0 == 0 || desired.1 == 0)
        {
            let seg = widget
                .props
                .get_text("Segment")
                .and_then(|t| crate::widgets::jigsaw::parse_segment(&t));
            let ax = widget.props.get_i32("AnchorX").unwrap_or(0).max(0);
            let ay = widget.props.get_i32("AnchorY").unwrap_or(0).max(0);
            let (fallback_w, fallback_h) = match seg {
                Some(s) => (s.width, s.height),
                None => (ax.saturating_mul(2), ay.saturating_mul(2)),
            };
            if desired.0 == 0 && fallback_w > 0 {
                desired.0 = fallback_w;
            }
            if desired.1 == 0 && fallback_h > 0 {
                desired.1 = fallback_h;
            }
        }
    }

    match config.mode {
        LayoutMode::Stack => {
            let vertical = config.orientation == Orientation::Vertical;
            let mut main_sum = 0i32;
            let mut cross_max = 0i32;

            for &(child, sz) in &measured_children {
                let Some(cw) = tree.widget(child) else {
                    continue;
                };
                if cw.flags.contains(WidgetFlags::DATA_SECTION) {
                    continue;
                }
                let margin = margin_of(cw);
                if vertical {
                    let h = sz.1.saturating_add(margin.vertical());
                    let w = sz.0.saturating_add(margin.horizontal());
                    main_sum = main_sum.saturating_add(h);
                    cross_max = cross_max.max(w);
                } else {
                    let w = sz.0.saturating_add(margin.horizontal());
                    let h = sz.1.saturating_add(margin.vertical());
                    main_sum = main_sum.saturating_add(w);
                    cross_max = cross_max.max(h);
                }
            }

            if vertical {
                let w = cross_max.saturating_add(padding.horizontal());
                let h = main_sum.saturating_add(padding.vertical());
                desired.0 = desired.0.max(w);
                desired.1 = desired.1.max(h);
            } else {
                let w = main_sum.saturating_add(padding.horizontal());
                let h = cross_max.saturating_add(padding.vertical());
                desired.0 = desired.0.max(w);
                desired.1 = desired.1.max(h);
            }
        }
        LayoutMode::Dock => {
            let mut dock_w = 0i32;
            let mut dock_h = 0i32;

            for &(child, sz) in &measured_children {
                let Some(cw) = tree.widget(child) else {
                    continue;
                };
                if cw.flags.contains(WidgetFlags::DATA_SECTION) {
                    continue;
                }
                let margin = margin_of(cw);
                let side = dock_of(cw);
                match side {
                    DockSide::Top | DockSide::Bottom => {
                        let h = sz.1.saturating_add(margin.vertical());
                        let w = sz.0.saturating_add(margin.horizontal());
                        dock_h = dock_h.saturating_add(h);
                        dock_w = dock_w.max(w);
                    }
                    DockSide::Left | DockSide::Right => {
                        let w = sz.0.saturating_add(margin.horizontal());
                        let h = sz.1.saturating_add(margin.vertical());
                        dock_w = dock_w.saturating_add(w);
                        dock_h = dock_h.max(h);
                    }
                }
            }

            let w = dock_w.saturating_add(padding.horizontal());
            let h = dock_h.saturating_add(padding.vertical());
            desired.0 = desired.0.max(w);
            desired.1 = desired.1.max(h);
        }
        LayoutMode::Canvas | LayoutMode::Absolute => {
            let mut max_right = 0i32;
            let mut max_bottom = 0i32;

            for &(child, sz) in &measured_children {
                let Some(cw) = tree.widget(child) else {
                    continue;
                };
                if cw.flags.contains(WidgetFlags::DATA_SECTION) {
                    continue;
                }
                let margin = margin_of(cw);
                let right = cw.local.x.saturating_add(sz.0).saturating_add(margin.right);
                let bottom = cw
                    .local
                    .y
                    .saturating_add(sz.1)
                    .saturating_add(margin.bottom);
                max_right = max_right.max(right);
                max_bottom = max_bottom.max(bottom);
            }

            let w = max_right.saturating_add(padding.horizontal());
            let h = max_bottom.saturating_add(padding.vertical());
            desired.0 = desired.0.max(w);
            desired.1 = desired.1.max(h);
        }
    }

    // Nếu container chưa có width/height rõ ràng trong INI nhưng có available hoặc desired
    if let Some(w) = tree.widget_mut(id) {
        let name_str = w.name.as_ref();
        let is_layout_container =
            name_str.starts_with("Layout_") || name_str.ends_with("_wndLayOut");

        if w.local.width == 0 && desired.0 > 0 {
            w.local.width = desired.0;
        } else if w.local.width == 0 && is_layout_container {
            w.local.width = available.0;
            desired.0 = desired.0.max(available.0);
        }

        if w.local.height == 0 && desired.1 > 0 {
            w.local.height = desired.1;
        } else if w.local.height == 0 && is_layout_container {
            w.local.height = available.1;
            desired.1 = desired.1.max(available.1);
        }

        w.desired_size = desired;
    }

    desired
}

fn layout_node(tree: &mut UiTree, id: WidgetId, report: &mut LayoutReport) {
    report.nodes += 1;
    let Some(widget) = tree.widget(id) else {
        return;
    };
    let config = LayoutConfig::from_props(&widget.props);
    let size = (widget.local.width, widget.local.height);

    // `FollowSize`: con co giãn theo tỉ lệ thay đổi kích thước của cha.
    if let Some(&(old_w, old_h)) = tree.last_sizes().get(&id) {
        if (old_w, old_h) != size && old_w > 0 && old_h > 0 {
            apply_follow_size(tree, id, (old_w, old_h), size);
        }
    }

    let size = tree
        .widget(id)
        .map(|widget| (widget.local.width, widget.local.height))
        .unwrap_or(size);

    match config.mode {
        LayoutMode::Absolute => apply_auto_align_children(tree, id, report.viewport),
        _ => {
            layout_children(tree, id, &config, size);
            report.containers += 1;
        }
    }

    let children: Vec<WidgetId> = tree.children(id).map(|child| child.id).collect();
    for child in children {
        layout_node(tree, child, report);
    }
}

fn apply_follow_size(tree: &mut UiTree, parent: WidgetId, old: (i32, i32), new: (i32, i32)) {
    let children: Vec<WidgetId> = tree.children(parent).map(|child| child.id).collect();
    for child in children {
        let Some(widget) = tree.widget(child) else {
            continue;
        };
        if !widget.flags.contains(WidgetFlags::FOLLOW_SIZE) {
            continue;
        }
        let mut rect = widget.local;
        if old.0 > 0 {
            rect.width = scale_axis(rect.width, new.0, old.0);
        }
        if old.1 > 0 {
            rect.height = scale_axis(rect.height, new.1, old.1);
        }
        if let Some(widget) = tree.widget_mut(child) {
            widget.local.width = rect.width;
            widget.local.height = rect.height;
        }
    }
}

fn scale_axis(value: i32, new_parent: i32, old_parent: i32) -> i32 {
    let scaled = (value as i64 * new_parent as i64) / old_parent as i64;
    scaled.clamp(0, i32::MAX as i64) as i32
}

fn layout_children(tree: &mut UiTree, parent: WidgetId, config: &LayoutConfig, size: (i32, i32)) {
    let content = RectI::new(0, 0, size.0, size.1).deflate(
        config.padding.left,
        config.padding.top,
        config.padding.right,
        config.padding.bottom,
    );
    let children: Vec<WidgetId> = tree.children(parent).map(|child| child.id).collect();
    if children.is_empty() {
        return;
    }
    match config.mode {
        LayoutMode::Dock => dock_children(tree, &children, config, content),
        LayoutMode::Stack => stack_children(tree, &children, config, content),
        LayoutMode::Canvas => canvas_children(tree, &children, config, content),
        LayoutMode::Absolute => {}
    }
}

/// Arranges children inside a `LayOut_Type=Dock` container after the bottom-up Measure pass.
fn dock_children(tree: &mut UiTree, children: &[WidgetId], config: &LayoutConfig, content: RectI) {
    let mut remaining = content;

    // Lọc bỏ các Data Section khỏi danh sách con tham gia layout Dock.
    let valid_children: Vec<WidgetId> = children
        .iter()
        .copied()
        .filter(|&child| {
            tree.widget(child)
                .map(|w| !w.flags.contains(WidgetFlags::DATA_SECTION))
                .unwrap_or(false)
        })
        .collect();

    let count = valid_children.len();
    for (index, &child) in valid_children.iter().enumerate() {
        let Some(widget) = tree.widget(child) else {
            continue;
        };
        let margin = margin_of(widget);
        let h_align = child_h_align(widget, config);
        let v_align = child_v_align(widget, config);

        // Kích thước mong muốn từ Measure Pass nếu local chưa xác định
        let mut child_size = (
            if widget.local.width > 0 {
                widget.local.width
            } else {
                widget.desired_size.0
            },
            if widget.local.height > 0 {
                widget.local.height
            } else {
                widget.desired_size.1
            },
        );

        let fill = config.last_child_fill && index + 1 == count;

        let slot = if fill {
            if child_size.0 == 0 {
                child_size.0 = remaining.width.saturating_sub(margin.horizontal()).max(0);
            }
            if child_size.1 == 0 {
                child_size.1 = remaining.height.saturating_sub(margin.vertical()).max(0);
            }
            remaining
        } else {
            let side = dock_of(widget);
            match side {
                DockSide::Top => {
                    let height = (child_size.1 + margin.vertical())
                        .min(remaining.height)
                        .max(0);
                    let slot = RectI::new(remaining.x, remaining.y, remaining.width, height);
                    remaining = RectI::new(
                        remaining.x,
                        remaining.y.saturating_add(height),
                        remaining.width,
                        remaining.height.saturating_sub(height),
                    );
                    slot
                }
                DockSide::Bottom => {
                    let height = (child_size.1 + margin.vertical())
                        .min(remaining.height)
                        .max(0);
                    let slot = RectI::new(
                        remaining.x,
                        remaining.bottom().saturating_sub(height),
                        remaining.width,
                        height,
                    );
                    remaining = RectI::new(
                        remaining.x,
                        remaining.y,
                        remaining.width,
                        remaining.height.saturating_sub(height),
                    );
                    slot
                }
                DockSide::Left => {
                    let width = (child_size.0 + margin.horizontal())
                        .min(remaining.width)
                        .max(0);
                    let slot = RectI::new(remaining.x, remaining.y, width, remaining.height);
                    remaining = RectI::new(
                        remaining.x.saturating_add(width),
                        remaining.y,
                        remaining.width.saturating_sub(width),
                        remaining.height,
                    );
                    slot
                }
                DockSide::Right => {
                    let width = (child_size.0 + margin.horizontal())
                        .min(remaining.width)
                        .max(0);
                    let slot = RectI::new(
                        remaining.right().saturating_sub(width),
                        remaining.y,
                        width,
                        remaining.height,
                    );
                    remaining = RectI::new(
                        remaining.x,
                        remaining.y,
                        remaining.width.saturating_sub(width),
                        remaining.height,
                    );
                    slot
                }
            }
        };

        let rect = place_in_slot(child_size, slot, h_align, v_align, margin);
        if let Some(widget) = tree.widget_mut(child) {
            widget.local = rect;
        }
    }
}

fn stack_children(tree: &mut UiTree, children: &[WidgetId], config: &LayoutConfig, content: RectI) {
    let vertical = config.orientation == Orientation::Vertical;
    let mut cursor = if vertical { content.y } else { content.x };

    let valid_children: Vec<WidgetId> = children
        .iter()
        .copied()
        .filter(|&child| {
            tree.widget(child)
                .map(|w| !w.flags.contains(WidgetFlags::DATA_SECTION))
                .unwrap_or(false)
        })
        .collect();

    for child in valid_children {
        let Some(widget) = tree.widget(child) else {
            continue;
        };
        let margin = margin_of(widget);
        let child_size = (
            if widget.local.width > 0 {
                widget.local.width
            } else {
                widget.desired_size.0
            },
            if widget.local.height > 0 {
                widget.local.height
            } else {
                widget.desired_size.1
            },
        );

        let slot = if vertical {
            let main = child_size.1.saturating_add(margin.vertical()).max(0);
            RectI::new(content.x, cursor, content.width, main)
        } else {
            let main = child_size.0.saturating_add(margin.horizontal()).max(0);
            RectI::new(cursor, content.y, main, content.height)
        };

        let rect = if vertical {
            place_in_slot(
                child_size,
                slot,
                child_h_align(widget, config),
                VAlign::Top,
                margin,
            )
        } else {
            place_in_slot(
                child_size,
                slot,
                HAlign::Left,
                child_v_align(widget, config),
                margin,
            )
        };
        if let Some(widget) = tree.widget_mut(child) {
            widget.local = rect;
        }
        cursor = if vertical {
            cursor.saturating_add(slot.height)
        } else {
            cursor.saturating_add(slot.width)
        };
    }
}

fn canvas_children(
    tree: &mut UiTree,
    children: &[WidgetId],
    config: &LayoutConfig,
    content: RectI,
) {
    for &child in children {
        let Some(widget) = tree.widget(child) else {
            continue;
        };
        let margin = margin_of(widget);
        let mut rect = widget.local;
        rect.x = content.x.saturating_add(rect.x).saturating_add(margin.left);
        rect.y = content.y.saturating_add(rect.y).saturating_add(margin.top);

        // Canvas chỉ canh lề khi khoá được khai báo tường minh.
        if widget.props.contains("LayOut_HAlignment") {
            let align = child_h_align(widget, config);
            rect = align_horizontal(rect, content, align, margin);
        }
        if widget.props.contains("LayOut_VAlignment") {
            let align = child_v_align(widget, config);
            rect = align_vertical(rect, content, align, margin);
        }
        if let Some(widget) = tree.widget_mut(child) {
            widget.local = rect;
        }
    }
}

const DEFAULT_AUTO_ALIGN_TYPE: u8 = 2;

/// Legacy `KWndWindow::AutoAlignAxis` (`0x00639f90`); scale is continuous `current / base`.
fn auto_align_axis(coord: i32, size: i32, kind: u8, base: i32, current: i32) -> i32 {
    match kind {
        1 => coord + (current - base),
        2 => {
            ((f64::from(coord) + f64::from(size) / 2.0) * f64::from(current) / f64::from(base)
                - f64::from(size) / 2.0) as i32
        }
        3 => coord + (current - base) / 2,
        _ => coord,
    }
}

/// Recomputes `local.x/y` from authored props so repeated resizes never accumulate (evidence §1.3).
fn auto_align_widget(tree: &mut UiTree, id: WidgetId, viewport: LayoutViewport) {
    let Some(widget) = tree.widget(id) else {
        return;
    };
    let config = LayoutConfig::from_props(&widget.props);
    if !config.auto_align {
        return;
    }
    let exact = tree.exact_width_overrides;
    let axis = |name: &str, kind: Option<u8>, size: i32, base: i32, current: i32| {
        let sized = if exact {
            exact_width_value(&widget.props, name, viewport.width)
        } else {
            pick_resolution_value(&widget.props, name, viewport.width)
        };
        let authored = sized
            .or_else(|| widget.props.get_i32(name))
            .unwrap_or_default();
        auto_align_axis(
            authored,
            size,
            kind.unwrap_or(DEFAULT_AUTO_ALIGN_TYPE),
            base,
            current,
        )
    };
    let local = widget.local;
    let mut x = axis("Left", config.x_aglin, local.width, 800, viewport.width);
    let mut y = axis("Top", config.y_aglin, local.height, 600, viewport.height);
    if let Some(variant) = tree
        .position_variant
        .and_then(|s| widget.resolution_variants[s].as_ref())
    {
        x = variant.get_i32("Left").unwrap_or(x);
        y = variant.get_i32("Top").unwrap_or(y);
    }
    if let Some(widget) = tree.widget_mut(id) {
        widget.local.x = x;
        widget.local.y = y;
    }
}

fn apply_auto_align_children(tree: &mut UiTree, parent: WidgetId, viewport: LayoutViewport) {
    let children: Vec<WidgetId> = tree.children(parent).map(|c| c.id).collect();
    for child in children {
        auto_align_widget(tree, child, viewport);
    }
}

/// Ghi đè toạ độ theo độ phân giải; trả về số widget bị ghi đè.
pub fn apply_resolution_overrides(tree: &mut UiTree, viewport_width: i32) -> usize {
    let mut updates: Vec<(WidgetId, Option<i32>, Option<i32>)> = Vec::new();
    for widget in tree.arena().iter() {
        let variant = tree
            .position_variant
            .and_then(|slot| widget.resolution_variants[slot].as_ref());
        let position = |axis| {
            variant
                .and_then(|variant| variant.get_i32(axis))
                .or_else(|| {
                    if tree.exact_width_overrides {
                        exact_width_value(&widget.props, axis, viewport_width).or_else(|| {
                            let previous = tree.last_viewport()?.width;
                            exact_width_value(&widget.props, axis, previous)?;
                            Some(widget.props.get_i32(axis).unwrap_or_default())
                        })
                    } else {
                        pick_resolution_value(&widget.props, axis, viewport_width)
                    }
                })
        };
        let x = position("Left");
        let y = position("Top");
        if x.is_some() || y.is_some() {
            updates.push((widget.id, x, y));
        }
    }
    let count = updates.len();
    for (id, x, y) in updates {
        if let Some(widget) = tree.widget_mut(id) {
            if let Some(x) = x {
                widget.local.x = x;
            }
            if let Some(y) = y {
                widget.local.y = y;
            }
        }
    }
    count
}

fn exact_width_value(props: &PropertyBag, axis: &str, width: i32) -> Option<i32> {
    match width {
        1024 | 1280 | 1920 => props.get_i32(&format!("{axis}_{width}")),
        _ => None,
    }
}

fn pick_resolution_value(props: &PropertyBag, base: &str, viewport_width: i32) -> Option<i32> {
    let sets: [(i32, &str); 3] = [(1920, "1920"), (1280, "1280"), (1024, "1024")];
    let mut below: Option<(i32, i32)> = None;
    let mut above: Option<(i32, i32)> = None;
    for (resolution, suffix) in sets {
        let key = format!("{base}_{suffix}");
        let Some(value) = props.get_i32(&key) else {
            continue;
        };
        if resolution <= viewport_width {
            if below.is_none_or(|(best, _)| resolution > best) {
                below = Some((resolution, value));
            }
        } else if above.is_none_or(|(best, _)| resolution < best) {
            above = Some((resolution, value));
        }
    }
    below.or(above).map(|(_, value)| value)
}

fn margin_of(widget: &crate::tree::Widget) -> Edges {
    widget
        .props
        .get_csv("LayOut_Margin")
        .map(|values| Edges::from_csv(&values))
        .unwrap_or(Edges::ZERO)
}

fn dock_of(widget: &crate::tree::Widget) -> DockSide {
    widget
        .props
        .get_text("LayOut_Dock")
        .or_else(|| widget.props.get_text("LayOut"))
        .map(|text| parse_dock(text.trim()))
        .unwrap_or(DockSide::Top)
}

fn child_h_align(widget: &crate::tree::Widget, config: &LayoutConfig) -> HAlign {
    widget
        .props
        .get_text("LayOut_HAlignment")
        .map(|text| parse_h_align(text.trim()))
        .unwrap_or(config.h_align)
}

fn child_v_align(widget: &crate::tree::Widget, config: &LayoutConfig) -> VAlign {
    widget
        .props
        .get_text("LayOut_VAlignment")
        .map(|text| parse_v_align(text.trim()))
        .unwrap_or(config.v_align)
}

fn place_in_slot(size: (i32, i32), slot: RectI, h: HAlign, v: VAlign, margin: Edges) -> RectI {
    let available_w = slot.width.saturating_sub(margin.horizontal()).max(0);
    let available_h = slot.height.saturating_sub(margin.vertical()).max(0);
    let width = match h {
        HAlign::Stretch => available_w,
        _ => size.0.min(available_w).max(0),
    };
    let height = match v {
        VAlign::Stretch => available_h,
        _ => size.1.min(available_h).max(0),
    };
    let x = slot.x.saturating_add(margin.left).saturating_add(match h {
        HAlign::Left | HAlign::Stretch => 0,
        HAlign::Center => (available_w - width) / 2,
        HAlign::Right => available_w - width,
    });
    let y = slot.y.saturating_add(margin.top).saturating_add(match v {
        VAlign::Top | VAlign::Stretch => 0,
        VAlign::Center => (available_h - height) / 2,
        VAlign::Bottom => available_h - height,
    });
    RectI::new(x, y, width, height)
}

fn align_horizontal(rect: RectI, content: RectI, align: HAlign, margin: Edges) -> RectI {
    let available = content.width.saturating_sub(margin.horizontal()).max(0);
    let width = match align {
        HAlign::Stretch => available,
        _ => rect.width.min(available).max(0),
    };
    let x = content
        .x
        .saturating_add(margin.left)
        .saturating_add(match align {
            HAlign::Left | HAlign::Stretch => 0,
            HAlign::Center => (available - width) / 2,
            HAlign::Right => available - width,
        });
    RectI::new(x, rect.y, width, rect.height)
}

fn align_vertical(rect: RectI, content: RectI, align: VAlign, margin: Edges) -> RectI {
    let available = content.height.saturating_sub(margin.vertical()).max(0);
    let height = match align {
        VAlign::Stretch => available,
        _ => rect.height.min(available).max(0),
    };
    let y = content
        .y
        .saturating_add(margin.top)
        .saturating_add(match align {
            VAlign::Top | VAlign::Stretch => 0,
            VAlign::Center => (available - height) / 2,
            VAlign::Bottom => available - height,
        });
    RectI::new(rect.x, y, rect.width, height)
}

/// Bảng kích thước đã dùng ở lượt layout trước (phục vụ `FollowSize`).
pub type SizeMap = HashMap<WidgetId, (i32, i32)>;

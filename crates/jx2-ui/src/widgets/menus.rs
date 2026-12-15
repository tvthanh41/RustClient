//! Menu, dropdown, and tree list widgets:
//! `WndDropDownList`, `WndPopupButtonMenu` / `WndPopupButtonList`, and
//! `WndTreeList` / `WndScrollTreeList` / `WndTreeItem`.

use crate::geometry::{PointI, RectI};
use crate::layout::WndClass;
use crate::tree::Widget;
use crate::widgets::list::ListRow;
use crate::widgets::scroll::{ScrollAxis, ScrollModel};

// ---------------------------------------------------------------------------
// WndDropDownList
// ---------------------------------------------------------------------------

/// Styling properties for `WndDropDownList`.
#[derive(Debug, Clone, PartialEq)]
pub struct DropDownListSpec {
    pub font: u16,
    pub color: [u8; 3],
    pub sel_color: [u8; 3],
    pub sel_bg: Option<[u8; 3]>,
    pub bg_color: [u8; 4],
    pub border: Option<[u8; 3]>,
    pub row_height: i32,
}

impl Default for DropDownListSpec {
    fn default() -> Self {
        Self {
            font: 12,
            color: [255, 255, 255],
            sel_color: [255, 255, 0],
            sel_bg: Some([40, 70, 110]),
            bg_color: [20, 24, 34, 235],
            border: None,
            row_height: 18,
        }
    }
}

/// Reads [`DropDownListSpec`] when `widget.class` is `WndDropDownList`.
pub fn drop_down_list_spec(widget: &Widget) -> Option<DropDownListSpec> {
    if !matches!(widget.class, WndClass::WndDropDownList) {
        return None;
    }
    let font = widget
        .props
        .get_i32("Font")
        .map(|v| v.clamp(1, 200) as u16)
        .unwrap_or(12);
    let row_space = widget.props.get_i32("RowSpace").unwrap_or(4).max(0);
    Some(DropDownListSpec {
        font,
        color: widget.props.get_color("Color").unwrap_or([255, 255, 255]),
        sel_color: widget.props.get_color("SelColor").unwrap_or([255, 255, 0]),
        sel_bg: widget
            .props
            .get_color("SelItemBgColor")
            .or(Some([40, 70, 110])),
        bg_color: [20, 24, 34, 235],
        border: widget.props.get_color("BorderColor"),
        row_height: i32::from(font) + row_space,
    })
}

/// Runtime state for `WndDropDownList`.
#[derive(Debug, Clone, PartialEq)]
pub struct DropDownListModel {
    pub spec: DropDownListSpec,
    pub items: Vec<String>,
    pub selected: Option<usize>,
    pub expanded: bool,
}

impl DropDownListModel {
    /// Creates a dropdown model with an optional initial selection at index `0` when non-empty.
    pub fn new(spec: DropDownListSpec, items: Vec<String>) -> Self {
        let selected = (!items.is_empty()).then_some(0);
        Self {
            spec,
            items,
            selected,
            expanded: false,
        }
    }

    /// Currently selected label, if any.
    pub fn selected_text(&self) -> Option<&str> {
        self.selected
            .and_then(|idx| self.items.get(idx))
            .map(String::as_str)
    }

    /// Toggles dropdown popup visibility.
    pub fn toggle(&mut self) {
        self.expanded = !self.expanded;
    }

    /// Selects item `index` (clamped) and collapses the popup.
    pub fn select(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        self.selected = Some(index);
        self.expanded = false;
        true
    }

    /// Bounding box of the expanded popup list directly below `header`.
    pub fn popup_rect(&self, header: RectI) -> RectI {
        if !self.expanded || self.items.is_empty() || header.width <= 0 {
            return RectI::new(header.x, header.bottom(), 0, 0);
        }
        let row_h = self.spec.row_height.max(1);
        RectI::new(
            header.x,
            header.bottom(),
            header.width,
            (self.items.len() as i32) * row_h,
        )
    }

    /// Hit-tests the expanded popup list and selects the clicked row if inside.
    pub fn select_at(&mut self, header: RectI, pos: PointI) -> Option<usize> {
        if !self.expanded || self.items.is_empty() {
            return None;
        }
        let popup = self.popup_rect(header);
        if !popup.contains(pos) {
            return None;
        }
        let row_h = self.spec.row_height.max(1);
        let idx = ((pos.y - popup.y) / row_h) as usize;
        if self.select(idx) {
            Some(idx)
        } else {
            None
        }
    }
}

// ---------------------------------------------------------------------------
// WndPopupButtonMenu / WndPopupButtonList
// ---------------------------------------------------------------------------

/// Styling properties for `WndPopupButtonMenu` / `WndPopupButtonList`.
#[derive(Debug, Clone, PartialEq)]
pub struct PopupButtonMenuSpec {
    pub font: u16,
    pub color: [u8; 3],
    pub hover_color: [u8; 3],
    pub disabled_color: [u8; 3],
    pub bg_color: [u8; 4],
    pub border_color: [u8; 4],
    pub text_border: Option<[u8; 3]>,
    pub item_height: i32,
}

impl Default for PopupButtonMenuSpec {
    fn default() -> Self {
        Self {
            font: 12,
            color: [255, 255, 255],
            hover_color: [255, 255, 0],
            disabled_color: [128, 128, 128],
            bg_color: [18, 22, 30, 235],
            border_color: [130, 140, 160, 255],
            text_border: None,
            item_height: 20,
        }
    }
}

/// Reads [`PopupButtonMenuSpec`] when `widget.class` is `WndPopupButtonMenu` or `WndPopupButtonList`.
pub fn popup_button_menu_spec(widget: &Widget) -> Option<PopupButtonMenuSpec> {
    if !matches!(
        widget.class,
        WndClass::WndPopupButtonMenu | WndClass::WndPopupButtonList
    ) {
        return None;
    }
    let font = widget
        .props
        .get_i32("Font")
        .map(|v| v.clamp(1, 200) as u16)
        .unwrap_or(12);
    let row_space = widget.props.get_i32("RowSpace").unwrap_or(6).max(0);
    Some(PopupButtonMenuSpec {
        font,
        color: widget.props.get_color("Color").unwrap_or([255, 255, 255]),
        hover_color: widget.props.get_color("OverColor").unwrap_or([255, 255, 0]),
        disabled_color: widget
            .props
            .get_color("DisableColor")
            .unwrap_or([128, 128, 128]),
        bg_color: [18, 22, 30, 235],
        border_color: [130, 140, 160, 255],
        text_border: widget.props.get_color("BorderColor"),
        item_height: i32::from(font) + row_space,
    })
}

/// A single entry in a popup button menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopupMenuItem {
    pub label: String,
    pub enabled: bool,
    pub action: Option<String>,
}

impl PopupMenuItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            enabled: true,
            action: None,
        }
    }

    pub fn with_action(mut self, action: impl Into<String>) -> Self {
        self.action = Some(action.into());
        self
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// Runtime state for `WndPopupButtonMenu` / `WndPopupButtonList`.
#[derive(Debug, Clone, PartialEq)]
pub struct PopupButtonMenuModel {
    pub spec: PopupButtonMenuSpec,
    pub items: Vec<PopupMenuItem>,
    pub hovered: Option<usize>,
    pub open: bool,
}

impl PopupButtonMenuModel {
    /// Creates an open popup menu model.
    pub fn new(spec: PopupButtonMenuSpec, items: Vec<PopupMenuItem>) -> Self {
        Self {
            spec,
            items,
            hovered: None,
            open: true,
        }
    }

    /// Rectangle of item `index` within `bounds`.
    pub fn item_rect(&self, bounds: RectI, index: usize) -> RectI {
        let h = self.spec.item_height.max(1);
        RectI::new(bounds.x, bounds.y + (index as i32) * h, bounds.width, h)
    }

    /// Bounding rectangle covering all menu items.
    pub fn menu_rect(&self, bounds: RectI) -> RectI {
        if !self.open || self.items.is_empty() || bounds.width <= 0 {
            return RectI::new(bounds.x, bounds.y, 0, 0);
        }
        let h = self.spec.item_height.max(1);
        RectI::new(
            bounds.x,
            bounds.y,
            bounds.width,
            (self.items.len() as i32) * h,
        )
    }

    /// Hit-tests item index at `pos` inside `bounds`.
    pub fn hit_test(&self, bounds: RectI, pos: PointI) -> Option<usize> {
        let rect = self.menu_rect(bounds);
        if !rect.contains(pos) {
            return None;
        }
        let h = self.spec.item_height.max(1);
        let idx = ((pos.y - rect.y) / h) as usize;
        (idx < self.items.len()).then_some(idx)
    }
}

// ---------------------------------------------------------------------------
// WndTreeList / WndScrollTreeList / WndTreeItem
// ---------------------------------------------------------------------------

/// Styling properties for `WndTreeList` / `WndScrollTreeList` / `WndTreeItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeListSpec {
    pub font: u16,
    pub color: [u8; 3],
    pub sel_color: [u8; 3],
    pub sel_item_bg: Option<[u8; 3]>,
    pub border: Option<[u8; 3]>,
    pub indent_px: i32,
    pub row_height: i32,
}

impl Default for TreeListSpec {
    fn default() -> Self {
        Self {
            font: 12,
            color: [255, 255, 255],
            sel_color: [255, 255, 0],
            sel_item_bg: None,
            border: None,
            indent_px: 14,
            row_height: 16,
        }
    }
}

/// Reads [`TreeListSpec`] for `WndTreeList`, `WndScrollTreeList`, or `WndTreeItem`.
pub fn tree_list_spec(widget: &Widget) -> Option<TreeListSpec> {
    if !matches!(
        widget.class,
        WndClass::WndTreeList | WndClass::WndScrollTreeList | WndClass::WndTreeItem
    ) {
        return None;
    }
    let font = widget
        .props
        .get_i32("Font")
        .map(|v| v.clamp(1, 200) as u16)
        .unwrap_or(12);
    let row_space = widget.props.get_i32("RowSpace").unwrap_or(2).max(0);
    Some(TreeListSpec {
        font,
        color: widget.props.get_color("Color").unwrap_or([255, 255, 255]),
        sel_color: widget.props.get_color("SelColor").unwrap_or([255, 255, 0]),
        sel_item_bg: widget.props.get_color("SelItemBgColor"),
        border: widget.props.get_color("BorderColor"),
        indent_px: widget.props.get_i32("Indent").unwrap_or(14).max(0),
        row_height: i32::from(font) + row_space,
    })
}

/// Pre-order node in a [`TreeListModel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode {
    pub id: u32,
    pub label: String,
    pub depth: usize,
    pub expanded: bool,
    pub has_children: bool,
}

impl TreeNode {
    pub fn new(id: u32, label: impl Into<String>, depth: usize) -> Self {
        Self {
            id,
            label: label.into(),
            depth,
            expanded: true,
            has_children: false,
        }
    }

    pub fn with_children(mut self, has_children: bool, expanded: bool) -> Self {
        self.has_children = has_children;
        self.expanded = expanded;
        self
    }
}

/// Runtime state for `WndTreeList` / `WndScrollTreeList`.
#[derive(Debug, Clone)]
pub struct TreeListModel {
    pub spec: TreeListSpec,
    pub nodes: Vec<TreeNode>,
    pub selected: Option<usize>,
    pub scroll: ScrollModel,
}

impl TreeListModel {
    /// Creates a tree list model with viewport height `height` px.
    pub fn new(spec: TreeListSpec, nodes: Vec<TreeNode>, height: i32) -> Self {
        let row_h = spec.row_height.max(1);
        let page = (height / row_h).max(1);
        let visible_count = count_visible(&nodes) as i32;
        let mut scroll = ScrollModel::new(
            0,
            visible_count,
            page,
            (0, height.max(1)),
            ScrollAxis::Vertical,
        );
        scroll.clamp_pos();
        Self {
            spec,
            nodes,
            selected: None,
            scroll,
        }
    }

    /// Indices of nodes currently visible (respecting collapsed ancestors).
    pub fn visible_indices(&self) -> Vec<usize> {
        let mut out = Vec::with_capacity(self.nodes.len());
        let mut collapsed_depth: Option<usize> = None;
        for (idx, node) in self.nodes.iter().enumerate() {
            if let Some(cd) = collapsed_depth {
                if node.depth > cd {
                    continue;
                }
                collapsed_depth = None;
            }
            out.push(idx);
            if node.has_children && !node.expanded {
                collapsed_depth = Some(node.depth);
            }
        }
        out
    }

    /// Toggles expansion on node `index` (if `has_children`) and refreshes scroll range.
    pub fn toggle_expand(&mut self, index: usize, height: i32) -> bool {
        let Some(node) = self.nodes.get_mut(index) else {
            return false;
        };
        if !node.has_children {
            return false;
        }
        node.expanded = !node.expanded;
        let visible_count = count_visible(&self.nodes) as i32;
        let row_h = self.spec.row_height.max(1);
        self.scroll.max = visible_count;
        self.scroll.page = (height / row_h).max(1);
        self.scroll.clamp_pos();
        true
    }

    /// Selects node `index`.
    pub fn select(&mut self, index: usize) -> bool {
        if index >= self.nodes.len() {
            return false;
        }
        self.selected = Some(index);
        true
    }

    /// Builds virtualized [`ListRow`] entries inside `rect`.
    pub fn visible_rows(&self, rect: RectI) -> Vec<ListRow> {
        let row_h = self.spec.row_height.max(1);
        let visible = self.visible_indices();
        let first = self.scroll.pos.max(0) as usize;
        let max_rows = (rect.height / row_h).max(1) as usize + 1;
        let mut rows = Vec::new();
        for (offset, &node_idx) in visible.iter().skip(first).take(max_rows).enumerate() {
            let y = rect.y + (offset as i32) * row_h;
            if y >= rect.y + rect.height {
                break;
            }
            let node = &self.nodes[node_idx];
            let indent = (node.depth as i32 * self.spec.indent_px).min(rect.width.max(0));
            let selected = self.selected == Some(node_idx);
            let prefix = if node.has_children {
                if node.expanded {
                    "- "
                } else {
                    "+ "
                }
            } else {
                ""
            };
            rows.push(ListRow {
                index: node_idx,
                text: format!("{prefix}{}", node.label),
                rect: RectI::new(rect.x + indent, y, (rect.width - indent).max(1), row_h),
                color: if selected {
                    self.spec.sel_color
                } else {
                    self.spec.color
                },
                border: self.spec.border,
                background: if selected {
                    self.spec.sel_item_bg
                } else {
                    None
                },
            });
        }
        rows
    }
}

fn count_visible(nodes: &[TreeNode]) -> usize {
    let mut count = 0usize;
    let mut collapsed_depth: Option<usize> = None;
    for node in nodes {
        if let Some(cd) = collapsed_depth {
            if node.depth > cd {
                continue;
            }
            collapsed_depth = None;
        }
        count += 1;
        if node.has_children && !node.expanded {
            collapsed_depth = Some(node.depth);
        }
    }
    count
}

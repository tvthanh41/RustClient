use std::sync::Arc;

use jx2_app::{EquipShopView, ShopError, SHOP_MAX_BUY_COUNT};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI,
    UiTextCmd, WidgetFlags, WidgetId, WndClass,
};

use crate::host::ui_helpers::{
    ensure_button_idle_frame, set_text_prop, set_widget_visible, widget_hit,
};
use crate::minimap::{reparent_unlinked_to_root, set_widget_button, strip_missing_sprites};
use crate::role_select::{panel_clip_rect, prepend_panel_background};

/// Legacy `KUiEquipShop` INI hash (`\ui\第三版\黑店.ini`, `ui.pak`).
pub const LEGACY_EQUIP_SHOP_HASH: u32 = 0x6d50_8f6f;

/// Headless fallback layout hash when `ui.pak` is not loaded.
pub const EQUIP_SHOP_PANEL_HASH: u32 = 0x4A58_352B;

pub const fn is_equip_shop_hash(hash: u32) -> bool {
    matches!(hash, EQUIP_SHOP_PANEL_HASH | LEGACY_EQUIP_SHOP_HASH)
}

const EQUIP_SHOP_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=170\n\
Top=40\n\
Width=460\n\
Height=420\n\
\n\
[TxtTitle]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=16\n\
Top=10\n\
Width=340\n\
Height=22\n\
Font=14\n\
Color=255,232,160\n\
$Text=EQUIP SHOP\n\
\n\
[BtnClose]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=388\n\
Top=8\n\
Width=58\n\
Height=24\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=Close\n\
\n\
[BtnPrevPage]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=16\n\
Top=382\n\
Width=64\n\
Height=24\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=Prev\n\
\n\
[BtnNextPage]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=152\n\
Top=382\n\
Width=64\n\
Height=24\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=Next\n\
\n\
[BtnExchange]\n\
._WndType=WndLabeledBtn\n\
._Parent=Main\n\
Left=344\n\
Top=382\n\
Width=100\n\
Height=24\n\
Font=12\n\
Color=255,255,255\n\
OverColor=255,216,128\n\
$Label=Exchange\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipShopUiState {
    pub scroll_offset: usize,
    pub limit_route_only: bool,
    pub prev_is_open: bool,
    pub prev_shop_id: Option<u32>,
    pub selected_good_id: Option<u32>,
    pub selected_exchange_id: Option<u16>,
    pub count: u16,
    pub status_banner: Option<String>,
}

impl Default for EquipShopUiState {
    fn default() -> Self {
        Self {
            scroll_offset: 0,
            limit_route_only: false,
            prev_is_open: false,
            prev_shop_id: None,
            selected_good_id: None,
            selected_exchange_id: None,
            count: 1,
            status_banner: None,
        }
    }
}

impl EquipShopUiState {
    pub fn reset_selection(&mut self) {
        self.scroll_offset = 0;
        self.limit_route_only = false;
        self.selected_good_id = None;
        self.selected_exchange_id = None;
        self.count = 1;
        self.status_banner = None;
    }

    fn exchange_selection(&mut self, view: &EquipShopView) -> EquipShopClickOutcome {
        self.ensure_selection(view);
        match (self.selected_good_id, self.selected_exchange_id) {
            (Some(good_id), Some(exchange_id)) => EquipShopClickOutcome::Exchange {
                good_id,
                exchange_id,
                count: self.count.clamp(1, SHOP_MAX_BUY_COUNT),
            },
            _ => EquipShopClickOutcome::Consumed,
        }
    }

    pub fn ensure_selection(&mut self, view: &EquipShopView) {
        self.scroll_offset = self
            .scroll_offset
            .min(view.page_goods.len().saturating_sub(LEGACY_VISIBLE_ROWS));
        let prev_good = self.selected_good_id;
        let selected_good = self
            .selected_good_id
            .and_then(|gid| view.page_goods.iter().find(|g| g.good_id == gid))
            .or_else(|| view.page_goods.first());
        let Some(good) = selected_good else {
            self.selected_good_id = None;
            self.selected_exchange_id = None;
            self.count = 1;
            return;
        };
        if prev_good != Some(good.good_id) {
            self.count = 1;
        }
        self.selected_good_id = Some(good.good_id);
        let valid_ex = self
            .selected_exchange_id
            .filter(|eid| good.exchanges.iter().any(|e| e.exchange_id == *eid));
        self.selected_exchange_id =
            valid_ex.or_else(|| good.exchanges.first().map(|e| e.exchange_id));
        self.count = self.count.clamp(1, SHOP_MAX_BUY_COUNT);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipShopClickOutcome {
    Consumed,
    ClosePanel,
    PrevPage,
    NextPage,
    SelectGood(u32),
    SelectExchange(u16),
    Exchange {
        good_id: u32,
        exchange_id: u16,
        count: u16,
    },
}

pub fn equip_shop_panel_layout() -> LayoutDoc {
    parse_layout(EQUIP_SHOP_PANEL_INI, EQUIP_SHOP_PANEL_HASH)
}

/// Visible row slots inside `listData` (`17,52,530,355`) using `listData_ElemInfo` (`4,2,513,50`).
pub const LEGACY_VISIBLE_ROWS: usize = 7;
const LEGACY_TEXT_WIDGETS: &[&str] = &["txtTitle", "txtLimitRoute", "txtTips1", "txtTips2"];
const LEGACY_BUTTON_WIDGETS: &[&str] = &[
    "btnClose",
    "btnHelp",
    "btnLimitRoute",
    "listData_btnUp",
    "listData_btnDown",
];
const LEGACY_HIDDEN_PREFIXES: &[&str] = &[
    "listData_ElemInfo",
    "listData_AwardItem_",
    "listData_CostItem_",
    "listData_CostMoney_",
    "listData_txtLimitDesc",
    "listData_txtTimesDesc",
    "listData_ExchangeFlag_",
    "listData_listExchangeMode",
    "listData_Color",
    "StringTable",
];

fn legacy_row_name(idx: usize) -> String {
    format!("listData_Row{idx}")
}

pub fn prepare_legacy_equip_shop_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_EQUIP_SHOP_HASH;
    let root_name = doc
        .sections
        .first()
        .map(|s| s.name.to_string())
        .unwrap_or_else(|| "Main".to_owned());
    let list_idx = doc
        .sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case("listData"));
    let scroll_idx = doc
        .sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case("listData_scrollList"));
    if let Some(lidx) = list_idx {
        for sec in &mut doc.sections {
            if !(sec.parent_index.is_none() || sec.implicit_parent) {
                continue;
            }
            if sec.name.eq_ignore_ascii_case("listData_scrollList_Btn") {
                sec.parent_index = scroll_idx.or(list_idx);
                sec.implicit_parent = false;
            } else if sec.name.starts_with("listData_")
                && !sec.name.eq_ignore_ascii_case("listData_Color")
            {
                sec.parent_index = Some(lidx);
                sec.implicit_parent = false;
            }
        }
    }
    reparent_unlinked_to_root(&mut doc, &root_name);
    let (elem_x, elem_y, elem_h) = doc
        .sections
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case("listData_ElemInfo"))
        .map(|s| {
            (
                s.get_i32("Left").unwrap_or(4),
                s.get_i32("Top").unwrap_or(2),
                s.get_i32("Height").unwrap_or(50).max(20),
            )
        })
        .unwrap_or((4, 2, 50));
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("txtTitle") {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
            // Shipped `黑店.ini` sets `Width=0, Height=0` on `txtTitle` `(200,12)`; size left of `btnHelp` `(510,5)`.
            if sec.get_i32("Width").unwrap_or(0) <= 0 {
                sec.explicit.insert("Width", RawValue::text("280"));
                if let Some(res) = &mut sec.resolved {
                    res.insert("Width", RawValue::text("280"));
                }
            }
            if sec.get_i32("Height").unwrap_or(0) <= 0 {
                sec.explicit.insert("Height", RawValue::text("22"));
                if let Some(res) = &mut sec.resolved {
                    res.insert("Height", RawValue::text("22"));
                }
            }
        }
    }
    if let Some(lidx) = list_idx {
        for row_idx in 0..LEGACY_VISIBLE_ROWS {
            let top = elem_y + (row_idx as i32) * elem_h;
            let ini = format!(
                "[{}]\n._WndType=WndText\nLeft={elem_x}\nTop={top}\nWidth=504\nHeight={}\nFont=12\nColor=235,240,248\n$Text=\n",
                legacy_row_name(row_idx),
                (elem_h - 2).max(16)
            );
            if let Some(mut sec) = parse_layout(ini.as_bytes(), 0).sections.into_iter().next() {
                sec.parent_index = Some(lidx);
                sec.implicit_parent = false;
                doc.sections.push(sec);
            }
        }
    }
    doc
}

const TITLE_WIDGET_NAMES: &[&str] = &["TxtTitle", "WndTitle", "Title", "txtTitle"];
const CLOSE_BTN_NAMES: &[&str] = &["BtnClose", "CloseBtn", "btnClose", "Close"];
const PREV_BTN_NAMES: &[&str] = &["BtnPrevPage", "PrePageBtn", "BtnPrePage", "btnPrevPage"];
const NEXT_BTN_NAMES: &[&str] = &["BtnNextPage", "NextPageBtn", "btnNextPage"];
const EXCHANGE_BTN_NAMES: &[&str] = &["BtnExchange", "BtnBuy", "BuyBtn", "btnBuy", "btnExchange"];
const DEC_BTN_NAMES: &[&str] = &["BtnDecrease", "btnDecrease"];
const INC_BTN_NAMES: &[&str] = &["BtnIncrease", "btnIncrease"];

fn find_first_widget(screen: &OpenScreen, names: &[&str]) -> Option<WidgetId> {
    names.iter().find_map(|name| screen.tree.find(name))
}

pub fn bind_legacy_equip_shop_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if !is_equip_shop_hash(screen.hash) {
        return;
    }
    if let Some(w) = screen.tree.widget_mut(screen.root) {
        if w.class == WndClass::WndWindow
            && w.props.get_bytes("Image").is_some_and(|b| !b.is_empty())
        {
            w.class = WndClass::WndImage;
        }
        w.flags.remove(WidgetFlags::DUMMY);
    }
    for name in LEGACY_TEXT_WIDGETS.iter().chain(TITLE_WIDGET_NAMES) {
        if let Some(id) = screen.tree.find(name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndText;
                w.flags.remove(
                    WidgetFlags::HIDDEN
                        | WidgetFlags::DUMMY
                        | WidgetFlags::INTERACTIVE
                        | WidgetFlags::DISABLED,
                );
            }
        }
    }
    for name in LEGACY_BUTTON_WIDGETS
        .iter()
        .chain(CLOSE_BTN_NAMES)
        .chain(PREV_BTN_NAMES)
        .chain(NEXT_BTN_NAMES)
        .chain(EXCHANGE_BTN_NAMES)
        .chain(DEC_BTN_NAMES)
        .chain(INC_BTN_NAMES)
    {
        if screen.tree.find(name).is_some() {
            set_widget_button(screen, name, None);
            ensure_button_idle_frame(screen, name);
        }
    }
    if screen.hash == LEGACY_EQUIP_SHOP_HASH {
        for parent in [Some(screen.root), screen.tree.find("listData")]
            .into_iter()
            .flatten()
        {
            let templates: Vec<_> = screen
                .tree
                .children(parent)
                .filter(|w| {
                    LEGACY_HIDDEN_PREFIXES
                        .iter()
                        .any(|prefix| w.name.starts_with(prefix))
                })
                .map(|w| w.id)
                .collect();
            for id in templates {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.flags.insert(WidgetFlags::HIDDEN);
                }
            }
        }
    }
    strip_missing_sprites(screen, sprite_exists);
}

pub fn sync_equip_shop_widgets(
    shell: &mut DawnUiShell,
    view: &EquipShopView,
    ui: &mut EquipShopUiState,
) {
    ui.ensure_selection(view);
    let title = if view.title.is_empty() {
        format!("Equip Shop #{}", view.shop_id)
    } else {
        view.title.clone()
    };
    for screen in shell.screens_mut() {
        if !is_equip_shop_hash(screen.hash) {
            continue;
        }
        for name in TITLE_WIDGET_NAMES {
            set_text_prop(screen, name, &title);
        }
        if screen.hash == LEGACY_EQUIP_SHOP_HASH {
            if let Some(button) = screen
                .tree
                .find("btnLimitRoute")
                .and_then(|id| screen.tree.widget_mut(id))
            {
                button.props.insert(
                    "Check",
                    RawValue::text(if ui.limit_route_only { "1" } else { "0" }),
                );
            }
            for row_idx in 0..LEGACY_VISIBLE_ROWS {
                let row_name = legacy_row_name(row_idx);
                if let Some(good) = view.page_goods.get(ui.scroll_offset + row_idx) {
                    set_widget_visible(screen, &row_name, true);
                    set_text_prop(screen, &row_name, &good.title);
                    if let Some(row) = screen
                        .tree
                        .find(&row_name)
                        .and_then(|id| screen.tree.widget_mut(id))
                    {
                        let color = if ui.selected_good_id == Some(good.good_id) {
                            "255,232,128"
                        } else {
                            "235,240,248"
                        };
                        row.props.insert("Color", RawValue::text(color));
                    }
                } else {
                    set_widget_visible(screen, &row_name, false);
                    set_text_prop(screen, &row_name, "");
                }
            }
        }
    }
}

struct PanelGeometry {
    panel_rect: RectI,
    title_rect: RectI,
    close_rect: RectI,
    list_rect: RectI,
    row_height: i32,
    summary_rect: RectI,
    prev_rect: RectI,
    next_rect: RectI,
    page_rect: RectI,
    qty_dec_rect: RectI,
    qty_rect: RectI,
    qty_inc_rect: RectI,
    exchange_rect: RectI,
}

fn panel_geometry(screen: &OpenScreen) -> Option<PanelGeometry> {
    let root = screen.tree.widget(screen.root)?;
    let panel_rect = root.absolute;
    let pad = 14;
    let title_rect = find_first_widget(screen, TITLE_WIDGET_NAMES)
        .and_then(|id| screen.tree.widget(id))
        .filter(|w| !w.flags.contains(WidgetFlags::HIDDEN) && w.absolute.width > 0)
        .map(|w| w.absolute)
        .unwrap_or_else(|| {
            RectI::new(
                panel_rect.x + pad,
                panel_rect.y + 8,
                (panel_rect.width - 96).max(80),
                22,
            )
        });
    let close_rect = find_first_widget(screen, CLOSE_BTN_NAMES)
        .and_then(|id| screen.tree.widget(id))
        .filter(|w| !w.flags.contains(WidgetFlags::HIDDEN) && w.absolute.width > 0)
        .map(|w| w.absolute)
        .unwrap_or_else(|| {
            RectI::new(
                panel_rect.x + panel_rect.width - 72,
                panel_rect.y + 8,
                58,
                24,
            )
        });
    let footer_y = panel_rect.y + panel_rect.height - 38;
    let prev_rect = find_first_widget(screen, PREV_BTN_NAMES)
        .and_then(|id| screen.tree.widget(id))
        .filter(|w| !w.flags.contains(WidgetFlags::HIDDEN) && w.absolute.width > 0)
        .map(|w| w.absolute)
        .unwrap_or_else(|| RectI::new(panel_rect.x + pad, footer_y, 64, 24));
    let next_rect = find_first_widget(screen, NEXT_BTN_NAMES)
        .and_then(|id| screen.tree.widget(id))
        .filter(|w| !w.flags.contains(WidgetFlags::HIDDEN) && w.absolute.width > 0)
        .map(|w| w.absolute)
        .unwrap_or_else(|| RectI::new(prev_rect.x + prev_rect.width + 72, footer_y, 64, 24));
    let page_rect = RectI::new(
        prev_rect.x + prev_rect.width + 4,
        footer_y,
        (next_rect.x - (prev_rect.x + prev_rect.width) - 8).max(60),
        24,
    );
    let exchange_rect = find_first_widget(screen, EXCHANGE_BTN_NAMES)
        .and_then(|id| screen.tree.widget(id))
        .filter(|w| !w.flags.contains(WidgetFlags::HIDDEN) && w.absolute.width > 0)
        .map(|w| w.absolute)
        .unwrap_or_else(|| RectI::new(panel_rect.x + panel_rect.width - 114, footer_y, 100, 24));
    let qty_inc_rect = find_first_widget(screen, INC_BTN_NAMES)
        .and_then(|id| screen.tree.widget(id))
        .filter(|w| !w.flags.contains(WidgetFlags::HIDDEN) && w.absolute.width > 0)
        .map(|w| w.absolute)
        .unwrap_or_else(|| RectI::new(exchange_rect.x - 28, exchange_rect.y, 24, 24));
    let qty_rect = RectI::new(qty_inc_rect.x - 44, exchange_rect.y, 42, 24);
    let qty_dec_rect = find_first_widget(screen, DEC_BTN_NAMES)
        .and_then(|id| screen.tree.widget(id))
        .filter(|w| !w.flags.contains(WidgetFlags::HIDDEN) && w.absolute.width > 0)
        .map(|w| w.absolute)
        .unwrap_or_else(|| RectI::new(qty_rect.x - 26, exchange_rect.y, 24, 24));
    let list_top = panel_rect.y + 42;
    let summary_h = 84;
    let list_h = (footer_y - list_top - summary_h - 12).max(120);
    let list_rect = RectI::new(
        panel_rect.x + pad,
        list_top,
        (panel_rect.width - pad * 2).max(120),
        list_h,
    );
    let summary_rect = RectI::new(
        panel_rect.x + pad,
        list_rect.y + list_rect.height + 6,
        list_rect.width,
        summary_h,
    );
    Some(PanelGeometry {
        panel_rect,
        title_rect,
        close_rect,
        list_rect,
        row_height: 28,
        summary_rect,
        prev_rect,
        next_rect,
        page_rect,
        qty_dec_rect,
        qty_rect,
        qty_inc_rect,
        exchange_rect,
    })
}

fn topmost_equip_shop(shell: &DawnUiShell, cursor: PointI) -> Option<&OpenScreen> {
    shell
        .screens()
        .iter()
        .rev()
        .take_while(|s| shell.accepts_input(s.id))
        .find(|s| {
            s.tree.hit_test(cursor).is_some()
                || s.tree.widget(s.root).is_some_and(|w| {
                    !w.flags.contains(WidgetFlags::HIDDEN) && w.absolute.contains(cursor)
                })
        })
        .filter(|s| is_equip_shop_hash(s.hash))
}

pub fn handle_equip_shop_click(
    shell: &DawnUiShell,
    view: &EquipShopView,
    cursor: PointI,
    ui: &mut EquipShopUiState,
) -> Option<EquipShopClickOutcome> {
    if !view.is_open {
        return None;
    }
    let screen = topmost_equip_shop(shell, cursor)?;
    if screen.hash == LEGACY_EQUIP_SHOP_HASH {
        let root = screen.tree.widget(screen.root)?;
        if !root.absolute.contains(cursor) {
            return None;
        }
        if widget_hit(screen, "btnClose", cursor) {
            return Some(EquipShopClickOutcome::ClosePanel);
        }
        if widget_hit(screen, "btnHelp", cursor) {
            return Some(EquipShopClickOutcome::Consumed);
        }
        if widget_hit(screen, "btnLimitRoute", cursor) {
            ui.limit_route_only = !ui.limit_route_only;
            return Some(EquipShopClickOutcome::Consumed);
        }
        if widget_hit(screen, "listData_btnUp", cursor) {
            if ui.scroll_offset == 0 {
                return Some(EquipShopClickOutcome::PrevPage);
            }
            ui.scroll_offset -= 1;
            return Some(EquipShopClickOutcome::Consumed);
        }
        if widget_hit(screen, "listData_btnDown", cursor) {
            if ui.scroll_offset >= view.page_goods.len().saturating_sub(LEGACY_VISIBLE_ROWS) {
                return Some(EquipShopClickOutcome::NextPage);
            }
            ui.scroll_offset += 1;
            return Some(EquipShopClickOutcome::Consumed);
        }
        for row_idx in 0..LEGACY_VISIBLE_ROWS {
            if !widget_hit(screen, &legacy_row_name(row_idx), cursor) {
                continue;
            }
            let Some(good) = view.page_goods.get(ui.scroll_offset + row_idx) else {
                return Some(EquipShopClickOutcome::Consumed);
            };
            if ui.selected_good_id == Some(good.good_id) {
                return Some(ui.exchange_selection(view));
            }
            ui.selected_good_id = Some(good.good_id);
            ui.selected_exchange_id = good.exchanges.first().map(|e| e.exchange_id);
            ui.count = 1;
            ui.status_banner = None;
            return Some(EquipShopClickOutcome::SelectGood(good.good_id));
        }
        return Some(EquipShopClickOutcome::Consumed);
    }
    let geom = panel_geometry(screen)?;
    if !geom.panel_rect.contains(cursor) {
        return None;
    }

    if CLOSE_BTN_NAMES
        .iter()
        .any(|name| widget_hit(screen, name, cursor))
        || geom.close_rect.contains(cursor)
    {
        return Some(EquipShopClickOutcome::ClosePanel);
    }
    if PREV_BTN_NAMES
        .iter()
        .any(|name| widget_hit(screen, name, cursor))
        || geom.prev_rect.contains(cursor)
    {
        return Some(EquipShopClickOutcome::PrevPage);
    }
    if NEXT_BTN_NAMES
        .iter()
        .any(|name| widget_hit(screen, name, cursor))
        || geom.next_rect.contains(cursor)
    {
        return Some(EquipShopClickOutcome::NextPage);
    }
    if DEC_BTN_NAMES
        .iter()
        .any(|name| widget_hit(screen, name, cursor))
        || geom.qty_dec_rect.contains(cursor)
    {
        ui.count = ui.count.saturating_sub(1).clamp(1, SHOP_MAX_BUY_COUNT);
        ui.status_banner = None;
        return Some(EquipShopClickOutcome::Consumed);
    }
    if INC_BTN_NAMES
        .iter()
        .any(|name| widget_hit(screen, name, cursor))
        || geom.qty_inc_rect.contains(cursor)
    {
        ui.count = ui.count.saturating_add(1).clamp(1, SHOP_MAX_BUY_COUNT);
        ui.status_banner = None;
        return Some(EquipShopClickOutcome::Consumed);
    }
    if EXCHANGE_BTN_NAMES
        .iter()
        .any(|name| widget_hit(screen, name, cursor))
        || geom.exchange_rect.contains(cursor)
    {
        return Some(ui.exchange_selection(view));
    }

    if geom.list_rect.contains(cursor) {
        let rel_y = cursor.y - geom.list_rect.y;
        if rel_y >= 0 {
            let row_idx = (rel_y / geom.row_height) as usize;
            if let Some(good) = view.page_goods.get(row_idx) {
                if ui.selected_good_id != Some(good.good_id) {
                    ui.count = 1;
                }
                ui.selected_good_id = Some(good.good_id);
                ui.selected_exchange_id = good.exchanges.first().map(|e| e.exchange_id);
                ui.status_banner = None;
                return Some(EquipShopClickOutcome::SelectGood(good.good_id));
            }
        }
    }

    if geom.summary_rect.contains(cursor) {
        ui.ensure_selection(view);
        if let Some(good) = ui
            .selected_good_id
            .and_then(|gid| view.page_goods.iter().find(|g| g.good_id == gid))
        {
            let ex_top = geom.summary_rect.y + 20;
            if cursor.y >= ex_top {
                let idx = ((cursor.y - ex_top) / 20) as usize;
                if let Some(ex) = good.exchanges.get(idx) {
                    ui.selected_exchange_id = Some(ex.exchange_id);
                    ui.status_banner = None;
                    return Some(EquipShopClickOutcome::SelectExchange(ex.exchange_id));
                }
            }
        }
    }

    Some(EquipShopClickOutcome::Consumed)
}

/// Returns `(good_id, item_key)` when `cursor` hovers a listed good row with an award item.
pub(crate) fn hovered_equip_shop_good(
    screen: &OpenScreen,
    view: &EquipShopView,
    viewport: (i32, i32),
    cursor: PointI,
    scroll_offset: usize,
) -> Option<(u32, jx2_item::ItemKey)> {
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if clip.is_empty() || !clip.contains(cursor) {
        return None;
    }
    if screen.hash == LEGACY_EQUIP_SHOP_HASH {
        for row_idx in 0..LEGACY_VISIBLE_ROWS {
            if widget_hit(screen, &legacy_row_name(row_idx), cursor) {
                let good = view.page_goods.get(scroll_offset + row_idx)?;
                return good.award_item.map(|s| (good.good_id, s.item_key()));
            }
        }
        return None;
    }
    let geom = panel_geometry(screen)?;
    if !geom.list_rect.contains(cursor) {
        return None;
    }
    let rel_y = cursor.y - geom.list_rect.y;
    if rel_y < 0 {
        return None;
    }
    let row_idx = (rel_y / geom.row_height) as usize;
    let good = view.page_goods.get(row_idx)?;
    let spec = good.award_item?;
    Some((good.good_id, spec.item_key()))
}

pub fn format_equip_shop_error(err: ShopError) -> String {
    match err {
        ShopError::Disconnected => "Not connected to game server".to_owned(),
        ShopError::NotOpen => "Equip shop is not open".to_owned(),
        ShopError::InvalidCount => "Invalid exchange quantity".to_owned(),
        ShopError::ItemNotFound => "Selected good or exchange mode unavailable".to_owned(),
        _ => err.to_string(),
    }
}

pub fn draw_equip_shop_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &EquipShopView,
    ui: &EquipShopUiState,
) {
    if screen.hash == LEGACY_EQUIP_SHOP_HASH {
        return;
    }
    prepend_panel_background(
        screen,
        part,
        viewport,
        [20, 24, 34, 232],
        [136, 154, 184, 255],
    );
    let Some(geom) = panel_geometry(screen) else {
        return;
    };
    let Some((_, clip)) = panel_clip_rect(screen, viewport) else {
        return;
    };

    let push_text =
        |part: &mut DrawList, rect: RectI, text: String, font: u16, color: [u8; 3], h_align: u8| {
            let scissor = rect.intersect(&clip);
            if scissor.is_empty() {
                return;
            }
            part.items.push(DrawItem::Text(UiTextCmd {
                widget: screen.root,
                text: Arc::from(text.as_str()),
                font,
                color,
                border: Some([0, 0, 0]),
                rect,
                h_align,
                v_align: 1,
                multiline: false,
                row_space: 2,
                scissor,
            }));
            part.stats.texts += 1;
        };

    let has_title_widget = find_first_widget(screen, TITLE_WIDGET_NAMES).is_some();
    if !has_title_widget {
        let title = if view.title.is_empty() {
            format!("Equip Shop #{}", view.shop_id)
        } else {
            view.title.clone()
        };
        push_text(part, geom.title_rect, title, 14, [255, 232, 160], 0);
    }

    append_solid_box(
        part,
        screen.root,
        geom.list_rect,
        [14, 18, 26, 200],
        [72, 86, 112, 255],
        clip,
    );

    if view.page_goods.is_empty() {
        push_text(
            part,
            RectI::new(
                geom.list_rect.x + 8,
                geom.list_rect.y + 8,
                geom.list_rect.width - 16,
                24,
            ),
            "No goods available".to_owned(),
            12,
            [180, 188, 204],
            0,
        );
    } else {
        for (idx, good) in view.page_goods.iter().enumerate() {
            let row_rect = RectI::new(
                geom.list_rect.x + 2,
                geom.list_rect.y + (idx as i32) * geom.row_height,
                geom.list_rect.width - 4,
                geom.row_height - 2,
            );
            if row_rect.y + row_rect.height > geom.list_rect.y + geom.list_rect.height {
                break;
            }
            let is_selected = ui.selected_good_id == Some(good.good_id)
                || (ui.selected_good_id.is_none() && idx == 0);
            if is_selected {
                append_solid_box(
                    part,
                    screen.root,
                    row_rect,
                    [48, 76, 120, 210],
                    [130, 174, 236, 255],
                    geom.list_rect.intersect(&clip),
                );
            }
            push_text(
                part,
                RectI::new(
                    row_rect.x + 6,
                    row_rect.y,
                    row_rect.width - 12,
                    row_rect.height,
                ),
                good.title.clone(),
                12,
                if is_selected {
                    [255, 240, 150]
                } else {
                    [236, 240, 248]
                },
                0,
            );
        }
    }

    append_solid_box(
        part,
        screen.root,
        geom.summary_rect,
        [16, 22, 32, 210],
        [82, 98, 128, 255],
        clip,
    );
    let selected_good = ui
        .selected_good_id
        .and_then(|gid| view.page_goods.iter().find(|g| g.good_id == gid))
        .or_else(|| view.page_goods.first());
    if let Some(good) = selected_good {
        push_text(
            part,
            RectI::new(
                geom.summary_rect.x + 6,
                geom.summary_rect.y + 2,
                geom.summary_rect.width - 12,
                18,
            ),
            format!("Exchange Requirements ({}):", good.title),
            12,
            [210, 222, 242],
            0,
        );
        for (idx, ex) in good.exchanges.iter().take(3).enumerate() {
            let ex_rect = RectI::new(
                geom.summary_rect.x + 6,
                geom.summary_rect.y + 20 + (idx as i32) * 20,
                geom.summary_rect.width - 12,
                18,
            );
            let is_sel = ui.selected_exchange_id == Some(ex.exchange_id)
                || (ui.selected_exchange_id.is_none() && idx == 0);
            if is_sel {
                append_solid_box(
                    part,
                    screen.root,
                    ex_rect,
                    [44, 68, 108, 180],
                    [116, 158, 220, 255],
                    geom.summary_rect.intersect(&clip),
                );
            }
            let label = if ex.title.is_empty() {
                ex.requirement_summary.clone()
            } else if ex.requirement_summary.is_empty() || ex.requirement_summary == ex.title {
                ex.title.clone()
            } else {
                format!("{}: {}", ex.title, ex.requirement_summary)
            };
            push_text(
                part,
                ex_rect,
                label,
                11,
                if is_sel {
                    [255, 240, 150]
                } else {
                    [210, 218, 232]
                },
                0,
            );
        }
    }

    let page_label = if view.page_count == 0 {
        "0/0".to_owned()
    } else {
        format!("{}/{}", view.page + 1, view.page_count)
    };
    push_text(part, geom.page_rect, page_label, 12, [224, 230, 242], 1);

    let draw_fallback_btn = |part: &mut DrawList, names: &[&str], rect: RectI, label: &str| {
        if find_first_widget(screen, names).is_none() {
            append_solid_box(
                part,
                screen.root,
                rect,
                [42, 54, 78, 230],
                [128, 150, 186, 255],
                clip,
            );
            push_text(part, rect, label.to_owned(), 12, [255, 255, 255], 1);
        }
    };
    draw_fallback_btn(part, CLOSE_BTN_NAMES, geom.close_rect, "Close");
    draw_fallback_btn(part, PREV_BTN_NAMES, geom.prev_rect, "Prev");
    draw_fallback_btn(part, NEXT_BTN_NAMES, geom.next_rect, "Next");
    draw_fallback_btn(part, DEC_BTN_NAMES, geom.qty_dec_rect, "-");
    push_text(
        part,
        geom.qty_rect,
        format!("x{}", ui.count.clamp(1, SHOP_MAX_BUY_COUNT)),
        12,
        [255, 240, 150],
        1,
    );
    draw_fallback_btn(part, INC_BTN_NAMES, geom.qty_inc_rect, "+");
    draw_fallback_btn(part, EXCHANGE_BTN_NAMES, geom.exchange_rect, "Exchange");

    if let Some(banner) = ui.status_banner.as_deref() {
        push_text(
            part,
            RectI::new(
                geom.panel_rect.x + 14,
                geom.panel_rect.y + geom.panel_rect.height - 16,
                geom.panel_rect.width - 28,
                14,
            ),
            banner.to_owned(),
            11,
            [255, 160, 140],
            0,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_app::{EquipShopExchangeView, EquipShopGoodView};
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;

    fn sample_view() -> EquipShopView {
        let mk_good = |id: u32, title: &str| EquipShopGoodView {
            good_id: id,
            title: title.to_owned(),
            award_item: None,
            time_limit_hours: 0,
            exchanges: vec![EquipShopExchangeView {
                exchange_id: 10,
                title: "Default".to_owned(),
                limit_desc: String::new(),
                batch_num: 1,
                cost_items: Vec::new(),
                cost_vmoneys: Vec::new(),
                cost_task_value: None,
                requirement_summary: "Cost".to_owned(),
            }],
        };
        EquipShopView {
            is_open: true,
            shop_id: 1,
            title: "Test EquipShop".to_owned(),
            page: 0,
            page_count: 1,
            page_size: 8,
            page_goods: vec![mk_good(101, "Sword"), mk_good(102, "Helm")],
            all_goods: Vec::new(),
        }
    }

    #[test]
    fn legacy_equip_shop_emits_zero_synthetic_overlay_commands_and_handles_scroll_and_route_filter()
    {
        use EquipShopClickOutcome::*;
        let mut ini = String::new();
        for (name, left, top, width, height) in [
            ("Main", 100, 70, 560, 435),
            ("txtTitle", 200, 12, 0, 0),
            ("btnClose", 535, 5, 24, 24),
            ("btnLimitRoute", 330, 411, 15, 15),
            ("listData", 17, 52, 530, 355),
            ("listData_ElemInfo", 4, 2, 513, 50),
            ("listData_btnUp", 513, 0, 15, 15),
            ("listData_btnDown", 513, 341, 15, 15),
        ] {
            ini.push_str(&format!("[{name}]\n._WndType=WndWindow\nLeft={left}\nTop={top}\nWidth={width}\nHeight={height}\n"));
        }
        let layout =
            prepare_legacy_equip_shop_layout(&parse_layout(ini.as_bytes(), LEGACY_EQUIP_SHOP_HASH));
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![layout]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_EQUIP_SHOP_HASH));
        bind_legacy_equip_shop_widgets(shell.screens_mut().last_mut().unwrap(), |_| true);
        let mut view = sample_view();
        view.page_size = 9;
        for good_id in 103..=109 {
            view.page_goods.push(EquipShopGoodView {
                good_id,
                title: format!("Good {good_id}"),
                ..view.page_goods[0].clone()
            });
        }
        let award = jx2_item::EquipShopItemSpec {
            genre: 1,
            detail: 2,
            particular: 3,
            count: 1,
        };
        view.page_goods[1].award_item = Some(award);
        let mut ui = EquipShopUiState::default();
        sync_equip_shop_widgets(&mut shell, &view, &mut ui);
        let screen = shell.screens().last().unwrap();
        let mut dl = DrawList::default();
        draw_equip_shop_overlay(screen, &mut dl, (800, 600), &view, &ui);
        assert!(dl.items.is_empty());
        let up = PointI::new(637, 129);
        let down = PointI::new(637, 470);
        assert_eq!(
            handle_equip_shop_click(&shell, &view, PointI::new(437, 488), &mut ui),
            Some(Consumed)
        );
        assert!(ui.limit_route_only);
        assert_eq!(
            handle_equip_shop_click(&shell, &view, down, &mut ui),
            Some(Consumed)
        );
        assert_eq!(ui.scroll_offset, 1);
        sync_equip_shop_widgets(&mut shell, &view, &mut ui);
        let screen = shell.screens().last().unwrap();
        let widget = |name: &str| screen.tree.widget(screen.tree.find(name).unwrap()).unwrap();
        assert_eq!(widget("btnLimitRoute").props.get_i32("Check"), Some(1));
        assert_eq!(
            widget("listData_Row0").props.get_bytes("$Text"),
            Some(&b"Helm"[..])
        );
        let row = PointI::new(130, 140);
        assert_eq!(
            hovered_equip_shop_good(screen, &view, (800, 600), row, ui.scroll_offset),
            Some((102, award.item_key()))
        );
        assert_eq!(
            handle_equip_shop_click(&shell, &view, row, &mut ui),
            Some(SelectGood(102))
        );
        assert_eq!(
            handle_equip_shop_click(&shell, &view, up, &mut ui),
            Some(Consumed)
        );
        assert_eq!(ui.scroll_offset, 0);
        assert_eq!(
            handle_equip_shop_click(&shell, &view, up, &mut ui),
            Some(PrevPage)
        );
        ui.scroll_offset = 2;
        assert_eq!(
            handle_equip_shop_click(&shell, &view, down, &mut ui),
            Some(NextPage)
        );
        view.page_goods.clear();
        sync_equip_shop_widgets(&mut shell, &view, &mut ui);
        assert_eq!(ui.scroll_offset, 0);
        assert!(!widget_hit(
            shell.screens().last().unwrap(),
            "listData_Row0",
            row
        ));
    }

    #[test]
    fn equip_shop_quantity_stepper_clamps_resets_on_good_change_and_draws_count() {
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![equip_shop_panel_layout()]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(EQUIP_SHOP_PANEL_HASH));
        let view = sample_view();
        let mut ui = EquipShopUiState::default();
        sync_equip_shop_widgets(&mut shell, &view, &mut ui);

        let screen = shell.screens().last().unwrap();
        let geom = panel_geometry(screen).unwrap();
        assert!(
            geom.qty_dec_rect.x >= geom.next_rect.x + geom.next_rect.width + 4,
            "qty_dec_rect {:?} must leave >=4px gap after next_rect {:?}",
            geom.qty_dec_rect,
            geom.next_rect
        );
        let dec_pt = geom.qty_dec_rect.center();
        let inc_pt = geom.qty_inc_rect.center();
        let ex_pt = geom.exchange_rect.center();
        let second_row_pt = PointI::new(
            geom.list_rect.x + 20,
            geom.list_rect.y + geom.row_height + 10,
        );

        // Decrement clamps at 1.
        assert_eq!(
            handle_equip_shop_click(&shell, &view, dec_pt, &mut ui),
            Some(EquipShopClickOutcome::Consumed)
        );
        assert_eq!(ui.count, 1);

        // Increment raises count, returns Consumed, and Exchange carries updated count.
        assert_eq!(
            handle_equip_shop_click(&shell, &view, inc_pt, &mut ui),
            Some(EquipShopClickOutcome::Consumed)
        );
        assert_eq!(
            handle_equip_shop_click(&shell, &view, inc_pt, &mut ui),
            Some(EquipShopClickOutcome::Consumed)
        );
        assert_eq!(ui.count, 3);
        assert_eq!(
            handle_equip_shop_click(&shell, &view, ex_pt, &mut ui),
            Some(EquipShopClickOutcome::Exchange {
                good_id: 101,
                exchange_id: 10,
                count: 3,
            })
        );

        // Draw overlay renders selected count `x3`.
        let mut dl = DrawList::default();
        draw_equip_shop_overlay(screen, &mut dl, (800, 600), &view, &ui);
        assert!(dl
            .items
            .iter()
            .any(|item| matches!(item, DrawItem::Text(cmd) if cmd.text.as_ref() == "x3")));

        // Upper clamp at SHOP_MAX_BUY_COUNT.
        ui.count = SHOP_MAX_BUY_COUNT;
        assert_eq!(
            handle_equip_shop_click(&shell, &view, inc_pt, &mut ui),
            Some(EquipShopClickOutcome::Consumed)
        );
        assert_eq!(ui.count, SHOP_MAX_BUY_COUNT);

        // Selecting a different good resets count back to 1.
        assert_eq!(
            handle_equip_shop_click(&shell, &view, second_row_pt, &mut ui),
            Some(EquipShopClickOutcome::SelectGood(102))
        );
        assert_eq!(ui.count, 1);
    }
}

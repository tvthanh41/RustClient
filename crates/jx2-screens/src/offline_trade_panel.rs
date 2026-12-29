use jx2_app::OfflineTradeView;
use jx2_ui::{parse_layout, DawnUiShell, LayoutDoc, OpenScreen, PointI, WidgetFlags, WndClass};

use crate::host::ui_helpers::{
    ensure_button_idle_frame, set_text_prop, set_widget_enabled, set_widget_visible, widget_hit,
};
use crate::minimap::{reparent_unlinked_to_root, set_widget_button, strip_missing_sprites};

pub const LEGACY_OFFLINE_TRADE_HASH: u32 = 0xdd76_7221;
pub const OFFLINE_TRADE_PANEL_HASH: u32 = 0x4A58_352D;
pub const OFFLINE_TRADE_PAGE_SIZE: usize = 5;

pub const fn is_offline_trade_hash(hash: u32) -> bool {
    matches!(hash, OFFLINE_TRADE_PANEL_HASH | LEGACY_OFFLINE_TRADE_HASH)
}

#[derive(Debug, Clone, Default)]
pub struct OfflineTradeUiState {
    pub page: usize,
    pub locked: bool,
    pub selected_slot: Option<usize>,
}

impl OfflineTradeUiState {
    pub fn reset(&mut self) {
        self.page = 0;
        self.locked = false;
        self.selected_slot = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfflineTradeClickOutcome {
    Consumed,
    SelectSlot(usize),
    AddItem(u32),
    RemoveItem(u32),
    ClosePanel,
}

const OFFLINE_TRADE_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=1\n\
Top=55\n\
Width=232\n\
Height=124\n\
\n\
[Msg]\n\
._Parent=Main\n\
Overflow=B\xe1\xba\xa1n kh\xc3\xb4ng th\xe1\xbb\x83 c\xe1\xba\xa5t nhi\xe1\xbb\x81u v\xe1\xba\xadt ph\xe1\xba\xa9m.\n\
EmptySet=B\xe1\xba\xa1n ch\xc6\xb0a c\xe1\xba\xa5t b\xe1\xba\xa5t k\xe1\xbb\xb3 v\xe1\xba\xadt ph\xe1\xba\xa9m n\xc3\xa0o.\n\
\n\
[TxtTitle]\n\
._Parent=Main\n\
Left=18\n\
Top=8\n\
Width=160\n\
Height=16\n\
Font=16\n\
$Text=\n\
\n\
[ItemBox]\n\
._Parent=Main\n\
Left=13\n\
Top=39\n\
Width=205\n\
Height=41\n\
HUnits=5\n\
VUnits=1\n\
UnitBorder=3\n\
\n\
[BtnConfirm]\n\
._Parent=Main\n\
Left=155\n\
Top=91\n\
Width=63\n\
Height=19\n\
$Label=Gui vat pham\n\
\n\
[BtnLock]\n\
._Parent=Main\n\
Left=102\n\
Top=91\n\
Width=47\n\
Height=19\n\
$Label=Khoa\n\
\n\
[BtnUnLock]\n\
._Parent=Main\n\
Left=102\n\
Top=91\n\
Width=47\n\
Height=19\n\
$Label=Mo khoa\n\
\n\
[BtnClose]\n\
._Parent=Main\n\
Left=203\n\
Top=5\n\
Width=23\n\
Height=19\n\
\n\
[BtnHelp]\n\
._Parent=Main\n\
Left=185\n\
Top=5\n\
Width=17\n\
Height=17\n\
Script=Open (\"help\", \"Thuyet minh vat pham nop\")\n\
\n\
[BtnPrevPage]\n\
._Parent=Main\n\
Left=15\n\
Top=94\n\
Width=15\n\
Height=15\n\
\n\
[BtnNextPage]\n\
._Parent=Main\n\
Left=67\n\
Top=94\n\
Width=15\n\
Height=15\n\
\n\
[TxtPageIndexBkImg]\n\
._WndType=WndImage\n\
._Parent=Main\n\
Left=29\n\
Top=94\n\
Width=39\n\
Height=15\n\
\n\
[TxtPageIndex]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=33\n\
Top=94\n\
Width=30\n\
Height=12\n\
$Text=1/1\n\
\n\
[StoreBoxLock]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=23\n\
Top=47\n\
Width=180\n\
Height=28\n\
$Text=\n";

pub fn offline_trade_panel_layout() -> LayoutDoc {
    parse_layout(OFFLINE_TRADE_PANEL_INI, OFFLINE_TRADE_PANEL_HASH)
}

pub fn prepare_legacy_offline_trade_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_OFFLINE_TRADE_HASH;
    let root_name = doc
        .sections
        .first()
        .map(|s| s.name.to_string())
        .unwrap_or_else(|| "Main".to_owned());
    reparent_unlinked_to_root(&mut doc, &root_name);
    doc
}

pub fn bind_legacy_offline_trade_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl Fn(u32) -> bool,
) {
    if !is_offline_trade_hash(screen.hash) {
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
    for name in ["TxtTitle", "TxtPageIndex"] {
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
    if let Some(id) = screen.tree.find("ItemBox") {
        if let Some(w) = screen.tree.widget_mut(id) {
            w.class = WndClass::WndObjectMatrix;
            w.flags.insert(WidgetFlags::INTERACTIVE);
            w.flags
                .remove(WidgetFlags::HIDDEN | WidgetFlags::DUMMY | WidgetFlags::DISABLED);
        }
    }
    for name in ["BtnConfirm", "BtnLock", "BtnUnLock"] {
        if screen.tree.find(name).is_some() {
            set_widget_button(screen, name, None);
            ensure_button_idle_frame(screen, name);
            if let Some(id) = screen.tree.find(name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.class = WndClass::WndLabeledBtn;
                    w.flags.remove(WidgetFlags::HIDDEN | WidgetFlags::DISABLED);
                }
            }
        }
    }
    for name in ["BtnClose", "BtnHelp", "BtnPrevPage", "BtnNextPage"] {
        if screen.tree.find(name).is_some() {
            set_widget_button(screen, name, None);
            ensure_button_idle_frame(screen, name);
        }
    }
    set_widget_visible(screen, "Msg", false);
    set_widget_visible(screen, "StoreBoxLock", false);
    set_widget_visible(screen, "BtnLock", true);
    set_widget_visible(screen, "BtnUnLock", false);
    strip_missing_sprites(screen, sprite_exists);
}

pub fn sync_offline_trade_widgets(
    shell: &mut DawnUiShell,
    view: &OfflineTradeView,
    ui: &mut OfflineTradeUiState,
) {
    let page_count = view.items.len().div_ceil(OFFLINE_TRADE_PAGE_SIZE).max(1);
    ui.page = ui.page.min(page_count - 1);
    for screen in shell.screens_mut() {
        if !is_offline_trade_hash(screen.hash) {
            continue;
        }
        set_text_prop(
            screen,
            "TxtPageIndex",
            &format!("{}/{}", ui.page + 1, page_count),
        );
        set_widget_visible(screen, "StoreBoxLock", ui.locked);
        set_widget_visible(screen, "BtnLock", !ui.locked);
        set_widget_visible(screen, "BtnUnLock", ui.locked);
        set_widget_enabled(screen, "BtnPrevPage", ui.page > 0);
        set_widget_enabled(screen, "BtnNextPage", ui.page + 1 < page_count);
        set_widget_enabled(screen, "BtnConfirm", !ui.locked);
    }
}

fn topmost_offline_trade(shell: &DawnUiShell, cursor: PointI) -> Option<&OpenScreen> {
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
        .filter(|s| is_offline_trade_hash(s.hash))
}
pub fn handle_offline_trade_click(
    shell: &DawnUiShell,
    view: &OfflineTradeView,
    cursor: PointI,
    selected_bag_item: Option<u32>,
    ui: &mut OfflineTradeUiState,
) -> Option<OfflineTradeClickOutcome> {
    if !view.is_open {
        return None;
    }
    let screen = topmost_offline_trade(shell, cursor)?;
    let root = screen.tree.widget(screen.root)?;
    if !root.absolute.contains(cursor) {
        return None;
    }
    let page_count = view.items.len().div_ceil(OFFLINE_TRADE_PAGE_SIZE).max(1);

    if widget_hit(screen, "BtnClose", cursor) {
        return Some(OfflineTradeClickOutcome::ClosePanel);
    }
    if widget_hit(screen, "BtnHelp", cursor) {
        return Some(OfflineTradeClickOutcome::Consumed);
    }
    if widget_hit(screen, "BtnLock", cursor) {
        ui.locked = true;
        return Some(OfflineTradeClickOutcome::Consumed);
    }
    if widget_hit(screen, "BtnUnLock", cursor) {
        ui.locked = false;
        return Some(OfflineTradeClickOutcome::Consumed);
    }
    if widget_hit(screen, "BtnPrevPage", cursor) {
        ui.page = ui.page.saturating_sub(1);
        ui.selected_slot = None;
        return Some(OfflineTradeClickOutcome::Consumed);
    }
    if widget_hit(screen, "BtnNextPage", cursor) {
        ui.page = (ui.page + 1).min(page_count - 1);
        ui.selected_slot = None;
        return Some(OfflineTradeClickOutcome::Consumed);
    }
    if widget_hit(screen, "BtnConfirm", cursor) {
        if !ui.locked {
            if let Some(id) = selected_bag_item {
                return Some(OfflineTradeClickOutcome::AddItem(id));
            }
            if let Some(id) = ui.selected_slot.and_then(|col| {
                view.items
                    .get(ui.page * OFFLINE_TRADE_PAGE_SIZE + col)
                    .copied()
            }) {
                ui.selected_slot = None;
                return Some(OfflineTradeClickOutcome::RemoveItem(id));
            }
        }
        return Some(OfflineTradeClickOutcome::Consumed);
    }
    if !ui.locked && widget_hit(screen, "ItemBox", cursor) {
        if let Some(rect) = screen
            .tree
            .find("ItemBox")
            .and_then(|id| screen.tree.widget(id))
            .map(|w| w.absolute)
        {
            let col = ((cursor.x - rect.x) / (rect.width / 5).max(1)).clamp(0, 4) as usize;
            if let Some(&id) = view.items.get(ui.page * OFFLINE_TRADE_PAGE_SIZE + col) {
                if ui.selected_slot == Some(col) {
                    ui.selected_slot = None;
                    return Some(OfflineTradeClickOutcome::RemoveItem(id));
                }
                ui.selected_slot = Some(col);
                return Some(OfflineTradeClickOutcome::SelectSlot(col));
            }
        }
        ui.selected_slot = None;
        return Some(OfflineTradeClickOutcome::Consumed);
    }

    Some(OfflineTradeClickOutcome::Consumed)
}

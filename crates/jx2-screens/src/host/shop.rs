use std::sync::Arc;

use crate::host::trade::{
    ensure_button_idle_frame, ensure_text_height, legacy_grid_cell_at, legacy_grid_cell_rect,
    resolve_item_icon_sprite, set_edit_text, set_text_prop, set_widget_edit, set_widget_enabled,
    set_widget_visible, widget_hit,
};
use crate::minimap::{
    hide_widget, reparent_unlinked_to_root, set_widget_button, strip_missing_sprites,
};
use jx2_app::{
    MerchantShopView, SellQuote, ShopError, ShopRepairMode, SHOP_MAX_BUY_COUNT, SHOP_MIN_BUY_COUNT,
};
use jx2_item::{split_copper, ItemCatalog, ItemKey};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI,
    SpriteKey, UiQuad, UiTextCmd, WidgetFlags, WidgetId, WndClass,
};

use crate::role_select::{panel_clip_rect, prepend_panel_background};

const MODAL_FILL: [u8; 4] = [20, 24, 36, 255];
const MODAL_BORDER: [u8; 4] = [136, 154, 184, 255];

pub(crate) const SHOP_PANEL_HASH: u32 = 0x4A58_3520;
pub(crate) const SHOP_BUY_MODAL_HASH: u32 = 0x4A58_3521;
pub(crate) const SHOP_SELL_MODAL_HASH: u32 = 0x4A58_3522;
pub(crate) const SHOP_REPAIR_MODAL_HASH: u32 = 0x4A58_3523;

pub const LEGACY_SHOP_PANEL_HASH: u32 = 0x8bff_ef9a;
pub const LEGACY_SHOP_BUY_MODAL_HASH: u32 = 0xcbdb_e826;
pub const LEGACY_SHOP_SELL_MODAL_HASH: u32 = 0xd0f9_4be0;
pub const LEGACY_SHOP_REPAIR_MODAL_HASH: u32 = 0xf1f2_3506;

const LEGACY_SHOP_GRID_COLS: u8 = 5;
const LEGACY_SHOP_GRID_ROWS: u8 = 7;

pub(crate) const fn is_shop_panel_hash(hash: u32) -> bool {
    matches!(hash, SHOP_PANEL_HASH | LEGACY_SHOP_PANEL_HASH)
}

pub(crate) const fn is_shop_buy_modal_hash(hash: u32) -> bool {
    matches!(hash, SHOP_BUY_MODAL_HASH | LEGACY_SHOP_BUY_MODAL_HASH)
}

pub(crate) const fn is_shop_sell_modal_hash(hash: u32) -> bool {
    matches!(hash, SHOP_SELL_MODAL_HASH | LEGACY_SHOP_SELL_MODAL_HASH)
}

pub(crate) const fn is_shop_repair_modal_hash(hash: u32) -> bool {
    matches!(hash, SHOP_REPAIR_MODAL_HASH | LEGACY_SHOP_REPAIR_MODAL_HASH)
}

const GRID_COLS: usize = 2;
const GRID_ROWS: usize = 6;
const GRID_X: i32 = 14;
const GRID_Y: i32 = 88;
const CELL_W: i32 = 192;
const CELL_H: i32 = 38;
const CELL_GAP_X: i32 = 8;
const CELL_GAP_Y: i32 = 4;
const PAGINATION_Y: i32 = GRID_Y + GRID_ROWS as i32 * (CELL_H + CELL_GAP_Y) + 4;

const SHOP_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=190\n\
Top=16\n\
Width=420\n\
Height=408\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=14\n\
Top=8\n\
Width=240\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=MERCHANT SHOP\n";

const SHOP_BUY_MODAL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=230\n\
Top=140\n\
Width=340\n\
Height=216\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=14\n\
Top=8\n\
Width=240\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=BUY CONFIRM\n";

const SHOP_SELL_MODAL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=240\n\
Top=150\n\
Width=320\n\
Height=168\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=14\n\
Top=8\n\
Width=240\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=SELL CONFIRM\n";

const SHOP_REPAIR_MODAL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=240\n\
Top=150\n\
Width=320\n\
Height=168\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=14\n\
Top=8\n\
Width=240\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=REPAIR CONFIRM\n";

/// Builds the layout document for `KUiShop` (`SHOP_PANEL_HASH`).
pub(crate) fn shop_panel_layout() -> LayoutDoc {
    parse_layout(SHOP_PANEL_INI, SHOP_PANEL_HASH)
}

/// Builds the layout document for the Buy quantity confirm modal (`SHOP_BUY_MODAL_HASH`).
pub(crate) fn shop_buy_modal_layout() -> LayoutDoc {
    parse_layout(SHOP_BUY_MODAL_INI, SHOP_BUY_MODAL_HASH)
}

/// Builds the layout document for `KUiTradeConfirmSell` (`SHOP_SELL_MODAL_HASH`).
pub(crate) fn shop_sell_modal_layout() -> LayoutDoc {
    parse_layout(SHOP_SELL_MODAL_INI, SHOP_SELL_MODAL_HASH)
}

/// Builds the layout document for `KUiTradeConfirmRepair` (`SHOP_REPAIR_MODAL_HASH`).
pub(crate) fn shop_repair_modal_layout() -> LayoutDoc {
    parse_layout(SHOP_REPAIR_MODAL_INI, SHOP_REPAIR_MODAL_HASH)
}

/// Normalizes `0x8bffef9a` (`KUiShop`) for legacy PAK skinning.
pub(crate) fn prepare_legacy_shop_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_SHOP_PANEL_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if matches!(&*sec.name, "WndTitle") {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        }
    }
    doc
}

/// Normalizes `0xcbdbe826` (`KUiTradeConfirmBuy`) for legacy PAK skinning.
pub(crate) fn prepare_legacy_shop_buy_modal_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_SHOP_BUY_MODAL_HASH;
    reparent_unlinked_to_root(&mut doc, "ImgMain");
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("EditCount") {
            sec.class = WndClass::WndEdit;
            sec.explicit.insert("._WndType", RawValue::text("WndEdit"));
            sec.explicit.insert("MaxLen", RawValue::text("4"));
            sec.explicit.insert("Height", RawValue::text("14"));
        } else if matches!(&*sec.name, "TxtGold" | "TxtSilver" | "TxtCoin") {
            sec.explicit.insert("Height", RawValue::text("14"));
        }
    }
    doc
}

/// Normalizes `0xd0f94be0` (`KUiTradeConfirmSell`) for legacy PAK skinning.
pub(crate) fn prepare_legacy_shop_sell_modal_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_SHOP_SELL_MODAL_HASH;
    reparent_unlinked_to_root(&mut doc, "ImgMain");
    let root_idx = doc.root;
    for (idx, sec) in doc.sections.iter_mut().enumerate() {
        if sec.name.eq_ignore_ascii_case("TxtTotalPrice") {
            if let Some(r) = root_idx {
                if idx != r {
                    sec.parent_index = Some(r);
                    sec.implicit_parent = false;
                }
            }
        }
        if matches!(&*sec.name, "TxtGold" | "TxtSilver" | "TxtCoin") {
            sec.explicit.insert("Height", RawValue::text("14"));
        }
    }
    doc
}

/// Normalizes `0xf1f23506` (`KUiTradeConfirmRepair`) for legacy PAK skinning.
pub(crate) fn prepare_legacy_shop_repair_modal_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_SHOP_REPAIR_MODAL_HASH;
    reparent_unlinked_to_root(&mut doc, "ImgMain");
    doc
}

/// Binds interactive widgets on all 4 legacy Merchant Shop screens and strips missing sprites.
pub(crate) fn bind_legacy_shop_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    match screen.hash {
        LEGACY_SHOP_PANEL_HASH => {
            if let Some(w) = screen.tree.widget_mut(screen.root) {
                if w.class == WndClass::WndWindow {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
            }
            for btn in [
                "CloseBtn",
                "PrePageBtn",
                "NextPageBtn",
                "BuyBtn",
                "SellBtn",
                "RepairBtn",
                "JudgeBtn",
            ] {
                set_widget_button(screen, btn, None);
            }
            set_widget_button(screen, "BtnHelp", Some(""));
            strip_missing_sprites(screen, sprite_exists);
        }
        LEGACY_SHOP_BUY_MODAL_HASH => {
            if let Some(w) = screen.tree.widget_mut(screen.root) {
                if w.class == WndClass::WndWindow {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
            }
            set_widget_edit(screen, "EditCount", "4", false, Some(14));
            for field in ["TxtGold", "TxtSilver", "TxtCoin", "TxtMoneySY"] {
                ensure_text_height(screen, field, 14);
            }
            for hidden in ["TxtMoneySY", "ImgMoneySY", "TxtTotalWeight", "ImgWeight"] {
                hide_widget(screen, hidden);
            }
            for btn in ["BtnIncrease", "BtnDecrease", "BtnOK", "BtnCancel"] {
                set_widget_button(screen, btn, None);
            }
            for btn in ["BtnOK", "BtnCancel"] {
                ensure_button_idle_frame(screen, btn);
            }
            strip_missing_sprites(screen, sprite_exists);
        }
        LEGACY_SHOP_SELL_MODAL_HASH => {
            if let Some(w) = screen.tree.widget_mut(screen.root) {
                if w.class == WndClass::WndWindow {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
            }
            for hidden in ["TxtTotalPrice", "TxtTotalWeight", "ImgWeight"] {
                hide_widget(screen, hidden);
            }
            set_widget_enabled(screen, "BtnIncrease", false);
            set_widget_enabled(screen, "BtnDecrease", false);
            for field in ["TxtGold", "TxtSilver", "TxtCoin"] {
                ensure_text_height(screen, field, 14);
            }
            for btn in ["BtnOK", "BtnCancel"] {
                set_widget_button(screen, btn, None);
                ensure_button_idle_frame(screen, btn);
            }
            strip_missing_sprites(screen, sprite_exists);
        }
        LEGACY_SHOP_REPAIR_MODAL_HASH => {
            if let Some(w) = screen.tree.widget_mut(screen.root) {
                if w.class == WndClass::WndWindow {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
            }
            for btn in ["BtnOK", "BtnCancel"] {
                set_widget_button(screen, btn, None);
                ensure_button_idle_frame(screen, btn);
            }
            strip_missing_sprites(screen, sprite_exists);
        }
        _ => {}
    }
}

/// Syncs dynamic labels and quantity inputs on legacy Merchant Shop screens.
pub(crate) fn sync_legacy_shop_widgets(
    shell: &mut DawnUiShell,
    view: &MerchantShopView,
    ui: &mut ShopUiState,
) {
    for screen in shell.screens_mut() {
        match screen.hash {
            LEGACY_SHOP_PANEL_HASH => {
                set_text_prop(
                    screen,
                    "TxtPageIndex",
                    &format!("{}/{}", view.active_page + 1, view.page_count.max(1)),
                );
                set_text_prop(
                    screen,
                    "TxtCess",
                    &format!("{:.1}%", f64::from(view.cess_permille) / 10.0),
                );
                set_widget_enabled(screen, "PrePageBtn", view.active_page > 0);
                set_widget_enabled(
                    screen,
                    "NextPageBtn",
                    view.page_count > 0 && view.active_page + 1 < view.page_count,
                );
            }
            LEGACY_SHOP_BUY_MODAL_HASH => {
                if let Some(buy) = ui.pending_buy.as_mut() {
                    if let Some(edit_id) = screen.tree.find("EditCount") {
                        let focused = screen.edits().focused() == Some(edit_id);
                        if focused {
                            if let Ok(parsed) = screen.edit_value(edit_id).trim().parse::<u16>() {
                                buy.count = parsed.clamp(SHOP_MIN_BUY_COUNT, SHOP_MAX_BUY_COUNT);
                            }
                        } else {
                            set_edit_text(screen, "EditCount", &buy.count.to_string());
                        }
                    }
                    set_text_prop(screen, "TxtName", &buy.name);
                    let is_coin = buy.coin > 0;
                    for widget in [
                        "ImgGold",
                        "TxtGold",
                        "ImgSliver",
                        "TxtSilver",
                        "ImgCopper",
                        "TxtCoin",
                    ] {
                        set_widget_visible(screen, widget, !is_coin);
                    }
                    for widget in ["ImgMoneySY", "TxtMoneySY"] {
                        set_widget_visible(screen, widget, is_coin);
                    }
                    if is_coin {
                        let total_coin = u64::from(buy.coin).saturating_mul(u64::from(buy.count));
                        set_text_prop(screen, "TxtMoneySY", &total_coin.to_string());
                    } else {
                        let total =
                            u64::from(buy.unit_price_copper).saturating_mul(u64::from(buy.count));
                        let d = split_copper(i32::try_from(total).unwrap_or(i32::MAX));
                        set_text_prop(screen, "TxtGold", &d.gold.to_string());
                        set_text_prop(screen, "TxtSilver", &d.silver.to_string());
                        set_text_prop(screen, "TxtCoin", &d.copper.to_string());
                    }
                }
            }
            LEGACY_SHOP_SELL_MODAL_HASH => {
                if let Some(sell) = ui.pending_sell.as_ref() {
                    set_text_prop(screen, "TxtName", &sell.name);
                    set_text_prop(screen, "EditCount", &sell.stack_count.to_string());
                    let net_i32 = i32::try_from(sell.quote.net_copper).unwrap_or(i32::MAX);
                    let d = split_copper(net_i32);
                    set_text_prop(screen, "TxtGold", &d.gold.to_string());
                    set_text_prop(screen, "TxtSilver", &d.silver.to_string());
                    set_text_prop(screen, "TxtCoin", &d.copper.to_string());
                }
            }
            LEGACY_SHOP_REPAIR_MODAL_HASH => {
                if let Some(repair) = ui.pending_repair.as_ref() {
                    set_text_prop(screen, "TxtName", &repair.name);
                    if let Some(cost) = ui.pending_repair_cost_copper {
                        let d = split_copper(i32::try_from(cost).unwrap_or(i32::MAX));
                        set_text_prop(screen, "TxtPriceGold", &d.gold.to_string());
                        set_text_prop(screen, "TxtPriceSilver", &d.silver.to_string());
                        set_text_prop(screen, "TxtPriceCopper", &d.copper.to_string());
                    } else {
                        set_text_prop(screen, "TxtPriceGold", "");
                        set_text_prop(screen, "TxtPriceSilver", "");
                        set_text_prop(screen, "TxtPriceCopper", "");
                    }
                }
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ShopMode {
    #[default]
    Buy,
    Sell,
    Repair,
    Identify,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingShopBuy {
    pub buy_idx: u8,
    pub name: String,
    pub unit_price_copper: u32,
    pub coin: u32,
    pub count: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingShopSell {
    pub item_id: u32,
    pub name: String,
    pub stack_count: u16,
    pub quote: SellQuote,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingShopRepair {
    pub item_id: u32,
    pub name: String,
    pub room: u8,
    pub x: u8,
    pub y: u8,
    pub mode: ShopRepairMode,
}

#[derive(Debug, Default)]
pub(crate) struct ShopUiState {
    pub prev_is_open: bool,
    pub prev_shop_key: Option<(u16, u16)>,
    pub mode: ShopMode,
    pub pending_buy: Option<PendingShopBuy>,
    pub pending_sell: Option<PendingShopSell>,
    pub pending_repair: Option<PendingShopRepair>,
    pub pending_repair_cost_copper: Option<u32>,
    pub status_banner: Option<String>,
    pub modal_status_banner: Option<String>,
}

impl ShopUiState {
    pub(crate) fn clear_modals(&mut self) {
        self.pending_buy = None;
        self.pending_sell = None;
        self.pending_repair = None;
        self.pending_repair_cost_copper = None;
        self.modal_status_banner = None;
    }

    pub(crate) fn reset_closed(&mut self) {
        self.prev_is_open = false;
        self.prev_shop_key = None;
        self.mode = ShopMode::Buy;
        self.clear_modals();
        self.status_banner = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShopClickOutcome {
    Consumed,
    ClosePanel,
    SetMode(ShopMode),
    PrevPage,
    NextPage,
    OpenBuyModal(u8),
    ConfirmBuy,
    CancelBuyModal,
    ConfirmSell,
    CancelSellModal,
    ConfirmRepair,
    CancelRepairModal,
    OpenHelp,
}

#[derive(Debug, Clone, Copy)]
enum ShopButtonKind {
    StepBuyCount(i32),
    SetBuyCount(u16),
    Outcome(ShopClickOutcome),
}

struct ShopButton {
    label: String,
    kind: ShopButtonKind,
    enabled: bool,
    active: bool,
    rect: RectI,
    scissor: RectI,
}

pub(crate) fn format_copper(amount: i32) -> String {
    let denom = split_copper(amount);
    format!("{}g {}s {}c", denom.gold, denom.silver, denom.copper)
}

pub(crate) fn format_shop_error(err: ShopError) -> String {
    match err {
        ShopError::Disconnected => "Disconnected: cannot send shop command".to_owned(),
        ShopError::ItemsNotConfigured => "Inventory not ready for shop".to_owned(),
        ShopError::CatalogNotConfigured => "Shop catalog not configured".to_owned(),
        ShopError::NotOpen => "Merchant shop is not open".to_owned(),
        ShopError::InvalidCount => "Buy quantity must be 1..=1000".to_owned(),
        ShopError::ItemNotFound => "Item not found in shop or bag".to_owned(),
        ShopError::ItemNotSellable => "Item must be in Bag to sell".to_owned(),
        ShopError::ItemNotRepairable => "Item does not need repair".to_owned(),
        ShopError::InvalidLocation => "Invalid repair slot".to_owned(),
        ShopError::CoinCurrencyUnsupported => "Coin items unavailable (U-3)".to_owned(),
        ShopError::InsufficientSilver => "Insufficient bag silver".to_owned(),
        ShopError::InsufficientCoins => "Insufficient bag coins".to_owned(),
    }
}

fn clipped_rect(root: RectI, panel_clip: RectI, x: i32, y: i32, w: i32, h: i32) -> (RectI, RectI) {
    let rect = RectI::new(root.x + x, root.y + y, w, h);
    let scissor = rect.intersect(&panel_clip);
    (rect, scissor)
}

fn push_text(
    part: &mut DrawList,
    widget: WidgetId,
    text: Arc<str>,
    color: [u8; 3],
    rect: RectI,
    scissor: RectI,
) {
    part.items.push(DrawItem::Text(UiTextCmd {
        widget,
        text,
        font: 12,
        color,
        border: None,
        rect,
        h_align: 0,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

fn push_button(
    out: &mut Vec<ShopButton>,
    root: RectI,
    panel_clip: RectI,
    bounds: (i32, i32, i32, i32),
    label: &str,
    kind: ShopButtonKind,
    enabled: bool,
) {
    push_toggle_button(out, root, panel_clip, bounds, label, kind, (enabled, false));
}

fn push_toggle_button(
    out: &mut Vec<ShopButton>,
    root: RectI,
    panel_clip: RectI,
    bounds: (i32, i32, i32, i32),
    label: &str,
    kind: ShopButtonKind,
    state: (bool, bool),
) {
    let (enabled, active) = state;
    let (rect, scissor) = clipped_rect(root, panel_clip, bounds.0, bounds.1, bounds.2, bounds.3);
    if !scissor.is_empty() {
        out.push(ShopButton {
            label: label.to_owned(),
            kind,
            enabled,
            active,
            rect,
            scissor,
        });
    }
}

fn grid_cell_rect(root: RectI, panel_clip: RectI, slot_idx: usize) -> (RectI, RectI) {
    let col = (slot_idx % GRID_COLS) as i32;
    let row = (slot_idx / GRID_COLS) as i32;
    let x = GRID_X + col * (CELL_W + CELL_GAP_X);
    let y = GRID_Y + row * (CELL_H + CELL_GAP_Y);
    clipped_rect(root, panel_clip, x, y, CELL_W, CELL_H)
}

fn shop_panel_buttons(
    root: RectI,
    panel_clip: RectI,
    view: &MerchantShopView,
    ui: &ShopUiState,
) -> Vec<ShopButton> {
    let mut out = Vec::new();
    push_button(
        &mut out,
        root,
        panel_clip,
        (342, 8, 64, 22),
        "CLOSE",
        ShopButtonKind::Outcome(ShopClickOutcome::ClosePanel),
        true,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (278, 8, 56, 22),
        "HELP",
        ShopButtonKind::Outcome(ShopClickOutcome::OpenHelp),
        true,
    );
    push_toggle_button(
        &mut out,
        root,
        panel_clip,
        (14, 58, 90, 24),
        "BUY",
        ShopButtonKind::Outcome(ShopClickOutcome::SetMode(ShopMode::Buy)),
        (true, ui.mode == ShopMode::Buy),
    );
    push_toggle_button(
        &mut out,
        root,
        panel_clip,
        (112, 58, 90, 24),
        "SELL",
        ShopButtonKind::Outcome(ShopClickOutcome::SetMode(ShopMode::Sell)),
        (true, ui.mode == ShopMode::Sell),
    );
    push_toggle_button(
        &mut out,
        root,
        panel_clip,
        (210, 58, 90, 24),
        "REPAIR",
        ShopButtonKind::Outcome(ShopClickOutcome::SetMode(ShopMode::Repair)),
        (true, ui.mode == ShopMode::Repair),
    );
    let identify_next = if ui.mode == ShopMode::Identify {
        ShopMode::Buy
    } else {
        ShopMode::Identify
    };
    push_toggle_button(
        &mut out,
        root,
        panel_clip,
        (308, 58, 98, 24),
        "IDENTIFY",
        ShopButtonKind::Outcome(ShopClickOutcome::SetMode(identify_next)),
        (true, ui.mode == ShopMode::Identify),
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (14, PAGINATION_Y, 80, 24),
        "PREV",
        ShopButtonKind::Outcome(ShopClickOutcome::PrevPage),
        view.active_page > 0,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (230, PAGINATION_Y, 80, 24),
        "NEXT",
        ShopButtonKind::Outcome(ShopClickOutcome::NextPage),
        view.page_count > 0 && view.active_page + 1 < view.page_count,
    );
    out
}

fn buy_modal_buttons(root: RectI, panel_clip: RectI) -> Vec<ShopButton> {
    let mut out = Vec::new();
    for (label, bounds, kind) in [
        ("-10", (14, 104, 46, 24), ShopButtonKind::StepBuyCount(-10)),
        ("-1", (66, 104, 46, 24), ShopButtonKind::StepBuyCount(-1)),
        ("+1", (118, 104, 46, 24), ShopButtonKind::StepBuyCount(1)),
        ("+10", (170, 104, 46, 24), ShopButtonKind::StepBuyCount(10)),
        (
            "MIN",
            (222, 104, 48, 24),
            ShopButtonKind::SetBuyCount(SHOP_MIN_BUY_COUNT),
        ),
        (
            "MAX",
            (276, 104, 48, 24),
            ShopButtonKind::SetBuyCount(SHOP_MAX_BUY_COUNT),
        ),
        (
            "CONFIRM BUY",
            (14, 144, 148, 26),
            ShopButtonKind::Outcome(ShopClickOutcome::ConfirmBuy),
        ),
        (
            "CANCEL",
            (176, 144, 148, 26),
            ShopButtonKind::Outcome(ShopClickOutcome::CancelBuyModal),
        ),
    ] {
        push_button(&mut out, root, panel_clip, bounds, label, kind, true);
    }
    out
}

fn sell_modal_buttons(root: RectI, panel_clip: RectI) -> Vec<ShopButton> {
    let mut out = Vec::new();
    push_button(
        &mut out,
        root,
        panel_clip,
        (14, 96, 138, 26),
        "CONFIRM SELL",
        ShopButtonKind::Outcome(ShopClickOutcome::ConfirmSell),
        true,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (168, 96, 138, 26),
        "CANCEL",
        ShopButtonKind::Outcome(ShopClickOutcome::CancelSellModal),
        true,
    );
    out
}

fn repair_modal_buttons(root: RectI, panel_clip: RectI) -> Vec<ShopButton> {
    let mut out = Vec::new();
    push_button(
        &mut out,
        root,
        panel_clip,
        (14, 96, 138, 26),
        "CONFIRM REPAIR",
        ShopButtonKind::Outcome(ShopClickOutcome::ConfirmRepair),
        true,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (168, 96, 138, 26),
        "CANCEL",
        ShopButtonKind::Outcome(ShopClickOutcome::CancelRepairModal),
        true,
    );
    out
}

fn draw_button_list(part: &mut DrawList, widget: WidgetId, buttons: &[ShopButton]) {
    for btn in buttons {
        let (bg, border, fg) = if !btn.enabled {
            ([30, 32, 38, 220], [84, 88, 98, 220], [128, 132, 140])
        } else if btn.active {
            ([64, 90, 128, 245], [240, 212, 128, 255], [255, 244, 200])
        } else {
            ([44, 52, 68, 240], [160, 174, 198, 255], [242, 242, 246])
        };
        append_solid_box(part, widget, btn.rect, bg, border, btn.scissor);
        let label_rect = RectI::new(
            btn.rect.x + 6,
            btn.rect.y,
            (btn.rect.width - 12).max(1),
            btn.rect.height,
        );
        push_text(
            part,
            widget,
            Arc::from(btn.label.as_str()),
            fg,
            label_rect,
            btn.scissor,
        );
    }
}

fn draw_legacy_shop_grid(
    part: &mut DrawList,
    screen: &OpenScreen,
    panel_clip: RectI,
    view: &MerchantShopView,
    catalog: Option<&ItemCatalog>,
    sprite_exists: &mut impl FnMut(u32) -> bool,
) {
    let Some(grid_id) = screen.tree.find("ItemBox") else {
        return;
    };
    let Some(grid_w) = screen.tree.widget(grid_id) else {
        return;
    };
    if grid_w.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let grid_rect = grid_w.absolute;
    let max_slots = usize::from(LEGACY_SHOP_GRID_COLS) * usize::from(LEGACY_SHOP_GRID_ROWS);
    for (idx, entry) in view.page_items.iter().take(max_slots).enumerate() {
        let col = (idx % usize::from(LEGACY_SHOP_GRID_COLS)) as u8;
        let row = (idx / usize::from(LEGACY_SHOP_GRID_COLS)) as u8;
        let (rect, scissor) = legacy_grid_cell_rect(
            grid_rect,
            panel_clip,
            LEGACY_SHOP_GRID_COLS,
            LEGACY_SHOP_GRID_ROWS,
            col,
            row,
        );
        if scissor.is_empty() {
            continue;
        }
        let key = ItemKey {
            genre: entry.genre,
            detail: entry.detail,
            particular: entry.particular,
        };
        let sprite = resolve_item_icon_sprite(catalog, key, &mut *sprite_exists);
        if sprite != SpriteKey::SOLID {
            part.items.push(DrawItem::Quad(UiQuad {
                widget: grid_id,
                key: sprite,
                dst: rect,
                tint: [255, 255, 255, 255],
                scissor,
                stretch: true,
                src: None,
            }));
            part.stats.quads += 1;
        } else {
            append_solid_box(
                part,
                grid_id,
                rect,
                [38, 50, 72, 220],
                [136, 164, 202, 255],
                scissor,
            );
            let label = format!("#{}", entry.goods_id);
            push_text(
                part,
                grid_id,
                Arc::from(label.as_str()),
                [236, 240, 248],
                rect,
                scissor,
            );
        }
    }
}

pub(crate) fn draw_shop_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &MerchantShopView,
    ui: &ShopUiState,
    catalog: Option<&ItemCatalog>,
    mut sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash == LEGACY_SHOP_PANEL_HASH {
        let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };
        draw_legacy_shop_grid(part, screen, panel_clip, view, catalog, &mut sprite_exists);
        if let Some(status) = ui.status_banner.as_deref() {
            let (rect, scissor) = clipped_rect(
                root,
                panel_clip,
                8,
                (root.height - 20).max(4),
                (root.width - 16).max(1),
                16,
            );
            if !scissor.is_empty() {
                push_text(
                    part,
                    screen.root,
                    Arc::from(status),
                    [255, 148, 148],
                    rect,
                    scissor,
                );
            }
        }
        return;
    }

    let Some((root, panel_clip)) = prepend_panel_background(
        screen,
        part,
        viewport,
        [18, 22, 32, 255],
        [104, 118, 142, 255],
    ) else {
        return;
    };

    let mode_text = match ui.mode {
        ShopMode::Buy => "BUY",
        ShopMode::Sell => "SELL (click Bag)",
        ShopMode::Repair => "REPAIR (click Bag)",
        ShopMode::Identify => "IDENTIFY (click Bag)",
    };
    let (info_rect, info_clip) = clipped_rect(root, panel_clip, 14, 34, 392, 18);
    if !info_clip.is_empty() {
        let label = format!(
            "Shop #{}  Rate: {}%  Mode: {}",
            view.shop_id, view.price_rate, mode_text
        );
        push_text(
            part,
            screen.root,
            Arc::from(label.as_str()),
            [236, 220, 152],
            info_rect,
            info_clip,
        );
    }

    let max_slots = GRID_COLS * GRID_ROWS;
    for slot_idx in 0..max_slots {
        let (rect, scissor) = grid_cell_rect(root, panel_clip, slot_idx);
        if scissor.is_empty() {
            continue;
        }
        let item = view.page_items.get(slot_idx);
        let (bg, border) = match item {
            Some(_) => ([38, 50, 72, 232], [136, 164, 202, 255]),
            None => ([24, 28, 36, 205], [68, 76, 92, 210]),
        };
        append_solid_box(part, screen.root, rect, bg, border, scissor);

        if let Some(entry) = item {
            let title = if entry.name.is_empty() {
                format!("Goods #{}", entry.goods_id)
            } else {
                entry.name.clone()
            };
            let title_rect = RectI::new(rect.x + 6, rect.y + 3, (rect.width - 12).max(1), 16);
            push_text(
                part,
                screen.root,
                Arc::from(title.as_str()),
                [236, 240, 248],
                title_rect,
                scissor,
            );

            let price_line = if entry.coin > 0 {
                format!("{} Xu", entry.coin)
            } else {
                let signed_price = i32::try_from(entry.unit_price_copper).unwrap_or(i32::MAX);
                format_copper(signed_price)
            };
            let price_rect = RectI::new(rect.x + 6, rect.y + 21, (rect.width - 12).max(1), 16);
            push_text(
                part,
                screen.root,
                Arc::from(price_line.as_str()),
                [248, 216, 124],
                price_rect,
                scissor,
            );
        }
    }

    let (page_rect, page_clip) = clipped_rect(root, panel_clip, 102, PAGINATION_Y + 2, 120, 20);
    if !page_clip.is_empty() {
        let total_pages = view.page_count.max(1);
        let page_label = format!("Page {}/{}", view.active_page + 1, total_pages);
        push_text(
            part,
            screen.root,
            Arc::from(page_label.as_str()),
            [220, 228, 240],
            page_rect,
            page_clip,
        );
    }

    let (bag_rect, bag_clip) = clipped_rect(root, panel_clip, 14, PAGINATION_Y + 27, 240, 18);
    if !bag_clip.is_empty() {
        let bag_label = format!("Bag: {}", format_copper(view.bag_silver));
        push_text(
            part,
            screen.root,
            Arc::from(bag_label.as_str()),
            [208, 220, 236],
            bag_rect,
            bag_clip,
        );
    }

    let buttons = shop_panel_buttons(root, panel_clip, view, ui);
    draw_button_list(part, screen.root, &buttons);

    if let Some(status) = ui.status_banner.as_deref() {
        let (rect, scissor) = clipped_rect(root, panel_clip, 14, PAGINATION_Y + 45, 392, 18);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(status),
                [255, 148, 148],
                rect,
                scissor,
            );
        }
    }
}

pub(crate) fn draw_buy_modal_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &MerchantShopView,
    ui: &ShopUiState,
) {
    if screen.hash == LEGACY_SHOP_BUY_MODAL_HASH {
        let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };
        if let Some(err) = ui.modal_status_banner.as_deref() {
            let (rect, scissor) = clipped_rect(
                root,
                panel_clip,
                4,
                (root.height - 16).max(2),
                (root.width - 8).max(1),
                14,
            );
            if !scissor.is_empty() {
                push_text(
                    part,
                    screen.root,
                    Arc::from(err),
                    [255, 148, 148],
                    rect,
                    scissor,
                );
            }
        }
        return;
    }

    let Some((root, panel_clip)) =
        prepend_panel_background(screen, part, viewport, MODAL_FILL, MODAL_BORDER)
    else {
        return;
    };
    if let Some(buy) = ui.pending_buy.as_ref() {
        let (name_rect, name_clip) = clipped_rect(root, panel_clip, 14, 34, 312, 18);
        if !name_clip.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(buy.name.as_str()),
                [242, 244, 248],
                name_rect,
                name_clip,
            );
        }

        let (unit_rect, unit_clip) = clipped_rect(root, panel_clip, 14, 56, 312, 18);
        if !unit_clip.is_empty() {
            let label = if buy.coin > 0 {
                format!("Unit: {} Xu   Qty: {}", buy.coin, buy.count)
            } else {
                let unit_i32 = i32::try_from(buy.unit_price_copper).unwrap_or(i32::MAX);
                format!("Unit: {}   Qty: {}", format_copper(unit_i32), buy.count)
            };
            push_text(
                part,
                screen.root,
                Arc::from(label.as_str()),
                [236, 220, 152],
                unit_rect,
                unit_clip,
            );
        }

        let (total_rect, total_clip) = clipped_rect(root, panel_clip, 14, 78, 312, 18);
        if !total_clip.is_empty() {
            let label = if buy.coin > 0 {
                let total_coin = u64::from(buy.coin).saturating_mul(u64::from(buy.count));
                format!("Total: {total_coin} Xu")
            } else {
                let total = u64::from(buy.unit_price_copper).saturating_mul(u64::from(buy.count));
                let total_i32 = i32::try_from(total).unwrap_or(i32::MAX);
                format!(
                    "Total: {}   Bag: {}",
                    format_copper(total_i32),
                    format_copper(view.bag_silver)
                )
            };
            push_text(
                part,
                screen.root,
                Arc::from(label.as_str()),
                [208, 220, 236],
                total_rect,
                total_clip,
            );
        }
    }

    let buttons = buy_modal_buttons(root, panel_clip);
    draw_button_list(part, screen.root, &buttons);

    if let Some(err) = ui.modal_status_banner.as_deref() {
        let (rect, scissor) = clipped_rect(root, panel_clip, 14, 180, 312, 18);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(err),
                [255, 148, 148],
                rect,
                scissor,
            );
        }
    }
}

pub(crate) fn draw_sell_modal_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    ui: &ShopUiState,
) {
    if screen.hash == LEGACY_SHOP_SELL_MODAL_HASH {
        let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };
        if let Some(err) = ui.modal_status_banner.as_deref() {
            let (rect, scissor) = clipped_rect(
                root,
                panel_clip,
                4,
                (root.height - 16).max(2),
                (root.width - 8).max(1),
                14,
            );
            if !scissor.is_empty() {
                push_text(
                    part,
                    screen.root,
                    Arc::from(err),
                    [255, 148, 148],
                    rect,
                    scissor,
                );
            }
        }
        return;
    }

    let Some((root, panel_clip)) =
        prepend_panel_background(screen, part, viewport, MODAL_FILL, MODAL_BORDER)
    else {
        return;
    };
    if let Some(sell) = ui.pending_sell.as_ref() {
        let (item_rect, item_clip) = clipped_rect(root, panel_clip, 14, 38, 292, 18);
        if !item_clip.is_empty() {
            let label = format!("Sell: {} (x{})", sell.name, sell.stack_count);
            push_text(
                part,
                screen.root,
                Arc::from(label.as_str()),
                [242, 244, 248],
                item_rect,
                item_clip,
            );
        }
        let (quote_rect, quote_clip) = clipped_rect(root, panel_clip, 14, 58, 292, 18);
        if !quote_clip.is_empty() {
            let net_i32 = i32::try_from(sell.quote.net_copper).unwrap_or(i32::MAX);
            let quote_label = if sell.quote.tax_copper > 0 {
                let tax_i32 = i32::try_from(sell.quote.tax_copper).unwrap_or(i32::MAX);
                format!(
                    "Receive: {} (Tax: {})",
                    format_copper(net_i32),
                    format_copper(tax_i32)
                )
            } else {
                format!("Receive: {}", format_copper(net_i32))
            };
            push_text(
                part,
                screen.root,
                Arc::from(quote_label.as_str()),
                [236, 220, 152],
                quote_rect,
                quote_clip,
            );
        }
        let (warn_rect, warn_clip) = clipped_rect(root, panel_clip, 14, 76, 292, 18);
        if !warn_clip.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from("Item will be permanently sold."),
                [236, 200, 140],
                warn_rect,
                warn_clip,
            );
        }
    }

    let buttons = sell_modal_buttons(root, panel_clip);
    draw_button_list(part, screen.root, &buttons);

    if let Some(err) = ui.modal_status_banner.as_deref() {
        let (rect, scissor) = clipped_rect(root, panel_clip, 14, 132, 292, 18);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(err),
                [255, 148, 148],
                rect,
                scissor,
            );
        }
    }
}

pub(crate) fn draw_repair_modal_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    ui: &ShopUiState,
) {
    if screen.hash == LEGACY_SHOP_REPAIR_MODAL_HASH {
        let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
            return;
        };
        if let Some(err) = ui.modal_status_banner.as_deref() {
            let (rect, scissor) = clipped_rect(
                root,
                panel_clip,
                4,
                (root.height - 16).max(2),
                (root.width - 8).max(1),
                14,
            );
            if !scissor.is_empty() {
                push_text(
                    part,
                    screen.root,
                    Arc::from(err),
                    [255, 148, 148],
                    rect,
                    scissor,
                );
            }
        }
        return;
    }

    let Some((root, panel_clip)) =
        prepend_panel_background(screen, part, viewport, MODAL_FILL, MODAL_BORDER)
    else {
        return;
    };
    if let Some(repair) = ui.pending_repair.as_ref() {
        let (item_rect, item_clip) = clipped_rect(root, panel_clip, 14, 38, 292, 18);
        if !item_clip.is_empty() {
            let label = format!("Repair: {} (Bag {},{})", repair.name, repair.x, repair.y);
            push_text(
                part,
                screen.root,
                Arc::from(label.as_str()),
                [242, 244, 248],
                item_rect,
                item_clip,
            );
        }
        let (mode_rect, mode_clip) = clipped_rect(root, panel_clip, 14, 60, 292, 18);
        if !mode_clip.is_empty() {
            let cost_text = match ui.pending_repair_cost_copper {
                Some(cost) => {
                    let cost_i32 = i32::try_from(cost).unwrap_or(i32::MAX);
                    format!("Mode: Normal  Cost: {}", format_copper(cost_i32))
                }
                None => "Mode: Normal  Cost: --".to_owned(),
            };
            push_text(
                part,
                screen.root,
                Arc::from(cost_text.as_str()),
                [208, 220, 236],
                mode_rect,
                mode_clip,
            );
        }
    }

    let buttons = repair_modal_buttons(root, panel_clip);
    draw_button_list(part, screen.root, &buttons);

    if let Some(err) = ui.modal_status_banner.as_deref() {
        let (rect, scissor) = clipped_rect(root, panel_clip, 14, 132, 292, 18);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(err),
                [255, 148, 148],
                rect,
                scissor,
            );
        }
    }
}

fn topmost_screen_matching(
    shell: &DawnUiShell,
    cursor: PointI,
    pred: impl Fn(u32) -> bool,
) -> Option<&OpenScreen> {
    for screen in shell.screens().iter().rev() {
        if !shell.accepts_input(screen.id) {
            break;
        }
        if screen.tree.hit_test(cursor).is_some() {
            return pred(screen.hash).then_some(screen);
        }
    }
    None
}

pub(crate) fn shop_cell_at(
    shell: &DawnUiShell,
    cursor: PointI,
    item_count: usize,
) -> Option<usize> {
    let screen = topmost_screen_matching(shell, cursor, is_shop_panel_hash)?;
    if screen.hash == LEGACY_SHOP_PANEL_HASH {
        let grid_id = screen.tree.find("ItemBox")?;
        let grid_w = screen.tree.widget(grid_id)?;
        if grid_w.flags.contains(WidgetFlags::HIDDEN) {
            return None;
        }
        let (col, row) = legacy_grid_cell_at(
            grid_w.absolute,
            LEGACY_SHOP_GRID_COLS,
            LEGACY_SHOP_GRID_ROWS,
            cursor,
        )?;
        let idx = usize::from(row) * usize::from(LEGACY_SHOP_GRID_COLS) + usize::from(col);
        return (idx < item_count).then_some(idx);
    }
    let (root, panel_clip) = panel_clip_rect(screen, shell.viewport())?;
    let slots = item_count.min(GRID_COLS * GRID_ROWS);
    for slot_idx in 0..slots {
        let (_rect, scissor) = grid_cell_rect(root, panel_clip, slot_idx);
        if !scissor.is_empty() && scissor.contains(cursor) {
            return Some(slot_idx);
        }
    }
    None
}

pub(crate) fn handle_shop_click(
    shell: &DawnUiShell,
    view: &MerchantShopView,
    cursor: PointI,
    ui: &mut ShopUiState,
) -> Option<ShopClickOutcome> {
    let viewport = shell.viewport();

    if let Some(modal) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| is_shop_buy_modal_hash(s.hash))
    {
        if shell.accepts_input(modal.id) {
            let (root, panel_clip) = panel_clip_rect(modal, viewport)?;
            if !panel_clip.contains(cursor) {
                return None;
            }
            if modal.hash == LEGACY_SHOP_BUY_MODAL_HASH {
                if widget_hit(modal, "EditCount", cursor) {
                    return None;
                }
                if widget_hit(modal, "BtnCancel", cursor) {
                    return Some(ShopClickOutcome::CancelBuyModal);
                }
                if widget_hit(modal, "BtnIncrease", cursor) {
                    if let Some(buy) = ui.pending_buy.as_mut() {
                        buy.count = buy
                            .count
                            .saturating_add(1)
                            .clamp(SHOP_MIN_BUY_COUNT, SHOP_MAX_BUY_COUNT);
                        ui.modal_status_banner = None;
                    }
                    return Some(ShopClickOutcome::Consumed);
                }
                if widget_hit(modal, "BtnDecrease", cursor) {
                    if let Some(buy) = ui.pending_buy.as_mut() {
                        buy.count = buy
                            .count
                            .saturating_sub(1)
                            .clamp(SHOP_MIN_BUY_COUNT, SHOP_MAX_BUY_COUNT);
                        ui.modal_status_banner = None;
                    }
                    return Some(ShopClickOutcome::Consumed);
                }
                if widget_hit(modal, "BtnOK", cursor) {
                    if let Some(buy) = ui.pending_buy.as_mut() {
                        if let Some(id) = modal.tree.find("EditCount") {
                            if let Ok(parsed) = modal.edit_value(id).trim().parse::<u16>() {
                                buy.count = parsed.clamp(SHOP_MIN_BUY_COUNT, SHOP_MAX_BUY_COUNT);
                            }
                        }
                    }
                    return Some(ShopClickOutcome::ConfirmBuy);
                }
                return Some(ShopClickOutcome::Consumed);
            }
            for btn in buy_modal_buttons(root, panel_clip) {
                if btn.scissor.contains(cursor) {
                    if !btn.enabled {
                        return Some(ShopClickOutcome::Consumed);
                    }
                    match btn.kind {
                        ShopButtonKind::StepBuyCount(delta) => {
                            if let Some(buy) = ui.pending_buy.as_mut() {
                                let next = (i32::from(buy.count) + delta).clamp(
                                    i32::from(SHOP_MIN_BUY_COUNT),
                                    i32::from(SHOP_MAX_BUY_COUNT),
                                );
                                buy.count = next as u16;
                                ui.modal_status_banner = None;
                            }
                            return Some(ShopClickOutcome::Consumed);
                        }
                        ShopButtonKind::SetBuyCount(count) => {
                            if let Some(buy) = ui.pending_buy.as_mut() {
                                buy.count = count.clamp(SHOP_MIN_BUY_COUNT, SHOP_MAX_BUY_COUNT);
                                ui.modal_status_banner = None;
                            }
                            return Some(ShopClickOutcome::Consumed);
                        }
                        ShopButtonKind::Outcome(outcome) => return Some(outcome),
                    }
                }
            }
            return Some(ShopClickOutcome::Consumed);
        }
    }

    if let Some(modal) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| is_shop_sell_modal_hash(s.hash))
    {
        if shell.accepts_input(modal.id) {
            let (root, panel_clip) = panel_clip_rect(modal, viewport)?;
            if !panel_clip.contains(cursor) {
                return None;
            }
            if modal.hash == LEGACY_SHOP_SELL_MODAL_HASH {
                if widget_hit(modal, "BtnCancel", cursor) {
                    return Some(ShopClickOutcome::CancelSellModal);
                }
                if widget_hit(modal, "BtnOK", cursor) {
                    return Some(ShopClickOutcome::ConfirmSell);
                }
                return Some(ShopClickOutcome::Consumed);
            }
            for btn in sell_modal_buttons(root, panel_clip) {
                if btn.scissor.contains(cursor) {
                    if let ShopButtonKind::Outcome(outcome) = btn.kind {
                        return Some(outcome);
                    }
                }
            }
            return Some(ShopClickOutcome::Consumed);
        }
    }

    if let Some(modal) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| is_shop_repair_modal_hash(s.hash))
    {
        if shell.accepts_input(modal.id) {
            let (root, panel_clip) = panel_clip_rect(modal, viewport)?;
            if !panel_clip.contains(cursor) {
                return None;
            }
            if modal.hash == LEGACY_SHOP_REPAIR_MODAL_HASH {
                if widget_hit(modal, "BtnCancel", cursor) {
                    return Some(ShopClickOutcome::CancelRepairModal);
                }
                if widget_hit(modal, "BtnOK", cursor) {
                    return Some(ShopClickOutcome::ConfirmRepair);
                }
                return Some(ShopClickOutcome::Consumed);
            }
            for btn in repair_modal_buttons(root, panel_clip) {
                if btn.scissor.contains(cursor) {
                    if let ShopButtonKind::Outcome(outcome) = btn.kind {
                        return Some(outcome);
                    }
                }
            }
            return Some(ShopClickOutcome::Consumed);
        }
    }

    let screen = topmost_screen_matching(shell, cursor, is_shop_panel_hash)?;
    let (root, panel_clip) = panel_clip_rect(screen, viewport)?;
    if !panel_clip.contains(cursor) {
        return None;
    }

    if screen.hash == LEGACY_SHOP_PANEL_HASH {
        if widget_hit(screen, "CloseBtn", cursor) {
            return Some(ShopClickOutcome::ClosePanel);
        }
        if widget_hit(screen, "PrePageBtn", cursor) && view.active_page > 0 {
            return Some(ShopClickOutcome::PrevPage);
        }
        if widget_hit(screen, "NextPageBtn", cursor)
            && view.page_count > 0
            && view.active_page + 1 < view.page_count
        {
            return Some(ShopClickOutcome::NextPage);
        }
        if widget_hit(screen, "BuyBtn", cursor) {
            return Some(ShopClickOutcome::SetMode(ShopMode::Buy));
        }
        if widget_hit(screen, "SellBtn", cursor) {
            return Some(ShopClickOutcome::SetMode(ShopMode::Sell));
        }
        if widget_hit(screen, "RepairBtn", cursor) {
            return Some(ShopClickOutcome::SetMode(ShopMode::Repair));
        }
        if widget_hit(screen, "JudgeBtn", cursor) {
            let next = if ui.mode == ShopMode::Identify {
                ShopMode::Buy
            } else {
                ShopMode::Identify
            };
            return Some(ShopClickOutcome::SetMode(next));
        }
        if widget_hit(screen, "BtnHelp", cursor) {
            return Some(ShopClickOutcome::OpenHelp);
        }
        if ui.mode == ShopMode::Buy {
            if let Some(slot_idx) = shop_cell_at(shell, cursor, view.page_items.len()) {
                if let Some(entry) = view.page_items.get(slot_idx) {
                    return Some(ShopClickOutcome::OpenBuyModal(entry.buy_idx));
                }
            }
        }
        return Some(ShopClickOutcome::Consumed);
    }

    for btn in shop_panel_buttons(root, panel_clip, view, ui) {
        if btn.scissor.contains(cursor) {
            if !btn.enabled {
                return Some(ShopClickOutcome::Consumed);
            }
            if let ShopButtonKind::Outcome(outcome) = btn.kind {
                return Some(outcome);
            }
        }
    }

    if ui.mode == ShopMode::Buy {
        if let Some(slot_idx) = shop_cell_at(shell, cursor, view.page_items.len()) {
            if let Some(entry) = view.page_items.get(slot_idx) {
                return Some(ShopClickOutcome::OpenBuyModal(entry.buy_idx));
            }
        }
    }

    Some(ShopClickOutcome::Consumed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_app::MerchantShopItemView;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::{item_screen_layouts, LayoutLoader};

    const OVERLAY_HASH: u32 = 0x4A58_9922;

    fn test_shell_with_overlay() -> DawnUiShell {
        let [_, f4] = item_screen_layouts(&[]);
        let overlay = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=640\nHeight=500\n",
            OVERLAY_HASH,
        );
        DawnUiShell::new(
            LayoutLoader::from_docs(vec![f4, shop_panel_layout(), overlay]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        )
    }

    #[test]
    fn f4_and_shop_cell_hit_testing_rejects_occluding_topmost_screen() {
        use jx2_ui::{f4_bag_cell_at, F4_INVENTORY_HASH};
        let mut shell = test_shell_with_overlay();
        assert!(shell.open(F4_INVENTORY_HASH));
        assert!(shell.open(SHOP_PANEL_HASH));

        let f4_cell_0_0 = PointI::new(47, 89);
        let screen = shell.screens().last().unwrap();
        let (root, clip) = panel_clip_rect(screen, shell.viewport()).unwrap();
        let shop_cell_0 = grid_cell_rect(root, clip, 0).0.center();
        assert_eq!(f4_bag_cell_at(&shell, f4_cell_0_0), Some((0, 0)));
        assert_eq!(shop_cell_at(&shell, shop_cell_0, 4), Some(0));

        assert!(shell.open(OVERLAY_HASH));
        assert_eq!(f4_bag_cell_at(&shell, f4_cell_0_0), None);
        assert_eq!(shop_cell_at(&shell, shop_cell_0, 4), None);
    }

    #[test]
    fn handle_shop_click_ignores_goods_grid_in_sell_or_repair_mode() {
        let mut shell = test_shell_with_overlay();
        assert!(shell.open(SHOP_PANEL_HASH));

        let view = MerchantShopView {
            is_open: true,
            shop_id: 1,
            price_rate: 100,
            cess_permille: 0,
            active_page: 0,
            page_count: 1,
            page_size: 12,
            bag_silver: 10_000,
            page_items: vec![
                MerchantShopItemView {
                    buy_idx: 0,
                    goods_id: 10,
                    genre: 1,
                    detail: 0,
                    particular: 1,
                    series: 0,
                    base_price_copper: 100,
                    unit_price_copper: 100,
                    coin: 0,
                    coin_guarded: false,
                    faction_repute: 0,
                    name: "Silver Potion".to_owned(),
                },
                MerchantShopItemView {
                    buy_idx: 1,
                    goods_id: 11,
                    genre: 1,
                    detail: 0,
                    particular: 2,
                    series: 0,
                    base_price_copper: 0,
                    unit_price_copper: 0,
                    coin: 5,
                    coin_guarded: true,
                    faction_repute: 0,
                    name: "Coin Charm".to_owned(),
                },
            ],
            all_items: Vec::new(),
        };

        let screen = shell.screens().last().unwrap();
        let (root, clip) = panel_clip_rect(screen, shell.viewport()).unwrap();
        let silver_cell = grid_cell_rect(root, clip, 0).0.center();
        let coin_cell = grid_cell_rect(root, clip, 1).0.center();

        for mode in [ShopMode::Sell, ShopMode::Repair, ShopMode::Identify] {
            let mut ui = ShopUiState {
                mode,
                ..ShopUiState::default()
            };
            assert_eq!(
                handle_shop_click(&shell, &view, silver_cell, &mut ui),
                Some(ShopClickOutcome::Consumed)
            );
            assert!(ui.status_banner.is_none());

            assert_eq!(
                handle_shop_click(&shell, &view, coin_cell, &mut ui),
                Some(ShopClickOutcome::Consumed)
            );
            assert!(ui.status_banner.is_none());
        }

        let mut buy_ui = ShopUiState {
            mode: ShopMode::Buy,
            ..ShopUiState::default()
        };
        assert_eq!(
            handle_shop_click(&shell, &view, silver_cell, &mut buy_ui),
            Some(ShopClickOutcome::OpenBuyModal(0))
        );
        assert_eq!(
            handle_shop_click(&shell, &view, coin_cell, &mut buy_ui),
            Some(ShopClickOutcome::OpenBuyModal(1))
        );
        assert!(buy_ui.status_banner.is_none());
    }

    #[test]
    fn handle_shop_click_legacy_judge_toggle_and_help_button() {
        let layout = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=1\nTop=55\nWidth=232\nHeight=391\n\
              \n[JudgeBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=141\nTop=351\nWidth=23\nHeight=26\nCheckBox=1\n\
              \n[BtnHelp]\n._WndType=WndButton\n._Parent=Main\nLeft=185\nTop=5\nWidth=17\nHeight=17\nScript=Open(\"help\", \"Giao dich voi NPC\")\n",
            LEGACY_SHOP_PANEL_HASH,
        );
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![layout]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_SHOP_PANEL_HASH));
        for screen in shell.screens_mut() {
            bind_legacy_shop_widgets(screen, |_| true);
        }
        let screen = shell.screens().last().unwrap();
        for name in ["JudgeBtn", "BtnHelp"] {
            let w = screen.tree.widget(screen.tree.find(name).unwrap()).unwrap();
            assert!(!w.flags.contains(WidgetFlags::DISABLED));
        }
        let help = screen
            .tree
            .widget(screen.tree.find("BtnHelp").unwrap())
            .unwrap();
        assert!(help.props.get_text("Script").unwrap_or_default().is_empty());

        let view = MerchantShopView::default();
        let mut ui = ShopUiState {
            mode: ShopMode::Buy,
            ..ShopUiState::default()
        };
        assert_eq!(
            handle_shop_click(&shell, &view, PointI::new(153, 419), &mut ui),
            Some(ShopClickOutcome::SetMode(ShopMode::Identify))
        );
        ui.mode = ShopMode::Identify;
        assert_eq!(
            handle_shop_click(&shell, &view, PointI::new(153, 419), &mut ui),
            Some(ShopClickOutcome::SetMode(ShopMode::Buy))
        );
        assert_eq!(
            handle_shop_click(&shell, &view, PointI::new(194, 68), &mut ui),
            Some(ShopClickOutcome::OpenHelp)
        );
    }

    #[test]
    fn sync_legacy_buy_modal_toggles_xu_vs_silver_widgets_and_sell_steppers_stay_disabled() {
        let buy_layout = parse_layout(
            b"[ImgMain]\n._WndType=WndWindow\nWidth=240\nHeight=160\n\
              \n[TxtName]\n._WndType=WndText\n._Parent=ImgMain\nWidth=100\nHeight=14\n\
              \n[EditCount]\n._WndType=WndEdit\n._Parent=ImgMain\nWidth=40\nHeight=14\n\
              \n[ImgGold]\n._WndType=WndImage\n._Parent=ImgMain\nWidth=14\nHeight=14\n\
              \n[TxtGold]\n._WndType=WndText\n._Parent=ImgMain\nWidth=40\nHeight=0\n\
              \n[ImgSliver]\n._WndType=WndImage\n._Parent=ImgMain\nWidth=14\nHeight=14\n\
              \n[TxtSilver]\n._WndType=WndText\n._Parent=ImgMain\nWidth=40\nHeight=0\n\
              \n[ImgCopper]\n._WndType=WndImage\n._Parent=ImgMain\nWidth=14\nHeight=14\n\
              \n[TxtCoin]\n._WndType=WndText\n._Parent=ImgMain\nWidth=40\nHeight=0\n\
              \n[ImgMoneySY]\n._WndType=WndImage\n._Parent=ImgMain\nWidth=14\nHeight=14\n\
              \n[TxtMoneySY]\n._WndType=WndText\n._Parent=ImgMain\nWidth=40\nHeight=0\n\
              \n[BtnOK]\n._WndType=WndButton\n._Parent=ImgMain\nWidth=40\nHeight=14\n\
              \n[BtnCancel]\n._WndType=WndButton\n._Parent=ImgMain\nWidth=40\nHeight=14\n",
            LEGACY_SHOP_BUY_MODAL_HASH,
        );
        let sell_layout = parse_layout(
            b"[ImgMain]\n._WndType=WndWindow\nWidth=240\nHeight=160\n\
              \n[BtnIncrease]\n._WndType=WndButton\n._Parent=ImgMain\nWidth=14\nHeight=14\n\
              \n[BtnDecrease]\n._WndType=WndButton\n._Parent=ImgMain\nWidth=14\nHeight=14\n",
            LEGACY_SHOP_SELL_MODAL_HASH,
        );
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![buy_layout, sell_layout]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_SHOP_BUY_MODAL_HASH));
        assert!(shell.open(LEGACY_SHOP_SELL_MODAL_HASH));
        for screen in shell.screens_mut() {
            bind_legacy_shop_widgets(screen, |_| true);
        }

        fn widget<'a>(shell: &'a DawnUiShell, hash: u32, name: &str) -> &'a jx2_ui::Widget {
            let screen = shell
                .screens()
                .iter()
                .find(|screen| screen.hash == hash)
                .unwrap();
            screen.tree.widget(screen.tree.find(name).unwrap()).unwrap()
        }

        let buy_hash = LEGACY_SHOP_BUY_MODAL_HASH;
        let coin_widgets = ["ImgMoneySY", "TxtMoneySY"];
        let silver_widgets = [
            "ImgGold",
            "TxtGold",
            "ImgSliver",
            "TxtSilver",
            "ImgCopper",
            "TxtCoin",
        ];
        assert_eq!(widget(&shell, buy_hash, "TxtMoneySY").local.height, 14);
        for name in coin_widgets {
            assert!(widget(&shell, buy_hash, name)
                .flags
                .contains(WidgetFlags::HIDDEN));
        }
        for name in ["BtnIncrease", "BtnDecrease"] {
            assert!(widget(&shell, LEGACY_SHOP_SELL_MODAL_HASH, name)
                .flags
                .contains(WidgetFlags::DISABLED));
        }

        let view = MerchantShopView::default();
        let mut ui = ShopUiState {
            pending_buy: Some(PendingShopBuy {
                buy_idx: 0,
                name: "Bach Cau Hoan".into(),
                unit_price_copper: 0,
                coin: 5,
                count: 3,
            }),
            ..ShopUiState::default()
        };
        sync_legacy_shop_widgets(&mut shell, &view, &mut ui);
        for name in coin_widgets {
            assert!(!widget(&shell, buy_hash, name)
                .flags
                .contains(WidgetFlags::HIDDEN));
        }
        assert_eq!(
            widget(&shell, buy_hash, "TxtMoneySY").props.get("$Text"),
            Some(&RawValue::text("15"))
        );
        for name in silver_widgets {
            assert!(widget(&shell, buy_hash, name)
                .flags
                .contains(WidgetFlags::HIDDEN));
        }

        ui.pending_buy = Some(PendingShopBuy {
            buy_idx: 1,
            name: "Herb".into(),
            unit_price_copper: 10_205,
            coin: 0,
            count: 2,
        });
        sync_legacy_shop_widgets(&mut shell, &view, &mut ui);
        for name in coin_widgets {
            assert!(widget(&shell, buy_hash, name)
                .flags
                .contains(WidgetFlags::HIDDEN));
        }
        for name in silver_widgets {
            assert!(!widget(&shell, buy_hash, name)
                .flags
                .contains(WidgetFlags::HIDDEN));
        }
        for (name, text) in [("TxtGold", "2"), ("TxtSilver", "4"), ("TxtCoin", "10")] {
            assert_eq!(
                widget(&shell, buy_hash, name).props.get("$Text"),
                Some(&RawValue::text(text))
            );
        }
    }

    #[test]
    fn sync_legacy_shop_widgets_populates_txt_cess_from_cess_permille() {
        let legacy_shop = parse_layout(
            b"[Main]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=320\nHeight=240\n\
              \n[TxtPageIndex]\n._WndType=WndText\n._Parent=Main\nLeft=0\nTop=0\nWidth=60\nHeight=16\n\
              \n[TxtCess]\n._WndType=WndText\n._Parent=Main\nLeft=0\nTop=20\nWidth=60\nHeight=16\n",
            LEGACY_SHOP_PANEL_HASH,
        );
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![legacy_shop]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_SHOP_PANEL_HASH));

        let read_txt_cess = |s: &DawnUiShell| -> Option<String> {
            let screen = s
                .screens()
                .iter()
                .find(|sc| sc.hash == LEGACY_SHOP_PANEL_HASH)?;
            let id = screen.tree.find("TxtCess")?;
            match screen.tree.widget(id)?.props.get("$Text") {
                Some(RawValue::Text(text)) => Some(text.to_string()),
                _ => None,
            }
        };

        let mut ui = ShopUiState::default();
        let mut view = MerchantShopView {
            is_open: true,
            cess_permille: 0,
            ..MerchantShopView::default()
        };
        sync_legacy_shop_widgets(&mut shell, &view, &mut ui);
        assert_eq!(read_txt_cess(&shell).as_deref(), Some("0.0%"));

        view.cess_permille = 50;
        sync_legacy_shop_widgets(&mut shell, &view, &mut ui);
        assert_eq!(read_txt_cess(&shell).as_deref(), Some("5.0%"));
    }

    #[test]
    fn sync_legacy_repair_modal_displays_computed_cost_or_empty_when_unknown() {
        let legacy_repair = parse_layout(
            b"[ImgMain]\n._WndType=WndWindow\nLeft=0\nTop=0\nWidth=260\nHeight=160\n\
              \n[TxtName]\n._WndType=WndText\n._Parent=ImgMain\nLeft=10\nTop=10\nWidth=180\nHeight=16\n\
              \n[TxtPriceGold]\n._WndType=WndText\n._Parent=ImgMain\nLeft=10\nTop=30\nWidth=50\nHeight=16\n\
              \n[TxtPriceSilver]\n._WndType=WndText\n._Parent=ImgMain\nLeft=70\nTop=30\nWidth=50\nHeight=16\n\
              \n[TxtPriceCopper]\n._WndType=WndText\n._Parent=ImgMain\nLeft=130\nTop=30\nWidth=50\nHeight=16\n",
            LEGACY_SHOP_REPAIR_MODAL_HASH,
        );
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![legacy_repair]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_SHOP_REPAIR_MODAL_HASH));

        let read_text = |s: &DawnUiShell, name: &str| -> Option<String> {
            let screen = s
                .screens()
                .iter()
                .find(|sc| sc.hash == LEGACY_SHOP_REPAIR_MODAL_HASH)?;
            let id = screen.tree.find(name)?;
            match screen.tree.widget(id)?.props.get("$Text") {
                Some(RawValue::Text(text)) => Some(text.to_string()),
                _ => None,
            }
        };

        let mut ui = ShopUiState {
            pending_repair: Some(PendingShopRepair {
                item_id: 77,
                name: "Iron Blade".to_owned(),
                room: 2,
                x: 0,
                y: 0,
                mode: ShopRepairMode::Normal,
            }),
            pending_repair_cost_copper: None,
            ..ShopUiState::default()
        };
        let view = MerchantShopView::default();

        // Unknown cost renders empty strings, never hardcoded "0".
        sync_legacy_shop_widgets(&mut shell, &view, &mut ui);
        assert_eq!(read_text(&shell, "TxtName").as_deref(), Some("Iron Blade"));
        assert_eq!(read_text(&shell, "TxtPriceGold").as_deref(), Some(""));
        assert_eq!(read_text(&shell, "TxtPriceSilver").as_deref(), Some(""));
        assert_eq!(read_text(&shell, "TxtPriceCopper").as_deref(), Some(""));

        // Computed copper cost (12g 34s 56c) formats split_copper components.
        ui.pending_repair_cost_copper = Some(123_456);
        sync_legacy_shop_widgets(&mut shell, &view, &mut ui);
        assert_eq!(read_text(&shell, "TxtPriceGold").as_deref(), Some("12"));
        assert_eq!(read_text(&shell, "TxtPriceSilver").as_deref(), Some("34"));
        assert_eq!(read_text(&shell, "TxtPriceCopper").as_deref(), Some("56"));
    }
}

use std::sync::Arc;

use crate::host::trade::{
    ensure_button_idle_frame, ensure_text_height, legacy_grid_cell_at, legacy_grid_cell_rect,
    parse_gold_silver_coin_edits, resolve_item_icon_sprite, set_edit_text, set_text_prop,
    set_widget_edit, set_widget_enabled, set_widget_visible, widget_hit,
};
use crate::minimap::{
    hide_widget, reparent_unlinked_to_root, set_widget_button, strip_missing_sprites,
};
use jx2_app::{
    BuyerStallView, SellerStallStage, SellerStallView, StallError, STALL_GRID_HEIGHT,
    STALL_GRID_WIDTH,
};
use jx2_item::{split_copper, ItemCatalog, MAX_SILVER_COPPER};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI,
    SpriteKey, UiQuad, UiTextCmd, WidgetFlags, WidgetId, WndClass, F4_INVENTORY_HASH,
};

pub(crate) const STALL_MANAGE_PANEL_HASH: u32 = 0x4A58_3511;
pub(crate) const STALL_BUY_PANEL_HASH: u32 = 0x4A58_3512;
pub(crate) const STALL_PRICE_MODAL_HASH: u32 = 0x4A58_3513;
pub(crate) const STALL_BUY_CONFIRM_MODAL_HASH: u32 = 0x4A58_3514;

pub const LEGACY_STALL_MANAGE_PANEL_HASH: u32 = 0x6b46_1df4;
pub const LEGACY_STALL_BUY_PANEL_HASH: u32 = 0x7bc7_2b99;
pub const LEGACY_STALL_PRICE_MODAL_HASH: u32 = 0xd05e_a8b1;
pub const LEGACY_STALL_BUY_CONFIRM_HASH: u32 = 0xa64f_06af;
pub(crate) const SCRIPT_STALL_VIEW_MESSAGE: &str = "StallViewMessage()";
pub(crate) const SCRIPT_STALL_LEFT_MESSAGE: &str = "StallLeftMessage()";

pub(crate) const fn is_stall_manage_hash(hash: u32) -> bool {
    matches!(
        hash,
        STALL_MANAGE_PANEL_HASH | LEGACY_STALL_MANAGE_PANEL_HASH
    )
}

pub(crate) const fn is_stall_buy_hash(hash: u32) -> bool {
    matches!(hash, STALL_BUY_PANEL_HASH | LEGACY_STALL_BUY_PANEL_HASH)
}

pub(crate) const fn is_stall_price_modal_hash(hash: u32) -> bool {
    matches!(hash, STALL_PRICE_MODAL_HASH | LEGACY_STALL_PRICE_MODAL_HASH)
}

pub(crate) const fn is_stall_buy_confirm_hash(hash: u32) -> bool {
    matches!(
        hash,
        STALL_BUY_CONFIRM_MODAL_HASH | LEGACY_STALL_BUY_CONFIRM_HASH
    )
}

pub(crate) const STALL_BANNER_INPUT: &str = "InputBanner";
pub(crate) const LEGACY_STALL_BANNER_INPUT: &str = "EdtSellAdv";

pub(crate) fn stall_banner_input_name(hash: u32) -> &'static str {
    if hash == LEGACY_STALL_MANAGE_PANEL_HASH {
        LEGACY_STALL_BANNER_INPUT
    } else {
        STALL_BANNER_INPUT
    }
}

const CELL_W: i32 = 90;
const CELL_H: i32 = 34;
const CELL_GAP: i32 = 4;
const GRID_X: i32 = 14;
const GRID_Y: i32 = 64;

const F4_STALL_BTN_GEOM: (i32, i32, i32, i32) = (92, 10, 48, 18);

const STALL_MANAGE_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=120\n\
Top=24\n\
Width=500\n\
Height=396\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=14\n\
Top=8\n\
Width=220\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=STALL MANAGE\n\
\n\
[InputBanner]\n\
._WndType=WndEdit\n\
._Parent=Main\n\
Left=78\n\
Top=34\n\
Width=300\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
MaxLen=31\n\
$Text=\n";

const STALL_BUY_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=140\n\
Top=24\n\
Width=500\n\
Height=396\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=14\n\
Top=8\n\
Width=220\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=PLAYER STALL\n";

const STALL_PRICE_MODAL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=250\n\
Top=150\n\
Width=300\n\
Height=150\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=12\n\
Top=8\n\
Width=220\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=MARK PRICE\n";

const STALL_BUY_CONFIRM_MODAL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=250\n\
Top=150\n\
Width=300\n\
Height=140\n\
\n\
[Title]\n\
._WndType=WndText\n\
._Parent=Main\n\
Left=12\n\
Top=8\n\
Width=220\n\
Height=20\n\
Font=12\n\
Color=255,255,255\n\
$Text=CONFIRM BUY\n";

/// Builds the layout document for `KUiStallManage` (`STALL_MANAGE_PANEL_HASH`).
pub(crate) fn stall_manage_layout() -> LayoutDoc {
    parse_layout(STALL_MANAGE_PANEL_INI, STALL_MANAGE_PANEL_HASH)
}

/// Builds the layout document for `KUiStall` (`STALL_BUY_PANEL_HASH`).
pub(crate) fn stall_buy_layout() -> LayoutDoc {
    parse_layout(STALL_BUY_PANEL_INI, STALL_BUY_PANEL_HASH)
}

/// Builds the layout document for `KUiTradeConfirmMarkPrice` (`STALL_PRICE_MODAL_HASH`).
pub(crate) fn stall_price_modal_layout() -> LayoutDoc {
    parse_layout(STALL_PRICE_MODAL_INI, STALL_PRICE_MODAL_HASH)
}

/// Builds the layout document for the buy confirmation modal (`STALL_BUY_CONFIRM_MODAL_HASH`).
pub(crate) fn stall_buy_confirm_modal_layout() -> LayoutDoc {
    parse_layout(STALL_BUY_CONFIRM_MODAL_INI, STALL_BUY_CONFIRM_MODAL_HASH)
}

/// Normalizes `0x6b461df4` (`KUiStallManage`) for legacy PAK skinning.
pub(crate) fn prepare_legacy_stall_manage_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_STALL_MANAGE_PANEL_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if sec.name.eq_ignore_ascii_case("EdtSellAdv") {
            sec.class = WndClass::WndEdit;
            sec.explicit.insert("._WndType", RawValue::text("WndEdit"));
            sec.explicit.insert("MaxLen", RawValue::text("31"));
        } else if matches!(&*sec.name, "TxtHeader") {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        }
    }
    doc
}

/// Normalizes `0x7bc72b99` (`KUiStall`) for legacy PAK skinning.
pub(crate) fn prepare_legacy_stall_buy_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_STALL_BUY_PANEL_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if matches!(&*sec.name, "TxtHeader" | "txtSellAdv") {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        }
    }
    doc
}

/// Normalizes `0xd05ea8b1` (`KUiTradeConfirmMarkPrice`), promoting `ImgMain` as root and
/// overriding `TxtGold`/`TxtSilver`/`TxtCoin` (`Height=0` in INI) to `WndEdit` with `Height=14`.
pub(crate) fn prepare_legacy_stall_price_modal_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_STALL_PRICE_MODAL_HASH;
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
        if let Some(max_len) = match &*sec.name {
            "TxtGold" => Some("6"),
            "TxtSilver" | "TxtCoin" => Some("2"),
            _ => None,
        } {
            sec.class = WndClass::WndEdit;
            sec.explicit.insert("._WndType", RawValue::text("WndEdit"));
            sec.explicit.insert("MaxLen", RawValue::text(max_len));
            sec.explicit.insert("Height", RawValue::text("14"));
        }
    }
    doc
}

/// Normalizes `0xa64f06af` (`KUiTradeConfirmBuySmall`) for buyer stall purchase confirmation.
pub(crate) fn prepare_legacy_stall_buy_confirm_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_STALL_BUY_CONFIRM_HASH;
    reparent_unlinked_to_root(&mut doc, "ImgMain");
    for sec in &mut doc.sections {
        if matches!(&*sec.name, "TxtGold" | "TxtSilver" | "TxtCoin") {
            sec.explicit.insert("Height", RawValue::text("14"));
        }
    }
    doc
}

/// Binds interactive widgets on all 4 legacy Stall screens and strips missing sprites.
pub(crate) fn bind_legacy_stall_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    match screen.hash {
        LEGACY_STALL_MANAGE_PANEL_HASH => {
            if let Some(w) = screen.tree.widget_mut(screen.root) {
                if w.class == WndClass::WndWindow {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
            }
            set_widget_edit(screen, LEGACY_STALL_BANNER_INPUT, "31", false, None);
            for btn in [
                "BtnSwitchStall",
                "BtnCancelStall",
                "BtnMarkPrice",
                "BtnClose",
            ] {
                set_widget_button(screen, btn, None);
            }
            // Legacy KUiStallManage (0x006e2a31): wire message log & help buttons.
            set_widget_button(screen, "BtnViewMessage", Some(SCRIPT_STALL_VIEW_MESSAGE));
            set_widget_enabled(screen, "BtnViewMessage", true);
            set_widget_button(screen, "BtnHelp", Some("Open([[help]])"));
            set_widget_enabled(screen, "BtnHelp", true);
            set_widget_visible(screen, "BtnCancelStall", false);
            set_widget_enabled(screen, "BtnCancelStall", false);
            strip_missing_sprites(screen, sprite_exists);
        }
        LEGACY_STALL_BUY_PANEL_HASH => {
            if let Some(w) = screen.tree.widget_mut(screen.root) {
                if w.class == WndClass::WndWindow {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
            }
            for btn in ["BtnBuyIn", "BtnCancel", "BtnClose"] {
                set_widget_button(screen, btn, None);
            }
            // Legacy KUiStall (0x006e3407): wire seller whisper & help buttons.
            set_widget_button(screen, "BtnLeftMessage", Some(SCRIPT_STALL_LEFT_MESSAGE));
            set_widget_enabled(screen, "BtnLeftMessage", true);
            set_widget_button(screen, "BtnHelp", Some("Open([[help]])"));
            set_widget_enabled(screen, "BtnHelp", true);
            strip_missing_sprites(screen, sprite_exists);
        }
        LEGACY_STALL_PRICE_MODAL_HASH => {
            if let Some(w) = screen.tree.widget_mut(screen.root) {
                if w.class == WndClass::WndWindow {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
            }
            for hidden in [
                "TxtTotalPrice",
                "EditCount",
                "BtnIncrease",
                "BtnDecrease",
                "TxtCountLabel",
                "TxtTotalWeight",
                "ImgWeight",
            ] {
                hide_widget(screen, hidden);
            }
            set_widget_edit(screen, "TxtGold", "6", false, Some(14));
            set_widget_edit(screen, "TxtSilver", "2", false, Some(14));
            set_widget_edit(screen, "TxtCoin", "2", false, Some(14));
            for btn in ["BtnOK", "BtnCancel"] {
                set_widget_button(screen, btn, None);
                ensure_button_idle_frame(screen, btn);
            }
            strip_missing_sprites(screen, sprite_exists);
        }
        LEGACY_STALL_BUY_CONFIRM_HASH => {
            if let Some(w) = screen.tree.widget_mut(screen.root) {
                if w.class == WndClass::WndWindow {
                    w.class = WndClass::WndImage;
                }
                w.flags.remove(WidgetFlags::DUMMY);
            }
            for hidden in [
                "TxtTotalPrice",
                "EditCount",
                "BtnIncrease",
                "BtnDecrease",
                "TxtCountLabel",
                "TxtTotalWeight",
                "ImgWeight",
            ] {
                hide_widget(screen, hidden);
            }
            for field in ["TxtGold", "TxtSilver", "TxtCoin"] {
                ensure_text_height(screen, field, 14);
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

/// Syncs dynamic labels, mutually exclusive buttons, and modal fields on legacy Stall screens.
pub(crate) fn sync_legacy_stall_widgets(
    shell: &mut DawnUiShell,
    seller_view: &SellerStallView,
    buyer_view: &BuyerStallView,
    ui: &mut StallUiState,
) {
    let stalling = seller_view.stage == SellerStallStage::Stalling;
    for screen in shell.screens_mut() {
        match screen.hash {
            LEGACY_STALL_MANAGE_PANEL_HASH => {
                set_widget_visible(screen, "BtnSwitchStall", !stalling);
                set_widget_enabled(screen, "BtnSwitchStall", !stalling);
                set_widget_visible(screen, "BtnCancelStall", stalling);
                set_widget_enabled(screen, "BtnCancelStall", stalling);
                set_widget_enabled(
                    screen,
                    "BtnMarkPrice",
                    !stalling && !seller_view.items.is_empty(),
                );
                set_widget_enabled(screen, LEGACY_STALL_BANNER_INPUT, !stalling);
            }
            LEGACY_STALL_BUY_PANEL_HASH => {
                set_text_prop(screen, "txtSellAdv", &buyer_view.seller_banner);
                set_widget_enabled(screen, "BtnBuyIn", !buyer_view.items.is_empty());
            }
            LEGACY_STALL_PRICE_MODAL_HASH => {
                if ui.price_modal_edits_synced != ui.mark_price_target_item_id {
                    if let Some(item_id) = ui.mark_price_target_item_id {
                        set_text_prop(screen, "TxtName", &format!("Item #{item_id}"));
                    }
                    let d = split_copper(ui.mark_price_draft_copper.min(i32::MAX as u32) as i32);
                    set_edit_text(screen, "TxtGold", &d.gold.to_string());
                    set_edit_text(screen, "TxtSilver", &d.silver.to_string());
                    set_edit_text(screen, "TxtCoin", &d.copper.to_string());
                    ui.price_modal_edits_synced = ui.mark_price_target_item_id;
                }
            }
            LEGACY_STALL_BUY_CONFIRM_HASH => {
                if let Some(item_id) = ui.buy_confirm_item_id {
                    set_text_prop(screen, "TxtName", &format!("Item #{item_id}"));
                }
                let d = split_copper(ui.buy_confirm_price_copper.min(i32::MAX as u32) as i32);
                set_text_prop(screen, "TxtGold", &d.gold.to_string());
                set_text_prop(screen, "TxtSilver", &d.silver.to_string());
                set_text_prop(screen, "TxtCoin", &d.copper.to_string());
            }
            _ => {}
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct StallUiState {
    pub banner_draft: String,
    pub selected_manage_item_id: Option<u32>,
    pub selected_buy_item_id: Option<u32>,
    pub mark_price_target_item_id: Option<u32>,
    pub mark_price_draft_copper: u32,
    pub price_modal_edits_synced: Option<u32>,
    pub buy_confirm_item_id: Option<u32>,
    pub buy_confirm_price_copper: u32,
    pub status_banner: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StallClickOutcome {
    Consumed,
    SetBanner(String),
    SetBannerAndOpenStall(String),
    OpenPriceModal { item_id: u32, price_copper: u32 },
    ConfirmMarkPrice { item_id: u32, price_copper: u32 },
    CancelPriceModal,
    OpenStall,
    CloseStall,
    CloseManagePanel,
    OpenBuyConfirm { item_id: u32, price_copper: u32 },
    ConfirmBuy { item_id: u32 },
    CancelBuyConfirm,
    CloseBuyPanel,
}

#[derive(Debug, Clone)]
struct StallButton {
    label: String,
    outcome: StallClickOutcome,
    enabled: bool,
    rect: RectI,
    scissor: RectI,
}

/// Formats copper-denominated silver (`i32`) into `Xg Ys Zc`.
pub(crate) fn format_copper_i32(amount: i32) -> String {
    let denom = split_copper(amount);
    format!("{}g {}s {}c", denom.gold, denom.silver, denom.copper)
}

/// Formats copper-denominated price (`u32`) into `Xg Ys Zc`.
pub(crate) fn format_copper_u32(amount: u32) -> String {
    format_copper_i32(amount.min(i32::MAX as u32) as i32)
}

/// Formats a client-side stall error into a user-visible status banner.
pub(crate) fn format_stall_error(err: StallError) -> String {
    match err {
        StallError::Disconnected => "Disconnected: cannot send stall command".to_owned(),
        StallError::ItemsNotConfigured => "Inventory not ready for stall".to_owned(),
        StallError::StallOpen => "Close stall before editing items or prices".to_owned(),
        StallError::StallNotOpen => "Stall is not currently open".to_owned(),
        StallError::EmptyBanner => "Stall banner cannot be empty".to_owned(),
        StallError::EmptyStallRoom => "Place at least one item in stall before opening".to_owned(),
        StallError::UnpricedItems => "Mark a price on every stall item before opening".to_owned(),
        StallError::TradeBusy => "Cannot open stall while trading".to_owned(),
        StallError::PlayerDead => "Cannot open stall while dead".to_owned(),
        StallError::EmptyPriceBatch => "No items selected to mark price".to_owned(),
        StallError::ItemNotInStall => "Item is not in seller stall".to_owned(),
        StallError::InvalidPrice => "Price must be between 1c and 200000g".to_owned(),
        StallError::InvalidSeller => "Invalid stall seller target".to_owned(),
        StallError::SellerNotStalling => "Target player does not have an open stall".to_owned(),
        StallError::BuyerNotBrowsing => "Not currently browsing a player stall".to_owned(),
        StallError::BuyerItemNotFound => "Selected item is no longer in stall".to_owned(),
        StallError::InsufficientSilver => "Insufficient bag silver for purchase".to_owned(),
    }
}

fn clipped_rect(root: RectI, panel_clip: RectI, x: i32, y: i32, w: i32, h: i32) -> (RectI, RectI) {
    let rect = RectI::new(root.x + x, root.y + y, w, h);
    let scissor = rect.intersect(&panel_clip);
    (rect, scissor)
}

fn panel_clip_rect(screen: &OpenScreen, viewport: (i32, i32)) -> Option<(RectI, RectI)> {
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return None;
    }
    Some((root.absolute, panel_clip))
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
    out: &mut Vec<StallButton>,
    root: RectI,
    panel_clip: RectI,
    geom: (i32, i32, i32, i32),
    label: &str,
    outcome: StallClickOutcome,
    enabled: bool,
) {
    let (rect, scissor) = clipped_rect(root, panel_clip, geom.0, geom.1, geom.2, geom.3);
    if !scissor.is_empty() {
        out.push(StallButton {
            label: label.to_owned(),
            outcome,
            enabled,
            rect,
            scissor,
        });
    }
}

fn draw_buttons(part: &mut DrawList, widget: WidgetId, buttons: &[StallButton]) {
    for btn in buttons {
        let (fill, border, text_color) = if btn.enabled {
            ([36, 48, 68, 235], [116, 140, 176, 255], [240, 244, 250])
        } else {
            ([26, 30, 38, 220], [72, 78, 90, 255], [120, 128, 140])
        };
        append_solid_box(part, widget, btn.rect, fill, border, btn.scissor);
        push_text(
            part,
            widget,
            Arc::from(btn.label.as_str()),
            text_color,
            btn.rect,
            btn.scissor,
        );
    }
}

fn grid_cell_rect(root: RectI, panel_clip: RectI, gx: u8, gy: u8) -> (RectI, RectI) {
    let x = GRID_X + i32::from(gx) * (CELL_W + CELL_GAP);
    let y = GRID_Y + i32::from(gy) * (CELL_H + CELL_GAP);
    clipped_rect(root, panel_clip, x, y, CELL_W, CELL_H)
}

fn draw_stall_grid(
    part: &mut DrawList,
    widget: WidgetId,
    root: RectI,
    panel_clip: RectI,
    items: &[jx2_app::StallItemEntry],
    locked: bool,
) {
    for gy in 0..STALL_GRID_HEIGHT {
        for gx in 0..STALL_GRID_WIDTH {
            let (rect, scissor) = grid_cell_rect(root, panel_clip, gx, gy);
            if scissor.is_empty() {
                continue;
            }
            let entry = items.iter().find(|e| e.x == gx && e.y == gy);
            let (fill, border) = if entry.is_some() {
                if locked {
                    ([46, 52, 68, 230], [116, 128, 150, 255])
                } else {
                    ([44, 62, 86, 230], [128, 160, 200, 255])
                }
            } else {
                ([24, 28, 38, 220], [72, 82, 98, 255])
            };
            append_solid_box(part, widget, rect, fill, border, scissor);
            if let Some(entry) = entry {
                let top_rect = RectI::new(rect.x + 2, rect.y + 2, rect.width - 4, 14);
                let top_clip = top_rect.intersect(&scissor);
                if !top_clip.is_empty() {
                    let id_label = format!("#{}", entry.item.key.particular);
                    push_text(
                        part,
                        widget,
                        Arc::from(id_label.as_str()),
                        [235, 240, 248],
                        top_rect,
                        top_clip,
                    );
                }
                let bot_rect = RectI::new(rect.x + 2, rect.y + 17, rect.width - 4, 14);
                let bot_clip = bot_rect.intersect(&scissor);
                if !bot_clip.is_empty() {
                    let (price_text, price_color) = if entry.price_copper > 0 {
                        (format_copper_u32(entry.price_copper), [255, 224, 128])
                    } else {
                        ("UNPRICED".to_owned(), [220, 120, 120])
                    };
                    push_text(
                        part,
                        widget,
                        Arc::from(price_text.as_str()),
                        price_color,
                        bot_rect,
                        bot_clip,
                    );
                }
            }
        }
    }
}

fn draw_status_banner(
    part: &mut DrawList,
    widget: WidgetId,
    root: RectI,
    panel_clip: RectI,
    geom: (i32, i32, i32, i32),
    banner: Option<&str>,
) {
    let Some(text) = banner else {
        return;
    };
    let (rect, scissor) = clipped_rect(root, panel_clip, geom.0, geom.1, geom.2, geom.3);
    if !scissor.is_empty() {
        append_solid_box(
            part,
            widget,
            rect,
            [44, 22, 26, 235],
            [160, 72, 72, 255],
            scissor,
        );
        push_text(
            part,
            widget,
            Arc::from(text),
            [255, 140, 120],
            rect,
            scissor,
        );
    }
}

fn manage_buttons(
    root: RectI,
    panel_clip: RectI,
    view: &SellerStallView,
    banner_draft: &str,
) -> Vec<StallButton> {
    let mut out = Vec::new();
    let stalling = view.stage == SellerStallStage::Stalling;
    push_button(
        &mut out,
        root,
        panel_clip,
        (386, 32, 100, 24),
        "SET BANNER",
        StallClickOutcome::SetBanner(banner_draft.to_owned()),
        !stalling,
    );
    if stalling {
        push_button(
            &mut out,
            root,
            panel_clip,
            (14, 334, 140, 26),
            "CLOSE STALL",
            StallClickOutcome::CloseStall,
            true,
        );
    } else {
        push_button(
            &mut out,
            root,
            panel_clip,
            (14, 334, 140, 26),
            "OPEN STALL",
            StallClickOutcome::OpenStall,
            true,
        );
    }
    push_button(
        &mut out,
        root,
        panel_clip,
        (164, 334, 100, 26),
        "CLOSE",
        StallClickOutcome::CloseManagePanel,
        true,
    );
    out
}

fn price_modal_buttons(root: RectI, panel_clip: RectI, ui: &StallUiState) -> Vec<StallButton> {
    let mut out = Vec::new();
    let Some(item_id) = ui.mark_price_target_item_id else {
        return out;
    };
    push_button(
        &mut out,
        root,
        panel_clip,
        (12, 76, 56, 24),
        "+1G",
        StallClickOutcome::Consumed,
        true,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (74, 76, 60, 24),
        "+10S",
        StallClickOutcome::Consumed,
        true,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (140, 76, 56, 24),
        "+1C",
        StallClickOutcome::Consumed,
        true,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (202, 76, 86, 24),
        "CLEAR",
        StallClickOutcome::Consumed,
        true,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (44, 108, 96, 26),
        "OK",
        StallClickOutcome::ConfirmMarkPrice {
            item_id,
            price_copper: ui.mark_price_draft_copper,
        },
        true,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (160, 108, 96, 26),
        "CANCEL",
        StallClickOutcome::CancelPriceModal,
        true,
    );
    out
}

fn buy_panel_buttons(root: RectI, panel_clip: RectI) -> Vec<StallButton> {
    let mut out = Vec::new();
    push_button(
        &mut out,
        root,
        panel_clip,
        (386, 334, 100, 26),
        "CLOSE",
        StallClickOutcome::CloseBuyPanel,
        true,
    );
    out
}

fn buy_confirm_buttons(root: RectI, panel_clip: RectI, ui: &StallUiState) -> Vec<StallButton> {
    let mut out = Vec::new();
    let Some(item_id) = ui.buy_confirm_item_id else {
        return out;
    };
    push_button(
        &mut out,
        root,
        panel_clip,
        (44, 88, 96, 26),
        "BUY",
        StallClickOutcome::ConfirmBuy { item_id },
        true,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (160, 88, 96, 26),
        "CANCEL",
        StallClickOutcome::CancelBuyConfirm,
        true,
    );
    out
}

/// Synchronizes `InputBanner` / `EdtSellAdv` edit visibility and text with seller stall state.
pub(crate) fn sync_manage_banner_edit(
    shell: &mut DawnUiShell,
    view: &SellerStallView,
    ui: &mut StallUiState,
) {
    let stalling = view.stage == SellerStallStage::Stalling;
    if ui.banner_draft.is_empty() && !view.banner.is_empty() {
        ui.banner_draft = view.banner.clone();
    } else if ui.banner_draft.is_empty() && !view.default_banner.is_empty() {
        ui.banner_draft = view.default_banner.clone();
    }

    let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| is_stall_manage_hash(s.hash))
    else {
        return;
    };
    let is_legacy = screen.hash == LEGACY_STALL_MANAGE_PANEL_HASH;
    let input_name = stall_banner_input_name(screen.hash);
    let Some(edit_id) = screen.tree.find(input_name) else {
        return;
    };
    let is_focused = screen.edits().focused() == Some(edit_id);
    if stalling {
        if is_focused {
            let _ = screen.blur_edit();
        }
        if is_legacy {
            if let Some(widget) = screen.tree.widget_mut(edit_id) {
                widget.flags.insert(WidgetFlags::DISABLED);
                widget.flags.remove(WidgetFlags::INTERACTIVE);
            }
            let shown = if view.banner.is_empty() {
                ui.banner_draft.as_str()
            } else {
                view.banner.as_str()
            };
            if screen.edit_value(edit_id) != shown {
                screen.set_edit_text(edit_id, shown);
            }
        } else if let Some(widget) = screen.tree.widget_mut(edit_id) {
            widget.flags.set(WidgetFlags::HIDDEN, true);
        }
    } else {
        if let Some(widget) = screen.tree.widget_mut(edit_id) {
            widget.flags.set(WidgetFlags::HIDDEN, false);
            widget.flags.remove(WidgetFlags::DISABLED);
            widget.flags.insert(WidgetFlags::INTERACTIVE);
        }
        if is_focused {
            let current = screen.edit_value(edit_id);
            if current != ui.banner_draft {
                ui.banner_draft = current;
            }
        } else if screen.edit_value(edit_id) != ui.banner_draft {
            screen.set_edit_text(edit_id, &ui.banner_draft);
        }
    }
}

/// Draws the `[STALL]` trigger button inside the F4 Bag window (`F4_INVENTORY_HASH`).
pub(crate) fn draw_f4_stall_button(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    manage_open: bool,
) {
    let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
        return;
    };
    let (rect, scissor) = clipped_rect(
        root,
        panel_clip,
        F4_STALL_BTN_GEOM.0,
        F4_STALL_BTN_GEOM.1,
        F4_STALL_BTN_GEOM.2,
        F4_STALL_BTN_GEOM.3,
    );
    if scissor.is_empty() {
        return;
    }
    let (fill, border) = if manage_open {
        ([54, 78, 108, 240], [160, 200, 245, 255])
    } else {
        ([36, 48, 68, 235], [116, 140, 176, 255])
    };
    append_solid_box(part, screen.root, rect, fill, border, scissor);
    push_text(
        part,
        screen.root,
        Arc::from("STALL"),
        [240, 244, 250],
        rect,
        scissor,
    );
}

/// Returns `true` when `cursor` hits the F4 Bag `[STALL]` button.
pub(crate) fn hit_f4_stall_button(shell: &DawnUiShell, cursor: PointI) -> bool {
    let Some(screen) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.tree.hit_test(cursor).is_some())
    else {
        return false;
    };
    if screen.hash != F4_INVENTORY_HASH || !shell.accepts_input(screen.id) {
        return false;
    }
    let Some((root, panel_clip)) = panel_clip_rect(screen, shell.viewport()) else {
        return false;
    };
    let (_, scissor) = clipped_rect(
        root,
        panel_clip,
        F4_STALL_BTN_GEOM.0,
        F4_STALL_BTN_GEOM.1,
        F4_STALL_BTN_GEOM.2,
        F4_STALL_BTN_GEOM.3,
    );
    !scissor.is_empty() && scissor.contains(cursor)
}

fn format_compact_price(price_copper: u32) -> String {
    if price_copper == 0 {
        return "--".to_owned();
    }
    let d = split_copper(price_copper.min(i32::MAX as u32) as i32);
    if d.gold > 0 {
        format!("{}g", d.gold)
    } else if d.silver > 0 {
        format!("{}s", d.silver)
    } else {
        format!("{}c", d.copper)
    }
}

fn draw_legacy_stall_grid(
    part: &mut DrawList,
    screen: &OpenScreen,
    panel_clip: RectI,
    items: &[jx2_app::StallItemEntry],
    selected_item_id: Option<u32>,
    catalog: Option<&ItemCatalog>,
    sprite_exists: &mut impl FnMut(u32) -> bool,
) {
    let Some(grid_id) = screen.tree.find("StallItemBox") else {
        return;
    };
    let Some(grid_w) = screen.tree.widget(grid_id) else {
        return;
    };
    if grid_w.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let grid_rect = grid_w.absolute;
    for entry in items {
        if entry.x >= STALL_GRID_WIDTH || entry.y >= STALL_GRID_HEIGHT {
            continue;
        }
        let (rect, scissor) = legacy_grid_cell_rect(
            grid_rect,
            panel_clip,
            STALL_GRID_WIDTH,
            STALL_GRID_HEIGHT,
            entry.x,
            entry.y,
        );
        if scissor.is_empty() {
            continue;
        }
        let sprite = resolve_item_icon_sprite(catalog, entry.item.key, &mut *sprite_exists);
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
                [44, 62, 86, 220],
                [128, 160, 200, 255],
                scissor,
            );
            let id_label = format!("#{}", entry.item.key.particular);
            push_text(
                part,
                grid_id,
                Arc::from(id_label.as_str()),
                [235, 240, 248],
                rect,
                scissor,
            );
        }
        if selected_item_id == Some(entry.item.id) {
            append_solid_box(
                part,
                grid_id,
                rect,
                [0, 0, 0, 0],
                [255, 224, 96, 255],
                scissor,
            );
        }
        let badge_rect = RectI::new(
            rect.x + 1,
            rect.y + (rect.height - 13).max(0),
            rect.width - 2,
            13,
        );
        let badge_clip = badge_rect.intersect(&scissor);
        if !badge_clip.is_empty() {
            let badge = format_compact_price(entry.price_copper);
            let color = if entry.price_copper > 0 {
                [255, 224, 128]
            } else {
                [255, 136, 128]
            };
            push_text(
                part,
                grid_id,
                Arc::from(badge.as_str()),
                color,
                badge_rect,
                badge_clip,
            );
        }
    }
}

/// Draws `KUiStallManage` (`STALL_MANAGE_PANEL_HASH` or `LEGACY_STALL_MANAGE_PANEL_HASH`)
/// strictly from `SellerStallView`.
pub(crate) fn draw_stall_manage_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &SellerStallView,
    ui: &StallUiState,
    catalog: Option<&ItemCatalog>,
    mut sprite_exists: impl FnMut(u32) -> bool,
) {
    let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
        return;
    };

    if screen.hash == LEGACY_STALL_MANAGE_PANEL_HASH {
        draw_legacy_stall_grid(
            part,
            screen,
            panel_clip,
            &view.items,
            ui.selected_manage_item_id,
            catalog,
            &mut sprite_exists,
        );
        draw_status_banner(
            part,
            screen.root,
            root,
            panel_clip,
            (8, (root.height - 20).max(4), (root.width - 16).max(1), 16),
            ui.status_banner.as_deref(),
        );
        return;
    }

    let stalling = view.stage == SellerStallStage::Stalling;
    let edit_id = screen.tree.find(STALL_BANNER_INPUT);
    if stalling {
        if let Some(id) = edit_id {
            part.items.retain(|item| item.widget() != id);
        }
    }

    let (box_rect, box_clip) = clipped_rect(root, panel_clip, 78, 34, 300, 20);

    // Prepend panel and InputBanner backdrops so DawnUiShell's WndEdit text and caret draw on top.
    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root,
        [20, 24, 34, 236],
        [120, 130, 150, 255],
        panel_clip,
    );
    if !box_clip.is_empty() {
        let (fill, border) = if stalling {
            ([28, 32, 42, 230], [82, 90, 108, 255])
        } else {
            ([14, 18, 26, 235], [100, 120, 150, 255])
        };
        append_solid_box(
            &mut bg,
            edit_id.unwrap_or(screen.root),
            box_rect,
            fill,
            border,
            box_clip,
        );
    }
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;
    let (state_rect, state_clip) = clipped_rect(root, panel_clip, 300, 8, 186, 20);
    if !state_clip.is_empty() {
        let (label, color) = if stalling {
            ("STATE: STALLING (LOCKED)", [255, 212, 112])
        } else {
            ("STATE: PREPARING", [170, 210, 245])
        };
        push_text(
            part,
            screen.root,
            Arc::from(label),
            color,
            state_rect,
            state_clip,
        );
    }

    let (lbl_rect, lbl_clip) = clipped_rect(root, panel_clip, 14, 34, 60, 20);
    if !lbl_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from("BANNER:"),
            [220, 226, 236],
            lbl_rect,
            lbl_clip,
        );
    }

    if stalling && !box_clip.is_empty() {
        let shown = if view.banner.is_empty() {
            ui.banner_draft.as_str()
        } else {
            view.banner.as_str()
        };
        push_text(
            part,
            screen.root,
            Arc::from(shown),
            [210, 216, 226],
            box_rect,
            box_clip,
        );
    }

    draw_stall_grid(part, screen.root, root, panel_clip, &view.items, stalling);

    let buttons = manage_buttons(root, panel_clip, view, &ui.banner_draft);
    draw_buttons(part, screen.root, &buttons);

    let (hint_rect, hint_clip) = clipped_rect(root, panel_clip, 274, 338, 212, 18);
    if !hint_clip.is_empty() {
        let hint = if stalling {
            "LOCKED WHILE STALLING"
        } else {
            "CLICK ITEM TO MARK PRICE"
        };
        push_text(
            part,
            screen.root,
            Arc::from(hint),
            [180, 192, 210],
            hint_rect,
            hint_clip,
        );
    }

    draw_status_banner(
        part,
        screen.root,
        root,
        panel_clip,
        (14, 368, 472, 20),
        ui.status_banner.as_deref(),
    );
}

/// Draws `KUiTradeConfirmMarkPrice` (`STALL_PRICE_MODAL_HASH` or `LEGACY_STALL_PRICE_MODAL_HASH`).
pub(crate) fn draw_stall_price_modal_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    ui: &StallUiState,
) {
    let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
        return;
    };

    if screen.hash == LEGACY_STALL_PRICE_MODAL_HASH {
        draw_status_banner(
            part,
            screen.root,
            root,
            panel_clip,
            (4, (root.height - 16).max(2), (root.width - 8).max(1), 14),
            ui.status_banner.as_deref(),
        );
        return;
    }

    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root,
        [24, 28, 40, 245],
        [150, 168, 200, 255],
        panel_clip,
    );
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;

    if let Some(item_id) = ui.mark_price_target_item_id {
        let (id_rect, id_clip) = clipped_rect(root, panel_clip, 12, 32, 276, 18);
        if !id_clip.is_empty() {
            let label = format!("ITEM ID: {item_id}");
            push_text(
                part,
                screen.root,
                Arc::from(label.as_str()),
                [220, 228, 240],
                id_rect,
                id_clip,
            );
        }
    }

    let (price_rect, price_clip) = clipped_rect(root, panel_clip, 12, 52, 276, 18);
    if !price_clip.is_empty() {
        let label = format!("PRICE: {}", format_copper_u32(ui.mark_price_draft_copper));
        push_text(
            part,
            screen.root,
            Arc::from(label.as_str()),
            [255, 224, 128],
            price_rect,
            price_clip,
        );
    }

    let buttons = price_modal_buttons(root, panel_clip, ui);
    draw_buttons(part, screen.root, &buttons);

    draw_status_banner(
        part,
        screen.root,
        root,
        panel_clip,
        (12, 134, 276, 14),
        ui.status_banner.as_deref(),
    );
}

/// Draws `KUiStall` (`STALL_BUY_PANEL_HASH` or `LEGACY_STALL_BUY_PANEL_HASH`) strictly from `BuyerStallView`.
pub(crate) fn draw_stall_buy_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &BuyerStallView,
    ui: &StallUiState,
    catalog: Option<&ItemCatalog>,
    mut sprite_exists: impl FnMut(u32) -> bool,
) {
    let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
        return;
    };

    if screen.hash == LEGACY_STALL_BUY_PANEL_HASH {
        draw_legacy_stall_grid(
            part,
            screen,
            panel_clip,
            &view.items,
            ui.selected_buy_item_id,
            catalog,
            &mut sprite_exists,
        );
        let banner = ui.status_banner.as_deref().or(view.last_notice.as_deref());
        draw_status_banner(
            part,
            screen.root,
            root,
            panel_clip,
            (8, (root.height - 20).max(4), (root.width - 16).max(1), 16),
            banner,
        );
        return;
    }

    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root,
        [20, 24, 34, 236],
        [120, 130, 150, 255],
        panel_clip,
    );
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;

    let (banner_rect, banner_clip) = clipped_rect(root, panel_clip, 14, 34, 472, 20);
    if !banner_clip.is_empty() {
        let text = format!("BANNER: {}", view.seller_banner);
        push_text(
            part,
            screen.root,
            Arc::from(text.as_str()),
            [255, 224, 128],
            banner_rect,
            banner_clip,
        );
    }

    draw_stall_grid(part, screen.root, root, panel_clip, &view.items, false);

    let (silver_rect, silver_clip) = clipped_rect(root, panel_clip, 14, 338, 260, 18);
    if !silver_clip.is_empty() {
        let text = format!("BAG SILVER: {}", format_copper_i32(view.bag_silver));
        push_text(
            part,
            screen.root,
            Arc::from(text.as_str()),
            [200, 220, 245],
            silver_rect,
            silver_clip,
        );
    }

    let buttons = buy_panel_buttons(root, panel_clip);
    draw_buttons(part, screen.root, &buttons);

    let banner = ui.status_banner.as_deref().or(view.last_notice.as_deref());
    draw_status_banner(
        part,
        screen.root,
        root,
        panel_clip,
        (14, 368, 472, 20),
        banner,
    );
}

/// Draws the buy confirmation modal (`STALL_BUY_CONFIRM_MODAL_HASH` or `LEGACY_STALL_BUY_CONFIRM_HASH`).
pub(crate) fn draw_stall_buy_confirm_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    ui: &StallUiState,
) {
    let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
        return;
    };

    if screen.hash == LEGACY_STALL_BUY_CONFIRM_HASH {
        draw_status_banner(
            part,
            screen.root,
            root,
            panel_clip,
            (4, (root.height - 16).max(2), (root.width - 8).max(1), 14),
            ui.status_banner.as_deref(),
        );
        return;
    }

    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root,
        [24, 28, 40, 245],
        [150, 168, 200, 255],
        panel_clip,
    );
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;

    if let Some(item_id) = ui.buy_confirm_item_id {
        let (id_rect, id_clip) = clipped_rect(root, panel_clip, 12, 34, 276, 18);
        if !id_clip.is_empty() {
            let label = format!("BUY ITEM ID: {item_id}");
            push_text(
                part,
                screen.root,
                Arc::from(label.as_str()),
                [235, 240, 248],
                id_rect,
                id_clip,
            );
        }
    }

    let (price_rect, price_clip) = clipped_rect(root, panel_clip, 12, 56, 276, 18);
    if !price_clip.is_empty() {
        let label = format!("PRICE: {}", format_copper_u32(ui.buy_confirm_price_copper));
        push_text(
            part,
            screen.root,
            Arc::from(label.as_str()),
            [255, 224, 128],
            price_rect,
            price_clip,
        );
    }

    let buttons = buy_confirm_buttons(root, panel_clip, ui);
    draw_buttons(part, screen.root, &buttons);

    draw_status_banner(
        part,
        screen.root,
        root,
        panel_clip,
        (12, 120, 276, 16),
        ui.status_banner.as_deref(),
    );
}

/// Draws a HUD notice when a watched seller closes their stall remotely (`"Người bán đã xếp cất hàng!"`).
pub(crate) fn draw_stall_notice_hud(viewport: (i32, i32), notice: Option<&str>) -> DrawList {
    let mut list = DrawList::default();
    let Some(notice) = notice else {
        return list;
    };
    let w = 320.min(viewport.0.max(1));
    let x = ((viewport.0 - w) / 2).max(0);
    let rect = RectI::new(x, 12, w, 24);
    let scissor = rect.intersect(&RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1)));
    if scissor.is_empty() {
        return list;
    }
    append_solid_box(
        &mut list,
        WidgetId::new(0, 0),
        rect,
        [24, 28, 40, 230],
        [180, 140, 96, 255],
        scissor,
    );
    push_text(
        &mut list,
        WidgetId::new(0, 0),
        Arc::from(notice),
        [255, 224, 128],
        rect,
        scissor,
    );
    list
}

/// Handles left clicks on active stall modals and panels (modals take precedence).
/// Returns `(is_seller, item_id)` when `cursor` hovers an item in the Seller or Buyer Stall panel.
pub(crate) fn hovered_stall_item(
    screen: &OpenScreen,
    seller_view: &SellerStallView,
    buyer_view: &BuyerStallView,
    viewport: (i32, i32),
    cursor: PointI,
) -> Option<(bool, u32)> {
    let (root, panel_clip) = panel_clip_rect(screen, viewport)?;
    if !panel_clip.contains(cursor) {
        return None;
    }
    let (is_seller, is_legacy, items) = match screen.hash {
        LEGACY_STALL_MANAGE_PANEL_HASH => (true, true, seller_view.items.as_slice()),
        LEGACY_STALL_BUY_PANEL_HASH => (false, true, buyer_view.items.as_slice()),
        STALL_MANAGE_PANEL_HASH => (true, false, seller_view.items.as_slice()),
        STALL_BUY_PANEL_HASH => (false, false, buyer_view.items.as_slice()),
        _ => return None,
    };
    if is_legacy {
        let grid_id = screen.tree.find("StallItemBox")?;
        let grid_w = screen.tree.widget(grid_id)?;
        if grid_w.flags.contains(WidgetFlags::HIDDEN) || !grid_w.absolute.contains(cursor) {
            return None;
        }
        let (gx, gy) =
            legacy_grid_cell_at(grid_w.absolute, STALL_GRID_WIDTH, STALL_GRID_HEIGHT, cursor)?;
        let entry = items.iter().find(|e| e.x == gx && e.y == gy)?;
        return Some((is_seller, entry.item.id));
    }
    for entry in items {
        let (_, scissor) = grid_cell_rect(root, panel_clip, entry.x, entry.y);
        if !scissor.is_empty() && scissor.contains(cursor) {
            return Some((is_seller, entry.item.id));
        }
    }
    None
}

pub(crate) fn handle_stall_click(
    shell: &DawnUiShell,
    seller_view: &SellerStallView,
    buyer_view: &BuyerStallView,
    cursor: PointI,
    ui: &mut StallUiState,
) -> Option<StallClickOutcome> {
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.tree.hit_test(cursor).is_some())?;
    if !shell.accepts_input(screen.id) {
        return None;
    }
    let (root, panel_clip) = panel_clip_rect(screen, shell.viewport())?;

    match screen.hash {
        LEGACY_STALL_PRICE_MODAL_HASH => {
            if ["TxtGold", "TxtSilver", "TxtCoin"]
                .iter()
                .any(|name| widget_hit(screen, name, cursor))
            {
                return None;
            }
            if widget_hit(screen, "BtnCancel", cursor) {
                return Some(StallClickOutcome::CancelPriceModal);
            }
            if widget_hit(screen, "BtnOK", cursor) {
                let Some(item_id) = ui.mark_price_target_item_id else {
                    return Some(StallClickOutcome::Consumed);
                };
                let copper =
                    parse_gold_silver_coin_edits(screen, "TxtGold", "TxtSilver", "TxtCoin") as u32;
                ui.mark_price_draft_copper = copper;
                return Some(StallClickOutcome::ConfirmMarkPrice {
                    item_id,
                    price_copper: copper,
                });
            }
            Some(StallClickOutcome::Consumed)
        }
        LEGACY_STALL_BUY_CONFIRM_HASH => {
            if widget_hit(screen, "BtnCancel", cursor) {
                return Some(StallClickOutcome::CancelBuyConfirm);
            }
            if widget_hit(screen, "BtnOK", cursor) {
                let Some(item_id) = ui.buy_confirm_item_id else {
                    return Some(StallClickOutcome::Consumed);
                };
                return Some(StallClickOutcome::ConfirmBuy { item_id });
            }
            Some(StallClickOutcome::Consumed)
        }
        LEGACY_STALL_MANAGE_PANEL_HASH => {
            let stalling = seller_view.stage == SellerStallStage::Stalling;
            if let Some(edit_id) = screen.tree.find(LEGACY_STALL_BANNER_INPUT) {
                let edit_text = screen.edit_value(edit_id);
                if !edit_text.is_empty() || screen.edits().focused() == Some(edit_id) {
                    ui.banner_draft = edit_text;
                }
            }
            if !stalling && widget_hit(screen, LEGACY_STALL_BANNER_INPUT, cursor) {
                return None;
            }
            if widget_hit(screen, "BtnViewMessage", cursor) || widget_hit(screen, "BtnHelp", cursor)
            {
                return None;
            }
            if widget_hit(screen, "BtnClose", cursor) {
                return Some(StallClickOutcome::CloseManagePanel);
            }
            if !stalling && widget_hit(screen, "BtnSwitchStall", cursor) {
                if ui.banner_draft != seller_view.banner && !ui.banner_draft.trim().is_empty() {
                    return Some(StallClickOutcome::SetBannerAndOpenStall(
                        ui.banner_draft.clone(),
                    ));
                }
                return Some(StallClickOutcome::OpenStall);
            }
            if stalling && widget_hit(screen, "BtnCancelStall", cursor) {
                return Some(StallClickOutcome::CloseStall);
            }
            if !stalling && widget_hit(screen, "BtnMarkPrice", cursor) {
                let target = ui
                    .selected_manage_item_id
                    .and_then(|id| seller_view.items.iter().find(|e| e.item.id == id))
                    .or_else(|| seller_view.items.first());
                if let Some(entry) = target {
                    return Some(StallClickOutcome::OpenPriceModal {
                        item_id: entry.item.id,
                        price_copper: entry.price_copper,
                    });
                }
                return Some(StallClickOutcome::Consumed);
            }
            if !stalling {
                if let Some(grid_id) = screen.tree.find("StallItemBox") {
                    if let Some(grid_w) = screen.tree.widget(grid_id) {
                        if !grid_w.flags.contains(WidgetFlags::HIDDEN)
                            && grid_w.absolute.contains(cursor)
                        {
                            if let Some((gx, gy)) = legacy_grid_cell_at(
                                grid_w.absolute,
                                STALL_GRID_WIDTH,
                                STALL_GRID_HEIGHT,
                                cursor,
                            ) {
                                if let Some(entry) =
                                    seller_view.items.iter().find(|e| e.x == gx && e.y == gy)
                                {
                                    ui.selected_manage_item_id = Some(entry.item.id);
                                    return Some(StallClickOutcome::OpenPriceModal {
                                        item_id: entry.item.id,
                                        price_copper: entry.price_copper,
                                    });
                                }
                            }
                        }
                    }
                }
            }
            Some(StallClickOutcome::Consumed)
        }
        LEGACY_STALL_BUY_PANEL_HASH => {
            if widget_hit(screen, "BtnLeftMessage", cursor) || widget_hit(screen, "BtnHelp", cursor)
            {
                return None;
            }
            if widget_hit(screen, "BtnClose", cursor) || widget_hit(screen, "BtnCancel", cursor) {
                return Some(StallClickOutcome::CloseBuyPanel);
            }
            if widget_hit(screen, "BtnBuyIn", cursor) {
                let target = ui
                    .selected_buy_item_id
                    .and_then(|id| buyer_view.items.iter().find(|e| e.item.id == id))
                    .or_else(|| buyer_view.items.first());
                if let Some(entry) = target {
                    return Some(StallClickOutcome::OpenBuyConfirm {
                        item_id: entry.item.id,
                        price_copper: entry.price_copper,
                    });
                }
                return Some(StallClickOutcome::Consumed);
            }
            if let Some(grid_id) = screen.tree.find("StallItemBox") {
                if let Some(grid_w) = screen.tree.widget(grid_id) {
                    if !grid_w.flags.contains(WidgetFlags::HIDDEN)
                        && grid_w.absolute.contains(cursor)
                    {
                        if let Some((gx, gy)) = legacy_grid_cell_at(
                            grid_w.absolute,
                            STALL_GRID_WIDTH,
                            STALL_GRID_HEIGHT,
                            cursor,
                        ) {
                            if let Some(entry) =
                                buyer_view.items.iter().find(|e| e.x == gx && e.y == gy)
                            {
                                ui.selected_buy_item_id = Some(entry.item.id);
                                return Some(StallClickOutcome::OpenBuyConfirm {
                                    item_id: entry.item.id,
                                    price_copper: entry.price_copper,
                                });
                            }
                        }
                    }
                }
            }
            Some(StallClickOutcome::Consumed)
        }
        STALL_PRICE_MODAL_HASH => {
            let Some(btn) = price_modal_buttons(root, panel_clip, ui)
                .into_iter()
                .find(|b| b.scissor.contains(cursor))
            else {
                return Some(StallClickOutcome::Consumed);
            };
            match btn.label.as_str() {
                "+1G" => {
                    ui.mark_price_draft_copper = ui
                        .mark_price_draft_copper
                        .saturating_add(10_000)
                        .min(MAX_SILVER_COPPER as u32);
                    ui.status_banner = None;
                    Some(StallClickOutcome::Consumed)
                }
                "+10S" => {
                    ui.mark_price_draft_copper = ui
                        .mark_price_draft_copper
                        .saturating_add(1_000)
                        .min(MAX_SILVER_COPPER as u32);
                    ui.status_banner = None;
                    Some(StallClickOutcome::Consumed)
                }
                "+1C" => {
                    ui.mark_price_draft_copper = ui
                        .mark_price_draft_copper
                        .saturating_add(1)
                        .min(MAX_SILVER_COPPER as u32);
                    ui.status_banner = None;
                    Some(StallClickOutcome::Consumed)
                }
                "CLEAR" => {
                    ui.mark_price_draft_copper = 0;
                    ui.status_banner = None;
                    Some(StallClickOutcome::Consumed)
                }
                _ => Some(btn.outcome),
            }
        }
        STALL_BUY_CONFIRM_MODAL_HASH => {
            let Some(btn) = buy_confirm_buttons(root, panel_clip, ui)
                .into_iter()
                .find(|b| b.scissor.contains(cursor))
            else {
                return Some(StallClickOutcome::Consumed);
            };
            Some(btn.outcome)
        }
        STALL_MANAGE_PANEL_HASH => {
            if let Some(edit_id) = screen.tree.find(STALL_BANNER_INPUT) {
                let edit_text = screen.edit_value(edit_id);
                if !edit_text.is_empty() || screen.edits().focused() == Some(edit_id) {
                    ui.banner_draft = edit_text;
                }
            }
            if seller_view.stage != SellerStallStage::Stalling {
                for entry in &seller_view.items {
                    let (_, scissor) = grid_cell_rect(root, panel_clip, entry.x, entry.y);
                    if !scissor.is_empty() && scissor.contains(cursor) {
                        return Some(StallClickOutcome::OpenPriceModal {
                            item_id: entry.item.id,
                            price_copper: entry.price_copper,
                        });
                    }
                }
            }
            let Some(btn) = manage_buttons(root, panel_clip, seller_view, &ui.banner_draft)
                .into_iter()
                .find(|b| b.scissor.contains(cursor))
            else {
                return Some(StallClickOutcome::Consumed);
            };
            if !btn.enabled {
                return Some(StallClickOutcome::Consumed);
            }
            Some(btn.outcome)
        }
        STALL_BUY_PANEL_HASH => {
            for entry in &buyer_view.items {
                let (_, scissor) = grid_cell_rect(root, panel_clip, entry.x, entry.y);
                if !scissor.is_empty() && scissor.contains(cursor) {
                    return Some(StallClickOutcome::OpenBuyConfirm {
                        item_id: entry.item.id,
                        price_copper: entry.price_copper,
                    });
                }
            }
            let Some(btn) = buy_panel_buttons(root, panel_clip)
                .into_iter()
                .find(|b| b.scissor.contains(cursor))
            else {
                return Some(StallClickOutcome::Consumed);
            };
            Some(btn.outcome)
        }
        _ => None,
    }
}

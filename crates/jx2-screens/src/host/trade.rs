use std::sync::Arc;

use crate::minimap::{
    hide_widget, reparent_unlinked_to_root, set_widget_button, strip_missing_sprites,
};
use jx2_app::{TradeError, TradePanelView, TradeStage, TRADE_GRID_HEIGHT, TRADE_GRID_WIDTH};
use jx2_item::{split_copper, ItemCatalog, ItemKey, ItemTemplate, MAX_SILVER_COPPER};
use jx2_ui::render::append_solid_box;
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, OpenScreen, PointI, RawValue, RectI,
    SpriteKey, UiQuad, UiTextCmd, WidgetFlags, WidgetId, WndClass,
};

pub(crate) const TRADE_PANEL_HASH: u32 = 0x4A58_350F;
pub(crate) const TRADE_INVITE_HASH: u32 = 0x4A58_3510;
pub const LEGACY_TRADE_PANEL_HASH: u32 = 0x6910_4ac6;
pub const LEGACY_TRADE_INVITE_HASH: u32 = 0x6c93_2e87;

pub(crate) const fn is_trade_panel_hash(hash: u32) -> bool {
    matches!(hash, TRADE_PANEL_HASH | LEGACY_TRADE_PANEL_HASH)
}

pub(crate) const fn is_trade_invite_hash(hash: u32) -> bool {
    matches!(hash, TRADE_INVITE_HASH | LEGACY_TRADE_INVITE_HASH)
}

pub(crate) const LEGACY_TRADE_MONEY_EDITS: [&str; 3] =
    ["SelfMoneyGold", "SelfMoneySilver", "SelfMoneyCoin"];
pub(crate) const LEGACY_TRADE_YINPIAO_EDITS: [&str; 2] = ["SelfHighYinpiao", "SelfLowYinpiao"];

const LEGACY_TRADE_HIDDEN_YINPIAO: [&str; 6] = [
    "SelfLowYinpiao",
    "SelfHighYinpiao",
    "OtherLowYinpiao",
    "OtherHighYinpiao",
    "TextSelfLowYinPiao",
    "TextSelfHighYinPiao",
];

/// Resolves an item's `.spr` icon `SpriteKey` from `ItemCatalog`, falling back to `SpriteKey::SOLID`
/// when unmapped or missing from the mounted PAK archives.
pub(crate) fn resolve_item_icon_sprite(
    catalog: Option<&ItemCatalog>,
    key: ItemKey,
    mut sprite_exists: impl FnMut(u32) -> bool,
) -> SpriteKey {
    let Some(path) = catalog
        .and_then(|cat| cat.get(key))
        .and_then(ItemTemplate::resource_path)
        .filter(|path| !path.is_empty())
    else {
        return SpriteKey::SOLID;
    };
    let sprite = SpriteKey::from_path_bytes(path, 0);
    if !sprite_exists(sprite.hash) {
        return SpriteKey::SOLID;
    }
    sprite
}

/// Computes a grid cell rect inside a legacy `KWndObjectMatrix` bounding rect.
pub(crate) fn legacy_grid_cell_rect(
    grid_rect: RectI,
    panel_clip: RectI,
    cols: u8,
    rows: u8,
    gx: u8,
    gy: u8,
) -> (RectI, RectI) {
    let cols_i = i32::from(cols.max(1));
    let rows_i = i32::from(rows.max(1));
    let x0 = grid_rect.x + i32::from(gx) * grid_rect.width / cols_i;
    let x1 = grid_rect.x + (i32::from(gx) + 1) * grid_rect.width / cols_i;
    let y0 = grid_rect.y + i32::from(gy) * grid_rect.height / rows_i;
    let y1 = grid_rect.y + (i32::from(gy) + 1) * grid_rect.height / rows_i;
    let rect = RectI::new(x0, y0, (x1 - x0).max(1), (y1 - y0).max(1));
    let scissor = rect.intersect(&panel_clip);
    (rect, scissor)
}

pub(crate) fn legacy_grid_cell_at(
    grid_rect: RectI,
    cols: u8,
    rows: u8,
    cursor: PointI,
) -> Option<(u8, u8)> {
    if !grid_rect.contains(cursor) || grid_rect.width <= 0 || grid_rect.height <= 0 {
        return None;
    }
    let gx = ((cursor.x - grid_rect.x) * i32::from(cols) / grid_rect.width)
        .clamp(0, i32::from(cols) - 1) as u8;
    let gy = ((cursor.y - grid_rect.y) * i32::from(rows) / grid_rect.height)
        .clamp(0, i32::from(rows) - 1) as u8;
    Some((gx, gy))
}

pub(crate) fn parse_gold_silver_coin_edits(
    screen: &OpenScreen,
    gold_name: &str,
    silver_name: &str,
    coin_name: &str,
) -> i32 {
    let parse_u64 = |name: &str| -> u64 {
        screen
            .tree
            .find(name)
            .map(|id| screen.edit_value(id))
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0)
    };
    let g = parse_u64(gold_name);
    let s = parse_u64(silver_name);
    let c = parse_u64(coin_name);
    let total = g
        .saturating_mul(10_000)
        .saturating_add(s.saturating_mul(100))
        .saturating_add(c);
    total.min(MAX_SILVER_COPPER as u64) as i32
}

pub(crate) fn set_edit_text(screen: &mut OpenScreen, name: &str, value: &str) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if screen.edit_value(id) == value {
        return;
    }
    screen.set_edit_text(id, value);
}

pub(crate) fn set_text_prop(screen: &mut OpenScreen, name: &str, value: &str) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        w.props.insert("$Text", RawValue::text(value));
    }
}

pub(crate) fn set_widget_visible(screen: &mut OpenScreen, name: &str, visible: bool) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        if visible {
            w.flags.remove(WidgetFlags::HIDDEN);
        } else {
            w.flags.insert(WidgetFlags::HIDDEN);
        }
    }
}

pub(crate) fn set_widget_enabled(screen: &mut OpenScreen, name: &str, enabled: bool) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        if enabled {
            w.flags.remove(WidgetFlags::DISABLED);
            w.flags.insert(WidgetFlags::INTERACTIVE);
        } else {
            w.flags.insert(WidgetFlags::DISABLED);
            w.flags.remove(WidgetFlags::INTERACTIVE);
        }
    }
}

pub(crate) fn ensure_button_idle_frame(screen: &mut OpenScreen, name: &str) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    if let Some(w) = screen.tree.widget_mut(id) {
        if w.props.get_i32("Up").is_none() {
            w.props.insert("Up", RawValue::text("0"));
        }
    }
}

pub(crate) fn set_widget_edit(
    screen: &mut OpenScreen,
    name: &str,
    max_len: &str,
    password: bool,
    min_height: Option<i32>,
) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let mut needs_reflow = false;
    if let Some(w) = screen.tree.widget_mut(id) {
        w.class = WndClass::WndEdit;
        w.flags.insert(WidgetFlags::INTERACTIVE);
        w.flags.remove(WidgetFlags::DUMMY);
        w.flags.remove(WidgetFlags::HIDDEN);
        w.props.insert("Font", RawValue::text("12"));
        w.props.insert("Color", RawValue::text("255,255,255"));
        w.props.insert("MaxLen", RawValue::text(max_len));
        if password {
            w.props.insert("Password", RawValue::text("1"));
        }
        if let Some(h) = min_height {
            if w.local.height < h || w.absolute.height < h {
                w.local.height = w.local.height.max(h);
                w.props
                    .insert("Height", RawValue::text(w.local.height.to_string()));
                needs_reflow = true;
            }
        }
    }
    if needs_reflow {
        screen.tree.reflow();
    }
    screen.clear_edit(id);
}

pub(crate) fn ensure_text_height(screen: &mut OpenScreen, name: &str, min_height: i32) {
    let Some(id) = screen.tree.find(name) else {
        return;
    };
    let mut needs_reflow = false;
    if let Some(w) = screen.tree.widget_mut(id) {
        if w.local.height < min_height || w.absolute.height < min_height {
            w.local.height = w.local.height.max(min_height);
            w.props
                .insert("Height", RawValue::text(w.local.height.to_string()));
            needs_reflow = true;
        }
    }
    if needs_reflow {
        screen.tree.reflow();
    }
}

pub(crate) fn widget_hit(screen: &OpenScreen, name: &str, cursor: PointI) -> bool {
    let Some(id) = screen.tree.find(name) else {
        return false;
    };
    let Some(w) = screen.tree.widget(id) else {
        return false;
    };
    if w.flags.contains(WidgetFlags::HIDDEN)
        || w.flags.contains(WidgetFlags::DISABLED)
        || !w.absolute.contains(cursor)
    {
        return false;
    }
    let mut parent = w.parent;
    let mut guard = 0;
    while let Some(pid) = parent {
        let Some(ancestor) = screen.tree.widget(pid) else {
            return false;
        };
        if ancestor.flags.contains(WidgetFlags::HIDDEN) {
            return false;
        }
        parent = ancestor.parent;
        guard += 1;
        if guard > 4096 {
            return false;
        }
    }
    true
}

const CELL_W: i32 = 48;
const CELL_H: i32 = 28;
const CELL_GAP: i32 = 4;

const PARTNER_GRID_X: i32 = 14;
const SELF_GRID_X: i32 = 270;
const GRID_Y: i32 = 52;

const SILVER_Y: i32 = 216;
const STATUS_Y: i32 = 234;
const SILVER_BTN_Y: i32 = 256;
const ITEM_BTN_Y: i32 = 286;
const ACTION_BTN_Y: i32 = 318;
const NOTICE_Y: i32 = 348;
const BANNER_Y: i32 = 362;

const INVITE_BTN_Y: i32 = 58;
const INVITE_BTN_H: i32 = 24;

const TRADE_PANEL_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=140\n\
Top=56\n\
Width=520\n\
Height=380\n\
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
$Text=TRADE\n";

const TRADE_INVITE_INI: &[u8] = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=240\n\
Top=140\n\
Width=320\n\
Height=110\n\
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
$Text=TRADE INVITE\n";

/// Builds the layout document for `KUiTrade` (`TRADE_PANEL_HASH`).
pub(crate) fn trade_panel_layout() -> LayoutDoc {
    parse_layout(TRADE_PANEL_INI, TRADE_PANEL_HASH)
}

/// Builds the layout document for the incoming trade invitation prompt (`TRADE_INVITE_HASH`).
pub(crate) fn trade_invite_layout() -> LayoutDoc {
    parse_layout(TRADE_INVITE_INI, TRADE_INVITE_HASH)
}

/// Normalizes `0x69104ac6` (`KUiTrade`) for legacy PAK skinning.
pub(crate) fn prepare_legacy_trade_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_TRADE_PANEL_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    for sec in &mut doc.sections {
        if let Some(max_len) = match &*sec.name {
            "SelfMoneyGold" => Some("6"),
            "SelfMoneySilver" | "SelfMoneyCoin" | "SelfHighYinpiao" => Some("2"),
            "SelfLowYinpiao" => Some("5"),
            _ => None,
        } {
            sec.class = WndClass::WndEdit;
            sec.explicit.insert("._WndType", RawValue::text("WndEdit"));
            sec.explicit.insert("MaxLen", RawValue::text(max_len));
        } else if matches!(
            &*sec.name,
            "TxtTitle"
                | "SelfName"
                | "OtherName"
                | "OtherLevel"
                | "OtherMoneyGold"
                | "OtherMoneySilver"
                | "OtherMoneyCoin"
                | "OtherLowYinpiao"
                | "OtherHighYinpiao"
                | "TextSelfLowYinPiao"
                | "TextSelfHighYinPiao"
                | "InfoText"
        ) {
            sec.class = WndClass::WndText;
            sec.explicit.insert("._WndType", RawValue::text("WndText"));
        }
    }
    doc
}

/// Clones `0x6c932e86` (`提示.ini`) under `LEGACY_TRADE_INVITE_HASH` (`0x6c932e87`) so
/// `LEGACY_PROMPT_HASH` remains exclusively owned by F4 sort confirmation.
pub(crate) fn prepare_legacy_trade_invite_layout(layout: &LayoutDoc) -> LayoutDoc {
    let mut doc = layout.clone();
    doc.hash = LEGACY_TRADE_INVITE_HASH;
    reparent_unlinked_to_root(&mut doc, "Main");
    doc
}

/// Binds interactive widgets on `0x69104ac6` (`KUiTrade`) and `0x6c932e87` (Trade Invite).
pub(crate) fn bind_legacy_trade_widgets(
    screen: &mut OpenScreen,
    sprite_exists: impl FnMut(u32) -> bool,
) {
    if screen.hash == LEGACY_TRADE_PANEL_HASH {
        if let Some(w) = screen.tree.widget_mut(screen.root) {
            if w.class == WndClass::WndWindow {
                w.class = WndClass::WndImage;
            }
            w.flags.remove(WidgetFlags::DUMMY);
            w.props.insert("Image", RawValue::text(""));
        }
        for dup in ["Main_01", "Main_02", "Main_03"] {
            if screen.tree.find(dup) != Some(screen.root) {
                hide_widget(screen, dup);
            }
        }
        set_widget_visible(screen, "ImgBackLockOther", false);
        set_widget_visible(screen, "ImgbackLockSelf", false);
        set_widget_edit(screen, "SelfMoneyGold", "6", false, None);
        set_widget_edit(screen, "SelfMoneySilver", "2", false, None);
        set_widget_edit(screen, "SelfMoneyCoin", "2", false, None);
        set_widget_edit(screen, "SelfHighYinpiao", "2", false, None);
        set_widget_edit(screen, "SelfLowYinpiao", "5", false, None);
        for hidden in LEGACY_TRADE_HIDDEN_YINPIAO {
            hide_widget(screen, hidden);
        }
        for hidden in [
            "TxtOtherCarryLabel",
            "TxtOtherCarry",
            "TxtSelfCarryLabel",
            "TxtSelfCarry",
        ] {
            hide_widget(screen, hidden);
        }
        for btn in ["OkBtn", "TradeBtn", "CancelBtn", "BtnClose"] {
            set_widget_button(screen, btn, None);
        }
        set_widget_button(screen, "BtnHelp", Some("Open([[help]])"));
        set_widget_enabled(screen, "BtnHelp", true);
        strip_missing_sprites(screen, sprite_exists);
    } else if screen.hash == LEGACY_TRADE_INVITE_HASH {
        if let Some(w) = screen.tree.widget_mut(screen.root) {
            if w.class == WndClass::WndWindow {
                w.class = WndClass::WndImage;
            }
            w.flags.remove(WidgetFlags::DUMMY);
        }
        hide_widget(screen, "NpcPic");
        hide_widget(screen, "ImgHead");
        set_widget_button(screen, "FirstBtn", None);
        ensure_button_idle_frame(screen, "FirstBtn");
        set_widget_button(screen, "SecondBtn", None);
        ensure_button_idle_frame(screen, "SecondBtn");
        for (btn, label) in [("FirstBtn", "Accept"), ("SecondBtn", "Decline")] {
            set_text_prop(screen, btn, label);
            if let Some(id) = screen.tree.find(btn) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.props.insert("$Label", RawValue::text(label));
                }
            }
        }
        strip_missing_sprites(screen, sprite_exists);
    }
}

/// Syncs dynamic labels, lock overlays, money edits, and button states on legacy Trade screens.
pub(crate) fn sync_legacy_trade_widgets(
    screen: &mut OpenScreen,
    view: &TradePanelView,
    ui: &mut TradeUiState,
    self_name: &str,
) {
    if screen.hash == LEGACY_TRADE_INVITE_HASH {
        if let TradeStage::InvitePrompt { requester_name, .. } = &view.stage {
            let msg = format!("{requester_name} wants to trade");
            set_text_prop(screen, "Info", &msg);
        }
        return;
    }
    if screen.hash != LEGACY_TRADE_PANEL_HASH {
        return;
    }

    let prev_synced = ui.last_synced_self_silver;
    let prev_locked = ui.last_synced_self_locked;
    ui.sync_from_view(view);
    ui.last_synced_self_locked = view.self_locked;
    if prev_synced != view.self_silver {
        ui.synced_edit_copper = None;
    }

    set_widget_visible(screen, "ImgBackLockOther", view.partner_locked);
    set_widget_visible(screen, "ImgbackLockSelf", view.self_locked);

    let (partner_name, partner_level) = match &view.stage {
        TradeStage::Active {
            partner_name,
            partner_level,
            ..
        } => (partner_name.as_str(), *partner_level),
        _ => ("", 0),
    };
    set_text_prop(screen, "SelfName", self_name);
    set_text_prop(screen, "OtherName", partner_name);
    set_text_prop(screen, "OtherLevel", &format!("Lv.{partner_level}"));

    let other_denom = split_copper(view.partner_silver);
    set_text_prop(screen, "OtherMoneyGold", &other_denom.gold.to_string());
    set_text_prop(screen, "OtherMoneySilver", &other_denom.silver.to_string());
    set_text_prop(screen, "OtherMoneyCoin", &other_denom.copper.to_string());

    let unlocked = !view.self_locked;
    for name in LEGACY_TRADE_MONEY_EDITS {
        set_widget_enabled(screen, name, unlocked);
    }

    sync_yinpiao_row(
        screen,
        ["SelfHighYinpiao", "OtherHighYinpiao", "TextSelfHighYinPiao"],
        view.self_high_yinpiao_balance,
        (view.self_high_yinpiao, view.partner_high_yinpiao),
        (view.self_locked, prev_locked),
        &mut ui.high_yinpiao,
    );
    sync_yinpiao_row(
        screen,
        ["SelfLowYinpiao", "OtherLowYinpiao", "TextSelfLowYinPiao"],
        view.self_low_yinpiao_balance,
        (view.self_low_yinpiao, view.partner_low_yinpiao),
        (view.self_locked, prev_locked),
        &mut ui.low_yinpiao,
    );
    if view.self_locked {
        if ui.synced_edit_copper != Some(view.self_silver) {
            let d = split_copper(view.self_silver);
            set_edit_text(screen, "SelfMoneyGold", &d.gold.to_string());
            set_edit_text(screen, "SelfMoneySilver", &d.silver.to_string());
            set_edit_text(screen, "SelfMoneyCoin", &d.copper.to_string());
            ui.synced_edit_copper = Some(view.self_silver);
        }
    } else if ui.synced_edit_copper.is_none() {
        let d = split_copper(ui.offer_copper_draft);
        set_edit_text(screen, "SelfMoneyGold", &d.gold.to_string());
        set_edit_text(screen, "SelfMoneySilver", &d.silver.to_string());
        set_edit_text(screen, "SelfMoneyCoin", &d.copper.to_string());
        ui.synced_edit_copper = Some(ui.offer_copper_draft);
    } else {
        ui.offer_copper_draft = parse_gold_silver_coin_edits(
            screen,
            "SelfMoneyGold",
            "SelfMoneySilver",
            "SelfMoneyCoin",
        );
    }

    let can_confirm = view.self_locked
        && view.partner_locked
        && !view.self_confirmed
        && view.confirm_cooldown_remaining_ms == 0;
    set_widget_enabled(screen, "OkBtn", unlocked);
    set_widget_enabled(screen, "TradeBtn", can_confirm);
    set_widget_enabled(screen, "CancelBtn", true);
    set_widget_enabled(screen, "BtnClose", true);

    let info_text = if let Some(banner) = ui.status_banner.as_deref() {
        banner.to_owned()
    } else if view.confirm_cooldown_remaining_ms > 0 {
        format!(
            "Confirm available in {}s",
            view.confirm_cooldown_remaining_ms.div_ceil(1000)
        )
    } else if let Some(notice) = view.last_notice.as_ref() {
        notice.text.clone()
    } else if view.partner_confirmed {
        "Partner confirmed".to_owned()
    } else if view.partner_locked {
        "Partner locked".to_owned()
    } else {
        String::new()
    };
    set_text_prop(screen, "InfoText", &info_text);
}

/// Commits the focused legacy trade currency edit on Enter while the offer is unlocked.
pub(crate) fn handle_trade_enter_key(
    shell: &DawnUiShell,
    view: &TradePanelView,
    ui: &mut TradeUiState,
) -> Option<TradeAction> {
    if view.self_locked {
        return None;
    }
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == LEGACY_TRADE_PANEL_HASH && shell.accepts_input(s.id))?;
    let focused = screen.edits().focused()?;
    let is_money_edit = LEGACY_TRADE_MONEY_EDITS
        .iter()
        .any(|name| screen.tree.find(name) == Some(focused));
    if is_money_edit {
        let draft = parse_gold_silver_coin_edits(
            screen,
            "SelfMoneyGold",
            "SelfMoneySilver",
            "SelfMoneyCoin",
        );
        ui.offer_copper_draft = draft;
        return Some(TradeAction::SetSilver(draft));
    }
    let action = if view.self_high_yinpiao_balance.is_some()
        && screen.tree.find("SelfHighYinpiao") == Some(focused)
    {
        TradeAction::SetHighYinpiao
    } else if view.self_low_yinpiao_balance.is_some()
        && screen.tree.find("SelfLowYinpiao") == Some(focused)
    {
        TradeAction::SetLowYinpiao
    } else {
        return None;
    };
    let amount = screen
        .edit_value(focused)
        .trim()
        .parse::<i32>()
        .unwrap_or(0)
        .max(0);
    Some(action(amount))
}

fn sync_yinpiao_row(
    screen: &mut OpenScreen,
    widgets: [&str; 3],
    self_balance: Option<i32>,
    offers: (i32, i32),
    locked: (bool, bool),
    state: &mut YinpiaoEditSync,
) {
    let [self_widget, other_widget, balance_widget] = widgets;
    let (self_offer, partner_offer) = offers;
    let (self_locked, prev_locked) = locked;
    if state.last_synced != self_offer {
        state.last_synced = self_offer;
        state.synced_edit = None;
    }
    if !prev_locked && self_locked {
        state.synced_edit = None;
    }
    if let Some(bal) = self_balance {
        set_widget_visible(screen, self_widget, true);
        set_widget_enabled(screen, self_widget, !self_locked);
        set_widget_visible(screen, other_widget, true);
        set_widget_visible(screen, balance_widget, true);
        let focused = screen.edits().focused() == screen.tree.find(self_widget);
        if self_locked {
            if state.synced_edit != Some(self_offer) {
                set_edit_text(screen, self_widget, &self_offer.to_string());
                state.synced_edit = Some(self_offer);
            }
        } else if state.synced_edit.is_none() && !focused {
            set_edit_text(screen, self_widget, &self_offer.to_string());
            state.synced_edit = Some(self_offer);
        }
        set_text_prop(screen, other_widget, &partner_offer.to_string());
        set_text_prop(screen, balance_widget, &bal.to_string());
    } else {
        set_widget_visible(screen, self_widget, false);
        set_widget_enabled(screen, self_widget, false);
        set_widget_visible(screen, other_widget, false);
        set_widget_visible(screen, balance_widget, false);
        state.synced_edit = None;
    }
}

#[derive(Debug, Default)]
struct YinpiaoEditSync {
    last_synced: i32,
    synced_edit: Option<i32>,
}

#[derive(Debug, Default)]
pub(crate) struct TradeUiState {
    pub offer_copper_draft: i32,
    pub status_banner: Option<String>,
    pub dismissed_screen_hash: Option<u32>,
    last_synced_self_silver: i32,
    pub synced_edit_copper: Option<i32>,
    high_yinpiao: YinpiaoEditSync,
    low_yinpiao: YinpiaoEditSync,
    last_synced_self_locked: bool,
}

impl TradeUiState {
    /// Syncs `offer_copper_draft` when the authoritative `self_silver` changes.
    pub(crate) fn sync_from_view(&mut self, view: &TradePanelView) {
        if self.last_synced_self_silver != view.self_silver {
            self.offer_copper_draft = view.self_silver;
            self.last_synced_self_silver = view.self_silver;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TradeAction {
    ReplyInvite(bool),
    OfferBagItem,
    GetItem(u8, u8),
    SetSilver(i32),
    SetHighYinpiao(i32),
    SetLowYinpiao(i32),
    SetSilverThenLock(i32),
    Lock,
    Confirm,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TradeClickOutcome {
    Consumed,
    Action(TradeAction),
}

#[derive(Debug, Clone, Copy)]
enum TradeButtonKind {
    StepCopper(i32),
    ClearCopper,
    Action(TradeAction),
}

struct TradeButton {
    label: String,
    kind: TradeButtonKind,
    enabled: bool,
    rect: RectI,
    scissor: RectI,
}

/// Formats copper-denominated silver into `Xg Ys Zc` via `split_copper`.
pub(crate) fn format_copper(amount: i32) -> String {
    let denom = split_copper(amount);
    format!("{}g {}s {}c", denom.gold, denom.silver, denom.copper)
}

/// Formats a client-side trade error into a user-visible status banner.
pub(crate) fn format_trade_error(err: TradeError) -> String {
    match err {
        TradeError::Disconnected => "Disconnected: cannot send trade command".to_owned(),
        TradeError::ItemsNotConfigured => "Inventory not ready for trade".to_owned(),
        TradeError::Busy => "Cannot trade while busy or already trading".to_owned(),
        TradeError::InvalidTarget => "Invalid trade target".to_owned(),
        TradeError::NoPendingInvite => "No pending trade invitation".to_owned(),
        TradeError::NotActive => "No active trade session".to_owned(),
        TradeError::SelfAlreadyLocked => "Trade offer is already locked".to_owned(),
        TradeError::SelfNotLocked => "Lock your offer before confirming".to_owned(),
        TradeError::PartnerNotLocked => "Wait for partner to lock first".to_owned(),
        TradeError::AlreadyConfirmed => "Trade already confirmed".to_owned(),
        TradeError::ConfirmCooldownActive { remaining_ms } => {
            format!("Confirm available in {}s", remaining_ms.div_ceil(1000))
        }
        TradeError::ItemNotFound => "No bag item available to offer".to_owned(),
        TradeError::ItemAlreadyOffered => "Item is already offered".to_owned(),
        TradeError::InvalidLocation => "Invalid trade slot".to_owned(),
        TradeError::SlotOccupied => "No free trade slot available".to_owned(),
        TradeError::InvalidSilverAmount => "Invalid silver offer amount".to_owned(),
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

fn grid_cell_rect(root: RectI, panel_clip: RectI, base_x: i32, gx: u8, gy: u8) -> (RectI, RectI) {
    let x = base_x + i32::from(gx) * (CELL_W + CELL_GAP);
    let y = GRID_Y + i32::from(gy) * (CELL_H + CELL_GAP);
    clipped_rect(root, panel_clip, x, y, CELL_W, CELL_H)
}

fn push_button(
    out: &mut Vec<TradeButton>,
    root: RectI,
    panel_clip: RectI,
    geom: (i32, i32, i32, i32),
    label: String,
    kind: TradeButtonKind,
    enabled: bool,
) {
    let (rect, scissor) = clipped_rect(root, panel_clip, geom.0, geom.1, geom.2, geom.3);
    if !scissor.is_empty() {
        out.push(TradeButton {
            label,
            kind,
            enabled,
            rect,
            scissor,
        });
    }
}

fn confirm_button_label(view: &TradePanelView) -> String {
    if view.confirm_cooldown_remaining_ms > 0 {
        let secs = view.confirm_cooldown_remaining_ms.div_ceil(1000);
        format!("CONFIRM ({secs}s)")
    } else {
        "CONFIRM".to_owned()
    }
}

fn trade_buttons(root: RectI, panel_clip: RectI, view: &TradePanelView) -> Vec<TradeButton> {
    let mut out = Vec::new();
    let unlocked = !view.self_locked;
    let can_confirm = view.self_locked
        && view.partner_locked
        && !view.self_confirmed
        && view.confirm_cooldown_remaining_ms == 0;

    push_button(
        &mut out,
        root,
        panel_clip,
        (254, SILVER_BTN_Y, 40, 24),
        "+1G".to_owned(),
        TradeButtonKind::StepCopper(10_000),
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (297, SILVER_BTN_Y, 44, 24),
        "+10S".to_owned(),
        TradeButtonKind::StepCopper(1_000),
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (344, SILVER_BTN_Y, 40, 24),
        "+1C".to_owned(),
        TradeButtonKind::StepCopper(1),
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (387, SILVER_BTN_Y, 48, 24),
        "CLEAR".to_owned(),
        TradeButtonKind::ClearCopper,
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (438, SILVER_BTN_Y, 70, 24),
        "SET OFFER".to_owned(),
        TradeButtonKind::Action(TradeAction::SetSilver(0)),
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (PARTNER_GRID_X, ITEM_BTN_Y, 152, 24),
        "OFFER BAG ITEM".to_owned(),
        TradeButtonKind::Action(TradeAction::OfferBagItem),
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (PARTNER_GRID_X, ACTION_BTN_Y, 110, 26),
        "LOCK".to_owned(),
        TradeButtonKind::Action(TradeAction::Lock),
        unlocked,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (134, ACTION_BTN_Y, 150, 26),
        confirm_button_label(view),
        TradeButtonKind::Action(TradeAction::Confirm),
        can_confirm,
    );
    push_button(
        &mut out,
        root,
        panel_clip,
        (294, ACTION_BTN_Y, 110, 26),
        "CANCEL".to_owned(),
        TradeButtonKind::Action(TradeAction::Cancel),
        true,
    );
    out
}

fn draw_grid(
    part: &mut DrawList,
    widget: WidgetId,
    root: RectI,
    panel_clip: RectI,
    base_x: i32,
    items: &[jx2_app::TradeItemEntry],
    locked: bool,
) {
    for gy in 0..TRADE_GRID_HEIGHT {
        for gx in 0..TRADE_GRID_WIDTH {
            let (rect, scissor) = grid_cell_rect(root, panel_clip, base_x, gx, gy);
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
                let label = format!("#{}", entry.item.key.particular);
                push_text(
                    part,
                    widget,
                    Arc::from(label.as_str()),
                    [235, 240, 248],
                    rect,
                    scissor,
                );
            }
        }
    }
}

fn draw_legacy_trade_grid(
    part: &mut DrawList,
    screen: &OpenScreen,
    grid_name: &str,
    panel_clip: RectI,
    items: &[jx2_app::TradeItemEntry],
    catalog: Option<&ItemCatalog>,
    sprite_exists: &mut impl FnMut(u32) -> bool,
) {
    let Some(grid_id) = screen.tree.find(grid_name) else {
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
        if entry.x >= TRADE_GRID_WIDTH || entry.y >= TRADE_GRID_HEIGHT {
            continue;
        }
        let (rect, scissor) = legacy_grid_cell_rect(
            grid_rect,
            panel_clip,
            TRADE_GRID_WIDTH,
            TRADE_GRID_HEIGHT,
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
            let label = format!("#{}", entry.item.key.particular);
            push_text(
                part,
                grid_id,
                Arc::from(label.as_str()),
                [235, 240, 248],
                rect,
                scissor,
            );
        }
    }
}

/// Draws the incoming trade invitation prompt (`TRADE_INVITE_HASH` or `LEGACY_TRADE_INVITE_HASH`).
pub(crate) fn draw_trade_invite_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &TradePanelView,
    ui: &TradeUiState,
) {
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return;
    }

    if screen.hash == LEGACY_TRADE_INVITE_HASH {
        if let Some(banner) = ui.status_banner.as_deref() {
            let (rect, scissor) = clipped_rect(
                root.absolute,
                panel_clip,
                16,
                (root.absolute.height - 22).max(4),
                (root.absolute.width - 32).max(1),
                18,
            );
            if !scissor.is_empty() {
                push_text(
                    part,
                    screen.root,
                    Arc::from(banner),
                    [255, 140, 120],
                    rect,
                    scissor,
                );
            }
        }
        return;
    }

    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root.absolute,
        [20, 24, 34, 236],
        [128, 140, 164, 255],
        panel_clip,
    );
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;

    let TradeStage::InvitePrompt { requester_name, .. } = &view.stage else {
        return;
    };

    let (msg_rect, msg_clip) = clipped_rect(root.absolute, panel_clip, 12, 32, 296, 20);
    if !msg_clip.is_empty() {
        let msg = format!("{requester_name} wants to trade");
        push_text(
            part,
            screen.root,
            Arc::from(msg.as_str()),
            [236, 240, 248],
            msg_rect,
            msg_clip,
        );
    }

    let (accept_rect, accept_clip) = clipped_rect(
        root.absolute,
        panel_clip,
        56,
        INVITE_BTN_Y,
        96,
        INVITE_BTN_H,
    );
    if !accept_clip.is_empty() {
        append_solid_box(
            part,
            screen.root,
            accept_rect,
            [40, 68, 52, 235],
            [116, 180, 140, 255],
            accept_clip,
        );
        push_text(
            part,
            screen.root,
            Arc::from("ACCEPT"),
            [240, 248, 240],
            accept_rect,
            accept_clip,
        );
    }

    let (decline_rect, decline_clip) = clipped_rect(
        root.absolute,
        panel_clip,
        168,
        INVITE_BTN_Y,
        96,
        INVITE_BTN_H,
    );
    if !decline_clip.is_empty() {
        append_solid_box(
            part,
            screen.root,
            decline_rect,
            [64, 36, 40, 235],
            [168, 100, 108, 255],
            decline_clip,
        );
        push_text(
            part,
            screen.root,
            Arc::from("DECLINE"),
            [248, 232, 232],
            decline_rect,
            decline_clip,
        );
    }

    if let Some(banner) = ui.status_banner.as_deref() {
        let (rect, scissor) = clipped_rect(root.absolute, panel_clip, 12, 86, 296, 16);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(banner),
                [255, 140, 120],
                rect,
                scissor,
            );
        }
    }
}

/// Draws the `KUiTrade` overlay (`TRADE_PANEL_HASH` or `LEGACY_TRADE_PANEL_HASH`) strictly from `TradePanelView`.
pub(crate) fn draw_trade_overlay(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    view: &TradePanelView,
    ui: &TradeUiState,
    catalog: Option<&ItemCatalog>,
    mut sprite_exists: impl FnMut(u32) -> bool,
) {
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return;
    }

    if screen.hash == LEGACY_TRADE_PANEL_HASH {
        draw_legacy_trade_grid(
            part,
            screen,
            "OtherItemsBox",
            panel_clip,
            &view.partner_items,
            catalog,
            &mut sprite_exists,
        );
        draw_legacy_trade_grid(
            part,
            screen,
            "SelfItemsBox",
            panel_clip,
            &view.self_items,
            catalog,
            &mut sprite_exists,
        );
        if let Some(banner) = ui.status_banner.as_deref() {
            let (rect, scissor) = clipped_rect(
                root.absolute,
                panel_clip,
                8,
                (root.absolute.height - 20).max(4),
                (root.absolute.width - 16).max(1),
                16,
            );
            if !scissor.is_empty() {
                append_solid_box(
                    part,
                    screen.root,
                    rect,
                    [44, 22, 26, 225],
                    [160, 72, 72, 255],
                    scissor,
                );
                push_text(
                    part,
                    screen.root,
                    Arc::from(banner),
                    [255, 140, 120],
                    rect,
                    scissor,
                );
            }
        }
        return;
    }

    let mut bg = DrawList::default();
    append_solid_box(
        &mut bg,
        screen.root,
        root.absolute,
        [20, 24, 34, 232],
        [120, 130, 150, 255],
        panel_clip,
    );
    part.items.splice(0..0, bg.items);
    part.stats.quads += bg.stats.quads;

    let (partner_name, partner_level) = match &view.stage {
        TradeStage::Active {
            partner_name,
            partner_level,
            ..
        } => (partner_name.as_str(), *partner_level),
        _ => ("", 0),
    };

    let (p_hdr_rect, p_hdr_clip) =
        clipped_rect(root.absolute, panel_clip, PARTNER_GRID_X, 32, 236, 18);
    if !p_hdr_clip.is_empty() {
        let label = format!("PARTNER: {partner_name} Lv.{partner_level}");
        push_text(
            part,
            screen.root,
            Arc::from(label.as_str()),
            [255, 216, 128],
            p_hdr_rect,
            p_hdr_clip,
        );
    }

    let (s_hdr_rect, s_hdr_clip) =
        clipped_rect(root.absolute, panel_clip, SELF_GRID_X, 32, 236, 18);
    if !s_hdr_clip.is_empty() {
        push_text(
            part,
            screen.root,
            Arc::from("SELF OFFER"),
            [255, 216, 128],
            s_hdr_rect,
            s_hdr_clip,
        );
    }

    draw_grid(
        part,
        screen.root,
        root.absolute,
        panel_clip,
        PARTNER_GRID_X,
        &view.partner_items,
        true,
    );
    draw_grid(
        part,
        screen.root,
        root.absolute,
        panel_clip,
        SELF_GRID_X,
        &view.self_items,
        view.self_locked,
    );

    let (p_silver_rect, p_silver_clip) =
        clipped_rect(root.absolute, panel_clip, PARTNER_GRID_X, SILVER_Y, 236, 16);
    if !p_silver_clip.is_empty() {
        let label = format!("PARTNER SILVER: {}", format_copper(view.partner_silver));
        push_text(
            part,
            screen.root,
            Arc::from(label.as_str()),
            [230, 234, 242],
            p_silver_rect,
            p_silver_clip,
        );
    }

    let (p_status_rect, p_status_clip) =
        clipped_rect(root.absolute, panel_clip, PARTNER_GRID_X, STATUS_Y, 236, 16);
    if !p_status_clip.is_empty() {
        let status = if view.partner_confirmed {
            "PARTNER: CONFIRMED"
        } else if view.partner_locked {
            "PARTNER: LOCKED"
        } else {
            "PARTNER: EDITING"
        };
        let color = if view.partner_confirmed {
            [140, 235, 160]
        } else if view.partner_locked {
            [255, 224, 128]
        } else {
            [190, 200, 216]
        };
        push_text(
            part,
            screen.root,
            Arc::from(status),
            color,
            p_status_rect,
            p_status_clip,
        );
    }

    let (bag_rect, bag_clip) =
        clipped_rect(root.absolute, panel_clip, SELF_GRID_X, SILVER_Y, 236, 16);
    if !bag_clip.is_empty() {
        let label = format!("BAG SILVER: {}", format_copper(view.bag_silver));
        push_text(
            part,
            screen.root,
            Arc::from(label.as_str()),
            [200, 220, 245],
            bag_rect,
            bag_clip,
        );
    }

    let (offer_rect, offer_clip) =
        clipped_rect(root.absolute, panel_clip, SELF_GRID_X, STATUS_Y, 236, 16);
    if !offer_clip.is_empty() {
        let shown = if view.self_locked {
            view.self_silver
        } else {
            ui.offer_copper_draft
        };
        let label = format!("OFFER: {}", format_copper(shown));
        push_text(
            part,
            screen.root,
            Arc::from(label.as_str()),
            [255, 232, 160],
            offer_rect,
            offer_clip,
        );
    }

    let (extra_rect, extra_clip) =
        clipped_rect(root.absolute, panel_clip, 254, ITEM_BTN_Y + 4, 252, 16);
    if !extra_clip.is_empty() {
        let has_extra = view.self_high_yinpiao_balance.is_some()
            || view.self_low_yinpiao_balance.is_some()
            || view.self_special_currency_balance.is_some();
        let (label, color) = if has_extra {
            (
                format!(
                    "YP H:{}/{} L:{}/{} SP:{}/{}",
                    view.self_high_yinpiao,
                    view.partner_high_yinpiao,
                    view.self_low_yinpiao,
                    view.partner_low_yinpiao,
                    view.self_special_currency,
                    view.partner_special_currency,
                ),
                [210, 230, 248],
            )
        } else {
            // TODO(FEAT-17-11-01): wire S2C Yinpiao / special-currency balance sync (U-1).
            ("EXTRA CURRENCY: WAIT BALANCE".to_owned(), [110, 118, 132])
        };
        push_text(
            part,
            screen.root,
            Arc::from(label.as_str()),
            color,
            extra_rect,
            extra_clip,
        );
    }

    for btn in trade_buttons(root.absolute, panel_clip, view) {
        let (fill, border, text_color) = if btn.enabled {
            ([36, 48, 68, 235], [116, 140, 176, 255], [240, 244, 250])
        } else {
            ([26, 30, 38, 220], [72, 78, 90, 255], [120, 128, 140])
        };
        append_solid_box(part, screen.root, btn.rect, fill, border, btn.scissor);
        push_text(
            part,
            screen.root,
            Arc::from(btn.label.as_str()),
            text_color,
            btn.rect,
            btn.scissor,
        );
    }

    if let Some(notice) = view.last_notice.as_ref() {
        let (rect, scissor) = clipped_rect(root.absolute, panel_clip, 14, NOTICE_Y, 492, 14);
        if !scissor.is_empty() {
            push_text(
                part,
                screen.root,
                Arc::from(notice.text.as_str()),
                [255, 224, 128],
                rect,
                scissor,
            );
        }
    }

    if let Some(banner) = ui.status_banner.as_deref() {
        let (rect, scissor) = clipped_rect(root.absolute, panel_clip, 14, BANNER_Y, 492, 16);
        if !scissor.is_empty() {
            append_solid_box(
                part,
                screen.root,
                rect,
                [44, 22, 26, 235],
                [160, 72, 72, 255],
                scissor,
            );
            push_text(
                part,
                screen.root,
                Arc::from(banner),
                [255, 140, 120],
                rect,
                scissor,
            );
        }
    }
}

/// Handles a left click on the incoming trade invite prompt (`TRADE_INVITE_HASH` or `LEGACY_TRADE_INVITE_HASH`).
pub(crate) fn handle_trade_invite_click(
    shell: &DawnUiShell,
    view: &TradePanelView,
    cursor: PointI,
) -> Option<TradeClickOutcome> {
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.tree.hit_test(cursor).is_some())?;
    if !is_trade_invite_hash(screen.hash) || !shell.accepts_input(screen.id) {
        return None;
    }
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    if !matches!(view.stage, TradeStage::InvitePrompt { .. }) {
        return Some(TradeClickOutcome::Consumed);
    }

    if screen.hash == LEGACY_TRADE_INVITE_HASH {
        if widget_hit(screen, "FirstBtn", cursor) {
            return Some(TradeClickOutcome::Action(TradeAction::ReplyInvite(true)));
        }
        if widget_hit(screen, "SecondBtn", cursor) {
            return Some(TradeClickOutcome::Action(TradeAction::ReplyInvite(false)));
        }
        return Some(TradeClickOutcome::Consumed);
    }

    let (w, h) = shell.viewport();
    let viewport_rect = RectI::new(0, 0, w.max(1), h.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return None;
    }

    let (_, accept_clip) = clipped_rect(
        root.absolute,
        panel_clip,
        56,
        INVITE_BTN_Y,
        96,
        INVITE_BTN_H,
    );
    if !accept_clip.is_empty() && accept_clip.contains(cursor) {
        return Some(TradeClickOutcome::Action(TradeAction::ReplyInvite(true)));
    }
    let (_, decline_clip) = clipped_rect(
        root.absolute,
        panel_clip,
        168,
        INVITE_BTN_Y,
        96,
        INVITE_BTN_H,
    );
    if !decline_clip.is_empty() && decline_clip.contains(cursor) {
        return Some(TradeClickOutcome::Action(TradeAction::ReplyInvite(false)));
    }
    Some(TradeClickOutcome::Consumed)
}

/// Returns `(is_self, item_id)` when `cursor` hovers an item in the Trade panel (self or partner grid).
pub(crate) fn hovered_trade_item(
    screen: &OpenScreen,
    view: &TradePanelView,
    viewport: (i32, i32),
    cursor: PointI,
) -> Option<(bool, u32)> {
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if panel_clip.is_empty() || !panel_clip.contains(cursor) {
        return None;
    }
    if screen.hash == LEGACY_TRADE_PANEL_HASH {
        for (is_self, widget_name, items) in [
            (true, "SelfItemsBox", view.self_items.as_slice()),
            (false, "OtherItemsBox", view.partner_items.as_slice()),
        ] {
            let Some(grid_id) = screen.tree.find(widget_name) else {
                continue;
            };
            let Some(grid_w) = screen.tree.widget(grid_id) else {
                continue;
            };
            if grid_w.flags.contains(WidgetFlags::HIDDEN) || !grid_w.absolute.contains(cursor) {
                continue;
            }
            if let Some((gx, gy)) =
                legacy_grid_cell_at(grid_w.absolute, TRADE_GRID_WIDTH, TRADE_GRID_HEIGHT, cursor)
            {
                if let Some(entry) = items.iter().find(|e| e.x == gx && e.y == gy) {
                    return Some((is_self, entry.item.id));
                }
            }
        }
        return None;
    }
    if screen.hash == TRADE_PANEL_HASH {
        for (is_self, origin_x, items) in [
            (true, SELF_GRID_X, view.self_items.as_slice()),
            (false, PARTNER_GRID_X, view.partner_items.as_slice()),
        ] {
            for entry in items {
                let (_, scissor) =
                    grid_cell_rect(root.absolute, panel_clip, origin_x, entry.x, entry.y);
                if !scissor.is_empty() && scissor.contains(cursor) {
                    return Some((is_self, entry.item.id));
                }
            }
        }
    }
    None
}

/// Handles a left click on `KUiTrade` (`TRADE_PANEL_HASH` or `LEGACY_TRADE_PANEL_HASH`),
/// updating draft silver or returning an action.
pub(crate) fn handle_trade_click(
    shell: &DawnUiShell,
    view: &TradePanelView,
    cursor: PointI,
    ui: &mut TradeUiState,
) -> Option<TradeClickOutcome> {
    let screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.tree.hit_test(cursor).is_some())?;
    if !is_trade_panel_hash(screen.hash) || !shell.accepts_input(screen.id) {
        return None;
    }
    let root = screen.tree.widget(screen.root)?;
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return None;
    }

    let (w, h) = shell.viewport();
    let viewport_rect = RectI::new(0, 0, w.max(1), h.max(1));
    let panel_clip = root
        .absolute
        .intersect(&root.clip)
        .intersect(&viewport_rect);
    if panel_clip.is_empty() {
        return None;
    }

    ui.sync_from_view(view);

    if screen.hash == LEGACY_TRADE_PANEL_HASH {
        if widget_hit(screen, "BtnHelp", cursor) {
            return None;
        }
        if !view.self_locked
            && LEGACY_TRADE_MONEY_EDITS
                .iter()
                .chain(LEGACY_TRADE_YINPIAO_EDITS.iter())
                .any(|name| widget_hit(screen, name, cursor))
        {
            return None;
        }
        if widget_hit(screen, "CancelBtn", cursor) || widget_hit(screen, "BtnClose", cursor) {
            return Some(TradeClickOutcome::Action(TradeAction::Cancel));
        }
        if widget_hit(screen, "OkBtn", cursor) {
            if view.self_locked {
                return Some(TradeClickOutcome::Consumed);
            }
            let draft = parse_gold_silver_coin_edits(
                screen,
                "SelfMoneyGold",
                "SelfMoneySilver",
                "SelfMoneyCoin",
            );
            ui.offer_copper_draft = draft;
            if draft != view.self_silver {
                return Some(TradeClickOutcome::Action(TradeAction::SetSilverThenLock(
                    draft,
                )));
            }
            return Some(TradeClickOutcome::Action(TradeAction::Lock));
        }
        if widget_hit(screen, "TradeBtn", cursor) {
            let can_confirm = view.self_locked
                && view.partner_locked
                && !view.self_confirmed
                && view.confirm_cooldown_remaining_ms == 0;
            if can_confirm {
                return Some(TradeClickOutcome::Action(TradeAction::Confirm));
            }
            return Some(TradeClickOutcome::Consumed);
        }
        if !view.self_locked {
            if let Some(grid_id) = screen.tree.find("SelfItemsBox") {
                if let Some(grid_w) = screen.tree.widget(grid_id) {
                    if !grid_w.flags.contains(WidgetFlags::HIDDEN)
                        && grid_w.absolute.contains(cursor)
                    {
                        if let Some((gx, gy)) = legacy_grid_cell_at(
                            grid_w.absolute,
                            TRADE_GRID_WIDTH,
                            TRADE_GRID_HEIGHT,
                            cursor,
                        ) {
                            if view.self_items.iter().any(|e| e.x == gx && e.y == gy) {
                                return Some(TradeClickOutcome::Action(TradeAction::GetItem(
                                    gx, gy,
                                )));
                            }
                            return Some(TradeClickOutcome::Action(TradeAction::OfferBagItem));
                        }
                    }
                }
            }
        }
        return Some(TradeClickOutcome::Consumed);
    }

    if !view.self_locked {
        for entry in &view.self_items {
            let (_, scissor) =
                grid_cell_rect(root.absolute, panel_clip, SELF_GRID_X, entry.x, entry.y);
            if !scissor.is_empty() && scissor.contains(cursor) {
                return Some(TradeClickOutcome::Action(TradeAction::GetItem(
                    entry.x, entry.y,
                )));
            }
        }
    }

    let Some(btn) = trade_buttons(root.absolute, panel_clip, view)
        .into_iter()
        .find(|b| b.scissor.contains(cursor))
    else {
        return Some(TradeClickOutcome::Consumed);
    };

    if !btn.enabled {
        return Some(TradeClickOutcome::Consumed);
    }

    match btn.kind {
        TradeButtonKind::StepCopper(delta) => {
            ui.offer_copper_draft = ui
                .offer_copper_draft
                .saturating_add(delta)
                .clamp(0, view.bag_silver.max(0));
            ui.status_banner = None;
            Some(TradeClickOutcome::Consumed)
        }
        TradeButtonKind::ClearCopper => {
            ui.offer_copper_draft = 0;
            ui.status_banner = None;
            Some(TradeClickOutcome::Consumed)
        }
        TradeButtonKind::Action(TradeAction::SetSilver(_)) => Some(TradeClickOutcome::Action(
            TradeAction::SetSilver(ui.offer_copper_draft),
        )),
        TradeButtonKind::Action(action) => Some(TradeClickOutcome::Action(action)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx2_ui::widgets::MemoryClipboard;
    use jx2_ui::LayoutLoader;

    const TEST_SCREEN_HASH: u32 = 0x4A58_9912;

    fn open_test_screen(ini: &[u8]) -> DawnUiShell {
        let doc = parse_layout(ini, TEST_SCREEN_HASH);
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![doc]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(TEST_SCREEN_HASH));
        shell
    }

    #[test]
    fn height_overrides_survive_tree_reflow() {
        let mut shell = open_test_screen(
            b"\
[Main]
._WndType=WndWindow
Left=10
Top=20
Width=200
Height=100

[EditVal]
._WndType=WndText
._Parent=Main
Left=8
Top=10
Width=80
Height=0

[TxtVal]
._WndType=WndText
._Parent=Main
Left=8
Top=34
Width=80
Height=0
",
        );
        let screen = shell.screens_mut().last_mut().unwrap();
        let edit_id = screen.tree.find("EditVal").unwrap();
        let text_id = screen.tree.find("TxtVal").unwrap();
        assert_eq!(screen.tree.widget(edit_id).unwrap().absolute.height, 0);
        assert_eq!(screen.tree.widget(text_id).unwrap().absolute.height, 0);

        set_widget_edit(screen, "EditVal", "4", false, Some(14));
        ensure_text_height(screen, "TxtVal", 14);
        screen.tree.reflow();

        let edit_w = screen.tree.widget(edit_id).unwrap();
        assert!(edit_w.local.height >= 14);
        assert!(edit_w.absolute.height >= 14);
        assert!(!edit_w.clip.is_empty());

        let text_w = screen.tree.widget(text_id).unwrap();
        assert!(text_w.local.height >= 14);
        assert!(text_w.absolute.height >= 14);
        assert!(!text_w.clip.is_empty());
    }

    #[test]
    fn widget_hit_rejects_widget_with_hidden_ancestor() {
        let mut shell = open_test_screen(
            b"\
[Main]
._WndType=WndWindow
Left=10
Top=20
Width=200
Height=100

[Group]
._WndType=WndWindow
._Parent=Main
Left=10
Top=10
Width=120
Height=60

[Btn]
._WndType=WndButton
._Parent=Group
Left=5
Top=5
Width=50
Height=20
",
        );
        let screen = shell.screens_mut().last_mut().unwrap();
        let btn_id = screen.tree.find("Btn").unwrap();
        let group_id = screen.tree.find("Group").unwrap();
        let main_id = screen.tree.find("Main").unwrap();
        let cursor = screen.tree.widget(btn_id).unwrap().absolute.center();

        assert!(widget_hit(screen, "Btn", cursor));

        screen
            .tree
            .widget_mut(group_id)
            .unwrap()
            .flags
            .insert(WidgetFlags::HIDDEN);
        assert!(!widget_hit(screen, "Btn", cursor));

        screen
            .tree
            .widget_mut(group_id)
            .unwrap()
            .flags
            .remove(WidgetFlags::HIDDEN);
        screen
            .tree
            .widget_mut(main_id)
            .unwrap()
            .flags
            .insert(WidgetFlags::HIDDEN);
        assert!(!widget_hit(screen, "Btn", cursor));
    }

    #[test]
    fn trade_yinpiao_widgets_track_optional_balance_availability() {
        let mut doc = parse_layout(
            b"\
[Main]
._WndType=WndWindow
Left=10
Top=20
Width=400
Height=300

[SelfHighYinpiao]
._WndType=WndEdit
._Parent=Main
Left=10
Top=40
Width=60
Height=16

[OtherHighYinpiao]
._WndType=WndText
._Parent=Main
Left=80
Top=40
Width=60
Height=16

[TextSelfHighYinPiao]
._WndType=WndText
._Parent=Main
Left=150
Top=40
Width=60
Height=16

[SelfLowYinpiao]
._WndType=WndEdit
._Parent=Main
Left=10
Top=60
Width=60
Height=16

[OtherLowYinpiao]
._WndType=WndText
._Parent=Main
Left=80
Top=60
Width=60
Height=16

[TextSelfLowYinPiao]
._WndType=WndText
._Parent=Main
Left=150
Top=60
Width=60
Height=16
",
            LEGACY_TRADE_PANEL_HASH,
        );
        doc.hash = LEGACY_TRADE_PANEL_HASH;
        let mut shell = DawnUiShell::new(
            LayoutLoader::from_docs(vec![doc]),
            (800, 600),
            Box::new(MemoryClipboard::default()),
        );
        assert!(shell.open(LEGACY_TRADE_PANEL_HASH));
        let mut ui = TradeUiState::default();

        // None balances -> Yinpiao widgets stay hidden/disabled.
        let mut view = TradePanelView::default();
        {
            let screen = shell.screens_mut().last_mut().unwrap();
            sync_legacy_trade_widgets(screen, &view, &mut ui, "Self");
            let w = screen
                .tree
                .widget(screen.tree.find("SelfHighYinpiao").unwrap())
                .unwrap();
            assert!(w.flags.contains(WidgetFlags::HIDDEN));
            assert!(w.flags.contains(WidgetFlags::DISABLED));
        }

        // Some balances -> Yinpiao widgets become visible and show values.
        view.self_high_yinpiao_balance = Some(15);
        view.self_high_yinpiao = 3;
        view.partner_high_yinpiao = 5;
        view.self_low_yinpiao_balance = Some(25);
        view.self_low_yinpiao = 7;
        view.partner_low_yinpiao = 9;
        {
            let screen = shell.screens_mut().last_mut().unwrap();
            sync_legacy_trade_widgets(screen, &view, &mut ui, "Self");
            let self_hi_id = screen.tree.find("SelfHighYinpiao").unwrap();
            let self_lo_id = screen.tree.find("SelfLowYinpiao").unwrap();
            let self_hi = screen.tree.widget(self_hi_id).unwrap();
            assert!(!self_hi.flags.contains(WidgetFlags::HIDDEN));
            assert!(!self_hi.flags.contains(WidgetFlags::DISABLED));
            assert_eq!(screen.edit_value(self_hi_id), "3");
            assert_eq!(screen.edit_value(self_lo_id), "7");
            let bal_hi = screen
                .tree
                .widget(screen.tree.find("TextSelfHighYinPiao").unwrap())
                .unwrap();
            assert_eq!(
                bal_hi.props.get("$Text"),
                Some(&RawValue::Text("15".into()))
            );
            let other_lo = screen
                .tree
                .widget(screen.tree.find("OtherLowYinpiao").unwrap())
                .unwrap();
            assert_eq!(
                other_lo.props.get("$Text"),
                Some(&RawValue::Text("9".into()))
            );

            // Unlocked user edits (both unfocused and actively focused) are not clobbered on resync.
            screen.set_edit_text(self_hi_id, "12");
            assert!(screen.focus_edit(self_lo_id, 100));
            screen.set_edit_text(self_lo_id, "21");
            sync_legacy_trade_widgets(screen, &view, &mut ui, "Self");
            assert_eq!(screen.edit_value(self_hi_id), "12");
            assert_eq!(screen.edit_value(self_lo_id), "21");

            // Even if server offer updates while focused and unlocked, active typing is preserved.
            view.self_low_yinpiao = 8;
            sync_legacy_trade_widgets(screen, &view, &mut ui, "Self");
            assert_eq!(screen.edit_value(self_lo_id), "21");

            // Once locked, edits sync to the authoritative server offer values.
            view.self_locked = true;
            sync_legacy_trade_widgets(screen, &view, &mut ui, "Self");
            assert_eq!(screen.edit_value(self_hi_id), "3");
            assert_eq!(screen.edit_value(self_lo_id), "8");
        }
    }
}

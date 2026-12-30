use super::*;

const F4_SORT_BTN_GEOM: (i32, i32, i32, i32) = (16, 342, 56, 20);
const F4_SORT_CONFIRM_BTN_GEOM: (i32, i32, i32, i32) = (14, 84, 128, 26);
const F4_SORT_CANCEL_BTN_GEOM: (i32, i32, i32, i32) = (158, 84, 128, 26);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PanelItemHoverKey {
    Storage {
        screen: jx2_ui::ScreenId,
        item_id: u32,
    },
    Shop {
        screen: jx2_ui::ScreenId,
        slot_idx: usize,
        key: jx2_item::ItemKey,
    },
    EquipShop {
        screen: jx2_ui::ScreenId,
        good_id: u32,
        key: jx2_item::ItemKey,
    },
    TradeSelf {
        screen: jx2_ui::ScreenId,
        item_id: u32,
    },
    TradePartner {
        screen: jx2_ui::ScreenId,
        item_id: u32,
    },
    StallSeller {
        screen: jx2_ui::ScreenId,
        item_id: u32,
    },
    StallBuyer {
        screen: jx2_ui::ScreenId,
        item_id: u32,
    },
    QuickBar {
        screen: jx2_ui::ScreenId,
        page: u8,
        col: u8,
        item_id: u32,
    },
}

pub(super) fn resolve_hovered_panel_item(
    shell: &DawnUiShell,
    world: &WorldItems,
    cursor: PointI,
) -> Option<(PanelItemHoverKey, WidgetId)> {
    if shell.has_modal() {
        return None;
    }
    let viewport = shell.viewport();
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    if !viewport_rect.contains(cursor) {
        return None;
    }
    if let Some((window_rect, _)) = world
        .social
        .skill_ui
        .selector
        .layout_cells(&world.sim.session, viewport)
    {
        if window_rect.intersect(&viewport_rect).contains(cursor) {
            return None;
        }
    }
    let top_screen = shell
        .screens()
        .iter()
        .rev()
        .find(|s| !shell.accepts_input(s.id) || s.tree.hit_test(cursor).is_some())?;
    if !shell.accepts_input(top_screen.id) {
        return None;
    }

    if storage::is_storage_panel_hash(top_screen.hash) {
        let (gx, gy) = storage::storage_cell_at(shell, cursor)?;
        let view = world.sim.session.storage_panel_view();
        let entry = view
            .page_items
            .iter()
            .find(|e| e.x == gx && e.page_y == gy)?;
        return Some((
            PanelItemHoverKey::Storage {
                screen: top_screen.id,
                item_id: entry.item.id,
            },
            top_screen.root,
        ));
    }
    if shop::is_shop_panel_hash(top_screen.hash) {
        let view = world.sim.session.merchant_shop_view();
        let slot_idx = shop::shop_cell_at(shell, cursor, view.page_items.len())?;
        let item = view.page_items.get(slot_idx)?;
        return Some((
            PanelItemHoverKey::Shop {
                screen: top_screen.id,
                slot_idx,
                key: jx2_item::ItemKey {
                    genre: item.genre,
                    detail: item.detail,
                    particular: item.particular,
                },
            },
            top_screen.root,
        ));
    }
    if equip_shop_panel::is_equip_shop_hash(top_screen.hash) {
        let view = world.sim.session.equip_shop_view();
        let (good_id, key) = equip_shop_panel::hovered_equip_shop_good(
            top_screen,
            &view,
            viewport,
            cursor,
            world.economy.equip_shop_ui.scroll_offset,
        )?;
        return Some((
            PanelItemHoverKey::EquipShop {
                screen: top_screen.id,
                good_id,
                key,
            },
            top_screen.root,
        ));
    }
    if trade::is_trade_panel_hash(top_screen.hash) {
        let view = world.sim.session.trade_view();
        let (is_self, item_id) = trade::hovered_trade_item(top_screen, &view, viewport, cursor)?;
        let key = if is_self {
            PanelItemHoverKey::TradeSelf {
                screen: top_screen.id,
                item_id,
            }
        } else {
            PanelItemHoverKey::TradePartner {
                screen: top_screen.id,
                item_id,
            }
        };
        return Some((key, top_screen.root));
    }
    if stall::is_stall_manage_hash(top_screen.hash) || stall::is_stall_buy_hash(top_screen.hash) {
        let seller_view = world.sim.session.seller_stall_view();
        let buyer_view = world.sim.session.buyer_stall_view();
        let (is_seller, item_id) =
            stall::hovered_stall_item(top_screen, &seller_view, &buyer_view, viewport, cursor)?;
        let key = if is_seller {
            PanelItemHoverKey::StallSeller {
                screen: top_screen.id,
                item_id,
            }
        } else {
            PanelItemHoverKey::StallBuyer {
                screen: top_screen.id,
                item_id,
            }
        };
        return Some((key, top_screen.root));
    }
    if top_screen.hash == skill_screen::LEGACY_QUICKBAR_HASH {
        let (col, item_id) = skill_screen::hovered_quickbar_item(
            top_screen,
            &world.sim.session,
            &world.social.skill_ui,
            viewport,
            cursor,
        )?;
        return Some((
            PanelItemHoverKey::QuickBar {
                screen: top_screen.id,
                page: world.social.skill_ui.quickbar_page,
                col,
                item_id,
            },
            top_screen.root,
        ));
    }
    None
}

pub(super) fn draw_panel_item_tooltip_overlay(
    shell: &DawnUiShell,
    world: &WorldItems,
    cursor: PointI,
    now_ms: u32,
    list: &mut DrawList,
    metrics: &dyn TextMetrics,
) -> bool {
    let Some(visible_key) = world.viewport.panel_item_tooltips.visible(now_ms) else {
        return false;
    };
    let Some((live_key, widget_id)) = resolve_hovered_panel_item(shell, world, cursor) else {
        return false;
    };
    if live_key != visible_key {
        return false;
    }

    let lines = match visible_key {
        PanelItemHoverKey::Storage { item_id, .. } => {
            let view = world.sim.session.storage_panel_view();
            let Some(entry) = view.page_items.iter().find(|e| e.item.id == item_id) else {
                return false;
            };
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.sim.session,
                entry.item.key,
                Some(&entry.item),
                false,
                world.sim.tables.as_ref(),
                None,
            )
        }
        PanelItemHoverKey::Shop { slot_idx, key, .. } => {
            let view = world.sim.session.merchant_shop_view();
            let Some(item) = view.page_items.get(slot_idx) else {
                return false;
            };
            let live_item_key = jx2_item::ItemKey {
                genre: item.genre,
                detail: item.detail,
                particular: item.particular,
            };
            if live_item_key != key {
                return false;
            }
            let offer_price = (item.unit_price_copper > 0)
                .then(|| i32::try_from(item.unit_price_copper).unwrap_or(i32::MAX));
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.sim.session,
                key,
                None,
                false,
                world.sim.tables.as_ref(),
                offer_price,
            )
        }
        PanelItemHoverKey::EquipShop { good_id, key, .. } => {
            let view = world.sim.session.equip_shop_view();
            if !view.page_goods.iter().any(|g| g.good_id == good_id) {
                return false;
            }
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.sim.session,
                key,
                None,
                false,
                world.sim.tables.as_ref(),
                None,
            )
        }
        PanelItemHoverKey::TradeSelf { item_id, .. } => {
            let view = world.sim.session.trade_view();
            let Some(entry) = view.self_items.iter().find(|e| e.item.id == item_id) else {
                return false;
            };
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.sim.session,
                entry.item.key,
                Some(&entry.item),
                false,
                world.sim.tables.as_ref(),
                None,
            )
        }
        PanelItemHoverKey::TradePartner { item_id, .. } => {
            let view = world.sim.session.trade_view();
            let Some(entry) = view.partner_items.iter().find(|e| e.item.id == item_id) else {
                return false;
            };
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.sim.session,
                entry.item.key,
                Some(&entry.item),
                false,
                world.sim.tables.as_ref(),
                None,
            )
        }
        PanelItemHoverKey::StallSeller { item_id, .. } => {
            let view = world.sim.session.seller_stall_view();
            let Some(entry) = view.items.iter().find(|e| e.item.id == item_id) else {
                return false;
            };
            let offer_price = (entry.price_copper > 0)
                .then(|| i32::try_from(entry.price_copper).unwrap_or(i32::MAX));
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.sim.session,
                entry.item.key,
                Some(&entry.item),
                false,
                world.sim.tables.as_ref(),
                offer_price,
            )
        }
        PanelItemHoverKey::StallBuyer { item_id, .. } => {
            let view = world.sim.session.buyer_stall_view();
            let Some(entry) = view.items.iter().find(|e| e.item.id == item_id) else {
                return false;
            };
            let offer_price = (entry.price_copper > 0)
                .then(|| i32::try_from(entry.price_copper).unwrap_or(i32::MAX));
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.sim.session,
                entry.item.key,
                Some(&entry.item),
                false,
                world.sim.tables.as_ref(),
                offer_price,
            )
        }
        PanelItemHoverKey::QuickBar { item_id, .. } => {
            let Some(placed) = world
                .sim
                .session
                .inventory()
                .and_then(|inv| inv.item(item_id))
            else {
                return false;
            };
            jx2_ui::build_item_tooltip_lines_for_session(
                &world.sim.session,
                placed.item.key,
                Some(&placed.item),
                placed.location.room == jx2_item::ROOM_EQUIP,
                world.sim.tables.as_ref(),
                None,
            )
        }
    };

    let _ = jx2_ui::draw_item_tooltip_lines(
        list,
        widget_id,
        cursor,
        shell.viewport(),
        &lines,
        [130, 140, 160, 255],
        metrics,
    );
    true
}

pub(super) fn draw_f4_protection_status(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    enabled: Option<bool>,
) {
    let Some(enabled) = enabled else {
        return;
    };
    let Some(root) = screen.tree.widget(screen.root) else {
        return;
    };
    if root.flags.contains(WidgetFlags::HIDDEN) {
        return;
    }
    let rect = RectI::new(root.absolute.x + 16, root.absolute.y + 324, 118, 16);
    let viewport_rect = RectI::new(0, 0, viewport.0.max(1), viewport.1.max(1));
    let scissor = rect.intersect(&root.clip).intersect(&viewport_rect);
    if scissor.is_empty() {
        return;
    }
    part.items.push(DrawItem::Text(UiTextCmd {
        widget: screen.root,
        text: Arc::from(if enabled {
            "Protection on"
        } else {
            "Protection off"
        }),
        font: 12,
        color: [230, 236, 245],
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

fn f4_sort_clipped_rect(
    root: RectI,
    panel_clip: RectI,
    geom: (i32, i32, i32, i32),
) -> (RectI, RectI) {
    let rect = RectI::new(root.x + geom.0, root.y + geom.1, geom.2, geom.3);
    let scissor = rect.intersect(&panel_clip);
    (rect, scissor)
}

fn push_f4_sort_text(
    part: &mut DrawList,
    widget: jx2_ui::WidgetId,
    label: &str,
    color: [u8; 3],
    rect: RectI,
    scissor: RectI,
    h_align: u8,
) {
    part.items.push(DrawItem::Text(UiTextCmd {
        widget,
        text: Arc::from(label),
        font: 12,
        color,
        border: None,
        rect,
        h_align,
        v_align: 1,
        multiline: false,
        row_space: 0,
        scissor,
    }));
    part.stats.texts += 1;
}

fn draw_f4_control_button(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    geom: (i32, i32, i32, i32),
    label: &str,
    active: bool,
) {
    let Some((root, panel_clip)) = panel_clip_rect(screen, viewport) else {
        return;
    };
    let (rect, scissor) = f4_sort_clipped_rect(root, panel_clip, geom);
    if scissor.is_empty() {
        return;
    }
    let (fill, border) = if active {
        ([54, 78, 108, 240], [160, 200, 245, 255])
    } else {
        ([36, 48, 68, 235], [116, 140, 176, 255])
    };
    append_solid_box(part, screen.root, rect, fill, border, scissor);
    push_f4_sort_text(part, screen.root, label, [240, 244, 250], rect, scissor, 1);
}

pub(super) fn draw_f4_sort_button(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    active: bool,
) {
    draw_f4_control_button(screen, part, viewport, F4_SORT_BTN_GEOM, "Sort", active);
}

pub(super) fn draw_f4_protect_button(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
    enabled: Option<bool>,
    active: bool,
) {
    draw_f4_control_button(
        screen,
        part,
        viewport,
        item_protection::F4_PROTECT_BTN_GEOM,
        item_protection::f4_protection_button_label(enabled),
        active,
    );
}

fn hit_f4_control_button(shell: &DawnUiShell, cursor: PointI, geom: (i32, i32, i32, i32)) -> bool {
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
    let (_, scissor) = f4_sort_clipped_rect(root, panel_clip, geom);
    !scissor.is_empty() && scissor.contains(cursor)
}

pub(super) fn hit_f4_sort_button(shell: &DawnUiShell, cursor: PointI) -> bool {
    hit_f4_control_button(shell, cursor, F4_SORT_BTN_GEOM)
}

pub(super) fn hit_f4_protect_button(shell: &DawnUiShell, cursor: PointI) -> bool {
    hit_f4_control_button(shell, cursor, item_protection::F4_PROTECT_BTN_GEOM)
}

pub(super) fn draw_f4_sort_confirm_modal(
    screen: &OpenScreen,
    part: &mut DrawList,
    viewport: (i32, i32),
) {
    let Some((root, panel_clip)) = prepend_panel_background(
        screen,
        part,
        viewport,
        [20, 24, 36, 255],
        [136, 154, 184, 255],
    ) else {
        return;
    };
    let (prompt_rect, prompt_clip) = f4_sort_clipped_rect(root, panel_clip, (14, 42, 272, 20));
    if !prompt_clip.is_empty() {
        push_f4_sort_text(
            part,
            screen.root,
            "Sort F4 inventory?",
            [236, 240, 248],
            prompt_rect,
            prompt_clip,
            0,
        );
    }
    for (label, geom) in [
        ("Confirm", F4_SORT_CONFIRM_BTN_GEOM),
        ("Cancel", F4_SORT_CANCEL_BTN_GEOM),
    ] {
        let (rect, scissor) = f4_sort_clipped_rect(root, panel_clip, geom);
        if scissor.is_empty() {
            continue;
        }
        append_solid_box(
            part,
            screen.root,
            rect,
            [44, 52, 68, 240],
            [160, 174, 198, 255],
            scissor,
        );
        push_f4_sort_text(part, screen.root, label, [242, 242, 246], rect, scissor, 1);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum F4SortModalOutcome {
    Consumed,
    Confirm,
    Cancel,
}

pub(super) fn handle_f4_sort_modal_click(
    shell: &DawnUiShell,
    cursor: PointI,
) -> Option<F4SortModalOutcome> {
    let modal = shell
        .screens()
        .iter()
        .rev()
        .find(|s| s.hash == F4_SORT_CONFIRM_MODAL_HASH)?;
    if !shell.accepts_input(modal.id) {
        return None;
    }
    let (root, panel_clip) = panel_clip_rect(modal, shell.viewport())?;
    if !panel_clip.contains(cursor) {
        return None;
    }
    let (_, confirm_clip) = f4_sort_clipped_rect(root, panel_clip, F4_SORT_CONFIRM_BTN_GEOM);
    if !confirm_clip.is_empty() && confirm_clip.contains(cursor) {
        return Some(F4SortModalOutcome::Confirm);
    }
    let (_, cancel_clip) = f4_sort_clipped_rect(root, panel_clip, F4_SORT_CANCEL_BTN_GEOM);
    if !cancel_clip.is_empty() && cancel_clip.contains(cursor) {
        return Some(F4SortModalOutcome::Cancel);
    }
    Some(F4SortModalOutcome::Consumed)
}

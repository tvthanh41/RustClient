use super::*;

impl ScreenHost {
    pub(super) fn input_shop_f4_clicks(
        &mut self,
        result: &mut ShellResult,
        now_ms: u32,
        pending: &mut PendingInput,
    ) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        if let Some(outcome) = {
            let ot_view = world.session.offline_trade_view();
            offline_trade_panel::handle_offline_trade_click(
                &self.shell,
                &ot_view,
                self.last_cursor,
                world.storage_ui.selected_bag_item,
                &mut world.offline_trade_ui,
            )
        } {
            match outcome {
                offline_trade_panel::OfflineTradeClickOutcome::Consumed
                | offline_trade_panel::OfflineTradeClickOutcome::SelectSlot(_) => {}
                offline_trade_panel::OfflineTradeClickOutcome::AddItem(id) => {
                    world.session.offline_trade_add_item(id);
                    world.storage_ui.selected_bag_item = None;
                }
                offline_trade_panel::OfflineTradeClickOutcome::RemoveItem(id) => {
                    world.session.offline_trade_remove_item(id);
                }
                offline_trade_panel::OfflineTradeClickOutcome::ClosePanel => {
                    let _ = close_screen_by_hash(
                        &mut self.shell,
                        offline_trade_panel::LEGACY_OFFLINE_TRADE_HASH,
                    );
                    let _ = close_screen_by_hash(
                        &mut self.shell,
                        offline_trade_panel::OFFLINE_TRADE_PANEL_HASH,
                    );
                    world.session.offline_trade_reset_local();
                    world.offline_trade_ui.reset();
                }
            }
            let ot_view = world.session.offline_trade_view();
            offline_trade_panel::sync_offline_trade_widgets(
                &mut self.shell,
                &ot_view,
                &mut world.offline_trade_ui,
            );
            result.consumed = true;
            result.redraw = true;
        } else if let Some(outcome) = {
            let es_view = world.session.equip_shop_view();
            equip_shop_panel::handle_equip_shop_click(
                &self.shell,
                &es_view,
                self.last_cursor,
                &mut world.equip_shop_ui,
            )
        } {
            match outcome {
                equip_shop_panel::EquipShopClickOutcome::Consumed
                | equip_shop_panel::EquipShopClickOutcome::SelectGood(_)
                | equip_shop_panel::EquipShopClickOutcome::SelectExchange(_) => {}
                equip_shop_panel::EquipShopClickOutcome::ClosePanel => {
                    world.session.close_equip_shop_local();
                    let _ = close_screen_by_hash(
                        &mut self.shell,
                        equip_shop_panel::LEGACY_EQUIP_SHOP_HASH,
                    );
                    let _ = close_screen_by_hash(
                        &mut self.shell,
                        equip_shop_panel::EQUIP_SHOP_PANEL_HASH,
                    );
                    world.equip_shop_ui.reset_selection();
                    world.equip_shop_ui.prev_is_open = false;
                    world.equip_shop_ui.prev_shop_id = None;
                }
                equip_shop_panel::EquipShopClickOutcome::PrevPage => {
                    let cur = world.session.equip_shop_view().page;
                    if cur > 0 {
                        let _ = world.session.set_equip_shop_page(cur - 1);
                        world.equip_shop_ui.reset_selection();
                    }
                }
                equip_shop_panel::EquipShopClickOutcome::NextPage => {
                    let view = world.session.equip_shop_view();
                    if view.page + 1 < view.page_count {
                        let _ = world.session.set_equip_shop_page(view.page + 1);
                        world.equip_shop_ui.reset_selection();
                    }
                }
                equip_shop_panel::EquipShopClickOutcome::Exchange {
                    good_id,
                    exchange_id,
                    count,
                } => {
                    match world
                        .session
                        .equip_shop_exchange(good_id, exchange_id, count)
                    {
                        Ok(_) => {
                            world.equip_shop_ui.status_banner = None;
                        }
                        Err(err) => {
                            world.equip_shop_ui.status_banner =
                                Some(equip_shop_panel::format_equip_shop_error(err));
                        }
                    }
                }
            }
            let view = world.session.equip_shop_view();
            equip_shop_panel::sync_equip_shop_widgets(
                &mut self.shell,
                &view,
                &mut world.equip_shop_ui,
            );
            result.consumed = true;
            result.redraw = true;
        } else if let Some(outcome) = {
            let shop_view = world.session.merchant_shop_view();
            shop::handle_shop_click(
                &self.shell,
                &shop_view,
                self.last_cursor,
                &mut world.shop_ui,
            )
        } {
            match outcome {
                shop::ShopClickOutcome::Consumed => {}
                shop::ShopClickOutcome::ClosePanel => {
                    close_shop_with_f4(&mut self.shell, world);
                }
                shop::ShopClickOutcome::SetMode(mode) => {
                    world.shop_ui.mode = mode;
                    world.shop_ui.status_banner = None;
                }
                shop::ShopClickOutcome::PrevPage => {
                    let cur = world.session.merchant_shop_view().active_page;
                    if cur > 0 {
                        let _ = world.session.set_shop_active_page(cur - 1);
                        world.shop_ui.status_banner = None;
                    }
                }
                shop::ShopClickOutcome::NextPage => {
                    let view = world.session.merchant_shop_view();
                    if view.active_page + 1 < view.page_count {
                        let _ = world.session.set_shop_active_page(view.active_page + 1);
                        world.shop_ui.status_banner = None;
                    }
                }
                shop::ShopClickOutcome::OpenBuyModal(buy_idx) => {
                    let view = world.session.merchant_shop_view();
                    if let Some(entry) = view.item_by_buy_idx(buy_idx) {
                        let name = if entry.name.is_empty() {
                            format!("Goods #{}", entry.goods_id)
                        } else {
                            entry.name.clone()
                        };
                        world.shop_ui.pending_buy = Some(shop::PendingShopBuy {
                            buy_idx: entry.buy_idx,
                            name,
                            unit_price_copper: entry.unit_price_copper,
                            coin: entry.coin,
                            count: SHOP_MIN_BUY_COUNT,
                        });
                        world.shop_ui.modal_status_banner = None;
                        let _ = open_preferred_world_screen(
                            &mut self.shell,
                            self.pak_source.as_ref(),
                            self.audio.as_ref(),
                            shop::LEGACY_SHOP_BUY_MODAL_HASH,
                            shop::SHOP_BUY_MODAL_HASH,
                            true,
                        );
                        shop::sync_legacy_shop_widgets(&mut self.shell, &view, &mut world.shop_ui);
                    }
                }
                shop::ShopClickOutcome::ConfirmBuy => {
                    if let Some(buy) = world.shop_ui.pending_buy.clone() {
                        let res = if !self.game_transport.is_connected() {
                            Err(ShopError::Disconnected)
                        } else {
                            world.session.shop_buy(buy.buy_idx, buy.count).map(|_| ())
                        };
                        match res {
                            Ok(()) => {
                                world.shop_ui.pending_buy = None;
                                world.shop_ui.modal_status_banner = None;
                                world.shop_ui.status_banner = None;
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    shop::LEGACY_SHOP_BUY_MODAL_HASH,
                                );
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    shop::SHOP_BUY_MODAL_HASH,
                                );
                            }
                            Err(err) => {
                                world.shop_ui.modal_status_banner =
                                    Some(shop::format_shop_error(err));
                            }
                        }
                    }
                }
                shop::ShopClickOutcome::CancelBuyModal => {
                    world.shop_ui.pending_buy = None;
                    world.shop_ui.modal_status_banner = None;
                    let _ = close_screen_by_hash(&mut self.shell, shop::LEGACY_SHOP_BUY_MODAL_HASH);
                    let _ = close_screen_by_hash(&mut self.shell, shop::SHOP_BUY_MODAL_HASH);
                }
                shop::ShopClickOutcome::ConfirmSell => {
                    if let Some(sell) = world.shop_ui.pending_sell.clone() {
                        let res = if !self.game_transport.is_connected() {
                            Err(ShopError::Disconnected)
                        } else if !sell.quote.sellable {
                            Err(ShopError::ItemNotSellable)
                        } else {
                            world.session.shop_sell(sell.item_id).map(|_| ())
                        };
                        match res {
                            Ok(()) => {
                                world.shop_ui.pending_sell = None;
                                world.shop_ui.modal_status_banner = None;
                                world.shop_ui.status_banner = None;
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    shop::LEGACY_SHOP_SELL_MODAL_HASH,
                                );
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    shop::SHOP_SELL_MODAL_HASH,
                                );
                            }
                            Err(err) => {
                                world.shop_ui.modal_status_banner =
                                    Some(shop::format_shop_error(err));
                            }
                        }
                    }
                }
                shop::ShopClickOutcome::CancelSellModal => {
                    world.shop_ui.pending_sell = None;
                    world.shop_ui.modal_status_banner = None;
                    let _ =
                        close_screen_by_hash(&mut self.shell, shop::LEGACY_SHOP_SELL_MODAL_HASH);
                    let _ = close_screen_by_hash(&mut self.shell, shop::SHOP_SELL_MODAL_HASH);
                }
                shop::ShopClickOutcome::ConfirmRepair => {
                    if let Some(repair) = world.shop_ui.pending_repair.clone() {
                        let res = if !self.game_transport.is_connected() {
                            Err(ShopError::Disconnected)
                        } else {
                            let item_check = world
                                .session
                                .inventory()
                                .ok_or(ShopError::ItemsNotConfigured)
                                .and_then(|inv| {
                                    let room = inv
                                        .room_view(repair.room)
                                        .ok_or(ShopError::InvalidLocation)?;
                                    if repair.x >= room.width || repair.y >= room.height {
                                        return Err(ShopError::InvalidLocation);
                                    }
                                    let idx = usize::from(repair.y) * usize::from(room.width)
                                        + usize::from(repair.x);
                                    let matches = room
                                        .cells
                                        .get(idx)
                                        .and_then(|cell| cell.as_ref())
                                        .is_some_and(|placed| placed.item.id == repair.item_id);
                                    if matches {
                                        Ok(())
                                    } else {
                                        Err(ShopError::ItemNotFound)
                                    }
                                });
                            match item_check {
                                Ok(()) => world
                                    .session
                                    .shop_repair(repair.room, repair.x, repair.y, repair.mode)
                                    .map(|_| ()),
                                Err(err) => Err(err),
                            }
                        };
                        match res {
                            Ok(()) => {
                                world.shop_ui.pending_repair = None;
                                world.shop_ui.pending_repair_cost_copper = None;
                                world.shop_ui.modal_status_banner = None;
                                world.shop_ui.status_banner = None;
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    shop::LEGACY_SHOP_REPAIR_MODAL_HASH,
                                );
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    shop::SHOP_REPAIR_MODAL_HASH,
                                );
                            }
                            Err(err) => {
                                world.shop_ui.modal_status_banner =
                                    Some(shop::format_shop_error(err));
                            }
                        }
                    }
                }
                shop::ShopClickOutcome::CancelRepairModal => {
                    world.shop_ui.pending_repair = None;
                    world.shop_ui.pending_repair_cost_copper = None;
                    world.shop_ui.modal_status_banner = None;
                    let _ =
                        close_screen_by_hash(&mut self.shell, shop::LEGACY_SHOP_REPAIR_MODAL_HASH);
                    let _ = close_screen_by_hash(&mut self.shell, shop::SHOP_REPAIR_MODAL_HASH);
                }
                shop::ShopClickOutcome::OpenHelp => {
                    let vfs = Self::resolve_world_vfs(
                        self.world_vfs_override.as_ref(),
                        self.world_bootstrap.as_ref(),
                    );
                    let mut ctx = make_parity_ctx(
                        &mut self.shell,
                        &mut world.session,
                        self.pak_source.as_ref(),
                        vfs,
                        self.audio.as_ref(),
                        self.last_cursor,
                        now_ms,
                    );
                    let _ = world.parity.dispatch_ui_action(
                        &UiAction::RunScript("Open([[help]])".into()),
                        &mut ctx,
                    );
                }
            }
            result.consumed = true;
            result.redraw = true;
        } else if let Some(outcome) = handle_f4_sort_modal_click(&self.shell, self.last_cursor) {
            match outcome {
                F4SortModalOutcome::Consumed => {}
                F4SortModalOutcome::Confirm => {
                    if close_screen_by_hash(&mut self.shell, F4_SORT_CONFIRM_MODAL_HASH) {
                        result.closed = Some(F4_SORT_CONFIRM_MODAL_HASH);
                    }
                    let _ = world.session.request_bag_sort();
                }
                F4SortModalOutcome::Cancel => {
                    if close_screen_by_hash(&mut self.shell, F4_SORT_CONFIRM_MODAL_HASH) {
                        result.closed = Some(F4_SORT_CONFIRM_MODAL_HASH);
                    }
                }
            }
            result.consumed = true;
            result.redraw = true;
        } else if let Some(outcome) =
            item_protection::handle_f4_protection_modal_click(&self.shell, self.last_cursor)
        {
            match outcome {
                item_protection::F4ProtectionModalOutcome::Consumed => {}
                item_protection::F4ProtectionModalOutcome::Confirm => {
                    item_protection::submit_f4_protection_modal(
                        &mut self.shell,
                        &mut world.session,
                        &mut world.protect_ui,
                    );
                }
                item_protection::F4ProtectionModalOutcome::Cancel => {
                    if item_protection::close_f4_protection_modal(
                        &mut self.shell,
                        &mut world.protect_ui,
                    ) {
                        result.closed = Some(item_protection::F4_PROTECTION_MODAL_HASH);
                    }
                }
            }
            result.consumed = true;
            result.redraw = true;
        } else if let Some(outcome) =
            item_protection::handle_item_lock_op_modal_click(&self.shell, self.last_cursor)
        {
            match outcome {
                item_protection::F4ProtectionModalOutcome::Consumed => {}
                item_protection::F4ProtectionModalOutcome::Confirm => {
                    if let Some(pkt) = item_protection::submit_item_lock_op_modal(
                        &self.shell,
                        &mut world.lock_op_ext_ui,
                    ) {
                        world
                            .session
                            .queue_client_packet(ClientPacket::ItemLockOp(Box::new(pkt)));
                        if item_protection::close_item_lock_op_modal(
                            &mut self.shell,
                            &mut world.lock_op_ext_ui,
                        ) {
                            result.closed = Some(item_protection::F4_LOCK_OP_EXT_MODAL_HASH);
                        }
                    }
                }
                item_protection::F4ProtectionModalOutcome::Cancel => {
                    if item_protection::close_item_lock_op_modal(
                        &mut self.shell,
                        &mut world.lock_op_ext_ui,
                    ) {
                        result.closed = Some(item_protection::F4_LOCK_OP_EXT_MODAL_HASH);
                    }
                }
            }
            result.consumed = true;
            result.redraw = true;
        } else if !self.shell.has_modal() {
            if stall::hit_f4_stall_button(&self.shell, self.last_cursor) {
                pending.toggle_stall_manage = true;
                result.consumed = true;
                result.redraw = true;
            } else if hit_f4_sort_button(&self.shell, self.last_cursor) {
                if self.shell.open_modal(F4_SORT_CONFIRM_MODAL_HASH) {
                    world.skill_ui.hovered_skill = None;
                    result.opened = Some(F4_SORT_CONFIRM_MODAL_HASH);
                }
                result.consumed = true;
                result.redraw = true;
            } else if hit_f4_protect_button(&self.shell, self.last_cursor) {
                let owner = skill_screen::local_player_dw_id(&world.session);
                if item_protection::open_f4_protection_modal(
                    &mut self.shell,
                    &mut world.protect_ui,
                    &world.session,
                    owner,
                    now_ms,
                ) {
                    world.skill_ui.hovered_skill = None;
                    result.opened = Some(item_protection::F4_PROTECTION_MODAL_HASH);
                }
                result.consumed = true;
                result.redraw = true;
            } else {
                return false;
            }
        } else {
            return false;
        }
        true
    }

    pub(super) fn handle_trade_clicks(&mut self, result: &mut ShellResult) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        if let Some(outcome) = {
            let trade_view = world.session.trade_view();
            trade::handle_trade_invite_click(&self.shell, &trade_view, self.last_cursor).or_else(
                || {
                    trade::handle_trade_click(
                        &self.shell,
                        &trade_view,
                        self.last_cursor,
                        &mut world.trade_ui,
                    )
                },
            )
        } {
            if let trade::TradeClickOutcome::Action(action) = outcome {
                if !self.game_transport.is_connected() {
                    world.trade_ui.status_banner =
                        Some(trade::format_trade_error(TradeError::Disconnected));
                } else {
                    let action_res = match action {
                        trade::TradeAction::ReplyInvite(accept) => {
                            world.session.reply_trade(accept).map(|_| ())
                        }
                        trade::TradeAction::OfferBagItem => {
                            offer_bag_item_to_trade(&mut world.session)
                        }
                        trade::TradeAction::GetItem(x, y) => {
                            world.session.trade_get_item(x, y).map(|_| ())
                        }
                        trade::TradeAction::SetSilver(amount) => {
                            world.session.trade_set_silver(amount).map(|_| ())
                        }
                        trade::TradeAction::SetHighYinpiao(amount) => {
                            world.session.trade_set_high_yinpiao(amount).map(|_| ())
                        }
                        trade::TradeAction::SetLowYinpiao(amount) => {
                            world.session.trade_set_low_yinpiao(amount).map(|_| ())
                        }
                        trade::TradeAction::SetSilverThenLock(amount) => world
                            .session
                            .trade_set_silver(amount)
                            .and_then(|_| world.session.trade_lock())
                            .map(|_| ()),
                        trade::TradeAction::Lock => world.session.trade_lock().map(|_| ()),
                        trade::TradeAction::Confirm => world.session.trade_confirm().map(|_| ()),
                        trade::TradeAction::Cancel => world.session.trade_cancel().map(|_| ()),
                    };
                    match action_res {
                        Ok(()) => {
                            world.trade_ui.status_banner = None;
                            sync_trade_panels_inner(
                                &mut self.shell,
                                self.pak_source.as_ref(),
                                self.audio.as_ref(),
                                world,
                                true,
                            );
                        }
                        Err(err) => {
                            world.trade_ui.status_banner = Some(trade::format_trade_error(err));
                        }
                    }
                }
            }
            result.consumed = true;
            result.redraw = true;
        } else {
            return false;
        }
        true
    }

    pub(super) fn handle_bag_cell_click(&mut self, result: &mut ShellResult) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let f4_hit_button = self
            .shell
            .screens()
            .iter()
            .rev()
            .find(|s| s.tree.hit_test(self.last_cursor).is_some())
            .filter(|s| is_f4_screen_hash(s.hash))
            .and_then(|s| {
                s.tree
                    .hit_test(self.last_cursor)
                    .and_then(|wid| s.tree.widget(wid))
            })
            .is_some_and(|w| {
                matches!(
                    w.class,
                    jx2_ui::layout::WndClass::WndButton
                        | jx2_ui::layout::WndClass::WndLabeledBtn
                        | jx2_ui::layout::WndClass::WndLabeledButton
                )
            });
        if !self.shell.has_modal() && !f4_hit_button {
            if let Some((bx, by)) = f4_bag_cell_at_for_page(
                &self.shell,
                self.last_cursor,
                world.controller.ext_bag_page(),
            ) {
                let clicked_item_id = world.session.inventory().and_then(|inv| {
                    inv.room_view(ROOM_BAG).and_then(|room| {
                        let idx = usize::from(by) * usize::from(room.width) + usize::from(bx);
                        room.cells
                            .get(idx)
                            .and_then(|cell| cell.as_ref().map(|p| p.item.id))
                    })
                });
                if world.storage_ui.selected_bag_item != clicked_item_id {
                    result.redraw = true;
                }
                world.storage_ui.selected_bag_item = clicked_item_id;
                if let Some(item_id) =
                    clicked_item_id.filter(|_| world.session.storage_panel_view().is_open)
                {
                    world.storage_ui.pending_drag = Some(storage::PendingStorageDrag {
                        item_id,
                        source: InventoryLocation {
                            room: ROOM_BAG,
                            x: bx,
                            y: by,
                        },
                        origin: self.last_cursor,
                    });
                    result.redraw = true;
                }
            }
        }
    }
}

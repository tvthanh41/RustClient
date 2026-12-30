use super::*;

impl ScreenHost {
    pub(super) fn input_storage_stall_clicks(&mut self, result: &mut ShellResult) -> bool {
        let Some(world) = self.world.as_mut() else {
            return false;
        };
        if let Some(outcome) = {
            let seller_view = world.sim.session.seller_stall_view();
            let buyer_view = world.sim.session.buyer_stall_view();
            stall::handle_stall_click(
                &self.shell,
                &seller_view,
                &buyer_view,
                self.last_cursor,
                &mut world.economy.stall_ui,
            )
        } {
            match outcome {
                stall::StallClickOutcome::Consumed => {}
                stall::StallClickOutcome::SetBanner(banner) => {
                    if !self.game_transport.is_connected() {
                        world.economy.stall_ui.status_banner =
                            Some(stall::format_stall_error(StallError::Disconnected));
                    } else {
                        match world.sim.session.stall_set_banner(&banner) {
                            Ok(_) => world.economy.stall_ui.status_banner = None,
                            Err(err) => {
                                world.economy.stall_ui.status_banner =
                                    Some(stall::format_stall_error(err));
                            }
                        }
                    }
                }
                stall::StallClickOutcome::SetBannerAndOpenStall(banner) => {
                    if !self.game_transport.is_connected() {
                        world.economy.stall_ui.status_banner =
                            Some(stall::format_stall_error(StallError::Disconnected));
                    } else {
                        match world
                            .sim
                            .session
                            .stall_set_banner(&banner)
                            .and_then(|_| world.sim.session.stall_open())
                        {
                            Ok(_) => world.economy.stall_ui.status_banner = None,
                            Err(err) => {
                                world.economy.stall_ui.status_banner =
                                    Some(stall::format_stall_error(err));
                            }
                        }
                    }
                }
                stall::StallClickOutcome::OpenPriceModal {
                    item_id,
                    price_copper,
                } => {
                    if world.sim.session.seller_stall_view().stage != SellerStallStage::Stalling {
                        world.economy.stall_ui.mark_price_target_item_id = Some(item_id);
                        world.economy.stall_ui.mark_price_draft_copper = price_copper;
                        world.economy.stall_ui.price_modal_edits_synced = None;
                        world.economy.stall_ui.status_banner = None;
                        let _ = open_preferred_world_screen(
                            &mut self.shell,
                            self.pak_source.as_ref(),
                            self.audio.as_ref(),
                            stall::LEGACY_STALL_PRICE_MODAL_HASH,
                            stall::STALL_PRICE_MODAL_HASH,
                            true,
                        );
                        let seller_view = world.sim.session.seller_stall_view();
                        let buyer_view = world.sim.session.buyer_stall_view();
                        stall::sync_legacy_stall_widgets(
                            &mut self.shell,
                            &seller_view,
                            &buyer_view,
                            &mut world.economy.stall_ui,
                        );
                    }
                }
                stall::StallClickOutcome::ConfirmMarkPrice {
                    item_id,
                    price_copper,
                } => {
                    if !self.game_transport.is_connected() {
                        world.economy.stall_ui.status_banner =
                            Some(stall::format_stall_error(StallError::Disconnected));
                    } else {
                        match world
                            .sim
                            .session
                            .stall_mark_prices(&[(item_id, price_copper)])
                        {
                            Ok(_) => {
                                world.economy.stall_ui.mark_price_target_item_id = None;
                                world.economy.stall_ui.mark_price_draft_copper = 0;
                                world.economy.stall_ui.price_modal_edits_synced = None;
                                world.economy.stall_ui.status_banner = None;
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    stall::LEGACY_STALL_PRICE_MODAL_HASH,
                                );
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    stall::STALL_PRICE_MODAL_HASH,
                                );
                            }
                            Err(err) => {
                                world.economy.stall_ui.status_banner =
                                    Some(stall::format_stall_error(err));
                            }
                        }
                    }
                }
                stall::StallClickOutcome::CancelPriceModal => {
                    world.economy.stall_ui.mark_price_target_item_id = None;
                    world.economy.stall_ui.mark_price_draft_copper = 0;
                    world.economy.stall_ui.price_modal_edits_synced = None;
                    world.economy.stall_ui.status_banner = None;
                    let _ =
                        close_screen_by_hash(&mut self.shell, stall::LEGACY_STALL_PRICE_MODAL_HASH);
                    let _ = close_screen_by_hash(&mut self.shell, stall::STALL_PRICE_MODAL_HASH);
                }
                stall::StallClickOutcome::OpenStall => {
                    if !self.game_transport.is_connected() {
                        world.economy.stall_ui.status_banner =
                            Some(stall::format_stall_error(StallError::Disconnected));
                    } else {
                        match world.sim.session.stall_open() {
                            Ok(_) => world.economy.stall_ui.status_banner = None,
                            Err(err) => {
                                world.economy.stall_ui.status_banner =
                                    Some(stall::format_stall_error(err));
                            }
                        }
                    }
                }
                stall::StallClickOutcome::CloseStall => {
                    if !self.game_transport.is_connected() {
                        world.economy.stall_ui.status_banner =
                            Some(stall::format_stall_error(StallError::Disconnected));
                    } else {
                        match world.sim.session.stall_close() {
                            Ok(_) => world.economy.stall_ui.status_banner = None,
                            Err(err) => {
                                world.economy.stall_ui.status_banner =
                                    Some(stall::format_stall_error(err));
                            }
                        }
                    }
                }
                stall::StallClickOutcome::CloseManagePanel => {
                    let _ =
                        close_screen_by_hash(&mut self.shell, stall::LEGACY_STALL_PRICE_MODAL_HASH);
                    let _ = close_screen_by_hash(&mut self.shell, stall::STALL_PRICE_MODAL_HASH);
                    let _ = close_screen_by_hash(
                        &mut self.shell,
                        stall::LEGACY_STALL_MANAGE_PANEL_HASH,
                    );
                    let _ = close_screen_by_hash(&mut self.shell, stall::STALL_MANAGE_PANEL_HASH);
                    world.sim.session.stall_close_manage();
                    world.economy.stall_ui.mark_price_target_item_id = None;
                    world.economy.stall_ui.mark_price_draft_copper = 0;
                    world.economy.stall_ui.price_modal_edits_synced = None;
                    world.economy.stall_ui.status_banner = None;
                }
                stall::StallClickOutcome::OpenBuyConfirm {
                    item_id,
                    price_copper,
                } => {
                    world.economy.stall_ui.buy_confirm_item_id = Some(item_id);
                    world.economy.stall_ui.buy_confirm_price_copper = price_copper;
                    world.economy.stall_ui.status_banner = None;
                    let _ = open_preferred_world_screen(
                        &mut self.shell,
                        self.pak_source.as_ref(),
                        self.audio.as_ref(),
                        stall::LEGACY_STALL_BUY_CONFIRM_HASH,
                        stall::STALL_BUY_CONFIRM_MODAL_HASH,
                        true,
                    );
                    let seller_view = world.sim.session.seller_stall_view();
                    let buyer_view = world.sim.session.buyer_stall_view();
                    stall::sync_legacy_stall_widgets(
                        &mut self.shell,
                        &seller_view,
                        &buyer_view,
                        &mut world.economy.stall_ui,
                    );
                }
                stall::StallClickOutcome::ConfirmBuy { item_id } => {
                    if !self.game_transport.is_connected() {
                        world.economy.stall_ui.status_banner =
                            Some(stall::format_stall_error(StallError::Disconnected));
                    } else {
                        match world.sim.session.stall_buy(item_id) {
                            Ok(_) => {
                                world.economy.stall_ui.buy_confirm_item_id = None;
                                world.economy.stall_ui.buy_confirm_price_copper = 0;
                                world.economy.stall_ui.status_banner = None;
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    stall::LEGACY_STALL_BUY_CONFIRM_HASH,
                                );
                                let _ = close_screen_by_hash(
                                    &mut self.shell,
                                    stall::STALL_BUY_CONFIRM_MODAL_HASH,
                                );
                            }
                            Err(err) => {
                                world.economy.stall_ui.status_banner =
                                    Some(stall::format_stall_error(err));
                            }
                        }
                    }
                }
                stall::StallClickOutcome::CancelBuyConfirm => {
                    world.economy.stall_ui.buy_confirm_item_id = None;
                    world.economy.stall_ui.buy_confirm_price_copper = 0;
                    world.economy.stall_ui.status_banner = None;
                    let _ =
                        close_screen_by_hash(&mut self.shell, stall::LEGACY_STALL_BUY_CONFIRM_HASH);
                    let _ =
                        close_screen_by_hash(&mut self.shell, stall::STALL_BUY_CONFIRM_MODAL_HASH);
                }
                stall::StallClickOutcome::CloseBuyPanel => {
                    let _ =
                        close_screen_by_hash(&mut self.shell, stall::LEGACY_STALL_BUY_CONFIRM_HASH);
                    let _ =
                        close_screen_by_hash(&mut self.shell, stall::STALL_BUY_CONFIRM_MODAL_HASH);
                    let _ =
                        close_screen_by_hash(&mut self.shell, stall::LEGACY_STALL_BUY_PANEL_HASH);
                    let _ = close_screen_by_hash(&mut self.shell, stall::STALL_BUY_PANEL_HASH);
                    world.sim.session.stall_close_buyer();
                    world.economy.stall_ui.buy_confirm_item_id = None;
                    world.economy.stall_ui.buy_confirm_price_copper = 0;
                    world.economy.stall_ui.status_banner = None;
                }
            }
            result.consumed = true;
            result.redraw = true;
        } else if let Some(outcome) = storage::handle_separate_modal_click(
            &self.shell,
            self.last_cursor,
            &mut world.economy.storage_ui.pending_separate,
        ) {
            match outcome {
                storage::SeparateModalOutcome::Consumed => {}
                storage::SeparateModalOutcome::Cancel => {
                    let _ =
                        close_screen_by_hash(&mut self.shell, storage::STORAGE_SEPARATE_MODAL_HASH);
                    world.economy.storage_ui.pending_separate = None;
                }
                storage::SeparateModalOutcome::Confirm {
                    item_id,
                    split_count,
                } => {
                    let _ =
                        close_screen_by_hash(&mut self.shell, storage::STORAGE_SEPARATE_MODAL_HASH);
                    world.economy.storage_ui.pending_separate = None;
                    let is_storage = world
                        .sim
                        .session
                        .inventory()
                        .and_then(|i| i.item(item_id))
                        .is_some_and(|p| p.location.room == ROOM_STORAGE);
                    if is_storage || world.sim.session.storage_panel_view().is_open {
                        world.economy.storage_ui.status_banner = world
                            .sim
                            .session
                            .storage_split_item(item_id, split_count)
                            .err()
                            .map(storage::format_storage_error);
                    } else {
                        let _ = world.sim.session.request_item_split(item_id, split_count);
                    }
                }
            }
            result.consumed = true;
            result.redraw = true;
        } else if let Some(outcome) = {
            let storage_view = world.sim.session.storage_panel_view();
            storage::handle_storage_click(
                &self.shell,
                &storage_view,
                self.last_cursor,
                &mut world.economy.storage_ui,
            )
        } {
            match outcome {
                storage::StorageClickOutcome::Consumed => {
                    let storage_view = world.sim.session.storage_panel_view();
                    if !self.shell.has_modal() && storage_view.is_open {
                        if let Some((gx, gy)) =
                            storage::storage_cell_at(&self.shell, self.last_cursor)
                        {
                            if let Some(entry) = storage_view
                                .page_items
                                .iter()
                                .find(|entry| entry.x == gx && entry.page_y == gy)
                            {
                                world.economy.storage_ui.pending_drag =
                                    Some(storage::PendingStorageDrag {
                                        item_id: entry.item.id,
                                        source: InventoryLocation {
                                            room: ROOM_STORAGE,
                                            x: entry.x,
                                            y: entry.y,
                                        },
                                        origin: self.last_cursor,
                                    });
                            }
                        }
                    }
                }
                storage::StorageClickOutcome::ClosePanel => {
                    close_all_storage_modals(&mut self.shell);
                    let _ =
                        close_screen_by_hash(&mut self.shell, storage::LEGACY_STORAGE_PANEL_HASH);
                    let _ = close_screen_by_hash(&mut self.shell, storage::STORAGE_PANEL_HASH);
                    world.sim.session.close_storage_local();
                    world.economy.storage_ui.reset_closed();
                }
                storage::StorageClickOutcome::SelectPage(page) => {
                    if world.sim.session.set_storage_active_page(page) {
                        world.economy.storage_ui.selected_storage_item = None;
                        world.economy.storage_ui.status_banner = None;
                    }
                }
                storage::StorageClickOutcome::OpenSilverModal(mode) => {
                    world.economy.storage_ui.silver_modal_mode = Some(mode);
                    world.economy.storage_ui.silver_draft_copper = 0;
                    world.economy.storage_ui.modal_status_banner = None;
                    let legacy_hash = match mode {
                        storage::SilverModalMode::Deposit => storage::LEGACY_STORAGE_DEPOSIT_HASH,
                        storage::SilverModalMode::Withdraw => storage::LEGACY_STORAGE_WITHDRAW_HASH,
                    };
                    let _ = open_preferred_world_screen(
                        &mut self.shell,
                        self.pak_source.as_ref(),
                        self.audio.as_ref(),
                        legacy_hash,
                        storage::STORAGE_SILVER_MODAL_HASH,
                        true,
                    );
                    storage::clear_silver_modal_inputs(&mut self.shell);
                }
                storage::StorageClickOutcome::ConfirmSilverTransfer => {
                    let (src_room, dst_room) = match world.economy.storage_ui.silver_modal_mode {
                        Some(storage::SilverModalMode::Withdraw) => (ROOM_STORAGE, ROOM_BAG),
                        _ => (ROOM_BAG, ROOM_STORAGE),
                    };
                    if !self.game_transport.is_connected() {
                        world.economy.storage_ui.modal_status_banner =
                            Some(storage::format_storage_error(StorageError::Disconnected));
                    } else {
                        match world.sim.session.storage_exchange_silver(
                            src_room,
                            dst_room,
                            world.economy.storage_ui.silver_draft_copper,
                        ) {
                            Ok(_) => {
                                world.economy.storage_ui.silver_modal_mode = None;
                                world.economy.storage_ui.silver_draft_copper = 0;
                                world.economy.storage_ui.modal_status_banner = None;
                                world.economy.storage_ui.status_banner = None;
                                close_all_storage_silver_modals(&mut self.shell);
                            }
                            Err(err) => {
                                world.economy.storage_ui.modal_status_banner =
                                    Some(storage::format_storage_error(err));
                            }
                        }
                    }
                }
                storage::StorageClickOutcome::CancelSilverModal => {
                    world.economy.storage_ui.silver_modal_mode = None;
                    world.economy.storage_ui.silver_draft_copper = 0;
                    world.economy.storage_ui.modal_status_banner = None;
                    close_all_storage_silver_modals(&mut self.shell);
                }
                storage::StorageClickOutcome::OpenLockModal => {
                    open_storage_lock_modal(
                        &mut self.shell,
                        world,
                        self.pak_source.as_ref(),
                        self.audio.as_ref(),
                    );
                }
                storage::StorageClickOutcome::OpenPasswordModal => {
                    world.economy.storage_ui.modal_status_banner = None;
                    let storage_view = world.sim.session.storage_panel_view();
                    let legacy_hash = if !storage_view.has_password() {
                        storage::LEGACY_STORAGE_PW_SET_HASH
                    } else {
                        storage::LEGACY_STORAGE_PW_CHANGE_HASH
                    };
                    let _ = open_preferred_world_screen(
                        &mut self.shell,
                        self.pak_source.as_ref(),
                        self.audio.as_ref(),
                        legacy_hash,
                        storage::STORAGE_PASSWORD_MODAL_HASH,
                        true,
                    );
                    storage::clear_password_modal_inputs(&mut self.shell);
                    storage::sync_legacy_storage_widgets(&mut self.shell, &storage_view);
                }
                storage::StorageClickOutcome::SubmitSetPassword => {
                    let (pw, _) = storage::read_password_modal_inputs(&self.shell);
                    let res = if !self.game_transport.is_connected() {
                        Err(StorageError::Disconnected)
                    } else {
                        storage::validate_password_len(&pw).and_then(|()| {
                            storage::execute_password_request(
                                &mut world.sim.session,
                                StorageBoxRequest::SetPassword { password: &pw },
                            )
                        })
                    };
                    match res {
                        Ok(()) => {
                            world.economy.storage_ui.modal_status_banner = None;
                            storage::clear_password_modal_inputs(&mut self.shell);
                        }
                        Err(err) => {
                            world.economy.storage_ui.modal_status_banner =
                                Some(storage::format_storage_error(err));
                        }
                    }
                }
                storage::StorageClickOutcome::SubmitChangePassword => {
                    let (old_pw, new_pw) = storage::read_password_modal_inputs(&self.shell);
                    let res = if !self.game_transport.is_connected() {
                        Err(StorageError::Disconnected)
                    } else {
                        storage::validate_password_len(&old_pw)
                            .and_then(|()| storage::validate_password_len(&new_pw))
                            .and_then(|()| {
                                storage::execute_password_request(
                                    &mut world.sim.session,
                                    StorageBoxRequest::ChangePassword {
                                        old_password: &old_pw,
                                        new_password: &new_pw,
                                    },
                                )
                            })
                    };
                    match res {
                        Ok(()) => {
                            world.economy.storage_ui.modal_status_banner = None;
                            storage::clear_password_modal_inputs(&mut self.shell);
                        }
                        Err(err) => {
                            world.economy.storage_ui.modal_status_banner =
                                Some(storage::format_storage_error(err));
                        }
                    }
                }
                storage::StorageClickOutcome::SubmitClearPassword => {
                    let (pw, _) = storage::read_password_modal_inputs(&self.shell);
                    let res = if !self.game_transport.is_connected() {
                        Err(StorageError::Disconnected)
                    } else {
                        storage::validate_password_len(&pw).and_then(|()| {
                            storage::execute_password_request(
                                &mut world.sim.session,
                                StorageBoxRequest::CancelPassword { password: &pw },
                            )
                        })
                    };
                    match res {
                        Ok(()) => {
                            world.economy.storage_ui.modal_status_banner = None;
                            storage::clear_password_modal_inputs(&mut self.shell);
                        }
                        Err(err) => {
                            world.economy.storage_ui.modal_status_banner =
                                Some(storage::format_storage_error(err));
                        }
                    }
                }
                storage::StorageClickOutcome::SubmitLock => {
                    let (pw, _) = storage::read_password_modal_inputs(&self.shell);
                    let res = if !self.game_transport.is_connected() {
                        Err(StorageError::Disconnected)
                    } else {
                        storage::validate_password_len(&pw).and_then(|()| {
                            storage::execute_password_request(
                                &mut world.sim.session,
                                StorageBoxRequest::Lock {
                                    password: &pw,
                                    lock_mask: 3,
                                },
                            )
                        })
                    };
                    match res {
                        Ok(()) => {
                            world.economy.storage_ui.modal_status_banner = None;
                            storage::clear_password_modal_inputs(&mut self.shell);
                        }
                        Err(err) => {
                            world.economy.storage_ui.modal_status_banner =
                                Some(storage::format_storage_error(err));
                        }
                    }
                }
                storage::StorageClickOutcome::SubmitUnlock => {
                    let (pw, _) = storage::read_password_modal_inputs(&self.shell);
                    let res = if !self.game_transport.is_connected() {
                        Err(StorageError::Disconnected)
                    } else {
                        storage::validate_password_len(&pw).and_then(|()| {
                            storage::execute_password_request(
                                &mut world.sim.session,
                                StorageBoxRequest::Unlock {
                                    password: &pw,
                                    unlock_mask: 3,
                                },
                            )
                        })
                    };
                    match res {
                        Ok(()) => {
                            world.economy.storage_ui.modal_status_banner = None;
                            storage::clear_password_modal_inputs(&mut self.shell);
                        }
                        Err(err) => {
                            world.economy.storage_ui.modal_status_banner =
                                Some(storage::format_storage_error(err));
                        }
                    }
                }
                storage::StorageClickOutcome::SubmitPrepareForceUnlock(enable) => {
                    let res = if !self.game_transport.is_connected() {
                        Err(StorageError::Disconnected)
                    } else {
                        storage::execute_password_request(
                            &mut world.sim.session,
                            StorageBoxRequest::PrepareForceUnlock { enable },
                        )
                    };
                    world.economy.storage_ui.modal_status_banner =
                        res.err().map(storage::format_storage_error);
                }
                storage::StorageClickOutcome::SubmitCompleteForceUnlock => {
                    let res = if !self.game_transport.is_connected() {
                        Err(StorageError::Disconnected)
                    } else {
                        storage::execute_password_request(
                            &mut world.sim.session,
                            StorageBoxRequest::CompleteForceUnlock,
                        )
                    };
                    world.economy.storage_ui.modal_status_banner =
                        res.err().map(storage::format_storage_error);
                }
                storage::StorageClickOutcome::CancelPasswordModal => {
                    world.economy.storage_ui.modal_status_banner = None;
                    close_all_storage_password_modals(&mut self.shell);
                }
                storage::StorageClickOutcome::StoreSelectedBagItem => {
                    if let Some(item_id) = world.economy.storage_ui.selected_bag_item {
                        let res = if !self.game_transport.is_connected() {
                            Err(StorageError::Disconnected)
                        } else {
                            storage::move_bag_item_to_storage_page(&mut world.sim.session, item_id)
                        };
                        match res {
                            Ok(()) => {
                                world.economy.storage_ui.selected_bag_item = None;
                                world.economy.storage_ui.status_banner = None;
                            }
                            Err(err) => {
                                world.economy.storage_ui.status_banner =
                                    Some(storage::format_storage_error(err));
                            }
                        }
                    }
                }
                storage::StorageClickOutcome::OpenSeparateModal => {
                    open_selected_split(&mut self.shell, world, ROOM_STORAGE, result);
                }
                storage::StorageClickOutcome::TakeSelectedStorageItem => {
                    if let Some(item_id) = world.economy.storage_ui.selected_storage_item {
                        let res = if !self.game_transport.is_connected() {
                            Err(StorageError::Disconnected)
                        } else {
                            storage::move_storage_item_to_bag(&mut world.sim.session, item_id)
                        };
                        match res {
                            Ok(()) => {
                                world.economy.storage_ui.selected_storage_item = None;
                                world.economy.storage_ui.status_banner = None;
                            }
                            Err(err) => {
                                world.economy.storage_ui.status_banner =
                                    Some(storage::format_storage_error(err));
                            }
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
}

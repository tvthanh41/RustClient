use super::*;

impl GameSession {
    /// Queues a validated item move intent without changing confirmed placement (0x00663dce).
    pub fn request_item_move(
        &mut self,
        item_id: u32,
        target: InventoryLocation,
        requirements: EquipRequirements,
    ) -> bool {
        if self.is_bag_sort_active() {
            return false;
        }
        self.request_item_move_inner(item_id, target, requirements)
    }

    fn request_item_move_inner(
        &mut self,
        item_id: u32,
        target: InventoryLocation,
        requirements: EquipRequirements,
    ) -> bool {
        let seller_locked = self.seller_stall.is_stalling()
            || self.local_player_stall_state().is_some_and(|s| s != 0);
        let Some(session) = self.items.as_mut() else {
            return reject_local("move", item_id, "no item session");
        };
        if session.pending_move.is_some() {
            return reject_local("move", item_id, "move pending");
        }
        let Some(placed) = session.inventory.item(item_id) else {
            return reject_local("move", item_id, "unknown item");
        };
        let src = placed.location;
        if src == target || src.room == ROOM_SWAP_SCRATCH || target.room == ROOM_SWAP_SCRATCH {
            return reject_local("move", item_id, "same cell or swap scratch");
        }
        if src.room == ROOM_STALL_BUY || target.room == ROOM_STALL_BUY {
            return reject_local("move", item_id, "stall-buy room");
        }
        if seller_locked && (src.room == ROOM_STALL_SELL || target.room == ROOM_STALL_SELL) {
            return reject_local("move", item_id, "seller stall locked");
        }
        if (src.room == ROOM_STORAGE && self.storage.validate_storage_coord(src.x, src.y).is_err())
            || (target.room == ROOM_STORAGE
                && self
                    .storage
                    .validate_storage_coord(target.x, target.y)
                    .is_err())
        {
            return reject_local("move", item_id, "storage coord invalid");
        }
        if !self.guild_box_open && (src.room == ROOM_GUILD_BOX || target.room == ROOM_GUILD_BOX) {
            return reject_local("move", item_id, "guild box closed");
        }
        let Some(target_room) = session.inventory.room_view(target.room) else {
            return reject_local("move", item_id, "no target room");
        };
        if target.x >= target_room.width || target.y >= target_room.height {
            return reject_local("move", item_id, "target outside room");
        }

        if target.room == ROOM_EQUIP {
            if target.x != 0 {
                return reject_local("move", item_id, "equip column not 0");
            }
            let slot = EquipmentSlot::new(target.y);
            let equip_view = EquipmentView::new(&session.inventory, &session.equipment_slots);
            let allowed = match equip_view.check_equip_request(item_id, slot, requirements) {
                EquipRequestDecision::Allowed => true,
                EquipRequestDecision::Occupied => {
                    slot_accepts_item(slot, placed.item.key)
                        && requirements == EquipRequirements::Met
                }
                _ => false,
            };
            if !allowed {
                return reject_local("move", item_id, "equip not allowed");
            }
        }

        let pkt = C2sPlayerMoveItem::new(
            ItemGridCoord::new(src.room, src.x, src.y),
            ItemGridCoord::new(target.room, target.x, target.y),
        );
        self.outbound_packets
            .push(ClientPacket::PlayerMoveItem(pkt));
        session.pending_move = Some(PendingItemMove { item_id });
        true
    }

    /// Queues a `C2S 0x26/0x02` bag item use request when legacy `KItemList::UseItem` would send it (`0x004ff550`).
    pub fn request_use_bag_item(&mut self, item_id: u32) -> bool {
        if self.is_bag_sort_active() {
            return reject_local("use", item_id, "bag sort active");
        }
        let Some(session) = self.items.as_ref() else {
            return reject_local("use", item_id, "no item session");
        };
        if session.pending_move.is_some() {
            return reject_local("use", item_id, "move pending");
        }
        let Some(placed) = session.inventory.item(item_id) else {
            return reject_local("use", item_id, "unknown item");
        };
        if placed.location.room != ROOM_BAG {
            return reject_local("use", item_id, "not in bag");
        }
        let Some(bag) = session.inventory.room_view(ROOM_BAG) else {
            return reject_local("use", item_id, "no bag room");
        };
        if placed.location.x >= bag.width || placed.location.y >= bag.height {
            return reject_local("use", item_id, "cell outside bag");
        }
        // S2C 0x31 byte +0x11 (`series`) bit 0x80 maps to client disabled item flag 0x10.
        if placed
            .item
            .details
            .as_ref()
            .is_some_and(|d| (d.fields[0x04] & 0x80) != 0)
        {
            return reject_local("use", item_id, "item disabled");
        }
        let key = placed.item.key;
        // Legacy admission 0x004ff550; genre-1 detail-5 stays local-only (U-22-38-1), see docs/evidence/item-right-click-and-msgsel-dialog.md §1.
        let usable = match key.genre {
            2 => true,
            1 if key.detail <= 7 => key.detail != 5,
            _ => {
                session.catalog.get(key).is_some_and(|tpl| tpl.has_script())
                    || jx2_item::default_slot(key).is_some_and(|slot| {
                        self.evaluate_equip_requirements(item_id, slot) != EquipRequirements::Unmet
                    })
            }
        };
        if !usable {
            return reject_local("use", item_id, "genre not usable");
        }
        let Ok(pkt) = C2sUseItem::new(ROOM_BAG, placed.location.x, placed.location.y) else {
            return reject_local("use", item_id, "C2sUseItem rejected");
        };
        self.outbound_packets.push(ClientPacket::UseItem(pkt));
        true
    }

    /// Returns `true` when an F4 `ROOM_BAG` sort run is currently active.
    #[must_use]
    pub fn is_bag_sort_active(&self) -> bool {
        self.items
            .as_ref()
            .is_some_and(|session| session.active_sort.is_some())
    }

    /// Starts an authoritative `ROOM_BAG` sort via confirmed `C2S 0x25` moves (`docs/evidence/bag-and-skill-screen-actions.md`).
    pub fn request_bag_sort(&mut self) -> bool {
        if (self.storage.box_state() & BOX_STATE_ACTIVE_LOCK_GATE) != 0 {
            return false;
        }
        let Some(session) = self.items.as_mut() else {
            return false;
        };
        if session.pending_move.is_some() || session.active_sort.is_some() {
            return false;
        }
        let plan = session.inventory.plan_bag_sort();
        if plan.is_empty() {
            return false;
        }
        session.active_sort = Some(ActiveBagSort {
            remaining: plan.into(),
            in_flight: None,
        });
        self.dispatch_next_bag_sort_step()
    }

    pub(super) fn dispatch_next_bag_sort_step(&mut self) -> bool {
        loop {
            let next = {
                let Some(session) = self.items.as_mut() else {
                    return false;
                };
                let Some(sort) = session.active_sort.as_mut() else {
                    return false;
                };
                let mut found = None;
                while let Some((item_id, target)) = sort.remaining.pop_front() {
                    let Some(placed) = session.inventory.item(item_id) else {
                        continue;
                    };
                    if placed.location.room != ROOM_BAG || placed.location == target {
                        continue;
                    }
                    let live_src = placed.location;
                    let displaced = session
                        .inventory
                        .room_view(ROOM_BAG)
                        .and_then(|room| {
                            let idx = usize::from(target.y) * usize::from(room.width)
                                + usize::from(target.x);
                            room.cells.get(idx).and_then(|cell| *cell)
                        })
                        .filter(|other| other.item.id != item_id)
                        .map(|other| (other.item.id, live_src));
                    found = Some(PendingSortStep {
                        item_id,
                        target,
                        displaced,
                    });
                    break;
                }
                if found.is_none() {
                    session.active_sort = None;
                }
                found
            };

            let Some(step) = next else {
                return false;
            };
            if self.request_item_move_inner(step.item_id, step.target, EquipRequirements::Unknown) {
                if let Some(sort) = self.items.as_mut().and_then(|s| s.active_sort.as_mut()) {
                    sort.in_flight = Some(step);
                }
                return true;
            }
        }
    }

    /// Queues a validated stack split intent (`C2S 0x40`, legacy 0x00502e70).
    pub fn request_item_split(&mut self, item_id: u32, split_count: u16) -> bool {
        let Some(session) = self.items.as_mut() else {
            return false;
        };
        if session.pending_move.is_some() || session.active_sort.is_some() || split_count == 0 {
            return false;
        }
        let Some(hand_view) = session.inventory.room_view(ROOM_HAND) else {
            return false;
        };
        if hand_view.cells.iter().any(Option::is_some) {
            return false;
        }
        let Some(placed) = session.inventory.item(item_id) else {
            return false;
        };
        if placed.item.key.genre == 0 || !matches!(placed.location.room, ROOM_BAG | ROOM_STORAGE) {
            return false;
        }
        if placed.location.room == ROOM_STORAGE
            && self
                .storage
                .validate_storage_coord(placed.location.x, placed.location.y)
                .is_err()
        {
            return false;
        }
        let Some(qty) = placed.item.quantity() else {
            return false;
        };
        if qty.get() <= split_count {
            return false;
        }

        let pkt = C2sSeparateItem::new(
            ItemGridCoord::new(placed.location.room, placed.location.x, placed.location.y),
            split_count,
        );
        self.outbound_packets.push(ClientPacket::SeparateItem(pkt));
        session.pending_move = Some(PendingItemMove { item_id });
        true
    }

    pub(super) fn handle_item_sync(&mut self, frame: &[u8], pkt: &S2cItemSync) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let details = (frame.len() >= S2cItemSync::BASE_PACKET_SIZE).then(|| {
            let mut fields = [0u8; 0x51];
            fields.copy_from_slice(&frame[0x0d..0x5e]);
            RawItemDetails {
                fields,
                custom_tail: pkt.custom_tail.clone(),
            }
        });
        let key = ItemKey {
            genre: pkt.genre,
            detail: pkt.detail,
            particular: pkt.particular,
        };
        let (quantity, stack_cap) = if pkt.genre != 0 {
            (
                NonZeroU16::new(pkt.cur_durability),
                session
                    .catalog
                    .get(key)
                    .and_then(|tpl| tpl.stack_cap())
                    .and_then(NonZeroU16::new),
            )
        } else {
            (None, None)
        };
        let Ok(item) = ItemInstance::new(pkt.item_id, key, quantity, stack_cap, details) else {
            return;
        };
        let effective_price = if pkt.coord.room == ROOM_STALL_SELL && pkt.price == 0 {
            self.seller_stall
                .marked_prices()
                .get(&pkt.item_id)
                .copied()
                .unwrap_or(0)
        } else {
            pkt.price
        };
        let item = item.with_stall_price(effective_price);
        let target = if pkt.coord.room == ROOM_EQUIP {
            PlacementTarget::Exact(InventoryLocation {
                room: ROOM_EQUIP,
                x: 0,
                y: pkt.coord.y,
            })
        } else if pkt.coord.x == 0xff || pkt.coord.y == 0xff {
            PlacementTarget::FirstFree {
                room: pkt.coord.room,
            }
        } else {
            PlacementTarget::Exact(InventoryLocation {
                room: pkt.coord.room,
                x: pkt.coord.x,
                y: pkt.coord.y,
            })
        };
        if pkt.coord.room == ROOM_STALL_BUY && self.buyer_stall.should_clear_room9_on_sync() {
            session.inventory.clear_room(ROOM_STALL_BUY);
            self.buyer_stall.on_room9_sync_item();
        }
        if session
            .inventory
            .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert { item, target }])
            .is_ok()
        {
            if pkt.coord.room == ROOM_TRADE_PARTNER {
                self.trade.on_partner_item_changed(self.session_clock_ms);
            } else if pkt.coord.room == ROOM_BAG {
                self.buyer_stall.on_buy_commit_or_resync();
            }
        }
    }

    pub(super) fn handle_item_moved(&mut self, pkt: S2cItemMoved) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        session.pending_move = None;
        let Some(moved) = session.inventory.item(pkt.item_id) else {
            return;
        };
        let prev_room = moved.location.room;
        let target_loc = InventoryLocation {
            room: pkt.coord.room,
            x: pkt.coord.x,
            y: pkt.coord.y,
        };
        let Some(room_view) = session.inventory.room_view(target_loc.room) else {
            return;
        };
        if target_loc.x >= room_view.width || target_loc.y >= room_view.height {
            return;
        }
        let cell_idx =
            usize::from(target_loc.y) * usize::from(room_view.width) + usize::from(target_loc.x);
        let displaced = room_view
            .cells
            .get(cell_idx)
            .copied()
            .flatten()
            .filter(|other| other.item.id != pkt.item_id);

        let moved_item = if prev_room == ROOM_STALL_SELL && target_loc.room != ROOM_STALL_SELL {
            moved.item.clone().with_stall_price(0)
        } else {
            moved.item.clone()
        };

        let applied = if let Some(other) = displaced {
            let displaced_id = other.item.id;
            let displaced_room = other.location.room;
            let mut displaced_item = other.item.clone();
            if displaced_room == ROOM_STALL_SELL {
                displaced_item.set_stall_price(0);
            }
            let scratch = InventoryLocation {
                room: ROOM_SWAP_SCRATCH,
                x: 0,
                y: 0,
            };
            let changes = [
                ConfirmedInventoryChange::Upsert {
                    item: displaced_item,
                    target: PlacementTarget::Exact(scratch),
                },
                ConfirmedInventoryChange::Upsert {
                    item: moved_item,
                    target: PlacementTarget::Exact(target_loc),
                },
            ];
            let ok = session.inventory.apply_confirmed_change(&changes).is_ok();
            if ok && displaced_room == ROOM_STALL_SELL {
                self.seller_stall.prune_room7_item(displaced_id);
            }
            ok
        } else {
            session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
                    item: moved_item,
                    target: PlacementTarget::Exact(target_loc),
                }])
                .is_ok()
        };
        if applied && prev_room == ROOM_STALL_SELL && target_loc.room != ROOM_STALL_SELL {
            self.seller_stall.prune_room7_item(pkt.item_id);
        }
        let advance_sort = applied
            && self
                .items
                .as_ref()
                .and_then(|session| {
                    session
                        .active_sort
                        .as_ref()
                        .and_then(|sort| sort.in_flight)
                        .map(|step| {
                            let main_confirmed = session
                                .inventory
                                .item(step.item_id)
                                .is_some_and(|placed| placed.location == step.target);
                            let displaced_confirmed = match step.displaced {
                                Some((displaced_id, expected_src)) => session
                                    .inventory
                                    .item(displaced_id)
                                    .is_some_and(|placed| placed.location == expected_src),
                                None => true,
                            };
                            let scratch_empty = session
                                .inventory
                                .room_view(ROOM_SWAP_SCRATCH)
                                .is_some_and(|room| room.cells.iter().all(Option::is_none));
                            main_confirmed && displaced_confirmed && scratch_empty
                        })
                })
                .unwrap_or(false);
        if advance_sort {
            if let Some(sort) = self.items.as_mut().and_then(|s| s.active_sort.as_mut()) {
                sort.in_flight = None;
            }
            self.dispatch_next_bag_sort_step();
        }
    }

    pub(super) fn handle_identify_item_sync(&mut self, pkt: S2cIdentifyItemSync) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let Some(placed) = session.inventory.item(pkt.item_dw_id) else {
            return;
        };
        let key = placed.item.key;
        let location = placed.location;
        let stall_price = placed.item.stall_price;
        let quantity = placed.item.quantity();
        let mut details = placed
            .item
            .details
            .clone()
            .unwrap_or_else(|| RawItemDetails {
                fields: [0u8; 0x51],
                custom_tail: Vec::new(),
            });
        details.fields[0x09..0x0f].copy_from_slice(&pkt.magic_id);
        details.fields[0x0f..0x15].copy_from_slice(&pkt.magic_level);
        details.fields[0x15] |= 0x01;
        let stack_cap = session
            .catalog
            .get(key)
            .and_then(|tpl| tpl.stack_cap())
            .and_then(NonZeroU16::new);
        if let Ok(updated) =
            ItemInstance::new(pkt.item_dw_id, key, quantity, stack_cap, Some(details))
        {
            let _ = session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
                    item: updated.with_stall_price(stall_price),
                    target: PlacementTarget::Exact(location),
                }]);
        }
    }

    pub(super) fn handle_book_practice_sync(&mut self, item_id: u32) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let Some(placed) = session.inventory.item(item_id) else {
            return;
        };
        if placed.item.key.genre != 0 || !matches!(placed.item.key.detail, 0x6b | 0x70) {
            return;
        }
        let Some(mut details) = placed.item.details.clone() else {
            return;
        };
        let cur_practice = u32::from_le_bytes([
            details.fields[0],
            details.fields[1],
            details.fields[2],
            details.fields[3],
        ]);
        details.fields[0..4].copy_from_slice(&cur_practice.saturating_add(1).to_le_bytes());
        let key = placed.item.key;
        let location = placed.location;
        let stall_price = placed.item.stall_price;
        let quantity = placed.item.quantity();
        let stack_cap = session
            .catalog
            .get(key)
            .and_then(|tpl| tpl.stack_cap())
            .and_then(NonZeroU16::new);
        if let Ok(updated) = ItemInstance::new(item_id, key, quantity, stack_cap, Some(details)) {
            let _ = session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
                    item: updated.with_stall_price(stall_price),
                    target: PlacementTarget::Exact(location),
                }]);
        }
    }

    pub(super) fn handle_item_count_sync(&mut self, pkt: S2cItemCountSync) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        session.pending_move = None;
        let Some(placed) = session.inventory.item(pkt.item_id) else {
            return;
        };
        let key = placed.item.key;
        let location = placed.location;
        let stall_price = placed.item.stall_price;
        if pkt.count == 0 && key.genre != 0 {
            let _ = session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Remove {
                    item_id: pkt.item_id,
                }]);
            self.notify_item_removed_from_trade(pkt.item_id, location.room);
            return;
        }
        let mut details = placed.item.details.clone();
        if let Some(d) = details.as_mut() {
            d.fields[0x1c..0x1e].copy_from_slice(&pkt.count.to_le_bytes());
        }
        let (quantity, stack_cap) = if key.genre != 0 {
            (
                NonZeroU16::new(pkt.count),
                session
                    .catalog
                    .get(key)
                    .and_then(|tpl| tpl.stack_cap())
                    .and_then(NonZeroU16::new),
            )
        } else {
            (None, None)
        };
        if let Ok(updated) = ItemInstance::new(pkt.item_id, key, quantity, stack_cap, details) {
            let _ = session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
                    item: updated.with_stall_price(stall_price),
                    target: PlacementTarget::Exact(location),
                }]);
        }
    }

    pub(super) fn handle_item_durability_sync(&mut self, pkt: S2cItemDurabilitySync) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let Some(placed) = session.inventory.item(pkt.item_id) else {
            return;
        };
        if pkt.current >= 1 {
            session.pending_move = None;
        }
        let key = placed.item.key;
        let location = placed.location;
        let stall_price = placed.item.stall_price;
        if pkt.current < 1 && key.genre != 0 {
            let _ = session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Remove {
                    item_id: pkt.item_id,
                }]);
            self.notify_item_removed_from_trade(pkt.item_id, location.room);
            return;
        }
        let cur_u16 = u16::try_from(pkt.current).unwrap_or(0);
        let max_u16 = u16::try_from(pkt.maximum).unwrap_or(0);
        let mut details = placed.item.details.clone();
        if let Some(d) = details.as_mut() {
            if pkt.current >= 1 || key.genre != 0 {
                d.fields[0x1a..0x1c].copy_from_slice(&max_u16.to_le_bytes());
            }
            d.fields[0x1c..0x1e].copy_from_slice(&cur_u16.to_le_bytes());
        }
        let (quantity, stack_cap) = if key.genre != 0 {
            (
                NonZeroU16::new(cur_u16),
                session
                    .catalog
                    .get(key)
                    .and_then(|tpl| tpl.stack_cap())
                    .and_then(NonZeroU16::new),
            )
        } else {
            (None, None)
        };
        if let Ok(updated) = ItemInstance::new(pkt.item_id, key, quantity, stack_cap, details) {
            let _ = session
                .inventory
                .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
                    item: updated.with_stall_price(stall_price),
                    target: PlacementTarget::Exact(location),
                }]);
        }
    }

    pub(super) fn handle_item_remove(&mut self, pkt: S2cItemRemove) {
        let Some(session) = self.items.as_mut() else {
            return;
        };
        let Some(placed) = session.inventory.item(pkt.item_id) else {
            return;
        };
        let removed_room = placed.location.room;
        let _ = session
            .inventory
            .apply_confirmed_change(&[ConfirmedInventoryChange::Remove {
                item_id: pkt.item_id,
            }]);
        if session
            .pending_move
            .is_some_and(|pending| pending.item_id == pkt.item_id)
        {
            session.pending_move = None;
        }
        self.notify_item_removed_from_trade(pkt.item_id, removed_room);
    }
}

fn reject_local(action: &'static str, item_id: u32, reason: &'static str) -> bool {
    tracing::info!(action, item_id, reason, "item request rejected locally");
    false
}

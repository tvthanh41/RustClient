use std::num::NonZeroU16;

use jx2_item::{
    compose_copper, default_profile_rooms, split_copper, ConfirmedInventoryChange, InventoryError,
    InventoryLocation, InventoryState, ItemInstance, ItemKey, PlacementTarget, RawItemDetails,
    RoomSpec, SilverDenomination, SilverLedger, MAX_SILVER_COPPER, ROOM_BAG, ROOM_STALL_BUY,
    ROOM_STALL_SELL, ROOM_STORAGE, ROOM_TRADE_PARTNER, ROOM_TRADE_SELF,
};

fn test_key(detail: u8) -> ItemKey {
    ItemKey {
        genre: 0,
        detail,
        particular: 1,
    }
}

fn make_item(id: u32, detail: u8, qty: Option<u16>) -> ItemInstance {
    ItemInstance::new(
        id,
        test_key(detail),
        qty.and_then(NonZeroU16::new),
        None,
        None,
    )
    .expect("valid item instance")
}

#[test]
fn confirmed_changes_preserve_identity_and_occupancy() {
    let mut state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    let loc_a = InventoryLocation {
        room: ROOM_BAG,
        x: 0,
        y: 0,
    };
    let loc_b = InventoryLocation {
        room: ROOM_BAG,
        x: 4,
        y: 11,
    };

    state
        .apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: make_item(101, 1, Some(1)),
                target: PlacementTarget::Exact(loc_a),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(202, 2, Some(1)),
                target: PlacementTarget::Exact(loc_b),
            },
        ])
        .expect("initial placement");

    let view = state.room_view(ROOM_BAG).unwrap();
    assert_eq!(view.width, 5);
    assert_eq!(view.height, 12);
    assert_eq!(view.cells.len(), 60);
    assert_eq!(view.free_cells(), 58);
    assert_eq!(view.cells[0].map(|placed| placed.item.id), Some(101));
    assert_eq!(
        view.cells[11 * usize::from(view.width) + 4].map(|placed| placed.item.id),
        Some(202)
    );
    assert!(view.cells[1].is_none());
    assert!(state.room_view(99).is_none());

    // Paired exact swap (0,0) <-> (4,11) in a single atomic batch.
    state
        .apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: make_item(101, 1, Some(1)),
                target: PlacementTarget::Exact(loc_b),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(202, 2, Some(1)),
                target: PlacementTarget::Exact(loc_a),
            },
        ])
        .expect("paired swap");

    assert_eq!(state.item(101).unwrap().location, loc_b);
    assert_eq!(state.item(202).unwrap().location, loc_a);

    // Replay of the exact same state succeeds and preserves occupancy.
    state
        .apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: make_item(101, 1, Some(1)),
                target: PlacementTarget::Exact(loc_b),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(202, 2, Some(1)),
                target: PlacementTarget::Exact(loc_a),
            },
        ])
        .expect("replay");

    let view = state.room_view(ROOM_BAG).unwrap();
    assert_eq!(view.free_cells(), 58);
    assert_eq!(view.cells[0].map(|placed| placed.item.id), Some(202));
    assert_eq!(
        view.cells[11 * usize::from(view.width) + 4].map(|placed| placed.item.id),
        Some(101)
    );

    // Double removal is idempotent.
    state
        .apply_confirmed_change(&[ConfirmedInventoryChange::Remove { item_id: 101 }])
        .expect("first removal");
    state
        .apply_confirmed_change(&[ConfirmedInventoryChange::Remove { item_id: 101 }])
        .expect("second removal");

    assert!(state.item(101).is_none());
    assert_eq!(state.item(202).unwrap().location, loc_a);
    let view = state.room_view(ROOM_BAG).unwrap();
    assert_eq!(view.free_cells(), 59);
    assert_eq!(view.cells[0].map(|placed| placed.item.id), Some(202));
    assert!(view.cells[11 * usize::from(view.width) + 4].is_none());
}

#[test]
fn first_free_uses_row_major_order() {
    let mut state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");

    state
        .apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: make_item(101, 1, Some(1)),
                target: PlacementTarget::FirstFree { room: ROOM_BAG },
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(202, 2, Some(1)),
                target: PlacementTarget::FirstFree { room: ROOM_BAG },
            },
        ])
        .expect("first two items");

    assert_eq!(
        state.item(101).unwrap().location,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 0,
        }
    );
    assert_eq!(
        state.item(202).unwrap().location,
        InventoryLocation {
            room: ROOM_BAG,
            x: 1,
            y: 0,
        }
    );

    // Fill remaining 3 cells of row 0, then verify next lands at (0, 1).
    let rest_of_row_0: Vec<_> = (300..304)
        .map(|id| ConfirmedInventoryChange::Upsert {
            item: make_item(id, 3, Some(1)),
            target: PlacementTarget::FirstFree { room: ROOM_BAG },
        })
        .collect();
    state
        .apply_confirmed_change(&rest_of_row_0)
        .expect("fill row 0 and start row 1");

    assert_eq!(
        state.item(303).unwrap().location,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 1,
        }
    );
    let view = state.room_view(ROOM_BAG).unwrap();
    assert_eq!(view.width, 5);
    assert_eq!(view.height, 12);
    assert_eq!(view.cells[0].map(|placed| placed.item.id), Some(101));
    assert_eq!(view.cells[1].map(|placed| placed.item.id), Some(202));
    assert_eq!(
        view.cells[usize::from(view.width)].map(|placed| placed.item.id),
        Some(303)
    );

    // Fill remaining 54 cells (60 total).
    let fill_rest: Vec<_> = (400..454)
        .map(|id| ConfirmedInventoryChange::Upsert {
            item: make_item(id, 4, Some(1)),
            target: PlacementTarget::FirstFree { room: ROOM_BAG },
        })
        .collect();
    state
        .apply_confirmed_change(&fill_rest)
        .expect("fill remaining bag cells");

    assert_eq!(state.room_view(ROOM_BAG).unwrap().free_cells(), 0);

    let err = state
        .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
            item: make_item(999, 5, Some(1)),
            target: PlacementTarget::FirstFree { room: ROOM_BAG },
        }])
        .unwrap_err();
    assert_eq!(err, InventoryError::RoomFull(ROOM_BAG));
}

#[test]
fn invalid_batch_leaves_confirmed_items_intact() {
    assert_eq!(
        InventoryState::new(&[
            RoomSpec {
                room: ROOM_BAG,
                width: 5,
                height: 12,
            },
            RoomSpec {
                room: ROOM_BAG,
                width: 1,
                height: 1,
            },
        ]),
        Err(InventoryError::DuplicateRoom(ROOM_BAG))
    );
    assert_eq!(
        InventoryState::new(&[RoomSpec {
            room: ROOM_BAG,
            width: 0,
            height: 12,
        }]),
        Err(InventoryError::EmptyRoom(ROOM_BAG))
    );
    assert_eq!(
        InventoryState::new(&[RoomSpec {
            room: ROOM_BAG,
            width: 5,
            height: 0,
        }]),
        Err(InventoryError::EmptyRoom(ROOM_BAG))
    );

    let mut state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    let loc_a = InventoryLocation {
        room: ROOM_BAG,
        x: 0,
        y: 0,
    };

    state
        .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
            item: make_item(101, 1, Some(1)),
            target: PlacementTarget::Exact(loc_a),
        }])
        .expect("seed item 101");

    let snapshot = state.clone();

    let oob = InventoryLocation {
        room: ROOM_BAG,
        x: 5,
        y: 0,
    };
    assert_eq!(
        state.apply_confirmed_change(&[
            ConfirmedInventoryChange::Remove { item_id: 101 },
            ConfirmedInventoryChange::Upsert {
                item: make_item(202, 2, Some(1)),
                target: PlacementTarget::Exact(oob),
            },
        ]),
        Err(InventoryError::OutOfBounds(oob))
    );
    assert_eq!(state, snapshot);

    assert_eq!(
        state.apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
            item: make_item(202, 2, Some(1)),
            target: PlacementTarget::Exact(loc_a),
        }]),
        Err(InventoryError::Occupied(loc_a))
    );
    assert_eq!(state, snapshot);

    assert_eq!(
        state.apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
            item: make_item(202, 2, Some(1)),
            target: PlacementTarget::FirstFree { room: 99 },
        }]),
        Err(InventoryError::UnknownRoom(99))
    );
    assert_eq!(state, snapshot);

    assert_eq!(
        state.apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: make_item(202, 2, Some(1)),
                target: PlacementTarget::FirstFree { room: ROOM_BAG },
            },
            ConfirmedInventoryChange::Remove { item_id: 202 },
        ]),
        Err(InventoryError::DuplicateItem(202))
    );
    assert_eq!(state, snapshot);

    assert_eq!(
        state.apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
            item: make_item(101, 1, Some(1)),
            target: PlacementTarget::FirstFree { room: ROOM_BAG },
        }]),
        Err(InventoryError::ExistingItemNeedsExactPlacement(101))
    );
    assert_eq!(state, snapshot);
}

#[test]
fn confirmed_stack_batch_keeps_quantities_and_ids() {
    let cap = NonZeroU16::new(999).unwrap();
    let over = NonZeroU16::new(1000).unwrap();

    assert_eq!(
        ItemInstance::new(101, test_key(10), Some(over), Some(cap), None),
        Err(InventoryError::QuantityExceedsCap {
            quantity: 1000,
            cap: 999,
        })
    );

    let mut state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    let loc_a = InventoryLocation {
        room: ROOM_BAG,
        x: 0,
        y: 0,
    };
    let loc_b = InventoryLocation {
        room: ROOM_BAG,
        x: 1,
        y: 0,
    };

    let stack_101 = ItemInstance::new(101, test_key(10), NonZeroU16::new(50), Some(cap), None)
        .expect("valid stack");
    state
        .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
            item: stack_101,
            target: PlacementTarget::Exact(loc_a),
        }])
        .expect("insert initial stack");

    // Split 50 into 30 (id 101) + 20 (id 202).
    let split_a = ItemInstance::new(101, test_key(10), NonZeroU16::new(30), Some(cap), None)
        .expect("split stack a");
    let split_b = ItemInstance::new(202, test_key(10), NonZeroU16::new(20), Some(cap), None)
        .expect("split stack b");
    state
        .apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: split_a,
                target: PlacementTarget::Exact(loc_a),
            },
            ConfirmedInventoryChange::Upsert {
                item: split_b,
                target: PlacementTarget::Exact(loc_b),
            },
        ])
        .expect("split batch");

    assert_eq!(
        state.item(101).unwrap().item.quantity(),
        NonZeroU16::new(30)
    );
    assert_eq!(
        state.item(202).unwrap().item.quantity(),
        NonZeroU16::new(20)
    );

    // Merge 202 back into 101.
    let merged = ItemInstance::new(101, test_key(10), NonZeroU16::new(50), Some(cap), None)
        .expect("merged stack");
    state
        .apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: merged,
                target: PlacementTarget::Exact(loc_a),
            },
            ConfirmedInventoryChange::Remove { item_id: 202 },
        ])
        .expect("merge batch");

    assert_eq!(
        state.item(101).unwrap().item.quantity(),
        NonZeroU16::new(50)
    );
    assert!(state.item(202).is_none());
}

#[test]
fn unknown_template_keeps_opaque_details() {
    let mut state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    let mut fields = [0u8; 0x51];
    fields[0] = 0x5A;
    let details = RawItemDetails {
        fields,
        custom_tail: vec![0x81, 0],
    };

    let unknown_item = ItemInstance::new(
        101,
        ItemKey {
            genre: 255,
            detail: 255,
            particular: 9999,
        },
        None,
        None,
        Some(details.clone()),
    )
    .expect("unknown template item");

    state
        .apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
            item: unknown_item,
            target: PlacementTarget::FirstFree { room: ROOM_BAG },
        }])
        .expect("store unknown template item");

    let stored = state.item(101).expect("item stored");
    assert_eq!(stored.item.quantity(), None);
    assert_eq!(stored.item.details.as_ref(), Some(&details));
    assert_eq!(stored.item.details.as_ref().unwrap().fields[0], 0x5A);
    assert_eq!(
        stored.item.details.as_ref().unwrap().custom_tail,
        vec![0x81, 0]
    );
}

#[test]
fn trade_and_stall_rooms_and_stall_price_are_registered() {
    let mut state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");

    let trade_self = state.room_view(ROOM_TRADE_SELF).expect("room 5 registered");
    assert_eq!((trade_self.width, trade_self.height), (3, 5));
    let trade_partner = state
        .room_view(ROOM_TRADE_PARTNER)
        .expect("room 6 registered");
    assert_eq!((trade_partner.width, trade_partner.height), (3, 5));
    let stall_sell = state.room_view(ROOM_STALL_SELL).expect("room 7 registered");
    assert_eq!((stall_sell.width, stall_sell.height), (5, 7));
    let stall_buy = state.room_view(ROOM_STALL_BUY).expect("room 9 registered");
    assert_eq!((stall_buy.width, stall_buy.height), (5, 7));

    let mut priced = make_item(777, 5, Some(1)).with_stall_price(125_403);
    assert_eq!(priced.stall_price, 125_403);
    assert_eq!(priced.stall_price(), 125_403);
    priced.set_stall_price(250_000);
    assert_eq!(priced.stall_price, 250_000);

    state
        .apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: priced,
                target: PlacementTarget::Exact(InventoryLocation {
                    room: ROOM_STALL_BUY,
                    x: 4,
                    y: 6,
                }),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(888, 6, Some(1)),
                target: PlacementTarget::Exact(InventoryLocation {
                    room: ROOM_BAG,
                    x: 0,
                    y: 0,
                }),
            },
        ])
        .expect("insert stall buy and bag items");

    assert_eq!(state.item(777).unwrap().item.stall_price(), 250_000);
    assert_eq!(state.clear_room(ROOM_STALL_BUY), 1);
    assert!(state.item(777).is_none());
    assert!(state.item(888).is_some());
}

#[test]
fn silver_ledger_denominations_clamping_and_exchange() {
    assert_eq!(
        split_copper(123_456),
        SilverDenomination {
            gold: 12,
            silver: 34,
            copper: 56,
        }
    );
    assert_eq!(
        split_copper(-50),
        SilverDenomination {
            gold: 0,
            silver: 0,
            copper: 0,
        }
    );
    assert_eq!(compose_copper(12, 34, 56), Some(123_456));
    assert_eq!(compose_copper(200_000, 0, 0), Some(MAX_SILVER_COPPER));
    assert_eq!(compose_copper(200_000, 0, 1), None);
    assert_eq!(compose_copper(-1, 0, 0), None);

    let mut ledger = SilverLedger::default();
    ledger.set_initial(-10, MAX_SILVER_COPPER + 500);
    assert_eq!(ledger.bag_silver(), 0);
    assert_eq!(ledger.storage_silver(), MAX_SILVER_COPPER);

    assert_eq!(ledger.set_bag_silver(50_205), 50_205);
    assert_eq!(
        ledger.bag_denomination(),
        SilverDenomination {
            gold: 5,
            silver: 2,
            copper: 5,
        }
    );
    assert_eq!(ledger.set_bag_silver(40_000), -10_205);
    assert_eq!(
        ledger.set_storage_silver(100_000),
        100_000 - MAX_SILVER_COPPER
    );

    assert!(ledger.apply_exchange(ROOM_BAG, ROOM_STORAGE, 15_000));
    assert_eq!(ledger.bag_silver(), 25_000);
    assert_eq!(ledger.storage_silver(), 115_000);

    assert!(ledger.apply_exchange(ROOM_STORAGE, ROOM_BAG, 10_000));
    assert_eq!(ledger.bag_silver(), 35_000);
    assert_eq!(ledger.storage_silver(), 105_000);

    // Invalid exchanges leave balances unchanged.
    assert!(!ledger.apply_exchange(ROOM_BAG, ROOM_STORAGE, 0));
    assert!(!ledger.apply_exchange(ROOM_BAG, ROOM_STORAGE, 50_000));
    assert!(!ledger.apply_exchange(ROOM_BAG, ROOM_TRADE_SELF, 100));
    assert_eq!(ledger.bag_silver(), 35_000);
    assert_eq!(ledger.storage_silver(), 105_000);
}

#[test]
fn additional_rooms_and_bounded_room_sort_work() {
    use jx2_item::{
        ROOM_COMPOUND, ROOM_ENHANCE, ROOM_ENHANCE_EX, ROOM_GUILD_BOX, ROOM_IMMEDIACY,
        ROOM_PARADE_EQUIP, ROOM_STORAGE,
    };

    let mut state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    assert_eq!(
        state.room_view(ROOM_IMMEDIACY).map(|v| (v.width, v.height)),
        Some((10, 10))
    );
    assert_eq!(
        state.room_view(ROOM_ENHANCE).map(|v| (v.width, v.height)),
        Some((5, 2))
    );
    assert_eq!(
        state
            .room_view(ROOM_PARADE_EQUIP)
            .map(|v| (v.width, v.height)),
        Some((1, 36))
    );
    assert_eq!(
        state.room_view(ROOM_COMPOUND).map(|v| (v.width, v.height)),
        Some((8, 1))
    );
    assert_eq!(
        state
            .room_view(ROOM_ENHANCE_EX)
            .map(|v| (v.width, v.height)),
        Some((5, 2))
    );
    assert_eq!(
        state.room_view(ROOM_GUILD_BOX).map(|v| (v.width, v.height)),
        Some((5, 12))
    );

    // Seed storage items inside unlocked pages (y < 14) and on a locked page (y = 20).
    let item_hi = ItemInstance::new(
        10,
        ItemKey {
            genre: 2,
            detail: 1,
            particular: 2,
        },
        None,
        None,
        None,
    )
    .expect("hi");
    let item_lo = ItemInstance::new(
        11,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        },
        None,
        None,
        None,
    )
    .expect("lo");
    let item_locked_page = ItemInstance::new(
        12,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        },
        None,
        None,
        None,
    )
    .expect("locked");

    state
        .apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: item_hi,
                target: PlacementTarget::Exact(InventoryLocation {
                    room: ROOM_STORAGE,
                    x: 3,
                    y: 1,
                }),
            },
            ConfirmedInventoryChange::Upsert {
                item: item_lo,
                target: PlacementTarget::Exact(InventoryLocation {
                    room: ROOM_STORAGE,
                    x: 4,
                    y: 2,
                }),
            },
            ConfirmedInventoryChange::Upsert {
                item: item_locked_page,
                target: PlacementTarget::Exact(InventoryLocation {
                    room: ROOM_STORAGE,
                    x: 0,
                    y: 20,
                }),
            },
        ])
        .expect("seed storage");

    let plan = state.plan_room_sort(ROOM_STORAGE, 14);
    assert_eq!(
        plan,
        vec![
            (
                11,
                InventoryLocation {
                    room: ROOM_STORAGE,
                    x: 0,
                    y: 0,
                }
            ),
            (
                10,
                InventoryLocation {
                    room: ROOM_STORAGE,
                    x: 1,
                    y: 0,
                }
            ),
        ]
    );
}

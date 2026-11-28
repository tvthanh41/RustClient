use std::num::NonZeroU16;

use jx2_item::{
    default_profile_rooms, ConfirmedInventoryChange, InventoryError, InventoryLocation,
    InventoryState, ItemInstance, ItemKey, PlacementTarget, RawItemDetails, RoomSpec, ROOM_BAG,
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

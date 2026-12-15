use std::num::NonZeroU16;

use jx2_item::{
    default_profile_rooms, default_slot, slot_accepts_item, ConfirmedInventoryChange,
    EquipRequestDecision, EquipRequirements, EquipmentSlot, EquipmentView, InventoryLocation,
    InventoryState, ItemInstance, ItemKey, PlacementTarget, EQUIP_DETAIL_TABLE, EQUIP_SLOT_COUNT,
    ROOM_BAG,
};

fn item_key(genre: u8, detail: u8) -> ItemKey {
    ItemKey {
        genre,
        detail,
        particular: 1,
    }
}

fn make_item(id: u32, genre: u8, detail: u8) -> ItemInstance {
    ItemInstance::new(id, item_key(genre, detail), NonZeroU16::new(1), None, None)
        .expect("valid item instance")
}

#[test]
fn default_slot_matches_verified_category_pairs() {
    for detail in 0..=14 {
        let key = item_key(0, detail);
        let slot = EquipmentSlot::new(2);
        assert_eq!(default_slot(key), Some(slot));
        assert!(slot_accepts_item(slot, key));
        assert!(!slot_accepts_item(EquipmentSlot::new(0), key));
    }

    for detail in [11, 15, 16, 20] {
        let key = item_key(2, detail);
        let slot = EquipmentSlot::new(12);
        assert_eq!(default_slot(key), Some(slot));
        assert!(slot_accepts_item(slot, key));
        assert!(!slot_accepts_item(EquipmentSlot::new(2), key));
    }

    let table_cases = [(103, 0), (100, 1), (101, 3), (105, 10), (112, 9), (117, 28)];
    for (detail, expected_slot) in table_cases {
        let key = item_key(0, detail);
        let slot = EquipmentSlot::new(expected_slot);
        assert_eq!(default_slot(key), Some(slot));
        assert!(slot_accepts_item(slot, key));
    }

    let ring = item_key(0, 102);
    assert_eq!(default_slot(ring), Some(EquipmentSlot::new(4)));
    assert!(slot_accepts_item(EquipmentSlot::new(4), ring));
    assert!(slot_accepts_item(EquipmentSlot::new(5), ring));
    assert!(!slot_accepts_item(EquipmentSlot::new(6), ring));

    let pearl = item_key(0, 122);
    assert_eq!(default_slot(pearl), Some(EquipmentSlot::new(29)));
    for slot_idx in 29..=35 {
        assert!(slot_accepts_item(EquipmentSlot::new(slot_idx), pearl));
    }
    assert!(!slot_accepts_item(EquipmentSlot::new(28), pearl));

    for unmapped in [item_key(0, 15), item_key(2, 12)] {
        assert_eq!(default_slot(unmapped), None);
        for slot_idx in 0..=EQUIP_SLOT_COUNT as u8 {
            assert!(!slot_accepts_item(EquipmentSlot::new(slot_idx), unmapped));
        }
    }
    assert_eq!(EQUIP_DETAIL_TABLE.len(), EQUIP_SLOT_COUNT);
}

#[test]
fn equipment_view_uses_confirmed_slot_and_item_identity() {
    let mut state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    let weapon_slot = EquipmentSlot::new(2);
    let unverified_slot = EquipmentSlot::new(0);
    let bag_loc = InventoryLocation {
        room: ROOM_BAG,
        x: 0,
        y: 0,
    };

    state
        .apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: make_item(101, 0, 3),
                target: PlacementTarget::Exact(weapon_slot.location()),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(102, 0, 103),
                target: PlacementTarget::Exact(unverified_slot.location()),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(103, 0, 100),
                target: PlacementTarget::Exact(bag_loc),
            },
        ])
        .expect("confirmed placement");

    let verified = [weapon_slot, EquipmentSlot::new(4)];
    let view = EquipmentView::new(&state, &verified);

    let equipped_weapon = view.equipped(weapon_slot).expect("weapon in slot 2");
    assert_eq!(equipped_weapon.item.id, 101);
    assert_eq!(equipped_weapon.item.key, item_key(0, 3));
    assert_eq!(equipped_weapon.location, weapon_slot.location());

    assert!(view.equipped(EquipmentSlot::new(4)).is_none());
    assert!(view.equipped(unverified_slot).is_none());
}

#[test]
fn equip_request_outcomes_preserve_confirmed_placement() {
    let mut state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    let bag_weapon_loc = InventoryLocation {
        room: ROOM_BAG,
        x: 0,
        y: 0,
    };
    let bag_ring_loc = InventoryLocation {
        room: ROOM_BAG,
        x: 1,
        y: 0,
    };
    let bag_pearl_loc = InventoryLocation {
        room: ROOM_BAG,
        x: 2,
        y: 0,
    };
    let bag_unmapped_loc = InventoryLocation {
        room: ROOM_BAG,
        x: 3,
        y: 0,
    };

    state
        .apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: make_item(10, 0, 2),
                target: PlacementTarget::Exact(bag_weapon_loc),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(11, 0, 102),
                target: PlacementTarget::Exact(bag_ring_loc),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(12, 0, 122),
                target: PlacementTarget::Exact(bag_pearl_loc),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(13, 0, 15),
                target: PlacementTarget::Exact(bag_unmapped_loc),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(20, 0, 102),
                target: PlacementTarget::Exact(EquipmentSlot::new(4).location()),
            },
        ])
        .expect("initial items");

    let verified = [
        EquipmentSlot::new(2),
        EquipmentSlot::new(4),
        EquipmentSlot::new(5),
        EquipmentSlot::new(35),
    ];
    let view = EquipmentView::new(&state, &verified);

    assert_eq!(
        view.check_equip_request(999, EquipmentSlot::new(2), EquipRequirements::Met),
        EquipRequestDecision::MissingItem
    );
    assert_eq!(
        view.check_equip_request(10, EquipmentSlot::new(0), EquipRequirements::Met),
        EquipRequestDecision::UnavailableSlot
    );
    assert_eq!(
        view.check_equip_request(10, EquipmentSlot::new(36), EquipRequirements::Met),
        EquipRequestDecision::UnavailableSlot
    );
    assert_eq!(
        view.check_equip_request(13, EquipmentSlot::new(2), EquipRequirements::Met),
        EquipRequestDecision::UnknownSlotMapping
    );
    assert_eq!(
        view.check_equip_request(10, EquipmentSlot::new(5), EquipRequirements::Met),
        EquipRequestDecision::WrongSlot
    );
    assert_eq!(
        view.check_equip_request(10, EquipmentSlot::new(2), EquipRequirements::Unmet),
        EquipRequestDecision::RequirementsUnmet
    );
    assert_eq!(
        view.check_equip_request(10, EquipmentSlot::new(2), EquipRequirements::Unknown),
        EquipRequestDecision::RequirementsUnknown
    );
    assert_eq!(
        view.check_equip_request(11, EquipmentSlot::new(4), EquipRequirements::Met),
        EquipRequestDecision::Occupied
    );
    assert_eq!(
        view.check_equip_request(10, EquipmentSlot::new(2), EquipRequirements::Met),
        EquipRequestDecision::Allowed
    );
    assert_eq!(
        view.check_equip_request(11, EquipmentSlot::new(5), EquipRequirements::Met),
        EquipRequestDecision::Allowed
    );
    assert_eq!(
        view.check_equip_request(12, EquipmentSlot::new(35), EquipRequirements::Met),
        EquipRequestDecision::Allowed
    );

    assert_eq!(
        state.item(10).expect("weapon stays in bag").location,
        bag_weapon_loc
    );
    assert_eq!(
        state.item(20).expect("ring stays equipped").location,
        EquipmentSlot::new(4).location()
    );
}

#[test]
fn equipment_iteration_uses_verified_slots_once() {
    let mut state = InventoryState::new(&default_profile_rooms()).expect("valid rooms");
    state
        .apply_confirmed_change(&[
            ConfirmedInventoryChange::Upsert {
                item: make_item(201, 0, 1),
                target: PlacementTarget::Exact(EquipmentSlot::new(2).location()),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(202, 0, 102),
                target: PlacementTarget::Exact(EquipmentSlot::new(4).location()),
            },
            ConfirmedInventoryChange::Upsert {
                item: make_item(203, 0, 105),
                target: PlacementTarget::Exact(EquipmentSlot::new(10).location()),
            },
        ])
        .expect("equipped items");

    let verified_with_duplicates = [
        EquipmentSlot::new(4),
        EquipmentSlot::new(2),
        EquipmentSlot::new(4),
    ];
    let view = EquipmentView::new(&state, &verified_with_duplicates);

    let iterated: Vec<(u8, u32)> = view
        .iter()
        .map(|(slot, placed)| (slot.index(), placed.item.id))
        .collect();
    assert_eq!(iterated, vec![(2, 201), (4, 202)]);
}

#[test]
fn attached_sub_items_enforce_multi_slot_conflict_and_recursive_eligibility() {
    use jx2_item::{
        equip_slot_mask, evaluate_equip_requirements_detailed, EquipEligibilityContext,
        EquipRejectionReason, ItemCatalog, RawItemDetails,
    };

    let tsv = concat!(
        "Name\tGenre\tDetail\tParticular\tWeight\tPrice\tCap\tDur\tDef\tOutDmg\tInDmg\tC11\tC12\tFaction\tReqLv\tReqSex\tReqFig\tCamp\tRes\tC19\tDesc\tC21\tC22\tScript\tC24\tTrade\tDrop\tReqRoute\n",
        "Hat\t0\t103\t1\t1\t1\t\t100\t\t\t\t\t\t0\t1\t0\t0\t\t\t\t\t\t\t\t\t0\t0\t0\n",
        "Ring\t0\t102\t1\t1\t1\t\t100\t\t\t\t\t\t0\t1\t0\t0\t\t\t\t\t\t\t\t\t0\t0\t0\n",
        "HighRing\t0\t102\t2\t1\t1\t\t100\t\t\t\t\t\t0\t90\t0\t0\t\t\t\t\t\t\t\t\t0\t0\t0\n",
    );
    let mut catalog = ItemCatalog::default();
    catalog.parse_table_bytes(tsv.as_bytes());

    let mut identified = [0u8; 0x51];
    identified[0x15..0x19].copy_from_slice(&0x1u32.to_le_bytes());

    let sub_ok = ItemInstance::new(
        501,
        ItemKey {
            genre: 0,
            detail: 102,
            particular: 1,
        },
        None,
        None,
        Some(RawItemDetails {
            fields: identified,
            custom_tail: Vec::new(),
        }),
    )
    .expect("sub ok");
    let sub_high = ItemInstance::new(
        502,
        ItemKey {
            genre: 0,
            detail: 102,
            particular: 2,
        },
        None,
        None,
        Some(RawItemDetails {
            fields: identified,
            custom_tail: Vec::new(),
        }),
    )
    .expect("sub high");

    let hat_with_ok_sub = ItemInstance::new(
        500,
        ItemKey {
            genre: 0,
            detail: 103,
            particular: 1,
        },
        None,
        None,
        Some(RawItemDetails {
            fields: identified,
            custom_tail: Vec::new(),
        }),
    )
    .expect("hat")
    .with_attached_sub_items(vec![sub_ok]);

    // Hat -> slot 0, sub_ok (ring) -> default slot 4.
    assert_eq!(
        equip_slot_mask(&hat_with_ok_sub, Some(EquipmentSlot::new(0)), true),
        (1 << 0) | (1 << 4)
    );
    assert_eq!(
        equip_slot_mask(&hat_with_ok_sub, Some(EquipmentSlot::new(0)), false),
        1 << 4
    );

    let mut inv = InventoryState::new(&default_profile_rooms()).expect("rooms");
    let verified = [EquipmentSlot::new(0), EquipmentSlot::new(4)];
    let ctx = EquipEligibilityContext {
        level: 10,
        reborn_count: Some(0),
        equip_level_reduction: 0,
        sex: 1,
        figure: 0,
        route: 0,
        allowed_weapon_mask: 0,
        pk_mode: Some(0),
        slot_lock_mask: None,
        faction_reputation: None,
        task_6b3_state: None,
        costume_appearance_valid: None,
    };

    // Unoccupied slot 4 -> passes Steps 20-21.
    let view_empty = EquipmentView::new(&inv, &verified);
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &hat_with_ok_sub,
            &catalog,
            EquipmentSlot::new(0),
            &view_empty,
            Some(&ctx),
            None,
        ),
        (EquipRequirements::Met, None)
    );

    // Step 21: sub-item requires level 90 -> LevelTooLow.
    let hat_with_high_sub = ItemInstance::new(
        503,
        ItemKey {
            genre: 0,
            detail: 103,
            particular: 1,
        },
        None,
        None,
        Some(RawItemDetails {
            fields: identified,
            custom_tail: Vec::new(),
        }),
    )
    .expect("hat")
    .with_attached_sub_items(vec![sub_high]);
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &hat_with_high_sub,
            &catalog,
            EquipmentSlot::new(0),
            &view_empty,
            Some(&ctx),
            None,
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::LevelTooLow)
        )
    );

    // Step 20: occupying slot 4 causes MultiSlotConflict.
    inv.apply_confirmed_change(&[ConfirmedInventoryChange::Upsert {
        item: make_item(600, 0, 102),
        target: PlacementTarget::Exact(EquipmentSlot::new(4).location()),
    }])
    .expect("occupy slot 4");
    let view_occupied = EquipmentView::new(&inv, &verified);
    assert_eq!(
        evaluate_equip_requirements_detailed(
            &hat_with_ok_sub,
            &catalog,
            EquipmentSlot::new(0),
            &view_occupied,
            Some(&ctx),
            None,
        ),
        (
            EquipRequirements::Unmet,
            Some(EquipRejectionReason::MultiSlotConflict)
        )
    );
}

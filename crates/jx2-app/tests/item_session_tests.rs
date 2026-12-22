use std::num::NonZeroU16;
use std::path::Path;
use std::sync::Arc;

use jx2_app::{GameSession, ItemSessionSetupError};
use jx2_combat::QuickBarSlotEntry;
use jx2_item::{
    default_profile_rooms, resolve_book_appendices, EquipRequirements, EquipmentSlot,
    InventoryLocation, ItemKey, RoomSpec, EQUIP_SLOT_COUNT, ROOM_BAG, ROOM_EQUIP, ROOM_HAND,
    ROOM_STORAGE, ROOM_SWAP_SCRATCH,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerAttrSync, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sPlayerMoveItem, C2sSeparateItem, C2sUseItem, ClientPacket, ItemGridCoord,
    ProtocolDispatcher, S2cIdentifyItemSync, S2cItemCountSync, S2cItemDurabilitySync,
    S2cItemMoveRejected, S2cItemMoved, S2cItemRemove, S2cItemSessionReset, S2cItemSync,
    S2cNpcTagValueSync, S2cQuickBarSync, S2cSyncWorld, ServerPacket,
};
use jx2_render::RegionCoord;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn item_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-14-06-01: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-14-06-01: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-14-06-01: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

#[test]
fn configure_items_initializes_accessors_and_preserves_state_on_error() {
    let vfs = item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);

    assert!(session.inventory().is_none());
    assert!(session.item_catalog().is_none());
    assert!(session.equipment_view().is_none());

    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(0), EquipmentSlot::new(2)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items should succeed with valid catalog and rooms");

    let inventory = session
        .inventory()
        .expect("inventory accessor should be populated");
    assert!(inventory.room_view(ROOM_BAG).is_some());
    assert!(inventory.room_view(ROOM_EQUIP).is_some());

    let catalog = session
        .item_catalog()
        .expect("item_catalog accessor should be populated");
    assert!(
        catalog
            .get(ItemKey {
                genre: 0,
                detail: 0,
                particular: 1,
            })
            .is_some(),
        "catalog should contain weapon entry (0, 0, 1)"
    );

    let equip_view = session
        .equipment_view()
        .expect("equipment_view accessor should be populated");
    assert!(equip_view.equipped(EquipmentSlot::new(0)).is_none());
    assert!(equip_view.equipped(EquipmentSlot::new(2)).is_none());

    let duplicate_rooms = vec![
        RoomSpec {
            room: ROOM_BAG,
            width: 5,
            height: 12,
        },
        RoomSpec {
            room: ROOM_BAG,
            width: 5,
            height: 12,
        },
    ];
    let err = session
        .configure_items(&vfs, &duplicate_rooms, &slots)
        .expect_err("duplicate room should fail");
    assert!(matches!(err, ItemSessionSetupError::Inventory(_)));

    assert!(
        session.inventory().is_some(),
        "prior inventory should be preserved on error"
    );
    assert!(
        session.item_catalog().is_some(),
        "prior item_catalog should be preserved on error"
    );
    assert!(
        session.equipment_view().is_some(),
        "prior equipment_view should be preserved on error"
    );
    assert!(
        session.inventory().unwrap().room_view(ROOM_EQUIP).is_some(),
        "prior rooms should remain intact on error"
    );
}

fn all_equipment_slots() -> Vec<EquipmentSlot> {
    (0..EQUIP_SLOT_COUNT as u8)
        .map(EquipmentSlot::new)
        .collect()
}

fn feed_s2c(session: &mut GameSession, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly: {packet:?}"
    );
}

fn item_sync_packet(
    item_id: u32,
    key: ItemKey,
    coord: ItemGridCoord,
    max_durability: u16,
    cur_durability: u16,
    custom_tail: Vec<u8>,
) -> ServerPacket {
    let mut pkt = S2cItemSync::new(item_id, key.genre, key.detail, key.particular, 1, 0, coord);
    pkt.max_durability = max_durability;
    pkt.cur_durability = cur_durability;
    pkt.custom_tail = custom_tail;
    ServerPacket::ItemSync(Box::new(pkt))
}

fn pack_quickbar_slot(col: u8, page: u8, entry_type: u8, param: u8) -> u32 {
    u32::from(col & 0x07)
        | (u32::from(page & 0x03) << 3)
        | (u32::from(entry_type & 0x07) << 5)
        | (u32::from(param & 0x3f) << 8)
}

fn sync_world_packet(subworld_id: u32, center: RegionCoord) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: center.region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

fn local_player_sync_packet(player_id: u32) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: 1,
        figure: 0,
        level: 30,
        camp: 1,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 0,
        exp_high: 0,
        stat_15: 0,
        stat_17: 0,
        stat_19: 0,
        stat_1b: 0,
        stat_1d: 0,
        field_1f: 0,
        life: 100,
        field_27: 0,
        mana: 100,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 3 * 512 + 128,
        map_y: 3 * 1024 + 128,
        state_flags: 0x0001,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: format!("Hero{player_id}"),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    }))
}

#[test]
fn inventory_updates_only_from_confirmed_item_events() {
    let vfs = item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);

    let weapon_key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    let cloth_key = ItemKey {
        genre: 0,
        detail: 100,
        particular: 1,
    };

    // Unconfigured sessions still forward item frames cleanly without panicking.
    feed_s2c(
        &mut session,
        &item_sync_packet(
            99,
            weapon_key,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
            40,
            40,
            Vec::new(),
        ),
    );
    assert_eq!(session.sim.dispatcher.stats().total_s2c_packets, 1);
    assert!(session.inventory().is_none());

    session
        .configure_items(&vfs, &default_profile_rooms(), &all_equipment_slots())
        .expect("configure_items should succeed");

    // 0xff in ordinary room resolves to FirstFree; exact placement preserves custom_tail.
    feed_s2c(
        &mut session,
        &item_sync_packet(
            101,
            weapon_key,
            ItemGridCoord::new(ROOM_BAG, 0xff, 0xff),
            40,
            40,
            Vec::new(),
        ),
    );
    feed_s2c(
        &mut session,
        &item_sync_packet(
            102,
            weapon_key,
            ItemGridCoord::new(ROOM_BAG, 2, 1),
            40,
            35,
            vec![0xaa, 0xbb],
        ),
    );
    feed_s2c(
        &mut session,
        &item_sync_packet(
            103,
            cloth_key,
            ItemGridCoord::new(ROOM_EQUIP, 0xff, 1),
            80,
            80,
            Vec::new(),
        ),
    );

    let inv = session.inventory().unwrap();
    assert_eq!(
        inv.item(101).unwrap().location,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 0
        }
    );
    assert_eq!(
        inv.item(102).unwrap().location,
        InventoryLocation {
            room: ROOM_BAG,
            x: 2,
            y: 1
        }
    );
    assert_eq!(
        inv.item(102)
            .unwrap()
            .item
            .details
            .as_ref()
            .unwrap()
            .custom_tail,
        vec![0xaa, 0xbb]
    );
    assert_eq!(
        session
            .equipment_view()
            .unwrap()
            .equipped(EquipmentSlot::new(1))
            .map(|p| p.item.id),
        Some(103)
    );

    let weapon_slot = InventoryLocation {
        room: ROOM_EQUIP,
        x: 0,
        y: 2,
    };
    assert!(!session.request_item_move(999, weapon_slot, EquipRequirements::Met));
    assert!(!session.request_item_move(
        101,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 0
        },
        EquipRequirements::Met
    ));
    assert!(!session.request_item_move(
        101,
        InventoryLocation {
            room: ROOM_BAG,
            x: 9,
            y: 0
        },
        EquipRequirements::Met
    ));
    assert!(!session.request_item_move(
        101,
        InventoryLocation {
            room: ROOM_EQUIP,
            x: 1,
            y: 2
        },
        EquipRequirements::Met
    ));
    assert!(!session.request_item_move(101, weapon_slot, EquipRequirements::Unmet));
    assert!(!session.request_item_move(
        101,
        InventoryLocation {
            room: ROOM_EQUIP,
            x: 0,
            y: 0
        },
        EquipRequirements::Met
    ));
    assert!(session.drain_outbound_packets().is_empty());

    // Valid move emits C2S 0x25 without mutating confirmed placement and engages pending gate.
    assert!(session.request_item_move(101, weapon_slot, EquipRequirements::Met));
    assert_eq!(
        session.inventory().unwrap().item(101).unwrap().location,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 0
        }
    );
    assert!(!session.request_item_move(
        102,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 1
        },
        EquipRequirements::Unknown
    ));
    let outbound = session.drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::PlayerMoveItem(C2sPlayerMoveItem::new(
            ItemGridCoord::new(ROOM_BAG, 0, 0),
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
        ))]
    );

    // 0x32/0x16 rejection preserves inventory and clears pending_move.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemMoveRejected(S2cItemMoveRejected { raw_value: 0 }),
    );
    assert_eq!(
        session.inventory().unwrap().item(101).unwrap().location,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 0
        }
    );
    assert!(session.request_item_move(101, weapon_slot, EquipRequirements::Met));
    assert_eq!(session.drain_outbound_packets().len(), 1);

    // 0x33/0x0b confirms equip move and clears pending_move.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemMoved(S2cItemMoved::new(101, ItemGridCoord::new(ROOM_EQUIP, 0, 2))),
    );
    assert_eq!(
        session
            .equipment_view()
            .unwrap()
            .equipped(EquipmentSlot::new(2))
            .map(|p| p.item.id),
        Some(101)
    );
    assert!(
        session
            .inventory()
            .unwrap()
            .room_view(ROOM_BAG)
            .unwrap()
            .cells[0]
            .is_none(),
        "source cell should be vacated after 0x33/0x0b"
    );

    // Occupied equip swap requires EquipRequirements::Met and uses 2-frame scratch room swap.
    assert!(!session.request_item_move(102, weapon_slot, EquipRequirements::Unmet));
    assert!(session.request_item_move(102, weapon_slot, EquipRequirements::Met));
    let _ = session.drain_outbound_packets();

    feed_s2c(
        &mut session,
        &ServerPacket::ItemMoved(S2cItemMoved::new(102, ItemGridCoord::new(ROOM_EQUIP, 0, 2))),
    );
    assert_eq!(
        session.inventory().unwrap().item(102).unwrap().location,
        weapon_slot
    );
    assert_eq!(
        session.inventory().unwrap().item(101).unwrap().location,
        InventoryLocation {
            room: ROOM_SWAP_SCRATCH,
            x: 0,
            y: 0
        }
    );
    assert!(!session.request_item_move(
        101,
        InventoryLocation {
            room: ROOM_BAG,
            x: 2,
            y: 1
        },
        EquipRequirements::Unknown
    ));
    assert!(!session.request_item_move(
        102,
        InventoryLocation {
            room: ROOM_SWAP_SCRATCH,
            x: 0,
            y: 0
        },
        EquipRequirements::Unknown
    ));
    assert!(session.drain_outbound_packets().is_empty());

    feed_s2c(
        &mut session,
        &ServerPacket::ItemMoved(S2cItemMoved::new(101, ItemGridCoord::new(ROOM_BAG, 2, 1))),
    );
    assert_eq!(
        session.inventory().unwrap().item(101).unwrap().location,
        InventoryLocation {
            room: ROOM_BAG,
            x: 2,
            y: 1
        }
    );
    assert!(session
        .inventory()
        .unwrap()
        .room_view(ROOM_SWAP_SCRATCH)
        .unwrap()
        .cells[0]
        .is_none());

    // 0x32/0x01 clears pending_move only when item_id matches; repeat removal is safe.
    assert!(session.request_item_move(
        101,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 0
        },
        EquipRequirements::Unknown
    ));
    let _ = session.drain_outbound_packets();
    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 102 }),
    );
    assert!(session.inventory().unwrap().item(102).is_none());
    assert!(!session.request_item_move(
        101,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 0
        },
        EquipRequirements::Unknown
    ));

    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 101 }),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 101 }),
    );
    assert!(session.inventory().unwrap().item(101).is_none());
    assert!(session.request_item_move(
        103,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 0
        },
        EquipRequirements::Unknown
    ));
}

#[test]
fn split_merge_and_durability_frames_update_confirmed_state() {
    let vfs = item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    session
        .configure_items(&vfs, &default_profile_rooms(), &all_equipment_slots())
        .expect("configure_items should succeed");

    let stack_key = ItemKey {
        genre: 1,
        detail: 2,
        particular: 1,
    };
    let weapon_key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };

    feed_s2c(
        &mut session,
        &item_sync_packet(
            201,
            stack_key,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
            999,
            50,
            Vec::new(),
        ),
    );
    feed_s2c(
        &mut session,
        &item_sync_packet(
            202,
            weapon_key,
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
            40,
            40,
            Vec::new(),
        ),
    );

    assert!(!session.request_item_split(201, 0));
    assert!(!session.request_item_split(201, 50));
    assert!(!session.request_item_split(202, 1));
    assert!(session.drain_outbound_packets().is_empty());

    assert!(session.request_item_split(201, 20));
    assert_eq!(
        session
            .inventory()
            .unwrap()
            .item(201)
            .unwrap()
            .item
            .quantity(),
        NonZeroU16::new(50)
    );
    assert!(!session.request_item_move(
        201,
        InventoryLocation {
            room: ROOM_BAG,
            x: 1,
            y: 0
        },
        EquipRequirements::Unknown
    ));
    let outbound = session.drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::SeparateItem(C2sSeparateItem::new(
            ItemGridCoord::new(ROOM_BAG, 0, 0),
            20,
        ))]
    );
    let mut dispatcher = ProtocolDispatcher::new();
    let split_wire = dispatcher.encode_c2s(&outbound[0]).unwrap();
    assert_eq!(split_wire.len(), 6);
    assert_eq!(split_wire[0], 0x40);

    // Split confirmation: 0x31 new stack in hand + 0x3b reduced original count.
    feed_s2c(
        &mut session,
        &item_sync_packet(
            203,
            stack_key,
            ItemGridCoord::new(ROOM_HAND, 0, 0),
            999,
            20,
            Vec::new(),
        ),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::ItemCountSync(S2cItemCountSync::new(201, 30)),
    );

    let inv = session.inventory().unwrap();
    assert_eq!(
        inv.item(203).unwrap().location,
        InventoryLocation {
            room: ROOM_HAND,
            x: 0,
            y: 0
        }
    );
    assert_eq!(inv.item(203).unwrap().item.quantity(), NonZeroU16::new(20));
    assert_eq!(inv.item(201).unwrap().item.quantity(), NonZeroU16::new(30));
    assert_eq!(
        &inv.item(201).unwrap().item.details.as_ref().unwrap().fields[0x1c..0x1e],
        &30u16.to_le_bytes()
    );
    // Occupied hand rejects another split even after pending_move is cleared.
    assert!(!session.request_item_split(201, 5));

    // Merge hand stack back onto bag stack: C2S 0x25 -> 0x32/0x01 + 0x3b.
    assert!(session.request_item_move(
        203,
        InventoryLocation {
            room: ROOM_BAG,
            x: 0,
            y: 0
        },
        EquipRequirements::Unknown
    ));
    assert_eq!(session.drain_outbound_packets().len(), 1);
    feed_s2c(
        &mut session,
        &ServerPacket::ItemRemove(S2cItemRemove { item_id: 203 }),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::ItemCountSync(S2cItemCountSync::new(201, 50)),
    );

    let inv = session.inventory().unwrap();
    assert!(inv.item(203).is_none());
    assert_eq!(inv.item(201).unwrap().item.quantity(), NonZeroU16::new(50));

    // Zero count on equip does not remove it; 0x44 zero durability keeps equip and removes stackable.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemCountSync(S2cItemCountSync::new(202, 0)),
    );
    assert!(session.inventory().unwrap().item(202).is_some());

    feed_s2c(
        &mut session,
        &ServerPacket::ItemDurabilitySync(S2cItemDurabilitySync::new(202, 0, 0)),
    );
    let equip_item = session.inventory().unwrap().item(202).unwrap();
    assert_eq!(
        &equip_item.item.details.as_ref().unwrap().fields[0x1a..0x1c],
        &40u16.to_le_bytes()
    );
    assert_eq!(
        &equip_item.item.details.as_ref().unwrap().fields[0x1c..0x1e],
        &0u16.to_le_bytes()
    );

    assert!(session.request_item_move(
        202,
        InventoryLocation {
            room: ROOM_BAG,
            x: 1,
            y: 0
        },
        EquipRequirements::Unknown
    ));
    assert!(!session.request_item_move(
        202,
        InventoryLocation {
            room: ROOM_BAG,
            x: 2,
            y: 0
        },
        EquipRequirements::Unknown
    ));
    assert_eq!(session.drain_outbound_packets().len(), 1);
    feed_s2c(
        &mut session,
        &ServerPacket::ItemDurabilitySync(S2cItemDurabilitySync::new(202, 15, 45)),
    );
    let repaired_item = session.inventory().unwrap().item(202).unwrap();
    assert_eq!(
        &repaired_item.item.details.as_ref().unwrap().fields[0x1a..0x1c],
        &45u16.to_le_bytes()
    );
    assert_eq!(
        &repaired_item.item.details.as_ref().unwrap().fields[0x1c..0x1e],
        &15u16.to_le_bytes()
    );
    assert!(session.request_item_move(
        202,
        InventoryLocation {
            room: ROOM_BAG,
            x: 1,
            y: 0
        },
        EquipRequirements::Unknown
    ));
    assert_eq!(session.drain_outbound_packets().len(), 1);

    feed_s2c(
        &mut session,
        &ServerPacket::ItemDurabilitySync(S2cItemDurabilitySync::new(201, 0, 999)),
    );
    assert!(session.inventory().unwrap().item(201).is_none());
}

#[test]
fn quickbar_sync_updates_binding_without_item_placement() {
    let vfs = item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);

    // QuickBar type 4 and type 0 clear work before configure_items without emitting packets.
    feed_s2c(
        &mut session,
        &ServerPacket::QuickBarSync(S2cQuickBarSync::new(pack_quickbar_slot(3, 1, 4, 2), 77)),
    );
    assert_eq!(
        session.quickbar.get(1, 3),
        Some(QuickBarSlotEntry {
            entry_type: 4,
            sub_param: 2,
            entry_id: 77,
        })
    );
    feed_s2c(
        &mut session,
        &ServerPacket::QuickBarSync(S2cQuickBarSync::new(pack_quickbar_slot(3, 1, 0, 0), 0)),
    );
    assert_eq!(session.quickbar.get(1, 3), None);
    assert!(session.drain_outbound_packets().is_empty());

    session
        .configure_items(&vfs, &default_profile_rooms(), &all_equipment_slots())
        .expect("configure_items should succeed");

    let usable_key = ItemKey {
        genre: 1,
        detail: 2,
        particular: 1,
    };
    let weapon_key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };

    feed_s2c(
        &mut session,
        &item_sync_packet(
            301,
            weapon_key,
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
            40,
            40,
            Vec::new(),
        ),
    );
    feed_s2c(
        &mut session,
        &item_sync_packet(
            302,
            usable_key,
            ItemGridCoord::new(ROOM_BAG, 1, 0),
            999,
            10,
            Vec::new(),
        ),
    );
    feed_s2c(
        &mut session,
        &item_sync_packet(
            303,
            usable_key,
            ItemGridCoord::new(ROOM_HAND, 0, 0),
            999,
            5,
            Vec::new(),
        ),
    );
    feed_s2c(
        &mut session,
        &item_sync_packet(
            304,
            usable_key,
            ItemGridCoord::new(ROOM_STORAGE, 0, 0),
            999,
            5,
            Vec::new(),
        ),
    );

    feed_s2c(
        &mut session,
        &ServerPacket::QuickBarSync(S2cQuickBarSync::new(pack_quickbar_slot(0, 0, 5, 9), 301)),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::QuickBarSync(S2cQuickBarSync::new(pack_quickbar_slot(1, 0, 5, 3), 302)),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::QuickBarSync(S2cQuickBarSync::new(pack_quickbar_slot(2, 0, 5, 0), 303)),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::QuickBarSync(S2cQuickBarSync::new(pack_quickbar_slot(3, 0, 5, 0), 304)),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::QuickBarSync(S2cQuickBarSync::new(pack_quickbar_slot(4, 0, 5, 0), 99999)),
    );

    assert_eq!(
        session.quickbar.get(0, 0),
        Some(QuickBarSlotEntry {
            entry_type: 5,
            sub_param: 0,
            entry_id: 301,
        })
    );
    assert_eq!(
        session.quickbar.get(0, 1),
        Some(QuickBarSlotEntry {
            entry_type: 5,
            sub_param: 0,
            entry_id: 302,
        })
    );
    assert_eq!(session.quickbar.get(0, 2), None);
    assert_eq!(session.quickbar.get(0, 3), None);
    assert_eq!(session.quickbar.get(0, 4), None);
    assert!(session.inventory().unwrap().item(99999).is_none());
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn item_session_preserves_world_dispatch_accounting_and_resets() {
    let vfs = item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    session
        .configure_items(&vfs, &default_profile_rooms(), &all_equipment_slots())
        .expect("configure_items should succeed");

    let weapon_key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };

    // Pre-login item is cleared when PlayerNormalSync transitions prev_local_dw_id from None.
    feed_s2c(
        &mut session,
        &item_sync_packet(
            400,
            weapon_key,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
            40,
            40,
            Vec::new(),
        ),
    );
    assert!(session.inventory().unwrap().item(400).is_some());

    feed_s2c(
        &mut session,
        &sync_world_packet(100, RegionCoord::new(3, 3)),
    );
    feed_s2c(&mut session, &local_player_sync_packet(0x1001));
    assert!(session.inventory().unwrap().item(400).is_none());

    // 0x32/0x03 learned skill updates world state while items are configured.
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
            attr_id: 3,
            value: (1u32 | (2u32 << 16)) as i32,
        }),
    );
    assert_eq!(session.sim.world.local_skills.base_level(1), Some(2));
    assert_eq!(session.sim.dispatcher.stats().total_s2c_packets, 4);

    feed_s2c(
        &mut session,
        &item_sync_packet(
            401,
            weapon_key,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
            40,
            40,
            Vec::new(),
        ),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::QuickBarSync(S2cQuickBarSync::new(pack_quickbar_slot(0, 0, 5, 0), 401)),
    );

    // Same-role PlayerNormalSync preserves items and QuickBar.
    feed_s2c(&mut session, &local_player_sync_packet(0x1001));
    assert!(session.inventory().unwrap().item(401).is_some());
    assert!(session.quickbar.get(0, 0).is_some());

    // Same-role map change (S2C 0x22 SyncWorld -> S2C 0x23 PlayerNormalSync) preserves items and QuickBar.
    feed_s2c(
        &mut session,
        &sync_world_packet(101, RegionCoord::new(3, 3)),
    );
    feed_s2c(&mut session, &local_player_sync_packet(0x1001));
    assert!(session.inventory().unwrap().item(401).is_some());
    assert_eq!(
        session.quickbar.get(0, 0),
        Some(QuickBarSlotEntry {
            entry_type: 5,
            sub_param: 0,
            entry_id: 401,
        })
    );

    // Different-role PlayerNormalSync resets both item session and combat state.
    feed_s2c(&mut session, &local_player_sync_packet(0x2002));
    assert!(session.inventory().unwrap().item(401).is_none());
    assert!(session.quickbar.get(0, 0).is_none());

    // 0x32/0x20 resets confirmed inventory, pending_move, and queued item outbound packets only.
    feed_s2c(
        &mut session,
        &item_sync_packet(
            402,
            weapon_key,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
            40,
            40,
            Vec::new(),
        ),
    );
    assert!(session.request_item_move(
        402,
        InventoryLocation {
            room: ROOM_BAG,
            x: 1,
            y: 0
        },
        EquipRequirements::Unknown
    ));
    assert!(session.assign_quickbar(0, 1, 4, 0, 1).is_some());
    feed_s2c(
        &mut session,
        &ServerPacket::ItemSessionReset(S2cItemSessionReset { raw_value: 0 }),
    );

    assert!(session.inventory().unwrap().item(402).is_none());
    let remaining_outbound = session.drain_outbound_packets();
    assert_eq!(remaining_outbound.len(), 1);
    assert!(matches!(
        remaining_outbound[0],
        ClientPacket::SetQuickBar(_)
    ));

    // Verify pending_move cleared by placing a new item and issuing a move.
    feed_s2c(
        &mut session,
        &item_sync_packet(
            403,
            weapon_key,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
            40,
            40,
            Vec::new(),
        ),
    );
    assert!(session.request_item_move(
        403,
        InventoryLocation {
            room: ROOM_BAG,
            x: 1,
            y: 0
        },
        EquipRequirements::Unknown
    ));
    assert_eq!(session.drain_outbound_packets().len(), 1);

    // Because 0x32/0x20 cleared owner_dw_id, a subsequent 0x23 for 0x2002 clears pre-login items.
    feed_s2c(&mut session, &local_player_sync_packet(0x2002));
    assert!(session.inventory().unwrap().item(403).is_none());
}

#[test]
fn right_click_use_admits_scripted_and_equippable_items_only() {
    let vfs = item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    session
        .configure_items(&vfs, &default_profile_rooms(), &all_equipment_slots())
        .expect("configure_items should succeed");

    let cases = [
        (
            301,
            ItemKey {
                genre: 0,
                detail: 200,
                particular: 40,
            },
            2,
            1,
        ),
        (
            302,
            ItemKey {
                genre: 0,
                detail: 100,
                particular: 1,
            },
            3,
            1,
        ),
        (
            303,
            ItemKey {
                genre: 0,
                detail: 99,
                particular: 9999,
            },
            4,
            1,
        ),
        (
            304,
            ItemKey {
                genre: 1,
                detail: 5,
                particular: 1,
            },
            0,
            2,
        ),
    ];
    for (id, key, x, y) in cases {
        feed_s2c(
            &mut session,
            &item_sync_packet(
                id,
                key,
                ItemGridCoord::new(ROOM_BAG, x, y),
                40,
                40,
                Vec::new(),
            ),
        );
    }

    assert!(session.request_use_bag_item(301));
    let outbound = session.drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::UseItem(
            C2sUseItem::new(ROOM_BAG, 2, 1).unwrap()
        )]
    );
    let wire = ProtocolDispatcher::new().encode_c2s(&outbound[0]).unwrap();
    assert_eq!(
        [wire[0], wire[1], wire[2], wire[3], wire[4], wire[5]],
        [0x26, 0x02, ROOM_BAG, 2, 1, 0x7f]
    );
    assert_eq!(wire.len(), 6);

    assert!(session.request_use_bag_item(302));
    assert_eq!(session.drain_outbound_packets().len(), 1);

    assert!(!session.request_use_bag_item(303));
    assert!(session.drain_outbound_packets().is_empty());

    assert!(!session.request_use_bag_item(304));
    assert!(session.drain_outbound_packets().is_empty());
}

#[test]
fn equipped_book_view_and_s2c_0x43_identify_update() {
    let vfs = item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    session
        .configure_items(&vfs, &default_profile_rooms(), &all_equipment_slots())
        .expect("configure_items should succeed");

    assert!(session.equipped_book_view(0x0b).is_none());
    assert!(session.equipped_book_view(0x09).is_none());
    assert!(session.equipped_book_view(0x00).is_none());

    // Equip Main Book (0, 0x6b, 1) in slot 11 (0x0b) with 4 socketed yếu quyết (particulars 1..=4).
    let mut book_pkt = S2cItemSync::new(
        8101,
        0,
        0x6b,
        1,
        42,
        5,
        ItemGridCoord::new(ROOM_EQUIP, 0, 11),
    );
    book_pkt.magic_level = [
        u16::from_le_bytes([80, 75]),
        u16::from_le_bytes([60, 50]),
        u16::from_le_bytes([4, 3]),
    ];
    book_pkt.max_durability = 1;
    book_pkt.cur_durability = 2;
    book_pkt.stack_count = 3;
    book_pkt.max_stack_count = 4;
    feed_s2c(&mut session, &ServerPacket::ItemSync(Box::new(book_pkt)));

    // Populate the book's skill level in local_skills when miji_skill_id > 0.
    let expected_skill_id = session
        .item_catalog()
        .unwrap()
        .get(ItemKey {
            genre: 0,
            detail: 0x6b,
            particular: 1,
        })
        .and_then(|tpl| tpl.miji_skill_id())
        .and_then(|id| u16::try_from(id).ok())
        .unwrap_or(0);
    if expected_skill_id > 0 {
        session
            .sim
            .world
            .local_skills
            .apply_learned_level(expected_skill_id, 6);
    }

    let view = session
        .equipped_book_view(0x0b)
        .expect("equipped main book view");
    assert!(!view.name.is_empty());
    assert!(view.icon.is_some());
    assert_eq!(view.level, 5);
    assert_eq!(view.practice, 42);
    assert!(view.next_level_practice > 0);
    assert_eq!(view.book_skill_id, expected_skill_id);
    if expected_skill_id > 0 {
        assert_eq!(view.book_skill_level, 6);
    }
    assert_eq!(view.sub_book_article, None);
    assert_eq!(view.appendices.len(), 4);
    for (idx, appendix) in view.appendices.iter().enumerate() {
        assert_eq!(appendix.slot, idx as u8);
        assert_eq!(appendix.jue_particular, (idx + 1) as u16);
        assert!(appendix.icon_path.is_some());
        assert!(!appendix.description.is_empty());
        assert!(!appendix.description.contains("[="));
    }

    // S2C 0x43 IdentifyItemSync updates fields[0x09..0x15] (including book affinities) on the book.
    let initial_descs: Vec<String> = view
        .appendices
        .iter()
        .map(|a| a.description.clone())
        .collect();
    let identify_book = S2cIdentifyItemSync::new(
        8101,
        0,
        [100, 100, 100, 100, 4, 7],
        [11, 22, 33, 44, 55, 66],
    );
    feed_s2c(&mut session, &ServerPacket::IdentifyItemSync(identify_book));

    let updated_raw = session
        .inventory()
        .unwrap()
        .item(8101)
        .unwrap()
        .item
        .details
        .as_ref()
        .unwrap();
    assert_eq!(&updated_raw.fields[0x09..0x0f], &[100, 100, 100, 100, 4, 7]);
    assert_eq!(&updated_raw.fields[0x0f..0x15], &[11, 22, 33, 44, 55, 66]);
    assert_ne!(updated_raw.fields[0x15] & 0x01, 0);

    let updated_view = session
        .equipped_book_view(0x0b)
        .expect("updated main book view");
    let updated_descs: Vec<String> = updated_view
        .appendices
        .iter()
        .map(|a| a.description.clone())
        .collect();
    assert_ne!(
        updated_descs, initial_descs,
        "S2C 0x43 affinity update should change formatted appendix values"
    );

    // Equip a Sub-Book (0, 0x70, p) that has a non-empty col[29] article in slot 9 (0x09).
    let sub_particular = (1..=1000u16)
        .find(|&p| {
            session
                .item_catalog()
                .unwrap()
                .get(ItemKey {
                    genre: 0,
                    detail: 0x70,
                    particular: p,
                })
                .and_then(|tpl| tpl.sub_book_article())
                .is_some()
        })
        .expect("at least one real sub-book with col[29] article");
    let mut sub_pkt = S2cItemSync::new(
        8102,
        0,
        0x70,
        sub_particular,
        10,
        2,
        ItemGridCoord::new(ROOM_EQUIP, 0, 9),
    );
    sub_pkt.max_durability = 0;
    sub_pkt.cur_durability = 0;
    sub_pkt.stack_count = 0;
    sub_pkt.max_stack_count = 0;
    feed_s2c(&mut session, &ServerPacket::ItemSync(Box::new(sub_pkt)));

    let sub_view = session
        .equipped_book_view(0x09)
        .expect("equipped sub-book view");
    assert!(sub_view.sub_book_article.is_some());
    assert!(sub_view.appendices.is_empty());

    // S2C 0x43 on an unidentified bag weapon patches fields[0x09..0x15] and sets identified flag.
    let weapon_pkt = item_sync_packet(
        8103,
        ItemKey {
            genre: 0,
            detail: 0,
            particular: 1,
        },
        ItemGridCoord::new(ROOM_BAG, 0, 0),
        40,
        40,
        Vec::new(),
    );
    feed_s2c(&mut session, &weapon_pkt);
    let identify_weapon =
        S2cIdentifyItemSync::new(8103, 0, [1, 2, 3, 4, 5, 6], [7, 8, 9, 10, 11, 12]);
    feed_s2c(
        &mut session,
        &ServerPacket::IdentifyItemSync(identify_weapon),
    );
    let weapon_details = session
        .inventory()
        .unwrap()
        .item(8103)
        .unwrap()
        .item
        .details
        .as_ref()
        .unwrap();
    assert_eq!(&weapon_details.fields[0x09..0x0f], &[1, 2, 3, 4, 5, 6]);
    assert_eq!(&weapon_details.fields[0x0f..0x15], &[7, 8, 9, 10, 11, 12]);
    assert_ne!(weapon_details.fields[0x15] & 0x01, 0);
}

#[test]
fn equipped_book_view_applies_s2c_0x34_tag_0x70_attr_0x18a_bonus() {
    let vfs = item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    session
        .configure_items(&vfs, &default_profile_rooms(), &all_equipment_slots())
        .expect("configure_items should succeed");

    // Equip Main Book (0, 0x6b, 1) in slot 11 (0x0b) with 4 socketed yếu quyết (particulars 1..=4).
    let coord = ItemGridCoord::new(ROOM_EQUIP, 0, 11);
    let mut book_pkt = S2cItemSync::new(8201, 0, 0x6b, 1, 42, 5, coord);
    book_pkt.magic_level = [
        u16::from_le_bytes([80, 75]),
        u16::from_le_bytes([60, 50]),
        u16::from_le_bytes([4, 3]),
    ];
    book_pkt.max_durability = 1;
    book_pkt.cur_durability = 2;
    book_pkt.stack_count = 3;
    book_pkt.max_stack_count = 4;
    feed_s2c(
        &mut session,
        &ServerPacket::ItemSync(Box::new(book_pkt.clone())),
    );

    let book_item = session
        .inventory()
        .unwrap()
        .item(8201)
        .unwrap()
        .item
        .clone();
    let catalog = session.item_catalog().unwrap();
    let appendices = session.book_appendix_catalog().unwrap();
    let expected_zero = resolve_book_appendices(&book_item, catalog, appendices, 0);
    let expected_plus_20 = resolve_book_appendices(&book_item, catalog, appendices, 20);
    assert_eq!(expected_zero.len(), 4);
    assert_ne!(
        expected_plus_20, expected_zero,
        "bonus_0x18a=20 must change appendix output"
    );

    // Edge case 1: local player absent -> bonus defaults to 0.
    assert!(session.sim.world.local_player.is_none());
    assert_eq!(
        session.equipped_book_view(0x0b).unwrap().appendices,
        expected_zero
    );

    // Edge case 2: local player present, attr 0x18a unset -> bonus defaults to 0.
    let local_dw_id = 9101u32;
    feed_s2c(
        &mut session,
        &sync_world_packet(100, RegionCoord::new(3, 3)),
    );
    feed_s2c(&mut session, &local_player_sync_packet(local_dw_id));
    // PlayerNormalSync resets pre-login inventory on owner_dw_id None -> Some(local_dw_id).
    feed_s2c(&mut session, &ServerPacket::ItemSync(Box::new(book_pkt)));
    let local_key = session
        .sim
        .world
        .local_player
        .expect("local player spawned");
    assert_eq!(session.sim.world.entity_attr(local_key, 0x18a), None);
    let view_before = session
        .equipped_book_view(0x0b)
        .expect("equipped main book view");
    assert_eq!(view_before.appendices, expected_zero);

    // S2C 0x34 tag 0x70 -> attr 0x18a = 20 -> equipped_book_view applies bonus_0x18a = 20.
    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: local_dw_id,
            pairs: vec![(0x70, 20)],
        }),
    );
    assert_eq!(session.sim.world.entity_attr(local_key, 0x18a), Some(20));
    let view_after = session
        .equipped_book_view(0x0b)
        .expect("updated main book view");
    assert_eq!(view_after.appendices, expected_plus_20);
    assert_ne!(view_after.appendices, view_before.appendices);
}

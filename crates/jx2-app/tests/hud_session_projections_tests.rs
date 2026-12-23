use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::GameSession;
use jx2_item::{
    default_profile_rooms, EquipmentSlot, ItemKey, EQUIP_SLOT_COUNT, ROOM_BAG, ROOM_EQUIP,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerAttrSync, S2cPlayerNormalSync};
use jx2_protocol::{
    ItemGridCoord, ProtocolDispatcher, S2cItemDurabilitySync, S2cItemSync, S2cNpcTagValueSync,
    S2cSyncTaskValue, S2cSyncWorld, ServerPacket,
};
use jx2_render::RegionCoord;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn item_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-21-19-01: real client folder missing: {REAL_CLIENT_DIR}"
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
            "TASK-21-19-01: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-21-19-01: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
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
) -> ServerPacket {
    let mut pkt = S2cItemSync::new(item_id, key.genre, key.detail, key.particular, 1, 0, coord);
    pkt.max_durability = max_durability;
    pkt.cur_durability = cur_durability;
    ServerPacket::ItemSync(Box::new(pkt))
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
fn life_energy_unpacks_task_0c44_and_decrements_recover_ticks_at_18_tps() {
    let vfs = item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);

    assert_eq!(session.life_energy(), None);

    feed_s2c(
        &mut session,
        &ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0x0c44,
            value: (120 << 16) | 240,
        }),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::PlayerAttrSync(S2cPlayerAttrSync {
            attr_id: 0x44,
            value: 360,
        }),
    );
    assert_eq!(session.life_energy(), Some((120, 240, 360)));

    let start = Instant::now();
    let tick_dt = Duration::from_secs(1) / 18;
    // Advance 10 ticks via step_simulated to cover step_simulation -> step_tick.
    for i in 1..=10u32 {
        let now = start + tick_dt * i;
        let _ = session.step_simulated(tick_dt, now);
    }
    let (_, _, ticks_after) = session.life_energy().expect("life_energy must remain Some");
    assert_eq!(ticks_after, 350);
    assert_eq!(session.life_energy(), Some((120, 240, 350)));

    feed_s2c(
        &mut session,
        &sync_world_packet(100, RegionCoord { rx: 3, ry: 3 }),
    );
    assert_eq!(session.life_energy(), Some((120, 240, 0)));
}

#[test]
fn carry_weight_pct_uses_bag_item_weights_and_attr_0x17() {
    let vfs = item_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);

    assert_eq!(session.max_carry_weight(), None);
    assert_eq!(session.carry_weight_pct(), None);

    let player_id = 7001;
    feed_s2c(
        &mut session,
        &sync_world_packet(100, RegionCoord { rx: 3, ry: 3 }),
    );
    feed_s2c(&mut session, &local_player_sync_packet(player_id));
    session
        .configure_items(&vfs, &default_profile_rooms(), &all_equipment_slots())
        .expect("configure_items should succeed");

    let weapon_key = ItemKey {
        genre: 0,
        detail: 0,
        particular: 1,
    };
    let item_weight = session
        .item_catalog()
        .expect("catalog must be loaded")
        .get(weapon_key)
        .and_then(|t| t.weight())
        .expect("weapon (0, 0, 1) must have a weight in catalog");
    assert!(item_weight > 0, "expected positive weight for weapon");
    let cur_weight = item_weight as u64;

    feed_s2c(
        &mut session,
        &item_sync_packet(201, weapon_key, ItemGridCoord::new(ROOM_BAG, 0, 0), 40, 40),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: player_id,
            pairs: vec![(0x40, 100)],
        }),
    );

    let expected_pct = ((cur_weight.saturating_mul(100_000) / 100) / 1000) as u32;
    assert_eq!(session.max_carry_weight(), Some(100));
    assert_eq!(session.carry_weight_pct(), Some(expected_pct));

    feed_s2c(
        &mut session,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: player_id,
            pairs: vec![(0x40, 0)],
        }),
    );
    assert_eq!(session.max_carry_weight(), Some(0));
    assert_eq!(session.carry_weight_pct(), Some(100));
}

#[test]
fn min_equipped_durability_pct_filters_exempt_items_and_returns_lowest_slot() {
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
    let book_key = ItemKey {
        genre: 0,
        detail: 0x6b,
        particular: 1,
    };
    let armory_key = ItemKey {
        genre: 0,
        detail: 0x71,
        particular: 1,
    };
    let cloth_key = ItemKey {
        genre: 0,
        detail: 100,
        particular: 1,
    };
    let hat_key = ItemKey {
        genre: 0,
        detail: 103,
        particular: 1,
    };

    let expected_name = session
        .item_catalog()
        .expect("catalog must be loaded")
        .get(hat_key)
        .map(|t| t.name().to_owned())
        .unwrap_or_default();

    // Full-durability weapon (slot 2)
    feed_s2c(
        &mut session,
        &item_sync_packet(
            301,
            weapon_key,
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
            100,
            100,
        ),
    );
    // Exempt book (detail 0x6b, slot 11) with critical durability
    feed_s2c(
        &mut session,
        &item_sync_packet(302, book_key, ItemGridCoord::new(ROOM_EQUIP, 0, 11), 100, 1),
    );
    // Exempt armory piece (detail 0x71, slot 25) with critical durability
    feed_s2c(
        &mut session,
        &item_sync_packet(
            303,
            armory_key,
            ItemGridCoord::new(ROOM_EQUIP, 0, 25),
            100,
            1,
        ),
    );
    // Damaged cloth (slot 1, 15%)
    feed_s2c(
        &mut session,
        &item_sync_packet(
            304,
            cloth_key,
            ItemGridCoord::new(ROOM_EQUIP, 0, 1),
            100,
            15,
        ),
    );
    // Most damaged hat (slot 0, 4%)
    feed_s2c(
        &mut session,
        &item_sync_packet(305, hat_key, ItemGridCoord::new(ROOM_EQUIP, 0, 0), 100, 4),
    );

    assert!(session
        .equipment_view()
        .expect("equipment_view must exist")
        .equipped(EquipmentSlot::new(11))
        .is_some());
    assert!(session
        .equipment_view()
        .expect("equipment_view must exist")
        .equipped(EquipmentSlot::new(25))
        .is_some());
    assert_eq!(
        session.min_equipped_durability_pct(),
        Some((4, expected_name))
    );

    // Restore both damaged slots to full durability.
    feed_s2c(
        &mut session,
        &ServerPacket::ItemDurabilitySync(S2cItemDurabilitySync::new(304, 100, 100)),
    );
    feed_s2c(
        &mut session,
        &ServerPacket::ItemDurabilitySync(S2cItemDurabilitySync::new(305, 100, 100)),
    );
    assert_eq!(session.min_equipped_durability_pct(), None);
}

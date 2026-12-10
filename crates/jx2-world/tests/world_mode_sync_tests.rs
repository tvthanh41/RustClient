//! Wire-decoded sync coverage for `KNpc+0x210..+0x212` and `KNpc+0x264` (`tong_name_id`)
//! across `S2C 0x24`, `0x23`, `0x34`, and `0x65` (TASK-11-06-58).

use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcSecondarySync,
    S2cNpcTagValueSync, S2cNpcTongSync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{EncodePacket, PacketWriter, ProtocolDispatcher};
use jx2_world::{NpcKind, NpcTemplateTable, WorldState, WorldSyncHandler};

fn deliver_wire<P: EncodePacket>(
    dispatcher: &mut ProtocolDispatcher,
    sync: &mut WorldSyncHandler,
    world: &mut WorldState,
    pkt: &P,
    tick: u64,
) {
    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).expect("encode S2C packet");
    let bytes = writer.as_slice();
    let packet = dispatcher.decode_s2c(bytes).expect("decode S2C packet");
    sync.handle_packet(world, &packet, tick);
}

fn npc_normal(id: u32, kind: u8, aux0: u8, aux1: u8, tong_name_id: u32) -> S2cNpcNormalSync {
    S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: 100 * 32,
            mps_y: 100 * 32,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 1,
        kind,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte: 0,
        stats_3d_41: [0; 5],
        camp: 1,
        command_params: [0; 5],
        aux_flags_57_5d: [aux0, aux1, 0, 0, 0, 0, 0],
        linked_npc_ids: [0; 5],
        master_id: 0,
        tong_banner_raw: 0,
        tong_name_id,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        mount_aura_byte_c3: 0,
        mount_aura_flag_c4: 0,
        mount_aura_word_c5: 0,
        aux_c7: 0,
        secondary_name: String::new(),
        stall_name: String::new(),
        title: String::new(),
        name: format!("Npc{id}"),
    }
}

fn player_normal(id: u32, aux_0c: u8, tong_name_id: u32) -> S2cPlayerNormalSync {
    S2cPlayerNormalSync {
        player_id: id,
        sex: u8::from(RoleSex::Male),
        figure: 0,
        level: 10,
        camp: 1,
        raw_0b: 0,
        aux_0c,
        exp_low: 0,
        exp_high: 0,
        stat_15: 0,
        stat_17: 0,
        stat_19: 0,
        stat_1b: 0,
        stat_1d: 0,
        field_1f: 100,
        life: 100,
        field_27: 0,
        mana: 50,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 100 * 32,
        map_y: 100 * 32,
        state_flags: 0x0001,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: "TongInit".to_string(),
        tong_title: "TitleInit".to_string(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: format!("Player{id}"),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id,
    }
}

#[test]
fn mode_and_tong_fields_follow_0x24_0x23_0x34_0x65_contracts() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let mut dispatcher = ProtocolDispatcher::new();

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        },
        0,
    );

    // 1. Kind-5 0x24 populates signed +0x210, nibbles +0x211/+0x212, and tong_name_id (Some(0) vs None).
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &npc_normal(101, 5, 0x80, 0x31, 0),
        1,
    );
    let k101 = world.get_by_dw_id(101).expect("kind-5 npc 101 spawned");
    let e101 = world.get(k101).unwrap();
    assert_eq!(e101.relation_byte_210, Some(-128));
    assert_eq!(e101.relation_mode_211, Some(1));
    assert_eq!(e101.relation_submode_212, Some(3));
    assert_eq!(e101.tong_name_id, Some(0));

    // 2. Non-kind-5 0x24 leaves all four fields None on fresh spawn, and unchanged on update.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &npc_normal(102, 4, 0x80, 0x31, 0x1234),
        2,
    );
    let k102 = world.get_by_dw_id(102).expect("kind-4 npc 102 spawned");
    let e102 = world.get(k102).unwrap();
    assert_eq!(e102.relation_byte_210, None);
    assert_eq!(e102.relation_mode_211, None);
    assert_eq!(e102.relation_submode_212, None);
    assert_eq!(e102.tong_name_id, None);

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &npc_normal(101, 4, 0x05, 0x12, 0x9999),
        3,
    );
    let e101 = world.get(k101).unwrap();
    assert_eq!(e101.kind, NpcKind::Monster);
    assert_eq!(e101.relation_byte_210, Some(-128));
    assert_eq!(e101.relation_mode_211, Some(1));
    assert_eq!(e101.relation_submode_212, Some(3));
    assert_eq!(e101.tong_name_id, Some(0));

    // 3. Fresh 0x23 sets relation_byte_210 and tong_name_id while leaving 211/212 None;
    //    re-sync 0x23 after 0x34 tag 0x52 refreshes 210 and tong_name_id while preserving 211/212.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal(201, 0xfe, 0x4242),
        4,
    );
    let k201 = world.get_by_dw_id(201).expect("local player 201 spawned");
    let e201 = world.get(k201).unwrap();
    assert_eq!(e201.relation_byte_210, Some(-2));
    assert_eq!(e201.relation_mode_211, None);
    assert_eq!(e201.relation_submode_212, None);
    assert_eq!(e201.tong_name_id, Some(0x4242));

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: 201,
            pairs: vec![(0x52, 0x23)],
        },
        5,
    );
    let e201 = world.get(k201).unwrap();
    assert_eq!(e201.relation_mode_211, Some(3));
    assert_eq!(e201.relation_submode_212, Some(2));

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal(201, 0x07, 0x7777),
        6,
    );
    let e201 = world.get(k201).unwrap();
    assert_eq!(e201.relation_byte_210, Some(7));
    assert_eq!(e201.tong_name_id, Some(0x7777));
    assert_eq!(e201.relation_mode_211, Some(3));
    assert_eq!(e201.relation_submode_212, Some(2));

    // 4. 0x34 tags 0x50 (0x8000 -> Some(-128)), 0x51 (kind 5 -> 12), and 0x52 (0x23 -> mv=3, sv=2);
    //    unknown npc_id does not spawn a provisional entity.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &npc_normal(103, 5, 0x01, 0x00, 0x1111),
        7,
    );
    let k103 = world.get_by_dw_id(103).expect("kind-5 npc 103 spawned");
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: 103,
            pairs: vec![(0x50, 0x8000), (0x51, 12), (0x52, 0x23)],
        },
        8,
    );
    let e103 = world.get(k103).unwrap();
    assert_eq!(e103.relation_byte_210, Some(-128));
    assert_eq!(e103.kind, NpcKind::Kind12);
    assert_eq!(e103.relation_mode_211, Some(3));
    assert_eq!(e103.relation_submode_212, Some(2));

    let count_before = world.entity_count();
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: 999_999,
            pairs: vec![(0x50, 0x0100), (0x51, 5), (0x52, 0x11)],
        },
        9,
    );
    assert!(world.get_by_dw_id(999_999).is_none());
    assert_eq!(world.entity_count(), count_before);

    // 5. 0x65 updates tong_name_id, tong_name, and tong_title on an existing entity (including 0);
    //    unknown npc_id does not spawn a provisional entity.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTongSync {
            npc_id: 103,
            tong_figure: 2,
            tong_name_id: 0xDEAD_BEEF,
            tong_flag: 1,
            tong_name: "BangHoi".to_string(),
            tong_title: "BangChu".to_string(),
        },
        10,
    );
    let e103 = world.get(k103).unwrap();
    assert_eq!(e103.tong_name_id, Some(0xDEAD_BEEF));
    assert_eq!(e103.tong_name, "BangHoi");
    assert_eq!(e103.tong_title, "BangChu");

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTongSync {
            npc_id: 103,
            tong_figure: 0,
            tong_name_id: 0,
            tong_flag: 0,
            tong_name: String::new(),
            tong_title: String::new(),
        },
        11,
    );
    let e103 = world.get(k103).unwrap();
    assert_eq!(e103.tong_name_id, Some(0));
    assert_eq!(e103.tong_name, "");
    assert_eq!(e103.tong_title, "");

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTongSync {
            npc_id: 888_888,
            tong_figure: 1,
            tong_name_id: 42,
            tong_flag: 1,
            tong_name: "Ghost".to_string(),
            tong_title: "GhostTitle".to_string(),
        },
        12,
    );
    assert!(world.get_by_dw_id(888_888).is_none());
    assert_eq!(world.entity_count(), count_before);
}

#[test]
fn s2c_0x34_tag_0x1e_and_mount_sync_keep_riding_flags_unified() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut sync = WorldSyncHandler::new();
    let mut world = WorldState::new(NpcTemplateTable::empty());

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        },
        0,
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal(101, 0, 0),
        1,
    );
    let local_key = world.get_by_dw_id(101).expect("local player spawned");
    assert!(!world.get(local_key).unwrap().equipment.is_riding);
    assert_eq!(world.get(local_key).unwrap().entity_flags & 0x2, 0);

    // S2C 0x34 tag 0x1e with bit 0x0008 sets both entity_flags & 0x2 and equipment.is_riding.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: 101,
            pairs: vec![(0x1e, 0x0009)],
        },
        2,
    );
    let local = world.get(local_key).unwrap();
    assert!(local.equipment.is_riding);
    assert_ne!(local.entity_flags & 0x2, 0);

    // S2C 0x34 tag 0x1e clearing bit 0x0008 clears both fields.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: 101,
            pairs: vec![(0x1e, 0x0001)],
        },
        3,
    );
    let local = world.get(local_key).unwrap();
    assert!(!local.equipment.is_riding);
    assert_eq!(local.entity_flags & 0x2, 0);

    // S2C 0x34 tag 0x03 (> 0 / 0) keeps both fields synchronized.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: 101,
            pairs: vec![(0x03, 15)],
        },
        4,
    );
    let local = world.get(local_key).unwrap();
    assert!(local.equipment.is_riding);
    assert_ne!(local.entity_flags & 0x2, 0);

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: 101,
            pairs: vec![(0x03, 0)],
        },
        5,
    );
    let local = world.get(local_key).unwrap();
    assert!(!local.equipment.is_riding);
    assert_eq!(local.entity_flags & 0x2, 0);

    // S2C 0x27 cmd 5 / 6 keeps both fields synchronized.
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcSecondarySync {
            id: 101,
            cmd_state: 5,
            param1: 0,
            param2: 0,
            param3: 0,
            flag: 1,
        },
        6,
    );
    let local = world.get(local_key).unwrap();
    assert!(local.equipment.is_riding);
    assert_ne!(local.entity_flags & 0x2, 0);

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcSecondarySync {
            id: 101,
            cmd_state: 6,
            param1: 0,
            param2: 0,
            param3: 0,
            flag: 1,
        },
        7,
    );
    let local = world.get(local_key).unwrap();
    assert!(!local.equipment.is_riding);
    assert_eq!(local.entity_flags & 0x2, 0);

    // S2C 0x24 with horse appearance word > 0 sets both fields on a kind-5 player.
    let mut remote_pkt = npc_normal(202, 5, 0, 0, 0);
    remote_pkt.equipment.equip_word_2c = 7;
    deliver_wire(&mut dispatcher, &mut sync, &mut world, &remote_pkt, 8);
    let remote_key = world.get_by_dw_id(202).expect("remote player spawned");
    let remote = world.get(remote_key).unwrap();
    assert!(remote.equipment.is_riding);
    assert_ne!(remote.entity_flags & 0x2, 0);
}

#[test]
fn npc_doing_ride_aliases_special4_and_s2c_0x34_tag_0x1e_syncs_city_and_riding_flags() {
    use jx2_world::NpcDoing;

    assert_eq!(NpcDoing::RIDE, NpcDoing::Special4);
    assert_eq!(NpcDoing::RIDE.to_u8(), 0x19);
    assert_eq!(NpcDoing::from_u8(0x19), NpcDoing::RIDE);

    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let mut dispatcher = ProtocolDispatcher::new();

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cSyncWorld {
            subworld_id: 200,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        },
        1,
    );
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &player_normal(101, 0, 0),
        2,
    );
    let local_key = world.local_player.expect("local player");

    // Bit 0x0100 -> city/peace flag (entity_flags & 0x8); bit 0x0008 -> riding (0x2).
    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: 101,
            pairs: vec![(0x1e, 0x0109)],
        },
        3,
    );
    let local = world.get(local_key).unwrap();
    assert_ne!(local.entity_flags & 0x8, 0);
    assert_ne!(local.entity_flags & 0x2, 0);
    assert!(local.equipment.is_riding);

    deliver_wire(
        &mut dispatcher,
        &mut sync,
        &mut world,
        &S2cNpcTagValueSync {
            npc_id: 101,
            pairs: vec![(0x1e, 0x0001)],
        },
        4,
    );
    let local = world.get(local_key).unwrap();
    assert_eq!(local.entity_flags & 0x8, 0);
    assert_eq!(local.entity_flags & 0x2, 0);
    assert!(!local.equipment.is_riding);
}

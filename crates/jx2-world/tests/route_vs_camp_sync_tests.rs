use jx2_protocol::npc::{
    NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcMinSync, S2cNpcNormalSync,
    S2cNpcPosMinSync,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_world::{NpcTemplateTable, RegionCoord, WorldState, WorldSyncHandler};

fn setup_world() -> (WorldState, WorldSyncHandler) {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(0, RegionCoord::new(0, 0).region_id(), 0);
    (world, WorldSyncHandler::new())
}

fn deliver_encoded(
    world: &mut WorldState,
    sync: &mut WorldSyncHandler,
    packet: ServerPacket,
    tick: u64,
) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(&packet)
        .expect("S2C packet should encode");
    let decoded = dispatcher
        .decode_s2c(&bytes)
        .expect("S2C packet should decode");
    sync.handle_packet(world, &decoded, tick);
}

fn player_sync_packet(
    player_id: u32,
    route: u8,
    sex: RoleSex,
    figure: u8,
    level: u8,
    stats: [u16; 5],
    anti_addiction: AntiAddictionState,
) -> ServerPacket {
    let state_flags = if sex == RoleSex::Male { 0x0001 } else { 0x0000 };
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: u8::from(sex),
        figure,
        level,
        camp: route,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 0,
        exp_high: 0,
        stat_15: stats[0],
        stat_17: stats[1],
        stat_19: stats[2],
        stat_1b: stats[3],
        stat_1d: stats[4],
        field_1f: 100,
        life: 100,
        field_27: 100,
        mana: 100,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "TestHero".to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction,
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    }))
}

fn other_player_spawn_packet(id: u32, route: u8) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: 128,
            mps_y: 128,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 0,
        kind: 5,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_byte: 0,
        camp: route,
        name: "OtherPlayer".to_string(),
        ..Default::default()
    }))
}

const POS: PackedNpcPosition = PackedNpcPosition {
    mps_x: 128,
    mps_y: 128,
    life_percent: 100,
    dir: 0,
    flag_bit30: false,
};

#[test]
fn route_survives_0x25_and_0x6d_camp_overwrites() {
    let (mut world, mut sync) = setup_world();
    deliver_encoded(
        &mut world,
        &mut sync,
        player_sync_packet(
            1001,
            11,
            RoleSex::Male,
            1,
            42,
            [0; 5],
            AntiAddictionState::default(),
        ),
        1,
    );
    let key = world.local_player.expect("local player");
    assert_eq!(world.local_equip_context().unwrap().route, 11);
    let pos = ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
        id: 1001,
        position: POS,
        flags1: 0x1010,
        flags2: 0,
    });
    deliver_encoded(&mut world, &mut sync, pos, 2);
    assert_eq!(
        (
            world.get(key).unwrap().camp,
            world.local_equip_context().unwrap().route
        ),
        (0, 11)
    );
    let flags = NpcMinFlags {
        value3: 3,
        ..NpcMinFlags::default()
    };
    let min = ServerPacket::NpcMinSync(S2cNpcMinSync {
        id: 1001,
        life_percent: 100,
        dir: 0,
        flags,
    });
    deliver_encoded(&mut world, &mut sync, min, 3);
    assert_eq!(
        (
            world.get(key).unwrap().camp,
            world.local_equip_context().unwrap().route
        ),
        (3, 11)
    );
}

#[test]
fn npc_normal_sync_plus_0x42_sets_route() {
    let (mut world, mut sync) = setup_world();
    deliver_encoded(
        &mut world,
        &mut sync,
        other_player_spawn_packet(2002, 14),
        1,
    );
    let key = world.get_by_dw_id(2002).expect("spawned");
    assert_eq!(world.get(key).unwrap().route, 14);
}

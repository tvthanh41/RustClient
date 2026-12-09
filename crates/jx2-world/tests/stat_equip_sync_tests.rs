use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcTagValueSync,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{split_s2c_tcp_frame, ProtocolDispatcher, S2cItemSessionReset, ServerPacket};
use jx2_world::{
    CombatAttrSync, LocalEquipContext, LocalStatAllocationState, NpcDoing, NpcTemplateTable,
    RegionCoord, WorldState, WorldSyncHandler,
};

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

fn other_player_spawn_packet(id: u32) -> ServerPacket {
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
        camp: 2,
        name: "OtherPlayer".to_string(),
        ..Default::default()
    }))
}

#[test]
fn projections_are_none_before_player_normal_sync_and_populate_after() {
    let (mut world, mut sync) = setup_world();

    assert_eq!(world.local_equip_context(), None);
    assert_eq!(world.local_stat_allocation_state(), None);

    let fatigue = AntiAddictionState {
        kind: 1,
        value_lo: 3600,
        value_hi: 0,
    };
    deliver_encoded(
        &mut world,
        &mut sync,
        player_sync_packet(
            1001,
            18,
            RoleSex::Female,
            2,
            75,
            [25, 30, 35, 40, 45],
            fatigue,
        ),
        1,
    );

    assert_eq!(
        world.local_equip_context(),
        Some(LocalEquipContext {
            level: 75,
            reborn_count: None,
            equip_level_reduction: 0,
            sex: u8::from(RoleSex::Female),
            figure: 2,
            route: 18,
            allowed_weapon_mask: 0,
            pk_mode: Some(0),
            slot_lock_mask: None,
            faction_reputation: None,
            task_6b3_state: None,
            costume_appearance_valid: None,
        })
    );
    assert_eq!(
        world.local_stat_allocation_state(),
        Some(LocalStatAllocationState {
            confirmed_remain_points: Some(0),
            confirmed_base_stats: [25, 30, 35, 40, 45],
            effective_stats: [25, 30, 35, 40, 45],
            anti_addiction: fatigue,
            external_injury: 0,
            internal_injury: 0,
            reborn_stat_cap: None,
            doing: NpcDoing::Stand,
        })
    );
}

#[test]
fn tag_value_sync_updates_base_effective_and_equip_modifiers_independently() {
    let (mut world, mut sync) = setup_world();
    deliver_encoded(
        &mut world,
        &mut sync,
        player_sync_packet(
            1001,
            2,
            RoleSex::Male,
            1,
            80,
            [20, 20, 20, 20, 20],
            AntiAddictionState::default(),
        ),
        1,
    );
    deliver_encoded(&mut world, &mut sync, other_player_spawn_packet(2002), 2);

    // Tag 0x1a for a non-local NPC ID must NOT affect local unspent_stat_points.
    deliver_encoded(
        &mut world,
        &mut sync,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 2002,
            pairs: vec![(0x1a, 99)],
        }),
        3,
    );
    assert_eq!(
        world
            .local_stat_allocation_state()
            .unwrap()
            .confirmed_remain_points,
        Some(0)
    );

    // Local S2C 0x34 updates 0x1a, 0x2f..=0x33, 0x34..=0x38, 0x48, and 0x4f.
    deliver_encoded(
        &mut world,
        &mut sync,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![
                (0x1a, 15),
                (0x2f, 22),
                (0x30, 24),
                (0x31, 26),
                (0x32, 28),
                (0x33, 30),
                (0x34, 42),
                (0x35, 44),
                (0x36, 46),
                (0x37, 48),
                (0x38, 50),
                (0x48, 0x0005),
                (0x4f, 5),
            ],
        }),
        4,
    );

    let equip_ctx = world.local_equip_context().unwrap();
    assert_eq!(equip_ctx.allowed_weapon_mask, 0x0005);
    assert_eq!(equip_ctx.equip_level_reduction, 5);

    let stat_state = world.local_stat_allocation_state().unwrap();
    assert_eq!(stat_state.confirmed_remain_points, Some(15));
    assert_eq!(stat_state.confirmed_base_stats, [22, 24, 26, 28, 30]);
    assert_eq!(stat_state.effective_stats, [42, 44, 46, 48, 50]);

    // ItemSessionReset clears stat_sync cleanly.
    deliver_encoded(
        &mut world,
        &mut sync,
        ServerPacket::ItemSessionReset(S2cItemSessionReset { raw_value: 0 }),
        5,
    );
    let reset_equip = world.local_equip_context().unwrap();
    assert_eq!(reset_equip.allowed_weapon_mask, 0);
    assert_eq!(reset_equip.equip_level_reduction, 0);

    let reset_stats = world.local_stat_allocation_state().unwrap();
    assert_eq!(reset_stats.confirmed_remain_points, None);
    assert_eq!(reset_stats.confirmed_base_stats, [0; 5]);
    assert_eq!(reset_stats.effective_stats, [0; 5]);
}

const ENTER_WORLD_FRAME1: &[u8] =
    include_bytes!("../../jx2-protocol/tests/fixtures/enter_world_frame1.bin");
const ENTER_WORLD_FRAME2: &[u8] =
    include_bytes!("../../jx2-protocol/tests/fixtures/enter_world_frame2.bin");
const ENTER_WORLD_FRAME3: &[u8] =
    include_bytes!("../../jx2-protocol/tests/fixtures/enter_world_frame3.bin");

#[test]
fn enter_world_frame_populates_combat_tags() {
    let (mut world, mut sync) = setup_world();
    let mut dispatcher = ProtocolDispatcher::new();

    for (tick_base, frame) in [ENTER_WORLD_FRAME1, ENTER_WORLD_FRAME2, ENTER_WORLD_FRAME3]
        .into_iter()
        .enumerate()
    {
        let split = split_s2c_tcp_frame(frame);
        assert_eq!(split.error, None);
        for (i, raw) in split.packets.iter().enumerate() {
            if let Ok(pkt) = dispatcher.decode_s2c(raw) {
                sync.handle_packet(&mut world, &pkt, (tick_base as u64) * 100 + i as u64);
            }
        }
    }

    let local_key = world.local_player.expect("local_player should be spawned");
    let entity = world.get(local_key).expect("local entity should exist");
    assert_eq!(entity.stat_sync.combat_attrs.attack_speed, 100);
    assert_eq!(entity.stat_sync.combat_attrs.walk_speed_attr, Some(5));
    assert_eq!(entity.stat_sync.combat_attrs.run_speed_attr, Some(14));
    assert_eq!(entity.stat_sync.combat_attrs.fatal_strike, 1);
    assert_eq!(entity.stat_sync.unspent_stat_points, Some(0));
}

#[test]
fn synthetic_tags_decode_all_arms() {
    let (mut world, mut sync) = setup_world();
    deliver_encoded(
        &mut world,
        &mut sync,
        player_sync_packet(
            1001,
            2,
            RoleSex::Male,
            1,
            80,
            [20, 20, 20, 20, 20],
            AntiAddictionState::default(),
        ),
        1,
    );

    deliver_encoded(
        &mut world,
        &mut sync,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![
                (0x1f, 125),
                (0x2c, 0x1007),
                (0x3b, 42),
                (0x3c, 0x0300),
                (0x3d, 0x0a14),
                (0x3e, 33),
                (0x3f, 1),
                (0x42, 110),
                (0x72, 11),
                (0x73, 21),
                (0x74, 12),
                (0x75, 22),
                (0x76, 13),
                (0x77, 23),
                (0x78, 14),
                (0x79, 24),
                (0x7a, 15),
                (0x7b, 25),
                (0x82, 5),
                (0x83, 15),
                (0x84, 6),
                (0x85, 16),
                (0x86, 7),
                (0x87, 8),
                (0x89, 9),
                (0x8a, 10),
            ],
        }),
        2,
    );

    let local_key = world.local_player.unwrap();
    let entity = world.get(local_key).unwrap();
    assert_eq!(entity.walk_speed, 7);
    assert_eq!(entity.run_speed, 16);
    assert_eq!(
        entity.stat_sync.combat_attrs,
        CombatAttrSync {
            fixed_damage: 42,
            outer_def_pct: 10,
            outer_def_flat: 33,
            inner_def_pct: 20,
            inner_def_flat: 1,
            fatal_strike: 3,
            crit_rate: 5,
            crit_def: 6,
            crit_dmg_bonus: 15,
            crit_dmg_red: 16,
            armor_pierce: 9,
            dmg_negation: 10,
            cast_speed: 110,
            attack_speed: 125,
            dodge_bonus: 7,
            accuracy_bonus: 8,
            element_attack: [11, 12, 13, 14, 15],
            element_defend: [21, 22, 23, 24, 25],
            walk_speed_attr: Some(7),
            run_speed_attr: Some(16),
        }
    );
}

#[test]
fn exp_tags_compose_64_bit_value() {
    let (mut world, mut sync) = setup_world();
    deliver_encoded(
        &mut world,
        &mut sync,
        player_sync_packet(
            1001,
            2,
            RoleSex::Male,
            1,
            80,
            [20, 20, 20, 20, 20],
            AntiAddictionState::default(),
        ),
        1,
    );

    deliver_encoded(
        &mut world,
        &mut sync,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![(0x0a, 0x0001), (0x0e, 0x0002), (0x0f, 0x0003)],
        }),
        2,
    );

    let local_key = world.local_player.unwrap();
    assert_eq!(
        world
            .get(local_key)
            .unwrap()
            .player_normal_sync_mirror
            .experience,
        (1u64 << 32) | (2u64 << 16) | 3u64
    );

    deliver_encoded(
        &mut world,
        &mut sync,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![(0x0a, 0xffff)],
        }),
        3,
    );

    assert_eq!(
        world
            .get(local_key)
            .unwrap()
            .player_normal_sync_mirror
            .experience,
        (0xffff_ffffu64 << 32) | (2u64 << 16) | 3u64
    );
}

#[test]
fn unspent_points_default_to_zero_after_player_sync() {
    let (mut world, mut sync) = setup_world();
    let pkt = || {
        player_sync_packet(
            1001,
            2,
            RoleSex::Male,
            1,
            80,
            [20, 20, 20, 20, 20],
            AntiAddictionState::default(),
        )
    };

    deliver_encoded(&mut world, &mut sync, pkt(), 1);
    assert_eq!(
        world
            .local_stat_allocation_state()
            .unwrap()
            .confirmed_remain_points,
        Some(0)
    );

    deliver_encoded(
        &mut world,
        &mut sync,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![(0x1a, 7)],
        }),
        2,
    );
    assert_eq!(
        world
            .local_stat_allocation_state()
            .unwrap()
            .confirmed_remain_points,
        Some(7)
    );

    // Subsequent S2C 0x23 preserves already-synced unspent_stat_points.
    deliver_encoded(&mut world, &mut sync, pkt(), 3);
    assert_eq!(
        world
            .local_stat_allocation_state()
            .unwrap()
            .confirmed_remain_points,
        Some(7)
    );

    // After ItemSessionReset clears it to None, S2C 0x23 restores Some(0).
    deliver_encoded(
        &mut world,
        &mut sync,
        ServerPacket::ItemSessionReset(S2cItemSessionReset { raw_value: 0 }),
        4,
    );
    assert_eq!(
        world
            .local_stat_allocation_state()
            .unwrap()
            .confirmed_remain_points,
        None
    );

    deliver_encoded(&mut world, &mut sync, pkt(), 5);
    assert_eq!(
        world
            .local_stat_allocation_state()
            .unwrap()
            .confirmed_remain_points,
        Some(0)
    );
}

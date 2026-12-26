//! End-to-end network synchronization tests: `jx2-protocol` wire codec ->
//! `WorldSyncHandler` -> `WorldState`/`KSubWorld`.

use jx2_protocol::npc::{
    C2sNpcRequest, NpcCommandKind, NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition,
    S2cNpcCommandSync, S2cNpcDeathSync, S2cNpcMedSync, S2cNpcMinSync, S2cNpcNormalSync,
    S2cNpcPosMinSync, S2cNpcRemoveSync, S2cNpcSecondarySync, S2cNpcSyncWithoutPos, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ClientPacket, ProtocolDispatcher, ServerPacket};
use jx2_world::{
    CharmState, FiveElementSeries, LocalPlayerEffectState, NpcDoing, NpcKind, NpcTemplate,
    NpcTemplateTable, RegionCoord, SkillDef, WorldState, WorldSyncHandler,
    DEATH_PRESERVED_STATUS_ID_RANGE,
};

fn test_templates() -> NpcTemplateTable {
    let mut table = NpcTemplateTable::empty();
    table.player_walk_speed = 8;
    table.player_run_speed = 16;
    table.insert(NpcTemplate {
        template_id: 4,
        name: "Cọc gỗ".to_string(),
        kind: NpcKind::MonsterLow,
        series_def: FiveElementSeries::Metal,
        series_atk: FiveElementSeries::Metal,
        life_max: 120,
        walk_speed: 6,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "木人桩".to_string(),
        replace_res: String::new(),
    });
    table
}

fn test_world() -> WorldState {
    let mut world = WorldState::new(test_templates());
    world.sync_world(0, RegionCoord::new(0, 0).region_id(), 0);
    world
}

/// Encodes a typed packet to its wire frame, decodes it again through the dispatcher and
/// applies it. This keeps the test at the protocol <-> world assembly seam.
fn deliver(
    world: &mut WorldState,
    handler: &mut WorldSyncHandler,
    packet: ServerPacket,
    tick: u64,
) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(&packet)
        .expect("packet should encode");
    let decoded = dispatcher.decode_s2c(&bytes).expect("packet should decode");
    handler.handle_packet(world, &decoded, tick);
}

fn mps_of(world: &WorldState, id: u32) -> (i32, i32) {
    let key = world.get_by_dw_id(id).expect("entity should exist");
    let mps = world.get(key).expect("entity should exist").mps_pos();
    (mps.x, mps.y)
}

/// Builds a `0x24` spawn frame with one parameter per verified wire field.
#[allow(clippy::too_many_arguments)]
fn npc_spawn(
    id: u32,
    setting_idx: u32,
    mps_x: u32,
    mps_y: u32,
    name: &str,
    kind: u8,
    series: i8,
    life_percent: u8,
    dir: u8,
    state_byte: u8,
) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x,
            mps_y,
            life_percent,
            dir,
            flag_bit30: false,
        },
        npc_setting_idx: setting_idx,
        kind,
        series,
        equipment: NpcNormalEquipRaw {
            slots_19_21: [1, 2, 3, 4, 5],
            packed_23: 0x1234,
            param_25: 7,
            equip_byte_27: 9,
            equip_word_28: 11,
            equip_word_2a: 13,
            equip_word_2c: 15,
            extra_slots: [21, 22, 23, 24, 25, 26],
        },
        state_byte,
        camp: 5,
        name: name.to_string(),
        title: "Hiệp khách".to_string(),
        tong_name: "Tông môn".to_string(),
        tong_title: "Trưởng lão".to_string(),
        stall_name: "Sạp".to_string(),
        ..Default::default()
    }))
}

fn pos_min(
    id: u32,
    mps_x: u32,
    mps_y: u32,
    life_percent: u8,
    dir: u8,
    flags1: u16,
) -> ServerPacket {
    ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
        id,
        position: PackedNpcPosition {
            mps_x,
            mps_y,
            life_percent,
            dir,
            flag_bit30: false,
        },
        flags1,
        flags2: 0,
    })
}

#[allow(clippy::too_many_arguments)]
fn pos_min_full(
    id: u32,
    mps_x: u32,
    mps_y: u32,
    life_percent: u8,
    dir: u8,
    flags1: u16,
    flags2: u16,
    flag_bit30: bool,
) -> ServerPacket {
    ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
        id,
        position: PackedNpcPosition {
            mps_x,
            mps_y,
            life_percent,
            dir,
            flag_bit30,
        },
        flags1,
        flags2,
    })
}

fn min_sync(id: u32, life_percent: u8, dir: u8, flags: NpcMinFlags) -> ServerPacket {
    ServerPacket::NpcMinSync(S2cNpcMinSync {
        id,
        life_percent,
        dir,
        flags,
    })
}

/// Builds a `0x23` frame. `sex`/`figure` are the raw wire bytes (`1`/`2` = male/female
/// sex, `0..3` = body figure); no series exists on `0x23`. `state_flags` bit `0x1`
/// matches the fixture sex (male fixtures set it) so the `+0x3d` sex overwrite
/// (`Task-11-05-13`) agrees with the `+0x07` byte unless a test overrides it.
fn player_sync(id: u32, name: &str) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: id,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 42,
        camp: 2,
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
        mana: 0,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags: 0x0001, // male bit matches the `RoleSex::Male` fixture sex
        bag_silver: 0,
        storage_silver: 0,
        tong_name: "Tông".to_string(),
        tong_title: "Đệ tử".to_string(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: "Sạp".to_string(),
        name: name.to_string(),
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

fn command(
    id: u32,
    cmd_kind: NpcCommandKind,
    x: i32,
    y: i32,
    z: i32,
    extra: Option<(i32, i32)>,
) -> ServerPacket {
    ServerPacket::NpcCommandSync(S2cNpcCommandSync {
        npc_id: id,
        cmd_kind,
        param_x: x,
        param_y: y,
        param_z: z,
        extra: 0,
        skill_params: extra,
    })
}

fn set_doing(world: &mut WorldState, id: u32, doing: NpcDoing) {
    let key = world.get_by_dw_id(id).expect("entity should exist");
    let entity = world.get_mut(key).expect("entity should exist");
    entity.doing = doing;
    entity.target_mps = None;
    entity.cur_frame = 0;
    entity.total_frames = 0;
}

#[test]
fn player_normal_sync_initializes_custom_camp_and_preserves_received_value() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();
    deliver(&mut world, &mut handler, player_sync(33, "CustomCamp"), 0);
    let key = world.local_player.expect("local player spawned");
    assert_eq!(world.get(key).unwrap().custom_camp, Some(0));

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcCustomCampSync(jx2_protocol::npc::S2cNpcCustomCampSync {
            id: 33,
            custom_camp: 777,
        }),
        1,
    );
    assert_eq!(world.get(key).unwrap().custom_camp, Some(777));

    // A repeated 0x23 updates the existing entity; it does not run base construction.
    deliver(&mut world, &mut handler, player_sync(33, "CustomCamp"), 2);
    assert_eq!(world.local_player, Some(key));
    assert_eq!(world.get(key).unwrap().custom_camp, Some(777));
}

#[test]
fn player_normal_sync_maps_absolute_life_to_percent() {
    let packet = match player_sync(33, "Life") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.field_1f = 200;
            inner.life = 50;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();
    deliver(&mut world, &mut handler, packet, 0);
    assert_eq!(
        world.get(world.local_player.unwrap()).unwrap().life_percent,
        25
    );
}

/// AC-3: `on_player_normal_sync` stores the raw `sex`/`figure` bytes and the `level`
/// byte (as `u16`) on the local entity, including through the duplicate-packet update
/// path. The `0x24`-spawned remote-entity bind path is exercised separately by
/// `player_normal_sync_duplicate_updates_position`; this test covers the spawn and
/// in-place update paths.
#[test]
fn player_normal_sync_maps_sex_figure_level() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    // Fresh spawn: wire sex 2 (female), figure 3, level 240. The `+0x3d` sex bit
    // is cleared to match, so the state-flags overwrite agrees with `+0x07`.
    let packet = match player_sync(60, "Heroine") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.sex = 2;
            inner.state_flags = 0x0000;
            inner.figure = 3;
            inner.level = 240;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 0);
    let key = world.local_player.expect("0x23 must bind the local player");
    let entity = world.get(key).unwrap();
    assert_eq!(entity.sex, 2);
    assert_eq!(entity.figure, 3);
    assert_eq!(
        entity.level, 240,
        "raw u8 stored unsigned (deliberate deviation: client sign-extends +0x09 into a word, supported range 0..=99)"
    );
    assert_eq!(entity.camp, 2);
    assert_eq!(entity.kind, NpcKind::Player);

    // Duplicate packet updates the same entity (no duplicate spawn) with new values.
    // The helper default already sets the male `+0x3d` bit, matching `sex = 1`.
    let update = match player_sync(60, "Heroine") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.sex = 1;
            inner.figure = 0;
            inner.level = 241;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, update, 1);
    assert_eq!(world.entity_count(), 1, "0x23 must never spawn a duplicate");
    let entity = world.get(key).unwrap();
    assert_eq!(entity.sex, 1);
    assert_eq!(entity.figure, 0);
    assert_eq!(entity.level, 241);
    assert_eq!(handler.stats.spawned, 1);
    assert_eq!(handler.stats.updated, 1);
}

/// AC-1 (`Task-11-05-04`): a fresh `0x23` with both `map_x >= 0 && map_y >= 0` places
/// the local player at exactly `(map_x, map_y)` in MPS space. The binary applies the
/// `+0x35/+0x39` pair through `FUN_0050f6f0` -> `FUN_0050f2e0` when both are
/// non-negative (`VA 0x004e2e70..0x004e2eb1`); the previous Rust handler ignored them
/// and the entity stayed at region `(0,0)` / cell `(0,0)` until the first `0x25`.
#[test]
fn player_normal_sync_applies_positive_map_position() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();

    let packet = match player_sync(80, "Login") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.map_x = 0x10000; // region rx 128 (`>> 9`), cell 0
            inner.map_y = 0x20000; // region ry 128 (`>> 10`), cell 0
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 0);

    let key = world.local_player.expect("0x23 must bind the local player");
    let entity = world.get(key).expect("entity should exist");
    assert_eq!(
        mps_of(&world, 80),
        (0x10000, 0x20000),
        "0x23 must position the local player at the login MPS coordinate"
    );
    assert_eq!(
        (entity.spatial.region.rx, entity.spatial.region.ry),
        (128, 128),
        "MPS -> region must follow the canonical >> 9 / >> 10 conversion"
    );
    assert!(
        entity.region_slot.is_some(),
        "the local-player recenter must have linked the entity into its region"
    );
    // A duplicate `0x23` repositions the same entity (AC-3) without a second spawn.
    let update = match player_sync(80, "Login") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.map_x = 0x10040; // +64 px: same region, cell x +2
            inner.map_y = 0x20040; // +64 px: same region, cell y +2
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, update, 1);
    assert_eq!(world.entity_count(), 1, "0x23 must never spawn a duplicate");
    assert_eq!(mps_of(&world, 80), (0x10040, 0x20040));
    let entity = world.get(key).unwrap();
    assert_eq!(
        (entity.spatial.cell_x, entity.spatial.cell_y),
        (2, 2),
        "the sub-cell offset must survive the canonical conversion"
    );
    assert_eq!(handler.stats.spawned, 1);
    assert_eq!(handler.stats.updated, 1);
}

/// AC-2 (`Task-11-05-04`): a negative `map_x` or `map_y` leaves the entity at the
/// default coordinate without panicking — the client `jl`-skips the write when either
/// axis is negative (`VA 0x004e2e74`, `VA 0x004e2e7d`) and writes nothing.
#[test]
fn player_normal_sync_skips_negative_map_position() {
    for (x, y) in [(-1, 0x10000), (0x10000, -1), (-1, -1)] {
        let mut world = test_world();
        let mut handler = WorldSyncHandler::new();
        let packet = match player_sync(81, "Negative") {
            ServerPacket::PlayerNormalSync(inner) => {
                let mut inner = *inner;
                inner.map_x = x;
                inner.map_y = y;
                ServerPacket::PlayerNormalSync(Box::new(inner))
            }
            other => other,
        };
        deliver(&mut world, &mut handler, packet, 0);
        let key = world.local_player.expect("0x23 must bind the local player");
        let entity = world.get(key).expect("entity should exist");
        assert_eq!(
            (entity.spatial.region.rx, entity.spatial.region.ry),
            (0, 0),
            "negative axis must skip the position write"
        );
        assert_eq!((entity.spatial.cell_x, entity.spatial.cell_y), (0, 0));
        assert_eq!(
            mps_of(&world, 81),
            (0, 0),
            "entity stays at the default MPS coordinate"
        );
        assert_eq!(handler.stats.spawned, 1, "the entity itself still spawns");
    }
}

/// AC-3 (`Task-11-05-04`): a duplicate `0x23` updates the existing local player's
/// position without spawning a second entity — including through the
/// `0x24`-spawned-remote bind path.
#[test]
fn player_normal_sync_duplicate_updates_position() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();

    // The remote entity was spawned earlier by `0x24`; `0x23` must bind it (no
    // duplicate) and still apply the login position.
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(
            82,
            (4 << 16) | 1,
            0x30000,
            0x40000,
            "Bound",
            1,
            0,
            100,
            0,
            0,
        ),
        0,
    );
    let bound_key = world.get_by_dw_id(82).expect("0x24 entity should exist");
    assert_eq!(
        mps_of(&world, 82),
        (0x30000, 0x40000),
        "the 0x24 spawn position is authoritative before binding"
    );

    let packet = match player_sync(82, "Bound") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.map_x = 0x30100;
            inner.map_y = 0x40100;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 1);

    assert_eq!(world.entity_count(), 1, "0x23 must bind, not duplicate");
    assert_eq!(
        world.local_player,
        Some(bound_key),
        "the pre-existing entity becomes the local player"
    );
    assert_eq!(
        mps_of(&world, 82),
        (0x30100, 0x40100),
        "the bound entity takes the 0x23 login position"
    );
    assert_eq!(handler.stats.spawned, 1);
    assert_eq!(handler.stats.updated, 1);
}

/// AC-3 (continuation): after a non-negative `0x23` positions the local player, a
/// duplicate `0x23` with a negative axis must keep the previous position (the client
/// skips the write; it never resets to the default).
#[test]
fn player_normal_sync_negative_update_keeps_previous_position() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();

    let first = match player_sync(83, "Keep") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.map_x = 0x18000;
            inner.map_y = 0x28000;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, first, 0);
    assert_eq!(mps_of(&world, 83), (0x18000, 0x28000));

    let second = match player_sync(83, "Keep") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.map_x = -1;
            inner.map_y = -1;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, second, 1);
    assert_eq!(world.entity_count(), 1);
    assert_eq!(
        mps_of(&world, 83),
        (0x18000, 0x28000),
        "a negative-axis update must not move the entity back to (0,0)"
    );
}
#[test]
fn player_normal_sync_does_not_fabricate_series() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    // `0x23`-only spawn: series must stay Unknown, never derived from any byte.
    deliver(&mut world, &mut handler, player_sync(61, "NoSeries"), 0);
    let entity = world
        .get(world.local_player.unwrap())
        .expect("local player must exist");
    assert_eq!(
        entity.series,
        FiveElementSeries::Unknown,
        "0x23 must not fabricate a five-element series"
    );

    // A `0x24` packet can still set the series (U-4 ownership).
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(61, (4 << 16) | 1, 512, 512, "NoSeries", 5, 3, 100, 0, 0),
        1,
    );
    let entity = world.get(world.get_by_dw_id(61).unwrap()).unwrap();
    assert_eq!(entity.series, FiveElementSeries::Fire);

    // A following `0x23` update leaves the `0x24`-provided series untouched.
    deliver(&mut world, &mut handler, player_sync(61, "NoSeries"), 2);
    let entity = world.get(world.get_by_dw_id(61).unwrap()).unwrap();
    assert_eq!(
        entity.series,
        FiveElementSeries::Fire,
        "0x23 update must not touch series"
    );
}

/// Anomalous `+0x07` sex bytes do not reject the spawn: the raw byte is assigned
/// first (`entity.sex = p.sex`, still surfaced through the `from_wire` debug log),
/// then the `+0x3d` bit `0x1` overwrites it last-write-wins (`Task-11-05-13`).
/// Here the helper's male bit wins over the anomalous raw `7`, so the entity ends
/// male while `from_wire(7)` stays `None` (the raw byte was never a wire value).
/// The raw assignment is **not observable at this seam** after the overwrite; this
/// test proves the overwrite and the anomalous byte, not the intermediate value
/// (`player_normal_sync_state_flags_sex_overrides` proves the ordering).
#[test]
fn player_normal_sync_keeps_anomalous_sex_raw() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    let packet = match player_sync(62, "Odd") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.sex = 7; // not a wire value; helper keeps the male state-flags bit
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 0);
    let entity = world
        .get(world.local_player.unwrap())
        .expect("anomalous sex must not reject the spawn");
    assert_eq!(
        entity.sex, 1,
        "+0x3d bit 0x1 (male) overwrites the anomalous +0x07 byte"
    );
    assert_eq!(
        RoleSex::from_wire(7),
        None,
        "the raw +0x07 byte was anomalous"
    );
}

/// AC-1/AC-2 (Task-11-05-08 F1): the anomaly counter fires once per `0x23` packet —
/// on the fresh spawn and on a later update — without spawning a duplicate.
///
/// NOTE (Task-11-05-13 interaction): `+0x3d` bit `0x1` always rewrites `entity.sex`
/// last-write-wins, so `entity.sex == 7` is *not* observable after the full handler.
/// The spawn is "kept" in the sense that the local player binds, `entity_count() == 1`,
/// and the counter increments. `state_flags = 0` clears bit `0x1`, so the cleared-bit
/// female (`2`) overwrite is expected here.
#[test]
fn player_normal_sync_counts_anomalous_sex_on_spawn_and_update() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    // Fresh spawn with an anomalous +0x07 byte.
    let spawn = match player_sync(63, "Anomaly") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.sex = 7;
            inner.state_flags = 0x0000; // cleared male bit -> female overwrite
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, spawn, 0);
    assert_eq!(
        handler.stats.anomalous_sex, 1,
        "spawn packet must count once"
    );
    assert_eq!(world.entity_count(), 1, "anomalous spawn must be kept");
    let key = world.local_player.expect("0x23 must bind the local player");
    assert_eq!(
        world.get(key).unwrap().sex,
        2,
        "cleared +0x3d bit 0x1 overwrites the anomalous +0x07 byte with female"
    );

    // Duplicate update with the same anomalous byte counts again, no duplicate.
    let update = match player_sync(63, "Anomaly") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.sex = 7;
            inner.state_flags = 0x0000;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, update, 1);
    assert_eq!(
        handler.stats.anomalous_sex, 2,
        "update packet must count again"
    );
    assert_eq!(world.entity_count(), 1, "0x23 must never spawn a duplicate");

    // Valid and zero bytes never increment.
    for (sex, flags) in [(1, 0x0001), (2, 0x0000), (0, 0x0000)] {
        let packet = match player_sync(63, "Anomaly") {
            ServerPacket::PlayerNormalSync(inner) => {
                let mut inner = *inner;
                inner.sex = sex;
                inner.state_flags = flags;
                ServerPacket::PlayerNormalSync(Box::new(inner))
            }
            other => other,
        };
        deliver(&mut world, &mut handler, packet, 2);
    }
    assert_eq!(
        handler.stats.anomalous_sex, 2,
        "valid 1/2 and zero 0 must never increment the counter"
    );
}

/// AC-2 (Task-11-05-13): a `0x23` with every `+0x3d` bit set applies all 13 entity
/// flags through the single shared helper (`FUN_0050ab70`), overwrites the sex
/// byte from bit `0x1`, and captures the `0x1000` render bit — on a fresh spawn.
#[test]
fn player_normal_sync_applies_state_flags() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    let packet = match player_sync(67, "Stateful") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.state_flags = 0x7FFF; // all 15 one-hot bits set
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 0);

    let entity = world.get(world.local_player.unwrap()).unwrap();
    assert_eq!(
        entity.entity_flags,
        0x4 | 0x100
            | 0x2
            | 0x2000
            | 0x800
            | 0x4000
            | 0x20
            | 0x8
            | 0x40
            | 0x200000
            | 0x800000
            | 0x8000
            | 0x20000000,
        "every +0x3d bit must set its KNpc+0x3598 entity flag"
    );
    assert_eq!(
        entity.sex, 1,
        "bit 0x1 set must leave the male fixture sex in place"
    );
    assert!(
        entity.hidden_by_state_flag,
        "bit 0x1000 must capture the KNpc+0x3a18 render bit"
    );
}

/// AC-2 (Task-11-05-13): cleared `+0x3d` bits clear the entity flags on a duplicate
/// `0x23` — `FUN_0049bc70(mask, value)` is boolean, so the helper must set *and*
/// clear on the update path too.
#[test]
fn player_normal_sync_clears_state_flags() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    let packet = match player_sync(68, "Flicker") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.state_flags = 0x7FFF;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 0);
    let key = world.local_player.expect("0x23 must bind the local player");
    assert_ne!(
        world.get(key).unwrap().entity_flags,
        0,
        "all-bits spawn must set flags first"
    );

    let update = match player_sync(68, "Flicker") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.state_flags = 0x0000; // every bit cleared
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, update, 1);
    let entity = world.get(key).unwrap();
    assert_eq!(
        entity.entity_flags, 0,
        "cleared +0x3d bits must clear every entity flag"
    );
    assert_eq!(entity.sex, 2, "cleared bit 0x1 must flip the entity female");
    assert!(
        !entity.hidden_by_state_flag,
        "cleared bit 0x1000 must release the render bit"
    );
}

/// AC-3 (Task-11-05-13): when `+0x07` and `+0x3d` bit `0x1` disagree, the bit wins —
/// the client's `FUN_0050ab70` store runs after the `+0x07` copy (last write wins).
#[test]
fn player_normal_sync_state_flags_sex_overrides() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    // Female `+0x07` with the male bit set → male wins.
    let packet = match player_sync(69, "Dispute") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.sex = 2;
            inner.state_flags = 0x0001;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 0);
    let key = world.local_player.expect("0x23 must bind the local player");
    assert_eq!(
        world.get(key).unwrap().sex,
        1,
        "male +0x3d bit must override a female +0x07 byte"
    );

    // Male `+0x07` with the bit cleared → female wins on the update path.
    let update = match player_sync(69, "Dispute") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.sex = 1;
            inner.state_flags = 0x0000;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, update, 1);
    assert_eq!(
        world.get(key).unwrap().sex,
        2,
        "cleared +0x3d bit must override a male +0x07 byte"
    );
}

/// AC-1/AC-2 (Task-11-05-03): a `0x23`-only spawn stores the stall name (`+0x8c`,
/// `KNpc+0x1ec`) and the secondary name (`+0xcc`, `KNpc+0x2ac`) on the entity, leaves
/// `title` empty (`0x23` carries no title — the client never writes one from this
/// handler) and never writes the stall text into `title`. A duplicate `0x23` replaces
/// the strings.
#[test]
fn player_normal_sync_string_slots() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    // Fresh spawn: stall_name and secondary_name come from `+0x8c`/`+0xcc`.
    let packet = match player_sync(70, "Pháp Sư") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.stall_name = "Sạp Bán Đạn".to_string();
            inner.secondary_name = "Biệt Danh".to_string();
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 0);
    let key = world.local_player.expect("0x23 must bind the local player");
    let entity = world.get(key).unwrap();
    assert_eq!(entity.stall_name, "Sạp Bán Đạn");
    assert_eq!(entity.secondary_name, "Biệt Danh");
    assert_eq!(entity.name, "Pháp Sư");
    assert_eq!(
        entity.title, "",
        "0x23 carries no title: a 0x23-only spawn must leave it empty"
    );

    // Duplicate `0x23` replaces the strings (requirement 6).
    let update = match player_sync(70, "Pháp Sư") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.stall_name = "Sạp Mới".to_string();
            inner.secondary_name = "Danh Phụ".to_string();
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, update, 1);
    let entity = world.get(key).unwrap();
    assert_eq!(entity.stall_name, "Sạp Mới");
    assert_eq!(entity.secondary_name, "Danh Phụ");
    assert_eq!(entity.title, "", "a 0x23 update must never fill title");
}

/// AC-2 (Task-11-05-03): a title set by `0x24` `+0x10b` survives later `0x23` updates —
/// `apply_player_fields` must not touch `entity.title` — while the stall/secondary names
/// are refreshed from the `0x23` slots.
#[test]
fn player_normal_sync_keeps_title_from_0x24() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    // The remote entity first arrives through `0x24`, which owns the title slot.
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(71, (4 << 16) | 10, 512, 512, "Hiệp Sĩ", 5, 1, 100, 0, 0),
        0,
    );
    let key = world.get_by_dw_id(71).expect("0x24 must spawn the entity");
    assert_eq!(world.get(key).unwrap().title, "Hiệp khách");

    // A following `0x23` binds it as the local player and refreshes the stall /
    // secondary strings but must NOT overwrite the `0x24` title.
    let packet = match player_sync(71, "Hiệp Sĩ") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.stall_name = "Sạp 0x23".to_string();
            inner.secondary_name = "Phụ 0x23".to_string();
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 1);
    let entity = world.get(key).unwrap();
    assert_eq!(
        entity.title, "Hiệp khách",
        "0x23 must preserve the 0x24 title"
    );
    assert_eq!(
        entity.stall_name, "Sạp 0x23",
        "0x23 +0x8c fills the stall name"
    );
    assert_eq!(
        entity.secondary_name, "Phụ 0x23",
        "0x23 +0xcc fills the secondary name"
    );
    assert_eq!(entity.name, "Hiệp Sĩ");
    assert_eq!(world.local_player, Some(key));
}

/// AC-3 (Task-11-05-03): `apply_npc_normal` copies the decoded `0x24` `+0xcb`
/// secondary name into the same `WorldEntity.secondary_name` field that `0x23` `+0xcc`
/// fills — two producers, one field.
#[test]
fn npc_normal_sync_applies_secondary_name() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    let packet = match npc_spawn(72, (4 << 16) | 1, 256, 256, "Thợ Rèn", 1, 0, 100, 0, 0) {
        ServerPacket::NpcNormalSync(inner) => {
            let mut inner = *inner;
            inner.secondary_name = "Trọng Số Phụ".to_string();
            ServerPacket::NpcNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 0);
    let key = world.get_by_dw_id(72).expect("0x24 must spawn the entity");
    let entity = world.get(key).unwrap();
    assert_eq!(
        entity.secondary_name, "Trọng Số Phụ",
        "0x24 +0xcb fills the same KNpc+0x2ac slot as 0x23 +0xcc"
    );

    // The `0x24` duplicate-update path replaces the secondary name as well.
    let update = match npc_spawn(72, (4 << 16) | 1, 300, 300, "Thợ Rèn", 1, 0, 100, 0, 0) {
        ServerPacket::NpcNormalSync(inner) => {
            let mut inner = *inner;
            inner.secondary_name = "Phụ Mới".to_string();
            ServerPacket::NpcNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, update, 1);
    let entity = world.get(key).unwrap();
    assert_eq!(entity.secondary_name, "Phụ Mới");
}

/// AC-2 (Task-11-05-10): the `0x24` `+0x10b` title is copied only when the wire field is
/// non-empty (`VA 0x004e320e..0x004e3217` guard, `strncpy` at `VA 0x004e322f`), so a
/// duplicate `0x24` carrying a zeroed title must leave `entity.title` untouched, while a
/// non-empty title still replaces it. `0x23` never writes `title` (`Task-11-05-03`).
#[test]
fn npc_normal_sync_empty_title_preserves_existing_title() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    let with_title = |packet: ServerPacket, title: &str| match packet {
        ServerPacket::NpcNormalSync(inner) => {
            let mut inner = *inner;
            inner.title = title.to_string();
            ServerPacket::NpcNormalSync(Box::new(inner))
        }
        other => other,
    };

    // Spawn with a real title (`npc_spawn` defaults to "Hiệp khách").
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(73, (4 << 16) | 1, 128, 128, "Lãng Khách", 1, 0, 100, 0, 0),
        0,
    );
    let key = world.get_by_dw_id(73).expect("0x24 must spawn the entity");
    assert_eq!(world.get(key).unwrap().title, "Hiệp khách");

    // Duplicate `0x24` with a zeroed `+0x10b`: the client skips the copy entirely, so the
    // existing title must survive (this is the regression the unconditional copy caused).
    deliver(
        &mut world,
        &mut handler,
        with_title(
            npc_spawn(73, (4 << 16) | 1, 160, 160, "Lãng Khách", 1, 0, 100, 0, 0),
            "",
        ),
        1,
    );
    assert_eq!(
        world.get(key).unwrap().title,
        "Hiệp khách",
        "an empty 0x24 +0x10b must not clear the title"
    );

    // A non-empty title still replaces the previous value (`strncpy`).
    deliver(
        &mut world,
        &mut handler,
        with_title(
            npc_spawn(73, (4 << 16) | 1, 192, 192, "Lãng Khách", 1, 0, 100, 0, 0),
            "Tân Hiệp Khách",
        ),
        2,
    );
    assert_eq!(
        world.get(key).unwrap().title,
        "Tân Hiệp Khách",
        "a non-empty 0x24 +0x10b still replaces the title"
    );
}

/// AC-3: `on_player_normal_sync` copies the `0x23` tail into
/// `WorldEntity.player_normal_sync_mirror`, and the double-written stat pairs expose the
/// **last** value (the client writes `+0xfd` then `+0x101` into the same `KNpc+0x38d4`
/// slot and `+0x105` then `+0x109` into `KNpc+0x38d8`, so only the later write of each
/// pair is observable). The raw overwritten values stay in the protocol struct.
#[test]
fn player_normal_sync_copies_stat_tail() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    let packet = match player_sync(63, "Tail") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.stat_f9 = 0x0F9;
            inner.stat_fd = 0x0FD;
            inner.stat_101 = 0x101;
            inner.stat_105 = 0x105;
            inner.stat_109 = 0x109;
            inner.tong_name_id = 0x10D;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 0);

    let entity = world.get(world.local_player.unwrap()).unwrap();
    let mirror = &entity.player_normal_sync_mirror;
    assert_eq!(mirror.stat_f9, 0x0F9);
    // Net collapse: the later write of each double-written pair wins.
    assert_eq!(
        mirror.stat_d4, 0x101,
        "stat_d4 must be the last (+0x101) write"
    );
    assert_eq!(
        mirror.stat_d8, 0x109,
        "stat_d8 must be the last (+0x109) write"
    );
    assert_eq!(entity.tong_name_id, Some(0x10D));

    // A second `0x23` **replaces** the whole tail (never accumulates, requirement 7).
    let update = match player_sync(63, "Tail") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.stat_f9 = 1;
            inner.stat_101 = 2;
            inner.stat_109 = 3;
            inner.tong_name_id = 4;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, update, 1);
    let entity = world.get(world.local_player.unwrap()).unwrap();
    let mirror = &entity.player_normal_sync_mirror;
    assert_eq!(mirror.stat_f9, 1);
    assert_eq!(mirror.stat_d4, 2);
    assert_eq!(mirror.stat_d8, 3);
    assert_eq!(entity.tong_name_id, Some(4));
}

/// AC-5: the `+0x3f/+0x43` attribute payload dwords are stored raw in the mirror and are
/// **not** applied as life/mana/currency: `life_percent` still comes from `+0x23/+0x1f`
/// and the payloads stay byte-identical through the wire round-trip (U-1 unresolved).
#[test]
fn player_normal_sync_copies_attribute_payloads() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    let packet = match player_sync(64, "Attrs") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.field_1f = 400;
            inner.life = 100; // life_percent = 25 comes from +0x23/+0x1f, not +0x3f
            inner.bag_silver = 0x1234_5678;
            inner.storage_silver = 0x9ABC_DEF0u32 as i32;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 0);

    let entity = world.get(world.local_player.unwrap()).unwrap();
    let mirror = &entity.player_normal_sync_mirror;
    assert_eq!(mirror.attr_2_payload, 0x1234_5678);
    assert_eq!(mirror.attr_3_payload, 0x9ABC_DEF0);
    // The raw payloads were never applied as gameplay state.
    assert_eq!(entity.life_percent, 25, "life comes from +0x23/+0x1f only");
}

/// Requirement 6: the `+0xec` bits are **global** feature flags, not entity flags — the
/// raw word is mirrored verbatim and `WorldEntity.entity_flags` is untouched.
#[test]
fn player_normal_sync_copies_tail_flags() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    let packet = match player_sync(65, "Flags") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.feature_flags = 0xF7; // bits 0,1,2,4,5,6,7 — the seven client-consumed global booleans
            inner.player_word_ee = 0x5EE;
            // Zero the state-flags word so this test isolates `feature_flags`:
            // any entity flag would come from `+0xec`, never from `+0x3d`.
            inner.state_flags = 0x0000;
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 0);

    let entity = world.get(world.local_player.unwrap()).unwrap();
    assert_eq!(entity.player_normal_sync_mirror.feature_flags, 0xF7);
    assert_eq!(entity.player_normal_sync_mirror.player_word_ee, 0x5EE);
    assert_eq!(
        entity.entity_flags, 0,
        "global feature flags must never be OR-ed into entity_flags"
    );
}

/// AC-4: the `+0xf0..+0xf9` block is mirrored as an `AntiAddictionState` only — the entity
/// exposes no authoritative money field, so the currency consumer cannot read it as one.
#[test]
fn player_normal_sync_copies_anti_addiction() {
    let mut world = WorldState::new(test_templates());
    let mut handler = WorldSyncHandler::new();

    let packet = match player_sync(66, "Fatigue") {
        ServerPacket::PlayerNormalSync(inner) => {
            let mut inner = *inner;
            inner.anti_addiction = AntiAddictionState {
                kind: 2,
                value_lo: 777_777,
                value_hi: 888_888,
            };
            ServerPacket::PlayerNormalSync(Box::new(inner))
        }
        other => other,
    };
    deliver(&mut world, &mut handler, packet, 0);

    let mirror = &world
        .get(world.local_player.unwrap())
        .unwrap()
        .player_normal_sync_mirror;
    assert_eq!(
        mirror.anti_addiction,
        AntiAddictionState {
            kind: 2,
            value_lo: 777_777,
            value_hi: 888_888,
        }
    );
}

#[test]
fn syncworld_clears_entities_and_recenters_window() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(100, (4 << 16) | 1, 512, 1024, "A", 3, 0, 100, 0, 0),
        0,
    );
    assert_eq!(world.entity_count(), 1);

    let new_region = RegionCoord::new(3, 4);
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 2,
            region_id: new_region.region_id(),
            weather: 7,
            reserved: [0; 4],
        }),
        1,
    );

    assert_eq!(world.entity_count(), 0, "0x22 must drop stale map entities");
    assert!(world.local_player.is_none());
    assert_eq!(world.subworld.subworld_id, 2);
    assert_eq!(world.subworld.weather, 7);
    assert_eq!(world.subworld.center_region, Some(new_region));
    for coord in jx2_world::window_9_coords(new_region) {
        assert!(
            world.get_active_region(coord).is_some(),
            "region {coord:?} must be in the new 3x3 window"
        );
    }
}

#[test]
fn npc_normal_sync_spawns_from_setting_idx_and_applies_name() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();

    deliver(
        &mut world,
        &mut handler,
        npc_spawn(500, (4 << 16) | 9, 1024, 2048, "Cọc gỗ", 5, 1, 77, 12, 0),
        0,
    );

    let key = world.get_by_dw_id(500).expect("0x24 must spawn entity");
    let entity = world.get(key).unwrap();
    assert_eq!(entity.template_id, 4);
    assert_eq!(entity.level, 9);
    assert_eq!(entity.kind, NpcKind::Player);
    assert_eq!(entity.series, FiveElementSeries::Wood);
    assert_eq!(entity.camp, 5);
    assert_eq!(
        entity.current_camp, 5,
        "camp 5 maps through the 0x873134 table"
    );
    assert_eq!(
        entity.life_percent, 100,
        "0x24 never applies the packed life field"
    );
    assert_eq!(entity.dir, 12);
    assert_eq!(entity.name, "Cọc gỗ");
    assert_eq!(entity.title, "Hiệp khách");
    assert_eq!(entity.tong_name, "Tông môn");
    assert_eq!(entity.tong_title, "Trưởng lão");
    assert_eq!(entity.stall_name, "Sạp");
    assert_eq!(
        entity.doing,
        NpcDoing::None,
        "state_byte 0 -> command id 1 -> SetDoing(0)"
    );
    assert_eq!(entity.initial_command_id, 1);
    assert_eq!(entity.equipment.slots_19_21, [1, 2, 3, 4, 5]);
    assert_eq!(entity.equipment.packed_23, 0x1234);
    assert_eq!(entity.equipment.extra_slots, [21, 22, 23, 24, 25, 26]);
    assert_eq!(mps_of(&world, 500), (1024, 2048));
    assert_eq!(handler.stats.spawned, 1);

    // Unknown template: a provisional entity is spawned instead of dropping the packet.
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(501, (9999 << 16) | 5, 64, 64, "Ghost", 4, 2, 30, 0, 0),
        0,
    );
    let key = world.get_by_dw_id(501).expect("fallback entity must exist");
    let entity = world.get(key).unwrap();
    // The provisional base starts as `Unknown`, then the decoded `+0x17` kind and name are
    // applied, so the entity survives a stale template with the wire-authoritative kind.
    assert_eq!(entity.kind, NpcKind::Monster);
    assert_eq!(entity.template_id, 9999);
    assert_eq!(entity.name, "Ghost");
    // The paperdoll block is Player-only, but the extra-slot loop runs for every kind.
    assert_eq!(entity.equipment.slots_19_21, [0; 5]);
    assert_eq!(entity.equipment.extra_slots, [21, 22, 23, 24, 25, 26]);

    // Entry 27 of INITIAL_DOING_TABLE is command id 30 -> SetDoing(27) = RunAttackMagic.
    let before = handler.stats.unhandled_subcommands;
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(502, (4 << 16) | 1, 64, 64, "Cmd30", 3, 0, 100, 0, 27),
        0,
    );
    assert_eq!(handler.stats.unhandled_subcommands, before);
    let entity = world.get(world.get_by_dw_id(502).unwrap()).unwrap();
    assert_eq!(entity.initial_command_id, 30);
    assert_eq!(entity.doing, NpcDoing::RunAttackMagic);
    // `TASK-11-06-04` AC-3: the `0x24` initial command resolves its budget through the
    // shared duration precedence instead of the former `0` placeholder. This entity has
    // no prepared clip metadata, so it must use the tracked fallback and count it.
    assert_eq!(
        entity.total_frames,
        u32::from(jx2_world::DEFAULT_UNLINKED_ACTION_FRAMES)
    );
    assert_eq!(entity.duration_fallbacks, 1);

    // Prepared metadata must reach the very same spawn command: a duplicate `0x24`
    // re-applies the initial command, whose `RunAttackMagic` maps to `Attack1`; the
    // prepared 1400 ms clip must resolve to 26 ticks.
    let key = world.get_by_dw_id(502).expect("entity 502");
    world.prepare_action_durations(
        key,
        &[jx2_world::VisualClipMetadata {
            action: jx2_render::LogicalAction::Attack1,
            clip_name: "攻击01".to_string(),
            num_frames: 9,
            frame_interval_ms: 155.55556,
            total_duration_ms: 1400.0,
            speed_percent: 100,
        }],
    );
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(502, (4 << 16) | 1, 64, 64, "Cmd30b", 3, 0, 100, 0, 27),
        1,
    );
    let entity = world.get(world.get_by_dw_id(502).unwrap()).unwrap();
    assert_eq!(entity.doing, NpcDoing::RunAttackMagic);
    assert_eq!(
        entity.total_frames, 26,
        "prepared metadata must reach the 0x24 initial command"
    );
    assert_eq!(
        entity.duration_fallbacks, 1,
        "the metadata path must not count a fallback"
    );

    // Duplicate dw_id updates in place (deliberate Rust-side deviation from KNpcSet::Add).
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(500, (4 << 16) | 9, 1100, 2100, "Updated", 5, 1, 40, 20, 0),
        0,
    );
    assert_eq!(world.entity_count(), 3);
    let entity = world.get(world.get_by_dw_id(500).unwrap()).unwrap();
    assert_eq!(entity.name, "Updated");
    assert_eq!(entity.life_percent, 100, "0x24 update must not write life");
    assert_eq!(mps_of(&world, 500), (1100, 2100));

    // `0x23` can bind an entity that `0x24` already created as a remote player, without
    // spawning a duplicate or keeping the remote name.
    deliver(&mut world, &mut handler, player_sync(501, "Bound"), 0);
    let key = world
        .get_by_dw_id(501)
        .expect("existing entity must be reused");
    assert_eq!(world.local_player, Some(key));
    assert_eq!(world.entity_count(), 3);
    let entity = world.get(key).unwrap();
    assert_eq!(entity.kind, NpcKind::Player);
    assert_eq!(entity.name, "Bound");
}

#[test]
fn remote_0x25_walks_or_snaps_by_threshold() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();

    // Remote at (100,100), region (0,0), explicitly in the do_none state required for walking.
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(10, (4 << 16) | 1, 100, 100, "Mob", 4, 0, 100, 0, 0),
        0,
    );
    set_doing(&mut world, 10, NpcDoing::None);

    // 50 < delta <= 200 -> Walk, never Run, and no immediate teleport.
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 200, 100, 90, 10, 0x10),
        1,
    );
    let key = world.get_by_dw_id(10).unwrap();
    let entity = world.get(key).unwrap();
    assert_eq!(entity.doing, NpcDoing::Walk);
    assert_eq!(entity.target_mps, Some((200, 100)));
    assert_ne!(entity.doing, NpcDoing::Run);
    assert_eq!(mps_of(&world, 10), (100, 100), "walking must not snap");
    assert_eq!(entity.life_percent, 90);
    // `0x25` applies dir 10 first, then the Walk command re-derives facing from the target
    // delta (100, 100) -> (200, 100), i.e. due east = 48; the client's SendCommand(2, ...)
    // does the same.
    assert_eq!(entity.dir, 48);

    // > 200 -> snap.
    set_doing(&mut world, 10, NpcDoing::None);
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 301, 100, 80, 11, 0x10),
        2,
    );
    assert_eq!(mps_of(&world, 10), (301, 100));
    assert_eq!(
        world.get(world.get_by_dw_id(10).unwrap()).unwrap().doing,
        NpcDoing::None
    );

    // Exactly 50 does nothing.
    set_doing(&mut world, 10, NpcDoing::None);
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 351, 100, 70, 12, 0x10),
        3,
    );
    assert_eq!(mps_of(&world, 10), (301, 100));
    assert_eq!(
        world.get(world.get_by_dw_id(10).unwrap()).unwrap().doing,
        NpcDoing::None
    );

    // A non-None doing skips interpolation even for a walk-sized delta.
    set_doing(&mut world, 10, NpcDoing::Stand);
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 401, 100, 60, 13, 0x10),
        4,
    );
    assert_eq!(mps_of(&world, 10), (301, 100));
    assert_eq!(
        world.get(world.get_by_dw_id(10).unwrap()).unwrap().doing,
        NpcDoing::Stand
    );

    // dir is not applied while Death / Corpse (`m_Doing == 5 || 6`); life still is.
    set_doing(&mut world, 10, NpcDoing::Death);
    world
        .get_mut(world.get_by_dw_id(10).unwrap())
        .unwrap()
        .total_frames = 100;
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 301, 100, 55, 40, 0),
        5,
    );
    let entity = world.get(world.get_by_dw_id(10).unwrap()).unwrap();
    assert_eq!(entity.life_percent, 55);
    assert_eq!(entity.dir, 13, "dir must not change during Death");

    // Snap gates: entity flags bit 0x10, attribute 0xc1 bit 0x8 and an unlinked region.
    set_doing(&mut world, 10, NpcDoing::None);
    world
        .get_mut(world.get_by_dw_id(10).unwrap())
        .unwrap()
        .entity_flags = 0x10;
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 321, 100, 55, 13, 0x10),
        6,
    );
    assert_eq!(
        mps_of(&world, 10),
        (321, 100),
        "entity_flags 0x10 must snap"
    );

    world
        .get_mut(world.get_by_dw_id(10).unwrap())
        .unwrap()
        .entity_flags = 0;
    world
        .get_mut(world.get_by_dw_id(10).unwrap())
        .unwrap()
        .attr_c1 = 0x8;
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 341, 100, 55, 13, 0x10),
        7,
    );
    assert_eq!(mps_of(&world, 10), (341, 100), "attr_c1 bit 0x8 must snap");

    // Unlinked remote entity (region index -1) always snaps.
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(11, (4 << 16) | 1, 2610, 5210, "Far", 4, 0, 100, 0, 0),
        0,
    );
    assert!(world
        .get(world.get_by_dw_id(11).unwrap())
        .unwrap()
        .region_slot
        .is_none());
    deliver(
        &mut world,
        &mut handler,
        pos_min(11, 2620, 5210, 100, 0, 0x10),
        8,
    );
    assert_eq!(mps_of(&world, 11), (2620, 5210));

    // Local player: no life/dir writes, snap only above 400.
    deliver(&mut world, &mut handler, player_sync(7, "Hero"), 0);
    let local = world.local_player.unwrap();
    world
        .set_entity_mps_pos(local, jx2_world::WorldMpsCoord::new_2d(100, 100))
        .unwrap();
    deliver(
        &mut world,
        &mut handler,
        pos_min(7, 500, 100, 33, 44, 0x10),
        9,
    );
    assert_eq!(
        mps_of(&world, 7),
        (100, 100),
        "local delta 400 must not snap"
    );
    let entity = world.get(world.local_player.unwrap()).unwrap();
    assert_eq!(entity.life_percent, 100, "0x25 must not write local life");
    assert_eq!(entity.dir, 0, "0x25 must not write local dir");

    deliver(
        &mut world,
        &mut handler,
        pos_min(7, 501, 100, 33, 44, 0x10),
        10,
    );
    assert_eq!(mps_of(&world, 7), (501, 100), "local delta 401 must snap");

    // camp = flags1 & 0x7 is applied after the movement block.
    assert_eq!(
        world.get(world.get_by_dw_id(10).unwrap()).unwrap().camp,
        0,
        "previous flags1 had camp 0"
    );
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 341, 100, 55, 13, 0x0015),
        11,
    );
    assert_eq!(world.get(world.get_by_dw_id(10).unwrap()).unwrap().camp, 5);
}

#[test]
fn remove_sync_spares_local_player_and_death_keeps_entity() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();

    deliver(&mut world, &mut handler, player_sync(7, "Hero"), 0);
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(8, (4 << 16) | 1, 64, 64, "Mob", 4, 0, 100, 0, 0),
        0,
    );

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 8 }),
        1,
    );
    assert!(world.get_by_dw_id(8).is_none());
    assert_eq!(handler.stats.removed, 1);

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 7 }),
        2,
    );
    assert!(
        world.get_by_dw_id(7).is_some(),
        "0x29 must spare the local player"
    );
    assert_eq!(world.local_player, world.get_by_dw_id(7));

    // Unknown IDs are counted no-ops.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 12345 }),
        3,
    );
    assert_eq!(world.entity_count(), 1);

    deliver(
        &mut world,
        &mut handler,
        npc_spawn(9, (4 << 16) | 1, 64, 64, "Doomed", 4, 0, 100, 0, 0),
        4,
    );
    // 0x2a is local-player-only: remote entities ignore it.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcDeathSync(S2cNpcDeathSync { id: 9, param: 1 }),
        5,
    );
    assert_eq!(
        world.get(world.get_by_dw_id(9).unwrap()).unwrap().doing,
        NpcDoing::None,
        "0x2a must ignore non-local entities"
    );

    // Remote knockdown arrives through 0x26 command 11 (SetDoing(10)).
    deliver(
        &mut world,
        &mut handler,
        command(9, NpcCommandKind::Knockdown, 0, 0, 0, None),
        6,
    );
    let key = world
        .get_by_dw_id(9)
        .expect("command 11 must keep the entity");
    assert_eq!(world.get(key).unwrap().doing, NpcDoing::Knockdown);
    assert_eq!(world.entity_count(), 2, "knockdown never removes an entity");

    // 0x2a on the local player runs command 8: doing 5 (Death), 0x36 frames, life = 1.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcDeathSync(S2cNpcDeathSync { id: 7, param: 0 }),
        7,
    );
    let local = world.get(world.local_player.unwrap()).unwrap();
    assert_eq!(local.doing, NpcDoing::Death);
    assert_eq!(local.life_percent, 1);
    assert_eq!(local.total_frames, 0x36);
    assert_ne!(local.entity_flags & 0x80, 0);

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 9 }),
        8,
    );
    assert!(
        world.get_by_dw_id(9).is_none(),
        "0x29 remains the removal path"
    );
}

#[test]
fn unknown_entity_queues_rate_limited_0x26_sub0_request() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();

    deliver(
        &mut world,
        &mut handler,
        pos_min(900, 10, 10, 100, 0, 0),
        100,
    );
    let requests = handler.drain_outbound_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].id, 900);

    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_c2s(&ClientPacket::NpcRequest(C2sNpcRequest::new(900).unwrap()))
        .unwrap();
    assert_eq!(bytes.len(), 6);
    assert_eq!(&bytes[..2], &[0x26, 0x00]);
    assert_eq!(&bytes[2..6], &900u32.to_le_bytes());

    // Same ID inside the cooldown -> no new request.
    deliver(
        &mut world,
        &mut handler,
        pos_min(900, 11, 11, 100, 0, 0),
        101,
    );
    assert!(handler.drain_outbound_requests().is_empty());

    // Cooldown elapsed -> request again.
    deliver(
        &mut world,
        &mut handler,
        pos_min(900, 12, 12, 100, 0, 0),
        118,
    );
    assert_eq!(handler.drain_outbound_requests().len(), 1);

    // Unknown 0x6d also drives recovery.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcMinSync(S2cNpcMinSync {
            id: 901,
            life_percent: 50,
            dir: 1,
            flags: NpcMinFlags::default(),
        }),
        200,
    );
    assert_eq!(handler.drain_outbound_requests().len(), 1);

    // 254-entity cap: requests are dropped and counted.
    let mut capped = test_world();
    for index in 0..254u32 {
        capped
            .spawn_from_setting_idx(1000 + index, (4 << 16) | 1, Some((0, 0)))
            .unwrap();
    }
    assert_eq!(capped.entity_count(), 254);
    let mut capped_handler = WorldSyncHandler::new();
    deliver(
        &mut capped,
        &mut capped_handler,
        pos_min(902, 0, 0, 100, 0, 0),
        0,
    );
    assert!(capped_handler.drain_outbound_requests().is_empty());
    assert_eq!(capped_handler.stats.dropped_unknown_requests, 1);
}

#[test]
fn min_sync_is_state_only_and_med_sync_is_positional() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();

    deliver(
        &mut world,
        &mut handler,
        npc_spawn(10, (4 << 16) | 1, 100, 100, "Mob", 4, 0, 100, 0, 0),
        0,
    );

    let flags = NpcMinFlags {
        bit14: true,
        bit15: false,
        value3: 2,
        flag2: 2,
        camp_raw: 1,
        bit28: false,
        bit29: true,
        bit30: false,
    };
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcMinSync(S2cNpcMinSync {
            id: 10,
            life_percent: 40,
            dir: 20,
            flags,
        }),
        1,
    );
    let key = world.get_by_dw_id(10).unwrap();
    let entity = world.get(key).unwrap();
    assert_eq!(entity.life_percent, 40);
    assert_eq!(entity.dir, 20);
    assert_eq!(entity.min_flags, flags);
    assert_eq!(
        mps_of(&world, 10),
        (100, 100),
        "0x6d must never move the entity"
    );

    // 0x7e with rejected skill prerequisite returns early without spawning or updating.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 11,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 55,
            dir: 30,
            related_id: 0,
            word_param: 0,
            byte_param1: 0,
            byte_param2: 0,
        }),
        2,
    );
    assert!(world.get_by_dw_id(11).is_none());

    world.skills.insert(SkillDef {
        id: 1,
        skill_type: -1,
        style1: 0,
        route: 0,
        max_level: 1,
        max_expand_level: 1,
    });

    // Accepted 0x7e unknown -> provisional kind-14 spawn at the decoded position.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 11,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 55,
            dir: 30,
            related_id: 0,
            word_param: 1,
            byte_param1: 1,
            byte_param2: 0,
        }),
        3,
    );
    assert_eq!(mps_of(&world, 11), (2048, 1024));
    let entity = world.get(world.get_by_dw_id(11).unwrap()).unwrap();
    assert_eq!(entity.life_percent, 55);
    assert_eq!(entity.dir, 30);
    assert_eq!(entity.kind, NpcKind::Kind14);

    // Accepted 0x7e known -> position + life + dir update.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 10,
            mps_x: 3000,
            mps_y: 2000,
            life_percent: 60,
            dir: 15,
            related_id: 0,
            word_param: 1,
            byte_param1: 1,
            byte_param2: 0,
        }),
        4,
    );
    assert_eq!(mps_of(&world, 10), (3000, 2000));
    let entity = world.get(world.get_by_dw_id(10).unwrap()).unwrap();
    assert_eq!(entity.life_percent, 60);
    assert_eq!(entity.dir, 15);

    // 0x40 unknown -> provisional spawn with duration_s * 18 ticks.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcSyncWithoutPos(S2cNpcSyncWithoutPos {
            id: 12,
            npc_setting_idx: (4 << 16) | 3,
            mps_x: 4096,
            mps_y: 1024,
            life_percent: 88,
            duration_s: 3,
            state_raw: [0; 8],
        }),
        4,
    );
    assert_eq!(mps_of(&world, 12), (4096, 1024));
    let entity = world.get(world.get_by_dw_id(12).unwrap()).unwrap();
    assert_eq!(entity.life_percent, 88);
    assert_eq!(world.entity_duration_ticks(12), Some(54));

    // 0x40 known -> no position write, duration/life updated.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcSyncWithoutPos(S2cNpcSyncWithoutPos {
            id: 10,
            npc_setting_idx: 0,
            mps_x: 10,
            mps_y: 10,
            life_percent: 70,
            duration_s: 2,
            state_raw: [0; 8],
        }),
        5,
    );
    assert_eq!(
        mps_of(&world, 10),
        (3000, 2000),
        "0x40 never writes position"
    );
    let entity = world.get(world.get_by_dw_id(10).unwrap()).unwrap();
    assert_eq!(entity.life_percent, 70);
    assert_eq!(world.entity_duration_ticks(10), Some(36));
}

#[test]
fn command_and_secondary_syncs_dispatch_fsm_commands() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();

    deliver(
        &mut world,
        &mut handler,
        npc_spawn(20, (4 << 16) | 1, 100, 100, "Fighter", 4, 0, 100, 0, 0),
        0,
    );
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(21, (4 << 16) | 1, 68, 100, "Source", 4, 0, 100, 0, 0),
        0,
    );
    deliver(&mut world, &mut handler, player_sync(7, "Hero"), 0);

    // 0x26 cmd 2 -> Walk with the raw MPS target.
    deliver(
        &mut world,
        &mut handler,
        command(20, NpcCommandKind::MoveTo, 200, 180, 0, None),
        1,
    );
    let key = world.get_by_dw_id(20).unwrap();
    let entity = world.get(key).unwrap();
    assert_eq!(entity.doing, NpcDoing::Walk);
    assert_eq!(entity.target_mps, Some((200, 180)));

    // 0x26 cmd 3 -> Attack (SetDoing(7)); skill id/level come from `param_z` (+0x12),
    // not from the extra +0x17/+0x1b parameters (which are deliberately bogus here).
    set_doing(&mut world, 20, NpcDoing::Stand);
    deliver(
        &mut world,
        &mut handler,
        command(
            20,
            NpcCommandKind::Attack,
            300,
            200,
            101 | (2 << 16),
            Some((999, 9)),
        ),
        2,
    );
    let entity = world.get(world.get_by_dw_id(20).unwrap()).unwrap();
    assert_eq!(entity.doing, NpcDoing::Attack);
    assert_eq!(entity.last_skill_id, 101);
    assert_eq!(entity.last_skill_level, 2);
    assert_eq!(entity.total_frames, 18);

    // 0x26 cmd 5 + param1 == -1 is local-player-only: remote entities ignore it.
    set_doing(&mut world, 20, NpcDoing::Stand);
    let filtered_before = handler.stats.filtered_local_commands;
    deliver(
        &mut world,
        &mut handler,
        command(20, NpcCommandKind::Walk, -1, 0, 7 | (3 << 24), None),
        3,
    );
    assert_eq!(
        handler.stats.filtered_local_commands,
        filtered_before + 1,
        "non-local self-skill must be filtered"
    );
    assert_eq!(
        world.get(world.get_by_dw_id(20).unwrap()).unwrap().doing,
        NpcDoing::Stand
    );

    // The same encoding on the local player rewrites cmd 5 -> 3 (Attack) and keeps facing.
    world.get_mut(world.local_player.unwrap()).unwrap().dir = 21;
    deliver(
        &mut world,
        &mut handler,
        command(7, NpcCommandKind::Walk, -1, 0, 7 | (3 << 24), None),
        3,
    );
    let local = world.get(world.local_player.unwrap()).unwrap();
    assert_eq!(local.doing, NpcDoing::Attack);
    assert_eq!(local.dir, 21);
    assert_eq!(local.last_skill_id, 7);
    assert_eq!(local.last_skill_level, 3);

    // 0x26 cmd 8 -> SetDoing(5) (`Death`), 0x36 frames, life attribute 2 = 1, attr 0xc1 = 0.
    set_doing(&mut world, 20, NpcDoing::Stand);
    deliver(
        &mut world,
        &mut handler,
        command(20, NpcCommandKind::Death, 0, 0, 0, None),
        4,
    );
    let entity = world.get(world.get_by_dw_id(20).unwrap()).unwrap();
    assert_eq!(entity.doing, NpcDoing::Death);
    assert_eq!(entity.total_frames, 0x36);
    assert_eq!(entity.life_percent, 1);
    assert_ne!(entity.entity_flags & 0x80, 0);
    // Restore the remote entity for the 0x27 checks below.
    world
        .get_mut(world.get_by_dw_id(20).unwrap())
        .unwrap()
        .life_percent = 100;
    set_doing(&mut world, 20, NpcDoing::Stand);

    // Local player filters command ids the client does not forward (e.g. 2 = move-to).
    let filtered_before = handler.stats.filtered_local_commands;
    deliver(
        &mut world,
        &mut handler,
        command(7, NpcCommandKind::MoveTo, 200, 200, 0, None),
        4,
    );
    assert_eq!(handler.stats.filtered_local_commands, filtered_before + 1);
    assert_eq!(
        world.get(world.local_player.unwrap()).unwrap().doing,
        NpcDoing::Attack,
        "filtered command must not change local doing"
    );

    // 0x27 state 9 -> face the source entity (source is west of the target).
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: 20,
            cmd_state: 9,
            param1: 21,
            param2: 0,
            param3: 0,
            flag: 1,
        }),
        5,
    );
    assert_eq!(
        world.get(world.get_by_dw_id(20).unwrap()).unwrap().dir,
        16,
        "dir 16 is due west (source_x - target_x < 0)"
    );

    // 0x27 state 0x0e -> forced move, no doing change.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: 20,
            cmd_state: 0x0e,
            param1: 1500,
            param2: 1300,
            param3: 0,
            flag: 1,
        }),
        6,
    );
    assert_eq!(mps_of(&world, 20), (1500, 1300));
    assert_eq!(
        world.get(world.get_by_dw_id(20).unwrap()).unwrap().doing,
        NpcDoing::Stand
    );

    // 0x27 state 0x17 is out of the 1..=0x14 dispatch range: counted, no state change.
    let before = handler.stats.unhandled_subcommands;
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: 20,
            cmd_state: 0x17,
            param1: 0,
            param2: 0,
            param3: 0,
            flag: 1,
        }),
        7,
    );
    assert_eq!(handler.stats.unhandled_subcommands, before + 1);
    assert_eq!(mps_of(&world, 20), (1500, 1300));

    // The local player ignores 0x27 while flag == 0 and applies it when flag != 0.
    deliver(&mut world, &mut handler, player_sync(7, "Hero"), 0);
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: 7,
            cmd_state: 0x0e,
            param1: 700,
            param2: 700,
            param3: 0,
            flag: 0,
        }),
        8,
    );
    assert_eq!(
        mps_of(&world, 7),
        (0, 0),
        "flag 0 must ignore the local player"
    );
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: 7,
            cmd_state: 0x0e,
            param1: 700,
            param2: 700,
            param3: 0,
            flag: 1,
        }),
        9,
    );
    assert_eq!(mps_of(&world, 7), (700, 700));
}

#[test]
fn pos_min_state_flags_and_secondary_gates() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();

    deliver(
        &mut world,
        &mut handler,
        npc_spawn(30, (4 << 16) | 1, 100, 100, "Gate", 4, 0, 100, 0, 0),
        0,
    );

    // flags2 bit0 -> attribute 0xc1 bit 0x2; mode_val > 0 -> bit 0x4000.
    // flags1 bit4 carries the alive-state flag (`!(Death | Corpse)`); a standing entity must
    // set it, otherwise the alive-state correction path fires.
    deliver(
        &mut world,
        &mut handler,
        pos_min_full(30, 100, 100, 90, 0, 0x10, 1 | (3 << 1), false),
        1,
    );
    let entity = world.get(world.get_by_dw_id(30).unwrap()).unwrap();
    assert_ne!(entity.attr_c1 & 0x2, 0);
    assert_ne!(entity.attr_c1 & 0x4000, 0);
    assert_eq!(entity.mode_val, 3);

    deliver(
        &mut world,
        &mut handler,
        pos_min_full(30, 100, 100, 90, 0, 0x10, 0, false),
        2,
    );
    let entity = world.get(world.get_by_dw_id(30).unwrap()).unwrap();
    assert_eq!(entity.attr_c1 & 0x2, 0);
    assert_eq!(entity.attr_c1 & 0x4000, 0);

    // doing_hint 2 sets entity flag 0x8000 and stores val8 at +0x33dc.
    deliver(
        &mut world,
        &mut handler,
        pos_min_full(30, 100, 100, 90, 0, (2 << 12) | (7 << 8) | 0x10, 0, false),
        3,
    );
    let entity = world.get(world.get_by_dw_id(30).unwrap()).unwrap();
    assert_ne!(entity.entity_flags & 0x8000, 0);
    assert_eq!(entity.aux_33dc, 7);
    assert_eq!(entity.doing_hint, 2);
    assert_eq!(entity.hint_value, 7);

    // doing_hint 1 updates stall_state (`KNpc+0x2a8`) from val8 without counting unhandled.
    let before = handler.stats.unhandled_subcommands;
    deliver(
        &mut world,
        &mut handler,
        pos_min_full(30, 100, 100, 90, 0, (1 << 12) | (5 << 8) | 0x10, 0, false),
        4,
    );
    assert_eq!(handler.stats.unhandled_subcommands, before);
    let entity = world.get(world.get_by_dw_id(30).unwrap()).unwrap();
    assert_eq!(entity.stall_state, 5);
    assert_eq!(entity.hint_value, 5);

    // flag_bit30 sets the gate before the check, so the *same* packet snaps; the snap path
    // consumes and clears the flag.
    deliver(
        &mut world,
        &mut handler,
        pos_min_full(30, 110, 100, 90, 0, 0x10, 0, true),
        5,
    );
    assert_eq!(mps_of(&world, 30), (110, 100));
    assert_eq!(
        world
            .get(world.get_by_dw_id(30).unwrap())
            .unwrap()
            .entity_flags
            & 0x10,
        0
    );
    // A following ordinary packet with a small delta does not snap.
    deliver(
        &mut world,
        &mut handler,
        pos_min_full(30, 120, 100, 90, 0, 0x10, 0, false),
        6,
    );
    assert_eq!(mps_of(&world, 30), (110, 100));

    // m_SubWorldIndex < 0 skips the whole handler (no life, no position).
    world
        .get_mut(world.get_by_dw_id(30).unwrap())
        .unwrap()
        .subworld_index = -1;
    deliver(
        &mut world,
        &mut handler,
        pos_min_full(30, 500, 100, 10, 0, 0, 0, false),
        7,
    );
    let entity = world.get(world.get_by_dw_id(30).unwrap()).unwrap();
    assert_eq!(mps_of(&world, 30), (110, 100));
    assert_eq!(entity.life_percent, 90, "subworld gate must skip life");
    world
        .get_mut(world.get_by_dw_id(30).unwrap())
        .unwrap()
        .subworld_index = 0;

    // 0x6d: local player skips life/dir.
    deliver(&mut world, &mut handler, player_sync(31, "Local"), 0);
    assert_eq!(
        world.get(world.local_player.unwrap()).unwrap().current_camp,
        1
    );
    deliver(
        &mut world,
        &mut handler,
        min_sync(31, 10, 20, NpcMinFlags::default()),
        8,
    );
    let local = world.get(world.local_player.unwrap()).unwrap();
    assert_eq!(local.life_percent, 100);
    assert_eq!(local.dir, 0);

    // 0x6d: dir is skipped for Dialogers even when alive.
    world.get_mut(world.get_by_dw_id(30).unwrap()).unwrap().kind = NpcKind::Dialoger;
    world.get_mut(world.get_by_dw_id(30).unwrap()).unwrap().dir = 10;
    deliver(
        &mut world,
        &mut handler,
        min_sync(30, 50, 25, NpcMinFlags::default()),
        9,
    );
    let entity = world.get(world.get_by_dw_id(30).unwrap()).unwrap();
    assert_eq!(entity.life_percent, 50);
    assert_eq!(entity.dir, 10, "Dialoger dir must not be overwritten");

    // 0x6d flag bits map into entity flag 0x3598 and value3 into attribute 0x9b (camp).
    let flags = NpcMinFlags {
        bit14: true,
        bit15: false,
        value3: 3,
        flag2: 2,
        camp_raw: 1,
        bit28: false,
        bit29: true,
        bit30: true,
    };
    deliver(&mut world, &mut handler, min_sync(30, 50, 25, flags), 10);
    let entity = world.get(world.get_by_dw_id(30).unwrap()).unwrap();
    assert_ne!(entity.entity_flags & 0x20_0000, 0);
    assert_ne!(entity.entity_flags & 0x800_0000, 0);
    assert_ne!(entity.entity_flags & 0x4_0000, 0);
    assert_ne!(entity.entity_flags & 0x10, 0);
    assert_eq!(entity.camp, 3);
}

#[test]
fn pos_min_stores_mode_nibble() {
    // TASK-11-05-17 AC-2: `0x25` stores only the 4-bit `mode_val` nibble
    // `(flags2 >> 1) & 0xf` at `KNpc+0xf8` (`VA 0x004e4911..0x004e4918`,
    // stored as a WORD); wire bit 0 (`flag0`) is transient and never reaches
    // `+0xf8`. The nibble is stored for local and non-local entities alike
    // (the store precedes the non-local gate).
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(40, (4 << 16) | 1, 100, 100, "Mob", 4, 0, 100, 0, 0),
        0,
    );
    deliver(&mut world, &mut handler, player_sync(41, "Local"), 0);

    // Nibble values round-trip for a non-local entity.
    for (flags2, expected) in [
        (1u16, 0u8),
        (3u16 << 1, 3u8),
        (5u16 << 1, 5u8),
        (15u16 << 1, 15u8),
    ] {
        deliver(
            &mut world,
            &mut handler,
            pos_min_full(40, 100, 100, 90, 0, 0x10, flags2, false),
            1,
        );
        let entity = world.get(world.get_by_dw_id(40).unwrap()).unwrap();
        assert_eq!(entity.mode_val, expected, "flags2 0x{flags2:04x}");
    }

    // `flag0`-only packet stores nibble 0 but still sets attr `0xc1` bit `0x2`.
    deliver(
        &mut world,
        &mut handler,
        pos_min_full(40, 100, 100, 90, 0, 0x10, 1, false),
        2,
    );
    let entity = world.get(world.get_by_dw_id(40).unwrap()).unwrap();
    assert_eq!(entity.mode_val, 0);
    assert_ne!(entity.attr_c1 & 0x2, 0);
    assert_eq!(entity.attr_c1 & 0x4000, 0);

    // Nibble > 0 sets attr `0xc1` bit `0x4000`; zero clears it.
    deliver(
        &mut world,
        &mut handler,
        pos_min_full(40, 100, 100, 90, 0, 0x10, 5 << 1, false),
        3,
    );
    let entity = world.get(world.get_by_dw_id(40).unwrap()).unwrap();
    assert_eq!(entity.mode_val, 5);
    assert_ne!(entity.attr_c1 & 0x4000, 0);

    // Local player stores the nibble too.
    deliver(
        &mut world,
        &mut handler,
        pos_min_full(41, 100, 100, 90, 0, 0x10, 7 << 1, false),
        4,
    );
    let local = world.get(world.get_by_dw_id(41).unwrap()).unwrap();
    assert_eq!(local.mode_val, 7);
}

#[test]
fn pos_min_non_local_applies_flag_trio() {
    // TASK-11-05-05 AC-1/AC-3: `0x25` non-local applies `flags1` bits 6/5/7 to
    // `0x200000`/`0x8000000`/`0x40000` (`VA 0x004e48a6..0x004e48da` ->
    // `VA 0x004e4970..0x004e4996`); `0x6d` shares the helper so a mixed stream
    // converges. Bit 4 (`0x10`) is set so the standing entity does not trip the
    // alive-state correction counter.
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(10, (4 << 16) | 1, 100, 100, "Mob", 4, 0, 100, 0, 0),
        0,
    );
    let flags_of = |world: &WorldState, id: u32| {
        world
            .get(world.get_by_dw_id(id).unwrap())
            .unwrap()
            .entity_flags
    };
    assert_eq!(flags_of(&world, 10) & 0x0824_0000, 0);

    // All three set.
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 100, 100, 90, 0, 0xF0),
        1,
    );
    let flags = flags_of(&world, 10);
    assert_ne!(flags & 0x0020_0000, 0, "flags1 bit 6 must set 0x200000");
    assert_ne!(flags & 0x0800_0000, 0, "flags1 bit 5 must set 0x8000000");
    assert_ne!(flags & 0x0004_0000, 0, "flags1 bit 7 must set 0x40000");

    // All three cleared (set and clear are both asserted).
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 100, 100, 90, 0, 0x10),
        2,
    );
    assert_eq!(flags_of(&world, 10) & 0x0824_0000, 0);

    // Each bit independently.
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 100, 100, 90, 0, 0x50),
        3,
    );
    assert_ne!(flags_of(&world, 10) & 0x0020_0000, 0);
    assert_eq!(flags_of(&world, 10) & 0x0804_0000, 0);
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 100, 100, 90, 0, 0x30),
        4,
    );
    assert_eq!(flags_of(&world, 10) & 0x0020_0000, 0);
    assert_ne!(flags_of(&world, 10) & 0x0800_0000, 0);
    assert_eq!(flags_of(&world, 10) & 0x0004_0000, 0);
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 100, 100, 90, 0, 0x90),
        5,
    );
    assert_eq!(flags_of(&world, 10) & 0x0820_0000, 0);
    assert_ne!(flags_of(&world, 10) & 0x0004_0000, 0);

    // Mixed stream: `0x6d` sets the trio, `0x25` with clear bits clears it.
    deliver(
        &mut world,
        &mut handler,
        min_sync(
            10,
            90,
            0,
            NpcMinFlags {
                bit14: false,
                bit15: true,
                value3: 0,
                flag2: 1,
                camp_raw: 0,
                bit28: false,
                bit29: true,
                bit30: true,
            },
        ),
        6,
    );
    assert_eq!(flags_of(&world, 10) & 0x0824_0000, 0x0824_0000);
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 100, 100, 90, 0, 0x10),
        7,
    );
    assert_eq!(flags_of(&world, 10) & 0x0824_0000, 0);

    // And back: `0x25` sets, `0x6d` with zero flags clears.
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 100, 100, 90, 0, 0xF0),
        8,
    );
    assert_eq!(flags_of(&world, 10) & 0x0824_0000, 0x0824_0000);
    deliver(
        &mut world,
        &mut handler,
        min_sync(10, 90, 0, NpcMinFlags::default()),
        9,
    );
    assert_eq!(flags_of(&world, 10) & 0x0824_0000, 0);
}

#[test]
fn pos_min_local_ignores_non_local_flag_trio() {
    // TASK-11-05-05 AC-2: the trio lives inside the non-local branch
    // (`cmp eax,1; je 0x4e4a29`); the local player never receives it from `0x25`.
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();
    deliver(&mut world, &mut handler, player_sync(7, "Hero"), 0);
    let local = world.local_player.unwrap();
    world
        .set_entity_mps_pos(local, jx2_world::WorldMpsCoord::new_2d(100, 100))
        .unwrap();
    world.get_mut(local).unwrap().entity_flags |= 0x0824_0000;
    deliver(
        &mut world,
        &mut handler,
        pos_min(7, 100, 100, 33, 44, 0x10),
        1,
    );
    assert_eq!(
        world.get(local).unwrap().entity_flags & 0x0824_0000,
        0x0824_0000,
        "0x25 with clear bits must not clear local trio flags"
    );
    world.get_mut(local).unwrap().entity_flags &= !0x0824_0000;
    deliver(
        &mut world,
        &mut handler,
        pos_min(7, 100, 100, 33, 44, 0xF0),
        2,
    );
    assert_eq!(
        world.get(local).unwrap().entity_flags & 0x0824_0000,
        0,
        "0x25 with set bits must not set local trio flags"
    );
}

#[test]
fn pos_min_percent_life_has_implicit_attr1_baseline() {
    // TASK-11-05-16 (L2, documentation anchor for TASK-11-05-05 AC-4): the
    // client forces attr 1 = 100 for non-local entities (gate `VA 0x004e493d`;
    // write `VA 0x004e4946..0x004e4955`); `WorldEntity` stores life as a
    // percent, so the baseline is implicit and no `attr_1` field exists
    // (generic attributes belong to FEAT-14). This test pins the
    // percent-domain invariant: the value survives a `0x25` + `0x6d` pair
    // with no absolute-life path.
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(10, (4 << 16) | 1, 100, 100, "Mob", 4, 0, 100, 0, 0),
        0,
    );
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 100, 100, 73, 0, 0x10),
        1,
    );
    let entity = world.get(world.get_by_dw_id(10).unwrap()).unwrap();
    assert_eq!(
        entity.life_percent, 73,
        "percent life is the denominator-free representation of attr 1 = 100"
    );
    // The same percent value round-trips through the state-only `0x6d` path.
    deliver(
        &mut world,
        &mut handler,
        min_sync(10, 73, 0, NpcMinFlags::default()),
        2,
    );
    let entity = world.get(world.get_by_dw_id(10).unwrap()).unwrap();
    assert_eq!(
        entity.life_percent, 73,
        "percent life is preserved across a 0x25 + 0x6d pair (no absolute-life field)"
    );
}

#[test]
fn cmd8_death_cast_clears_attr_c2_and_map_z() {
    // TASK-11-05-06 AC-1: `0x26` cmd 8 and `0x2a` share `apply_cmd8_death_cast`
    // (`FUN_004a2a60`, `VA 0x004a2a60..0x004a2ef2`): life 1, `attr_c1 = 0`,
    // `attr_c2 = 0` (`VA 0x004a2d16`), `map_z = 0` (`VA 0x004a2cda`),
    // `[+0xf0] |= 2` (`VA 0x004a2be0`), flag `0x80` (`VA 0x004a2beb`),
    // doing `Skill`, frames `0x36` (`VA 0x004a2e77..0x004a2e87`).
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();
    deliver(&mut world, &mut handler, player_sync(7, "Hero"), 0);
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(8, (4 << 16) | 1, 64, 64, "Mob", 4, 0, 100, 3, 0),
        0,
    );

    // Remote `0x26` cmd 8 path (non-local so the local-player filter keeps it).
    let remote = world.get_by_dw_id(8).unwrap();
    assert!(
        world.get(remote).unwrap().region_slot.is_some(),
        "remote spawn must be attached for the cmd-8 effects"
    );
    {
        let entity = world.get_mut(remote).unwrap();
        entity.attr_c1 = 9;
        entity.attr_c2 = 7;
        entity.map_z = 5;
        entity.misc_flags_f0 = 0;
        entity.entity_flags = 0;
        entity.life_percent = 100;
        entity.dir = 11;
    }
    deliver(
        &mut world,
        &mut handler,
        command(8, NpcCommandKind::Death, 0, 0, 0, None),
        1,
    );
    let entity = world.get(remote).unwrap();
    assert_eq!(entity.doing, NpcDoing::Death);
    assert_eq!(entity.total_frames, 0x36);
    assert_eq!(entity.life_percent, 1);
    assert_eq!(entity.attr_c1, 0);
    assert_eq!(entity.attr_c2, 0, "cmd 8 must clear KNpc attr 0xc2");
    assert_eq!(entity.map_z, 0, "cmd 8 must clear KNpc+0x64");
    assert_eq!(
        entity.misc_flags_f0 & 2,
        2,
        "cmd 8 must set KNpc+0xf0 bit 1"
    );
    assert_ne!(entity.entity_flags & 0x80, 0);
    assert_eq!(entity.dir, 11, "cmd 8 must not reset dir");

    // Local `0x2a` path shares the same helper and preserves dir.
    let local = world.local_player.unwrap();
    {
        let entity = world.get_mut(local).unwrap();
        entity.attr_c1 = 9;
        entity.attr_c2 = 7;
        entity.map_z = 5;
        entity.misc_flags_f0 = 0;
        entity.entity_flags = 0;
        entity.life_percent = 100;
        entity.dir = 21;
    }
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcDeathSync(S2cNpcDeathSync { id: 7, param: 0 }),
        2,
    );
    let entity = world.get(local).unwrap();
    assert_eq!(entity.doing, NpcDoing::Death);
    assert_eq!(entity.total_frames, 0x36);
    assert_eq!(entity.life_percent, 1);
    assert_eq!(entity.attr_c1, 0);
    assert_eq!(entity.attr_c2, 0);
    assert_eq!(entity.map_z, 0);
    assert_eq!(entity.misc_flags_f0 & 2, 2);
    assert_ne!(entity.entity_flags & 0x80, 0);
    assert_eq!(entity.dir, 21, "0x2a must preserve dir");
}

#[test]
fn cmd8_detached_entity_resets_to_stand_without_effects() {
    // TASK-11-05-06 AC-2: detached entry gate (`VA 0x004a2a75..0x004a2a88`,
    // `[npc+0x58] < 0` -> `OnStand`): no death-cast effects.
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();
    deliver(&mut world, &mut handler, player_sync(7, "Hero"), 0);
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(8, (4 << 16) | 1, 64, 64, "Mob", 4, 0, 100, 0, 0),
        0,
    );

    // Remote detached entity through `0x26` cmd 8.
    let remote = world.get_by_dw_id(8).unwrap();
    {
        let entity = world.get_mut(remote).unwrap();
        entity.region_slot = None;
        entity.doing = NpcDoing::Walk;
        entity.target_mps = Some((1, 2));
        entity.knockback_speed = 4;
        entity.cur_frame = 3;
        entity.total_frames = 9;
        entity.attr_c1 = 9;
        entity.attr_c2 = 7;
        entity.map_z = 5;
        entity.misc_flags_f0 = 0;
        entity.entity_flags = 0;
        entity.life_percent = 100;
    }
    deliver(
        &mut world,
        &mut handler,
        command(8, NpcCommandKind::Death, 0, 0, 0, None),
        1,
    );
    let entity = world.get(remote).unwrap();
    assert_eq!(entity.doing, NpcDoing::None, "detached cmd 8 must OnStand");
    assert_eq!(entity.target_mps, None);
    assert_eq!(entity.knockback_speed, 0);
    assert_eq!(entity.cur_frame, 0);
    assert_eq!(entity.total_frames, 0);
    assert_eq!(
        entity.life_percent, 100,
        "detached gate skips all cmd-8 effects"
    );
    assert_eq!(entity.attr_c1, 9);
    assert_eq!(entity.attr_c2, 7);
    assert_eq!(entity.map_z, 5);
    assert_eq!(entity.misc_flags_f0, 0);
    assert_eq!(entity.entity_flags, 0);

    // Local detached player through `0x2a`.
    let local = world.local_player.unwrap();
    {
        let entity = world.get_mut(local).unwrap();
        entity.region_slot = None;
        entity.doing = NpcDoing::Walk;
        entity.attr_c2 = 7;
        entity.map_z = 5;
        entity.life_percent = 100;
    }
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcDeathSync(S2cNpcDeathSync { id: 7, param: 0 }),
        2,
    );
    let entity = world.get(local).unwrap();
    assert_eq!(entity.doing, NpcDoing::None);
    assert_eq!(entity.life_percent, 100);
    assert_eq!(entity.attr_c2, 7);
    assert_eq!(entity.map_z, 5);
}

#[test]
fn cmd8_is_idempotent_and_preserves_dir() {
    // TASK-11-05-06 AC-3: repeating cmd 8 keeps the cleared state and dir.
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();
    deliver(&mut world, &mut handler, player_sync(7, "Hero"), 0);
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(8, (4 << 16) | 1, 64, 64, "Mob", 4, 0, 100, 0, 0),
        0,
    );
    let remote = world.get_by_dw_id(8).unwrap();
    world.get_mut(remote).unwrap().dir = 13;
    deliver(
        &mut world,
        &mut handler,
        command(8, NpcCommandKind::Death, 0, 0, 0, None),
        1,
    );
    deliver(
        &mut world,
        &mut handler,
        command(8, NpcCommandKind::Death, 0, 0, 0, None),
        2,
    );
    let entity = world.get(remote).unwrap();
    assert_eq!(entity.doing, NpcDoing::Death);
    assert_eq!(entity.total_frames, 0x36);
    assert_eq!(entity.cur_frame, 0);
    assert_eq!(entity.attr_c2, 0);
    assert_eq!(entity.map_z, 0);
    assert_eq!(entity.misc_flags_f0 & 2, 2);
    assert_eq!(entity.dir, 13);

    let local = world.local_player.unwrap();
    world.get_mut(local).unwrap().dir = 29;
    for tick in 3..5 {
        deliver(
            &mut world,
            &mut handler,
            ServerPacket::NpcDeathSync(S2cNpcDeathSync { id: 7, param: 0 }),
            tick,
        );
    }
    let entity = world.get(local).unwrap();
    assert_eq!(entity.attr_c2, 0);
    assert_eq!(entity.map_z, 0);
    assert_eq!(entity.dir, 29, "repeated 0x2a must preserve dir");
}

#[test]
fn pos_min_flags1_bit3_player_state() {
    // TASK-11-06-61: `0x25` `flags1` bit 3 drives `LocalPlayerEffectState` for the
    // `Bound` slot-1 local player (`0x23`), skips `VerifiedAbsent` (`0x24`) entities
    // with `unapplied_* == 0`, and counts only `Unavailable` kind-5 players.
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();
    // Remote player (kind 5, VerifiedAbsent via 0x24), monster (kind 4), and local player (0x23).
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(10, (4 << 16) | 1, 100, 100, "PlayerOne", 5, 0, 100, 0, 0),
        0,
    );
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(11, (4 << 16) | 1, 100, 100, "Mob", 4, 0, 100, 0, 0),
        0,
    );
    deliver(&mut world, &mut handler, player_sync(7, "Hero"), 0);
    assert_eq!(
        world.get(world.get_by_dw_id(10).unwrap()).unwrap().kind,
        NpcKind::Player
    );
    assert_eq!(handler.stats.unapplied_player_state_bit3, 0);
    let unhandled_before = handler.stats.unhandled_subcommands;

    let snapshot = |world: &WorldState, id: u32| {
        let key = world.get_by_dw_id(id).unwrap();
        let entity = world.get(key).unwrap();
        (
            entity.mps_pos(),
            entity.doing,
            entity.entity_flags,
            entity.attr_c1,
        )
    };

    // Remote 0x24 player (`VerifiedAbsent`): life updates (100 -> 90), `unapplied_player_state_bit3`
    // stays 0, and local effect state stays clear.
    deliver(
        &mut world,
        &mut handler,
        pos_min(10, 100, 100, 90, 0, 0x1D),
        1,
    );
    assert_eq!(handler.stats.unapplied_player_state_bit3, 0);
    assert!(!world.local_effect_state().sleep_active());
    let after_set = snapshot(&world, 10);
    assert_eq!(mps_of(&world, 10), (100, 100));
    assert_eq!(after_set.1, NpcDoing::None);
    assert_eq!(after_set.2 & 0x0824_0000, 0);
    assert_eq!(after_set.2 & 0x8000, 0);
    assert_eq!(
        world
            .get(world.get_by_dw_id(10).unwrap())
            .unwrap()
            .life_percent,
        90
    );

    // Non-player (monster) set: ignored — no counter, no flag touch.
    let monster_before = snapshot(&world, 11);
    deliver(
        &mut world,
        &mut handler,
        pos_min(11, 100, 100, 90, 0, 0x1D),
        2,
    );
    assert_eq!(handler.stats.unapplied_player_state_bit3, 0);
    let monster_after = snapshot(&world, 11);
    assert_eq!(monster_after.0, monster_before.0);
    assert_eq!(monster_after.1, monster_before.1);
    assert_eq!(
        monster_after.2 & 0x0824_0000,
        monster_before.2 & 0x0824_0000
    );

    // Bound local player set -> repeated set -> clear: transitions `local_effect_state()`
    // idempotently without incrementing `unapplied_player_state_bit3`.
    let (local_x, local_y) = mps_of(&world, 7);
    let local_before = snapshot(&world, 7);
    deliver(
        &mut world,
        &mut handler,
        pos_min_full(7, local_x as u32, local_y as u32, 90, 0, 0x1D, 0, false),
        3,
    );
    assert_eq!(handler.stats.unapplied_player_state_bit3, 0);
    assert!(world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (1, 0));

    deliver(
        &mut world,
        &mut handler,
        pos_min_full(7, local_x as u32, local_y as u32, 90, 0, 0x1D, 0, false),
        4,
    );
    assert_eq!(world.local_effect_state().transition_counts(), (1, 0));

    deliver(
        &mut world,
        &mut handler,
        pos_min_full(7, local_x as u32, local_y as u32, 90, 0, 0x15, 0, false),
        5,
    );
    assert_eq!(handler.stats.unapplied_player_state_bit3, 0);
    assert!(!world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (1, 1));
    let local_after = snapshot(&world, 7);
    assert_eq!(local_after.0, local_before.0);
    assert_eq!(local_after.1, local_before.1);

    // Unavailable kind-5 entity (not spawned via 0x24/0x23): increments `unapplied_player_state_bit3`.
    let mut unavailable_seed = world.get(world.get_by_dw_id(10).unwrap()).unwrap().clone();
    unavailable_seed.dw_id = 12;
    unavailable_seed.kind = NpcKind::Player;
    world.spawn_entity(unavailable_seed).unwrap();
    deliver(
        &mut world,
        &mut handler,
        pos_min(12, 100, 100, 90, 0, 0x1D),
        6,
    );
    assert_eq!(handler.stats.unapplied_player_state_bit3, 1);
    assert_eq!(world.local_effect_state().transition_counts(), (1, 1));

    // No alive-state or hint side effects tripped along the way.
    assert_eq!(handler.stats.unhandled_subcommands, unhandled_before);
}

#[test]
fn death_preserved_range_matches_client_evidence() {
    // Client: `VA 0x004a2d51..0x004a2e72` preserves ids `0x96..=0xa3` with whole seconds > 0.
    assert_eq!(DEATH_PRESERVED_STATUS_ID_RANGE, (0x96, 0xa3));
}

fn min_flags_bit28(set: bool) -> NpcMinFlags {
    NpcMinFlags {
        bit14: false,
        // `bit15` matches `local_alive` for `doing == None` so the
        // alive-state correction never trips in these tests.
        bit15: true,
        value3: 2,
        flag2: 0,
        camp_raw: 0,
        bit28: set,
        bit29: false,
        bit30: false,
    }
}

#[test]
fn min_sync_bit28_player_state() {
    // TASK-11-06-61: `0x6d` `bit28` drives `LocalPlayerEffectState` for the
    // `Bound` slot-1 local player (`0x23`), skips `VerifiedAbsent` (`0x24`) entities
    // with `unapplied_* == 0`, and counts only `Unavailable` kind-5 players.
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();
    // Remote player (kind 5, VerifiedAbsent), monster (kind 4), Dialoger (kind 6), local player.
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(20, (4 << 16) | 1, 100, 100, "PlayerTwo", 5, 0, 100, 0, 0),
        0,
    );
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(21, (4 << 16) | 1, 100, 100, "Mob", 4, 0, 100, 0, 0),
        0,
    );
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(22, (4 << 16) | 1, 100, 100, "Elder", 6, 0, 100, 0, 0),
        0,
    );
    deliver(&mut world, &mut handler, player_sync(7, "Hero"), 0);
    assert_eq!(
        world.get(world.get_by_dw_id(20).unwrap()).unwrap().kind,
        NpcKind::Player
    );
    assert_eq!(handler.stats.unapplied_player_state_bit28, 0);
    assert_eq!(handler.stats.unapplied_player_state_bit3, 0);
    let unhandled_before = handler.stats.unhandled_subcommands;

    let snapshot = |world: &WorldState, id: u32| {
        let key = world.get_by_dw_id(id).unwrap();
        let entity = world.get(key).unwrap();
        (
            entity.mps_pos(),
            entity.doing,
            entity.entity_flags,
            entity.attr_c1,
        )
    };

    // Remote 0x24 player (`VerifiedAbsent`): life & min_flags update, `unapplied_* == 0`.
    deliver(
        &mut world,
        &mut handler,
        min_sync(20, 40, 20, min_flags_bit28(true)),
        1,
    );
    assert_eq!(handler.stats.unapplied_player_state_bit28, 0);
    assert_eq!(handler.stats.unapplied_player_state_bit3, 0);
    assert!(!world.local_effect_state().sleep_active());
    let after_set = snapshot(&world, 20);
    assert_eq!(mps_of(&world, 20), (100, 100));
    assert_eq!(after_set.1, NpcDoing::None);
    assert_eq!(
        world
            .get(world.get_by_dw_id(20).unwrap())
            .unwrap()
            .life_percent,
        40
    );
    assert!(
        world
            .get(world.get_by_dw_id(20).unwrap())
            .unwrap()
            .min_flags
            .bit28
    );

    deliver(
        &mut world,
        &mut handler,
        min_sync(20, 40, 20, min_flags_bit28(false)),
        2,
    );
    assert_eq!(handler.stats.unapplied_player_state_bit28, 0);
    assert!(
        !world
            .get(world.get_by_dw_id(20).unwrap())
            .unwrap()
            .min_flags
            .bit28
    );

    // Non-player (monster) & Dialoger set: ignored.
    deliver(
        &mut world,
        &mut handler,
        min_sync(21, 40, 20, min_flags_bit28(true)),
        3,
    );
    deliver(
        &mut world,
        &mut handler,
        min_sync(22, 40, 20, min_flags_bit28(true)),
        4,
    );
    assert_eq!(handler.stats.unapplied_player_state_bit28, 0);

    // Bound local player set -> repeated set -> clear -> repeated clear: transitions
    // `local_effect_state()` idempotently and preserves non-local life guard.
    let local_before = snapshot(&world, 7);
    let local_life_before = world
        .get(world.get_by_dw_id(7).unwrap())
        .unwrap()
        .life_percent;
    deliver(
        &mut world,
        &mut handler,
        min_sync(7, 40, 20, min_flags_bit28(true)),
        5,
    );
    assert_eq!(handler.stats.unapplied_player_state_bit28, 0);
    assert!(world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (1, 0));

    deliver(
        &mut world,
        &mut handler,
        min_sync(7, 40, 20, min_flags_bit28(true)),
        6,
    );
    assert_eq!(world.local_effect_state().transition_counts(), (1, 0));

    deliver(
        &mut world,
        &mut handler,
        min_sync(7, 40, 20, min_flags_bit28(false)),
        7,
    );
    assert!(!world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (1, 1));

    deliver(
        &mut world,
        &mut handler,
        min_sync(7, 40, 20, min_flags_bit28(false)),
        8,
    );
    assert_eq!(world.local_effect_state().transition_counts(), (1, 1));
    assert_eq!(handler.stats.unapplied_player_state_bit28, 0);
    let local_after = snapshot(&world, 7);
    assert_eq!(local_after.0, local_before.0);
    assert_eq!(local_after.1, local_before.1);
    assert_eq!(
        world
            .get(world.get_by_dw_id(7).unwrap())
            .unwrap()
            .life_percent,
        local_life_before
    );

    // Unavailable kind-5 player increments `unapplied_player_state_bit28`.
    let mut unavailable_seed = world.get(world.get_by_dw_id(20).unwrap()).unwrap().clone();
    unavailable_seed.dw_id = 23;
    unavailable_seed.kind = NpcKind::Player;
    world.spawn_entity(unavailable_seed).unwrap();
    deliver(
        &mut world,
        &mut handler,
        min_sync(23, 40, 20, min_flags_bit28(true)),
        9,
    );
    assert_eq!(handler.stats.unapplied_player_state_bit28, 1);

    // No alive-state side effects tripped along the way.
    assert_eq!(handler.stats.unhandled_subcommands, unhandled_before);
}

#[test]
fn interleaved_pos_min_and_min_sync_player_state() {
    // TASK-11-06-61: `0x25` bit-3 and `0x6d` bit28 share one local sleep-effect state
    // for the `Bound` slot-1 local player, ignore `VerifiedAbsent` `0x24` entities, and
    // increment their respective `unapplied_*` counters only for `Unavailable` kind-5 players.
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(30, (4 << 16) | 1, 100, 100, "PlayerThree", 5, 0, 100, 0, 0),
        0,
    );
    deliver(&mut world, &mut handler, player_sync(7, "Hero"), 0);
    assert_eq!(
        world.local_effect_state(),
        LocalPlayerEffectState::new_clear(7)
    );
    assert_eq!(handler.stats.unapplied_player_state_bit3, 0);
    assert_eq!(handler.stats.unapplied_player_state_bit28, 0);
    let unhandled_before = handler.stats.unhandled_subcommands;

    // `VerifiedAbsent` 0x24 entity (`30`): leaves both `unapplied_* == 0`.
    deliver(
        &mut world,
        &mut handler,
        pos_min(30, 100, 100, 90, 0, 0x1D),
        1,
    );
    deliver(
        &mut world,
        &mut handler,
        min_sync(30, 90, 0, min_flags_bit28(true)),
        2,
    );
    assert_eq!(handler.stats.unapplied_player_state_bit3, 0);
    assert_eq!(handler.stats.unapplied_player_state_bit28, 0);
    assert!(!world.local_effect_state().sleep_active());

    // `Bound` local player (`7`): interleaved `0x25` set -> `0x6d` set (no duplicate attach)
    // -> `0x6d` clear -> `0x6d` set -> `0x25` clear.
    let (local_x, local_y) = mps_of(&world, 7);
    deliver(
        &mut world,
        &mut handler,
        pos_min_full(7, local_x as u32, local_y as u32, 90, 0, 0x1D, 0, false),
        3,
    );
    assert!(world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (1, 0));

    deliver(
        &mut world,
        &mut handler,
        min_sync(7, 90, 0, min_flags_bit28(true)),
        4,
    );
    assert!(world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (1, 0));

    deliver(
        &mut world,
        &mut handler,
        min_sync(7, 90, 0, min_flags_bit28(false)),
        5,
    );
    assert!(!world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (1, 1));

    deliver(
        &mut world,
        &mut handler,
        min_sync(7, 90, 0, min_flags_bit28(true)),
        6,
    );
    assert!(world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (2, 1));

    deliver(
        &mut world,
        &mut handler,
        pos_min_full(7, local_x as u32, local_y as u32, 90, 0, 0x15, 0, false),
        7,
    );
    assert!(!world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (2, 2));
    assert_eq!(handler.stats.unapplied_player_state_bit3, 0);
    assert_eq!(handler.stats.unapplied_player_state_bit28, 0);

    // `Unavailable` kind-5 entity (`31`): increments each diagnostic counter.
    let mut unavailable_seed = world.get(world.get_by_dw_id(30).unwrap()).unwrap().clone();
    unavailable_seed.dw_id = 31;
    unavailable_seed.kind = NpcKind::Player;
    world.spawn_entity(unavailable_seed).unwrap();
    deliver(
        &mut world,
        &mut handler,
        pos_min(31, 100, 100, 90, 0, 0x1D),
        8,
    );
    deliver(
        &mut world,
        &mut handler,
        min_sync(31, 90, 0, min_flags_bit28(true)),
        9,
    );
    assert_eq!(handler.stats.unapplied_player_state_bit3, 1);
    assert_eq!(handler.stats.unapplied_player_state_bit28, 1);

    // No alive-state or hint side effects tripped along the way.
    assert_eq!(handler.stats.unhandled_subcommands, unhandled_before);
}

/// Same as [`npc_spawn`], with explicit `command_params` for the initial-command budget.
#[allow(clippy::too_many_arguments)]
fn npc_spawn_with_params(
    id: u32,
    setting_idx: u32,
    mps_x: u32,
    mps_y: u32,
    name: &str,
    kind: u8,
    series: i8,
    life_percent: u8,
    dir: u8,
    state_byte: u8,
    command_params: [i32; 5],
) -> ServerPacket {
    let ServerPacket::NpcNormalSync(mut packet) = npc_spawn(
        id,
        setting_idx,
        mps_x,
        mps_y,
        name,
        kind,
        series,
        life_percent,
        dir,
        state_byte,
    ) else {
        unreachable!("npc_spawn always builds a 0x24 frame")
    };
    packet.command_params = command_params;
    ServerPacket::NpcNormalSync(packet)
}

/// `TASK-11-06-24` + `TASK-11-06-25`: table `0x00875200` maps state bytes 5/9/10
/// to commands 8/10/11, and `VA 0x004e3662..0x004e36f7` forwards them (with
/// `command_params`) to `SendCommand`, so the `0x24` initial command must keep
/// those command-specific budgets instead of resolving the generic
/// metadata/fallback duration, even with conflicting prepared Hurt/Death metadata.
#[test]
fn npc_normal_initial_command_keeps_explicit_durations() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    // state_byte 5 -> command 8 (`Death`): `FUN_004a2a60` stores the literal 0x36.
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(600, (4 << 16) | 1, 64, 64, "Cmd8", 3, 0, 100, 0, 5),
        0,
    );
    let key = world.get_by_dw_id(600).expect("entity 600");
    let entity = world.get(key).unwrap();
    assert_eq!(entity.initial_command_id, 8);
    assert_eq!(entity.doing, NpcDoing::Death);
    assert_eq!(entity.total_frames, 0x36, "cmd 8 keeps its literal 0x36");
    assert_eq!(
        entity.duration_fallbacks, 0,
        "explicit budgets are not fallbacks"
    );

    // Conflicting prepared metadata must not override the explicit command-8 budget.
    // Reset to Stand first so the duplicate 0x24 transition back into Death is observable.
    set_doing(&mut world, 600, NpcDoing::Stand);
    world.prepare_action_durations(
        key,
        &[jx2_world::VisualClipMetadata {
            action: jx2_render::LogicalAction::Death,
            clip_name: "死亡01".to_string(),
            num_frames: 9,
            frame_interval_ms: 155.55556,
            total_duration_ms: 1400.0,
            speed_percent: 100,
        }],
    );
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(600, (4 << 16) | 1, 64, 64, "Cmd8b", 3, 0, 100, 0, 5),
        1,
    );
    let entity = world.get(key).unwrap();
    assert_eq!(
        entity.total_frames, 0x36,
        "metadata cannot override the explicit cmd-8 budget"
    );
    assert_eq!(entity.duration_fallbacks, 0);

    // state_byte 10 -> command 11 (`Knockdown`): `FUN_004a4040` stores the literal 0x36.
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(601, (4 << 16) | 1, 64, 64, "Cmd11", 3, 0, 100, 0, 10),
        0,
    );
    let entity = world.get(world.get_by_dw_id(601).unwrap()).unwrap();
    assert_eq!(entity.initial_command_id, 11);
    assert_eq!(entity.doing, NpcDoing::Knockdown);
    assert_eq!(entity.total_frames, 0x36, "cmd 11 keeps its literal 0x36");
    assert_eq!(entity.duration_fallbacks, 0);

    // `TASK-11-06-25`: conflicting prepared Knockdown metadata (1400ms -> 26 ticks)
    // must not override the explicit command-11 budget on the duplicate path.
    let knockdown_key = world.get_by_dw_id(601).expect("entity 601");
    world.prepare_action_durations(
        knockdown_key,
        &[jx2_world::VisualClipMetadata {
            action: jx2_render::LogicalAction::Knockdown,
            clip_name: "击倒01".to_string(),
            num_frames: 9,
            frame_interval_ms: 155.55556,
            total_duration_ms: 1400.0,
            speed_percent: 100,
        }],
    );
    deliver(
        &mut world,
        &mut handler,
        npc_spawn(601, (4 << 16) | 1, 64, 64, "Cmd11b", 3, 0, 100, 0, 10),
        1,
    );
    let entity = world.get(world.get_by_dw_id(601).unwrap()).unwrap();
    assert_eq!(
        entity.total_frames, 0x36,
        "prepared Knockdown metadata cannot override the explicit cmd-11 budget"
    );
    assert_eq!(entity.doing, NpcDoing::Knockdown);
    assert_eq!(entity.initial_command_id, 11);
    assert_eq!(entity.duration_fallbacks, 0);
    for _ in 0..30 {
        world.step_entity_fsm(knockdown_key).unwrap();
    }
    let entity = world.get(knockdown_key).unwrap();
    assert_eq!(entity.doing, NpcDoing::Knockdown);
    assert_eq!(entity.cur_frame, 30, "one consumed tick per FSM step");
    assert_eq!(
        entity.total_frames, 0x36,
        "the conflicting-metadata Knockdown budget stays at the literal 0x36 past 26 ticks"
    );

    // state_byte 9 -> command 10 (`Hurt`): `FUN_004a3ff0` copies the full `param_y` dword
    // (`VA 0x004a400b..0x004a4011`), so 65536 must survive without `u16` narrowing.
    deliver(
        &mut world,
        &mut handler,
        npc_spawn_with_params(
            602,
            (4 << 16) | 1,
            64,
            64,
            "Cmd10",
            3,
            0,
            100,
            0,
            9,
            [0, 0x1_0000, 0, 0, 0],
        ),
        0,
    );
    let hurt = world.get_by_dw_id(602).expect("entity 602");
    let entity = world.get(hurt).unwrap();
    assert_eq!(entity.initial_command_id, 10);
    assert_eq!(entity.doing, NpcDoing::Hurt);
    assert_eq!(
        entity.total_frames, 0x1_0000,
        "Hurt keeps the full-width param_y dword"
    );
    assert_eq!(entity.duration_fallbacks, 0);

    // The stagger stays active well past the 18- and 26-tick generic budgets.
    for _ in 0..30 {
        world.step_entity_fsm(hurt).unwrap();
    }
    let entity = world.get(hurt).unwrap();
    assert_eq!(
        entity.doing,
        NpcDoing::Hurt,
        "a 65536-tick stagger is still active after 30 ticks"
    );
    assert_eq!(entity.cur_frame, 30, "one consumed tick per FSM step");
    assert_eq!(
        entity.total_frames, 0x1_0000,
        "the budget is the untouched 65536-tick ceiling"
    );

    // A zero `param_y` floors to one tick instead of ending the stagger immediately.
    deliver(
        &mut world,
        &mut handler,
        npc_spawn_with_params(
            603,
            (4 << 16) | 1,
            64,
            64,
            "Cmd10z",
            3,
            0,
            100,
            0,
            9,
            [0, 0, 0, 0, 0],
        ),
        0,
    );
    // A small explicit Hurt budget exits on exactly that tick (independently expected).
    deliver(
        &mut world,
        &mut handler,
        npc_spawn_with_params(
            604,
            (4 << 16) | 1,
            64,
            64,
            "Cmd10e",
            3,
            0,
            100,
            0,
            9,
            [0, 20, 0, 0, 0],
        ),
        0,
    );
    let budgeted = world.get_by_dw_id(604).expect("entity 604");
    assert_eq!(world.get(budgeted).unwrap().total_frames, 20);
    for _ in 0..19 {
        world.step_entity_fsm(budgeted).unwrap();
    }
    let entity = world.get(budgeted).unwrap();
    assert_eq!((entity.doing, entity.cur_frame), (NpcDoing::Hurt, 19));
    world.step_entity_fsm(budgeted).unwrap();
    assert_eq!(
        world.get(budgeted).unwrap().doing,
        NpcDoing::Stand,
        "the stagger exits on its 20th tick, not at 18 or 26"
    );

    let zero = world.get_by_dw_id(603).expect("entity 603");
    assert_eq!(
        world.get(zero).unwrap().total_frames,
        1,
        "zero Hurt floors to one tick"
    );
    world.step_entity_fsm(zero).unwrap();
    assert_eq!(world.get(zero).unwrap().doing, NpcDoing::Stand);

    // `TASK-11-06-25`: conflicting prepared Hurt metadata (1400ms -> 26 ticks)
    // must not override the full-width Hurt budget or its zero-to-one floor.
    // Fresh 605 proves the explicit 65536-tick ceiling without metadata, then the
    // duplicate replays the same packet after preparation.
    deliver(
        &mut world,
        &mut handler,
        npc_spawn_with_params(
            605,
            (4 << 16) | 1,
            64,
            64,
            "Cmd10c",
            3,
            0,
            100,
            0,
            9,
            [0, 0x1_0000, 0, 0, 0],
        ),
        2,
    );
    let conflict_hurt = world.get_by_dw_id(605).expect("entity 605");
    assert_eq!(
        world.get(conflict_hurt).unwrap().total_frames,
        0x1_0000,
        "Hurt keeps the full-width dword without metadata"
    );
    world.prepare_action_durations(
        conflict_hurt,
        &[jx2_world::VisualClipMetadata {
            action: jx2_render::LogicalAction::Hurt,
            clip_name: "被击01".to_string(),
            num_frames: 9,
            frame_interval_ms: 155.55556,
            total_duration_ms: 1400.0,
            speed_percent: 100,
        }],
    );
    deliver(
        &mut world,
        &mut handler,
        npc_spawn_with_params(
            605,
            (4 << 16) | 1,
            64,
            64,
            "Cmd10d",
            3,
            0,
            100,
            0,
            9,
            [0, 0x1_0000, 0, 0, 0],
        ),
        3,
    );
    let entity = world.get(conflict_hurt).unwrap();
    assert_eq!(entity.initial_command_id, 10);
    assert_eq!(entity.doing, NpcDoing::Hurt);
    assert_eq!(
        entity.total_frames, 0x1_0000,
        "prepared Hurt metadata cannot override the explicit 65536-tick budget"
    );
    assert_eq!(entity.duration_fallbacks, 0);
    for _ in 0..30 {
        world.step_entity_fsm(conflict_hurt).unwrap();
    }
    let entity = world.get(conflict_hurt).unwrap();
    assert_eq!(
        entity.doing,
        NpcDoing::Hurt,
        "a conflicting-metadata 65536-tick stagger is still active after 30 ticks"
    );
    assert_eq!(entity.cur_frame, 30, "one consumed tick per FSM step");
    assert_eq!(
        entity.total_frames, 0x1_0000,
        "the conflicting-metadata budget is the untouched 65536-tick ceiling"
    );

    // Zero `param_y` still floors to one tick with conflicting Hurt metadata, and
    // the floored stagger completes on its single tick without a fallback count.
    deliver(
        &mut world,
        &mut handler,
        npc_spawn_with_params(
            606,
            (4 << 16) | 1,
            64,
            64,
            "Cmd10z2",
            3,
            0,
            100,
            0,
            9,
            [0, 0, 0, 0, 0],
        ),
        4,
    );
    let conflict_zero = world.get_by_dw_id(606).expect("entity 606");
    world.prepare_action_durations(
        conflict_zero,
        &[jx2_world::VisualClipMetadata {
            action: jx2_render::LogicalAction::Hurt,
            clip_name: "被击01".to_string(),
            num_frames: 9,
            frame_interval_ms: 155.55556,
            total_duration_ms: 1400.0,
            speed_percent: 100,
        }],
    );
    deliver(
        &mut world,
        &mut handler,
        npc_spawn_with_params(
            606,
            (4 << 16) | 1,
            64,
            64,
            "Cmd10z3",
            3,
            0,
            100,
            0,
            9,
            [0, 0, 0, 0, 0],
        ),
        5,
    );
    let entity = world.get(conflict_zero).unwrap();
    assert_eq!(entity.doing, NpcDoing::Hurt);
    assert_eq!(
        entity.total_frames, 1,
        "prepared Hurt metadata cannot override the zero-to-one Hurt floor"
    );
    assert_eq!(entity.duration_fallbacks, 0);
    world.step_entity_fsm(conflict_zero).unwrap();
    assert_eq!(
        world.get(conflict_zero).unwrap().doing,
        NpcDoing::Stand,
        "the conflicting-metadata floored stagger completes after one tick"
    );
}

#[test]
fn parity_23_03a_sync_opcodes_tags_reborn_and_effect_seams() {
    use jx2_protocol::npc::S2cNpcTagValueSync;
    use jx2_protocol::player::{
        S2cAntiAddictionSync, S2cAttributeSetSync, S2cPlayerCharmSync, S2cPlayerFactionSync,
        S2cPlayerSaveBlobSync,
    };
    use jx2_protocol::S2cSyncTaskValue;
    use jx2_world::{NpcCommand, PlayerRebornTable, VisualClipMetadata};

    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();
    world.reborn_table = PlayerRebornTable::parse_raw_bytes(b"r\tskill\tstat\r\n1\t8\t450\r\n");

    // 1. S2C 0x23 local player + task 0x602 reborn = 1 -> reborn_stat_cap wired to 450.
    deliver(&mut world, &mut handler, player_sync(1001, "Hero"), 1);
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0x602,
            value: 1,
        }),
        1,
    );
    let local_key = world.local_player.unwrap();
    assert_eq!(
        world.local_stat_allocation_state().unwrap().reborn_stat_cap,
        Some(450)
    );

    // 2. S2C 0x24 applies state_flags, packed_23 mantle, and mount_aura without altering life_percent.
    let mut spawn = match npc_spawn(2002, (4 << 16) | 1, 128, 128, "M", 5, 1, 33, 4, 1) {
        ServerPacket::NpcNormalSync(n) => n,
        _ => unreachable!(),
    };
    spawn.state_flags = 0x0001; // male bit -> sex = 1
    spawn.equipment.packed_23 = (3 << 11) | 42;
    spawn.mount_aura_byte_c3 = 7;
    spawn.mount_aura_flag_c4 = 1;
    spawn.mount_aura_word_c5 = 99;
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(spawn),
        2,
    );
    let remote_key = world.get_by_dw_id(2002).unwrap();
    let remote = world.get(remote_key).unwrap();
    assert_eq!(remote.sex, 1);
    assert_eq!(remote.life_percent, 100);
    assert_eq!(remote.decoded_mantle(), Some((42, 3)));
    assert_eq!(world.mount_aura(remote_key), Some((7, true, 99)));

    // 3. S2C 0x34 tag 0x0b cloak slot, 0x21 camp/current_camp (preserving route), 0x65 high_speed, 0x68 flag, and attrs.
    let initial_route = world.get(remote_key).unwrap().route;
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 2002,
            pairs: vec![
                (0x0b, (1 << 12) | 321),
                (0x21, (7 << 8) | 2),
                (0x65, 1),
                (0x68, 1),
                (0x49, 77),
            ],
        }),
        3,
    );
    let remote = world.get(remote_key).unwrap();
    assert_eq!(remote.equipment.extra_slots[1], 321);
    assert_eq!(remote.route, initial_route);
    assert_eq!(remote.camp, 7);
    assert_eq!(remote.current_camp, 3);
    assert!(remote.allow_high_speed);
    assert_ne!(remote.entity_flags & 0x4000_0000, 0);
    assert_eq!(world.entity_attr(remote_key, 0x7c), Some(77));

    // 4. Newly wired S2C 0x41, 0x70, 0x8d, 0x92, and 0xa4 head/tail clamping.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::PlayerFactionSync(S2cPlayerFactionSync::new(6)),
        4,
    );
    assert_eq!(world.local_faction(), Some(6));
    assert_eq!(world.get(local_key).unwrap().stat_sync.faction, 6);

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::AttributeSetSync(S2cAttributeSetSync::new(2002, 0xa8, 2)),
        4,
    );
    assert!(world.get(remote_key).unwrap().immobilize_root);
    assert_eq!(world.entity_attr(remote_key, 0xa8), Some(2));

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::AntiAddictionSync(S2cAntiAddictionSync::new(2, 111, 222)),
        4,
    );
    assert_eq!(
        world
            .get(local_key)
            .unwrap()
            .player_normal_sync_mirror
            .anti_addiction,
        AntiAddictionState {
            kind: 2,
            value_lo: 111,
            value_hi: 222,
        }
    );

    let mut blob = [0u8; 1024];
    blob[..4].copy_from_slice(b"ABCD");
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::PlayerSaveBlobSync(Box::new(S2cPlayerSaveBlobSync::new(3, 4, blob))),
        4,
    );
    assert_eq!(world.collection_slot(3), Some(b"ABCD".as_slice()));

    let mut head = [0u8; 20];
    head[0..4].copy_from_slice(&123i32.to_le_bytes());
    head[4..8].copy_from_slice(&(-5i32).to_le_bytes());
    head[8..12].copy_from_slice(&200_000_000i32.to_le_bytes());
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::PlayerCharmSync(S2cPlayerCharmSync {
            head,
            charm: 55,
            tail: 12_345i32.to_le_bytes(),
        }),
        4,
    );
    assert_eq!(world.get(local_key).unwrap().charm, 55);
    assert_eq!(
        world.local_charm_state(),
        CharmState {
            categories: [123, 0, 0x05f5_e0ff, 0, 0],
            total: 55,
            rank: 9999,
        }
    );

    // 5. S2C 0x26 KnockBack/Drag ignore MPS target coords and S2C 0x27 newly mapped states (no unhandled bump).
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2002,
            cmd_kind: NpcCommandKind::from(0x16),
            param_x: 777,
            param_y: 256,
            param_z: 20,
            extra: 0,
            skill_params: None,
        }),
        5,
    );
    let remote = world.get(remote_key).unwrap();
    assert_eq!(remote.doing, NpcDoing::KnockBack);
    assert_eq!(remote.target_mps, None);
    assert_eq!(remote.last_skill_id, 777);

    let unhandled_before = handler.stats.unhandled_subcommands;
    for st in [1u8, 2, 7, 8, 0x0a, 0x0d, 0x0f, 0x10, 0x11, 0x12, 0x13, 0x14] {
        deliver(
            &mut world,
            &mut handler,
            ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
                id: 2002,
                cmd_state: st,
                param1: 0,
                param2: 0,
                param3: 0,
                flag: 1,
            }),
            6,
        );
    }
    assert_eq!(handler.stats.unhandled_subcommands, unhandled_before);

    // 6. ankylose_speed_rate scaling + 2-tick post-sleep send_command debounce vs send_forced_command.
    world.prepare_action_durations(
        local_key,
        &[VisualClipMetadata {
            action: jx2_render::LogicalAction::Attack1,
            clip_name: "atk".to_string(),
            num_frames: 12,
            frame_interval_ms: 100.0,
            total_duration_ms: 1200.0,
            speed_percent: 100,
        }],
    );
    world
        .get_mut(local_key)
        .unwrap()
        .stat_sync
        .ankylose_speed_rate = 200;
    let resolved = world
        .get_mut(local_key)
        .unwrap()
        .resolve_command_duration(NpcDoing::Cast, None);
    assert!(resolved.frames > 0 && resolved.frames < 22);

    world.current_tick = 10;
    let _ = world.apply_local_sleep_bit_at(1001, true, 10);
    assert!(!world.active_local_effect_resource_ids().is_empty());
    let _ = world.apply_local_sleep_bit_at(1001, false, 15);
    assert!(world.active_local_effect_resource_ids().is_empty());
    world.current_tick = 16;
    assert!(!world
        .send_command(
            local_key,
            NpcCommand::Walk {
                target_mps_x: 500,
                target_mps_y: 500,
            },
        )
        .unwrap());
    assert!(world
        .send_forced_command(
            local_key,
            NpcCommand::Walk {
                target_mps_x: 500,
                target_mps_y: 500,
            },
        )
        .unwrap());
    world.current_tick = 17;
    assert!(world
        .send_command(
            local_key,
            NpcCommand::Walk {
                target_mps_x: 520,
                target_mps_y: 520,
            },
        )
        .unwrap());
}

#[test]
fn parity_23_03a_review_fixes_regression() {
    use jx2_protocol::npc::S2cNpcTagValueSync;
    use jx2_protocol::player::{S2cAttributeSetSync, S2cPlayerFactionSync, S2cPlayerSaveBlobSync};
    use jx2_world::NpcCommand;

    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    // Finding 5: S2C 0x41 arriving before S2C 0x23 mirrors onto bound entity,
    // and unbind(true) clears local_faction, collection_slots, local_charm_state, loaded_local_effect_3e.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::PlayerFactionSync(S2cPlayerFactionSync::new(9)),
        1,
    );
    assert_eq!(world.local_faction(), Some(9));
    deliver(&mut world, &mut handler, player_sync(1001, "Hero"), 1);
    let local_key = world.local_player.unwrap();
    assert_eq!(world.get(local_key).unwrap().stat_sync.faction, 9);

    let mut blob = [0u8; 1024];
    blob[..2].copy_from_slice(b"XY");
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::PlayerSaveBlobSync(Box::new(S2cPlayerSaveBlobSync::new(1, 2, blob))),
        1,
    );
    let _ = world.apply_local_sleep_bit_at(1001, true, 1);
    assert!(!world.active_local_effect_resource_ids().is_empty());

    world.unbind_local_player_counterpart(true);
    assert_eq!(world.local_faction(), None);
    assert_eq!(world.collection_slot(1), None);
    assert_eq!(world.local_charm_state(), CharmState::default());
    assert!(world.active_local_effect_resource_ids().is_empty());

    // Re-bind local player for remaining checks.
    deliver(&mut world, &mut handler, player_sync(1001, "Hero"), 2);
    let local_key = world.local_player.unwrap();

    // Finding 5b: S2C 0x24 state_flags bits 0x0008 (ride) and 0x1000 (stall) are Player-only.
    let mut monster_spawn = match npc_spawn(3003, (4 << 16) | 1, 128, 128, "M", 1, 1, 44, 4, 1) {
        ServerPacket::NpcNormalSync(n) => n,
        _ => unreachable!(),
    };
    monster_spawn.kind = 0; // non-player
    monster_spawn.state_flags = 0x1008;
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcNormalSync(monster_spawn),
        2,
    );
    let monster_key = world.get_by_dw_id(3003).unwrap();
    let monster = world.get(monster_key).unwrap();
    assert!(!monster.equipment.is_riding);
    assert!(!monster.hidden_by_state_flag);

    // Finding 1: S2C 0x34 tags (0x21, 0x6c/0x6d/0x7c/0x7d, 0x22, 0x66/0x67, 0x68, 0x71, 0x0b, 0x43).
    let prev_route = monster.route;
    let prev_extra2 = monster.equipment.extra_slots[2];
    let prev_extra4 = monster.equipment.extra_slots[4];
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 3003,
            pairs: vec![
                (0x21, (3 << 8) | 0xff), // low=255 -> current_camp=current_camp_from_camp(3)=1
                (0x6c, 111),             // set ac0[111]
                (0x7c, 222),             // set ae0[222]
                (0x22, 2),               // immobilize_root (bit 1) + attr 0xa8
                (0x66, 0x2345),          // ((0x2000)<<4) + 0x345 = 0x20345 -> attr 0x17d
                (0x67, 0xf123),          // ((0xf000)<<4) + 0x123 = 0xf0123 -> attr 0x17e
                (0x68, 2),               // bit 0 is 0 -> clear 0x4000_0000
                (0x71, 1),               // (value as i16) > 0 -> hidden_by_state_flag = true
                (0x0b, (-42i16) as u16), // (value as i16) < 0 -> id = value & 0x0fff -> extra_slots[1] = 0x0fd6
                (0x43, 20),              // attr 0xa2 = +20 -> ankylose_speed_rate = 120
            ],
        }),
        3,
    );
    let m = world.get(monster_key).unwrap();
    assert_eq!(m.route, prev_route);
    assert_eq!(m.camp, 3);
    assert_eq!(m.current_camp, 1);
    assert_eq!(m.equipment.extra_slots[2], prev_extra2);
    assert_eq!(m.equipment.extra_slots[4], prev_extra4);
    assert!(world
        .entity_state_effects_ac0(monster_key)
        .is_some_and(|s| s.contains(&111)));
    assert!(world
        .entity_state_effects_ae0(monster_key)
        .is_some_and(|s| s.contains(&222)));
    assert!(m.immobilize_root);
    assert_eq!(world.entity_attr(monster_key, 0xa8), Some(2));
    assert_eq!(world.entity_attr(monster_key, 0x17d), Some(0x2_0345));
    assert_eq!(world.entity_attr(monster_key, 0x17e), Some(0xf_0123));
    assert_eq!(m.entity_flags & 0x4000_0000, 0);
    assert!(m.hidden_by_state_flag);
    assert_eq!(m.equipment.extra_slots[0], (-42i16 as u16) & 0x0fff);
    assert_eq!(m.stat_sync.ankylose_speed_rate, 120);
    assert_eq!(world.entity_attr(monster_key, 0xa2), Some(20));

    // Tags 0x6d & 0x7d erase from ac0 & ae0, tag 0x71 <= 0 clears hidden_by_state_flag,
    // and negative tag 0x43 (-20) converts to 80% ankylose_speed_rate while keeping attr 0xa2 = -20.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 3003,
            pairs: vec![
                (0x6d, 111),
                (0x7d, 222),
                (0x71, (-1i16) as u16),
                (0x43, (-20i16) as u16),
            ],
        }),
        3,
    );
    assert!(world
        .entity_state_effects_ac0(monster_key)
        .is_none_or(|s| !s.contains(&111)));
    assert!(world
        .entity_state_effects_ae0(monster_key)
        .is_none_or(|s| !s.contains(&222)));
    let m = world.get(monster_key).unwrap();
    assert!(!m.hidden_by_state_flag);
    assert_eq!(m.stat_sync.ankylose_speed_rate, 80);
    assert_eq!(world.entity_attr(monster_key, 0xa2), Some(-20));

    // Attr 0xa2 via S2C 0x70 converts 0-based bonus to 100-based ankylose_speed_rate while keeping raw attr 0xa2.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::AttributeSetSync(S2cAttributeSetSync::new(3003, 0xa2, 20)),
        3,
    );
    assert_eq!(
        world
            .get(monster_key)
            .unwrap()
            .stat_sync
            .ankylose_speed_rate,
        120
    );
    assert_eq!(world.entity_attr(monster_key, 0xa2), Some(20));

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::AttributeSetSync(S2cAttributeSetSync::new(3003, 0xa2, -20)),
        3,
    );
    assert_eq!(
        world
            .get(monster_key)
            .unwrap()
            .stat_sync
            .ankylose_speed_rate,
        80
    );
    assert_eq!(world.entity_attr(monster_key, 0xa2), Some(-20));

    // Finding 3: S2C 0x27 cmd_state == 1 only stands for {SpecialSkill, RunAttack, Stand, Revive, RunAttackMagic, Pet}.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 3003,
            cmd_kind: NpcCommandKind::from(5), // Hurt
            param_x: 10,
            param_y: 0,
            param_z: 0,
            extra: 0,
            skill_params: None,
        }),
        4,
    );
    assert_eq!(world.get(monster_key).unwrap().doing, NpcDoing::Hurt);
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: 3003,
            cmd_state: 1,
            param1: 0,
            param2: 0,
            param3: 0,
            flag: 0,
        }),
        4,
    );
    assert_eq!(world.get(monster_key).unwrap().doing, NpcDoing::Hurt);

    // Advance ticks so Hurt finishes back to Stand before triggering 0x13 (RunAttackMagic), then verify 0x27 cmd_state == 1 stands it.
    for _ in 0..30 {
        world.step_single_tick(0);
    }
    assert_eq!(world.get(monster_key).unwrap().doing, NpcDoing::Stand);

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: 3003,
            cmd_state: 0x13, // RunAttackMagic
            param1: 0,
            param2: 0,
            param3: 0,
            flag: 0,
        }),
        4,
    );
    assert_eq!(
        world.get(monster_key).unwrap().doing,
        NpcDoing::RunAttackMagic
    );
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: 3003,
            cmd_state: 1,
            param1: 0,
            param2: 0,
            param3: 0,
            flag: 0,
        }),
        4,
    );
    assert_eq!(world.get(monster_key).unwrap().doing, NpcDoing::None);

    // S2C 0x27 cmd_state == 0x0f packs (param2 << 16) + param1 into skill_id and calls Attack.
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: 3003,
            cmd_state: 0x0f,
            param1: 42,
            param2: 5,
            param3: 0,
            flag: 0,
        }),
        4,
    );
    let m = world.get(monster_key).unwrap();
    assert_eq!(m.doing, NpcDoing::Attack);
    assert_eq!(m.last_skill_id, 42);
    assert_eq!(m.last_skill_level, 5);

    // Finding 3b: S2C 0x26 Drag ignores param_x/y/z (does not set target_mps) and S2C 0x26 updates world.current_tick & dispatches via send_forced_command.
    let sleep_tick = world.current_tick + 1;
    let wake_tick = sleep_tick + 5;
    let _ = world.apply_local_sleep_bit_at(1001, true, sleep_tick);
    let _ = world.apply_local_sleep_bit_at(1001, false, wake_tick);
    assert!(!world
        .send_command(
            local_key,
            NpcCommand::Jump {
                target_mps_x: 600,
                target_mps_y: 600,
            },
        )
        .unwrap());
    assert!(world
        .send_forced_command(
            local_key,
            NpcCommand::Walk {
                target_mps_x: 600,
                target_mps_y: 600,
            },
        )
        .unwrap());
    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 1001,
            cmd_kind: NpcCommandKind::from(0x0e), // SpecialSkill (accepted by local_player_accepts_command)
            param_x: 320,
            param_y: 480,
            param_z: 0,
            extra: 0,
            skill_params: None,
        }),
        wake_tick + 1,
    );
    assert_eq!(world.current_tick, wake_tick + 1);
    assert_eq!(world.get(local_key).unwrap().doing, NpcDoing::SpecialSkill);

    deliver(
        &mut world,
        &mut handler,
        ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 3003,
            cmd_kind: NpcCommandKind::from(0x17), // Drag
            param_x: 999,
            param_y: 888,
            param_z: 777,
            extra: 0,
            skill_params: None,
        }),
        17,
    );
    let m = world.get(monster_key).unwrap();
    assert_eq!(m.doing, NpcDoing::Drag);
    assert_eq!(m.target_mps, None);
}

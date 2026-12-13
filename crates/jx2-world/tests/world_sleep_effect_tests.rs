//! `TASK-11-06-61`: U-8 player sleep-effect state transitions (`0x25` bit 3 & `0x6d` bit 28)
//! and real `\settings\npcres\角色特效.txt` -> `\Image\effect\sfx\其他\睡眠.3e` resolution.

use std::path::Path;

use jx2_protocol::npc::{
    NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcMinSync, S2cNpcNormalSync,
    S2cNpcPosMinSync,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    unpack_effect_resource_id, FiveElementSeries, LocalPlayerEffectState, NpcEffectTable, NpcKind,
    NpcTemplate, NpcTemplateTable, RegionCoord, WorldState, WorldSyncHandler, PLAYER_FLAG_SLEEP,
    SLEEP_EFFECT_ID, SLEEP_EFFECT_RESOURCE_ID,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn test_world() -> WorldState {
    let mut table = NpcTemplateTable::empty();
    table.player_walk_speed = 8;
    table.player_run_speed = 16;
    table.insert(NpcTemplate {
        template_id: 4,
        name: "Dummy".to_string(),
        kind: NpcKind::MonsterLow,
        series_def: FiveElementSeries::Metal,
        series_atk: FiveElementSeries::Metal,
        life_max: 100,
        walk_speed: 6,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "木人桩".to_string(),
        replace_res: String::new(),
    });
    let mut world = WorldState::new(table);
    world.sync_world(0, RegionCoord::new(0, 0).region_id(), 0);
    world
}

fn deliver_wire(
    dispatcher: &mut ProtocolDispatcher,
    world: &mut WorldState,
    handler: &mut WorldSyncHandler,
    packet: ServerPacket,
    tick: u64,
) {
    let bytes = dispatcher.encode_s2c(&packet).expect("packet must encode");
    let decoded = dispatcher.decode_s2c(&bytes).expect("packet must decode");
    handler.handle_packet(world, &decoded, tick);
}

fn player_0x23(player_id: u32, name: &str) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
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
        state_flags: 0x0001,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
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

fn npc_0x24(id: u32, kind: u8, name: &str) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: 100,
            mps_y: 100,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: (4 << 16) | 1,
        kind,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_byte: 0,
        camp: 5,
        name: name.to_string(),
        ..Default::default()
    }))
}

fn pos_min_0x25(id: u32, sleep_bit: bool) -> ServerPacket {
    // Bit 4 = alive, bits 0..=2 = camp 5, bit 3 = sleep (`0x08`).
    let flags1 = 0x15 | if sleep_bit { 0x08 } else { 0x00 };
    ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
        id,
        position: PackedNpcPosition {
            mps_x: 100,
            mps_y: 100,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        flags1,
        flags2: 0,
    })
}

fn min_sync_0x6d(id: u32, bit28: bool) -> ServerPacket {
    ServerPacket::NpcMinSync(S2cNpcMinSync {
        id,
        life_percent: 100,
        dir: 0,
        flags: NpcMinFlags {
            bit14: false,
            bit15: true,
            value3: 2,
            flag2: 0,
            camp_raw: 0,
            bit28,
            bit29: false,
            bit30: false,
        },
    })
}

#[test]
fn player_sleep_effect_packet_paths_set_clear_idempotently() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut world = test_world();
    let mut handler = WorldSyncHandler::new();

    assert_eq!(world.local_effect_state(), LocalPlayerEffectState::Unowned);

    // Spawn local slot-1 player (0x23) plus remote 0x24 player/monster/dialoger.
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        player_0x23(7, "Hero"),
        0,
    );
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        npc_0x24(10, 5, "RemotePlayer"),
        0,
    );
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        npc_0x24(11, 4, "Monster"),
        0,
    );
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        npc_0x24(12, 6, "Dialoger"),
        0,
    );

    assert_eq!(
        world.local_effect_state(),
        LocalPlayerEffectState::new_clear(7)
    );
    assert!(!world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (0, 0));

    // (a) Clear -> set on 0x25 increments attach_count to 1 and sets PLAYER_FLAG_SLEEP.
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        pos_min_0x25(7, true),
        1,
    );
    assert!(world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (1, 0));
    assert!(matches!(
        world.local_effect_state(),
        LocalPlayerEffectState::Owned {
            owner_dw_id: 7,
            player_flags_668c,
            ..
        } if (player_flags_668c & PLAYER_FLAG_SLEEP) == PLAYER_FLAG_SLEEP
    ));

    // (b) Repeated set on 0x25 and 0x6d produces 0 new transitions.
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        pos_min_0x25(7, true),
        2,
    );
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        min_sync_0x6d(7, true),
        3,
    );
    assert!(world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (1, 0));

    // (c) Clear on 0x6d increments detach_count to 1 and clears sleep_active.
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        min_sync_0x6d(7, false),
        4,
    );
    assert!(!world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (1, 1));
    assert!(matches!(
        world.local_effect_state(),
        LocalPlayerEffectState::Owned {
            owner_dw_id: 7,
            player_flags_668c,
            ..
        } if (player_flags_668c & PLAYER_FLAG_SLEEP) == 0
    ));

    // (d) Repeated clear produces 0 new transitions.
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        min_sync_0x6d(7, false),
        5,
    );
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        pos_min_0x25(7, false),
        6,
    );
    assert!(!world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (1, 1));

    // (e) Set via 0x6d -> clear via 0x25 works identically.
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        min_sync_0x6d(7, true),
        7,
    );
    assert!(world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (2, 1));
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        pos_min_0x25(7, false),
        8,
    );
    assert!(!world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (2, 2));

    // (f) Same-ID 0x23 refresh preserves active sleep state while a new local dw_id resets it.
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        pos_min_0x25(7, true),
        9,
    );
    assert!(world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (3, 2));
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        player_0x23(7, "Hero"),
        10,
    );
    assert_eq!(world.local_effect_state().owner_dw_id(), Some(7));
    assert!(world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (3, 2));

    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        player_0x23(8, "HeroAlt"),
        11,
    );
    assert_eq!(
        world.local_effect_state(),
        LocalPlayerEffectState::new_clear(8)
    );
    assert!(!world.local_effect_state().sleep_active());
    assert_eq!(world.local_effect_state().transition_counts(), (0, 0));

    // (g) VerifiedAbsent remote 0x24 player/monster/dialoger leave counts at 0 and unapplied_* == 0.
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        pos_min_0x25(10, true),
        12,
    );
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        min_sync_0x6d(10, true),
        13,
    );
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        pos_min_0x25(11, true),
        14,
    );
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        min_sync_0x6d(11, true),
        15,
    );
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        pos_min_0x25(12, true),
        16,
    );
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        min_sync_0x6d(12, true),
        17,
    );
    assert_eq!(world.local_effect_state().transition_counts(), (0, 0));
    assert_eq!(handler.stats.unapplied_player_state_bit3, 0);
    assert_eq!(handler.stats.unapplied_player_state_bit28, 0);

    // (h) Unavailable kind-5 entity (spawned via WorldState::spawn_entity) increments
    // `unapplied_player_state_bit3` and `unapplied_player_state_bit28`.
    let mut unavailable_seed = world.get(world.get_by_dw_id(10).unwrap()).unwrap().clone();
    unavailable_seed.dw_id = 99;
    unavailable_seed.kind = NpcKind::Player;
    world.spawn_entity(unavailable_seed).unwrap();
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        pos_min_0x25(99, true),
        18,
    );
    deliver_wire(
        &mut dispatcher,
        &mut world,
        &mut handler,
        min_sync_0x6d(99, true),
        19,
    );
    assert_eq!(handler.stats.unapplied_player_state_bit3, 1);
    assert_eq!(handler.stats.unapplied_player_state_bit28, 1);
    assert_eq!(world.local_effect_state().transition_counts(), (0, 0));
}

#[test]
fn real_sleep_effect_table_and_3e_asset_parse_cleanly() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-11-06-61: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings.pak", "image.pak"] {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-11-06-61: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-11-06-61: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }

    assert_eq!(
        unpack_effect_resource_id(SLEEP_EFFECT_RESOURCE_ID),
        Some((2, true, SLEEP_EFFECT_ID))
    );
    assert_eq!(SLEEP_EFFECT_ID, 934);

    let table = NpcEffectTable::from_vfs(&vfs)
        .expect("TASK-11-06-61: \\settings\\npcres\\角色特效.txt must load from settings.pak");
    assert_eq!(
        table.path_for_id(SLEEP_EFFECT_ID),
        Some(r"\Image\effect\sfx\其他\睡眠.3e")
    );

    let (resolved_path, effect) = table
        .load_effect_3e(&vfs, SLEEP_EFFECT_RESOURCE_ID)
        .expect("TASK-11-06-61: \\Image\\effect\\sfx\\其他\\睡眠.3e must load and parse");
    assert_eq!(resolved_path, r"\Image\effect\sfx\其他\睡眠.3e");
    assert!(
        !effect.emitters.is_empty(),
        "sleep .3e effect must declare at least one emitter"
    );
    assert!(
        effect.frame_rate.is_finite(),
        "sleep .3e effect frame_rate must be finite, got {}",
        effect.frame_rate
    );
}

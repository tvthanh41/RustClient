//! `TASK-22-33B`: end-to-end `S2C 0x34` / `S2C 0x24` player equipment appearance
//! sync into `EntityEquipment::ids`, `VisualRequestKey::Player`, and `build_player_visual`.

use std::path::Path;
use std::sync::Arc;

use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcTagValueSync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_render::{LogicalAction, NpcResRegistry, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    build_player_visual, load_npc_registry, EntityEquipment, EntityVisualModel, NpcDoing,
    NpcTemplateTable, PlayerVisualRequest, VisualRequestKey, WorldEntity, WorldRenderBridge,
    WorldSimulation, WorldState, WorldSyncHandler,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-22-33B: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-22-33B: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-22-33B: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn real_registry(vfs: &VirtualFileSystem) -> NpcResRegistry {
    load_npc_registry(vfs).expect("TASK-22-33B: 人物类型/npcres tables must load")
}

fn deliver(
    dispatcher: &mut ProtocolDispatcher,
    handler: &mut WorldSyncHandler,
    world: &mut WorldState,
    packet: ServerPacket,
    tick: u64,
) {
    let bytes = dispatcher
        .encode_s2c(&packet)
        .expect("packet should encode");
    let decoded = dispatcher.decode_s2c(&bytes).expect("packet should decode");
    handler.handle_packet(world, &decoded, tick);
}

fn setup_world_with_player(
    templates: NpcTemplateTable,
) -> (WorldState, WorldSyncHandler, ProtocolDispatcher) {
    let mut world = WorldState::new(templates);
    let mut handler = WorldSyncHandler::new();
    let mut dispatcher = ProtocolDispatcher::new();

    deliver(
        &mut dispatcher,
        &mut handler,
        &mut world,
        ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: ACTIVE_CENTER.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
        1,
    );
    deliver(
        &mut dispatcher,
        &mut handler,
        &mut world,
        ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
            sex: u8::from(RoleSex::Male),
            figure: 0,
            level: 42,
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
            map_x: ACTIVE_MPS.0,
            map_y: ACTIVE_MPS.1,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "EquipHero".to_string(),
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
        })),
        2,
    );

    (world, handler, dispatcher)
}

fn send_tags(
    dispatcher: &mut ProtocolDispatcher,
    handler: &mut WorldSyncHandler,
    world: &mut WorldState,
    npc_id: u32,
    pairs: Vec<(u16, u16)>,
    tick: u64,
) {
    deliver(
        dispatcher,
        handler,
        world,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync { npc_id, pairs }),
        tick,
    );
}

fn entity_by_id(world: &WorldState, dw_id: u32) -> &WorldEntity {
    let key = world.get_by_dw_id(dw_id).expect("entity must exist");
    world.get(key).expect("entity slot must exist")
}

#[test]
fn tag_04_value_19_sets_weapon_and_zero_clears() {
    let (mut world, mut handler, mut dispatcher) =
        setup_world_with_player(NpcTemplateTable::empty());

    send_tags(
        &mut dispatcher,
        &mut handler,
        &mut world,
        LOCAL_PLAYER_ID,
        vec![(0x04, 19)],
        3,
    );
    let ids = entity_by_id(&world, LOCAL_PLAYER_ID).equipment.ids;
    assert_eq!(ids.weapon, 19);
    assert_eq!(ids.weapon_hand_mode, 0);

    send_tags(
        &mut dispatcher,
        &mut handler,
        &mut world,
        LOCAL_PLAYER_ID,
        vec![(0x04, 0)],
        4,
    );
    let ids = entity_by_id(&world, LOCAL_PLAYER_ID).equipment.ids;
    assert_eq!(ids.weapon, 0);
    assert_eq!(ids.weapon_hand_mode, 0);
}

#[test]
fn tag_04_hand_mode_bits() {
    let (mut world, mut handler, mut dispatcher) =
        setup_world_with_player(NpcTemplateTable::empty());

    send_tags(
        &mut dispatcher,
        &mut handler,
        &mut world,
        LOCAL_PLAYER_ID,
        vec![(0x04, 0x8000 | 19)],
        3,
    );
    let ids = entity_by_id(&world, LOCAL_PLAYER_ID).equipment.ids;
    assert_eq!(ids.weapon, 19);
    assert_eq!(ids.weapon_hand_mode, 2);

    send_tags(
        &mut dispatcher,
        &mut handler,
        &mut world,
        LOCAL_PLAYER_ID,
        vec![(0x04, 0x4000 | 19)],
        4,
    );
    let ids = entity_by_id(&world, LOCAL_PLAYER_ID).equipment.ids;
    assert_eq!(ids.weapon, 19);
    assert_eq!(ids.weapon_hand_mode, 1);

    send_tags(
        &mut dispatcher,
        &mut handler,
        &mut world,
        LOCAL_PLAYER_ID,
        vec![(0x04, 0x01ff)],
        5,
    );
    let ids = entity_by_id(&world, LOCAL_PLAYER_ID).equipment.ids;
    assert_eq!(ids.weapon, 0);
    assert_eq!(ids.weapon_hand_mode, 0);
}

#[test]
fn tags_08_and_09_suppress_coat_slots() {
    let (mut world, mut handler, mut dispatcher) =
        setup_world_with_player(NpcTemplateTable::empty());

    send_tags(
        &mut dispatcher,
        &mut handler,
        &mut world,
        LOCAL_PLAYER_ID,
        vec![(0x05, 5), (0x09, 7)],
        3,
    );
    let ids = entity_by_id(&world, LOCAL_PLAYER_ID).equipment.ids;
    assert_eq!(ids.coat_head, 5);
    assert_eq!(ids.coat_body, 7);
    assert_eq!(ids.coat_leg, -1);

    send_tags(
        &mut dispatcher,
        &mut handler,
        &mut world,
        LOCAL_PLAYER_ID,
        vec![(0x08, 7)],
        4,
    );
    let ids = entity_by_id(&world, LOCAL_PLAYER_ID).equipment.ids;
    assert_eq!(ids.coat_head, -1);
    assert_eq!(ids.coat_body, 7);
    assert_eq!(ids.coat_leg, -1);

    send_tags(
        &mut dispatcher,
        &mut handler,
        &mut world,
        LOCAL_PLAYER_ID,
        vec![(0x08, 0)],
        5,
    );
    let ids = entity_by_id(&world, LOCAL_PLAYER_ID).equipment.ids;
    assert_eq!(ids.coat_head, 0);
    assert_eq!(ids.coat_body, 0);
    assert_eq!(ids.coat_leg, 0);
}

#[test]
fn tag_03_sets_is_riding() {
    let (mut world, mut handler, mut dispatcher) =
        setup_world_with_player(NpcTemplateTable::empty());
    assert!(!entity_by_id(&world, LOCAL_PLAYER_ID).equipment.is_riding);

    send_tags(
        &mut dispatcher,
        &mut handler,
        &mut world,
        LOCAL_PLAYER_ID,
        vec![(0x03, 1)],
        3,
    );
    let equip = &entity_by_id(&world, LOCAL_PLAYER_ID).equipment;
    assert_eq!(equip.ids.horse, 1);
    assert!(equip.is_riding);

    send_tags(
        &mut dispatcher,
        &mut handler,
        &mut world,
        LOCAL_PLAYER_ID,
        vec![(0x03, 0)],
        4,
    );
    let equip = &entity_by_id(&world, LOCAL_PLAYER_ID).equipment;
    assert_eq!(equip.ids.horse, 0);
    assert!(!equip.is_riding);
}

#[test]
fn s2c_24_kind5_populates_figure_and_ids() {
    let (mut world, mut handler, mut dispatcher) =
        setup_world_with_player(NpcTemplateTable::empty());
    let remote_player_id = 0x2002;
    let wire_figure = 2i8;

    deliver(
        &mut dispatcher,
        &mut handler,
        &mut world,
        ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: remote_player_id,
            position: PackedNpcPosition {
                mps_x: ACTIVE_MPS.0 as u32,
                mps_y: ACTIVE_MPS.1 as u32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: 5,
            series: wire_figure,
            equipment: NpcNormalEquipRaw {
                slots_19_21: [101, 0, 102, 0, 19],
                packed_23: 0,
                param_25: 0,
                equip_byte_27: 0,
                equip_word_28: 103,
                equip_word_2a: 0,
                equip_word_2c: 0,
                extra_slots: [0; 6],
            },
            state_flags: 0,
            state_byte: 0,
            stats_3d_41: [0; 5],
            camp: 1,
            command_params: [0; 5],
            aux_flags_57_5d: [0; 7],
            linked_npc_ids: [0; 5],
            master_id: 0,
            tong_banner_raw: 0,
            tong_name_id: 0,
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
            name: "RemoteHero".to_string(),
        })),
        3,
    );

    let remote = entity_by_id(&world, remote_player_id);
    assert_eq!(remote.figure, wire_figure as u8);
    assert_eq!(remote.equipment.ids.head, 101);
    assert_eq!(remote.equipment.ids.coat_head, 0);
    assert_eq!(remote.equipment.ids.body, 102);
    assert_eq!(remote.equipment.ids.coat_body, 0);
    assert_eq!(remote.equipment.ids.weapon, 19);
    assert_eq!(remote.equipment.ids.weapon_hand_mode, 0);
    assert_eq!(remote.equipment.ids.leg, 103);
    assert_eq!(remote.equipment.ids.coat_leg, 0);
    assert_eq!(remote.equipment.ids.horse, 0);
    assert!(remote.equipment.ids.show_coat);
    assert!(!remote.equipment.is_riding);
}

#[test]
fn visual_request_key_changes_with_equipment() {
    let vfs = real_vfs();
    let registry = real_registry(&vfs);
    let templates = NpcTemplateTable::from_vfs(&vfs).expect("npcs.txt must load");
    let (mut world, mut handler, mut dispatcher) = setup_world_with_player(templates);
    let mut bridge = WorldRenderBridge::with_registry(Arc::clone(&vfs), registry);

    let player_key = world
        .get_by_dw_id(LOCAL_PLAYER_ID)
        .expect("local player must exist");
    let key_before = VisualRequestKey::from_entity(
        world.get(player_key).expect("player entity"),
        &world.templates,
    );

    bridge.advance_visuals(&world, 16.0);
    match &bridge.get_visual(player_key).expect("initial visual").model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(paperdoll.right_weapon.is_none());
            assert!(paperdoll.left_weapon.is_none());
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }

    send_tags(
        &mut dispatcher,
        &mut handler,
        &mut world,
        LOCAL_PLAYER_ID,
        vec![(0x04, 19)],
        3,
    );
    let key_after = VisualRequestKey::from_entity(
        world.get(player_key).expect("player entity"),
        &world.templates,
    );
    assert_ne!(key_before, key_after);

    bridge.advance_visuals(&world, 16.0);
    let rebuilt = bridge.get_visual(player_key).expect("rebuilt visual");
    assert_eq!(rebuilt.request_key, key_after);
    match &rebuilt.model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            assert!(paperdoll.right_weapon.is_some());
            assert!(paperdoll.left_weapon.is_none());
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }
}

#[test]
fn build_player_visual_uses_equipment_ids() {
    let vfs = real_vfs();
    let registry = real_registry(&vfs);

    let mut armed = EntityEquipment::default();
    armed.ids.weapon = 19;
    armed.ids.weapon_hand_mode = 0;
    let built_weapon = build_player_visual(
        &vfs,
        &registry,
        &PlayerVisualRequest {
            figure: 0,
            sex: 1,
            mounted: false,
            equipment: &armed,
            action: LogicalAction::NormalStand,
            skill_clip: None,
            speed_percent_override: None,
        },
    )
    .expect("weapon 19 visual must build");
    assert!(built_weapon.paperdoll.right_weapon.is_some());
    assert!(built_weapon.paperdoll.left_weapon.is_none());

    let mut suppressed_head = EntityEquipment::default();
    suppressed_head.ids.coat_head = -1;
    suppressed_head.ids.show_coat = true;
    let built_suppressed = build_player_visual(
        &vfs,
        &registry,
        &PlayerVisualRequest {
            figure: 0,
            sex: 1,
            mounted: false,
            equipment: &suppressed_head,
            action: LogicalAction::NormalStand,
            skill_clip: None,
            speed_percent_override: None,
        },
    )
    .expect("suppressed coat_head visual must build");
    assert!(built_suppressed.paperdoll.head.is_none());
    assert!(built_suppressed.paperdoll.body.is_some());
    assert!(built_suppressed.paperdoll.leg.is_some());
}

#[test]
fn tag_04_weapon_change_refreshes_action_durations() {
    let vfs = real_vfs();
    let mut sim =
        WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut dispatcher = ProtocolDispatcher::new();

    let feed =
        |sim: &mut WorldSimulation, dispatcher: &mut ProtocolDispatcher, pkt: ServerPacket| {
            let bytes = dispatcher.encode_s2c(&pkt).expect("packet must encode");
            assert!(
                sim.feed_network_frame(&bytes),
                "packet must decode and apply cleanly"
            );
        };

    feed(
        &mut sim,
        &mut dispatcher,
        ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: ACTIVE_CENTER.region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed(
        &mut sim,
        &mut dispatcher,
        ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
            sex: u8::from(RoleSex::Male),
            figure: 0,
            level: 42,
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
            map_x: ACTIVE_MPS.0,
            map_y: ACTIVE_MPS.1,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "EquipHero".to_string(),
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
        })),
    );

    let unarmed_durations = entity_by_id(&sim.world, LOCAL_PLAYER_ID).action_durations;
    assert!(unarmed_durations.frames_for(NpcDoing::Stand).is_some());

    // Equip weapon row 19 via S2C 0x34 tag 0x04 and verify action_durations refreshes.
    feed(
        &mut sim,
        &mut dispatcher,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x04, 19)],
        }),
    );
    let armed = entity_by_id(&sim.world, LOCAL_PLAYER_ID);
    assert_eq!(armed.equipment.ids.weapon, 19);
    let armed_durations = armed.action_durations;
    assert!(armed_durations.frames_for(NpcDoing::Stand).is_some());
    assert_ne!(
        unarmed_durations, armed_durations,
        "equipping weapon 19 via tag 0x04 must refresh player action_durations"
    );

    // Unequip via tag 0x04 value 0 and verify durations restore to the unarmed table.
    feed(
        &mut sim,
        &mut dispatcher,
        ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x04, 0)],
        }),
    );
    let re_unarmed = entity_by_id(&sim.world, LOCAL_PLAYER_ID);
    assert_eq!(re_unarmed.equipment.ids.weapon, 0);
    assert_eq!(
        re_unarmed.action_durations, unarmed_durations,
        "unequipping via tag 0x04 value 0 must restore unarmed action_durations"
    );
}

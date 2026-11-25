//! Seam tests for `0x24` `S2cNpcNormalSync` initial doing state and frame budgets.

use jx2_protocol::npc::{PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_render::LogicalAction;
use jx2_world::{
    FiveElementSeries, NpcDoing, NpcKind, NpcTemplate, NpcTemplateTable, RegionCoord,
    VisualClipMetadata, WorldState, WorldSyncHandler,
};

fn test_templates() -> NpcTemplateTable {
    let mut table = NpcTemplateTable::empty();
    table.player_walk_speed = 8;
    table.player_run_speed = 16;
    table.insert(NpcTemplate {
        template_id: 4,
        name: "WoodDummy".to_string(),
        kind: NpcKind::MonsterLow,
        series_def: FiveElementSeries::Metal,
        series_atk: FiveElementSeries::Metal,
        life_max: 120,
        walk_speed: 6,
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

/// Encodes a typed packet to its wire frame, decodes it again through the dispatcher,
/// and applies it via `WorldSyncHandler::handle_packet`.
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

#[test]
fn npc_normal_initial_corpse_command_uses_zero_frame_budget() {
    let mut world = test_world();
    let mut handler = WorldSyncHandler::default();

    let packet = ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id: 700,
        position: PackedNpcPosition {
            mps_x: 64,
            mps_y: 64,
            life_percent: 0,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: (4 << 16) | 1,
        kind: 3,
        series: 0,
        state_byte: 6,
        camp: 5,
        name: "CorpseNpc".to_string(),
        ..Default::default()
    }));

    deliver(&mut world, &mut handler, packet.clone(), 0);

    let key = world.get_by_dw_id(700).expect("entity 700 should exist");
    let entity = world.get(key).expect("entity 700 should exist");
    assert_eq!(entity.initial_command_id, 9);
    assert_eq!(entity.doing, NpcDoing::Corpse);
    assert_eq!(entity.total_frames, 0);
    assert_eq!(entity.duration_fallbacks, 0);

    for _ in 0..5 {
        world
            .step_entity_fsm(key)
            .expect("step_entity_fsm should succeed");
    }
    let entity = world.get(key).expect("entity 700 should exist");
    assert_eq!(entity.doing, NpcDoing::Corpse);
    assert_eq!(entity.cur_frame, 0);

    world.prepare_action_durations(
        key,
        &[VisualClipMetadata {
            action: LogicalAction::Death,
            clip_name: "死亡01".to_string(),
            num_frames: 9,
            frame_interval_ms: 155.55556,
            total_duration_ms: 1400.0,
            speed_percent: 100,
        }],
    );

    deliver(&mut world, &mut handler, packet, 1);

    let entity = world.get(key).expect("entity 700 should exist");
    assert_eq!(entity.doing, NpcDoing::Corpse);
    assert_eq!(entity.total_frames, 0);
    assert_eq!(entity.duration_fallbacks, 0);
}

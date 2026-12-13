use jx2_protocol::{PackedNpcPosition, S2cNpcNormalSync, S2cNpcSyncWithoutPos, ServerPacket};
use jx2_world::{
    FiveElementSeries, NpcKind, NpcTemplate, NpcTemplateTable, WorldState, WorldSyncHandler,
};

fn table_with_caibang_master(template_id: u16) -> NpcTemplateTable {
    let mut table = NpcTemplateTable::empty();
    table.insert(NpcTemplate {
        template_id,
        name: "Cái Bang chưởng môn".to_string(),
        kind: NpcKind::Dialoger,
        series_def: FiveElementSeries::Fire,
        series_atk: FiveElementSeries::Fire,
        life_max: 1000,
        walk_speed: 6,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "caibang_zhangmen".to_string(),
        replace_res: String::new(),
    });
    table
}

#[test]
fn s2c_0x24_hash_setting_idx_spawns_real_template() {
    let inserted_id = 42u16;
    let mut world = WorldState::new(table_with_caibang_master(inserted_id));
    let mut handler = WorldSyncHandler::new();

    let packet = S2cNpcNormalSync {
        id: 7001,
        position: PackedNpcPosition {
            mps_x: 51200,
            mps_y: 102400,
            dir: 0,
            flag_bit30: false,
            life_percent: 100,
        },
        npc_setting_idx: 0x58e3_7c65,
        kind: 6,
        name: "Cái Bang chưởng môn".to_string(),
        ..Default::default()
    };

    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcNormalSync(Box::new(packet)),
        1,
    );

    let key = world
        .get_by_dw_id(7001)
        .expect("S2C 0x24 must spawn NPC for hashed setting_idx");
    let entity = world.get(key).expect("spawned entity must exist");
    assert_eq!(entity.template_id, inserted_id);
    assert!(!entity.npc_res_type.is_empty());
    assert_eq!(entity.npc_res_type, "caibang_zhangmen");
    assert_eq!(entity.level, 1);
}

#[test]
fn s2c_0x40_hash_setting_idx_spawns_real_template() {
    let inserted_id = 42u16;
    let mut world = WorldState::new(table_with_caibang_master(inserted_id));
    let mut handler = WorldSyncHandler::new();

    let packet = S2cNpcSyncWithoutPos {
        id: 7002,
        npc_setting_idx: 0x58e3_7c65,
        mps_x: 51200,
        mps_y: 102400,
        life_percent: 100,
        duration_s: 30,
        state_raw: [0; 8],
    };

    handler.handle_packet(&mut world, &ServerPacket::NpcSyncWithoutPos(packet), 1);

    let key = world
        .get_by_dw_id(7002)
        .expect("S2C 0x40 must spawn NPC for hashed setting_idx");
    let entity = world.get(key).expect("spawned entity must exist");
    assert_eq!(entity.template_id, inserted_id);
    assert!(!entity.npc_res_type.is_empty());
    assert_eq!(entity.npc_res_type, "caibang_zhangmen");
    assert_eq!(entity.level, 1);
}

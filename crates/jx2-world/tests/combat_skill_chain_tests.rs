use jx2_combat::{SkillCombatRow, SkillDef};
use jx2_world::{
    EntityEquipment, EntityKey, FiveElementSeries, MapCellCoord, NpcDoing, NpcKind,
    NpcTemplateTable, PlayerNormalSyncMirror, RegionCoord, WorldEntity, WorldState,
};

fn create_test_world() -> (WorldState, EntityKey) {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.sync_world(0, RegionCoord::new(0, 0).region_id(), 0);
    let entity = WorldEntity {
        key: EntityKey::default(),
        dw_id: 1001,
        template_id: 1,
        level: 10,
        sex: 1,
        figure: 0,
        kind: NpcKind::Player,
        series: FiveElementSeries::Metal,
        camp: 1,
        route: 0,
        current_camp: 1,
        name: "Caster".into(),
        title: String::new(),
        tong_name: String::new(),
        tong_title: String::new(),
        tong_figure: 0,
        tong_flag: 0,
        stall_name: String::new(),
        secondary_name: String::new(),
        stall_state: 0,
        custom_text_title_enabled: false,
        npc_res_type: String::new(),
        walk_speed: 8,
        run_speed: 16,
        jump_speed: 20,
        life_percent: 100,
        equipment: EntityEquipment::default(),
        dir: 0,
        knockback_speed: 0,
        map_z: 0,
        stature_offset: 0,
        doing: NpcDoing::Stand,
        cur_frame: 0,
        total_frames: 0,
        action_durations: Default::default(),
        duration_fallbacks: 0,
        target_mps: None,
        spatial: MapCellCoord::default(),
        region_slot: None,
        last_active_tick: None,
        entity_flags: 0,
        hidden_by_state_flag: false,
        attr_c1: 0,
        attr_c2: 0,
        misc_flags_f0: 0,
        duration_ticks: 0,
        min_flags: Default::default(),
        subworld_index: 0,
        mode_val: 0,
        doing_hint: 0,
        hint_value: 0,
        aux_33dc: 0,
        initial_command_id: 0,
        initial_command_params: [0; 5],
        last_skill_id: 0,
        last_skill_level: 0,
        last_attack_target: None,
        player_normal_sync_mirror: PlayerNormalSyncMirror::default(),
        master: Default::default(),
        linked: Default::default(),
        custom_camp: None,
        relation_byte_210: None,
        relation_mode_211: None,
        relation_submode_212: None,
        tong_name_id: None,
        local_path_finder: Default::default(),
        run_mode: false,
        immobilize_root: false,
        allow_high_speed: false,
        active_cast: None,
        leap: None,
        rush: None,
        cast_seq_counter: 0,
        overhead_feedback: Default::default(),
        effective_damage: Default::default(),
        stat_sync: Default::default(),
        vital_sync: Default::default(),
        quest_marker: None,
        chat_bubble: None,
        reputation: 0,
        charm: 0,
        reborn_hi: 0,
        cultural_hi: 0,
        owned_titles: Vec::new(),
        active_title: None,
        burst_speed_rate: 100,
        ib_gold_coin: 0,
        collection_coin: 0,
        npc_35e0_params: (0, 0, 0),
        player_data_1519c: 0,
        player_data_6668: 0,
        player_data_6674: 0,
        player_field_200: 0,
        npc_flag_3a1c: false,
        npc_field_3a20: 0,
    };
    let key = world.spawn_entity(entity).expect("spawn caster");
    world.local_player = Some(key);
    (world, key)
}

fn insert_skill(
    world: &mut WorldState,
    id: u16,
    skill_type: i32,
    next_skill_id: u16,
    next_skill_wait_time: i32,
) {
    world.skills.insert(SkillDef {
        id,
        skill_type,
        style1: 0,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    world.skills.insert_combat_row(
        id,
        SkillCombatRow {
            next_skill_id,
            next_skill_wait_time,
            ..SkillCombatRow::default()
        },
    );
}

#[test]
fn next_skill_chain_advances_type13_within_wait_time_and_resets_on_expiry() {
    let (mut world, key) = create_test_world();
    let (skill_a, skill_b, skill_c) = (60101u16, 60102u16, 60103u16);
    insert_skill(&mut world, skill_a, 13, skill_b, 10);
    insert_skill(&mut world, skill_b, 13, skill_c, 10);
    insert_skill(&mut world, skill_c, 13, 0, 0);

    world.current_tick = 100;
    assert_eq!(world.resolve_combo_cast_skill(key, skill_a), skill_a);

    world.record_combo_chain_window(key, skill_a, skill_a, 3);
    world.current_tick = 110;
    assert_eq!(world.resolve_combo_cast_skill(key, skill_a), skill_b);

    world.record_combo_chain_window(key, skill_a, skill_b, 3);
    world.current_tick = 120;
    assert_eq!(world.resolve_combo_cast_skill(key, skill_a), skill_c);

    // Terminal step C clears the window back to root A.
    world.record_combo_chain_window(key, skill_a, skill_c, 3);
    assert_eq!(world.resolve_combo_cast_skill(key, skill_a), skill_a);

    // Re-arm and verify expiry strictly after expire_tick falls back to A.
    world.record_combo_chain_window(key, skill_a, skill_a, 3);
    world.current_tick = 130;
    assert_eq!(world.resolve_combo_cast_skill(key, skill_a), skill_b);
    world.current_tick = 131;
    assert_eq!(world.resolve_combo_cast_skill(key, skill_a), skill_a);
}

#[test]
fn next_skill_chain_ignores_non_type13_skills() {
    let (mut world, key) = create_test_world();
    let (skill_a, skill_b) = (60111u16, 60112u16);
    insert_skill(&mut world, skill_a, 1, skill_b, 20);
    insert_skill(&mut world, skill_b, 1, 0, 0);

    world.current_tick = 50;
    world.record_combo_chain_window(key, skill_a, skill_a, 1);
    world.current_tick = 55;
    assert_eq!(world.resolve_combo_cast_skill(key, skill_a), skill_a);
}

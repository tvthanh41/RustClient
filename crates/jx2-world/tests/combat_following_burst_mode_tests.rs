//! `TASK-13-22-03`: Unit tests for `WorldState::try_interrupt_following_burst_mode`.

use jx2_combat::{SkillCombatRow, SkillDef};
use jx2_protocol::WireAttackTarget;
use jx2_world::{
    ActiveCastState, EntityEquipment, EntityKey, FiveElementSeries, MapCellCoord, NpcCommand,
    NpcDoing, NpcKind, NpcTemplateTable, PlayerNormalSyncMirror, RegionCoord, RushState,
    WorldEntity, WorldState,
};

fn create_world_with_caster() -> (WorldState, EntityKey) {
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

fn insert_skill_pair(world: &mut WorldState, parent_id: u16, follow_id: u16, burst_mode: i32) {
    world.skills.insert(SkillDef {
        id: parent_id,
        skill_type: 1,
        style1: 1,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    world.skills.insert_combat_row(
        parent_id,
        SkillCombatRow {
            burst_time: 10,
            burst_speed: 100,
            ankylose_time: 0,
            following_skill_id: follow_id,
            following_skill_burst_mode: burst_mode,
            following_skill_target_type: 0,
            ..SkillCombatRow::default()
        },
    );
    world.skills.insert(SkillDef {
        id: follow_id,
        skill_type: 1,
        style1: 1,
        route: 0,
        max_level: 10,
        max_expand_level: 10,
    });
    world.skills.insert_combat_row(
        follow_id,
        SkillCombatRow {
            burst_time: 5,
            burst_speed: 100,
            ankylose_time: 0,
            ..SkillCombatRow::default()
        },
    );
}

#[test]
fn burst_mode_1_same_skill_interrupt_snaps_to_release_and_chains_following_skill() {
    let (mut world, key) = create_world_with_caster();
    insert_skill_pair(&mut world, 44, 519, 1);

    {
        let entity = world.get_mut(key).expect("caster");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 160,
            target_y: 100,
            frames: Some(10),
        }));
        entity.cur_frame = 2;
        entity.last_skill_id = 44;
        let cast_seq = entity.allocate_cast_seq();
        entity.active_cast = Some(ActiveCastState {
            skill_id: 44,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 160, y: 100 },
            release_frame: 10,
            total_frames: 10,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq,
            chain_depth: 0,
        });
        entity.rush = Some(RushState {
            speed_mps_per_tick: 32,
            allow_pass_target: false,
            target_mps: (160, 100),
        });
    }

    assert!(world.try_interrupt_following_burst_mode(key, 44));
    {
        let entity = world.get(key).expect("caster");
        assert_eq!(entity.cur_frame, 10);
        assert!(entity.rush.is_none());
    }

    // One FSM step releases skill 44 and chains into following skill 519.
    let _ = world.step_entity_fsm(key);
    let entity = world.get(key).expect("caster");
    assert_eq!(entity.doing, NpcDoing::Attack);
    assert_eq!(entity.last_skill_id, 519);
    assert_eq!(entity.active_cast.expect("chained cast").skill_id, 519);
}

#[test]
fn burst_mode_0_and_different_skill_id_do_not_snap() {
    let (mut world, key) = create_world_with_caster();
    insert_skill_pair(&mut world, 30235, 993, 0);
    insert_skill_pair(&mut world, 44, 519, 1);

    {
        let entity = world.get_mut(key).expect("caster");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 160,
            target_y: 100,
            frames: Some(10),
        }));
        entity.cur_frame = 2;
        entity.last_skill_id = 30235;
        let cast_seq = entity.allocate_cast_seq();
        entity.active_cast = Some(ActiveCastState {
            skill_id: 30235,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 160, y: 100 },
            release_frame: 10,
            total_frames: 10,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq,
            chain_depth: 0,
        });
    }
    assert!(!world.try_interrupt_following_burst_mode(key, 30235));
    assert_eq!(world.get(key).expect("caster").cur_frame, 2);

    {
        let entity = world.get_mut(key).expect("caster");
        entity.last_skill_id = 44;
        if let Some(cast) = entity.active_cast.as_mut() {
            cast.skill_id = 44;
        }
    }
    assert!(!world.try_interrupt_following_burst_mode(key, 99));
    assert_eq!(world.get(key).expect("caster").cur_frame, 2);
}

#[test]
fn burst_mode_1_already_released_cast_does_not_snap() {
    let (mut world, key) = create_world_with_caster();
    insert_skill_pair(&mut world, 44, 519, 1);

    {
        let entity = world.get_mut(key).expect("caster");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 160,
            target_y: 100,
            frames: Some(10),
        }));
        entity.cur_frame = 4;
        entity.last_skill_id = 44;
        let cast_seq = entity.allocate_cast_seq();
        entity.active_cast = Some(ActiveCastState {
            skill_id: 44,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 160, y: 100 },
            release_frame: 10,
            total_frames: 10,
            released: true,
            cooldown_delay_ticks: 0,
            cast_seq,
            chain_depth: 0,
        });
    }

    assert!(!world.try_interrupt_following_burst_mode(key, 44));
    assert_eq!(world.get(key).expect("caster").cur_frame, 4);
}

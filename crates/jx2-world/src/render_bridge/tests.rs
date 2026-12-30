use super::*;
use jx2_render::RegionCoord;
use jx2_vfs::{FindFileMode, PakArchive};
use std::path::Path;

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

#[test]
fn prepare_entity_durations_loads_only_ani_and_caches_by_duration_identity() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let archive = PakArchive::open(data_dir.join(pak_name)).expect("open pak");
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);
    let templates = NpcTemplateTable::from_vfs(&vfs).expect("load npcs.txt");
    let mut world = WorldState::new(templates);
    world.recenter_region_window(RegionCoord::new(3, 3));
    let mps = (3 * 512 + 128, 3 * 1024 + 128);

    let npc1 = world
        .spawn_from_setting_idx(0x9001, (4u32 << 16) | 1, Some(mps))
        .expect("spawn npc1");
    let npc2 = world
        .spawn_from_setting_idx(0x9002, (4u32 << 16) | 1, Some(mps))
        .expect("spawn npc2");
    let player1 = world
        .spawn_from_setting_idx(0x9003, (4u32 << 16) | 1, Some(mps))
        .expect("spawn player1");
    {
        let p = world.get_mut(player1).expect("player1");
        p.kind = NpcKind::Player;
        p.figure = 0;
        p.sex = 1;
    }
    let player2 = world
        .spawn_from_setting_idx(0x9004, (4u32 << 16) | 1, Some(mps))
        .expect("spawn player2");
    {
        let p = world.get_mut(player2).expect("player2");
        p.kind = NpcKind::Player;
        p.figure = 0;
        p.sex = 1;
    }

    let mut bridge = WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");

    let p1 = bridge
        .prepare_entity_durations(&mut world, npc1)
        .expect("npc1 prep");
    assert!(p1.prepared_states > 0);
    assert_eq!(bridge.npc_cache.mesh_count(), 0);
    assert_eq!(bridge.npc_cache.material_count(), 0);
    assert!(bridge.npc_cache.animation_count() > 0);
    assert_eq!(bridge.duration_cache.len(), 1);
    assert!(bridge.resolved_texture_paths.is_empty());

    // Second NPC of the same display_type hits duration_cache with zero new cache entries.
    let ani_count_after_npc1 = bridge.npc_cache.animation_count();
    let p2 = bridge
        .prepare_entity_durations(&mut world, npc2)
        .expect("npc2 prep");
    assert_eq!(p2, p1);
    assert_eq!(bridge.npc_cache.mesh_count(), 0);
    assert_eq!(bridge.npc_cache.material_count(), 0);
    assert_eq!(bridge.npc_cache.animation_count(), ani_count_after_npc1);
    assert_eq!(bridge.duration_cache.len(), 1);

    // First player populates a second DurationIdentity without loading meshes or materials.
    let pp1 = bridge
        .prepare_entity_durations(&mut world, player1)
        .expect("player1 prep");
    assert!(pp1.prepared_states > 0);
    assert_eq!(bridge.npc_cache.mesh_count(), 0);
    assert_eq!(bridge.npc_cache.material_count(), 0);
    assert_eq!(bridge.duration_cache.len(), 2);
    assert!(bridge.resolved_texture_paths.is_empty());

    // Second player with identical (body_type, mounted, weapon) hits duration_cache.
    let ani_count_after_player1 = bridge.npc_cache.animation_count();
    let pp2 = bridge
        .prepare_entity_durations(&mut world, player2)
        .expect("player2 prep");
    assert_eq!(pp2, pp1);
    assert_eq!(bridge.npc_cache.animation_count(), ani_count_after_player1);
    assert_eq!(bridge.duration_cache.len(), 2);
}

#[test]
fn world_render_bridge_swaps_clip_on_attack_to_attack_following_chain() {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in [
        "update_c.pak",
        "settings_c.pak",
        "settings.pak",
        "image.pak",
    ] {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            let archive = PakArchive::open(pak_path).expect("open pak");
            vfs.add_package(archive);
        }
    }
    let vfs = Arc::new(vfs);
    let mut sim = crate::WorldSimulation::new(Arc::clone(&vfs)).expect("sim init");
    assert!(
        sim.apply_decoded_server_packet(&jx2_protocol::ServerPacket::SyncWorld(
            jx2_protocol::S2cSyncWorld {
                subworld_id: 1,
                region_id: RegionCoord::new(3, 3).region_id(),
                weather: 0,
                reserved: [0; 4],
            }
        ))
    );
    let mps = (3 * 512 + 128, 3 * 1024 + 128);
    assert!(
        sim.apply_decoded_server_packet(&jx2_protocol::ServerPacket::PlayerNormalSync(Box::new(
            jx2_protocol::player::S2cPlayerNormalSync {
                player_id: 0x9010,
                sex: 1,
                figure: 0,
                level: 30,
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
                map_x: mps.0,
                map_y: mps.1,
                state_flags: 0x0001,
                bag_silver: 0,
                storage_silver: 0,
                tong_name: String::new(),
                tong_title: String::new(),
                tong_field: 0,
                tong_flag: 0,
                stall_name: String::new(),
                name: "ChainBridge".to_string(),
                secondary_name: String::new(),
                feature_flags: 0,
                player_word_ee: 0,
                anti_addiction: jx2_protocol::player::AntiAddictionState::default(),
                stat_f9: 0,
                stat_fd: 0,
                stat_101: 0,
                stat_105: 0,
                stat_109: 0,
                tong_name_id: 0,
            }
        )))
    );
    let player_key = sim.world.local_player.expect("local player spawned");
    {
        let p = sim.world.get_mut(player_key).expect("player");
        p.doing = crate::NpcDoing::Attack;
        p.cur_frame = 1;
        p.total_frames = 54;
        let seq1 = p.allocate_cast_seq();
        p.active_cast = Some(crate::ActiveCastState {
            skill_id: 30235,
            skill_level: 1,
            target: jx2_protocol::WireAttackTarget::GroundMps {
                x: mps.0 + 100,
                y: mps.1,
            },
            release_frame: 54,
            total_frames: 54,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: seq1,
            chain_depth: 0,
        });
    }

    let mut bridge = WorldRenderBridge::new(vfs).expect("bridge init");
    let camera = IsometricCamera::with_focus(mps.0, mps.1, 1280, 720);
    let palette = NameColorPalette::default();
    let options = OverheadDisplayOptions::default();

    bridge.advance_visuals(&sim.world, 55.0);
    let _ = bridge.collect_scene(&sim.world, &camera, &palette, &options);

    // Simulate Attack -> Attack direct chain into 993 with incremented cast_seq.
    {
        let p = sim.world.get_mut(player_key).expect("player");
        p.doing = crate::NpcDoing::Attack;
        p.cur_frame = 0;
        p.total_frames = 9;
        let seq2 = p.allocate_cast_seq();
        p.active_cast = Some(crate::ActiveCastState {
            skill_id: 993,
            skill_level: 1,
            target: jx2_protocol::WireAttackTarget::GroundMps { x: mps.0, y: mps.1 },
            release_frame: 9,
            total_frames: 9,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: seq2,
            chain_depth: 1,
        });
    }

    bridge.advance_visuals(&sim.world, 55.0);
    let _ = bridge.collect_scene(&sim.world, &camera, &palette, &options);

    let vis = bridge.get_visual(player_key).expect("player visual cached");
    match &vis.model {
        EntityVisualModel::PlayerPaperdoll { paperdoll, .. } => {
            let body = paperdoll.body.as_ref().expect("player body");
            assert_eq!(body.active_clip.as_deref(), Some("六合拳法"));
        }
        other => panic!("expected PlayerPaperdoll, got {other:?}"),
    }
}

#[test]
fn status_tint_event87_and_game_audio_events_work() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = crate::sync::WorldSyncHandler::new();
    let sync_world = jx2_protocol::ServerPacket::SyncWorld(jx2_protocol::npc::S2cSyncWorld {
        subworld_id: 1,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 2,
        reserved: [0; 4],
    });
    sync.handle_packet(&mut world, &sync_world, 0);

    let p_sync = jx2_protocol::ServerPacket::PlayerNormalSync(Box::new(
        jx2_protocol::player::S2cPlayerNormalSync {
            player_id: 777,
            sex: 1,
            figure: 0,
            level: 5,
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
            map_x: 32,
            map_y: 32,
            state_flags: 0x0001,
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
            anti_addiction: jx2_protocol::player::AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        },
    ));
    sync.handle_packet(&mut world, &p_sync, 0);
    world.status_titles = jx2_combat::SkillStateTitleTable::parse_raw_bytes(
        b"SkillID\tSkillLevel\tTitle\n42\t3\tParam Shield\n43\t0\tZero Title\n",
    );

    let key = world.local_player.expect("local player bound");

    assert_eq!(
        resolve_entity_status_tint(&world, key, world.get(key).unwrap()),
        [1.0, 1.0, 1.0, 1.0]
    );
    world.get_mut(key).unwrap().immobilize_root = true;
    assert_ne!(
        resolve_entity_status_tint(&world, key, world.get(key).unwrap()),
        [1.0, 1.0, 1.0, 1.0]
    );
    world.get_mut(key).unwrap().immobilize_root = false;

    world.local_statuses.apply_update(
        &jx2_protocol::S2cCombatStatus {
            status_id: 42,
            active: true,
            duration_ticks: 180,
            payload: jx2_protocol::CombatStatusPayload::Param {
                word_7: 3,
                word_9: 99,
            },
        },
        0,
    );
    assert_eq!(
        resolve_entity_status_tint(&world, key, world.get(key).unwrap()),
        [1.0, 1.0, 1.0, 1.0]
    );

    let vfs = Arc::new(VirtualFileSystem::new(".", FindFileMode::PakFirst));
    let mut bridge = WorldRenderBridge::with_registry(vfs, NpcResRegistry::new_empty());
    let camera = IsometricCamera::with_focus(32, 32, 800, 600);
    let palette = NameColorPalette::default();
    let options = OverheadDisplayOptions::default();

    // First collect initializes local level/skills without spurious LevelUp/LearnSkill.
    let frame1 = bridge.collect_scene(&world, &camera, &palette, &options);
    assert_eq!(frame1.weather, 2);
    assert_eq!(frame1.local_statuses.len(), 1);
    assert_eq!(
        frame1.local_statuses[0].title.as_deref(),
        Some("Param Shield")
    );
    assert!(frame1.game_audio_events.is_empty());

    // Add ground drop, level-up, and learn skill; second collect emits all 3 events once.
    world.ground_objects.register_data_kind(100, 2);
    world
        .ground_objects
        .apply_add(&jx2_protocol::S2cObjSyncPayload {
            obj_id: 500,
            data_id: 100,
            map_x: 32,
            map_y: 32,
            dir: 0,
            state: 0,
            param0: 0,
            param1: 0,
            color_or_flag: 4,
            raw_name: b"Sword".to_vec(),
            sound_flag: true,
            have_name: true,
        });
    world.get_mut(key).unwrap().level = 6;
    world.local_skills.apply_learned_level(101, 1);

    let frame2 = bridge.collect_scene(&world, &camera, &palette, &options);
    assert_eq!(
        frame2.game_audio_events,
        vec![
            GameAudioEvent::GroundDrop {
                obj_id: 500,
                sound_index: 4
            },
            GameAudioEvent::LevelUp { new_level: 6 },
            GameAudioEvent::LearnSkill { skill_id: 101 },
        ]
    );
    let frame3 = bridge.collect_scene(&world, &camera, &palette, &options);
    assert!(frame3.game_audio_events.is_empty());
}

#[test]
fn status_tint_uses_color_adjustment_table_for_fetter_palsy_and_overlap() {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = crate::sync::WorldSyncHandler::new();
    let sync_world = jx2_protocol::ServerPacket::SyncWorld(jx2_protocol::npc::S2cSyncWorld {
        subworld_id: 1,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 0,
        reserved: [0; 4],
    });
    sync.handle_packet(&mut world, &sync_world, 0);
    let p_sync = jx2_protocol::ServerPacket::PlayerNormalSync(Box::new(
        jx2_protocol::player::S2cPlayerNormalSync {
            player_id: 7001,
            sex: 1,
            figure: 0,
            level: 1,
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
            map_x: 32,
            map_y: 32,
            state_flags: 0x0001,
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
            anti_addiction: jx2_protocol::player::AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        },
    ));
    sync.handle_packet(&mut world, &p_sync, 0);
    let key = world.local_player.expect("local player bound");

    let table = ColorAdjustmentTable {
        none: [1.0, 1.0, 1.0],
        palsy: [0.1, 0.2, 0.3],
        fetter: [0.4, 0.5, 0.6],
        overlap: [0.7, 0.8, 0.9],
        ..ColorAdjustmentTable::default()
    };

    assert_eq!(
        resolve_entity_status_tint_with_table(&world, key, world.get(key).unwrap(), &table),
        [1.0, 1.0, 1.0, 1.0]
    );

    world.get_mut(key).unwrap().immobilize_root = true;
    assert_eq!(
        resolve_entity_status_tint_with_table(&world, key, world.get(key).unwrap(), &table),
        [0.4, 0.5, 0.6, 1.0]
    );

    world.apply_local_sleep_bit_at(7001, true, 1);
    assert_eq!(
        resolve_entity_status_tint_with_table(&world, key, world.get(key).unwrap(), &table),
        [0.7, 0.8, 0.9, 1.0]
    );

    world.get_mut(key).unwrap().immobilize_root = false;
    assert_eq!(
        resolve_entity_status_tint_with_table(&world, key, world.get(key).unwrap(), &table),
        [0.1, 0.2, 0.3, 1.0]
    );
}

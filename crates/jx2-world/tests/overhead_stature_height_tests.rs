//! `TASK-22-89B`: End-to-end integration tests for `WorldEntity::stature_offset`,
//! mount/special-mount height offsets, title `res_type_override` stature updates,
//! and doing-state `extra_z` in `build_overhead_with_offset` and `is_overhead_potentially_visible`.

use std::path::Path;
use std::sync::Arc;

use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcSecondarySync,
    S2cNpcTagValueSync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::ServerPacket;
use jx2_render::{IsometricCamera, RegionCoord, WorldMpsCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    build_overhead_with_offset, NpcDoing, OverheadDisplayOptions, OverheadTextKind,
    WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const NPC_ID: u32 = 0x2001;

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "required pak missing: {}",
            pak_path.display()
        );
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn sync_world_packet(subworld_id: u32, center: RegionCoord) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: center.region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

fn local_player_sync_packet(player_id: u32, mps: (i32, i32)) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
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
        name: "HeroLocal".to_string(),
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

fn npc_normal_sync_packet(
    id: u32,
    npc_setting_idx: u32,
    mps: (i32, i32),
    title: &str,
    name: &str,
) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0 as u32,
            mps_y: mps.1 as u32,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx,
        kind: 3,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte: 0,
        stats_3d_41: [0; 5],
        camp: 5,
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
        title: title.to_string(),
        name: name.to_string(),
    }))
}

fn find_template_setting_idx_by_res_type(sim: &WorldSimulation, res_type: &str) -> u32 {
    for row in 1u16..5000 {
        if let Some(tpl) = sim.world.templates.get(row) {
            if tpl.npc_res_type == res_type {
                return (u32::from(row) << 16) | 1;
            }
        }
    }
    panic!("no NPC template found with npc_res_type == {res_type:?}");
}

#[test]
fn spawned_player_and_npc_populate_stature_and_project_above_head() {
    let vfs = real_vfs();
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new");
    assert!(sim.apply_decoded_server_packet(&sync_world_packet(100, ACTIVE_CENTER)));
    assert!(sim.apply_decoded_server_packet(&local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)));

    let player_key = sim
        .world
        .get_by_dw_id(LOCAL_PLAYER_ID)
        .expect("local player spawned");
    let player = sim.world.get(player_key).expect("local player entity");
    assert_eq!(player.stature_offset, 130);

    let mut camera = IsometricCamera::new(1024, 768);
    camera.zoom = 5500;
    camera.focus_x = ACTIVE_MPS.0;
    camera.focus_y = ACTIVE_MPS.1;
    camera.focus_z = 0;

    let options = OverheadDisplayOptions {
        show_player_life: true,
        show_player_name: true,
        ..OverheadDisplayOptions::default()
    };
    let desc = build_overhead_with_offset(
        &sim.world,
        player_key,
        &camera,
        &sim.palette,
        &options,
        (0.0, 0.0),
    )
    .expect("player overhead descriptor");

    let foot = camera.world_to_screen(WorldMpsCoord::new(ACTIVE_MPS.0, ACTIVE_MPS.1, 0));
    let hp = desc.health_bar.expect("player HP bar");
    let primary = desc
        .lines
        .iter()
        .find(|line| line.kind == OverheadTextKind::PrimaryName)
        .expect("player primary nameplate");

    let hp_above_feet = foot.y - hp.screen.y;
    let name_above_feet = foot.y - primary.screen.y;
    assert!(
        (hp_above_feet - 112.5).abs() < 0.01,
        "expected HP bar 112.5 px above feet, got {hp_above_feet}"
    );
    assert!(
        (name_above_feet - 129.5).abs() < 0.01,
        "expected nameplate 129.5 px above feet, got {name_above_feet}"
    );

    let wolf_setting_idx = find_template_setting_idx_by_res_type(&sim, "饿狼");
    assert!(sim.apply_decoded_server_packet(&npc_normal_sync_packet(
        NPC_ID,
        wolf_setting_idx,
        (ACTIVE_MPS.0 + 64, ACTIVE_MPS.1),
        "",
        "HungryWolf",
    )));
    let wolf_key = sim.world.get_by_dw_id(NPC_ID).expect("wolf spawned");
    assert_eq!(
        sim.world.get(wolf_key).expect("wolf entity").stature_offset,
        80
    );
}

#[test]
fn mount_dismount_and_special_mount_update_stature_across_packets() {
    let vfs = real_vfs();
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new");
    assert!(sim.apply_decoded_server_packet(&sync_world_packet(100, ACTIVE_CENTER)));
    assert!(sim.apply_decoded_server_packet(&local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)));

    let player_key = sim
        .world
        .get_by_dw_id(LOCAL_PLAYER_ID)
        .expect("local player spawned");
    assert_eq!(sim.world.get(player_key).unwrap().stature_offset, 130);

    // Normal horse (row 1): +35 -> 165.
    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x03, 1)],
        }))
    );
    assert_eq!(sim.world.get(player_key).unwrap().stature_offset, 165);

    // Special horse 46 (玉麒麟): +35 + 50 -> 215.
    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x03, 46)],
        }))
    );
    assert_eq!(sim.world.get(player_key).unwrap().stature_offset, 215);

    // Special horse 75 (斑马, empty AniPath): +35 + 0 -> 165.
    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x03, 75)],
        }))
    );
    assert_eq!(sim.world.get(player_key).unwrap().stature_offset, 165);

    // Re-equip 46 (玉麒麟), dismount via S2C 0x27 cmd 6, then remount via cmd 5.
    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: LOCAL_PLAYER_ID,
            pairs: vec![(0x03, 46)],
        }))
    );
    assert_eq!(sim.world.get(player_key).unwrap().stature_offset, 215);

    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: LOCAL_PLAYER_ID,
            cmd_state: 6,
            param1: 0,
            param2: 0,
            param3: 0,
            flag: 1,
        }))
    );
    let dismounted = sim.world.get(player_key).unwrap();
    assert!(!dismounted.equipment.is_riding);
    assert_eq!(dismounted.equipment.ids.horse, 46);
    assert_eq!(dismounted.stature_offset, 130);

    assert!(
        sim.apply_decoded_server_packet(&ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
            id: LOCAL_PLAYER_ID,
            cmd_state: 5,
            param1: 0,
            param2: 0,
            param3: 0,
            flag: 1,
        }))
    );
    let remounted = sim.world.get(player_key).unwrap();
    assert!(remounted.equipment.is_riding);
    assert_eq!(remounted.equipment.ids.horse, 46);
    assert_eq!(remounted.stature_offset, 215);
}

#[test]
fn title_res_type_override_updates_npc_stature() {
    let vfs = real_vfs();
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new");
    assert!(sim.apply_decoded_server_packet(&sync_world_packet(100, ACTIVE_CENTER)));
    assert!(sim.apply_decoded_server_packet(&local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)));

    let dummy_setting_idx = find_template_setting_idx_by_res_type(&sim, "木人桩");
    assert!(sim.apply_decoded_server_packet(&npc_normal_sync_packet(
        NPC_ID,
        dummy_setting_idx,
        (ACTIVE_MPS.0 + 64, ACTIVE_MPS.1),
        "",
        "Dummy",
    )));
    let npc_key = sim.world.get_by_dw_id(NPC_ID).expect("dummy spawned");
    assert_eq!(sim.world.get(npc_key).unwrap().stature_offset, 130);

    // Find a template whose name overrides npc_res_type to 饿狼 (height = 80).
    let override_title = (1u16..5000)
        .filter_map(|row| sim.world.templates.get(row))
        .find(|tpl| {
            !tpl.name.is_empty() && sim.world.templates.res_type_override(&tpl.name) == Some("饿狼")
        })
        .map(|tpl| tpl.name.clone())
        .expect("template with res_type_override == 饿狼");

    assert!(sim.apply_decoded_server_packet(&npc_normal_sync_packet(
        NPC_ID,
        dummy_setting_idx,
        (ACTIVE_MPS.0 + 64, ACTIVE_MPS.1),
        &override_title,
        "Dummy",
    )));
    assert_eq!(sim.world.get(npc_key).unwrap().stature_offset, 80);
}

#[test]
fn doing_extra_z_applies_sit_ramp_and_three_phase_leap() {
    let vfs = real_vfs();
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new");
    assert!(sim.apply_decoded_server_packet(&sync_world_packet(100, ACTIVE_CENTER)));
    assert!(sim.apply_decoded_server_packet(&local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)));

    let player_key = sim
        .world
        .get_by_dw_id(LOCAL_PLAYER_ID)
        .expect("local player spawned");
    let base_stature = sim.world.get(player_key).unwrap().stature_offset;
    assert_eq!(base_stature, 130);

    let mut camera = IsometricCamera::new(1024, 768);
    camera.zoom = 5500;
    camera.focus_x = ACTIVE_MPS.0;
    camera.focus_y = ACTIVE_MPS.1;
    camera.focus_z = 0;
    let options = OverheadDisplayOptions {
        show_player_life: true,
        show_player_name: true,
        ..OverheadDisplayOptions::default()
    };

    let cases = [
        (NpcDoing::SpecialSkill, 0u32, 0i32),
        (NpcDoing::SpecialSkill, 11, -22),
        (NpcDoing::SpecialSkill, 22, -45),
        (NpcDoing::SpecialSkill, 40, -45),
        (NpcDoing::Special1, 0, 0),
        (NpcDoing::Special1, 5, 0),
        (NpcDoing::Special1, 7, 50),
        (NpcDoing::Special1, 9, 100),
        (NpcDoing::Special1, 15, 100),
        (NpcDoing::Special2, 0, 100),
        (NpcDoing::Special2, 6, 100),
        (NpcDoing::Special3, 0, 100),
        (NpcDoing::Special3, 2, 50),
        (NpcDoing::Special3, 4, 0),
        (NpcDoing::Special3, 8, 0),
        (NpcDoing::Stand, 0, 0),
    ];

    for (doing, cur_frame, expected_extra_z) in cases {
        {
            let entity = sim.world.get_mut(player_key).unwrap();
            entity.doing = doing;
            entity.cur_frame = cur_frame;
        }
        let desc = build_overhead_with_offset(
            &sim.world,
            player_key,
            &camera,
            &sim.palette,
            &options,
            (0.0, 0.0),
        )
        .expect("overhead descriptor");
        assert_eq!(
            desc.base_world.z,
            base_stature + expected_extra_z,
            "doing={doing:?}, cur_frame={cur_frame}"
        );
    }

    // Verify `is_overhead_potentially_visible` accounts for `doing_overhead_extra_z` via render_snapshot:
    // place camera so at Stand (extra_z=0) the head + top margin is just below the viewport bottom,
    // while at Special2 (extra_z=+100) the lifted head enters the visible frustum.
    let mut cull_cam = IsometricCamera::new(1024, 768);
    cull_cam.zoom = 5500;
    // Foot is at ACTIVE_MPS.1; shift focus_y upward so entity sits below viewport bottom.
    // At Stand (z=130): head_y = 384 + 0.5*(dy - 225). Top margin = 120*(887/1024) + 28 + 24 = 155.95.
    // Cull threshold: head_y - top_margin > 768 => head_y > 923.95 => 0.5*(dy - 225) > 539.95 => dy > 1304.9.
    // With Special2 (+100 z, +173 world_y): head_y drops by 86.5 px -> 858.5 - 155.95 = 702.5 < 768 (visible).
    // Note camera.focus_on_mps uses cam_y = focus_y - 80, so dy = ACTIVE_MPS.1 - (focus_y - 80).
    let focus_y = ACTIVE_MPS.1 - 1260;
    cull_cam.focus_x = ACTIVE_MPS.0;
    cull_cam.focus_y = focus_y;
    cull_cam.focus_z = 0;

    {
        let entity = sim.world.get_mut(player_key).unwrap();
        entity.doing = NpcDoing::Stand;
        entity.cur_frame = 0;
    }
    let frame_stand = sim.render_snapshot(&cull_cam, 0.0);
    assert!(
        frame_stand.overlays.is_empty(),
        "Stand overhead just below viewport bottom should be culled"
    );

    {
        let entity = sim.world.get_mut(player_key).unwrap();
        entity.doing = NpcDoing::Special2;
        entity.cur_frame = 0;
    }
    let frame_leap = sim.render_snapshot(&cull_cam, 0.0);
    assert_eq!(
        frame_leap.overlays.len(),
        1,
        "Special2 (+100 extra_z) should bring overhead into the visible frustum"
    );
    assert_eq!(frame_leap.overlays[0].base_world.z, base_stature + 100);
}

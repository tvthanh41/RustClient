use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_nav::{ReconcileEvent, VisualPositionReconciler};
use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcCommandSync, S2cNpcNormalSync, S2cNpcRemoveSync,
    S2cNpcSecondarySync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{NpcCommandKind, ProtocolDispatcher, ServerPacket};
use jx2_render::coords::RegionCoord;
use jx2_render::IsometricCamera;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcDoing, WorldSimulation};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

const LOCAL_PLAYER_ID: u32 = 0x1001;
const REMOTE_NPC_ID: u32 = 0x2002;

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_persist_sfx_{prefix}_{}_{}",
            std::process::id(),
            seq
        ));
        if root.exists() {
            let _ = fs::remove_dir_all(&root);
        }
        fs::create_dir_all(&root).expect("create temp VFS root");
        Self { root }
    }

    fn write_file(&self, rel: &str, bytes: &[u8]) {
        let path = self.root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&path, bytes).expect("write temp VFS file");
    }
}

impl Drop for TempVfsDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn write_persist_world_files(dir: &TempVfsDir) {
    dir.write_file(
        "settings/npcs.txt",
        concat!(
            "Name\tKind\tSeriesDef\tSeriesAtk\tLife\tWalkSpeed\tC6\tC7\tC8\tC9\tNpcResType\tReplaceRes\n",
            "STR_G_MAN_STD\t5\t0\t0\t100\t6\t0\t0\t0\t0\tPlayer\t\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "settings/player/player_setting.ini",
        b"[Main]\nWalk=6\nRun=12\n",
    );
    dir.write_file(
        "settings/npcres/character_name_color.ini",
        b"[NPC]\nLEVEL_DIFF_1=-999,0xff00ff00\n",
    );
    for npcres_file in [
        "settings/npcres/人物类型.txt",
        "settings/npcres/普通npc资源.txt",
        "settings/npcres/普通npc资源信息.txt",
        "settings/npcres/基本动作表.txt",
        "settings/npcres/武器图形类型表.txt",
        "settings/npcres/无坐骑行为关联表.txt",
        "settings/npcres/有坐骑行为关联表.txt",
    ] {
        dir.write_file(npcres_file, b"ID\n");
    }
    dir.write_file(
        "settings/skill/skills.txt",
        concat!(
            "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\n",
            "26\t1\t10\t10\t0\t0\t0\t0\t0\t0\n",
            "105\t1\t10\t10\t0\t0\t0\t0\t0\t0\n",
            "111\t1\t10\t10\t0\t0\t0\t0\t0\t0\n",
            "200\t1\t10\t10\t0\t0\t0\t0\t0\t0\n",
            "201\t1\t10\t10\t0\t0\t0\t0\t0\t0\n",
            "202\t1\t10\t10\t0\t0\t0\t0\t0\t0\n",
            "203\t1\t10\t10\t0\t0\t0\t0\t0\t0\n",
            "204\t1\t10\t10\t0\t0\t0\t0\t0\t0\n",
            "205\t1\t10\t10\t0\t0\t0\t0\t0\t0\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "settings/skill/skill_res.txt",
        concat!(
            "ID\tPersistSFX_1\tPersistSFXPos_1\tPersistSFX_2\tPersistSFXPos_2\n",
            "26\tshaolin_kim_chung.3e\t1\t\t0\n",
            "105\twudang_thong_ty.3e\t6\t\t0\n",
            "111\temei_tuy_diep_1.3e\t0\temei_tuy_diep_2.3e\t3\n",
            "200\tsfx_pos0.3e\t0\t\t0\n",
            "201\tsfx_pos1.3e\t1\t\t0\n",
            "202\tsfx_pos2.3e\t2\t\t0\n",
            "203\tsfx_pos3.3e\t3\t\t0\n",
            "204\tsfx_pos4.3e\t4\t\t0\n",
            "205\tsfx_pos5.3e\t5\t\t0\n",
        )
        .as_bytes(),
    );
}

fn feed_packet(sim: &mut WorldSimulation, packet: &ServerPacket) -> bool {
    let mut encoder = ProtocolDispatcher::new();
    let frame = encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    sim.feed_network_frame(&frame)
}

fn setup_world(prefix: &str) -> (TempVfsDir, WorldSimulation, IsometricCamera) {
    let dir = TempVfsDir::new(prefix);
    write_persist_world_files(&dir);
    let vfs = Arc::new(VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst));
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");
    let camera = IsometricCamera::with_focus(0, 0, 1280, 720);

    assert!(feed_packet(
        &mut sim,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        })
    ));
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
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
            name: "LocalHero".to_string(),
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
    ));
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: REMOTE_NPC_ID,
            position: PackedNpcPosition {
                mps_x: 128,
                mps_y: 128,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: 5,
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
            title: String::new(),
            name: "RemoteBuffNpc".to_string(),
        }))
    ));

    (dir, sim, camera)
}

fn buff_sync(id: u32, skill_id: u16, skill_level: u16, add: bool, flag: u8) -> ServerPacket {
    ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
        id,
        cmd_state: 0x0b,
        param1: i32::from(skill_id) | (i32::from(skill_level) << 16),
        param2: i32::from(add),
        param3: 0,
        flag,
    })
}

#[test]
fn s2c_0x27_0x0b_spawns_dedupes_and_removes_persist_sfx_for_local_and_remote() {
    let (_dir, mut sim, camera) = setup_world("spawn_dedupe_remove");

    // Local player with flag == 0 must be skipped (0x004e52b1 gate).
    assert!(feed_packet(
        &mut sim,
        &buff_sync(LOCAL_PLAYER_ID, 26, 10, true, 0)
    ));
    assert!(sim.world.skill_effects().is_empty());

    // Local player with flag != 0 spawns Skill 26 (Kim Chung Tráo) PersistSFX_1.
    assert!(feed_packet(
        &mut sim,
        &buff_sync(LOCAL_PLAYER_ID, 26, 10, true, 1)
    ));
    assert_eq!(sim.world.skill_effects().len(), 1);
    assert_eq!(
        sim.world.skill_effects()[0].persist_owner,
        Some((LOCAL_PLAYER_ID, 26))
    );
    assert!(sim.world.skill_effects()[0].looping);

    // Duplicate 0x0b add does not duplicate entries.
    assert!(feed_packet(
        &mut sim,
        &buff_sync(LOCAL_PLAYER_ID, 26, 10, true, 1)
    ));
    assert_eq!(sim.world.skill_effects().len(), 1);

    // Remote NPC with flag == 0 is NOT skipped: spawns Skill 111 (Túy Điệp, 2 slots) and Skill 105 (Thông Tý Quyền).
    assert!(feed_packet(
        &mut sim,
        &buff_sync(REMOTE_NPC_ID, 111, 5, true, 0)
    ));
    assert!(feed_packet(
        &mut sim,
        &buff_sync(REMOTE_NPC_ID, 105, 8, true, 0)
    ));
    assert_eq!(sim.world.skill_effects().len(), 4);

    // Advance many ticks; looping persist effects stay alive and render_snapshot projects all 5
    // descriptors (Skill 105 has PersistSFXPos_1 = 6, duplicating onto S_HL and S_HR).
    sim.step_ticks(100);
    let snap = sim.render_snapshot(&camera, 0.0);
    assert_eq!(snap.skill_effects.len(), 5);
    assert!(snap.skill_effects.iter().all(|fx| fx.looping));
    let paths: Vec<&[u8]> = snap
        .skill_effects
        .iter()
        .map(|fx| fx.raw_sfx_path.as_slice())
        .collect();
    assert!(paths.contains(&b"shaolin_kim_chung.3e".as_slice()));
    assert!(paths.contains(&b"emei_tuy_diep_1.3e".as_slice()));
    assert!(paths.contains(&b"emei_tuy_diep_2.3e".as_slice()));
    let thong_ty: Vec<_> = snap
        .skill_effects
        .iter()
        .filter(|fx| fx.raw_sfx_path == b"wudang_thong_ty.3e")
        .collect();
    assert_eq!(
        thong_ty.len(),
        2,
        "SFXPos == 6 must emit two descriptors (S_HL and S_HR), never a single height=96 descriptor"
    );
    assert!(thong_ty
        .iter()
        .all(|fx| fx.height == 0 && !fx.render_below_entity));

    // param2 == 0 removes only the targeted (dw_id, skill_id).
    assert!(feed_packet(
        &mut sim,
        &buff_sync(REMOTE_NPC_ID, 111, 5, false, 0)
    ));
    assert_eq!(sim.world.skill_effects().len(), 2);
    assert!(sim
        .world
        .skill_effects()
        .iter()
        .any(|fx| fx.persist_owner == Some((LOCAL_PLAYER_ID, 26))));
    assert!(sim
        .world
        .skill_effects()
        .iter()
        .any(|fx| fx.persist_owner == Some((REMOTE_NPC_ID, 105))));

    // Removing local player's Skill 26 with flag == 0 is ignored; flag != 0 removes it.
    assert!(feed_packet(
        &mut sim,
        &buff_sync(LOCAL_PLAYER_ID, 26, 10, false, 0)
    ));
    assert_eq!(sim.world.skill_effects().len(), 2);
    assert!(feed_packet(
        &mut sim,
        &buff_sync(LOCAL_PLAYER_ID, 26, 10, false, 1)
    ));
    assert_eq!(sim.world.skill_effects().len(), 1);
    assert_eq!(
        sim.world.skill_effects()[0].persist_owner,
        Some((REMOTE_NPC_ID, 105))
    );
}

#[test]
fn death_and_remove_entity_clear_persist_sfx() {
    let (_dir, mut sim, _camera) = setup_world("death_and_remove");

    assert!(feed_packet(
        &mut sim,
        &buff_sync(LOCAL_PLAYER_ID, 26, 10, true, 1)
    ));
    assert!(feed_packet(
        &mut sim,
        &buff_sync(REMOTE_NPC_ID, 111, 5, true, 0)
    ));
    assert_eq!(sim.world.skill_effects().len(), 3);

    // Remote NPC dies via S2C 0x26 cmd 0x08 -> NpcDoing::Death clears its persist effects, keeping local's.
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: REMOTE_NPC_ID,
            cmd_kind: NpcCommandKind::Death,
            param_x: 0,
            param_y: 0,
            param_z: 0,
            extra: 0,
            skill_params: None,
        })
    ));
    let remote_key = sim
        .world
        .get_by_dw_id(REMOTE_NPC_ID)
        .expect("remote exists");
    assert_eq!(
        sim.world.get(remote_key).expect("remote").doing,
        NpcDoing::Death
    );
    assert_eq!(sim.world.skill_effects().len(), 1);
    assert_eq!(
        sim.world.skill_effects()[0].persist_owner,
        Some((LOCAL_PLAYER_ID, 26))
    );

    // Re-add on remote NPC, then remove via S2C 0x29 (WorldState::remove_entity) clears it.
    let _ = sim
        .world
        .send_command(remote_key, jx2_world::NpcCommand::Revive { frames: None });
    assert!(feed_packet(
        &mut sim,
        &buff_sync(REMOTE_NPC_ID, 105, 1, true, 0)
    ));
    assert_eq!(sim.world.skill_effects().len(), 2);

    assert!(feed_packet(
        &mut sim,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: REMOTE_NPC_ID })
    ));
    assert!(sim.world.get_by_dw_id(REMOTE_NPC_ID).is_none());
    assert_eq!(sim.world.skill_effects().len(), 1);
    assert_eq!(
        sim.world.skill_effects()[0].persist_owner,
        Some((LOCAL_PLAYER_ID, 26))
    );
}

#[test]
fn sfx_pos_0_through_6_placement_dir_and_reconciler_offset() {
    let (_dir, mut sim, camera) = setup_world("sfx_pos_0_to_6");
    let remote_key = sim
        .world
        .get_by_dw_id(REMOTE_NPC_ID)
        .expect("remote exists");
    {
        let entity = sim.world.get_mut(remote_key).expect("remote entity");
        entity.stature_offset = 60;
        entity.dir = 17;
    }

    for skill_id in [200u16, 201, 202, 203, 204, 205, 105] {
        assert!(feed_packet(
            &mut sim,
            &buff_sync(REMOTE_NPC_ID, skill_id, 1, true, 0)
        ));
    }

    let mut reconciler = VisualPositionReconciler::new();
    // old = (128 + 24, 128 - 16) -> initial visual offset = (+24.0, -16.0)
    reconciler.apply_event(ReconcileEvent::smooth_drift(
        REMOTE_NPC_ID,
        (128 + 24, 128 - 16),
        (128, 128),
    ));
    let expected_base_mps = (128 + 24, 128 - 16);

    let snap_t0 = sim.render_snapshot_with_offsets(&camera, 0.0, &reconciler);
    // 6 single-descriptor effects (pos 0..=5) + 2 descriptors for pos 6 = 8 total.
    assert_eq!(snap_t0.skill_effects.len(), 8);

    fn find_one<'a>(
        snap: &'a jx2_world::RenderFrame,
        name: &[u8],
    ) -> &'a jx2_world::SkillEffectRenderDescriptor {
        snap.skill_effects
            .iter()
            .find(|fx| fx.raw_sfx_path == name)
            .unwrap_or_else(|| panic!("missing descriptor for {}", String::from_utf8_lossy(name)))
    }

    // SFXPos 0: ground under-entity
    let pos0 = find_one(&snap_t0, b"sfx_pos0.3e");
    assert_eq!(pos0.height, 0);
    assert!(pos0.render_below_entity);
    assert_eq!(pos0.socket_world_transform, None);
    assert_eq!(pos0.dir, 17);
    assert_eq!(pos0.world_mps, expected_base_mps);

    // SFXPos 1: body / feet post-entity
    let pos1 = find_one(&snap_t0, b"sfx_pos1.3e");
    assert_eq!(pos1.height, 0);
    assert!(!pos1.render_below_entity);
    assert_eq!(pos1.socket_world_transform, None);
    assert_eq!(pos1.dir, 17);
    assert_eq!(pos1.world_mps, expected_base_mps);

    // SFXPos 2: overhead stature + 5
    let pos2 = find_one(&snap_t0, b"sfx_pos2.3e");
    assert_eq!(pos2.height, 65);
    assert!(!pos2.render_below_entity);
    assert_eq!(pos2.socket_world_transform, None);
    assert_eq!(pos2.dir, 17);
    assert_eq!(pos2.world_mps, expected_base_mps);

    // SFXPos 3 & 4 without loaded mesh fall back to stature / 2
    let pos3 = find_one(&snap_t0, b"sfx_pos3.3e");
    assert_eq!(pos3.height, 30);
    assert!(!pos3.render_below_entity);
    assert_eq!(pos3.socket_world_transform, None);
    assert_eq!(pos3.dir, 17);
    assert_eq!(pos3.world_mps, expected_base_mps);

    let pos4 = find_one(&snap_t0, b"sfx_pos4.3e");
    assert_eq!(pos4.height, 30);
    assert!(!pos4.render_below_entity);
    assert_eq!(pos4.socket_world_transform, None);
    assert_eq!(pos4.dir, 17);
    assert_eq!(pos4.world_mps, expected_base_mps);

    // SFXPos 5: circular orbit at stature / 2 around reconciled base_mps
    let pos5_t0 = find_one(&snap_t0, b"sfx_pos5.3e");
    assert_eq!(pos5_t0.height, 30);
    assert!(!pos5_t0.render_below_entity);
    assert_eq!(pos5_t0.socket_world_transform, None);
    assert_eq!(pos5_t0.dir, 17);
    assert_eq!(
        pos5_t0.world_mps,
        (expected_base_mps.0 + 32, expected_base_mps.1)
    );

    // Advance 9 ticks (~500ms -> PI/2 radians): orbit rotates from (+32, 0) to (0, +32).
    sim.step_ticks(9);
    let snap_t9 = sim.render_snapshot_with_offsets(&camera, 0.0, &reconciler);
    let pos5_t9 = find_one(&snap_t9, b"sfx_pos5.3e");
    assert_eq!(pos5_t9.height, 30);
    assert_eq!(
        pos5_t9.world_mps,
        (expected_base_mps.0, expected_base_mps.1 + 32)
    );

    // SFXPos 6 (Thông Tý Quyền): dual-hand fallback emits two descriptors at height 0
    let pos6: Vec<_> = snap_t0
        .skill_effects
        .iter()
        .filter(|fx| fx.raw_sfx_path == b"wudang_thong_ty.3e")
        .collect();
    assert_eq!(pos6.len(), 2);
    for fx in pos6 {
        assert_eq!(fx.height, 0);
        assert!(!fx.render_below_entity);
        assert_eq!(fx.socket_world_transform, None);
        assert_eq!(fx.dir, 17);
        assert_eq!(fx.world_mps, expected_base_mps);
    }
}

#[test]
fn thong_ty_quyen_pos6_and_hand_slots_bind_real_s_hl_and_s_hr_sockets() {
    const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak", "image.pak"] {
        let pak_path = data_dir.join(pak_name);
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }

    let mut sim = WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation::new must succeed");
    let camera = IsometricCamera::with_focus(0, 0, 1280, 720);

    assert!(feed_packet(
        &mut sim,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        })
    ));
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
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
            name: "SocketHero".to_string(),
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
    ));

    // Real skill_res.txt row 105 (Thông Tý Quyền) has PersistSFXPos_1 = 6.
    assert!(feed_packet(
        &mut sim,
        &buff_sync(LOCAL_PLAYER_ID, 105, 10, true, 1)
    ));
    let snap = sim.render_snapshot(&camera, 0.0);

    assert_eq!(
        snap.skill_effects.len(),
        2,
        "Thông Tý Quyền (skill 105, PersistSFXPos_1 = 6) must emit 2 descriptors on S_HL and S_HR"
    );
    let mat_hl = snap.skill_effects[0]
        .socket_world_transform
        .expect("first descriptor must bind S_HL socket matrix");
    let mat_hr = snap.skill_effects[1]
        .socket_world_transform
        .expect("second descriptor must bind S_HR socket matrix");
    assert_ne!(
        mat_hl, mat_hr,
        "S_HL and S_HR socket world transforms must be distinct hand positions"
    );
    assert!(snap
        .skill_effects
        .iter()
        .all(|fx| fx.height == 0 && !fx.render_below_entity));
}

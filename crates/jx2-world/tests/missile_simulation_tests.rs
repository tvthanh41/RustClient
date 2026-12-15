use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_combat::{CombatError, MissilePhase};
use jx2_nav::{MapRegionRect, ObstacleGrid};
use jx2_protocol::npc::{
    NpcCommandKind, NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcCommandSync,
    S2cNpcMinSync, S2cNpcNormalSync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    MissileSyncPhase, ProtocolDispatcher, S2cMissileRemove, S2cMissileSync, ServerPacket,
    WireAttackTarget,
};
use jx2_render::coords::{map_to_mps, RegionCoord, REGION_CELL_HEIGHT, REGION_CELL_WIDTH};
use jx2_render::map_data::ObstacleKind;
use jx2_render::IsometricCamera;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    ActiveCastState, CastReleaseEvent, NpcCommand, NpcDoing, NpcKind, WorldError, WorldSimulation,
    WorldState, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

const LOCAL_PLAYER_ID: u32 = 0x1001;
const TARGET_NPC_ID: u32 = 0x2001;

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_missile_sim_{prefix}_{}_{}",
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

fn write_minimal_world_files(
    dir: &TempVfsDir,
    skills_tsv: &[u8],
    missiles: Option<(&[u8], &[u8])>,
) {
    dir.write_file(
        "settings/npcs.txt",
        concat!(
            "Name\tKind\tSeriesDef\tSeriesAtk\tLife\tWalkSpeed\tC6\tC7\tC8\tC9\tNpcResType\tReplaceRes\n",
            "STR_G_MAN_STD\t5\t0\t0\t100\t6\t0\t0\t0\t0\tPlayer\t\n",
            "TestMonster\t4\t0\t0\t100\t8\t0\t0\t0\t0\tMonster\t\n",
            "TestDialoger\t6\t0\t0\t100\t8\t0\t0\t0\t0\tDialoger\t\n",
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
    dir.write_file("settings/skill/skills.txt", skills_tsv);
    if let Some((defs_tsv, res_tsv)) = missiles {
        dir.write_file("settings/skill/missles.txt", defs_tsv);
        dir.write_file("settings/skill/missle_res.txt", res_tsv);
    }
}

fn default_skills_tsv() -> &'static [u8] {
    concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\n",
        "100\t1\t10\t10\t300\t10\t10\t0\t1\t0\n",
        "101\t1\t10\t10\t300\t10\t11\t0\t1\t0\n",
        "102\t1\t10\t10\t300\t10\t12\t0\t1\t0\n",
    )
    .as_bytes()
}

fn default_missiles_tsv() -> (&'static [u8], &'static [u8]) {
    let defs = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "10\tFlyArcBolt\t0\t20\t60\t50\t5\t2\t1\t1\t1\t1\t0\t0\t1\t1\t-1\n",
        "11\tAuraType1\t1\t10\t0\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
        "12\tHomingBolt\t0\t20\t60\t10\t0\t0\t1\t1\t1\t1\t1\t0\t1\t3\t-1\n",
    )
    .as_bytes();
    let res = b"ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n";
    (defs, res)
}

fn build_sim(dir: &TempVfsDir) -> WorldSimulation {
    let vfs = Arc::new(VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst));
    WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed")
}

fn feed_packet(sim: &mut WorldSimulation, packet: &ServerPacket) -> bool {
    let mut encoder = ProtocolDispatcher::new();
    let frame = encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    sim.feed_network_frame(&frame)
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
    mps: (i32, i32),
    template_id: u16,
    kind: u8,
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
        npc_setting_idx: (u32::from(template_id) << 16) | 1,
        kind,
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
        name: name.to_string(),
    }))
}

fn npc_min_sync_life_packet(id: u32, life_percent: u8) -> ServerPacket {
    ServerPacket::NpcMinSync(S2cNpcMinSync {
        id,
        life_percent,
        dir: 0,
        flags: NpcMinFlags {
            bit15: true,
            value3: 5,
            ..Default::default()
        },
    })
}

#[test]
fn world_ticks_move_missile_and_duplicate_phase_keeps_one_instance() {
    let dir = TempVfsDir::new("move_dup_block");
    write_minimal_world_files(&dir, default_skills_tsv(), Some(default_missiles_tsv()));
    let mut sim = build_sim(&dir);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(TARGET_NPC_ID, (256, 256), 1, 4, "Dummy")
    ));
    assert!(feed_packet(
        &mut sim,
        &npc_min_sync_life_packet(TARGET_NPC_ID, 87)
    ));

    // Place a Normal barrier across row cell_y = 4 (y = 128..160) in region (0, 0).
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 0, 0));
    let mut cells = [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize];
    cells[0][4] = ObstacleKind::Normal.to_n_type();
    grid.insert_raw_region(RegionCoord::new(0, 0), cells);
    sim.world.set_obstacle_grid(Some(grid));

    // 1. 0x2b Fly missile (dir 0, speed 50, height 60, z_speed 5, z_accel 2).
    let sync_fly = S2cMissileSync {
        phase: MissileSyncPhase::Fly,
        skill_level: 1,
        skill_id: 100,
        mps_x: 0,
        mps_y: 0,
        missile_id: 9001,
        launcher_dw_id: LOCAL_PLAYER_ID,
    };
    assert!(feed_packet(&mut sim, &ServerPacket::MissileSync(sync_fly)));
    assert_eq!(sim.world.missiles.len(), 1);

    // Tick 1: advances (0, +50) MPS, vertical height 60 + 5 = 65.
    sim.step_ticks(1);
    {
        let (_, m) = sim
            .world
            .missiles
            .get_by_net_id(9001)
            .expect("missile alive");
        assert_eq!(m.phase, MissilePhase::Fly);
        let mps = map_to_mps(&m.spatial);
        assert_eq!((mps.x, mps.y), (0, 50));
        assert_eq!(m.height, 65);
    }

    // Tick 2: advances (0, +50) -> (0, 100), vertical height 65 + 3 = 68.
    sim.step_ticks(1);
    {
        let (_, m) = sim
            .world
            .missiles
            .get_by_net_id(9001)
            .expect("missile alive");
        assert_eq!(m.phase, MissilePhase::Fly);
        let mps = map_to_mps(&m.spatial);
        assert_eq!((mps.x, mps.y), (0, 100));
        assert_eq!(m.height, 68);
    }

    // 2. Duplicate 0x2b Fly keeps 1 active missile slot and preserves stored coordinates.
    let dup_fly = S2cMissileSync {
        mps_x: 200,
        mps_y: 200,
        ..sync_fly
    };
    assert!(feed_packet(&mut sim, &ServerPacket::MissileSync(dup_fly)));
    assert_eq!(sim.world.missiles.len(), 1);
    {
        let (_, m) = sim
            .world
            .missiles
            .get_by_net_id(9001)
            .expect("missile still single slot");
        let mps = map_to_mps(&m.spatial);
        assert_eq!((mps.x, mps.y), (0, 100));
    }

    // 3. Tick 3: enters cell (0, 4) blocked by ObstacleGrid -> transitions to Vanish
    // without mutating any NPC or player life_percent.
    sim.step_ticks(1);
    {
        let (_, m) = sim
            .world
            .missiles
            .get_by_net_id(9001)
            .expect("missile still tracked until removed");
        assert_eq!(m.phase, MissilePhase::Vanish);
    }
    let npc_key = sim.world.get_by_dw_id(TARGET_NPC_ID).expect("npc exists");
    assert_eq!(sim.world.get(npc_key).unwrap().life_percent, 87);
    let local_key = sim.world.local_player.expect("local player exists");
    assert_eq!(sim.world.get(local_key).unwrap().life_percent, 100);

    // 4. 0x75 removes the missile.
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::MissileRemove(S2cMissileRemove { missile_id: 9001 })
    ));
    assert!(sim.world.missiles.is_empty());
    assert!(sim.world.missiles.get_by_net_id(9001).is_none());
}

#[test]
fn cast_release_spawns_homing_missile_preserving_drain_and_sync_world_clears_missiles() {
    let dir = TempVfsDir::new("cast_release_and_clear");
    write_minimal_world_files(&dir, default_skills_tsv(), Some(default_missiles_tsv()));
    let mut sim = build_sim(&dir);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (64, 64))
    ));
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(TARGET_NPC_ID, (64, 192), 1, 4, "Monster")
    ));
    assert!(feed_packet(
        &mut sim,
        &npc_min_sync_life_packet(TARGET_NPC_ID, 92)
    ));

    let local_key = sim.world.local_player.expect("local player exists");
    let target = WireAttackTarget::EntityId(TARGET_NPC_ID);
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 64,
            target_y: 192,
            frames: Some(4),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 102,
            skill_level: 1,
            target,
            release_frame: 2,
            total_frames: 4,
            released: false,
            cooldown_delay_ticks: 5,
            cast_seq: 1,
            chain_depth: 0,
        });
    }

    // Tick 1 (cast start): missile spawns immediately at Attack burst entry while CastReleaseEvent waits for release_frame.
    sim.step_ticks(1);
    assert_eq!(sim.world.missiles.len(), 1);
    assert!(sim.world.drain_cast_release_events().is_empty());
    {
        let (_, spawned) = sim.world.missiles.iter().next().expect("spawned missile");
        assert_eq!(spawned.skill_id, 102);
        assert_eq!(spawned.target_dw_id, Some(TARGET_NPC_ID));
        assert_eq!(spawned.phase, MissilePhase::Fly);
        assert_eq!(spawned.phase_start_tick, 1);
        let mps = map_to_mps(&spawned.spatial);
        assert_eq!((mps.x, mps.y), (64, 74));
    }

    // Tick 2: release_frame reached -> emits CastReleaseEvent without duplicating the missile.
    sim.step_ticks(1);
    assert_eq!(sim.world.missiles.len(), 1);
    let (_, spawned) = sim.world.missiles.iter().next().expect("spawned missile");
    let mps = map_to_mps(&spawned.spatial);
    assert_eq!((mps.x, mps.y), (64, 84));

    let released = sim.world.drain_cast_release_events();
    assert_eq!(
        released,
        vec![CastReleaseEvent {
            caster_dw_id: LOCAL_PLAYER_ID,
            skill_id: 102,
            skill_level: 1,
            target,
            tick: 2,
        }]
    );
    assert_eq!(sim.world.get(local_key).unwrap().doing, NpcDoing::Cast);

    // Step until missile reaches the 3x3 Monster occupancy footprint without mutating life_percent.
    sim.step_ticks(8);
    let (_, hit) = sim.world.missiles.iter().next().expect("missile tracked");
    assert_eq!(hit.phase, MissilePhase::Collision);
    let npc_key = sim.world.get_by_dw_id(TARGET_NPC_ID).unwrap();
    assert_eq!(sim.world.get(npc_key).unwrap().life_percent, 92);

    // 0x22 S2cSyncWorld clears missiles.
    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(2, RegionCoord::new(1, 1))
    ));
    assert!(sim.world.missiles.is_empty());
}

#[test]
fn missile_sync_0x2b_enforces_local_player_skill_region_and_launcher_gates() {
    let dir = TempVfsDir::new("sync_gates");
    write_minimal_world_files(&dir, default_skills_tsv(), Some(default_missiles_tsv()));
    let mut sim = build_sim(&dir);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));

    // Gate 1: local_player must exist.
    let valid_fly = S2cMissileSync {
        phase: MissileSyncPhase::Fly,
        skill_level: 1,
        skill_id: 100,
        mps_x: 0,
        mps_y: 0,
        missile_id: 7001,
        launcher_dw_id: LOCAL_PLAYER_ID,
    };
    assert!(feed_packet(&mut sim, &ServerPacket::MissileSync(valid_fly)));
    assert!(sim.world.missiles.is_empty());

    // Bind local player.
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (0, 0))
    ));

    // Gate 2: invalid skill level rejected.
    let bad_level = S2cMissileSync {
        skill_level: 99,
        ..valid_fly
    };
    assert!(feed_packet(&mut sim, &ServerPacket::MissileSync(bad_level)));
    assert!(sim.world.missiles.is_empty());

    // Gate 3: unloaded region rejected (region (50, 50) is outside 3x3 window around (0, 0)).
    let unloaded_region = S2cMissileSync {
        mps_x: 50 * 512,
        mps_y: 50 * 1024,
        ..valid_fly
    };
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::MissileSync(unloaded_region)
    ));
    assert!(sim.world.missiles.is_empty());

    // Gate 4: missing launcher rejected for non-type-1, accepted for type-1.
    let missing_launcher = S2cMissileSync {
        launcher_dw_id: 0xDEAD,
        ..valid_fly
    };
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::MissileSync(missing_launcher)
    ));
    assert!(sim.world.missiles.is_empty());

    let type1_missing_launcher = S2cMissileSync {
        skill_id: 101,
        missile_id: 7002,
        launcher_dw_id: 0xDEAD,
        ..valid_fly
    };
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::MissileSync(type1_missing_launcher)
    ));
    assert_eq!(sim.world.missiles.len(), 1);
}

#[test]
fn world_state_from_vfs_defaults_missing_missile_tables_and_rejects_malformed() {
    let dir_missing = TempVfsDir::new("missing_missile_tables");
    write_minimal_world_files(&dir_missing, default_skills_tsv(), None);
    let vfs_missing = VirtualFileSystem::new(&dir_missing.root, FindFileMode::DiskFirst);
    let world = WorldState::from_vfs(&vfs_missing)
        .expect("WorldState::from_vfs must succeed when optional missles.txt is absent");
    assert!(world.missile_table.is_empty());

    let dir_bad = TempVfsDir::new("malformed_missile_table");
    write_minimal_world_files(
        &dir_bad,
        default_skills_tsv(),
        Some((b"ID\tName\n0\tInvalidZeroId\n", b"ID\n")),
    );
    let vfs_bad = VirtualFileSystem::new(&dir_bad.root, FindFileMode::DiskFirst);
    let err = WorldState::from_vfs(&vfs_bad)
        .err()
        .expect("malformed missles.txt must fail loudly");
    assert!(matches!(
        err,
        WorldError::Combat(CombatError::MalformedMissileTable { .. })
    ));
}

#[test]
fn world_missile_occupancy_skips_launcher_and_matches_exact_cell_for_non_monsters() {
    let dir = TempVfsDir::new("occ_exact_cell");
    write_minimal_world_files(&dir, default_skills_tsv(), Some(default_missiles_tsv()));
    let mut sim = build_sim(&dir);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (0, 0))
    ));
    // Non-monster Dialoger at cell (0, 2) = (0, 64)
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(TARGET_NPC_ID, (0, 64), 2, 6, "Dialoger")
    ));
    assert!(feed_packet(
        &mut sim,
        &npc_min_sync_life_packet(TARGET_NPC_ID, 75)
    ));

    // HomingBolt (speed=10, dir=0 South) launched from (0, 0) where launcher stands.
    let sync_fly = S2cMissileSync {
        phase: MissileSyncPhase::Fly,
        skill_level: 1,
        skill_id: 102,
        mps_x: 0,
        mps_y: 0,
        missile_id: 8001,
        launcher_dw_id: LOCAL_PLAYER_ID,
    };
    assert!(feed_packet(&mut sim, &ServerPacket::MissileSync(sync_fly)));

    // After 5 ticks: (0, 50) is cell (0, 1) adjacent to Dialoger at (0, 2) -> still Fly.
    sim.step_ticks(5);
    assert_eq!(
        sim.world.missiles.get_by_net_id(8001).unwrap().1.phase,
        MissilePhase::Fly
    );

    // Tick 7: reaches (0, 70) in cell (0, 2) -> collides with non-monster at exact cell,
    // without mutating life_percent.
    sim.step_ticks(2);
    assert_eq!(
        sim.world.missiles.get_by_net_id(8001).unwrap().1.phase,
        MissilePhase::Collision
    );
    let npc_key = sim.world.get_by_dw_id(TARGET_NPC_ID).unwrap();
    assert_eq!(sim.world.get(npc_key).unwrap().life_percent, 75);
}

#[test]
fn world_simulation_step_ticks_drives_type1_sweep_local_cast_and_retirement() {
    let dir = TempVfsDir::new("sim_lifecycle_seam");
    write_minimal_world_files(&dir, default_skills_tsv(), Some(default_missiles_tsv()));
    let mut sim = build_sim(&dir);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (64, 64))
    ));

    // Load only region (0, 0) in ObstacleGrid while subworld has the 3x3 window around (0, 0).
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 0, 0));
    grid.insert_raw_region(
        RegionCoord::new(0, 0),
        [[0u8; REGION_CELL_HEIGHT as usize]; REGION_CELL_WIDTH as usize],
    );
    sim.world.set_obstacle_grid(Some(grid));

    // 1. 0x2b type-1 sync at tick 18 survives tick 36 and expires at tick 54 via WorldSimulation::step_ticks.
    sim.step_ticks(18);
    assert_eq!(sim.world.current_tick, 18);
    let sync_type1 = S2cMissileSync {
        phase: MissileSyncPhase::Fly,
        skill_level: 1,
        skill_id: 101,
        mps_x: 32,
        mps_y: 64,
        missile_id: 9101,
        launcher_dw_id: LOCAL_PLAYER_ID,
    };
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::MissileSync(sync_type1)
    ));
    assert_eq!(
        sim.world
            .missiles
            .get_by_net_id(9101)
            .expect("type-1 synced at 18")
            .1
            .last_sync_tick,
        18
    );

    // Step to tick 36: 36 - 18 == 18 (not > 18) -> survives.
    sim.step_ticks(18);
    assert_eq!(sim.world.current_tick, 36);
    assert!(sim.world.missiles.get_by_net_id(9101).is_some());

    // Step to tick 54: 54 - 18 == 36 > 18 -> retired by WorldState::step_single_tick sweep.
    sim.step_ticks(18);
    assert_eq!(sim.world.current_tick, 54);
    assert!(sim.world.missiles.get_by_net_id(9101).is_none());
    assert!(sim.world.missiles.is_empty());

    // 2. Local type-1 cast released on a sweep tick >= 36 (tick 72) survives spawn tick and tick 90,
    //    then expires at tick 108.
    sim.step_ticks(16);
    assert_eq!(sim.world.current_tick, 70);
    let local_key = sim.world.local_player.expect("local player exists");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 64,
            target_y: 64,
            frames: Some(4),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 101,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 64, y: 64 },
            release_frame: 2,
            total_frames: 4,
            released: false,
            cooldown_delay_ticks: 5,
            cast_seq: 1,
            chain_depth: 0,
        });
    }
    sim.step_ticks(2);
    assert_eq!(sim.world.current_tick, 72);
    assert_eq!(sim.world.missiles.len(), 1);
    let (_, local_type1) = sim
        .world
        .missiles
        .iter()
        .next()
        .expect("local type-1 alive");
    assert_eq!(local_type1.missile_type, 1);
    // Cast-start spawn runs on tick 71 (Attack burst entry).
    assert_eq!(local_type1.last_sync_tick, 71);

    // Tick 90 (90 - 71 == 19 > 18): retired on sweep tick 90.
    sim.step_ticks(18);
    assert_eq!(sim.world.current_tick, 90);
    assert!(sim.world.missiles.is_empty());

    // 3. Vanish completion retires normal missile after entering Vanish via 0x2b.
    let sync_vanish = S2cMissileSync {
        phase: MissileSyncPhase::Vanish,
        skill_level: 1,
        skill_id: 100,
        mps_x: 64,
        mps_y: 64,
        missile_id: 9102,
        launcher_dw_id: LOCAL_PLAYER_ID,
    };
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::MissileSync(sync_vanish)
    ));
    assert!(sim.world.missiles.get_by_net_id(9102).is_some());
    sim.step_ticks(1);
    assert!(sim.world.missiles.get_by_net_id(9102).is_none());
    assert!(sim.world.missiles.is_empty());

    // 4. Unloaded-region retirement: missile in subworld-loaded (1, 0) absent from ObstacleGrid retires.
    let sync_unloaded = S2cMissileSync {
        phase: MissileSyncPhase::Fly,
        skill_level: 1,
        skill_id: 100,
        mps_x: 512,
        mps_y: 0,
        missile_id: 9103,
        launcher_dw_id: LOCAL_PLAYER_ID,
    };
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::MissileSync(sync_unloaded)
    ));
    assert!(sim.world.missiles.get_by_net_id(9103).is_some());
    sim.step_ticks(1);
    assert!(sim.world.missiles.get_by_net_id(9103).is_none());
    assert!(sim.world.missiles.is_empty());
}

#[test]
fn tuy_quyen_112_spawns_missile_68_at_cast_start_with_wait_17_and_emits_vanish_sfx() {
    let dir = TempVfsDir::new("tuy_quyen_112");
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\n",
        "112\t1\t10\t10\t300\t19\t68\t18\t1\t0\n",
    )
    .as_bytes();
    let missiles_defs = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "68\tDrunkenFist\t2\t2\t0\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
    )
    .as_bytes();
    let missiles_res = concat!(
        "ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n",
        "68\t\t\t丐帮\\308_a2(醉拳).3e\t\t\t\n",
    )
    .as_bytes();
    write_minimal_world_files(&dir, skills_tsv, Some((missiles_defs, missiles_res)));
    let mut sim = build_sim(&dir);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (64, 64))
    ));

    let local_key = sim.world.local_player.expect("local player exists");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 64,
            target_y: 64,
            frames: Some(23),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 112,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 64, y: 64 },
            release_frame: 19,
            total_frames: 23,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
    }

    // Tick 1: spawns Missile 68 immediately at cast start with wait_ticks = 17 (not 19 + 18).
    sim.step_ticks(1);
    assert_eq!(sim.world.missiles.len(), 1);
    {
        let (_, m) = sim
            .world
            .missiles
            .iter()
            .next()
            .expect("missile 68 spawned");
        assert_eq!(m.def_id, 68);
        assert_eq!(m.wait_ticks, 17);
        assert_eq!(m.phase, MissilePhase::Wait);
        assert_eq!(m.phase_start_tick, 1);
    }
    assert!(sim.world.skill_effects().is_empty());

    // Ticks 2..=17: transitions Wait -> Fly at tick 17.
    sim.step_ticks(16);
    {
        let (_, m) = sim.world.missiles.iter().next().expect("missile 68 alive");
        assert_eq!(m.phase, MissilePhase::Fly);
        assert_eq!(m.phase_start_tick, 17);
    }

    // Tick 19 (release_frame): Missile 68 enters Vanish and spawns detached one-shot VanishSFX.
    sim.step_ticks(2);
    assert_eq!(sim.world.current_tick, 19);
    {
        let (_, m) = sim
            .world
            .missiles
            .iter()
            .next()
            .expect("missile 68 in vanish");
        assert_eq!(m.phase, MissilePhase::Vanish);
        assert_eq!(m.phase_start_tick, 19);
    }
    let expected_vanish = "丐帮\\308_a2(醉拳).3e".as_bytes();
    assert_eq!(sim.world.skill_effects().len(), 1);
    let fx = &sim.world.skill_effects()[0];
    assert_eq!(fx.raw_sfx_path.as_slice(), expected_vanish);
    assert_eq!(fx.start_tick, 19);
    assert_eq!(fx.wait_ticks, 0);
    assert!(!fx.looping);

    // Tick 20: Missile 68 retires, while detached VanishSFX remains active for its bounded lifetime.
    sim.step_ticks(1);
    assert!(sim.world.missiles.is_empty());
    assert_eq!(sim.world.skill_effects().len(), 1);
}

#[test]
fn missle_reference_frame_1_spawns_at_target_entity_ground_and_falls_back_to_caster() {
    let dir = TempVfsDir::new("ref_frame_1");
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\t",
        "MissleNum\tMisslesForm\tMissleReferenceFrame\tValidObject\n",
        "110\t1\t10\t10\t224\t18\t67\t12\t1\t1\t1\t8\n",
    )
    .as_bytes();
    let missiles_defs = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "67\tLiuHeQuanFa\t0\t2\t60\t60\t0\t0\t9\t9\t11\t11\t0\t0\t0\t1\t-1\n",
    )
    .as_bytes();
    let missiles_res = concat!(
        "ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n",
        "67\t\t丐帮\\306_c(六合拳法).3e\t\t\t\t\n",
    )
    .as_bytes();
    write_minimal_world_files(&dir, skills_tsv, Some((missiles_defs, missiles_res)));
    let mut sim = build_sim(&dir);
    let camera = IsometricCamera::with_focus(0, 0, 1280, 720);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (100, 100))
    ));
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(TARGET_NPC_ID, (280, 100), 1, 0, "Monster180")
    ));

    // 1. Entity target 180 MPS away: spawns at target (280, 100), collides via 9x9, emits 306_c.
    let local_key = sim.world.local_player.expect("local player exists");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 280,
            target_y: 100,
            frames: Some(18),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 110,
            skill_level: 1,
            target: WireAttackTarget::EntityId(TARGET_NPC_ID),
            release_frame: 18,
            total_frames: 18,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
    }

    sim.step_ticks(1);
    assert_eq!(sim.world.missiles.len(), 1);
    {
        let (_, m) = sim.world.missiles.iter().next().expect("missile 67");
        assert_eq!(m.def_id, 67);
        assert_eq!(m.wait_ticks, 11);
        assert_eq!(m.dir, 48);
        assert_eq!(m.collid_range_w, 9);
        assert_eq!(m.collid_range_h, 9);
        let mps = map_to_mps(&m.spatial);
        assert_eq!((mps.x, mps.y), (280, 100));
    }

    // Wait -> Fly at tick 11, then Fly -> Collision on tick 12 with snap to monster.
    sim.step_ticks(11);
    assert_eq!(sim.world.current_tick, 12);
    {
        let (_, m) = sim.world.missiles.iter().next().expect("missile 67 hit");
        assert_eq!(m.phase, MissilePhase::Collision);
        let mps = map_to_mps(&m.spatial);
        assert_eq!((mps.x, mps.y), (280, 100));
    }
    let expected_sfx = "丐帮\\306_c(六合拳法).3e".as_bytes();
    assert_eq!(sim.world.skill_effects().len(), 1);
    let fx = &sim.world.skill_effects()[0];
    assert_eq!(fx.raw_sfx_path.as_slice(), expected_sfx);
    assert_eq!(fx.fallback_mps, (280, 100));
    assert_eq!(fx.dir_override, Some(48));
    assert!(fx.rotate_by_dir);

    let frame = sim.render_snapshot(&camera, 16.0);
    assert_eq!(frame.skill_effects.len(), 1);
    assert_eq!(frame.skill_effects[0].dir, 48);
    assert_eq!(frame.skill_effects[0].world_mps, (280, 100));

    // 2. Ground target with MissleReferenceFrame == 1 spawns at ground MPS (240, 100).
    sim.step_ticks(10);
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 240,
            target_y: 100,
            frames: Some(18),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 110,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 240, y: 100 },
            release_frame: 18,
            total_frames: 18,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 2,
            chain_depth: 0,
        });
    }
    sim.step_ticks(1);
    let (_, m_ground) = sim.world.missiles.iter().next().expect("ground missile 67");
    let mps_g = map_to_mps(&m_ground.spatial);
    assert_eq!((mps_g.x, mps_g.y), (240, 100));

    // 3. Missing entity target with MissleReferenceFrame == 1 falls back to caster.spatial (100, 100).
    sim.world.missiles.clear();
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        entity.doing = NpcDoing::Stand;
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 100,
            target_y: 100,
            frames: Some(18),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 110,
            skill_level: 1,
            target: WireAttackTarget::EntityId(0x9999),
            release_frame: 18,
            total_frames: 18,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 3,
            chain_depth: 0,
        });
    }
    sim.step_ticks(1);
    let (_, m_fallback) = sim.world.missiles.iter().next().expect("fallback missile");
    let mps_fb = map_to_mps(&m_fallback.spatial);
    assert_eq!((mps_fb.x, mps_fb.y), (100, 100));
}

#[test]
fn cross_region_rotated_collid_range_valid_object_filter_and_hit_snap() {
    let dir = TempVfsDir::new("cross_region_collid");
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\t",
        "MissleNum\tMisslesForm\tMissleReferenceFrame\tValidObject\n",
        // Hostile-only (ValidObject = 8) directional 9x3 box.
        "200\t1\t10\t10\t300\t10\t70\t0\t1\t0\t0\t8\n",
        // Hostile-only (ValidObject = 8) directional 9x1 rotated box (W=9 along local X, H=1).
        "201\t1\t10\t10\t300\t10\t71\t0\t1\t0\t0\t8\n",
        // MoveKind=0 stationary 3x3 box verifying rotate_by_dir == false.
        "202\t1\t10\t10\t300\t10\t72\t0\t1\t0\t0\t8\n",
    )
    .as_bytes();
    let missiles_defs = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "70\tCrossRegionBox\t0\t5\t60\t0\t0\t0\t9\t3\t1\t1\t0\t0\t0\t1\t-1\n",
        "71\tRotatedStrip\t0\t5\t60\t0\t0\t0\t9\t1\t1\t1\t0\t0\t0\t1\t-1\n",
        "72\tStationaryAoe\t0\t5\t60\t0\t0\t0\t3\t3\t1\t1\t0\t0\t0\t0\t-1\n",
    )
    .as_bytes();
    let missiles_res = concat!(
        "ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n",
        "70\t\thit_70.3e\t\t\t\t\n",
        "71\t\thit_71.3e\t\t\t\t\n",
        "72\t\thit_72.3e\t\t\t\t\n",
    )
    .as_bytes();
    write_minimal_world_files(&dir, skills_tsv, Some((missiles_defs, missiles_res)));
    let mut sim = build_sim(&dir);
    let camera = IsometricCamera::with_focus(0, 0, 1280, 720);

    // Center window at (0, 0) so neighbor (1, 0) is loaded.
    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    // Local player at right edge of region (0, 0): cell (15, 3) => MPS (480, 96).
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (480, 96))
    ));
    // Friendly Dialoger (kind 6, relation 0x40) in neighbor region (1, 0) at cell (0, 3) => (512, 96).
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(0x3001, (512, 96), 2, 6, "NeighborDialoger")
    ));
    // Hostile CombatNpc (kind 0, relation 0x8) in neighbor region (1, 0) at cell (2, 3) => (576, 96).
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(TARGET_NPC_ID, (576, 96), 1, 0, "NeighborMonster")
    ));

    // 1. Cross-region 9x3 scan facing East (dir=48): skips Dialoger (0x40), hits Monster (0x8), snaps to (576, 96).
    let local_key = sim.world.local_player.expect("local player exists");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 576,
            target_y: 96,
            frames: Some(10),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 200,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 576, y: 96 },
            release_frame: 10,
            total_frames: 10,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
    }
    sim.step_ticks(1);
    {
        let (_, m) = sim.world.missiles.iter().next().expect("missile 70");
        assert_eq!(m.phase, MissilePhase::Collision);
        assert_eq!(m.spatial.region, RegionCoord::new(1, 0));
        let mps = map_to_mps(&m.spatial);
        assert_eq!((mps.x, mps.y), (576, 96));
    }
    let fx70 = &sim.world.skill_effects()[0];
    assert_eq!(fx70.raw_sfx_path.as_slice(), b"hit_70.3e");
    assert_eq!(fx70.fallback_mps, (576, 96));
    assert_eq!(fx70.dir_override, Some(48));
    assert!(fx70.rotate_by_dir);

    // 2. Rotated 9x1 strip facing South (dir=0, cos=0, sin=1024): local dx rotates to off_y=-dx,
    //    so it must NOT hit the Monster 3 cells East at (576, 96), proving rotation is applied.
    sim.world.missiles.clear();
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        entity.doing = NpcDoing::Stand;
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 480,
            target_y: 256,
            frames: Some(10),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 201,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 480, y: 256 },
            release_frame: 10,
            total_frames: 10,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 2,
            chain_depth: 0,
        });
    }
    sim.step_ticks(1);
    {
        let (_, m) = sim.world.missiles.iter().next().expect("missile 71");
        assert_eq!(m.dir, 0);
        assert_eq!(
            m.phase,
            MissilePhase::Fly,
            "9x1 strip rotated to South must miss Monster 3 cells East"
        );
    }

    // 3. Place a CombatNpc 3 cells South at (480, 192): the same South-facing 9x1 strip hits and snaps to (480, 192).
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(0x3002, (480, 192), 1, 0, "SouthMonster")
    ));
    sim.step_ticks(1);
    {
        let (_, m) = sim.world.missiles.iter().next().expect("missile 71 hit");
        assert_eq!(m.phase, MissilePhase::Collision);
        let mps = map_to_mps(&m.spatial);
        assert_eq!((mps.x, mps.y), (480, 192));
    }

    // 4. MoveKind=0 stationary AoE emits rotate_by_dir=false and forwards dir=0 to SkillEffectRenderDescriptor.
    sim.world.missiles.clear();
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(0x3003, (480, 128), 1, 0, "NearMonster")
    ));
    let effects_before = sim.world.skill_effects().len();
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        entity.doing = NpcDoing::Stand;
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 576,
            target_y: 96,
            frames: Some(10),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 202,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 576, y: 96 },
            release_frame: 10,
            total_frames: 10,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 3,
            chain_depth: 0,
        });
    }
    sim.step_ticks(1);
    assert_eq!(sim.world.skill_effects().len(), effects_before + 1);
    let fx72 = sim.world.skill_effects().last().expect("hit_72 effect");
    assert_eq!(fx72.raw_sfx_path.as_slice(), b"hit_72.3e");
    assert_eq!(fx72.dir_override, Some(48));
    assert!(!fx72.rotate_by_dir);

    let frame = sim.render_snapshot(&camera, 16.0);
    let desc72 = frame
        .skill_effects
        .iter()
        .find(|d| d.raw_sfx_path.as_slice() == b"hit_72.3e")
        .expect("hit_72 render descriptor");
    assert_eq!(
        desc72.dir, 0,
        "MoveKind=0 must suppress yaw rotation in render_bridge"
    );
}

#[test]
fn real_pak_luc_hop_quyen_phap_110_spawns_missile_67_at_target_collides_and_emits_306_c() {
    let client_path = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    if !client_path.exists() {
        eprintln!(
            "Skipping real client test: {} not found",
            client_path.display()
        );
        return;
    }
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            if let Ok(archive) = PakArchive::open(&pak_path) {
                vfs.add_package(archive);
            }
        }
    }

    let mut sim = WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation::new must succeed");

    // Verify real PAK skills.txt row 110 & missles.txt row 67 parsed cleanly.
    let row = sim
        .world
        .skills
        .combat_row(110)
        .expect("Skill 110 (Luc Hop Quyen Phap) in real skills.txt");
    assert_eq!(row.missile_id, 67);
    assert_eq!(row.missle_reference_frame, 1);
    assert_eq!(row.missle_generate_order, 2);
    assert_eq!(row.missile_wait_time, 12);
    assert_eq!(row.sub_skill1_id, 239);

    let def67 = sim
        .world
        .missile_table
        .get_def(67)
        .expect("Missile 67 in real missles.txt");
    assert_eq!(def67.collid_range_w, 9);
    assert_eq!(def67.collid_range_h, 9);
    assert_eq!(def67.auto_explode, 0);
    assert_eq!(def67.move_kind, 1);
    assert_eq!(def67.lifetime, 2);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (100, 100))
    ));
    // Place hostile CombatNpc 180 MPS away from caster.
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(TARGET_NPC_ID, (280, 100), 1, 0, "TargetMonster")
    ));

    let local_key = sim.world.local_player.expect("local player exists");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 280,
            target_y: 100,
            frames: Some(18),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 110,
            skill_level: 1,
            target: WireAttackTarget::EntityId(TARGET_NPC_ID),
            release_frame: 18,
            total_frames: 18,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
    }

    // Tick 1: Missile 67 spawns at target (280, 100) via MissleReferenceFrame == 1.
    sim.step_ticks(1);
    assert_eq!(sim.world.missiles.len(), 1);
    {
        let (_, m) = sim.world.missiles.iter().next().expect("missile 67");
        assert_eq!(m.def_id, 67);
        assert_eq!(m.phase, MissilePhase::Wait);
        assert_eq!(m.wait_ticks, 11);
        assert_eq!(m.dir, 48);
        let mps = map_to_mps(&m.spatial);
        assert_eq!((mps.x, mps.y), (280, 100));
    }

    // Step through wait (ticks 2..=11 -> Fly) and collision (tick 12 -> Collision + 306_c).
    sim.step_ticks(11);
    assert_eq!(sim.world.current_tick, 12);
    {
        let (_, m) = sim
            .world
            .missiles
            .iter()
            .next()
            .expect("missile 67 collided");
        assert_eq!(m.phase, MissilePhase::Collision);
        let mps = map_to_mps(&m.spatial);
        assert_eq!((mps.x, mps.y), (280, 100));
    }

    let collision_fx = sim
        .world
        .skill_effects()
        .iter()
        .find(|fx| jx2_data::encoding::decode_text(&fx.raw_sfx_path) == "丐帮\\306_c(六合拳法).3e")
        .expect("real PAK Missile 67 CollisionSFX 丐帮\\306_c(六合拳法).3e must spawn");
    assert_eq!(collision_fx.fallback_mps, (280, 100));
    assert_eq!(collision_fx.dir_override, Some(48));
    assert!(collision_fx.rotate_by_dir);
}

#[test]
fn missile_wait_ticks_scales_with_launcher_burst_speed_rate() {
    let dir = TempVfsDir::new("wait_ticks_burst_speed_rate");
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\tValidObject\tMissleReferenceFrame\n",
        "110\t1\t10\t10\t300\t18\t67\t12\t1\t0\t456\t1\n",
    )
    .as_bytes();
    let missiles_defs = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "67\tLucHopMissile\t0\t2\t60\t0\t0\t0\t9\t9\t1\t1\t0\t0\t0\t1\t-1\n",
    )
    .as_bytes();
    let missiles_res = concat!(
        "ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n",
        "67\t\thit_306c.3e\t\t\t\t\n",
    )
    .as_bytes();
    write_minimal_world_files(&dir, skills_tsv, Some((missiles_defs, missiles_res)));
    let mut sim = build_sim(&dir);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (100, 100))
    ));
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(TARGET_NPC_ID, (280, 100), 1, 0, "TargetMonster")
    ));

    let local_key = sim.world.local_player.expect("local player exists");
    let target_key = sim
        .world
        .get_by_dw_id(TARGET_NPC_ID)
        .expect("target exists");
    assert_eq!(sim.world.get(local_key).unwrap().burst_speed_rate, 100);

    // 1. Local launcher with burst_speed_rate = 138 scales wait 12 -> 8 -> wait_ticks = 7,
    //    transitions Wait -> Fly on tick 7, and collides on tick 8 before target dies on tick 9.
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        entity.burst_speed_rate = 138;
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 280,
            target_y: 100,
            frames: Some(13),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 110,
            skill_level: 1,
            target: WireAttackTarget::EntityId(TARGET_NPC_ID),
            release_frame: 13,
            total_frames: 13,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
    }

    sim.step_ticks(1);
    assert_eq!(sim.world.current_tick, 1);
    assert_eq!(sim.world.missiles.len(), 1);
    {
        let (_, m) = sim.world.missiles.iter().next().expect("missile 67");
        assert_eq!(m.phase, MissilePhase::Wait);
        assert_eq!(m.wait_ticks, 7);
    }

    // Ticks 2..=6 remain in Wait; tick 7 transitions Wait -> Fly.
    sim.step_ticks(5);
    assert_eq!(sim.world.current_tick, 6);
    assert_eq!(
        sim.world.missiles.iter().next().unwrap().1.phase,
        MissilePhase::Wait
    );
    sim.step_ticks(1);
    assert_eq!(sim.world.current_tick, 7);
    assert_eq!(
        sim.world.missiles.iter().next().unwrap().1.phase,
        MissilePhase::Fly
    );

    // Tick 8: collides while target is alive and emits CollisionSFX.
    sim.step_ticks(1);
    assert_eq!(sim.world.current_tick, 8);
    assert_eq!(
        sim.world.missiles.iter().next().unwrap().1.phase,
        MissilePhase::Collision
    );
    assert!(sim
        .world
        .skill_effects()
        .iter()
        .any(|fx| fx.raw_sfx_path.as_slice() == b"hit_306c.3e"));

    // Tick 9: target enters Death after collision already occurred on tick 8.
    sim.world.get_mut(target_key).unwrap().doing = NpcDoing::Death;
    sim.step_ticks(1);
    assert_eq!(sim.world.current_tick, 9);
    assert!(sim
        .world
        .skill_effects()
        .iter()
        .any(|fx| fx.raw_sfx_path.as_slice() == b"hit_306c.3e"));

    // 2. Remote S2C 0x26 Attack stores burst_speed_rate = ((param4 >> 16) & 0xff) * 10 (or 100 if 0).
    let remote_id = 0x3001;
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(remote_id, (140, 100), 1, 5, "RemoteCaster")
    ));
    let remote_key = sim.world.get_by_dw_id(remote_id).expect("remote caster");
    assert_eq!(sim.world.get(remote_key).unwrap().burst_speed_rate, 100);

    assert!(feed_packet(
        &mut sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: remote_id,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: TARGET_NPC_ID as i32,
            param_z: (1 << 16) | 110,
            extra: 0,
            skill_params: Some((14 << 16, 0)),
        })
    ));
    assert_eq!(sim.world.get(remote_key).unwrap().burst_speed_rate, 140);
    sim.step_ticks(1);
    let remote_missile = sim
        .world
        .missiles
        .iter()
        .find(|(_, m)| m.launcher_dw_id == remote_id)
        .expect("remote missile spawned")
        .1;
    assert_eq!(remote_missile.wait_ticks, 7);

    // Zero action_rate byte falls back to 100.
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: remote_id,
            cmd_kind: NpcCommandKind::Attack,
            param_x: -1,
            param_y: TARGET_NPC_ID as i32,
            param_z: (1 << 16) | 110,
            extra: 0,
            skill_params: Some((0, 0)),
        })
    ));
    assert_eq!(sim.world.get(remote_key).unwrap().burst_speed_rate, 100);

    // 3. Kind14 launchers keep unscaled wait_ticks = 11 even with elevated burst_speed_rate.
    let kind14_id = 0x3002;
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(kind14_id, (140, 120), 1, 14, "Kind14Launcher")
    ));
    let kind14_key = sim.world.get_by_dw_id(kind14_id).expect("kind14 launcher");
    {
        let entity = sim.world.get_mut(kind14_key).unwrap();
        assert_eq!(entity.kind, NpcKind::Kind14);
        entity.burst_speed_rate = 138;
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 280,
            target_y: 100,
            frames: Some(18),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 110,
            skill_level: 1,
            target: WireAttackTarget::EntityId(TARGET_NPC_ID),
            release_frame: 18,
            total_frames: 18,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
    }
    sim.step_ticks(1);
    let kind14_missile = sim
        .world
        .missiles
        .iter()
        .find(|(_, m)| m.launcher_dw_id == kind14_id)
        .expect("kind14 missile spawned")
        .1;
    assert_eq!(kind14_missile.wait_ticks, 11);
}

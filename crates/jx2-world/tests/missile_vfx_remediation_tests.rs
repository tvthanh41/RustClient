use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_combat::MissileSpawnParams;
use jx2_protocol::npc::{S2cNpcSyncWithoutPos, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    MissileSyncPhase, ProtocolDispatcher, S2cMissileSync, S2cNpcMedSync, ServerPacket,
    WireAttackTarget,
};
use jx2_render::coords::{mps_to_map, RegionCoord, WorldMpsCoord};
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::{
    dir64_from_delta, ActiveCastState, NpcCommand, NpcDoing, NpcKind, WorldSimulation,
};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);
static CAST_SEQ_COUNTER: AtomicU64 = AtomicU64::new(1);

const LOCAL_PLAYER_ID: u32 = 0x1001;

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_missile_vfx_remediation_{prefix}_{}_{}",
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

fn write_base_world_files(
    dir: &TempVfsDir,
    skills_tsv: &[u8],
    missiles_tsv: &[u8],
    missile_res_tsv: &[u8],
) {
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
    dir.write_file("settings/skill/skills.txt", skills_tsv);
    dir.write_file("settings/skill/missles.txt", missiles_tsv);
    dir.write_file("settings/skill/missle_res.txt", missile_res_tsv);
}

fn build_sim(dir: &TempVfsDir) -> WorldSimulation {
    let vfs = Arc::new(VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst));
    WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed")
}

fn feed_packet(sim: &mut WorldSimulation, packet: &ServerPacket) {
    let mut encoder = ProtocolDispatcher::new();
    let frame = encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    assert!(
        sim.feed_network_frame(&frame),
        "S2C packet must apply cleanly"
    );
}

fn spawn_local_player(sim: &mut WorldSimulation, mps: (i32, i32)) {
    feed_packet(
        sim,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(mps.0 / 512, mps.1 / 1024).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_packet(
        sim,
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
        })),
    );
}

fn cast_ground(sim: &mut WorldSimulation, skill_id: u16, skill_level: u8, target: (i32, i32)) {
    let caster_key = sim
        .world
        .get_by_dw_id(LOCAL_PLAYER_ID)
        .expect("local player must exist");
    let cast_seq = CAST_SEQ_COUNTER.fetch_add(1, Ordering::Relaxed) as u32;
    let entity = sim.world.get_mut(caster_key).expect("local entity");
    entity.doing = NpcDoing::Stand;
    assert!(entity.apply_command(NpcCommand::Attack {
        target_x: target.0,
        target_y: target.1,
        frames: Some(1),
    }));
    entity.active_cast = Some(ActiveCastState {
        skill_id,
        skill_level,
        target: WireAttackTarget::GroundMps {
            x: target.0,
            y: target.1,
        },
        release_frame: 1,
        total_frames: 1,
        released: false,
        cooldown_delay_ticks: 0,
        cast_seq,
        chain_depth: 0,
    });
}

#[test]
fn onfly_periodic_skill_and_type_4_child_spawner_respect_chain_depth() {
    let dir = TempVfsDir::new("onfly_and_type4");
    // Type == 4 param2 packs (skill_id << 16) | skill_level => (301 << 16) | 3 = 19726339.
    let type4_param2 = (301i32 << 16) | 3;
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\t",
        "MissleNum\tMisslesForm\tMissleGenerateOrder\tMissleGenerateData\tLvlSetScript\n",
        "200\t1\t10\t10\t500\t1\t20\t0\t1\t0\t0\t0\tscript/skill/onfly_parent.lua\n",
        "201\t1\t10\t10\t500\t1\t21\t0\t1\t0\t0\t0\tscript/skill/onfly_child.lua\n",
        "300\t1\t10\t10\t500\t1\t30\t0\t1\t0\t0\t0\t\n",
        "301\t1\t10\t10\t500\t1\t31\t0\t1\t0\t0\t0\t\n",
    )
    .as_bytes();
    let missiles_tsv = format!(
        concat!(
            "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
            "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
            "AutoExplode\tMoveKind\tDamageNumLimit\n",
            "20\tOnFlyParent\t0\t12\t60\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
            "21\tOnFlyChild\t0\t10\t60\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
            "30\tType4Spawner\t4\t8\t60\t0\t0\t0\t1\t1\t1\t1\t2\t{}\t0\t0\t-1\n",
            "31\tType4Child\t0\t10\t60\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
        ),
        type4_param2
    );
    let res_tsv = b"ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n";
    write_base_world_files(&dir, skills_tsv, missiles_tsv.as_bytes(), res_tsv);

    dir.write_file(
        "script/skill/onfly_parent.lua",
        concat!(
            "SKILL = {\n",
            "  SKILL_LEVEL_MISSLE_ATTRIB = {\n",
            "    {\"missle_fly_timing_skill_id\", {{1, 201}, {10, 201}}},\n",
            "    {\"missle_fly_timing_cycle\", {{1, 2}, {10, 2}}},\n",
            "  }\n",
            "}\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "script/skill/onfly_child.lua",
        concat!(
            "SKILL = {\n",
            "  SKILL_LEVEL_MISSLE_ATTRIB = {\n",
            "    {\"missle_fly_timing_skill_id\", {{1, 201}, {10, 201}}},\n",
            "    {\"missle_fly_timing_cycle\", {{1, 1}, {10, 1}}},\n",
            "  }\n",
            "}\n",
        )
        .as_bytes(),
    );

    let mut sim = build_sim(&dir);
    spawn_local_player(&mut sim, (256, 256));

    // Part 1: OnFly periodic child skill (200 -> 201 -> ... capped at MAX_MISSILE_CHAIN_DEPTH = 4).
    cast_ground(&mut sim, 200, 5, (280, 256));
    // Tick 1: cast releases Skill 200 missile (age = 0 -> stepped to age = 1 in same or next tick).
    sim.step_ticks(1);
    let initial_200 = sim
        .world
        .missiles
        .iter()
        .filter(|(_, m)| m.skill_id == 200)
        .count();
    assert_eq!(initial_200, 1, "parent OnFly missile must spawn");
    assert_eq!(
        sim.world
            .missiles
            .iter()
            .filter(|(_, m)| m.skill_id == 201)
            .count(),
        0,
        "child must not spawn before interval tick"
    );

    // Tick 2 (parent age == 2): first OnFly child (201, level 5, chain_depth 1) spawns.
    sim.step_ticks(1);
    let children_after_tick2: Vec<_> = sim
        .world
        .missiles
        .iter()
        .filter(|(_, m)| m.skill_id == 201)
        .map(|(_, m)| (m.skill_level, m.chain_depth))
        .collect();
    assert_eq!(children_after_tick2, vec![(5, 1)]);

    // Step 6 more ticks so recursive 201 -> 201 chains hit MAX_MISSILE_CHAIN_DEPTH (4) and stop.
    for _ in 0..6 {
        sim.step_ticks(1);
    }
    let max_depth = sim
        .world
        .missiles
        .iter()
        .filter(|(_, m)| m.skill_id == 201)
        .map(|(_, m)| m.chain_depth)
        .max()
        .expect("chained children must exist");
    assert_eq!(
        max_depth, 4,
        "recursive OnFly chain must reach and cap at MAX_MISSILE_CHAIN_DEPTH (4)"
    );

    // Part 2: Type == 4 periodic child spawner unpacks skill_id (301) and skill_level (3) from param2.
    sim.world.missiles.clear();
    cast_ground(&mut sim, 300, 1, (280, 256));
    sim.step_ticks(1);
    assert_eq!(
        sim.world
            .missiles
            .iter()
            .filter(|(_, m)| m.skill_id == 300)
            .count(),
        1
    );
    assert_eq!(
        sim.world
            .missiles
            .iter()
            .filter(|(_, m)| m.skill_id == 301)
            .count(),
        0,
        "Type 4 child must not spawn before param1 interval"
    );

    sim.step_ticks(1);
    let type4_children: Vec<_> = sim
        .world
        .missiles
        .iter()
        .filter(|(_, m)| m.skill_id == 301)
        .map(|(_, m)| (m.skill_level, m.chain_depth))
        .collect();
    assert_eq!(type4_children, vec![(3, 1)]);
}

#[test]
fn lua_missile_height_param_and_valid_object_overrides_apply_at_spawn() {
    let dir = TempVfsDir::new("lua_overrides");
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\t",
        "MissleNum\tMisslesForm\tValidObject\tLvlSetScript\n",
        "400\t1\t10\t10\t500\t1\t40\t0\t1\t0\t8\tscript/skill/overrides.lua\n",
    )
    .as_bytes();
    let missiles_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "40\tOverrideProbe\t0\t10\t60\t10\t1\t1\t1\t1\t1\t1\t1\t2\t0\t0\t-1\n",
    )
    .as_bytes();
    let res_tsv = b"ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n";
    write_base_world_files(&dir, skills_tsv, missiles_tsv, res_tsv);

    dir.write_file(
        "script/skill/overrides.lua",
        concat!(
            "SKILL = {\n",
            "  SKILL_LEVEL_BASE_ATTRIB = {\n",
            "    {\"skill_valid_object\", {{1, 456}, {10, 456}}},\n",
            "  },\n",
            "  SKILL_LEVEL_MISSLE_ATTRIB = {\n",
            "    {\"missle_height\", {{1, 120}, {10, 120}}},\n",
            "    {\"missle_z_speed\", {{1, 7}, {10, 7}}},\n",
            "    {\"missle_z_acceleration\", {{1, 3}, {10, 3}}},\n",
            "    {\"missle_param1\", {{1, 11}, {10, 11}}},\n",
            "    {\"missle_param2\", {{1, 22}, {10, 22}}},\n",
            "    {\"missle_move_kind\", {{1, 1}, {10, 1}}},\n",
            "    {\"missle_fly_timing_skill_id\", {{1, 401}, {10, 401}}},\n",
            "    {\"missle_fly_timing_cycle\", {{1, 4}, {10, 4}}},\n",
            "  }\n",
            "}\n",
        )
        .as_bytes(),
    );

    let mut sim = build_sim(&dir);
    spawn_local_player(&mut sim, (256, 256));

    // Unmounted cast: Lua overrides apply directly (height = 120, no +35 mount bonus).
    cast_ground(&mut sim, 400, 1, (320, 256));
    sim.step_ticks(1);
    let unmounted = sim
        .world
        .missiles
        .iter()
        .find(|(_, m)| m.skill_id == 400)
        .map(|(_, m)| *m)
        .expect("unmounted missile must spawn");
    // After 1 Fly tick in step_tick, height integrates z_speed once (120 + 7 = 127) and z_speed = 7 - 3 = 4.
    assert_eq!(unmounted.height, 127);
    assert_eq!(unmounted.z_speed, 4);
    assert_eq!(unmounted.z_acceleration, 3);
    assert_eq!(unmounted.param1, 11);
    assert_eq!(unmounted.param2, 22);
    assert_eq!(unmounted.move_kind, 1);
    assert_eq!(unmounted.valid_object, 456);
    assert_eq!(unmounted.onfly_skill_id, 401);
    assert_eq!(unmounted.onfly_interval, 4);
    assert!(!unmounted.launcher_mounted);

    // Mounted cast: ENTITY_FLAG_RIDE_HORSE adds +35 height in InitFly (120 + 35 = 155, then +7 z_speed = 162).
    sim.world.missiles.clear();
    let caster_key = sim
        .world
        .get_by_dw_id(LOCAL_PLAYER_ID)
        .expect("local player");
    sim.world
        .get_mut(caster_key)
        .expect("local entity")
        .set_riding(true);
    cast_ground(&mut sim, 400, 1, (320, 256));
    sim.step_ticks(1);
    let mounted = sim
        .world
        .missiles
        .iter()
        .find(|(_, m)| m.skill_id == 400)
        .map(|(_, m)| *m)
        .expect("mounted missile must spawn");
    assert!(mounted.launcher_mounted);
    assert_eq!(mounted.height, 162);
}

fn cast_ground_from(
    sim: &mut WorldSimulation,
    caster_dw_id: u32,
    skill_id: u16,
    skill_level: u8,
    target: (i32, i32),
) {
    let caster_key = sim
        .world
        .get_by_dw_id(caster_dw_id)
        .expect("caster entity must exist");
    let cast_seq = CAST_SEQ_COUNTER.fetch_add(1, Ordering::Relaxed) as u32;
    let entity = sim.world.get_mut(caster_key).expect("caster entity");
    entity.doing = NpcDoing::Stand;
    assert!(entity.apply_command(NpcCommand::Attack {
        target_x: target.0,
        target_y: target.1,
        frames: Some(1),
    }));
    entity.active_cast = Some(ActiveCastState {
        skill_id,
        skill_level,
        target: WireAttackTarget::GroundMps {
            x: target.0,
            y: target.1,
        },
        release_frame: 1,
        total_frames: 1,
        released: false,
        cooldown_delay_ticks: 0,
        cast_seq,
        chain_depth: 0,
    });
}

#[test]
fn non_local_provisional_and_direct_spawn_missiles_collide_per_valid_object() {
    let dir = TempVfsDir::new("non_local_collision");
    // Skill 110 (Lục Hợp Quyền Pháp): Missile 67, Type=0, AutoExplode=0, ValidObject=456 (hostile 0x08).
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\t",
        "MissleNum\tMisslesForm\tValidObject\tLvlSetScript\n",
        "110\t1\t10\t10\t500\t1\t67\t0\t1\t1\t456\t\n",
    )
    .as_bytes();
    let missiles_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "67\tLiuHeQuanFa\t0\t2\t60\t60\t0\t0\t9\t9\t11\t11\t0\t0\t0\t1\t-1\n",
    )
    .as_bytes();
    let res_tsv = concat!(
        "ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n",
        "67\t\t306_c.3e\t\t\t\t\n",
    )
    .as_bytes();
    write_base_world_files(&dir, skills_tsv, missiles_tsv, res_tsv);

    let mut sim = build_sim(&dir);
    spawn_local_player(&mut sim, (64, 64));

    let count_306_c = |sim: &WorldSimulation| {
        sim.world
            .skill_effects()
            .iter()
            .filter(|e| e.raw_sfx_path == b"306_c.3e")
            .count()
    };

    // 1. Direct-spawned non-local player (no counterpart entry): empty ground must NOT emit 306_c.3e.
    let remote_player_id = 0x2001;
    let local_key = sim
        .world
        .get_by_dw_id(LOCAL_PLAYER_ID)
        .expect("local player");
    let mut remote_seed = sim.world.get(local_key).expect("local entity").clone();
    remote_seed.dw_id = remote_player_id;
    remote_seed.camp = 1;
    remote_seed.spatial = mps_to_map(WorldMpsCoord::new_2d(256, 256));
    remote_seed.region_slot = None;
    let remote_key = sim
        .world
        .spawn_entity(remote_seed)
        .expect("direct-spawn non-local player");
    cast_ground_from(&mut sim, remote_player_id, 110, 6, (300, 256));
    sim.step_ticks(4);
    assert_eq!(
        count_306_c(&sim),
        0,
        "AutoExplode=0 Skill 110 on empty ground must not emit CollisionSFX"
    );

    // 2. Direct-spawn hostile CombatNpc (raw kind 0) right in path -> non-local player collides.
    let monster_a_id = 0x3001;
    let mut monster_a_seed = sim.world.get(local_key).expect("local entity").clone();
    monster_a_seed.dw_id = monster_a_id;
    monster_a_seed.kind = NpcKind::CombatNpc;
    monster_a_seed.camp = 0;
    monster_a_seed.spatial = mps_to_map(WorldMpsCoord::new_2d(288, 256));
    monster_a_seed.region_slot = None;
    sim.world
        .spawn_entity(monster_a_seed)
        .expect("direct-spawn monster_a");
    cast_ground_from(&mut sim, remote_player_id, 110, 6, (288, 256));
    sim.step_ticks(2);
    let after_remote_hit = count_306_c(&sim);
    assert_eq!(
        after_remote_hit, 1,
        "direct-spawn non-local player missile must collide with hostile CombatNpc and emit 306_c.3e"
    );

    // 3. Direct-spawn friendly CombatNpc pair far from players: must NOT collide with each other.
    sim.world.missiles.clear();
    let monster_b_id = 0x3002;
    let mut monster_b_seed = sim.world.get(local_key).expect("local entity").clone();
    monster_b_seed.dw_id = monster_b_id;
    monster_b_seed.kind = NpcKind::CombatNpc;
    monster_b_seed.camp = 0;
    monster_b_seed.spatial = mps_to_map(WorldMpsCoord::new_2d(416, 512));
    monster_b_seed.region_slot = None;
    sim.world
        .spawn_entity(monster_b_seed)
        .expect("direct-spawn monster_b");

    let monster_c_id = 0x3004;
    let mut monster_c_seed = sim.world.get(local_key).expect("local entity").clone();
    monster_c_seed.dw_id = monster_c_id;
    monster_c_seed.kind = NpcKind::CombatNpc;
    monster_c_seed.camp = 0;
    monster_c_seed.spatial = mps_to_map(WorldMpsCoord::new_2d(448, 512));
    monster_c_seed.region_slot = None;
    sim.world
        .spawn_entity(monster_c_seed)
        .expect("direct-spawn monster_c");

    // Cast from monster_b (416, 512) east toward monster_c (448, 512): friendly, must not collide.
    cast_ground_from(&mut sim, monster_b_id, 110, 6, (448, 512));
    sim.step_ticks(3);
    assert_eq!(
        count_306_c(&sim),
        after_remote_hit,
        "monster missile must not collide with same-kind friendly monster under ValidObject=456"
    );

    // Spawn S2C 0x40 Kind4 entity linked to monster_a and cast west toward remote_player (256, 256).
    let linked_0x40_id = 0x3003;
    let mut state_raw = [0u8; 8];
    state_raw[0..4].copy_from_slice(&monster_a_id.to_le_bytes());
    feed_packet(
        &mut sim,
        &ServerPacket::NpcSyncWithoutPos(S2cNpcSyncWithoutPos {
            id: linked_0x40_id,
            npc_setting_idx: 999 << 16,
            mps_x: 288,
            mps_y: 256,
            life_percent: 100,
            duration_s: 30,
            state_raw,
        }),
    );
    cast_ground_from(&mut sim, linked_0x40_id, 110, 6, (256, 256));
    sim.step_ticks(2);
    let after_monster_hit = count_306_c(&sim);
    assert_eq!(
        after_monster_hit,
        after_remote_hit + 1,
        "S2C 0x40 linked Kind4 missile must collide with hostile player"
    );

    // Spawn S2C 0x7e Kind14 missile linked to monster_a (no counterpart entry) aimed west toward remote_player.
    sim.world.missiles.clear();
    feed_packet(
        &mut sim,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 0x3005,
            mps_x: 288,
            mps_y: 256,
            life_percent: 100,
            dir: dir64_from_delta(256 - 288, 0),
            related_id: monster_a_id,
            word_param: 110,
            byte_param1: 6,
            byte_param2: 0,
        }),
    );
    sim.step_ticks(2);
    let after_med_sync_hit = count_306_c(&sim);
    assert_eq!(
        after_med_sync_hit,
        after_monster_hit + 1,
        "S2C 0x7e spawned missile must collide with hostile player via pairwise fallback"
    );

    // 4. Unbound local player (set_local_player without bind_local_player_counterpart) collides.
    sim.world.missiles.clear();
    sim.world.set_local_player(remote_key);
    cast_ground_from(&mut sim, remote_player_id, 110, 6, (288, 256));
    sim.step_ticks(2);
    let after_unbound_hit = count_306_c(&sim);
    assert_eq!(
        after_unbound_hit,
        after_med_sync_hit + 1,
        "unbound local player missile must still collide via pairwise fallback"
    );

    // 5. Missing launcher (launcher_dw_id absent from world) stays conservative -> no collision.
    sim.world.missiles.clear();
    let def67 = sim
        .world
        .missile_table
        .get_def(67)
        .expect("missile 67")
        .clone();
    sim.world.missiles.spawn(
        &def67,
        MissileSpawnParams {
            skill_id: 110,
            skill_level: 6,
            launcher_dw_id: 0xDEAD_BEEF,
            valid_object: 456,
            spatial: mps_to_map(WorldMpsCoord::new_2d(288, 256)),
            spawn_tick: sim.world.current_tick,
            ..Default::default()
        },
    );
    sim.step_ticks(3);
    assert_eq!(
        count_306_c(&sim),
        after_unbound_hit,
        "missile with missing launcher must stay ConservativeUnknown and not collide"
    );
}

#[test]
fn s2c_0x2b_preserves_launcher_dir_and_lua_missile_overrides() {
    let dir = TempVfsDir::new("s2c_0x2b_dir_overrides");
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\t",
        "MissleNum\tMisslesForm\tValidObject\tLvlSetScript\n",
        "400\t1\t10\t10\t500\t1\t40\t0\t1\t0\t8\tscript/skill/sync_overrides.lua\n",
    )
    .as_bytes();
    let missiles_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "40\tSyncProbe\t0\t10\t60\t10\t1\t1\t1\t1\t1\t1\t1\t2\t0\t0\t-1\n",
    )
    .as_bytes();
    let res_tsv = b"ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n";
    write_base_world_files(&dir, skills_tsv, missiles_tsv, res_tsv);

    dir.write_file(
        "script/skill/sync_overrides.lua",
        concat!(
            "SKILL = {\n",
            "  SKILL_LEVEL_BASE_ATTRIB = {\n",
            "    {\"skill_valid_object\", {{1, 456}, {10, 456}}},\n",
            "  },\n",
            "  SKILL_LEVEL_MISSLE_ATTRIB = {\n",
            "    {\"missle_height\", {{1, 120}, {10, 120}}},\n",
            "    {\"missle_z_speed\", {{1, 7}, {10, 7}}},\n",
            "    {\"missle_z_acceleration\", {{1, 3}, {10, 3}}},\n",
            "    {\"missle_param1\", {{1, 11}, {10, 11}}},\n",
            "    {\"missle_param2\", {{1, 22}, {10, 22}}},\n",
            "    {\"missle_move_kind\", {{1, 1}, {10, 1}}},\n",
            "    {\"missle_fly_timing_skill_id\", {{1, 401}, {10, 401}}},\n",
            "    {\"missle_fly_timing_cycle\", {{1, 4}, {10, 4}}},\n",
            "  }\n",
            "}\n",
        )
        .as_bytes(),
    );

    let mut sim = build_sim(&dir);
    spawn_local_player(&mut sim, (256, 256));
    let local_key = sim
        .world
        .get_by_dw_id(LOCAL_PLAYER_ID)
        .expect("local player");
    sim.world.get_mut(local_key).expect("local").dir = 23;

    // 1. Zero delta (same MPS as launcher): preserves launcher.dir (23) and applies Lua overrides.
    feed_packet(
        &mut sim,
        &ServerPacket::MissileSync(S2cMissileSync {
            phase: MissileSyncPhase::Fly,
            skill_level: 1,
            skill_id: 400,
            mps_x: 256,
            mps_y: 256,
            missile_id: 8001,
            launcher_dw_id: LOCAL_PLAYER_ID,
        }),
    );
    let (_, m_same) = sim
        .world
        .missiles
        .get_by_net_id(8001)
        .expect("S2C 0x2b missile must spawn");
    assert_eq!(m_same.dir, 23, "zero-delta S2C 0x2b must keep launcher.dir");
    assert_eq!(m_same.height, 120);
    assert_eq!(m_same.z_speed, 7);
    assert_eq!(m_same.z_acceleration, 3);
    assert_eq!(m_same.param1, 11);
    assert_eq!(m_same.param2, 22);
    assert_eq!(m_same.move_kind, 1);
    assert_eq!(m_same.valid_object, 456);
    assert_eq!(m_same.onfly_skill_id, 401);
    assert_eq!(m_same.onfly_interval, 4);

    // 2. Non-zero delta: resolves dir via dir64_from_delta(dx, dy).
    feed_packet(
        &mut sim,
        &ServerPacket::MissileSync(S2cMissileSync {
            phase: MissileSyncPhase::Fly,
            skill_level: 1,
            skill_id: 400,
            mps_x: 320,
            mps_y: 256,
            missile_id: 8002,
            launcher_dw_id: LOCAL_PLAYER_ID,
        }),
    );
    let (_, m_delta) = sim
        .world
        .missiles
        .get_by_net_id(8002)
        .expect("offset S2C 0x2b missile must spawn");
    let expected_dir = dir64_from_delta(320 - 256, 0);
    assert_ne!(expected_dir, 23);
    assert_eq!(m_delta.dir, expected_dir);

    // 3. Blocked drop gates remain intact: invalid skill_level and missing non-Type-1 launcher.
    feed_packet(
        &mut sim,
        &ServerPacket::MissileSync(S2cMissileSync {
            phase: MissileSyncPhase::Fly,
            skill_level: 0,
            skill_id: 400,
            mps_x: 256,
            mps_y: 256,
            missile_id: 8003,
            launcher_dw_id: LOCAL_PLAYER_ID,
        }),
    );
    assert!(sim.world.missiles.get_by_net_id(8003).is_none());

    feed_packet(
        &mut sim,
        &ServerPacket::MissileSync(S2cMissileSync {
            phase: MissileSyncPhase::Fly,
            skill_level: 1,
            skill_id: 400,
            mps_x: 256,
            mps_y: 256,
            missile_id: 8004,
            launcher_dw_id: 0xDEAD,
        }),
    );
    assert!(sim.world.missiles.get_by_net_id(8004).is_none());
}

#[test]
fn s2c_0x2b_phase2_collision_emits_collision_sfx_and_chained_skill_events() {
    let dir = TempVfsDir::new("s2c_0x2b_phase2_chain");
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\t",
        "MissleNum\tMisslesForm\tValidObject\tLvlSetScript\n",
        "500\t1\t10\t10\t500\t1\t50\t0\t1\t0\t456\tscript/skill/type1_chain.lua\n",
        "502\t1\t10\t10\t500\t1\t52\t0\t1\t0\t456\t\n",
    )
    .as_bytes();
    let missiles_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "50\tType1Hazard\t1\t10\t60\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
        "52\tChainedChild\t0\t10\t60\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
    )
    .as_bytes();
    let res_tsv = concat!(
        "ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n",
        "50\t\ttest\\type1_boom.3e\t\t\t\t\n",
        "52\t\t\t\t\t\t\n",
    )
    .as_bytes();
    write_base_world_files(&dir, skills_tsv, missiles_tsv, res_tsv);

    dir.write_file(
        "script/skill/type1_chain.lua",
        concat!(
            "SKILL = {\n",
            "  SKILL_LEVEL_MISSLE_ATTRIB = {\n",
            "    {\"missle_collide_skill_id\", {{1, 502}, {10, 502}}},\n",
            "  }\n",
            "}\n",
        )
        .as_bytes(),
    );

    let mut sim = build_sim(&dir);
    spawn_local_player(&mut sim, (256, 256));

    // Type == 1 allows missing launcher; phase == 2 (Collision) must emit CollisionSFX and
    // immediately consume chained skill events without waiting for step_ticks().
    feed_packet(
        &mut sim,
        &ServerPacket::MissileSync(S2cMissileSync {
            phase: MissileSyncPhase::Collision,
            skill_level: 3,
            skill_id: 500,
            mps_x: 288,
            mps_y: 256,
            missile_id: 9100,
            launcher_dw_id: 0xBEEF,
        }),
    );

    assert!(
        sim.world
            .skill_effects()
            .iter()
            .any(|e| e.raw_sfx_path == b"test\\type1_boom.3e"),
        "Type == 1 S2C 0x2b phase == 2 must emit CollisionSFX immediately"
    );
    let chained_children: Vec<_> = sim
        .world
        .missiles
        .iter()
        .filter(|(_, m)| m.skill_id == 502)
        .map(|(_, m)| (m.skill_level, m.launcher_dw_id, m.chain_depth))
        .collect();
    assert_eq!(
        chained_children,
        vec![(3, 0xBEEF, 1)],
        "Type == 1 S2C 0x2b phase == 2 must immediately run consume_chained_skill_events()"
    );
}

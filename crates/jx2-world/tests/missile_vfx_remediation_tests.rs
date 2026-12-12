use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket, WireAttackTarget};
use jx2_render::coords::RegionCoord;
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::{ActiveCastState, NpcCommand, NpcDoing, WorldSimulation};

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

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_combat::MissilePhase;
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket, WireAttackTarget};
use jx2_render::coords::{map_to_mps, RegionCoord};
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::{ActiveCastState, NpcCommand, NpcDoing, WorldSimulation};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);
static CAST_SEQ_COUNTER: AtomicU64 = AtomicU64::new(1);

const LOCAL_PLAYER_ID: u32 = 0x1001;
const TARGET_NPC_ID: u32 = 0x2001;

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_missile_forms_{prefix}_{}_{}",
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
            "TestMonster\t4\t0\t0\t100\t8\t0\t0\t0\t0\tMonster\t\n",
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

fn spawn_monster(sim: &mut WorldSimulation, npc_id: u32, mps: (i32, i32)) {
    feed_packet(
        sim,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: npc_id,
            position: PackedNpcPosition {
                mps_x: mps.0 as u32,
                mps_y: mps.1 as u32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: (1u32 << 16) | 1,
            kind: 0,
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
            name: "DummyMob".to_string(),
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
        frames: Some(18),
    }));
    entity.active_cast = Some(ActiveCastState {
        skill_id,
        skill_level,
        target: WireAttackTarget::GroundMps {
            x: target.0,
            y: target.1,
        },
        release_frame: 18,
        total_frames: 18,
        released: false,
        cooldown_delay_ticks: 0,
        cast_seq,
        chain_depth: 0,
    });
}

#[test]
fn missles_form_0_through_4_spawn_distinct_positions_directions_and_staggered_waits() {
    let dir = TempVfsDir::new("forms_0_to_4");
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\t",
        "MissleNum\tMisslesForm\tMissleGenerateOrder\tMissleGenerateData\tLvlSetScript\n",
        // Form 0: Wall/Line (3 missiles, perpendicular spacing 48, sequential wave delay 2)
        "100\t1\t10\t10\t500\t1\t10\t0\t3\t0\t2\t2\tscript/skill/form0.lua\n",
        // Form 1: Line-forward (3 missiles, forward spacing 40)
        "101\t1\t10\t10\t500\t1\t10\t0\t3\t1\t0\t0\tscript/skill/form1.lua\n",
        // Form 2: Spread/Fan (4 missiles, angle step 4, radius 32)
        "102\t1\t10\t10\t500\t1\t10\t0\t4\t2\t0\t0\tscript/skill/form2.lua\n",
        // Form 3: Circle/Ring (8 missiles, radius 64)
        "103\t1\t10\t10\t500\t1\t10\t0\t8\t3\t0\t0\tscript/skill/form3.lua\n",
        // Form 4: Grid/Rect (4 missiles, 2x2 grid)
        "104\t1\t10\t10\t500\t1\t10\t0\t4\t4\t0\t0\tscript/skill/form4.lua\n",
    )
    .as_bytes();
    let missiles_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "10\tStaticProbe\t0\t30\t60\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
    )
    .as_bytes();
    let res_tsv = b"ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n";

    write_base_world_files(&dir, skills_tsv, missiles_tsv, res_tsv);
    dir.write_file(
        "script/skill/form0.lua",
        b"SKILL = { SKILL_LEVEL_MISSLE_ATTRIB = { {\"skill_param1\", {{1, 48}, {10, 48}}} } }\n",
    );
    dir.write_file(
        "script/skill/form1.lua",
        b"SKILL = { SKILL_LEVEL_MISSLE_ATTRIB = { {\"skill_param1\", {{1, 40}, {10, 40}}} } }\n",
    );
    dir.write_file(
        "script/skill/form2.lua",
        b"SKILL = { SKILL_LEVEL_MISSLE_ATTRIB = { {\"skill_param1\", {{1, 4}, {10, 4}}}, {\"skill_param2\", {{1, 32}, {10, 32}}} } }\n",
    );
    dir.write_file(
        "script/skill/form3.lua",
        b"SKILL = { SKILL_LEVEL_MISSLE_ATTRIB = { {\"skill_param2\", {{1, 64}, {10, 64}}} } }\n",
    );
    dir.write_file(
        "script/skill/form4.lua",
        b"SKILL = { SKILL_LEVEL_MISSLE_ATTRIB = { {\"skill_param1\", {{1, 2}, {10, 2}}}, {\"skill_param2\", {{1, 2}, {10, 2}}} } }\n",
    );

    let mut sim = build_sim(&dir);
    let caster_mps = (1024, 1024);
    let target_mps = (1200, 1024); // Due east (dir = 48)
    spawn_local_player(&mut sim, caster_mps);

    // Form 0: Wall/Line — 3 missiles perpendicular to east (distinct Y), staggered wait_ticks.
    cast_ground(&mut sim, 100, 1, target_mps);
    sim.step_ticks(1);
    let form0: Vec<_> = sim.world.missiles.iter().map(|(_, m)| *m).collect();
    assert_eq!(form0.len(), 3, "Form 0 must spawn MissleNum=3 missiles");
    let form0_positions: HashSet<(i32, i32)> = form0
        .iter()
        .map(|m| {
            let p = map_to_mps(&m.spatial);
            (p.x, p.y)
        })
        .collect();
    assert_eq!(
        form0_positions.len(),
        3,
        "Form 0 wall missiles must have 3 distinct positions"
    );
    let mut form0_waits: Vec<i32> = form0.iter().map(|m| m.wait_ticks).collect();
    form0_waits.sort_unstable();
    // Order 2 with gen_data=2 -> raw waits (0, 2, 4) -> MissileEngine wait_ticks (0, 1, 3).
    assert_eq!(
        form0_waits,
        vec![0, 1, 3],
        "MissleGenerateOrder=2 with MissleGenerateData=2 must stagger wait_ticks"
    );
    sim.world.missiles.clear();

    // Form 1: Line-forward — 3 missiles spaced along +X.
    cast_ground(&mut sim, 101, 1, target_mps);
    sim.step_ticks(1);
    let form1: Vec<_> = sim.world.missiles.iter().map(|(_, m)| *m).collect();
    assert_eq!(form1.len(), 3, "Form 1 must spawn MissleNum=3 missiles");
    let mut form1_xs: Vec<i32> = form1.iter().map(|m| map_to_mps(&m.spatial).x).collect();
    form1_xs.sort_unstable();
    assert_eq!(
        form1_xs,
        vec![1024, 1064, 1104],
        "Form 1 line-forward missiles must step forward by param1=40 MPS"
    );
    sim.world.missiles.clear();

    // Form 2: Spread/Fan — 4 missiles with 4 distinct fan directions and positions.
    cast_ground(&mut sim, 102, 1, target_mps);
    sim.step_ticks(1);
    let form2: Vec<_> = sim.world.missiles.iter().map(|(_, m)| *m).collect();
    assert_eq!(form2.len(), 4, "Form 2 must spawn MissleNum=4 missiles");
    let form2_dirs: HashSet<u8> = form2.iter().map(|m| m.dir).collect();
    assert_eq!(
        form2_dirs.len(),
        4,
        "Form 2 spread/fan must produce 4 distinct directions"
    );
    let form2_pos: HashSet<(i32, i32)> = form2
        .iter()
        .map(|m| {
            let p = map_to_mps(&m.spatial);
            (p.x, p.y)
        })
        .collect();
    assert_eq!(
        form2_pos.len(),
        4,
        "Form 2 spread/fan with radius=32 must produce 4 distinct spawn positions"
    );
    sim.world.missiles.clear();

    // Form 3: Circle/Ring — 8 missiles evenly spaced around all 64 directions.
    cast_ground(&mut sim, 103, 1, target_mps);
    sim.step_ticks(1);
    let form3: Vec<_> = sim.world.missiles.iter().map(|(_, m)| *m).collect();
    assert_eq!(form3.len(), 8, "Form 3 must spawn MissleNum=8 missiles");
    let mut form3_dirs: Vec<u8> = form3.iter().map(|m| m.dir).collect();
    form3_dirs.sort_unstable();
    assert_eq!(
        form3_dirs,
        vec![0, 8, 16, 24, 32, 40, 48, 56],
        "Form 3 ring must cover all 8 octants around base_dir=48"
    );
    let form3_pos: HashSet<(i32, i32)> = form3
        .iter()
        .map(|m| {
            let p = map_to_mps(&m.spatial);
            (p.x, p.y)
        })
        .collect();
    assert_eq!(
        form3_pos.len(),
        8,
        "Form 3 ring with radius=64 must produce 8 distinct spawn positions"
    );
    sim.world.missiles.clear();

    // Form 4: Grid/Rect — 4 missiles in a 2x2 grid spaced by 32 MPS.
    cast_ground(&mut sim, 104, 1, target_mps);
    sim.step_ticks(1);
    let form4: Vec<_> = sim.world.missiles.iter().map(|(_, m)| *m).collect();
    assert_eq!(form4.len(), 4, "Form 4 must spawn 2x2=4 missiles");
    let form4_pos: HashSet<(i32, i32)> = form4
        .iter()
        .map(|m| {
            let p = map_to_mps(&m.spatial);
            (p.x, p.y)
        })
        .collect();
    assert_eq!(
        form4_pos.len(),
        4,
        "Form 4 2x2 grid must produce 4 distinct cell positions"
    );
}

#[test]
fn lua_missile_attrib_overrides_apply_lifetime_collide_range_and_piercing_damage_interval() {
    let dir = TempVfsDir::new("lua_overrides_pierce");
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\t",
        "MissleNum\tMisslesForm\tMissleReferenceFrame\tValidObject\tLvlSetScript\n",
        "200\t1\t10\t10\t500\t1\t20\t0\t1\t1\t1\t8\tscript/skill/pierce_aoe.lua\n",
    )
    .as_bytes();
    // Base missles.txt intentionally has tiny LifeTime=2, Speed=50, CollidRange=1x1 so the
    // test proves Lua overrides replace every one of them.
    let missiles_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "20\tGroundAoE\t0\t2\t60\t50\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
    )
    .as_bytes();
    let res_tsv = concat!(
        "ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n",
        "20\t\tpierce_hit.3e\tpierce_end.3e\t\t\t\n",
    )
    .as_bytes();

    write_base_world_files(&dir, skills_tsv, missiles_tsv, res_tsv);
    dir.write_file(
        "settings/skill/skill_res.txt",
        concat!(
            "ID\tName\tTargetSFX\tTargetSFXPos\n",
            "200\tPierceAoE\tpierce_target.3e\t0\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "script/skill/pierce_aoe.lua",
        concat!(
            "SKILL = {\n",
            "    SKILL_LEVEL_MISSLE_ATTRIB = {\n",
            "        {\"missle_life_time\", {{1, 10}, {10, 10}}},\n",
            "        {\"missle_speed\", {{1, 0}, {10, 0}}},\n",
            "        {\"missle_collide_range_w\", {{1, 5}, {10, 5}}},\n",
            "        {\"missle_collide_range_h\", {{1, 5}, {10, 5}}},\n",
            "        {\"missle_vanish_after_collide\", {{1, 1}, {10, 1}}},\n",
            "        {\"missle_damage_interval\", {{1, 4}, {10, 4}}},\n",
            "    }\n",
            "}\n",
        )
        .as_bytes(),
    );

    let mut sim = build_sim(&dir);
    spawn_local_player(&mut sim, (1024, 1024));
    // Place enemy monster 2 cells (+64 MPS) from the ground target: outside 1x1, inside 5x5.
    spawn_monster(&mut sim, TARGET_NPC_ID, (1184, 1024));

    cast_ground(&mut sim, 200, 1, (1120, 1024));
    sim.step_ticks(1);

    // Tick 1 (age = 1): missile stays alive in Fly, overrides applied, first hit emitted.
    let (_, m) = sim
        .world
        .missiles
        .iter()
        .next()
        .expect("piercing missile must survive first collision");
    assert_eq!(m.phase, MissilePhase::Fly);
    assert_eq!(m.lifetime, 10, "missle_life_time Lua override must apply");
    assert_eq!(m.speed, 0, "missle_speed Lua override must apply");
    assert_eq!(m.collid_range_w, 5);
    assert_eq!(m.collid_range_h, 5);
    assert!(!m.vanish_after_collide);
    assert_eq!(m.damage_interval, 4);
    assert_eq!(m.last_damage_tick, Some(1));
    let m_mps = map_to_mps(&m.spatial);
    assert_eq!(
        (m_mps.x, m_mps.y),
        (1120, 1024),
        "piercing missile must skip hit-NPC snap and remain at its own position"
    );
    let hit_sfx_count = |s: &WorldSimulation| {
        s.world
            .skill_effects()
            .iter()
            .filter(|fx| fx.raw_sfx_path == b"pierce_hit.3e")
            .count()
    };
    let target_sfx_anchors = |s: &WorldSimulation| -> Vec<Option<u32>> {
        s.world
            .skill_effects()
            .iter()
            .filter(|fx| fx.raw_sfx_path == b"pierce_target.3e")
            .map(|fx| fx.anchor_dw_id)
            .collect()
    };
    assert_eq!(hit_sfx_count(&sim), 1, "first piercing hit must emit SFX");
    assert_eq!(
        target_sfx_anchors(&sim),
        vec![Some(TARGET_NPC_ID)],
        "first piercing hit must emit skill_res TargetSFX anchored to the hit NPC"
    );

    // Ticks 2..=4 (age 2, 3, 4): suppressed by damage_interval=4; still alive past base LifeTime=2.
    sim.step_ticks(3);
    assert_eq!(
        hit_sfx_count(&sim),
        1,
        "damage_interval=4 must block hits before age=5"
    );
    assert_eq!(
        target_sfx_anchors(&sim).len(),
        1,
        "damage_interval=4 must also suppress piercing TargetSFX before age=5"
    );
    let (_, m) = sim
        .world
        .missiles
        .iter()
        .next()
        .expect("missile must remain alive past base LifeTime=2");
    assert_eq!(m.phase, MissilePhase::Fly);
    assert_eq!(m.last_damage_tick, Some(1));

    // Tick 5 (age = 5): interval boundary reached -> emits second piercing hit.
    sim.step_ticks(1);
    assert_eq!(
        hit_sfx_count(&sim),
        2,
        "damage_interval=4 boundary at age=5 must emit second piercing hit"
    );
    assert_eq!(
        target_sfx_anchors(&sim),
        vec![Some(TARGET_NPC_ID), Some(TARGET_NPC_ID)],
        "damage_interval=4 boundary at age=5 must emit second piercing TargetSFX"
    );
    let (_, m) = sim
        .world
        .missiles
        .iter()
        .next()
        .expect("missile must stay alive at age=5");
    assert_eq!(m.last_damage_tick, Some(5));

    // Advance past lifetime=10 -> vanishes and retires cleanly.
    sim.step_ticks(7);
    assert!(
        sim.world.missiles.is_empty(),
        "piercing missile must retire once Lua life_time=10 expires"
    );
    assert!(
        sim.world
            .skill_effects()
            .iter()
            .any(|fx| fx.raw_sfx_path == b"pierce_end.3e"),
        "vanish SFX must emit when piercing missile expires"
    );
}

#[test]
fn chained_collide_and_vanish_skills_spawn_children_and_enforce_recursion_cap() {
    let dir = TempVfsDir::new("chained_skills");
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\t",
        "MissleNum\tMisslesForm\tMissleReferenceFrame\tValidObject\tLvlSetScript\n",
        // Parent skill 300: spawns child 301 on Collision and child 302 on Vanish.
        "300\t1\t10\t10\t500\t1\t30\t0\t1\t1\t1\t8\tscript/skill/parent.lua\n",
        "301\t1\t10\t10\t500\t1\t31\t0\t1\t1\t0\t8\t\n",
        "302\t1\t10\t10\t500\t1\t32\t0\t1\t1\t0\t8\t\n",
        // Self-recursive skill 310: missle_vanish_skill_id = 310 (must hit recursion cap).
        "310\t1\t10\t10\t500\t1\t33\t0\t1\t1\t0\t8\tscript/skill/self_chain.lua\n",
    )
    .as_bytes();
    let missiles_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "30\tParentShot\t0\t10\t60\t0\t0\t0\t3\t3\t3\t3\t0\t0\t0\t0\t-1\n",
        "31\tCollideChild\t0\t10\t60\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
        "32\tVanishChild\t0\t10\t60\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
        "33\tSelfChainShot\t0\t1\t60\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
    )
    .as_bytes();
    let res_tsv = b"ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n";

    write_base_world_files(&dir, skills_tsv, missiles_tsv, res_tsv);
    dir.write_file(
        "script/skill/parent.lua",
        concat!(
            "SKILL = {\n",
            "    SKILL_LEVEL_MISSLE_ATTRIB = {\n",
            "        {\"missle_vanish_after_collide\", {{1, 0}, {10, 0}}},\n",
            "        {\"missle_collide_skill_id\", {{1, 301}, {10, 301}}},\n",
            "        {\"missle_vanish_skill_id\", {{1, 302}, {10, 302}}},\n",
            "    }\n",
            "}\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "script/skill/self_chain.lua",
        concat!(
            "SKILL = {\n",
            "    SKILL_LEVEL_MISSLE_ATTRIB = {\n",
            "        {\"missle_vanish_skill_id\", {{1, 310}, {10, 310}}},\n",
            "    }\n",
            "}\n",
        )
        .as_bytes(),
    );

    let mut sim = build_sim(&dir);
    spawn_local_player(&mut sim, (1024, 1024));
    spawn_monster(&mut sim, TARGET_NPC_ID, (1120, 1024));

    // 1. Parent skill 300 hits monster -> Collision spawns child 301 immediately.
    cast_ground(&mut sim, 300, 1, (1120, 1024));
    sim.step_ticks(1);
    let collide_children: Vec<_> = sim
        .world
        .missiles
        .iter()
        .filter(|(_, m)| m.skill_id == 301)
        .map(|(_, m)| *m)
        .collect();
    assert_eq!(
        collide_children.len(),
        1,
        "OnCollision must spawn chained collide_skill_id=301"
    );
    assert_eq!(collide_children[0].def_id, 31);
    assert_eq!(collide_children[0].chain_depth, 1);

    // Next tick: parent 300 transitions Collision -> Vanish and spawns child 302.
    sim.step_ticks(1);
    let vanish_children: Vec<_> = sim
        .world
        .missiles
        .iter()
        .filter(|(_, m)| m.skill_id == 302)
        .map(|(_, m)| *m)
        .collect();
    assert_eq!(
        vanish_children.len(),
        1,
        "OnVanish must spawn chained vanish_skill_id=302"
    );
    assert_eq!(vanish_children[0].def_id, 32);
    assert_eq!(vanish_children[0].chain_depth, 1);

    // 2. Self-recursive skill 310 must stop cleanly at the chain depth cap.
    sim.world.missiles.clear();
    cast_ground(&mut sim, 310, 1, (1024, 1024));
    let mut max_depth_seen = 0u8;
    for _ in 0..20 {
        sim.step_ticks(1);
        for (_, m) in sim.world.missiles.iter() {
            if m.skill_id == 310 {
                max_depth_seen = max_depth_seen.max(m.chain_depth);
            }
        }
    }
    assert_eq!(
        max_depth_seen, 4,
        "self-recursive chained skill must stop at MAX_MISSILE_CHAIN_DEPTH=4"
    );
    assert!(
        sim.world.missiles.is_empty(),
        "self-recursive chain must fully retire without infinite spawning"
    );
}

#[test]
fn forms_0_1_2_do_not_displace_by_generate_data_when_skill_param1_is_zero() {
    let dir = TempVfsDir::new("forms_param1_zero");
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\t",
        "MissleNum\tMisslesForm\tMissleGenerateOrder\tMissleGenerateData\tLvlSetScript\n",
        "400\t1\t10\t10\t500\t1\t10\t0\t3\t0\t2\t5\t\n",
        "401\t1\t10\t10\t500\t1\t10\t0\t3\t1\t2\t5\t\n",
        "402\t1\t10\t10\t500\t1\t10\t0\t4\t2\t2\t5\t\n",
    )
    .as_bytes();
    let missiles_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "10\tStaticProbe\t0\t30\t60\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
    )
    .as_bytes();
    let res_tsv = b"ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n";

    write_base_world_files(&dir, skills_tsv, missiles_tsv, res_tsv);
    let mut sim = build_sim(&dir);
    let caster_mps = (1024, 1024);
    let target_mps = (1200, 1024); // Due east (dir = 48)
    spawn_local_player(&mut sim, caster_mps);

    for (skill_id, expected_count) in [(400u16, 3usize), (401, 3), (402, 4)] {
        cast_ground(&mut sim, skill_id, 1, target_mps);
        sim.step_ticks(1);
        let spawned: Vec<_> = sim.world.missiles.iter().map(|(_, m)| *m).collect();
        assert_eq!(spawned.len(), expected_count);
        for m in &spawned {
            let p = map_to_mps(&m.spatial);
            assert_eq!(
                (p.x, p.y),
                caster_mps,
                "skill {skill_id} with skill_param1=0 must not displace position using gen_data or constants"
            );
            assert_eq!(
                m.dir, 48,
                "skill {skill_id} with skill_param1=0 must keep base_dir=48"
            );
        }
        let mut waits: Vec<i32> = spawned.iter().map(|m| m.wait_ticks).collect();
        waits.sort_unstable();
        let expected_waits: Vec<i32> = (0..expected_count as i32)
            .map(|i| {
                let raw = i * 5;
                if raw > 1 {
                    raw - 1
                } else {
                    raw
                }
            })
            .collect();
        assert_eq!(
            waits, expected_waits,
            "skill {skill_id} must still use MissleGenerateData=5 for wait_ticks"
        );
        sim.world.missiles.clear();
    }
}

#[test]
fn generate_orders_3_4_6_match_legacy_timing_contracts() {
    let dir = TempVfsDir::new("gen_orders_346");
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\t",
        "MissleNum\tMisslesForm\tMissleGenerateOrder\tMissleGenerateData\tLvlSetScript\n",
        // Order 3: idx * gen_data ± rand(gen_data / 2), base_wait=20 so wait_ticks = 20 + extra - 1
        "503\t1\t10\t10\t500\t1\t10\t20\t6\t1\t3\t10\t\n",
        // Order 4: rand(gen_data) in 0..gen_data
        "504\t1\t10\t10\t500\t1\t10\t20\t6\t1\t4\t10\t\n",
        // Order 6: unique random slot in 0..gen_data without replacement
        "506\t1\t10\t10\t500\t1\t10\t20\t6\t1\t6\t10\t\n",
    )
    .as_bytes();
    let missiles_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "10\tStaticProbe\t0\t100\t60\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
    )
    .as_bytes();
    let res_tsv = b"ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n";

    write_base_world_files(&dir, skills_tsv, missiles_tsv, res_tsv);
    let mut sim = build_sim(&dir);
    spawn_local_player(&mut sim, (1024, 1024));

    // Order 3: sorted extras must grow across indices (not alternating 0/10) and stay within
    // [max(0, idx*10 - 5), idx*10 + 5].
    cast_ground(&mut sim, 503, 1, (1200, 1024));
    sim.step_ticks(1);
    let mut order3_extras: Vec<i32> = sim
        .world
        .missiles
        .iter()
        .map(|(_, m)| m.wait_ticks + 1 - 20)
        .collect();
    assert_eq!(order3_extras.len(), 6);
    order3_extras.sort_unstable();
    for (idx, &extra) in order3_extras.iter().enumerate() {
        let lo = ((idx as i32) * 10 - 5).max(0);
        let hi = (idx as i32) * 10 + 5;
        assert!(
            (lo..=hi).contains(&extra),
            "order 3 idx={idx} extra={extra} outside [{lo}, {hi}]"
        );
    }
    assert!(
        *order3_extras.last().unwrap() >= 45,
        "order 3 must scale with idx*gen_data, got {order3_extras:?}"
    );
    sim.world.missiles.clear();

    // Order 4: every offset must lie strictly in 0..gen_data (0..10), never (total-1-idx)*gen_data.
    cast_ground(&mut sim, 504, 1, (1200, 1024));
    sim.step_ticks(1);
    let order4_extras: Vec<i32> = sim
        .world
        .missiles
        .iter()
        .map(|(_, m)| m.wait_ticks + 1 - 20)
        .collect();
    assert_eq!(order4_extras.len(), 6);
    assert!(
        order4_extras.iter().all(|&e| (0..10).contains(&e)),
        "order 4 offsets must all be in 0..10, got {order4_extras:?}"
    );
    sim.world.missiles.clear();

    // Order 6: 6 missiles drawn from 0..10 without replacement -> all in 0..10 and all unique.
    cast_ground(&mut sim, 506, 1, (1200, 1024));
    sim.step_ticks(1);
    let order6_extras: Vec<i32> = sim
        .world
        .missiles
        .iter()
        .map(|(_, m)| m.wait_ticks + 1 - 20)
        .collect();
    assert_eq!(order6_extras.len(), 6);
    assert!(
        order6_extras.iter().all(|&e| (0..10).contains(&e)),
        "order 6 offsets must all be in 0..10, got {order6_extras:?}"
    );
    let unique6: HashSet<i32> = order6_extras.iter().copied().collect();
    assert_eq!(
        unique6.len(),
        6,
        "order 6 must select unique slots without replacement, got {order6_extras:?}"
    );
}

#[test]
fn absent_vanish_after_collide_vanishes_and_snaps_to_hit_npc() {
    let dir = TempVfsDir::new("default_vanish_snap");
    let skills_tsv = concat!(
        "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\t",
        "MissleNum\tMisslesForm\tMissleReferenceFrame\tValidObject\tLvlSetScript\n",
        "600\t1\t10\t10\t500\t1\t60\t0\t1\t1\t1\t8\t\n",
    )
    .as_bytes();
    let missiles_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
        "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
        "AutoExplode\tMoveKind\tDamageNumLimit\n",
        "60\tDefaultShot\t0\t10\t60\t0\t0\t0\t5\t5\t5\t5\t0\t0\t0\t0\t-1\n",
    )
    .as_bytes();
    let res_tsv = b"ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n";

    write_base_world_files(&dir, skills_tsv, missiles_tsv, res_tsv);
    let mut sim = build_sim(&dir);
    spawn_local_player(&mut sim, (1024, 1024));
    spawn_monster(&mut sim, TARGET_NPC_ID, (1184, 1024));

    cast_ground(&mut sim, 600, 1, (1120, 1024));
    sim.step_ticks(1);

    let (_, m) = sim
        .world
        .missiles
        .iter()
        .next()
        .expect("default missile enters Collision on hit");
    assert!(m.vanish_after_collide);
    assert_eq!(m.phase, MissilePhase::Collision);
    let m_mps = map_to_mps(&m.spatial);
    assert_eq!(
        (m_mps.x, m_mps.y),
        (1184, 1024),
        "non-piercing missile must snap to hit NPC position on collision"
    );
}

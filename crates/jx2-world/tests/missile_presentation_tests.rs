use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_combat::MissilePhase;
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    MissileSyncPhase, ProtocolDispatcher, S2cMissileSync, ServerPacket, WireAttackTarget,
};
use jx2_render::coords::RegionCoord;
use jx2_render::IsometricCamera;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    ActiveCastState, NpcCommand, WorldSimulation, DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS,
    NPC_FIXTURE_ARCHIVE_PRECEDENCE, SIMULATION_TICK_MS,
};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

const LOCAL_PLAYER_ID: u32 = 0x1001;

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_missile_pres_{prefix}_{}_{}",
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

fn write_presentation_world_files(dir: &TempVfsDir) {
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
            "101\t1\t10\t10\t300\t10\t11\t0\t1\t0\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "settings/skill/missles.txt",
        concat!(
            "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
            "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
            "AutoExplode\tMoveKind\tDamageNumLimit\n",
            "11\tAuraType1\t1\t10\t0\t0\t0\t0\t1\t1\t1\t1\t0\t0\t0\t0\t-1\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "settings/skill/missle_res.txt",
        concat!(
            "ID\tFlySFX\tCollisionSFX\tVanishSFX\tFlySound\tCollisionSound\tVanishSound\n",
            "11\taura_fly.3e\taura_hit.3e\taura_vanish.3e\taura_fly.wav\taura_hit.wav\taura_vanish.wav\n",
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
}

#[test]
fn missile_scene_tracks_one_phase_and_stale_cleanup_boundary() {
    let dir = TempVfsDir::new("phase_and_stale");
    write_presentation_world_files(&dir);
    let vfs = Arc::new(VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst));
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");
    let camera = IsometricCamera::with_focus(0, 0, 1280, 720);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (0, 0))
    ));

    // Stamp Type-1 missile at tick 18.
    sim.step_ticks(18);
    let sync_fly = S2cMissileSync {
        phase: MissileSyncPhase::Fly,
        skill_level: 1,
        skill_id: 101,
        mps_x: 100,
        mps_y: 200,
        missile_id: 8001,
        launcher_dw_id: LOCAL_PLAYER_ID,
    };
    assert!(feed_packet(&mut sim, &ServerPacket::MissileSync(sync_fly)));

    // Calling render_snapshot twice on the same tick produces 1 MissileRenderDescriptor per call
    // and 1 MissileAudioEvent total (0 on second call).
    let frame_18_a = sim.render_snapshot(&camera, 16.0);
    assert_eq!(frame_18_a.missiles.len(), 1);
    assert_eq!(frame_18_a.missiles[0].def_id, 11);
    assert_eq!(frame_18_a.missiles[0].phase, MissilePhase::Fly);
    assert_eq!(frame_18_a.missiles[0].world_mps, (100, 200));
    assert_eq!(frame_18_a.missiles[0].sfx_raw, b"aura_fly.3e");
    assert_eq!(frame_18_a.missile_audio_events.len(), 1);
    assert_eq!(frame_18_a.missile_audio_events[0].def_id, 11);
    assert_eq!(frame_18_a.missile_audio_events[0].phase, MissilePhase::Fly);
    assert_eq!(frame_18_a.missile_audio_events[0].sound_index, 0);
    assert_eq!(
        frame_18_a.missile_audio_events[0].sound_raw,
        b"aura_fly.wav"
    );

    let frame_18_b = sim.render_snapshot(&camera, 16.0);
    assert_eq!(frame_18_b.missiles.len(), 1);
    assert!(frame_18_b.missile_audio_events.is_empty());

    // Same-phase 0x2b renewal produces 0 duplicate audio (last_sync_tick remains 18).
    assert!(feed_packet(&mut sim, &ServerPacket::MissileSync(sync_fly)));
    let frame_18_renew = sim.render_snapshot(&camera, 16.0);
    assert_eq!(frame_18_renew.missiles.len(), 1);
    assert!(frame_18_renew.missile_audio_events.is_empty());

    // Type-1 missile stamped at tick 18 survives tick 36 (36 - 18 == 18 <= 18).
    sim.step_ticks(18);
    let frame_36 = sim.render_snapshot(&camera, 16.0);
    assert_eq!(frame_36.missiles.len(), 1);
    assert!(
        frame_36.missiles[0].elapsed_ms >= 18.0 * SIMULATION_TICK_MS - 0.1,
        "missile elapsed_ms must advance with age ticks, got {}",
        frame_36.missiles[0].elapsed_ms
    );
    assert!(frame_36.missile_audio_events.is_empty());

    // Type-1 missile disappears at tick 54 (54 - 18 == 36 > 18).
    sim.step_ticks(18);
    let frame_54 = sim.render_snapshot(&camera, 16.0);
    assert!(frame_54.missiles.is_empty());
    assert!(frame_54.missile_audio_events.is_empty());

    // Re-sync in Fly and transition Fly -> Vanish: emits sound_index 0 once, then 2 once.
    let sync_fly_2 = S2cMissileSync {
        missile_id: 8002,
        ..sync_fly
    };
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::MissileSync(sync_fly_2)
    ));
    let frame_fly = sim.render_snapshot(&camera, 16.0);
    assert_eq!(frame_fly.missiles.len(), 1);
    assert_eq!(frame_fly.missile_audio_events.len(), 1);
    assert_eq!(frame_fly.missile_audio_events[0].sound_index, 0);

    let sync_vanish = S2cMissileSync {
        phase: MissileSyncPhase::Vanish,
        ..sync_fly_2
    };
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::MissileSync(sync_vanish)
    ));
    let frame_vanish_a = sim.render_snapshot(&camera, 16.0);
    assert!(
        frame_vanish_a.missiles.is_empty(),
        "Vanish SFX must render exclusively via skill_effects, not collect_missiles"
    );
    let vanish_fx = frame_vanish_a
        .skill_effects
        .iter()
        .find(|fx| fx.raw_sfx_path == b"aura_vanish.3e")
        .expect("VanishSFX emitted into skill_effects");
    assert_eq!(vanish_fx.elapsed_ms, 0.0);
    assert!(!vanish_fx.looping);
    assert_eq!(frame_vanish_a.missile_audio_events.len(), 1);
    assert_eq!(
        frame_vanish_a.missile_audio_events[0].phase,
        MissilePhase::Vanish
    );
    assert_eq!(frame_vanish_a.missile_audio_events[0].sound_index, 2);
    assert_eq!(
        frame_vanish_a.missile_audio_events[0].sound_raw,
        b"aura_vanish.wav"
    );

    let frame_vanish_b = sim.render_snapshot(&camera, 16.0);
    assert!(frame_vanish_b.missiles.is_empty());
    assert!(frame_vanish_b.missile_audio_events.is_empty());
}

#[test]
fn missle_id_zero_skill_emits_burst_end_target_effects_and_expires() {
    let dir = TempVfsDir::new("skill_res_sfx");
    write_presentation_world_files(&dir);
    dir.write_file(
        "settings/skill/skills.txt",
        concat!(
            "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\n",
            "26\t1\t10\t10\t300\t2\t0\t0\t0\t0\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "settings/skill/skill_res.txt",
        concat!(
            "ID\tName\tLauncherBurstSFX_1\tLauncherBurstSFXPos_1\tLauncherBurstSFXWaittime_1\tLauncherBurstSFX_2\tLauncherBurstSFXPos_2\tLauncherBurstSFXWaittime_2\tLauncherEndSFX\tLauncherEndSFXPos\tLauncherEndSFXWaittime\tTargetSFX\tTargetSFXPos\n",
            "26\tJinZhongZhao\tburst1.3e\t1\t0\tburst2.3e\t2\t1\tend.3e\t0\t0\ttarget.3e\t1\n",
        )
        .as_bytes(),
    );

    let vfs = Arc::new(VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst));
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");
    let camera = IsometricCamera::with_focus(0, 0, 1280, 720);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (320, 480))
    ));

    let local_key = sim.world.local_player.expect("local player exists");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 320,
            target_y: 480,
            frames: Some(4),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 26,
            skill_level: 1,
            target: WireAttackTarget::EntityId(LOCAL_PLAYER_ID),
            release_frame: 2,
            total_frames: 4,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
    }

    // Tick 1: LauncherBurstSFX_1 (wait_ticks = 0) is active; LauncherBurstSFX_2 (wait_ticks = 1) waits.
    sim.step_ticks(1);
    let frame_1 = sim.render_snapshot(&camera, 16.0);
    assert!(frame_1.missiles.is_empty());
    assert_eq!(frame_1.skill_effects.len(), 1);
    assert_eq!(frame_1.skill_effects[0].raw_sfx_path, b"burst1.3e");
    assert_eq!(frame_1.skill_effects[0].world_mps, (320, 480));
    assert_eq!(frame_1.skill_effects[0].elapsed_ms, 0.0);

    // Tick 2: release_frame reached -> LauncherBurstSFX_2 activates, LauncherEndSFX & TargetSFX spawn.
    sim.step_ticks(1);
    let frame_2 = sim.render_snapshot(&camera, 16.0);
    assert!(frame_2.missiles.is_empty());
    let paths: Vec<&[u8]> = frame_2
        .skill_effects
        .iter()
        .map(|fx| fx.raw_sfx_path.as_slice())
        .collect();
    assert!(paths.contains(&b"burst1.3e".as_slice()));
    assert!(paths.contains(&b"burst2.3e".as_slice()));
    assert!(paths.contains(&b"end.3e".as_slice()));
    assert!(paths.contains(&b"target.3e".as_slice()));

    let burst1_tick2 = frame_2
        .skill_effects
        .iter()
        .find(|fx| fx.raw_sfx_path == b"burst1.3e")
        .expect("burst1 present at tick 2");
    assert!((burst1_tick2.elapsed_ms - SIMULATION_TICK_MS).abs() < 1e-3);

    // Bounded lifetime expiration: after DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS, all expire.
    sim.step_ticks(DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS as u32 + 2);
    let frame_expired = sim.render_snapshot(&camera, 16.0);
    assert!(
        frame_expired.skill_effects.is_empty(),
        "one-shot skill effects must expire after bounded lifetime"
    );
}

#[test]
fn real_pak_skill_26_emits_launcher_burst_sfx_descriptor() {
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
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            if let Ok(archive) = PakArchive::open(&pak_path) {
                vfs.add_package(archive);
            }
        }
    }

    let mut sim = WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation::new must succeed");
    let camera = IsometricCamera::with_focus(0, 0, 1280, 720);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (500, 420))
    ));

    let local_key = sim.world.local_player.expect("local player exists");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 500,
            target_y: 420,
            frames: Some(4),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 26,
            skill_level: 1,
            target: WireAttackTarget::EntityId(LOCAL_PLAYER_ID),
            release_frame: 2,
            total_frames: 4,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
    }

    sim.step_ticks(1);
    let frame = sim.render_snapshot(&camera, 16.0);
    assert!(frame.missiles.is_empty(), "Skill 26 has MissleID == 0");
    let expected_raw = sim
        .world
        .skills
        .resource_entry(26)
        .expect("Skill 26 resource entry")
        .launcher_burst_sfx[0]
        .raw_path
        .clone();
    assert!(!expected_raw.is_empty());
    assert!(
        frame
            .skill_effects
            .iter()
            .any(|fx| fx.raw_sfx_path == expected_raw),
        "Skill 26 must emit SkillEffectRenderDescriptor from LauncherBurstSFX_1"
    );
}

#[test]
fn missile_collision_sync_emits_target_sfx_descriptor() {
    let dir = TempVfsDir::new("missile_target_sfx");
    write_presentation_world_files(&dir);
    dir.write_file(
        "settings/skill/skill_res.txt",
        concat!(
            "ID\tName\tTargetSFX\tTargetSFXPos\n",
            "101\tAura\thit_target.3e\t2\n",
        )
        .as_bytes(),
    );

    let vfs = Arc::new(VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst));
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");
    let camera = IsometricCamera::with_focus(0, 0, 1280, 720);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (0, 0))
    ));

    sim.step_ticks(1);
    let sync_hit = S2cMissileSync {
        phase: MissileSyncPhase::Collision,
        skill_level: 1,
        skill_id: 101,
        mps_x: 150,
        mps_y: 250,
        missile_id: 9001,
        launcher_dw_id: LOCAL_PLAYER_ID,
    };
    assert!(feed_packet(&mut sim, &ServerPacket::MissileSync(sync_hit)));

    let frame = sim.render_snapshot(&camera, 16.0);
    assert_eq!(frame.skill_effects.len(), 2);
    let target_fx = frame
        .skill_effects
        .iter()
        .find(|fx| fx.raw_sfx_path == b"hit_target.3e")
        .expect("TargetSFX emitted");
    assert_eq!(target_fx.world_mps, (150, 250));
    assert!(target_fx.height > 0);
    let collision_fx = frame
        .skill_effects
        .iter()
        .find(|fx| fx.raw_sfx_path == b"aura_hit.3e")
        .expect("CollisionSFX emitted");
    assert_eq!(collision_fx.world_mps, (150, 250));
    assert_eq!(collision_fx.elapsed_ms, 0.0);
    assert!(!collision_fx.looping);

    // Repeated Collision sync while still in Collision does not duplicate CollisionSFX.
    assert!(feed_packet(&mut sim, &ServerPacket::MissileSync(sync_hit)));
    let frame_repeat = sim.render_snapshot(&camera, 16.0);
    assert!(
        frame_repeat.missiles.is_empty(),
        "Collision SFX must not be double-emitted via collect_missiles"
    );
    assert_eq!(
        frame_repeat
            .skill_effects
            .iter()
            .filter(|fx| fx.raw_sfx_path == b"aura_hit.3e")
            .count(),
        1
    );

    // Next tick transitions Collision -> Vanish and spawns VanishSFX once at elapsed_ms = 0.0.
    sim.step_ticks(1);
    let frame_vanish = sim.render_snapshot(&camera, 16.0);
    assert!(frame_vanish.missiles.is_empty());
    let vanish_fx = frame_vanish
        .skill_effects
        .iter()
        .find(|fx| fx.raw_sfx_path == b"aura_vanish.3e")
        .expect("VanishSFX emitted");
    assert_eq!(vanish_fx.elapsed_ms, 0.0);
    assert!(!vanish_fx.looping);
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

#[test]
fn predicted_missile_collision_anchors_target_sfx_to_hit_entity_or_impact_mps() {
    const TARGET_A_ID: u32 = 0x2001;
    const BLOCKER_B_ID: u32 = 0x2002;

    let dir = TempVfsDir::new("predicted_target_sfx_anchor");
    write_presentation_world_files(&dir);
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
        "settings/skill/skills.txt",
        concat!(
            "ID\tType\tMaxLevel\tMaxExpandLevel\tUseRange\tBurstTime\tMissleID\tMissleWaitTime\tMissleNum\tMisslesForm\n",
            "102\t1\t10\t10\t500\t10\t12\t0\t1\t0\n",
            "103\t1\t10\t10\t500\t10\t13\t0\t1\t0\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "settings/skill/missles.txt",
        concat!(
            "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcceleration\t",
            "CollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\t",
            "AutoExplode\tMoveKind\tDamageNumLimit\n",
            "12\tHomingBolt\t0\t20\t60\t32\t0\t0\t1\t1\t1\t1\t1\t0\t1\t3\t-1\n",
            "13\tShortBolt\t0\t2\t60\t32\t0\t0\t1\t1\t1\t1\t1\t0\t1\t3\t-1\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "settings/skill/skill_res.txt",
        concat!(
            "ID\tName\tTargetSFX\tTargetSFXPos\n",
            "102\tHoming\thit_blocker.3e\t1\n",
            "103\tShort\thit_midair.3e\t1\n",
        )
        .as_bytes(),
    );

    let vfs = Arc::new(VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst));
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");
    let camera = IsometricCamera::with_focus(0, 0, 1280, 720);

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
        &npc_normal_sync_packet(TARGET_A_ID, (64, 384), 2, 4, "TargetA")
    ));
    assert!(feed_packet(
        &mut sim,
        &npc_normal_sync_packet(BLOCKER_B_ID, (64, 160), 2, 4, "BlockerB")
    ));

    // Case 1: Missile targeted at TargetA (64, 384) collides with intermediate BlockerB (64, 160).
    let local_key = sim.world.local_player.expect("local player exists");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 64,
            target_y: 384,
            frames: Some(4),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 102,
            skill_level: 1,
            target: WireAttackTarget::EntityId(TARGET_A_ID),
            release_frame: 1,
            total_frames: 4,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
    }
    for _ in 0..8 {
        sim.step_ticks(1);
        if !sim.world.skill_effects().is_empty() {
            break;
        }
    }
    let blocker_fx = sim
        .world
        .skill_effects()
        .iter()
        .find(|fx| fx.raw_sfx_path == b"hit_blocker.3e")
        .expect("collision with BlockerB must spawn TargetSFX");
    assert_eq!(
        blocker_fx.anchor_dw_id,
        Some(BLOCKER_B_ID),
        "TargetSFX must anchor to actual hit entity BlockerB, not original target TargetA"
    );
    let frame1 = sim.render_snapshot(&camera, 16.0);
    let desc1 = frame1
        .skill_effects
        .iter()
        .find(|fx| fx.raw_sfx_path == b"hit_blocker.3e")
        .expect("blocker TargetSFX rendered");
    assert_eq!(desc1.world_mps, (64, 160));

    // Case 2: Remove BlockerB and fire ShortBolt (LifeTime=2, AutoExplode=1) toward TargetA (64, 384);
    // mid-air auto-explosion with no hit entity must anchor to None (impact mps), not TargetA.
    let blocker_key = sim
        .world
        .get_by_dw_id(BLOCKER_B_ID)
        .expect("blocker exists");
    sim.world.remove_entity(blocker_key);
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 64,
            target_y: 384,
            frames: Some(4),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 103,
            skill_level: 1,
            target: WireAttackTarget::EntityId(TARGET_A_ID),
            release_frame: 1,
            total_frames: 4,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 2,
            chain_depth: 0,
        });
    }
    for _ in 0..8 {
        sim.step_ticks(1);
        if sim
            .world
            .skill_effects()
            .iter()
            .any(|fx| fx.raw_sfx_path == b"hit_midair.3e")
        {
            break;
        }
    }
    let midair_fx = sim
        .world
        .skill_effects()
        .iter()
        .find(|fx| fx.raw_sfx_path == b"hit_midair.3e")
        .expect("mid-air AutoExplode must spawn TargetSFX");
    assert_eq!(
        midair_fx.anchor_dw_id, None,
        "mid-air TargetSFX without hit entity must not anchor to TargetA"
    );
    assert!(
        midair_fx.fallback_mps.1 < 384,
        "mid-air TargetSFX must use impact mps away from TargetA, got {:?}",
        midair_fx.fallback_mps
    );
}

#[test]
fn real_pak_tuy_quyen_112_spawns_missile_68_at_cast_start_and_vanish_3e_at_elapsed_zero() {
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
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            if let Ok(archive) = PakArchive::open(&pak_path) {
                vfs.add_package(archive);
            }
        }
    }

    let mut sim = WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation::new must succeed");
    let camera = IsometricCamera::with_focus(0, 0, 1280, 720);

    assert!(feed_packet(
        &mut sim,
        &sync_world_packet(1, RegionCoord::new(0, 0))
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, (500, 420))
    ));

    let row = sim
        .world
        .skills
        .combat_row(112)
        .expect("Skill 112 (Tuy Quyen) in skills.txt");
    assert_eq!(row.missile_id, 68);
    assert_eq!(row.burst_time, 19);
    assert_eq!(row.missile_wait_time, 18);

    let local_key = sim.world.local_player.expect("local player exists");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 500,
            target_y: 420,
            frames: Some(23),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 112,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 500, y: 420 },
            release_frame: 19,
            total_frames: 23,
            released: false,
            cooldown_delay_ticks: 0,
            cast_seq: 1,
            chain_depth: 0,
        });
    }

    // Tick 1: Missile 68 spawns immediately at cast start with wait_ticks = 17.
    sim.step_ticks(1);
    let (_, m1) = sim
        .world
        .missiles
        .iter()
        .next()
        .expect("missile 68 spawned");
    assert_eq!(m1.def_id, 68);
    assert_eq!(m1.wait_ticks, 17);
    assert_eq!(m1.phase, MissilePhase::Wait);

    // Tick 17: Wait -> Fly with phase-local elapsed_ms = 0.0 and empty FlySFX.
    sim.step_ticks(16);
    let frame_fly = sim.render_snapshot(&camera, 16.0);
    assert_eq!(frame_fly.missiles.len(), 1);
    assert_eq!(frame_fly.missiles[0].phase, MissilePhase::Fly);
    assert_eq!(frame_fly.missiles[0].elapsed_ms, 0.0);
    assert!(frame_fly.missiles[0].sfx_raw.is_empty());

    // Tick 19: Missile 68 enters Vanish and spawns VanishSFX `308_a2(醉拳).3e` at elapsed_ms = 0.0.
    sim.step_ticks(2);
    let frame_vanish = sim.render_snapshot(&camera, 16.0);
    assert!(
        frame_vanish.missiles.is_empty(),
        "Vanish phase must not emit a duplicate MissileRenderDescriptor"
    );
    let expected_vanish = sim
        .world
        .missile_table
        .get_res(68)
        .expect("Missile 68 resource entry")
        .vanish_sfx_raw
        .clone();
    assert!(!expected_vanish.is_empty());
    let vanish_fx = frame_vanish
        .skill_effects
        .iter()
        .find(|fx| fx.raw_sfx_path == expected_vanish)
        .expect("VanishSFX 308_a2 must spawn into skill_effects");
    assert_eq!(vanish_fx.elapsed_ms, 0.0);
    assert!(!vanish_fx.looping);
}

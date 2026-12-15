use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_combat::MissilePhase;
use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcRemoveSync, S2cNpcSecondarySync,
    S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket, WireAttackTarget};
use jx2_render::coords::RegionCoord;
use jx2_render::IsometricCamera;
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::{ActiveCastState, NpcCommand, NpcDoing, WorldSimulation};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

const LOCAL_PLAYER_ID: u32 = 0x1001;
const MONSTER_ID: u32 = 0x2002;
const UNKNOWN_NPC_ID: u32 = 0x2003;

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_world_audio_events_{prefix}_{}_{}",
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

fn write_audio_world_files(dir: &TempVfsDir) {
    dir.write_file(
        "settings/npcs.txt",
        concat!(
            "Name\tKind\tSeriesDef\tSeriesAtk\tLife\tWalkSpeed\tC6\tC7\tC8\tC9\tNpcResType\tReplaceRes\n",
            "STR_G_MAN_STD\t5\t0\t0\t100\t6\t0\t0\t0\t0\tPlayer\t\n",
            "WildWolf\t0\t0\t0\t100\t6\t0\t0\t0\t0\tWolfRes\t\n",
            "GhostNpc\t0\t0\t0\t100\t6\t0\t0\t0\t0\tUnknownRes\t\n",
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
    // GBK-encoded header `Npc显示类型` so `NpcResRegistry::load_from_vfs` parses row indices 0 (`DummyRes`) and 1 (`WolfRes`).
    dir.write_file(
        "settings/npcres/普通npc资源.txt",
        b"Npc\xcf\xd4\xca\xbe\xc0\xe0\xd0\xcd\tMesh\tMtl\tAni\nDummyRes\t001.mesh\t001.mtl\t001.ani\nWolfRes\t002.mesh\t002.mtl\t002.ani\n",
    );
    for npcres_file in [
        "settings/npcres/人物类型.txt",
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
            "26\t1\t10\t10\t300\t2\t0\t0\t0\t0\n",
            "101\t1\t10\t10\t300\t1\t11\t0\t1\t0\n",
            "102\t1\t10\t10\t300\t1\t12\t0\t1\t0\n",
            "105\t1\t10\t10\t0\t0\t0\t0\t0\t0\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "settings/skill/skill_res.txt",
        concat!(
            "ID\tName\tLauncherBurstSound_1\tLauncherBurstSoundWaittime_1\tLauncherBurstSound_2\tLauncherBurstSoundWaittime_2\tTargetSound\tPersistSound\n",
            "26\tBurstSkill\tburst_m.wav,burst_f.wav\t0\tburst_delayed.wav\t3\ttarget_hit.wav\t\n",
            "101\tCollisionBolt\t\t0\t\t0\tbolt_target.wav\t\n",
            "105\tPersistAura\t\t0\t\t0\t\taura_loop.wav\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "settings/skill/missles.txt",
        concat!(
            "ID\tType\tMoveKind\tLifeTime\tSpeed\tHeight\tAutoExplode\n",
            "11\t0\t1\t1\t0\t32\t1\n",
            "12\t0\t1\t1\t0\t32\t0\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "settings/skill/missle_res.txt",
        concat!(
            "ID\tFlySFX\tFlySound\tCollisionSFX\tCollisionSound\tVanishSFX\tVanishSound\n",
            "11\tbolt_fly.3e\tbolt_fly.wav\tbolt_hit.3e\tbolt_hit.wav\tbolt_vanish.3e\tbolt_vanish.wav\n",
            "12\tvanish_fly.3e\tvanish_fly.wav\t\t\tvanish_end.3e\tvanish_end.wav\n",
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

fn player_sync_packet(player_id: u32, sex: u8, figure: u8, mps: (i32, i32)) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex,
        figure,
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
        state_flags: if sex == 1 { 0x0001 } else { 0x0000 },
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

fn npc_sync_packet(id: u32, npc_setting_idx: u32, name: &str, mps: (u32, u32)) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0,
            mps_y: mps.1,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx,
        kind: 0,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte: 0,
        stats_3d_41: [0; 5],
        camp: 1,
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

fn setup_world(
    prefix: &str,
    player_sex: u8,
    player_figure: u8,
    player_mps: (i32, i32),
) -> (TempVfsDir, WorldSimulation, IsometricCamera) {
    let dir = TempVfsDir::new(prefix);
    write_audio_world_files(&dir);
    let vfs = Arc::new(VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst));
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must succeed");
    let camera = IsometricCamera::with_focus(player_mps.0, player_mps.1, 1280, 720);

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
        &player_sync_packet(LOCAL_PLAYER_ID, player_sex, player_figure, player_mps)
    ));
    (dir, sim, camera)
}

#[test]
fn single_tick_missile_collision_and_vanish_emit_spatial_audio_with_world_mps() {
    let (_dir, mut sim, camera) = setup_world("single_tick_missile", 1, 0, (160, 224));
    let _ = sim.render_snapshot(&camera, 16.0);

    // Skill 101 -> missile 11 (LifeTime=1, AutoExplode=1): expires in a single tick into Collision.
    let local_key = sim.world.local_player.expect("local player exists");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 160,
            target_y: 224,
            frames: Some(4),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 101,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 160, y: 224 },
            release_frame: 1,
            total_frames: 4,
            released: false,
            cast_seq: 1,
            cooldown_delay_ticks: 0,
            chain_depth: 0,
        });
    }

    // Tick 1 spawns missile 11 (Wait -> Fly -> Collision in 1 tick because LifeTime=1, AutoExplode=1).
    sim.step_ticks(1);
    let frame_col = sim.render_snapshot(&camera, 16.0);
    let col_ev = frame_col
        .missile_audio_events
        .iter()
        .find(|ev| ev.def_id == 11 && ev.phase == MissilePhase::Collision)
        .expect("single-tick Collision missile must emit MissileAudioEvent");
    assert_eq!(col_ev.sound_index, 1);
    assert_eq!(col_ev.sound_raw, b"bolt_hit.wav");
    assert_eq!(col_ev.world_mps, (160, 224));

    // Calling render_snapshot again on the same tick emits no duplicate missile audio.
    let frame_col_repeat = sim.render_snapshot(&camera, 16.0);
    assert!(frame_col_repeat.missile_audio_events.is_empty());

    // Skill 102 -> missile 12 (LifeTime=1, AutoExplode=0): expires in a single tick into Vanish.
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        entity.doing = NpcDoing::Stand;
        entity.active_cast = None;
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 160,
            target_y: 224,
            frames: Some(4),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 102,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 160, y: 224 },
            release_frame: 1,
            total_frames: 4,
            released: false,
            cast_seq: 2,
            cooldown_delay_ticks: 0,
            chain_depth: 0,
        });
    }

    sim.step_ticks(1);
    let frame_vanish = sim.render_snapshot(&camera, 16.0);
    let vanish_ev = frame_vanish
        .missile_audio_events
        .iter()
        .find(|ev| ev.def_id == 12 && ev.phase == MissilePhase::Vanish)
        .expect("single-tick Vanish missile must emit MissileAudioEvent");
    assert_eq!(vanish_ev.sound_index, 2);
    assert_eq!(vanish_ev.sound_raw, b"vanish_end.wav");
    assert_eq!(vanish_ev.world_mps, (160, 224));
}

#[test]
fn skill_burst_respects_waittime_target_sound_fires_on_hit_and_crit_follows_sex_polarity() {
    let (_dir, mut sim, camera) = setup_world("skill_burst_and_target", 1, 0, (128, 192));
    assert!(feed_packet(
        &mut sim,
        &npc_sync_packet(
            MONSTER_ID,
            jx2_world::hash_npc_template_name(b"WildWolf"),
            "WildWolf",
            (256, 320),
        )
    ));
    let _ = sim.render_snapshot(&camera, 16.0);

    let local_key = sim.world.local_player.expect("local player exists");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 256,
            target_y: 320,
            frames: Some(5),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 26,
            skill_level: 1,
            target: WireAttackTarget::EntityId(MONSTER_ID),
            release_frame: 2,
            total_frames: 5,
            released: false,
            cast_seq: 1,
            cooldown_delay_ticks: 0,
            chain_depth: 0,
        });
    }

    // Tick 1: LauncherBurstSound_1 (wait=0) fires immediately; LauncherBurstSound_2 (wait=3) waits.
    sim.step_ticks(1);
    let f1 = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f1.skill_audio_events.len(), 1);
    assert_eq!(f1.skill_audio_events[0].owner_dw_id, LOCAL_PLAYER_ID);
    assert_eq!(f1.skill_audio_events[0].skill_id, 26);
    assert_eq!(
        f1.skill_audio_events[0].raw_cell,
        b"burst_m.wav,burst_f.wav"
    );
    assert_eq!(f1.skill_audio_events[0].world_mps, (128, 192));
    assert!(
        !f1.skill_audio_events[0].crit,
        "male player selects token 0"
    );
    assert!(!f1.skill_audio_events[0].looping);
    assert!(!f1.skill_audio_events[0].stop);

    // Tick 2: release_frame reached -> TargetSound fires on target entity at (256, 320).
    // LauncherBurstSound_2 (wait 3 -> 2) must NOT fire yet.
    sim.step_ticks(1);
    let f2 = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f2.skill_audio_events.len(), 1);
    assert_eq!(f2.skill_audio_events[0].owner_dw_id, MONSTER_ID);
    assert_eq!(f2.skill_audio_events[0].raw_cell, b"target_hit.wav");
    assert_eq!(f2.skill_audio_events[0].world_mps, (256, 320));
    assert!(!f2.skill_audio_events[0].crit);

    // Tick 3: wait 2 -> 1 -> still not fired.
    sim.step_ticks(1);
    let f3 = sim.render_snapshot(&camera, 16.0);
    assert!(f3.skill_audio_events.is_empty());

    // Tick 4 (start tick 1 + wait 3): LauncherBurstSound_2 fires on exact wait tick.
    sim.step_ticks(1);
    let f4 = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f4.skill_audio_events.len(), 1);
    assert_eq!(f4.skill_audio_events[0].owner_dw_id, LOCAL_PLAYER_ID);
    assert_eq!(f4.skill_audio_events[0].raw_cell, b"burst_delayed.wav");
    assert_eq!(f4.skill_audio_events[0].world_mps, (128, 192));

    // Female player (sex=2, figure=2) selects token 1 (crit = true).
    let (_dir_f, mut sim_f, camera_f) = setup_world("skill_burst_female", 2, 2, (128, 192));
    let _ = sim_f.render_snapshot(&camera_f, 16.0);
    let f_key = sim_f.world.local_player.expect("female local player");
    {
        let entity = sim_f.world.get_mut(f_key).expect("female entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 128,
            target_y: 192,
            frames: Some(4),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 26,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 128, y: 192 },
            release_frame: 2,
            total_frames: 4,
            released: false,
            cast_seq: 1,
            cooldown_delay_ticks: 0,
            chain_depth: 0,
        });
    }
    sim_f.step_ticks(1);
    let ff = sim_f.render_snapshot(&camera_f, 16.0);
    assert_eq!(ff.skill_audio_events.len(), 1);
    assert!(
        ff.skill_audio_events[0].crit,
        "female player selects token 1"
    );
}

#[test]
fn persist_sound_emits_start_dedups_and_stops_on_remove_death_and_despawn() {
    let (_dir, mut sim, camera) = setup_world("persist_sound_lifecycle", 1, 0, (128, 160));
    assert!(feed_packet(
        &mut sim,
        &npc_sync_packet(
            MONSTER_ID,
            jx2_world::hash_npc_template_name(b"WildWolf"),
            "WildWolf",
            (224, 256),
        )
    ));
    let _ = sim.render_snapshot(&camera, 16.0);

    // S2C 0x27 cmd_state=0x0b adds persist audio (even when PersistSFX visual columns are empty).
    assert!(feed_packet(
        &mut sim,
        &buff_sync(LOCAL_PLAYER_ID, 105, 1, true, 1)
    ));
    let f_start = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_start.skill_audio_events.len(), 1);
    assert_eq!(f_start.skill_audio_events[0].owner_dw_id, LOCAL_PLAYER_ID);
    assert_eq!(f_start.skill_audio_events[0].skill_id, 105);
    assert_eq!(f_start.skill_audio_events[0].raw_cell, b"aura_loop.wav");
    assert_eq!(f_start.skill_audio_events[0].world_mps, (128, 160));
    assert!(f_start.skill_audio_events[0].looping);
    assert!(!f_start.skill_audio_events[0].stop);

    // Duplicate add_persist_skill_effect must not emit a second start.
    sim.world.add_persist_skill_effect(LOCAL_PLAYER_ID, 105);
    let f_dup = sim.render_snapshot(&camera, 16.0);
    assert!(f_dup.skill_audio_events.is_empty());

    // Explicit remove_persist_skill_effect emits StopPersist once.
    sim.world.remove_persist_skill_effect(LOCAL_PLAYER_ID, 105);
    let f_stop = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_stop.skill_audio_events.len(), 1);
    assert_eq!(f_stop.skill_audio_events[0].owner_dw_id, LOCAL_PLAYER_ID);
    assert_eq!(f_stop.skill_audio_events[0].skill_id, 105);
    assert!(f_stop.skill_audio_events[0].stop);

    // Second remove is a no-op.
    sim.world.remove_persist_skill_effect(LOCAL_PLAYER_ID, 105);
    assert!(sim
        .render_snapshot(&camera, 16.0)
        .skill_audio_events
        .is_empty());

    // Re-add on local player, then die -> Death clears persist audio and emits StopPersist.
    sim.world.add_persist_skill_effect(LOCAL_PLAYER_ID, 105);
    let _ = sim.render_snapshot(&camera, 16.0);
    let local_key = sim.world.local_player.expect("local player");
    assert!(sim
        .world
        .send_command(local_key, NpcCommand::Death { frames: Some(6) })
        .expect("death command"));
    let f_death = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_death.skill_audio_events.len(), 1);
    assert_eq!(f_death.skill_audio_events[0].owner_dw_id, LOCAL_PLAYER_ID);
    assert_eq!(f_death.skill_audio_events[0].skill_id, 105);
    assert!(f_death.skill_audio_events[0].stop);

    // Add on remote monster, then despawn via S2C 0x29 -> emits StopPersist.
    sim.world.add_persist_skill_effect(MONSTER_ID, 105);
    let _ = sim.render_snapshot(&camera, 16.0);
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: MONSTER_ID })
    ));
    let f_despawn = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_despawn.skill_audio_events.len(), 1);
    assert_eq!(f_despawn.skill_audio_events[0].owner_dw_id, MONSTER_ID);
    assert_eq!(f_despawn.skill_audio_events[0].skill_id, 105);
    assert!(f_despawn.skill_audio_events[0].stop);
}

#[test]
fn local_player_and_npc_action_audio_transitions_match_legacy_rules() {
    // Local player figure=1 (MuscularMale -> row 1).
    let (_dir, mut sim, camera) = setup_world("action_audio_transitions", 1, 1, (100, 100));
    assert!(feed_packet(
        &mut sim,
        &npc_sync_packet(
            MONSTER_ID,
            jx2_world::hash_npc_template_name(b"WildWolf"),
            "WildWolf",
            (200, 240),
        )
    ));
    assert!(feed_packet(
        &mut sim,
        &npc_sync_packet(
            UNKNOWN_NPC_ID,
            jx2_world::hash_npc_template_name(b"GhostNpc"),
            "GhostNpc",
            (300, 300),
        )
    ));

    // Initial Stand spawn emits no action audio for local player or monsters.
    let f0 = sim.render_snapshot(&camera, 16.0);
    assert!(f0.npc_action_audio_events.is_empty());

    let local_key = sim.world.local_player.expect("local player");
    let wolf_key = sim.world.get_by_dw_id(MONSTER_ID).expect("wolf");
    let ghost_key = sim.world.get_by_dw_id(UNKNOWN_NPC_ID).expect("ghost");

    // Local player Walk -> emits looping = true, action_index = 3, row = 1.
    // Monster Walk -> skipped (non-local skips Walk/Run/Stand).
    sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Walk;
    sim.world.get_mut(wolf_key).unwrap().doing = NpcDoing::Walk;
    let f_walk = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_walk.npc_action_audio_events.len(), 1);
    let ev = &f_walk.npc_action_audio_events[0];
    assert_eq!(ev.entity_dw_id, LOCAL_PLAYER_ID);
    assert_eq!(ev.sound_table_row, 1);
    assert_eq!(ev.action_index, 3);
    assert_eq!(ev.world_mps, (100, 100));
    assert!(ev.looping);
    assert!(!ev.stop_loop);

    // Repeating snapshot while still walking emits 0 events.
    assert!(sim
        .render_snapshot(&camera, 16.0)
        .npc_action_audio_events
        .is_empty());

    // Local player Run -> emits looping = true, action_index = 4; monster Run -> skipped.
    sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Run;
    sim.world.get_mut(wolf_key).unwrap().doing = NpcDoing::Run;
    let f_run = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_run.npc_action_audio_events.len(), 1);
    assert_eq!(
        f_run.npc_action_audio_events[0].entity_dw_id,
        LOCAL_PLAYER_ID
    );
    assert_eq!(f_run.npc_action_audio_events[0].action_index, 4);
    assert!(f_run.npc_action_audio_events[0].looping);
    assert!(!f_run.npc_action_audio_events[0].stop_loop);

    // Local player Stand -> emits stop_loop = true; monster Stand -> skipped.
    sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Stand;
    sim.world.get_mut(wolf_key).unwrap().doing = NpcDoing::Stand;
    let f_stand = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_stand.npc_action_audio_events.len(), 1);
    assert_eq!(
        f_stand.npc_action_audio_events[0].entity_dw_id,
        LOCAL_PLAYER_ID
    );
    assert!(!f_stand.npc_action_audio_events[0].looping);
    assert!(f_stand.npc_action_audio_events[0].stop_loop);

    // Monster ("WildWolf" / WolfRes, row 1 in 普通npc资源.txt -> sound_table_row = 4 + 1 = 5):
    // Attack -> Hurt -> Death emit one-shots; Corpse is skipped; unknown NPC emits nothing.
    sim.world.get_mut(wolf_key).unwrap().doing = NpcDoing::Attack;
    sim.world.get_mut(ghost_key).unwrap().doing = NpcDoing::Attack;
    let f_atk = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_atk.npc_action_audio_events.len(), 1);
    assert_eq!(f_atk.npc_action_audio_events[0].entity_dw_id, MONSTER_ID);
    assert_eq!(f_atk.npc_action_audio_events[0].sound_table_row, 5);
    assert_eq!(f_atk.npc_action_audio_events[0].action_index, 12);
    assert_eq!(f_atk.npc_action_audio_events[0].world_mps, (200, 240));
    assert!(!f_atk.npc_action_audio_events[0].looping);
    assert!(!f_atk.npc_action_audio_events[0].stop_loop);

    sim.world.get_mut(wolf_key).unwrap().doing = NpcDoing::Hurt;
    let f_hurt = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_hurt.npc_action_audio_events.len(), 1);
    assert_eq!(f_hurt.npc_action_audio_events[0].sound_table_row, 5);
    assert_eq!(f_hurt.npc_action_audio_events[0].action_index, 5);
    assert!(!f_hurt.npc_action_audio_events[0].looping);

    sim.world.get_mut(wolf_key).unwrap().doing = NpcDoing::Death;
    let f_die = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_die.npc_action_audio_events.len(), 1);
    assert_eq!(f_die.npc_action_audio_events[0].sound_table_row, 5);
    assert_eq!(f_die.npc_action_audio_events[0].action_index, 10);
    assert!(!f_die.npc_action_audio_events[0].looping);

    sim.world.get_mut(wolf_key).unwrap().doing = NpcDoing::Corpse;
    let f_corpse = sim.render_snapshot(&camera, 16.0);
    assert!(f_corpse.npc_action_audio_events.is_empty());

    // Local player skill cast start emits stop_loop = true + one-shot Attack1.
    {
        let player = sim.world.get_mut(local_key).unwrap();
        player.doing = NpcDoing::Attack;
        player.active_cast = Some(ActiveCastState {
            skill_id: 26,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 100, y: 100 },
            release_frame: 2,
            total_frames: 4,
            released: false,
            cast_seq: 1,
            cooldown_delay_ticks: 0,
            chain_depth: 0,
        });
    }
    let f_cast = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_cast.npc_action_audio_events.len(), 2);
    assert!(f_cast.npc_action_audio_events[0].stop_loop);
    assert_eq!(f_cast.npc_action_audio_events[0].action_index, 2);
    assert!(!f_cast.npc_action_audio_events[1].stop_loop);
    assert!(!f_cast.npc_action_audio_events[1].looping);
    assert_eq!(f_cast.npc_action_audio_events[1].action_index, 12);
}

#[test]
fn sync_world_clears_stale_audio_queues_and_stops_only_remote_persists() {
    let (_dir, mut sim, camera) = setup_world("sync_world_audio_cleanup", 1, 1, (100, 100));
    assert!(feed_packet(
        &mut sim,
        &npc_sync_packet(
            MONSTER_ID,
            jx2_world::hash_npc_template_name(b"WildWolf"),
            "WildWolf",
            (200, 240),
        )
    ));
    assert!(feed_packet(
        &mut sim,
        &npc_sync_packet(
            UNKNOWN_NPC_ID,
            jx2_world::hash_npc_template_name(b"GhostNpc"),
            "GhostNpc",
            (240, 240),
        )
    ));

    // Start persist loops on local player and both remote NPCs, then drain initial events.
    sim.world.add_persist_skill_effect(LOCAL_PLAYER_ID, 105);
    sim.world.add_persist_skill_effect(MONSTER_ID, 105);
    sim.world.add_persist_skill_effect(UNKNOWN_NPC_ID, 105);
    let f_init = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_init.skill_audio_events.len(), 3);

    // Populate pending_skill_audio (wait_ticks=3), ready_skill_audio (burst_1), and pending_missile_audio.
    let local_key = sim.world.local_player.expect("local player");
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 180,
            target_y: 180,
            frames: Some(4),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 26,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 180, y: 180 },
            release_frame: 2,
            total_frames: 4,
            released: false,
            cast_seq: 1,
            cooldown_delay_ticks: 0,
            chain_depth: 0,
        });
    }
    sim.step_ticks(1);
    {
        let entity = sim.world.get_mut(local_key).expect("local entity");
        entity.doing = NpcDoing::Stand;
        entity.active_cast = None;
        assert!(entity.apply_command(NpcCommand::Attack {
            target_x: 100,
            target_y: 100,
            frames: Some(4),
        }));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 101,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 100, y: 100 },
            release_frame: 1,
            total_frames: 4,
            released: false,
            cast_seq: 2,
            cooldown_delay_ticks: 0,
            chain_depth: 0,
        });
    }
    sim.step_ticks(1);

    // Map transition via S2cSyncWorld must drop old-map queues and stop remote persists only.
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 2,
            region_id: RegionCoord::new(2, 2).region_id(),
            weather: 0,
            reserved: [0; 4],
        })
    ));

    let f_sync = sim.render_snapshot(&camera, 16.0);
    assert!(
        f_sync.missile_audio_events.is_empty(),
        "old-map pending_missile_audio must be cleared on sync_world"
    );
    assert_eq!(f_sync.skill_audio_events.len(), 2);
    assert_eq!(f_sync.skill_audio_events[0].owner_dw_id, MONSTER_ID);
    assert_eq!(f_sync.skill_audio_events[0].skill_id, 105);
    assert!(f_sync.skill_audio_events[0].stop);
    assert_eq!(f_sync.skill_audio_events[1].owner_dw_id, UNKNOWN_NPC_ID);
    assert_eq!(f_sync.skill_audio_events[1].skill_id, 105);
    assert!(f_sync.skill_audio_events[1].stop);

    // Delayed LauncherBurstSound_2 from the old map must never fire on the new map.
    for _ in 0..4 {
        sim.step_ticks(1);
        let frame = sim.render_snapshot(&camera, 16.0);
        assert!(frame.skill_audio_events.is_empty());
        assert!(frame.missile_audio_events.is_empty());
    }

    // Local player persist audio remains active (re-add is a no-op; remove emits StopPersist).
    sim.world.add_persist_skill_effect(LOCAL_PLAYER_ID, 105);
    assert!(sim
        .render_snapshot(&camera, 16.0)
        .skill_audio_events
        .is_empty());
    sim.world.remove_persist_skill_effect(LOCAL_PLAYER_ID, 105);
    let f_local_stop = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_local_stop.skill_audio_events.len(), 1);
    assert_eq!(
        f_local_stop.skill_audio_events[0].owner_dw_id,
        LOCAL_PLAYER_ID
    );
    assert_eq!(f_local_stop.skill_audio_events[0].skill_id, 105);
    assert!(f_local_stop.skill_audio_events[0].stop);

    // Reused remote entity ID on the new map can start persist audio cleanly.
    assert!(feed_packet(
        &mut sim,
        &npc_sync_packet(
            MONSTER_ID,
            jx2_world::hash_npc_template_name(b"WildWolf"),
            "WildWolf",
            (2 * 512 + 128, 2 * 1024 + 128),
        )
    ));
    sim.world.add_persist_skill_effect(MONSTER_ID, 105);
    let f_restarted = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_restarted.skill_audio_events.len(), 1);
    assert_eq!(f_restarted.skill_audio_events[0].owner_dw_id, MONSTER_ID);
    assert_eq!(f_restarted.skill_audio_events[0].skill_id, 105);
    assert!(f_restarted.skill_audio_events[0].looping);
    assert!(!f_restarted.skill_audio_events[0].stop);
}

#[test]
fn local_player_footstep_loop_stops_when_detached_or_removed() {
    let (_dir, mut sim, camera) = setup_world("footstep_stop_on_detach", 1, 1, (100, 100));
    let _ = sim.render_snapshot(&camera, 16.0);

    // Start local Walk loop.
    let local_key = sim.world.local_player.expect("local player");
    sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Walk;
    let f_walk = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_walk.npc_action_audio_events.len(), 1);
    assert!(f_walk.npc_action_audio_events[0].looping);
    assert!(!f_walk.npc_action_audio_events[0].stop_loop);

    // S2cSyncWorld detaches local_player (region_slot = None) before relinking on the new map.
    let new_region = RegionCoord::new(2, 2);
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 2,
            region_id: new_region.region_id(),
            weather: 0,
            reserved: [0; 4],
        })
    ));
    let f_detached = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_detached.npc_action_audio_events.len(), 1);
    assert_eq!(
        f_detached.npc_action_audio_events[0].entity_dw_id,
        LOCAL_PLAYER_ID
    );
    assert_eq!(f_detached.npc_action_audio_events[0].sound_table_row, 1);
    assert_eq!(f_detached.npc_action_audio_events[0].action_index, 2);
    assert!(!f_detached.npc_action_audio_events[0].looping);
    assert!(f_detached.npc_action_audio_events[0].stop_loop);

    // Staying detached emits no duplicate stop_loop.
    assert!(sim
        .render_snapshot(&camera, 16.0)
        .npc_action_audio_events
        .is_empty());

    // Relinking local player in Stand on the new map emits no duplicate stop_loop.
    let new_pos = (new_region.rx * 512 + 128, new_region.ry * 1024 + 128);
    assert!(feed_packet(
        &mut sim,
        &player_sync_packet(LOCAL_PLAYER_ID, 1, 1, new_pos)
    ));
    assert!(sim
        .render_snapshot(&camera, 16.0)
        .npc_action_audio_events
        .is_empty());

    // Starting Run then removing local entity also emits stop_loop once.
    sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Run;
    let f_run = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_run.npc_action_audio_events.len(), 1);
    assert!(f_run.npc_action_audio_events[0].looping);

    sim.world.remove_entity(local_key);
    let f_removed = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_removed.npc_action_audio_events.len(), 1);
    assert!(f_removed.npc_action_audio_events[0].stop_loop);
    assert!(sim
        .render_snapshot(&camera, 16.0)
        .npc_action_audio_events
        .is_empty());
}

#[test]
fn skill_cast_attack_to_cast_release_suppresses_duplicate_action_audio_but_direct_cast_emits() {
    let (_dir, mut sim, camera) = setup_world("cast_release_dedup", 1, 1, (100, 100));
    let _ = sim.render_snapshot(&camera, 16.0);
    let local_key = sim.world.local_player.expect("local player");

    // Start a normal skill cast: tick 1 enters Attack (released = false) -> stop_loop + Attack1.
    {
        let player = sim.world.get_mut(local_key).unwrap();
        player.doing = NpcDoing::Attack;
        player.cur_frame = 0;
        player.total_frames = 4;
        player.active_cast = Some(ActiveCastState {
            skill_id: 26,
            skill_level: 1,
            target: WireAttackTarget::GroundMps { x: 150, y: 150 },
            release_frame: 2,
            total_frames: 4,
            released: false,
            cast_seq: 1,
            cooldown_delay_ticks: 0,
            chain_depth: 0,
        });
    }
    let f_start = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_start.npc_action_audio_events.len(), 2);
    assert!(f_start.npc_action_audio_events[0].stop_loop);
    assert_eq!(f_start.npc_action_audio_events[1].action_index, 12);
    assert!(!f_start.npc_action_audio_events[1].stop_loop);

    // Advance through release_frame: WorldState transitions Attack -> Cast with released = true.
    sim.step_ticks(1);
    assert!(sim
        .render_snapshot(&camera, 16.0)
        .npc_action_audio_events
        .is_empty());
    sim.step_ticks(1);
    {
        let player = sim.world.get(local_key).unwrap();
        assert_eq!(player.doing, NpcDoing::Cast);
        assert!(player.active_cast.is_some_and(|c| c.released));
    }
    let f_release = sim.render_snapshot(&camera, 16.0);
    assert!(
        f_release.npc_action_audio_events.is_empty(),
        "internal Attack -> Cast release must not emit duplicate stop_loop or Attack1"
    );

    // Finish cast back to Stand -> emits nothing.
    sim.step_ticks(2);
    assert_eq!(sim.world.get(local_key).unwrap().doing, NpcDoing::Stand);
    assert!(sim
        .render_snapshot(&camera, 16.0)
        .npc_action_audio_events
        .is_empty());

    // Direct Stand -> Cast transition (not continuing from Attack) must still emit Attack1.
    sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Cast;
    let f_direct_stand = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_direct_stand.npc_action_audio_events.len(), 1);
    assert_eq!(f_direct_stand.npc_action_audio_events[0].action_index, 12);
    assert!(!f_direct_stand.npc_action_audio_events[0].stop_loop);

    // Direct Walk -> Cast transition must emit stop_loop + Attack1.
    sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Walk;
    let _ = sim.render_snapshot(&camera, 16.0);
    sim.world.get_mut(local_key).unwrap().doing = NpcDoing::Cast;
    let f_direct_walk = sim.render_snapshot(&camera, 16.0);
    assert_eq!(f_direct_walk.npc_action_audio_events.len(), 2);
    assert!(f_direct_walk.npc_action_audio_events[0].stop_loop);
    assert_eq!(f_direct_walk.npc_action_audio_events[1].action_index, 12);
    assert!(!f_direct_walk.npc_action_audio_events[1].stop_loop);
}

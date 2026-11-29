use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_combat::MissilePhase;
use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{MissileSyncPhase, ProtocolDispatcher, S2cMissileSync, ServerPacket};
use jx2_render::coords::RegionCoord;
use jx2_render::IsometricCamera;
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::WorldSimulation;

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
    assert_eq!(frame_vanish_a.missiles.len(), 1);
    assert_eq!(frame_vanish_a.missiles[0].phase, MissilePhase::Vanish);
    assert_eq!(frame_vanish_a.missiles[0].sfx_raw, b"aura_vanish.3e");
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
    assert_eq!(frame_vanish_b.missiles.len(), 1);
    assert!(frame_vanish_b.missile_audio_events.is_empty());
}

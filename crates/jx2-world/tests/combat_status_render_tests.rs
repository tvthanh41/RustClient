use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcPosMinSync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{CombatStatusPayload, ProtocolDispatcher, S2cCombatStatus, ServerPacket};
use jx2_render::coords::RegionCoord;
use jx2_render::IsometricCamera;
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::{LocalStatusDescriptor, WorldSimulation};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

const LOCAL_PLAYER_ID: u32 = 0x1001;

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_status_render_{prefix}_{}_{}",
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

fn write_test_world_files(dir: &TempVfsDir) {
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
        "settings/skill/skill_state_titles.txt",
        concat!("SkillID\tSkillLevel\tTitle\n", "42\t5\tFlame Shield\n",).as_bytes(),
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

fn local_player_0x24(player_id: u32, mps: (i32, i32)) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id: player_id,
        position: PackedNpcPosition {
            mps_x: mps.0 as u32,
            mps_y: mps.1 as u32,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 1,
        kind: 5,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_byte: 0,
        camp: 1,
        name: "LocalHero".to_string(),
        ..Default::default()
    }))
}

fn local_player_0x23(player_id: u32, mps: (i32, i32)) -> ServerPacket {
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

fn pos_min_0x25(id: u32, mps: (i32, i32), sleep_bit: bool) -> ServerPacket {
    let flags1 = 0x15 | if sleep_bit { 0x08 } else { 0x00 };
    ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0 as u32,
            mps_y: mps.1 as u32,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        flags1,
        flags2: 0,
    })
}

#[test]
fn status_visual_reads_same_deadlines_and_clears_on_remove() {
    let dir = TempVfsDir::new("status_visual");
    write_test_world_files(&dir);

    let vfs = VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst);

    let mut sim = WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation::new must succeed");
    let center = RegionCoord::new(0, 0);
    let mps = (100, 100);
    assert!(feed_packet(&mut sim, &sync_world_packet(1, center)));
    assert!(feed_packet(
        &mut sim,
        &local_player_0x24(LOCAL_PLAYER_ID, mps)
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_0x23(LOCAL_PLAYER_ID, mps)
    ));
    assert!(feed_packet(
        &mut sim,
        &pos_min_0x25(LOCAL_PLAYER_ID, mps, true)
    ));

    let camera = IsometricCamera::with_focus(mps.0, mps.1, 1280, 720);

    // 1. 0x81 (Param) and 0x82 (Tail) statuses appear in frame.local_statuses with lossless payload
    //    and live remaining_seconds countdown as ticks advance.
    let param_payload = CombatStatusPayload::Param {
        word_7: 0x1234,
        word_9: 0x5678,
    };
    let mut tail_bytes = [0u8; 32];
    tail_bytes[0] = 0xAA;
    tail_bytes[31] = 0x55;
    let tail_payload = CombatStatusPayload::Tail {
        word_7: 0x0105, // low byte 0x05 matches SkillID=42, SkillLevel=5
        bytes: tail_bytes,
    };

    assert!(feed_packet(
        &mut sim,
        &ServerPacket::CombatStatus(S2cCombatStatus {
            status_id: 10,
            active: true,
            duration_ticks: 54, // 3 seconds at 18 TPS
            payload: param_payload,
        }),
    ));
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::CombatStatus(S2cCombatStatus {
            status_id: 42,
            active: true,
            duration_ticks: 36, // 2 seconds at 18 TPS
            payload: tail_payload,
        }),
    ));

    let frame_0 = sim.render_snapshot(&camera, 16.0);
    assert!(frame_0.local_sleep_effect_active);
    assert_eq!(
        frame_0.local_statuses,
        vec![
            LocalStatusDescriptor {
                status_id: 10,
                remaining_seconds: 3,
                payload: param_payload,
                title: None,
            },
            LocalStatusDescriptor {
                status_id: 42,
                remaining_seconds: 2,
                payload: tail_payload,
                title: Some("Flame Shield".to_string()),
            },
        ]
    );

    // Advance 18 ticks (1 second): remaining_seconds must count down to 2 and 1.
    sim.step_ticks(18);
    let frame_1 = sim.render_snapshot(&camera, 16.0);
    assert_eq!(frame_1.local_statuses[0].remaining_seconds, 2);
    assert_eq!(frame_1.local_statuses[1].remaining_seconds, 1);
    assert!(frame_1.local_sleep_effect_active);

    // 2. Authoritative clear (active = false) removes status 10 while keeping status 42
    //    and leaving local_sleep_effect_active untouched.
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::CombatStatus(S2cCombatStatus {
            status_id: 10,
            active: false,
            duration_ticks: 0,
            payload: CombatStatusPayload::None,
        }),
    ));
    let frame_after_clear = sim.render_snapshot(&camera, 16.0);
    assert_eq!(frame_after_clear.local_statuses.len(), 1);
    assert_eq!(frame_after_clear.local_statuses[0].status_id, 42);
    assert!(frame_after_clear.local_sleep_effect_active);

    // 3. Authoritative clear of remaining status removes all local_statuses while
    //    leaving local_sleep_effect_active untouched.
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::CombatStatus(S2cCombatStatus {
            status_id: 42,
            active: false,
            duration_ticks: 0,
            payload: CombatStatusPayload::None,
        }),
    ));
    let frame_after_all_cleared = sim.render_snapshot(&camera, 16.0);
    assert!(frame_after_all_cleared.local_statuses.is_empty());
    assert!(frame_after_all_cleared.local_sleep_effect_active);

    // 4. Re-apply status 42 and verify local player entity removal also clears frame.local_statuses.
    assert!(feed_packet(
        &mut sim,
        &ServerPacket::CombatStatus(S2cCombatStatus {
            status_id: 42,
            active: true,
            duration_ticks: 36,
            payload: tail_payload,
        }),
    ));
    assert_eq!(sim.render_snapshot(&camera, 16.0).local_statuses.len(), 1);
    let local_key = sim.world.local_player.expect("local player bound");
    sim.world.remove_entity(local_key);
    let frame_after_remove = sim.render_snapshot(&camera, 16.0);
    assert!(frame_after_remove.local_statuses.is_empty());
}

#[test]
fn local_status_title_lookup_uses_word_7_for_param_tail_and_none() {
    let dir = TempVfsDir::new("status_word_7");
    write_test_world_files(&dir);

    let vfs = VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst);
    let mut sim = WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation::new must succeed");
    sim.world.status_titles = jx2_combat::SkillStateTitleTable::parse_raw_bytes(
        concat!(
            "SkillID\tSkillLevel\tTitle\n",
            "50\t0\tDefault Title\n",
            "51\t300\tExact Param Title\n",
            "52\t7\tMasked Tail Title\n",
        )
        .as_bytes(),
    );

    let center = RegionCoord::new(0, 0);
    let mps = (100, 100);
    assert!(feed_packet(&mut sim, &sync_world_packet(1, center)));
    assert!(feed_packet(
        &mut sim,
        &local_player_0x24(LOCAL_PLAYER_ID, mps)
    ));
    assert!(feed_packet(
        &mut sim,
        &local_player_0x23(LOCAL_PLAYER_ID, mps)
    ));

    let none_payload = CombatStatusPayload::None;
    let param_payload = CombatStatusPayload::Param {
        word_7: 300,
        word_9: 0x9999,
    };
    let tail_payload = CombatStatusPayload::Tail {
        word_7: 0x0207, // low byte 0x07 hits fallback (52, 7)
        bytes: [0x11; 32],
    };

    for (status_id, payload) in [
        (50u16, none_payload),
        (51u16, param_payload),
        (52u16, tail_payload),
    ] {
        assert!(feed_packet(
            &mut sim,
            &ServerPacket::CombatStatus(S2cCombatStatus {
                status_id,
                active: true,
                duration_ticks: 36,
                payload,
            }),
        ));
    }

    let camera = IsometricCamera::with_focus(mps.0, mps.1, 1280, 720);
    let frame = sim.render_snapshot(&camera, 16.0);
    assert_eq!(
        frame.local_statuses,
        vec![
            LocalStatusDescriptor {
                status_id: 50,
                remaining_seconds: 2,
                payload: none_payload,
                title: Some("Default Title".to_string()),
            },
            LocalStatusDescriptor {
                status_id: 51,
                remaining_seconds: 2,
                payload: param_payload,
                title: Some("Exact Param Title".to_string()),
            },
            LocalStatusDescriptor {
                status_id: 52,
                remaining_seconds: 2,
                payload: tail_payload,
                title: Some("Masked Tail Title".to_string()),
            },
        ]
    );
}

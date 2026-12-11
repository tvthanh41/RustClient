use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_combat::ActiveStatusEntry;
use jx2_protocol::dispatcher::ServerPacket;
use jx2_protocol::npc::{
    NpcCommandKind, PackedNpcPosition, S2cNpcCommandSync, S2cNpcDeathSync, S2cNpcNormalSync,
    S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{CombatStatusPayload, ProtocolDispatcher, S2cCombatStatus};
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_combat_status_sync_{prefix}_{}_{}",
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

fn write_minimal_world_simulation_files(dir: &TempVfsDir) {
    dir.write_file("settings/npcs.txt", b"Name\tKind\n");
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
    dir.write_file("settings/skill/skills.txt", b"SkillName\tSkillId\n");
}

fn encode_s2c(packet: &ServerPacket) -> Vec<u8> {
    let mut encoder = ProtocolDispatcher::new();
    encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec()
}

fn player_0x23(player_id: u32, name: &str) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 42,
        camp: 2,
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
        mana: 0,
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
        name: name.to_string(),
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

fn remote_npc_0x24(id: u32) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: 64,
            mps_y: 64,
            life_percent: 100,
            dir: 0,
            flag_bit30: false,
        },
        name: "Mob".to_string(),
        ..Default::default()
    }))
}

fn status_packet(
    status_id: u16,
    active: bool,
    duration_ticks: i32,
    payload: CombatStatusPayload,
) -> ServerPacket {
    ServerPacket::CombatStatus(S2cCombatStatus {
        status_id,
        active,
        duration_ticks,
        payload,
    })
}

fn new_test_world(prefix: &str) -> (TempVfsDir, WorldSimulation) {
    let temp_dir = TempVfsDir::new(prefix);
    write_minimal_world_simulation_files(&temp_dir);
    let vfs = Arc::new(VirtualFileSystem::new(
        &temp_dir.root,
        FindFileMode::DiskFirst,
    ));
    let sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must load synthetic VFS");
    (temp_dir, sim)
}

fn sync_world_packet() -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id: 1,
        region_id: RegionCoord::new(0, 0).region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

#[test]
fn death_keeps_only_eligible_finite_status_with_whole_seconds() {
    let (_temp_dir, mut sim) = new_test_world("death_preservation");

    assert!(sim.feed_network_frame(&encode_s2c(&sync_world_packet())));
    assert!(sim.feed_network_frame(&encode_s2c(&player_0x23(1001, "Hero"))));
    assert!(sim.feed_network_frame(&encode_s2c(&remote_npc_0x24(2002))));

    // Advance to tick 100.
    sim.step_ticks(100);
    assert_eq!(sim.loop_rate, 100);

    // Populate statuses at tick 100:
    // - 0x95: outside preserved range (37 ticks left) -> dropped on death
    // - 0x96: inside range, 37 ticks left -> 2 whole seconds -> restored to deadline 136, preserving payload
    // - 0x97: inside range, indefinite (-1) -> dropped on death
    // - 0xa3: inside range, 17 ticks left -> 0 whole seconds -> dropped on death
    let payload_96 = CombatStatusPayload::Param {
        word_7: 0x1234,
        word_9: 0x5678,
    };
    assert!(sim.feed_network_frame(&encode_s2c(&status_packet(
        0x95,
        true,
        37,
        CombatStatusPayload::None,
    ))));
    assert!(sim.feed_network_frame(&encode_s2c(&status_packet(0x96, true, 37, payload_96,))));
    assert!(sim.feed_network_frame(&encode_s2c(&status_packet(
        0x97,
        true,
        -1,
        CombatStatusPayload::None,
    ))));
    assert!(sim.feed_network_frame(&encode_s2c(&status_packet(
        0xa3,
        true,
        17,
        CombatStatusPayload::None,
    ))));

    // Non-local NPC death (0x26 cmd 8 for dw_id 2002) must NOT clear or alter local_statuses.
    assert!(
        sim.feed_network_frame(&encode_s2c(&ServerPacket::NpcCommandSync(
            S2cNpcCommandSync {
                npc_id: 2002,
                cmd_kind: NpcCommandKind::Death,
                extra: 0,
                param_x: 0,
                param_y: 0,
                param_z: 0,
                skill_params: None,
            }
        )))
    );
    assert_eq!(sim.world.local_statuses.active_snapshot(100).len(), 4);

    // Local-player death at tick 100 via 0x2a (`S2cNpcDeathSync`).
    assert!(
        sim.feed_network_frame(&encode_s2c(&ServerPacket::NpcDeathSync(S2cNpcDeathSync {
            id: 1001,
            param: 0
        })))
    );

    assert!(!sim.world.local_statuses.is_active(0x95));
    assert!(sim.world.local_statuses.is_active(0x96));
    assert_eq!(sim.world.local_statuses.deadline(0x96), Some(136));
    assert!(!sim.world.local_statuses.is_active(0x97));
    assert!(!sim.world.local_statuses.is_active(0xa3));
    assert_eq!(
        sim.world.local_statuses.active_snapshot(100),
        vec![ActiveStatusEntry {
            status_id: 0x96,
            remaining_seconds: 2,
            payload: payload_96,
        }]
    );

    // `active_snapshot` at tick 200 (after deadline 136) must still return remaining_seconds: 0
    // and NEVER auto-clear the active bit.
    assert_eq!(
        sim.world.local_statuses.active_snapshot(200),
        vec![ActiveStatusEntry {
            status_id: 0x96,
            remaining_seconds: 0,
            payload: payload_96,
        }]
    );
    assert!(sim.world.local_statuses.is_active(0x96));
}

#[test]
fn combat_status_ignored_while_local_player_is_none() {
    let (_temp_dir, mut sim) = new_test_world("ignored_without_local_player");
    assert!(sim.feed_network_frame(&encode_s2c(&sync_world_packet())));
    assert!(sim.world.local_player.is_none());

    sim.step_ticks(50);
    assert!(sim.feed_network_frame(&encode_s2c(&status_packet(
        0x96,
        true,
        36,
        CombatStatusPayload::None,
    ))));

    assert!(!sim.world.local_statuses.is_active(0x96));
    assert!(sim.world.local_statuses.active_snapshot(50).is_empty());
}

#[test]
fn non_local_npc_death_sync_leaves_local_statuses_intact() {
    let (_temp_dir, mut sim) = new_test_world("non_local_0x2a_death");
    assert!(sim.feed_network_frame(&encode_s2c(&sync_world_packet())));
    assert!(sim.feed_network_frame(&encode_s2c(&player_0x23(1001, "Hero"))));
    assert!(sim.feed_network_frame(&encode_s2c(&remote_npc_0x24(2002))));

    sim.step_ticks(100);
    assert!(sim.feed_network_frame(&encode_s2c(&status_packet(
        0x10,
        true,
        54,
        CombatStatusPayload::None,
    ))));
    assert!(sim.feed_network_frame(&encode_s2c(&status_packet(
        0x96,
        true,
        54,
        CombatStatusPayload::None,
    ))));

    // Remote NPC 0x2a (`S2cNpcDeathSync`) and unknown ID must not alter local_statuses.
    assert!(
        sim.feed_network_frame(&encode_s2c(&ServerPacket::NpcDeathSync(S2cNpcDeathSync {
            id: 2002,
            param: 0,
        })))
    );
    assert!(
        sim.feed_network_frame(&encode_s2c(&ServerPacket::NpcDeathSync(S2cNpcDeathSync {
            id: 9999,
            param: 0,
        })))
    );

    assert!(sim.world.local_statuses.is_active(0x10));
    assert!(sim.world.local_statuses.is_active(0x96));
    assert_eq!(sim.world.local_statuses.deadline(0x10), Some(154));
    assert_eq!(sim.world.local_statuses.deadline(0x96), Some(154));
}

#[test]
fn local_player_reset_boundaries_retain_or_clear_local_statuses() {
    let (_temp_dir, mut sim) = new_test_world("reset_boundaries");
    assert!(sim.feed_network_frame(&encode_s2c(&sync_world_packet())));
    assert!(sim.feed_network_frame(&encode_s2c(&player_0x23(1001, "Hero"))));
    sim.step_ticks(20);

    assert!(sim.feed_network_frame(&encode_s2c(&status_packet(
        0x96,
        true,
        90,
        CombatStatusPayload::None,
    ))));
    assert!(sim.world.local_statuses.is_active(0x96));

    // `0x22` SyncWorld preserves `local_player` (detached from region_slot) and retains `local_statuses`;
    // `unbind_local_player_counterpart(false)` clears `local_player` while ignoring incoming `CombatStatus`,
    // and same-ID `0x23` rebind retains `local_statuses`.
    assert!(sim.feed_network_frame(&encode_s2c(&sync_world_packet())));
    let preserved_key = sim
        .world
        .local_player
        .expect("0x22 SyncWorld must preserve local_player");
    assert_eq!(
        sim.world.get(preserved_key).and_then(|e| e.region_slot),
        None
    );
    assert!(sim.world.local_statuses.is_active(0x96));

    sim.world.unbind_local_player_counterpart(false);
    assert!(sim.world.local_player.is_none());
    assert!(sim.feed_network_frame(&encode_s2c(&status_packet(
        0x97,
        true,
        90,
        CombatStatusPayload::None,
    ))));
    assert!(!sim.world.local_statuses.is_active(0x97));
    assert!(sim.feed_network_frame(&encode_s2c(&player_0x23(1001, "Hero"))));
    assert!(sim.world.local_statuses.is_active(0x96));

    // Identity replacement (`0x23` with different `player_id`) clears `local_statuses` and removes old entity.
    assert!(sim.feed_network_frame(&encode_s2c(&player_0x23(1002, "AltHero"))));
    assert!(!sim.world.local_statuses.is_active(0x96));
    assert!(sim.world.get_by_dw_id(1001).is_none());

    // `unbind_local_player_counterpart(true)` clears `local_statuses`.
    assert!(sim.feed_network_frame(&encode_s2c(&status_packet(
        0x96,
        true,
        90,
        CombatStatusPayload::None,
    ))));
    assert!(sim.world.local_statuses.is_active(0x96));
    sim.world.unbind_local_player_counterpart(true);
    assert!(!sim.world.local_statuses.is_active(0x96));

    // Removing the local player entity clears `local_statuses`.
    assert!(sim.feed_network_frame(&encode_s2c(&player_0x23(1002, "AltHero"))));
    let local_key = sim
        .world
        .local_player
        .expect("local player key must be bound");
    assert!(sim.feed_network_frame(&encode_s2c(&status_packet(
        0x96,
        true,
        90,
        CombatStatusPayload::None,
    ))));
    assert!(sim.world.local_statuses.is_active(0x96));
    assert!(sim.world.remove_entity(local_key).is_some());
    assert!(!sim.world.local_statuses.is_active(0x96));
}

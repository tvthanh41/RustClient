use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_protocol::dispatcher::ServerPacket;
use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerAttrSync, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, S2cSkillModifierRecord};
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::{
    EntityKey, FiveElementSeries, NpcKind, NpcTemplate, RegionCoord, WorldSimulation, WorldState,
};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_combat_learned_skill_sync_{prefix}_{}_{}",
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

fn skill_delta_0x32(skill_id: u16, base_level: u16) -> ServerPacket {
    let value = (u32::from(skill_id) | (u32::from(base_level) << 16)) as i32;
    ServerPacket::PlayerAttrSync(S2cPlayerAttrSync { attr_id: 3, value })
}

fn modifier_0x6e(skill_id: i16, timing_adjust: i16, field_0: u16) -> ServerPacket {
    ServerPacket::SkillModifierSync(S2cSkillModifierRecord {
        skill_id,
        field_0,
        timing_adjust,
        field_4: 0,
        field_6: 0,
        field_2: 0,
        completion_byte: 0,
        field_c: 0,
    })
}

#[test]
fn skill_delta_and_modifier_record_have_independent_lifecycles() {
    let temp_dir = TempVfsDir::new("independent_lifecycles");
    write_minimal_world_simulation_files(&temp_dir);
    let vfs = Arc::new(VirtualFileSystem::new(
        &temp_dir.root,
        FindFileMode::DiskFirst,
    ));
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must load synthetic VFS");

    assert!(
        sim.feed_network_frame(&encode_s2c(&ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        })))
    );

    // 1. Pre-player 0x32 subtype 3 and 0x6e frames are ignored.
    assert!(sim.world.local_player.is_none());
    assert!(sim.feed_network_frame(&encode_s2c(&skill_delta_0x32(26, 6))));
    assert!(sim.feed_network_frame(&encode_s2c(&modifier_0x6e(26, -4, 1))));
    assert_eq!(sim.world.local_skills.base_level(26), None);
    assert_eq!(sim.world.local_skills.modifier(26), None);
    assert_eq!(sim.world.local_skills.timing_adjust(26), 0);

    // 2. Spawn local player via 0x23.
    assert!(sim.feed_network_frame(&encode_s2c(&player_0x23(1001, "Hero"))));
    assert!(sim.world.local_player.is_some());

    // 0x32 subtype 3 inserts (26, 6), then replaces with (26, 8).
    assert!(sim.feed_network_frame(&encode_s2c(&skill_delta_0x32(26, 6))));
    assert_eq!(sim.world.local_skills.base_level(26), Some(6));
    assert!(sim.feed_network_frame(&encode_s2c(&skill_delta_0x32(26, 8))));
    assert_eq!(sim.world.local_skills.base_level(26), Some(8));

    // 0x6e attaches modifier (timing_adjust = -4).
    assert!(sim.feed_network_frame(&encode_s2c(&modifier_0x6e(26, -4, 1))));
    assert_eq!(sim.world.local_skills.timing_adjust(26), -4);
    assert!(sim.world.local_skills.modifier(26).is_some());

    // All-zero 0x6e clears modifier while keeping learned level (26, 8).
    assert!(sim.feed_network_frame(&encode_s2c(&modifier_0x6e(26, 0, 0))));
    assert_eq!(sim.world.local_skills.modifier(26), None);
    assert_eq!(sim.world.local_skills.timing_adjust(26), 0);
    assert_eq!(sim.world.local_skills.base_level(26), Some(8));

    // 0x32 level 0 removes skill 26.
    assert!(sim.feed_network_frame(&encode_s2c(&skill_delta_0x32(26, 0))));
    assert_eq!(sim.world.local_skills.base_level(26), None);

    // 3. Populate skill & modifier, then rebind to a different dw_id -> clears local_skills.
    assert!(sim.feed_network_frame(&encode_s2c(&skill_delta_0x32(26, 8))));
    assert!(sim.feed_network_frame(&encode_s2c(&modifier_0x6e(26, -4, 1))));
    assert_eq!(sim.world.local_skills.base_level(26), Some(8));
    assert_eq!(sim.world.local_skills.timing_adjust(26), -4);

    assert!(sim.feed_network_frame(&encode_s2c(&player_0x23(2002, "AltHero"))));
    assert_eq!(sim.world.local_skills.base_level(26), None);
    assert_eq!(sim.world.local_skills.modifier(26), None);
    assert_eq!(sim.world.local_skills.timing_adjust(26), 0);
}

fn spawn_test_player(world: &mut WorldState, dw_id: u32) -> EntityKey {
    if world.templates.get(1).is_none() {
        world.templates.insert(NpcTemplate {
            template_id: 1,
            name: "TestPlayer".to_string(),
            kind: NpcKind::Player,
            series_def: FiveElementSeries::Metal,
            series_atk: FiveElementSeries::Metal,
            life_max: 500,
            walk_speed: 6,
            hurt_frames: 0,
            dodge_frames: 0,
            block_frames: 0,
            npc_res_type: "std_man".to_string(),
            replace_res: String::new(),
        });
    }
    world
        .spawn_from_setting_idx(dw_id, 0x0001_0001, Some((0, 0)))
        .expect("spawn test player entity")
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
fn sync_world_retains_for_same_owner_and_clears_for_different_owner_via_set_local_player_or_0x23() {
    let temp_dir = TempVfsDir::new("sync_world_owner_reconcile");
    write_minimal_world_simulation_files(&temp_dir);
    let vfs = Arc::new(VirtualFileSystem::new(
        &temp_dir.root,
        FindFileMode::DiskFirst,
    ));
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must load synthetic VFS");

    assert!(sim.feed_network_frame(&encode_s2c(&sync_world_packet())));
    assert!(sim.feed_network_frame(&encode_s2c(&player_0x23(1001, "Hero"))));
    assert!(sim.feed_network_frame(&encode_s2c(&skill_delta_0x32(26, 8))));
    assert!(sim.feed_network_frame(&encode_s2c(&modifier_0x6e(26, -4, 1))));
    assert_eq!(sim.world.local_skills.base_level(26), Some(8));
    assert_eq!(sim.world.local_skills.timing_adjust(26), -4);

    // 1. 0x22 SyncWorld preserves local_player (with region_slot == None) and skills for same dw_id rebind.
    assert!(sim.feed_network_frame(&encode_s2c(&sync_world_packet())));
    let preserved_key = sim
        .world
        .local_player
        .expect("0x22 SyncWorld must preserve local_player");
    assert_eq!(
        sim.world.get(preserved_key).and_then(|e| e.region_slot),
        None
    );
    assert_eq!(sim.world.local_skills.base_level(26), Some(8));
    assert_eq!(sim.world.local_skills.timing_adjust(26), -4);

    // Same-owner 0x23 re-attaches region_slot and retains skills and modifiers.
    assert!(sim.feed_network_frame(&encode_s2c(&player_0x23(1001, "Hero"))));
    assert_eq!(sim.world.local_player, Some(preserved_key));
    assert!(sim
        .world
        .get(preserved_key)
        .and_then(|e| e.region_slot)
        .is_some());
    assert_eq!(sim.world.local_skills.base_level(26), Some(8));
    assert_eq!(sim.world.local_skills.timing_adjust(26), -4);

    // 2. 0x22 SyncWorld followed by different-owner set_local_player(key_2002) clears old owner's skills.
    assert!(sim.feed_network_frame(&encode_s2c(&sync_world_packet())));
    assert_eq!(sim.world.local_player, Some(preserved_key));
    let key_2002 = spawn_test_player(&mut sim.world, 2002);
    assert!(sim.world.set_local_player(key_2002));
    assert_eq!(sim.world.local_skills.base_level(26), None);
    assert_eq!(sim.world.local_skills.modifier(26), None);
    assert_eq!(sim.world.local_skills.timing_adjust(26), 0);

    // 3. Populate 2002's skills, then SyncWorld -> different-owner 0x23(3003) clears 2002's skills and removes 2002.
    assert!(sim.feed_network_frame(&encode_s2c(&skill_delta_0x32(27, 5))));
    assert!(sim.feed_network_frame(&encode_s2c(&modifier_0x6e(27, -2, 1))));
    assert_eq!(sim.world.local_skills.base_level(27), Some(5));
    assert_eq!(sim.world.local_skills.timing_adjust(27), -2);

    assert!(sim.feed_network_frame(&encode_s2c(&sync_world_packet())));
    assert!(sim.feed_network_frame(&encode_s2c(&player_0x23(3003, "ThirdHero"))));
    assert!(sim.world.get_by_dw_id(2002).is_none());
    assert_eq!(sim.world.local_skills.base_level(27), None);
    assert_eq!(sim.world.local_skills.modifier(27), None);
    assert_eq!(sim.world.local_skills.timing_adjust(27), 0);
}

#[test]
fn same_owner_set_local_player_then_bind_local_player_counterpart_retains_skills() {
    let temp_dir = TempVfsDir::new("same_owner_set_then_bind");
    write_minimal_world_simulation_files(&temp_dir);
    let vfs = Arc::new(VirtualFileSystem::new(
        &temp_dir.root,
        FindFileMode::DiskFirst,
    ));
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must load synthetic VFS");

    assert!(sim.feed_network_frame(&encode_s2c(&sync_world_packet())));
    let key_1001 = spawn_test_player(&mut sim.world, 1001);
    assert!(sim.world.set_local_player(key_1001));
    assert!(sim.feed_network_frame(&encode_s2c(&skill_delta_0x32(26, 6))));
    assert!(sim.feed_network_frame(&encode_s2c(&modifier_0x6e(26, -3, 1))));
    assert_eq!(sim.world.local_skills.base_level(26), Some(6));
    assert_eq!(sim.world.local_skills.timing_adjust(26), -3);

    // Binding the counterpart for the same dw_id must not wipe local_skills even though
    // local_team was previously Unowned.
    assert!(sim.world.bind_local_player_counterpart(key_1001, 1001));
    assert_eq!(sim.world.local_skills.base_level(26), Some(6));
    assert_eq!(sim.world.local_skills.timing_adjust(26), -3);
}

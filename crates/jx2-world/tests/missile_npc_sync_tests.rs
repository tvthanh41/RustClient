use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_combat::{MissilePhase, MissileTable, SkillCombatRow, SkillDef};
use jx2_protocol::{
    MissileSyncPhase, NpcCommandKind, ProtocolDispatcher, S2cMissileRemove, S2cMissileStateSync,
    S2cMissileSync, S2cNpcCommandSync, S2cNpcDeathSync, S2cNpcMedSync, S2cNpcRemoveSync,
    ServerPacket,
};
use jx2_render::coords::{map_to_mps, mps_to_map, WorldMpsCoord};
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::{NpcDoing, NpcKind, NpcTemplateTable, WorldState, WorldSyncHandler};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_missile_npc_sync_{prefix}_{}_{}",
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

fn setup_world_with_missile_skill() -> (WorldState, WorldSyncHandler) {
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let handler = WorldSyncHandler::new();

    // Load region window centered around (2048, 1024).
    let origin = mps_to_map(WorldMpsCoord::new_2d(2048, 1024));
    world.sync_world(200, origin.region.region_id(), 0);

    world.skills.insert(SkillDef {
        id: 77,
        skill_type: 0,
        style1: 0,
        route: 0,
        max_level: 5,
        max_expand_level: 5,
    });
    world.skills.insert_combat_row(
        77,
        SkillCombatRow {
            missile_id: 501,
            valid_object: 4,
            ..Default::default()
        },
    );

    world.skills.insert(SkillDef {
        id: 78,
        skill_type: 0,
        style1: 0,
        route: 0,
        max_level: 5,
        max_expand_level: 5,
    });
    world.skills.insert_combat_row(
        78,
        SkillCombatRow {
            missile_id: 0,
            ..Default::default()
        },
    );

    world.skills.insert(SkillDef {
        id: 79,
        skill_type: 0,
        style1: 0,
        route: 0,
        max_level: 5,
        max_expand_level: 5,
    });

    let missles_tsv = concat!(
        "ID\tName\tType\tLifeTime\tHeight\tSpeed\tZSpeed\tZAcc\tCollidRangeW\tCollidRangeH\tDamageRangeW\tDamageRangeH\tParam1\tParam2\tAutoExplode\tMoveKind\tDamageNumLimit\n",
        "501\tTrapMissile\t0\t120\t60\t16\t0\t0\t3\t3\t3\t3\t0\t0\t1\t1\t-1\n",
    );
    let missle_res_tsv = "ID\tFlySFX\tCollisionSFX\tVanishSFX\n501\t\t\t\n";
    world.missile_table =
        MissileTable::parse(missles_tsv.as_bytes(), missle_res_tsv.as_bytes()).expect("parse");

    (world, handler)
}

#[test]
fn s2c_0x7e_spawns_and_replaces_npc_linked_missile() {
    let (mut world, mut handler) = setup_world_with_missile_skill();
    let mut dispatcher = ProtocolDispatcher::new();

    let first_pkt = S2cNpcMedSync {
        id: 4001,
        mps_x: 2048,
        mps_y: 1024,
        life_percent: 85,
        dir: 0x80 | 17,
        related_id: 1001,
        word_param: 77,
        byte_param1: 2,
        byte_param2: 1,
    };
    let wire1 = dispatcher
        .encode_s2c(&ServerPacket::NpcMedSync(first_pkt))
        .expect("encode first 0x7e");
    let decoded1 = dispatcher.decode_s2c(&wire1).expect("decode first 0x7e");
    handler.handle_packet(&mut world, &decoded1, 10);

    let npc_key = world.get_by_dw_id(4001).expect("kind-14 npc spawned");
    let npc = world.get(npc_key).expect("npc present");
    assert_eq!(npc.kind, NpcKind::Kind14);
    assert_eq!(npc.dir, 17);
    assert_eq!(npc.life_percent, 85);
    assert_eq!(npc.linked.dw_id, 1001);

    assert_eq!(world.missiles.len(), 1);
    assert!(
        world.missiles.get_by_net_id(4001).is_none(),
        "S2C 0x7e linked missile must stay isolated from by_net_id"
    );
    let (m_key_1, m1) = world
        .missiles
        .get_by_linked_npc_id(4001)
        .expect("npc-linked missile tracked by linked_npc_id");
    assert_eq!(m1.net_id, None);
    assert_eq!(m1.linked_npc_id, Some(4001));
    assert_eq!(m1.def_id, 501);
    assert_eq!(m1.skill_id, 77);
    assert_eq!(m1.skill_level, 2);
    assert_eq!(m1.launcher_dw_id, 1001);
    assert_eq!(m1.dir, 17);
    assert_eq!(m1.valid_object, 4);
    assert_eq!(m1.phase, MissilePhase::Fly);
    assert_eq!(m1.phase_start_tick, 10);
    let m1_mps = map_to_mps(&m1.spatial);
    assert_eq!((m1_mps.x, m1_mps.y), (2048, 1024));

    // Subsequent 0x7e for the same NPC id refreshes position/dir without respawning
    // or resetting phase_start_tick while the linked missile is active (`0x004e5a12..0x004e5a18`).
    let second_pkt = S2cNpcMedSync {
        id: 4001,
        mps_x: 2200,
        mps_y: 1200,
        life_percent: 60,
        dir: 0x40 | 42,
        related_id: 1001,
        word_param: 77,
        byte_param1: 3,
        byte_param2: 0,
    };
    let wire2 = dispatcher
        .encode_s2c(&ServerPacket::NpcMedSync(second_pkt))
        .expect("encode second 0x7e");
    let decoded2 = dispatcher.decode_s2c(&wire2).expect("decode second 0x7e");
    handler.handle_packet(&mut world, &decoded2, 15);

    assert_eq!(world.missiles.len(), 1);
    assert!(
        world.missiles.get(m_key_1).is_some(),
        "active linked missile slot must be preserved across repeated 0x7e"
    );
    let (m_key_2, m2) = world
        .missiles
        .get_by_linked_npc_id(4001)
        .expect("npc-linked missile still tracked by linked_npc_id");
    assert_eq!(m_key_2, m_key_1);
    assert_eq!(m2.skill_level, 2);
    assert_eq!(m2.dir, 42);
    assert_eq!(m2.phase_start_tick, 10);
    let m2_mps = map_to_mps(&m2.spatial);
    assert_eq!((m2_mps.x, m2_mps.y), (2200, 1200));
}

#[test]
fn s2c_0x7e_non_missile_or_invalid_skill_does_not_spawn_missile() {
    let (mut world, mut handler) = setup_world_with_missile_skill();

    // Skill 78 has missile_id == 0: NPC spawns, no missile created.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4002,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 100,
            dir: 5,
            related_id: 0,
            word_param: 78,
            byte_param1: 1,
            byte_param2: 0,
        }),
        20,
    );
    assert!(world.get_by_dw_id(4002).is_some());
    assert!(world.missiles.is_empty());

    // Skill 79 has no combat_row: NPC spawns, no missile created.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4003,
            mps_x: 2100,
            mps_y: 1024,
            life_percent: 100,
            dir: 8,
            related_id: 0,
            word_param: 79,
            byte_param1: 1,
            byte_param2: 0,
        }),
        21,
    );
    assert!(world.get_by_dw_id(4003).is_some());
    assert!(world.missiles.is_empty());

    // Invalid skill level rejects both NPC and missile.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4004,
            mps_x: 2150,
            mps_y: 1024,
            life_percent: 100,
            dir: 8,
            related_id: 1001,
            word_param: 77,
            byte_param1: 99,
            byte_param2: 0,
        }),
        22,
    );
    assert!(world.get_by_dw_id(4004).is_none());
    assert!(world.missiles.is_empty());
}

#[test]
fn s2c_0x76_decodes_as_typed_packet_and_handles_cleanly() {
    let (mut world, mut handler) = setup_world_with_missile_skill();
    let mut dispatcher = ProtocolDispatcher::new();

    let raw_frame = [0x76u8, 0xf5, 0x01, 0x04];
    let decoded = dispatcher
        .decode_s2c(&raw_frame)
        .expect("decode 4-byte S2C 0x76");
    assert_eq!(
        decoded,
        ServerPacket::MissileStateSync(S2cMissileStateSync {
            param1: 501,
            param2: 4,
        })
    );

    let reencoded = dispatcher.encode_s2c(&decoded).expect("re-encode S2C 0x76");
    assert_eq!(reencoded.as_ref(), &raw_frame);

    handler.handle_packet(&mut world, &decoded, 30);
    assert!(world.missiles.is_empty());
    assert!(handler.drain_outbound_requests().is_empty());
}

#[test]
fn s2c_0x7e_byte_param2_toggles_attr_c1_bit_0x400_preserving_other_bits() {
    let (mut world, mut handler) = setup_world_with_missile_skill();

    // First 0x7e with byte_param2 != 0 sets bit 0x400 on attr_c1.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4010,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 100,
            dir: 4,
            related_id: 1001,
            word_param: 78,
            byte_param1: 1,
            byte_param2: 1,
        }),
        10,
    );
    let key = world.get_by_dw_id(4010).expect("npc spawned");
    assert_eq!(world.get(key).expect("npc").attr_c1 & 0x400, 0x400);

    // Seed an unrelated attr_c1 bit (0x2) and clear via byte_param2 == 0.
    world.get_mut(key).expect("npc").attr_c1 |= 0x2;
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4010,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 100,
            dir: 4,
            related_id: 1001,
            word_param: 78,
            byte_param1: 1,
            byte_param2: 0,
        }),
        11,
    );
    let attr_after_clear = world.get(key).expect("npc").attr_c1;
    assert_eq!(
        attr_after_clear & 0x400,
        0,
        "byte_param2 == 0 must clear 0x400"
    );
    assert_eq!(
        attr_after_clear & 0x2,
        0x2,
        "unrelated attr_c1 bits must remain intact"
    );

    // Re-setting via non-zero byte_param2 restores bit 0x400 while preserving 0x2.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4010,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 100,
            dir: 4,
            related_id: 1001,
            word_param: 78,
            byte_param1: 1,
            byte_param2: 3,
        }),
        12,
    );
    let attr_after_set = world.get(key).expect("npc").attr_c1;
    assert_eq!(
        attr_after_set & 0x400,
        0x400,
        "byte_param2 != 0 must set 0x400"
    );
    assert_eq!(
        attr_after_set & 0x2,
        0x2,
        "unrelated attr_c1 bits must remain intact"
    );
}

#[test]
fn s2c_0x7e_applies_lua_skill_level_missile_overrides() {
    let (mut world, mut handler) = setup_world_with_missile_skill();
    let dir = TempVfsDir::new("lua_overrides");
    dir.write_file(
        "script/skill/trap_override.lua",
        concat!(
            "SKILL = {\n",
            "    SKILL_LEVEL_MISSLE_ATTRIB = {\n",
            "        {\"missle_life_time\", {{1, 45}, {5, 45}}},\n",
            "        {\"missle_speed\", {{1, 7}, {5, 7}}},\n",
            "        {\"missle_collide_range_w\", {{1, 6}, {5, 6}}},\n",
            "        {\"missle_collide_range_h\", {{1, 8}, {5, 8}}},\n",
            "        {\"missle_vanish_after_collide\", {{1, 1}, {5, 1}}},\n",
            "        {\"missle_damage_interval\", {{1, 5}, {5, 5}}},\n",
            "        {\"missle_collide_skill_id\", {{1, 88}, {5, 88}}},\n",
            "        {\"missle_vanish_skill_id\", {{1, 89}, {5, 89}}},\n",
            "    }\n",
            "}\n",
        )
        .as_bytes(),
    );
    let vfs = VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst);
    world.set_vfs(Arc::new(vfs));

    world.skills.insert_combat_row(
        77,
        SkillCombatRow {
            missile_id: 501,
            valid_object: 4,
            lvl_set_script_raw: b"script\\skill\\trap_override.lua".to_vec(),
            ..Default::default()
        },
    );

    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4020,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 100,
            dir: 12,
            related_id: 1001,
            word_param: 77,
            byte_param1: 2,
            byte_param2: 0,
        }),
        40,
    );

    assert!(world.missiles.get_by_net_id(4020).is_none());
    let (_, m) = world
        .missiles
        .get_by_linked_npc_id(4020)
        .expect("0x7e missile spawned");
    assert_eq!(m.lifetime, 45, "missle_life_time Lua override must apply");
    assert_eq!(m.speed, 7, "missle_speed Lua override must apply");
    assert_eq!(
        m.collid_range_w, 6,
        "missle_collide_range_w override must apply"
    );
    assert_eq!(
        m.collid_range_h, 8,
        "missle_collide_range_h override must apply"
    );
    assert!(
        !m.vanish_after_collide,
        "missle_vanish_after_collide > 0 must persist/pierce"
    );
    assert_eq!(
        m.damage_interval, 5,
        "missle_damage_interval override must apply"
    );
    assert_eq!(
        m.collide_skill_id, 88,
        "missle_collide_skill_id override must apply"
    );
    assert_eq!(
        m.vanish_skill_id, 89,
        "missle_vanish_skill_id override must apply"
    );
}

#[test]
fn s2c_0x7e_skips_respawn_and_preserves_phase_start_tick_while_active() {
    let (mut world, mut handler) = setup_world_with_missile_skill();

    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4030,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 100,
            dir: 10,
            related_id: 1001,
            word_param: 77,
            byte_param1: 2,
            byte_param2: 0,
        }),
        10,
    );
    let (key_1, m1) = world
        .missiles
        .get_by_linked_npc_id(4030)
        .expect("initial linked missile");
    assert_eq!(m1.phase_start_tick, 10);
    assert_eq!(m1.dir, 10);

    // Repeated 0x7e while active refreshes spatial/dir and preserves MissileKey + phase_start_tick.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4030,
            mps_x: 2112,
            mps_y: 1088,
            life_percent: 90,
            dir: 27,
            related_id: 1001,
            word_param: 77,
            byte_param1: 4,
            byte_param2: 0,
        }),
        25,
    );
    let (key_2, m2) = world
        .missiles
        .get_by_linked_npc_id(4030)
        .expect("refreshed linked missile");
    assert_eq!(key_2, key_1);
    assert_eq!(m2.phase_start_tick, 10);
    assert_eq!(m2.dir, 27);
    let m2_mps = map_to_mps(&m2.spatial);
    assert_eq!((m2_mps.x, m2_mps.y), (2112, 1088));

    // Once the linked missile is no longer active, a subsequent 0x7e spawns a fresh slot.
    assert!(world.missiles.remove_by_linked_npc_id(4030));
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4030,
            mps_x: 2144,
            mps_y: 1120,
            life_percent: 80,
            dir: 31,
            related_id: 1001,
            word_param: 77,
            byte_param1: 4,
            byte_param2: 0,
        }),
        40,
    );
    let (key_3, m3) = world
        .missiles
        .get_by_linked_npc_id(4030)
        .expect("respawned linked missile after retirement");
    assert_ne!(key_3, key_1);
    assert_eq!(m3.phase_start_tick, 40);
    assert_eq!(m3.skill_level, 4);
    assert_eq!(m3.dir, 31);
}

#[test]
fn s2c_0x7e_and_s2c_0x2b_same_id_do_not_collide_in_namespaces() {
    let (mut world, mut handler) = setup_world_with_missile_skill();

    // Seed a local player launcher so S2C 0x2b is accepted.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 1001,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 100,
            dir: 0,
            related_id: 0,
            word_param: 78,
            byte_param1: 1,
            byte_param2: 0,
        }),
        1,
    );
    let local_key = world.get_by_dw_id(1001).expect("launcher spawned");
    assert!(world.set_local_player(local_key));

    // Spawn an S2C 0x7e NPC-linked missile and an S2C 0x2b network missile with identical ID 5000.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 5000,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 100,
            dir: 14,
            related_id: 1001,
            word_param: 77,
            byte_param1: 2,
            byte_param2: 0,
        }),
        10,
    );
    handler.handle_packet(
        &mut world,
        &ServerPacket::MissileSync(S2cMissileSync {
            phase: MissileSyncPhase::Fly,
            skill_level: 3,
            skill_id: 77,
            mps_x: 2100,
            mps_y: 1080,
            missile_id: 5000,
            launcher_dw_id: 1001,
        }),
        12,
    );

    assert_eq!(world.missiles.len(), 2);
    let (linked_key, linked_m) = world
        .missiles
        .get_by_linked_npc_id(5000)
        .expect("0x7e linked missile present");
    let (net_key, net_m) = world
        .missiles
        .get_by_net_id(5000)
        .expect("0x2b net missile present");
    assert_ne!(linked_key, net_key);
    assert_eq!(linked_m.net_id, None);
    assert_eq!(linked_m.linked_npc_id, Some(5000));
    assert_eq!(net_m.net_id, Some(5000));
    assert_eq!(net_m.linked_npc_id, None);

    // S2C 0x75 removal targets only by_net_id, leaving the 0x7e linked missile untouched.
    handler.handle_packet(
        &mut world,
        &ServerPacket::MissileRemove(S2cMissileRemove { missile_id: 5000 }),
        14,
    );
    assert!(world.missiles.get_by_net_id(5000).is_none());
    assert_eq!(
        world.missiles.get_by_linked_npc_id(5000).map(|(k, _)| k),
        Some(linked_key)
    );
    assert_eq!(world.missiles.len(), 1);

    // Re-spawn 0x2b with ID 5000, then remove NPC 5000 via S2C 0x29: only the 0x7e missile is removed.
    handler.handle_packet(
        &mut world,
        &ServerPacket::MissileSync(S2cMissileSync {
            phase: MissileSyncPhase::Fly,
            skill_level: 3,
            skill_id: 77,
            mps_x: 2100,
            mps_y: 1080,
            missile_id: 5000,
            launcher_dw_id: 1001,
        }),
        15,
    );
    assert_eq!(world.missiles.len(), 2);
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 5000 }),
        16,
    );
    assert!(world.missiles.get_by_linked_npc_id(5000).is_none());
    assert!(world.missiles.get_by_net_id(5000).is_some());
    assert_eq!(world.missiles.len(), 1);
}

#[test]
fn s2c_0x29_remove_and_death_clean_up_linked_npc_missile() {
    let (mut world, mut handler) = setup_world_with_missile_skill();

    // 1. S2C 0x29 (NpcRemoveSync) removes the NPC and its linked missile.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4040,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 100,
            dir: 5,
            related_id: 1001,
            word_param: 77,
            byte_param1: 2,
            byte_param2: 0,
        }),
        10,
    );
    assert!(world.missiles.get_by_linked_npc_id(4040).is_some());
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 4040 }),
        11,
    );
    assert!(world.get_by_dw_id(4040).is_none());
    assert!(world.missiles.get_by_linked_npc_id(4040).is_none());
    assert!(world.missiles.is_empty());

    // 2. S2C 0x26 cmd 0x08 (Death) cleans up the linked missile on NPC death.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4041,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 100,
            dir: 8,
            related_id: 1001,
            word_param: 77,
            byte_param1: 2,
            byte_param2: 0,
        }),
        20,
    );
    assert!(world.missiles.get_by_linked_npc_id(4041).is_some());
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 4041,
            cmd_kind: NpcCommandKind::Death,
            param_x: 0,
            param_y: 0,
            param_z: 0,
            extra: 0,
            skill_params: None,
        }),
        21,
    );
    let key_4041 = world.get_by_dw_id(4041).expect("dead npc still present");
    assert_eq!(world.get(key_4041).expect("npc").doing, NpcDoing::Death);
    assert!(world.missiles.get_by_linked_npc_id(4041).is_none());
    assert!(world.missiles.is_empty());

    // 3. S2C 0x2a (NpcDeathSync on local player) also cleans up any linked missile.
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4042,
            mps_x: 2048,
            mps_y: 1024,
            life_percent: 100,
            dir: 12,
            related_id: 0,
            word_param: 77,
            byte_param1: 2,
            byte_param2: 0,
        }),
        30,
    );
    let key_4042 = world.get_by_dw_id(4042).expect("local npc present");
    assert!(world.set_local_player(key_4042));
    assert!(world.missiles.get_by_linked_npc_id(4042).is_some());
    handler.handle_packet(
        &mut world,
        &ServerPacket::NpcDeathSync(S2cNpcDeathSync { id: 4042, param: 0 }),
        31,
    );
    assert_eq!(
        world.get(key_4042).expect("local npc").doing,
        NpcDoing::Death
    );
    assert!(world.missiles.get_by_linked_npc_id(4042).is_none());
    assert!(world.missiles.is_empty());
}

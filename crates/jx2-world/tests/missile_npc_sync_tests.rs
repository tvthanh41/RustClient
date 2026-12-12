use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_combat::{MissilePhase, MissileTable, SkillCombatRow, SkillDef};
use jx2_protocol::{ProtocolDispatcher, S2cMissileStateSync, S2cNpcMedSync, ServerPacket};
use jx2_render::coords::{map_to_mps, mps_to_map, WorldMpsCoord};
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::{NpcKind, NpcTemplateTable, WorldState, WorldSyncHandler};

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
    let (m_key_1, m1) = world
        .missiles
        .get_by_net_id(4001)
        .expect("npc-linked missile tracked by p.id");
    assert_eq!(m1.def_id, 501);
    assert_eq!(m1.skill_id, 77);
    assert_eq!(m1.skill_level, 2);
    assert_eq!(m1.launcher_dw_id, 1001);
    assert_eq!(m1.dir, 17);
    assert_eq!(m1.valid_object, 4);
    assert_eq!(m1.phase, MissilePhase::Fly);
    let m1_mps = map_to_mps(&m1.spatial);
    assert_eq!((m1_mps.x, m1_mps.y), (2048, 1024));

    // Subsequent 0x7e for the same NPC id replaces the previous linked missile.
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
        world.missiles.get(m_key_1).is_none(),
        "previous linked missile slot must be replaced"
    );
    let (m_key_2, m2) = world
        .missiles
        .get_by_net_id(4001)
        .expect("replacement npc-linked missile tracked by p.id");
    assert_ne!(m_key_2, m_key_1);
    assert_eq!(m2.skill_level, 3);
    assert_eq!(m2.dir, 42);
    assert_eq!(m2.phase_start_tick, 15);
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

    let (_, m) = world
        .missiles
        .get_by_net_id(4020)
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

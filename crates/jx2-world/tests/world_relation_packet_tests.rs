//! Packet-identity relation seam tests: kind-4 identity, kind-14 skill and
//! packet gates, kind-7/13 master refresh, and owner backpatch.
//! Shared fixtures: `relation_common`.
//! Binary provenance: see the header of `world_relation_tests.rs`.

#[allow(dead_code)]
mod relation_common;

use jx2_world::{
    EntityKey, FiveElementSeries, NpcDoing, NpcKind, RelationContext, RelationOutcome, RelationRaw,
};

use relation_common::{decode_0x40_packet, npc_normal_packet, state_raw_with_owner};

#[test]
fn kind4_packet_identity_reaches_relation() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{
        LinkedEntityRef, NpcTemplate, NpcTemplateTable, WorldMpsCoord, WorldState, WorldSyncHandler,
    };

    // 1. Empty-template (provisional) 0x40 path.
    let mut world = WorldState::new(NpcTemplateTable::empty());
    let mut sync = WorldSyncHandler::new();
    let ctx = RelationContext::without_peace();

    sync.handle_packet(
        &mut world,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
        0,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
        1,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1002, 5, 1, 0, 0, [0; 5], 0),
        2,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(2001, 7, 1, 0, 0, [0; 5], 1001),
        3,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(4001, 6, 1, 0, 0, [0; 5], 0),
        4,
    );

    let owner_key = world.get_by_dw_id(1001).expect("owner 1001 spawned");
    let other_player_key = world.get_by_dw_id(1002).expect("player 1002 spawned");
    let pet7_key = world.get_by_dw_id(2001).expect("pet 2001 spawned");
    let dialoger_key = world.get_by_dw_id(4001).expect("dialoger 4001 spawned");

    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3002,
            (99 << 16) | 5,
            (128, 192),
            77,
            4,
            state_raw_with_owner(1001, [0xAA, 0xBB, 0xCC, 0xDD]),
        ),
        5,
    );
    let linked4_key = world.get_by_dw_id(3002).expect("provisional 0x40 spawned");
    let linked4 = world.get(linked4_key).expect("linked4 entity");
    assert_eq!(linked4.kind, NpcKind::Monster);
    assert_eq!(
        linked4.linked,
        LinkedEntityRef {
            dw_id: 1001,
            key: Some(owner_key),
        }
    );
    assert_eq!(linked4.life_percent, 77);
    assert_eq!(linked4.duration_ticks, 72);
    assert_eq!(linked4.mps_pos(), WorldMpsCoord::new_2d(128, 192));

    assert_eq!(
        world.evaluate_relation(Some(linked4_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );
    assert_eq!(
        world.evaluate_relation(Some(pet7_key), Some(linked4_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x2))
    );

    // 2. Repeated post-substitution gates (not masked by original entities' early gates).
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Death;
    assert_eq!(
        world.evaluate_relation(Some(linked4_key), Some(other_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1))
    );
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Stand;

    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3003,
            (99 << 16) | 1,
            (160, 192),
            100,
            3,
            state_raw_with_owner(4001, [0; 4]),
        ),
        6,
    );
    let linked_dialoger_key = world
        .get_by_dw_id(3003)
        .expect("dialoger-linked 0x40 spawned");
    assert_eq!(
        world.evaluate_relation(Some(linked_dialoger_key), Some(other_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40))
    );
    assert_eq!(
        world.evaluate_relation(Some(other_player_key), Some(linked_dialoger_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40))
    );
    world.get_mut(dialoger_key).expect("dialoger mut").doing = NpcDoing::Death;
    assert_eq!(
        world.evaluate_relation(Some(other_player_key), Some(linked_dialoger_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x10))
    );

    // 3. Zero and missing owners stay ConservativeUnknown (without late binding).
    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(3004, (99 << 16) | 1, (192, 192), 100, 2, [0; 8]),
        7,
    );
    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3005,
            (99 << 16) | 1,
            (224, 192),
            100,
            2,
            state_raw_with_owner(9999, [0; 4]),
        ),
        8,
    );
    let zero_owner_key = world.get_by_dw_id(3004).expect("zero-owner 0x40 spawned");
    let missing_owner_key = world
        .get_by_dw_id(3005)
        .expect("missing-owner 0x40 spawned");
    assert_eq!(
        world.get(zero_owner_key).expect("zero owner").linked,
        LinkedEntityRef {
            dw_id: 0,
            key: None
        }
    );
    assert_eq!(
        world.get(missing_owner_key).expect("missing owner").linked,
        LinkedEntityRef {
            dw_id: 9999,
            key: None,
        }
    );
    assert!(matches!(
        world.evaluate_relation(Some(zero_owner_key), Some(other_player_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    assert!(matches!(
        world.evaluate_relation(Some(missing_owner_key), Some(other_player_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    sync.handle_packet(
        &mut world,
        &npc_normal_packet(9999, 5, 1, 0, 0, [0; 5], 0),
        9,
    );
    let late_owner_key = world.get_by_dw_id(9999).expect("late owner spawned");
    assert!(matches!(
        world.evaluate_relation(Some(missing_owner_key), Some(late_owner_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    // 4. Duplicate known-ID 0x40 updates life/duration only and preserves link/position.
    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3002,
            (99 << 16) | 5,
            (999, 999),
            50,
            1,
            state_raw_with_owner(1002, [0; 4]),
        ),
        10,
    );
    let linked4_after_dup = world.get(linked4_key).expect("linked4 after duplicate");
    assert_eq!(
        linked4_after_dup.linked,
        LinkedEntityRef {
            dw_id: 1001,
            key: Some(owner_key),
        }
    );
    assert_eq!(linked4_after_dup.mps_pos(), WorldMpsCoord::new_2d(128, 192));
    assert_eq!(linked4_after_dup.life_percent, 50);
    assert_eq!(linked4_after_dup.duration_ticks, 18);
    assert_eq!(
        world.evaluate_relation(Some(linked4_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );

    // 5. Removed and reused owner dw_id stays ConservativeUnknown.
    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1001 }),
        11,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
        12,
    );
    let replacement_key = world.get_by_dw_id(1001).expect("replacement 1001 spawned");
    assert_ne!(replacement_key, owner_key);
    assert!(matches!(
        world.evaluate_relation(Some(linked4_key), Some(replacement_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    // 6. Real-template 0x40 path forces kind 4 while keeping template resources.
    let mut templates = NpcTemplateTable::empty();
    templates.insert(NpcTemplate {
        template_id: 7,
        name: "SummonTrap".to_string(),
        kind: NpcKind::Dialoger,
        series_def: FiveElementSeries::Fire,
        series_atk: FiveElementSeries::Fire,
        life_max: 200,
        walk_speed: 5,
        hurt_frames: 0,
        dodge_frames: 0,
        block_frames: 0,
        npc_res_type: "trap_res".to_string(),
        replace_res: String::new(),
    });
    let mut tmpl_world = WorldState::new(templates);
    let mut tmpl_sync = WorldSyncHandler::new();
    tmpl_sync.handle_packet(
        &mut tmpl_world,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
        0,
    );
    tmpl_sync.handle_packet(
        &mut tmpl_world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
        1,
    );
    tmpl_sync.handle_packet(
        &mut tmpl_world,
        &npc_normal_packet(2001, 7, 1, 0, 0, [0; 5], 1001),
        2,
    );
    let tmpl_owner_key = tmpl_world.get_by_dw_id(1001).expect("tmpl owner spawned");
    let tmpl_pet7_key = tmpl_world.get_by_dw_id(2001).expect("tmpl pet7 spawned");

    tmpl_sync.handle_packet(
        &mut tmpl_world,
        &decode_0x40_packet(
            3002,
            (7 << 16) | 3,
            (160, 224),
            90,
            2,
            state_raw_with_owner(1001, [0; 4]),
        ),
        3,
    );
    let tmpl_linked4_key = tmpl_world
        .get_by_dw_id(3002)
        .expect("template 0x40 spawned");
    let tmpl_linked4 = tmpl_world.get(tmpl_linked4_key).expect("tmpl linked4");
    assert_eq!(tmpl_linked4.kind, NpcKind::Monster);
    assert_eq!(tmpl_linked4.name, "SummonTrap");
    assert_eq!(tmpl_linked4.npc_res_type, "trap_res");
    assert_eq!(tmpl_linked4.level, 3);
    assert_eq!(tmpl_linked4.walk_speed, 5);
    assert_eq!(tmpl_linked4.series, FiveElementSeries::Fire);
    assert_eq!(
        tmpl_linked4.linked,
        LinkedEntityRef {
            dw_id: 1001,
            key: Some(tmpl_owner_key),
        }
    );
    assert_eq!(
        tmpl_world.evaluate_relation(Some(tmpl_linked4_key), Some(tmpl_owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );
    assert_eq!(
        tmpl_world.evaluate_relation(Some(tmpl_pet7_key), Some(tmpl_linked4_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x2))
    );
}

#[allow(clippy::too_many_arguments)]
fn decode_0x7e_packet(
    id: u32,
    mps: (u32, u32),
    life_percent: u8,
    dir: u8,
    related_id: u32,
    word_param: u16,
    byte_param1: u8,
    byte_param2: u8,
) -> jx2_protocol::dispatcher::ServerPacket {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::S2cNpcMedSync;
    use jx2_protocol::ProtocolDispatcher;

    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(&ServerPacket::NpcMedSync(S2cNpcMedSync {
            id,
            mps_x: mps.0,
            mps_y: mps.1,
            life_percent,
            dir,
            related_id,
            word_param,
            byte_param1,
            byte_param2,
        }))
        .expect("0x7e encode");
    dispatcher.decode_s2c(&bytes).expect("0x7e decode")
}

#[test]
fn kind14_skill_gate_matches_canonical_skills_txt() {
    use std::path::PathBuf;

    use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
    use jx2_world::{SkillDef, SkillTable, WorldState, WorldSyncHandler};

    let raw = concat!(
        "ID\tName\tMaxLevel\tMaxExpandLevel\tType\n",
        "1\tSkillOne\t1\t\t-1\n",
        "24\tSkillTwentyFour\t5\t7\t1\n",
        "100\tDefaultMax\t\t\t100\n",
        "0\tInvalidZeroId\t5\t5\t0\n",
        "65536\tInvalidTooLarge\t5\t5\t0\n",
        "101\tInvalidEmptyType\t5\t5\t\n",
        "102\tInvalidType51\t5\t5\t51\n",
        "103\tInvalidType151\t5\t5\t151\n",
    );
    let table = SkillTable::parse(raw.as_bytes());
    assert_eq!(table.len(), 3);
    assert_eq!(
        table.get(1).copied(),
        Some(SkillDef {
            id: 1,
            skill_type: -1,
            style1: 0,
            route: 0,
            max_level: 1,
            max_expand_level: 1,
        })
    );
    assert_eq!(
        table.get(24).copied(),
        Some(SkillDef {
            id: 24,
            skill_type: 1,
            style1: 0,
            route: 0,
            max_level: 5,
            max_expand_level: 7,
        })
    );
    assert_eq!(
        table.get(100).copied(),
        Some(SkillDef {
            id: 100,
            skill_type: 100,
            style1: 0,
            route: 0,
            max_level: 20,
            max_expand_level: 20,
        })
    );
    assert!(table.is_valid_skill_level(1, 1));
    assert!(!table.is_valid_skill_level(1, 0));
    assert!(!table.is_valid_skill_level(1, 2));
    assert!(table.is_valid_skill_level(24, 7));
    assert!(!table.is_valid_skill_level(24, 8));
    assert!(table.is_valid_skill_level(100, 20));
    assert!(!table.is_valid_skill_level(100, 21));
    assert!(!table.is_valid_skill_level(0, 1));
    assert!(!table.is_valid_skill_level(101, 1));

    // TASK-11-06-42: the real `skills.txt` fixture is required, never skipped.
    // An invalid `JX2_CLIENT_DIR` override must not silently fall back to the
    // default allowed 2021 client directory.
    let client_dir = match std::env::var("JX2_CLIENT_DIR") {
        Ok(dir) => PathBuf::from(dir),
        Err(_) => PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"),
    };
    assert!(
        client_dir.is_dir(),
        "TASK-11-06-42 requires real 2021 client assets; missing client directory: {} \
         (set JX2_CLIENT_DIR to the 2021 offline client root)",
        client_dir.display()
    );
    let mut vfs = VirtualFileSystem::new(&client_dir, FindFileMode::PakFirst);
    // TASK-11-06-43: both settings archives are required; fail clearly with path/error.
    for pak_name in ["settings_c.pak", "settings.pak"] {
        let p = client_dir.join("data").join(pak_name);
        let archive = PakArchive::open(&p).unwrap_or_else(|err| {
            panic!(
                "TASK-11-06-43 requires real 2021 client archive {}: {err} \
                 (set JX2_CLIENT_DIR to the 2021 offline client root)",
                p.display()
            )
        });
        vfs.add_package(archive);
    }
    let mut world = WorldState::from_vfs(&vfs).unwrap_or_else(|err| {
        panic!(
            "TASK-11-06-43 WorldState::from_vfs with skills.txt from client root {}: {err}",
            client_dir.display()
        )
    });
    assert!(world.skills.len() > 1000, "loaded real skills.txt");
    assert!(world.skills.is_valid_skill_level(1, 1));
    assert!(!world.skills.is_valid_skill_level(1, 2));

    // Accepted skill 1/level 1 creates kind 14 through the production
    // `ProtocolDispatcher` -> `WorldSyncHandler::handle_packet` path.
    let mut sync = WorldSyncHandler::new();
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(7001, (64, 64), 80, 1, 0, 1, 1, 0),
        0,
    );
    let spawned = world
        .get_by_dw_id(7001)
        .expect("real skill 1 lvl 1 accepted");
    let (accepted_pos, accepted_life, accepted_dir) = {
        let accepted = world.get(spawned).expect("spawned");
        assert_eq!(accepted.kind, NpcKind::Kind14);
        (accepted.mps_pos(), accepted.life_percent, accepted.dir)
    };

    // Rejected skill 1/level 2 creates nothing for a fresh target ID.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(7002, (64, 64), 80, 1, 0, 1, 2, 0),
        1,
    );
    assert!(
        world.get_by_dw_id(7002).is_none(),
        "real skill 1 lvl 2 must be rejected without spawning"
    );

    // A rejected update against the accepted target preserves its state.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(7001, (320, 416), 10, 5, 0, 1, 2, 0),
        2,
    );
    let preserved = world
        .get(spawned)
        .expect("accepted target after rejected update");
    assert_eq!(preserved.kind, NpcKind::Kind14);
    assert_eq!(
        preserved.mps_pos(),
        accepted_pos,
        "rejected 0x7e must preserve position"
    );
    assert_eq!(
        preserved.life_percent, accepted_life,
        "rejected 0x7e must preserve life"
    );
    assert_eq!(
        preserved.dir, accepted_dir,
        "rejected 0x7e must preserve direction"
    );
}

#[test]
fn kind14_packet_identity_reaches_relation() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{
        LinkedEntityRef, NpcTemplateTable, SkillDef, WorldMpsCoord, WorldState, WorldSyncHandler,
    };

    let mut world = WorldState::new(NpcTemplateTable::empty());
    world.skills.insert(SkillDef {
        id: 1,
        skill_type: -1,
        style1: 0,
        route: 0,
        max_level: 1,
        max_expand_level: 1,
    });
    world.skills.insert(SkillDef {
        id: 24,
        skill_type: 1,
        style1: 0,
        route: 0,
        max_level: 5,
        max_expand_level: 5,
    });
    let mut sync = WorldSyncHandler::new();
    let ctx = RelationContext::without_peace();

    sync.handle_packet(
        &mut world,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
        0,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
        1,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1002, 5, 0, 0, 0, [0; 5], 0),
        2,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(3001, 0, 1, 0, 0, [0; 5], 0),
        3,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(3003, 3, 1, 0, 0, [0; 5], 0),
        4,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(4001, 6, 1, 0, 0, [0; 5], 0),
        5,
    );
    sync.handle_packet(
        &mut world,
        &decode_0x40_packet(
            3002,
            (99 << 16) | 1,
            (96, 128),
            100,
            2,
            state_raw_with_owner(1001, [0; 4]),
        ),
        6,
    );

    let owner_key = world.get_by_dw_id(1001).expect("owner 1001");
    let camp0_player_key = world.get_by_dw_id(1002).expect("camp 0 player 1002");
    let monster0_key = world.get_by_dw_id(3001).expect("monster0 3001");
    let monster3_key = world.get_by_dw_id(3003).expect("monster3 3003");
    let dialoger_key = world.get_by_dw_id(4001).expect("dialoger 4001");
    let linked4_key = world.get_by_dw_id(3002).expect("kind4 3002");

    // 1. Rejected skill prerequisites cannot spawn or fabricate owner relation.
    let stats_before = sync.stats;
    for bad in [
        decode_0x7e_packet(5000, (128, 192), 80, 3, 1001, 0, 1, 0),
        decode_0x7e_packet(5000, (128, 192), 80, 3, 1001, 1, 0, 0),
        decode_0x7e_packet(5000, (128, 192), 80, 3, 1001, 1, 2, 0),
        decode_0x7e_packet(5000, (128, 192), 80, 3, 1001, 9999, 1, 0),
    ] {
        sync.handle_packet(&mut world, &bad, 7);
        assert!(world.get_by_dw_id(5000).is_none());
    }
    assert_eq!(sync.stats.spawned, stats_before.spawned);
    assert_eq!(sync.stats.updated, stats_before.updated);

    // 2. Accepted 0x7e creates kind 14 with authoritative owner link.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(5001, (160, 224), 75, 11, 1001, 1, 1, 0),
        8,
    );
    let k14_key = world.get_by_dw_id(5001).expect("kind14 5001 spawned");
    let k14 = world.get(k14_key).expect("kind14 entity");
    assert_eq!(k14.kind, NpcKind::Kind14);
    assert_eq!(k14.life_percent, 75);
    assert_eq!(k14.dir, 11);
    assert_eq!(k14.mps_pos(), WorldMpsCoord::new_2d(160, 224));
    assert_eq!(
        k14.linked,
        LinkedEntityRef {
            dw_id: 1001,
            key: Some(owner_key),
        }
    );
    assert_eq!(
        world.evaluate_relation(Some(k14_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );
    assert_eq!(
        world.evaluate_relation(Some(k14_key), Some(camp0_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x4))
    );

    // 3. Zero/missing owner & rejected update on existing kind-14 stay conservative;
    //    accepted known-entity update reaches the authoritative link.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(5002, (192, 224), 90, 5, 0, 24, 1, 0),
        9,
    );
    let k14_update_key = world.get_by_dw_id(5002).expect("kind14 5002 spawned");
    assert!(matches!(
        world.evaluate_relation(Some(k14_update_key), Some(owner_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    // Rejected gate on known 5002 must leave position and linked untouched.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(5002, (320, 320), 10, 1, 1001, 1, 0, 0),
        10,
    );
    let k14_update = world.get(k14_update_key).expect("k14_update");
    assert_eq!(k14_update.mps_pos(), WorldMpsCoord::new_2d(192, 224));
    assert_eq!(
        k14_update.linked,
        LinkedEntityRef {
            dw_id: 0,
            key: None
        }
    );

    // Accepted known-entity update reaches the same authoritative owner link.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(5002, (224, 256), 65, 9, 1001, 24, 5, 0),
        11,
    );
    let k14_update = world.get(k14_update_key).expect("k14_update post");
    assert_eq!(k14_update.kind, NpcKind::Kind14);
    assert_eq!(k14_update.life_percent, 65);
    assert_eq!(k14_update.dir, 9);
    assert_eq!(k14_update.mps_pos(), WorldMpsCoord::new_2d(224, 256));
    assert_eq!(
        k14_update.linked,
        LinkedEntityRef {
            dw_id: 1001,
            key: Some(owner_key),
        }
    );
    assert_eq!(
        world.evaluate_relation(Some(k14_update_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x80000))
    );

    // Missing owner stays conservative and does NOT late-bind when 9999 spawns later.
    sync.handle_packet(
        &mut world,
        &decode_0x7e_packet(5003, (256, 256), 100, 0, 9999, 1, 1, 0),
        12,
    );
    let missing_owner_k14 = world.get_by_dw_id(5003).expect("5003 spawned");
    assert!(matches!(
        world.evaluate_relation(Some(missing_owner_k14), Some(owner_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(9999, 5, 1, 0, 0, [0; 5], 0),
        13,
    );
    let late_owner_key = world.get_by_dw_id(9999).expect("9999 spawned");
    assert_eq!(
        world.get(missing_owner_k14).expect("5003").linked,
        LinkedEntityRef {
            dw_id: 9999,
            key: None
        }
    );
    assert!(matches!(
        world.evaluate_relation(Some(missing_owner_k14), Some(late_owner_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));

    // 4. Target kind-14 exits independently of viewer substitution; earlier gates keep priority.
    assert_eq!(
        world.evaluate_relation(Some(monster0_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1))
    );
    assert_eq!(
        world.evaluate_relation(Some(monster3_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1))
    );
    assert_eq!(
        world.evaluate_relation(Some(owner_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40000))
    );
    assert_eq!(
        world.evaluate_relation(Some(camp0_player_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40000))
    );
    // Viewer substitution (kind 4 -> Player 1001) still reaches target kind 14 exit 0x40000.
    assert_eq!(
        world.evaluate_relation(Some(linked4_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40000))
    );
    // Earlier doing 5/6 and kind-6 gates retain priority.
    assert_eq!(
        world.evaluate_relation(Some(dialoger_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40))
    );
    assert_eq!(
        world.evaluate_relation(Some(k14_key), Some(dialoger_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40))
    );
    world.get_mut(k14_key).expect("k14 mut").doing = NpcDoing::Death;
    assert_eq!(
        world.evaluate_relation(Some(k14_key), Some(owner_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1))
    );
    assert_eq!(
        world.evaluate_relation(Some(owner_key), Some(k14_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x40000))
    );
    world.get_mut(k14_key).expect("k14 mut").doing = NpcDoing::Stand;

    // 5. Post-substitution owner doing 5/6 reaches post-substitution gate (0x1).
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Death;
    assert_eq!(
        world.evaluate_relation(Some(k14_key), Some(camp0_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1))
    );
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Corpse;
    assert_eq!(
        world.evaluate_relation(Some(k14_key), Some(camp0_player_key), &ctx),
        RelationOutcome::Raw(RelationRaw(0x1))
    );
    world.get_mut(owner_key).expect("owner mut").doing = NpcDoing::Stand;

    // 6. Removed & reused owner dw_id stays conservative across generation change.
    sync.handle_packet(
        &mut world,
        &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1001 }),
        14,
    );
    sync.handle_packet(
        &mut world,
        &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
        15,
    );
    let replacement_key = world.get_by_dw_id(1001).expect("replacement 1001");
    assert_ne!(replacement_key, owner_key);
    assert!(matches!(
        world.evaluate_relation(Some(k14_key), Some(replacement_key), &ctx),
        RelationOutcome::ConservativeUnknown { .. }
    ));
}

/// TASK-11-06-41: accepted `0x7e` refreshes known kind-7/13 `master`.
///
/// Canonical branch `VA 0x004e5722..0x004e5726` preserves known kind and enters
/// the shared identity writes (`VA 0x004e58fb..0x004e5955`); kind-7/13 viewers
/// and kind-7 targets consume `master` (`VA 0x00493604..0x0049381c`). Every
/// entity below is created through packet handlers; no reference field is
/// assigned manually. The minimal skill table is freshly parsed per setup;
/// real-asset enforcement stays with Task 42.
#[test]
fn known_kind7_kind13_med_sync_refreshes_master() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{
        LinkedEntityRef, NpcTemplateTable, SkillTable, WorldMpsCoord, WorldState, WorldSyncHandler,
    };

    fn setup_base(
        kind_raw: u8,
    ) -> (
        WorldState,
        WorldSyncHandler,
        RelationContext,
        EntityKey,
        EntityKey,
        EntityKey,
    ) {
        let mut world = WorldState::new(NpcTemplateTable::empty());
        let table = SkillTable::parse(b"ID\tType\tMaxLevel\n1\t-1\t1\n");
        assert!(table.is_valid_skill_level(1, 1));
        assert!(!table.is_valid_skill_level(1, 0));
        assert!(!table.is_valid_skill_level(1, 2));
        world.skills = table;
        let mut sync = WorldSyncHandler::new();
        let ctx = RelationContext::without_peace();

        sync.handle_packet(
            &mut world,
            &ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 1,
                region_id: 0,
                weather: 0,
                reserved: [0; 4],
            }),
            0,
        );
        // Old owner 1001 (camp 0), new owner 1002 (camp 1); both live before update.
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 5, 0, 0, 0, [0; 5], 0),
            1,
        );
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1002, 5, 1, 0, 0, [0; 5], 0),
            2,
        );
        // Kind-7 carries distinct master/linked identities on `0x24`; kind-13 only
        // carries master. Both start owned by 1001 with an empty linked slot.
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(2001, kind_raw, 1, 0, 0, [0; 5], 1001),
            3,
        );

        let old_key = world.get_by_dw_id(1001).expect("old owner 1001");
        let new_key = world.get_by_dw_id(1002).expect("new owner 1002");
        let ent_key = world.get_by_dw_id(2001).expect("entity 2001");
        let expected_kind = if kind_raw == 7 {
            NpcKind::Pet
        } else {
            NpcKind::Kind13
        };
        assert_eq!(world.get(ent_key).expect("entity").kind, expected_kind);
        assert_eq!(
            world.evaluate_relation(Some(ent_key), Some(old_key), &ctx),
            RelationOutcome::Raw(RelationRaw(0x80000)),
            "kind {kind_raw} initial viewer -> old owner must be raw 0x80000"
        );
        (world, sync, ctx, old_key, new_key, ent_key)
    }

    for kind_raw in [7u8, 13u8] {
        // Row 1: accepted re-owner refreshes kind, identity, position, life, dir.
        {
            let (mut world, mut sync, ctx, old_key, new_key, ent_key) = setup_base(kind_raw);
            sync.handle_packet(
                &mut world,
                &decode_0x7e_packet(2001, (160, 224), 75, 11, 1002, 1, 1, 0),
                4,
            );
            let expected_kind = if kind_raw == 7 {
                NpcKind::Pet
            } else {
                NpcKind::Kind13
            };
            let ent = world.get(ent_key).expect("entity after accepted 0x7e");
            assert_eq!(ent.kind, expected_kind);
            assert_eq!(ent.life_percent, 75);
            assert_eq!(ent.dir, 11);
            assert_eq!(ent.mps_pos(), WorldMpsCoord::new_2d(160, 224));
            assert_eq!(
                ent.linked,
                LinkedEntityRef {
                    dw_id: 1002,
                    key: Some(new_key),
                }
            );
            assert_eq!(
                ent.master,
                LinkedEntityRef {
                    dw_id: 1002,
                    key: Some(new_key),
                },
                "kind {kind_raw} accepted 0x7e must refresh master alongside linked"
            );
            assert_eq!(
                world.evaluate_relation(Some(ent_key), Some(new_key), &ctx),
                RelationOutcome::Raw(RelationRaw(0x80000))
            );
            assert_eq!(
                world.evaluate_relation(Some(ent_key), Some(old_key), &ctx),
                RelationOutcome::Raw(RelationRaw(0x4)),
                "kind {kind_raw} viewer substitutes to camp-1 owner vs camp-0 target"
            );
            if kind_raw == 7 {
                assert_eq!(
                    world.evaluate_relation(Some(new_key), Some(ent_key), &ctx),
                    RelationOutcome::Raw(RelationRaw(0x20000)),
                    "new Player -> re-owned Pet target must be raw 0x20000"
                );
                assert_eq!(
                    world.evaluate_relation(Some(old_key), Some(ent_key), &ctx),
                    RelationOutcome::Raw(RelationRaw(0x1)),
                    "old Player -> re-owned Pet target must be raw 0x1"
                );
            }
        }

        // Row 2: rejected skill levels change nothing.
        for rejected_level in [0u8, 2u8] {
            let (mut world, mut sync, ctx, old_key, _new_key, ent_key) = setup_base(kind_raw);
            let before = world.get(ent_key).expect("entity").clone();
            sync.handle_packet(
                &mut world,
                &decode_0x7e_packet(2001, (320, 320), 10, 1, 1002, 1, rejected_level, 0),
                4,
            );
            let after = world.get(ent_key).expect("entity after rejected 0x7e");
            assert_eq!(after.kind, before.kind);
            assert_eq!(after.mps_pos(), before.mps_pos());
            assert_eq!(after.life_percent, before.life_percent);
            assert_eq!(after.dir, before.dir);
            assert_eq!(after.master, before.master);
            assert_eq!(after.linked, before.linked);
            assert_eq!(
                world.evaluate_relation(Some(ent_key), Some(old_key), &ctx),
                RelationOutcome::Raw(RelationRaw(0x80000)),
                "kind {kind_raw} rejected level {rejected_level} must keep old owner"
            );
        }

        // Row 3: accepted zero related ID clears ownership.
        {
            let (mut world, mut sync, ctx, old_key, _new_key, ent_key) = setup_base(kind_raw);
            sync.handle_packet(
                &mut world,
                &decode_0x7e_packet(2001, (160, 224), 75, 11, 0, 1, 1, 0),
                4,
            );
            let ent = world.get(ent_key).expect("entity after zero 0x7e");
            assert_eq!(
                ent.master,
                LinkedEntityRef {
                    dw_id: 0,
                    key: None
                }
            );
            assert_eq!(
                ent.linked,
                LinkedEntityRef {
                    dw_id: 0,
                    key: None
                }
            );
            assert!(
                matches!(
                    world.evaluate_relation(Some(ent_key), Some(old_key), &ctx),
                    RelationOutcome::ConservativeUnknown { .. }
                ),
                "kind {kind_raw} zero owner must clear the old direct relation"
            );
        }

        // Row 4: missing owner stays conservative; late arrival does not bind.
        {
            let (mut world, mut sync, ctx, old_key, _new_key, ent_key) = setup_base(kind_raw);
            sync.handle_packet(
                &mut world,
                &decode_0x7e_packet(2001, (160, 224), 75, 11, 9999, 1, 1, 0),
                4,
            );
            assert_eq!(
                world.get(ent_key).expect("entity").master,
                LinkedEntityRef {
                    dw_id: 9999,
                    key: None
                }
            );
            assert_eq!(
                world.get(ent_key).expect("entity").linked,
                LinkedEntityRef {
                    dw_id: 9999,
                    key: None
                }
            );
            // 9999 arrives as a Player that does NOT list 2001: no back-patch.
            sync.handle_packet(
                &mut world,
                &npc_normal_packet(9999, 5, 1, 0, 0, [0; 5], 0),
                5,
            );
            let late_key = world.get_by_dw_id(9999).expect("late owner 9999");
            assert_eq!(
                world.get(ent_key).expect("entity").master,
                LinkedEntityRef {
                    dw_id: 9999,
                    key: None
                },
                "kind {kind_raw} owner arrival alone must not bind master"
            );
            assert!(matches!(
                world.evaluate_relation(Some(ent_key), Some(old_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ));
            assert!(matches!(
                world.evaluate_relation(Some(ent_key), Some(late_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ));
        }

        // Rows 5-6: removed/reused owner stays stale until an accepted refresh.
        {
            let (mut world, mut sync, ctx, old_key, _new_key, ent_key) = setup_base(kind_raw);
            sync.handle_packet(
                &mut world,
                &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1001 }),
                4,
            );
            sync.handle_packet(
                &mut world,
                &npc_normal_packet(1001, 5, 1, 0, 0, [0; 5], 0),
                5,
            );
            let replacement_key = world.get_by_dw_id(1001).expect("replacement 1001");
            assert_ne!(replacement_key, old_key);
            assert!(matches!(
                world.evaluate_relation(Some(ent_key), Some(replacement_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ));
            // Rejected dependent packet must not capture the replacement.
            sync.handle_packet(
                &mut world,
                &decode_0x7e_packet(2001, (320, 320), 10, 1, 1001, 1, 0, 0),
                6,
            );
            assert!(matches!(
                world.evaluate_relation(Some(ent_key), Some(replacement_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ));
            assert_eq!(
                world.get(ent_key).expect("entity").master.key,
                Some(old_key),
                "kind {kind_raw} rejected refresh must preserve the stale generation"
            );
            // Accepted dependent refresh captures the replacement generation.
            sync.handle_packet(
                &mut world,
                &decode_0x7e_packet(2001, (160, 224), 75, 11, 1001, 1, 1, 0),
                7,
            );
            assert_eq!(
                world.get(ent_key).expect("entity").master,
                LinkedEntityRef {
                    dw_id: 1001,
                    key: Some(replacement_key),
                }
            );
            assert_eq!(
                world.get(ent_key).expect("entity").linked,
                LinkedEntityRef {
                    dw_id: 1001,
                    key: Some(replacement_key),
                }
            );
            assert_eq!(
                world.evaluate_relation(Some(ent_key), Some(replacement_key), &ctx),
                RelationOutcome::Raw(RelationRaw(0x80000))
            );
        }
    }
}

/// TASK-11-06-40: the `0x24` owner-list back-patch is Player-only.
///
/// Canonical gate `VA 0x004e3841..0x004e3848` (kind != 5 skips
/// `VA 0x004e3a35..0x004e3aa9`). Every identity below is created through
/// `0x24` packet handlers; no reference field is assigned manually.
#[test]
fn relation_owner_backpatch_requires_player_kind() {
    use jx2_protocol::dispatcher::ServerPacket;
    use jx2_protocol::npc::{S2cNpcRemoveSync, S2cSyncWorld};
    use jx2_world::{LinkedEntityRef, NpcTemplateTable, WorldState, WorldSyncHandler};

    fn setup_missing_master(
        dependent_master: u32,
    ) -> (
        WorldState,
        WorldSyncHandler,
        RelationContext,
        EntityKey,
        EntityKey,
    ) {
        let mut world = WorldState::new(NpcTemplateTable::empty());
        let mut sync = WorldSyncHandler::new();
        let ctx = RelationContext::without_peace();
        sync.handle_packet(
            &mut world,
            &ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 1,
                region_id: 0,
                weather: 0,
                reserved: [0; 4],
            }),
            0,
        );
        // Kind-13 dependent with a missing master, plus an unrelated kind-13 target.
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(2002, 13, 1, 0, 0, [0; 5], dependent_master),
            1,
        );
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1002, 13, 1, 0, 0, [0; 5], 0),
            2,
        );
        let dep_key = world.get_by_dw_id(2002).expect("dependent 2002");
        let target_key = world.get_by_dw_id(1002).expect("target 1002");
        assert_eq!(
            world.get(dep_key).expect("dependent").master,
            LinkedEntityRef {
                dw_id: dependent_master,
                key: None,
            }
        );
        assert!(
            matches!(
                world.evaluate_relation(Some(dep_key), Some(target_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ),
            "missing-master dependent -> kind-13 target must start conservative"
        );
        (world, sync, ctx, dep_key, target_key)
    }

    // Row 1: kind-0 owner listing the dependent must not repair it.
    {
        let (mut world, mut sync, ctx, dep_key, target_key) = setup_missing_master(1001);
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 0, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
            3,
        );
        let owner_key = world.get_by_dw_id(1001).expect("kind-0 owner 1001");
        assert_eq!(
            world.get(owner_key).expect("owner").kind,
            NpcKind::from_raw(0)
        );
        assert_eq!(
            world.get(dep_key).expect("dependent").master,
            LinkedEntityRef {
                dw_id: 1001,
                key: None,
            },
            "kind-0 owner list must not back-patch the dependent master key"
        );
        assert!(
            matches!(
                world.evaluate_relation(Some(dep_key), Some(target_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ),
            "kind-0 back-patch must stay conservative instead of raw 0x8"
        );
    }

    // Row 2: kinds 7, 13, and 14 listing the dependent must not repair it,
    // while each packet's own entity still spawns with its own kind.
    for kind_raw in [7u8, 13u8, 14u8] {
        let (mut world, mut sync, ctx, dep_key, target_key) = setup_missing_master(1001);
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, kind_raw, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
            3,
        );
        let owner_key = world.get_by_dw_id(1001).expect("owner 1001");
        assert_eq!(
            world.get(owner_key).expect("owner").kind,
            NpcKind::from_raw(i32::from(kind_raw)),
            "kind {kind_raw} owner packet must still apply its own kind"
        );
        assert_eq!(
            world.get(dep_key).expect("dependent").master,
            LinkedEntityRef {
                dw_id: 1001,
                key: None,
            },
            "kind {kind_raw} owner list must not back-patch the dependent master key"
        );
        assert!(
            matches!(
                world.evaluate_relation(Some(dep_key), Some(target_key), &ctx),
                RelationOutcome::ConservativeUnknown { .. }
            ),
            "kind {kind_raw} back-patch must stay conservative"
        );
    }

    // Row 3: Player owner listing the dependent repairs it to raw 0x80000.
    {
        let (mut world, mut sync, ctx, dep_key, _target_key) = setup_missing_master(1001);
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
            3,
        );
        let owner_key = world.get_by_dw_id(1001).expect("player owner 1001");
        assert_eq!(
            world.get(dep_key).expect("dependent").master,
            LinkedEntityRef {
                dw_id: 1001,
                key: Some(owner_key),
            }
        );
        assert_eq!(
            world.evaluate_relation(Some(dep_key), Some(owner_key), &ctx),
            RelationOutcome::Raw(RelationRaw(0x80000)),
            "Player owner list must repair dependent -> owner to raw 0x80000"
        );
    }

    // Row 4a: a leading zero terminates the owner list, so no repair occurs.
    {
        let (mut world, mut sync, ctx, dep_key, target_key) = setup_missing_master(1001);
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 5, 1, 0, 0, [0, 2002, 0, 0, 0], 0),
            3,
        );
        world.get_by_dw_id(1001).expect("player owner 1001");
        assert_eq!(
            world.get(dep_key).expect("dependent").master,
            LinkedEntityRef {
                dw_id: 1001,
                key: None,
            },
            "zero-terminated owner list must not repair a later entry"
        );
        assert!(matches!(
            world.evaluate_relation(Some(dep_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ));
    }

    // Row 4b: a dependent naming another master is not repaired by this owner.
    {
        let (mut world, mut sync, ctx, dep_key, target_key) = setup_missing_master(9999);
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
            3,
        );
        world.get_by_dw_id(1001).expect("player owner 1001");
        assert_eq!(
            world.get(dep_key).expect("dependent").master,
            LinkedEntityRef {
                dw_id: 9999,
                key: None,
            },
            "owner 1001 must not repair a dependent owned by 9999"
        );
        assert!(matches!(
            world.evaluate_relation(Some(dep_key), Some(target_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ));
    }

    // Row 5: removed/reused Player owner re-listing the dependent stays stale.
    {
        let (mut world, mut sync, ctx, dep_key, _target_key) = setup_missing_master(1001);
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
            3,
        );
        let owner_key = world.get_by_dw_id(1001).expect("player owner 1001");
        assert_eq!(
            world.evaluate_relation(Some(dep_key), Some(owner_key), &ctx),
            RelationOutcome::Raw(RelationRaw(0x80000))
        );
        sync.handle_packet(
            &mut world,
            &ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 1001 }),
            4,
        );
        sync.handle_packet(
            &mut world,
            &npc_normal_packet(1001, 5, 1, 0, 0, [2002, 0, 0, 0, 0], 0),
            5,
        );
        let replacement_key = world.get_by_dw_id(1001).expect("replacement 1001");
        assert_ne!(replacement_key, owner_key);
        assert_eq!(
            world.get(dep_key).expect("dependent").master.key,
            Some(owner_key),
            "reused owner list must preserve the stale generation"
        );
        assert!(matches!(
            world.evaluate_relation(Some(dep_key), Some(replacement_key), &ctx),
            RelationOutcome::ConservativeUnknown { .. }
        ));
    }
}

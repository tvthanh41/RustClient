use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcSecondarySync, S2cSyncWorld,
};
use jx2_protocol::{ProtocolDispatcher, S2cCombatFeedback, ServerPacket};
use jx2_render::coords::RegionCoord;
use jx2_render::IsometricCamera;
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::WorldSimulation;

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

const TARGET_ID: u32 = 0x2001;

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_feedback_render_{prefix}_{}_{}",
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

fn npc_0x24(id: u32, mps: (i32, i32), life_percent: u8) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
        position: PackedNpcPosition {
            mps_x: mps.0 as u32,
            mps_y: mps.1 as u32,
            life_percent,
            dir: 0,
            flag_bit30: false,
        },
        npc_setting_idx: 1,
        kind: 5,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_byte: 0,
        camp: 1,
        name: "TargetNpc".to_string(),
        ..Default::default()
    }))
}

fn feedback_packet(opcode: u8, target_dw_id: u32, amount: i32, raw_kind: u8) -> ServerPacket {
    ServerPacket::CombatFeedback(S2cCombatFeedback {
        opcode,
        target_dw_id,
        amount,
        raw_kind,
    })
}

fn secondary_sync_packet(id: u32, cmd_state: u8, param1: i32, flag: u8) -> ServerPacket {
    ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
        id,
        cmd_state,
        param1,
        param2: 0,
        param3: 0,
        flag,
    })
}

#[test]
fn overhead_feedback_uses_ring_lifetime_and_preserves_hp() {
    let dir = TempVfsDir::new("ring_lifetime");
    write_test_world_files(&dir);

    let vfs = VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst);
    let mut sim = WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation::new must succeed");

    let center = RegionCoord::new(0, 0);
    let mps = (100, 100);
    assert!(feed_packet(&mut sim, &sync_world_packet(1, center)));
    assert!(feed_packet(&mut sim, &npc_0x24(TARGET_ID, mps, 100)));

    let camera = IsometricCamera::with_focus(mps.0, mps.1, 1280, 720);
    let target_key = sim
        .world
        .get_by_dw_id(TARGET_ID)
        .expect("target entity must exist");

    // 1. Invalid entity or non-positive amount yields 0 overlays and leaves entity_flags/life_percent untouched.
    assert!(feed_packet(
        &mut sim,
        &feedback_packet(S2cCombatFeedback::HIT_OPCODE, 0xDEAD_BEEF, 250, 0),
    ));
    assert!(feed_packet(
        &mut sim,
        &feedback_packet(S2cCombatFeedback::HIT_OPCODE, TARGET_ID, 0, 0),
    ));
    assert!(feed_packet(
        &mut sim,
        &feedback_packet(S2cCombatFeedback::POPUP_OPCODE, TARGET_ID, -42, 3),
    ));

    let frame_empty = sim.render_snapshot(&camera, 0.0);
    assert!(frame_empty.combat_feedback.is_empty());
    let target = sim.world.get(target_key).unwrap();
    assert_eq!(target.entity_flags & 0x10, 0);
    assert_eq!(target.life_percent, 100);

    // 2. Enqueue kind 0 (0x35, lifetime 8, slot 0 -> +15) and kind 3 (0x36, lifetime 7, slot 1 -> -15).
    assert!(feed_packet(
        &mut sim,
        &feedback_packet(S2cCombatFeedback::HIT_OPCODE, TARGET_ID, 120, 0),
    ));
    assert!(feed_packet(
        &mut sim,
        &feedback_packet(S2cCombatFeedback::POPUP_OPCODE, TARGET_ID, 85, 3),
    ));

    let target = sim.world.get(target_key).unwrap();
    assert_ne!(
        target.entity_flags & 0x10,
        0,
        "0x35 must set entity_flags |= 0x10"
    );
    assert_eq!(
        target.life_percent, 100,
        "feedback must never mutate life_percent"
    );

    let frame_t0 = sim.render_snapshot(&camera, 0.0);
    let frame_t0_repeat = sim.render_snapshot(&camera, 16.0);
    assert_eq!(frame_t0.combat_feedback, frame_t0_repeat.combat_feedback);
    assert_eq!(frame_t0.combat_feedback.len(), 2);

    assert_eq!(frame_t0.combat_feedback[0].entity_dw_id, TARGET_ID);
    assert_eq!(frame_t0.combat_feedback[0].world_mps, mps);
    assert_eq!(frame_t0.combat_feedback[0].horizontal_offset, 15);
    assert_eq!(frame_t0.combat_feedback[0].amount, 120);
    assert_eq!(frame_t0.combat_feedback[0].kind, 0);
    assert_eq!(frame_t0.combat_feedback[0].remaining_ticks, 8);

    assert_eq!(frame_t0.combat_feedback[1].horizontal_offset, -15);
    assert_eq!(frame_t0.combat_feedback[1].amount, 85);
    assert_eq!(frame_t0.combat_feedback[1].kind, 3);
    assert_eq!(frame_t0.combat_feedback[1].remaining_ticks, 7);

    // 3. Step 7 ticks: kind 3 expires at 7 ticks; kind 0 remains with 1 tick.
    sim.step_ticks(7);
    let frame_t7 = sim.render_snapshot(&camera, 0.0);
    assert_eq!(frame_t7.combat_feedback.len(), 1);
    assert_eq!(frame_t7.combat_feedback[0].kind, 0);
    assert_eq!(frame_t7.combat_feedback[0].amount, 120);
    assert_eq!(frame_t7.combat_feedback[0].remaining_ticks, 1);

    // 4. Step 1 more tick (total 8): kind 0 expires at 8 ticks.
    sim.step_ticks(1);
    let frame_t8 = sim.render_snapshot(&camera, 0.0);
    assert!(frame_t8.combat_feedback.is_empty());

    // 5. Push 21 events -> ring wraps at 20, leaving 20 entries with even/odd +15/-15 offsets.
    // Earlier slots were 0 and 1, so next write_idx is 2; 21 pushes fill slots 2..19, 0, 1, then overwrite slot 2.
    for i in 1..=21 {
        let pkt = if i == 21 {
            feedback_packet(S2cCombatFeedback::EXP_OPCODE, TARGET_ID, i, 0xA6)
        } else {
            feedback_packet(S2cCombatFeedback::POPUP_OPCODE, TARGET_ID, i, 1)
        };
        assert!(feed_packet(&mut sim, &pkt));
    }

    let frame_wrapped = sim.render_snapshot(&camera, 0.0);
    assert_eq!(frame_wrapped.combat_feedback.len(), 20);
    assert!(
        !frame_wrapped.combat_feedback.iter().any(|d| d.amount == 1),
        "first event must be overwritten after 21 pushes"
    );

    let exp_desc = frame_wrapped
        .combat_feedback
        .iter()
        .find(|d| d.amount == 21)
        .expect("21st event (0x37) must remain in ring");
    assert_eq!(exp_desc.kind, 5);
    assert_eq!(exp_desc.horizontal_offset, 15);
    assert_eq!(
        exp_desc.aliases,
        vec![
            "(exp)".to_string(),
            "(exp2)".to_string(),
            "(exp1)".to_string(),
        ]
    );

    let odd_desc = frame_wrapped
        .combat_feedback
        .iter()
        .find(|d| d.amount == 2)
        .expect("2nd event must remain in odd slot");
    assert_eq!(odd_desc.horizontal_offset, -15);

    let target = sim.world.get(target_key).unwrap();
    assert_eq!(target.life_percent, 100);
}

#[test]
fn s2c_0x27_cmd_0x0c_enqueues_dodge_and_dy_into_render_frame_without_mutating_doing() {
    let dir = TempVfsDir::new("secondary_0x0c_enqueue");
    write_test_world_files(&dir);

    let vfs = VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst);
    let mut sim = WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation::new must succeed");

    let center = RegionCoord::new(0, 0);
    let mps = (100, 100);
    assert!(feed_packet(&mut sim, &sync_world_packet(1, center)));
    assert!(feed_packet(&mut sim, &npc_0x24(TARGET_ID, mps, 100)));

    let camera = IsometricCamera::with_focus(mps.0, mps.1, 1280, 720);
    let target_key = sim
        .world
        .get_by_dw_id(TARGET_ID)
        .expect("target entity must exist");
    let doing_before = sim.world.get(target_key).unwrap().doing;

    for param1 in [6, 7, 8, 9] {
        assert!(feed_packet(
            &mut sim,
            &secondary_sync_packet(TARGET_ID, 0x0c, param1, 1),
        ));
    }

    assert_eq!(sim.sync.stats.unhandled_subcommands, 0);
    assert_eq!(sim.world.get(target_key).unwrap().doing, doing_before);

    let frame_t0 = sim.render_snapshot(&camera, 0.0);
    assert_eq!(frame_t0.combat_feedback.len(), 4);

    let expected = [
        (6u8, "(redmiss)", 8i32, 15i32),
        (7u8, "(whitemiss)", 8i32, -15i32),
        (8u8, "(reddy)", 7i32, 15i32),
        (9u8, "(whitedy)", 7i32, -15i32),
    ];
    for (desc, (kind, alias, lifetime, offset)) in
        frame_t0.combat_feedback.iter().zip(expected.iter())
    {
        assert_eq!(desc.entity_dw_id, TARGET_ID);
        assert_eq!(desc.amount, 0);
        assert_eq!(desc.kind, *kind);
        assert_eq!(desc.aliases, vec![(*alias).to_string()]);
        assert_eq!(desc.remaining_ticks, *lifetime);
        assert_eq!(desc.horizontal_offset, *offset);
    }

    // Step 7 ticks: kinds 8 and 9 expire at 7 ticks; kinds 6 and 7 remain with 1 tick.
    sim.step_ticks(7);
    let frame_t7 = sim.render_snapshot(&camera, 0.0);
    assert_eq!(frame_t7.combat_feedback.len(), 2);
    assert_eq!(frame_t7.combat_feedback[0].kind, 6);
    assert_eq!(frame_t7.combat_feedback[0].remaining_ticks, 1);
    assert_eq!(frame_t7.combat_feedback[1].kind, 7);
    assert_eq!(frame_t7.combat_feedback[1].remaining_ticks, 1);

    // Step 1 more tick (total 8): kinds 6 and 7 expire.
    sim.step_ticks(1);
    assert!(sim.render_snapshot(&camera, 0.0).combat_feedback.is_empty());
}

#[test]
fn s2c_0x27_cmd_0x0c_respects_local_flag_and_ignores_out_of_range_param1() {
    let dir = TempVfsDir::new("secondary_0x0c_guards");
    write_test_world_files(&dir);

    let vfs = VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst);
    let mut sim = WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation::new must succeed");

    let center = RegionCoord::new(0, 0);
    let mps = (100, 100);
    assert!(feed_packet(&mut sim, &sync_world_packet(1, center)));
    assert!(feed_packet(&mut sim, &npc_0x24(TARGET_ID, mps, 100)));

    let camera = IsometricCamera::with_focus(mps.0, mps.1, 1280, 720);
    let local_key = sim
        .world
        .get_by_dw_id(TARGET_ID)
        .expect("target entity must exist");
    sim.world.local_player = Some(local_key);

    // Unknown entity ID is silently ignored without incrementing unhandled_subcommands.
    assert!(feed_packet(
        &mut sim,
        &secondary_sync_packet(0xDEAD_BEEF, 0x0c, 6, 1),
    ));

    // Out-of-range param1 (5 and 10) on known entity enqueues nothing and does not count as unhandled.
    for invalid_param1 in [5, 10] {
        assert!(feed_packet(
            &mut sim,
            &secondary_sync_packet(TARGET_ID, 0x0c, invalid_param1, 1),
        ));
    }

    // Local player skips flag == 0.
    assert!(feed_packet(
        &mut sim,
        &secondary_sync_packet(TARGET_ID, 0x0c, 6, 0),
    ));

    assert_eq!(sim.sync.stats.unhandled_subcommands, 0);
    assert!(sim.render_snapshot(&camera, 0.0).combat_feedback.is_empty());

    // Local player accepts flag == 1 and enqueues in slot 0 (+15).
    assert!(feed_packet(
        &mut sim,
        &secondary_sync_packet(TARGET_ID, 0x0c, 6, 1),
    ));
    assert_eq!(sim.sync.stats.unhandled_subcommands, 0);

    let frame = sim.render_snapshot(&camera, 0.0);
    assert_eq!(frame.combat_feedback.len(), 1);
    assert_eq!(frame.combat_feedback[0].kind, 6);
    assert_eq!(frame.combat_feedback[0].amount, 0);
    assert_eq!(frame.combat_feedback[0].aliases, vec!["(redmiss)"]);
    assert_eq!(frame.combat_feedback[0].remaining_ticks, 8);
    assert_eq!(frame.combat_feedback[0].horizontal_offset, 15);
}

#[test]
fn render_bridge_attaches_blood_config_and_resolves_stall_and_wuxing() {
    let client_path = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    assert!(
        client_path.exists(),
        "real client folder missing: {}",
        client_path.display()
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["settings_c.pak", "settings.pak"] {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "required pak missing: {}",
            pak_path.display()
        );
        let archive = jx2_vfs::PakArchive::open(&pak_path).expect("open PAK archive");
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);

    let templates = jx2_world::NpcTemplateTable::from_vfs(&vfs).expect("npcs.txt must load");
    let mut world = jx2_world::WorldState::new(templates);
    let center = RegionCoord::new(0, 0);
    world.recenter_region_window(center);

    let dummy_key = world
        .spawn_from_setting_idx(TARGET_ID, 4u32 << 16 | 1, Some((100, 100)))
        .expect("spawn template 4 (Cọc gỗ)");
    assert_eq!(
        world.get(dummy_key).map(|e| e.template_id),
        Some(4),
        "template 4 must be Cọc gỗ"
    );
    let now = world.current_tick;
    {
        let entity = world.get_mut(dummy_key).expect("entity exists");
        entity.figure = 0;
        entity.sex = 1;
        entity.overhead_feedback.push(100, 5, now);
    }

    let mut bridge = jx2_world::WorldRenderBridge::new(Arc::clone(&vfs)).expect("bridge init");
    let camera = IsometricCamera::with_focus(100, 100, 1280, 720);
    let palette = jx2_world::NameColorPalette::default();
    let options = jx2_world::OverheadDisplayOptions::default();
    let frame = bridge.collect_scene(&world, &camera, &palette, &options);

    let exp_desc = frame
        .combat_feedback
        .iter()
        .find(|d| d.kind == 5)
        .expect("kind 5 EXP feedback present in frame");
    let blood_cfg = exp_desc
        .blood_config
        .expect("kind 5 must attach EXP_ADD blood_config");
    assert_eq!(blood_cfg.time, 27);
    assert_eq!(blood_cfg.h_offset, -50);
    assert_eq!(blood_cfg.alpha, 240);

    let entity = world.get(dummy_key).expect("entity exists");
    assert!(
        bridge.resolve_entity_stall_model(entity).is_none(),
        "non-stalling entity with stall_state == 0 must return None"
    );

    {
        let entity_mut = world.get_mut(dummy_key).expect("entity exists");
        entity_mut.stall_state = 2;
    }
    let entity = world.get(dummy_key).expect("entity exists");
    let stall = bridge
        .resolve_entity_stall_model(entity)
        .expect("stall_state == 2 resolves stall model");
    assert_eq!(stall.mesh, r"\image\player\tanwei002.mesh");
    assert_eq!(stall.ani_dir, r"\image\player\MA_STD\");

    let wuxing = bridge
        .resolve_entity_wuxing(&world, entity)
        .expect("template 4 Cọc gỗ resolves wuxing entry");
    assert_eq!(
        wuxing,
        jx2_render::NpcWuxingEntry {
            attack_pct: [0; 5],
            defense_pct: [0; 5],
        }
    );

    assert!(bridge.is_common_npc_anim("空手普通站立"));
    assert!(!bridge.is_common_npc_anim("不存在的动作XYZ"));
}

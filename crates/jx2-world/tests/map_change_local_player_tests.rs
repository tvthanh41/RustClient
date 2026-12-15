use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use jx2_protocol::dispatcher::ServerPacket;
use jx2_protocol::npc::{
    NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, S2cNpcPosMinSync, S2cNpcSecondarySync,
    S2cNpcTagValueSync, S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, S2cItemSessionReset, WireAttackTarget};
use jx2_render::{IsometricCamera, RegionCoord};
use jx2_vfs::{FindFileMode, VirtualFileSystem};
use jx2_world::{
    ActiveCastState, CharacterStatSync, EffectiveDamageSync, NpcCommand, NpcDoing,
    VisualRequestKey, WorldSimulation,
};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

const LOCAL_PLAYER_ID: u32 = 1001;
const ALT_PLAYER_ID: u32 = 2002;
const REMOTE_NPC_ID: u32 = 3001;
const SAME_CELL_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);

struct TempVfsDir {
    root: PathBuf,
}

impl TempVfsDir {
    fn new(prefix: &str) -> Self {
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "jx2_map_change_local_player_{prefix}_{}_{}",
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

fn write_test_vfs(dir: &TempVfsDir) {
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
    dir.write_file(
        "settings/skill/skills.txt",
        concat!(
            "SkillName\tSkillId\tSkillStyle\tWaitTime\tMinTime\tTotalTime\tFrameNum\tIsAura\tSkillCost\tMissileId\n",
            "KimChung\t26\t1\t0\t0\t0\t0\t0\t0\t0\n",
            "TuyDiep\t111\t1\t0\t0\t0\t0\t0\t0\t0\n",
        )
        .as_bytes(),
    );
    dir.write_file(
        "settings/skill/skill_res.txt",
        concat!(
            "ID\tPersistSFX_1\tPersistSFXPos_1\n",
            "26\tshaolin_kim_chung.3e\t1\n",
            "111\temei_tuy_diep_1.3e\t0\n",
        )
        .as_bytes(),
    );
}

fn setup_sim(prefix: &str) -> (TempVfsDir, WorldSimulation, IsometricCamera) {
    let dir = TempVfsDir::new(prefix);
    write_test_vfs(&dir);
    let vfs = Arc::new(VirtualFileSystem::new(&dir.root, FindFileMode::DiskFirst));
    let sim = WorldSimulation::new(vfs).expect("WorldSimulation::new must load synthetic VFS");
    let camera = IsometricCamera::with_focus(SAME_CELL_MPS.0, SAME_CELL_MPS.1, 1280, 720);
    (dir, sim, camera)
}

fn feed(sim: &mut WorldSimulation, packet: &ServerPacket) {
    let mut encoder = ProtocolDispatcher::new();
    let frame = encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly");
    assert!(
        sim.feed_network_frame(&frame),
        "packet must be handled by WorldSimulation: {packet:?}"
    );
}

fn sync_world_pkt(subworld_id: u32, center: RegionCoord) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: center.region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

fn player_0x23_pkt(
    player_id: u32,
    mps: (i32, i32),
    stats: [u16; 5],
    state_flags: u16,
) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 75,
        camp: 2,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 0,
        exp_high: 0,
        stat_15: stats[0],
        stat_17: stats[1],
        stat_19: stats[2],
        stat_1b: stats[3],
        stat_1d: stats[4],
        field_1f: 500,
        life: 450,
        field_27: 300,
        mana: 280,
        field_2f: 0,
        attr_11_raw: 100,
        field_33: 0,
        map_x: mps.0,
        map_y: mps.1,
        state_flags,
        bag_silver: 1000,
        storage_silver: 2000,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: format!("Hero{player_id}"),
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

fn full_equip_and_combat_tags(npc_id: u32) -> ServerPacket {
    ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
        npc_id,
        pairs: vec![
            (0x00, 12),     // body
            (0x01, 11),     // head
            (0x02, 13),     // leg
            (0x03, 14),     // horse (is_riding = true)
            (0x04, 0x402a), // weapon = 42, hand_mode = 1
            (0x05, 15),     // coat_head
            (0x06, 16),     // coat_body
            (0x07, 17),     // coat_leg
            (0x24, 0x0001), // outer_max = 65636
            (0x25, 0x0064),
            (0x26, 0x0000), // outer_min = 420
            (0x27, 420),
            (0x28, 0x0002), // inner_max = 131172
            (0x29, 0x0064),
            (0x2a, 0x0000), // inner_min = 510
            (0x2b, 510),
            (0x34, 110), // effective stats
            (0x35, 120),
            (0x36, 130),
            (0x37, 140),
            (0x38, 150),
            (0x1f, 35),     // attack_speed
            (0x3b, 25),     // fixed_damage
            (0x3c, 9 << 8), // fatal_strike
            (0x3d, (15 << 8) | 12),
            (0x3e, 300), // outer_def_flat
            (0x3f, 250), // inner_def_flat
            (0x42, 40),  // cast_speed
            (0x72, 18),  // element_attack[0]
            (0x73, 22),  // element_defend[0]
            (0x82, 14),  // crit_rate
            (0x89, 19),  // armor_pierce
            (0x8a, 11),  // dmg_negation
        ],
    })
}

fn remote_npc_0x24_pkt(id: u32, mps: (i32, i32)) -> ServerPacket {
    ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
        id,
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
        name: "RemoteNpc".to_string(),
    }))
}

fn buff_sync_pkt(id: u32, skill_id: u16, add: bool, flag: u8) -> ServerPacket {
    ServerPacket::NpcSecondarySync(S2cNpcSecondarySync {
        id,
        cmd_state: 0x0b,
        param1: i32::from(skill_id) | (10 << 16),
        param2: i32::from(add),
        param3: 0,
        flag,
    })
}

#[test]
fn sync_world_and_duplicate_0x22_preserve_local_state_and_reattach_same_cell_on_0x23() {
    let (_dir, mut sim, camera) = setup_sim("preserve_0x22_0x23");
    let center = RegionCoord::new(3, 3);

    feed(&mut sim, &sync_world_pkt(209, center));
    feed(
        &mut sim,
        &player_0x23_pkt(LOCAL_PLAYER_ID, SAME_CELL_MPS, [10, 12, 14, 16, 18], 0x0001),
    );
    feed(&mut sim, &full_equip_and_combat_tags(LOCAL_PLAYER_ID));
    feed(&mut sim, &remote_npc_0x24_pkt(REMOTE_NPC_ID, SAME_CELL_MPS));
    feed(&mut sim, &buff_sync_pkt(LOCAL_PLAYER_ID, 26, true, 1));
    feed(&mut sim, &buff_sync_pkt(REMOTE_NPC_ID, 111, true, 0));

    let local_key = sim.world.local_player.expect("local player bound");
    assert!(sim.world.select_entity_by_dw_id(REMOTE_NPC_ID));

    let equip_before = sim.world.get(local_key).unwrap().equipment.ids;
    let dmg_before = sim.world.get(local_key).unwrap().effective_damage;
    let combat_before = sim.world.get(local_key).unwrap().stat_sync.combat_attrs;
    let effective_before = sim.world.get(local_key).unwrap().stat_sync.effective;
    let visual_key_before =
        VisualRequestKey::from_entity(sim.world.get(local_key).unwrap(), &sim.world.templates);

    // Populate transient action/movement/cast/overhead state that must reset across 0x22.
    {
        let tick = sim.world.current_tick;
        let entity = sim.world.get_mut(local_key).expect("local entity");
        entity.doing = NpcDoing::Run;
        entity.target_mps = Some((SAME_CELL_MPS.0 + 128, SAME_CELL_MPS.1));
        entity.active_cast = Some(ActiveCastState {
            skill_id: 26,
            skill_level: 10,
            target: WireAttackTarget::EntityId(REMOTE_NPC_ID),
            release_frame: 4,
            total_frames: 12,
            released: false,
            cooldown_delay_ticks: 6,
            cast_seq: 1,
            chain_depth: 0,
        });
        entity.cur_frame = 5;
        entity.total_frames = 12;
        entity.knockback_speed = 7;
        entity.last_attack_target = Some(WireAttackTarget::EntityId(REMOTE_NPC_ID));
        entity.overhead_feedback.push(123, 0, tick);
    }

    let pre_frame = sim.render_snapshot(&camera, 16.0);
    assert!(pre_frame
        .overlays
        .iter()
        .any(|ov| ov.entity_id == LOCAL_PLAYER_ID));

    // Deliver two consecutive S2C 0x22 SyncWorld packets for map 310 at the same region (3, 3).
    feed(&mut sim, &sync_world_pkt(310, center));
    feed(&mut sim, &sync_world_pkt(310, center));

    assert_eq!(sim.world.local_player, Some(local_key));
    assert_eq!(sim.world.entity_count(), 1);
    assert!(sim.world.get_by_dw_id(REMOTE_NPC_ID).is_none());
    assert!(sim.world.selected_entity().is_none());
    assert_eq!(sim.world.skill_effects().len(), 1);
    assert_eq!(
        sim.world.skill_effects()[0].persist_owner,
        Some((LOCAL_PLAYER_ID, 26))
    );

    {
        let local = sim.world.get(local_key).expect("preserved local player");
        assert_eq!(local.region_slot, None);
        assert_eq!(local.doing, NpcDoing::Stand);
        assert_eq!(local.target_mps, None);
        assert_eq!(local.active_cast, None);
        assert_eq!(local.cur_frame, 0);
        assert_eq!(local.total_frames, 0);
        assert_eq!(local.knockback_speed, 0);
        assert_eq!(local.last_attack_target, None);
        assert!(local
            .overhead_feedback
            .active_entries(sim.world.current_tick)
            .is_empty());
        assert_eq!(local.equipment.ids, equip_before);
        assert_eq!(local.effective_damage, dmg_before);
        assert_eq!(local.stat_sync.combat_attrs, combat_before);
        assert_eq!(local.stat_sync.effective, effective_before);
        assert_eq!(
            VisualRequestKey::from_entity(local, &sim.world.templates),
            visual_key_before
        );
    }

    // Stepping ticks during the detached overlapping-region 0x22..0x23 window must not
    // activate or re-link the local player.
    sim.step_ticks(3);
    {
        let local = sim.world.get(local_key).expect("still detached");
        assert_eq!(local.region_slot, None);
        assert_eq!(local.cur_frame, 0);
    }

    // Detached local player must not appear in active-window render bridge or emit stale
    // persistent buff effects during the 0x22..0x23 window.
    let detached_frame = sim.render_snapshot(&camera, 16.0);
    assert!(detached_frame.overlays.is_empty());
    assert!(detached_frame.skill_effects.is_empty());
    assert_eq!(sim.render_bridge.cached_visual_count(), 0);

    // Same-ID S2C 0x23 at the exact same cell re-attaches region_slot without stomping S2C 0x34 stats.
    feed(
        &mut sim,
        &player_0x23_pkt(LOCAL_PLAYER_ID, SAME_CELL_MPS, [20, 22, 24, 26, 28], 0x0009),
    );
    assert_eq!(sim.world.local_player, Some(local_key));
    {
        let local = sim.world.get(local_key).expect("rebound local player");
        assert!(local.region_slot.is_some());
        assert_eq!(local.equipment.ids, equip_before);
        assert_eq!(local.effective_damage, dmg_before);
        assert_eq!(local.stat_sync.combat_attrs, combat_before);
        assert_eq!(local.stat_sync.effective, [110, 120, 130, 140, 150]);
        assert_eq!(local.stat_sync.confirmed_base, [20, 22, 24, 26, 28]);
        assert_eq!(
            VisualRequestKey::from_entity(local, &sim.world.templates),
            visual_key_before
        );
    }
    assert!(sim
        .world
        .active_entities()
        .iter()
        .any(|(k, _)| *k == local_key));

    let rebound_frame = sim.render_snapshot(&camera, 16.0);
    assert!(rebound_frame
        .overlays
        .iter()
        .any(|ov| ov.entity_id == LOCAL_PLAYER_ID));
    assert_eq!(rebound_frame.skill_effects.len(), 1);
    assert_eq!(
        rebound_frame.skill_effects[0].raw_sfx_path,
        b"shaolin_kim_chung.3e"
    );
}

#[test]
fn detached_overlapping_region_ignores_queued_movement_across_ticks() {
    let (_dir, mut sim, _camera) = setup_sim("detached_queued_move");
    let center = RegionCoord::new(3, 3);

    feed(&mut sim, &sync_world_pkt(209, center));
    feed(
        &mut sim,
        &player_0x23_pkt(LOCAL_PLAYER_ID, SAME_CELL_MPS, [10, 12, 14, 16, 18], 0x0001),
    );
    let local_key = sim.world.local_player.expect("local player bound");

    // Transition to a new map whose active window overlaps (3, 3), leaving local detached.
    feed(&mut sim, &sync_world_pkt(310, center));
    assert!(sim
        .world
        .send_command(
            local_key,
            NpcCommand::Run {
                target_mps_x: SAME_CELL_MPS.0 + 256,
                target_mps_y: SAME_CELL_MPS.1,
            },
        )
        .expect("send_command"));

    sim.step_ticks(3);
    let local = sim.world.get(local_key).expect("local entity preserved");
    assert_eq!(local.region_slot, None);
    assert_eq!(local.cur_frame, 0);
    assert_eq!((local.mps_pos().x, local.mps_pos().y), SAME_CELL_MPS);
}

#[test]
fn sync_world_followed_by_0x25_reattaches_same_cell_local_player() {
    let (_dir, mut sim, camera) = setup_sim("reattach_0x22_0x25");
    let center = RegionCoord::new(3, 3);

    feed(&mut sim, &sync_world_pkt(209, center));
    feed(
        &mut sim,
        &player_0x23_pkt(LOCAL_PLAYER_ID, SAME_CELL_MPS, [10, 12, 14, 16, 18], 0x0001),
    );
    feed(&mut sim, &full_equip_and_combat_tags(LOCAL_PLAYER_ID));

    let local_key = sim.world.local_player.expect("local player bound");
    let equip_before = sim.world.get(local_key).unwrap().equipment.ids;
    let dmg_before = sim.world.get(local_key).unwrap().effective_damage;

    feed(&mut sim, &sync_world_pkt(310, center));
    assert_eq!(sim.world.get(local_key).unwrap().region_slot, None);

    feed(
        &mut sim,
        &ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: LOCAL_PLAYER_ID,
            position: PackedNpcPosition {
                mps_x: SAME_CELL_MPS.0 as u32,
                mps_y: SAME_CELL_MPS.1 as u32,
                life_percent: 100,
                dir: 0,
                flag_bit30: true,
            },
            flags1: 0,
            flags2: 0,
        }),
    );

    let local = sim.world.get(local_key).expect("local player re-attached");
    assert!(local.region_slot.is_some());
    assert_eq!(local.equipment.ids, equip_before);
    assert_eq!(local.effective_damage, dmg_before);
    assert_eq!(local.stat_sync.effective, [110, 120, 130, 140, 150]);
    assert!(sim
        .world
        .active_entities()
        .iter()
        .any(|(k, _)| *k == local_key));

    let frame = sim.render_snapshot(&camera, 16.0);
    assert!(frame
        .overlays
        .iter()
        .any(|ov| ov.entity_id == LOCAL_PLAYER_ID));
}

#[test]
fn different_id_0x23_and_item_session_reset_clear_prior_local_state() {
    let (_dir, mut sim, _camera) = setup_sim("reset_boundaries");
    let center = RegionCoord::new(3, 3);

    feed(&mut sim, &sync_world_pkt(209, center));
    feed(
        &mut sim,
        &player_0x23_pkt(LOCAL_PLAYER_ID, SAME_CELL_MPS, [10, 12, 14, 16, 18], 0x0001),
    );
    feed(&mut sim, &full_equip_and_combat_tags(LOCAL_PLAYER_ID));
    let key_1001 = sim.world.local_player.expect("1001 bound");

    // ItemSessionReset clears effective_damage and stat_sync cleanly.
    feed(
        &mut sim,
        &ServerPacket::ItemSessionReset(S2cItemSessionReset { raw_value: 0 }),
    );
    {
        let local = sim.world.get(key_1001).expect("1001 exists");
        assert_eq!(local.effective_damage, EffectiveDamageSync::default());
        assert_eq!(local.stat_sync, CharacterStatSync::default());
    }

    // Same-ID 0x23 seeds effective stats only when effective == [0; 5].
    feed(
        &mut sim,
        &player_0x23_pkt(LOCAL_PLAYER_ID, SAME_CELL_MPS, [15, 16, 17, 18, 19], 0x0001),
    );
    assert_eq!(
        sim.world.get(key_1001).unwrap().stat_sync.effective,
        [15, 16, 17, 18, 19]
    );

    // Once S2C 0x34 sets non-zero effective stats, subsequent 0x23 preserves them.
    feed(&mut sim, &full_equip_and_combat_tags(LOCAL_PLAYER_ID));
    feed(
        &mut sim,
        &player_0x23_pkt(LOCAL_PLAYER_ID, SAME_CELL_MPS, [25, 26, 27, 28, 29], 0x0009),
    );
    assert_eq!(
        sim.world.get(key_1001).unwrap().stat_sync.effective,
        [110, 120, 130, 140, 150]
    );

    // Different-ID 0x23 removes old 1001 entity and spawns fresh 2002 without leaking state.
    feed(
        &mut sim,
        &player_0x23_pkt(ALT_PLAYER_ID, SAME_CELL_MPS, [5, 6, 7, 8, 9], 0x0001),
    );
    assert!(sim.world.get_by_dw_id(LOCAL_PLAYER_ID).is_none());
    assert!(sim.world.get(key_1001).is_none());
    assert_eq!(sim.world.entity_count(), 1);
    let key_2002 = sim.world.local_player.expect("2002 bound");
    assert_ne!(key_2002, key_1001);
    let alt = sim.world.get(key_2002).expect("2002 exists");
    assert_eq!(alt.equipment.ids, Default::default());
    assert_eq!(alt.effective_damage, EffectiveDamageSync::default());
    assert_eq!(alt.stat_sync.effective, [5, 6, 7, 8, 9]);
}

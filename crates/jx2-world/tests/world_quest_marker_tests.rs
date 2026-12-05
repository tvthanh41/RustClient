//! Integration tests for overhead NPC quest markers (`!` SFX 906 / `?` SFX 907)
//! in `jx2-world` (`TASK-16-04-03`).

use std::path::Path;
use std::sync::Arc;

use jx2_protocol::npc::{
    NpcCommandKind, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcCommandSync, S2cNpcNormalSync,
    S2cSyncWorld,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_render::{hash_gbk_path, read_vfs_gbk, Effect3eFile, IsometricCamera, RegionCoord};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    build_overhead, NameplateDescriptor, NpcEffectTable, NpcQuestMarker, QuestMarkerDescriptor,
    WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-16-04-03: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-16-04-03: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-16-04-03: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn deliver_packet(sim: &mut WorldSimulation, pkt: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let frame = dispatcher.encode_s2c(pkt).expect("encode S2C");
    assert!(
        sim.feed_network_frame(&frame),
        "packet {:?} must apply",
        pkt.opcode()
    );
}

fn sync_world_and_local_player(sim: &mut WorldSimulation, subworld_id: u32) {
    deliver_packet(
        sim,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    deliver_packet(
        sim,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 40,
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
            field_1f: 100,
            life: 100,
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 256,
            map_y: 256,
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
        })),
    );
}

fn spawn_npc(sim: &mut WorldSimulation, id: u32, kind: u8, name: &str, mps: (u32, u32)) {
    deliver_packet(
        sim,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id,
            position: PackedNpcPosition {
                mps_x: mps.0,
                mps_y: mps.1,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: (4u32 << 16) | 1,
            kind,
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
        })),
    );
}

#[test]
fn dialoger_npc_accept_marker_projects_sfx_906_above_nameplate() {
    let vfs = real_vfs();

    // Verify shipped 角色特效.txt & image.pak hashes (0x83337704 / 0x1aa1cee3) match NpcQuestMarker.
    assert_eq!(NpcQuestMarker::Accept.sfx_id(), 906);
    assert_eq!(
        NpcQuestMarker::Accept.sfx_path(),
        r"\Image\effect\sfx\其他\接任务状态.3e"
    );
    assert_eq!(NpcQuestMarker::TurnIn.sfx_id(), 907);
    assert_eq!(
        NpcQuestMarker::TurnIn.sfx_path(),
        r"\Image\effect\sfx\其他\完成任务状态.3e"
    );
    assert_eq!(
        hash_gbk_path(NpcQuestMarker::Accept.sfx_path()),
        0x8333_7704
    );
    assert_eq!(
        hash_gbk_path(NpcQuestMarker::TurnIn.sfx_path()),
        0x1aa1_cee3
    );

    let effect_table = NpcEffectTable::from_vfs(&vfs).expect("load 角色特效.txt");
    assert_eq!(
        effect_table.path_for_id(i32::from(NpcQuestMarker::Accept.sfx_id())),
        Some(NpcQuestMarker::Accept.sfx_path())
    );
    assert_eq!(
        effect_table.path_for_id(i32::from(NpcQuestMarker::TurnIn.sfx_id())),
        Some(NpcQuestMarker::TurnIn.sfx_path())
    );

    for marker in [NpcQuestMarker::Accept, NpcQuestMarker::TurnIn] {
        let bytes = read_vfs_gbk(&vfs, marker.sfx_path()).expect("read quest marker .3e");
        let parsed = Effect3eFile::parse(&bytes).expect("parse quest marker .3e");
        assert!(
            !parsed.emitters.is_empty(),
            "quest marker .3e must contain emitters"
        );
    }

    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
    sync_world_and_local_player(&mut sim, 1);
    spawn_npc(&mut sim, 2001, 6, "Dã Tẩu", (320, 320));

    sim.world
        .sync_npc_quest_markers(|name| (name == "Dã Tẩu").then_some(NpcQuestMarker::Accept));

    let npc_key = sim.world.get_by_dw_id(2001).expect("NPC 2001");
    assert_eq!(
        sim.world.get(npc_key).unwrap().quest_marker,
        Some(NpcQuestMarker::Accept)
    );

    let cam = IsometricCamera::with_focus(256, 256, 1024, 768);
    let frame = sim.render_snapshot(&cam, 16.0);
    let overlay: &NameplateDescriptor = frame
        .overlays
        .iter()
        .find(|ov| ov.entity_id == 2001)
        .expect("NPC 2001 overhead descriptor");

    let qm: QuestMarkerDescriptor = overlay.quest_marker.expect("Accept quest marker projected");
    assert_eq!(qm.marker, NpcQuestMarker::Accept);
    assert_eq!(qm.sfx_id, 906);
    assert_eq!(qm.sfx_path, r"\Image\effect\sfx\其他\接任务状态.3e");
    let top_line = overlay.lines.last().expect("NPC primary nameplate line");
    assert!(
        qm.z_offset > top_line.z_offset,
        "quest marker z_offset ({}) must sit above top nameplate line ({})",
        qm.z_offset,
        top_line.z_offset
    );
    assert!(
        qm.screen.y < top_line.screen.y,
        "quest marker screen.y ({}) must render above nameplate ({})",
        qm.screen.y,
        top_line.screen.y
    );
}

#[test]
fn quest_marker_upgrades_accept_to_turn_in_and_clears_on_completion_or_map_change() {
    let vfs = real_vfs();
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new");
    sync_world_and_local_player(&mut sim, 1);
    spawn_npc(&mut sim, 2001, 6, "Dã Tẩu", (320, 320));

    let cam = IsometricCamera::with_focus(256, 256, 1024, 768);

    // Phase 1: Accept (EventType = 0 -> SFX 906).
    sim.world
        .sync_npc_quest_markers(|_| Some(NpcQuestMarker::Accept));
    let frame_accept = sim.render_snapshot(&cam, 16.0);
    let ov_accept = frame_accept
        .overlays
        .iter()
        .find(|ov| ov.entity_id == 2001)
        .expect("NPC 2001 overlay");
    assert_eq!(
        ov_accept.quest_marker.map(|q| (q.marker, q.sfx_id)),
        Some((NpcQuestMarker::Accept, 906))
    );

    // Phase 2: TurnIn (EventType = 1 -> SFX 907) overrides Accept.
    sim.world
        .sync_npc_quest_markers(|_| Some(NpcQuestMarker::TurnIn));
    let frame_turnin = sim.render_snapshot(&cam, 16.0);
    let ov_turnin = frame_turnin
        .overlays
        .iter()
        .find(|ov| ov.entity_id == 2001)
        .expect("NPC 2001 overlay");
    let qm_turnin = ov_turnin.quest_marker.expect("TurnIn quest marker");
    assert_eq!(qm_turnin.marker, NpcQuestMarker::TurnIn);
    assert_eq!(qm_turnin.sfx_id, 907);
    assert_eq!(
        qm_turnin.sfx_path,
        r"\Image\effect\sfx\其他\完成任务状态.3e"
    );

    // Phase 3: Completed quest -> marker cleared immediately.
    sim.world.sync_npc_quest_markers(|_| None);
    let npc_key = sim.world.get_by_dw_id(2001).expect("NPC 2001");
    assert_eq!(sim.world.get(npc_key).unwrap().quest_marker, None);
    let frame_done = sim.render_snapshot(&cam, 16.0);
    let ov_done = frame_done
        .overlays
        .iter()
        .find(|ov| ov.entity_id == 2001)
        .expect("NPC 2001 overlay");
    assert_eq!(ov_done.quest_marker, None);

    // Phase 4: Map change (S2C 0x22 SyncWorld) clears old NPCs and markers immediately.
    sim.world
        .sync_npc_quest_markers(|_| Some(NpcQuestMarker::Accept));
    assert_eq!(
        sim.world.get(npc_key).unwrap().quest_marker,
        Some(NpcQuestMarker::Accept)
    );
    sync_world_and_local_player(&mut sim, 2);
    assert!(sim.world.get_by_dw_id(2001).is_none());
    let frame_new_map = sim.render_snapshot(&cam, 16.0);
    assert!(
        frame_new_map
            .overlays
            .iter()
            .all(|ov| ov.quest_marker.is_none()),
        "new map must not retain markers from prior map"
    );
}

#[test]
fn sync_npc_quest_markers_excludes_dead_player_and_monster_entities() {
    let vfs = real_vfs();
    let mut sim = WorldSimulation::new(vfs).expect("WorldSimulation::new");
    sync_world_and_local_player(&mut sim, 1);

    // Local player (1001, kind 5), remote player (2002, kind 5), monster (2003, kind 4),
    // monster_low (2004, kind 3), live dialoger (2005, kind 6), dead dialoger (2006, kind 6).
    spawn_npc(&mut sim, 2002, 5, "Dã Tẩu", (300, 300));
    spawn_npc(&mut sim, 2003, 4, "Dã Tẩu", (320, 300));
    spawn_npc(&mut sim, 2004, 3, "Dã Tẩu", (340, 300));
    spawn_npc(&mut sim, 2005, 6, "Dã Tẩu", (360, 300));
    spawn_npc(&mut sim, 2006, 6, "Dã Tẩu", (380, 300));

    // Kill dialoger 2006 via S2C 0x26 cmd 8.
    deliver_packet(
        &mut sim,
        &ServerPacket::NpcCommandSync(S2cNpcCommandSync {
            npc_id: 2006,
            cmd_kind: NpcCommandKind::Death,
            param_x: 0,
            param_y: 0,
            param_z: 0,
            extra: 0,
            skill_params: None,
        }),
    );

    sim.world
        .sync_npc_quest_markers(|_| Some(NpcQuestMarker::Accept));

    let cam = IsometricCamera::with_focus(256, 256, 1024, 768);
    let opts = Default::default();

    for excluded_id in [1001, 2002, 2003, 2004, 2006] {
        let key = sim.world.get_by_dw_id(excluded_id).expect("entity exists");
        assert_eq!(
            sim.world.get(key).unwrap().quest_marker,
            None,
            "excluded entity {excluded_id} must not receive quest_marker"
        );
        if let Some(ov) = build_overhead(&sim.world, key, &cam, &sim.palette, &opts) {
            assert_eq!(
                ov.quest_marker, None,
                "excluded entity {excluded_id} must not project quest_marker"
            );
        }
    }

    let live_key = sim.world.get_by_dw_id(2005).expect("live dialoger");
    assert_eq!(
        sim.world.get(live_key).unwrap().quest_marker,
        Some(NpcQuestMarker::Accept)
    );
    let live_ov = build_overhead(&sim.world, live_key, &cam, &sim.palette, &opts)
        .expect("live dialoger overhead");
    assert_eq!(
        live_ov.quest_marker.map(|q| q.marker),
        Some(NpcQuestMarker::Accept)
    );
}

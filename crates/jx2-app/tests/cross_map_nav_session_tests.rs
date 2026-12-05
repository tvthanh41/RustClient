//! `TASK-16-06-02`: End-to-end `GameSession` cross-map navigation tests covering `WayOutTrap`,
//! `WayOutNPC` `0x00506d70` `Say` interception (`1`-based `SelIndexs` -> `0`-based `C2S 0x55/0x01`),
//! mismatch/duplicate/out-of-range fallback to `NpcDialogState`, `WayOutScroll` (`1;5;1`), and
//! cancellation on manual click / combat cast / unexpected map.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::{ActiveNpcDialogView, GameSession};
use jx2_combat::{CastDecision, CastTarget};
use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, EQUIP_SLOT_COUNT, ROOM_BAG};
use jx2_nav::{AutoMoveState, MapRegionRect, ObstacleGrid, WorldPathGraph};
use jx2_protocol::npc::{
    C2sNpcCommandSync, C2sNpcImmedCommandSync, NpcNormalEquipRaw, PackedNpcPosition,
    S2cNpcNormalSync,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNotifyBig, C2sNotifyEnvelope, C2sUseItem, ClientPacket, ItemGridCoord, ProtocolDispatcher,
    S2cItemSync, S2cPlayerShowChat, S2cSyncWorld, ServerPacket,
};
use jx2_quest::QuestActionPoint;
use jx2_render::{IsometricCamera, RegionCoord, WorldMpsCoord};
use jx2_vfs::{hash_file_name, FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LOCAL_PLAYER_ID: u32 = 0x1001;
const WAGONER_NPC_ID: u32 = 0x5001;
const TICK_STEP: Duration = Duration::from_millis(56);
const WAGONER_SCRIPT: &str = r"\script\npc\wagoner.lua";

const FIXTURE_WORLD_PATH_INFO: &str = concat!(
    "SourceMapId\tSourceMapString\tTargetMapId\tTargetMapString\tType\tSourceScriptFile\tScrollType\tNpcName_0\tPosition_0\tSelIndexs_0\n",
    "100\tQuanzhou\t200\tBianjing\t3\t\\script\\trap\\100_to_200.lua\t\t\t10;10\t\n",
    "200\tBianjing\t300\tChengdu\t2\t\\script\\npc\\wagoner.lua\t\tWagoner East\t4;40\t1;2;\n",
    "200\tBianjing\t301\tBadSelMap\t2\t\\script\\npc\\wagoner.lua\t\tWagoner East\t4;40\t5;\n",
    "\t\t400\tXiangyang\t5\t\t1;5;1\t\t\t\n",
);

const FIXTURE_WORLD_PATH_LIMITS: &str = concat!(
    "ScriptFiles\tTargetMapIds\tTargetMapString\tLimit_0\tLimit_1\n",
    "\\script\\npc\\wagoner.lua\t300;301\tChengdu\t14;-1\t99;300\n",
);

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "required pak missing: {}",
            pak_path.display()
        );
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn feed_s2c(session: &mut GameSession, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly: {:?}",
        packet.opcode()
    );
}

fn build_open_grid(bounds: MapRegionRect) -> ObstacleGrid {
    let mut grid = ObstacleGrid::with_bounds(bounds);
    for ry in bounds.top..=bounds.bottom {
        for rx in bounds.left..=bounds.right {
            grid.insert_raw_region(RegionCoord::new(rx, ry), [[0u8; 32]; 16]);
        }
    }
    grid
}

fn enter_map(
    session: &mut GameSession,
    map_id: u32,
    player_mps: (i32, i32),
    level: u8,
    bag_silver: i32,
) {
    feed_s2c(
        session,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: map_id,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    session.sim.world.obstacle_grid = Some(build_open_grid(MapRegionRect::new(0, 0, 2, 2)));
    feed_s2c(
        session,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level,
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
            field_1f: 100,
            life: 100,
            field_27: 100,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: player_mps.0,
            map_y: player_mps.1,
            state_flags: 0x0001,
            bag_silver,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "CrossMapHero".to_owned(),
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

fn spawn_dialog_npc(session: &mut GameSession, id: u32, name: &str, mps: (i32, i32)) {
    feed_s2c(
        session,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id,
            position: PackedNpcPosition {
                mps_x: mps.0 as u32,
                mps_y: mps.1 as u32,
                life_percent: 100,
                dir: 0,
                flag_bit30: false,
            },
            npc_setting_idx: 1,
            kind: 6,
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
            name: name.to_owned(),
        })),
    );
}

fn say_packet(dialog_param: u32, question: &str, options: &[&str]) -> ServerPacket {
    let mut msg = question.to_owned();
    for opt in options {
        msg.push('|');
        msg.push_str(opt);
    }
    ServerPacket::PlayerShowChat(S2cPlayerShowChat {
        msg_type: 1,
        color: dialog_param,
        flag1: 0,
        flag2: options.len() as u8,
        reserved: 0,
        msg,
    })
}

fn setup_session() -> (GameSession, Arc<VirtualFileSystem>, IsometricCamera) {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
    let mut session = GameSession::new(sim);
    let graph = WorldPathGraph::parse(FIXTURE_WORLD_PATH_INFO, Some(FIXTURE_WORLD_PATH_LIMITS))
        .expect("parse fixture WorldPathGraph");
    session.attach_world_path(graph);
    let camera = IsometricCamera::with_focus(128, 128, 1280, 720);
    (session, vfs, camera)
}

#[test]
fn scenario_1_trap_hop_sync_world_resumes_final_destination_astar_walk() {
    let (mut session, _vfs, _camera) = setup_session();
    enter_map(&mut session, 100, (64, 64), 30, 1_000);
    let _ = session.drain_outbound_packets();

    session
        .start_cross_map_auto_move(200, (640, 640))
        .expect("Trap hop 100 -> 200 must start");
    assert!(session.has_active_cross_map_plan());
    assert!(session.auto_move.is_active());
    assert_eq!(
        session
            .auto_move
            .cross_map_plan()
            .unwrap()
            .expected_next_map_id(),
        Some(200)
    );

    let hop0_packets = session.drain_outbound_packets();
    assert!(
        hop0_packets.iter().any(|p| matches!(
            p,
            ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync { .. })
        )),
        "Trap hop must emit A* move command toward src_cell (10, 10)"
    );

    // Server teleports player into destination map 200 via S2C 0x22 + S2C 0x23.
    enter_map(&mut session, 200, (64, 64), 30, 1_000);

    assert!(
        !session.has_active_cross_map_plan(),
        "final map arrival consumes CrossMapPlan"
    );
    assert!(
        session.auto_move.is_active(),
        "final destination A* walk on map 200 must be active"
    );
    let final_packets = session.drain_outbound_packets();
    assert!(
        final_packets.iter().any(|p| matches!(
            p,
            ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync { .. })
        )),
        "arrival on map 200 must emit A* move toward final_dest_mps (640, 640)"
    );

    // Unexpected map transition must cancel an active CrossMapPlan without resuming.
    enter_map(&mut session, 100, (64, 64), 30, 1_000);
    let _ = session.drain_outbound_packets();
    session
        .start_cross_map_auto_move(200, (640, 640))
        .expect("restart Trap hop");
    let _ = session.drain_outbound_packets();

    enter_map(&mut session, 999, (64, 64), 30, 1_000);
    assert!(!session.has_active_cross_map_plan());
    assert!(!session.auto_move.is_active());
    assert!(
        session
            .drain_outbound_packets()
            .iter()
            .all(|p| !matches!(p, ClientPacket::NpcImmedCommandSync(_))),
        "unexpected map transition must cancel CrossMapPlan and emit no resume movement"
    );
}

#[test]
fn scenario_2_wayout_npc_two_step_sel_chain_intercepts_say_and_resumes_after_sync_world() {
    let (mut session, _vfs, camera) = setup_session();
    enter_map(&mut session, 200, (128, 64), 30, 1_000);
    assert!(session.set_run_mode(true));
    // Position_0 = 4;40 -> MPS (128, 1280), distance 1216 >= 1024 MPS so player must approach first.
    spawn_dialog_npc(&mut session, WAGONER_NPC_ID, "Wagoner East", (128, 1280));
    let _ = session.drain_outbound_packets();

    session
        .start_cross_map_auto_move(300, (480, 480))
        .expect("WayOutNPC hop 200 -> 300 must start");
    assert!(session.has_active_cross_map_plan());
    assert!(session.auto_move.is_active());

    let mut now = Instant::now();
    let mut talked = false;
    for _ in 0..80 {
        now += TICK_STEP;
        session.update_simulated(TICK_STEP, now, &camera);
        let pkts = session.drain_outbound_packets();
        if pkts
            .iter()
            .any(|p| *p == ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(WAGONER_NPC_ID)))
        {
            talked = true;
            break;
        }
    }
    assert!(
        talked,
        "approaching within < 1024 MPS of Wagoner East must emit C2sNpcCommandSync::talk"
    );
    assert!(session.has_active_cross_map_plan());

    let expected_param = hash_file_name(WAGONER_SCRIPT);

    // Step 0 of SelIndexs `1;2;` -> 1-based `1` becomes 0-based `0` via C2S 0x55/0x01 without opening KUiMsgSel.
    feed_s2c(
        &mut session,
        &say_packet(
            expected_param,
            "Where would you like to travel?",
            &["Central Plains", "Stay here"],
        ),
    );
    assert_eq!(
        session.npc_dialog_view(),
        None,
        "matching WayOutNPC Say #1 must NOT open KUiMsgSel"
    );
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Big(
            C2sNotifyBig::say_select(0, expected_param)
        ))]
    );

    // Step 1 of SelIndexs `1;2;` -> 1-based `2` becomes 0-based `1` via C2S 0x55/0x01 without opening KUiMsgSel.
    feed_s2c(
        &mut session,
        &say_packet(
            expected_param,
            "Choose a city:",
            &["Bianjing", "Chengdu", "Cancel"],
        ),
    );
    assert_eq!(
        session.npc_dialog_view(),
        None,
        "matching WayOutNPC Say #2 must NOT open KUiMsgSel"
    );
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Big(
            C2sNotifyBig::say_select(1, expected_param)
        ))]
    );

    // Server teleports player to map 300 -> resumes final A* walk to (480, 480).
    enter_map(&mut session, 300, (64, 64), 30, 700);
    assert!(!session.has_active_cross_map_plan());
    assert!(session.auto_move.is_active());
    assert!(
        session
            .drain_outbound_packets()
            .iter()
            .any(|p| matches!(p, ClientPacket::NpcImmedCommandSync(_))),
        "must resume final destination A* walk after S2C 0x22 to map 300"
    );
}

#[test]
fn scenario_3_mismatched_duplicate_or_out_of_range_say_aborts_plan_and_opens_msg_sel() {
    let expected_param = hash_file_name(WAGONER_SCRIPT);

    // 3a: Mismatched dialog_param aborts CrossMapPlan and opens KUiMsgSel.
    {
        let (mut session, _vfs, _camera) = setup_session();
        enter_map(&mut session, 200, (128, 1200), 30, 1_000);
        spawn_dialog_npc(&mut session, WAGONER_NPC_ID, "Wagoner East", (128, 1280));
        let _ = session.drain_outbound_packets();

        session
            .start_cross_map_auto_move(300, (480, 480))
            .expect("WayOutNPC within talk range must arm SelIndexs chain");
        let _ = session.drain_outbound_packets();

        feed_s2c(
            &mut session,
            &say_packet(expected_param ^ 0x1234, "Unexpected NPC", &["Yes", "No"]),
        );
        assert!(
            !session.has_active_cross_map_plan(),
            "mismatched dialog_param must abort CrossMapPlan"
        );
        assert!(
            session.drain_outbound_packets().is_empty(),
            "mismatched Say must emit 0 C2S 0x55/0x01 packets"
        );
        assert!(matches!(
            session.npc_dialog_view(),
            Some(ActiveNpcDialogView::Say { ref question, .. }) if question == "Unexpected NPC"
        ));
    }

    // 3b: Duplicate Say text (0x00506dac) aborts CrossMapPlan and opens KUiMsgSel.
    {
        let (mut session, _vfs, _camera) = setup_session();
        enter_map(&mut session, 200, (128, 1200), 30, 1_000);
        spawn_dialog_npc(&mut session, WAGONER_NPC_ID, "Wagoner East", (128, 1280));
        let _ = session.drain_outbound_packets();

        session
            .start_cross_map_auto_move(300, (480, 480))
            .expect("arm two-step SelIndexs chain");
        let _ = session.drain_outbound_packets();

        let dup_pkt = say_packet(
            expected_param,
            "Repeated prompt",
            &["Central Plains", "Leave"],
        );
        feed_s2c(&mut session, &dup_pkt);
        assert_eq!(session.npc_dialog_view(), None);
        assert_eq!(
            session.drain_outbound_packets(),
            vec![ClientPacket::Notify(C2sNotifyEnvelope::Big(
                C2sNotifyBig::say_select(0, expected_param)
            ))]
        );

        // Identical repeat Say must trigger 0x00506dac guard -> cancel plan and open KUiMsgSel.
        feed_s2c(&mut session, &dup_pkt);
        assert!(
            !session.has_active_cross_map_plan(),
            "duplicate Say text must abort CrossMapPlan"
        );
        assert!(
            session.drain_outbound_packets().is_empty(),
            "duplicate Say must emit 0 C2S 0x55/0x01 packets"
        );
        assert!(matches!(
            session.npc_dialog_view(),
            Some(ActiveNpcDialogView::Say { ref question, .. }) if question == "Repeated prompt"
        ));
    }

    // 3c: Out-of-range 1-based SelIndexs (5 -> 0-based 4 with only 2 options) aborts and opens KUiMsgSel.
    {
        let (mut session, _vfs, _camera) = setup_session();
        enter_map(&mut session, 200, (128, 1200), 30, 1_000);
        spawn_dialog_npc(&mut session, WAGONER_NPC_ID, "Wagoner East", (128, 1280));
        let _ = session.drain_outbound_packets();

        session
            .start_cross_map_auto_move(301, (480, 480))
            .expect("arm out-of-range SelIndexs chain `5;`");
        let _ = session.drain_outbound_packets();

        feed_s2c(
            &mut session,
            &say_packet(expected_param, "Short menu", &["Only A", "Only B"]),
        );
        assert!(
            !session.has_active_cross_map_plan(),
            "out-of-range SelIndexs must abort CrossMapPlan"
        );
        assert!(
            session.drain_outbound_packets().is_empty(),
            "out-of-range Say must emit 0 C2S 0x55/0x01 packets"
        );
        assert!(matches!(
            session.npc_dialog_view(),
            Some(ActiveNpcDialogView::Say { ref question, .. }) if question == "Short menu"
        ));
    }
}

#[test]
fn scenario_4_wayout_scroll_uses_bag_scroll_item_1_5_1() {
    let (mut session, vfs, _camera) = setup_session();
    let slots: Vec<EquipmentSlot> = (0..EQUIP_SLOT_COUNT as u8)
        .map(EquipmentSlot::new)
        .collect();
    session
        .configure_items(&vfs, &default_profile_rooms(), &slots)
        .expect("configure_items");
    enter_map(&mut session, 100, (64, 64), 30, 0);
    let _ = session.drain_outbound_packets();

    // Without scroll (1;5;1) in ROOM_BAG, route to 400 is ineligible.
    assert!(session.start_cross_map_auto_move(400, (512, 512)).is_err());
    assert!(session.drain_outbound_packets().is_empty());

    // Place scroll item (genre=1, detail=5, particular=1) in ROOM_BAG at (2, 1).
    let scroll_key = ItemKey {
        genre: 1,
        detail: 5,
        particular: 1,
    };
    let mut scroll_pkt = S2cItemSync::new(
        7001,
        scroll_key.genre,
        scroll_key.detail,
        scroll_key.particular,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, 2, 1),
    );
    scroll_pkt.max_durability = 10;
    scroll_pkt.cur_durability = 3;
    feed_s2c(&mut session, &ServerPacket::ItemSync(Box::new(scroll_pkt)));
    let _ = session.drain_outbound_packets();

    session
        .start_cross_map_auto_move(400, (512, 512))
        .expect("WayOutScroll hop with (1;5;1) in ROOM_BAG must start");
    assert!(session.has_active_cross_map_plan());
    assert_eq!(
        session.drain_outbound_packets(),
        vec![ClientPacket::UseItem(
            C2sUseItem::new(ROOM_BAG, 2, 1).unwrap()
        )]
    );

    // Server teleports player to map 400 -> resumes final A* walk to (512, 512).
    enter_map(&mut session, 400, (64, 64), 30, 0);
    assert!(!session.has_active_cross_map_plan());
    assert!(session.auto_move.is_active());
    assert!(session
        .drain_outbound_packets()
        .iter()
        .any(|p| matches!(p, ClientPacket::NpcImmedCommandSync(_))));
}

#[test]
fn scenario_5_manual_click_and_combat_cast_cancel_cross_map_plan_and_say_chain() {
    let expected_param = hash_file_name(WAGONER_SCRIPT);

    // 5a: Manual ground click cancels both active CrossMapPlan and armed WayOutNPC Say chain.
    {
        let (mut session, _vfs, camera) = setup_session();
        enter_map(&mut session, 200, (128, 1200), 30, 1_000);
        spawn_dialog_npc(&mut session, WAGONER_NPC_ID, "Wagoner East", (128, 1280));
        let _ = session.drain_outbound_packets();

        session
            .start_cross_map_auto_move(300, (480, 480))
            .expect("arm WayOutNPC Say chain");
        assert!(session.has_active_cross_map_plan());
        let _ = session.drain_outbound_packets();

        let click_cam = IsometricCamera::with_focus(128, 1200, 1280, 720);
        let screen = click_cam.world_to_screen(WorldMpsCoord::new_2d(192, 1200));
        assert!(session.request_click_move(&click_cam, screen));
        assert!(!session.has_active_cross_map_plan());
        assert_eq!(session.auto_move.state(), AutoMoveState::Cancelled);
        let _ = session.drain_outbound_packets();

        // Subsequent Say from the old teleporter must NOT be intercepted; it opens KUiMsgSel normally.
        feed_s2c(
            &mut session,
            &say_packet(expected_param, "Still open?", &["Opt 1", "Opt 2"]),
        );
        assert!(session.drain_outbound_packets().is_empty());
        assert!(matches!(
            session.npc_dialog_view(),
            Some(ActiveNpcDialogView::Say { ref question, .. }) if question == "Still open?"
        ));
        let _ = camera;
    }

    // 5b: Admitted combat cast cancels active CrossMapPlan and pending_wayout_sel_chain immediately.
    {
        let (mut session, _vfs, _camera) = setup_session();
        enter_map(&mut session, 200, (128, 1200), 30, 1_000);
        spawn_dialog_npc(&mut session, WAGONER_NPC_ID, "Wagoner East", (128, 1280));

        // Find any valid active ground-castable skill from the real SkillTable and learn level 1.
        let castable_skill_id = (1u16..=2000)
            .find(|&id| {
                let Some(def) = session.sim.world.skills.get(id) else {
                    return false;
                };
                let type_mod = def.skill_type % 100;
                matches!(type_mod, -1..=2) && session.sim.world.skills.is_valid_skill_level(id, 1)
            })
            .expect("real SkillTable must contain at least one active skill");
        session
            .sim
            .world
            .local_skills
            .apply_learned_level(castable_skill_id, 1);
        let _ = session.drain_outbound_packets();

        session
            .start_cross_map_auto_move(300, (480, 480))
            .expect("arm WayOutNPC Say chain before cast");
        assert!(session.has_active_cross_map_plan());
        let _ = session.drain_outbound_packets();

        let decision =
            session.request_cast(castable_skill_id, CastTarget::GroundMps { x: 160, y: 1200 });
        assert!(
            matches!(decision, CastDecision::Admitted(_)),
            "expected admitted ground cast, got {decision:?}"
        );
        assert!(
            !session.has_active_cross_map_plan(),
            "combat cast must immediately cancel active CrossMapPlan"
        );
        assert_eq!(session.auto_move.state(), AutoMoveState::Cancelled);
        let _ = session.drain_outbound_packets();

        // Subsequent Say must NOT be intercepted after combat cast cancellation.
        feed_s2c(
            &mut session,
            &say_packet(expected_param, "Post-cast menu", &["Opt 1", "Opt 2"]),
        );
        assert!(session.drain_outbound_packets().is_empty());
        assert!(matches!(
            session.npc_dialog_view(),
            Some(ActiveNpcDialogView::Say { ref question, .. }) if question == "Post-cast menu"
        ));
    }
}

#[test]
fn scenario_6_map_only_cross_map_arrival_completes_without_bogus_origin_walk() {
    // 6a: Direct map-only travel (`start_cross_map_auto_move_to_map`) completes on arrival
    // without issuing a bogus move to `(0, 0)`.
    {
        let (mut session, _vfs, _camera) = setup_session();
        enter_map(&mut session, 100, (64, 64), 30, 1_000);
        let _ = session.drain_outbound_packets();

        session
            .start_cross_map_auto_move_to_map(200)
            .expect("map-only Trap hop 100 -> 200 must start");
        assert!(session.has_active_cross_map_plan());
        assert_eq!(
            session.auto_move.cross_map_plan().unwrap().final_dest_mps,
            None
        );
        let _ = session.drain_outbound_packets();

        enter_map(&mut session, 200, (640, 640), 30, 1_000);
        assert!(!session.has_active_cross_map_plan());
        assert_eq!(session.auto_move.state(), AutoMoveState::Idle);
        assert!(
            session
                .drain_outbound_packets()
                .iter()
                .all(|p| !matches!(p, ClientPacket::NpcImmedCommandSync(_))),
            "map-only arrival must not emit a bogus walk to (0, 0)"
        );
    }

    // 6b: Map-only F11 cross-map QuestActionPoint (explicit map_id without MPS, NPC not in WorldPathGraph)
    // completes cleanly on arrival without emitting a move to `(0, 0)`.
    {
        let (mut session, _vfs, _camera) = setup_session();
        enter_map(&mut session, 100, (64, 64), 30, 1_000);
        let _ = session.drain_outbound_packets();

        let point = QuestActionPoint {
            npc_name: "Unknown Bianjing Elder".to_owned(),
            action: "talk,200".to_owned(),
            display_text: "Unknown Bianjing Elder".to_owned(),
        };
        assert_eq!(session.navigate_to_quest_action_point(&point), Ok(false));
        assert!(session.has_active_cross_map_plan());
        assert_eq!(
            session.auto_move.cross_map_plan().unwrap().final_dest_mps,
            None
        );
        let _ = session.drain_outbound_packets();

        enter_map(&mut session, 200, (640, 640), 30, 1_000);
        assert!(!session.has_active_cross_map_plan());
        assert_eq!(session.auto_move.state(), AutoMoveState::Idle);
        assert!(
            session
                .drain_outbound_packets()
                .iter()
                .all(|p| !matches!(p, ClientPacket::NpcImmedCommandSync(_))),
            "map-only F11 QuestActionPoint arrival must not emit a bogus walk to (0, 0)"
        );
    }
}

#[test]
fn scenario_7_same_map_no_grid_fallback_and_out_of_range_sync_world_clear_cross_map_plan() {
    let expected_param = hash_file_name(WAGONER_SCRIPT);

    // 7a: Same-map non-talk QuestActionPoint fallback when obstacle_grid == None clears
    // any active CrossMapPlan and armed WayOutNPC Say chain before issuing the move.
    {
        let (mut session, _vfs, _camera) = setup_session();
        enter_map(&mut session, 200, (128, 1200), 30, 1_000);
        spawn_dialog_npc(&mut session, WAGONER_NPC_ID, "Wagoner East", (128, 1280));
        spawn_dialog_npc(&mut session, 0x5002, "Camp Guard", (512, 1200));
        let _ = session.drain_outbound_packets();

        session
            .start_cross_map_auto_move(300, (480, 480))
            .expect("arm WayOutNPC Say chain");
        assert!(session.has_active_cross_map_plan());
        let _ = session.drain_outbound_packets();

        session.sim.world.obstacle_grid = None;
        let point = QuestActionPoint {
            npc_name: "Camp Guard".to_owned(),
            action: "goto".to_owned(),
            display_text: "Camp Guard".to_owned(),
        };
        assert_eq!(session.navigate_to_quest_action_point(&point), Ok(true));
        assert!(!session.has_active_cross_map_plan());
        assert!(session.auto_move.cross_map_plan().is_none());
        assert!(session
            .drain_outbound_packets()
            .iter()
            .any(|p| matches!(p, ClientPacket::NpcImmedCommandSync(_))));

        feed_s2c(
            &mut session,
            &say_packet(expected_param, "Stale teleporter", &["Opt 1", "Opt 2"]),
        );
        assert!(session.drain_outbound_packets().is_empty());
        assert!(matches!(
            session.npc_dialog_view(),
            Some(ActiveNpcDialogView::Say { ref question, .. }) if question == "Stale teleporter"
        ));
    }

    // 7b: SyncWorld with subworld_id > u16::MAX (new_map_id == None) clears CrossMapPlan
    // even when auto_move.is_active() is false (e.g. awaiting WayOutNPC Say teleport).
    {
        let (mut session, _vfs, _camera) = setup_session();
        enter_map(&mut session, 200, (128, 1200), 30, 1_000);
        spawn_dialog_npc(&mut session, WAGONER_NPC_ID, "Wagoner East", (128, 1280));
        let _ = session.drain_outbound_packets();

        session
            .start_cross_map_auto_move(300, (480, 480))
            .expect("arm WayOutNPC Say chain without active same-map leg");
        assert!(!session.auto_move.is_active());
        assert!(session.auto_move.cross_map_plan().is_some());
        let _ = session.drain_outbound_packets();

        feed_s2c(
            &mut session,
            &ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: u32::from(u16::MAX) + 1,
                region_id: RegionCoord::new(0, 0).region_id(),
                weather: 0,
                reserved: [0; 4],
            }),
        );
        assert!(!session.has_active_cross_map_plan());
        assert!(session.auto_move.cross_map_plan().is_none());
        assert_eq!(session.auto_move.state(), AutoMoveState::Cancelled);
    }
}

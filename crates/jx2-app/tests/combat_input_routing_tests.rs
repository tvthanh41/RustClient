//! `TASK-13-17-02`: Integration tests for `DawnUiShell` -> `CombatInputRouter` -> `GameSession::handle_combat_action`.

use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, Modifiers, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::{CombatInputOutcome, CombatInputRouter, GameSession, ShortcutProfile};
use jx2_combat::{CastDecision, CastTarget};
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{ClientPacket, ProtocolDispatcher, S2cSyncWorld, ServerPacket};
use jx2_render::{IsometricCamera, RegionCoord};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader, PointI, UiEvent};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const ACTIVE_CENTER: RegionCoord = RegionCoord::new(3, 3);
const ACTIVE_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const LOCAL_PLAYER_ID: u32 = 0x1001;
const HOSTILE_NEAR_ID: u32 = 0x2001;

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "TASK-13-17-02: real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE {
        let pak_path = data_dir.join(pak_name);
        assert!(
            pak_path.exists(),
            "TASK-13-17-02: required pak missing: {}",
            pak_path.display()
        );
        let archive = PakArchive::open(&pak_path)
            .unwrap_or_else(|e| panic!("TASK-13-17-02: cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn feed_packet(sim: &mut WorldSimulation, packet: &ServerPacket) -> bool {
    let mut encoder = ProtocolDispatcher::new();
    let bytes = encoder
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    sim.feed_network_frame(&bytes)
}

fn sync_world_packet(subworld_id: u32, center: RegionCoord) -> ServerPacket {
    ServerPacket::SyncWorld(S2cSyncWorld {
        subworld_id,
        region_id: center.region_id(),
        weather: 0,
        reserved: [0; 4],
    })
}

fn local_player_sync_packet(player_id: u32, mps: (i32, i32)) -> ServerPacket {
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
        name: "HeroLocal".to_string(),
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

fn npc_sync_packet(id: u32, mps: (i32, i32), kind: u8, camp: u8) -> ServerPacket {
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
        kind,
        series: 0,
        equipment: NpcNormalEquipRaw::default(),
        state_flags: 0,
        state_byte: 0,
        stats_3d_41: [0; 5],
        camp,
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
        name: format!("Npc{id}"),
    }))
}

fn setup_session() -> (GameSession, IsometricCamera) {
    let sim = WorldSimulation::new(real_vfs()).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    assert!(feed_packet(
        &mut session.sim,
        &sync_world_packet(100, ACTIVE_CENTER)
    ));
    assert!(feed_packet(
        &mut session.sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));
    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    (session, camera)
}

fn setup_ui_shell() -> DawnUiShell {
    let doc = parse_layout(b"[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=150\n", 0xABCD);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (1280, 720),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(0xABCD));
    shell
}

#[test]
fn ordinary_shortcut_selects_and_right_click_uses_selected_skill() {
    let (mut session, camera) = setup_session();
    let mut shell = setup_ui_shell();
    let router = CombatInputRouter::new(ShortcutProfile::sampled_default());
    let none = Modifiers::default();
    let alt = Modifiers {
        alt: true,
        ..Default::default()
    };

    // Learn skill 1 (standard normal attack) and spawn a nearby hostile NPC.
    session.sim.world.local_skills.apply_learned_level(1, 1);
    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));

    // 1. UI-consumed click produces None and zero casts/moves.
    let ui_click = UiEvent::MouseDown {
        pos: PointI::new(50, 50),
        button: MouseButton::Left,
    };
    let ui_res = shell.handle(&ui_click, 0);
    assert!(ui_res.consumed, "click inside UI panel must be consumed");
    let raw_ui_click = InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: (50.0, 50.0),
    };
    assert_eq!(router.route(&raw_ui_click, none, ui_res.consumed), None);
    assert!(session.drain_outbound_packets().is_empty());

    // 2. DirectShortcutSkill binds hovered skill and deduplicates sibling slots (0 casts).
    let alt_w = InputEvent::KeyDown {
        code: KeyCode::KeyW,
        is_repeat: false,
    };
    let action = router
        .route(&alt_w, alt, false)
        .expect("Alt+W must route to DirectShortcutSkill(1)");
    assert_eq!(
        session.handle_combat_action(action, &camera, None, Some(1)),
        CombatInputOutcome::BoundShortcut {
            slot: 1,
            skill_id: 1,
        }
    );
    assert_eq!(session.skill_shortcuts.get(1), Some(1));

    let alt_q = InputEvent::KeyDown {
        code: KeyCode::KeyQ,
        is_repeat: false,
    };
    let action = router
        .route(&alt_q, alt, false)
        .expect("Alt+Q must route to DirectShortcutSkill(0)");
    assert_eq!(
        session.handle_combat_action(action, &camera, None, Some(1)),
        CombatInputOutcome::BoundShortcut {
            slot: 0,
            skill_id: 1,
        }
    );
    assert_eq!(session.skill_shortcuts.get(0), Some(1));
    assert_eq!(
        session.skill_shortcuts.get(1),
        None,
        "rebinding skill 1 to slot 0 must clear sibling slot 1"
    );
    assert!(session.drain_outbound_packets().is_empty());

    // 3. Q (ShortcutSkill(0)) selects the learned skill (0 casts);
    //    RButton (MouseForce1) over an enemy casts Entity, over empty terrain casts GroundMps.
    let key_q = InputEvent::KeyDown {
        code: KeyCode::KeyQ,
        is_repeat: false,
    };
    let action = router
        .route(&key_q, none, false)
        .expect("Q must route to ShortcutSkill(0)");
    assert_eq!(
        session.handle_combat_action(action, &camera, None, None),
        CombatInputOutcome::SelectedSkill(1, 1)
    );
    assert_eq!(session.selected_skill, Some((1, 1)));
    assert!(
        session.drain_outbound_packets().is_empty(),
        "ShortcutSkill must only select, never cast"
    );

    let rclick_enemy_ui = shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(640, 360),
            button: MouseButton::Right,
        },
        10,
    );
    assert!(!rclick_enemy_ui.consumed);
    let rclick_enemy = InputEvent::MouseDown {
        button: MouseButton::Right,
        logical: (640.0, 360.0),
    };
    let action = router
        .route(&rclick_enemy, none, rclick_enemy_ui.consumed)
        .expect("RButton must route to MouseForce1");
    let outcome = session.handle_combat_action(action, &camera, Some(HOSTILE_NEAR_ID), None);
    match outcome {
        CombatInputOutcome::Cast(CastDecision::Admitted(admitted)) => {
            assert_eq!(admitted.skill_id, 1);
            assert_eq!(admitted.skill_level, 1);
            assert_eq!(admitted.target, CastTarget::Entity(HOSTILE_NEAR_ID));
        }
        other => panic!("expected admitted entity cast, got {other:?}"),
    }
    let packets = session.drain_outbound_packets();
    assert!(
        packets
            .iter()
            .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
        "entity right-click cast must emit NpcCommandSync"
    );

    // Advance simulation ticks so the active cast and cooldown complete before ground-casting.
    session.sim.step_ticks(40);

    let rclick_ground = InputEvent::MouseDown {
        button: MouseButton::Right,
        logical: (660.0, 360.0),
    };
    let action = router
        .route(&rclick_ground, none, false)
        .expect("RButton over terrain must route to MouseForce1");
    let expected_world =
        camera.screen_to_world(jx2_render::coords::ScreenCoord::new(660.0, 360.0), 0);
    let outcome = session.handle_combat_action(action, &camera, None, None);
    match outcome {
        CombatInputOutcome::Cast(CastDecision::Admitted(admitted)) => {
            assert_eq!(admitted.skill_id, 1);
            assert_eq!(admitted.skill_level, 1);
            assert_eq!(
                admitted.target,
                CastTarget::GroundMps {
                    x: expected_world.x,
                    y: expected_world.y,
                }
            );
        }
        other => panic!("expected admitted ground cast, got {other:?}"),
    }
    let packets = session.drain_outbound_packets();
    assert!(
        packets
            .iter()
            .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
        "ground right-click cast must emit NpcCommandSync"
    );

    // Advance simulation ticks so the attack doing clears before click-to-move.
    session.sim.step_ticks(30);

    // 4. LButton (MouseAction) triggers request_click_move; F5 and Num1 return ScreenRequested(5) and QuickBarTriggered(0).
    let lclick_ground = InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: (700.0, 380.0),
    };
    let action = router
        .route(&lclick_ground, none, false)
        .expect("LButton must route to MouseAction");
    assert_eq!(
        session.handle_combat_action(action, &camera, None, None),
        CombatInputOutcome::Moved(true)
    );
    let packets = session.drain_outbound_packets();
    assert!(
        packets
            .iter()
            .any(|p| matches!(p, ClientPacket::NpcImmedCommandSync(_))),
        "LButton click-to-move must emit NpcImmedCommandSync"
    );

    let key_f5 = InputEvent::KeyDown {
        code: KeyCode::F5,
        is_repeat: false,
    };
    let action = router
        .route(&key_f5, none, false)
        .expect("F5 must route to OpenScreen(5)");
    assert_eq!(
        session.handle_combat_action(action, &camera, None, None),
        CombatInputOutcome::ScreenRequested(5)
    );

    let key_num1 = InputEvent::KeyDown {
        code: KeyCode::Num1,
        is_repeat: false,
    };
    let action = router
        .route(&key_num1, none, false)
        .expect("Num1 must route to ShortcutUseItem(0)");
    assert_eq!(
        session.handle_combat_action(action, &camera, None, None),
        CombatInputOutcome::QuickBarTriggered(0)
    );
}

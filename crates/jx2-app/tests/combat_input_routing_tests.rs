//! `TASK-13-17-02`: Integration tests for `DawnUiShell` -> `CombatInputRouter` -> `GameSession::handle_combat_action`.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jx2_app::input::{InputEvent, Modifiers, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::{CombatAction, CombatInputOutcome, CombatInputRouter, GameSession, ShortcutProfile};
use jx2_combat::{CastDecision, CastRejection, CastTarget};
use jx2_item::{default_profile_rooms, EquipmentSlot, ItemKey, ROOM_EQUIP};
use jx2_protocol::npc::{NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, WireAttackTarget};
use jx2_protocol::player::{AntiAddictionState, S2cPlayerNormalSync};
use jx2_protocol::{
    ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemSync, S2cSyncWorld, ServerPacket,
};
use jx2_render::{IsometricCamera, RegionCoord};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader, PointI, UiEvent};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{NpcCommand, NpcDoing, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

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
    assert_eq!(session.right_skill, Some((1, 1)));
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
            .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
        "LButton click-to-move must emit NpcCommandSync"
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

fn setup_session_with_gloves() -> (GameSession, IsometricCamera) {
    let vfs = real_vfs();
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new must succeed");
    let mut session = GameSession::new(sim);
    let rooms = default_profile_rooms();
    let slots = vec![EquipmentSlot::new(2)];
    session
        .configure_items(&vfs, &rooms, &slots)
        .expect("configure_items must succeed");
    assert!(feed_packet(
        &mut session.sim,
        &sync_world_packet(100, ACTIVE_CENTER)
    ));
    assert!(feed_packet(
        &mut session.sim,
        &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
    ));

    let gloves = {
        let catalog = session.item_catalog().expect("item_catalog configured");
        (1..=100u16)
            .map(|particular| ItemKey {
                genre: 0,
                detail: 0,
                particular,
            })
            .find(|&key| catalog.get(key).is_some())
            .expect("real VFS catalog must contain gloves (detail 0)")
    };
    let item_bytes = {
        let mut encoder = ProtocolDispatcher::new();
        encoder
            .encode_s2c(&ServerPacket::ItemSync(Box::new(S2cItemSync::new(
                9101,
                gloves.genre,
                gloves.detail,
                gloves.particular,
                1,
                0,
                ItemGridCoord::new(ROOM_EQUIP, 0, 2),
            ))))
            .expect("S2C ItemSync must encode")
            .to_vec()
    };
    assert!(session.feed_network_frame(&item_bytes));

    let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
    session.sim.world.local_skills.apply_learned_level(107, 1);
    assert!(session.select_right_skill(107, Some(1)));
    (session, camera)
}

#[test]
fn pending_chase_attack_retains_on_cooldown_and_approaches_two_thirds_melee_range() {
    let (mut session, camera) = setup_session_with_gloves();

    let far_id = HOSTILE_NEAR_ID + 1;
    let far_pos = (ACTIVE_MPS.0 + 110, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(far_id, far_pos, 0, 2)
    ));

    // Out-of-range (110 > 96 MPS) right-click starts chase with 96-MPS range.
    let chase_outcome = session.handle_combat_action(
        CombatAction::MouseForce1 {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(far_id),
        None,
    );
    assert_eq!(chase_outcome, CombatInputOutcome::Moved(true));
    let _ = session.drain_outbound_packets();

    // Put skill 107 on cooldown for 25 ticks so the player arrives within 64 MPS while OnCooldown.
    session
        .sim
        .world
        .cooldowns
        .record_cooldown(107, session.sim.loop_rate, 0, 25, 0, 0);

    // Step simulated frames: player arrives within 64 MPS while still OnCooldown,
    // retains pending chase, and automatically fires once cooldown expires.
    let mut now = Instant::now();
    let tick_dt = Duration::from_millis(56);
    let mut fired_at_tick: Option<usize> = None;
    let mut fired_at_dist_sq: Option<i64> = None;

    for tick in 1..=45 {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
        let packets = session.drain_outbound_packets();
        if let Some(attack) = packets.iter().find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        }) {
            assert_eq!(attack.skill_id, 107);
            assert_eq!(attack.target, WireAttackTarget::EntityId(far_id));
            let local_key = session.sim.world.local_player.expect("local player");
            let local_pos = session.sim.world.get(local_key).expect("local").mps_pos();
            let dx = i64::from(local_pos.x) - i64::from(far_pos.0);
            let dy = i64::from(local_pos.y) - i64::from(far_pos.1);
            fired_at_tick = Some(tick);
            fired_at_dist_sq = Some(dx * dx + dy * dy);
            break;
        }
    }

    let tick = fired_at_tick.expect("retained chase must fire skill 107 once cooldown expires");
    assert!(
        tick >= 25,
        "chase must wait for 25-tick cooldown instead of firing early at tick {tick}"
    );
    let dist_sq = fired_at_dist_sq.unwrap();
    assert!(
        dist_sq <= 64 * 64,
        "melee 96-MPS chase must approach within 64 MPS (2/3 * 96) before firing, got dist_sq={dist_sq}"
    );
}

#[test]
fn pending_chase_attack_retains_during_active_attack_and_fires_after_finish() {
    let (mut session, camera) = setup_session_with_gloves();
    session.sim.world.local_skills.apply_learned_level(2, 1);

    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    let far_id = HOSTILE_NEAR_ID + 1;
    let far_pos = (ACTIVE_MPS.0 + 110, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(far_id, far_pos, 0, 2)
    ));

    // Start an active Attack animation with skill 2 (gloves normal attack) on the nearby hostile NPC.
    assert!(session.select_right_skill(2, Some(1)));
    let first_outcome = session.handle_combat_action(
        CombatAction::MouseForce1 {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(HOSTILE_NEAR_ID),
        None,
    );
    assert!(
        matches!(
            first_outcome,
            CombatInputOutcome::Cast(CastDecision::Admitted(a)) if a.skill_id == 2
        ),
        "initial attack on nearby target must be admitted, got {first_outcome:?}"
    );
    let _ = session.drain_outbound_packets();

    let local_key = session.sim.world.local_player.expect("local player");
    let total_frames = {
        let local = session.sim.world.get(local_key).expect("local entity");
        assert_eq!(local.doing, NpcDoing::Attack);
        let cast = local.active_cast.expect("active cast must be in flight");
        assert_eq!(cast.skill_id, 2);
        cast.total_frames
    };
    assert!(total_frames > 1, "active attack must span multiple ticks");

    // Queue an out-of-range chase with skill 107 while skill 2's Attack is still in flight.
    assert!(session.select_right_skill(107, Some(1)));
    let chase_outcome = session.handle_combat_action(
        CombatAction::MouseForce1 {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(far_id),
        None,
    );
    assert_eq!(chase_outcome, CombatInputOutcome::Moved(true));
    assert_eq!(
        session.sim.world.get(local_key).unwrap().doing,
        NpcDoing::Attack,
        "queuing out-of-range chase must not cancel active Attack"
    );

    // Move far_id inside approach_range (<= 64 MPS) while Attack is still busy.
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(far_id, (ACTIVE_MPS.0 + 48, ACTIVE_MPS.1), 0, 2)
    ));

    let mut now = Instant::now();
    let tick_dt = Duration::from_millis(56);

    // On the next tick, dist <= approach_sq while Attack is busy:
    // Stand must NOT cancel Attack/active_cast, and ActorUnavailable must retain pending_chase_attack.
    now += tick_dt;
    let _ = session.update_simulated(tick_dt, now, &camera);
    {
        let local = session.sim.world.get(local_key).expect("local entity");
        assert_eq!(
            local.doing,
            NpcDoing::Attack,
            "check_pending_chase_attack must not cancel active Attack with Stand"
        );
        assert_eq!(
            local.active_cast.map(|c| c.skill_id),
            Some(2),
            "active cast for skill 2 must remain intact while busy"
        );
    }
    let busy_packets = session.drain_outbound_packets();
    assert!(
        !busy_packets.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.decode_attack().is_some()
        )),
        "queued skill 107 must not fire while active Attack is busy, got {busy_packets:?}"
    );
    assert!(
        matches!(
            session.check_cast(107, CastTarget::Entity(far_id)),
            CastDecision::Admitted(_)
        ) || matches!(
            session.check_cast(107, CastTarget::Entity(far_id)),
            CastDecision::Rejected(CastRejection::OnCooldown { .. })
        )
    );

    // Advance until active Attack finishes; queued skill 107 must fire automatically on completion.
    let mut fired_at_tick: Option<u32> = None;
    for tick in 2..=(total_frames + 10) {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
        let packets = session.drain_outbound_packets();
        if let Some(attack) = packets.iter().find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        }) {
            assert_eq!(attack.skill_id, 107);
            assert_eq!(attack.target, WireAttackTarget::EntityId(far_id));
            fired_at_tick = Some(tick);
            break;
        }
        if tick < total_frames {
            assert_eq!(
                session.sim.world.get(local_key).unwrap().doing,
                NpcDoing::Attack,
                "active Attack must not be interrupted before total_frames ({total_frames})"
            );
        }
    }

    let fired_tick =
        fired_at_tick.expect("retained chase must fire skill 107 once Attack finishes");
    assert!(
        fired_tick >= total_frames,
        "skill 107 fired prematurely at tick {fired_tick} before active Attack total_frames={total_frames}"
    );

    // Subsequent ticks must not re-emit C2S 0x23 once the chase attack fires.
    for _ in 0..5 {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets
                .iter()
                .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))),
            "cleared chase must not emit duplicate C2S 0x23"
        );
    }
}

#[test]
fn left_click_continuous_auto_attack_in_range_repeats_after_interval() {
    let (mut session, camera) = setup_session_with_gloves();
    session.sim.world.local_skills.apply_learned_level(2, 1);
    assert!(session.select_left_skill(2, Some(1)));

    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));

    let outcome = session.handle_combat_action(
        CombatAction::MouseAction {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(HOSTILE_NEAR_ID),
        None,
    );
    assert!(
        matches!(
            outcome,
            CombatInputOutcome::Cast(CastDecision::Admitted(a)) if a.skill_id == 2
        ),
        "left-click on in-range hostile must admit attack #1, got {outcome:?}"
    );
    let initial_attacks: Vec<_> = session
        .drain_outbound_packets()
        .into_iter()
        .filter_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        })
        .collect();
    assert_eq!(initial_attacks.len(), 1);
    assert_eq!(initial_attacks[0].skill_id, 2);
    assert_eq!(
        initial_attacks[0].target,
        WireAttackTarget::EntityId(HOSTILE_NEAR_ID)
    );

    let local_key = session.sim.world.local_player.expect("local player");
    let total_frames = session
        .sim
        .world
        .get(local_key)
        .and_then(|e| e.active_cast)
        .expect("active cast")
        .total_frames;
    let remaining_cd = session.sim.world.cooldowns.remaining_ticks(
        2,
        session.sim.loop_rate,
        &session.sim.world.skill_mutex,
    );
    let min_interval = total_frames.max(u32::try_from(remaining_cd).unwrap());
    assert!(
        min_interval >= 17,
        "expected >= 17 tick interval, got {min_interval}"
    );

    let mut now = Instant::now();
    let tick_dt = Duration::from_millis(56);
    let mut second_attack_tick: Option<u32> = None;

    for tick in 1..=(min_interval + 10) {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
        let packets = session.drain_outbound_packets();
        if let Some(attack) = packets.iter().find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        }) {
            assert_eq!(attack.skill_id, 2);
            assert_eq!(attack.target, WireAttackTarget::EntityId(HOSTILE_NEAR_ID));
            second_attack_tick = Some(tick);
            break;
        }
    }

    let fired_tick = second_attack_tick
        .expect("left-click auto-attack must emit attack #2 with zero extra clicks");
    assert!(
        fired_tick >= min_interval,
        "attack #2 fired early at tick {fired_tick} before interval {min_interval}"
    );
}

#[test]
fn left_click_chase_continues_auto_attack_and_rechases_moving_target() {
    let (mut session, camera) = setup_session_with_gloves();
    session.sim.world.local_skills.apply_learned_level(2, 1);
    assert!(session.select_left_skill(2, Some(1)));

    let target_id = HOSTILE_NEAR_ID + 1;
    let far_pos = (ACTIVE_MPS.0 + 180, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(target_id, far_pos, 0, 2)
    ));

    let chase_outcome = session.handle_combat_action(
        CombatAction::MouseAction {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(target_id),
        None,
    );
    assert_eq!(chase_outcome, CombatInputOutcome::Moved(true));
    let _ = session.drain_outbound_packets();

    let mut now = Instant::now();
    let tick_dt = Duration::from_millis(56);
    let mut attack_count = 0usize;

    // Step until chase converges and emits attack #1, then auto-repeats attack #2.
    for _ in 0..120 {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
        let packets = session.drain_outbound_packets();
        for pkt in &packets {
            if let ClientPacket::NpcCommandSync(cmd) = pkt {
                if let Some(attack) = cmd.decode_attack() {
                    assert_eq!(attack.skill_id, 2);
                    assert_eq!(attack.target, WireAttackTarget::EntityId(target_id));
                    attack_count += 1;
                }
            }
        }
        if attack_count >= 2 {
            break;
        }
    }
    assert_eq!(
        attack_count, 2,
        "left-click chase must emit attack #1 after closing distance and continue with attack #2"
    );

    // Move target out of range again and confirm automatic re-chase + attack #3.
    let local_key = session.sim.world.local_player.expect("local player");
    let local_pos = session.sim.world.get(local_key).expect("local").mps_pos();
    let escaped_pos = (local_pos.x + 180, local_pos.y);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(target_id, escaped_pos, 0, 2)
    ));

    let mut saw_rechase_move = false;
    let mut saw_third_attack = false;
    for _ in 0..120 {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
        let packets = session.drain_outbound_packets();
        for pkt in &packets {
            if let ClientPacket::NpcCommandSync(cmd) = pkt {
                if cmd.cmd_kind == jx2_protocol::npc::NpcCommandKind::MoveTo {
                    saw_rechase_move = true;
                }
                if let Some(attack) = cmd.decode_attack() {
                    assert_eq!(attack.skill_id, 2);
                    assert_eq!(attack.target, WireAttackTarget::EntityId(target_id));
                    saw_third_attack = true;
                }
            }
        }
        if saw_rechase_move && saw_third_attack {
            break;
        }
    }
    assert!(
        saw_rechase_move,
        "left-click auto-attack must resume chasing when locked target moves out of range"
    );
    assert!(
        saw_third_attack,
        "left-click re-chase must emit attack #3 after closing distance again"
    );
}

#[test]
fn right_click_single_shot_vs_shift_right_click_continue_attack() {
    let (mut session, camera) = setup_session_with_gloves();
    session.sim.world.local_skills.apply_learned_level(2, 1);
    assert!(session.select_right_skill(2, Some(1)));

    let near_pos = (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1);
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, near_pos, 0, 2)
    ));

    // 1. Plain right-click (no Shift): exactly 1 attack, no auto-repeat.
    let plain_outcome = session.handle_combat_action(
        CombatAction::MouseForce1 {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(HOSTILE_NEAR_ID),
        None,
    );
    assert!(matches!(
        plain_outcome,
        CombatInputOutcome::Cast(CastDecision::Admitted(a)) if a.skill_id == 2
    ));
    let _ = session.drain_outbound_packets();

    let mut now = Instant::now();
    let tick_dt = Duration::from_millis(56);
    for _ in 0..45 {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets.iter().any(|p| matches!(
                p,
                ClientPacket::NpcCommandSync(cmd) if cmd.decode_attack().is_some()
            )),
            "plain right-click must stay single-shot and never auto-repeat"
        );
    }

    // 2. Shift+right-click: retains continue_attack and auto-repeats.
    let shift_outcome = session.handle_combat_action(
        CombatAction::MouseForce1Continue {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(HOSTILE_NEAR_ID),
        None,
    );
    assert!(matches!(
        shift_outcome,
        CombatInputOutcome::Cast(CastDecision::Admitted(a)) if a.skill_id == 2
    ));
    let _ = session.drain_outbound_packets();

    let mut repeated = false;
    for _ in 0..45 {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
        let packets = session.drain_outbound_packets();
        if packets.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd)
                if cmd.decode_attack().is_some_and(|a| a.skill_id == 2 && a.target == WireAttackTarget::EntityId(HOSTILE_NEAR_ID))
        )) {
            repeated = true;
            break;
        }
    }
    assert!(
        repeated,
        "Shift+right-click must retain continue_attack and auto-repeat"
    );
}

#[test]
fn auto_attack_cancellation_boundaries_ground_move_target_death_and_insufficient_mana() {
    let tick_dt = Duration::from_millis(56);

    // 1. Ground movement click cancels active left-click auto-attack lock even during Attack windup.
    {
        let (mut session, camera) = setup_session_with_gloves();
        session.sim.world.local_skills.apply_learned_level(2, 1);
        assert!(session.select_left_skill(2, Some(1)));
        assert!(feed_packet(
            &mut session.sim,
            &npc_sync_packet(HOSTILE_NEAR_ID, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1), 0, 2)
        ));

        let outcome = session.handle_combat_action(
            CombatAction::MouseAction {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_NEAR_ID),
            None,
        );
        assert!(matches!(
            outcome,
            CombatInputOutcome::Cast(CastDecision::Admitted(_))
        ));
        let _ = session.drain_outbound_packets();

        let _ = session.handle_combat_action(
            CombatAction::MouseAction {
                logical: (700.0, 360.0),
            },
            &camera,
            None,
            None,
        );
        let _ = session.drain_outbound_packets();

        let mut now = Instant::now();
        for _ in 0..45 {
            now += tick_dt;
            let _ = session.update_simulated(tick_dt, now, &camera);
            let packets = session.drain_outbound_packets();
            assert!(
                !packets.iter().any(|p| matches!(
                    p,
                    ClientPacket::NpcCommandSync(cmd) if cmd.decode_attack().is_some()
                )),
                "ground movement click must cancel auto-attack lock"
            );
        }
    }

    // 2. Target death (`NpcDoing::Death`) cancels auto-attack lock.
    {
        let (mut session, camera) = setup_session_with_gloves();
        session.sim.world.local_skills.apply_learned_level(2, 1);
        assert!(session.select_left_skill(2, Some(1)));
        assert!(feed_packet(
            &mut session.sim,
            &npc_sync_packet(HOSTILE_NEAR_ID, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1), 0, 2)
        ));

        let outcome = session.handle_combat_action(
            CombatAction::MouseAction {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_NEAR_ID),
            None,
        );
        assert!(matches!(
            outcome,
            CombatInputOutcome::Cast(CastDecision::Admitted(_))
        ));
        let _ = session.drain_outbound_packets();

        let target_key = session
            .sim
            .world
            .get_by_dw_id(HOSTILE_NEAR_ID)
            .expect("target entity");
        session.sim.world.get_mut(target_key).expect("target").doing = NpcDoing::Death;

        let mut now = Instant::now();
        for _ in 0..45 {
            now += tick_dt;
            let _ = session.update_simulated(tick_dt, now, &camera);
            let packets = session.drain_outbound_packets();
            assert!(
                !packets.iter().any(|p| matches!(
                    p,
                    ClientPacket::NpcCommandSync(cmd) if cmd.decode_attack().is_some()
                )),
                "target death must cancel auto-attack lock"
            );
        }
    }

    // 3. Hard rejection (`InsufficientMana`) cancels auto-attack lock permanently (even after mana recovers).
    {
        let client_path = Path::new(REAL_CLIENT_DIR);
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
        for pak_name in NPC_FIXTURE_ARCHIVE_PRECEDENCE
            .iter()
            .copied()
            .chain(["script.pak"])
        {
            let archive = PakArchive::open(data_dir.join(pak_name))
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
        let vfs = Arc::new(vfs);
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
        let mut session = GameSession::new(sim);
        let rooms = default_profile_rooms();
        let slots = vec![EquipmentSlot::new(2)];
        session
            .configure_items(&vfs, &rooms, &slots)
            .expect("configure_items");
        assert!(feed_packet(
            &mut session.sim,
            &sync_world_packet(100, ACTIVE_CENTER)
        ));
        assert!(feed_packet(
            &mut session.sim,
            &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
        ));
        let gloves = {
            let catalog = session.item_catalog().expect("item_catalog");
            (1..=100u16)
                .map(|particular| ItemKey {
                    genre: 0,
                    detail: 0,
                    particular,
                })
                .find(|&key| catalog.get(key).is_some())
                .expect("gloves")
        };
        let item_bytes = {
            let mut encoder = ProtocolDispatcher::new();
            encoder
                .encode_s2c(&ServerPacket::ItemSync(Box::new(S2cItemSync::new(
                    9101,
                    gloves.genre,
                    gloves.detail,
                    gloves.particular,
                    1,
                    0,
                    ItemGridCoord::new(ROOM_EQUIP, 0, 2),
                ))))
                .expect("ItemSync")
                .to_vec()
        };
        assert!(session.feed_network_frame(&item_bytes));
        let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);

        assert!(feed_packet(
            &mut session.sim,
            &npc_sync_packet(HOSTILE_NEAR_ID, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1), 0, 2)
        ));
        let local_key = session.sim.world.local_player.expect("local player");
        {
            let vitals = &mut session
                .sim
                .world
                .get_mut(local_key)
                .expect("local")
                .vital_sync;
            vitals.max_mana = Some(1000);
            vitals.mana = Some(1000);
        }

        // Pick a real active skill from skills.txt that is castable with gloves and has > 0 mana cost.
        let mana_skill_id = (1u16..=2500)
            .find(|&id| {
                let Some(def) = session.sim.world.skills.get(id) else {
                    return false;
                };
                if matches!(def.skill_type, 7 | 14)
                    || matches!(def.skill_type % 100, 0 | 3 | 6 | 25 | 50)
                {
                    return false;
                }
                let Some(Ok(data)) = session.sim.resolve_skill_level(id, 1) else {
                    return false;
                };
                let has_mana_cost =
                    data.cost_mana() > 0 || data.attr_value("cost_mana_percent").unwrap_or(0) > 0;
                if !has_mana_cost {
                    return false;
                }
                session.sim.world.local_skills.apply_learned_level(id, 1);
                if !session.select_right_skill(id, Some(1)) {
                    return false;
                }
                matches!(
                    session.check_cast(id, CastTarget::Entity(HOSTILE_NEAR_ID)),
                    CastDecision::Admitted(_)
                )
            })
            .expect(
                "real skills.txt must have an active gloves-compatible skill with mana cost > 0",
            );
        assert!(session.select_right_skill(mana_skill_id, Some(1)));

        let outcome = session.handle_combat_action(
            CombatAction::MouseForce1Continue {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_NEAR_ID),
            None,
        );
        assert!(matches!(
            outcome,
            CombatInputOutcome::Cast(CastDecision::Admitted(a)) if a.skill_id == mana_skill_id
        ));
        let _ = session.drain_outbound_packets();

        {
            let vitals = &mut session
                .sim
                .world
                .get_mut(local_key)
                .expect("local")
                .vital_sync;
            vitals.mana = Some(0);
        }
        assert_eq!(session.local_mana_values(), Some((0, 1000)));

        let mut now = Instant::now();
        for _ in 0..45 {
            now += tick_dt;
            let _ = session.update_simulated(tick_dt, now, &camera);
            let packets = session.drain_outbound_packets();
            assert!(
                !packets.iter().any(|p| matches!(
                    p,
                    ClientPacket::NpcCommandSync(cmd) if cmd.decode_attack().is_some()
                )),
                "InsufficientMana must prevent and cancel auto-attack repeat"
            );
        }

        // Restoring mana must NOT revive a cancelled lock.
        session
            .sim
            .world
            .get_mut(local_key)
            .expect("local")
            .vital_sync
            .mana = Some(1000);
        assert!(matches!(
            session.check_cast(mana_skill_id, CastTarget::Entity(HOSTILE_NEAR_ID)),
            CastDecision::Admitted(_)
        ));
        for _ in 0..25 {
            now += tick_dt;
            let _ = session.update_simulated(tick_dt, now, &camera);
            let packets = session.drain_outbound_packets();
            assert!(
                !packets.iter().any(|p| matches!(
                    p,
                    ClientPacket::NpcCommandSync(cmd) if cmd.decode_attack().is_some()
                )),
                "InsufficientMana must clear auto-attack lock rather than pausing it"
            );
        }
    }
}

#[test]
fn pending_chase_attack_retains_during_hurt_stagger_and_resumes_after_recovery() {
    let tick_dt = Duration::from_millis(56);

    // 1. Active left-click auto-attack lock interrupted by NpcDoing::Hurt retains lock and resumes.
    {
        let (mut session, camera) = setup_session_with_gloves();
        session.sim.world.local_skills.apply_learned_level(2, 1);
        assert!(session.select_left_skill(2, Some(1)));
        assert!(feed_packet(
            &mut session.sim,
            &npc_sync_packet(HOSTILE_NEAR_ID, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1), 0, 2)
        ));

        let outcome = session.handle_combat_action(
            CombatAction::MouseAction {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_NEAR_ID),
            None,
        );
        assert!(matches!(
            outcome,
            CombatInputOutcome::Cast(CastDecision::Admitted(a)) if a.skill_id == 2
        ));
        let _ = session.drain_outbound_packets();

        let local_key = session.sim.world.local_player.expect("local player");
        // Apply a 25-tick Hurt stagger (longer than the 17-tick burst cooldown) so
        // check_pending_chase_attack hits ActorUnavailable while NpcDoing::Hurt is active.
        assert!(matches!(
            session
                .sim
                .world
                .send_command(local_key, NpcCommand::Hurt { frames: 25 }),
            Ok(true)
        ));
        assert_eq!(
            session.sim.world.get(local_key).expect("local").doing,
            NpcDoing::Hurt
        );

        let mut now = Instant::now();
        let mut resumed_tick: Option<u32> = None;
        for tick in 1..=45 {
            now += tick_dt;
            let _ = session.update_simulated(tick_dt, now, &camera);
            let packets = session.drain_outbound_packets();
            if let Some(attack) = packets.iter().find_map(|p| match p {
                ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
                _ => None,
            }) {
                assert_eq!(attack.skill_id, 2);
                assert_eq!(attack.target, WireAttackTarget::EntityId(HOSTILE_NEAR_ID));
                resumed_tick = Some(tick);
                break;
            }
        }
        let tick = resumed_tick
            .expect("pending_chase_attack must survive NpcDoing::Hurt and fire after recovery");
        assert!(
            tick >= 25,
            "attack must wait until 25-tick Hurt finishes, fired early at tick {tick}"
        );
    }

    // 2. Initiating left-click auto-attack while already in NpcDoing::Hurt retains lock and fires after recovery.
    {
        let (mut session, camera) = setup_session_with_gloves();
        session.sim.world.local_skills.apply_learned_level(2, 1);
        assert!(session.select_left_skill(2, Some(1)));
        assert!(feed_packet(
            &mut session.sim,
            &npc_sync_packet(HOSTILE_NEAR_ID, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1), 0, 2)
        ));

        let local_key = session.sim.world.local_player.expect("local player");
        assert!(matches!(
            session
                .sim
                .world
                .send_command(local_key, NpcCommand::Hurt { frames: 8 }),
            Ok(true)
        ));
        assert_eq!(
            session.sim.world.get(local_key).expect("local").doing,
            NpcDoing::Hurt
        );

        let outcome = session.handle_combat_action(
            CombatAction::MouseAction {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_NEAR_ID),
            None,
        );
        assert_eq!(
            outcome,
            CombatInputOutcome::Cast(CastDecision::Rejected(CastRejection::ActorUnavailable))
        );
        assert!(session.drain_outbound_packets().is_empty());

        let mut now = Instant::now();
        let mut fired_tick: Option<u32> = None;
        for tick in 1..=20 {
            now += tick_dt;
            let _ = session.update_simulated(tick_dt, now, &camera);
            let packets = session.drain_outbound_packets();
            if let Some(attack) = packets.iter().find_map(|p| match p {
                ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
                _ => None,
            }) {
                assert_eq!(attack.skill_id, 2);
                assert_eq!(attack.target, WireAttackTarget::EntityId(HOSTILE_NEAR_ID));
                fired_tick = Some(tick);
                break;
            }
        }
        let tick = fired_tick
            .expect("left-click issued during NpcDoing::Hurt must fire once stagger ends");
        assert!(
            tick >= 8,
            "attack must wait for 8-tick Hurt stagger, fired early at tick {tick}"
        );
    }
}

#[test]
fn leap_skill_never_retains_continue_attack_across_cast_outcomes() {
    let (mut session, camera) = setup_session_with_gloves();
    let local_key = session.sim.world.local_player.expect("local player");
    if let Some(local) = session.sim.world.get_mut(local_key) {
        local.vital_sync.max_mana = Some(1000);
        local.vital_sync.mana = Some(1000);
    }
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(HOSTILE_NEAR_ID, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1), 0, 2)
    ));

    let leap_skill_id = (1u16..=2500)
        .find(|&id| {
            let Some(def) = session.sim.world.skills.get(id) else {
                return false;
            };
            if !matches!(def.skill_type, 7 | 14) {
                return false;
            }
            session.sim.world.local_skills.apply_learned_level(id, 1);
            if !session.select_right_skill(id, Some(1)) {
                return false;
            }
            matches!(
                session.check_cast(id, CastTarget::Entity(HOSTILE_NEAR_ID)),
                CastDecision::Admitted(_)
            )
        })
        .expect("real skills.txt must contain a castable leap skill (skill_type 7 or 14)");
    assert!(session.select_right_skill(leap_skill_id, Some(1)));

    let mut now = Instant::now();
    let tick_dt = Duration::from_millis(56);

    // 1. OnCooldown with MouseForce1Continue must NOT retain continue_attack for a leap skill.
    session
        .sim
        .world
        .cooldowns
        .record_cooldown(leap_skill_id, session.sim.loop_rate, 0, 10, 0, 0);
    let cd_outcome = session.handle_combat_action(
        CombatAction::MouseForce1Continue {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(HOSTILE_NEAR_ID),
        None,
    );
    assert!(matches!(
        cd_outcome,
        CombatInputOutcome::Cast(CastDecision::Rejected(CastRejection::OnCooldown { .. }))
    ));
    let _ = session.drain_outbound_packets();

    for _ in 0..25 {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets.iter().any(|p| matches!(
                p,
                ClientPacket::NpcCommandSync(cmd) if cmd.decode_attack().is_some()
            )),
            "leap skill rejected OnCooldown with MouseForce1Continue must not auto-fire later"
        );
    }

    // 2. ActorUnavailable (NpcDoing::Hurt) with MouseForce1Continue must NOT retain continue_attack.
    assert!(matches!(
        session
            .sim
            .world
            .send_command(local_key, NpcCommand::Hurt { frames: 6 }),
        Ok(true)
    ));
    let hurt_outcome = session.handle_combat_action(
        CombatAction::MouseForce1Continue {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(HOSTILE_NEAR_ID),
        None,
    );
    assert_eq!(
        hurt_outcome,
        CombatInputOutcome::Cast(CastDecision::Rejected(CastRejection::ActorUnavailable))
    );
    let _ = session.drain_outbound_packets();
    for _ in 0..15 {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets.iter().any(|p| matches!(
                p,
                ClientPacket::NpcCommandSync(cmd) if cmd.decode_attack().is_some()
            )),
            "leap skill rejected ActorUnavailable with MouseForce1Continue must not auto-fire later"
        );
    }

    // 3. Admitted leap skill with MouseForce1Continue fires once and never auto-repeats.
    let admitted_outcome = session.handle_combat_action(
        CombatAction::MouseForce1Continue {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(HOSTILE_NEAR_ID),
        None,
    );
    assert!(matches!(
        admitted_outcome,
        CombatInputOutcome::Cast(CastDecision::Admitted(a)) if a.skill_id == leap_skill_id
    ));
    let _ = session.drain_outbound_packets();

    for _ in 0..45 {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
        let packets = session.drain_outbound_packets();
        assert!(
            !packets.iter().any(|p| matches!(
                p,
                ClientPacket::NpcCommandSync(cmd) if cmd.decode_attack().is_some()
            )),
            "admitted leap skill with MouseForce1Continue must not auto-repeat"
        );
    }
}

#[test]
fn toggle_mount_and_blocked_move_or_talk_cancel_pending_auto_attack_lock() {
    let tick_dt = Duration::from_millis(56);

    let assert_no_repeat = |session: &mut GameSession, camera: &IsometricCamera, label: &str| {
        let mut now = Instant::now();
        for _ in 0..45 {
            now += tick_dt;
            let _ = session.update_simulated(tick_dt, now, camera);
            let packets = session.drain_outbound_packets();
            assert!(
                !packets.iter().any(|p| matches!(
                    p,
                    ClientPacket::NpcCommandSync(cmd) if cmd.decode_attack().is_some()
                )),
                "{label} must cancel auto-attack lock without emitting a repeat attack"
            );
        }
    };

    // 1. toggle_mount cancels active auto-attack lock.
    {
        let vfs = real_vfs();
        let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation::new");
        let mut session = GameSession::new(sim);
        let rooms = default_profile_rooms();
        let slots = vec![EquipmentSlot::new(2), EquipmentSlot::new(0xa)];
        session
            .configure_items(&vfs, &rooms, &slots)
            .expect("configure_items");
        assert!(feed_packet(
            &mut session.sim,
            &sync_world_packet(100, ACTIVE_CENTER)
        ));
        assert!(feed_packet(
            &mut session.sim,
            &local_player_sync_packet(LOCAL_PLAYER_ID, ACTIVE_MPS)
        ));
        let (gloves, horse) = {
            let catalog = session.item_catalog().expect("item_catalog");
            let gloves = (1..=100u16)
                .map(|particular| ItemKey {
                    genre: 0,
                    detail: 0,
                    particular,
                })
                .find(|&key| catalog.get(key).is_some())
                .expect("gloves");
            let horse = (1..=100u16)
                .map(|particular| ItemKey {
                    genre: 0,
                    detail: 105,
                    particular,
                })
                .find(|&key| catalog.get(key).is_some())
                .expect("horse");
            (gloves, horse)
        };
        for (item_id, key, slot_y) in [(9101, gloves, 2), (9102, horse, 0xa)] {
            let mut encoder = ProtocolDispatcher::new();
            let bytes = encoder
                .encode_s2c(&ServerPacket::ItemSync(Box::new(S2cItemSync::new(
                    item_id,
                    key.genre,
                    key.detail,
                    key.particular,
                    1,
                    0,
                    ItemGridCoord::new(ROOM_EQUIP, 0, slot_y),
                ))))
                .expect("ItemSync")
                .to_vec();
            assert!(session.feed_network_frame(&bytes));
        }
        let camera = IsometricCamera::with_focus(ACTIVE_MPS.0, ACTIVE_MPS.1, 1280, 720);
        session.sim.world.local_skills.apply_learned_level(2, 1);
        assert!(session.select_left_skill(2, Some(1)));
        assert!(feed_packet(
            &mut session.sim,
            &npc_sync_packet(HOSTILE_NEAR_ID, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1), 0, 2)
        ));

        let outcome = session.handle_combat_action(
            CombatAction::MouseAction {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_NEAR_ID),
            None,
        );
        assert!(matches!(
            outcome,
            CombatInputOutcome::Cast(CastDecision::Admitted(_))
        ));
        let _ = session.drain_outbound_packets();

        assert_eq!(session.toggle_mount(), Some(true));
        let _ = session.drain_outbound_packets();
        assert_no_repeat(&mut session, &camera, "toggle_mount");
    }

    // 2. request_automove while Attack blocks movement still cancels auto-attack lock.
    {
        let (mut session, camera) = setup_session_with_gloves();
        session.sim.world.local_skills.apply_learned_level(2, 1);
        assert!(session.select_left_skill(2, Some(1)));
        assert!(feed_packet(
            &mut session.sim,
            &npc_sync_packet(HOSTILE_NEAR_ID, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1), 0, 2)
        ));

        let outcome = session.handle_combat_action(
            CombatAction::MouseAction {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_NEAR_ID),
            None,
        );
        assert!(matches!(
            outcome,
            CombatInputOutcome::Cast(CastDecision::Admitted(_))
        ));
        let _ = session.drain_outbound_packets();

        assert_eq!(
            session.request_automove((ACTIVE_MPS.0 + 160, ACTIVE_MPS.1)),
            Ok(false)
        );
        assert_no_repeat(&mut session, &camera, "blocked request_automove");
    }

    // 3. start_cross_map_auto_move while Attack blocks movement still cancels auto-attack lock.
    {
        let (mut session, camera) = setup_session_with_gloves();
        session.sim.world.local_skills.apply_learned_level(2, 1);
        assert!(session.select_left_skill(2, Some(1)));
        assert!(feed_packet(
            &mut session.sim,
            &npc_sync_packet(HOSTILE_NEAR_ID, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1), 0, 2)
        ));

        let outcome = session.handle_combat_action(
            CombatAction::MouseAction {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_NEAR_ID),
            None,
        );
        assert!(matches!(
            outcome,
            CombatInputOutcome::Cast(CastDecision::Admitted(_))
        ));
        let _ = session.drain_outbound_packets();

        assert!(session
            .start_cross_map_auto_move(100, (ACTIVE_MPS.0 + 160, ACTIVE_MPS.1))
            .is_err());
        assert_no_repeat(&mut session, &camera, "blocked start_cross_map_auto_move");
    }

    // 4. Out-of-range request_talk_to_npc while Attack blocks movement still cancels auto-attack lock.
    {
        let (mut session, camera) = setup_session_with_gloves();
        session.sim.world.local_skills.apply_learned_level(2, 1);
        assert!(session.select_left_skill(2, Some(1)));
        assert!(feed_packet(
            &mut session.sim,
            &npc_sync_packet(HOSTILE_NEAR_ID, (ACTIVE_MPS.0 + 32, ACTIVE_MPS.1), 0, 2)
        ));
        let dialog_npc_id = HOSTILE_NEAR_ID + 50;
        assert!(feed_packet(
            &mut session.sim,
            &npc_sync_packet(dialog_npc_id, (ACTIVE_MPS.0 + 1200, ACTIVE_MPS.1), 6, 1)
        ));

        let outcome = session.handle_combat_action(
            CombatAction::MouseAction {
                logical: (640.0, 360.0),
            },
            &camera,
            Some(HOSTILE_NEAR_ID),
            None,
        );
        assert!(matches!(
            outcome,
            CombatInputOutcome::Cast(CastDecision::Admitted(_))
        ));
        let _ = session.drain_outbound_packets();

        assert!(session.request_talk_to_npc(dialog_npc_id).is_err());
        assert_no_repeat(
            &mut session,
            &camera,
            "blocked out-of-range request_talk_to_npc",
        );
    }
}

#[test]
fn target_type1_hostile_right_click_chases_and_preserves_entity_id_while_ground_click_clamps() {
    let (mut session, camera) = setup_session();
    let skill_id = 30235;
    session.sim.world.skills = jx2_world::SkillTable::parse(
        b"ID\tName\tType\tStyle1\tTargetType\tUseRange\tBurstTime\tBurstSpeed\tMaxLevel\tMaxExpandLevel\tCastInCity\n\
          30235\tRushFixture\t20\t2\t1\t600\t54\t-100\t10\t10\t1\n",
    );
    session
        .sim
        .world
        .local_skills
        .apply_learned_level(skill_id, 1);
    assert!(session.select_right_skill(skill_id, Some(1)));

    let far_id = HOSTILE_NEAR_ID + 77;
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(far_id, (ACTIVE_MPS.0 + 750, ACTIVE_MPS.1), 0, 2)
    ));

    // 1. Out-of-range (750 > 600) hostile right-click enters PendingChaseAttack and emits MoveTo.
    let outcome = session.handle_combat_action(
        CombatAction::MouseForce1 {
            logical: (640.0, 360.0),
        },
        &camera,
        Some(far_id),
        None,
    );
    assert_eq!(outcome, CombatInputOutcome::Moved(true));
    let packets = session.drain_outbound_packets();
    assert!(
        packets.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd)
                if cmd.cmd_kind == jx2_protocol::npc::NpcCommandKind::MoveTo
        )),
        "expected MoveTo (Walk/Run) packet when out-of-range TargetType=1 hostile is clicked"
    );
    assert!(
        !packets.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.decode_attack().is_some()
        )),
        "must not clamp and fire into empty ground while out of range"
    );

    // 2. Once moved within <= 600 MPS, chasing transitions into attack with WireAttackTarget::EntityId.
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(far_id, (ACTIVE_MPS.0 + 350, ACTIVE_MPS.1), 0, 2)
    ));
    let mut now = Instant::now();
    let tick_dt = Duration::from_millis(56);
    now += tick_dt;
    let _ = session.update_simulated(tick_dt, now, &camera);
    let packets = session.drain_outbound_packets();
    let attack = packets
        .iter()
        .find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        })
        .expect("expected C2sNpcCommandSync::attack once within UseRange");
    assert_eq!(attack.skill_id, skill_id);
    assert_eq!(attack.target, WireAttackTarget::EntityId(far_id));

    // Advance past burst/cooldown and test direct ground right-click beyond 600 MPS still clamps.
    for _ in 0..60 {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
    }
    let _ = session.drain_outbound_packets();

    let local_key = session.sim.world.local_player.expect("local player");
    let actor_pos = session.sim.world.get(local_key).expect("local").mps_pos();
    let ground_screen = camera.world_to_screen(jx2_render::coords::WorldMpsCoord::new_2d(
        actor_pos.x + 750,
        actor_pos.y,
    ));
    let ground_outcome = session.handle_combat_action(
        CombatAction::MouseForce1 {
            logical: (ground_screen.x, ground_screen.y),
        },
        &camera,
        None,
        None,
    );
    match ground_outcome {
        CombatInputOutcome::Cast(CastDecision::Admitted(admitted)) => {
            assert_eq!(admitted.skill_id, skill_id);
            assert_eq!(admitted.distance_mps, 600);
            assert_eq!(
                admitted.target,
                CastTarget::GroundMps {
                    x: actor_pos.x + 600,
                    y: actor_pos.y,
                }
            );
        }
        other => panic!("expected admitted clamped ground cast, got {other:?}"),
    }
    let packets = session.drain_outbound_packets();
    let ground_attack = packets
        .iter()
        .find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        })
        .expect("expected C2sNpcCommandSync::attack for ground click");
    assert_eq!(
        ground_attack.target,
        WireAttackTarget::GroundMps {
            x: actor_pos.x + 600,
            y: actor_pos.y,
        }
    );

    // 3. Direct request_cast on an out-of-range TargetType=1 hostile clamps on wire instead of emitting EntityId.
    for _ in 0..60 {
        now += tick_dt;
        let _ = session.update_simulated(tick_dt, now, &camera);
    }
    let _ = session.drain_outbound_packets();
    assert!(feed_packet(
        &mut session.sim,
        &npc_sync_packet(far_id, (actor_pos.x + 750, actor_pos.y), 0, 2)
    ));
    let direct_decision = session.request_cast(skill_id, CastTarget::Entity(far_id));
    match direct_decision {
        CastDecision::Admitted(admitted) => {
            assert_eq!(admitted.distance_mps, 600);
            assert_eq!(
                admitted.target,
                CastTarget::GroundMps {
                    x: actor_pos.x + 600,
                    y: actor_pos.y,
                }
            );
        }
        other => panic!("expected admitted clamped cast, got {other:?}"),
    }
    let direct_packets = session.drain_outbound_packets();
    let direct_attack = direct_packets
        .iter()
        .find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        })
        .expect("expected C2sNpcCommandSync::attack for direct out-of-range request_cast");
    assert_eq!(
        direct_attack.target,
        WireAttackTarget::GroundMps {
            x: actor_pos.x + 600,
            y: actor_pos.y,
        }
    );
}

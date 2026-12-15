#[allow(dead_code)]
mod economy_legacy_common;

use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use economy_legacy_common::{enter_legacy_economy_world, feed_world_s2c, legacy_data_dir};
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_item::{ItemKey, ROOM_EQUIP};
use jx2_protocol::npc::{
    NpcCommandKind, NpcNormalEquipRaw, PackedNpcPosition, S2cNpcNormalSync, WireAttackTarget,
};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cChatChannel, S2cItemSync, S2cSyncWorld,
    ServerPacket,
};
use jx2_render::{IsometricCamera, ScreenCoord, WorldMpsCoord, MAX_ZOOM, MIN_ZOOM};
use jx2_screens::host::{
    world_item_layouts, ScreenHost, LEGACY_CHAT_PANEL_HASH, PLAYER_SOCIAL_MENU_DRAW_TAG,
};
use jx2_screens::world_picking::{pick_world_entity, pick_world_entity_for_right_skill};
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader, PointI};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton as WinitMouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const LOCAL_PLAYER_ID: u32 = 1001;
const LOCAL_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const SKILL_NORMAL_ATTACK: u16 = 1;
const TEST_UI_HASH: u32 = 0x5A58_9101;
const ZOOM_STEP: i32 = 500;

fn real_vfs() -> Arc<VirtualFileSystem> {
    static CACHED_VFS: OnceLock<Arc<VirtualFileSystem>> = OnceLock::new();
    Arc::clone(CACHED_VFS.get_or_init(|| {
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
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
        Arc::new(vfs)
    }))
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    let session = host.world_session_mut().expect("world session");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly: {packet:?}"
    );
}

fn world_host(extra_window: Option<&[u8]>) -> ScreenHost {
    let vfs = real_vfs();
    let mut docs = world_item_layouts();
    if let Some(ini) = extra_window {
        docs.push(parse_layout(ini, TEST_UI_HASH));
    }
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    if extra_window.is_some() {
        assert!(shell.open(TEST_UI_HASH));
    }
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(3, 3).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
            sex: u8::from(RoleSex::Male),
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
            field_1f: 100,
            life: 100,
            field_27: 100,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 100,
            field_33: 0,
            map_x: LOCAL_MPS.0,
            map_y: LOCAL_MPS.1,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "LocalHero".to_owned(),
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
    {
        let session = host.world_session_mut().expect("world session");
        session
            .sim
            .world
            .local_skills
            .apply_learned_level(SKILL_NORMAL_ATTACK, 1);
        assert!(session.select_skill(SKILL_NORMAL_ATTACK));
        let _ = session.drain_outbound_packets();
    }
    host.tick(10);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    host
}

fn spawn_npc(host: &mut ScreenHost, dw_id: u32, kind: u8, camp: u8, name: &str, mps: (i32, i32)) {
    feed_s2c(
        host,
        &ServerPacket::NpcNormalSync(Box::new(S2cNpcNormalSync {
            id: dw_id,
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
            name: name.to_owned(),
        })),
    );
}

fn camera_at_local() -> IsometricCamera {
    IsometricCamera::with_focus(LOCAL_MPS.0, LOCAL_MPS.1, VIEWPORT.0, VIEWPORT.1)
}

fn left_down(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: pos,
    }
}

fn right_down(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseDown {
        button: MouseButton::Right,
        logical: pos,
    }
}

fn mouse_move(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseMove {
        logical: pos,
        physical: (f64::from(pos.0), f64::from(pos.1)),
    }
}

fn wheel(delta_y: f32) -> InputEvent {
    InputEvent::MouseWheel {
        delta_x: 0.0,
        delta_y,
    }
}

fn selected_dw_id(host: &ScreenHost) -> Option<u32> {
    let world = &host.world_session()?.sim.world;
    let key = world.selected_entity()?;
    world.get(key).map(|e| e.dw_id)
}

fn modified_right_click_at(
    host: &mut ScreenHost,
    modifier: Option<WinitKeyCode>,
    x: f64,
    y: f64,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> jx2_ui::ShellResult {
    let device_id = DeviceId::dummy();
    if let Some(key) = modifier {
        let _ = host.handle_keyboard_input(
            PhysicalKey::Code(key),
            ElementState::Pressed,
            false,
            None,
            now_ms,
            metrics,
        );
    }
    let _ = host.handle_window_event(
        &WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(x, y),
        },
        now_ms + 1,
        metrics,
    );
    let res = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: WinitMouseButton::Right,
        },
        now_ms + 2,
        metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Released,
            button: WinitMouseButton::Right,
        },
        now_ms + 3,
        metrics,
    );
    if let Some(key) = modifier {
        let _ = host.handle_keyboard_input(
            PhysicalKey::Code(key),
            ElementState::Released,
            false,
            None,
            now_ms + 4,
            metrics,
        );
    }
    res
}

fn ctrl_right_click_at(
    host: &mut ScreenHost,
    x: f64,
    y: f64,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> jx2_ui::ShellResult {
    modified_right_click_at(host, Some(WinitKeyCode::ControlLeft), x, y, now_ms, metrics)
}

fn shift_right_click_at(
    host: &mut ScreenHost,
    x: f64,
    y: f64,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> jx2_ui::ShellResult {
    modified_right_click_at(host, Some(WinitKeyCode::ShiftLeft), x, y, now_ms, metrics)
}

fn has_player_social_menu_drawn(host: &ScreenHost, now_ms: u32, metrics: &FixedMetrics) -> bool {
    host.draw_list(now_ms, metrics)
        .texts()
        .any(|t| t.widget == PLAYER_SOCIAL_MENU_DRAW_TAG)
}

#[test]
fn right_click_on_hostile_target_casts_in_range_or_chases_out_of_range() {
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();

    // Near hostile mob -> selects target and emits C2S 0x23 Attack command.
    let mut near_host = world_host(None);
    let near_mps = (LOCAL_MPS.0 + 40, LOCAL_MPS.1 + 20);
    spawn_npc(&mut near_host, 3201, 0, 2, "NearMob", near_mps);
    let near_pt = cam.world_to_screen(WorldMpsCoord::new(near_mps.0, near_mps.1, 0));

    let res = near_host.handle_input(&right_down((near_pt.x, near_pt.y - 20.0)), 100, &metrics);
    assert!(res.consumed);
    assert!(res.redraw);
    assert_eq!(selected_dw_id(&near_host), Some(3201));
    let outbound = near_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets();
    let attack = outbound
        .iter()
        .find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        })
        .unwrap_or_else(|| {
            panic!("in-range hostile right-click must emit Attack command, got {outbound:?}")
        });
    assert_eq!(attack.skill_id, SKILL_NORMAL_ATTACK);
    assert_eq!(attack.target, WireAttackTarget::EntityId(3201));

    // Out-of-range hostile mob -> selects target and emits chase move (C2S 0x23).
    let mut far_host = world_host(None);
    let far_mps = (LOCAL_MPS.0 + 280, LOCAL_MPS.1 + 120);
    spawn_npc(&mut far_host, 3202, 0, 2, "FarMob", far_mps);
    let far_pt = cam.world_to_screen(WorldMpsCoord::new(far_mps.0, far_mps.1, 0));

    let res_far = far_host.handle_input(&right_down((far_pt.x, far_pt.y - 20.0)), 200, &metrics);
    assert!(res_far.consumed);
    assert!(res_far.redraw);
    assert_eq!(selected_dw_id(&far_host), Some(3202));
    let outbound_far = far_host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets();
    assert!(
        outbound_far.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::MoveTo
        )),
        "out-of-range hostile right-click must emit chase MoveTo, got {outbound_far:?}"
    );
    assert!(
        !outbound_far.iter().any(|p| matches!(
            p,
            ClientPacket::NpcCommandSync(cmd) if cmd.cmd_kind == NpcCommandKind::Attack
        )),
        "out-of-range hostile right-click must not emit immediate Attack, got {outbound_far:?}"
    );
}

#[test]
fn right_click_on_empty_ground_emits_ground_targeted_cast() {
    let mut host = world_host(None);
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();
    let click_pos = (420.0, 310.0);
    let expected_ground = cam.screen_to_world(ScreenCoord::new(click_pos.0, click_pos.1), 0);

    // Right-click on empty ground within skill range -> ground-targeted C2S 0x23 Attack.
    let res = host.handle_input(&right_down(click_pos), 100, &metrics);
    assert!(res.consumed);
    assert!(res.redraw);
    assert_eq!(selected_dw_id(&host), None);
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    let attack = outbound
        .iter()
        .find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        })
        .unwrap_or_else(|| {
            panic!("empty ground right-click must emit ground-targeted Attack command, got {outbound:?}")
        });
    assert_eq!(attack.skill_id, SKILL_NORMAL_ATTACK);
    assert_eq!(
        attack.target,
        WireAttackTarget::GroundMps {
            x: expected_ground.x,
            y: expected_ground.y,
        }
    );
}

#[test]
fn ctrl_right_click_on_player_still_opens_player_social_menu() {
    let mut host = world_host(None);
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();
    let other_mps = (LOCAL_MPS.0 + 96, LOCAL_MPS.1 + 32);
    spawn_npc(&mut host, 2501, 5, 1, "OtherHero", other_mps);
    let pt = cam.world_to_screen(WorldMpsCoord::new(other_mps.0, other_mps.1, 0));

    let res = ctrl_right_click_at(
        &mut host,
        f64::from(pt.x),
        f64::from(pt.y - 20.0),
        100,
        &metrics,
    );
    assert!(res.consumed);
    assert!(has_player_social_menu_drawn(&host, 110, &metrics));
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "Ctrl+Right-click on player must open social menu instead of casting skill"
    );
}

#[test]
fn mouse_wheel_over_ui_does_not_zoom_while_viewport_wheel_and_script_zoom_clamp() {
    let panel = b"[Main]\n._WndType=WndWindow\nLeft=40\nTop=40\nWidth=160\nHeight=120\n\n\
                  [Btn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=30\n$Label=OK\n";
    let mut host = world_host(Some(panel));
    let metrics = FixedMetrics { per_char: 7 };
    let initial_zoom = host.world_camera().expect("world camera").zoom;

    // 1. MouseWheel while cursor is over a UI window must NOT change camera zoom.
    let _ = host.handle_input(&mouse_move((90.0, 65.0)), 100, &metrics);
    let _ = host.handle_input(&wheel(1.0), 110, &metrics);
    assert_eq!(host.world_camera().unwrap().zoom, initial_zoom);
    let _ = host.handle_input(&wheel(-1.0), 120, &metrics);
    assert_eq!(host.world_camera().unwrap().zoom, initial_zoom);

    // 2. MouseWheel over open viewport zooms in on positive delta and out on negative delta.
    let _ = host.handle_input(&mouse_move((500.0, 350.0)), 130, &metrics);
    let res_in = host.handle_input(&wheel(1.0), 140, &metrics);
    assert!(res_in.consumed);
    assert!(res_in.redraw);
    assert_eq!(host.world_camera().unwrap().zoom, initial_zoom + ZOOM_STEP);

    let res_out = host.handle_input(&wheel(-1.0), 150, &metrics);
    assert!(res_out.consumed);
    assert!(res_out.redraw);
    assert_eq!(host.world_camera().unwrap().zoom, initial_zoom);

    // Clamp at MAX_ZOOM via wheel.
    for i in 0..20 {
        let _ = host.handle_input(&wheel(1.0), 160 + i, &metrics);
    }
    assert_eq!(host.world_camera().unwrap().zoom, MAX_ZOOM);

    // Clamp at MIN_ZOOM via wheel.
    for i in 0..30 {
        let _ = host.handle_input(&wheel(-1.0), 200 + i, &metrics);
    }
    assert_eq!(host.world_camera().unwrap().zoom, MIN_ZOOM);

    // 3. ScriptHostCommand::ZoomIn / ZoomOut via Lua shortcut bindings also step & clamp zoom.
    let ini = "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F11\", \"\", \"Zoom([[in]])\")\n1=AddCommand(\"F12\", \"\", \"Zoom([[out]])\")\n";
    assert!(host.apply_shortcut_ini(ini).expect("apply zoom shortcuts"));

    let key_in = InputEvent::KeyDown {
        code: KeyCode::F11,
        is_repeat: false,
    };
    let key_out = InputEvent::KeyDown {
        code: KeyCode::F12,
        is_repeat: false,
    };

    let res_script_in = host.handle_input(&key_in, 300, &metrics);
    assert!(res_script_in.consumed);
    assert!(res_script_in.redraw);
    assert_eq!(host.world_camera().unwrap().zoom, MIN_ZOOM + ZOOM_STEP);

    let res_script_out = host.handle_input(&key_out, 310, &metrics);
    assert!(res_script_out.consumed);
    assert!(res_script_out.redraw);
    assert_eq!(host.world_camera().unwrap().zoom, MIN_ZOOM);

    // Clamp at MAX_ZOOM via script ZoomIn.
    for i in 0..25 {
        let _ = host.handle_input(&key_in, 320 + i, &metrics);
    }
    assert_eq!(host.world_camera().unwrap().zoom, MAX_ZOOM);

    // Clamp at MIN_ZOOM via script ZoomOut.
    for i in 0..25 {
        let _ = host.handle_input(&key_out, 360 + i, &metrics);
    }
    assert_eq!(host.world_camera().unwrap().zoom, MIN_ZOOM);
}

#[test]
fn normal_right_click_dismisses_open_player_menu_without_picking_or_casting() {
    let mut host = world_host(None);
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();

    let other_mps = (LOCAL_MPS.0 + 96, LOCAL_MPS.1 + 32);
    spawn_npc(&mut host, 2502, 5, 1, "OtherHero", other_mps);
    let mob_mps = (LOCAL_MPS.0 + 40, LOCAL_MPS.1 + 20);
    spawn_npc(&mut host, 3205, 0, 2, "NearMob", mob_mps);

    let other_pt = cam.world_to_screen(WorldMpsCoord::new(other_mps.0, other_mps.1, 0));
    let mob_pt = cam.world_to_screen(WorldMpsCoord::new(mob_mps.0, mob_mps.1, 0));

    let open_res = ctrl_right_click_at(
        &mut host,
        f64::from(other_pt.x),
        f64::from(other_pt.y - 20.0),
        100,
        &metrics,
    );
    assert!(open_res.consumed);
    assert!(has_player_social_menu_drawn(&host, 110, &metrics));

    // Normal Right-click while player_menu is open must only dismiss the menu.
    let dismiss_res = host.handle_input(&right_down((mob_pt.x, mob_pt.y - 20.0)), 120, &metrics);
    assert!(dismiss_res.consumed);
    assert!(dismiss_res.redraw);
    assert!(!has_player_social_menu_drawn(&host, 130, &metrics));
    assert_eq!(selected_dw_id(&host), None);
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "dismissing player_menu with normal right-click must not cast or attack"
    );

    // Subsequent normal Right-click on the mob selects and attacks it.
    let attack_res = host.handle_input(&right_down((mob_pt.x, mob_pt.y - 20.0)), 140, &metrics);
    assert!(attack_res.consumed);
    assert_eq!(selected_dw_id(&host), Some(3205));
    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    let attack = outbound
        .iter()
        .find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        })
        .unwrap_or_else(|| {
            panic!("follow-up right-click after menu dismissal must attack, got {outbound:?}")
        });
    assert_eq!(attack.target, WireAttackTarget::EntityId(3205));
}

#[test]
fn right_click_clears_left_world_move_held_for_both_normal_and_ctrl_branches() {
    let mut host = world_host(None);
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();
    let other_mps = (LOCAL_MPS.0 + 96, LOCAL_MPS.1 + 32);
    spawn_npc(&mut host, 2503, 5, 1, "OtherHero", other_mps);
    let other_pt = cam.world_to_screen(WorldMpsCoord::new(other_mps.0, other_mps.1, 0));

    // 1. Engage left_world_move_held, then issue normal viewport MouseDown Right.
    let _ = host.handle_input(&left_down((520.0, 360.0)), 100, &metrics);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    let _ = host.handle_input(&right_down((420.0, 310.0)), 120, &metrics);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    // Advance past 100ms hold-move debounce and move mouse without Left MouseUp.
    let _ = host.handle_input(&mouse_move((560.0, 380.0)), 300, &metrics);
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "normal right-click must clear left_world_move_held"
    );

    // 2. Engage left_world_move_held again, then issue Ctrl+Right-click to open player menu.
    let _ = host.handle_input(&left_down((520.0, 360.0)), 400, &metrics);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    let open_res = ctrl_right_click_at(
        &mut host,
        f64::from(other_pt.x),
        f64::from(other_pt.y - 20.0),
        420,
        &metrics,
    );
    assert!(open_res.consumed);
    assert!(has_player_social_menu_drawn(&host, 430, &metrics));
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    let _ = host.handle_input(&mouse_move((560.0, 380.0)), 600, &metrics);
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "Ctrl+right-click must clear left_world_move_held"
    );
}

#[test]
fn right_click_blocked_over_ui_and_world_map_and_selects_friendly_npc_without_action() {
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();

    let mob_mps = (LOCAL_MPS.0 + 40, LOCAL_MPS.1 + 20);
    let mob_pt = cam.world_to_screen(WorldMpsCoord::new(mob_mps.0, mob_mps.1, 0));
    let mob_click = (mob_pt.x, mob_pt.y - 20.0);

    // 1. Right-click over an open UI panel overlapping BlockedMob must not cast or select.
    let panel_left = (mob_click.0.round() as i32) - 40;
    let panel_top = (mob_click.1.round() as i32) - 25;
    let panel = format!(
        "[Main]\n._WndType=WndWindow\nLeft={panel_left}\nTop={panel_top}\nWidth=160\nHeight=120\n\n\
         [Btn]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=30\n$Label=OK\n"
    );
    let mut ui_host = world_host(Some(panel.as_bytes()));
    spawn_npc(&mut ui_host, 3210, 0, 2, "BlockedMob", mob_mps);
    assert!(
        ui_host
            .shell()
            .is_input_consumed_at(jx2_ui::PointI::from(mob_click)),
        "test panel must overlap BlockedMob click target"
    );

    let _ = ui_host.handle_input(&right_down(mob_click), 100, &metrics);
    assert_eq!(selected_dw_id(&ui_host), None);
    assert!(
        ui_host
            .world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "right-click over UI panel must not emit world combat commands"
    );

    // 2. Right-click while world_map is open (Tab) must not select or cast.
    let mut host = world_host(None);
    spawn_npc(&mut host, 3210, 0, 2, "BlockedMob", mob_mps);
    let npc_mps = (LOCAL_MPS.0 - 60, LOCAL_MPS.1 + 20);
    spawn_npc(&mut host, 3301, 6, 1, "FriendlyDialoger", npc_mps);
    let npc_pt = cam.world_to_screen(WorldMpsCoord::new(npc_mps.0, npc_mps.1, 0));

    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Tab,
            is_repeat: false,
        },
        120,
        &metrics,
    );
    let _ = host.handle_input(&right_down(mob_click), 130, &metrics);
    assert_eq!(selected_dw_id(&host), None);
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "right-click while world_map is open must not select or cast"
    );
    // Close world_map via Tab.
    let _ = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Tab,
            is_repeat: false,
        },
        140,
        &metrics,
    );

    // 3. With a TargetType = 0 (EntityOnly) skill bound, right-click on a friendly/dialoger NPC selects it without attack, chase, or talk.
    {
        let session = host.world_session_mut().unwrap();
        session.sim.world.local_skills.apply_learned_level(108, 1);
        assert!(session.select_right_skill(108, Some(1)));
    }
    let friendly_res = host.handle_input(&right_down((npc_pt.x, npc_pt.y - 20.0)), 160, &metrics);
    assert!(friendly_res.consumed);
    assert!(friendly_res.redraw);
    assert_eq!(selected_dw_id(&host), Some(3301));
    assert!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .is_empty(),
        "right-click on friendly/dialoger NPC must select without attack, chase, or talk"
    );
}

fn equip_gloves_and_select_skill_107(host: &mut ScreenHost) {
    let gloves = {
        let session = host.world_session().unwrap();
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
    feed_s2c(
        host,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9101,
            gloves.genre,
            gloves.detail,
            gloves.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
        ))),
    );
    {
        let session = host.world_session_mut().unwrap();
        session.sim.world.local_skills.apply_learned_level(107, 1);
        assert!(session.select_right_skill(107, Some(1)));
    }
}

#[test]
fn right_click_friendly_npc_with_target_type_2_skill_falls_back_to_clamped_ground_cast() {
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();
    let mut host = world_host(None);
    equip_gloves_and_select_skill_107(&mut host);

    let npc_mps = (LOCAL_MPS.0 + 160, LOCAL_MPS.1);
    spawn_npc(&mut host, 3301, 6, 1, "FriendlyDialoger", npc_mps);
    let npc_pt = cam.world_to_screen(WorldMpsCoord::new(npc_mps.0, npc_mps.1, 0));

    let res = host.handle_input(&right_down((npc_pt.x, npc_pt.y - 20.0)), 160, &metrics);
    assert!(res.consumed);
    assert!(res.redraw);
    assert_eq!(selected_dw_id(&host), None);

    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    let attack = outbound
        .iter()
        .find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        })
        .unwrap_or_else(|| {
            panic!("right-click on friendly NPC with TargetType=2 skill 107 must fall back to ground cast, got {outbound:?}")
        });
    assert_eq!(attack.skill_id, 107);
    match attack.target {
        WireAttackTarget::GroundMps { x, y } => {
            let dx = i64::from(x) - i64::from(LOCAL_MPS.0);
            let dy = i64::from(y) - i64::from(LOCAL_MPS.1);
            assert!(
                dx * dx + dy * dy <= 96 * 96,
                "ground fallback must be clamped within 96 MPS UseRange, got ({x}, {y})"
            );
        }
        other => panic!("expected GroundMps target, got {other:?}"),
    }
}

#[test]
fn right_click_overlapping_friendly_npc_in_front_of_hostile_mob_with_target_type_2_attacks_mob() {
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();
    let mut host = world_host(None);
    equip_gloves_and_select_skill_107(&mut host);

    // Friendly NPC stands in front of (higher screen Y) an overlapping hostile mob.
    let mob_mps = (LOCAL_MPS.0 + 48, LOCAL_MPS.1 + 16);
    let friendly_mps = (LOCAL_MPS.0 + 48, LOCAL_MPS.1 + 24);
    spawn_npc(&mut host, 3209, 0, 2, "OverlappedMob", mob_mps);
    spawn_npc(&mut host, 3302, 6, 1, "FrontFriendly", friendly_mps);

    let mob_pt = cam.world_to_screen(WorldMpsCoord::new(mob_mps.0, mob_mps.1, 0));
    let friendly_pt = cam.world_to_screen(WorldMpsCoord::new(friendly_mps.0, friendly_mps.1, 0));
    assert!(
        friendly_pt.y > mob_pt.y,
        "friendly NPC must project in front of hostile mob (friendly_y={}, mob_y={})",
        friendly_pt.y,
        mob_pt.y
    );

    let click_pos = (mob_pt.x, mob_pt.y - 20.0);
    let pointer = PointI::new(click_pos.0.round() as i32, click_pos.1.round() as i32);
    {
        let session = host.world_session().unwrap();
        assert_eq!(
            pick_world_entity(session, &cam, pointer),
            Some(3302),
            "unfiltered pick must prefer the front-most friendly NPC"
        );
        assert_eq!(
            pick_world_entity_for_right_skill(session, &cam, pointer),
            Some(3209),
            "TargetType=2 right-skill pick must look through friendly NPC to hostile mob"
        );
    }

    let res = host.handle_input(&right_down(click_pos), 160, &metrics);
    assert!(res.consumed);
    assert!(res.redraw);
    assert_eq!(selected_dw_id(&host), Some(3209));

    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    let attack = outbound
        .iter()
        .find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        })
        .unwrap_or_else(|| {
            panic!("right-click with TargetType=2 skill 107 over overlapped friendly/hostile must attack mob, got {outbound:?}")
        });
    assert_eq!(attack.skill_id, 107);
    assert_eq!(attack.target, WireAttackTarget::EntityId(3209));
}

#[test]
fn right_click_inside_legacy_chat_room_list_casts_right_skill_while_scroll_and_input_work() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping legacy chat penetrability test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    // Equip gloves and bind ID = 107 (Ba Vuong Quyen) to right_skill.
    let gloves = {
        let session = h.host.world_session().expect("world session");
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
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9201,
            gloves.genre,
            gloves.detail,
            gloves.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
        ))),
    );
    {
        let session = h.host.world_session_mut().expect("world session");
        if let Some(local_key) = session.sim.world.local_player {
            if let Some(player) = session.sim.world.get_mut(local_key) {
                player.vital_sync.max_mana = Some(100);
                player.vital_sync.mana = Some(100);
            }
        }
        session.sim.world.local_skills.apply_learned_level(107, 1);
        assert!(session.select_right_skill(107, Some(1)));
        let _ = session.drain_outbound_packets();
    }

    // Deliver enough chat lines so ChatRoom_List has scrollback (> MAX_VISIBLE_LINES).
    for i in 0..16 {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
                channel_id: 1,
                sender: format!("Tester{i}"),
                message: format!("Line {i}"),
            }),
        );
    }

    let (list_center, input_center) = {
        let chat = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_CHAT_PANEL_HASH)
            .expect("0x181bce67 chat panel must be open");
        let list_w = chat
            .tree
            .widget(chat.tree.find("ChatRoom_List").expect("ChatRoom_List"))
            .expect("ChatRoom_List widget");
        let input_w = chat
            .tree
            .widget(chat.tree.find("InputEdit").expect("InputEdit"))
            .expect("InputEdit widget");
        (list_w.absolute.center(), input_w.absolute.center())
    };

    // 1. MouseDown::Right inside ChatRoom_List passes through to MouseForce1 and queues C2S 0x23 (cmd = 3).
    let right_pos = (list_center.x as f32, list_center.y as f32);
    let right_res = h
        .host
        .handle_input(&right_down(right_pos), h.now_ms, &metrics);
    assert!(right_res.consumed);
    assert!(right_res.redraw);

    let outbound = h
        .host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets();
    let attack = outbound
        .iter()
        .find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        })
        .unwrap_or_else(|| {
            panic!("right-click inside ChatRoom_List must queue C2S 0x23 (cmd=3), got {outbound:?}")
        });
    assert_eq!(attack.skill_id, 107);

    // 2. Mouse wheel over ChatRoom_List scrolls chat without zooming the camera.
    let zoom_before = h.host.world_camera().expect("world camera").zoom;
    let dl_before = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        dl_before.texts().any(|t| t.text.contains("Line 15")),
        "latest chat line must be visible before scrolling up"
    );
    assert!(
        !dl_before.texts().any(|t| t.text.contains("Line 9")),
        "earlier chat line must be scrolled off before wheel input"
    );

    let _ = h
        .host
        .handle_input(&mouse_move(right_pos), h.now_ms, &metrics);
    let scroll_res = h.host.handle_input(&wheel(1.0), h.now_ms, &metrics);
    assert!(
        scroll_res.consumed && scroll_res.redraw,
        "mouse wheel over ChatRoom_List must still scroll chat"
    );
    assert_eq!(
        h.host.world_camera().expect("world camera").zoom,
        zoom_before,
        "mouse wheel over ChatRoom_List must not zoom world camera"
    );
    let dl_after = h.host.draw_list(h.now_ms, &metrics);
    assert!(
        !dl_after.texts().any(|t| t.text.contains("Line 15")),
        "latest chat line must scroll out after wheel(1.0)"
    );
    assert!(
        dl_after.texts().any(|t| t.text.contains("Line 9")),
        "earlier chat line must appear after wheel(1.0)"
    );

    // 3. Clicking InputEdit still focuses chat input.
    let input_pos = (input_center.x as f32, input_center.y as f32);
    let _ = h
        .host
        .handle_input(&left_down(input_pos), h.now_ms, &metrics);
    assert!(
        h.host.shell().has_focused_edit(),
        "clicking InputEdit must still focus chat input"
    );
}

#[test]
fn shift_right_click_repeats_attack_while_plain_right_click_is_single_shot() {
    let metrics = FixedMetrics { per_char: 7 };
    let cam = camera_at_local();
    let mut host = world_host(None);
    let mob_id = 3215;
    let mob_mps = (LOCAL_MPS.0 + 40, LOCAL_MPS.1 + 20);
    spawn_npc(&mut host, mob_id, 0, 2, "ShiftTestMob", mob_mps);
    let mob_pt = cam.world_to_screen(WorldMpsCoord::new(mob_mps.0, mob_mps.1, 0));
    let click_x = f64::from(mob_pt.x);
    let click_y = f64::from(mob_pt.y - 20.0);

    // 1. Plain right-click routes to MouseForce1 (single-shot, no repeat).
    let plain_res = modified_right_click_at(&mut host, None, click_x, click_y, 100, &metrics);
    assert!(plain_res.consumed);
    assert!(plain_res.redraw);
    assert_eq!(selected_dw_id(&host), Some(mob_id));
    let plain_outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    let plain_attack = plain_outbound
        .iter()
        .find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        })
        .unwrap_or_else(|| {
            panic!("plain right-click must emit initial Attack, got {plain_outbound:?}")
        });
    assert_eq!(plain_attack.skill_id, SKILL_NORMAL_ATTACK);
    assert_eq!(plain_attack.target, WireAttackTarget::EntityId(mob_id));

    let mut now = Instant::now();
    let tick_dt = Duration::from_millis(56);
    {
        let session = host.world_session_mut().unwrap();
        for _ in 0..45 {
            now += tick_dt;
            let _ = session.update_simulated(tick_dt, now, &cam);
            let packets = session.drain_outbound_packets();
            assert!(
                !packets.iter().any(|p| matches!(
                    p,
                    ClientPacket::NpcCommandSync(cmd) if cmd.decode_attack().is_some()
                )),
                "plain right-click through ScreenHost must not auto-repeat"
            );
        }
    }

    // 2. Shift+right-click routes to MouseForce1Continue (retains auto-attack and repeats).
    let shift_res = shift_right_click_at(&mut host, click_x, click_y, 200, &metrics);
    assert!(shift_res.consumed);
    assert!(shift_res.redraw);
    assert_eq!(selected_dw_id(&host), Some(mob_id));
    let shift_outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    let shift_attack = shift_outbound
        .iter()
        .find_map(|p| match p {
            ClientPacket::NpcCommandSync(cmd) => cmd.decode_attack(),
            _ => None,
        })
        .unwrap_or_else(|| {
            panic!("Shift+right-click must emit initial Attack, got {shift_outbound:?}")
        });
    assert_eq!(shift_attack.skill_id, SKILL_NORMAL_ATTACK);
    assert_eq!(shift_attack.target, WireAttackTarget::EntityId(mob_id));

    let mut repeated = false;
    {
        let session = host.world_session_mut().unwrap();
        for _ in 0..45 {
            now += tick_dt;
            let _ = session.update_simulated(tick_dt, now, &cam);
            let packets = session.drain_outbound_packets();
            if packets.iter().any(|p| {
                matches!(
                    p,
                    ClientPacket::NpcCommandSync(cmd)
                        if cmd.decode_attack().is_some_and(|a| {
                            a.skill_id == SKILL_NORMAL_ATTACK
                                && a.target == WireAttackTarget::EntityId(mob_id)
                        })
                )
            }) {
                repeated = true;
                break;
            }
        }
    }
    assert!(
        repeated,
        "Shift+right-click through ScreenHost must auto-repeat without extra clicks"
    );
}

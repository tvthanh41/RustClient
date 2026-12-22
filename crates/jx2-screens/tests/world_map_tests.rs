use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_nav::{AutoMoveState, BarrierResult, MapRegionRect, ObstacleGrid, WorldPathGraph};
use jx2_protocol::npc::{C2sNpcCommandSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ClientPacket, ProtocolDispatcher, ServerPacket};
use jx2_render::map_data::ObstacleKind;
use jx2_screens::host::{
    world_item_layouts, ScreenHost, LEGACY_CLIENT_PAKS, LEGACY_MINIMAP_HASH,
    LEGACY_REGIONAL_MAP_HASH, LEGACY_WORLD_MAP_HASH,
};
use jx2_ui::render::PakSpriteSource;
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, LayoutLoader, PointI, RectI,
    ShellResult, SpriteKey, UiQuad, UiTextCmd, WidgetId,
};
use jx2_vfs::{
    hash_bytes, FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK, PAK_HEADER_SIZE,
};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{DeviceId, ElementState, MouseButton as WinitMouseButton, WindowEvent};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const WORLD_MAP_WIDGET: WidgetId = WidgetId::new(u32::MAX, 2);
const MAP_BUTTON_WIDGET: WidgetId = WidgetId::new(u32::MAX, 3);
const MAP_BUTTON_CLOSED: [u8; 4] = [34, 52, 68, 240];
const MAP_BUTTON_OPEN: [u8; 4] = [47, 91, 83, 255];

fn item_vfs() -> Arc<VirtualFileSystem> {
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

fn world_host(vfs: &Arc<VirtualFileSystem>) -> ScreenHost {
    world_host_with_window(vfs, None)
}

fn world_host_with_window(vfs: &Arc<VirtualFileSystem>, window: Option<LayoutDoc>) -> ScreenHost {
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut layouts = world_item_layouts();
    let window_hash = window.as_ref().map(|doc| doc.hash);
    layouts.extend(window);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(layouts),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    if let Some(hash) = window_hash {
        assert!(shell.open(hash));
    }
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    host
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly"
    );
}

fn player_normal(host: &mut ScreenHost, player_id: u32, map_x: i32, map_y: i32) {
    feed_s2c(
        host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 40,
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
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x,
            map_y,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: format!("Player{player_id}"),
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
    let _ = host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets();
}

fn world_map_quads(list: &DrawList) -> Vec<&UiQuad> {
    list.items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Quad(quad)
                if quad.key == SpriteKey::SOLID && quad.widget == WORLD_MAP_WIDGET =>
            {
                Some(quad)
            }
            _ => None,
        })
        .collect()
}

fn map_button_quad(list: &DrawList) -> Option<&UiQuad> {
    list.quads().find(|quad| quad.widget == MAP_BUTTON_WIDGET)
}

fn map_button_label(list: &DrawList) -> Option<&UiTextCmd> {
    list.texts().find(|text| text.widget == MAP_BUTTON_WIDGET)
}

fn assert_map_state(list: &DrawList, open: bool) {
    assert_eq!(!world_map_quads(list).is_empty(), open);
    let tint = if open {
        MAP_BUTTON_OPEN
    } else {
        MAP_BUTTON_CLOSED
    };
    assert_eq!(map_button_quad(list).expect("map button").tint, tint);
}

fn move_pointer(host: &mut ScreenHost, point: PointI, now_ms: u32, metrics: &FixedMetrics) {
    host.handle_window_event(
        &WindowEvent::CursorMoved {
            device_id: DeviceId::dummy(),
            position: PhysicalPosition::new(f64::from(point.x), f64::from(point.y)),
        },
        now_ms,
        metrics,
    );
}

fn left_button(
    host: &mut ScreenHost,
    state: ElementState,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> ShellResult {
    host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id: DeviceId::dummy(),
            state,
            button: WinitMouseButton::Left,
        },
        now_ms,
        metrics,
    )
}

fn press_key(host: &mut ScreenHost, code: KeyCode, now_ms: u32, metrics: &FixedMetrics) {
    host.handle_input(
        &InputEvent::KeyDown {
            code,
            is_repeat: false,
        },
        now_ms,
        metrics,
    );
}

fn install_obstacle_grid(host: &mut ScreenHost) {
    let session = host.world_session_mut().expect("world session");
    let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(0, 0, 3, 0));
    for rx in 0..=3 {
        grid.insert_raw_region(RegionCoord::new(rx, 0), [[0u8; 32]; 16]);
    }
    session.sim.world.obstacle_grid = Some(grid);
    assert_eq!(
        session.active_map_mps_bounds(),
        Some(((0, 0), (2048, 1024)))
    );
}

#[test]
fn tab_map_projects_click_to_automove() {
    let metrics = FixedMetrics { per_char: 7 };
    let vfs = item_vfs();
    let mut host = world_host(&vfs);

    player_normal(&mut host, 1001, 128, 128);
    install_obstacle_grid(&mut host);

    assert!(world_map_quads(&host.draw_list(0, &metrics)).is_empty());

    // Non-repeat Tab opens overlay.
    let tab_open = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Tab,
            is_repeat: false,
        },
        1,
        &metrics,
    );
    assert!(tab_open.consumed);
    assert!(tab_open.redraw);
    let list_open = host.draw_list(2, &metrics);
    let quads_open = world_map_quads(&list_open);
    assert_eq!(quads_open.len(), 2);
    assert_eq!(quads_open[0].dst, RectI::new(200, 200, 400, 200));

    // Repeat Tab leaves overlay open.
    let tab_repeat = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Tab,
            is_repeat: true,
        },
        3,
        &metrics,
    );
    assert!(!tab_repeat.consumed);
    assert_eq!(world_map_quads(&host.draw_list(4, &metrics)).len(), 2);

    // Click outside panel_rect passes through to world click-to-move (C2S 0x23) without setting last_dest.
    let outside = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (50.0, 50.0),
        },
        5,
        &metrics,
    );
    assert!(!outside.consumed);
    assert!(outside.redraw);
    let outside_packets = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(outside_packets.len(), 1);
    assert!(matches!(
        outside_packets[0],
        ClientPacket::NpcCommandSync(C2sNpcCommandSync { .. })
    ));
    assert_eq!(world_map_quads(&host.draw_list(5, &metrics)).len(), 2);
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (50.0, 50.0),
        },
        6,
        &metrics,
    );
    // Advance simulation past the C2S 0x23 move-command debounce before clicking inside panel_rect.
    for step in 1..=10 {
        host.tick(6 + step * 60);
    }

    // Click inside at (300, 250) -> offset (100, 50) -> MPS (512, 256).
    let inside = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (300.0, 250.0),
        },
        650,
        &metrics,
    );
    assert!(inside.consumed);
    assert!(inside.redraw);
    let packets = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(packets.len(), 1);
    assert!(matches!(
        packets[0],
        ClientPacket::NpcCommandSync(C2sNpcCommandSync { .. })
    ));

    let list_dest = host.draw_list(7, &metrics);
    let quads_with_dest = world_map_quads(&list_dest);
    assert_eq!(quads_with_dest.len(), 3);
    assert_eq!(quads_with_dest[2].dst, RectI::new(298, 248, 5, 5));

    // Fresh Escape closes overlay without opening SYSTEM_MENU_HASH.
    let esc = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        8,
        &metrics,
    );
    assert!(esc.consumed);
    assert!(esc.redraw);
    assert!(host.shell().screens().is_empty());
    assert!(world_map_quads(&host.draw_list(9, &metrics)).is_empty());
}

#[test]
fn minimap_map_control_shares_tab_state_and_respects_shell_input() {
    let metrics = FixedMetrics { per_char: 7 };
    let vfs = item_vfs();
    let mut host = world_host(&vfs);
    let unbound = host.draw_list(0, &metrics);
    assert!(map_button_quad(&unbound).is_none());
    assert!(map_button_label(&unbound).is_none());

    player_normal(&mut host, 1001, 128, 128);
    let initial = host.draw_list(1, &metrics);
    let expected = RectI::new(684, 120, 100, 24);
    let quad = map_button_quad(&initial).expect("map button");
    assert_eq!(quad.key, SpriteKey::SOLID);
    assert_eq!(quad.dst, expected);
    assert_eq!(quad.scissor, expected);
    let label = map_button_label(&initial).expect("map button label");
    assert_eq!(label.text.as_ref(), "Map");
    assert_eq!(label.rect, expected);
    assert_eq!(label.scissor, expected);
    assert_map_state(&initial, false);

    let center = quad.dst.center();
    move_pointer(&mut host, center, 2, &metrics);
    let press = left_button(&mut host, ElementState::Pressed, 3, &metrics);
    assert!(press.consumed && press.redraw);
    assert_map_state(&host.draw_list(3, &metrics), true);
    left_button(&mut host, ElementState::Released, 4, &metrics);
    assert_map_state(&host.draw_list(4, &metrics), true);

    press_key(&mut host, KeyCode::Tab, 5, &metrics);
    assert_map_state(&host.draw_list(5, &metrics), false);
    press_key(&mut host, KeyCode::Tab, 6, &metrics);
    assert_map_state(&host.draw_list(6, &metrics), true);
    let press = left_button(&mut host, ElementState::Pressed, 7, &metrics);
    assert!(press.consumed && press.redraw);
    assert_map_state(&host.draw_list(7, &metrics), false);
    left_button(&mut host, ElementState::Released, 8, &metrics);
    assert_map_state(&host.draw_list(8, &metrics), false);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    press_key(&mut host, KeyCode::Escape, 9, &metrics);
    assert!(host.shell().has_modal());
    left_button(&mut host, ElementState::Pressed, 10, &metrics);
    assert_map_state(&host.draw_list(10, &metrics), false);
    left_button(&mut host, ElementState::Released, 11, &metrics);
    press_key(&mut host, KeyCode::Escape, 12, &metrics);
    press_key(&mut host, KeyCode::Enter, 13, &metrics);
    assert!(host.shell().has_focused_edit());
    left_button(&mut host, ElementState::Pressed, 14, &metrics);
    assert_map_state(&host.draw_list(14, &metrics), false);
    left_button(&mut host, ElementState::Released, 15, &metrics);

    if host.shell().has_focused_edit() {
        press_key(&mut host, KeyCode::Escape, 16, &metrics);
    }
    assert!(!host.shell().has_modal());
    assert!(!host.shell().has_focused_edit());
    press_key(&mut host, KeyCode::Tab, 17, &metrics);
    host.handle_window_event(
        &WindowEvent::Resized(PhysicalSize::new(320, 320)),
        18,
        &metrics,
    );
    install_obstacle_grid(&mut host);
    let narrow = host.draw_list(18, &metrics);
    assert_map_state(&narrow, true);
    let button = map_button_quad(&narrow).expect("map button in narrow viewport");
    assert_eq!(button.dst, RectI::new(204, 120, 100, 24));
    let center = button.dst.center();
    let map_quads = world_map_quads(&narrow);
    assert!(map_quads[0].dst.contains(center));

    press_key(&mut host, KeyCode::Enter, 19, &metrics);
    assert!(host.shell().has_focused_edit());
    assert!(!host.shell().is_input_consumed_at(center));
    move_pointer(&mut host, center, 20, &metrics);
    left_button(&mut host, ElementState::Pressed, 21, &metrics);
    let after_press = host.draw_list(21, &metrics);
    assert_map_state(&after_press, true);
    assert_eq!(world_map_quads(&after_press), map_quads);
    left_button(&mut host, ElementState::Released, 22, &metrics);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    host.handle_window_event(
        &WindowEvent::Resized(PhysicalSize::new(800, 120)),
        23,
        &metrics,
    );
    let clipped = host.draw_list(23, &metrics);
    assert!(map_button_quad(&clipped).is_none());
    assert!(map_button_label(&clipped).is_none());
}

#[test]
fn minimap_map_control_yields_to_overlapping_shell_window() {
    let metrics = FixedMetrics { per_char: 7 };
    let window = parse_layout(
        b"[Main]\n._WndType=WndWindow\nLeft=684\nTop=120\nWidth=100\nHeight=24\n\n\
          [Button]\n._WndType=WndLabeledBtn\n._Parent=Main\nLeft=0\nTop=0\nWidth=100\nHeight=24\n$Label=Test\n",
        0xa0d0_5020,
    );
    let vfs = item_vfs();
    let mut host = world_host_with_window(&vfs, Some(window));
    player_normal(&mut host, 1001, 128, 128);

    let center = PointI::new(734, 132);
    assert!(!host.shell().has_modal());
    assert!(!host.shell().has_focused_edit());
    assert!(host.shell().is_input_consumed_at(center));
    move_pointer(&mut host, center, 1, &metrics);
    assert!(left_button(&mut host, ElementState::Pressed, 2, &metrics).consumed);
    left_button(&mut host, ElementState::Released, 3, &metrics);
    assert_map_state(&host.draw_list(3, &metrics), false);
}

#[test]
fn legacy_world_map_click_starts_cross_map_plan_cancels_drag_and_esc_cancels() {
    let metrics = FixedMetrics { per_char: 7 };
    let vfs = item_vfs();
    // Real `\settings\map_links.ini` `[0]` entry 1: `1_pos=170,66`, `1_size=76,19`, `1_target=506`.
    let links_bytes = vfs
        .read_file(r"\settings\map_links.ini")
        .expect("real client \\settings\\map_links.ini must exist");
    let links_text = String::from_utf8_lossy(&links_bytes);
    assert!(
        links_text.contains("1_pos=170,66") && links_text.contains("1_target=506"),
        "expected real map_links.ini [0] entry 1 (170,66 -> map 506)"
    );
    let target_map_id: u16 = 506;
    let (marker_x, marker_y) = (170 + 76 / 2, 66 + 19 / 2);

    let world_map_window = parse_layout(
        b"[WorldMap]\n._WndType=WndImage\nLeft=0\nTop=0\nWidth=800\nHeight=600\nMoveable=1\n",
        LEGACY_WORLD_MAP_HASH,
    );
    let mut host = world_host_with_window(&vfs, Some(world_map_window));

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    player_normal(&mut host, 1001, 128, 128);
    install_obstacle_grid(&mut host);

    let graph_tsv = format!(
        "SourceMapId\tTargetMapId\tType\tSourceScriptFile\tPosition_0\n\
         100\t{target_map_id}\t3\t\\script\\trap\\100_{target_map_id}.lua\t20;10\n"
    );
    let graph = WorldPathGraph::parse(&graph_tsv, None).expect("parse fixture graph");
    host.world_session_mut().unwrap().attach_world_path(graph);

    let initial_rect = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_WORLD_MAP_HASH)
        .and_then(|s| s.tree.widget(s.root).map(|w| w.absolute))
        .expect("LEGACY_WORLD_MAP_HASH must be open");
    let click_x = (initial_rect.x + marker_x) as f32;
    let click_y = (initial_rect.y + marker_y) as f32;

    // Click map marker on open LEGACY_WORLD_MAP_HASH (`0xbeade0c7`).
    let click = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (click_x, click_y),
        },
        1,
        &metrics,
    );
    assert!(click.consumed);
    assert!(click.redraw);

    // Drag and mouse capture on the moveable WorldMap root must be cancelled on marker click.
    {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_WORLD_MAP_HASH)
            .expect("LEGACY_WORLD_MAP_HASH stays open after marker click");
        assert_eq!(screen.tree.captured(), None);
        assert_eq!(screen.tree.pressed(), None);
    }
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (f64::from(click_x + 40.0), f64::from(click_y + 30.0)),
            logical: (click_x + 40.0, click_y + 30.0),
        },
        2,
        &metrics,
    );
    let after_move_rect = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_WORLD_MAP_HASH)
        .and_then(|s| s.tree.widget(s.root).map(|w| w.absolute))
        .expect("LEGACY_WORLD_MAP_HASH still open");
    assert_eq!(
        after_move_rect, initial_rect,
        "marker click must cancel root drag so subsequent cursor movement does not drag the window"
    );

    let session = host.world_session_mut().unwrap();
    assert!(session.has_active_cross_map_plan());
    assert_eq!(
        session.auto_move.cross_map_plan().unwrap().final_dest_mps,
        None
    );
    assert!(session
        .drain_outbound_packets()
        .iter()
        .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))));

    // First Esc closes LEGACY_WORLD_MAP_HASH; second Esc cancels active CrossMapPlan before System Menu.
    let esc_close_map = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        3,
        &metrics,
    );
    assert!(esc_close_map.consumed);
    assert_eq!(esc_close_map.closed, Some(LEGACY_WORLD_MAP_HASH));
    assert!(host
        .world_session_mut()
        .unwrap()
        .has_active_cross_map_plan());

    let esc_cancel = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::Escape,
            is_repeat: false,
        },
        4,
        &metrics,
    );
    assert!(esc_cancel.consumed);
    assert_eq!(esc_cancel.opened, None);
    assert!(!host
        .world_session_mut()
        .unwrap()
        .has_active_cross_map_plan());
    assert!(host.shell().screens().is_empty());

    // Re-open LEGACY_WORLD_MAP_HASH, click the map marker again, and verify map-only arrival
    // completes cleanly on target_map_id without issuing a bogus walk to (0, 0).
    let reopen = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::KeyG,
            is_repeat: false,
        },
        5,
        &metrics,
    );
    assert_eq!(reopen.opened, Some(LEGACY_WORLD_MAP_HASH));
    let click_again = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (click_x, click_y),
        },
        6,
        &metrics,
    );
    assert!(click_again.consumed);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: u32::from(target_map_id),
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    install_obstacle_grid(&mut host);
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 40,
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
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 640,
            map_y: 640,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Player1001".to_owned(),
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
    let session = host.world_session_mut().unwrap();
    assert!(!session.has_active_cross_map_plan());
    assert_eq!(session.auto_move.state(), AutoMoveState::Idle);
    assert!(
        session
            .drain_outbound_packets()
            .iter()
            .all(|p| !matches!(p, ClientPacket::NpcCommandSync(_))),
        "LEGACY_WORLD_MAP_HASH map-only arrival must not emit a bogus walk to (0, 0)"
    );
}

fn build_synthetic_pak(entries: &[(&[u8], Vec<u8>)]) -> PakArchive {
    let mut records: Vec<(u32, Vec<u8>)> = entries
        .iter()
        .map(|(path, data)| (hash_bytes(path), data.clone()))
        .collect();
    records.sort_by_key(|(hash, _)| *hash);

    let data_offset = PAK_HEADER_SIZE as u32;
    let mut blob = vec![0u8; PAK_HEADER_SIZE];
    let mut index_entries: Vec<(u32, u32, u32)> = Vec::with_capacity(records.len());

    for (hash, data) in &records {
        let offset = blob.len() as u32;
        blob.extend_from_slice(data);
        index_entries.push((*hash, offset, data.len() as u32));
    }

    let index_offset = blob.len() as u32;
    for (hash, offset, size) in &index_entries {
        blob.extend_from_slice(&hash.to_le_bytes());
        blob.extend_from_slice(&offset.to_le_bytes());
        blob.extend_from_slice(&size.to_le_bytes());
        blob.extend_from_slice(&size.to_le_bytes());
    }

    blob[0..4].copy_from_slice(&MAGIC_PACK.to_le_bytes());
    blob[4..8].copy_from_slice(&(records.len() as u32).to_le_bytes());
    blob[8..12].copy_from_slice(&index_offset.to_le_bytes());
    blob[12..16].copy_from_slice(&data_offset.to_le_bytes());

    PakArchive::from_bytes(blob).expect("valid synthetic PAK")
}

fn build_region_c_bytes(blocked_cells: &[(usize, usize, i32)]) -> Vec<u8> {
    let mut section0 = vec![0u8; 16 * 32 * 4];
    for &(cx, cy, raw) in blocked_cells {
        let idx = (cx * 32 + cy) * 4;
        section0[idx..idx + 4].copy_from_slice(&raw.to_le_bytes());
    }

    let mut out = Vec::with_capacity(4 + 8 + section0.len());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(section0.len() as u32).to_le_bytes());
    out.extend_from_slice(&section0);
    out
}

fn build_open_extracted_map_bytes(bounds: MapRegionRect) -> Vec<u8> {
    let (width, height) = bounds.grid_dimensions().expect("valid bounds");
    let total_cells = (width as usize) * (height as usize);
    let mut out = Vec::with_capacity(20 + total_cells * 2 + 6);
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&bounds.left.to_le_bytes());
    out.extend_from_slice(&bounds.top.to_le_bytes());
    out.extend_from_slice(&bounds.right.to_le_bytes());
    out.extend_from_slice(&bounds.bottom.to_le_bytes());
    for _ in 0..total_cells {
        out.extend_from_slice(&0i16.to_le_bytes());
    }
    out.extend_from_slice(&0i16.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out
}

fn synthetic_10x10_extracted_map_vfs(extracted_bounds: MapRegionRect) -> Arc<VirtualFileSystem> {
    let pak = build_synthetic_pak(&[
        (
            br"\maps\map_list.ini",
            b"[List]\r\n555=test_fullmap\r\n555_name=FullMap\r\n".to_vec(),
        ),
        (
            br"\maps\test_fullmap.wor",
            b"[MAIN]\r\nrect=0,0,9,9\r\nIsInDoor=0\r\n".to_vec(),
        ),
        (
            br"\maps\extracted_maps\Extracted_Map_555.map",
            build_open_extracted_map_bytes(extracted_bounds),
        ),
        (
            br"\maps\test_fullmap\v_000\000_Region_C.dat",
            build_region_c_bytes(&[(2, 3, 1)]),
        ),
        (
            br"\maps\test_fullmap\v_009\009_Region_C.dat",
            build_region_c_bytes(&[(4, 6, 3)]),
        ),
    ]);
    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);
    Arc::new(vfs)
}

#[test]
fn extracted_map_loads_full_obstacle_grid_and_allows_automove_outside_active_window() {
    let base_vfs = item_vfs();
    let mut host = world_host(&base_vfs);
    host.set_world_vfs(synthetic_10x10_extracted_map_vfs(MapRegionRect::new(
        0, 0, 9, 9,
    )));

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 555,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    player_normal(&mut host, 1001, 128, 128);
    host.tick(100);

    let region_grid = host
        .world_map_runtime()
        .expect("map runtime")
        .region_grid()
        .expect("region grid loaded");
    assert_eq!(region_grid.streaming_radius(), 3);
    assert!(
        !region_grid
            .active_coords()
            .contains(&RegionCoord::new(9, 9)),
        "region (9, 9) must be outside the initial 7x7 active window"
    );

    {
        let grid = host
            .world_session()
            .expect("session")
            .sim
            .world
            .obstacle_grid
            .as_ref()
            .expect("full-map obstacle grid populated");
        assert!(grid.has_region(RegionCoord::new(9, 9)));
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(9, 9), 4, 4),
            BarrierResult::Clear
        );
        // Active Region_C.dat overlay must take precedence over coarse Extracted_Map bits.
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(0, 0), 2, 3),
            BarrierResult::Blocked(ObstacleKind::Normal)
        );
    }

    let dest_in_region_9_9 = (9 * 512 + 256, 9 * 1024 + 512);
    let session = host.world_session_mut().expect("session");
    assert_eq!(session.request_automove(dest_in_region_9_9), Ok(true));
    assert_eq!(session.auto_move.state(), AutoMoveState::Moving);
    assert!(session
        .drain_outbound_packets()
        .iter()
        .any(|p| matches!(p, ClientPacket::NpcCommandSync(_))));
}

#[test]
fn update_focus_regions_preserves_full_map_walkability_and_overlays_new_active_regions() {
    let base_vfs = item_vfs();
    let mut host = world_host(&base_vfs);
    host.set_world_vfs(synthetic_10x10_extracted_map_vfs(MapRegionRect::new(
        0, 0, 9, 9,
    )));

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 555,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    player_normal(&mut host, 1001, 128, 128);
    host.tick(100);

    // Before streaming region (9, 9), cell (4, 6) has only coarse Extracted_Map walkability.
    assert_eq!(
        host.world_session()
            .expect("session")
            .sim
            .world
            .obstacle_grid
            .as_ref()
            .expect("obstacle grid")
            .get_cell_barrier(RegionCoord::new(9, 9), 4, 6),
        BarrierResult::Clear
    );

    // Move player into region (9, 9) so update_focus_regions shifts the 7x7 window away from (0, 0).
    player_normal(&mut host, 1001, 9 * 512 + 64, 9 * 1024 + 64);
    host.tick(156);

    let region_grid = host
        .world_map_runtime()
        .expect("map runtime")
        .region_grid()
        .expect("region grid loaded");
    assert!(region_grid
        .active_coords()
        .contains(&RegionCoord::new(9, 9)));
    assert!(
        !region_grid
            .active_coords()
            .contains(&RegionCoord::new(0, 0)),
        "region (0, 0) must exit the new 7x7 active window"
    );

    {
        let grid = host
            .world_session()
            .expect("session")
            .sim
            .world
            .obstacle_grid
            .as_ref()
            .expect("obstacle grid preserved");
        assert!(grid.has_region(RegionCoord::new(0, 0)));
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(0, 0), 4, 5),
            BarrierResult::Clear
        );
        // Newly active Region_C.dat details for (9, 9) must be overlaid onto the grid.
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(9, 9), 4, 6),
            BarrierResult::Blocked(ObstacleKind::Jump)
        );
    }

    let session = host.world_session_mut().expect("session");
    assert_eq!(session.request_automove((128, 128)), Ok(true));
    assert_eq!(session.auto_move.state(), AutoMoveState::Moving);
}

#[test]
fn extracted_map_bounds_mismatch_falls_back_to_active_region_grid() {
    let base_vfs = item_vfs();
    let mut host = world_host(&base_vfs);
    // Mismatched Extracted_Map bounds (0..=4) vs .wor rect (0..=9).
    host.set_world_vfs(synthetic_10x10_extracted_map_vfs(MapRegionRect::new(
        0, 0, 4, 4,
    )));

    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 555,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    player_normal(&mut host, 1001, 128, 128);
    host.tick(100);

    {
        let grid = host
            .world_session()
            .expect("session")
            .sim
            .world
            .obstacle_grid
            .as_ref()
            .expect("fallback obstacle grid populated");
        assert_eq!(
            grid.bounds(),
            Some(MapRegionRect::new(0, 0, 9, 9)),
            "fallback grid must retain .wor bounds rather than mismatched Extracted_Map bounds"
        );
        assert_eq!(
            grid.get_cell_barrier(RegionCoord::new(0, 0), 2, 3),
            BarrierResult::Blocked(ObstacleKind::Normal)
        );
        assert!(
            !grid.has_region(RegionCoord::new(4, 4)),
            "region (4, 4) inside mismatched Extracted_Map must not be loaded when falling back to active 7x7 regions"
        );
        assert!(
            !grid.has_region(RegionCoord::new(9, 9)),
            "mismatched Extracted_Map must fall back to active 7x7 regions only"
        );
    }

    let session = host.world_session_mut().expect("session");
    assert!(session
        .request_automove((4 * 512 + 256, 4 * 1024 + 512))
        .is_err());
    assert!(session
        .request_automove((9 * 512 + 256, 9 * 1024 + 512))
        .is_err());
}

#[test]
fn dismissing_overlapping_modal_does_not_click_through_to_regional_or_compact_minimap() {
    const F4_SORT_CONFIRM_MODAL_HASH: u32 = 0x4A58_3525;
    const REGIONAL_LAYOUT_INI: &[u8] = b"\
[wndMain]\r\n\
._WndType=WndWindow\r\n\
Left=526\r\n\
Top=0\r\n\
Width=274\r\n\
Height=294\r\n\
\r\n\
[MapRect]\r\n\
._WndType=WndWindow\r\n\
._Parent=wndMain\r\n\
Left=2\r\n\
Top=40\r\n\
Width=252\r\n\
Height=252\r\n";
    const COMPACT_OVERLAPPING_MODAL_INI: &[u8] = b"\
[wndMain]\r\n\
._WndType=WndWindow\r\n\
Left=400\r\n\
Top=160\r\n\
Width=150\r\n\
Height=170\r\n\
\r\n\
[MapRect]\r\n\
._WndType=WndWindow\r\n\
._Parent=wndMain\r\n\
Left=4\r\n\
Top=41\r\n\
Width=127\r\n\
Height=127\r\n";

    let metrics = FixedMetrics { per_char: 7 };
    let base_vfs = item_vfs();
    let map_vfs = synthetic_10x10_extracted_map_vfs(MapRegionRect::new(0, 0, 9, 9));

    let find_text_center = |host: &mut ScreenHost, now_ms: u32, label: &str| -> PointI {
        host.draw_list(now_ms, &metrics)
            .items
            .iter()
            .find_map(|item| match item {
                DrawItem::Text(t) if t.text.as_ref() == label => Some(t.rect.center()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected drawn text {label:?}"))
    };

    // 1. Regional map (0x7d4f1e51) at default 800x600: MapRect [528..780, 40..292] overlaps
    // F4_SORT_CONFIRM_MODAL_HASH Cancel button [408..536, 244..270] at (532, 255).
    {
        let mut host = world_host_with_window(
            &base_vfs,
            Some(parse_layout(REGIONAL_LAYOUT_INI, LEGACY_REGIONAL_MAP_HASH)),
        );
        host.set_world_vfs(Arc::clone(&map_vfs));
        feed_s2c(
            &mut host,
            &ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 555,
                region_id: RegionCoord::new(2, 2).region_id(),
                weather: 0,
                reserved: [0; 4],
            }),
        );
        player_normal(&mut host, 1001, 2 * 512 + 256, 2 * 1024 + 512);
        host.tick(100);
        let _ = host.world_session_mut().unwrap().drain_outbound_packets();

        // Open F4 and click Sort to open F4_SORT_CONFIRM_MODAL_HASH.
        let _ = host.handle_input(
            &InputEvent::KeyDown {
                code: KeyCode::F4,
                is_repeat: false,
            },
            110,
            &metrics,
        );
        let sort_pt = find_text_center(&mut host, 120, "Sort");
        let _ = host.handle_input(
            &InputEvent::MouseMove {
                physical: (f64::from(sort_pt.x), f64::from(sort_pt.y)),
                logical: (sort_pt.x as f32, sort_pt.y as f32),
            },
            125,
            &metrics,
        );
        let _ = host.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: (sort_pt.x as f32, sort_pt.y as f32),
            },
            130,
            &metrics,
        );
        assert!(host.shell().has_modal());

        // Click inside the overlap between Cancel button and regional MapRect.
        let overlap = (532.0f32, 255.0f32);
        let _ = host.handle_input(
            &InputEvent::MouseMove {
                physical: (f64::from(overlap.0), f64::from(overlap.1)),
                logical: overlap,
            },
            135,
            &metrics,
        );
        let dismiss = host.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: overlap,
            },
            140,
            &metrics,
        );
        assert_eq!(dismiss.closed, Some(F4_SORT_CONFIRM_MODAL_HASH));
        assert!(!host.shell().has_modal());
        assert!(
            host.world_session_mut()
                .unwrap()
                .drain_outbound_packets()
                .is_empty(),
            "dismissing overlapping modal must not click through to 0x7d4f1e51 auto-move"
        );

        // Close F4 and verify clicking the same MapRect point now starts regional auto-move.
        let _ = host.handle_input(
            &InputEvent::KeyDown {
                code: KeyCode::F4,
                is_repeat: false,
            },
            150,
            &metrics,
        );
        let map_click = host.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: overlap,
            },
            160,
            &metrics,
        );
        assert!(map_click.consumed);
        let packets = host.world_session_mut().unwrap().drain_outbound_packets();
        assert_eq!(packets.len(), 1);
        assert!(matches!(
            packets[0],
            ClientPacket::NpcCommandSync(C2sNpcCommandSync { .. })
        ));
    }

    // 2. Compact minimap (0xa1b1d57c) overlapped by F4_SORT_CONFIRM_MODAL_HASH Cancel button.
    {
        let mut host = world_host_with_window(
            &base_vfs,
            Some(parse_layout(
                COMPACT_OVERLAPPING_MODAL_INI,
                LEGACY_MINIMAP_HASH,
            )),
        );
        host.set_world_vfs(Arc::clone(&map_vfs));
        feed_s2c(
            &mut host,
            &ServerPacket::SyncWorld(S2cSyncWorld {
                subworld_id: 555,
                region_id: RegionCoord::new(2, 2).region_id(),
                weather: 0,
                reserved: [0; 4],
            }),
        );
        player_normal(&mut host, 1001, 2 * 512 + 256, 2 * 1024 + 512);
        host.tick(100);
        let _ = host.world_session_mut().unwrap().drain_outbound_packets();

        let _ = host.handle_input(
            &InputEvent::KeyDown {
                code: KeyCode::F4,
                is_repeat: false,
            },
            110,
            &metrics,
        );
        let sort_pt = find_text_center(&mut host, 120, "Sort");
        let _ = host.handle_input(
            &InputEvent::MouseMove {
                physical: (f64::from(sort_pt.x), f64::from(sort_pt.y)),
                logical: (sort_pt.x as f32, sort_pt.y as f32),
            },
            125,
            &metrics,
        );
        let _ = host.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: (sort_pt.x as f32, sort_pt.y as f32),
            },
            130,
            &metrics,
        );
        assert!(host.shell().has_modal());

        // Click inside the overlap between Cancel button [408..536, 244..270] and compact MapRect [404..531, 201..328].
        let overlap = (480.0f32, 255.0f32);
        let _ = host.handle_input(
            &InputEvent::MouseMove {
                physical: (f64::from(overlap.0), f64::from(overlap.1)),
                logical: overlap,
            },
            135,
            &metrics,
        );
        let dismiss = host.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: overlap,
            },
            140,
            &metrics,
        );
        assert_eq!(dismiss.closed, Some(F4_SORT_CONFIRM_MODAL_HASH));
        assert!(!host.shell().has_modal());
        assert!(
            host.world_session_mut()
                .unwrap()
                .drain_outbound_packets()
                .is_empty(),
            "dismissing overlapping modal must not click through to 0xa1b1d57c auto-move"
        );

        // Close F4 and verify clicking the same MapRect point now starts compact minimap auto-move.
        let _ = host.handle_input(
            &InputEvent::KeyDown {
                code: KeyCode::F4,
                is_repeat: false,
            },
            150,
            &metrics,
        );
        let map_click = host.handle_input(
            &InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: overlap,
            },
            160,
            &metrics,
        );
        assert!(map_click.consumed);
        let packets = host.world_session_mut().unwrap().drain_outbound_packets();
        assert_eq!(packets.len(), 1);
        assert!(matches!(
            packets[0],
            ClientPacket::NpcCommandSync(C2sNpcCommandSync { .. })
        ));
    }
}

#[test]
fn map_116_regional_map_markers_and_click_use_jpg_mps_bounds() {
    const REGIONAL_LAYOUT_INI: &[u8] = b"\
[wndMain]\r\n\
._WndType=WndWindow\r\n\
Left=526\r\n\
Top=0\r\n\
Width=274\r\n\
Height=294\r\n\
\r\n\
[MapRect]\r\n\
._WndType=WndWindow\r\n\
._Parent=wndMain\r\n\
Left=2\r\n\
Top=40\r\n\
Width=252\r\n\
Height=252\r\n\
\r\n\
[txtFlagPos]\r\n\
._WndType=WndText\r\n\
._Parent=wndMain\r\n\
Left=161\r\n\
Top=276\r\n\
Width=56\r\n\
Height=8\r\n\
$Text=\r\n";
    const LOCAL_TINT: [u8; 4] = [124, 233, 205, 255];
    const DEST_TINT: [u8; 4] = [255, 214, 102, 255];

    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    if !data_dir.is_dir() {
        eprintln!("Skipping real client test: data dir not found");
        return;
    }

    let layout_pak = {
        let data_offset = PAK_HEADER_SIZE as u32;
        let size = REGIONAL_LAYOUT_INI.len() as u32;
        let mut pak = Vec::new();
        for value in [MAGIC_PACK, 1, data_offset + size, data_offset] {
            pak.extend(value.to_le_bytes());
        }
        pak.resize(PAK_HEADER_SIZE, 0);
        pak.extend(REGIONAL_LAYOUT_INI);
        for value in [LEGACY_REGIONAL_MAP_HASH, data_offset, size, size] {
            pak.extend(value.to_le_bytes());
        }
        PakArchive::from_bytes(pak).unwrap()
    };
    let mut archives = vec![("override", layout_pak)];
    for &pak_name in LEGACY_CLIENT_PAKS.iter() {
        if let Some(path) =
            jx2_vfs::resolve_case_insensitive_child(&data_dir, pak_name).filter(|p| p.is_file())
        {
            if let Ok(archive) = PakArchive::open(&path) {
                archives.push((pak_name, archive));
            }
        }
    }
    let source = Rc::new(RefCell::new(PakSpriteSource::from_archives(archives)));

    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak", "maps.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let path = data_dir.join(pak_name);
        if path.is_file() {
            if let Ok(archive) = PakArchive::open(&path) {
                vfs.add_package(archive);
            }
        }
    }
    let vfs = Arc::new(vfs);

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::with_archived_layout(VIEWPORT, source, LEGACY_REGIONAL_MAP_HASH)
        .expect("regional archived layout host");
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");

    let metrics = FixedMetrics { per_char: 7 };
    // Map 116: .wor [98..112) x [92..106), .ini MapLTRegionIndex (96, 92), JPEG 576x480
    // => jpg_mps_bounds = [49152..58368) x [94208..109568).
    let player_mps = (51968i32, 100352i32); // 203/196
    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 116,
            region_id: RegionCoord::new(player_mps.0 / 512, player_mps.1 / 1024).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    player_normal(&mut host, 1001, player_mps.0, player_mps.1);
    host.tick(100);

    // Install an open ObstacleGrid with .wor bounds [98..=111] x [92..=105] so
    // session.active_map_mps_bounds() explicitly reflects .wor while regional map must use jpg_bounds.
    {
        let session = host.world_session_mut().expect("world session");
        let mut grid = ObstacleGrid::with_bounds(MapRegionRect::new(98, 92, 111, 105));
        for rx in 98..=111 {
            for ry in 92..=105 {
                grid.insert_raw_region(RegionCoord::new(rx, ry), [[0u8; 32]; 16]);
            }
        }
        session.sim.world.obstacle_grid = Some(grid);
        assert_eq!(
            session.active_map_mps_bounds(),
            Some(((98 * 512, 92 * 1024), (112 * 512, 106 * 1024)))
        );
    }

    let panel = RectI::new(528, 40, 252, 252);
    let list_before = host.draw_list(116, &metrics);
    let local_marker = world_map_quads(&list_before)
        .into_iter()
        .find(|q| q.tint == LOCAL_TINT)
        .expect("regional local player marker");
    // Expected under jpg_bounds [49152..58368) x [94208..109568):
    // px = 528 + round((51968 - 49152) * 252 / 9216) = 528 + 77 = 605
    // py = 40 + round((100352 - 94208) * 252 / 15360) = 40 + 101 = 141
    // (Under .wor bounds this would be (591, 148).)
    assert_eq!(local_marker.dst.center(), PointI::new(605, 141));

    // Click at (528 + 84, 40 + 42) = (612, 82):
    // Under jpg_bounds: (49152 + 84*9216/252, 94208 + 42*15360/252) = (52224, 96768) => "204/189".
    // Under .wor bounds this would be (52565, 96597) => "205/188".
    let click_pt = PointI::new(panel.x + 84, panel.y + 42);
    let click_res = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (click_pt.x as f32, click_pt.y as f32),
        },
        132,
        &metrics,
    );
    assert!(click_res.consumed);
    let packets = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(packets.len(), 1);
    assert!(matches!(
        packets[0],
        ClientPacket::NpcCommandSync(C2sNpcCommandSync { .. })
    ));

    host.tick(148);
    let list_after = host.draw_list(148, &metrics);
    let dest_marker = world_map_quads(&list_after)
        .into_iter()
        .find(|q| q.tint == DEST_TINT)
        .expect("regional destination marker");
    assert_eq!(dest_marker.dst.center(), click_pt);
    let flag_text = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_REGIONAL_MAP_HASH)
            .unwrap();
        let id = screen.tree.find("txtFlagPos").unwrap();
        screen
            .tree
            .widget(id)
            .unwrap()
            .props
            .get_text("$Text")
            .map(|s| s.into_owned())
            .unwrap_or_default()
    };
    assert_eq!(flag_text, "204/189");
}

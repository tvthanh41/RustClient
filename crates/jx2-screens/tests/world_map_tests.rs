use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_nav::{MapRegionRect, ObstacleGrid};
use jx2_protocol::npc::C2sNpcImmedCommandSync;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ClientPacket, ProtocolDispatcher, ServerPacket};
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, DrawList, LayoutDoc, LayoutLoader, PointI, RectI,
    ShellResult, SpriteKey, UiQuad, UiTextCmd, WidgetId,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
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

    // Click outside panel_rect leaves consumed == false and emits 0 outbound packets.
    let outside = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (50.0, 50.0),
        },
        5,
        &metrics,
    );
    assert!(!outside.consumed);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    // Click inside at (300, 250) -> offset (100, 50) -> MPS (512, 256).
    let inside = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (300.0, 250.0),
        },
        6,
        &metrics,
    );
    assert!(inside.consumed);
    assert!(inside.redraw);
    let packets = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(packets.len(), 1);
    assert!(matches!(
        packets[0],
        ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync { .. })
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
        &WindowEvent::Resized(PhysicalSize::new(320, 240)),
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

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
use jx2_ui::{DawnUiShell, DrawItem, DrawList, LayoutLoader, RectI, SpriteKey, UiQuad, WidgetId};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const WORLD_MAP_WIDGET: WidgetId = WidgetId::new(u32::MAX, 2);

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
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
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

#[test]
fn tab_map_projects_click_to_automove() {
    let metrics = FixedMetrics { per_char: 7 };
    let vfs = item_vfs();
    let mut host = world_host(&vfs);

    player_normal(&mut host, 1001, 128, 128);
    {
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

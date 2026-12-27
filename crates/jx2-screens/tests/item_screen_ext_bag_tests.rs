//! End-to-end seam tests for TASK-14-11-02:
//! - F4 Ext-Bag (`0x0fd2045a`) paging across `BtnPrevPage`, `BtnNextPage`, and `TxtPageIndex`.
//! - Row shifting and hit-test offsets by `EXT_BAG_BASE_ROW + ext_bag_page * visible_rows`.

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_item::{ItemKey, RoomSpec, ROOM_BAG};
use jx2_protocol::{ItemGridCoord, ProtocolDispatcher, S2cItemSync, ServerPacket};
use jx2_screens::host::{open_legacy_sprite_source, world_item_layouts, ScreenHost};
use jx2_ui::widgets::object_matrix::{matrix_spec, MatrixGeometry};
use jx2_ui::widgets::{button_spec, FixedMetrics, MemoryClipboard};
use jx2_ui::{
    bind_legacy_f4_widgets, ext_bag_visible_rows, f4_bag_cell_at_for_page, load_layout_from_pak,
    prepare_legacy_f4_layout, DawnUiShell, DrawList, ItemScreenController, LayoutLoader, PointI,
    WidgetFlags, LEGACY_F4_EXT_BAG_HASH, LEGACY_F4_INVENTORY_HASH, SCRIPT_F4_EXT_NEXT_PAGE,
    SCRIPT_F4_EXT_PREV_PAGE,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);

fn open_real_paks() -> Vec<PakArchive> {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    ["update_c.pak", "shiina.pak", "ui.pak"]
        .iter()
        .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
        .collect()
}

fn load_pak_layout(paks: &[PakArchive], hash: u32) -> jx2_ui::LayoutDoc {
    paks.iter()
        .find(|pak| pak.contains_hash(hash))
        .and_then(|pak| load_layout_from_pak(pak, hash).ok())
        .unwrap_or_else(|| panic!("missing legacy layout 0x{hash:08x}"))
}

fn real_vfs() -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let archive = PakArchive::open(data_dir.join(pak_name))
            .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Arc::new(vfs)
}

fn stackable_key(session: &GameSession) -> ItemKey {
    let cat = session.item_catalog().expect("item catalog");
    for genre in 1..=2u8 {
        for detail in 0..=30u8 {
            for particular in 1..=120u16 {
                let key = ItemKey {
                    genre,
                    detail,
                    particular,
                };
                if cat
                    .get(key)
                    .and_then(|t| t.stack_cap())
                    .is_some_and(|cap| cap >= 22)
                {
                    return key;
                }
            }
        }
    }
    ItemKey {
        genre: 1,
        detail: 250,
        particular: 999,
    }
}

fn sync_stack(session: &mut GameSession, item_id: u32, key: ItemKey, qty: u16, x: u8, y: u8) {
    let mut pkt = S2cItemSync::new(
        item_id,
        key.genre,
        key.detail,
        key.particular,
        1,
        0,
        ItemGridCoord::new(ROOM_BAG, x, y),
    );
    pkt.cur_durability = qty;
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(&ServerPacket::ItemSync(Box::new(pkt)))
        .expect("encode S2cItemSync")
        .to_vec();
    assert!(session.feed_network_frame(&bytes), "S2cItemSync must apply");
}

fn cell_zero_center(shell: &DawnUiShell) -> PointI {
    let screen = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F4_EXT_BAG_HASH)
        .expect("ext bag screen open");
    let grid_id = screen
        .tree
        .find("ItemGrid")
        .or_else(|| screen.tree.find("ItemBox"))
        .expect("ItemBox/ItemGrid");
    let grid = screen.tree.widget(grid_id).unwrap();
    let spec = matrix_spec(grid).expect("matrix spec");
    MatrixGeometry::new(grid.absolute, &spec)
        .unwrap()
        .slot_rect(0, 0)
        .unwrap()
        .center()
}

fn assert_page_draw(draw: &DrawList, page_label: &str, shown_qty: &str, hidden_qty: &str) {
    assert!(
        draw.texts().any(|t| t.text.as_ref() == page_label),
        "expected page label {page_label:?} in drawn texts"
    );
    assert!(
        draw.texts().any(|t| t.text.as_ref() == shown_qty),
        "expected stack qty {shown_qty:?} in drawn texts"
    );
    assert!(
        !draw.texts().any(|t| t.text.as_ref() == hidden_qty),
        "unexpected stack qty {hidden_qty:?} in drawn texts"
    );
}

#[test]
fn ext_bag_paging_clamps_shifts_rows_hit_test_and_txt_page_index() {
    let vfs = real_vfs();
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let paks = open_real_paks();
    let ext_doc = prepare_legacy_f4_layout(&load_pak_layout(&paks, LEGACY_F4_EXT_BAG_HASH));

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![ext_doc]),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_F4_EXT_BAG_HASH));
    if let Some(screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_F4_EXT_BAG_HASH)
    {
        bind_legacy_f4_widgets(screen);
    }

    let pak_source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("pak sprite source");
    shell.set_sprite_dimensions(Box::new(Rc::clone(&pak_source)));

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation init");
    let mut session = GameSession::new(sim);
    session
        .configure_items(
            vfs.as_ref(),
            &[RoomSpec {
                room: ROOM_BAG,
                width: 5,
                height: 18,
            }],
            &[],
        )
        .expect("configure 5x18 ROOM_BAG");

    let key = stackable_key(&session);
    sync_stack(&mut session, 9001, key, 11, 0, 6);
    sync_stack(&mut session, 9002, key, 22, 0, 12);

    let mut controller = ItemScreenController::new(ROOM_BAG);
    let metrics = FixedMetrics { per_char: 7 };

    let screen = shell.screens().first().expect("ext bag screen");
    assert_eq!(ext_bag_visible_rows(&screen.tree), Some(6));
    assert_eq!(controller.ext_bag_pages(&session, 6), 2);
    assert_eq!(controller.ext_bag_page(), 0);

    let cursor = cell_zero_center(&shell);
    assert_eq!(f4_bag_cell_at_for_page(&shell, cursor, 0), Some((0, 6)));
    assert_eq!(f4_bag_cell_at_for_page(&shell, cursor, 1), Some((0, 12)));

    assert!(!controller.step_ext_bag_page(-1, 2));
    assert_eq!(controller.ext_bag_page(), 0);
    let draw = controller.draw_list(&shell, &session, None, 1000, &metrics);
    assert_page_draw(&draw, "1/2", "11", "22");

    assert!(controller.step_ext_bag_page(1, 2));
    assert_eq!(controller.ext_bag_page(), 1);
    assert!(!controller.step_ext_bag_page(1, 2));
    assert_eq!(controller.ext_bag_page(), 1);
    let draw = controller.draw_list(&shell, &session, None, 2000, &metrics);
    assert_page_draw(&draw, "2/2", "22", "11");
    assert_eq!(
        f4_bag_cell_at_for_page(&shell, cursor, controller.ext_bag_page()),
        Some((0, 12))
    );
}

fn click_widget(host: &mut ScreenHost, hash: u32, name: &str, now_ms: &mut u32) {
    let metrics = FixedMetrics { per_char: 7 };
    let center = {
        let s = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == hash)
            .unwrap_or_else(|| panic!("screen 0x{hash:08x} not open"));
        let id = s
            .tree
            .find(name)
            .unwrap_or_else(|| panic!("widget {name} missing on 0x{hash:08x}"));
        s.tree.widget(id).unwrap().absolute.center()
    };
    let logical = (center.x as f32, center.y as f32);
    let physical = (f64::from(center.x), f64::from(center.y));
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseMove { physical, logical },
        *now_ms,
        &metrics,
    );
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical,
        },
        *now_ms,
        &metrics,
    );
    *now_ms += 10;
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical,
        },
        *now_ms,
        &metrics,
    );
}

fn txt_page_label(host: &ScreenHost) -> String {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F4_EXT_BAG_HASH)
        .expect("ext bag screen open");
    let wid = screen
        .tree
        .find("TxtPageIndex")
        .expect("TxtPageIndex widget");
    host.draw_list(1000, &FixedMetrics { per_char: 7 })
        .texts()
        .find(|t| t.widget == wid)
        .unwrap_or_else(|| panic!("TxtPageIndex text not drawn"))
        .text
        .to_string()
}

#[test]
fn host_dispatches_ext_bag_prev_and_next_page_scripts() {
    let vfs = real_vfs();
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let paks = open_real_paks();

    let mut docs = world_item_layouts();
    docs.push(prepare_legacy_f4_layout(&load_pak_layout(
        &paks,
        LEGACY_F4_INVENTORY_HASH,
    )));
    docs.push(prepare_legacy_f4_layout(&load_pak_layout(
        &paks,
        LEGACY_F4_EXT_BAG_HASH,
    )));

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation init");
    let session = GameSession::new(sim);
    let pak_source = open_legacy_sprite_source(&data_dir)
        .expect("open_legacy_sprite_source")
        .expect("pak sprite source");

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(Rc::clone(&pak_source)));

    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");
    host.set_world_vfs(Arc::clone(&vfs));

    let metrics = FixedMetrics { per_char: 7 };
    let mut now_ms = 100;
    host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F4,
            is_repeat: false,
        },
        now_ms,
        &metrics,
    );
    now_ms += 10;
    click_widget(&mut host, LEGACY_F4_INVENTORY_HASH, "BtnExBag", &mut now_ms);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F4_EXT_BAG_HASH),
        "F4 Ext-Bag must open"
    );

    {
        let ext = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F4_EXT_BAG_HASH)
            .unwrap();
        for (name, script) in [
            ("BtnPrevPage", SCRIPT_F4_EXT_PREV_PAGE),
            ("BtnNextPage", SCRIPT_F4_EXT_NEXT_PAGE),
        ] {
            let id = ext.tree.find(name).expect(name);
            let w = ext.tree.widget(id).unwrap();
            assert!(!w
                .flags
                .contains(WidgetFlags::HIDDEN | WidgetFlags::DISABLED));
            assert_eq!(
                button_spec(w).and_then(|s| s.script_raw).as_deref(),
                Some(script)
            );
        }
    }
    assert_eq!(txt_page_label(&host), "1/1");

    {
        let session = host.world_session_mut().expect("session attached");
        session
            .configure_items(
                vfs.as_ref(),
                &[RoomSpec {
                    room: ROOM_BAG,
                    width: 5,
                    height: 18,
                }],
                &[],
            )
            .expect("configure 5x18 ROOM_BAG");
        let key = stackable_key(session);
        sync_stack(session, 9101, key, 11, 0, 6);
        sync_stack(session, 9102, key, 22, 0, 12);
    }

    let metrics = FixedMetrics { per_char: 7 };
    assert_eq!(txt_page_label(&host), "1/2");
    assert_page_draw(&host.draw_list(now_ms, &metrics), "1/2", "11", "22");

    click_widget(
        &mut host,
        LEGACY_F4_EXT_BAG_HASH,
        "BtnNextPage",
        &mut now_ms,
    );
    assert_eq!(txt_page_label(&host), "2/2");
    assert_page_draw(&host.draw_list(now_ms, &metrics), "2/2", "22", "11");

    click_widget(
        &mut host,
        LEGACY_F4_EXT_BAG_HASH,
        "BtnPrevPage",
        &mut now_ms,
    );
    assert_eq!(txt_page_label(&host), "1/2");
    assert_page_draw(&host.draw_list(now_ms, &metrics), "1/2", "11", "22");
}

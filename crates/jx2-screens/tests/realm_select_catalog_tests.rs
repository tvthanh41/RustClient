use std::net::SocketAddr;
use std::path::Path;

use jx2_screens::bishop_session::{RealmCatalog, RealmEntry, RealmRegion, TopServerEntry};
use jx2_screens::host::{open_legacy_sprite_source, startup_fonts, ScreenHost};
use jx2_screens::login::{
    grid_cell_rect, LoginScreen, RealmClickOutcome, DOUBLE_CLICK_MS, LEGACY_LOGIN_HASH,
    LEGACY_REALM_SELECT_HASH,
};
use jx2_ui::layout::WndClass;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::list::list_spec;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader, PointI, RectI, ShellResult};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn legacy_data_dir() -> Option<&'static Path> {
    let dir = Path::new(REAL_CLIENT_DIR).join("data");
    if dir.exists() {
        Some(Path::new(REAL_CLIENT_DIR))
    } else {
        None
    }
}

fn sample_entry(id: &str, name: &str, port: u16) -> RealmEntry {
    RealmEntry {
        id: id.to_string(),
        name: name.to_string(),
        addr: SocketAddr::from(([127, 0, 0, 1], port)),
    }
}

fn sample_multi_region_catalog() -> RealmCatalog {
    let r0_s0 = sample_entry("r0_s0", "North Alpha", 6620);
    let r0_s1 = sample_entry("r0_s1", "North Beta", 6621);
    let r1_s0 = sample_entry("r1_s0", "South Gamma", 6622);
    let r1_s1 = sample_entry("r1_s1", "South Delta", 6623);
    let r2_s0 = sample_entry("r2_s0", "East Epsilon", 6624);
    let r2_s1 = sample_entry("r2_s1", "East Zeta", 6625);
    let r3_s0 = sample_entry("r3_s0", "West Eta", 6626);

    RealmCatalog {
        regions: vec![
            RealmRegion {
                index: 0,
                name: "Region North".to_string(),
                servers: vec![r0_s0.clone(), r0_s1.clone()],
            },
            RealmRegion {
                index: 1,
                name: "Region South".to_string(),
                servers: vec![r1_s0.clone(), r1_s1.clone()],
            },
            RealmRegion {
                index: 2,
                name: "Region East".to_string(),
                servers: vec![r2_s0.clone(), r2_s1.clone()],
            },
            RealmRegion {
                index: 3,
                name: "Region West".to_string(),
                servers: vec![r3_s0.clone()],
            },
        ],
        top_servers: vec![
            TopServerEntry {
                region_index: 0,
                server_index: 0,
                entry: r0_s0,
            },
            TopServerEntry {
                region_index: 1,
                server_index: 0,
                entry: r1_s0,
            },
            TopServerEntry {
                region_index: 1,
                server_index: 1,
                entry: r1_s1,
            },
            TopServerEntry {
                region_index: 2,
                server_index: 1,
                entry: r2_s1,
            },
        ],
    }
}

fn has_screen(host: &ScreenHost, hash: u32) -> bool {
    host.shell().screens().iter().any(|s| s.hash == hash)
}

fn click_at(
    host: &mut ScreenHost,
    x: i32,
    y: i32,
    now_ms: u32,
    metrics: &FontMetrics<'_>,
) -> (ShellResult, ShellResult) {
    let device_id = DeviceId::dummy();
    let _ = host.handle_window_event(
        &WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(x as f64, y as f64),
        },
        now_ms,
        metrics,
    );
    let press = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: MouseButton::Left,
        },
        now_ms,
        metrics,
    );
    let release = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Released,
            button: MouseButton::Left,
        },
        now_ms,
        metrics,
    );
    (press, release)
}

fn list_cell_center(host: &ScreenHost, list_name: &str, index: usize, total: usize) -> PointI {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
        .expect("KUiSelServer open");
    let id = screen
        .tree
        .find(list_name)
        .unwrap_or_else(|| panic!("{list_name} widget missing"));
    let widget = screen.tree.widget(id).expect("widget node");
    assert!(
        widget.absolute.width > 0 && widget.absolute.height > 0,
        "0x2a89b2eb[{list_name}] must have non-zero rect, got {:?}",
        widget.absolute
    );
    let spec = list_spec(widget).expect("list_spec");
    let num_cols = widget
        .props
        .get_i32("NumColumn")
        .map(|v| v.max(1) as usize)
        .unwrap_or(1);
    let column_first = widget.props.get_bool("ColumnFirst").unwrap_or(false);
    let cell = grid_cell_rect(
        widget.absolute,
        index,
        total,
        num_cols,
        column_first,
        spec.row_height().max(1),
    );
    PointI::new(cell.x + cell.width / 2, cell.y + cell.height / 2)
}

#[test]
fn grid_cell_rect_row_major_and_column_first_match_expected_cells() {
    let bounds = RectI::new(20, 40, 750, 50);
    // Row-major 4 columns (NewList): col_w = 750 / 4 = 187.
    let c0 = grid_cell_rect(bounds, 0, 5, 4, false, 16);
    let c3 = grid_cell_rect(bounds, 3, 5, 4, false, 16);
    let c4 = grid_cell_rect(bounds, 4, 5, 4, false, 16);
    assert_eq!(c0, RectI::new(20, 40, 187, 16));
    assert_eq!(c3, RectI::new(20 + 3 * 187, 40, 187, 16));
    assert_eq!(c4, RectI::new(20, 56, 187, 16));

    // Column-major 3 columns (RegionList): total = 4 => rows_per_col = 2.
    let rbounds = RectI::new(10, 130, 556, 420);
    let r0 = grid_cell_rect(rbounds, 0, 4, 3, true, 20);
    let r1 = grid_cell_rect(rbounds, 1, 4, 3, true, 20);
    let r2 = grid_cell_rect(rbounds, 2, 4, 3, true, 20);
    let r3 = grid_cell_rect(rbounds, 3, 4, 3, true, 20);
    let col_w = 556 / 3;
    assert_eq!(r0, RectI::new(10, 130, col_w, 20));
    assert_eq!(r1, RectI::new(10, 150, col_w, 20));
    assert_eq!(r2, RectI::new(10 + col_w, 130, col_w, 20));
    assert_eq!(r3, RectI::new(10 + col_w, 150, col_w, 20));
}

#[test]
fn step_realm_and_select_realm_at_scope_to_active_region_and_double_click() {
    let ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=0\n\
Top=0\n\
Width=800\n\
Height=600\n\
\n\
[RegionList]\n\
._WndType=WndList\n\
._Parent=Main\n\
Left=10\n\
Top=130\n\
Width=556\n\
Height=420\n\
Font=14\n\
RowSpace=6\n\
NumColumn=3\n\
ColumnFirst=1\n\
\n\
[ServerList]\n\
._WndType=WndList\n\
._Parent=Main\n\
Left=587\n\
Top=160\n\
Width=187\n\
Height=380\n\
Font=14\n\
RowSpace=6\n\
\n\
[NewList]\n\
._WndType=WndList\n\
._Parent=Main\n\
Left=20\n\
Top=40\n\
Width=750\n\
Height=50\n\
Font=14\n\
RowSpace=4\n\
NumColumn=4\n";
    let doc = parse_layout(ini, LEGACY_REALM_SELECT_HASH);
    let loader = LayoutLoader::from_docs(vec![doc]);
    let mut shell = DawnUiShell::new(loader, (800, 600), Box::new(MemoryClipboard::default()));
    assert!(shell.open_full(LEGACY_REALM_SELECT_HASH, false, false));
    let screen = shell.screens_mut().first_mut().expect("screen open");
    for name in ["RegionList", "ServerList", "NewList"] {
        if let Some(id) = screen.tree.find(name) {
            if let Some(w) = screen.tree.widget_mut(id) {
                w.class = WndClass::WndList;
            }
        }
    }

    let mut login = LoginScreen::with_catalog(sample_multi_region_catalog(), None);
    assert_eq!(login.selected_region_index(), 0);
    assert_eq!(login.selected_server_index(), 0);
    assert_eq!(login.selected_realm().unwrap().name, "North Alpha");

    // step_realm wraps within Region 0 (2 servers) and never leaks into Region 1.
    login.step_realm(1);
    assert_eq!(login.selected_realm().unwrap().name, "North Beta");
    login.step_realm(1);
    assert_eq!(login.selected_realm().unwrap().name, "North Alpha");

    // Click Region 2 in column-major RegionList (col 1, row 0).
    let rbounds = screen
        .tree
        .widget(screen.tree.find("RegionList").unwrap())
        .unwrap()
        .absolute;
    let r2_cell = grid_cell_rect(rbounds, 2, 4, 3, true, 20);
    let r2_pos = PointI::new(r2_cell.x + 10, r2_cell.y + 10);
    assert_eq!(
        login.select_realm_at(screen, r2_pos, 100),
        RealmClickOutcome::Selected
    );
    assert_eq!(login.selected_region_index(), 2);
    assert_eq!(login.selected_server_index(), 0);
    assert_eq!(login.selected_realm().unwrap().name, "East Epsilon");

    // Double-clicking RegionList NEVER returns DoubleClickedConfirm.
    assert_eq!(
        login.select_realm_at(screen, r2_pos, 200),
        RealmClickOutcome::Selected
    );

    // Click column 3 in NewList (index 3 -> Region 2, Server 1 "East Zeta").
    let nbounds = screen
        .tree
        .widget(screen.tree.find("NewList").unwrap())
        .unwrap()
        .absolute;
    let n3_cell = grid_cell_rect(nbounds, 3, 4, 4, false, 18);
    let n3_pos = PointI::new(n3_cell.x + 10, n3_cell.y + 8);
    assert_eq!(
        login.select_realm_at(screen, n3_pos, 300),
        RealmClickOutcome::Selected
    );
    assert_eq!(login.selected_region_index(), 2);
    assert_eq!(login.selected_server_index(), 1);
    assert_eq!(login.selected_realm().unwrap().name, "East Zeta");

    // Repeat click beyond DOUBLE_CLICK_MS does not confirm.
    assert_eq!(
        login.select_realm_at(screen, n3_pos, 300 + DOUBLE_CLICK_MS + 1),
        RealmClickOutcome::Selected
    );
    // Repeat click within DOUBLE_CLICK_MS confirms.
    assert_eq!(
        login.select_realm_at(screen, n3_pos, 300 + DOUBLE_CLICK_MS + 1 + 100),
        RealmClickOutcome::DoubleClickedConfirm
    );
}

#[test]
fn non_list_clicks_step_realm_and_auth_reset_clear_last_realm_click() {
    let sel_ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=0\n\
Top=0\n\
Width=800\n\
Height=600\n\
\n\
[RegionList]\n\
._WndType=WndList\n\
._Parent=Main\n\
Left=10\n\
Top=130\n\
Width=556\n\
Height=420\n\
Font=14\n\
RowSpace=6\n\
NumColumn=3\n\
ColumnFirst=1\n\
\n\
[ServerList]\n\
._WndType=WndList\n\
._Parent=Main\n\
Left=587\n\
Top=160\n\
Width=187\n\
Height=380\n\
Font=14\n\
RowSpace=6\n\
\n\
[NewList]\n\
._WndType=WndList\n\
._Parent=Main\n\
Left=20\n\
Top=40\n\
Width=750\n\
Height=50\n\
Font=14\n\
RowSpace=4\n\
NumColumn=4\n";
    let login_ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=0\n\
Top=0\n\
Width=800\n\
Height=600\n\
\n\
[LastSelList]\n\
._WndType=WndList\n\
._Parent=Main\n\
Left=50\n\
Top=50\n\
Width=160\n\
Height=80\n\
Font=14\n\
RowSpace=4\n";
    let sel_doc = parse_layout(sel_ini, LEGACY_REALM_SELECT_HASH);
    let login_doc = parse_layout(login_ini, LEGACY_LOGIN_HASH);
    let loader = LayoutLoader::from_docs(vec![sel_doc, login_doc]);
    let mut shell = DawnUiShell::new(loader, (800, 600), Box::new(MemoryClipboard::default()));
    assert!(shell.open_full(LEGACY_REALM_SELECT_HASH, false, false));
    assert!(shell.open_full(LEGACY_LOGIN_HASH, false, false));
    for screen in shell.screens_mut() {
        for name in ["RegionList", "ServerList", "NewList", "LastSelList"] {
            if let Some(id) = screen.tree.find(name) {
                if let Some(w) = screen.tree.widget_mut(id) {
                    w.class = WndClass::WndList;
                }
            }
        }
    }
    let sel_screen = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
        .expect("sel screen");
    let login_screen_ui = shell
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_LOGIN_HASH)
        .expect("login screen");

    let mut catalog = sample_multi_region_catalog();
    catalog.top_servers.push(TopServerEntry {
        region_index: 99,
        server_index: 0,
        entry: sample_entry("invalid", "Out Of Bounds", 6699),
    });
    let mut login = LoginScreen::with_catalog(catalog, None);

    let sbounds = sel_screen
        .tree
        .widget(sel_screen.tree.find("ServerList").unwrap())
        .unwrap()
        .absolute;
    let s0_cell = grid_cell_rect(sbounds, 0, 2, 1, false, 20);
    let s0_pos = PointI::new(s0_cell.x + 10, s0_cell.y + 10);
    let empty_pos = PointI::new(5, 5);

    // Non-list click (empty space / button miss) must cancel double-click state.
    assert_eq!(
        login.select_realm_at(sel_screen, s0_pos, 100),
        RealmClickOutcome::Selected
    );
    assert_eq!(
        login.select_realm_at(sel_screen, empty_pos, 150),
        RealmClickOutcome::None
    );
    assert_eq!(
        login.select_realm_at(sel_screen, s0_pos, 200),
        RealmClickOutcome::Selected
    );

    // Invalid NewList target returns None and clears double-click state.
    let nbounds = sel_screen
        .tree
        .widget(sel_screen.tree.find("NewList").unwrap())
        .unwrap()
        .absolute;
    let invalid_top_cell = grid_cell_rect(nbounds, 4, 5, 4, false, 18);
    let invalid_top_pos = PointI::new(invalid_top_cell.x + 10, invalid_top_cell.y + 8);
    assert_eq!(
        login.select_realm_at(sel_screen, invalid_top_pos, 250),
        RealmClickOutcome::None
    );
    assert_eq!(
        login.select_realm_at(sel_screen, s0_pos, 300),
        RealmClickOutcome::Selected
    );

    // Non-list click on LEGACY_LOGIN_HASH clears double-click state.
    assert_eq!(
        login.select_realm_at(login_screen_ui, empty_pos, 350),
        RealmClickOutcome::None
    );
    assert_eq!(
        login.select_realm_at(sel_screen, s0_pos, 400),
        RealmClickOutcome::Selected
    );

    // step_realm (even wrapping back to the same server index) clears double-click state.
    login.step_realm(2);
    assert_eq!(login.selected_server_index(), 0);
    assert_eq!(
        login.select_realm_at(sel_screen, s0_pos, 450),
        RealmClickOutcome::Selected
    );

    // on_auth_failed clears double-click state.
    login.on_auth_failed("");
    assert_eq!(
        login.select_realm_at(sel_screen, s0_pos, 500),
        RealmClickOutcome::Selected
    );

    // Confirming double-click consumes the state so a third immediate click only selects.
    assert_eq!(
        login.select_realm_at(sel_screen, s0_pos, 550),
        RealmClickOutcome::DoubleClickedConfirm
    );
    assert_eq!(
        login.select_realm_at(sel_screen, s0_pos, 600),
        RealmClickOutcome::Selected
    );
}

#[test]
fn legacy_realm_select_multi_region_filtering_and_sel_region_text() {
    let Some(client_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy client data dir not found at {REAL_CLIENT_DIR}");
        return;
    };
    let source = open_legacy_sprite_source(&client_dir.join("data"))
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    let catalog = sample_multi_region_catalog();
    let region_count = catalog.regions.len();
    let mut host = ScreenHost::with_login_catalog_and_paks((800, 600), catalog, None, source)
        .expect("with_login_catalog_and_paks");
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(!has_screen(&host, LEGACY_LOGIN_HASH));

    // Verify all 3 list widgets on 0x2a89b2eb have non-zero rects (STOP condition).
    for name in ["RegionList", "ServerList", "NewList"] {
        let _ = list_cell_center(&host, name, 0, 1);
    }

    // Initially Region 0 is active.
    let draw0 = host.draw_list(0, &metrics);
    let texts0: Vec<_> = draw0.texts().map(|t| t.text.as_ref()).collect();
    assert!(texts0.contains(&"Region North"));
    assert!(texts0.contains(&"Region East"));
    assert!(texts0.contains(&"North Alpha"));
    assert!(texts0.contains(&"North Beta"));
    assert!(!texts0.contains(&"East Epsilon"));

    // Click Region 2 ("Region East") in multi-column RegionList.
    let r2_pt = list_cell_center(&host, "RegionList", 2, region_count);
    let _ = click_at(&mut host, r2_pt.x, r2_pt.y, 100, &metrics);
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(!has_screen(&host, LEGACY_LOGIN_HASH));

    // ServerList is now filtered to Region 2; SelRegionText shows "Region East".
    let draw2 = host.draw_list(0, &metrics);
    let texts2: Vec<_> = draw2.texts().map(|t| t.text.as_ref()).collect();
    assert!(texts2.contains(&"East Epsilon"));
    assert!(texts2.contains(&"East Zeta"));
    assert!(!texts2.contains(&"North Beta"));
    let sel_region_text = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
        .and_then(|s| {
            s.tree
                .find("SelRegionText")
                .and_then(|id| s.tree.widget(id))
        })
        .and_then(|w| w.props.get_text("$Text"))
        .map(|s| s.into_owned())
        .unwrap_or_default();
    assert_eq!(sel_region_text, "Region East");

    // Double-clicking RegionList within 450 ms must NOT advance to KUiLogin.
    let _ = click_at(&mut host, r2_pt.x, r2_pt.y, 250, &metrics);
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(!has_screen(&host, LEGACY_LOGIN_HASH));
}

#[test]
fn legacy_realm_select_new_list_click_and_double_click_confirm() {
    let Some(client_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy client data dir not found at {REAL_CLIENT_DIR}");
        return;
    };
    let source = open_legacy_sprite_source(&client_dir.join("data"))
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    let catalog = sample_multi_region_catalog();
    let top_count = catalog.top_servers.len();
    let mut host = ScreenHost::with_login_catalog_and_paks((800, 600), catalog, None, source)
        .expect("with_login_catalog_and_paks");

    // Single-click column 3 (index 3 -> Region East / East Zeta) in NewList (NumColumn=4).
    let n3_pt = list_cell_center(&host, "NewList", 3, top_count);
    let (press1, _) = click_at(&mut host, n3_pt.x, n3_pt.y, 100, &metrics);
    assert!(press1.consumed);
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(!has_screen(&host, LEGACY_LOGIN_HASH));

    let sel_region_text = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_REALM_SELECT_HASH)
        .and_then(|s| {
            s.tree
                .find("SelRegionText")
                .and_then(|id| s.tree.widget(id))
        })
        .and_then(|w| w.props.get_text("$Text"))
        .map(|s| s.into_owned())
        .unwrap_or_default();
    assert_eq!(sel_region_text, "Region East");

    // Clicking again after > 450 ms stays on KUiSelServer.
    let _ = click_at(
        &mut host,
        n3_pt.x,
        n3_pt.y,
        100 + DOUBLE_CLICK_MS + 50,
        &metrics,
    );
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(!has_screen(&host, LEGACY_LOGIN_HASH));

    // Clicking again within 450 ms confirms and opens KUiLogin non-modal.
    let (press3, _) = click_at(
        &mut host,
        n3_pt.x,
        n3_pt.y,
        100 + DOUBLE_CLICK_MS + 250,
        &metrics,
    );
    assert_eq!(press3.closed, Some(LEGACY_REALM_SELECT_HASH));
    assert_eq!(press3.opened, Some(LEGACY_LOGIN_HASH));
    assert!(!has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    assert!(!host.shell().has_modal());
}

#[test]
fn legacy_realm_select_server_list_double_click_confirm() {
    let Some(client_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy client data dir not found at {REAL_CLIENT_DIR}");
        return;
    };
    let source = open_legacy_sprite_source(&client_dir.join("data"))
        .expect("open_legacy_sprite_source")
        .expect("legacy PAKs present");
    let fonts = startup_fonts().expect("startup_fonts");
    let metrics = FontMetrics::new(&fonts);

    let catalog = sample_multi_region_catalog();
    let mut host = ScreenHost::with_login_catalog_and_paks((800, 600), catalog, None, source)
        .expect("with_login_catalog_and_paks");

    // Single-click row 1 ("North Beta") in ServerList.
    let s1_pt = list_cell_center(&host, "ServerList", 1, 2);
    let _ = click_at(&mut host, s1_pt.x, s1_pt.y, 100, &metrics);
    assert!(has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(!has_screen(&host, LEGACY_LOGIN_HASH));

    // Double-click within 450 ms advances to KUiLogin.
    let (press2, _) = click_at(&mut host, s1_pt.x, s1_pt.y, 300, &metrics);
    assert_eq!(press2.closed, Some(LEGACY_REALM_SELECT_HASH));
    assert_eq!(press2.opened, Some(LEGACY_LOGIN_HASH));
    assert!(!has_screen(&host, LEGACY_REALM_SELECT_HASH));
    assert!(has_screen(&host, LEGACY_LOGIN_HASH));
    assert!(!host.shell().has_modal());
}

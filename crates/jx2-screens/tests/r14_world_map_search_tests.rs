#[allow(dead_code)]
mod economy_legacy_common;

use jx2_app::keycodes::KeyCode;
use jx2_screens::host::{ScreenHost, LEGACY_WORLD_MAP_HASH};
use jx2_ui::render::FontMetrics;
use jx2_ui::{RectI, WidgetFlags};

use economy_legacy_common::{
    click_point_no_tick, enter_legacy_economy_world, legacy_data_dir, press_key, type_ascii,
};

fn widget_rect(host: &ScreenHost, name: &str) -> RectI {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_WORLD_MAP_HASH)
        .expect("LEGACY_WORLD_MAP_HASH must be open");
    let id = screen
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("widget {name} missing on LEGACY_WORLD_MAP_HASH"));
    screen.tree.widget(id).unwrap().absolute
}

fn widget_visible(host: &ScreenHost, name: &str) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_WORLD_MAP_HASH)
        .expect("LEGACY_WORLD_MAP_HASH must be open");
    let id = screen
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("widget {name} missing on LEGACY_WORLD_MAP_HASH"));
    !screen
        .tree
        .widget(id)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN)
}

#[test]
fn attach_world_items_loads_search_catalog_and_all_118_map_links_sections() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy data/ directory not found");
        return;
    };
    let h = enter_legacy_economy_world(&data_dir);
    assert_eq!(h.host.map_links_section_count(), 118);
    assert_eq!(h.host.world_search_catalog().unwrap().npc_count(), 417);
}

#[test]
fn world_map_search_edit_list_pick_routes_cell_times_32_automove() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy data/ directory not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    press_key(&mut h.host, KeyCode::KeyG, &mut h.now_ms, &metrics);

    let map_edit = widget_rect(&h.host, "MapEdit");
    let npc_edit = widget_rect(&h.host, "NpcEdit");
    let btn_input_pos = widget_rect(&h.host, "BtnInputPos");
    let btn_options = widget_rect(&h.host, "BtnOptions");
    assert!(
        btn_input_pos.intersect(&map_edit).is_empty()
            && btn_input_pos.intersect(&npc_edit).is_empty()
            && btn_options.intersect(&map_edit).is_empty()
            && btn_options.intersect(&npc_edit).is_empty(),
        "BtnInputPos/BtnOptions must not overlap MapEdit/NpcEdit: map={map_edit:?} npc={npc_edit:?} input={btn_input_pos:?} options={btn_options:?}"
    );

    let expected_npc = h
        .host
        .world_search_catalog()
        .unwrap()
        .search_npcs(Some(100), "ys")
        .into_iter()
        .next()
        .expect("map 100 NPC matching 'ys' must exist")
        .clone();

    click_point_no_tick(&mut h.host, 40, 14, &mut h.now_ms, &metrics);
    type_ascii(&mut h.host, "qz", &mut h.now_ms, &metrics);
    assert!(widget_visible(&h.host, "MapList"));
    assert!(!widget_visible(&h.host, "NpcList"));

    click_point_no_tick(&mut h.host, 40, 28, &mut h.now_ms, &metrics);
    h.host.tick(h.now_ms);
    assert!(!widget_visible(&h.host, "MapList"));

    click_point_no_tick(&mut h.host, 130, 14, &mut h.now_ms, &metrics);
    type_ascii(&mut h.host, "ys", &mut h.now_ms, &metrics);
    assert!(widget_visible(&h.host, "NpcList"));

    click_point_no_tick(&mut h.host, 130, 28, &mut h.now_ms, &metrics);
    h.host.tick(h.now_ms);
    assert_eq!(
        h.host
            .world_session_mut()
            .unwrap()
            .auto_move
            .cross_map_plan()
            .unwrap()
            .final_dest_mps,
        Some((expected_npc.cell.0 * 32, expected_npc.cell.1 * 32))
    );
}

#[test]
fn world_map_options_button_toggles_option_panel_without_occluding_edits() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("skipping: legacy data/ directory not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    press_key(&mut h.host, KeyCode::KeyG, &mut h.now_ms, &metrics);

    click_point_no_tick(&mut h.host, 207, 14, &mut h.now_ms, &metrics);
    h.host.tick(h.now_ms);
    assert!(widget_visible(&h.host, "ShadowOptions"));
    assert!(widget_visible(&h.host, "BtnOption1"));
    assert!(!widget_visible(&h.host, "MapList"));
    assert!(!widget_visible(&h.host, "NpcList"));

    click_point_no_tick(&mut h.host, 210, 38, &mut h.now_ms, &metrics);
    h.host.tick(h.now_ms);
    assert!(!widget_visible(&h.host, "ShadowOptions"));
}

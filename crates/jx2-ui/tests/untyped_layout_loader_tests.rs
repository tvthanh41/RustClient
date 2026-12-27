mod common;

use common::open_ui_pak;
use jx2_ui::{is_untyped_layout, load_all_layouts_from_pak, parse_layout, LayoutLoader};

#[test]
fn is_untyped_layout_accepts_untyped_main_and_rejects_config_or_typed() {
    let doc = parse_layout(
        b"[Main]\nWidth=320\nHeight=200\nImage=\\spr\\ui\\bg.spr\n",
        1,
    );
    assert!(is_untyped_layout(&doc));

    let doc = parse_layout(b"[Main]\n[Child]\nLeft=10\nTop=20\n", 2);
    assert!(is_untyped_layout(&doc));

    let doc = parse_layout(b"[Settings]\nVolume=80\n", 3);
    assert!(!is_untyped_layout(&doc));

    let doc = parse_layout(b"[Main]\nVersion=1\n", 4);
    assert!(!is_untyped_layout(&doc));

    let doc = parse_layout(b"", 5);
    assert!(!is_untyped_layout(&doc));

    let doc = parse_layout(b"[Main]\n._WndType=WndWindow\nWidth=100\n", 6);
    assert!(!is_untyped_layout(&doc));
}

#[test]
fn from_pak_matches_load_all_layouts_and_keeps_typed_subset() {
    let Some(pak) = open_ui_pak() else { return };

    let default_loader = LayoutLoader::from_pak(&pak);
    let all_layouts = load_all_layouts_from_pak(&pak);
    assert_eq!(default_loader.len(), all_layouts.len());

    let typed_count = default_loader
        .layouts()
        .iter()
        .filter(|d| d.stats().typed > 0)
        .count();
    assert_eq!(typed_count, 221);

    let with_untyped = LayoutLoader::from_pak_with_untyped(&pak);
    assert!(with_untyped.len() >= default_loader.len());
}

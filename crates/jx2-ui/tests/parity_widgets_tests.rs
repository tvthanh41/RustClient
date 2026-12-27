//! Parity tests for TASK-23-00B: missing `KWnd*` widgets, `Trans` alpha,
//! `Jigsaw` 9-slice, `Pos`/`Size` CSV, `Dock` Measure pass, `ScrollPanel` clipping,
//! multi-column `ListModel`, `PageChanged` routing, dynamic tooltip hook, and loader/PAK parity.

mod common;

use std::collections::HashMap;

use common::{open_ui_pak, tree_from};
use jx2_ui::layout::engine::measure_node;
use jx2_ui::render::{
    build_draw_list, build_draw_list_at, collect_sprite_keys, DrawItem, ExternalTextureId,
    PakSpriteSource, SpriteDimensions,
};
use jx2_ui::widgets::image::image_spec;
use jx2_ui::widgets::jigsaw::jigsaw_spec;
use jx2_ui::widgets::list::{grid_cell_rect, list_spec, ListModel};
use jx2_ui::widgets::menus::{
    drop_down_list_spec, popup_button_menu_spec, tree_list_spec, DropDownListModel,
    PopupButtonMenuModel, PopupMenuItem, TreeListModel, TreeNode,
};
use jx2_ui::widgets::model_view::ModelViewState;
use jx2_ui::widgets::progress::ProgressState;
use jx2_ui::widgets::registry::{behavior_for, is_sprite_class, Behavior};
use jx2_ui::widgets::scroll::{ScrollBinding, ScrollInteraction, ScrollModel};
use jx2_ui::widgets::tooltip::DEFAULT_TOOLTIP_DELAY_MS;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{
    parse_layout, DawnUiShell, LayoutDoc, LayoutLoader, LayoutViewport, MouseButton, PointI, RectI,
    ShellResult, SpriteKey, UiAction, UiEvent, UiTree, WidgetFlags, WidgetState, WndClass,
};

struct MapDims(HashMap<u32, (u16, u16)>);

impl SpriteDimensions for MapDims {
    fn canvas_size(&mut self, hash: u32) -> Option<(u16, u16)> {
        self.0.get(&hash).copied()
    }
}

fn shell_from_docs(docs: Vec<LayoutDoc>) -> DawnUiShell {
    DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (1024, 768),
        Box::new(MemoryClipboard::default()),
    )
}

#[test]
fn missing_wnd_classes_register_and_map_to_existing_behaviors() {
    let expected = [
        ("WndDropDownList", WndClass::WndDropDownList, Behavior::List),
        (
            "WndPopupButtonList",
            WndClass::WndPopupButtonList,
            Behavior::List,
        ),
        (
            "WndPopupButtonMenu",
            WndClass::WndPopupButtonMenu,
            Behavior::List,
        ),
        ("WndTreeList", WndClass::WndTreeList, Behavior::List),
        ("WndTreeItem", WndClass::WndTreeItem, Behavior::List),
        (
            "WndScrollTreeList",
            WndClass::WndScrollTreeList,
            Behavior::List,
        ),
        (
            "WndProcessShadowMask",
            WndClass::WndProcessShadowMask,
            Behavior::Progress,
        ),
        ("WndValueImage", WndClass::WndValueImage, Behavior::Image),
        ("WndShadow", WndClass::WndShadow, Behavior::Image),
        ("WndFadeOutText", WndClass::WndFadeOutText, Behavior::Text),
        (
            "WndFlashLabeledButton",
            WndClass::WndFlashLabeledButton,
            Behavior::Button,
        ),
        ("WndHelpButton", WndClass::WndHelpButton, Behavior::Button),
    ];

    for (raw, variant, behavior) in expected {
        let parsed = WndClass::from_name(raw);
        assert_eq!(parsed, variant);
        assert!(parsed.is_known(), "{raw} must be known");
        assert_eq!(parsed.name(), raw);
        assert_eq!(behavior_for(&parsed), behavior);
    }
}

#[test]
fn local_rect_parses_pos_and_size_csv_fallbacks() {
    let tree = tree_from(
        "[Main]\nPos=12,34\nSize=300,200\n\
         [Explicit]\n._Parent=Main\nLeft=5\nTop=6\nWidth=40\nHeight=20\nPos=99,99\nSize=99,99\n",
    );
    let main = tree.find("Main").unwrap();
    let explicit = tree.find("Explicit").unwrap();
    assert_eq!(
        tree.widget(main).unwrap().local,
        RectI::new(12, 34, 300, 200)
    );
    assert_eq!(
        tree.widget(explicit).unwrap().local,
        RectI::new(5, 6, 40, 20),
        "explicit Left/Top/Width/Height must win over Pos/Size"
    );
}

#[test]
fn dock_measure_computes_zero_axis_text_and_jigsaw_leaves_without_overriding_nonzero() {
    let mut tree = tree_from(
        "[Main]\nWidth=300\nHeight=200\nLayOut_Type=Dock\nLayOut_LastChildFill=1\n\
         [Txt]\n._WndType=WndText\n._Parent=Main\nLayOut_Dock=Top\nFont=14\nRowSpace=3\n$Text=Hello\n\
         [TxtFixed]\n._WndType=WndText\n._Parent=Main\nLayOut_Dock=Top\nHeight=42\nFont=14\n$Text=Keep\n\
         [EmptyTxt]\n._WndType=WndText\n._Parent=Main\nLayOut_Dock=Top\n\
         [EmptyWin]\n._WndType=WndWindow\n._Parent=Main\nLayOut_Dock=Top\n\
         [JigSeg]\n._WndType=Jigsaw2\n._Parent=Main\nLayOut_Dock=Left\nImage=p.spr\nSegment=10,10,64,48\n\
         [JigAnchor]\n._WndType=Jigsaw\n._Parent=Main\nLayOut_Dock=Right\nImage=p.spr\nAnchorX=12\nAnchorY=16\n\
         [Fill]\n._WndType=WndWindow\n._Parent=Main\n",
    );
    let root = tree.root().unwrap();
    measure_node(&mut tree, root, (300, 200));

    assert_eq!(
        tree.widget(tree.find("Txt").unwrap())
            .unwrap()
            .desired_size
            .1,
        17
    );
    assert_eq!(
        tree.widget(tree.find("TxtFixed").unwrap())
            .unwrap()
            .desired_size
            .1,
        42
    );
    assert_eq!(
        tree.widget(tree.find("EmptyTxt").unwrap())
            .unwrap()
            .desired_size,
        (0, 0)
    );
    assert_eq!(
        tree.widget(tree.find("EmptyWin").unwrap())
            .unwrap()
            .desired_size,
        (0, 0)
    );
    assert_eq!(
        tree.widget(tree.find("JigSeg").unwrap())
            .unwrap()
            .desired_size,
        (64, 48)
    );
    assert_eq!(
        tree.widget(tree.find("JigAnchor").unwrap())
            .unwrap()
            .desired_size,
        (24, 32)
    );

    tree.apply_layout(LayoutViewport::new(300, 200));
    let txt = tree.widget(tree.find("Txt").unwrap()).unwrap().local;
    let jig_seg = tree.widget(tree.find("JigSeg").unwrap()).unwrap().local;
    let jig_anchor = tree.widget(tree.find("JigAnchor").unwrap()).unwrap().local;
    assert_eq!(txt, RectI::new(0, 0, 300, 17));
    assert_eq!(jig_seg.width, 64);
    assert_eq!(jig_anchor.width, 24);
}

#[test]
fn trans_tint_and_pixel_hit_flag_match_kwndimage_parity() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [T0]\n._WndType=WndImage\n._Parent=Main\nImage=a.spr\nTrans=0\n\
         [T1]\n._WndType=WndImage\n._Parent=Main\nImage=a.spr\nTrans=1\n\
         [T128]\n._WndType=WndImage\n._Parent=Main\nImage=a.spr\nTrans=128\n\
         [AlphaOverride]\n._WndType=WndImage\n._Parent=Main\nImage=a.spr\nTrans=1\nAlpha=80\n",
    );

    let s0 = image_spec(tree.widget(tree.find("T0").unwrap()).unwrap()).unwrap();
    assert_eq!(s0.tint, [255, 255, 255, 255]);
    assert!(!s0.trans);

    let s1 = image_spec(tree.widget(tree.find("T1").unwrap()).unwrap()).unwrap();
    assert_eq!(s1.tint, [255, 255, 255, 255], "Trans=1 stays opaque");
    assert!(s1.trans, "Trans=1 enables pixel-alpha hit-testing");

    let s128 = image_spec(tree.widget(tree.find("T128").unwrap()).unwrap()).unwrap();
    assert_eq!(s128.tint, [255, 255, 255, 128]);
    assert!(s128.trans);

    let s_alpha = image_spec(tree.widget(tree.find("AlphaOverride").unwrap()).unwrap()).unwrap();
    assert_eq!(s_alpha.tint, [255, 255, 255, 80]);
    assert!(s_alpha.trans);
}

#[test]
fn jigsaw_nine_slice_emits_9_quads_with_resolved_dims_or_anchor() {
    let mut tree = tree_from(
        "[Main]\nWidth=300\nHeight=200\n\
         [SegResolved]\n._WndType=Jigsaw2\n._Parent=Main\nLeft=0\nTop=0\nWidth=200\nHeight=120\n\
         Image=panel.spr\nSegment=10,12,80,76\n\
         [AnchorOnly]\n._WndType=Jigsaw\n._Parent=Main\nLeft=0\nTop=0\nWidth=100\nHeight=80\n\
         Image=box.spr\nAnchorX=8\nAnchorY=6\n",
    );

    let seg_id = tree.find("SegResolved").unwrap();
    let spec = jigsaw_spec(tree.widget(seg_id).unwrap()).unwrap();
    let slices = spec.nine_slice_quads(RectI::new(0, 0, 200, 120), (100, 100));
    assert_eq!(slices.len(), 9);
    assert_eq!(
        slices[0],
        (RectI::new(0, 0, 10, 12), RectI::new(0, 0, 10, 12))
    );
    assert_eq!(
        slices[4],
        (RectI::new(10, 12, 180, 96), RectI::new(10, 12, 80, 76))
    );
    assert_eq!(
        slices[8],
        (RectI::new(190, 108, 10, 12), RectI::new(90, 88, 10, 12))
    );

    let mut dims = MapDims(HashMap::from([(
        SpriteKey::from_path("panel.spr", 0).hash,
        (100, 100),
    )]));
    tree.resolve_natural_sizes(&mut dims);

    let list = build_draw_list(&tree);
    let seg_quads: Vec<_> = list.quads().filter(|q| q.widget == seg_id).collect();
    assert_eq!(seg_quads.len(), 9);
    let anchor_id = tree.find("AnchorOnly").unwrap();
    let anchor_quads: Vec<_> = list.quads().filter(|q| q.widget == anchor_id).collect();
    assert_eq!(anchor_quads.len(), 9);
}

#[test]
fn progress_and_model_view_emit_draw_items() {
    let mut tree = tree_from(
        "[Main]\nWidth=300\nHeight=200\n\
         [Hp]\n._WndType=WndProcess\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=20\nShowLabel=1\n\
         [Mask]\n._WndType=WndProcessShadowMask\n._Parent=Main\nLeft=10\nTop=40\nWidth=100\nHeight=20\n\
         [Npc]\n._WndType=WndNpcView\n._Parent=Main\nLeft=150\nTop=10\nWidth=80\nHeight=120\n",
    );
    let hp = tree.find("Hp").unwrap();
    let mask = tree.find("Mask").unwrap();
    let npc = tree.find("Npc").unwrap();

    tree.set_progress_state(hp, ProgressState::new(50.0, 100.0).with_label("50/100"));
    tree.set_progress_state(mask, ProgressState::new(25.0, 100.0));
    tree.set_model_view_state(
        npc,
        ModelViewState::new().with_texture(ExternalTextureId(42)),
    );

    let list = build_draw_list(&tree);
    let hp_quad = list.quads().find(|q| q.widget == hp).unwrap();
    assert_eq!(hp_quad.dst, RectI::new(10, 10, 50, 20));
    assert!(list
        .texts()
        .any(|t| t.widget == hp && t.text.as_ref() == "50/100"));

    let mask_quads: Vec<_> = list.quads().filter(|q| q.widget == mask).collect();
    assert_eq!(mask_quads.len(), 2, "fill + unfilled shadow mask");
    assert_eq!(mask_quads[0].dst.width, 25);
    assert_eq!(mask_quads[1].dst.width, 75);

    assert!(list.items.iter().any(|item| matches!(
        item,
        DrawItem::ExternalQuad { widget, texture, .. } if *widget == npc && *texture == ExternalTextureId(42)
    )));
}

#[test]
fn multi_column_list_matches_grid_cell_rect_and_emits_rows() {
    let mut tree = tree_from(
        "[Main]\nWidth=300\nHeight=200\n\
         [RowMajor]\n._WndType=WndList\n._Parent=Main\nLeft=0\nTop=0\nWidth=180\nHeight=60\nNumColumn=3\nFont=12\n\
         [ColFirst]\n._WndType=WndList2\n._Parent=Main\nLeft=0\nTop=70\nWidth=180\nHeight=60\nNumColumn=3\nColumnFirst=1\nFont=12\n",
    );
    let rm = tree.find("RowMajor").unwrap();
    let cf = tree.find("ColFirst").unwrap();
    let rm_spec = list_spec(tree.widget(rm).unwrap()).unwrap();
    let cf_spec = list_spec(tree.widget(cf).unwrap()).unwrap();
    assert_eq!(rm_spec.num_column, 3);
    assert!(!rm_spec.column_first);
    assert_eq!(cf_spec.num_column, 3);
    assert!(cf_spec.column_first);

    let items: Vec<String> = (0..5).map(|i| format!("item-{i}")).collect();
    let rm_model = ListModel::new(rm_spec, items.clone(), 60);
    let cf_model = ListModel::new(cf_spec, items, 60);

    let rm_bounds = tree.widget(rm).unwrap().absolute;
    let rm_rows = rm_model.visible_rows(rm_bounds);
    for row in &rm_rows {
        assert_eq!(
            row.rect,
            grid_cell_rect(rm_bounds, row.index, 5, 3, false, 12)
        );
    }

    let cf_bounds = tree.widget(cf).unwrap().absolute;
    let cf_rows = cf_model.visible_rows(cf_bounds);
    for row in &cf_rows {
        assert_eq!(
            row.rect,
            grid_cell_rect(cf_bounds, row.index, 5, 3, true, 12)
        );
    }

    tree.set_list_model(rm, rm_model);
    let list = build_draw_list(&tree);
    assert_eq!(list.texts().filter(|t| t.widget == rm).count(), 5);
}

#[test]
fn dropdown_popup_menu_and_tree_list_emit_and_handle_clicks() {
    let doc = parse_layout(
        b"[Main]\nWidth=400\nHeight=300\n\
          [Drop]\n._WndType=WndDropDownList\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=20\n\
          [Menu]\n._WndType=WndPopupButtonMenu\n._Parent=Main\nLeft=150\nTop=10\nWidth=100\nHeight=60\n\
          [Tree]\n._WndType=WndScrollTreeList\n._Parent=Main\nLeft=10\nTop=100\nWidth=150\nHeight=100\n",
        0xDEAD_1001,
    );
    let mut shell = shell_from_docs(vec![doc]);
    assert!(shell.open(0xDEAD_1001));

    let drop = shell.screens()[0].tree.find("Drop").unwrap();
    let menu = shell.screens()[0].tree.find("Menu").unwrap();
    let tree_id = shell.screens()[0].tree.find("Tree").unwrap();

    let dd_spec = drop_down_list_spec(shell.screens()[0].tree.widget(drop).unwrap()).unwrap();
    let menu_spec = popup_button_menu_spec(shell.screens()[0].tree.widget(menu).unwrap()).unwrap();
    let tl_spec = tree_list_spec(shell.screens()[0].tree.widget(tree_id).unwrap()).unwrap();

    let screen = &mut shell.screens_mut()[0];
    screen.set_drop_down_list(
        drop,
        DropDownListModel::new(dd_spec, vec!["A".into(), "B".into()]),
    );
    screen.set_popup_button_menu(
        menu,
        PopupButtonMenuModel::new(
            menu_spec,
            vec![PopupMenuItem::new("Inspect").with_action("Inspect()")],
        ),
    );
    screen.set_tree_list(
        tree_id,
        TreeListModel::new(
            tl_spec,
            vec![
                TreeNode::new(1, "Root", 0).with_children(true, true),
                TreeNode::new(2, "Leaf", 1),
            ],
            100,
        ),
    );

    let initial_draw = shell.draw_list(0);
    assert!(initial_draw
        .texts()
        .any(|t| t.widget == drop && t.text.as_ref() == "A"));
    assert!(initial_draw
        .texts()
        .any(|t| t.widget == menu && t.text.as_ref() == "Inspect"));
    assert!(initial_draw
        .texts()
        .any(|t| t.widget == tree_id && t.text.as_ref() == "- Root"));

    // Click dropdown header to expand, then click second row "B".
    shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(20, 15),
            button: MouseButton::Left,
        },
        10,
    );
    assert!(
        shell.screens()[0]
            .tree
            .drop_down_list(drop)
            .unwrap()
            .expanded
    );
    shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(20, 55),
            button: MouseButton::Left,
        },
        20,
    );
    let dd_after = shell.screens()[0].tree.drop_down_list(drop).unwrap();
    assert_eq!(dd_after.selected, Some(1));
    assert!(!dd_after.expanded);

    // Click popup menu item -> emits RunScript("Inspect()").
    let menu_res = shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(160, 15),
            button: MouseButton::Left,
        },
        30,
    );
    assert!(menu_res.scripts.iter().any(|s| s == "Inspect()"));

    // Click tree root -> toggles collapse, hiding Leaf.
    shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(20, 105),
            button: MouseButton::Left,
        },
        40,
    );
    let collapsed_draw = shell.draw_list(40);
    assert!(collapsed_draw
        .texts()
        .any(|t| t.widget == tree_id && t.text.as_ref() == "+ Root"));
    assert!(!collapsed_draw
        .texts()
        .any(|t| t.widget == tree_id && t.text.as_ref() == "Leaf"));
}

#[test]
fn scroll_panel_translates_children_and_preserves_panel_clip() {
    let mut tree = tree_from(
        "[Main]\nLeft=0\nTop=0\nWidth=200\nHeight=200\n\
         [Panel]\n._WndType=WndScrollPanel\n._Parent=Main\nLeft=10\nTop=20\nWidth=80\nHeight=50\n\
         [Bar]\n._WndType=WndScrollBar\n._Parent=Main\nLeft=92\nTop=20\nWidth=12\nHeight=50\n\
         Min=0\nMax=100\nPageSize=50\nSlideBegin=0\nSlideEnd=50\n\
         [Child]\n._WndType=WndImage\n._Parent=Panel\nLeft=5\nTop=10\nWidth=30\nHeight=20\nImage=c.spr\n",
    );
    let panel = tree.find("Panel").unwrap();
    let bar = tree.find("Bar").unwrap();
    let child = tree.find("Child").unwrap();

    let mut scrolls = ScrollInteraction::new();
    scrolls.bind(
        ScrollBinding { bar, target: panel },
        ScrollModel::new(
            0,
            100,
            50,
            (0, 50),
            jx2_ui::widgets::scroll::ScrollAxis::Vertical,
        ),
    );
    scrolls.model_mut(bar).unwrap().set_pos(25);
    scrolls.sync_tree(&mut tree, None);

    let panel_abs = tree.widget(panel).unwrap().absolute;
    let child_w = tree.widget(child).unwrap();
    assert_eq!(panel_abs, RectI::new(10, 20, 80, 50));
    assert_eq!(child_w.absolute, RectI::new(15, 5, 30, 20));
    assert_eq!(child_w.clip, panel_abs);
}

#[test]
fn rich_text_interactive_tags_emit_script_on_click() {
    let doc = parse_layout(
        b"[Main]\nWidth=300\nHeight=100\n\
          [Rich]\n._WndType=WndRichText\n._Parent=Main\nLeft=10\nTop=10\nWidth=200\nHeight=40\n\
          Font=12\n$Text=<ActionPoint=Zhao,talk>ClickHere</ActionPoint>\n",
        0xDEAD_1002,
    );
    let mut shell = shell_from_docs(vec![doc]);
    assert!(shell.open(0xDEAD_1002));
    let res = shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(20, 15),
            button: MouseButton::Left,
        },
        0,
    );
    assert_eq!(
        res.scripts,
        vec![r#"ActionPoint("Zhao","talk")"#.to_string()]
    );
}

#[test]
fn page_changed_action_toggles_registered_page_visibility_and_dynamic_tip_renders() {
    let doc = parse_layout(
        b"[Main]\nWidth=300\nHeight=200\n\
          [Tabs]\n._WndType=WndPageSet\n._Parent=Main\nWidth=200\nHeight=100\n\
          [Page0]\n._WndType=WndPage\n._Parent=Tabs\nWidth=200\nHeight=100\n\
          [Page1]\n._WndType=WndPage\n._Parent=Tabs\nWidth=200\nHeight=100\n\
          [Grid]\n._WndType=WndObjectMatrix\n._Parent=Main\nLeft=10\nTop=110\nWidth=64\nHeight=64\n\
          CellWidth=32\nCellHeight=32\nNumColumn=2\nNumRow=2\n",
        0xDEAD_1003,
    );
    let mut shell = shell_from_docs(vec![doc]);
    shell.set_dynamic_tooltip_resolver(Some(Box::new(|screen, widget_id, ctx| {
        let grid = screen.tree.find("Grid")?;
        if widget_id == grid {
            Some(format!("DynamicItem@{},{}", ctx.cursor.x, ctx.cursor.y))
        } else {
            None
        }
    })));
    assert!(shell.open(0xDEAD_1003));

    let p0 = shell.screens()[0].tree.find("Page0").unwrap();
    let p1 = shell.screens()[0].tree.find("Page1").unwrap();
    assert!(!shell.screens()[0]
        .tree
        .widget(p0)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    assert!(shell.screens()[0]
        .tree
        .widget(p1)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));

    // Switch to page 1 via OpenScreen::activate_page + route UiAction::PageChanged(1).
    let action = shell.screens_mut()[0].activate_page(1).unwrap();
    assert_eq!(action, UiAction::PageChanged(1));
    assert!(!shell.screens()[0]
        .tree
        .widget(p1)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    assert!(shell.screens()[0]
        .tree
        .widget(p0)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));

    // Hover Grid and advance past DEFAULT_TOOLTIP_DELAY_MS -> dynamic tooltip appears.
    shell.handle(
        &UiEvent::MouseMove {
            pos: PointI::new(20, 120),
        },
        100,
    );
    shell.tick(100 + DEFAULT_TOOLTIP_DELAY_MS + 10);
    let draw = shell.draw_list(100 + DEFAULT_TOOLTIP_DELAY_MS + 10);
    assert!(
        draw.texts()
            .any(|t| t.text.as_ref() == "DynamicItem@20,120"),
        "dynamic tooltip resolver must render hovered item text"
    );
}

#[test]
fn pak_order_and_untyped_loader_match_spec() {
    let tmp = std::env::temp_dir().join(format!("jx2_ui_pak_order_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let data_dir = tmp.join("data");
    std::fs::create_dir_all(&data_dir).expect("create data dir");
    std::fs::write(
        tmp.join("EopiVip.ini"),
        "[Package]\nPath=\\data\n2=update.pak\n0=shiina.pak\n15=UpdateP_c.pak\n",
    )
    .expect("write EopiVip.ini");
    let mut empty_pak = Vec::with_capacity(jx2_vfs::PAK_HEADER_SIZE);
    empty_pak.extend_from_slice(&jx2_vfs::MAGIC_PACK.to_le_bytes());
    empty_pak.extend_from_slice(&0u32.to_le_bytes());
    empty_pak.extend_from_slice(&(jx2_vfs::PAK_HEADER_SIZE as u32).to_le_bytes());
    empty_pak.extend_from_slice(&(jx2_vfs::PAK_HEADER_SIZE as u32).to_le_bytes());
    empty_pak.extend_from_slice(&[0u8; 16]);
    for name in ["shiina.pak", "update.pak", "UpdateP_c.pak"] {
        std::fs::write(data_dir.join(name), &empty_pak).expect("write minimal pak");
    }
    let source = PakSpriteSource::from_data_dir(&data_dir).expect("from_data_dir");
    let names: Vec<_> = source
        .archives()
        .iter()
        .filter_map(|a| a.source_name())
        .collect();
    assert_eq!(names, vec!["shiina.pak", "update.pak", "UpdateP_c.pak"]);
    drop(source);
    let _ = std::fs::remove_dir_all(&tmp);

    let Some(pak) = open_ui_pak() else { return };
    let default_loader = LayoutLoader::from_pak(&pak);
    let with_untyped = LayoutLoader::from_pak_with_untyped(&pak);
    let typed_count = default_loader
        .layouts()
        .iter()
        .filter(|d| d.stats().typed > 0)
        .count();
    assert_eq!(typed_count, 221);
    assert!(default_loader.len() >= 221);
    assert_eq!(
        default_loader.len(),
        jx2_ui::load_all_layouts_from_pak(&pak).len()
    );
    assert!(with_untyped.len() >= default_loader.len());
}

#[test]
fn real_ui_pak_widget_census_smoke() {
    let Some(pak) = open_ui_pak() else { return };
    let loader = LayoutLoader::from_pak(&pak);
    let mut total_jigsaws = 0usize;
    let mut total_rich = 0usize;
    for doc in loader.layouts() {
        let mut tree = UiTree::from_layout(doc);
        let root = tree.root().unwrap();
        let _ = measure_node(&mut tree, root, (1024, 768));
        for w in tree.arena().iter() {
            if jigsaw_spec(w).is_some() {
                total_jigsaws += 1;
            }
            if behavior_for(&w.class) == Behavior::RichText {
                total_rich += 1;
            }
        }
        let _ = build_draw_list_at(&tree, 0);
    }
    assert!(total_jigsaws >= 21);
    assert!(total_rich >= 15);
}

#[test]
fn hidden_disabled_clipped_and_overlapping_popups_do_not_leak_or_click_through() {
    let doc = parse_layout(
        b"[Main]\nWidth=400\nHeight=300\n\
          [BehindBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=30\nWidth=100\nHeight=40\nScript=BehindClick()\n\
          [DropTop]\n._WndType=WndDropDownList\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=20\n\
          [DropUnder]\n._WndType=WndDropDownList\n._Parent=Main\nLeft=10\nTop=30\nWidth=100\nHeight=20\n\
          [Menu]\n._WndType=WndPopupButtonMenu\n._Parent=Main\nLeft=150\nTop=10\nWidth=100\nHeight=20\n\
          [MenuBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=150\nTop=10\nWidth=100\nHeight=60\nScript=MenuBehind()\n\
          [HiddenDrop]\n._WndType=WndDropDownList\n._Parent=Main\nLeft=260\nTop=10\nWidth=80\nHeight=20\nHide=1\n\
          [DisabledMenu]\n._WndType=WndPopupButtonMenu\n._Parent=Main\nLeft=260\nTop=60\nWidth=80\nHeight=40\nDisable=1\n\
          [Panel]\n._WndType=WndScrollPanel\n._Parent=Main\nLeft=10\nTop=150\nWidth=100\nHeight=30\n\
          [ClippedDrop]\n._WndType=WndDropDownList\n._Parent=Panel\nLeft=0\nTop=50\nWidth=80\nHeight=20\n",
        0xDEAD_2001,
    );
    let mut shell = shell_from_docs(vec![doc]);
    assert!(shell.open(0xDEAD_2001));

    let screen = &mut shell.screens_mut()[0];
    let drop_top = screen.tree.find("DropTop").unwrap();
    let drop_under = screen.tree.find("DropUnder").unwrap();
    let menu = screen.tree.find("Menu").unwrap();
    let hidden_drop = screen.tree.find("HiddenDrop").unwrap();
    let disabled_menu = screen.tree.find("DisabledMenu").unwrap();
    let clipped_drop = screen.tree.find("ClippedDrop").unwrap();
    let behind_btn = screen.tree.find("BehindBtn").unwrap();
    let menu_btn = screen.tree.find("MenuBtn").unwrap();

    let dd_spec_top = drop_down_list_spec(screen.tree.widget(drop_top).unwrap()).unwrap();
    let dd_spec_under = drop_down_list_spec(screen.tree.widget(drop_under).unwrap()).unwrap();
    let dd_spec_hidden = drop_down_list_spec(screen.tree.widget(hidden_drop).unwrap()).unwrap();
    let dd_spec_clipped = drop_down_list_spec(screen.tree.widget(clipped_drop).unwrap()).unwrap();
    let menu_spec = popup_button_menu_spec(screen.tree.widget(menu).unwrap()).unwrap();
    let disabled_spec = popup_button_menu_spec(screen.tree.widget(disabled_menu).unwrap()).unwrap();

    let mut top_model = DropDownListModel::new(dd_spec_top, vec!["One".into(), "Two".into()]);
    top_model.expanded = true;
    screen.set_drop_down_list(drop_top, top_model);
    screen.set_drop_down_list(
        drop_under,
        DropDownListModel::new(dd_spec_under, vec!["UnderA".into(), "UnderB".into()]),
    );
    screen.set_drop_down_list(
        hidden_drop,
        DropDownListModel::new(dd_spec_hidden, vec!["H".into()]),
    );
    screen.set_drop_down_list(
        clipped_drop,
        DropDownListModel::new(dd_spec_clipped, vec!["C".into()]),
    );
    screen.set_popup_button_menu(
        menu,
        PopupButtonMenuModel::new(
            menu_spec,
            vec![
                PopupMenuItem::new("First").with_action("FirstAction()"),
                PopupMenuItem::new("Second").with_action("SecondAction()"),
            ],
        ),
    );
    screen.set_popup_button_menu(
        disabled_menu,
        PopupButtonMenuModel::new(
            disabled_spec,
            vec![PopupMenuItem::new("Blocked").with_action("Blocked()")],
        ),
    );

    // 1. Expanded DropTop popup overlaps both DropUnder header and BehindBtn:
    // hovering and clicking inside DropTop popup selects item 1 ("Two") without hovering/clicking BehindBtn or toggling DropUnder.
    let mv_popup = shell.handle(
        &UiEvent::MouseMove {
            pos: PointI::new(20, 52),
        },
        10,
    );
    assert!(mv_popup.consumed);
    assert_eq!(
        shell.screens()[0].tree.widget(behind_btn).unwrap().state,
        WidgetState::Normal
    );

    let click_popup = shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(20, 52),
            button: MouseButton::Left,
        },
        20,
    );
    assert!(click_popup.consumed);
    assert!(click_popup.scripts.is_empty(), "must not click BehindBtn");
    assert!(
        !shell.screens()[0]
            .tree
            .drop_down_list(drop_under)
            .unwrap()
            .expanded,
        "expanded popup must win over collapsed DropUnder header"
    );
    assert_eq!(
        shell.screens()[0]
            .tree
            .drop_down_list(drop_top)
            .unwrap()
            .selected,
        Some(1)
    );
    shell.handle(
        &UiEvent::MouseUp {
            pos: PointI::new(20, 52),
            button: MouseButton::Left,
        },
        25,
    );

    // 2. Open popup menu over MenuBtn: hover/click must not hover or click MenuBtn underneath.
    shell.handle(
        &UiEvent::MouseMove {
            pos: PointI::new(160, 32),
        },
        30,
    );
    assert_eq!(
        shell.screens()[0]
            .tree
            .popup_button_menu(menu)
            .unwrap()
            .hovered,
        Some(1)
    );
    assert_eq!(
        shell.screens()[0].tree.widget(menu_btn).unwrap().state,
        WidgetState::Normal
    );
    let click_menu = shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(160, 32),
            button: MouseButton::Left,
        },
        40,
    );
    assert_eq!(click_menu.scripts, vec!["SecondAction()".to_string()]);
    shell.handle(
        &UiEvent::MouseUp {
            pos: PointI::new(160, 32),
            button: MouseButton::Left,
        },
        45,
    );

    // 3. Hidden dropdown cannot be toggled.
    shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(270, 15),
            button: MouseButton::Left,
        },
        50,
    );
    assert!(
        !shell.screens()[0]
            .tree
            .drop_down_list(hidden_drop)
            .unwrap()
            .expanded
    );

    // 4. Disabled popup menu neither updates hover nor emits actions.
    shell.handle(
        &UiEvent::MouseMove {
            pos: PointI::new(270, 70),
        },
        60,
    );
    assert_eq!(
        shell.screens()[0]
            .tree
            .popup_button_menu(disabled_menu)
            .unwrap()
            .hovered,
        None
    );
    let click_disabled = shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(270, 70),
            button: MouseButton::Left,
        },
        70,
    );
    assert!(click_disabled.scripts.is_empty());

    // 5. Clipped dropdown header outside ScrollPanel clip does not toggle when clicked.
    shell.handle(
        &UiEvent::MouseDown {
            pos: PointI::new(20, 205),
            button: MouseButton::Left,
        },
        80,
    );
    assert!(
        !shell.screens()[0]
            .tree
            .drop_down_list(clipped_drop)
            .unwrap()
            .expanded
    );
}

#[test]
fn screen_at_and_consumed_recognize_popups_extending_outside_window_bounds() {
    let doc = parse_layout(
        b"[Main]\nWidth=120\nHeight=30\n\
          [Drop]\n._WndType=WndDropDownList\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=20\n",
        0xDEAD_2002,
    );
    let mut shell = shell_from_docs(vec![doc]);
    assert!(shell.open(0xDEAD_2002));
    let drop = shell.screens()[0].tree.find("Drop").unwrap();
    let spec = drop_down_list_spec(shell.screens()[0].tree.widget(drop).unwrap()).unwrap();
    let mut model = DropDownListModel::new(spec, vec!["Alpha".into(), "Beta".into()]);
    model.expanded = true;
    shell.screens_mut()[0].set_drop_down_list(drop, model);

    // Popup sits at y=30..62, completely outside Main (0,0,120,30) and tree.hit_test.
    let outside_pos = PointI::new(30, 52);
    assert_eq!(shell.screens()[0].tree.hit_test(outside_pos), None);

    let mv = shell.handle(&UiEvent::MouseMove { pos: outside_pos }, 10);
    assert!(mv.consumed, "MouseMove over outside popup must be consumed");

    let click = shell.handle(
        &UiEvent::MouseDown {
            pos: outside_pos,
            button: MouseButton::Left,
        },
        20,
    );
    assert!(
        click.consumed,
        "MouseDown over outside popup must be consumed"
    );
    assert_eq!(
        shell.screens()[0]
            .tree
            .drop_down_list(drop)
            .unwrap()
            .selected,
        Some(1)
    );
}

#[test]
fn page_changed_routes_only_topmost_matching_screen_and_ignores_noop_activation() {
    let doc_bottom = parse_layout(
        b"[Main]\nWidth=200\nHeight=200\n\
          [Tabs]\n._WndType=WndPageSet\n._Parent=Main\nWidth=200\nHeight=200\n\
          [B0]\n._WndType=WndPage\n._Parent=Tabs\nWidth=200\nHeight=200\n\
          [B1]\n._WndType=WndPage\n._Parent=Tabs\nWidth=200\nHeight=200\n",
        0xDEAD_2003,
    );
    let doc_top = parse_layout(
        b"[Main]\nWidth=200\nHeight=200\n\
          [Tabs]\n._WndType=WndPageSet\n._Parent=Main\nWidth=200\nHeight=200\n\
          [T0]\n._WndType=WndPage\n._Parent=Tabs\nWidth=200\nHeight=200\n\
          [T1]\n._WndType=WndPage\n._Parent=Tabs\nWidth=200\nHeight=200\n",
        0xDEAD_2004,
    );
    let mut shell = shell_from_docs(vec![doc_bottom, doc_top]);
    assert!(shell.open(0xDEAD_2003));
    assert!(shell.open(0xDEAD_2004));

    let b0 = shell.screens()[0].tree.find("B0").unwrap();
    let b1 = shell.screens()[0].tree.find("B1").unwrap();
    let t0 = shell.screens()[1].tree.find("T0").unwrap();
    let t1 = shell.screens()[1].tree.find("T1").unwrap();

    let mut res = ShellResult {
        actions: vec![UiAction::PageChanged(1)],
        ..ShellResult::default()
    };
    shell.route_actions(&mut res);
    assert!(res.redraw);

    // Topmost screen switched to page 1.
    assert!(shell.screens()[1]
        .tree
        .widget(t0)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    assert!(!shell.screens()[1]
        .tree
        .widget(t1)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    // Bottom screen remained untouched on page 0.
    assert!(!shell.screens()[0]
        .tree
        .widget(b0)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
    assert!(shell.screens()[0]
        .tree
        .widget(b1)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));

    // Re-routing the already-active page on the topmost screen must not redraw or touch bottom screen.
    let mut noop_res = ShellResult {
        actions: vec![UiAction::PageChanged(1)],
        ..ShellResult::default()
    };
    shell.route_actions(&mut noop_res);
    assert!(!noop_res.redraw);
    assert!(!shell.screens()[0]
        .tree
        .widget(b0)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN));
}

#[test]
fn dropdown_with_image_emits_sprite_quad_and_collects_keys() {
    assert!(is_sprite_class(&WndClass::WndDropDownList));
    let mut tree = tree_from(
        "[Main]\nWidth=300\nHeight=200\n\
         [ImgDrop]\n._WndType=WndDropDownList\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=20\nImage=drop.spr\n\
         [SolidDrop]\n._WndType=WndDropDownList\n._Parent=Main\nLeft=10\nTop=40\nWidth=100\nHeight=20\n",
    );
    let img_drop = tree.find("ImgDrop").unwrap();
    let solid_drop = tree.find("SolidDrop").unwrap();

    let img_spec = drop_down_list_spec(tree.widget(img_drop).unwrap()).unwrap();
    let solid_spec = drop_down_list_spec(tree.widget(solid_drop).unwrap()).unwrap();
    tree.set_drop_down_list(
        img_drop,
        DropDownListModel::new(img_spec, vec!["Choice".into()]),
    );
    tree.set_drop_down_list(
        solid_drop,
        DropDownListModel::new(solid_spec, vec!["Fallback".into()]),
    );

    let keys = collect_sprite_keys(&tree);
    let expected_key = SpriteKey::from_path("drop.spr", 0);
    assert!(keys.contains(&expected_key));

    let list = build_draw_list(&tree);
    let img_quads: Vec<_> = list.quads().filter(|q| q.widget == img_drop).collect();
    assert_eq!(img_quads.len(), 1);
    assert_eq!(img_quads[0].key, expected_key);

    let solid_quads: Vec<_> = list.quads().filter(|q| q.widget == solid_drop).collect();
    assert_eq!(solid_quads.len(), 1);
    assert_eq!(solid_quads[0].key, SpriteKey::SOLID);
}

#[test]
fn scroll_sync_tree_updates_tree_list_scroll_position() {
    let mut tree = tree_from(
        "[Main]\nWidth=250\nHeight=200\n\
         [Tree]\n._WndType=WndScrollTreeList\n._Parent=Main\nLeft=10\nTop=10\nWidth=180\nHeight=32\nFont=12\n\
         [Bar]\n._WndType=WndScrollBar\n._Parent=Main\nLeft=192\nTop=10\nWidth=14\nHeight=32\nMin=0\nMax=4\nPageSize=2\n",
    );
    let tree_id = tree.find("Tree").unwrap();
    let bar = tree.find("Bar").unwrap();
    let tl_spec = tree_list_spec(tree.widget(tree_id).unwrap()).unwrap();
    let nodes = (0..5)
        .map(|i| TreeNode::new(i + 1, format!("Node{i}"), 0))
        .collect();
    tree.set_tree_list(tree_id, TreeListModel::new(tl_spec, nodes, 32));

    let mut scrolls = ScrollInteraction::new();
    scrolls.bind(
        ScrollBinding {
            bar,
            target: tree_id,
        },
        ScrollModel::new(
            0,
            4,
            2,
            (0, 32),
            jx2_ui::widgets::scroll::ScrollAxis::Vertical,
        ),
    );
    scrolls.model_mut(bar).unwrap().set_pos(2);
    assert!(scrolls.sync_tree(&mut tree, None));
    assert_eq!(tree.tree_list(tree_id).unwrap().scroll.pos, 2);

    let list = build_draw_list(&tree);
    assert!(list
        .texts()
        .any(|t| t.widget == tree_id && t.text.as_ref() == "Node2"));
    assert!(!list
        .texts()
        .any(|t| t.widget == tree_id && t.text.as_ref() == "Node0"));
}

#[test]
fn value_image_prefers_value_over_frame_and_empty_dynamic_tip_falls_back() {
    let tree = tree_from(
        "[Main]\nWidth=100\nHeight=100\n\
         [Val]\n._WndType=WndValueImage\n._Parent=Main\nImage=num.spr\nFrame=1\nValue=4\n",
    );
    let val = tree.find("Val").unwrap();
    let spec = image_spec(tree.widget(val).unwrap()).unwrap();
    assert_eq!(spec.key, SpriteKey::from_path("num.spr", 4));

    let doc = parse_layout(
        b"[Main]\nWidth=200\nHeight=100\n\
          [Btn]\n._WndType=WndButton\n._Parent=Main\nLeft=10\nTop=10\nWidth=60\nHeight=24\n$Tip=StaticTip\n",
        0xDEAD_2005,
    );
    let mut shell = shell_from_docs(vec![doc]);
    shell.set_dynamic_tooltip_resolver(Some(Box::new(|_, _, _| Some("   ".to_string()))));
    assert!(shell.open(0xDEAD_2005));

    shell.handle(
        &UiEvent::MouseMove {
            pos: PointI::new(20, 20),
        },
        10,
    );
    shell.tick(10 + DEFAULT_TOOLTIP_DELAY_MS + 10);
    let draw = shell.draw_list(10 + DEFAULT_TOOLTIP_DELAY_MS + 10);
    assert!(draw.texts().any(|t| t.text.as_ref() == "StaticTip"));
}

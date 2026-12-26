use jx2_ui::render::{DrawItem, UiQuad};
use jx2_ui::widgets::edit::FixedMetrics;
use jx2_ui::widgets::menus::{
    drop_down_list_spec, popup_button_menu_spec, DropDownListModel, PopupButtonMenuModel,
    PopupMenuItem,
};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{
    parse_layout, DawnUiShell, LayoutDoc, LayoutLoader, MouseButton, PointI, RectI, SpriteKey,
    UiEvent, DEFAULT_CHAR_WIDTH,
};

fn shell_with_ini(hash: u32, ini: &str, viewport: (i32, i32)) -> DawnUiShell {
    let doc: LayoutDoc = parse_layout(ini.as_bytes(), hash);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        viewport,
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(hash));
    shell
}

#[test]
fn dropdown_popup_renders_above_later_siblings_and_overlays() {
    let mut shell = shell_with_ini(
        0x1001,
        "[Main]\nWidth=300\nHeight=200\n\
         [Drop]\n._WndType=WndDropDownList\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=20\nFont=12\nRowSpace=4\n\
         [LaterBtn]\n._WndType=WndButton\n._Parent=Main\nLeft=150\nTop=10\nWidth=80\nHeight=20\n$Text=Later\n$Tip=Hint\n",
        (300, 200),
    );

    let drop_id = shell.screens()[0].tree.find("Drop").unwrap();
    let spec = drop_down_list_spec(shell.screens()[0].tree.widget(drop_id).unwrap()).unwrap();
    let mut model = DropDownListModel::new(spec, vec!["OptA".into(), "OptB".into()]);
    model.expanded = true;
    shell.screens_mut()[0]
        .tree
        .set_drop_down_list(drop_id, model);

    shell.handle(
        &UiEvent::MouseMove {
            pos: PointI::new(160, 20),
        },
        0,
    );

    let overlay_rect = RectI::new(0, 0, 50, 50);
    let draw = shell.draw_list_with_overlays(
        600,
        &FixedMetrics {
            per_char: DEFAULT_CHAR_WIDTH,
        },
        |_screen, part| {
            part.items.push(DrawItem::Quad(UiQuad {
                widget: drop_id,
                key: SpriteKey::SOLID,
                dst: overlay_rect,
                tint: [255, 0, 0, 255],
                scissor: overlay_rect,
                stretch: true,
                src: None,
            }));
            part.stats.quads += 1;
        },
    );

    let sibling_idx = draw
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::Text(t) if t.text.as_ref() == "Later"))
        .expect("sibling Later text missing");
    let overlay_idx = draw
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::Quad(q) if q.dst == overlay_rect && q.tint == [255, 0, 0, 255]))
        .expect("overlay quad missing");
    let popup_first_idx = draw
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::Quad(q) if q.dst == RectI::new(10, 30, 100, 32)))
        .expect("deferred popup box quad missing");
    let popup_last_idx = draw
        .items
        .iter()
        .rposition(|item| matches!(item, DrawItem::Text(t) if t.text.as_ref() == "OptB"))
        .expect("popup OptB text missing");
    let tooltip_idx = draw
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::Text(t) if t.text.as_ref() == "Hint"))
        .expect("tooltip Hint text missing");

    assert!(
        sibling_idx < overlay_idx && overlay_idx < popup_first_idx,
        "expected sibling({sibling_idx}) < overlay({overlay_idx}) < popup_first({popup_first_idx})"
    );
    assert!(
        popup_last_idx < tooltip_idx,
        "expected popup_last({popup_last_idx}) < tooltip({tooltip_idx})"
    );
}

#[test]
fn dropdown_with_empty_clip_still_emits_popup() {
    let mut shell = shell_with_ini(
        0x1002,
        "[Main]\nWidth=300\nHeight=200\n\
         [Panel]\n._WndType=WndScrollPanel\n._Parent=Main\nLeft=10\nTop=10\nWidth=100\nHeight=0\n\
         [ClippedDrop]\n._WndType=WndDropDownList\n._Parent=Panel\nLeft=0\nTop=0\nWidth=100\nHeight=20\nFont=12\nRowSpace=4\n",
        (300, 200),
    );

    let panel_id = shell.screens()[0].tree.find("Panel").unwrap();
    let drop_id = shell.screens()[0].tree.find("ClippedDrop").unwrap();
    // Collapse the scroll panel after initial layout measure pass so `ClippedDrop.clip` is empty.
    {
        let tree = &mut shell.screens_mut()[0].tree;
        tree.widget_mut(panel_id).unwrap().local.height = 0;
        tree.reflow_subtree(panel_id);
    }
    assert!(
        shell.screens()[0]
            .tree
            .widget(drop_id)
            .unwrap()
            .clip
            .is_empty(),
        "ClippedDrop should have empty clip from Height=0 parent scroll panel"
    );

    let spec = drop_down_list_spec(shell.screens()[0].tree.widget(drop_id).unwrap()).unwrap();
    let mut model = DropDownListModel::new(spec, vec!["HiddenParentOpt".into()]);
    model.expanded = true;
    shell.screens_mut()[0]
        .tree
        .set_drop_down_list(drop_id, model);

    let draw = shell.draw_list(0);
    let opt_text = draw.items.iter().find_map(|item| match item {
        DrawItem::Text(t) if t.text.as_ref() == "HiddenParentOpt" => Some(t),
        _ => None,
    });
    let opt_text = opt_text.expect("expected popup option HiddenParentOpt to be emitted");
    assert!(
        !opt_text.scissor.is_empty(),
        "popup scissor should be non-empty"
    );

    let res = shell.handle(
        &UiEvent::MouseDown {
            button: MouseButton::Left,
            pos: PointI::new(20, 38),
        },
        10,
    );
    assert!(res.consumed);
    let dd = shell.screens()[0].tree.drop_down_list(drop_id).unwrap();
    assert_eq!(dd.selected, Some(0));
    assert!(!dd.expanded);
}

#[test]
fn popup_clamps_and_flips_to_viewport_for_draw_and_hit_test() {
    // 1. BottomDrop
    let mut dd_shell = shell_with_ini(
        0x1003,
        "[Main]\nWidth=300\nHeight=200\n\
         [BottomDrop]\n._WndType=WndDropDownList\n._Parent=Main\nLeft=220\nTop=175\nWidth=100\nHeight=20\nFont=12\nRowSpace=4\n",
        (300, 200),
    );
    let drop_id = dd_shell.screens()[0].tree.find("BottomDrop").unwrap();
    let dd_spec = drop_down_list_spec(dd_shell.screens()[0].tree.widget(drop_id).unwrap()).unwrap();
    assert_eq!(dd_spec.row_height, 16);
    let mut dd_model = DropDownListModel::new(dd_spec, vec!["Row0".into(), "Row1".into()]);
    dd_model.expanded = true;
    dd_shell.screens_mut()[0]
        .tree
        .set_drop_down_list(drop_id, dd_model);

    let dd_draw = dd_shell.draw_list(0);
    assert!(
        dd_draw.items.iter().any(
            |item| matches!(item, DrawItem::Quad(q) if q.dst == RectI::new(200, 143, 100, 32))
        ),
        "expected flipped/clamped dropdown popup rect (200, 143, 100, 32)"
    );

    let miss_dd = dd_shell.handle(
        &UiEvent::MouseDown {
            button: MouseButton::Left,
            pos: PointI::new(230, 205),
        },
        10,
    );
    assert!(!miss_dd.consumed);

    let hit_dd = dd_shell.handle(
        &UiEvent::MouseDown {
            button: MouseButton::Left,
            pos: PointI::new(210, 165),
        },
        20,
    );
    assert!(hit_dd.consumed);
    let dd = dd_shell.screens()[0].tree.drop_down_list(drop_id).unwrap();
    assert_eq!(dd.selected, Some(1));
    assert!(!dd.expanded);

    // 2. BottomMenu
    let mut menu_shell = shell_with_ini(
        0x1004,
        "[Main]\nWidth=300\nHeight=200\n\
         [BottomMenu]\n._WndType=WndPopupButtonMenu\n._Parent=Main\nLeft=220\nTop=185\nWidth=100\nHeight=20\nFont=12\nRowSpace=6\n",
        (300, 200),
    );
    let menu_id = menu_shell.screens()[0].tree.find("BottomMenu").unwrap();
    let menu_spec =
        popup_button_menu_spec(menu_shell.screens()[0].tree.widget(menu_id).unwrap()).unwrap();
    assert_eq!(menu_spec.item_height, 18);
    let menu_model = PopupButtonMenuModel::new(
        menu_spec,
        vec![
            PopupMenuItem::new("Item1").with_action("A1()"),
            PopupMenuItem::new("Item2").with_action("A2()"),
        ],
    );
    menu_shell.screens_mut()[0]
        .tree
        .set_popup_button_menu(menu_id, menu_model);

    let menu_draw = menu_shell.draw_list(0);
    assert!(
        menu_draw.items.iter().any(
            |item| matches!(item, DrawItem::Quad(q) if q.dst == RectI::new(200, 149, 100, 36))
        ),
        "expected flipped/clamped popup menu rect (200, 149, 100, 36)"
    );

    menu_shell.handle(
        &UiEvent::MouseDown {
            button: MouseButton::Left,
            pos: PointI::new(230, 195),
        },
        10,
    );
    assert!(menu_shell.drain_scripts().is_empty());

    menu_shell.handle(
        &UiEvent::MouseDown {
            button: MouseButton::Left,
            pos: PointI::new(210, 172),
        },
        20,
    );
    assert_eq!(menu_shell.drain_scripts(), vec!["A2()"]);
}

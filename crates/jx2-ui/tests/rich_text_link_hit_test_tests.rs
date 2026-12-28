use jx2_text::LinkTarget;
use jx2_ui::widgets::edit::FixedMetrics;
use jx2_ui::widgets::rich_text::{link_target_script, rich_text_spec};
use jx2_ui::widgets::text::text_spec;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{
    parse_layout, CursorKind, DawnUiShell, InlinePicSizeTable, LayoutLoader, PointI, RectI, UiEvent,
};

#[test]
fn link_at_hits_wrapped_multiline_aligned_and_inline_pic_links() {
    let hash = 0xDEAD_2021;
    let doc = parse_layout(
        b"[Main]\nWidth=200\nHeight=100\n\
          [Rich]\n._WndType=WndRichText\n._Parent=Main\nLeft=10\nTop=20\nWidth=60\nHeight=60\n\
          Font=12\nMultiLine=1\nHAlign=1\nVAlign=1\nScrollOffsetX=3\nScrollOffsetY=4\n\
          $Text=<pic=0>AAAA <ActionPoint=Npc,talk>LINK</ActionPoint>\n",
        hash,
    );
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (200, 100),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(hash));
    let tree = &shell.screens()[0].tree;
    let widget = tree.widget(tree.find("Rich").unwrap()).unwrap();
    let rich = rich_text_spec(widget).unwrap();
    let style = text_spec(widget).unwrap();
    let metrics = FixedMetrics { per_char: 7 };
    let mut pics = InlinePicSizeTable::default();
    pics.insert(0, 24.0, 24.0);

    let bounds = RectI::new(10, 20, 60, 60);
    assert_eq!(widget.absolute, bounds);
    let link_point = PointI::new(48, 62);
    assert_eq!(
        rich.link_hit_at(bounds, &style, &metrics, Some(&pics), link_point),
        Some((
            RectI::new(23, 52, 28, 12),
            &LinkTarget::ActionPoint {
                name: "Npc".into(),
                kind: "talk".into(),
            },
        ))
    );
    assert_eq!(
        rich.link_hit_at(bounds, &style, &metrics, None, link_point),
        None
    );
    for point in [PointI::new(48, 30), PointI::new(70, 62)] {
        assert_eq!(
            rich.link_hit_at(bounds, &style, &metrics, Some(&pics), point),
            None
        );
    }
}

#[test]
fn link_target_script_matches_legacy_payloads() {
    let cases = [
        (
            LinkTarget::ActionPoint {
                name: "Npc".into(),
                kind: String::new(),
            },
            "ActionPoint('Npc')",
        ),
        (
            LinkTarget::ActionPoint {
                name: "Npc".into(),
                kind: "talk".into(),
            },
            "ActionPoint('Npc,talk')",
        ),
        (LinkTarget::Url { url: "help".into() }, "Open([[help]])"),
        (
            LinkTarget::Item { id: "1,2,3".into() },
            "InspectItem(1,2,3)",
        ),
    ];
    for (target, expected) in cases {
        let script = link_target_script(&target);
        assert_eq!(script, expected);
        assert!(!script.contains("OpenUrl"));
        assert!(!script.contains("OpenItem"));
    }
}

#[test]
fn shell_rich_text_link_hover_updates_cursor_and_tooltip_and_clears_on_leave() {
    let hash = 0xDEAD_2022;
    let doc = parse_layout(
        b"[Main]\nWidth=300\nHeight=100\n\
          [Rich]\n._WndType=WndRichText\n._Parent=Main\nLeft=10\nTop=10\nWidth=200\nHeight=40\n\
          Font=12\n$Text=<URL=help>Help</URL>\n",
        hash,
    );
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (300, 100),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(hash));

    let over_link = UiEvent::MouseMove {
        pos: PointI::new(20, 15),
    };
    assert!(shell.handle(&over_link, 0).redraw);
    let screen = &shell.screens()[0];
    let widget_id = screen.tree.find("Rich").unwrap();
    assert_eq!(shell.cursor(), CursorKind::Hand);
    assert_eq!(
        screen.hovered_rich_link(),
        Some((
            widget_id,
            RectI::new(10, 10, 28, 12),
            &LinkTarget::Url { url: "help".into() }
        ))
    );
    assert!(!shell
        .draw_list(399)
        .texts()
        .any(|cmd| cmd.text.as_ref() == "help"));
    assert!(shell.tick(400).redraw);
    assert!(shell
        .draw_list(400)
        .texts()
        .any(|cmd| cmd.text.as_ref() == "help"));

    let off_link = UiEvent::MouseMove {
        pos: PointI::new(60, 15),
    };
    assert!(shell.handle(&off_link, 401).redraw);
    assert!(shell.screens()[0].hovered_rich_link().is_none());
    assert_eq!(shell.cursor(), CursorKind::Arrow);
    assert!(!shell
        .draw_list(401)
        .texts()
        .any(|cmd| cmd.text.as_ref() == "help"));

    shell.handle(&over_link, 402);
    assert_eq!(shell.cursor(), CursorKind::Hand);
    shell.handle(&UiEvent::FocusLost, 403);
    assert!(shell.screens()[0].hovered_rich_link().is_none());
    assert_eq!(shell.cursor(), CursorKind::Arrow);

    shell.handle(&over_link, 404);
    assert_eq!(shell.cursor(), CursorKind::Hand);
    assert!(shell.reload_open_screen(hash));
    assert!(shell.screens()[0].hovered_rich_link().is_none());
    assert_eq!(shell.cursor(), CursorKind::Arrow);
}

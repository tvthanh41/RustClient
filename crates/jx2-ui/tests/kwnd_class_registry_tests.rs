use jx2_ui::widgets::jigsaw::jigsaw_spec;
use jx2_ui::widgets::{is_interactive_class, is_sprite_class};
use jx2_ui::{behavior_for, parse_layout, Behavior, RectI, UiTree, WidgetFlags, WndClass};

#[test]
fn wndjigsaw_alias_and_2d_variants_parse() {
    assert_eq!(WndClass::from_name("WndJigsaw"), WndClass::Jigsaw);
    assert_eq!(
        WndClass::from_name("JigsawSingle"),
        WndClass::WndJigsawSingle
    );

    let cases = [
        ("WndJigsawSingle", WndClass::WndJigsawSingle),
        ("WndButtonList", WndClass::WndButtonList),
        ("WndStackList", WndClass::WndStackList),
        ("WndListTong", WndClass::WndListTong),
        ("WndMessageListBox", WndClass::WndMessageListBox),
        ("WndShadowMaskValueImage", WndClass::WndShadowMaskValueImage),
        ("WndPicFrameShadow", WndClass::WndPicFrameShadow),
        ("WndShowAnimate", WndClass::WndShowAnimate),
        ("WndPrefixText32", WndClass::WndPrefixText32),
        ("WndImage_Piece", WndClass::WndImagePiece),
        (
            "WndInvisibleBoundaryImage",
            WndClass::WndInvisibleBoundaryImage,
        ),
        ("WndChessBoard", WndClass::WndChessBoard),
        ("WndChessInfo", WndClass::WndChessInfo),
    ];
    for (ini_name, variant) in cases {
        let parsed = WndClass::from_name(ini_name);
        assert_eq!(parsed, variant, "INI name {ini_name} must parse");
        assert!(parsed.is_known(), "{ini_name} must be known");
        assert_eq!(WndClass::from_name(parsed.name()), variant);
        assert_eq!(parsed.name(), ini_name);
    }

    for excluded in [
        "WndModel",
        "WndModel_Dice",
        "WndEffect",
        "KWndTypeManager",
        "KWndHelpCenterData",
        "KWndDefaultHelpResponder",
        "KWndMsgPeeker",
        "KWndIE",
    ] {
        assert!(
            matches!(WndClass::from_name(excluded), WndClass::Unknown(_)),
            "{excluded} must remain Unknown"
        );
    }
}

#[test]
fn new_2d_variants_map_behavior_jigsaw_spec_and_clipping() {
    let cases = [
        (WndClass::WndJigsawSingle, Behavior::Jigsaw),
        (WndClass::WndButtonList, Behavior::List),
        (WndClass::WndStackList, Behavior::List),
        (WndClass::WndListTong, Behavior::List),
        (WndClass::WndMessageListBox, Behavior::List),
        (WndClass::WndShadowMaskValueImage, Behavior::Image),
        (WndClass::WndPicFrameShadow, Behavior::Image),
        (WndClass::WndShowAnimate, Behavior::MovingImage),
        (WndClass::WndPrefixText32, Behavior::PrefixText),
        (WndClass::WndImagePiece, Behavior::Image),
        (WndClass::WndInvisibleBoundaryImage, Behavior::Image),
        (WndClass::WndChessBoard, Behavior::Window),
        (WndClass::WndChessInfo, Behavior::Window),
    ];
    for (variant, expected_behavior) in cases {
        assert_eq!(behavior_for(&variant), expected_behavior, "{variant:?}");
    }

    assert!(is_sprite_class(&WndClass::WndJigsawSingle));
    assert!(!is_interactive_class(&WndClass::WndJigsawSingle));

    let doc = parse_layout(
        b"[Piece]\n._WndType=WndJigsawSingle\nImage=a.spr\nSegment=1,2,30,40\n",
        1,
    );
    let tree = UiTree::from_layout(&doc);
    let piece_id = tree.find("Piece").expect("Piece widget");
    let piece = tree.widget(piece_id).expect("Piece ref");
    let spec = jigsaw_spec(piece).expect("jigsaw_spec must return Some");
    assert_eq!(spec.segment, Some(RectI::new(1, 2, 30, 40)));

    let doc = parse_layout(
        b"[Main]\n\
          ._WndType=WndWindow\n\
          [BL]\n\
          ._WndType=WndButtonList\n\
          ._Parent=Main\n\
          [SL]\n\
          ._WndType=WndStackList\n\
          ._Parent=Main\n\
          [LT]\n\
          ._WndType=WndListTong\n\
          ._Parent=Main\n\
          [MLB]\n\
          ._WndType=WndMessageListBox\n\
          ._Parent=Main\n\
          [CB]\n\
          ._WndType=WndChessBoard\n\
          ._Parent=Main\n",
        2,
    );
    let tree = UiTree::from_layout(&doc);
    for name in ["BL", "SL", "LT", "MLB"] {
        let id = tree.find(name).expect(name);
        let widget = tree.widget(id).expect(name);
        assert!(
            widget.flags.contains(WidgetFlags::CLIPS_CHILDREN),
            "{name} must clip children"
        );
    }
    let cb_id = tree.find("CB").expect("CB");
    let cb = tree.widget(cb_id).expect("CB");
    assert!(
        !cb.flags.contains(WidgetFlags::CLIPS_CHILDREN),
        "WndChessBoard must not clip children"
    );
}

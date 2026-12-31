use jx2_screens::host::compose_legacy_f5_layout;
use jx2_ui::{parse_layout, LayoutDoc, WndClass};

const FRAME: &[u8] = b"[MainHead]\n._WndType=WndImage\nWidth=460\nHeight=391\n[WndSubTitle]\n._WndType=WndText\n._Parent=MainHead\nWidth=96\n$Text=Placeholder\n[WndLabel]\n._WndType=WndText\n._Parent=MainHead\nWidth=12\n";

fn compose(pad: &[u8]) -> LayoutDoc {
    compose_legacy_f5_layout(
        &parse_layout(FRAME, 0xc6f2_4499),
        &parse_layout(pad, 0xdb79_3830),
        None,
    )
}

fn field(doc: &LayoutDoc, name: &str) -> (WndClass, String) {
    let s = doc
        .sections
        .iter()
        .find(|s| &*s.name == name)
        .expect("section");
    (
        s.class.clone(),
        s.explicit
            .get_text("$Text")
            .map(|t| t.into_owned())
            .unwrap_or_default(),
    )
}

#[test]
fn pad_header_text_replaces_placeholder_and_no_route_text_is_typed() {
    let route = compose(b"[Main]\nWidth=220\n$WndSubTitle=Cai Bang Tinh Y\n$WndLabel=So\n");
    assert_eq!(
        (field(&route, "WndSubTitle").1, field(&route, "WndLabel").1),
        ("Cai Bang Tinh Y".into(), "So".into())
    );
    let none = compose(
        b"[Main]\nWidth=220\n$WndSubTitle=Vo phai\n[TxtSubTitle]\nWidth=140\n$Text=Guide\n[Info]\nWidth=200\n$Text=Body\n",
    );
    assert_eq!(
        (
            field(&none, "WndLabel").1,
            field(&none, "TxtSubTitle"),
            field(&none, "Info").0
        ),
        (
            String::new(),
            (WndClass::WndText, "Guide".into()),
            WndClass::WndText
        )
    );
}

#[test]
fn right_column_skill_boxes_snap_to_main0_painted_openings() {
    let pad = b"\
[Main]\nWidth=320\nHeight=324\nLeft=8\nTop=55\n\
[Main0]\n._WndType=WndImage\nLeft=-2\nTop=-6\nWidth=220\nHeight=331\nImage=pad.spr\n\
[SkillBox_0]\n._WndType=WndWindow\nLeft=91\nTop=26\nWidth=36\nHeight=36\nSkillId=103\n\
[SkillBox_11]\n._WndType=WndWindow\nLeft=251\nTop=50\nWidth=36\nHeight=36\nSkillId=2328\n\
[SkillBox_12]\n._WndType=WndWindow\nLeft=251\nTop=141\nWidth=36\nHeight=36\nSkillId=2329\n\
[SkillBox_13]\n._WndType=WndWindow\nLeft=251\nTop=231\nWidth=36\nHeight=36\nSkillId=2330\n";
    let composed = compose_legacy_f5_layout(
        &parse_layout(FRAME, 0xc6f2_4499),
        &parse_layout(pad, 0xf2ac_33c8),
        None,
    );
    let pos = |name: &str| {
        let s = composed
            .sections
            .iter()
            .find(|s| &*s.name == name)
            .expect(name);
        (
            s.explicit.get_i32("Left").unwrap(),
            s.explicit.get_i32("Top").unwrap(),
        )
    };
    assert_eq!(pos("SkillBox_0"), (91, 26));
    assert_eq!(pos("SkillBox_11"), (252, 48));
    assert_eq!(pos("SkillBox_12"), (252, 139));
    assert_eq!(pos("SkillBox_13"), (252, 229));

    let shifted_pad = b"\
[Main]\nWidth=320\nHeight=324\nLeft=8\nTop=55\n\
[Main0]\n._WndType=WndImage\nLeft=0\nTop=-7\nWidth=220\nHeight=331\nImage=pad.spr\n\
[SkillBox_13]\n._WndType=WndWindow\nLeft=253\nTop=48\nWidth=36\nHeight=36\nSkillId=1\n";
    let shifted = compose_legacy_f5_layout(
        &parse_layout(FRAME, 0xc6f2_4499),
        &parse_layout(shifted_pad, 0xe5b7_2c74),
        None,
    );
    let s13 = shifted
        .sections
        .iter()
        .find(|s| &*s.name == "SkillBox_13")
        .unwrap();
    assert_eq!(
        (
            s13.explicit.get_i32("Left").unwrap(),
            s13.explicit.get_i32("Top").unwrap()
        ),
        (253, 47)
    );
}

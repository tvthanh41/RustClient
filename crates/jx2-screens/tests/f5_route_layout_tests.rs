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

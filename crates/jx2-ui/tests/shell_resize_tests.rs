use jx2_ui::shell::loader::LayoutLoader;
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{parse_layout, DawnUiShell, LayoutDoc, RectI};

fn doc(hash: u32, ini: &str) -> LayoutDoc {
    parse_layout(ini.as_bytes(), hash)
}

fn synthetic(docs: Vec<LayoutDoc>) -> DawnUiShell {
    DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (2560, 1440),
        Box::new(MemoryClipboard::default()),
    )
}

#[test]
fn resize_clamps_non_autoalign_root_into_viewport() {
    let mut shell = synthetic(vec![doc(
        0xA1,
        "[Main]\nLeft=1500\nTop=900\nWidth=300\nHeight=200\n",
    )]);
    assert!(shell.open(0xA1));

    shell.resize((800, 600));

    let screen = &shell.screens()[0];
    let abs = screen.tree.widget(screen.root).unwrap().absolute;
    assert_eq!(abs, RectI::new(500, 400, 300, 200));
}

#[test]
fn resize_applies_exact_size_overrides_only_on_authored_resolutions() {
    let ini =
        "[Main]\nLeft=0\nTop=554\nWidth=380\nHeight=44\nAutoAglin=1\nXAglinType=0\nYAglinType=1\n\
[Main_01]\nLeft=-2\nTop=721\n[Main_02]\nLeft=-2\nTop=753\n[Main_03]\nLeft=-2\nTop=1033\n";
    let mut loader = LayoutLoader::from_docs(vec![doc(0xA5, ini)]);
    loader.set_exact_width_overrides(true);
    let mut shell = DawnUiShell::new(loader, (2560, 1440), Box::new(MemoryClipboard::default()));
    assert!(shell.open(0xA5));
    for (vp, at) in [
        ((1024, 768), (-2, 721)),
        ((1280, 800), (-2, 753)),
        ((1280, 960), (0, 914)),
        ((1920, 1080), (-2, 1033)),
        ((1280, 720), (0, 674)),
        ((800, 600), (0, 554)),
    ] {
        shell.resize(vp);
        let local = shell.screens()[0]
            .tree
            .widget(shell.screens()[0].root)
            .unwrap()
            .local;
        assert_eq!((local.x, local.y), at, "{vp:?}");
    }
}

#[test]
fn resize_clamps_negative_origin_root_to_zero() {
    let mut shell = synthetic(vec![doc(
        0xA3,
        "[Main]\nLeft=-120\nTop=-60\nWidth=300\nHeight=200\n",
    )]);
    assert!(shell.open(0xA3));

    shell.resize((800, 600));

    let screen = &shell.screens()[0];
    let abs = screen.tree.widget(screen.root).unwrap().absolute;
    assert_eq!(abs, RectI::new(0, 0, 300, 200));
}

#[test]
fn resize_clamps_oversized_root_size_and_origin() {
    let mut shell = synthetic(vec![doc(
        0xA4,
        "[Main]\nLeft=1500\nTop=900\nWidth=1000\nHeight=800\n",
    )]);
    assert!(shell.open(0xA4));

    shell.resize((800, 600));

    let screen = &shell.screens()[0];
    let abs = screen.tree.widget(screen.root).unwrap().absolute;
    assert_eq!(abs, RectI::new(0, 0, 800, 600));
}

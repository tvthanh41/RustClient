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
fn resize_keeps_autoalign_root_origin() {
    let mut shell = synthetic(vec![doc(
        0xA2,
        "[Main]\nLeft=1500\nTop=900\nWidth=300\nHeight=200\nAutoAglin=1\n",
    )]);
    assert!(shell.open(0xA2));
    let before = shell.screens()[0]
        .tree
        .widget(shell.screens()[0].root)
        .unwrap();
    assert_eq!((before.local.x, before.local.y), (1500, 900));
    assert_eq!((before.absolute.x, before.absolute.y), (1500, 900));

    shell.resize((800, 600));

    let after = shell.screens()[0]
        .tree
        .widget(shell.screens()[0].root)
        .unwrap();
    assert_eq!((after.local.x, after.local.y), (1500, 900));
    assert_eq!((after.absolute.x, after.absolute.y), (1500, 900));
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

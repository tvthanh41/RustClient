use std::{cell::RefCell, path::Path, rc::Rc};

use super::*;
use crate::host::layouts::bind_legacy_world_screen;
use jx2_ui::render::{PakSpriteSource, SpriteDimensions};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{parse_layout, DawnUiShell, LayoutLoader};
use jx2_vfs::PakArchive;

fn frame(width: i32, image: &[u8], extra: &str) -> DawnUiShell {
    let mut bytes = format!("[MainHead]\n._WndType=WndImage\nLeft=1\nTop=55\nWidth={width}\nHeight=391\nMoveable=1\n{extra}\n").into_bytes();
    bytes.extend_from_slice(image);
    bytes.extend_from_slice(
        b"\n[Pad]\n._WndType=WndWindow\n._Parent=MainHead\nLeft=8\nTop=55\nWidth=320\nHeight=324\n",
    );
    let doc = parse_layout(&bytes, LEGACY_F5_FRAME_HASH);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (1024, 768),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_F5_FRAME_HASH));
    shell
}

#[test]
fn f5_frame_width_normalization_contract() {
    for (authored, local, native, stored, current) in [
        (460, 460, Some(197), 197, 197),
        (460, 120, Some(197), 197, 120),
        (460, 460, None, 460, 460),
        (460, 460, Some(0), 460, 460),
        (150, 150, Some(197), 150, 150),
    ] {
        let mut shell = frame(authored, b"Image=frame.spr", "");
        let screen = &mut shell.screens_mut()[0];
        screen
            .tree
            .set_local_rect(screen.root, RectI::new(1, 55, local, 391));
        let pad = screen.tree.find("Pad").unwrap();
        let child = screen.tree.widget(pad).unwrap();
        let before = (child.local, child.absolute, child.flags);
        for _ in 0..2 {
            bind_legacy_f5_widgets(screen, |_| true, native);
            let root = screen.tree.widget(screen.root).unwrap();
            assert_eq!(root.props.get_i32("Width"), Some(stored));
            assert_eq!(root.local, RectI::new(1, 55, current, 391));
            assert_eq!(root.flags, WidgetFlags::MOVEABLE);
            assert_eq!(root.class, WndClass::WndImage);
            assert_eq!(root.props.get_bytes("Image"), Some(b"frame.spr".as_slice()));
            let child = screen.tree.widget(pad).unwrap();
            assert_eq!((child.local, child.absolute, child.flags), before);
        }
    }
}

#[test]
fn f5_frame_canvas_lookup_contract() {
    let data = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\data");
    let bytes = PakArchive::open(data.join("update_c.pak"))
        .unwrap()
        .read_file_by_hash(LEGACY_F5_FRAME_HASH)
        .unwrap();
    let image = bytes
        .split(|&b| b == b'\n')
        .find(|line| line.starts_with(b"Image="))
        .unwrap();
    let source = Rc::new(RefCell::new(PakSpriteSource::from_data_dir(data).unwrap()));
    assert_eq!(
        source.borrow_mut().canvas_size(0xc21e8c53),
        Some((233, 392))
    );
    for (line, extra, provider, expected) in [
        (image, "", Some(&source), 233),
        (image, "Stretch=1", Some(&source), 460),
        (image, "Strentch=1", Some(&source), 460),
        (b"".as_slice(), "", Some(&source), 460),
        (
            b"Image=missing_f5_fixture.spr".as_slice(),
            "",
            Some(&source),
            460,
        ),
        (image, "", None, 460),
    ] {
        let mut shell = frame(460, line, extra);
        let screen = &mut shell.screens_mut()[0];
        bind_legacy_world_screen(screen, provider);
        let root = screen.tree.widget(screen.root).unwrap();
        assert_eq!(root.local, RectI::new(1, 55, expected, 391));
        assert_eq!(root.props.get_i32("Width"), Some(expected));
    }
}

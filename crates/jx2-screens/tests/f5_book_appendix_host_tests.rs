use jx2_app::{
    input::{InputEvent, MouseButton},
    keycodes::KeyCode,
    GameSession,
};
use jx2_item::ROOM_EQUIP;
use jx2_protocol::{
    C2sNotify, C2sNotifyEnvelope, ClientPacket, ItemGridCoord, ProtocolDispatcher, S2cItemSync,
    ServerPacket,
};
use jx2_screens::host::{
    prepare_legacy_book_appendix_layout, world_item_layouts, ScreenHost,
    LEGACY_BOOK_APPENDIX_HASH as APPENDIX, LEGACY_F5_FRAME_HASH as FRAME,
};
use jx2_ui::{
    parse_layout,
    widgets::{FixedMetrics, MemoryClipboard},
    DawnUiShell, LayoutLoader, WidgetFlags,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::WorldSimulation;
use std::{path::Path, sync::Arc};

const METRICS: FixedMetrics = FixedMetrics { per_char: 7 };

fn book_host() -> ScreenHost {
    let root = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    let mut vfs = VirtualFileSystem::new(root, FindFileMode::PakFirst);
    for pak in [
        "shiina.pak",
        "update_c.pak",
        "settings_c.pak",
        "settings.pak",
        "ui.pak",
        "image.pak",
        "uimage.pak",
    ] {
        vfs.add_package(PakArchive::open(root.join("data").join(pak)).unwrap());
    }
    let vfs = Arc::new(vfs);
    let mut docs = world_item_layouts();
    let mut frame =
        String::from("[MainHead]\n._WndType=WndImage\nLeft=10\nTop=60\nWidth=260\nHeight=180\n");
    for tab in 0..4 {
        frame.push_str(&format!("[BtnInfoPad_{tab}]\n._WndType=WndButton\n._Parent=MainHead\nLeft={}\nTop=10\nWidth=45\nHeight=24\n",10+tab*55));
    }
    docs.push(parse_layout(frame.as_bytes(), FRAME));
    let mut panel =
        String::from("[Main]\n._WndType=WndImage\nLeft=300\nTop=60\nWidth=200\nHeight=420\n");
    for (i, name) in [
        "TxtPractice",
        "TxtProgress",
        "BtnAddPoint",
        "BtnAutoRead",
        "BtnSpeed_0",
        "BtnSpeed_2",
        "BtnClose",
        "BtnExchangePoint",
        "ImgKeyBack_0",
        "ImgKeyBack_New",
    ]
    .iter()
    .enumerate()
    {
        let class = if name.starts_with("Txt") {
            "WndText"
        } else {
            "WndButton"
        };
        panel.push_str(&format!(
            "[{name}]\n._WndType={class}\n._Parent=Main\nLeft=10\nTop={}\nWidth=100\nHeight=24\n",
            10 + 35 * i
        ));
    }
    docs.push(prepare_legacy_book_appendix_layout(&parse_layout(
        panel.as_bytes(),
        APPENDIX,
    )));
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new((800, 600), shell);
    let session = GameSession::new(WorldSimulation::new(vfs.clone()).unwrap());
    host.attach_world_items(session, &vfs, None).unwrap();
    let book = S2cItemSync::new(
        9501,
        0,
        0x6b,
        1,
        120,
        12,
        ItemGridCoord::new(ROOM_EQUIP, 0, 11),
    );
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(&ServerPacket::ItemSync(Box::new(book)))
        .unwrap();
    assert!(host.world_session_mut().unwrap().feed_network_frame(&bytes));
    host
}

fn open(host: &ScreenHost, hash: u32) -> bool {
    host.shell().screens().iter().any(|s| s.hash == hash)
}

fn click(host: &mut ScreenHost, name: &str, t: u32) {
    let hash = if name.starts_with("BtnInfoPad") {
        FRAME
    } else {
        APPENDIX
    };
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap();
    let w = screen.tree.widget(screen.tree.find(name).unwrap()).unwrap();
    assert!(w.flags.contains(WidgetFlags::INTERACTIVE), "{name}");
    let p = w.absolute.center();
    let logical = (p.x as f32, p.y as f32);
    let button = MouseButton::Left;
    host.handle_input(&InputEvent::MouseDown { button, logical }, t, &METRICS);
    host.handle_input(&InputEvent::MouseUp { button, logical }, t + 1, &METRICS);
}

fn checked(host: &ScreenHost, name: &str) -> bool {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == APPENDIX)
        .unwrap();
    screen
        .tree
        .widget(screen.tree.find(name).unwrap())
        .unwrap()
        .flags
        .contains(WidgetFlags::CHECKED)
}

fn assert_overlay(host: &mut ScreenHost, t: u32, practice: &str) {
    let draw = host.draw_list(t, &METRICS);
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == APPENDIX)
        .unwrap();
    for (name, value) in [("TxtPractice", practice), ("TxtProgress", "0/0")] {
        let id = screen.tree.find(name).unwrap();
        assert!(
            draw.texts()
                .any(|cmd| cmd.widget == id && cmd.text.as_ref() == value),
            "{name} should display {value}"
        );
    }
}

#[test]
fn book_appendix_opens_on_f5_tab2_draws_handles_scripts_and_closes() {
    let mut host = book_host();
    let f5 = InputEvent::KeyDown {
        code: KeyCode::F5,
        is_repeat: false,
    };
    assert_eq!(host.handle_input(&f5, 10, &METRICS).opened, Some(FRAME));
    assert!(!open(&host, APPENDIX));
    click(&mut host, "BtnInfoPad_2", 20);
    assert!(open(&host, APPENDIX));
    assert_overlay(&mut host, 25, "0/0");
    assert!(checked(&host, "BtnSpeed_0"));
    host.world_session_mut().unwrap().drain_outbound_packets();
    click(&mut host, "BtnAddPoint", 30);
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::book_add_point(0x0b, 0, 1)
        ))]
    );
    assert_overlay(&mut host, 35, "1/0");
    click(&mut host, "BtnAutoRead", 40);
    assert!(checked(&host, "BtnAutoRead"));
    click(&mut host, "BtnSpeed_2", 50);
    assert!(checked(&host, "BtnSpeed_2"));
    assert!(!checked(&host, "BtnSpeed_0"));
    click(&mut host, "BtnExchangePoint", 52);
    assert_overlay(&mut host, 53, "1/0");
    for (name, t) in [("ImgKeyBack_0", 54), ("ImgKeyBack_New", 56)] {
        click(&mut host, name, t);
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == APPENDIX)
            .unwrap();
        let id = screen.tree.find(name).unwrap();
        assert!(
            host.draw_list(t + 1, &METRICS)
                .quads()
                .any(|q| q.widget == id && q.tint == [245, 208, 96, 255]),
            "missing selection border on {name}"
        );
    }
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
    click(&mut host, "BtnClose", 60);
    assert!(!open(&host, APPENDIX));
    for (i, tab) in [0, 1, 3].into_iter().enumerate() {
        let t = 70 + 20 * i as u32;
        click(&mut host, "BtnInfoPad_2", t);
        assert!(checked(&host, "BtnAutoRead"));
        assert!(checked(&host, "BtnSpeed_2"));
        assert!(!checked(&host, "BtnSpeed_0"));
        click(&mut host, &format!("BtnInfoPad_{tab}"), t + 10);
        assert!(!open(&host, APPENDIX));
    }
    click(&mut host, "BtnInfoPad_2", 140);
    assert!(open(&host, APPENDIX));
    host.handle_input(&f5, 150, &METRICS);
    assert!(!open(&host, FRAME));
    assert!(!open(&host, APPENDIX));
}

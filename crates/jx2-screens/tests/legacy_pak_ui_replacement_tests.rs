//! `TASK-15-34-01`: Integration tests for `KUiCountDown` (`0x9d31_33c1`) PAK loading,
//! script binding, and `ScreenHost` click routing to `C2S 0x53`.

use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::{CountDownDialogView, GameSession};
use jx2_protocol::{
    C2sCountDownChoice, ClientPacket, ProtocolDispatcher, S2cCountDownDialog, ServerPacket,
};
use jx2_screens::host::{open_legacy_sprite_source, world_item_layouts, ScreenHost};
use jx2_screens::{equip_shop_panel, npc_dialog_panel};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{load_layout_from_pak, DawnUiShell, LayoutLoader};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";

fn mouse_down(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: pos,
    }
}

fn mouse_up(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseUp {
        button: MouseButton::Left,
        logical: pos,
    }
}

fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly"
    );
}

fn test_host_with_world() -> Option<ScreenHost> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        return None;
    }
    let data_dir = client_path.join("data");
    let source = open_legacy_sprite_source(&data_dir).ok()??;

    let mut docs = world_item_layouts();
    {
        let borrowed = source.borrow();
        let archives = borrowed.archives();
        let countdown_pak = archives
            .iter()
            .find(|p| p.contains_hash(npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH))?;
        let raw = load_layout_from_pak(
            countdown_pak,
            npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH,
        )
        .ok()?;
        docs.push(npc_dialog_panel::prepare_legacy_countdown_layout(&raw));
    }

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    shell.set_sprite_dimensions(Box::new(source));

    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        if pak_path.exists() {
            let archive = PakArchive::open(&pak_path).ok()?;
            vfs.add_package(archive);
        }
    }
    let vfs = Arc::new(vfs);
    let sim = WorldSimulation::new(Arc::clone(&vfs)).ok()?;
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new((800, 600), shell);
    host.attach_world_items(session, &vfs, None).ok()?;
    Some(host)
}

#[test]
fn countdown_dialog_hash_does_not_collide_with_equip_shop() {
    assert_eq!(npc_dialog_panel::COUNTDOWN_DIALOG_HASH, 0x4A58_352C);
    assert_eq!(equip_shop_panel::EQUIP_SHOP_PANEL_HASH, 0x4A58_352B);
    assert_ne!(
        npc_dialog_panel::COUNTDOWN_DIALOG_HASH,
        equip_shop_panel::EQUIP_SHOP_PANEL_HASH
    );
    assert_eq!(npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH, 0x9d31_33c1);
}

#[test]
fn countdown_pak_layout_loads_and_binds_scripts() {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    if !data_dir.exists() {
        return;
    }
    let update_c_path = data_dir.join("update_c.pak");
    let ui_path = data_dir.join("ui.pak");
    let pak = if update_c_path.exists() {
        PakArchive::open(&update_c_path).expect("open update_c.pak")
    } else {
        PakArchive::open(&ui_path).expect("open ui.pak")
    };
    let raw = load_layout_from_pak(&pak, npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH)
        .expect("load 0x9d31_33c1");
    let doc = npc_dialog_panel::prepare_legacy_countdown_layout(&raw);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(vec![doc]),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH));
    npc_dialog_panel::bind_legacy_npc_dialog_widgets(&mut shell.screens_mut()[0], |_| true);

    let screen = &shell.screens()[0];
    let first_id = screen.tree.find("FirstBtn").expect("FirstBtn");
    let close_id = screen.tree.find("BtnClose").expect("BtnClose");
    assert_eq!(
        screen
            .tree
            .widget(first_id)
            .and_then(|w| w.props.get_text("Script"))
            .as_deref(),
        Some("CountDownFirst()")
    );
    assert_eq!(
        screen
            .tree
            .widget(close_id)
            .and_then(|w| w.props.get_text("Script"))
            .as_deref(),
        Some("CountDownClose()")
    );

    npc_dialog_panel::sync_countdown_dialog_widgets(
        &mut shell,
        Some(&CountDownDialogView {
            duration_or_flag: 10,
            callback_id: 99,
            question: "Ready?".into(),
            options: vec!["Accept".into(), "Decline".into()],
        }),
        Some(4_200),
    );

    let screen = &shell.screens()[0];
    let info_id = screen.tree.find("Info").expect("Info");
    assert_eq!(
        screen
            .tree
            .widget(info_id)
            .and_then(|w| w.props.get_text("$Text"))
            .as_deref(),
        Some("Ready? (5s)")
    );
    assert_eq!(
        screen
            .tree
            .widget(first_id)
            .and_then(|w| w.props.get_text("$Label"))
            .as_deref(),
        Some("Accept")
    );
    assert_eq!(
        screen
            .tree
            .widget(close_id)
            .and_then(|w| w.props.get_text("$Label"))
            .as_deref(),
        Some("Decline")
    );
}

#[test]
fn countdown_scripts_dispatch_c2s_0x53_choices_and_close_screen() {
    let Some(mut host) = test_host_with_world() else {
        return;
    };
    let metrics = FixedMetrics { per_char: 8 };

    feed_s2c(
        &mut host,
        &ServerPacket::CountDownDialog(S2cCountDownDialog::new(
            5,
            0x55AA_0001,
            "Duel?",
            vec!["Yes".into(), "No".into()],
        )),
    );
    host.tick(16);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH),
        "0x9d3133c1 KUiCountDown must be open after S2C 0x7c"
    );

    let first_rect = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH)
            .expect("KUiCountDown screen");
        let id = screen.tree.find("FirstBtn").expect("FirstBtn");
        screen.tree.widget(id).unwrap().absolute
    };
    let first_pos = (
        first_rect.x as f32 + first_rect.width as f32 * 0.5,
        first_rect.y as f32 + first_rect.height as f32 * 0.5,
    );
    let _ = host.handle_input(&mouse_down(first_pos), 20, &metrics);
    let _ = host.handle_input(&mouse_up(first_pos), 24, &metrics);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| npc_dialog_panel::is_countdown_dialog_hash(s.hash)),
        "clicking FirstBtn must close KUiCountDown"
    );
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::CountDownChoice(C2sCountDownChoice {
            choice: 1,
            param: 0x55AA_0001,
        })]
    );
    let _ = host.handle_input(&mouse_up(first_pos), 28, &metrics);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    feed_s2c(
        &mut host,
        &ServerPacket::CountDownDialog(S2cCountDownDialog::new(
            5,
            0x55AA_0002,
            "Leave?",
            vec!["Stay".into(), "Close".into()],
        )),
    );
    host.tick(40);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH),
        "0x9d3133c1 KUiCountDown must reopen after second S2C 0x7c"
    );

    let close_rect = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == npc_dialog_panel::LEGACY_COUNTDOWN_DIALOG_HASH)
            .expect("KUiCountDown screen");
        let id = screen.tree.find("BtnClose").expect("BtnClose");
        screen.tree.widget(id).unwrap().absolute
    };
    let close_pos = (
        close_rect.x as f32 + close_rect.width as f32 * 0.5,
        close_rect.y as f32 + close_rect.height as f32 * 0.5,
    );
    let _ = host.handle_input(&mouse_down(close_pos), 44, &metrics);
    let _ = host.handle_input(&mouse_up(close_pos), 48, &metrics);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| npc_dialog_panel::is_countdown_dialog_hash(s.hash)),
        "clicking BtnClose must close KUiCountDown"
    );
    assert_eq!(
        host.world_session_mut().unwrap().drain_outbound_packets(),
        vec![ClientPacket::CountDownChoice(C2sCountDownChoice {
            choice: 0,
            param: 0x55AA_0002,
        })]
    );
}

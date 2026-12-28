use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::GameSession;
use jx2_protocol::{ProtocolDispatcher, S2cGTaskNotify, ServerPacket};
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_screens::script_bridge::{classify_open_target, OpenTarget};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, LayoutLoader};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use winit::event::ElementState;
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const BOUNTY_PANEL_HASH: u32 = 0x4A58_3722;

fn real_vfs() -> Option<Arc<VirtualFileSystem>> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    if !client_path.exists() {
        return None;
    }
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let pak_path = data_dir.join(pak_name);
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    Some(Arc::new(vfs))
}

fn feed_s2c(session: &mut GameSession, packet: &ServerPacket) -> bool {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    session.feed_network_frame(&bytes)
}

fn widget_text(host: &ScreenHost, screen_hash: u32, name: &str) -> String {
    host.shell()
        .screens()
        .iter()
        .find(|s| s.hash == screen_hash)
        .and_then(|s| s.tree.find(name).map(|id| (s, id)))
        .and_then(|(s, id)| s.tree.widget(id))
        .and_then(|w| w.props.get_text("$Text"))
        .map(|t| t.into_owned())
        .unwrap_or_default()
}

#[test]
fn diceweave_open_script_and_gtask_notify_drive_bounty_screen_through_host() {
    let Some(vfs) = real_vfs() else {
        return;
    };
    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let mut session = GameSession::new(sim);
    session
        .attach_quest_catalog_from_vfs(vfs.as_ref())
        .expect("attach_quest_catalog_from_vfs");

    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.set_world_vfs(Arc::clone(&vfs));
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");
    host.world_session_mut()
        .expect("world session")
        .attach_quest_catalog_from_vfs(vfs.as_ref())
        .expect("attach_quest_catalog_from_vfs");

    assert_eq!(classify_open_target("DiceWeave"), OpenTarget::Bounty);
    assert!(host
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"F7\", \"\", \"Open([[DiceWeave]])\")\n"
        )
        .expect("apply shortcut ini"));

    let metrics = FixedMetrics { per_char: 7 };
    let press = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::F7),
        ElementState::Pressed,
        false,
        None,
        100,
        &metrics,
    );
    let release = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::F7),
        ElementState::Released,
        false,
        None,
        110,
        &metrics,
    );
    assert!(press.consumed || release.consumed);

    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == BOUNTY_PANEL_HASH),
        "expected Bounty fallback screen 0x4A58_3722 to open"
    );
    assert_eq!(
        widget_text(&host, BOUNTY_PANEL_HASH, "WndTitle"),
        "Roll Item Dice"
    );

    assert!(feed_s2c(
        host.world_session_mut().expect("world session"),
        &ServerPacket::GTaskNotify(S2cGTaskNotify {
            param_a: 1,
            param_b: 3,
            param_c: 404,
            param_d: 909,
        }),
    ));
    host.tick(32);

    let status = widget_text(&host, BOUNTY_PANEL_HASH, "TxtStatus");
    assert!(
        status.contains("GTask notify: task=404 state=3"),
        "unexpected TxtStatus: {status}"
    );

    let center = {
        let screen = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == BOUNTY_PANEL_HASH)
            .expect("bounty screen open");
        let rect = screen
            .tree
            .find("BtnClose")
            .and_then(|id| screen.tree.widget(id))
            .expect("BtnClose widget")
            .absolute;
        (
            (rect.x + rect.width / 2) as f32,
            (rect.y + rect.height / 2) as f32,
        )
    };
    for (ev, ts) in [
        (
            InputEvent::MouseMove {
                physical: (f64::from(center.0), f64::from(center.1)),
                logical: center,
            },
            120,
        ),
        (
            InputEvent::MouseDown {
                button: MouseButton::Left,
                logical: center,
            },
            130,
        ),
        (
            InputEvent::MouseUp {
                button: MouseButton::Left,
                logical: center,
            },
            140,
        ),
    ] {
        let _ = host.handle_input(&ev, ts, &metrics);
    }

    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == BOUNTY_PANEL_HASH),
        "clicking BtnClose must close the Bounty screen"
    );
}

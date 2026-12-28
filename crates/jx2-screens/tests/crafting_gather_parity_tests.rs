use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_protocol::{ProtocolDispatcher, S2cOpenUiSync, S2cPlayerShowChat, ServerPacket};
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_screens::script_bridge::{classify_open_target, OpenTarget};
use jx2_ui::widgets::MemoryClipboard;
use jx2_ui::{DawnUiShell, LayoutLoader};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const VIEWPORT: (u32, u32) = (800, 600);
const COMPOSE_ITEM: u32 = 0x4A58_3610;
const NEW_GATHER: u32 = 0x4A58_3611;
const SWORD_COLLECTOR: u32 = 0x4A58_3613;
const COMPOSE_MOUNT: u32 = 0x4A58_3614;
const BAGUA_COMPOSE: u32 = 0x4A58_3615;

fn crafting_host() -> ScreenHost {
    let client = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    let data = jx2_vfs::resolve_or_default_child(client, "data");
    let mut vfs = VirtualFileSystem::new(client, FindFileMode::PakFirst);
    for name in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        let path = jx2_vfs::resolve_or_default_child(&data, name);
        vfs.add_package(PakArchive::open(path).unwrap_or_else(|err| panic!("open {name}: {err}")));
    }
    let vfs = Arc::new(vfs);
    let session =
        GameSession::new(WorldSimulation::new(Arc::clone(&vfs)).expect("world simulation"));
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach world items");
    host
}

fn feed_and_tick(host: &mut ScreenHost, packet: ServerPacket, now_ms: u32) {
    let mut dispatcher = ProtocolDispatcher::new();
    let frame = dispatcher
        .encode_s2c(&packet)
        .expect("encode server packet");
    assert!(host
        .world_session_mut()
        .expect("world session")
        .feed_network_frame(&frame));
    host.tick(now_ms);
}

fn open_screen_hashes(host: &ScreenHost) -> Vec<u32> {
    host.shell().screens().iter().map(|s| s.hash).collect()
}

#[test]
fn open_ui_sync_routes_sword_collector_and_compose_mount_and_ignores_others() {
    let mut host = crafting_host();
    let sync = |id| ServerPacket::OpenUiSync(S2cOpenUiSync::new(id, 0));

    feed_and_tick(&mut host, sync(S2cOpenUiSync::UI_ID_SWORD_COLLECTOR), 16);
    assert!(open_screen_hashes(&host).contains(&SWORD_COLLECTOR));

    feed_and_tick(&mut host, sync(S2cOpenUiSync::UI_ID_OFFLINE_TRADE), 32);
    assert!(!open_screen_hashes(&host).contains(&SWORD_COLLECTOR));
    let offline_trade_panel = host
        .shell()
        .screens()
        .iter()
        .find(|screen| screen.hash == COMPOSE_MOUNT)
        .expect("offline trade should open mount compose")
        .id;

    feed_and_tick(&mut host, sync(S2cOpenUiSync::UI_ID_MOUNT_COMPOSE), 48);
    let mount_compose_panel = host
        .shell()
        .screens()
        .iter()
        .find(|screen| screen.hash == COMPOSE_MOUNT)
        .expect("mount compose sync should open mount compose")
        .id;
    assert_ne!(offline_trade_panel, mount_compose_panel);
    let hashes = open_screen_hashes(&host);

    feed_and_tick(&mut host, sync(S2cOpenUiSync::UI_ID_NOOP_0D), 64);
    assert_eq!(open_screen_hashes(&host), hashes);
}

#[test]
fn open_target_table_and_doscript_reach_all_five_craft_sub_screens() {
    for target in [
        "compose",
        "lifeskill",
        "lifeskillui",
        "gather",
        "newgather",
        "bagua",
        "swordcollector",
        "siling",
    ] {
        assert_eq!(
            classify_open_target(target),
            OpenTarget::Crafting,
            "{target}"
        );
    }

    let mut host = crafting_host();
    let mut previous = None;
    for (time, script, expected) in [
        (16, "Open([[compose]])", COMPOSE_ITEM),
        (32, "Open([[gather]])", NEW_GATHER),
        (48, "Open([[bagua]])", BAGUA_COMPOSE),
        (64, "Open([[swordcollector]])", SWORD_COLLECTOR),
        (80, "Open([[siling]])", COMPOSE_MOUNT),
        (96, "Open([[newgather]])", NEW_GATHER),
        (112, "Open([[lifeskill]])", COMPOSE_ITEM),
    ] {
        let packet = ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, script));
        feed_and_tick(&mut host, packet, time);
        let hashes = open_screen_hashes(&host);
        assert!(
            hashes.contains(&expected),
            "{script} should open {expected:#x}"
        );
        if let Some(previous) = previous {
            assert!(
                !hashes.contains(&previous),
                "{script} should close {previous:#x}"
            );
        }
        previous = Some(expected);
    }
}

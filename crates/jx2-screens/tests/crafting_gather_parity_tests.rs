#[allow(dead_code)]
mod economy_legacy_common;
use jx2_app::input::{InputEvent, MouseButton};
use jx2_screens::host::LEGACY_COMPOSE_PROGRESS_HASH;
use jx2_ui::{parse_layout, OpenScreen, WidgetFlags, WndClass};
use std::path::Path;
use std::sync::Arc;

use jx2_app::GameSession;
use jx2_protocol::{
    C2sCatchLifeSkill, C2sNotifyEnvelope, ClientPacket, ProtocolDispatcher, S2cOpenUiSync,
    S2cPlayerShowChat, ServerPacket,
};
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
    crafting_host_with_shell(DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    ))
}
fn crafting_host_with_shell(shell: DawnUiShell) -> ScreenHost {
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

fn screen(host: &ScreenHost, hash: u32) -> &OpenScreen {
    host.shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("missing screen {hash:#x}"))
}
fn hidden(screen: &OpenScreen, name: &str) -> bool {
    let tree = &screen.tree;
    tree.widget(tree.find(name).unwrap())
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN)
}
fn hud_hidden(host: &ScreenHost) -> bool {
    let tree = &screen(host, LEGACY_COMPOSE_PROGRESS_HASH).tree;
    tree.widget(tree.root().unwrap())
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN)
}
fn text<'a>(screen: &'a OpenScreen, name: &str) -> std::borrow::Cow<'a, str> {
    let tree = &screen.tree;
    let w = tree
        .widget(tree.find(name).unwrap_or_else(|| panic!("missing {name}")))
        .unwrap();
    assert_eq!(w.class, WndClass::WndText);
    w.props.get_text("$Text").unwrap()
}

#[test]
fn compose_confirm_drives_hud_progress_and_hides_on_complete_without_clobbering_direct_calls() {
    let mut docs = world_item_layouts();
    docs.push(parse_layout(b"[Main]\n._WndType=WndWindow\nWidth=200\nHeight=30\n[txtLabel]\n._Parent=Main\n._WndType=WndText\nWidth=200\nHeight=20\n",LEGACY_COMPOSE_PROGRESS_HASH));
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(LEGACY_COMPOSE_PROGRESS_HASH, false, false));
    let mut host = crafting_host_with_shell(shell);
    let metrics = jx2_ui::widgets::FixedMetrics { per_char: 7 };
    host.set_compose_progress(2, 10, "Manual");
    host.tick_with(16, &metrics);
    assert!(!hud_hidden(&host));
    assert!(text(screen(&host, LEGACY_COMPOSE_PROGRESS_HASH), "txtLabel").contains("Manual"));
    host.set_compose_progress(0, 0, "");
    assert!(hud_hidden(&host));
    feed_and_tick(
        &mut host,
        ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, "Open([[compose]])")),
        20,
    );
    let compose = screen(&host, COMPOSE_ITEM);
    assert!(hidden(compose, "CancelCompose"));
    let rect = compose
        .tree
        .widget(compose.tree.find("Confirm").unwrap())
        .unwrap()
        .absolute;
    let logical = (
        (rect.x + rect.width / 2) as f32,
        (rect.y + rect.height / 2) as f32,
    );
    let button = MouseButton::Left;
    let _ = host.handle_input(&InputEvent::MouseDown { button, logical }, 24, &metrics);
    let _ = host.handle_input(&InputEvent::MouseUp { button, logical }, 28, &metrics);
    host.tick_with(32, &metrics);
    assert!(!hud_hidden(&host));
    assert!(text(screen(&host, LEGACY_COMPOSE_PROGRESS_HASH), "txtLabel").contains('%'));
    assert!(!hidden(screen(&host, COMPOSE_ITEM), "CancelCompose"));
    for tick in 1..=200 {
        host.tick_with(32 + 16 * tick, &metrics);
        if hud_hidden(&host) {
            break;
        }
    }
    assert!(hud_hidden(&host));
    assert!(hidden(screen(&host, COMPOSE_ITEM), "CancelCompose"));
}

#[test]
fn new_gather_start_stop_close_and_tick_drive_buttons_and_packets() {
    const LEGACY_NEW_GATHER: u32 = 0xd034_c259;

    let client = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    let data = jx2_vfs::resolve_or_default_child(client, "data");
    let ui_pak = PakArchive::open(data.join("ui.pak")).expect("open ui.pak for NewGather layout");
    let gather_doc = jx2_ui::load_layout_from_pak(&ui_pak, LEGACY_NEW_GATHER)
        .expect("load legacy NewGather layout");

    let mut docs = world_item_layouts();
    docs.push(parse_layout(
        b"[Main]\n._WndType=WndWindow\nWidth=200\nHeight=30\n[txtLabel]\n._Parent=Main\n._WndType=WndText\nWidth=200\nHeight=20\n",
        LEGACY_COMPOSE_PROGRESS_HASH,
    ));
    docs.push(gather_doc);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (800, 600),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open_full(LEGACY_COMPOSE_PROGRESS_HASH, false, false));
    let mut host = crafting_host_with_shell(shell);
    let metrics = jx2_ui::widgets::FixedMetrics { per_char: 7 };
    let mut now_ms = 0u32;

    let advance = |host: &mut ScreenHost, now_ms: &mut u32, delta_ms: u32| {
        let steps = (delta_ms / 16).max(1);
        for _ in 0..steps {
            *now_ms += 16;
            host.tick_with(*now_ms, &metrics);
        }
    };
    let click_at = |host: &mut ScreenHost, now_ms: &mut u32, point: (i32, i32)| {
        let logical = (point.0 as f32, point.1 as f32);
        let button = MouseButton::Left;
        *now_ms += 16;
        let _ = host.handle_input(
            &InputEvent::MouseDown { button, logical },
            *now_ms,
            &metrics,
        );
        *now_ms += 16;
        let _ = host.handle_input(&InputEvent::MouseUp { button, logical }, *now_ms, &metrics);
    };
    let widget_rect = |host: &ScreenHost, name: &str| {
        let s = screen(host, LEGACY_NEW_GATHER);
        s.tree.widget(s.tree.find(name).unwrap()).unwrap().absolute
    };

    feed_and_tick(
        &mut host,
        ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, "Open([[newgather]])")),
        16,
    );
    advance(&mut host, &mut now_ms, 16);
    assert!(!hidden(screen(&host, LEGACY_NEW_GATHER), "BtnStartGather"));
    assert!(hidden(screen(&host, LEGACY_NEW_GATHER), "BtnStopGather"));

    let start_rect = widget_rect(&host, "BtnStartGather");
    click_at(
        &mut host,
        &mut now_ms,
        (
            start_rect.x + start_rect.width / 2,
            start_rect.y + start_rect.height / 2,
        ),
    );
    let sent = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(
        sent,
        vec![
            ClientPacket::Notify(C2sNotifyEnvelope::standard(0x26, 1)),
            ClientPacket::CatchLifeSkill(C2sCatchLifeSkill::catch(1)),
        ]
    );
    assert!(hidden(screen(&host, LEGACY_NEW_GATHER), "BtnStartGather"));
    assert!(!hidden(screen(&host, LEGACY_NEW_GATHER), "BtnStopGather"));
    advance(&mut host, &mut now_ms, 32);
    assert!(!hud_hidden(&host));

    let stop_rect = widget_rect(&host, "BtnStopGather");
    click_at(
        &mut host,
        &mut now_ms,
        (
            stop_rect.x + stop_rect.width / 2,
            stop_rect.y + stop_rect.height / 2,
        ),
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
    assert!(!hidden(screen(&host, LEGACY_NEW_GATHER), "BtnStartGather"));
    assert!(hidden(screen(&host, LEGACY_NEW_GATHER), "BtnStopGather"));
    advance(&mut host, &mut now_ms, 48);
    assert!(hud_hidden(&host));

    let start_rect = widget_rect(&host, "BtnStartGather");
    click_at(
        &mut host,
        &mut now_ms,
        (
            start_rect.x + start_rect.width / 2,
            start_rect.y + start_rect.height / 2,
        ),
    );
    assert_eq!(
        host.world_session_mut()
            .unwrap()
            .drain_outbound_packets()
            .len(),
        2
    );

    let exit_rect = widget_rect(&host, "Exit");
    click_at(
        &mut host,
        &mut now_ms,
        (
            exit_rect.x + exit_rect.width - 4,
            exit_rect.y + exit_rect.height / 2,
        ),
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
    assert!(!open_screen_hashes(&host).contains(&LEGACY_NEW_GATHER));
    advance(&mut host, &mut now_ms, 64);
    assert!(hud_hidden(&host));
}

#[test]
fn bagua_and_compose_mount_hide_img_effect_and_promote_text_widgets() {
    use economy_legacy_common::{enter_legacy_economy_world, feed_world_s2c, legacy_data_dir};
    let Some(data) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&data);
    for (script, hash) in [
        ("Open([[bagua]])", 0x14f2_0c20),
        ("Open([[siling]])", 0x7f02_2fda),
    ] {
        feed_world_s2c(
            &mut h.host,
            &ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(8, 0, script)),
        );
        h.now_ms += 16;
        h.host.tick(h.now_ms);
        let panel = screen(&h.host, hash);
        assert!(hidden(panel, "ImgEffect"));
        if hash == 0x14f2_0c20 {
            assert!(hidden(panel, "BtnCancelCompose"));
            assert!(text(panel, "txtNeedMoney").starts_with("Need: "));
            assert_eq!(text(panel, "txtLinqi"), "Linqi: N/A");
            assert!(!text(panel, "txtDescription").is_empty());
        } else {
            assert!(text(panel, "txtChanceContent").contains('%'));
            assert!(text(panel, "txtCostContent").starts_with("Silver: "));
            assert!(!text(panel, "txtRuleDesc").is_empty());
        }
    }
}

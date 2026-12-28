use std::path::Path;
use std::sync::{Arc, OnceLock};

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::player::S2cPlayerNormalSync;
use jx2_protocol::{
    C2sNpcImmedCommandSync, C2sSetQuickBar, ClientPacket, NpcCommandKind, ProtocolDispatcher,
    ServerPacket,
};
use jx2_screens::host::{
    bind_legacy_quickbar_widgets, compose_legacy_f5_layout, legacy_quickbar_slot_target_at,
    prepare_legacy_quickbar_layout, world_item_layouts, ScreenHost, LEGACY_F5_FRAME_HASH,
    LEGACY_QUICKBAR_HASH,
};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, LayoutLoader, PointI, Widget, WidgetFlags};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const VIEWPORT: (u32, u32) = (800, 600);
const METRICS: FixedMetrics = FixedMetrics { per_char: 7 };
const PLAYER_ID: u32 = 1001;
const DRAG_SKILL: u16 = 105;
const F5_ROUTE_LAYOUT: u32 = 0xf2ac_33c8;
const HOTKEY_SKILL: u16 = 477;

fn test_host() -> ScreenHost {
    static VFS: OnceLock<Arc<VirtualFileSystem>> = OnceLock::new();
    let client = Path::new(CLIENT_DIR);
    let vfs = VFS.get_or_init(|| {
        let mut vfs = VirtualFileSystem::new(client, FindFileMode::PakFirst);
        for name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            vfs.add_package(PakArchive::open(client.join("data").join(name)).unwrap());
        }
        Arc::new(vfs)
    });
    let archives = ["shiina.pak", "update_c.pak", "ui.pak"]
        .map(|name| PakArchive::open(client.join("data").join(name)).unwrap());
    let loader = LayoutLoader::from_archive_hashes(
        &[LEGACY_QUICKBAR_HASH, LEGACY_F5_FRAME_HASH, F5_ROUTE_LAYOUT],
        &archives,
    )
    .unwrap();
    let mut docs = world_item_layouts();
    docs.push(compose_legacy_f5_layout(
        loader.by_hash(LEGACY_F5_FRAME_HASH).unwrap(),
        loader.by_hash(F5_ROUTE_LAYOUT).unwrap(),
        None,
    ));
    docs.push(prepare_legacy_quickbar_layout(
        loader.by_hash(LEGACY_QUICKBAR_HASH).unwrap(),
    ));
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_QUICKBAR_HASH));
    bind_legacy_quickbar_widgets(&mut shell.screens_mut()[0], |_| false);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    let sim = WorldSimulation::new(Arc::clone(vfs)).unwrap();
    host.attach_world_items(GameSession::new(sim), vfs, None)
        .unwrap();
    host
}

fn teach_skills(host: &mut ScreenHost) {
    let session = host.world_session_mut().unwrap();
    let mut dispatcher = ProtocolDispatcher::new();
    for packet in [
        ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: 0,
            weather: 0,
            reserved: [0; 4],
        }),
        ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: PLAYER_ID,
            sex: 1,
            figure: 1,
            level: 42,
            camp: 11,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 0,
            stat_17: 0,
            stat_19: 0,
            stat_1b: 0,
            stat_1d: 0,
            field_1f: 0,
            life: 100,
            field_27: 0,
            mana: 0,
            field_2f: 0,
            attr_11_raw: 0,
            field_33: 0,
            map_x: 0,
            map_y: 0,
            state_flags: 1,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Hero".into(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: Default::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        })),
    ] {
        assert!(session.feed_network_frame(dispatcher.encode_s2c(&packet).unwrap().as_ref()));
    }
    for id in [DRAG_SKILL, HOTKEY_SKILL] {
        let [low, high] = id.to_le_bytes();
        assert!(session.feed_network_frame(&[0x32, 3, low, high, 3, 0]));
        assert_eq!(session.effective_skill_level(id), Some(3));
    }
    assert_eq!(
        session
            .sim
            .world
            .skills
            .get(HOTKEY_SKILL)
            .unwrap()
            .skill_type,
        25
    );
}

fn widget<'a>(host: &'a ScreenHost, hash: u32, name: &str) -> &'a Widget {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == hash)
        .unwrap();
    screen.tree.widget(screen.tree.find(name).unwrap()).unwrap()
}

fn quickbar_widget<'a>(host: &'a ScreenHost, name: &str) -> &'a Widget {
    widget(host, LEGACY_QUICKBAR_HASH, name)
}

fn point_at(pos: PointI) -> (f32, f32) {
    (pos.x as f32, pos.y as f32)
}

fn press_key(host: &mut ScreenHost, code: KeyCode, at: u32) {
    host.handle_input(
        &InputEvent::KeyDown {
            code,
            is_repeat: false,
        },
        at,
        &METRICS,
    );
    host.handle_input(&InputEvent::KeyUp { code }, at + 1, &METRICS);
}

fn drag(host: &mut ScreenHost, from: (f32, f32), to: (f32, f32), at: u32) {
    host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: from,
        },
        at,
        &METRICS,
    );
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: to,
        },
        at + 1,
        &METRICS,
    );
}

fn click_quickbar(host: &mut ScreenHost, name: &str, at: u32) {
    let point = point_at(quickbar_widget(host, name).absolute.center());
    drag(host, point, point, at);
}

fn hidden(host: &ScreenHost, name: &str) -> bool {
    quickbar_widget(host, name)
        .flags
        .contains(WidgetFlags::HIDDEN)
}

fn subbar_slot(host: &ScreenHost, col: u8) -> PointI {
    let subbar = quickbar_widget(host, "SubBar");
    let template = quickbar_widget(host, "BarBox_0");
    let interval = subbar
        .props
        .get_i32("BoxIntervalX")
        .or_else(|| quickbar_widget(host, "Main").props.get_i32("BoxIntervalX"))
        .unwrap_or(42);
    PointI::new(
        template.absolute.x.max(subbar.absolute.x) + i32::from(col) * interval + 18,
        template.absolute.y.max(subbar.absolute.y) + 18,
    )
}

fn drain_packets(host: &mut ScreenHost) -> Vec<ClientPacket> {
    host.world_session_mut().unwrap().drain_outbound_packets()
}

#[test]
fn quickbar_expand_shows_subbar_and_hit_tests_slots() {
    let mut host = test_host();
    assert!(hidden(&host, "SubBar"));
    click_quickbar(&mut host, "BtnMainExpand", 10);
    assert!(!hidden(&host, "SubBar"));
    for col in 0..8 {
        assert_eq!(
            legacy_quickbar_slot_target_at(host.shell(), subbar_slot(&host, col)),
            Some((true, col))
        );
    }
    let sub_pos = subbar_slot(&host, 0);
    click_quickbar(&mut host, "BtnMainExpand", 20);
    assert!(hidden(&host, "SubBar"));
    assert_eq!(legacy_quickbar_slot_target_at(host.shell(), sub_pos), None);
}

#[test]
fn quickbar_lock_swaps_buttons_blocks_rebind_and_keeps_activation() {
    let mut host = test_host();
    teach_skills(&mut host);
    assert!(host
        .world_session_mut()
        .unwrap()
        .assign_quickbar(0, 0, 4, 3, i32::from(HOTKEY_SKILL))
        .is_some());
    drain_packets(&mut host);
    click_quickbar(&mut host, "BtnMainExpand", 10);
    assert!(!hidden(&host, "BarLock"));
    click_quickbar(&mut host, "BarLock", 20);
    assert!(hidden(&host, "BarLock"));
    assert!(!hidden(&host, "BarUnlock"));

    press_key(&mut host, KeyCode::F5, 30);
    let learned_skill = point_at(
        widget(&host, LEGACY_F5_FRAME_HASH, "SkillBox_2")
            .absolute
            .center(),
    );
    let target = subbar_slot(&host, 1);
    assert_eq!(
        legacy_quickbar_slot_target_at(host.shell(), target),
        Some((true, 1))
    );
    drag(&mut host, learned_skill, point_at(target), 40);
    assert!(drain_packets(&mut host).is_empty());

    drag(&mut host, learned_skill, learned_skill, 50);
    press_key(&mut host, KeyCode::Num1, 60);
    assert!(drain_packets(&mut host).is_empty());
    press_key(&mut host, KeyCode::Num1, 70);
    assert_eq!(
        drain_packets(&mut host),
        vec![ClientPacket::NpcImmedCommandSync(C2sNpcImmedCommandSync {
            npc_id: PLAYER_ID,
            cmd_kind: NpcCommandKind::from(0x11),
            param_x: i32::from(HOTKEY_SKILL),
            param_y: 3,
            param_z: 0,
        })]
    );

    click_quickbar(&mut host, "BarUnlock", 80);
    assert!(!hidden(&host, "BarLock"));
    assert!(hidden(&host, "BarUnlock"));
    drag(&mut host, learned_skill, point_at(target), 90);
    assert_eq!(
        drain_packets(&mut host),
        vec![ClientPacket::SetQuickBar(C2sSetQuickBar::new(
            1,
            1,
            4,
            3,
            i32::from(DRAG_SKILL)
        ))]
    );
}

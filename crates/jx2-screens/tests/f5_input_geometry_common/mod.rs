use jx2_app::{
    input::{InputEvent, MouseButton},
    keycodes::KeyCode,
    GameSession,
};
use jx2_protocol::{
    npc::NpcCommandKind,
    player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync},
    ClientPacket, ProtocolDispatcher, S2cSyncWorld, ServerPacket,
};
use jx2_screens::host::{ScreenHost, LEGACY_F5_FRAME_HASH, LEGACY_QUICKBAR_HASH};
use jx2_ui::{
    render::PakSpriteSource,
    widgets::{FixedMetrics, MemoryClipboard},
    DawnUiShell, LayoutLoader, OpenScreen, PointI, RectI, Widget, WidgetFlags,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use std::{
    cell::RefCell,
    path::Path,
    rc::Rc,
    sync::{Arc, OnceLock},
};

const VIEWPORT: (u32, u32) = (1024, 768);
pub const METRICS: FixedMetrics = FixedMetrics { per_char: 7 };

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LOCAL_PLAYER_ID: u32 = 1001;
const LOCAL_MPS: (i32, i32) = (3 * 512 + 128, 3 * 1024 + 128);
const SKILL_NORMAL_ATTACK: u16 = 1;

fn real_vfs() -> Arc<VirtualFileSystem> {
    static CACHED_VFS: OnceLock<Arc<VirtualFileSystem>> = OnceLock::new();
    Arc::clone(CACHED_VFS.get_or_init(|| {
        let client_path = Path::new(REAL_CLIENT_DIR);
        assert!(
            client_path.exists(),
            "real client folder missing: {REAL_CLIENT_DIR}"
        );
        let data_dir = client_path.join("data");
        let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
        for pak_name in ["update_c.pak"]
            .into_iter()
            .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
        {
            let pak_path = data_dir.join(pak_name);
            assert!(
                pak_path.exists(),
                "required pak missing: {}",
                pak_path.display()
            );
            let archive = PakArchive::open(&pak_path)
                .unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
            vfs.add_package(archive);
        }
        Arc::new(vfs)
    }))
}

pub fn feed_s2c(host: &mut ScreenHost, packet: &ServerPacket) {
    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(packet)
        .expect("S2C packet must encode cleanly")
        .to_vec();
    let session = host.world_session_mut().expect("world session");
    assert!(
        session.feed_network_frame(&bytes),
        "S2C packet must apply cleanly: {packet:?}"
    );
}

pub fn route(host: &mut ScreenHost, route: u8) {
    feed_s2c(
        host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: LOCAL_PLAYER_ID,
            sex: u8::from(RoleSex::Male),
            figure: 0,
            level: 30,
            camp: route,
            raw_0b: 0,
            aux_0c: 0,
            exp_low: 0,
            exp_high: 0,
            stat_15: 0,
            stat_17: 0,
            stat_19: 0,
            stat_1b: 0,
            stat_1d: 0,
            field_1f: 100,
            life: 100,
            field_27: 100,
            mana: 100,
            field_2f: 0,
            attr_11_raw: 100,
            field_33: 0,
            map_x: LOCAL_MPS.0,
            map_y: LOCAL_MPS.1,
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "LocalHero".to_owned(),
            secondary_name: String::new(),
            feature_flags: 0,
            player_word_ee: 0,
            anti_addiction: AntiAddictionState::default(),
            stat_f9: 0,
            stat_fd: 0,
            stat_101: 0,
            stat_105: 0,
            stat_109: 0,
            tong_name_id: 0,
        })),
    );
}

pub fn open_host(with_source: bool) -> ScreenHost {
    setup(with_source, LEGACY_QUICKBAR_HASH)
}

pub fn setup(with_source: bool, initial: u32) -> ScreenHost {
    let data = Path::new(REAL_CLIENT_DIR).join("data");
    let archives = ["shiina.pak", "update_c.pak", "ui.pak"]
        .map(|name| PakArchive::open(data.join(name)).unwrap());
    let mut host = if with_source {
        let source = Rc::new(RefCell::new(PakSpriteSource::from_data_dir(&data).unwrap()));
        ScreenHost::with_archived_layout(VIEWPORT, source, initial).unwrap()
    } else {
        let loader = LayoutLoader::from_archive_hashes(&[LEGACY_QUICKBAR_HASH], &archives).unwrap();
        let mut shell = DawnUiShell::new(loader, (1024, 768), Box::new(MemoryClipboard::default()));
        assert!(shell.open(LEGACY_QUICKBAR_HASH));
        ScreenHost::new(VIEWPORT, shell)
    };
    let vfs = real_vfs();
    let session = GameSession::new(WorldSimulation::new(vfs.clone()).unwrap());
    host.attach_world_items(session, &vfs, None).unwrap();
    host.attach_legacy_f5_assets(&archives);
    feed_s2c(
        &mut host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 100,
            region_id: RegionCoord::new(3, 3).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    route(&mut host, 11);
    {
        let session = host.world_session_mut().expect("world session");
        session
            .sim
            .world
            .local_skills
            .apply_learned_level(SKILL_NORMAL_ATTACK, 1);
        assert!(session.select_left_skill(SKILL_NORMAL_ATTACK, None));
        let _ = session.drain_outbound_packets();
    }
    host.tick(10);
    let _ = host.world_session_mut().unwrap().drain_outbound_packets();
    key(&mut host, KeyCode::F5, 20);
    host
}

pub fn key(host: &mut ScreenHost, code: KeyCode, time: u32) {
    host.handle_input(
        &InputEvent::KeyDown {
            code,
            is_repeat: false,
        },
        time,
        &METRICS,
    );
}

pub fn screen(host: &ScreenHost) -> &OpenScreen {
    host.shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
        .expect("F5 open")
}

pub fn widget<'a>(host: &'a ScreenHost, name: &str) -> &'a Widget {
    let tree = &screen(host).tree;
    tree.widget(tree.find(name).unwrap_or_else(|| panic!("missing {name}")))
        .unwrap()
}

pub fn root(host: &ScreenHost) -> RectI {
    widget(host, "MainHead").absolute
}

pub fn relative(host: &ScreenHost, x: i32, y: i32) -> PointI {
    let r = root(host);
    PointI::new(r.x + x, r.y + y)
}

pub fn center(host: &ScreenHost, name: &str) -> PointI {
    let r = widget(host, name).absolute;
    PointI::new(r.x + r.width / 2, r.y + r.height / 2)
}

pub fn press(host: &mut ScreenHost, p: PointI, t: u32) -> jx2_ui::ShellResult {
    host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: (p.x as f32, p.y as f32),
        },
        t,
        &METRICS,
    )
}

pub fn release(host: &mut ScreenHost, p: PointI, t: u32) -> jx2_ui::ShellResult {
    host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: (p.x as f32, p.y as f32),
        },
        t,
        &METRICS,
    )
}

pub fn motion(host: &mut ScreenHost, p: PointI, t: u32) {
    host.handle_input(
        &InputEvent::MouseMove {
            logical: (p.x as f32, p.y as f32),
            physical: (p.x.into(), p.y.into()),
        },
        t,
        &METRICS,
    );
}

pub fn no_packets(host: &mut ScreenHost) {
    let packets = host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(packets.is_empty(), "unexpected {packets:?}");
}

pub fn ui_click(host: &mut ScreenHost, p: PointI, t: u32) {
    let down = press(host, p, t);
    assert!(down.consumed, "{p:?}");
    release(host, p, t + 1);
    no_packets(host);
}

pub fn assert_tab(host: &ScreenHost, tab: usize) {
    for i in 0..4 {
        assert_eq!(
            widget(host, &format!("BtnInfoPad_{i}"))
                .flags
                .contains(WidgetFlags::CHECKED),
            i == tab
        );
    }
}

pub fn tab(host: &mut ScreenHost, i: usize, t: u32) {
    let before = root(host);
    let p = center(host, &format!("BtnInfoPad_{i}"));
    let previous = (0..4)
        .find(|j| {
            widget(host, &format!("BtnInfoPad_{j}"))
                .flags
                .contains(WidgetFlags::CHECKED)
        })
        .unwrap();
    assert!(press(host, p, t).consumed);
    assert_tab(host, previous);
    release(host, p, t + 1);
    no_packets(host);
    assert_tab(host, i);
    assert_eq!(root(host), before);
}

pub fn assert_move(host: &mut ScreenHost, p: PointI) {
    let dest = host
        .world_camera()
        .unwrap()
        .screen_to_world(jx2_render::ScreenCoord::new(p.x as f32, p.y as f32), 0);
    let packets = host.world_session_mut().unwrap().drain_outbound_packets();
    let [ClientPacket::NpcCommandSync(cmd)] = packets.as_slice() else {
        panic!("expected a single move, got {packets:?}")
    };
    assert_eq!(cmd.cmd_kind, NpcCommandKind::MoveTo);
    assert_eq!((cmd.param_x, cmd.param_y), (dest.x, dest.y));
}

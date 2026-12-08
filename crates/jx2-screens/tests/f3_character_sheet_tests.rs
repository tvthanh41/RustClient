use std::path::Path;
use std::sync::Arc;

use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_app::{GameSession, LocalPlayerIdentity};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    compose_legacy_f3_layout, load_layout_from_pak, DawnUiShell, LayoutLoader,
    LEGACY_F3_EQUIP_HASH, LEGACY_F3_FRAME_HASH,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const LOCAL_PLAYER_ID: u32 = 1001;
const VIEWPORT: (u32, u32) = (800, 600);

fn real_vfs_and_legacy_f3_host() -> ScreenHost {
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
        let archive =
            PakArchive::open(&pak_path).unwrap_or_else(|e| panic!("cannot open {pak_name}: {e}"));
        vfs.add_package(archive);
    }
    let vfs = Arc::new(vfs);

    let ui_paks: Vec<PakArchive> = ["shiina.pak", "ui.pak"]
        .iter()
        .filter_map(|name| PakArchive::open(data_dir.join(name)).ok())
        .collect();
    let load_doc = |hash: u32| {
        ui_paks
            .iter()
            .find(|pak| pak.contains_hash(hash))
            .and_then(|pak| load_layout_from_pak(pak, hash).ok())
            .unwrap_or_else(|| panic!("missing legacy layout 0x{hash:08x}"))
    };
    let legacy_f3 = compose_legacy_f3_layout(
        &load_doc(LEGACY_F3_FRAME_HASH),
        &load_doc(LEGACY_F3_EQUIP_HASH),
    );

    let mut docs = world_item_layouts();
    docs.push(legacy_f3);

    let sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items should succeed");
    host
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

fn player_sync_packet(name: &str, sex: u8, level: u8, exp_low: u32) -> ServerPacket {
    ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
        player_id: LOCAL_PLAYER_ID,
        sex,
        figure: 1,
        level,
        camp: 2,
        raw_0b: 0,
        aux_0c: 0,
        exp_low,
        exp_high: 0,
        stat_15: 20,
        stat_17: 20,
        stat_19: 20,
        stat_1b: 20,
        stat_1d: 20,
        field_1f: 0,
        life: 1000,
        field_27: 1000,
        mana: 500,
        field_2f: 500,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags: if sex == u8::from(RoleSex::Male) {
            0x0001
        } else {
            0x0000
        },
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: name.to_string(),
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
    }))
}

fn open_legacy_f3(host: &mut ScreenHost, metrics: &FixedMetrics) {
    let res = host.handle_input(
        &InputEvent::KeyDown {
            code: KeyCode::F3,
            is_repeat: false,
        },
        100,
        metrics,
    );
    assert_eq!(res.opened, Some(LEGACY_F3_FRAME_HASH));
}

fn f3_widget_texts(host: &ScreenHost, widget_name: &str, metrics: &FixedMetrics) -> Vec<String> {
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
        .expect("legacy F3 screen must be open");
    let wid = screen
        .tree
        .find(widget_name)
        .unwrap_or_else(|| panic!("legacy F3 missing widget {widget_name}"));
    let draw = host.draw_list(100, metrics);
    draw.texts()
        .filter(|cmd| cmd.widget == wid)
        .map(|cmd| cmd.text.to_string())
        .collect()
}

#[test]
fn local_player_identity_tracks_world_entity_fields() {
    let mut host = real_vfs_and_legacy_f3_host();
    assert_eq!(
        host.world_session()
            .expect("session")
            .local_player_identity(),
        None
    );

    feed_s2c(
        &mut host,
        &player_sync_packet("ThanhLong", u8::from(RoleSex::Male), 60, 12_345),
    );
    let session = host.world_session().expect("session");
    let walk_speed = u8::try_from(session.sim.world.templates.player_walk_speed).unwrap_or(u8::MAX);
    let run_speed = u8::try_from(session.sim.world.templates.player_run_speed).unwrap_or(u8::MAX);
    assert_eq!(
        session.local_player_identity(),
        Some(LocalPlayerIdentity {
            name: "ThanhLong".to_string(),
            sex: u8::from(RoleSex::Male),
            level: 60,
            move_speed: walk_speed,
        })
    );

    assert!(host
        .world_session_mut()
        .expect("session")
        .set_run_mode(true));
    assert_eq!(
        host.world_session()
            .expect("session")
            .local_player_identity()
            .expect("identity")
            .move_speed,
        run_speed
    );
}

#[test]
fn legacy_f3_renders_identity_exp_five_elements_and_zero_em_dash() {
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = real_vfs_and_legacy_f3_host();
    open_legacy_f3(&mut host, &metrics);

    // Unbound player: fallback "-" for WndSubTitle, WndLabel, TxtCurLevelExp, TxtNextLevelExp; "0" for 5-elements; zero \u{2014}.
    assert_eq!(f3_widget_texts(&host, "WndSubTitle", &metrics), vec!["-"]);
    assert_eq!(f3_widget_texts(&host, "WndLabel", &metrics), vec!["-"]);
    let next_exp_unbound = f3_widget_texts(&host, "TxtNextLevelExp", &metrics);
    assert!(
        next_exp_unbound.iter().any(|t| t.ends_with(" -")),
        "TxtNextLevelExp must render ASCII '-' fallback, got {next_exp_unbound:?}"
    );
    for idx in 0..5 {
        assert_eq!(
            f3_widget_texts(&host, &format!("txtElementDefend_{idx}"), &metrics),
            vec!["0"],
            "txtElementDefend_{idx} must render '0'"
        );
        assert_eq!(
            f3_widget_texts(&host, &format!("txtElementAttack_{idx}"), &metrics),
            vec!["0"],
            "txtElementAttack_{idx} must render '0'"
        );
    }
    let unbound_draw = host.draw_list(100, &metrics);
    assert!(
        unbound_draw
            .texts()
            .all(|cmd| !cmd.text.contains('\u{2014}')),
        "unbound F3 DrawList must contain zero \\u{{2014}} characters"
    );

    // Bound Male player ("Nam").
    feed_s2c(
        &mut host,
        &player_sync_packet("ThanhLong", u8::from(RoleSex::Male), 60, 12_345),
    );
    assert_eq!(
        f3_widget_texts(&host, "WndSubTitle", &metrics),
        vec!["ThanhLong"]
    );
    assert_eq!(f3_widget_texts(&host, "WndLabel", &metrics), vec!["Nam"]);
    let male_draw = host.draw_list(100, &metrics);
    assert!(
        male_draw.texts().all(|cmd| !cmd.text.contains('\u{2014}')),
        "bound male F3 DrawList must contain zero \\u{{2014}} characters"
    );

    // Bound Female player ("Nữ") on a fresh session.
    let mut female_host = real_vfs_and_legacy_f3_host();
    open_legacy_f3(&mut female_host, &metrics);
    feed_s2c(
        &mut female_host,
        &player_sync_packet("BachLien", u8::from(RoleSex::Female), 75, 54_321),
    );
    assert_eq!(
        f3_widget_texts(&female_host, "WndSubTitle", &metrics),
        vec!["BachLien"]
    );
    assert_eq!(
        f3_widget_texts(&female_host, "WndLabel", &metrics),
        vec!["Nữ"]
    );
    let female_draw = female_host.draw_list(100, &metrics);
    assert!(
        female_draw
            .texts()
            .all(|cmd| !cmd.text.contains('\u{2014}')),
        "bound female F3 DrawList must contain zero \\u{{2014}} characters"
    );
}

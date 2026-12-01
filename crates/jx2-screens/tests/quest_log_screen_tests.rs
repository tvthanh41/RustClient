use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::npc::S2cSyncWorld;
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{ProtocolDispatcher, ServerPacket};
use jx2_quest::MainEventDef;
use jx2_screens::host::{world_item_layouts, ScreenHost};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{DawnUiShell, LayoutLoader};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{RegionCoord, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const F11_QUEST_LOG_HASH: u32 = 0x4A58_350B;
const SYSTEM_MENU_HASH: u32 = 0x4A58_3502;
const VIEWPORT: (u32, u32) = (800, 600);

fn item_vfs() -> Arc<VirtualFileSystem> {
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
    Arc::new(vfs)
}

fn world_host(vfs: &Arc<VirtualFileSystem>, shell: DawnUiShell) -> ScreenHost {
    let sim = WorldSimulation::new(Arc::clone(vfs)).expect("WorldSimulation must initialize");
    let session = GameSession::new(sim);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, vfs, None)
        .expect("attach_world_items should succeed");
    host
}

fn make_shell() -> DawnUiShell {
    DawnUiShell::new(
        LayoutLoader::from_docs(world_item_layouts()),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    )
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

fn bind_local_player(host: &mut ScreenHost) {
    feed_s2c(
        host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_s2c(
        host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
            camp: 2,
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
            state_flags: 0x0001,
            bag_silver: 0,
            storage_silver: 0,
            tong_name: String::new(),
            tong_title: String::new(),
            tong_field: 0,
            tong_flag: 0,
            stall_name: String::new(),
            name: "Hero".to_string(),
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
    let _ = host
        .world_session_mut()
        .expect("world session")
        .drain_outbound_packets();
}

fn key_down(code: KeyCode, is_repeat: bool) -> InputEvent {
    InputEvent::KeyDown { code, is_repeat }
}

fn mouse_down(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseDown {
        button: MouseButton::Left,
        logical: pos,
    }
}

#[test]
fn f11_toggles_quest_log_and_ignores_repeat() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());

    let open_res = host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(F11_QUEST_LOG_HASH));
    assert!(open_res.consumed);
    assert!(open_res.redraw);

    let draw = host.draw_list(10, &metrics);
    assert!(draw.texts().any(|t| t.text.as_ref() == "QUEST LOG"));
    assert!(draw.texts().any(|t| t.text.as_ref() == "NO QUESTS"));

    let repeat_res = host.handle_input(&key_down(KeyCode::F11, true), 20, &metrics);
    assert_eq!(repeat_res.opened, None);
    assert_eq!(repeat_res.closed, None);

    let close_res = host.handle_input(&key_down(KeyCode::F11, false), 30, &metrics);
    assert_eq!(close_res.closed, Some(F11_QUEST_LOG_HASH));
    assert!(close_res.consumed);
    assert!(close_res.redraw);
    assert!(host.shell().screens().is_empty());
}

#[test]
fn esc_closes_quest_log_before_system_menu() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());

    let open_res = host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(F11_QUEST_LOG_HASH));

    let first_esc = host.handle_input(&key_down(KeyCode::Escape, false), 20, &metrics);
    assert_eq!(first_esc.closed, Some(F11_QUEST_LOG_HASH));
    assert_eq!(first_esc.opened, None);
    assert!(host.shell().screens().is_empty());

    let second_esc = host.handle_input(&key_down(KeyCode::Escape, false), 30, &metrics);
    assert_eq!(second_esc.opened, Some(SYSTEM_MENU_HASH));
}

#[test]
fn modal_blocks_f11() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut shell = make_shell();
    assert!(shell.open_modal(SYSTEM_MENU_HASH));
    let mut host = world_host(&vfs, shell);

    let res = host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics);
    assert_eq!(res.opened, None);
    assert_eq!(res.closed, None);
    let hashes: Vec<u32> = host.shell().screens().iter().map(|s| s.hash).collect();
    assert_eq!(hashes, vec![SYSTEM_MENU_HASH]);
}

#[test]
fn quest_log_renders_live_states_and_selection() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());
    bind_local_player(&mut host);

    {
        let session = host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&[0x33, 0x18, 2, 0, 1, 0, 5, 0, 0, 0]));
        session.quest_catalog_mut().insert_main_event(
            7,
            MainEventDef {
                title: "MAIN 7".into(),
                finish_step: 3,
            },
        );
        assert!(session.feed_network_frame(&[0x50, 7, 0, 0, 0, 1, 0, 0, 0]));
        assert!(session.drain_outbound_packets().is_empty());
    }

    let open_res = host.handle_input(&key_down(KeyCode::F11, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(F11_QUEST_LOG_HASH));

    let draw_open = host.draw_list(10, &metrics);
    for expected in [
        "TASKS",
        "TASK 2-5 - ACTIVE",
        "WORLD QUESTS",
        "MAIN 7 - IN PROGRESS",
    ] {
        assert!(
            draw_open.texts().any(|t| t.text.as_ref() == expected),
            "expected text {expected:?}"
        );
    }
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    let main_quest = draw_open
        .texts()
        .find(|text| text.text.as_ref() == "MAIN 7 - IN PROGRESS")
        .unwrap()
        .rect
        .center();
    let click_res = host.handle_input(
        &mouse_down((main_quest.x as f32, main_quest.y as f32)),
        20,
        &metrics,
    );
    assert!(click_res.consumed);
    assert!(click_res.redraw);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());

    let draw_selected = host.draw_list(20, &metrics);
    let step_in_progress = draw_selected
        .texts()
        .find(|t| t.text.as_ref() == "STEP 1/3")
        .expect("STEP 1/3 must be drawn");
    assert_eq!(step_in_progress.color, [255, 255, 0]);

    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x50, 7, 0, 0, 0, 3, 0, 0, 0]));
    let draw_completed = host.draw_list(30, &metrics);
    assert!(draw_completed
        .texts()
        .any(|t| t.text.as_ref() == "MAIN 7 - COMPLETED"));
    let step_completed = draw_completed
        .texts()
        .find(|t| t.text.as_ref() == "STEP 3/3")
        .expect("STEP 3/3 must be drawn");
    assert_eq!(step_completed.color, [240, 240, 240]);
    assert!(host
        .world_session_mut()
        .unwrap()
        .drain_outbound_packets()
        .is_empty());
}

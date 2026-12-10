use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_protocol::npc::{PackedNpcPosition, S2cNpcPosMinSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNotify, C2sNotifyBig, C2sNotifyEnvelope, C2sSetQuickBar, ClientPacket, ProtocolDispatcher,
    S2cOpenUiSync, S2cPlayerShowChat, ServerPacket,
};
use jx2_screens::host::{
    compose_legacy_f5_layout, world_item_layouts, ScreenHost, LEGACY_F5_FRAME_HASH,
};
use jx2_screens::npc_dialog_panel::{NPC_MSG_SEL_HASH, NPC_TALK_INFO_HASH};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{parse_layout, DawnUiShell, DrawItem, LayoutLoader, RectI, SpriteKey};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{
    RegionCoord, SkillDef, SkillTable, WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE,
};

const REAL_CLIENT_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original";
const F5_SKILLS_HASH: u32 = 0x4A58_3505;
const F5_INFO_HASH: u32 = 0x4A58_3524;
const SYSTEM_MENU_HASH: u32 = 0x4A58_3502;
const VIEWPORT: (u32, u32) = (800, 600);

fn pak_vfs(pak_names: &[&str]) -> Arc<VirtualFileSystem> {
    let client_path = Path::new(REAL_CLIENT_DIR);
    assert!(
        client_path.exists(),
        "real client folder missing: {REAL_CLIENT_DIR}"
    );
    let data_dir = client_path.join("data");
    let mut vfs = VirtualFileSystem::new(client_path, FindFileMode::PakFirst);
    for pak_name in pak_names {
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

fn item_vfs() -> Arc<VirtualFileSystem> {
    let mut paks = vec!["update_c.pak"];
    paks.extend_from_slice(NPC_FIXTURE_ARCHIVE_PRECEDENCE);
    pak_vfs(&paks)
}

fn skill_metadata_vfs() -> Arc<VirtualFileSystem> {
    pak_vfs(&["settings.pak", "settings_c.pak", "ui.pak", "image.pak"])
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

fn feed_local_player_route(host: &mut ScreenHost, route: u8) {
    feed_s2c(
        host,
        &ServerPacket::PlayerNormalSync(Box::new(S2cPlayerNormalSync {
            player_id: 1001,
            sex: u8::from(RoleSex::Male),
            figure: 1,
            level: 42,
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
}

fn bind_local_player_with_route(host: &mut ScreenHost, route: u8) {
    feed_s2c(
        host,
        &ServerPacket::SyncWorld(S2cSyncWorld {
            subworld_id: 1,
            region_id: RegionCoord::new(0, 0).region_id(),
            weather: 0,
            reserved: [0; 4],
        }),
    );
    feed_local_player_route(host, route);
}

fn bind_local_player(host: &mut ScreenHost) {
    bind_local_player_with_route(host, 2);
}

fn feed_learned_skill_raw(host: &mut ScreenHost, skill_id: u16, level: u16) {
    let mut frame = [0x32u8, 3, 0, 0, 0, 0];
    frame[2..4].copy_from_slice(&skill_id.to_le_bytes());
    frame[4..6].copy_from_slice(&level.to_le_bytes());
    let session = host
        .world_session_mut()
        .expect("world session must be attached");
    assert!(
        session.feed_network_frame(&frame),
        "0x32/3 frame must apply cleanly"
    );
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

fn mouse_up(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseUp {
        button: MouseButton::Left,
        logical: pos,
    }
}

fn drag_left(
    host: &mut ScreenHost,
    from: (f32, f32),
    to: (f32, f32),
    now_ms: u32,
    metrics: &FixedMetrics,
) {
    let _ = host.handle_input(&mouse_down(from), now_ms, metrics);
    let _ = host.handle_input(&mouse_up(to), now_ms + 10, metrics);
}

fn drain_packets(host: &mut ScreenHost) -> Vec<ClientPacket> {
    host.world_session_mut()
        .expect("world session must be attached")
        .drain_outbound_packets()
}

#[test]
fn f5_panel_renders_learned_skills_scrolls_and_respects_modals() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };

    // 1. Fresh F5 opens F5_SKILLS_HASH; z-order: QuickBar HUD < F5 background < LEARNED SKILLS.
    let mut host = world_host(&vfs, make_shell());
    bind_local_player(&mut host);
    host.world_session_mut().unwrap().sim.world.skills = Default::default();
    {
        let session = host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&[0x32, 3, 42, 0, 3, 0]));
        session.sim.world.skills.insert(SkillDef {
            id: 42,
            skill_type: 0,
            max_level: 5,
            max_expand_level: 5,
        });
    }

    let open_res = host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(F5_SKILLS_HASH));
    assert!(open_res.consumed);
    assert!(open_res.redraw);
    assert_eq!(host.shell().screens().len(), 1);
    let f5_id = host.shell().screens()[0].id;

    let draw_1 = host.draw_list(10, &metrics);
    let qb_col2_rect = RectI::new(104, 548, 40, 40);
    let f5_bg_rect = RectI::new(330, 96, 256, 240);
    let qb_col2_idx = draw_1
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::Quad(q) if q.dst == qb_col2_rect && q.key == SpriteKey::SOLID))
        .expect("QuickBar column 2 background quad must be drawn");
    let f5_bg_idx = draw_1
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::Quad(q) if q.dst == f5_bg_rect && q.key == SpriteKey::SOLID))
        .expect("F5 panel background quad must be drawn");
    let title_idx = draw_1
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::Text(t) if t.text.as_ref() == "LEARNED SKILLS"))
        .expect("LEARNED SKILLS title must be drawn");
    assert!(
        qb_col2_idx < f5_bg_idx,
        "QuickBar HUD must render before F5"
    );
    assert!(
        f5_bg_idx < title_idx,
        "F5 background must render before title"
    );
    assert!(
        draw_1
            .texts()
            .any(|t| t.text.as_ref() == "SKILL 42 LV 3 MAX 5"),
        "F5 must render learned skill 42 with MAX 5"
    );

    let repeat_res = host.handle_input(&key_down(KeyCode::F5, true), 20, &metrics);
    assert_eq!(repeat_res.opened, None);
    assert_eq!(repeat_res.closed, None);
    assert_eq!(host.shell().screens().len(), 1);
    assert_eq!(host.shell().screens()[0].id, f5_id);

    // 2. Modal SYSTEM_MENU_HASH on top of F5: F5 row before SYSTEM MENU; fresh F5 blocked; Esc + F5 closes F5.
    let mut modal_shell = make_shell();
    assert!(modal_shell.open(F5_SKILLS_HASH));
    assert!(modal_shell.open_modal(SYSTEM_MENU_HASH));
    let mut modal_host = world_host(&vfs, modal_shell);
    bind_local_player(&mut modal_host);
    modal_host.world_session_mut().unwrap().sim.world.skills = Default::default();
    {
        let session = modal_host.world_session_mut().unwrap();
        assert!(session.feed_network_frame(&[0x32, 3, 42, 0, 3, 0]));
        session.sim.world.skills.insert(SkillDef {
            id: 42,
            skill_type: 0,
            max_level: 5,
            max_expand_level: 5,
        });
    }

    let modal_draw = modal_host.draw_list(30, &metrics);
    let f5_row_idx = modal_draw
        .items
        .iter()
        .position(
            |item| matches!(item, DrawItem::Text(t) if t.text.as_ref() == "SKILL 42 LV 3 MAX 5"),
        )
        .expect("F5 skill row must render under modal");
    let sys_menu_idx = modal_draw
        .items
        .iter()
        .position(|item| matches!(item, DrawItem::Text(t) if t.text.as_ref() == "SYSTEM MENU"))
        .expect("SYSTEM MENU must render on top");
    assert!(f5_row_idx < sys_menu_idx, "F5 must render before modal");

    let blocked_f5 = modal_host.handle_input(&key_down(KeyCode::F5, false), 40, &metrics);
    assert_eq!(blocked_f5.opened, None);
    assert_eq!(blocked_f5.closed, None);
    let hashes: Vec<u32> = modal_host
        .shell()
        .screens()
        .iter()
        .map(|s| s.hash)
        .collect();
    assert_eq!(hashes, vec![F5_SKILLS_HASH, SYSTEM_MENU_HASH]);

    let esc_res = modal_host.handle_input(&key_down(KeyCode::Escape, false), 50, &metrics);
    assert_eq!(esc_res.closed, Some(SYSTEM_MENU_HASH));
    let close_f5 = modal_host.handle_input(&key_down(KeyCode::F5, false), 60, &metrics);
    assert_eq!(close_f5.closed, Some(F5_SKILLS_HASH));
    assert!(modal_host.shell().screens().is_empty());
    let after_close = modal_host.draw_list(60, &metrics);
    assert!(!after_close
        .texts()
        .any(|t| t.text.contains("LEARNED SKILLS") || t.text.contains("SKILL 42")));

    // 3. Nine skills (42..=50, level 3): shows 42..=49, then MouseMove + MouseWheel(-1.0) shows 43..=50.
    let mut scroll_host = world_host(&vfs, make_shell());
    bind_local_player(&mut scroll_host);
    scroll_host.world_session_mut().unwrap().sim.world.skills = Default::default();
    for id in 42u16..=50 {
        feed_learned_skill_raw(&mut scroll_host, id, 3);
    }
    let open_scroll = scroll_host.handle_input(&key_down(KeyCode::F5, false), 70, &metrics);
    assert_eq!(open_scroll.opened, Some(F5_SKILLS_HASH));

    let before_wheel = scroll_host.draw_list(70, &metrics);
    for id in 42u16..=49 {
        let prefix = format!("SKILL {id} LV 3");
        assert!(
            before_wheel.texts().any(|t| t.text.starts_with(&prefix)),
            "expected {prefix} before scroll"
        );
    }
    assert!(!before_wheel
        .texts()
        .any(|t| t.text.starts_with("SKILL 50 LV 3")));

    let _ = scroll_host.handle_input(
        &InputEvent::MouseMove {
            physical: (360.0, 138.0),
            logical: (360.0, 138.0),
        },
        80,
        &metrics,
    );
    let wheel_res = scroll_host.handle_input(
        &InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: -1.0,
        },
        90,
        &metrics,
    );
    assert!(wheel_res.consumed);
    assert!(wheel_res.redraw);

    let after_wheel = scroll_host.draw_list(90, &metrics);
    assert!(!after_wheel
        .texts()
        .any(|t| t.text.starts_with("SKILL 42 LV 3")));
    for id in 43u16..=50 {
        let prefix = format!("SKILL {id} LV 3");
        assert!(
            after_wheel.texts().any(|t| t.text.starts_with(&prefix)),
            "expected {prefix} after scroll"
        );
    }
    let row0_skill = after_wheel
        .texts()
        .find(|t| t.text.starts_with("SKILL "))
        .expect("row 0 skill text must exist");
    assert!(row0_skill.text.starts_with("SKILL 43 LV 3"));
    assert_eq!(row0_skill.rect, RectI::new(342, 132, 232, 24));
}

#[test]
fn f5_escape_close_resets_scroll_offset_on_reopen() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());
    bind_local_player(&mut host);
    host.world_session_mut().unwrap().sim.world.skills = Default::default();
    for id in 42u16..=50 {
        feed_learned_skill_raw(&mut host, id, 3);
    }

    let open_res = host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(F5_SKILLS_HASH));

    let _ = host.handle_input(
        &InputEvent::MouseMove {
            physical: (360.0, 138.0),
            logical: (360.0, 138.0),
        },
        20,
        &metrics,
    );
    let wheel_res = host.handle_input(
        &InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: -1.0,
        },
        30,
        &metrics,
    );
    assert!(wheel_res.consumed);
    let scrolled = host.draw_list(30, &metrics);
    assert!(!scrolled
        .texts()
        .any(|t| t.text.starts_with("SKILL 42 LV 3")));
    assert!(scrolled
        .texts()
        .any(|t| t.text.starts_with("SKILL 50 LV 3")));

    let esc_res = host.handle_input(&key_down(KeyCode::Escape, false), 40, &metrics);
    assert_eq!(esc_res.closed, Some(F5_SKILLS_HASH));
    assert!(esc_res.consumed);
    assert!(host.shell().screens().is_empty());

    let reopen_res = host.handle_input(&key_down(KeyCode::F5, false), 50, &metrics);
    assert_eq!(reopen_res.opened, Some(F5_SKILLS_HASH));
    let reopened = host.draw_list(50, &metrics);
    assert!(
        reopened
            .texts()
            .any(|t| t.text.starts_with("SKILL 42 LV 3")),
        "expected SKILL 42 after Escape close + F5 reopen"
    );
    assert!(
        !reopened
            .texts()
            .any(|t| t.text.starts_with("SKILL 50 LV 3")),
        "expected SKILL 50 to be scrolled off after Escape close + F5 reopen"
    );
}

#[test]
fn f5_drop_assigns_only_a_learned_skill() {
    let vfs = item_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut dispatcher = ProtocolDispatcher::new();

    // 1. Valid drop: skill 42 level 3 from F5 row 0 to QuickBar page 0 col 2.
    let mut host = world_host(&vfs, make_shell());
    bind_local_player(&mut host);
    host.world_session_mut().unwrap().sim.world.skills = Default::default();
    feed_learned_skill_raw(&mut host, 42, 3);
    let _ = drain_packets(&mut host);

    let open_res = host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(F5_SKILLS_HASH));

    drag_left(&mut host, (360.0, 138.0), (124.0, 568.0), 20, &metrics);
    let packets = drain_packets(&mut host);
    assert_eq!(packets.len(), 1);
    let encoded = dispatcher
        .encode_c2s(&packets[0])
        .expect("C2sSetQuickBar must encode cleanly");
    assert_eq!(encoded.as_ref(), &[0x29, 0x82, 0, 0, 0, 42, 0, 0, 0]);

    {
        let session = host.world_session_mut().unwrap();
        let views = session.quickbar_page_views(0);
        let entry = views[2].entry.expect("QuickBar col 2 must be assigned");
        assert_eq!(
            (entry.entry_type, entry.sub_param, entry.entry_id),
            (4, 0, 42)
        );
    }
    let hud_draw = host.draw_list(30, &metrics);
    assert!(
        hud_draw
            .texts()
            .any(|t| t.text.as_ref() == "42" && t.rect == RectI::new(104, 548, 40, 40)),
        "QuickBar page 0 col 2 must display skill 42"
    );

    // 2. Gap & outside HUD rejections emit 0 packets.
    drag_left(&mut host, (360.0, 138.0), (102.0, 568.0), 40, &metrics);
    assert!(drain_packets(&mut host).is_empty());
    drag_left(&mut host, (360.0, 138.0), (124.0, 540.0), 60, &metrics);
    assert!(drain_packets(&mut host).is_empty());

    // 3. Stale skill rejection: press row, unlearn skill 42, release on QuickBar col 2.
    let _ = host.handle_input(&mouse_down((360.0, 138.0)), 80, &metrics);
    assert!(host
        .world_session_mut()
        .unwrap()
        .feed_network_frame(&[0x32, 3, 42, 0, 0, 0]));
    let _ = host.handle_input(&mouse_up((124.0, 568.0)), 90, &metrics);
    assert!(drain_packets(&mut host).is_empty());
    let after_unlearn = host.draw_list(90, &metrics);
    assert!(!after_unlearn
        .texts()
        .any(|t| t.text.starts_with("SKILL 42")));

    // 4. Escape cancel clears capture without closing F5, then second Escape closes F5.
    feed_learned_skill_raw(&mut host, 42, 3);
    let _ = drain_packets(&mut host);
    let _ = host.handle_input(&mouse_down((360.0, 138.0)), 100, &metrics);
    assert!(host.shell().screens()[0].tree.captured().is_some());
    assert!(host.shell().screens()[0].tree.pressed().is_some());
    let cancel_esc = host.handle_input(&key_down(KeyCode::Escape, false), 110, &metrics);
    assert!(cancel_esc.consumed);
    assert!(cancel_esc.redraw);
    assert_eq!(cancel_esc.closed, None);
    assert_eq!(host.shell().screens().len(), 1);
    assert_eq!(host.shell().screens()[0].hash, F5_SKILLS_HASH);
    assert_eq!(host.shell().screens()[0].tree.captured(), None);
    assert_eq!(host.shell().screens()[0].tree.pressed(), None);

    let release = host.handle_input(&mouse_up((124.0, 568.0)), 120, &metrics);
    assert!(!release.consumed);
    assert!(drain_packets(&mut host).is_empty());
    assert_eq!(host.shell().screens().len(), 1);

    let close_esc = host.handle_input(&key_down(KeyCode::Escape, false), 130, &metrics);
    assert_eq!(close_esc.closed, Some(F5_SKILLS_HASH));
    assert!(host.shell().screens().is_empty());

    // Re-open F5 and verify a second fresh Escape closes it even before mouse_up arrives.
    let reopen_res = host.handle_input(&key_down(KeyCode::F5, false), 132, &metrics);
    assert_eq!(reopen_res.opened, Some(F5_SKILLS_HASH));
    let _ = host.handle_input(&mouse_down((360.0, 138.0)), 134, &metrics);
    assert!(host.shell().screens()[0].tree.captured().is_some());
    let cancel_esc_2 = host.handle_input(&key_down(KeyCode::Escape, false), 136, &metrics);
    assert!(cancel_esc_2.consumed);
    assert_eq!(cancel_esc_2.closed, None);
    assert_eq!(host.shell().screens()[0].tree.captured(), None);
    assert_eq!(host.shell().screens()[0].tree.pressed(), None);
    let immediate_close_esc = host.handle_input(&key_down(KeyCode::Escape, false), 137, &metrics);
    assert_eq!(immediate_close_esc.closed, Some(F5_SKILLS_HASH));
    assert!(host.shell().screens().is_empty());
    let late_release = host.handle_input(&mouse_up((124.0, 568.0)), 138, &metrics);
    assert!(!late_release.consumed);
    assert!(drain_packets(&mut host).is_empty());

    // 5. Modal rejection: SYSTEM_MENU_HASH open modally over F5 blocks drag-drop.
    let mut modal_shell = make_shell();
    assert!(modal_shell.open(F5_SKILLS_HASH));
    assert!(modal_shell.open_modal(SYSTEM_MENU_HASH));
    let mut modal_host = world_host(&vfs, modal_shell);
    bind_local_player(&mut modal_host);
    feed_learned_skill_raw(&mut modal_host, 42, 3);
    let _ = drain_packets(&mut modal_host);

    drag_left(
        &mut modal_host,
        (360.0, 138.0),
        (124.0, 568.0),
        140,
        &metrics,
    );
    assert!(drain_packets(&mut modal_host).is_empty());

    // 6. Scrolled row drag: skills 42..=50, wheel down 1 step, drag row 0 -> entry_id == 43.
    let mut scroll_host = world_host(&vfs, make_shell());
    bind_local_player(&mut scroll_host);
    for id in 42u16..=50 {
        feed_learned_skill_raw(&mut scroll_host, id, 3);
    }
    let _ = drain_packets(&mut scroll_host);
    let open_scroll = scroll_host.handle_input(&key_down(KeyCode::F5, false), 160, &metrics);
    assert_eq!(open_scroll.opened, Some(F5_SKILLS_HASH));

    let _ = scroll_host.handle_input(
        &InputEvent::MouseMove {
            physical: (360.0, 138.0),
            logical: (360.0, 138.0),
        },
        170,
        &metrics,
    );
    let wheel_res = scroll_host.handle_input(
        &InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: -1.0,
        },
        180,
        &metrics,
    );
    assert!(wheel_res.consumed);

    drag_left(
        &mut scroll_host,
        (360.0, 138.0),
        (124.0, 568.0),
        190,
        &metrics,
    );
    let scroll_packets = drain_packets(&mut scroll_host);
    assert_eq!(
        scroll_packets,
        vec![ClientPacket::SetQuickBar(C2sSetQuickBar::new(
            2, 0, 4, 0, 43
        ))]
    );
}

#[test]
fn f5_displays_archive_skill_name_and_details() {
    let vfs = skill_metadata_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());
    bind_local_player_with_route(&mut host, 0);
    feed_learned_skill_raw(&mut host, 20, 1);
    feed_learned_skill_raw(&mut host, 26, 3);
    feed_learned_skill_raw(&mut host, 65535, 2);
    let _ = drain_packets(&mut host);

    let open_res = host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(F5_SKILLS_HASH));

    let f5_draw = host.draw_list(10, &metrics);
    for expected in ["Khinh công LV 1", "Kim Chung Tráo LV 3", "SKILL 65535 LV 2"] {
        assert!(
            f5_draw.texts().any(|t| t.text.starts_with(expected)),
            "expected F5 row label starting with {expected:?}"
        );
    }

    // Skill 20 (row 0) has no learning details, so clicking Info slot does not open modal.
    let _ = host.handle_input(&mouse_down((552.0, 140.0)), 20, &metrics);
    let _ = host.handle_input(&mouse_up((552.0, 140.0)), 25, &metrics);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == F5_INFO_HASH),
        "F5 Info modal must stay closed for skill 20"
    );

    // Skill 26 (row 1) has learning details; clicking Info opens F5_INFO_HASH.
    let info_down = host.handle_input(&mouse_down((552.0, 165.0)), 30, &metrics);
    assert_eq!(info_down.opened, Some(F5_INFO_HASH));
    assert!(info_down.consumed);
    assert!(info_down.redraw);
    let _ = host.handle_input(&mouse_up((552.0, 165.0)), 35, &metrics);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == F5_INFO_HASH),
        "F5 Info modal must be open"
    );

    let info_draw = host.draw_list(40, &metrics);
    assert!(
        info_draw.texts().any(|t| t.text.contains("Thiếu Lâm")),
        "Info modal must display Thiếu Lâm"
    );
    assert!(
        info_draw.texts().any(|t| t.text.contains("Yêu cầu")),
        "Info modal must display Yêu cầu"
    );

    let esc_res = host.handle_input(&key_down(KeyCode::Escape, false), 50, &metrics);
    assert_eq!(esc_res.closed, Some(F5_INFO_HASH));
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == F5_INFO_HASH),
        "F5 Info modal must close on Escape"
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == F5_SKILLS_HASH),
        "F5 skills panel must remain open after closing Info modal"
    );
    assert!(drain_packets(&mut host).is_empty());
}

#[test]
fn f5_route_sync_switches_branch_membership() {
    let vfs = skill_metadata_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());
    bind_local_player_with_route(&mut host, 2);
    feed_learned_skill_raw(&mut host, 26, 3);
    let _ = drain_packets(&mut host);

    let open_res = host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(F5_SKILLS_HASH));

    let f5_draw = host.draw_list(10, &metrics);
    let row_labels: Vec<&str> = f5_draw
        .texts()
        .map(|t| t.text.as_ref())
        .filter(|text| text.contains(" LV "))
        .collect();
    assert!(
        row_labels.len() >= 4,
        "expected at least 4 F5 rows, got {row_labels:?}"
    );
    for (idx, expected) in [
        "Hỗn Nguyên Nhất Khí Công LV 0",
        "Thiếu Lâm đao pháp LV 0",
        "Thiếu Lâm côn pháp LV 0",
        "Kim Chung Tráo LV 3",
    ]
    .iter()
    .enumerate()
    {
        assert!(
            row_labels[idx].starts_with(expected),
            "row {idx} expected to start with {expected:?}, got {:?}",
            row_labels[idx]
        );
    }

    // Unlearned row 0 cannot be dragged to QuickBar.
    drag_left(&mut host, (360.0, 138.0), (124.0, 568.0), 20, &metrics);
    assert!(drain_packets(&mut host).is_empty());

    // Learned row 3 (skill 26) drags to QuickBar slot 2.
    drag_left(&mut host, (360.0, 210.0), (124.0, 568.0), 40, &metrics);
    let packets = drain_packets(&mut host);
    assert_eq!(packets.len(), 1);
    let mut dispatcher = ProtocolDispatcher::new();
    let encoded = dispatcher
        .encode_c2s(&packets[0])
        .expect("C2sSetQuickBar must encode cleanly");
    assert_eq!(
        encoded.as_ref(),
        &[0x29, 0x82, 0x00, 0x00, 0x00, 0x1a, 0x00, 0x00, 0x00]
    );

    // Switching to route 0 via PlayerNormalSync drops unlearned route-2 rows.
    feed_local_player_route(&mut host, 0);
    let route0_draw = host.draw_list(60, &metrics);
    let route0_labels: Vec<&str> = route0_draw
        .texts()
        .map(|t| t.text.as_ref())
        .filter(|text| text.contains(" LV "))
        .collect();
    assert!(
        !route0_labels.iter().any(|text| {
            text.starts_with("Hỗn Nguyên Nhất Khí Công")
                || text.starts_with("Thiếu Lâm đao pháp")
                || text.starts_with("Thiếu Lâm côn pháp")
        }),
        "unlearned route-2 rows must disappear on route 0: {route0_labels:?}"
    );
    assert!(
        route0_labels.len() >= 2
            && route0_labels[0].starts_with("Khinh công LV 0")
            && route0_labels[1].starts_with("Kim Chung Tráo LV 3"),
        "expected route 0 row 0 'Khinh công LV 0' and row 1 'Kim Chung Tráo LV 3', got {route0_labels:?}"
    );
}

#[test]
fn legacy_f5_info_guards_against_empty_learning_details() {
    let vfs = skill_metadata_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let legacy_f5 = jx2_ui::parse_layout(
        b"[MainHead]\n._WndType=WndImage\nLeft=10\nTop=20\nWidth=460\nHeight=391\n\
          [SkillBox_Jump]\n._WndType=WndObjectBox\n._Parent=MainHead\nLeft=20\nTop=40\nWidth=36\nHeight=36\nSkillId=20\n\
          [SkillBox_Detail]\n._WndType=WndObjectBox\n._Parent=MainHead\nLeft=70\nTop=40\nWidth=36\nHeight=36\nSkillId=26\n",
        jx2_screens::host::LEGACY_F5_FRAME_HASH,
    );
    let mut docs = world_item_layouts();
    docs.push(legacy_f5);
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(jx2_screens::host::LEGACY_F5_FRAME_HASH));

    let mut host = world_host(&vfs, shell);
    bind_local_player_with_route(&mut host, 2);
    assert!(
        host.world_session_mut()
            .unwrap()
            .sim
            .world
            .skills
            .learning_details(20)
            .is_none(),
        "skill 20 has no learning details"
    );
    assert!(
        host.world_session_mut()
            .unwrap()
            .sim
            .world
            .skills
            .learning_details(26)
            .is_some(),
        "skill 26 has learning details"
    );

    // Click unlearned SkillBox_Jump (skill 20, no learning_details) -> F5_INFO_HASH must NOT open.
    let _ = host.handle_input(&mouse_down((48.0, 78.0)), 10, &metrics);
    let _ = host.handle_input(&mouse_up((48.0, 78.0)), 15, &metrics);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == F5_INFO_HASH),
        "legacy F5 info modal must NOT open when learning_details(skill_id) is None"
    );

    // Click unlearned SkillBox_Detail (skill 26, has learning_details) -> F5_INFO_HASH opens.
    let info_res = host.handle_input(&mouse_down((98.0, 78.0)), 20, &metrics);
    assert_eq!(info_res.opened, Some(F5_INFO_HASH));
    let _ = host.handle_input(&mouse_up((98.0, 78.0)), 25, &metrics);
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == F5_INFO_HASH));
}

#[test]
fn f5_learn_skill_confirm_roundtrip_updates_only_after_s2c_sync() {
    let vfs = skill_metadata_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut dispatcher = ProtocolDispatcher::new();
    let mut host = world_host(&vfs, make_shell());
    bind_local_player_with_route(&mut host, 2);
    let _ = drain_packets(&mut host);

    {
        let session = host.world_session_mut().unwrap();
        assert!(session.request_learn_skill(0).is_err());
        assert!(session.request_learn_skill(9999).is_err());
        assert!(session.drain_outbound_packets().is_empty());
    }

    feed_s2c(
        &mut host,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_SKILL, 2)),
    );
    host.tick(10);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == F5_SKILLS_HASH),
        "S2C 0x32/0x07 ui_id=1 param=2 must open F5 in learn mode"
    );

    // Row 0 in route 2 is skill 21 (Hỗn Nguyên Nhất Khí Công, unlearned LV 0).
    // Learn '+' button rect: x = 342 + 232 - 72 = 502..526, y = 132..156.
    let learn_down = host.handle_input(&mouse_down((514.0, 144.0)), 20, &metrics);
    assert!(learn_down.consumed);
    assert!(learn_down.redraw);
    let _ = host.handle_input(&mouse_up((514.0, 144.0)), 25, &metrics);

    let packets = drain_packets(&mut host);
    assert_eq!(
        packets,
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::learn_skill(21)
        ))]
    );
    let encoded = dispatcher
        .encode_c2s(&packets[0])
        .expect("C2sNotify::learn_skill must encode cleanly");
    assert_eq!(encoded.as_ref(), &[0x26, 0x07, 21, 0, 0, 0]);
    assert_eq!(
        host.world_session_mut()
            .unwrap()
            .sim
            .world
            .local_skills
            .base_level(21),
        None,
        "clicking F5 Learn must NOT optimistically increment local skill level"
    );

    // Server sends S2C 0x28 msg_type = 1 (learnskill Say confirmation prompt).
    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0011_2233,
            flag1: 0,
            flag2: 2,
            reserved: 0,
            msg: "Learn?|Đồng ý|Bỏ qua".to_owned(),
        }),
    );
    host.tick(30);

    let open_hashes: Vec<u32> = host.shell().screens().iter().map(|s| s.hash).collect();
    assert_eq!(
        open_hashes,
        vec![F5_SKILLS_HASH, NPC_MSG_SEL_HASH],
        "KUiMsgSel (WL_TOPMOST) must mount above F5 without closing F5"
    );
    let dialog_draw = host.draw_list(30, &metrics);
    let f5_idx = dialog_draw
        .items
        .iter()
        .position(|i| matches!(i, DrawItem::Text(t) if t.text.starts_with("Hỗn Nguyên Nhất Khí Công LV 0")))
        .expect("F5 skill row must render underneath KUiMsgSel");
    let msg_sel_idx = dialog_draw
        .items
        .iter()
        .position(|i| matches!(i, DrawItem::Text(t) if t.text.as_ref() == "Đồng ý"))
        .expect("KUiMsgSel row 0 must render");
    assert!(
        f5_idx < msg_sel_idx,
        "KUiMsgSel must render above F5 in draw order"
    );

    // Click row 0 ("Đồng ý") in KUiMsgSel -> must emit 10-byte C2S 0x55/0x01 (NOT 0x65).
    let select_rect = {
        let msg_sel = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == NPC_MSG_SEL_HASH)
            .expect("KUiMsgSel must be open");
        let sel_id = msg_sel.tree.find("Select").expect("Select widget");
        msg_sel.tree.widget(sel_id).unwrap().absolute
    };
    let confirm_click = host.handle_input(
        &mouse_down((select_rect.x as f32 + 20.0, select_rect.y as f32 + 6.0)),
        40,
        &metrics,
    );
    assert!(confirm_click.consumed);
    let _ = host.handle_input(
        &mouse_up((select_rect.x as f32 + 20.0, select_rect.y as f32 + 6.0)),
        45,
        &metrics,
    );

    let confirm_packets = drain_packets(&mut host);
    assert_eq!(
        confirm_packets,
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Big(
            C2sNotifyBig::say_select(0, 0x0011_2233)
        ))]
    );
    let confirm_bytes = dispatcher
        .encode_c2s(&confirm_packets[0])
        .expect("C2sNotifyBig must encode cleanly");
    assert_eq!(
        confirm_bytes.as_ref(),
        &[0x55, 0x01, 0, 0, 0, 0, 0x33, 0x22, 0x11, 0x00]
    );
    assert_eq!(
        host.world_session_mut()
            .unwrap()
            .sim
            .world
            .local_skills
            .base_level(21),
        None,
        "confirming KUiMsgSel must NOT optimistically mutate local skill level before S2C 0x32/0x03"
    );

    // Authoritative S2C 0x32/0x03 arrives -> F5 immediately displays LV 1.
    feed_learned_skill_raw(&mut host, 21, 1);
    assert_eq!(
        host.world_session_mut()
            .unwrap()
            .sim
            .world
            .local_skills
            .base_level(21),
        Some(1)
    );
    let synced_draw = host.draw_list(50, &metrics);
    assert!(
        synced_draw
            .texts()
            .any(|t| t.text.starts_with("Hỗn Nguyên Nhất Khí Công LV 1")),
        "F5 must refresh immediately on S2C 0x32/0x03"
    );

    // Movable legacy F5 frame: clicking Learn cancels drag/capture, emits C2S 0x26/0x07,
    // and keeps KUiMsgSel above legacy F5 without closing F5.
    let legacy_f5 = jx2_ui::parse_layout(
        b"[MainHead]\n._WndType=WndImage\nLeft=10\nTop=20\nWidth=460\nHeight=391\nMoveable=1\n\
          [SkillBox_0]\n._WndType=WndObjectBox\n._Parent=MainHead\nLeft=20\nTop=40\nWidth=36\nHeight=36\nSkillId=21\n",
        jx2_screens::host::LEGACY_F5_FRAME_HASH,
    );
    let mut legacy_docs = world_item_layouts();
    legacy_docs.push(legacy_f5);
    let mut legacy_shell = DawnUiShell::new(
        LayoutLoader::from_docs(legacy_docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(legacy_shell.open(jx2_screens::host::LEGACY_F5_FRAME_HASH));
    let mut legacy_host = world_host(&vfs, legacy_shell);
    bind_local_player_with_route(&mut legacy_host, 2);
    feed_learned_skill_raw(&mut legacy_host, 21, 1);
    feed_s2c(
        &mut legacy_host,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_SKILL, 2)),
    );
    legacy_host.tick(5);
    let _ = drain_packets(&mut legacy_host);

    // Fallback learn button on SkillBox_0 (abs 30,60,36,36) sits at top-right corner (52..66, 60..74).
    let legacy_click = legacy_host.handle_input(&mouse_down((58.0, 66.0)), 10, &metrics);
    assert!(legacy_click.consumed);
    {
        let f5_screen = legacy_host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == jx2_screens::host::LEGACY_F5_FRAME_HASH)
            .expect("legacy F5 open");
        assert!(
            !f5_screen.tree.is_dragging(),
            "clicking Learn on movable legacy F5 must cancel window drag"
        );
        assert_eq!(
            f5_screen.tree.captured(),
            None,
            "clicking Learn on movable legacy F5 must clear capture"
        );
    }
    assert_eq!(
        drain_packets(&mut legacy_host),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::learn_skill(21)
        ))]
    );

    feed_s2c(
        &mut legacy_host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0077_8899,
            flag1: 0,
            flag2: 2,
            reserved: 0,
            msg: "Upgrade?|Đồng ý|Bỏ qua".to_owned(),
        }),
    );
    legacy_host.tick(20);
    // Clicking outside KUiMsgSel onto legacy F5 must still keep KUiMsgSel WL_TOPMOST above F5.
    let _ = legacy_host.handle_input(&mouse_down((20.0, 30.0)), 30, &metrics);
    let legacy_hashes: Vec<u32> = legacy_host
        .shell()
        .screens()
        .iter()
        .map(|s| s.hash)
        .collect();
    assert_eq!(
        legacy_hashes,
        vec![jx2_screens::host::LEGACY_F5_FRAME_HASH, NPC_MSG_SEL_HASH]
    );
}

#[test]
fn f5_learn_skill_decline_and_talk_rejection_leave_state_unchanged() {
    let vfs = skill_metadata_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut dispatcher = ProtocolDispatcher::new();
    let mut host = world_host(&vfs, make_shell());
    bind_local_player_with_route(&mut host, 2);
    feed_learned_skill_raw(&mut host, 26, 2);
    let _ = drain_packets(&mut host);

    feed_s2c(
        &mut host,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_SKILL, 2)),
    );
    host.tick(10);
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == F5_SKILLS_HASH),
        "S2C 0x32/0x07 ui_id=1 param=2 must open F5 in learn mode"
    );

    // Route 2 row 3 is skill 26 (Kim Chung Tráo LV 2): y = 132 + 3 * 24 + 12 = 216.0.
    let _ = host.handle_input(&mouse_down((514.0, 216.0)), 20, &metrics);
    let _ = host.handle_input(&mouse_up((514.0, 216.0)), 25, &metrics);
    assert_eq!(
        drain_packets(&mut host),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::learn_skill(26)
        ))]
    );

    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0044_5566,
            flag1: 0,
            flag2: 2,
            reserved: 0,
            msg: "Upgrade?|Đồng ý|Bỏ qua".to_owned(),
        }),
    );
    host.tick(30);

    // Click row 1 ("Bỏ qua") in KUiMsgSel -> C2S 0x55/0x01 with select_index = 1.
    let select_rect = {
        let msg_sel = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == NPC_MSG_SEL_HASH)
            .expect("KUiMsgSel must be open");
        let sel_id = msg_sel.tree.find("Select").expect("Select widget");
        msg_sel.tree.widget(sel_id).unwrap().absolute
    };
    let decline_click = host.handle_input(
        &mouse_down((select_rect.x as f32 + 20.0, select_rect.y as f32 + 24.0)),
        40,
        &metrics,
    );
    assert!(decline_click.consumed);
    let _ = host.handle_input(
        &mouse_up((select_rect.x as f32 + 20.0, select_rect.y as f32 + 24.0)),
        45,
        &metrics,
    );

    let decline_packets = drain_packets(&mut host);
    assert_eq!(
        decline_packets,
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Big(
            C2sNotifyBig::say_select(1, 0x0044_5566)
        ))]
    );
    let decline_bytes = dispatcher
        .encode_c2s(&decline_packets[0])
        .expect("C2sNotifyBig must encode cleanly");
    assert_eq!(
        decline_bytes.as_ref(),
        &[0x55, 0x01, 1, 0, 0, 0, 0x66, 0x55, 0x44, 0x00]
    );
    assert_eq!(
        host.world_session_mut()
            .unwrap()
            .sim
            .world
            .local_skills
            .base_level(26),
        Some(2),
        "declining KUiMsgSel must leave skill level untouched"
    );

    // Retry Learn on skill 26 and receive S2C 0x28 msg_type = 0 (Talk failure reason -> KUiInformation2).
    let _ = host.handle_input(&mouse_down((514.0, 216.0)), 50, &metrics);
    let _ = host.handle_input(&mouse_up((514.0, 216.0)), 55, &metrics);
    let _ = drain_packets(&mut host);

    feed_s2c(
        &mut host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 0,
            color: 0,
            flag1: 0,
            flag2: 1,
            reserved: 0,
            msg: "Chưa đủ điểm kinh nghiệm!".to_owned(),
        }),
    );
    host.tick(60);

    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == NPC_TALK_INFO_HASH),
        "Talk failure notice must open KUiInformation2"
    );
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == F5_SKILLS_HASH),
        "F5 must stay open beneath KUiInformation2"
    );
    let talk_draw = host.draw_list(60, &metrics);
    assert!(
        talk_draw
            .texts()
            .any(|t| t.text.as_ref().contains("Chưa đủ điểm kinh nghiệm!")),
        "KUiInformation2 must display the Talk failure reason"
    );

    // Dismiss KUiInformation2 silently (0 C2S packets) and verify skill level unchanged.
    let info_rect = {
        let s = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == NPC_TALK_INFO_HASH)
            .unwrap();
        s.tree.widget(s.root).unwrap().absolute
    };
    let _ = host.handle_input(
        &mouse_down((info_rect.x as f32 + 20.0, info_rect.y as f32 + 20.0)),
        70,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == NPC_TALK_INFO_HASH),
        "clicking KUiInformation2 must close it"
    );
    assert!(
        drain_packets(&mut host).is_empty(),
        "closing KUiInformation2 must emit 0 C2S packets"
    );
    assert_eq!(
        host.world_session_mut()
            .unwrap()
            .sim
            .world
            .local_skills
            .base_level(26),
        Some(2)
    );
}

#[test]
fn f5_route_11_keeps_branch_after_0x25_and_shows_learned_levels() {
    let vfs = pak_vfs(&[
        "shiina.pak",
        "update_c.pak",
        "settings_c.pak",
        "settings.pak",
        "ui.pak",
        "image.pak",
    ]);
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, make_shell());
    bind_local_player_with_route(&mut host, 11);
    let pos = PackedNpcPosition {
        mps_x: 128,
        mps_y: 128,
        life_percent: 100,
        dir: 0,
        flag_bit30: false,
    };
    feed_s2c(
        &mut host,
        &ServerPacket::NpcPosMinSync(S2cNpcPosMinSync {
            id: 1001,
            position: pos,
            flags1: 0x1010,
            flags2: 0,
        }),
    );
    feed_learned_skill_raw(&mut host, 103, 4);
    let session = host.world_session_mut().expect("world session");
    assert_eq!(session.sim.world.local_equip_context().unwrap().route, 11);
    assert_eq!(SkillTable::branch_layout_hash(11), 0xf2ac_33c8);
    let ids = session
        .sim
        .world
        .skills
        .branch_skill_ids(11)
        .expect("route 11 tree")
        .to_vec();
    assert_eq!(
        (ids.len(), ids[0], ids[10], ids[11], ids[13]),
        (14, 103, 113, 2328, 2330)
    );
    let name = session
        .sim
        .world
        .skills
        .display_name(103)
        .expect("skill 103 name")
        .to_string();
    assert_eq!(
        host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics)
            .opened,
        Some(F5_SKILLS_HASH)
    );
    let draw = host.draw_list(10, &metrics);
    let expected = format!("{name} LV 4");
    assert!(
        draw.texts().any(|t| t.text.starts_with(&expected)),
        "row 0 must read {expected:?}"
    );
}

#[test]
fn legacy_f5_gates_learn_buttons_on_s2c_and_draws_levels_at_use_level_label_btn() {
    let vfs = pak_vfs(&[
        "shiina.pak",
        "update_c.pak",
        "settings_c.pak",
        "settings.pak",
        "ui.pak",
        "image.pak",
        "uimage.pak",
    ]);
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let archives = vec![
        PakArchive::open(data_dir.join("shiina.pak")).unwrap(),
        PakArchive::open(data_dir.join("update_c.pak")).unwrap(),
        PakArchive::open(data_dir.join("ui.pak")).unwrap(),
    ];
    let frame_doc = LayoutLoader::from_archive_hashes(&[LEGACY_F5_FRAME_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_F5_FRAME_HASH)
        .unwrap()
        .clone();
    let pad_doc = LayoutLoader::from_archive_hashes(&[0xf2ac_33c8], &archives)
        .unwrap()
        .by_hash(0xf2ac_33c8)
        .unwrap()
        .clone();
    let jump_doc = LayoutLoader::from_archive_hashes(&[0xedd1_0ced], &archives)
        .unwrap()
        .by_hash(0xedd1_0ced)
        .unwrap()
        .clone();
    let composed_f5 = compose_legacy_f5_layout(&frame_doc, &pad_doc, Some(&jump_doc));
    let mut docs = world_item_layouts();
    docs.push(composed_f5);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, shell);
    bind_local_player_with_route(&mut host, 11);
    feed_learned_skill_raw(&mut host, 103, 4);
    feed_learned_skill_raw(&mut host, 2328, 1);
    feed_learned_skill_raw(&mut host, 20, 2);
    let _ = drain_packets(&mut host);

    // 1. Opening via F5 hotkey keeps learn_mode == false: 0 '+' boxes, all learned SkillBox_* levels shown.
    let open_res = host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(LEGACY_F5_FRAME_HASH));

    let (box0_rect, box3_rect, box8_rect, box11_rect, box_jump_rect, label_size) = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("legacy F5 open");
        assert!(f5.tree.find("BGBtn_10").is_some(), "BGBtn_10 present");
        let rect_of = |name: &str| {
            let id = f5
                .tree
                .find(name)
                .unwrap_or_else(|| panic!("missing {name}"));
            f5.tree.widget(id).unwrap().absolute
        };
        let label_w = f5
            .tree
            .find("UseLevelLabelBtn")
            .and_then(|id| f5.tree.widget(id))
            .map(|w| (w.local.width, w.local.height))
            .unwrap();
        assert_eq!(label_w, (37, 15));
        (
            rect_of("SkillBox_0"),
            rect_of("SkillBox_3"),
            rect_of("SkillBox_8"),
            rect_of("SkillBox_11"),
            rect_of("SkillBox_Jump"),
            label_w,
        )
    };

    let learn_spr_hash = jx2_vfs::hash_bytes(
        b"\\UImage\\\xb5\xda\xc8\xfd\xb0\xe6\\JOJO1\\\xd6\xf7\xbd\xe7\xc3\xe6\xca\xfd\xbe\xdd\xa3\xad\xb7\xd6\xd2\xb3\xbd\xe7\xc3\xe6\\\xbc\xbc\xc4\xdc\\SkillLearn.spr",
    );
    let level_up_spr_hash = jx2_vfs::hash_bytes(
        b"\\UImage\\\xb5\xda\xc8\xfd\xb0\xe6\\JOJO1\\\xd6\xf7\xbd\xe7\xc3\xe6\xca\xfd\xbe\xdd\xa3\xad\xb7\xd6\xd2\xb3\xbd\xe7\xc3\xe6\\\xbc\xbc\xc4\xdc\\SkillLevelUp.spr",
    );

    let normal_draw = host.draw_list(10, &metrics);
    assert!(
        !normal_draw.items.iter().any(|item| matches!(
            item,
            DrawItem::Quad(q) if q.key.hash == learn_spr_hash || q.key.hash == level_up_spr_hash
        )) && !normal_draw.texts().any(|t| t.text.as_ref() == "+"),
        "normal F5 open must show 0 '+' learn buttons"
    );

    let expected_label_rect = |box_rect: RectI| {
        RectI::new(
            box_rect.x - label_size.0 / 2 + 6,
            box_rect.y + box_rect.height - label_size.1 - 4,
            label_size.0,
            label_size.1,
        )
    };
    for (box_rect, lvl_str, name) in [
        (box0_rect, "4", "SkillBox_0 (103)"),
        (box11_rect, "1", "SkillBox_11 (2328)"),
        (box_jump_rect, "2", "SkillBox_Jump (20)"),
    ] {
        let want_rect = expected_label_rect(box_rect);
        assert!(
            normal_draw.texts().any(|t| {
                t.text.as_ref() == lvl_str && t.rect == want_rect && t.color == [255, 255, 0]
            }),
            "{name} must draw level {lvl_str:?} at UseLevelLabelBtn rect {want_rect:?}"
        );
    }

    // Clicking '+' corner in normal mode does NOT emit learn_skill; dragging learned skill works.
    let _ = host.handle_input(
        &mouse_down((box0_rect.x as f32 + 20.0, box0_rect.y as f32 + 20.0)),
        15,
        &metrics,
    );
    let _ = host.handle_input(&mouse_up((124.0, 568.0)), 18, &metrics);
    assert!(
        drain_packets(&mut host)
            .into_iter()
            .any(|p| matches!(p, ClientPacket::SetQuickBar(_))),
        "normal mode allows dragging learned SkillBox to QuickBar"
    );

    // 2. S2C 0x32/0x07 ui_id=1, param=2 activates learn_mode == true with INI eligibility gates.
    feed_s2c(
        &mut host,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_SKILL, 2)),
    );
    host.tick(20);
    let learn_draw = host.draw_list(20, &metrics);

    let btn_rect_of = |box_rect: RectI| RectI::new(box_rect.x + 16, box_rect.y + 16, 24, 24);
    assert!(
        learn_draw.items.iter().any(|item| matches!(
            item,
            DrawItem::Quad(q) if q.key.hash == level_up_spr_hash && q.dst == btn_rect_of(box0_rect)
        )),
        "SkillBox_0 (level 4, player 42 >= 18) must draw SkillLevelUp.spr"
    );
    assert!(
        learn_draw.items.iter().any(|item| matches!(
            item,
            DrawItem::Quad(q) if q.key.hash == learn_spr_hash && q.dst == btn_rect_of(box3_rect)
        )),
        "SkillBox_3 (level 0, LeadLine_6 prereq 103>=2 met, player 42 >= 17) must draw SkillLearn.spr"
    );
    assert!(
        learn_draw.items.iter().any(|item| matches!(
            item,
            DrawItem::Quad(q) if q.key.hash == level_up_spr_hash && q.dst == btn_rect_of(box11_rect)
        )),
        "SkillBox_11 (level 1 < TopLearnableLevel=5 > max_level=1) must draw SkillLevelUp.spr"
    );
    assert!(
        !learn_draw.items.iter().any(|item| matches!(
            item,
            DrawItem::Quad(q)
                if (q.key.hash == learn_spr_hash || q.key.hash == level_up_spr_hash)
                    && q.dst == btn_rect_of(box8_rect)
        )),
        "SkillBox_8 (player 42 < 55 and prereqs unmet) must NOT draw learn button"
    );

    // Dragging learned SkillBox_Jump is disabled when learn_mode == true.
    let _ = drain_packets(&mut host);
    drag_left(
        &mut host,
        (
            box_jump_rect.center().x as f32,
            box_jump_rect.center().y as f32,
        ),
        (124.0, 568.0),
        25,
        &metrics,
    );
    assert!(
        drain_packets(&mut host).is_empty(),
        "learn_mode == true must disable clicking SkillBox_* for drag"
    );

    // Clicking '+' on eligible SkillBox_3 (109) emits C2sNotify::learn_skill(109).
    let btn3 = btn_rect_of(box3_rect);
    let _ = host.handle_input(
        &mouse_down((btn3.center().x as f32, btn3.center().y as f32)),
        30,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((btn3.center().x as f32, btn3.center().y as f32)),
        32,
        &metrics,
    );
    assert_eq!(
        drain_packets(&mut host),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::learn_skill(109)
        ))]
    );

    // 3. Closing via S2C 0x32/0x07 param=0 clears learn_mode on next F5 hotkey reopen.
    feed_s2c(
        &mut host,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_SKILL, 0)),
    );
    host.tick(40);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F5_FRAME_HASH),
        "param=0 must close F5"
    );
    let reopen = host.handle_input(&key_down(KeyCode::F5, false), 50, &metrics);
    assert_eq!(reopen.opened, Some(LEGACY_F5_FRAME_HASH));
    let reopened_draw = host.draw_list(50, &metrics);
    assert!(
        !reopened_draw.items.iter().any(|item| matches!(
            item,
            DrawItem::Quad(q) if q.key.hash == learn_spr_hash || q.key.hash == level_up_spr_hash
        )),
        "reopening via F5 hotkey after close must keep learn_mode == false"
    );
}

#[test]
fn f5_hover_renders_learned_and_unlearned_skill_tooltips_and_clears_on_leave() {
    let vfs = pak_vfs(&[
        "shiina.pak",
        "update_c.pak",
        "settings_c.pak",
        "settings.pak",
        "ui.pak",
        "image.pak",
        "uimage.pak",
    ]);
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let archives = vec![
        PakArchive::open(data_dir.join("shiina.pak")).unwrap(),
        PakArchive::open(data_dir.join("update_c.pak")).unwrap(),
        PakArchive::open(data_dir.join("ui.pak")).unwrap(),
    ];
    let frame_doc = LayoutLoader::from_archive_hashes(&[LEGACY_F5_FRAME_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_F5_FRAME_HASH)
        .unwrap()
        .clone();
    let pad_doc = LayoutLoader::from_archive_hashes(&[0xf2ac_33c8], &archives)
        .unwrap()
        .by_hash(0xf2ac_33c8)
        .unwrap()
        .clone();
    let jump_doc = LayoutLoader::from_archive_hashes(&[0xedd1_0ced], &archives)
        .unwrap()
        .by_hash(0xedd1_0ced)
        .unwrap()
        .clone();
    let composed_f5 = compose_legacy_f5_layout(&frame_doc, &pad_doc, Some(&jump_doc));
    let mut docs = world_item_layouts();
    docs.push(composed_f5);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, shell);
    bind_local_player_with_route(&mut host, 11);
    feed_learned_skill_raw(&mut host, 103, 4);
    let _ = drain_packets(&mut host);

    let open_res = host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(LEGACY_F5_FRAME_HASH));

    let (box0_rect, box3_rect) = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("legacy F5 open");
        let rect_of = |name: &str| {
            let id = f5
                .tree
                .find(name)
                .unwrap_or_else(|| panic!("missing {name}"));
            f5.tree.widget(id).unwrap().absolute
        };
        (rect_of("SkillBox_0"), rect_of("SkillBox_3"))
    };

    let (learned_name, unlearned_name) = {
        let skills = &host.world_session().unwrap().sim.world.skills;
        (
            skills.resource_entry(103).expect("skill 103").name.clone(),
            skills.resource_entry(109).expect("skill 109").name.clone(),
        )
    };

    // Hover learned SkillBox_0 (103, level 4) -> name + "Luyện đến: cấp 4" + "Cấp kế tiếp".
    let move_learned = host.handle_input(
        &InputEvent::MouseMove {
            logical: (box0_rect.center().x as f32, box0_rect.center().y as f32),
            physical: (box0_rect.center().x as f64, box0_rect.center().y as f64),
        },
        20,
        &metrics,
    );
    assert!(move_learned.redraw);
    let learned_draw = host.draw_list(20, &metrics);
    let learned_tip = learned_draw
        .texts()
        .find(|t| t.text.as_ref().contains(&learned_name))
        .expect("learned skill tooltip must render skill name");
    assert!(
        learned_tip.text.as_ref().contains("Luyện đến: cấp 4"),
        "expected 'Luyện đến: cấp 4' in {:?}",
        learned_tip.text
    );
    assert!(
        learned_tip.text.as_ref().contains("Cấp kế tiếp"),
        "expected 'Cấp kế tiếp' in {:?}",
        learned_tip.text
    );

    // Hover unlearned SkillBox_3 (109, level 0) -> name + "Chưa lĩnh hội được".
    let move_unlearned = host.handle_input(
        &InputEvent::MouseMove {
            logical: (box3_rect.center().x as f32, box3_rect.center().y as f32),
            physical: (box3_rect.center().x as f64, box3_rect.center().y as f64),
        },
        30,
        &metrics,
    );
    assert!(move_unlearned.redraw);
    let unlearned_draw = host.draw_list(30, &metrics);
    let unlearned_tip = unlearned_draw
        .texts()
        .find(|t| t.text.as_ref().contains(&unlearned_name))
        .expect("unlearned skill tooltip must render skill name");
    assert!(
        unlearned_tip.text.as_ref().contains("Chưa lĩnh hội được"),
        "expected 'Chưa lĩnh hội được' in {:?}",
        unlearned_tip.text
    );

    // Move cursor away from all skill slots -> tooltip clears.
    let move_away = host.handle_input(
        &InputEvent::MouseMove {
            logical: (5.0, 5.0),
            physical: (5.0, 5.0),
        },
        40,
        &metrics,
    );
    assert!(move_away.redraw);
    let cleared_draw = host.draw_list(40, &metrics);
    assert!(
        !cleared_draw.texts().any(|t| {
            t.text.as_ref().contains("Luyện đến: cấp")
                || t.text.as_ref().contains("Chưa lĩnh hội được")
        }),
        "moving cursor off must clear skill hover tooltip"
    );
}

fn synthetic_f5_hover_skill_table(long_desc: &str) -> SkillTable {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock")
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "jx2_f5_hover_test_{}_{}",
        std::process::id(),
        unique
    ));
    let skill_dir = root.join("settings").join("skill");
    std::fs::create_dir_all(&skill_dir).expect("create temp skill dir");
    let skills_tsv = "\
ID\tName\tType\tMaxLevel\tWeaponLimit\tCastInLeftKey\n\
103\tSkillHidden\t1\t20\t-1\t1\n\
109\tSkillOccluded\t1\t20\t-1\t1\n\
110\tSkillLong\t1\t20\t-1\t1\n";
    let res_tsv = format!(
        "ID\tName\tType\tDesc\tNameColor\n\
103\tHiddenParentSkill\tVo cong\tMo ta an\tGold\n\
109\tOccludedSkill\tVo cong\tMo ta bi che\tGold\n\
110\tLongDescSkill\tVo cong\t{long_desc}\tGold\n"
    );
    std::fs::write(skill_dir.join("skills.txt"), skills_tsv).expect("write skills.txt");
    std::fs::write(skill_dir.join("skill_res.txt"), res_tsv).expect("write skill_res.txt");

    let vfs = VirtualFileSystem::new(&root, FindFileMode::DiskFirst);
    let table = SkillTable::from_vfs(&vfs).expect("load synthetic SkillTable");
    let _ = std::fs::remove_dir_all(&root);
    table
}

#[test]
fn f5_hover_clears_on_local_close_paths_and_modal_open() {
    let vfs = pak_vfs(&[
        "shiina.pak",
        "update_c.pak",
        "settings_c.pak",
        "settings.pak",
        "ui.pak",
        "image.pak",
        "uimage.pak",
    ]);
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    let archives = vec![
        PakArchive::open(data_dir.join("shiina.pak")).unwrap(),
        PakArchive::open(data_dir.join("update_c.pak")).unwrap(),
        PakArchive::open(data_dir.join("ui.pak")).unwrap(),
    ];
    let frame_doc = LayoutLoader::from_archive_hashes(&[LEGACY_F5_FRAME_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_F5_FRAME_HASH)
        .unwrap()
        .clone();
    let pad_doc = LayoutLoader::from_archive_hashes(&[0xf2ac_33c8], &archives)
        .unwrap()
        .by_hash(0xf2ac_33c8)
        .unwrap()
        .clone();
    let jump_doc = LayoutLoader::from_archive_hashes(&[0xedd1_0ced], &archives)
        .unwrap()
        .by_hash(0xedd1_0ced)
        .unwrap()
        .clone();
    let composed_f5 = compose_legacy_f5_layout(&frame_doc, &pad_doc, Some(&jump_doc));
    let mut docs = world_item_layouts();
    docs.push(composed_f5);
    let shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, shell);
    bind_local_player_with_route(&mut host, 11);
    feed_learned_skill_raw(&mut host, 103, 4);
    let _ = drain_packets(&mut host);

    let learned_name = host
        .world_session()
        .unwrap()
        .sim
        .world
        .skills
        .resource_entry(103)
        .expect("skill 103")
        .name
        .clone();

    let open_res = host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(LEGACY_F5_FRAME_HASH));

    let (box0_rect, close_rect) = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("legacy F5 open");
        let rect_of = |name: &str| {
            let id = f5
                .tree
                .find(name)
                .unwrap_or_else(|| panic!("missing {name}"));
            f5.tree.widget(id).unwrap().absolute
        };
        (rect_of("SkillBox_0"), rect_of("BtnClose"))
    };

    let hover_box0 = |host: &mut ScreenHost, now_ms: u32| {
        let _ = host.handle_input(
            &InputEvent::MouseMove {
                logical: (box0_rect.center().x as f32, box0_rect.center().y as f32),
                physical: (box0_rect.center().x as f64, box0_rect.center().y as f64),
            },
            now_ms,
            &metrics,
        );
        assert!(
            host.draw_list(now_ms, &metrics)
                .texts()
                .any(|t| t.text.as_ref().contains(&learned_name)),
            "expected skill tooltip while hovering SkillBox_0"
        );
    };
    let assert_no_tooltip = |host: &ScreenHost, now_ms: u32, ctx: &str| {
        assert!(
            !host
                .draw_list(now_ms, &metrics)
                .texts()
                .any(|t| t.text.as_ref().contains(&learned_name)),
            "skill tooltip must clear immediately on {ctx}"
        );
    };

    // 1. Toggle close via F5 hotkey (OpenTarget::SkillsF5).
    hover_box0(&mut host, 20);
    let close_f5 = host.handle_input(&key_down(KeyCode::F5, false), 30, &metrics);
    assert_eq!(close_f5.closed, Some(LEGACY_F5_FRAME_HASH));
    assert_no_tooltip(&host, 30, "F5 hotkey toggle close");

    // 2. Close via BtnClose (SCRIPT_F5_CLOSE).
    assert_eq!(
        host.handle_input(&key_down(KeyCode::F5, false), 40, &metrics)
            .opened,
        Some(LEGACY_F5_FRAME_HASH)
    );
    hover_box0(&mut host, 50);
    let _ = host.handle_input(
        &mouse_down((close_rect.center().x as f32, close_rect.center().y as f32)),
        60,
        &metrics,
    );
    let close_btn = host.handle_input(
        &mouse_up((close_rect.center().x as f32, close_rect.center().y as f32)),
        65,
        &metrics,
    );
    assert_eq!(close_btn.closed, Some(LEGACY_F5_FRAME_HASH));
    assert_no_tooltip(&host, 65, "BtnClose SCRIPT_F5_CLOSE");

    // 3. Close via Escape (reconcile_closed_world_screen).
    assert_eq!(
        host.handle_input(&key_down(KeyCode::F5, false), 70, &metrics)
            .opened,
        Some(LEGACY_F5_FRAME_HASH)
    );
    hover_box0(&mut host, 80);
    let close_esc = host.handle_input(&key_down(KeyCode::Escape, false), 90, &metrics);
    assert_eq!(close_esc.closed, Some(LEGACY_F5_FRAME_HASH));
    assert_no_tooltip(&host, 90, "Escape close");

    // 4. Opening a modal clears hovered_skill so closing the modal does not resurrect a stale tooltip.
    assert_eq!(
        host.handle_input(&key_down(KeyCode::F5, false), 100, &metrics)
            .opened,
        Some(LEGACY_F5_FRAME_HASH)
    );
    hover_box0(&mut host, 110);
    // Open F4 sort confirm modal while cursor is over SkillBox_0 (without moving mouse away).
    assert_eq!(
        host.handle_input(&key_down(KeyCode::F4, false), 120, &metrics)
            .opened,
        Some(jx2_ui::F4_INVENTORY_HASH)
    );
    // Re-open F5 on top so SkillBox_0 is hovered, then open SystemMenu via Escape after closing F5 & F4.
    let _ = host.handle_input(&key_down(KeyCode::Escape, false), 130, &metrics);
    let _ = host.handle_input(&key_down(KeyCode::Escape, false), 140, &metrics);
    assert_eq!(
        host.handle_input(&key_down(KeyCode::F5, false), 150, &metrics)
            .opened,
        Some(LEGACY_F5_FRAME_HASH)
    );
    hover_box0(&mut host, 160);
    // Close F5 with Escape, then open SystemMenu modal with Escape; verify tooltip stays cleared.
    let _ = host.handle_input(&key_down(KeyCode::Escape, false), 170, &metrics);
    let sys_open = host.handle_input(&key_down(KeyCode::Escape, false), 180, &metrics);
    assert_eq!(sys_open.opened, Some(SYSTEM_MENU_HASH));
    assert!(host.shell().has_modal());
    assert_no_tooltip(&host, 180, "SystemMenu modal open");
}

#[test]
fn f5_hover_ignores_hidden_parent_and_occluding_sibling_and_wraps_long_tooltip() {
    let vfs = item_vfs();
    let long_desc = "Day la mo ta ky nang rat dai de kiem tra viec xuong dong tu dong khi chieu rong tooltip bi kep trong khung 800x600 ma khong bi cat mat noi dung phia duoi.";
    let f5_ini = b"\
[Main]\n\
._WndType=WndWindow\n\
Left=100\n\
Top=80\n\
Width=400\n\
Height=300\n\
\n\
[HiddenGroup]\n\
._WndType=WndWindow\n\
._Parent=Main\n\
Left=10\n\
Top=10\n\
Width=60\n\
Height=60\n\
Hide=1\n\
\n\
[SkillBox_0]\n\
._WndType=WndObjectBox\n\
._Parent=HiddenGroup\n\
Left=5\n\
Top=5\n\
Width=40\n\
Height=40\n\
SkillId=103\n\
\n\
[SkillBox_1]\n\
._WndType=WndObjectBox\n\
._Parent=Main\n\
Left=100\n\
Top=15\n\
Width=40\n\
Height=40\n\
SkillId=109\n\
\n\
[Occluder]\n\
._WndType=WndImage\n\
._Parent=Main\n\
Left=95\n\
Top=10\n\
Width=50\n\
Height=50\n\
\n\
[SkillBox_2]\n\
._WndType=WndObjectBox\n\
._Parent=Main\n\
Left=200\n\
Top=15\n\
Width=40\n\
Height=40\n\
SkillId=110\n";

    let mut docs = world_item_layouts();
    docs.push(parse_layout(f5_ini, LEGACY_F5_FRAME_HASH));
    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_F5_FRAME_HASH));

    let mut sim = WorldSimulation::new(Arc::clone(&vfs)).expect("WorldSimulation");
    sim.world.skills = synthetic_f5_hover_skill_table(long_desc);
    let mut session = GameSession::new(sim);
    session.sim.world.local_skills.apply_learned_level(103, 2);
    session.sim.world.local_skills.apply_learned_level(109, 2);
    session.sim.world.local_skills.apply_learned_level(110, 3);
    let mut host = ScreenHost::new(VIEWPORT, shell);
    host.attach_world_items(session, &vfs, None)
        .expect("attach_world_items");

    let metrics = FixedMetrics { per_char: 7 };

    // 1. SkillBox_0 under HiddenGroup (Hide=1 on parent, SkillBox_0 itself not HIDDEN) -> no tooltip.
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: (125.0, 105.0),
            physical: (125.0, 105.0),
        },
        10,
        &metrics,
    );
    let hidden_draw = host.draw_list(10, &metrics);
    assert!(
        !hidden_draw
            .texts()
            .any(|t| t.text.as_ref().contains("HiddenParentSkill")),
        "SkillBox under hidden parent must not emit tooltip"
    );

    // 2. SkillBox_1 occluded by [Occluder] sibling -> no tooltip.
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: (220.0, 115.0),
            physical: (220.0, 115.0),
        },
        20,
        &metrics,
    );
    let occluded_draw = host.draw_list(20, &metrics);
    assert!(
        !occluded_draw
            .texts()
            .any(|t| t.text.as_ref().contains("OccludedSkill")),
        "SkillBox occluded by opaque sibling widget must not emit tooltip"
    );

    // 3. Visible unoccluded SkillBox_2 with long description -> width clamped <= 800 and height wraps.
    let first_move = host.handle_input(
        &InputEvent::MouseMove {
            logical: (315.0, 115.0),
            physical: (315.0, 115.0),
        },
        30,
        &metrics,
    );
    assert!(first_move.redraw);
    let long_draw = host.draw_list(30, &metrics);
    let tip_cmd = long_draw
        .texts()
        .find(|t| t.text.as_ref().contains("LongDescSkill"))
        .expect("visible unoccluded SkillBox_2 must emit tooltip");
    assert!(
        tip_cmd.rect.width <= 800,
        "clamped tooltip text rect width {} must fit 800px viewport",
        tip_cmd.rect.width
    );
    // Unwrapped line count is 4 (Name, Type, Desc, Learned); wrapped Desc at 7px/char (>1000px) adds >=1 line.
    let unwrapped_lines = tip_cmd.text.lines().count() as i32;
    assert!(
        tip_cmd.rect.height >= (unwrapped_lines + 1) * 12,
        "wrapped tooltip height {} must grow beyond unwrapped height {} so description does not clip",
        tip_cmd.rect.height,
        unwrapped_lines * 12
    );

    // 4. Moving cursor within the same SkillBox_2 triggers redraw to reposition tooltip.
    let intra_move = host.handle_input(
        &InputEvent::MouseMove {
            logical: (322.0, 118.0),
            physical: (322.0, 118.0),
        },
        40,
        &metrics,
    );
    assert!(
        intra_move.redraw,
        "MouseMove within a hovered skill slot must set redraw=true"
    );
}

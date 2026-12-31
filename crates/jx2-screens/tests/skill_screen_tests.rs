use std::path::Path;
use std::sync::Arc;

use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode;
use jx2_app::GameSession;
use jx2_combat::CastDecision;
use jx2_item::{CraftCatalog, ItemKey, ROOM_BAG, ROOM_EQUIP};
use jx2_protocol::npc::{PackedNpcPosition, S2cNpcPosMinSync, S2cNpcTagValueSync, S2cSyncWorld};
use jx2_protocol::player::{AntiAddictionState, RoleSex, S2cPlayerNormalSync};
use jx2_protocol::{
    C2sNotify, C2sNotifyBig, C2sNotifyEnvelope, C2sSetQuickBar, C2sUseItem, ClientPacket,
    ItemGridCoord, ProtocolDispatcher, S2cBookPracticeSync, S2cItemSync, S2cLifeSkillLearnSync,
    S2cLifeSkillSync, S2cLifeSkillUpdateSync, S2cOpenUiSync, S2cPlayerShowChat, ServerPacket,
};
use jx2_screens::host::{
    bind_legacy_quickbar_widgets, compose_legacy_f5_layout, compose_legacy_f5_layout_with_tabs,
    prepare_legacy_quickbar_layout, prepare_legacy_select_skill_level_layout, world_item_layouts,
    ScreenHost, LEGACY_F5_BOOK_HASH, LEGACY_F5_FRAME_HASH, LEGACY_F5_LIVE_SKILL_HASH,
    LEGACY_QUICKBAR_HASH, LEGACY_SELECT_SKILL_LEVEL_HASH,
};
use jx2_screens::npc_dialog_panel::{NPC_MSG_SEL_HASH, NPC_TALK_INFO_HASH};
use jx2_ui::widgets::{FixedMetrics, MemoryClipboard};
use jx2_ui::{
    parse_layout, DawnUiShell, DrawItem, LayoutLoader, PointI, RectI, SpriteKey, WidgetFlags,
    F4_INVENTORY_HASH,
};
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
            style1: 0,
            route: 0,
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
            style1: 0,
            route: 0,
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
            raw_msg_bytes: Box::default(),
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
            raw_msg_bytes: Box::default(),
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
            raw_msg_bytes: Box::default(),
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
            raw_msg_bytes: Box::default(),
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
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![(0x14, 0), (0x15, 100), (0x16, 0), (0x17, 100)],
        }),
    );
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

    // Clicking '+' corner in normal mode does NOT emit learn_skill; dragging SkillBox_Jump (ID 20) works.
    let _ = host.handle_input(
        &mouse_down((box0_rect.x as f32 + 20.0, box0_rect.y as f32 + 20.0)),
        15,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((box0_rect.x as f32 + 20.0, box0_rect.y as f32 + 20.0)),
        16,
        &metrics,
    );
    assert!(
        !drain_packets(&mut host)
            .into_iter()
            .any(|p| matches!(p, ClientPacket::Notify(_))),
        "normal mode clicking '+' corner must NOT emit learn_skill"
    );
    let _ = host.handle_input(
        &mouse_down((
            box_jump_rect.center().x as f32,
            box_jump_rect.center().y as f32,
        )),
        17,
        &metrics,
    );
    let _ = host.handle_input(&mouse_up((124.0, 568.0)), 18, &metrics);
    assert!(
        drain_packets(&mut host)
            .into_iter()
            .any(|p| matches!(p, ClientPacket::SetQuickBar(_))),
        "normal mode allows dragging learned SkillBox_Jump to QuickBar"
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
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![(0x14, 0), (0x15, 100), (0x16, 0), (0x17, 100)],
        }),
    );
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
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![(0x14, 0), (0x15, 100), (0x16, 0), (0x17, 100)],
        }),
    );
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

#[test]
fn legacy_f5_level_picker_quickbar_page_bind_special_num_and_cast() {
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
    let picker_doc =
        LayoutLoader::from_archive_hashes(&[LEGACY_SELECT_SKILL_LEVEL_HASH], &archives)
            .unwrap()
            .by_hash(LEGACY_SELECT_SKILL_LEVEL_HASH)
            .unwrap()
            .clone();
    let qb_doc = LayoutLoader::from_archive_hashes(&[LEGACY_QUICKBAR_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_QUICKBAR_HASH)
        .unwrap()
        .clone();

    let live_doc = LayoutLoader::from_archive_hashes(&[LEGACY_F5_LIVE_SKILL_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_F5_LIVE_SKILL_HASH)
        .unwrap()
        .clone();
    let book_doc = LayoutLoader::from_archive_hashes(&[LEGACY_F5_BOOK_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_F5_BOOK_HASH)
        .unwrap()
        .clone();

    let mut docs = world_item_layouts();
    docs.push(compose_legacy_f5_layout_with_tabs(
        &frame_doc,
        &pad_doc,
        Some(&jump_doc),
        [Some(&live_doc), Some(&book_doc), Some(&book_doc)],
    ));
    docs.push(prepare_legacy_select_skill_level_layout(&picker_doc));
    docs.push(prepare_legacy_quickbar_layout(&qb_doc));

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_QUICKBAR_HASH));
    if let Some(qb_screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
    {
        bind_legacy_quickbar_widgets(qb_screen, |_| true);
    }

    let metrics = FixedMetrics { per_char: 7 };
    let mut host = world_host(&vfs, shell);
    bind_local_player_with_route(&mut host, 11);
    feed_s2c(
        &mut host,
        &ServerPacket::NpcTagValueSync(S2cNpcTagValueSync {
            npc_id: 1001,
            pairs: vec![(0x14, 0), (0x15, 100), (0x16, 0), (0x17, 100)],
        }),
    );
    // Equip gloves (detail 0) so active skill 105 (WeaponLimit=1) is valid for check_cast.
    let gloves = {
        let session = host.world_session().unwrap();
        let catalog = session.item_catalog().expect("item_catalog");
        (1..=100u16)
            .map(|particular| ItemKey {
                genre: 0,
                detail: 0,
                particular,
            })
            .find(|&key| catalog.get(key).is_some())
            .expect("gloves in catalog")
    };
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            9101,
            gloves.genre,
            gloves.detail,
            gloves.particular,
            1,
            0,
            ItemGridCoord::new(ROOM_EQUIP, 0, 2),
        ))),
    );
    // Skill 103 (passive Type=3 in route 11) at level 4;
    // Skill 105 (active Type=2, SkillBox_2) at level 4 (<=10 -> Image);
    // Skill 113 (active Type=1, SkillBox_10) at level 12 (>10 -> BigImage);
    // Khinh cong 20 at level 2.
    feed_learned_skill_raw(&mut host, 103, 4);
    feed_learned_skill_raw(&mut host, 105, 4);
    feed_learned_skill_raw(&mut host, 113, 12);
    feed_learned_skill_raw(&mut host, 20, 2);
    // Sync a bag potion (item 7001) and bind it on page 1 slot 0 to verify item SpecialNum stays blank.
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            7001,
            1,
            0,
            1,
            5,
            0,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
        ))),
    );
    assert!(host
        .world_session_mut()
        .unwrap()
        .assign_quickbar(1, 0, 5, 0, 7001)
        .is_some());
    let _ = drain_packets(&mut host);

    // Open F5.
    let open_res = host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(LEGACY_F5_FRAME_HASH));

    let (box0_rect, box2_rect, box10_rect, box_jump_rect, qb_next_rect, qb_slot2_rect) = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 open");
        let qb = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
            .expect("QuickBar open");
        let rect_of = |screen: &jx2_ui::OpenScreen, name: &str| {
            let id = screen
                .tree
                .find(name)
                .unwrap_or_else(|| panic!("missing {name}"));
            screen.tree.widget(id).unwrap().absolute
        };
        let base_box = rect_of(qb, "MainBox_0");
        let interval_x = qb
            .tree
            .widget(qb.root)
            .and_then(|w| w.props.get_i32("BoxIntervalX"))
            .unwrap_or(42);
        let slot2 = RectI::new(
            base_box.x + 2 * interval_x,
            base_box.y,
            base_box.width.max(36),
            base_box.height.max(36),
        );
        (
            rect_of(f5, "SkillBox_0"),
            rect_of(f5, "SkillBox_2"),
            rect_of(f5, "SkillBox_10"),
            rect_of(f5, "SkillBox_Jump"),
            rect_of(qb, "BtnMainNextPage"),
            slot2,
        )
    };

    // 1. Clicking passive skill (SkillBox_0, ID 103, Type=3) does NOT open level_picker.
    let _ = host.handle_input(
        &mouse_down((box0_rect.center().x as f32, box0_rect.center().y as f32)),
        12,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((box0_rect.center().x as f32, box0_rect.center().y as f32)),
        14,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH),
        "passive skill click must not open level_picker"
    );

    // 2. Clicking active skill 113 (SkillBox_10, level 12 > 10) opens level_picker with BigImage & 12 visible slots.
    let _ = host.handle_input(
        &mouse_down((box10_rect.center().x as f32, box10_rect.center().y as f32)),
        16,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((box10_rect.center().x as f32, box10_rect.center().y as f32)),
        18,
        &metrics,
    );
    {
        let picker = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH)
            .expect("level_picker must open for skill 113");
        let root_w = picker.tree.widget(picker.root).unwrap();
        assert_eq!(
            root_w.props.get_bytes("Image"),
            root_w.props.get_bytes("BigImage"),
            "learned_level > 10 must select BigImage"
        );
        assert!(
            !picker
                .tree
                .widget(picker.tree.find("SkillBox_11").unwrap())
                .unwrap()
                .flags
                .contains(jx2_ui::WidgetFlags::HIDDEN),
            "SkillBox_11 (level 12) must be visible"
        );
        assert!(
            picker
                .tree
                .widget(picker.tree.find("SkillBox_12").unwrap())
                .unwrap()
                .flags
                .contains(jx2_ui::WidgetFlags::HIDDEN),
            "SkillBox_12 (beyond learned level 12) must be hidden"
        );
    }

    // Escape closes level_picker without closing F5.
    let esc_picker = host.handle_input(&key_down(KeyCode::Escape, false), 20, &metrics);
    assert_eq!(esc_picker.closed, Some(LEGACY_SELECT_SKILL_LEVEL_HASH));
    assert!(
        host.shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_F5_FRAME_HASH),
        "F5 must stay open when Escape closes level_picker"
    );

    // 3. Clicking active skill 105 (SkillBox_2, level 4 <= 10) opens level_picker with Image (128px) & 4 visible slots.
    let _ = host.handle_input(
        &mouse_down((box2_rect.center().x as f32, box2_rect.center().y as f32)),
        22,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((box2_rect.center().x as f32, box2_rect.center().y as f32)),
        24,
        &metrics,
    );
    let (slot1_rect, slot2_rect, close_rect) = {
        let picker = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH)
            .expect("level_picker must open for skill 105");
        let root_w = picker.tree.widget(picker.root).unwrap();
        assert_eq!(
            root_w.absolute.height, 128,
            "learned_level <= 10 must use 128px Image height"
        );
        assert!(
            !picker
                .tree
                .widget(picker.tree.find("SkillBox_3").unwrap())
                .unwrap()
                .flags
                .contains(jx2_ui::WidgetFlags::HIDDEN),
            "SkillBox_3 (level 4) must be visible"
        );
        assert!(
            picker
                .tree
                .widget(picker.tree.find("SkillBox_4").unwrap())
                .unwrap()
                .flags
                .contains(jx2_ui::WidgetFlags::HIDDEN),
            "SkillBox_4 (beyond learned level 4) must be hidden"
        );
        let rect_of = |name: &str| {
            picker
                .tree
                .widget(picker.tree.find(name).unwrap())
                .unwrap()
                .absolute
        };
        (
            rect_of("SkillBox_1"),
            rect_of("SkillBox_2"),
            rect_of("CloseBtn"),
        )
    };

    // Hovering SkillBox_2 (level 3) shows level 3 tooltip without "Cấp kế tiếp".
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: (slot2_rect.center().x as f32, slot2_rect.center().y as f32),
            physical: (slot2_rect.center().x as f64, slot2_rect.center().y as f64),
        },
        26,
        &metrics,
    );
    let hover_dl = host.draw_list(26, &metrics);
    let skill_105_name = host
        .world_session()
        .unwrap()
        .sim
        .world
        .skills
        .resource_entry(105)
        .unwrap()
        .name
        .clone();
    let picker_tip = hover_dl
        .texts()
        .find(|t| t.text.as_ref().contains(&skill_105_name))
        .expect("hovering level_picker slot 2 must emit skill tooltip");
    assert!(
        picker_tip.text.as_ref().contains("Luyện đến: cấp 3"),
        "picker hover must show chosen level 3: {}",
        picker_tip.text
    );
    assert!(
        !picker_tip.text.as_ref().contains("Cấp kế tiếp"),
        "picker hover must set show_next_level=false"
    );

    // Right-click SkillBox_1 (level 2) selects right skill (105, 2) and closes level_picker.
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Right,
            logical: (slot1_rect.center().x as f32, slot1_rect.center().y as f32),
        },
        28,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Right,
            logical: (slot1_rect.center().x as f32, slot1_rect.center().y as f32),
        },
        30,
        &metrics,
    );
    assert_eq!(
        host.world_session().unwrap().selected_right_skill(),
        Some((105, 2)),
        "right-click slot 1 in level_picker must select skill 105 at level 2"
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH),
        "right-click in level_picker must close popup"
    );

    // Re-open picker and test CloseBtn closes it.
    let _ = host.handle_input(
        &mouse_down((box2_rect.center().x as f32, box2_rect.center().y as f32)),
        32,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((box2_rect.center().x as f32, box2_rect.center().y as f32)),
        34,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_down((close_rect.center().x as f32, close_rect.center().y as f32)),
        36,
        &metrics,
    );
    let close_res = host.handle_input(
        &mouse_up((close_rect.center().x as f32, close_rect.center().y as f32)),
        38,
        &metrics,
    );
    assert_eq!(close_res.closed, Some(LEGACY_SELECT_SKILL_LEVEL_HASH));

    // Switch QuickBar to page 1 via BtnMainNextPage.
    let _ = host.handle_input(
        &mouse_down((
            qb_next_rect.center().x as f32,
            qb_next_rect.center().y as f32,
        )),
        40,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((
            qb_next_rect.center().x as f32,
            qb_next_rect.center().y as f32,
        )),
        42,
        &metrics,
    );

    // 4. Open level_picker for skill 105, click level 3 (SkillBox_2), and drop onto QuickBar slot 2 on page 1.
    let _ = host.handle_input(
        &mouse_down((box2_rect.center().x as f32, box2_rect.center().y as f32)),
        44,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((box2_rect.center().x as f32, box2_rect.center().y as f32)),
        46,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_down((slot2_rect.center().x as f32, slot2_rect.center().y as f32)),
        48,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH),
        "left-clicking slot in level_picker must close popup and start drag"
    );
    // While pending_drag is active, draw_list renders the cursor drag icon at cursor.
    let drag_dl = host.draw_list(50, &metrics);
    assert!(
        drag_dl
            .quads()
            .any(|q| q.dst.width == 36 && q.dst.height == 36),
        "pending_drag must render 36x36 cursor drag icon"
    );
    let _ = host.handle_input(
        &mouse_up((
            qb_slot2_rect.center().x as f32,
            qb_slot2_rect.center().y as f32,
        )),
        52,
        &metrics,
    );
    let bind_packets = drain_packets(&mut host);
    assert_eq!(
        bind_packets,
        vec![ClientPacket::SetQuickBar(C2sSetQuickBar::new(
            2, 1, 4, 3, 105
        ))],
        "dropping level 3 onto QuickBar slot 2 on page 1 must emit C2sSetQuickBar"
    );

    // 5. Verify SpecialNum_2 renders "3" in #82CA9C ([130, 202, 156]) while item slot 0 leaves SpecialNum blank.
    let qb_draw = host.draw_list(54, &metrics);
    assert!(
        qb_draw
            .texts()
            .any(|t| { t.text.as_ref() == "3" && t.color == [130, 202, 156] && t.h_align == 2 }),
        "QuickBar slot 2 must render SpecialNum_2 = \"3\" in #82CA9C"
    );
    assert!(
        !qb_draw
            .texts()
            .any(|t| t.color == [130, 202, 156] && t.rect.x < qb_slot2_rect.x),
        "item slot 0 (entry_type == 5) must leave SpecialNum blank"
    );

    // 6. Pressing '3' on page 1 selects (105, 3) and check_cast evaluates at level 3.
    let _ = host.handle_input(&key_down(KeyCode::Num3, false), 56, &metrics);
    assert_eq!(
        host.world_session().unwrap().selected_right_skill(),
        Some((105, 3)),
        "pressing '3' on QuickBar page 1 must select (105, 3)"
    );
    let cast_decision = host
        .world_session()
        .unwrap()
        .check_cast(105, jx2_combat::CastTarget::GroundMps { x: 16, y: 0 });
    match cast_decision {
        CastDecision::Admitted(admitted) => {
            assert_eq!(admitted.skill_id, 105);
            assert_eq!(admitted.skill_level, 3);
        }
        other => panic!("expected check_cast to admit skill 105 at level 3, got {other:?}"),
    }

    // 7. Clicking SkillBox_Jump (20) starts sticky PendingSkillDrag directly; pressing '4' binds it to page 1 col 3.
    let _ = host.handle_input(
        &mouse_down((
            box_jump_rect.center().x as f32,
            box_jump_rect.center().y as f32,
        )),
        60,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((
            box_jump_rect.center().x as f32,
            box_jump_rect.center().y as f32,
        )),
        62,
        &metrics,
    );
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH),
        "Khinh cong (ID 20) must drag directly without opening level_picker"
    );
    let _ = host.handle_input(&key_down(KeyCode::Num4, false), 64, &metrics);
    assert_eq!(
        drain_packets(&mut host),
        vec![ClientPacket::SetQuickBar(C2sSetQuickBar::new(
            3, 1, 4, 2, 20
        ))],
        "pressing '4' while dragging Khinh cong (level 2) must bind QuickBar page 1 col 3"
    );

    // 8. Opening learn_mode == true clears an open level_picker.
    let _ = host.handle_input(
        &mouse_down((box2_rect.center().x as f32, box2_rect.center().y as f32)),
        66,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((box2_rect.center().x as f32, box2_rect.center().y as f32)),
        68,
        &metrics,
    );
    assert!(host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH));
    feed_s2c(
        &mut host,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_SKILL, 2)),
    );
    host.tick(70);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH),
        "learn_mode == true must clear open level_picker"
    );
}

fn setup_legacy_f5_and_quickbar_host(
    include_picker_layout: bool,
    small_picker_root: bool,
) -> (Arc<VirtualFileSystem>, ScreenHost) {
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
    let qb_doc = LayoutLoader::from_archive_hashes(&[LEGACY_QUICKBAR_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_QUICKBAR_HASH)
        .unwrap()
        .clone();

    let live_doc = LayoutLoader::from_archive_hashes(&[LEGACY_F5_LIVE_SKILL_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_F5_LIVE_SKILL_HASH)
        .unwrap()
        .clone();
    let book_doc = LayoutLoader::from_archive_hashes(&[LEGACY_F5_BOOK_HASH], &archives)
        .unwrap()
        .by_hash(LEGACY_F5_BOOK_HASH)
        .unwrap()
        .clone();

    let mut docs = world_item_layouts();
    docs.push(compose_legacy_f5_layout_with_tabs(
        &frame_doc,
        &pad_doc,
        Some(&jump_doc),
        [Some(&live_doc), Some(&book_doc), Some(&book_doc)],
    ));
    if include_picker_layout {
        let picker_doc =
            LayoutLoader::from_archive_hashes(&[LEGACY_SELECT_SKILL_LEVEL_HASH], &archives)
                .unwrap()
                .by_hash(LEGACY_SELECT_SKILL_LEVEL_HASH)
                .unwrap()
                .clone();
        let mut prepared = prepare_legacy_select_skill_level_layout(&picker_doc);
        if small_picker_root {
            if let Some(root_idx) = prepared.root {
                let sec = &mut prepared.sections[root_idx];
                sec.explicit.insert("Width", jx2_ui::RawValue::raw(*b"228"));
                sec.explicit
                    .insert("Height", jx2_ui::RawValue::raw(*b"128"));
            }
        }
        docs.push(prepared);
    }
    docs.push(prepare_legacy_quickbar_layout(&qb_doc));

    let mut shell = DawnUiShell::new(
        LayoutLoader::from_docs(docs),
        (VIEWPORT.0 as i32, VIEWPORT.1 as i32),
        Box::new(MemoryClipboard::default()),
    );
    assert!(shell.open(LEGACY_QUICKBAR_HASH));
    if let Some(qb_screen) = shell
        .screens_mut()
        .iter_mut()
        .find(|s| s.hash == LEGACY_QUICKBAR_HASH)
    {
        bind_legacy_quickbar_widgets(qb_screen, |_| true);
    }

    let mut host = world_host(&vfs, shell);
    bind_local_player_with_route(&mut host, 11);
    feed_learned_skill_raw(&mut host, 105, 4);
    feed_learned_skill_raw(&mut host, 113, 12);
    feed_learned_skill_raw(&mut host, 20, 2);
    let _ = drain_packets(&mut host);
    (vfs, host)
}

#[test]
fn pending_skill_drag_off_quickbar_world_cancel_consumes_and_redraws_without_leaking_click() {
    let (_vfs, mut host) = setup_legacy_f5_and_quickbar_host(true, false);
    let metrics = FixedMetrics { per_char: 7 };

    let open_res = host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics);
    assert_eq!(open_res.opened, Some(LEGACY_F5_FRAME_HASH));

    let (box2_rect, box_jump_rect, f5_rect) = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 open");
        let rect_of = |name: &str| {
            f5.tree
                .widget(f5.tree.find(name).unwrap())
                .unwrap()
                .absolute
        };
        (
            rect_of("SkillBox_2"),
            rect_of("SkillBox_Jump"),
            f5.tree.widget(f5.root).unwrap().absolute,
        )
    };
    let world_pt = (
        (f5_rect.x - 40).max(20) as f32,
        (f5_rect.y - 20).max(20) as f32,
    );
    assert!(
        host.shell().screens().iter().all(|s| s
            .tree
            .hit_test(PointI::new(world_pt.0 as i32, world_pt.1 as i32))
            .is_none()),
        "world_pt {world_pt:?} must not hit any UI screen"
    );

    let drag_icon_at = |dl: jx2_ui::DrawList, pt: (f32, f32)| {
        let expected = RectI::new(pt.0 as i32 - 18, pt.1 as i32 - 18, 36, 36);
        dl.quads().any(|q| q.dst == expected && q.tint[3] == 220)
    };

    // 1. Sticky pending_drag cancelled by clicking off-QuickBar world point:
    //    must consume, request redraw, clear 36x36 drag icon, and emit 0 walk/combat packets.
    let jump_pt = (
        box_jump_rect.center().x as f32,
        box_jump_rect.center().y as f32,
    );
    let _ = host.handle_input(&mouse_down(jump_pt), 12, &metrics);
    let _ = host.handle_input(&mouse_up(jump_pt), 14, &metrics);
    assert!(
        drag_icon_at(host.draw_list(16, &metrics), jump_pt),
        "sticky pending_drag must render 36x36 cursor drag icon"
    );
    let _ = drain_packets(&mut host);

    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: world_pt,
            physical: (f64::from(world_pt.0), f64::from(world_pt.1)),
        },
        18,
        &metrics,
    );
    assert!(
        drag_icon_at(host.draw_list(19, &metrics), world_pt),
        "cursor drag icon must follow mouse to world_pt"
    );
    let cancel_down = host.handle_input(&mouse_down(world_pt), 20, &metrics);
    assert!(
        cancel_down.consumed,
        "sticky off-QuickBar cancel must consume MouseDown"
    );
    assert!(
        cancel_down.redraw,
        "sticky off-QuickBar cancel must set redraw=true"
    );
    assert!(
        drain_packets(&mut host).is_empty(),
        "sticky off-QuickBar cancel must not leak into world click-to-move/attack"
    );
    assert!(
        !drag_icon_at(host.draw_list(22, &metrics), world_pt),
        "cancelled pending_drag must remove 36x36 cursor drag icon"
    );
    let _ = host.handle_input(&mouse_up(world_pt), 24, &metrics);

    // Subsequent world click after cancel works normally.
    let world_click = host.handle_input(&mouse_down(world_pt), 26, &metrics);
    assert!(world_click.redraw);
    assert!(
        !drain_packets(&mut host).is_empty(),
        "world click after cancel must emit move action"
    );
    let _ = host.handle_input(&mouse_up(world_pt), 28, &metrics);

    // 2. Hold-drag MouseUp(Left) off-QuickBar clears pending_drag AND sets consumed=true, redraw=true.
    let _ = host.handle_input(
        &mouse_down((box2_rect.center().x as f32, box2_rect.center().y as f32)),
        30,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((box2_rect.center().x as f32, box2_rect.center().y as f32)),
        32,
        &metrics,
    );
    let slot0_rect = {
        let picker = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH)
            .expect("level_picker open");
        picker
            .tree
            .widget(picker.tree.find("SkillBox_0").unwrap())
            .unwrap()
            .absolute
    };
    let _ = host.handle_input(
        &mouse_down((slot0_rect.center().x as f32, slot0_rect.center().y as f32)),
        34,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: world_pt,
            physical: (f64::from(world_pt.0), f64::from(world_pt.1)),
        },
        36,
        &metrics,
    );
    assert!(
        drag_icon_at(host.draw_list(37, &metrics), world_pt),
        "hold-drag must render 36x36 cursor drag icon before release"
    );
    let hold_up = host.handle_input(&mouse_up(world_pt), 38, &metrics);
    assert!(
        hold_up.consumed,
        "hold-drag off-QuickBar release must consume MouseUp"
    );
    assert!(
        hold_up.redraw,
        "hold-drag off-QuickBar release must set redraw=true"
    );
    assert!(
        drain_packets(&mut host).is_empty(),
        "hold-drag off-QuickBar release must emit 0 packets"
    );
    assert!(
        !drag_icon_at(host.draw_list(40, &metrics), world_pt),
        "hold-drag off-QuickBar release must clear 36x36 cursor drag icon"
    );
}

#[test]
fn pending_skill_drag_f4_right_click_cancel_does_not_leak_into_bag_item_use() {
    let (_vfs, mut host) = setup_legacy_f5_and_quickbar_host(true, false);
    let metrics = FixedMetrics { per_char: 7 };

    // Open F5, start sticky pending_drag via SkillBox_Jump, then open F4 on top with a bag item at (0, 0).
    let f5_open = host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics);
    assert_eq!(f5_open.opened, Some(LEGACY_F5_FRAME_HASH));
    let box_jump_rect = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 open");
        f5.tree
            .widget(f5.tree.find("SkillBox_Jump").unwrap())
            .unwrap()
            .absolute
    };
    let _ = host.handle_input(
        &mouse_down((
            box_jump_rect.center().x as f32,
            box_jump_rect.center().y as f32,
        )),
        12,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((
            box_jump_rect.center().x as f32,
            box_jump_rect.center().y as f32,
        )),
        14,
        &metrics,
    );

    let f4_open = host.handle_input(&key_down(KeyCode::F4, false), 15, &metrics);
    assert_eq!(f4_open.opened, Some(F4_INVENTORY_HASH));
    feed_s2c(
        &mut host,
        &ServerPacket::ItemSync(Box::new(S2cItemSync::new(
            7001,
            1,
            0,
            1,
            2,
            0,
            ItemGridCoord::new(ROOM_BAG, 0, 0),
        ))),
    );
    let _ = drain_packets(&mut host);

    let (cell_0_0, cell_1_0) = {
        let f4 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == F4_INVENTORY_HASH)
            .expect("F4 open");
        let rect = f4
            .tree
            .widget(f4.tree.find("ItemGrid").unwrap())
            .unwrap()
            .absolute;
        (
            (
                (rect.x + rect.width / 10) as f32,
                (rect.y + rect.height / 24) as f32,
            ),
            (
                (rect.x + (3 * rect.width) / 10) as f32,
                (rect.y + rect.height / 24) as f32,
            ),
        )
    };

    // Right-click over F4 bag cell (0, 0): cancels pending_drag and consumes BOTH MouseDown and MouseUp Right.
    let drag_icon_at = |dl: jx2_ui::DrawList, pt: (f32, f32)| {
        let expected = RectI::new(pt.0 as i32 - 18, pt.1 as i32 - 18, 36, 36);
        dl.quads().any(|q| q.dst == expected && q.tint[3] == 220)
    };
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: cell_0_0,
            physical: (f64::from(cell_0_0.0), f64::from(cell_0_0.1)),
        },
        18,
        &metrics,
    );
    assert!(
        drag_icon_at(host.draw_list(19, &metrics), cell_0_0),
        "pending_drag icon must be drawn at F4 cell before right-click cancel"
    );
    let rdown = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Right,
            logical: cell_0_0,
        },
        20,
        &metrics,
    );
    assert!(rdown.consumed && rdown.redraw);
    assert!(
        !drag_icon_at(host.draw_list(22, &metrics), cell_0_0),
        "right-click MouseDown must cancel pending_drag icon immediately"
    );
    let rup = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Right,
            logical: cell_0_0,
        },
        24,
        &metrics,
    );
    assert!(rup.consumed && rup.redraw);
    assert!(
        drain_packets(&mut host).is_empty(),
        "right-click cancel over F4 must not leak MouseUp Right into C2sUseItem"
    );

    // Re-start sticky pending_drag (close F4 briefly so SkillBox_Jump is topmost, then reopen F4)
    // and left-click over F4 cell (0, 0) -> cancels drag without starting F4 item move.
    let _ = host.handle_input(&key_down(KeyCode::F4, false), 25, &metrics);
    let _ = host.handle_input(
        &mouse_down((
            box_jump_rect.center().x as f32,
            box_jump_rect.center().y as f32,
        )),
        26,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((
            box_jump_rect.center().x as f32,
            box_jump_rect.center().y as f32,
        )),
        28,
        &metrics,
    );
    let _ = host.handle_input(&key_down(KeyCode::F4, false), 29, &metrics);
    assert_eq!(
        host.shell().screens().last().map(|s| s.hash),
        Some(F4_INVENTORY_HASH)
    );
    let ldown_f4 = host.handle_input(&mouse_down(cell_0_0), 30, &metrics);
    assert!(ldown_f4.consumed && ldown_f4.redraw);
    let _ = host.handle_input(&mouse_up(cell_1_0), 32, &metrics);
    assert!(
        drain_packets(&mut host).is_empty(),
        "sticky left-click cancel over F4 must not trigger ItemScreenController drag/move"
    );

    // Subsequent right-click on F4 bag cell (0, 0) with no pending_drag uses the bag item normally.
    let _ = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Right,
            logical: cell_0_0,
        },
        34,
        &metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Right,
            logical: cell_0_0,
        },
        36,
        &metrics,
    );
    assert_eq!(
        drain_packets(&mut host),
        vec![ClientPacket::UseItem(
            C2sUseItem::new(ROOM_BAG, 0, 0).unwrap()
        )]
    );
}

#[test]
fn absent_level_picker_layout_falls_back_to_direct_drag_and_small_root_resizes_for_big_image() {
    let metrics = FixedMetrics { per_char: 7 };

    // 1. Without 0xbf2403f6 in LayoutLoader, clicking active skill 105 falls back to direct sticky drag
    //    without leaving an invisible phantom level_picker blocking world clicks.
    let (_vfs, mut host_no_picker) = setup_legacy_f5_and_quickbar_host(false, false);
    assert_eq!(
        host_no_picker
            .handle_input(&key_down(KeyCode::F5, false), 10, &metrics)
            .opened,
        Some(LEGACY_F5_FRAME_HASH)
    );
    let box2_rect = {
        let f5 = host_no_picker
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 open");
        f5.tree
            .widget(f5.tree.find("SkillBox_2").unwrap())
            .unwrap()
            .absolute
    };
    let _ = host_no_picker.handle_input(
        &mouse_down((box2_rect.center().x as f32, box2_rect.center().y as f32)),
        12,
        &metrics,
    );
    let _ = host_no_picker.handle_input(
        &mouse_up((box2_rect.center().x as f32, box2_rect.center().y as f32)),
        14,
        &metrics,
    );
    assert!(
        !host_no_picker
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH),
        "0xbf2403f6 must not open when absent"
    );
    let _ = host_no_picker.handle_input(&key_down(KeyCode::Num2, false), 16, &metrics);
    assert_eq!(
        drain_packets(&mut host_no_picker),
        vec![ClientPacket::SetQuickBar(C2sSetQuickBar::new(
            1, 0, 4, 4, 105
        ))],
        "fallback direct drag must bind skill 105 at learned level 4"
    );

    // 2. When 0xbf2403f6 overrides root to 228x128, max_level > 10 enforces >= 229x217 so SkillBox_10..19 aren't clipped.
    let (_vfs2, mut host_small_root) = setup_legacy_f5_and_quickbar_host(true, true);
    assert_eq!(
        host_small_root
            .handle_input(&key_down(KeyCode::F5, false), 10, &metrics)
            .opened,
        Some(LEGACY_F5_FRAME_HASH)
    );
    let box10_rect = {
        let f5 = host_small_root
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 open");
        f5.tree
            .widget(f5.tree.find("SkillBox_10").unwrap())
            .unwrap()
            .absolute
    };
    let _ = host_small_root.handle_input(
        &mouse_down((box10_rect.center().x as f32, box10_rect.center().y as f32)),
        12,
        &metrics,
    );
    let _ = host_small_root.handle_input(
        &mouse_up((box10_rect.center().x as f32, box10_rect.center().y as f32)),
        14,
        &metrics,
    );
    let picker = host_small_root
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH)
        .expect("level_picker open");
    let root_abs = picker.tree.widget(picker.root).unwrap().absolute;
    assert!(
        root_abs.width >= 229 && root_abs.height >= 217,
        "max_level > 10 must expand small 228x128 root to at least 229x217, got {root_abs:?}"
    );
}

fn legacy_f5_archives() -> Vec<PakArchive> {
    let data_dir = Path::new(REAL_CLIENT_DIR).join("data");
    vec![
        PakArchive::open(data_dir.join("shiina.pak")).unwrap(),
        PakArchive::open(data_dir.join("update_c.pak")).unwrap(),
        PakArchive::open(data_dir.join("ui.pak")).unwrap(),
    ]
}

#[test]
fn legacy_f5_four_tabs_switch_cleanly_and_survive_route_sync() {
    let (_vfs, mut host) = setup_legacy_f5_and_quickbar_host(true, true);
    host.attach_legacy_f5_assets(&legacy_f5_archives());
    let metrics = FixedMetrics { per_char: 7 };

    assert_eq!(
        host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics)
            .opened,
        Some(LEGACY_F5_FRAME_HASH)
    );

    let (btn_centers, wnd_sub_title_id, wnd_label_id) = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 open");
        let empty_tab_widgets = [
            "TabPage_1_txtName1",
            "TabPage_1_txtName2",
            "TabPage_1_txtName3",
            "TabPage_1_txtName4",
            "TabPage_1_txtExp1",
            "TabPage_1_txtExp2",
            "TabPage_1_txtExp3",
            "TabPage_1_txtExp4",
            "TabPage_1_txtLevel1",
            "TabPage_1_txtLevel2",
            "TabPage_1_txtLevel3",
            "TabPage_1_txtLevel4",
            "TabPage_2_TxtDescrib_0",
            "TabPage_2_TxtDescrib_1",
            "TabPage_2_TxtDescrib_2",
            "TabPage_2_TxtSecretName",
            "TabPage_3_TxtDescrib_0",
            "TabPage_3_TxtDescrib_1",
            "TabPage_3_TxtDescrib_2",
            "TabPage_3_TxtSecretName",
        ];
        for name in empty_tab_widgets {
            let wid = f5
                .tree
                .find(name)
                .unwrap_or_else(|| panic!("{name} missing"));
            let raw = f5
                .tree
                .widget(wid)
                .unwrap()
                .props
                .get_bytes("$Text")
                .unwrap_or(&[]);
            assert!(
                raw.is_empty(),
                "dummy string on {name} must be cleared, got {:?}",
                String::from_utf8_lossy(raw)
            );
        }
        for header in [
            "TabPage_1_txtLabel1",
            "TabPage_1_txtLabel2",
            "TabPage_1_txtLabel3",
        ] {
            let wid = f5
                .tree
                .find(header)
                .unwrap_or_else(|| panic!("{header} missing"));
            let raw = f5
                .tree
                .widget(wid)
                .unwrap()
                .props
                .get_bytes("$Text")
                .unwrap_or(&[]);
            assert!(!raw.is_empty(), "static header {header} must be preserved");
        }
        let centers: Vec<(i32, i32)> = (0..=3)
            .map(|i| {
                let id = f5
                    .tree
                    .find(&format!("BtnInfoPad_{i}"))
                    .unwrap_or_else(|| panic!("BtnInfoPad_{i} missing"));
                let w = f5.tree.widget(id).unwrap();
                assert!(
                    !w.flags.contains(WidgetFlags::DISABLED),
                    "BtnInfoPad_{i} must be enabled"
                );
                assert_eq!(
                    w.flags.contains(WidgetFlags::CHECKED),
                    i == 0,
                    "BtnInfoPad_{i} initial checked mismatch"
                );
                let c = w.absolute.center();
                (c.x, c.y)
            })
            .collect();
        (
            centers,
            f5.tree.find("WndSubTitle").expect("WndSubTitle missing"),
            f5.tree.find("WndLabel").expect("WndLabel missing"),
        )
    };

    let expected_titles = ["Võ công", "Kỹ năng sống", "Mật tịch", "Phó Mật tịch"];
    for tab in [1usize, 2, 3, 0] {
        let (cx, cy) = btn_centers[tab];
        let _ = host.handle_input(
            &mouse_down((cx as f32, cy as f32)),
            20 + tab as u32 * 4,
            &metrics,
        );
        let _ = host.handle_input(
            &mouse_up((cx as f32, cy as f32)),
            22 + tab as u32 * 4,
            &metrics,
        );

        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 open");
        for i in 0..=3 {
            let id = f5.tree.find(&format!("BtnInfoPad_{i}")).unwrap();
            let w = f5.tree.widget(id).unwrap();
            assert_eq!(
                w.flags.contains(WidgetFlags::CHECKED),
                i == tab,
                "BtnInfoPad_{i} checked mismatch on tab {tab}"
            );
        }
        for name in ["Main", "WndSubTitle", "WndLabel"] {
            let w = f5.tree.widget(f5.tree.find(name).unwrap()).unwrap();
            assert_eq!(
                w.flags.contains(WidgetFlags::HIDDEN),
                tab != 0,
                "Tab 0 {name} hidden state mismatch on tab {tab}"
            );
        }
        for page in 1..=3 {
            let pid = f5
                .tree
                .find(&format!("TabPage_{page}"))
                .unwrap_or_else(|| panic!("TabPage_{page} missing"));
            let pw = f5.tree.widget(pid).unwrap();
            assert_eq!(
                pw.flags.contains(WidgetFlags::HIDDEN),
                page != tab,
                "TabPage_{page} hidden state mismatch on tab {tab}"
            );
        }
        if let Some(tid) = f5.tree.find("WndTitle") {
            let title_bytes = f5
                .tree
                .widget(tid)
                .unwrap()
                .props
                .get_bytes("$Text")
                .unwrap();
            assert_eq!(
                String::from_utf8_lossy(title_bytes),
                expected_titles[tab],
                "WndTitle mismatch on tab {tab}"
            );
        }

        let draw = host.draw_list(23 + tab as u32 * 4, &metrics);
        let skillbox0_id = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .unwrap()
            .tree
            .find("SkillBox_0")
            .unwrap();
        let drew_skillbox0 = draw.items.iter().any(|item| match item {
            DrawItem::Quad(q) => q.widget == skillbox0_id,
            DrawItem::Text(t) => t.widget == skillbox0_id,
            _ => false,
        });
        assert_eq!(
            drew_skillbox0,
            tab == 0,
            "Tab 0 SkillBox_0 draw bleed on tab {tab}"
        );
        if tab != 0 {
            assert!(
                !draw
                    .texts()
                    .any(|t| { t.widget == wnd_sub_title_id || t.widget == wnd_label_id }),
                "Tab 0 WndSubTitle/WndLabel must not draw on tab {tab}"
            );
        }
    }

    // Switch to Tab 2, trigger a real route swap to 12, and confirm Tab 2 survives while Tab 0 swaps pads.
    let (cx2, cy2) = btn_centers[2];
    let _ = host.handle_input(&mouse_down((cx2 as f32, cy2 as f32)), 40, &metrics);
    let _ = host.handle_input(&mouse_up((cx2 as f32, cy2 as f32)), 42, &metrics);
    feed_local_player_route(&mut host, 12);
    host.tick(43);
    let _ = host.draw_list(43, &metrics);

    {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 open after route sync");
        let p2 = f5.tree.widget(f5.tree.find("TabPage_2").unwrap()).unwrap();
        assert!(
            !p2.flags.contains(WidgetFlags::HIDDEN),
            "TabPage_2 must remain visible after route sync"
        );
        for name in ["Main", "WndSubTitle", "WndLabel"] {
            assert!(
                f5.tree
                    .widget(f5.tree.find(name).unwrap())
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN),
                "Tab 0 {name} must stay hidden on Tab 2 after route sync"
            );
        }
        let b2 = f5
            .tree
            .widget(f5.tree.find("BtnInfoPad_2").unwrap())
            .unwrap();
        assert!(b2.flags.contains(WidgetFlags::CHECKED));
        let sb0_route12 = f5.tree.widget(f5.tree.find("SkillBox_0").unwrap()).unwrap();
        assert_ne!(
            sb0_route12.props.get_i32("SkillId"),
            Some(103),
            "route 12 sync must replace route 11 SkillBox_0"
        );
    }

    feed_local_player_route(&mut host, 11);
    host.tick(44);
    let (cx0, cy0) = btn_centers[0];
    let _ = host.handle_input(&mouse_down((cx0 as f32, cy0 as f32)), 45, &metrics);
    let _ = host.handle_input(&mouse_up((cx0 as f32, cy0 as f32)), 46, &metrics);
    let f5 = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
        .expect("F5 open");
    let sb0 = f5.tree.widget(f5.tree.find("SkillBox_0").unwrap()).unwrap();
    assert_eq!(sb0.props.get_i32("SkillId"), Some(103));
}

#[test]
fn legacy_f5_book_tabs_render_empty_and_equipped_book() {
    let (_vfs, mut host) = setup_legacy_f5_and_quickbar_host(true, true);
    let metrics = FixedMetrics { per_char: 7 };

    assert_eq!(
        host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics)
            .opened,
        Some(LEGACY_F5_FRAME_HASH)
    );

    let tab_cases = [
        (
            2usize,
            11u8,
            0x6bu8,
            120u32,
            5u8,
            "Mức luyện: 120/100",
            "120",
        ),
        (3usize, 9u8, 0x70u8, 85u32, 3u8, "Mức luyện: 85/100", "85"),
    ];
    for (idx, (tab, equip_slot, detail, practice, level, expected_lvl, expected_prac)) in
        tab_cases.into_iter().enumerate()
    {
        let base_t = 12 + idx as u32 * 20;
        let btn_center = {
            let f5 = host
                .shell()
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
                .unwrap();
            f5.tree
                .widget(f5.tree.find(&format!("BtnInfoPad_{tab}")).unwrap())
                .unwrap()
                .absolute
                .center()
        };
        let _ = host.handle_input(
            &mouse_down((btn_center.x as f32, btn_center.y as f32)),
            base_t,
            &metrics,
        );
        let _ = host.handle_input(
            &mouse_up((btn_center.x as f32, btn_center.y as f32)),
            base_t + 2,
            &metrics,
        );

        let (page_rect, txt_secret_id, obj_secret_id, txt_progress_id, txt_practice_id) = {
            let f5 = host
                .shell()
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
                .unwrap();
            (
                f5.tree
                    .widget(f5.tree.find(&format!("TabPage_{tab}")).unwrap())
                    .unwrap()
                    .absolute,
                f5.tree
                    .find(&format!("TabPage_{tab}_TxtSecretName"))
                    .expect("TxtSecretName missing"),
                f5.tree
                    .find(&format!("TabPage_{tab}_ObjSecret"))
                    .expect("ObjSecret missing"),
                f5.tree
                    .find(&format!("TabPage_{tab}_TxtProgress"))
                    .expect("TxtProgress missing"),
                f5.tree
                    .find(&format!("TabPage_{tab}_TxtPractice"))
                    .expect("TxtPractice missing"),
            )
        };

        let empty_draw = host.draw_list(base_t + 3, &metrics);
        let empty_title = empty_draw
            .texts()
            .find(|t| t.widget == txt_secret_id && t.text.as_ref() == "Chưa trang bị mật tịch")
            .unwrap_or_else(|| panic!("empty Tab {tab} must render 'Chưa trang bị mật tịch'"));
        assert_eq!(empty_title.h_align, 1);
        assert!(
            empty_title.rect.width > 100 && empty_title.scissor.width > 100,
            "empty Tab {tab} title must be widened beyond 100px, got rect={:?} scissor={:?}",
            empty_title.rect,
            empty_title.scissor
        );
        assert_eq!(
            empty_title.scissor.intersect(&page_rect),
            empty_title.scissor,
            "Tab {tab} title scissor must stay inside TabPage_{tab}"
        );

        let book_pkt = S2cItemSync::new(
            9001 + idx as u32,
            0,
            detail,
            1,
            practice,
            level,
            ItemGridCoord::new(ROOM_EQUIP, 0, equip_slot),
        );
        feed_s2c(&mut host, &ServerPacket::ItemSync(Box::new(book_pkt)));

        let equipped_draw = host.draw_list(base_t + 8, &metrics);
        assert!(
            equipped_draw.items.iter().any(|item| match item {
                DrawItem::Quad(q) => q.widget == obj_secret_id,
                _ => false,
            }),
            "equipped book must render icon/box on TabPage_{tab}_ObjSecret"
        );
        let eq_title = equipped_draw
            .texts()
            .find(|t| t.widget == txt_secret_id && !t.text.is_empty())
            .unwrap_or_else(|| panic!("equipped Tab {tab} must render book name"));
        assert_eq!(eq_title.h_align, 1);
        assert!(eq_title.scissor.width > 100);

        let prog_cmd = equipped_draw
            .texts()
            .find(|t| t.widget == txt_progress_id && t.text.contains(expected_lvl))
            .unwrap_or_else(|| {
                panic!("equipped Tab {tab} must render '{expected_lvl}' on TxtProgress")
            });
        assert!(!prog_cmd.rect.is_empty() && !prog_cmd.scissor.is_empty());
        assert_eq!(prog_cmd.scissor.intersect(&page_rect), prog_cmd.scissor);

        let prac_cmd = equipped_draw
            .texts()
            .find(|t| t.widget == txt_practice_id && t.text.contains(expected_prac))
            .unwrap_or_else(|| {
                panic!("equipped Tab {tab} must render '{expected_prac}' on TxtPractice")
            });
        assert!(!prac_cmd.rect.is_empty() && !prac_cmd.scissor.is_empty());
        assert_eq!(prac_cmd.scissor.intersect(&page_rect), prac_cmd.scissor);
    }
}

#[test]
fn legacy_f5_secondary_tabs_gate_tab0_interactions_and_learn_mode_survives_route_sync() {
    let (_vfs, mut host) = setup_legacy_f5_and_quickbar_host(true, true);
    host.attach_legacy_f5_assets(&legacy_f5_archives());
    let metrics = FixedMetrics { per_char: 7 };

    assert_eq!(
        host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics)
            .opened,
        Some(LEGACY_F5_FRAME_HASH)
    );

    let (btn1_c, btn2_c, box2_rect, box3_rect, box_jump_rect, skill105_name) = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 open");
        let rect_of = |name: &str| {
            f5.tree
                .widget(f5.tree.find(name).unwrap())
                .unwrap()
                .absolute
        };
        let name_105 = host
            .world_session()
            .unwrap()
            .sim
            .world
            .skills
            .display_name(105)
            .unwrap_or("105")
            .to_string();
        (
            rect_of("BtnInfoPad_1").center(),
            rect_of("BtnInfoPad_2").center(),
            rect_of("SkillBox_2"),
            rect_of("SkillBox_3"),
            rect_of("SkillBox_Jump"),
            name_105,
        )
    };

    // Switch to Tab 1; hover/click/drag/info over Tab 0 SkillBox_* coordinates must be completely gated.
    let _ = host.handle_input(
        &mouse_down((btn1_c.x as f32, btn1_c.y as f32)),
        12,
        &metrics,
    );
    let _ = host.handle_input(&mouse_up((btn1_c.x as f32, btn1_c.y as f32)), 14, &metrics);

    let box2_pt = (box2_rect.center().x as f32, box2_rect.center().y as f32);
    let _ = host.handle_input(
        &InputEvent::MouseMove {
            logical: box2_pt,
            physical: (f64::from(box2_pt.0), f64::from(box2_pt.1)),
        },
        16,
        &metrics,
    );
    let hover_draw = host.draw_list(17, &metrics);
    assert!(
        !hover_draw
            .texts()
            .any(|t| t.text.contains(&skill105_name) || t.text.contains("Luyện đến")),
        "Tab 1 must not show Tab 0 SkillBox_2 hover tooltip"
    );

    let _ = host.handle_input(&mouse_down(box2_pt), 18, &metrics);
    let _ = host.handle_input(&mouse_up(box2_pt), 20, &metrics);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_SELECT_SKILL_LEVEL_HASH),
        "clicking Tab 0 SkillBox_2 coords on Tab 1 must not open level picker"
    );

    let jump_pt = (
        box_jump_rect.center().x as f32,
        box_jump_rect.center().y as f32,
    );
    let _ = host.handle_input(&mouse_down(jump_pt), 22, &metrics);
    let _ = host.handle_input(&mouse_up(jump_pt), 24, &metrics);
    let jump_drag_draw = host.draw_list(25, &metrics);
    let expected_drag = RectI::new(jump_pt.0 as i32 - 18, jump_pt.1 as i32 - 18, 36, 36);
    assert!(
        !jump_drag_draw
            .quads()
            .any(|q| q.dst == expected_drag && q.tint[3] == 220),
        "clicking Tab 0 SkillBox_Jump coords on Tab 1 must not start pending skill drag"
    );

    let box3_pt = (box3_rect.center().x as f32, box3_rect.center().y as f32);
    let _ = host.handle_input(&mouse_down(box3_pt), 26, &metrics);
    let _ = host.handle_input(&mouse_up(box3_pt), 28, &metrics);
    assert!(
        !host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == F5_INFO_HASH),
        "clicking Tab 0 unlearned SkillBox_3 coords on Tab 1 must not open F5 info"
    );

    // Switch to Tab 2, then feed S2C 0x32/0x07 param=2 (master NPC learn mode).
    // F5 must reset back to Tab 0 with Main/WndSubTitle/WndLabel visible and TabPage_2 hidden.
    let _ = host.handle_input(
        &mouse_down((btn2_c.x as f32, btn2_c.y as f32)),
        30,
        &metrics,
    );
    let _ = host.handle_input(&mouse_up((btn2_c.x as f32, btn2_c.y as f32)), 32, &metrics);
    feed_s2c(
        &mut host,
        &ServerPacket::OpenUiSync(S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_SKILL, 2)),
    );
    host.tick(34);
    {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 open");
        assert!(
            f5.tree
                .widget(f5.tree.find("BtnInfoPad_0").unwrap())
                .unwrap()
                .flags
                .contains(WidgetFlags::CHECKED),
            "S2C 0x32/0x07 must reset active tab to Tab 0"
        );
        assert!(
            f5.tree
                .widget(f5.tree.find("TabPage_2").unwrap())
                .unwrap()
                .flags
                .contains(WidgetFlags::HIDDEN),
            "S2C 0x32/0x07 must hide TabPage_2"
        );
        for name in ["Main", "WndSubTitle", "WndLabel"] {
            assert!(
                !f5.tree
                    .widget(f5.tree.find(name).unwrap())
                    .unwrap()
                    .flags
                    .contains(WidgetFlags::HIDDEN),
                "S2C 0x32/0x07 must show Tab 0 {name}"
            );
        }
    }

    // Trigger route change 11 -> 12 -> 11 while learn_mode == true on Tab 0:
    // sync_legacy_f5_route_layout must reload Tab 0 without wiping learn_mode.
    feed_local_player_route(&mut host, 12);
    host.tick(40);
    feed_local_player_route(&mut host, 11);
    host.tick(42);
    let _ = host.draw_list(43, &metrics);

    let _ = drain_packets(&mut host);
    let learn_btn2 = RectI::new(box2_rect.x + 16, box2_rect.y + 16, 24, 24);
    let _ = host.handle_input(
        &mouse_down((learn_btn2.center().x as f32, learn_btn2.center().y as f32)),
        44,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((learn_btn2.center().x as f32, learn_btn2.center().y as f32)),
        46,
        &metrics,
    );
    assert_eq!(
        drain_packets(&mut host),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::learn_skill(105)
        ))],
        "learn_mode must survive Tab 0 route sync and keep '+' learn buttons clickable"
    );
}

#[test]
fn legacy_f5_tab1_renders_live_life_skills_and_pages_and_tab2_updates_book_practice() {
    let (vfs, mut host) = setup_legacy_f5_and_quickbar_host(true, true);
    let catalog = CraftCatalog::from_vfs(&vfs).unwrap();
    host.attach_legacy_f5_assets(&legacy_f5_archives());
    let metrics = FixedMetrics { per_char: 7 };

    assert_eq!(
        host.handle_input(&key_down(KeyCode::F5, false), 10, &metrics)
            .opened,
        Some(LEGACY_F5_FRAME_HASH)
    );

    // Sync 8 life skills (0-1..=0-8) + 1 learned life skill (1-9) so Tab 1 has pages 0, 1, and 2.
    for id in 1u8..=8 {
        feed_s2c(
            &mut host,
            &ServerPacket::LifeSkillSync(S2cLifeSkillSync::new(
                0,
                id,
                id * 2,
                60,
                u32::from(id) * 15,
                1,
            )),
        );
    }
    feed_s2c(
        &mut host,
        &ServerPacket::LifeSkillLearnSync(S2cLifeSkillLearnSync::new(1, 9)),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::LifeSkillUpdateSync(S2cLifeSkillUpdateSync::new(9, 1, 25)),
    );

    let (
        btn1_c,
        btn2_c,
        btn3_c,
        forward_c,
        back_c,
        tab1_page_rect,
        name_ids,
        lvl1_id,
        exp1_id,
        prog1_id,
        tab2_practice_id,
        tab2_prog_id,
        tab2_add_c,
        tab3_practice_id,
        tab3_add_c,
    ) = {
        let f5 = host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_F5_FRAME_HASH)
            .expect("F5 open");
        let center_of = |name: &str| {
            f5.tree
                .widget(
                    f5.tree
                        .find(name)
                        .unwrap_or_else(|| panic!("{name} missing")),
                )
                .unwrap()
                .absolute
                .center()
        };
        (
            center_of("BtnInfoPad_1"),
            center_of("BtnInfoPad_2"),
            center_of("BtnInfoPad_3"),
            center_of("TabPage_1_btnForward"),
            center_of("TabPage_1_btnBack"),
            f5.tree
                .widget(f5.tree.find("TabPage_1").unwrap())
                .unwrap()
                .absolute,
            [1, 2, 3, 4].map(|slot| f5.tree.find(&format!("TabPage_1_txtName{slot}")).unwrap()),
            f5.tree.find("TabPage_1_txtLevel1").unwrap(),
            f5.tree.find("TabPage_1_txtExp1").unwrap(),
            f5.tree.find("TabPage_1_ExpProgress1").unwrap(),
            f5.tree.find("TabPage_2_TxtPractice").unwrap(),
            f5.tree.find("TabPage_2_Progress").unwrap(),
            center_of("TabPage_2_BtnAddPoint"),
            f5.tree.find("TabPage_3_TxtPractice").unwrap(),
            center_of("TabPage_3_BtnAddPoint"),
        )
    };

    let production = &catalog.compose_skill(9).unwrap().name;
    let assert_page = |draw: &jx2_ui::DrawList, gathers: &[u32]| {
        let text = |widget| {
            draw.texts()
                .find(|t| t.widget == widget)
                .map(|t| t.text.as_ref())
        };
        assert_eq!(text(name_ids[0]), Some(production.as_str()));
        for (index, widget) in name_ids[1..].iter().enumerate() {
            let expected = gathers.get(index).map(|&id| {
                catalog
                    .gather_skill(id)
                    .map_or_else(|| format!("Kỹ năng #0-{id}"), |skill| skill.name.clone())
            });
            assert_eq!(text(*widget), expected.as_deref(), "gather slot {index}");
        }
    };

    let click = |host: &mut ScreenHost, center: PointI, time| {
        let pos = (center.x as f32, center.y as f32);
        host.handle_input(&mouse_down(pos), time, &metrics);
        host.handle_input(&mouse_up(pos), time + 1, &metrics);
    };
    click(&mut host, btn1_c, 12);
    let draw_p0 = host.draw_list(15, &metrics);
    assert_page(&draw_p0, &[1, 2, 3]);
    let level = host
        .world_session()
        .unwrap()
        .life_skills()
        .iter()
        .find(|entry| entry.skill_type == 1 && entry.skill_id == 9)
        .unwrap();
    let production_level = if level.max_level == 0 {
        "-/-".to_owned()
    } else {
        format!("{}/{}", level.level, level.max_level)
    };
    let production_exp = format!(
        "25/{}",
        catalog.compose_up_exp(u16::from(level.level)).unwrap()
    );
    assert!(draw_p0
        .texts()
        .any(|t| t.widget == lvl1_id && t.text.as_ref() == production_level));
    assert!(draw_p0
        .texts()
        .any(|t| t.widget == exp1_id && t.text.as_ref() == production_exp));
    assert!(draw_p0
        .quads()
        .any(|q| q.widget == prog1_id && q.scissor.intersect(&tab1_page_rect) == q.scissor));

    click(&mut host, back_c, 16);
    assert_page(&host.draw_list(17, &metrics), &[4, 5, 6]);
    click(&mut host, back_c, 17);
    assert_page(&host.draw_list(18, &metrics), &[7, 8]);
    click(&mut host, back_c, 18);
    assert_page(&host.draw_list(19, &metrics), &[7, 8]);

    // Shrink to one gather page, then click btnForward while the old page is out of range.
    for id in 4u8..=8 {
        feed_s2c(
            &mut host,
            &ServerPacket::LifeSkillSync(S2cLifeSkillSync::new(0, id, 0, 0, 0, 0)),
        );
    }
    feed_s2c(
        &mut host,
        &ServerPacket::LifeSkillSync(S2cLifeSkillSync::new(1, 9, 0, 0, 0, 0)),
    );
    let _ = host.handle_input(
        &mouse_down((forward_c.x as f32, forward_c.y as f32)),
        20,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((forward_c.x as f32, forward_c.y as f32)),
        22,
        &metrics,
    );
    feed_s2c(
        &mut host,
        &ServerPacket::LifeSkillSync(S2cLifeSkillSync::new(0, 5, 10, 60, 75, 1)),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::LifeSkillLearnSync(S2cLifeSkillLearnSync::new(1, 9)),
    );
    feed_s2c(
        &mut host,
        &ServerPacket::LifeSkillUpdateSync(S2cLifeSkillUpdateSync::new(9, 1, 25)),
    );
    assert_page(&host.draw_list(23, &metrics), &[1, 2, 3]);

    // Closing F5 via hotkey while on page 1 resets live_skill_page to 0 on reopen.
    let _ = host.handle_input(
        &mouse_down((back_c.x as f32, back_c.y as f32)),
        23,
        &metrics,
    );
    let _ = host.handle_input(&mouse_up((back_c.x as f32, back_c.y as f32)), 23, &metrics);
    assert_page(&host.draw_list(23, &metrics), &[5]);
    assert_eq!(
        host.handle_input(&key_down(KeyCode::F5, false), 23, &metrics)
            .closed,
        Some(LEGACY_F5_FRAME_HASH)
    );
    assert_eq!(
        host.handle_input(&key_down(KeyCode::F5, false), 23, &metrics)
            .opened,
        Some(LEGACY_F5_FRAME_HASH)
    );
    let _ = host.handle_input(
        &mouse_down((btn1_c.x as f32, btn1_c.y as f32)),
        23,
        &metrics,
    );
    let _ = host.handle_input(&mouse_up((btn1_c.x as f32, btn1_c.y as f32)), 23, &metrics);
    assert_page(&host.draw_list(23, &metrics), &[1, 2, 3]);

    // Switch to Tab 2, equip Main Book (slot 11, detail 0x6b), increment practice via S2C 0x32/0x11,
    // verify Progress quad + incremented TxtPractice, and click BtnAddPoint -> C2S 0x26 sub=0x14.
    let _ = host.handle_input(
        &mouse_down((btn2_c.x as f32, btn2_c.y as f32)),
        24,
        &metrics,
    );
    let _ = host.handle_input(&mouse_up((btn2_c.x as f32, btn2_c.y as f32)), 26, &metrics);

    let main_book = S2cItemSync::new(
        9501,
        0,
        0x6b,
        1,
        120,
        12,
        ItemGridCoord::new(ROOM_EQUIP, 0, 11),
    );
    feed_s2c(&mut host, &ServerPacket::ItemSync(Box::new(main_book)));
    feed_s2c(
        &mut host,
        &ServerPacket::BookPracticeSync(S2cBookPracticeSync::new(9501)),
    );

    let draw_tab2 = host.draw_list(28, &metrics);
    assert!(draw_tab2
        .texts()
        .any(|t| t.widget == tab2_practice_id && t.text.contains("121")));
    assert!(draw_tab2.items.iter().any(|item| match item {
        DrawItem::Quad(q) => q.widget == tab2_prog_id,
        _ => false,
    }));

    let _ = drain_packets(&mut host);
    let _ = host.handle_input(
        &mouse_down((tab2_add_c.x as f32, tab2_add_c.y as f32)),
        30,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((tab2_add_c.x as f32, tab2_add_c.y as f32)),
        32,
        &metrics,
    );
    assert_eq!(
        drain_packets(&mut host),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::book_add_point(0x0b, 0, 1)
        ))]
    );

    // Switch to Tab 3, equip Sub-Book (slot 9, detail 0x70), increment via 0x32/0x11, click BtnAddPoint.
    let _ = host.handle_input(
        &mouse_down((btn3_c.x as f32, btn3_c.y as f32)),
        34,
        &metrics,
    );
    let _ = host.handle_input(&mouse_up((btn3_c.x as f32, btn3_c.y as f32)), 36, &metrics);

    let sub_book = S2cItemSync::new(
        9502,
        0,
        0x70,
        1,
        40,
        4,
        ItemGridCoord::new(ROOM_EQUIP, 0, 9),
    );
    feed_s2c(&mut host, &ServerPacket::ItemSync(Box::new(sub_book)));
    feed_s2c(
        &mut host,
        &ServerPacket::BookPracticeSync(S2cBookPracticeSync::new(9502)),
    );
    let draw_tab3 = host.draw_list(38, &metrics);
    assert!(draw_tab3
        .texts()
        .any(|t| t.widget == tab3_practice_id && t.text.contains("41")));

    let _ = drain_packets(&mut host);
    let _ = host.handle_input(
        &mouse_down((tab3_add_c.x as f32, tab3_add_c.y as f32)),
        40,
        &metrics,
    );
    let _ = host.handle_input(
        &mouse_up((tab3_add_c.x as f32, tab3_add_c.y as f32)),
        42,
        &metrics,
    );
    assert_eq!(
        drain_packets(&mut host),
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Standard(
            C2sNotify::book_add_point(0x09, 0, 1)
        ))]
    );
}

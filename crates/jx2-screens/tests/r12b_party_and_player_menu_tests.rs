#[allow(dead_code)]
mod economy_legacy_common;

use std::time::Duration;

use economy_legacy_common::{
    click_widget, enter_legacy_economy_world, feed_world_s2c, legacy_data_dir, press_key,
    wait_for_c2s,
};
use jx2_app::input::{InputEvent, MouseButton};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_protocol::{
    C2sNewTongHandler, C2sPkCommand, C2sViewEquip, ClientPacket, S2cTeamSync, ServerPacket,
};
use jx2_render::WorldMpsCoord;
use jx2_screens::host::{LEGACY_PARTY_PANEL_HASH, PLAYER_SOCIAL_MENU_DRAW_TAG};
use jx2_social::PartyRoleState;
use jx2_ui::render::FontMetrics;
use jx2_ui::widgets::FixedMetrics;
use jx2_world::NpcKind;
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton as WinitMouseButton, WindowEvent};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};

fn spawn_remote_player_offset(
    h: &mut economy_legacy_common::LegacyEconomyHarness,
    dw_id: u32,
    name: &str,
    dx_cells: i32,
    dy_cells: i32,
) {
    let session = h.host.world_session_mut().expect("world session");
    let local_key = session.sim.world.local_player.expect("local player");
    let mut entity = session
        .sim
        .world
        .get(local_key)
        .expect("local entity")
        .clone();
    entity.dw_id = dw_id;
    entity.kind = NpcKind::Player;
    entity.name = name.to_owned();
    entity.spatial.cell_x = entity.spatial.cell_x.saturating_add(dx_cells);
    entity.spatial.cell_y = entity.spatial.cell_y.saturating_add(dy_cells);
    session
        .sim
        .world
        .spawn_entity(entity)
        .expect("spawn remote player");
}

fn nearby_list_texts(
    h: &economy_legacy_common::LegacyEconomyHarness,
    metrics: &FontMetrics,
) -> Vec<String> {
    let list_rect = {
        let screen = h
            .host
            .shell()
            .screens()
            .iter()
            .find(|s| s.hash == LEGACY_PARTY_PANEL_HASH)
            .expect("party screen open");
        let id = screen.tree.find("ListNearby").expect("ListNearby widget");
        screen.tree.widget(id).expect("ListNearby state").absolute
    };
    let mut rows: Vec<(i32, String)> = h
        .host
        .draw_list(h.now_ms, metrics)
        .texts()
        .filter(|t| {
            t.widget != PLAYER_SOCIAL_MENU_DRAW_TAG
                && t.rect.x == list_rect.x
                && t.rect.y >= list_rect.y
                && t.rect.y < list_rect.y + 8 * 17
        })
        .map(|t| (t.rect.y, t.text.to_string()))
        .collect();
    rows.sort_by_key(|(y, _)| *y);
    rows.into_iter().map(|(_, text)| text).collect()
}

fn assert_no_c2s(h: &mut economy_legacy_common::LegacyEconomyHarness) {
    h.now_ms = h.now_ms.saturating_add(16);
    h.host.tick(h.now_ms);
    std::thread::sleep(Duration::from_millis(25));
    h.now_ms = h.now_ms.saturating_add(16);
    h.host.tick(h.now_ms);
    let mut drained = Vec::new();
    while let Ok(pkt) = h.c2s_rx.try_recv() {
        drained.push(pkt);
    }
    assert!(
        drained.is_empty(),
        "expected 0 C2S packets, got {drained:?}"
    );
}

fn drain_c2s(h: &economy_legacy_common::LegacyEconomyHarness) {
    while h.c2s_rx.try_recv().is_ok() {}
}

fn ctrl_right_click_at(
    host: &mut jx2_screens::host::ScreenHost,
    x: f64,
    y: f64,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> jx2_ui::ShellResult {
    let device_id = DeviceId::dummy();
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Pressed,
        false,
        None,
        now_ms,
        metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::CursorMoved {
            device_id,
            position: PhysicalPosition::new(x, y),
        },
        now_ms + 1,
        metrics,
    );
    let res = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: WinitMouseButton::Right,
        },
        now_ms + 2,
        metrics,
    );
    let _ = host.handle_window_event(
        &WindowEvent::MouseInput {
            device_id,
            state: ElementState::Released,
            button: WinitMouseButton::Right,
        },
        now_ms + 3,
        metrics,
    );
    let _ = host.handle_keyboard_input(
        PhysicalKey::Code(WinitKeyCode::ControlLeft),
        ElementState::Released,
        false,
        None,
        now_ms + 4,
        metrics,
    );
    res
}

fn left_click_at(
    host: &mut jx2_screens::host::ScreenHost,
    x: i32,
    y: i32,
    now_ms: u32,
    metrics: &FixedMetrics,
) -> jx2_ui::ShellResult {
    let pos = (x as f32, y as f32);
    let down = host.handle_input(
        &InputEvent::MouseDown {
            button: MouseButton::Left,
            logical: pos,
        },
        now_ms,
        metrics,
    );
    let _ = host.handle_input(
        &InputEvent::MouseUp {
            button: MouseButton::Left,
            logical: pos,
        },
        now_ms + 5,
        metrics,
    );
    down
}

fn menu_labels(
    h: &economy_legacy_common::LegacyEconomyHarness,
    metrics: &FixedMetrics,
) -> Vec<String> {
    h.host
        .draw_list(h.now_ms, metrics)
        .texts()
        .filter(|t| t.widget == PLAYER_SOCIAL_MENU_DRAW_TAG)
        .map(|t| t.text.to_string())
        .collect()
}

fn menu_label_center(
    h: &economy_legacy_common::LegacyEconomyHarness,
    label: &str,
    metrics: &FixedMetrics,
) -> (i32, i32) {
    let dl = h.host.draw_list(h.now_ms, metrics);
    let cmd = dl
        .texts()
        .find(|t| t.widget == PLAYER_SOCIAL_MENU_DRAW_TAG && t.text.as_ref() == label)
        .unwrap_or_else(|| panic!("expected player menu label {label:?} in draw_list"));
    let c = cmd.rect.center();
    (c.x, c.y)
}

#[test]
fn party_wheel_scroll_updates_nearby_list_and_preserves_legacy_party_widgets() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping r12b party scroll test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    for (idx, dw_id) in (1101u32..=1110).enumerate() {
        spawn_remote_player_offset(&mut h, dw_id, &format!("Near{:02}", idx + 1), 0, 0);
    }
    {
        let metrics = FontMetrics::new(&h.fonts);

        press_key(&mut h.host, AppKeyCode::KeyP, &mut h.now_ms, &metrics);
        assert!(
            h.host
                .shell()
                .screens()
                .iter()
                .any(|s| s.hash == LEGACY_PARTY_PANEL_HASH),
            "KeyP must open legacy Party panel 0xff78f807"
        );
        drain_c2s(&h);

        let initial_texts = nearby_list_texts(&h, &metrics);
        assert!(initial_texts.iter().any(|t| t == "Near01"));
        assert!(!initial_texts.iter().any(|t| t == "Near09"));

        let list_center = {
            let screen = h
                .host
                .shell()
                .screens()
                .iter()
                .find(|s| s.hash == LEGACY_PARTY_PANEL_HASH)
                .expect("party screen open");
            let id = screen.tree.find("ListNearby").expect("ListNearby widget");
            screen
                .tree
                .widget(id)
                .expect("ListNearby state")
                .absolute
                .center()
        };

        let zoom_before = h.host.world_camera().expect("world camera").zoom;
        h.now_ms += 16;
        let _ = h.host.handle_input(
            &InputEvent::MouseMove {
                physical: (f64::from(list_center.x), f64::from(list_center.y)),
                logical: (list_center.x as f32, list_center.y as f32),
            },
            h.now_ms,
            &metrics,
        );
        h.now_ms += 16;
        let wheel_down = h.host.handle_input(
            &InputEvent::MouseWheel {
                delta_x: 0.0,
                delta_y: -1.0,
            },
            h.now_ms,
            &metrics,
        );
        assert!(wheel_down.consumed && wheel_down.redraw);
        assert_eq!(
            h.host.world_camera().expect("world camera").zoom,
            zoom_before
        );
        let scrolled_texts = nearby_list_texts(&h, &metrics);
        assert!(scrolled_texts.iter().any(|t| t == "Near09"));
        assert!(!scrolled_texts.iter().any(|t| t == "Near01"));

        h.now_ms += 16;
        let wheel_up = h.host.handle_input(
            &InputEvent::MouseWheel {
                delta_x: 0.0,
                delta_y: 1.0,
            },
            h.now_ms,
            &metrics,
        );
        assert!(wheel_up.consumed && wheel_up.redraw);
        assert_eq!(
            h.host.world_camera().expect("world camera").zoom,
            zoom_before
        );
        let restored_texts = nearby_list_texts(&h, &metrics);
        assert!(restored_texts.iter().any(|t| t == "Near01"));
        assert!(!restored_texts.iter().any(|t| t == "Near09"));

        click_widget(
            &mut h.host,
            LEGACY_PARTY_PANEL_HASH,
            "ScrollDown",
            &mut h.now_ms,
            &metrics,
        );
        assert!(nearby_list_texts(&h, &metrics)
            .iter()
            .any(|t| t == "Near09"));

        click_widget(
            &mut h.host,
            LEGACY_PARTY_PANEL_HASH,
            "ScrollUp",
            &mut h.now_ms,
            &metrics,
        );
        assert!(nearby_list_texts(&h, &metrics)
            .iter()
            .any(|t| t == "Near01"));

        click_widget(
            &mut h.host,
            LEGACY_PARTY_PANEL_HASH,
            "BtnHelp",
            &mut h.now_ms,
            &metrics,
        );
        assert_no_c2s(&mut h);
    }
}

#[test]
fn ctrl_right_click_11_action_menu_dispatches_typed_packets_and_local_actions() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping r12b 11-action menu test: data dir not found");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FixedMetrics { per_char: 8 };

    spawn_remote_player_offset(&mut h, 202, "KiemKhach", 2, 0);
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::TeamSync(S2cTeamSync::new(2, Vec::new())),
    );
    assert_eq!(
        h.host.world_session().expect("session").party_view().role,
        PartyRoleState::Leader
    );
    drain_c2s(&h);

    let (px, py) = {
        let host = &mut h.host;
        host.tick(h.now_ms);
        let camera = host.world_camera().expect("world camera").clone();
        let session = host.world_session().expect("session");
        let key = session
            .sim
            .world
            .get_by_dw_id(202)
            .expect("remote player 202 key");
        let entity = session.sim.world.get(key).expect("remote player 202");
        let pos = entity.mps_pos();
        let screen = camera.world_to_screen(WorldMpsCoord::new(pos.x, pos.y, entity.map_z));
        (f64::from(screen.x), f64::from(screen.y - 20.0))
    };

    let open_menu = |h: &mut economy_legacy_common::LegacyEconomyHarness| {
        h.now_ms += 16;
        let res = ctrl_right_click_at(&mut h.host, px, py, h.now_ms, &metrics);
        assert!(res.consumed, "Ctrl+RightClick must be consumed");
        drain_c2s(h);
    };

    open_menu(&mut h);
    let labels = menu_labels(&h, &metrics);
    let expected_11 = [
        jx2_social::LABEL_WHISPER,
        jx2_social::LABEL_PARTY,
        jx2_social::LABEL_TRADE,
        jx2_social::LABEL_FOLLOW,
        jx2_social::LABEL_ADD_FRIEND,
        jx2_social::LABEL_VIEW_EQUIP,
        jx2_social::LABEL_GUILD_INVITE,
        jx2_social::LABEL_DUEL,
        jx2_social::LABEL_BLACKLIST,
        jx2_social::LABEL_COPY_NAME,
        jx2_social::LABEL_CANCEL,
    ];
    for label in expected_11 {
        assert!(
            labels.iter().any(|l| l == label),
            "expected 11-action label {label:?} in {labels:?}"
        );
    }
    assert_eq!(
        labels.len(),
        12,
        "expected 11 rows + header, got {labels:?}"
    );

    // Whisper also closes the menu without emitting packets.
    let (wx, wy) = menu_label_center(&h, jx2_social::LABEL_WHISPER, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, wx, wy, h.now_ms, &metrics).consumed);
    assert!(menu_labels(&h, &metrics).is_empty());
    assert_no_c2s(&mut h);

    open_menu(&mut h);
    let (fx, fy) = menu_label_center(&h, jx2_social::LABEL_ADD_FRIEND, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, fx, fy, h.now_ms, &metrics).consumed);
    assert!(menu_labels(&h, &metrics).is_empty());
    let friend_pkt = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        matches!(pkt, ClientPacket::FriendRelation(_))
    })
    .expect("AddFriend must emit typed ClientPacket::FriendRelation");
    assert!(matches!(friend_pkt, ClientPacket::FriendRelation(_)));
    drain_c2s(&h);
    assert_no_c2s(&mut h);

    open_menu(&mut h);
    let (vx, vy) = menu_label_center(&h, jx2_social::LABEL_VIEW_EQUIP, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, vx, vy, h.now_ms, &metrics).consumed);
    let equip_pkt = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        matches!(pkt, ClientPacket::ViewEquip(_))
    });
    assert_eq!(
        equip_pkt,
        Some(ClientPacket::ViewEquip(C2sViewEquip { target_npc_id: 202 }))
    );
    drain_c2s(&h);

    open_menu(&mut h);
    let (gx, gy) = menu_label_center(&h, jx2_social::LABEL_GUILD_INVITE, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, gx, gy, h.now_ms, &metrics).consumed);
    let guild_pkt = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        matches!(pkt, ClientPacket::NewTongHandler(_))
    });
    assert_eq!(
        guild_pkt,
        Some(ClientPacket::NewTongHandler(
            C2sNewTongHandler::ApplyAddTong { param: 202 }
        ))
    );
    drain_c2s(&h);

    open_menu(&mut h);
    let (dx, dy) = menu_label_center(&h, jx2_social::LABEL_DUEL, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, dx, dy, h.now_ms, &metrics).consumed);
    let duel_pkt = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        matches!(pkt, ClientPacket::Pk(_))
    });
    assert_eq!(
        duel_pkt,
        Some(ClientPacket::Pk(C2sPkCommand::apply_enmity(202, true)))
    );
    drain_c2s(&h);

    open_menu(&mut h);
    let (bx, by) = menu_label_center(&h, jx2_social::LABEL_BLACKLIST, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, bx, by, h.now_ms, &metrics).consumed);
    assert!(menu_labels(&h, &metrics).is_empty());
    assert!(h
        .host
        .world_session()
        .expect("session")
        .friend_view()
        .blacklist
        .iter()
        .any(|name| name == "KiemKhach"));
    assert_no_c2s(&mut h);

    open_menu(&mut h);
    let (fol_x, fol_y) = menu_label_center(&h, jx2_social::LABEL_FOLLOW, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, fol_x, fol_y, h.now_ms, &metrics).consumed);
    assert!(menu_labels(&h, &metrics).is_empty());
    {
        let world = &h.host.world_session().expect("session").sim.world;
        let selected_dw_id = world
            .selected_entity()
            .and_then(|k| world.get(k))
            .map(|e| e.dw_id);
        assert_eq!(selected_dw_id, Some(202));
    }
    assert_no_c2s(&mut h);

    open_menu(&mut h);
    let (cx, cy) = menu_label_center(&h, jx2_social::LABEL_COPY_NAME, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, cx, cy, h.now_ms, &metrics).consumed);
    assert!(menu_labels(&h, &metrics).is_empty());
    assert_no_c2s(&mut h);

    open_menu(&mut h);
    let (cancel_x, cancel_y) = menu_label_center(&h, jx2_social::LABEL_CANCEL, &metrics);
    h.now_ms += 16;
    assert!(left_click_at(&mut h.host, cancel_x, cancel_y, h.now_ms, &metrics).consumed);
    assert!(menu_labels(&h, &metrics).is_empty());
    assert_no_c2s(&mut h);
}

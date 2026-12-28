#[allow(dead_code)]
mod economy_legacy_common;
use economy_legacy_common::LegacyEconomyHarness as Harness;
use economy_legacy_common::{enter_legacy_economy_world, feed_world_s2c, legacy_data_dir};
use jx2_app::input::{InputEvent, MouseButton as AppMouseButton};
use jx2_protocol::{PacketWriter, S2cTeamSync, S2cTradeApplySync, ServerPacket};
use jx2_screens::host::{
    SysMsgCategory::*, LEGACY_PARTY_PANEL_HASH, LEGACY_SYS_MSG_CENTRE_HASH,
    LEGACY_TRADE_INVITE_HASH,
};
use jx2_social::PartyActionRequest;
use jx2_ui::render::FontMetrics;
use jx2_ui::{PointI, RectI, ScreenLayer, Widget, WidgetFlags, WndClass};

fn payload_invite_received(inviter_dw_id: u32, name: &str) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u32_le(inviter_dw_id);
    w.write_bytes(&[0u8; 4]);
    let mut buf = [0u8; 32];
    let bytes = name.as_bytes();
    let n = bytes.len().min(31);
    buf[..n].copy_from_slice(&bytes[..n]);
    w.write_bytes(&buf);
    w.into_bytes_mut().to_vec()
}

fn widget<'a>(h: &'a Harness, name: &str) -> &'a Widget {
    let screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_SYS_MSG_CENTRE_HASH)
        .expect("system message HUD");
    assert_eq!(screen.layer, ScreenLayer::Hud);
    screen
        .tree
        .widget(screen.tree.find(name).expect(name))
        .unwrap()
}

fn hidden(h: &Harness, name: &str) -> bool {
    widget(h, name).flags.contains(WidgetFlags::HIDDEN)
}

fn open(h: &Harness, hash: u32) -> bool {
    h.host.shell().screens().iter().any(|s| s.hash == hash)
}

fn move_to(h: &mut Harness, p: PointI) {
    h.host.handle_input(
        &InputEvent::MouseMove {
            physical: (p.x as f64, p.y as f64),
            logical: (p.x as f32, p.y as f32),
        },
        h.now_ms,
        &FontMetrics::new(&h.fonts),
    );
}

fn click(h: &mut Harness, name: &str, button: AppMouseButton) {
    assert!(!hidden(h, name));
    let p = widget(h, name).absolute.center();
    move_to(h, p);
    h.host.handle_input(
        &InputEvent::MouseDown {
            button,
            logical: (p.x as f32, p.y as f32),
        },
        h.now_ms,
        &FontMetrics::new(&h.fonts),
    );
}

fn tick(h: &mut Harness) {
    h.now_ms += 16;
    h.host.tick(h.now_ms);
}

fn party_invite(h: &mut Harness, id: u32, name: &str) {
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::TeamSync(S2cTeamSync::new(4, payload_invite_received(id, name))),
    );
    tick(h);
}

#[test]
fn sys_msg_centre_spawns_empty_and_hides_icons() {
    let Some(dir) = legacy_data_dir() else {
        return;
    };
    let h = enter_legacy_economy_world(&dir);
    assert!(hidden(&h, "MsgText"));
    assert_eq!(widget(&h, "MsgText").class, WndClass::WndText);
    for idx in 1..=7 {
        assert!(hidden(&h, &format!("MsgIcon_{idx}")));
    }
    let screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_SYS_MSG_CENTRE_HASH)
        .unwrap();
    assert!(screen.tree.find("Main").is_some());
    let id = screen.tree.find("MsgText").unwrap();
    let rect = widget(&h, "MsgText").absolute;
    let dl = h.host.draw_list(h.now_ms, &FontMetrics::new(&h.fonts));
    assert!(!dl.texts().any(|t| t.widget == id && t.rect == rect));
}

#[test]
fn sys_msg_centre_active_icons_do_not_overlap() {
    let Some(dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&dir);
    for cat in [PartyInvite, LevelUp, TradeInvite, Other] {
        assert!(h.host.push_sys_msg(cat, 1, "Preview", h.now_ms));
    }
    let text = widget(&h, "MsgText").absolute;
    assert_eq!(text, RectI::new(294, 506, 250, 14));
    let mut occupied = vec![text];
    for (n, x) in [(1, 428), (2, 404), (3, 380), (7, 356)] {
        let name = format!("MsgIcon_{n}");
        assert!(!hidden(&h, &name));
        let rect = widget(&h, &name).absolute;
        assert_eq!(rect, RectI::new(x, 522, 23, 26));
        assert!(occupied.iter().all(|r| r.intersect(&rect).is_empty()));
        occupied.push(rect);
    }
}

#[test]
fn sys_msg_centre_hover_shows_msg_text() {
    let Some(dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&dir);
    assert!(h
        .host
        .push_sys_msg(QuestNotice, 1, "Quest ready: Alice", h.now_ms));
    let p = widget(&h, "MsgIcon_5").absolute.center();
    move_to(&mut h, p);
    assert!(!hidden(&h, "MsgText"));
    let dl = h.host.draw_list(h.now_ms, &FontMetrics::new(&h.fonts));
    assert!(dl.texts().any(|t| t.text.as_ref() == "Quest ready: Alice"));
    move_to(&mut h, PointI::new(0, 0));
    assert!(hidden(&h, "MsgText"));
}

#[test]
fn sys_msg_centre_left_click_opens_confirm_and_right_click_dismisses() {
    let Some(dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&dir);
    party_invite(&mut h, 3003, "Inviter");
    assert!(!open(&h, LEGACY_PARTY_PANEL_HASH));
    click(&mut h, "MsgIcon_1", AppMouseButton::Left);
    assert!(open(&h, LEGACY_PARTY_PANEL_HASH));
    assert!(hidden(&h, "MsgIcon_1"));
    tick(&mut h);
    assert!(hidden(&h, "MsgIcon_1"));
    h.host
        .world_session_mut()
        .unwrap()
        .request_party_action(PartyActionRequest::ReplyInvite {
            inviter_dw_id: 3003,
            accept: false,
        })
        .unwrap();
    party_invite(&mut h, 3004, "SecondInviter");
    click(&mut h, "MsgIcon_1", AppMouseButton::Right);
    assert!(hidden(&h, "MsgIcon_1"));
    tick(&mut h);
    assert!(hidden(&h, "MsgIcon_1"));
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::TradeApplySync(S2cTradeApplySync::new(4004)),
    );
    tick(&mut h);
    assert!(open(&h, LEGACY_TRADE_INVITE_HASH));
    click(&mut h, "MsgIcon_3", AppMouseButton::Right);
    assert!(!hidden(&h, "MsgIcon_3"));
    assert!(open(&h, LEGACY_TRADE_INVITE_HASH));
}

#[test]
fn sys_msg_centre_expires_after_30s_and_clears_on_exit() {
    let Some(dir) = legacy_data_dir() else {
        return;
    };
    let mut h = enter_legacy_economy_world(&dir);
    party_invite(&mut h, 3003, "Inviter");
    let t0 = h.now_ms;
    assert!(h.host.push_sys_msg(QuestNotice, 1, "Quest", t0));
    h.host.tick(t0 + 29_999);
    assert!(!hidden(&h, "MsgIcon_5"));
    assert!(!hidden(&h, "MsgIcon_1"));
    h.host.tick(t0 + 30_000);
    assert!(hidden(&h, "MsgIcon_5"));
    assert!(hidden(&h, "MsgIcon_1"));
    assert!(h.host.push_sys_msg(QuestNotice, 1, "Quest", t0 + 30_000));
    assert!(!hidden(&h, "MsgIcon_5"));
    h.host.return_to_login_from_world();
    assert!(!open(&h, LEGACY_SYS_MSG_CENTRE_HASH));
}

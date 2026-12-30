mod f5_input_geometry_common;
use f5_input_geometry_common::*;
use jx2_app::keycodes::KeyCode;
use jx2_protocol::{S2cCommonInputPrompt, ServerPacket};
use jx2_screens::{
    host::{ScreenHost, LEGACY_F5_FRAME_HASH},
    npc_dialog_panel::LEGACY_GET_STRING_HASH,
};
use jx2_ui::{PointI, WidgetFlags};
use winit::{dpi::PhysicalSize, event::WindowEvent};

fn extension(host: &ScreenHost) -> PointI {
    let frame = widget(host, "MainHead");
    assert_eq!(frame.props.get_i32("Width"), Some(233));
    assert_eq!((frame.local.width, frame.local.height), (233, 391));
    assert_eq!((frame.absolute.width, frame.absolute.height), (233, 391));
    assert_eq!(frame.flags, WidgetFlags::MOVEABLE);
    assert_eq!(
        jx2_ui::widgets::image_spec(frame).unwrap().key.hash,
        0xc21e8c53
    );
    let p = relative(host, 350, 100);
    assert!(!host.shell().is_input_consumed_at(p));
    p
}

fn check_pad(host: &mut ScreenHost, t: u32) {
    let p = relative(host, 300, 100);
    let pad = widget(host, "Main");
    assert_eq!(pad.absolute.width, 320);
    assert_eq!(screen(host).tree.hit_test(p), Some(pad.id));
    ui_click(host, p, t);
}

#[test]
fn f5_real_frame_uses_native_width_and_preserves_child_input() {
    let mut host = open_host(true);
    extension(&host);
    check_pad(&mut host, 30);
    let header = relative(&host, 180, 5);
    ui_click(&mut host, header, 40);
}

#[test]
fn f5_empty_extension_moves_and_holds_on_all_tabs() {
    for i in 0..4 {
        let mut host = open_host(true);
        tab(&mut host, i, 30);
        let p = extension(&host);
        press(&mut host, p, 100);
        assert_move(&mut host, p);
        for time in [160, 190] {
            host.tick(time);
            no_packets(&mut host);
        }
        let next = relative(&host, 410, 140);
        motion(&mut host, next, 280);
        assert_move(&mut host, next);
        release(&mut host, next, 290);
        host.tick(410);
        host.tick(470);
        motion(&mut host, p, 470);
        no_packets(&mut host);
    }
}

#[test]
fn f5_geometry_survives_drag_resize_route_reload_and_reopen() {
    let mut host = open_host(true);
    let mut expected = root(&host);
    expected.x += 40;
    expected.y += 25;
    let header = relative(&host, 180, 5);
    let end = relative(&host, 220, 30);
    assert!(press(&mut host, header, 30).consumed);
    motion(&mut host, end, 40);
    release(&mut host, end, 50);
    assert_eq!(root(&host), expected);
    no_packets(&mut host);
    extension(&host);
    for (t, w, h) in [(60, 1280, 800), (70, 1024, 768)] {
        host.handle_window_event(&WindowEvent::Resized(PhysicalSize::new(w, h)), t, &METRICS);
        extension(&host);
        assert_eq!(root(&host), expected);
    }
    tab(&mut host, 1, 80);
    for (t, id) in [(100, 0), (160, 11)] {
        route(&mut host, id);
        host.tick(t);
        assert_eq!(root(&host), expected);
        assert_tab(&host, 1);
        extension(&host);
        assert_eq!(screen(&host).tree.find("SkillBox_10").is_some(), id == 11);
    }
    tab(&mut host, 0, 180);
    check_pad(&mut host, 190);
    key(&mut host, KeyCode::F5, 200);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_F5_FRAME_HASH));
    key(&mut host, KeyCode::F5, 220);
    extension(&host);
    check_pad(&mut host, 230);
}

#[test]
fn f5_controls_and_modal_keep_world_input_blocked() {
    let mut host = open_host(true);
    let before = root(&host);
    tab(&mut host, 1, 30);
    assert_eq!(
        widget(&host, "BtnHelp").props.get_bytes("Script"),
        Some(b"Open(\"help\")".as_slice())
    );
    let help = center(&host, "BtnHelp");
    ui_click(&mut host, help, 40);
    assert_eq!(root(&host), before);
    let close = center(&host, "BtnClose");
    assert!(press(&mut host, close, 50).consumed);
    assert_eq!(root(&host), before);
    release(&mut host, close, 51);
    no_packets(&mut host);
    assert!(!host
        .shell()
        .screens()
        .iter()
        .any(|s| s.hash == LEGACY_F5_FRAME_HASH));

    // The archived loader registers only its initial layout, so give the prompt its own host.
    let mut host = setup(true, LEGACY_GET_STRING_HASH);
    host.handle_window_event(
        &WindowEvent::Resized(PhysicalSize::new(1500, 800)),
        60,
        &METRICS,
    );
    extension(&host);
    feed_s2c(
        &mut host,
        &ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(
            0,
            0x12345678,
            "Modal Test",
            1,
            16,
        ))),
    );
    host.tick(100);
    assert!(host.shell().has_modal());
    let modal = host.shell().screens().last().unwrap();
    let r = modal.tree.widget(modal.root).unwrap().absolute;
    let frame = root(&host);
    let p = PointI::new(r.x.max(frame.x + 350) + 2, r.y.max(frame.y) + 2);
    assert!(
        r.contains(p) && p.x < frame.x + 460 && p.y < frame.y + 391,
        "{r:?}"
    );
    ui_click(&mut host, p, 110);
    key(&mut host, KeyCode::Escape, 120);
    assert!(!host.shell().has_modal());
    host.world_session_mut().unwrap().drain_outbound_packets();
    assert!(!host.shell().is_input_consumed_at(p));
    press(&mut host, p, 200);
    assert_move(&mut host, p);
}

#[test]
fn f5_canvas_lookup_fallbacks_preserve_authored_geometry() {
    let mut host = open_host(false);
    assert_eq!(root(&host).width, 460);
    assert_eq!(widget(&host, "MainHead").props.get_i32("Width"), Some(460));
    tab(&mut host, 1, 30);
    let p = relative(&host, 350, 100);
    assert!(host.shell().is_input_consumed_at(p));
    ui_click(&mut host, p, 40);
}

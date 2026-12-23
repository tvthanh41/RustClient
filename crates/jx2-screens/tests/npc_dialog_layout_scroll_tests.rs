mod npc_dialog_layout_scroll_common;

use jx2_app::input::InputEvent;
use jx2_app::keycodes::KeyCode;
use jx2_app::ActiveNpcDialogView;
use jx2_protocol::{
    C2sNotifyBig, C2sNotifyEnvelope, ClientPacket, S2cPlayerShowChat, ServerPacket,
};
use jx2_screens::host::ScreenHost;
use jx2_screens::npc_dialog_panel::{msg_sel_layout, MsgSelLayout, LEGACY_NPC_MSG_SEL_HASH};
use jx2_ui::widgets::FixedMetrics;

use npc_dialog_layout_scroll_common::{feed_s2c, legacy_pak_host, mouse_down, real_vfs};

fn open_card_dialog(host: &mut ScreenHost) {
    let question = [
        "Thẻ trải nghiệm: Chào mừng bạn đến với Võ Lâm 2 Offline!",
        "Vui lòng chọn chức năng hỗ trợ bên dưới.",
        "Mọi thao tác đều được ghi nhận ngay.",
        "Chúc bạn chơi game vui vẻ!",
    ]
    .join("\n");
    let options = [
        "\n+ Nhận trang bị",
        "\n+ Nhận mật tịch",
        "\n+ Nhận ngoại trang & thú cưỡi",
        "\n+ Chuyển sinh",
        "\n+ Họa cảnh",
        "\n+ Tăng kinh mạch",
        "\n+ Thương hải di châu",
        "\n+ Chức năng Bang hội",
        "\n+ Nhận thú cưng",
        "\n+ Nhận các hỗ trợ khác",
        "\n+ Thanh lý túi",
        "\nKết thúc đối thoại",
    ];
    let msg = std::iter::once(question.as_str())
        .chain(options.iter().copied())
        .collect::<Vec<_>>()
        .join("|");

    feed_s2c(
        host,
        &ServerPacket::PlayerShowChat(S2cPlayerShowChat {
            msg_type: 1,
            color: 0x0042_0007,
            flag1: 0,
            flag2: options.len() as u8,
            reserved: 0,
            msg,
            raw_msg_bytes: Box::default(),
        }),
    );
    host.tick(10);
}

fn layout(host: &mut ScreenHost) -> MsgSelLayout {
    let metrics = FixedMetrics { per_char: 7 };
    let view = host.world_session_mut().unwrap().npc_dialog_view().unwrap();
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_NPC_MSG_SEL_HASH)
        .expect("KUiMsgSel 0xd7a95ff2 must be open");
    msg_sel_layout(screen, &view, &metrics).unwrap()
}

#[test]
fn prompt_and_list_do_not_overlap() {
    let vfs = real_vfs();
    let mut host = legacy_pak_host(&vfs);
    open_card_dialog(&mut host);

    let layout = layout(&mut host);
    let screen = host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_NPC_MSG_SEL_HASH)
        .expect("KUiMsgSel 0xd7a95ff2 must be open");
    let info_id = screen.tree.find("InfoText_Big").unwrap();
    let info_rect = screen.tree.widget(info_id).unwrap().absolute;

    assert_eq!(layout.prompt_lines, 4);
    assert!(layout.list_rect.y >= info_rect.y + 4 * 15);
    assert_eq!(layout.list_rect.height, 194 - 4 * 15 - 27);
}

#[test]
fn visible_option_text_fits_its_scissor() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);
    open_card_dialog(&mut host);

    let layout = layout(&mut host);
    let draw = host.draw_list(20, &metrics);
    let list_texts: Vec<_> = draw
        .texts()
        .filter(|cmd| cmd.widget == layout.list_id)
        .collect();

    assert_eq!(list_texts.len(), 7);
    for cmd in &list_texts {
        assert!(cmd.scissor.contains_rect(&cmd.rect));
        assert!(cmd.text.starts_with("+ "));
    }
}

#[test]
fn click_emits_select_for_visible_row() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);
    open_card_dialog(&mut host);

    let layout = layout(&mut host);
    let row2 = layout.rows[2].rect;
    let center = (
        row2.x as f32 + row2.width as f32 / 2.0,
        row2.y as f32 + row2.height as f32 / 2.0,
    );
    let click = host.handle_input(&mouse_down(center), 20, &metrics);
    assert!(click.consumed);

    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Big(
            C2sNotifyBig::say_select(2, 0x0042_0007)
        ))]
    );
}

fn rect_center(rect: jx2_ui::RectI) -> (f32, f32) {
    (
        rect.x as f32 + rect.width as f32 / 2.0,
        rect.y as f32 + rect.height as f32 / 2.0,
    )
}

fn mouse_move(pos: (f32, f32)) -> InputEvent {
    InputEvent::MouseMove {
        physical: (0.0, 0.0),
        logical: pos,
    }
}

#[test]
fn hover_moves_highlight() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);
    open_card_dialog(&mut host);

    let layout = layout(&mut host);
    let center = rect_center(layout.rows[3].rect);
    let res = host.handle_input(&mouse_move(center), 20, &metrics);
    assert!(res.redraw);
    assert!(matches!(
        host.world_session_mut().unwrap().npc_dialog_view(),
        Some(ActiveNpcDialogView::Say {
            selected_index: 3,
            ..
        })
    ));
}

#[test]
fn wheel_and_arrows_reach_row_11() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);
    open_card_dialog(&mut host);

    let initial = layout(&mut host);
    let _ = host.handle_input(&mouse_move(rect_center(initial.list_rect)), 20, &metrics);
    for step in 0..5 {
        let wheel = InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: -1.0,
        };
        let res = host.handle_input(&wheel, 30 + step * 10, &metrics);
        assert!(res.consumed);
        assert!(res.redraw);
    }

    let after_wheel = layout(&mut host);
    assert_eq!(after_wheel.rows.last().unwrap().index, 11);
    let draw_wheel = host.draw_list(90, &metrics);
    assert!(draw_wheel
        .texts()
        .any(|cmd| cmd.text.as_ref() == "Kết thúc đối thoại"));

    open_card_dialog(&mut host);
    for step in 0..11 {
        let down = InputEvent::KeyDown {
            code: KeyCode::ArrowDown,
            is_repeat: false,
        };
        let res = host.handle_input(&down, 100 + step * 10, &metrics);
        assert!(res.consumed);
        assert!(res.redraw);
    }

    let after_arrows = layout(&mut host);
    assert_eq!(after_arrows.rows.last().unwrap().index, 11);
    let draw_arrows = host.draw_list(220, &metrics);
    assert!(draw_arrows
        .texts()
        .any(|cmd| cmd.text.as_ref() == "Kết thúc đối thoại"));
}

#[test]
fn click_emits_select_for_scrolled_row() {
    let vfs = real_vfs();
    let metrics = FixedMetrics { per_char: 7 };
    let mut host = legacy_pak_host(&vfs);
    open_card_dialog(&mut host);

    let initial = layout(&mut host);
    let _ = host.handle_input(&mouse_move(rect_center(initial.list_rect)), 20, &metrics);
    for step in 0..5 {
        let wheel = InputEvent::MouseWheel {
            delta_x: 0.0,
            delta_y: -1.0,
        };
        let _ = host.handle_input(&wheel, 30 + step * 10, &metrics);
    }

    let scrolled = layout(&mut host);
    let row_11 = scrolled.rows.iter().find(|r| r.index == 11).unwrap();
    let click = host.handle_input(&mouse_down(rect_center(row_11.rect)), 90, &metrics);
    assert!(click.consumed);

    let outbound = host.world_session_mut().unwrap().drain_outbound_packets();
    assert_eq!(
        outbound,
        vec![ClientPacket::Notify(C2sNotifyEnvelope::Big(
            C2sNotifyBig::say_select(11, 0x0042_0007)
        ))]
    );
}

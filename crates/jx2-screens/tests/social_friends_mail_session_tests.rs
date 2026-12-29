#[allow(dead_code)]
mod economy_legacy_common;

use economy_legacy_common::{
    click_point_no_tick, click_widget, enter_legacy_economy_world, feed_world_s2c, legacy_data_dir,
    press_key, type_ascii, wait_for_c2s, LegacyEconomyHarness,
};
use jx2_app::keycodes::KeyCode as AppKeyCode;
use jx2_protocol::{
    C2sMailOperation, ClientPacket, S2cChatChannel, S2cFriendRelationGroup,
    S2cFriendRelationMember, S2cFriendRelationSync, S2cMailOperation, ServerPacket,
};
use jx2_screens::host::{LEGACY_CHAT_PANEL_HASH, LEGACY_SYS_MSG_CENTRE_HASH};
use jx2_social::FriendActionRequest;
use jx2_ui::render::FontMetrics;
use jx2_ui::{PointI, WidgetFlags};

const LEGACY_CHAT_CENTRE_HASH: u32 = 0x701d_2957;
const LEGACY_POST_OFFICE_FRAME_HASH: u32 = 0xde6a_8fb0;

fn find_unoccluded_point(h: &LegacyEconomyHarness, hash: u32, name: &str) -> (i32, i32) {
    let screens = h.host.shell().screens();
    let idx = screens
        .iter()
        .rposition(|s| s.hash == hash)
        .unwrap_or_else(|| panic!("screen 0x{hash:08x} not open"));
    let screen = &screens[idx];
    let widget_id = screen
        .tree
        .find(name)
        .unwrap_or_else(|| panic!("widget {name} missing on 0x{hash:08x}"));
    let rect = screen.tree.widget(widget_id).unwrap().absolute;
    let mut candidates = vec![rect.center()];
    for dy in [4, rect.height / 4, rect.height / 2] {
        for dx in [4, rect.width / 4, rect.width / 2, (3 * rect.width) / 4] {
            candidates.push(PointI::new(rect.x + dx, rect.y + dy));
        }
    }
    for pt in candidates {
        if pt.x < rect.x || pt.x >= rect.right() || pt.y < rect.y || pt.y >= rect.bottom() {
            continue;
        }
        let hits_own = screen.tree.hit_test(pt) == Some(widget_id);
        let unoccluded_above = screens[idx + 1..]
            .iter()
            .all(|above| above.tree.hit_test(pt).is_none());
        if hits_own && unoccluded_above {
            return (pt.x, pt.y);
        }
    }
    panic!("no unoccluded point found for {name} on 0x{hash:08x} (rect={rect:?})");
}

fn click_unoccluded(h: &mut LegacyEconomyHarness, hash: u32, name: &str) {
    let metrics = FontMetrics::new(&h.fonts);
    let (x, y) = find_unoccluded_point(h, hash, name);
    click_point_no_tick(&mut h.host, x, y, &mut h.now_ms, &metrics);
    h.now_ms += 16;
    h.host.tick(h.now_ms);
}

fn member_list_items(h: &LegacyEconomyHarness) -> Vec<String> {
    let screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_CHAT_CENTRE_HASH)
        .expect("friends screen open");
    let list_id = screen.tree.find("MemberList").expect("MemberList widget");
    screen
        .tree
        .list_model(list_id)
        .expect("MemberList model")
        .items
        .clone()
}

fn msg_icon_7_hidden(h: &LegacyEconomyHarness) -> bool {
    let screen = h
        .host
        .shell()
        .screens()
        .iter()
        .find(|s| s.hash == LEGACY_SYS_MSG_CENTRE_HASH)
        .expect("sys msg centre HUD open");
    let id = screen.tree.find("MsgIcon_7").expect("MsgIcon_7 widget");
    screen
        .tree
        .widget(id)
        .unwrap()
        .flags
        .contains(WidgetFlags::HIDDEN)
}

#[test]
fn friends_btn_haoyou_s2c_0x3e_sync_and_blacklist_filters_chat() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping friends session test: legacy data dir missing");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    click_widget(
        &mut h.host,
        LEGACY_CHAT_PANEL_HASH,
        "BtnHaoYou",
        &mut h.now_ms,
        &metrics,
    );
    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_CHAT_CENTRE_HASH),
        "BtnHaoYou must open 0x701d_2957"
    );
    let sync_c2s = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        matches!(pkt, ClientPacket::FriendRelation(_))
    });
    assert!(
        sync_c2s.is_some(),
        "expected C2S 0x72 FriendRelation after opening friends"
    );

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::FriendRelationSync(Box::new(S2cFriendRelationSync::Snapshot {
            header_byte: 0,
            groups: vec![S2cFriendRelationGroup {
                group: "Hảo hữu".to_owned(),
                members: vec![S2cFriendRelationMember {
                    online: true,
                    name: "KiemKhach".to_owned(),
                    friendliness: 55,
                }],
            }],
        })),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(
        member_list_items(&h)
            .iter()
            .any(|row| row == "KiemKhach [Online] (+55)"),
        "MemberList must show synced friend: {:?}",
        member_list_items(&h)
    );

    h.host
        .world_session_mut()
        .unwrap()
        .prepare_friend_action(&FriendActionRequest::AddBlackList {
            name: "KiemKhach".into(),
        })
        .expect("add blacklist");
    click_unoccluded(&mut h, LEGACY_CHAT_CENTRE_HASH, "BtnReject");
    assert!(
        member_list_items(&h)
            .iter()
            .any(|row| row.contains("KiemKhach [Blocked]")),
        "MemberList must show blacklisted friend: {:?}",
        member_list_items(&h)
    );

    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let before = h.host.world_session().unwrap().chat_view().messages.len();
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::Whisper {
            sender: "KiemKhach".to_owned(),
            message: "blocked whisper".to_owned(),
        }),
    );
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "KiemKhach".to_owned(),
            channel_id: 2,
            message: "blocked channel message".to_owned(),
        }),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    let after = h.host.world_session().unwrap().chat_view().messages.len();
    assert_eq!(after, before, "blacklisted sender chat must be filtered");
}

#[test]
fn mail_open_mailbox_s2c_0xa6_badge_and_c2s_0x69_ops() {
    let Some(data_dir) = legacy_data_dir() else {
        eprintln!("Skipping mail session test: legacy data dir missing");
        return;
    };
    let mut h = enter_legacy_economy_world(&data_dir);
    let metrics = FontMetrics::new(&h.fonts);

    assert!(msg_icon_7_hidden(&h));
    feed_world_s2c(
        &mut h.host,
        &ServerPacket::MailOperation(Box::new(S2cMailOperation::NewMailAnnounce {
            sender: "BangChu".into(),
        })),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(
        !msg_icon_7_hidden(&h),
        "NewMailAnnounce must unhide MsgIcon_7 on SysMsgCentre"
    );

    h.host
        .apply_shortcut_ini(
            "[ScriptAuto]\nVersion=5\n0=AddCommand(\"M\", \"\", \"Open([[MailBox]])\")\n",
        )
        .expect("shortcut ini");
    press_key(&mut h.host, AppKeyCode::KeyM, &mut h.now_ms, &metrics);

    assert!(
        h.host
            .shell()
            .screens()
            .iter()
            .any(|s| s.hash == LEGACY_POST_OFFICE_FRAME_HASH),
        "Open([[MailBox]]) shortcut must open 0xde6a_8fb0"
    );
    let list_req = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        matches!(
            pkt,
            ClientPacket::MailOperation(op)
                if matches!(op.as_ref(), C2sMailOperation::Action { sub_cmd: 4, .. })
        )
    });
    assert!(list_req.is_some(), "expected C2S 0x69 sub 4 RequestList");

    click_widget(
        &mut h.host,
        LEGACY_POST_OFFICE_FRAME_HASH,
        "btnPage_1",
        &mut h.now_ms,
        &metrics,
    );
    for (field, text) in [
        ("Mail/editName", "KiemKhach"),
        ("Mail/editTitle", "Hi"),
        ("Mail/editContent", "Body"),
    ] {
        click_widget(
            &mut h.host,
            LEGACY_POST_OFFICE_FRAME_HASH,
            field,
            &mut h.now_ms,
            &metrics,
        );
        type_ascii(&mut h.host, text, &mut h.now_ms, &metrics);
    }

    let metrics = FontMetrics::new(&h.fonts);
    let (bx, by) = find_unoccluded_point(&h, LEGACY_POST_OFFICE_FRAME_HASH, "OutBox/btnSend");
    click_point_no_tick(&mut h.host, bx, by, &mut h.now_ms, &metrics);
    h.now_ms += 16;
    h.host.tick(h.now_ms);

    let send_c2s = wait_for_c2s(&mut h.host, &h.c2s_rx, &mut h.now_ms, |pkt| {
        matches!(
            pkt,
            ClientPacket::MailOperation(op)
                if matches!(op.as_ref(), C2sMailOperation::SendRaw { data } if !data.is_empty())
        )
    });
    assert!(
        send_c2s.is_some(),
        "expected C2S 0x69 SendRaw on OutBox/btnSend"
    );

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::MailOperation(Box::new(S2cMailOperation::SendResult {
            recipient: "KiemKhach".to_owned(),
            result: 0,
            mail_guid_lo: 0x2a,
            mail_guid_hi: 2,
        })),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert_eq!(
        h.host.world_session().unwrap().mail_view().outbox.len(),
        1,
        "SendResult result=0 must add Outbox entry"
    );

    feed_world_s2c(
        &mut h.host,
        &ServerPacket::MailOperation(Box::new(S2cMailOperation::DeleteMailResult {
            info: "ok".to_owned(),
            result: 0,
            mail_guid_lo: 0x2a,
            mail_guid_hi: 2,
        })),
    );
    h.now_ms += 16;
    h.host.tick(h.now_ms);
    assert!(
        h.host
            .world_session()
            .unwrap()
            .mail_view()
            .outbox
            .is_empty(),
        "DeleteMailResult result=0 must remove Outbox entry"
    );
    assert!(
        msg_icon_7_hidden(&h),
        "MsgIcon_7 must be hidden once mail state clears"
    );
}

use jx2_protocol::{
    validate_c2s_frame, C2sMailOperation, C2sNewTongHandler, C2sPkCommand, C2sViewEquip,
    ClientPacket, ProtocolDispatcher, S2cChatChannel, S2cFriendRelationGroup,
    S2cFriendRelationMember, S2cFriendRelationSync, S2cMailOperation, ServerPacket,
};
use jx2_social::{
    build_add_friend_relation_packet, build_extended_player_social_packet,
    build_friend_group_batch_packet, build_friend_sync_request_packet,
    extended_player_social_actions, party_action_for_target, ChatChannelKind, ChatSendError,
    ChatSendRequest, ChatStore, ExtendedPlayerSocialAction, FriendActionError, FriendActionRequest,
    FriendListStore, MailActionError, MailActionRequest, MailAttachmentItemView, MailBoxKind,
    MailStore, PartyActionRequest, PartyRoleState, RelationKind, S2cDeleteMailResult, S2cMailBody,
    S2cMailEvent, S2cMailList, S2cMailListEntry, S2cMailSendResult, S2cNewMailAnnounce,
    S2cTakeOutAttachmentResult, LABEL_ADD_FRIEND, LABEL_BLACKLIST, LABEL_CANCEL, LABEL_COPY_NAME,
    LABEL_DUEL, LABEL_FOLLOW, LABEL_GUILD_INVITE, LABEL_INSPECT_STALL, LABEL_PARTY, LABEL_TRADE,
    LABEL_VIEW_EQUIP, LABEL_WHISPER,
};

#[test]
fn blacklist_filters_both_whisper_and_channel_message() {
    let mut friends = FriendListStore::new();
    assert_eq!(friends.add_blacklist("Spammer"), Ok(true));
    let mut chat = ChatStore::new();
    assert!(chat.apply_chat_channel_with_blacklist(
        &S2cChatChannel::NotifyChannelId {
            channel_name: "Cận".to_owned(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        },
        &friends,
    ));

    for (sender, delivered) in [("Spammer", false), ("Ally", true)] {
        let whisper = S2cChatChannel::Whisper {
            sender: sender.to_owned(),
            message: "whisper".to_owned(),
        };
        let channel = S2cChatChannel::ChannelMessage {
            sender: sender.to_owned(),
            channel_id: 1,
            message: "channel".to_owned(),
        };
        assert_eq!(
            chat.apply_chat_channel_with_blacklist(&whisper, &friends),
            delivered
        );
        assert_eq!(
            chat.apply_chat_channel_with_blacklist(&channel, &friends),
            delivered
        );
        assert_eq!(chat.view().messages.len(), if delivered { 2 } else { 0 });
    }
}

#[test]
fn blacklist_ini_roundtrip_preserves_vietnamese_and_deduplicates() {
    let mut friends = FriendListStore::new();
    assert_eq!(friends.add_blacklist("Trần Hạo"), Ok(true));
    assert_eq!(friends.add_blacklist("Spammer"), Ok(true));
    let bytes = friends.serialize_blacklist_ini();

    let mut restored = FriendListStore::new();
    restored.load_blacklist_ini(&bytes);
    assert_eq!(restored.blacklist(), ["Trần Hạo", "Spammer"]);
    assert_eq!(restored.serialize_blacklist_ini(), bytes);

    let mut duplicate_entries = bytes;
    duplicate_entries.extend_from_slice(b"1=sPaMmEr\r\n3=SPAMMER\r\n[Other]\r\n4=Ally\r\n");
    assert_eq!(restored.add_blacklist("Stale"), Ok(true));
    restored.load_blacklist_ini(&duplicate_entries);
    assert_eq!(restored.blacklist(), ["Trần Hạo", "Spammer"]);
}

#[test]
fn friend_store_consumes_all_s2c_0x3e_subcommands_and_blacklists_whispers() {
    let mut store = FriendListStore::new();
    store.set_local_player_name(Some("ThanhLong".to_owned()));

    // sub 0x04: Snapshot
    store.apply_friend_relation_sync(&S2cFriendRelationSync::Snapshot {
        header_byte: 0,
        groups: vec![
            S2cFriendRelationGroup {
                group: "Hảo hữu\nNhóm 1".to_owned(),
                members: vec![
                    S2cFriendRelationMember {
                        online: false,
                        name: "BanA".to_owned(),
                        friendliness: 12,
                    },
                    S2cFriendRelationMember {
                        online: false,
                        name: "BanB".to_owned(),
                        friendliness: 34,
                    },
                ],
            },
            S2cFriendRelationGroup {
                group: "Phối ngẫu".to_owned(),
                members: vec![S2cFriendRelationMember {
                    online: true,
                    name: "VoHien".to_owned(),
                    friendliness: 999,
                }],
            },
        ],
    });
    assert!(store.has_sync());
    assert_eq!(store.friends().len(), 2);
    assert_eq!(store.spouse().map(|m| m.name.as_str()), Some("VoHien"));
    assert_eq!(store.online_count(), 1);

    // sub 0x01: Online
    store.apply_friend_relation_sync(&S2cFriendRelationSync::Online {
        state: 1,
        reserved: 0,
        name: "BanA".to_owned(),
    });
    assert_eq!(store.online_count(), 2);

    // sub 0x00: Offline
    store.apply_friend_relation_sync(&S2cFriendRelationSync::Offline {
        header_byte: 0,
        reserved: 0,
        name: "BanA".to_owned(),
    });
    assert_eq!(store.online_count(), 1);

    // sub 0x0a: BatchOnline
    store.apply_friend_relation_sync(&S2cFriendRelationSync::BatchOnline {
        state: 1,
        names: vec!["BanA".to_owned(), "BanB".to_owned()],
    });
    assert_eq!(store.online_count(), 3);

    // sub 0x09: SingleRelation (Enemy + Family + removal rel_type=0)
    store.apply_friend_relation_sync(&S2cFriendRelationSync::SingleRelation {
        rel_type: S2cFriendRelationSync::REL_ENEMY,
        state: 1,
        reserved_0b: 0,
        name: "KeThu".to_owned(),
    });
    store.apply_friend_relation_sync(&S2cFriendRelationSync::SingleRelation {
        rel_type: S2cFriendRelationSync::REL_FAMILY,
        state: 1,
        reserved_0b: 0,
        name: "KetNghia".to_owned(),
    });
    assert_eq!(store.enemies().len(), 1);
    assert_eq!(store.family_members().len(), 1);

    // sub 0x0c: Delete
    store.apply_friend_relation_sync(&S2cFriendRelationSync::Delete {
        group_name: "Hảo hữu".to_owned(),
        names: vec!["BanB".to_owned()],
    });
    assert_eq!(store.friends().len(), 1);

    // sub 0x09 rel_type == 0 removes target across groups
    store.apply_friend_relation_sync(&S2cFriendRelationSync::SingleRelation {
        rel_type: 0,
        state: 0,
        reserved_0b: 0,
        name: "KetNghia".to_owned(),
    });
    assert!(store.family_members().is_empty());

    // Client-local blacklist (no C2S packet) + ChatStore whisper suppression
    assert_eq!(
        store.prepare_action(&FriendActionRequest::AddBlackList {
            name: "Spammer".to_owned(),
        }),
        Ok(None)
    );
    assert_eq!(
        store.prepare_action(&FriendActionRequest::AddBlackList {
            name: "ThanhLong".to_owned(),
        }),
        Err(FriendActionError::SelfTarget)
    );

    let mut chat = ChatStore::new();
    let blocked = chat.apply_chat_channel_with_blacklist(
        &S2cChatChannel::Whisper {
            sender: "Spammer".to_owned(),
            message: "buy gold".to_owned(),
        },
        &store,
    );
    assert!(!blocked);
    let allowed = chat.apply_chat_channel_with_blacklist(
        &S2cChatChannel::Whisper {
            sender: "BanA".to_owned(),
            message: "di boss khong".to_owned(),
        },
        &store,
    );
    assert!(allowed);
    assert_eq!(chat.view().messages.len(), 1);
}

#[test]
fn c2s_0x72_friend_builders_match_exact_wire_layouts() {
    let mut dispatcher = ProtocolDispatcher::new();

    // sub 0x03: 8 B exact
    let sync_pkt = build_friend_sync_request_packet();
    assert!(matches!(sync_pkt, ClientPacket::FriendRelation(_)));
    let sync_wire = dispatcher.encode_c2s(&sync_pkt).expect("encode 0x72/0x03");
    assert_eq!(
        sync_wire.as_ref(),
        &[0x72, 0x07, 0x00, 0x00, 0x00, 0x03, 0xff, 0x01]
    );
    assert_eq!(validate_c2s_frame(&sync_wire).unwrap(), 8);

    // sub 0x08: add single relation
    let add_pkt = build_add_friend_relation_packet(RelationKind::Enemy, "KiemKhach")
        .expect("build 0x72/0x08");
    let add_wire = dispatcher.encode_c2s(&add_pkt).expect("encode 0x72/0x08");
    let expected_name = b"KiemKhach";
    let expected_wlen = (11 + expected_name.len()) as u32;
    assert_eq!(add_wire[0], 0x72);
    assert_eq!(&add_wire[1..5], &expected_wlen.to_le_bytes());
    assert_eq!(add_wire[5], 0x08);
    assert_eq!(&add_wire[6..10], &4u32.to_le_bytes());
    assert_eq!(add_wire[10], expected_name.len() as u8);
    assert_eq!(&add_wire[11..11 + expected_name.len()], expected_name);
    assert_eq!(add_wire[11 + expected_name.len()], 0x00);
    assert_eq!(validate_c2s_frame(&add_wire).unwrap(), add_wire.len());

    // sub 0x02: group/member batch
    let batch_pkt =
        build_friend_group_batch_packet("Hảo hữu\nNhóm 1", &["BanA".to_owned(), "BanB".to_owned()])
            .expect("build 0x72/0x02");
    let batch_wire = dispatcher.encode_c2s(&batch_pkt).expect("encode 0x72/0x02");
    assert_eq!(batch_wire[0], 0x72);
    let w_len = u32::from_le_bytes(batch_wire[1..5].try_into().unwrap()) as usize;
    assert_eq!(w_len + 1, batch_wire.len());
    assert_eq!(batch_wire[5], 0x02);
    assert_eq!(batch_wire[6], 0x01);
    assert_eq!(*batch_wire.last().unwrap(), 0x00);
    assert_eq!(validate_c2s_frame(&batch_wire).unwrap(), batch_wire.len());
}

#[test]
fn mail_store_handles_all_s2c_0xa6_subcommands_and_roundtrips_c2s_0x69() {
    let mut store = MailStore::new();
    let mut dispatcher = ProtocolDispatcher::new();
    let guid = MailStore::parts_to_guid(0x1122_3344, 0x5566_7788);

    // C2S sub 4: RequestMailList
    let list_pkt = store
        .prepare_client_packet(&MailActionRequest::RequestList { last_guid: guid }, "Hero")
        .expect("request list");
    let list_bytes = dispatcher.encode_c2s(&list_pkt).expect("encode sub 4");
    assert_eq!(
        dispatcher.decode_c2s(&list_bytes).expect("decode sub 4"),
        ClientPacket::MailOperation(Box::new(C2sMailOperation::Action {
            sub_cmd: 4,
            target_name: "Hero".to_owned(),
            param1: 0x1122_3344,
            param2: 0x5566_7788,
        }))
    );

    // S2C sub 5: NewMailAnnounce
    store.apply_mail_event(&S2cMailEvent::NewMailAnnounce(S2cNewMailAnnounce {
        sender: "BangChu".to_owned(),
    }));
    assert!(store.view().new_mail_announced);

    // S2C sub 3: MailList
    store.apply_mail_event(&S2cMailEvent::MailList(S2cMailList {
        replace_mailbox: Some(MailBoxKind::Inbox),
        entries: vec![S2cMailListEntry {
            guid,
            mailbox: MailBoxKind::Inbox,
            sender: "BangChu".to_owned(),
            recipient: "Hero".to_owned(),
            title: "Reward".to_owned(),
            read: false,
            has_attachment: true,
            attachment_taken: false,
            silver_copper: 1000,
            left_seconds: 86400,
            mail_type: 1,
        }],
    }));
    assert_eq!(store.unread_count(), 1);

    // C2S sub 6: RequestOneMail
    let read_pkt = store
        .prepare_client_packet(&MailActionRequest::ReadMail { guid }, "Hero")
        .expect("read mail");
    let read_bytes = dispatcher.encode_c2s(&read_pkt).expect("encode sub 6");
    assert_eq!(
        dispatcher.decode_c2s(&read_bytes).expect("decode sub 6"),
        ClientPacket::MailOperation(Box::new(C2sMailOperation::Action {
            sub_cmd: 6,
            target_name: "Hero".to_owned(),
            param1: 0x1122_3344,
            param2: 0x5566_7788,
        }))
    );

    // S2C sub 2: MailBody
    store.apply_mail_event(&S2cMailEvent::MailBody(S2cMailBody {
        guid,
        sender: "BangChu".to_owned(),
        recipient: "Hero".to_owned(),
        title: "Reward".to_owned(),
        content: "Well done".to_owned(),
        silver_copper: 1000,
        attachment_taken: false,
        attachments: vec![MailAttachmentItemView {
            item_name: "LinhThach".to_owned(),
            item_genre: 2,
            item_detail: 1,
            item_particular: 5,
            count: 3,
        }],
        cost_copper: 0,
    }));
    assert_eq!(store.unread_count(), 0);
    assert!(!store.view().new_mail_announced);
    assert_eq!(
        store.body(guid).map(|b| b.content.as_str()),
        Some("Well done")
    );

    // C2S sub 7: TakeOutAttachment + S2C sub 8: TakeOutAttachmentResult
    let take_pkt = store
        .prepare_client_packet(&MailActionRequest::TakeOutAttachment { guid }, "Hero")
        .expect("take attachment");
    let take_bytes = dispatcher.encode_c2s(&take_pkt).expect("encode sub 7");
    assert_eq!(
        dispatcher.decode_c2s(&take_bytes).expect("decode sub 7"),
        ClientPacket::MailOperation(Box::new(C2sMailOperation::Action {
            sub_cmd: 7,
            target_name: "Hero".to_owned(),
            param1: 0x1122_3344,
            param2: 0x5566_7788,
        }))
    );
    store.apply_mail_event(&S2cMailEvent::TakeOutAttachmentResult(
        S2cTakeOutAttachmentResult {
            item_or_sender: "LinhThach".to_owned(),
            result: 0,
            mail_guid_lo: 0x1122_3344,
            mail_guid_hi: 0x5566_7788,
        },
    ));
    assert!(store.body(guid).unwrap().attachment_taken);
    assert_eq!(
        store.prepare_client_packet(&MailActionRequest::TakeOutAttachment { guid }, "Hero"),
        Err(MailActionError::AttachmentAlreadyTaken)
    );

    // C2S sub 9: DeleteOneMail + S2C sub 10: DeleteMailResult
    let del_pkt = store
        .prepare_client_packet(&MailActionRequest::DeleteMail { guid }, "Hero")
        .expect("delete mail");
    let del_bytes = dispatcher.encode_c2s(&del_pkt).expect("encode sub 9");
    assert_eq!(
        dispatcher.decode_c2s(&del_bytes).expect("decode sub 9"),
        ClientPacket::MailOperation(Box::new(C2sMailOperation::Action {
            sub_cmd: 9,
            target_name: "Hero".to_owned(),
            param1: 0x1122_3344,
            param2: 0x5566_7788,
        }))
    );
    store.apply_mail_event(&S2cMailEvent::DeleteMailResult(S2cDeleteMailResult {
        info: "deleted".to_owned(),
        result: 0,
        mail_guid_lo: 0x1122_3344,
        mail_guid_hi: 0x5566_7788,
    }));
    assert!(store.view().inbox.is_empty());

    // C2S sub 0: SendMail + S2C sub 1: SendMailResult
    let send_pkt = store
        .prepare_client_packet(
            &MailActionRequest::SendMail {
                recipient: "VoHien".to_owned(),
                title: "Greeting".to_owned(),
                content: "See you tonight".to_owned(),
                copper: 250,
            },
            "Hero",
        )
        .expect("send mail");
    let send_bytes = dispatcher.encode_c2s(&send_pkt).expect("encode sub 0");
    assert_eq!(validate_c2s_frame(&send_bytes).unwrap(), send_bytes.len());
    let decoded_send = dispatcher.decode_c2s(&send_bytes).expect("decode sub 0");
    match decoded_send {
        ClientPacket::MailOperation(ref op) => match op.as_ref() {
            C2sMailOperation::SendRaw { data } => {
                let declared_size = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
                assert_eq!(declared_size, data.len());
                assert_eq!(data.len(), 4 + 32 + 64 + 8 + 2 + b"See you tonight".len());
                assert_eq!(&data[4..10], b"VoHien");
                assert_eq!(&data[36..44], b"Greeting");
                assert_eq!(&data[100..108], &250u64.to_le_bytes());
                assert_eq!(
                    u16::from_le_bytes(data[108..110].try_into().unwrap()) as usize,
                    b"See you tonight".len()
                );
                assert_eq!(&data[110..], b"See you tonight");
            }
            other => panic!("expected SendRaw, got {other:?}"),
        },
        other => panic!("expected MailOperation, got {other:?}"),
    }
    store.apply_mail_event(&S2cMailEvent::SendMailResult(S2cMailSendResult {
        recipient: "VoHien".to_owned(),
        result: 0,
        mail_guid_lo: 7,
        mail_guid_hi: 0,
    }));
    assert_eq!(store.view().outbox.len(), 1);

    let chat = ChatStore::new();
    let friends = FriendListStore::new();
    let summary = chat.social_summary(&friends, &store);
    assert_eq!(summary.outbox_count, 1);
    assert_eq!(summary.unread_mails, 0);
}

#[test]
fn s2c_0xa6_wire_converts_into_mail_store_events() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut store = MailStore::new();
    let guid_lo = 0x1122_3344;
    let guid_hi = 0x5566_7788;
    let guid = MailStore::parts_to_guid(guid_lo, guid_hi);

    let seed_list = S2cMailList {
        replace_mailbox: Some(MailBoxKind::Inbox),
        entries: vec![S2cMailListEntry {
            guid,
            mailbox: MailBoxKind::Inbox,
            sender: "BangChu".to_owned(),
            recipient: "Hero".to_owned(),
            title: "Reward".to_owned(),
            read: false,
            has_attachment: true,
            attachment_taken: false,
            silver_copper: 1000,
            left_seconds: 3600,
            mail_type: 1,
        }],
    };
    store.apply_mail_event(&S2cMailEvent::MailList(seed_list));
    assert_eq!(store.unread_count(), 1);

    let mut decode_wire = |op: S2cMailOperation| -> S2cMailOperation {
        let encoded = dispatcher
            .encode_s2c(&ServerPacket::MailOperation(Box::new(op)))
            .expect("encode S2C 0xa6");
        match dispatcher.decode_s2c(&encoded).expect("decode S2C 0xa6") {
            ServerPacket::MailOperation(decoded) => *decoded,
            other => panic!("expected MailOperation, got {other:?}"),
        }
    };

    let announce = decode_wire(S2cMailOperation::NewMailAnnounce {
        sender: "BangChu".to_owned(),
    });
    let announce_event = S2cMailEvent::from_wire(&announce).expect("sub 5 converts");
    store.apply_mail_event(&announce_event);
    assert!(store.view().new_mail_announced);

    let take = decode_wire(S2cMailOperation::TakeOutAttachmentResult {
        item_or_sender: "LinhThach".to_owned(),
        result: 0,
        mail_guid_lo: guid_lo,
        mail_guid_hi: guid_hi,
    });
    let take_event = S2cMailEvent::from_wire(&take).expect("sub 8 converts");
    store.apply_mail_event(&take_event);
    let inbox_entry = &store.view().inbox[0];
    assert!(inbox_entry.attachment_taken);
    assert_eq!(inbox_entry.silver_copper, 0);

    let send = decode_wire(S2cMailOperation::SendResult {
        recipient: "VoHien".to_owned(),
        result: 0,
        mail_guid_lo: 77,
        mail_guid_hi: 1,
    });
    let send_event = S2cMailEvent::from_wire(&send).expect("sub 1 converts");
    store.apply_mail_event(&send_event);
    assert_eq!(store.view().outbox.len(), 1);
    assert_eq!(store.view().outbox[0].recipient, "VoHien");

    assert_eq!(
        S2cMailEvent::from_wire(&S2cMailOperation::NoOp {
            sub_cmd: 4,
            payload: vec![1, 2, 3],
        }),
        None
    );
    assert_eq!(
        S2cMailEvent::from_wire(&S2cMailOperation::MailBodyRaw {
            payload: vec![1, 0, 0, 0],
        }),
        None
    );
    assert_eq!(
        S2cMailEvent::from_wire(&S2cMailOperation::MailListRaw {
            payload: vec![1, 0, 0, 0, 0],
        }),
        None
    );

    let delete = decode_wire(S2cMailOperation::DeleteMailResult {
        info: "ok".to_owned(),
        result: 0,
        mail_guid_lo: guid_lo,
        mail_guid_hi: guid_hi,
    });
    let delete_event = S2cMailEvent::from_wire(&delete).expect("sub 10 converts");
    store.apply_mail_event(&delete_event);
    assert!(store.view().inbox.is_empty());
    assert_eq!(store.unread_count(), 0);
    assert!(!store.view().new_mail_announced);
}

#[test]
fn mail_delete_clears_new_mail_announced_when_last_unread_is_deleted() {
    let mut store = MailStore::new();
    let guid = MailStore::parts_to_guid(99, 1);
    store.apply_mail_event(&S2cMailEvent::NewMailAnnounce(S2cNewMailAnnounce {
        sender: "BangChu".to_owned(),
    }));
    store.apply_mail_event(&S2cMailEvent::MailList(S2cMailList {
        replace_mailbox: Some(MailBoxKind::Inbox),
        entries: vec![S2cMailListEntry {
            guid,
            mailbox: MailBoxKind::Inbox,
            sender: "BangChu".to_owned(),
            recipient: "Hero".to_owned(),
            title: "Unread".to_owned(),
            read: false,
            has_attachment: false,
            attachment_taken: true,
            silver_copper: 0,
            left_seconds: 120,
            mail_type: 1,
        }],
    }));
    assert!(store.view().new_mail_announced);
    assert_eq!(store.unread_count(), 1);

    store.apply_mail_event(&S2cMailEvent::DeleteMailResult(S2cDeleteMailResult {
        info: "ok".to_owned(),
        result: 0,
        mail_guid_lo: 99,
        mail_guid_hi: 1,
    }));
    assert_eq!(store.unread_count(), 0);
    assert!(!store.view().new_mail_announced);
}

#[test]
fn extended_player_context_menu_covers_all_11_actions_and_respects_party_role() {
    let target_dw_id = 777;
    let target_name = "KiemKhach";

    let leader_party = party_action_for_target(PartyRoleState::Leader, target_dw_id);
    assert_eq!(
        leader_party,
        Some(PartyActionRequest::InvitePlayer { target_dw_id })
    );
    let leader_actions =
        extended_player_social_actions(target_dw_id, target_name, leader_party, false);
    assert_eq!(
        leader_actions,
        vec![
            (
                LABEL_WHISPER,
                ExtendedPlayerSocialAction::Whisper(target_name.into())
            ),
            (
                LABEL_PARTY,
                ExtendedPlayerSocialAction::InviteParty(PartyActionRequest::InvitePlayer {
                    target_dw_id,
                }),
            ),
            (LABEL_TRADE, ExtendedPlayerSocialAction::Trade(target_dw_id)),
            (
                LABEL_FOLLOW,
                ExtendedPlayerSocialAction::Follow(target_dw_id)
            ),
            (
                LABEL_ADD_FRIEND,
                ExtendedPlayerSocialAction::AddFriend(target_name.into())
            ),
            (
                LABEL_VIEW_EQUIP,
                ExtendedPlayerSocialAction::ViewEquip(target_dw_id)
            ),
            (
                LABEL_GUILD_INVITE,
                ExtendedPlayerSocialAction::GuildInvite(target_dw_id)
            ),
            (LABEL_DUEL, ExtendedPlayerSocialAction::Duel(target_dw_id)),
            (
                LABEL_BLACKLIST,
                ExtendedPlayerSocialAction::Blacklist(target_name.into())
            ),
            (
                LABEL_COPY_NAME,
                ExtendedPlayerSocialAction::CopyName(target_name.into())
            ),
            (LABEL_CANCEL, ExtendedPlayerSocialAction::Cancel),
        ]
    );
    assert_eq!(leader_actions.len(), 11);

    for (label, action) in &leader_actions {
        assert_eq!(action.label(), *label);
        let pkt = build_extended_player_social_packet(action).expect("valid action packet");
        match action {
            ExtendedPlayerSocialAction::AddFriend(_) => {
                assert!(matches!(pkt, Some(ClientPacket::FriendRelation(_))));
            }
            ExtendedPlayerSocialAction::ViewEquip(id) => {
                assert_eq!(
                    pkt,
                    Some(ClientPacket::ViewEquip(C2sViewEquip { target_npc_id: *id }))
                );
            }
            ExtendedPlayerSocialAction::GuildInvite(id) => {
                assert_eq!(
                    pkt,
                    Some(ClientPacket::NewTongHandler(
                        C2sNewTongHandler::ApplyAddTong { param: *id }
                    ))
                );
            }
            ExtendedPlayerSocialAction::Duel(id) => {
                assert_eq!(
                    pkt,
                    Some(ClientPacket::Pk(C2sPkCommand::apply_enmity(
                        *id as i32, true
                    )))
                );
            }
            ExtendedPlayerSocialAction::Whisper(_)
            | ExtendedPlayerSocialAction::InviteParty(_)
            | ExtendedPlayerSocialAction::Trade(_)
            | ExtendedPlayerSocialAction::Follow(_)
            | ExtendedPlayerSocialAction::Blacklist(_)
            | ExtendedPlayerSocialAction::CopyName(_)
            | ExtendedPlayerSocialAction::Cancel
            | ExtendedPlayerSocialAction::InspectStall(_) => {
                assert_eq!(pkt, None);
            }
        }
    }

    // Closed role yields ApplyJoin; Member and Unavailable omit InviteParty entirely.
    let closed_party = party_action_for_target(PartyRoleState::Closed, target_dw_id);
    assert_eq!(
        closed_party,
        Some(PartyActionRequest::ApplyJoin {
            leader_dw_id: target_dw_id,
        })
    );
    for role in [PartyRoleState::Member, PartyRoleState::Unavailable] {
        let none_party = party_action_for_target(role, target_dw_id);
        assert_eq!(none_party, None);
        let actions = extended_player_social_actions(target_dw_id, target_name, none_party, true);
        assert!(!actions.iter().any(|(label, act)| *label == LABEL_PARTY
            || matches!(act, ExtendedPlayerSocialAction::InviteParty(_))));
        assert!(actions
            .iter()
            .any(|(label, act)| *label == LABEL_INSPECT_STALL
                && *act == ExtendedPlayerSocialAction::InspectStall(target_dw_id)));
        assert_eq!(
            build_extended_player_social_packet(&ExtendedPlayerSocialAction::InspectStall(
                target_dw_id
            ))
            .unwrap(),
            None
        );
    }
}

#[test]
fn chat_panel_ini_overrides_send_intervals_and_readonly_threshold() {
    let mut store = ChatStore::new();
    store.apply_chat_channel(&S2cChatChannel::NotifyChannelId {
        channel_name: "Cận".to_owned(),
        channel_id: 1,
        cost: 0,
        flag: 0,
    });
    store.apply_chat_channel(&S2cChatChannel::NotifyChannelId {
        channel_name: "Thành".to_owned(),
        channel_id: 5,
        cost: 0,
        flag: 0,
    });

    let ini = jx2_data::utf8_to_tcvn3(
        "[Gần]\r\nSendMsgInterval=4500\r\n[Thành]\r\nSendMsgInterval=5000\r\n",
    );
    store.load_channel_intervals(&ini);
    assert_eq!(
        store.effective_send_interval_ms(ChatChannelKind::Nearby),
        Some(4_500)
    );
    assert_eq!(
        store.effective_send_interval_ms(ChatChannelKind::City),
        Some(5_000)
    );

    let city_req = ChatSendRequest::Channel {
        channel_id: 5,
        text: "Chao thanh".to_owned(),
    };
    assert!(store.prepare_send(&city_req, 10_000).is_ok());

    let nearby_req = ChatSendRequest::Channel {
        channel_id: 1,
        text: "Chao gan".to_owned(),
    };
    assert!(store.prepare_send(&nearby_req, 10_000).is_ok());
    assert_eq!(
        store.prepare_send(&nearby_req, 14_499),
        Err(ChatSendError::RateLimited { retry_after_ms: 1 })
    );
    assert!(store.prepare_send(&nearby_req, 14_500).is_ok());

    let readonly_ini = jx2_data::utf8_to_tcvn3("[Thành]\r\nSendMsgInterval=1000000000\r\n");
    store.load_channel_intervals(&readonly_ini);
    assert_eq!(
        store.effective_send_interval_ms(ChatChannelKind::City),
        None
    );
    assert_eq!(
        store.prepare_send(&city_req, 20_000),
        Err(ChatSendError::ChannelReadOnly)
    );
}

#[test]
fn emote_catalog_parses_all_four_shipped_table_schemas() {
    use jx2_social::EmoteCatalog;

    let emotion_tsv = b"ID\tDescName\tAniName\tFrameMan1\tFrameMan2\tFrameWoman1\tFrameWoman2\tDistance\tLevelLimit\r\n0\t\xc7\xd7\xce\xc7\t\xb0\xb2\xce\xbf\t33\t0\t0\t0\t0\t0\r\n2\t\xb0\xdd\t\xb0\xdd\t115\t91\t101\t115\t300\t10\r\n";

    let mut faces_ini =
        b"[List]\r\nCount=2\r\n; comment line\r\n// another comment\r\n[Face2]\r\nTip=".to_vec();
    faces_ini.extend(jx2_data::utf8_to_tcvn3("Cười lớn"));
    faces_ini.extend_from_slice(
        b"\r\nText=:D\r\nSpr=\\UImage\\\xca\xfd\xd7\xd6\\red\\0.spr\r\n\r\n[Face1]\r\nTip=",
    );
    faces_ini.extend(jx2_data::utf8_to_tcvn3("Cười khỉ"));
    faces_ini.extend_from_slice(
        b"\r\nText=:)\r\nSpr=\\UImage\\\xb1\xed\xc7\xe9\xb7\xfb\xb5\xc8\\01.spr\r\n",
    );

    let mut gestures_ini = b"[List]\r\nCount=2\r\n; gesture comment\r\n[Button1]\r\n$Tip=".to_vec();
    gestures_ini.extend(jx2_data::utf8_to_tcvn3("Nắm tay nhau"));
    gestures_ini.extend_from_slice(b"\r\nIndex=1\r\nSpr=\\UImage\\\xca\xfd\xd7\xd6\\red\\0.spr\r\nNeedOther=0\r\n[Button0]\r\nIndex=5\r\nNeedOther=1\r\n");
    // [Button2] omits required Index and must be skipped.
    gestures_ini.extend_from_slice(b"[Button2]\r\n$Tip=MissingIndex\r\nNeedOther=1\r\n");

    let chat_ini = jx2_data::utf8_to_tcvn3(
        "[Main]\r\nMyNameColor=255,255,255\r\nTargetColor=0,255,255\r\n; comment in chat actions\r\n[Menu]\r\nCount=1\r\n0_Name=Cười khỉ\r\n0_String=$N nhìn $n cười sảng khoái\r\n0_StringOnlyMe=$N cười như một người điên\r\n0_Command=smile\r\n[Phrase]\r\nCount=2\r\n// comment\r\n1_Name=Tạm biệt!\r\n1_String=$N vẫy tay\r\n1_Command=bye\r\n0_Name=Ha Ha\r\n0_String=$N nhìn $n cười ha ha\r\n0_StringOnlyMe=$N cười hi hi\r\n0_Command=haha\r\n",
    );
    let catalog = EmoteCatalog::from_table_bytes(
        Some(emotion_tsv),
        Some(&faces_ini),
        Some(&gestures_ini),
        Some(&chat_ini),
    );

    assert_eq!(catalog.emotion_actions.len(), 2);
    let e0 = catalog.emotion_action(0).expect("emotion id 0");
    assert_eq!(e0.desc_name, "亲吻");
    assert_eq!(e0.ani_name, "安慰");
    assert_eq!(e0.frame_man1, 33);
    assert_eq!(e0.distance, 0);

    let e2 = catalog.emotion_action(2).expect("emotion id 2");
    assert_eq!(e2.desc_name, "拜");
    assert_eq!(e2.ani_name, "拜");
    assert_eq!(e2.frame_man1, 115);
    assert_eq!(e2.frame_man2, 91);
    assert_eq!(e2.frame_woman1, 101);
    assert_eq!(e2.frame_woman2, 115);
    assert_eq!(e2.distance, 300);
    assert_eq!(e2.level_limit, 10);
    assert!(catalog.emotion_action(99).is_none());

    assert_eq!(catalog.faces.len(), 2);
    assert_eq!(catalog.faces[0].index, 1);
    assert_eq!(catalog.faces[0].tip, "Cười khỉ");
    assert_eq!(catalog.faces[0].text, ":)");
    assert_eq!(catalog.faces[0].spr, "\\UImage\\表情符等\\01.spr");
    assert_eq!(
        catalog.faces[0].spr_raw,
        b"\\UImage\\\xb1\xed\xc7\xe9\xb7\xfb\xb5\xc8\\01.spr"
    );
    assert_eq!(catalog.faces[1].index, 2);
    assert_eq!(catalog.faces[1].spr, "\\UImage\\数字\\red\\0.spr");
    assert_eq!(
        catalog.faces[1].spr_raw,
        b"\\UImage\\\xca\xfd\xd7\xd6\\red\\0.spr"
    );
    assert_eq!(
        catalog.face_by_text(":D").map(|f| f.tip.as_str()),
        Some("Cười lớn")
    );
    assert!(catalog.face_by_text(":missing").is_none());

    assert_eq!(catalog.gestures.len(), 2);
    assert_eq!(catalog.gestures[0].button_index, 0);
    assert_eq!(catalog.gestures[0].action_index, 5);
    assert!(catalog.gestures[0].tip.is_empty());
    assert!(catalog.gestures[0].spr.is_empty());
    assert!(catalog.gestures[0].spr_raw.is_empty());
    assert!(catalog.gestures[0].need_other);

    assert_eq!(catalog.gestures[1].button_index, 1);
    assert_eq!(catalog.gestures[1].action_index, 1);
    assert_eq!(catalog.gestures[1].tip, "Nắm tay nhau");
    assert_eq!(catalog.gestures[1].spr, "\\UImage\\数字\\red\\0.spr");
    assert_eq!(
        catalog.gestures[1].spr_raw,
        b"\\UImage\\\xca\xfd\xd7\xd6\\red\\0.spr"
    );
    assert!(!catalog.gestures[1].need_other);

    assert_eq!(catalog.my_name_color, "255,255,255");
    assert_eq!(catalog.target_color, "0,255,255");
    assert_eq!(catalog.menu_actions.len(), 1);
    assert_eq!(catalog.menu_actions[0].index, 0);
    assert_eq!(catalog.menu_actions[0].name, "Cười khỉ");
    assert_eq!(
        catalog.menu_actions[0].text_with_target,
        "$N nhìn $n cười sảng khoái"
    );
    assert_eq!(
        catalog.menu_actions[0].text_only_me,
        "$N cười như một người điên"
    );
    assert_eq!(catalog.menu_actions[0].command, "smile");

    assert_eq!(catalog.phrase_actions.len(), 2);
    assert_eq!(catalog.phrase_actions[0].index, 0);
    assert_eq!(catalog.phrase_actions[0].name, "Ha Ha");
    assert_eq!(
        catalog.phrase_actions[0].text_with_target,
        "$N nhìn $n cười ha ha"
    );
    assert_eq!(catalog.phrase_actions[0].text_only_me, "$N cười hi hi");
    assert_eq!(catalog.phrase_actions[0].command, "haha");
    assert_eq!(catalog.phrase_actions[1].index, 1);
    assert_eq!(catalog.phrase_actions[1].name, "Tạm biệt!");
    assert_eq!(catalog.phrase_actions[1].command, "bye");
}

#[test]
fn emote_catalog_handles_missing_and_malformed_tables_gracefully() {
    use jx2_social::EmoteCatalog;

    let empty = EmoteCatalog::from_table_bytes(None, None, None, None);
    assert!(empty.emotion_actions.is_empty());
    assert!(empty.faces.is_empty());
    assert!(empty.gestures.is_empty());
    assert!(empty.menu_actions.is_empty());
    assert!(empty.phrase_actions.is_empty());
    assert!(empty.my_name_color.is_empty());
    assert!(empty.target_color.is_empty());

    let bad_emotion =
        b"ID\tDescName\nnotanumber\tbad\tani\n\n7\tonly-two-cols\n9\t\xc7\xd7\xce\xc7\t\xb0\xdd\n";
    let emo = EmoteCatalog::parse_emotion_actions(bad_emotion);
    assert_eq!(emo.len(), 1);
    assert_eq!(emo[0].id, 9);
    assert_eq!(emo[0].desc_name, "亲吻");
    assert_eq!(emo[0].ani_name, "拜");
    assert_eq!(emo[0].frame_man1, 0);

    let bad_faces = b"[Face0]\nText=:zero\n[Face]\nText=:none\n[FaceX]\nText=:bad\n[Faceabc\nText=:unclosed\n[Face3]\ngarbage line without equals\nText=:three\n";
    let faces = EmoteCatalog::parse_faces(bad_faces);
    assert_eq!(faces.len(), 1);
    assert_eq!(faces[0].index, 3);
    assert_eq!(faces[0].text, ":three");

    let bad_gestures = b"[Button0]\n$Tip=NoIndex\n[ButtonX]\nIndex=1\n[Button2]\nIndex=notnum\n[Button1]\nIndex=\xff\xfe\n";
    assert!(EmoteCatalog::parse_gestures(bad_gestures).is_empty());

    let bad_chat = b"[Menu]\nabc_Name=Bad\n_Name=Empty\n=NoKey\n0_Unknown=Ignored\n[Other]\n1_Name=Ignored\n[Main]\nMyNameColor=\xff\n";
    let (my_color, target_color, menu, phrase) = EmoteCatalog::parse_chat_actions(bad_chat);
    assert!(menu.is_empty());
    assert!(phrase.is_empty());
    assert!(!my_color.is_empty());
    assert!(target_color.is_empty());
}

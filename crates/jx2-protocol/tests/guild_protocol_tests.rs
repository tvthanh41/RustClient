use jx2_protocol::{
    C2sNewTongHandler, C2sTongChatSend, ClientPacket, PacketLengthSpec, ProtocolDispatcher,
    ProtocolError, S2cNewTongHandler, S2cNpcTongSync, S2cOpcode, S2cTongBaseInfo,
    S2cTongEventEntry, S2cTongMemberEntry, ServerPacket,
};

fn build_s2c_0x62(sub_cmd: u8, body: &[u8]) -> Vec<u8> {
    let total_len = 6 + body.len();
    let w_len = (total_len - 1) as u32;
    let mut buf = Vec::with_capacity(total_len);
    buf.push(0x62);
    buf.extend_from_slice(&w_len.to_le_bytes());
    buf.push(sub_cmd);
    buf.extend_from_slice(body);
    buf
}

fn build_c2s_0x48(sub_cmd: u8, body: &[u8]) -> Vec<u8> {
    let total_len = 6 + body.len();
    let w_len = (total_len - 1) as u32;
    let mut buf = Vec::with_capacity(total_len);
    buf.push(0x48);
    buf.extend_from_slice(&w_len.to_le_bytes());
    buf.push(sub_cmd);
    buf.extend_from_slice(body);
    buf
}

fn fixed_cstr(s: &str, len: usize) -> Vec<u8> {
    let mut out = vec![0u8; len];
    let bytes = jx2_data::utf8_to_tcvn3(s);
    let copy_len = bytes.len().min(len.saturating_sub(1));
    out[..copy_len].copy_from_slice(&bytes[..copy_len]);
    out
}

#[test]
fn s2c_0x48_is_trade_money_sync_and_0x62_cap_is_8192() {
    assert_eq!(S2cOpcode::try_from(0x48), Ok(S2cOpcode::TradeMoneySync));
    assert_eq!(S2cOpcode::TradeMoneySync.name(), "S2C_TradeMoneySync");
    assert_eq!(
        S2cOpcode::TradeMoneySync.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(
        S2cOpcode::NewTongHandler.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 6,
            max_size: 8192,
        }
    );
    assert_eq!(S2cNewTongHandler::MAX_SIZE, 8192);
}

#[test]
fn s2c_0x65_npc_tong_sync_wire_roundtrip() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut raw = Vec::with_capacity(78);
    raw.push(0x65);
    raw.extend_from_slice(&0x1122_3344u32.to_le_bytes()); // npc_id
    raw.extend_from_slice(&0x0000_0005u32.to_le_bytes()); // tong_figure
    raw.extend_from_slice(&0xDEAD_BEEFu32.to_le_bytes()); // tong_name_id
    raw.push(0x03); // tong_flag
    raw.extend_from_slice(&fixed_cstr("ThienHa", 32));
    raw.extend_from_slice(&fixed_cstr("BangChu", 32));
    assert_eq!(raw.len(), 78);

    let decoded = dispatcher.decode_s2c(&raw).expect("decode 0x65");
    assert_eq!(
        decoded,
        ServerPacket::NpcTongSync(S2cNpcTongSync {
            npc_id: 0x1122_3344,
            tong_figure: 5,
            tong_name_id: 0xDEAD_BEEF,
            tong_flag: 3,
            tong_name: "ThienHa".to_string(),
            tong_title: "BangChu".to_string(),
        })
    );
    assert_eq!(dispatcher.encode_s2c(&decoded).expect("encode 0x65"), raw);
}

#[test]
fn s2c_0x62_all_14_guild_variants_and_chat_arrival_roundtrip() {
    let mut dispatcher = ProtocolDispatcher::new();

    let mut base_info_body = Vec::new();
    base_info_body.extend_from_slice(&fixed_cstr("PhongVan", 32));
    base_info_body.extend_from_slice(&fixed_cstr("PhoBang", 32));
    base_info_body.extend_from_slice(&101u32.to_le_bytes()); // +0x46 -> raw_metrics[0]
    base_info_body.extend_from_slice(&102u32.to_le_bytes()); // +0x4a -> raw_metrics[1]
    base_info_body.extend_from_slice(&103u32.to_le_bytes()); // +0x4e -> raw_metrics[2]
    base_info_body.push(0x02); // +0x52 -> tong_flag
    base_info_body.extend_from_slice(&104u32.to_le_bytes()); // +0x53 -> raw_metrics[3]
    base_info_body.extend_from_slice(&0xCAFE_BABEu32.to_le_bytes()); // +0x57 -> tong_figure
    base_info_body.extend_from_slice(&105u32.to_le_bytes()); // +0x5b -> raw_metrics[4]
    base_info_body.extend_from_slice(&106u32.to_le_bytes()); // +0x5f -> raw_metrics[5]
    base_info_body.extend_from_slice(&107u32.to_le_bytes()); // +0x63 -> raw_metrics[6]
    base_info_body.extend_from_slice(&108u32.to_le_bytes()); // +0x67 -> raw_metrics[7]

    let mut event_body = Vec::new();
    event_body.extend_from_slice(&0x5566_7788u32.to_le_bytes());
    event_body.extend_from_slice(&fixed_cstr("Bang hoi thang cap 3", 256));

    let mut chat_body = Vec::new();
    chat_body.extend_from_slice(&[0x01, 0x02, 0x03, 0x04]);
    chat_body.extend_from_slice(&fixed_cstr("TieuPhong", 32));
    chat_body.extend_from_slice(&5u16.to_le_bytes());
    chat_body.extend_from_slice(b"Hello");

    let base_info = S2cTongBaseInfo {
        tong_name: "PhongVan".to_string(),
        duty_title: "PhoBang".to_string(),
        tong_flag: 0x02,
        tong_figure: 0xCAFE_BABE,
        raw_metrics: [101, 102, 103, 104, 105, 106, 107, 108],
    };
    assert_eq!(base_info.role_slot_index(), 101);
    assert_eq!(base_info.member_right_flags(), 102);
    assert_eq!(base_info.population(), 103);
    assert_eq!(base_info.duty_rank(), 104);
    assert_eq!(base_info.manage_status_flags(), 105);
    assert_eq!(base_info.level(), 106);
    assert_eq!(base_info.cash(), 107);
    assert_eq!(base_info.personal_liveness(), 108);

    let cases = vec![
        (
            build_s2c_0x62(0x01, &[0x09, 0x34, 0x12]),
            S2cNewTongHandler::ErrorNotice {
                op_code: 0x09,
                err_code: 0x1234,
            },
        ),
        (
            build_s2c_0x62(0x0b, &fixed_cstr("KickedGuy", 32)),
            S2cNewTongHandler::KickAck {
                member_name: "KickedGuy".to_string(),
            },
        ),
        (build_s2c_0x62(0x0c, &[]), S2cNewTongHandler::LeaveAck),
        (build_s2c_0x62(0x0f, &[]), S2cNewTongHandler::KickedNotice),
        (build_s2c_0x62(0x11, &[]), S2cNewTongHandler::RemovedSilent),
        (build_s2c_0x62(0x15, &[]), S2cNewTongHandler::RuleUpdated),
        (build_s2c_0x62(0x16, &[]), S2cNewTongHandler::NoticePosted),
        (build_s2c_0x62(0x1b, &[]), S2cNewTongHandler::TongDeleted),
        (
            build_s2c_0x62(0x1c, &chat_body),
            S2cNewTongHandler::ChatArrival {
                reserved: [0x01, 0x02, 0x03, 0x04],
                sender: "TieuPhong".to_string(),
                message: "Hello".to_string(),
            },
        ),
        (
            build_s2c_0x62(0x28, &base_info_body),
            S2cNewTongHandler::BaseInfo(Box::new(base_info)),
        ),
        (
            build_s2c_0x62(0x2a, &5u32.to_le_bytes()),
            S2cNewTongHandler::LevelUp { level: 5 },
        ),
        (
            build_s2c_0x62(0x2e, &128u32.to_le_bytes()),
            S2cNewTongHandler::Population { population: 128 },
        ),
        (
            build_s2c_0x62(0x2f, &[17]),
            S2cNewTongHandler::Rank { rank: 17 },
        ),
        (
            build_s2c_0x62(0x31, &987_654u32.to_le_bytes()),
            S2cNewTongHandler::Cash { cash: 987_654 },
        ),
        (
            build_s2c_0x62(0x35, &event_body),
            S2cNewTongHandler::NewEvent {
                timestamp_or_id: 0x5566_7788,
                message: "Bang hoi thang cap 3".to_string(),
            },
        ),
    ];

    for (raw, expected) in cases {
        let pkt = ServerPacket::NewTongHandler(expected);
        let decoded = dispatcher.decode_s2c(&raw).expect("decode s2c 0x62");
        assert_eq!(decoded, pkt);
        assert_eq!(
            dispatcher.encode_s2c(&decoded).expect("encode s2c 0x62"),
            raw
        );
    }
}

#[test]
fn s2c_0x62_sub_0xfe_5210_byte_frame_is_accepted_as_unknown_sub() {
    let mut dispatcher = ProtocolDispatcher::new();
    let payload = vec![0xABu8; 5204];
    let raw = build_s2c_0x62(0xfe, &payload);
    assert_eq!(raw.len(), 5210);
    assert_eq!(u32::from_le_bytes([raw[1], raw[2], raw[3], raw[4]]), 0x1459);

    let decoded = dispatcher
        .decode_s2c(&raw)
        .expect("5210-byte sub 0xfe frame must not fail PacketTooLarge");
    assert_eq!(
        decoded,
        ServerPacket::NewTongHandler(S2cNewTongHandler::UnknownSub {
            sub_cmd: 0xfe,
            payload,
        })
    );
    assert_eq!(dispatcher.encode_s2c(&decoded).expect("re-encode"), raw);
}

#[test]
fn s2c_0x62_roster_board_relay_liveness_and_all_events_roundtrip() {
    let mut dispatcher = ProtocolDispatcher::new();

    // 0x05 MemberList (0 members and 2 members)
    let empty_members = build_s2c_0x62(0x05, &[3, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 0]);
    assert_eq!(empty_members.len(), 18);

    let m1 = S2cTongMemberEntry {
        name: "TieuPhong".to_string(),
        title: "BangChu".to_string(),
        sex_or_route: 2,
        online: true,
        level: 95,
        join_time: 0x1122_3344,
        weekly_liveness: 550,
        contribution: 12_345,
        salary_or_score: 777,
        reserved: [1, 2, 3, 4, 5, 6, 7, 8],
        last_logout_or_id: 0xAABB_CCDD,
    };
    let m2 = S2cTongMemberEntry {
        name: "DoanDu".to_string(),
        title: "PhoBang".to_string(),
        sex_or_route: 5,
        online: false,
        level: 88,
        join_time: 0x5566_7788,
        weekly_liveness: 120,
        contribution: 900,
        salary_or_score: 0,
        reserved: [9, 8, 7, 6, 5, 4, 3, 2],
        last_logout_or_id: 0x1020_3040,
    };
    let mut member_body = vec![1, 10, 20, 30, 40, 50, 60, 70, 80, 90];
    member_body.extend_from_slice(&2u16.to_le_bytes());
    for m in [&m1, &m2] {
        member_body.extend_from_slice(&fixed_cstr(&m.name, 32));
        member_body.extend_from_slice(&fixed_cstr(&m.title, 32));
        member_body.push(m.sex_or_route);
        member_body.push(u8::from(m.online));
        member_body.push(m.level);
        member_body.extend_from_slice(&m.join_time.to_le_bytes());
        member_body.extend_from_slice(&m.weekly_liveness.to_le_bytes());
        member_body.extend_from_slice(&m.contribution.to_le_bytes());
        member_body.extend_from_slice(&m.salary_or_score.to_le_bytes());
        member_body.extend_from_slice(&m.reserved);
        member_body.extend_from_slice(&m.last_logout_or_id.to_le_bytes());
    }
    let member_list_raw = build_s2c_0x62(0x05, &member_body);
    assert_eq!(member_list_raw.len(), 18 + 2 * 95);

    // 0x06 RuleText (empty and non-empty)
    let mut empty_rule_body = Vec::new();
    empty_rule_body.extend_from_slice(&5u16.to_le_bytes());
    empty_rule_body.extend_from_slice(&[0x10, 0x20, 0x30, 0x40, 0x50]);

    let rule_bytes = b"Respect all allies";
    let mut rule_body = Vec::new();
    rule_body.extend_from_slice(&((5 + rule_bytes.len()) as u16).to_le_bytes());
    rule_body.extend_from_slice(&[1, 2, 3, 4, 5]);
    rule_body.extend_from_slice(rule_bytes);

    // 0x07 PostNoticeText (has_post=false and has_post=true)
    let no_post_body = vec![1, 2, 3, 4, 5, 6, 7, 0];
    let no_post_raw = build_s2c_0x62(0x07, &no_post_body);
    assert_eq!(no_post_raw.len(), 14);

    let post_bytes = b"Guild war tonight at 21:00";
    let mut with_post_body = vec![1, 2, 3, 4, 5, 6, 7, 1, 0xAA, 0xBB, 0xCC, 0xDD];
    with_post_body.push(post_bytes.len() as u8);
    with_post_body.extend_from_slice(post_bytes);
    let with_post_raw = build_s2c_0x62(0x07, &with_post_body);
    assert_eq!(with_post_raw.len(), 19 + post_bytes.len());

    // 0x08 RelayListReady (11 B)
    let mut relay_body = vec![8u8];
    relay_body.extend_from_slice(&0x1234_5678u32.to_le_bytes());
    let relay_raw = build_s2c_0x62(0x08, &relay_body);
    assert_eq!(relay_raw.len(), 11);

    // 0x32 MemberLiveness (42 B)
    let mut liveness_body = fixed_cstr("HuTruc", 32);
    liveness_body.extend_from_slice(&4321u32.to_le_bytes());
    let liveness_raw = build_s2c_0x62(0x32, &liveness_body);
    assert_eq!(liveness_raw.len(), 42);

    // 0x34 AllEvents (5,210 B)
    let e1 = S2cTongEventEntry {
        timestamp_or_id: 1001,
        message: "Joined guild".to_string(),
    };
    let e2 = S2cTongEventEntry {
        timestamp_or_id: 1002,
        message: "Upgraded to level 4".to_string(),
    };
    let mut all_events_body = Vec::with_capacity(5204);
    all_events_body.extend_from_slice(&2u32.to_le_bytes());
    for e in [&e1, &e2] {
        all_events_body.extend_from_slice(&e.timestamp_or_id.to_le_bytes());
        all_events_body.extend_from_slice(&fixed_cstr(&e.message, 256));
    }
    all_events_body.resize(4 + 20 * 260, 0);
    let all_events_raw = build_s2c_0x62(0x34, &all_events_body);
    assert_eq!(all_events_raw.len(), 5210);
    assert_eq!(
        u32::from_le_bytes([
            all_events_raw[1],
            all_events_raw[2],
            all_events_raw[3],
            all_events_raw[4]
        ]),
        0x1459
    );

    let cases = vec![
        (
            empty_members,
            S2cNewTongHandler::MemberList {
                rank_kind: 3,
                header_meta: [1, 2, 3, 4, 5, 6, 7, 8, 9],
                members: Vec::new(),
            },
        ),
        (
            member_list_raw,
            S2cNewTongHandler::MemberList {
                rank_kind: 1,
                header_meta: [10, 20, 30, 40, 50, 60, 70, 80, 90],
                members: vec![m1, m2],
            },
        ),
        (
            build_s2c_0x62(0x06, &empty_rule_body),
            S2cNewTongHandler::RuleText {
                metadata: [0x10, 0x20, 0x30, 0x40, 0x50],
                text: String::new(),
            },
        ),
        (
            build_s2c_0x62(0x06, &rule_body),
            S2cNewTongHandler::RuleText {
                metadata: [1, 2, 3, 4, 5],
                text: "Respect all allies".to_string(),
            },
        ),
        (
            no_post_raw,
            S2cNewTongHandler::PostNoticeText {
                header: [1, 2, 3, 4, 5, 6, 7],
                has_post: false,
                post_meta: [0; 4],
                text: String::new(),
            },
        ),
        (
            with_post_raw,
            S2cNewTongHandler::PostNoticeText {
                header: [1, 2, 3, 4, 5, 6, 7],
                has_post: true,
                post_meta: [0xAA, 0xBB, 0xCC, 0xDD],
                text: "Guild war tonight at 21:00".to_string(),
            },
        ),
        (
            relay_raw,
            S2cNewTongHandler::RelayListReady {
                list_kind: 8,
                list_id: 0x1234_5678,
            },
        ),
        (
            liveness_raw,
            S2cNewTongHandler::MemberLiveness {
                member_name: "HuTruc".to_string(),
                liveness: 4321,
            },
        ),
        (
            all_events_raw,
            S2cNewTongHandler::AllEvents {
                entries: vec![e1, e2],
            },
        ),
    ];

    for (raw, expected) in cases {
        let pkt = ServerPacket::NewTongHandler(expected);
        let decoded = dispatcher.decode_s2c(&raw).expect("decode new s2c 0x62");
        assert_eq!(decoded, pkt);
        assert_eq!(
            dispatcher
                .encode_s2c(&decoded)
                .expect("encode new s2c 0x62"),
            raw
        );
    }

    // AllEvents clamps incoming count > 20 to 20 slots and encode rejects > 20 entries.
    let mut clamped_body = Vec::with_capacity(5204);
    clamped_body.extend_from_slice(&25u32.to_le_bytes());
    for i in 0..20u32 {
        clamped_body.extend_from_slice(&(i + 1).to_le_bytes());
        clamped_body.extend_from_slice(&fixed_cstr(&format!("Evt {i}"), 256));
    }
    let clamped_raw = build_s2c_0x62(0x34, &clamped_body);
    match dispatcher.decode_s2c(&clamped_raw).expect("clamped decode") {
        ServerPacket::NewTongHandler(S2cNewTongHandler::AllEvents { entries }) => {
            assert_eq!(entries.len(), 20);
            assert_eq!(entries[0].timestamp_or_id, 1);
            assert_eq!(entries[19].timestamp_or_id, 20);
        }
        other => panic!("unexpected packet: {other:?}"),
    }

    let too_many_events = ServerPacket::NewTongHandler(S2cNewTongHandler::AllEvents {
        entries: (0..21)
            .map(|i| S2cTongEventEntry {
                timestamp_or_id: i,
                message: "x".to_string(),
            })
            .collect(),
    });
    assert!(matches!(
        dispatcher.encode_s2c(&too_many_events),
        Err(ProtocolError::InvalidField(_))
    ));
}

#[test]
fn c2s_0x48_all_5_guild_actions_and_chat_roundtrip() {
    let mut dispatcher = ProtocolDispatcher::new();

    let rule_bytes = b"No PK in town";
    let mut rule_body = Vec::new();
    rule_body.extend_from_slice(&(rule_bytes.len() as u16).to_le_bytes());
    rule_body.extend_from_slice(rule_bytes);

    let notice_bytes = b"Boss at 20:00";
    let mut notice_body = Vec::new();
    notice_body.extend_from_slice(&(notice_bytes.len() as u16).to_le_bytes());
    notice_body.extend_from_slice(notice_bytes);

    let base_info = S2cTongBaseInfo {
        tong_name: "PhongVan".to_string(),
        duty_title: "PhoBang".to_string(),
        tong_flag: 0x02,
        tong_figure: 0xCAFE_BABE,
        raw_metrics: [101, 102, 103, 104, 105, 106, 107, 108],
    };
    assert_eq!(base_info.role_slot_index(), 101);
    assert_eq!(base_info.member_right_flags(), 102);
    assert_eq!(base_info.population(), 103);
    assert_eq!(base_info.duty_rank(), 104);
    assert_eq!(base_info.manage_status_flags(), 105);
    assert_eq!(base_info.level(), 106);
    assert_eq!(base_info.cash(), 107);
    assert_eq!(base_info.personal_liveness(), 108);

    let cases = vec![
        (
            build_c2s_0x48(0x1b, &[]),
            ClientPacket::NewTongHandler(C2sNewTongHandler::RefreshBaseInfo),
        ),
        (
            build_c2s_0x48(0x0a, &[]),
            ClientPacket::NewTongHandler(C2sNewTongHandler::LeaveGuild),
        ),
        (
            build_c2s_0x48(0x09, &fixed_cstr("BadMember", 32)),
            ClientPacket::NewTongHandler(C2sNewTongHandler::KickMember {
                member_name: "BadMember".to_string(),
            }),
        ),
        (
            build_c2s_0x48(0x0d, &rule_body),
            ClientPacket::NewTongHandler(C2sNewTongHandler::UpdateRule {
                text: "No PK in town".to_string(),
            }),
        ),
        (
            build_c2s_0x48(0x0e, &notice_body),
            ClientPacket::NewTongHandler(C2sNewTongHandler::PostNotice {
                text: "Boss at 20:00".to_string(),
            }),
        ),
        (
            {
                let mut chat = Vec::new();
                chat.extend_from_slice(&0u32.to_le_bytes());
                chat.extend_from_slice(&2u16.to_le_bytes());
                chat.extend_from_slice(b"Hi");
                build_c2s_0x48(0x12, &chat)
            },
            ClientPacket::TongChatSend(C2sTongChatSend {
                sub_channel: 0,
                message: "Hi".to_string(),
            }),
        ),
    ];

    for (raw, expected) in cases {
        let w_len = u32::from_le_bytes([raw[1], raw[2], raw[3], raw[4]]);
        assert_eq!(w_len >> 16, 0, "C2S 0x48 upper 16 bits must be zero");

        let decoded = dispatcher.decode_c2s(&raw).expect("decode c2s 0x48");
        assert_eq!(decoded, expected);
        let encoded = dispatcher.encode_c2s(&decoded).expect("encode c2s 0x48");
        assert_eq!(encoded, raw);
        let enc_w_len = u32::from_le_bytes([encoded[1], encoded[2], encoded[3], encoded[4]]);
        assert_eq!(enc_w_len >> 16, 0);
    }

    // Unmapped/deferred C2S 0x48 sub-commands stay RawUnknown.
    for deferred_sub in [0x11u8, 0x16, 0x17] {
        let unmapped = build_c2s_0x48(deferred_sub, &[]);
        assert!(matches!(
            dispatcher.decode_c2s(&unmapped).expect("raw unknown"),
            ClientPacket::RawUnknown { opcode: 0x48, .. }
        ));
    }
}

#[test]
fn c2s_0x48_query_variants_roundtrip() {
    let mut dispatcher = ProtocolDispatcher::new();

    let mut query_list_body = vec![5u8, 0u8];
    query_list_body.extend_from_slice(&30u16.to_le_bytes());
    query_list_body.extend_from_slice(&30u16.to_le_bytes());

    let mut fetch_relay_body = vec![9u8];
    fetch_relay_body.extend_from_slice(&0xDEAD_BEEFu32.to_le_bytes());

    let cases = vec![
        (
            build_c2s_0x48(0x03, &query_list_body),
            ClientPacket::NewTongHandler(C2sNewTongHandler::QueryMemberList {
                rank_kind: 5,
                start_index: 30,
                count: 30,
            }),
        ),
        (
            build_c2s_0x48(0x04, &[]),
            ClientPacket::NewTongHandler(C2sNewTongHandler::QueryRule),
        ),
        (
            build_c2s_0x48(0x05, &[]),
            ClientPacket::NewTongHandler(C2sNewTongHandler::QueryNotice),
        ),
        (
            build_c2s_0x48(0x06, &fetch_relay_body),
            ClientPacket::NewTongHandler(C2sNewTongHandler::FetchRelayList {
                list_kind: 9,
                list_id: 0xDEAD_BEEF,
            }),
        ),
        (
            build_c2s_0x48(0x1d, &[]),
            ClientPacket::NewTongHandler(C2sNewTongHandler::QueryAllEvents),
        ),
    ];

    for (raw, expected) in cases {
        let w_len = u32::from_le_bytes([raw[1], raw[2], raw[3], raw[4]]);
        assert_eq!(w_len >> 16, 0, "C2S 0x48 upper 16 bits must be zero");

        let decoded = dispatcher.decode_c2s(&raw).expect("decode c2s 0x48 query");
        assert_eq!(decoded, expected);
        let encoded = dispatcher
            .encode_c2s(&decoded)
            .expect("encode c2s 0x48 query");
        assert_eq!(encoded, raw);
    }

    // Non-zero +0x07 reserved byte on C2S 0x48 sub 0x03 is ignored on decode.
    let mut dirty_query = build_c2s_0x48(0x03, &[2, 0xFF, 0, 0, 30, 0]);
    dirty_query[7] = 0x7F;
    assert_eq!(
        dispatcher.decode_c2s(&dirty_query).expect("dirty reserved"),
        ClientPacket::NewTongHandler(C2sNewTongHandler::QueryMemberList {
            rank_kind: 2,
            start_index: 0,
            count: 30,
        })
    );
}

#[test]
fn guild_malformed_length_rejections() {
    let mut dispatcher = ProtocolDispatcher::new();

    // S2C 0x62 sub 0x01 expects 9 B; 8 B must fail LengthMismatch.
    let bad_err = build_s2c_0x62(0x01, &[0x09, 0x01]);
    assert_eq!(
        dispatcher.decode_s2c(&bad_err),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 9,
            actual: 8,
        })
    );

    // S2C 0x62 sub 0x28 expects 107 B; 106 B must fail LengthMismatch.
    let bad_base = build_s2c_0x62(0x28, &[0u8; 100]);
    assert_eq!(
        dispatcher.decode_s2c(&bad_base),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 107,
            actual: 106,
        })
    );

    // S2C 0x62 sub 0x0c expects 6 B; 7 B must fail LengthMismatch.
    let bad_leave = build_s2c_0x62(0x0c, &[0x00]);
    assert_eq!(
        dispatcher.decode_s2c(&bad_leave),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 6,
            actual: 7,
        })
    );

    // S2C 0x62 > 8192 B must fail PacketTooLarge.
    let too_big_s2c = build_s2c_0x62(0x34, &vec![0u8; 8192 - 6 + 1]);
    assert_eq!(
        dispatcher.decode_s2c(&too_big_s2c),
        Err(ProtocolError::PacketTooLarge {
            actual: 8193,
            max: 8192,
        })
    );

    // C2S 0x48 sub 0x09 expects 38 B; 37 B must fail LengthMismatch.
    let bad_kick = build_c2s_0x48(0x09, &[0u8; 31]);
    assert_eq!(
        dispatcher.decode_c2s(&bad_kick),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x48,
            expected: 38,
            actual: 37,
        })
    );

    // C2S 0x48 sub 0x1b expects 6 B; 7 B must fail LengthMismatch.
    let bad_refresh = build_c2s_0x48(0x1b, &[0u8]);
    assert_eq!(
        dispatcher.decode_c2s(&bad_refresh),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x48,
            expected: 6,
            actual: 7,
        })
    );

    // C2S 0x48 sub 0x0d with mismatched u16 length must fail LengthMismatch.
    let bad_rule = build_c2s_0x48(0x0d, &[0x05, 0x00, b'a', b'b']);
    assert_eq!(
        dispatcher.decode_c2s(&bad_rule),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x48,
            expected: 13,
            actual: 10,
        })
    );

    // C2S 0x48 with non-zero upper 16 bits in wLen must fail PacketTooLarge.
    let mut bad_upper = vec![0x48, 0x05, 0x00, 0x01, 0x00, 0x1b];
    bad_upper.resize(6, 0);
    assert_eq!(
        dispatcher.decode_c2s(&bad_upper),
        Err(ProtocolError::PacketTooLarge {
            actual: 0x10006,
            max: 65536,
        })
    );

    // S2C 0x62 sub 0x05 truncated header (< 18 B) and mismatched member count.
    assert_eq!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x05, &[0u8; 11])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 18,
            actual: 17,
        })
    );
    let mut bad_member_count = vec![0u8; 12 + 95];
    bad_member_count[10..12].copy_from_slice(&2u16.to_le_bytes());
    assert_eq!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x05, &bad_member_count)),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 208,
            actual: 113,
        })
    );

    // S2C 0x62 sub 0x06 truncated header, len_plus_5 < 5, and length mismatch.
    assert_eq!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x06, &[0u8; 6])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 13,
            actual: 12,
        })
    );
    assert!(matches!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x06, &[4, 0, 0, 0, 0, 0, 0])),
        Err(ProtocolError::InvalidField(_))
    ));
    assert_eq!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x06, &[10, 0, 0, 0, 0, 0, 0])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 18,
            actual: 13,
        })
    );

    // S2C 0x62 sub 0x07 truncated header, non-empty has_post=0, truncated has_post=1, mismatched text_len.
    assert_eq!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x07, &[0u8; 7])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 14,
            actual: 13,
        })
    );
    assert_eq!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x07, &[0, 0, 0, 0, 0, 0, 0, 0, 99])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 14,
            actual: 15,
        })
    );
    assert_eq!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x07, &[0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 19,
            actual: 18,
        })
    );
    assert_eq!(
        dispatcher.decode_s2c(&build_s2c_0x62(
            0x07,
            &[0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 5, b'x']
        )),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 24,
            actual: 20,
        })
    );

    // S2C 0x62 sub 0x08 (11 B), sub 0x32 (42 B), sub 0x34 (5210 B) malformed lengths.
    assert_eq!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x08, &[0u8; 4])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 11,
            actual: 10,
        })
    );
    assert_eq!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x32, &[0u8; 35])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 42,
            actual: 41,
        })
    );
    assert_eq!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x34, &vec![0u8; 5203])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x62,
            expected: 5210,
            actual: 5209,
        })
    );

    // C2S 0x48 query malformed lengths (0x03..0x06, 0x1d).
    assert_eq!(
        dispatcher.decode_c2s(&build_c2s_0x48(0x03, &[0u8; 5])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x48,
            expected: 12,
            actual: 11,
        })
    );
    for empty_sub in [0x04u8, 0x05, 0x1d] {
        assert_eq!(
            dispatcher.decode_c2s(&build_c2s_0x48(empty_sub, &[0u8])),
            Err(ProtocolError::LengthMismatch {
                opcode: 0x48,
                expected: 6,
                actual: 7,
            })
        );
    }
    assert_eq!(
        dispatcher.decode_c2s(&build_c2s_0x48(0x06, &[0u8; 4])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x48,
            expected: 11,
            actual: 10,
        })
    );
}

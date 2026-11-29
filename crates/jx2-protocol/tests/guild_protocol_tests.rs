use jx2_protocol::{
    C2sNewTongHandler, C2sTongChatSend, ClientPacket, PacketLengthSpec, ProtocolDispatcher,
    ProtocolError, S2cNewTongHandler, S2cNpcTongSync, S2cOpcode, S2cTongBaseInfo, ServerPacket,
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
            S2cNewTongHandler::BaseInfo(Box::new(S2cTongBaseInfo {
                tong_name: "PhongVan".to_string(),
                duty_title: "PhoBang".to_string(),
                tong_flag: 0x02,
                tong_figure: 0xCAFE_BABE,
                raw_metrics: [101, 102, 103, 104, 105, 106, 107, 108],
            })),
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
fn s2c_0x62_sub_0x34_5210_byte_frame_is_accepted_as_unknown_sub() {
    let mut dispatcher = ProtocolDispatcher::new();
    let payload = vec![0xABu8; 5204];
    let raw = build_s2c_0x62(0x34, &payload);
    assert_eq!(raw.len(), 5210);
    assert_eq!(u32::from_le_bytes([raw[1], raw[2], raw[3], raw[4]]), 0x1459);

    let decoded = dispatcher
        .decode_s2c(&raw)
        .expect("5210-byte sub 0x34 frame must not fail PacketTooLarge");
    assert_eq!(
        decoded,
        ServerPacket::NewTongHandler(S2cNewTongHandler::UnknownSub {
            sub_cmd: 0x34,
            payload,
        })
    );
    assert_eq!(dispatcher.encode_s2c(&decoded).expect("re-encode"), raw);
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
    let unmapped = build_c2s_0x48(0x11, &[]);
    assert!(matches!(
        dispatcher.decode_c2s(&unmapped).expect("raw unknown"),
        ClientPacket::RawUnknown { opcode: 0x48, .. }
    ));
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
}

use jx2_protocol::{ProtocolDispatcher, ProtocolError, S2cNewTongHandler, ServerPacket};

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

fn fixed_cstr(s: &str, len: usize) -> Vec<u8> {
    let mut out = vec![0u8; len];
    let bytes = jx2_data::utf8_to_tcvn3(s);
    let copy_len = bytes.len().min(len.saturating_sub(1));
    out[..copy_len].copy_from_slice(&bytes[..copy_len]);
    out
}

#[test]
fn test_s2c_0x62_raw_parsed_5_and_binary_noop_5_roundtrip_and_len_checks() {
    assert!(
        std::mem::size_of::<ServerPacket>() <= 64,
        "ServerPacket grew above 64 bytes: {}",
        std::mem::size_of::<ServerPacket>()
    );

    let mut dispatcher = ProtocolDispatcher::new();

    let mut body_0a = Vec::with_capacity(33);
    body_0a.push(1u8);
    body_0a.extend_from_slice(&fixed_cstr("NewRecru", 32));

    let body_0e = fixed_cstr("Successor", 32);

    let mut body_30 = Vec::with_capacity(8);
    body_30.extend_from_slice(&4u32.to_le_bytes());
    body_30.extend_from_slice(&321u32.to_le_bytes());

    let mut body_36 = Vec::with_capacity(20);
    for val in [10u32, 20, 30, 40, 50] {
        body_36.extend_from_slice(&val.to_le_bytes());
    }

    let cases: Vec<(Vec<u8>, S2cNewTongHandler)> = vec![
        (
            build_s2c_0x62(S2cNewTongHandler::APPROVE_REGISTER_SUB, &body_0a),
            S2cNewTongHandler::ApproveRegister {
                result: 1,
                name: "NewRecru".to_string(),
            },
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::MASTER_DEMISE_SUB, &body_0e),
            S2cNewTongHandler::MasterDemise {
                name: "Successor".to_string(),
            },
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::REMOVE_DUTY_AGENT_SUB, &[]),
            S2cNewTongHandler::RemoveDutyAgent,
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::TOTEM_SUB, &body_30),
            S2cNewTongHandler::Totem {
                totem_id: 4,
                totem_param: 321,
            },
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::TOTEM_MATERIAL_SUB, &body_36),
            S2cNewTongHandler::TotemMaterial {
                materials: [10, 20, 30, 40, 50],
            },
        ),
    ];

    for (raw, expected) in cases {
        let pkt = ServerPacket::NewTongHandler(expected);
        let decoded = dispatcher.decode_s2c(&raw).expect("decode raw_parsed_5");
        assert_eq!(decoded, pkt);
        assert_eq!(
            dispatcher
                .encode_s2c(&decoded)
                .expect("encode raw_parsed_5"),
            raw
        );
    }

    for sub_cmd in S2cNewTongHandler::BINARY_NOOP_SUBS {
        let payload = if sub_cmd == 0x21 {
            vec![0xab]
        } else {
            vec![1, 2, 3]
        };
        let raw = build_s2c_0x62(sub_cmd, &payload);
        let pkt = ServerPacket::NewTongHandler(S2cNewTongHandler::BinaryNoOp { sub_cmd, payload });
        let decoded = dispatcher.decode_s2c(&raw).expect("decode binary_noop_5");
        assert_eq!(decoded, pkt);
        assert_eq!(
            dispatcher
                .encode_s2c(&decoded)
                .expect("encode binary_noop_5"),
            raw
        );
    }

    let fixed_len_cases: [(u8, usize); 5] = [
        (S2cNewTongHandler::APPROVE_REGISTER_SUB, 39),
        (S2cNewTongHandler::MASTER_DEMISE_SUB, 38),
        (S2cNewTongHandler::REMOVE_DUTY_AGENT_SUB, 6),
        (S2cNewTongHandler::TOTEM_SUB, 14),
        (S2cNewTongHandler::TOTEM_MATERIAL_SUB, 26),
    ];

    for (sub_cmd, expected_total) in fixed_len_cases {
        if expected_total > 6 {
            let short_body = vec![0u8; expected_total - 6 - 1];
            let short_raw = build_s2c_0x62(sub_cmd, &short_body);
            assert!(
                matches!(
                    dispatcher.decode_s2c(&short_raw),
                    Err(ProtocolError::LengthMismatch { .. })
                ),
                "sub {sub_cmd:#x} short frame should fail with LengthMismatch"
            );
        }
        let long_body = vec![0u8; expected_total - 6 + 1];
        let long_raw = build_s2c_0x62(sub_cmd, &long_body);
        assert!(
            matches!(
                dispatcher.decode_s2c(&long_raw),
                Err(ProtocolError::LengthMismatch { .. })
            ),
            "sub {sub_cmd:#x} long frame should fail with LengthMismatch"
        );
    }
}

#[test]
fn test_s2c_0x62_fixed_15_active_unhandled_roundtrip_and_len_checks() {
    assert!(
        std::mem::size_of::<ServerPacket>() <= 64,
        "ServerPacket grew above 64 bytes: {}",
        std::mem::size_of::<ServerPacket>()
    );

    let mut dispatcher = ProtocolDispatcher::new();

    let mut body_0d = Vec::with_capacity(36);
    body_0d.extend_from_slice(&0x1122_3344u32.to_le_bytes());
    body_0d.extend_from_slice(&fixed_cstr("GuildHero", 32));

    let body_14 = fixed_cstr("TargetName", 32);
    let body_17 = fixed_cstr("ElderTitle", 32);

    let mut body_1a = Vec::with_capacity(36);
    body_1a.extend_from_slice(&7u32.to_le_bytes());
    body_1a.extend_from_slice(&fixed_cstr("Marshal", 32));

    let body_20 = fixed_cstr("MemberTwenty", 32);

    let mut body_26 = Vec::with_capacity(40);
    body_26.extend_from_slice(&101u32.to_le_bytes());
    body_26.extend_from_slice(&fixed_cstr("Actor26", 32));
    body_26.extend_from_slice(&202u32.to_le_bytes());

    let mut body_27 = Vec::with_capacity(36);
    body_27.extend_from_slice(&fixed_cstr("Actor27", 32));
    body_27.extend_from_slice(&0x5566_7788u32.to_le_bytes());

    let mut body_29 = Vec::with_capacity(64);
    body_29.extend_from_slice(&fixed_cstr("FirstName", 32));
    body_29.extend_from_slice(&fixed_cstr("SecondName", 32));

    let mut body_2d = Vec::with_capacity(35);
    body_2d.extend_from_slice(&fixed_cstr("Flagged", 32));
    body_2d.extend_from_slice(&[1u8, 2, 3]);

    let body_33 = 999u32.to_le_bytes().to_vec();

    let cases: Vec<(Vec<u8>, usize, S2cNewTongHandler)> = vec![
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_0D, &body_0d),
            42,
            S2cNewTongHandler::Sub0dNotice {
                param: 0x1122_3344,
                name: "GuildHero".to_string(),
            },
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_12, &[]),
            6,
            S2cNewTongHandler::Sub12Notice,
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_14, &body_14),
            38,
            S2cNewTongHandler::Sub14Name {
                name: "TargetName".to_string(),
            },
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_17, &body_17),
            38,
            S2cNewTongHandler::Sub17Title {
                title: "ElderTitle".to_string(),
            },
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_1A, &body_1a),
            42,
            S2cNewTongHandler::Sub1aDutyTitle {
                duty_id: 7,
                title: "Marshal".to_string(),
            },
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_1D, &[]),
            6,
            S2cNewTongHandler::Sub1dClear,
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_20, &body_20),
            38,
            S2cNewTongHandler::Sub20Name {
                name: "MemberTwenty".to_string(),
            },
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_24, &[]),
            6,
            S2cNewTongHandler::Sub24Notice,
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_26, &body_26),
            46,
            S2cNewTongHandler::Sub26Notice {
                param1: 101,
                name: "Actor26".to_string(),
                param2: 202,
            },
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_27, &body_27),
            42,
            S2cNewTongHandler::Sub27Notice {
                name: "Actor27".to_string(),
                param: 0x5566_7788,
            },
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_29, &body_29),
            70,
            S2cNewTongHandler::Sub29Notice {
                name_a: "FirstName".to_string(),
                name_b: "SecondName".to_string(),
            },
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_2B, &[]),
            6,
            S2cNewTongHandler::Sub2bNotice,
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_2C, &[]),
            6,
            S2cNewTongHandler::Sub2cNotice,
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_2D, &body_2d),
            41,
            S2cNewTongHandler::Sub2dNotice {
                name: "Flagged".to_string(),
                flags: [1, 2, 3],
            },
        ),
        (
            build_s2c_0x62(S2cNewTongHandler::SUB_33, &body_33),
            10,
            S2cNewTongHandler::Sub33Notice { param: 999 },
        ),
    ];

    for (raw, expected_len, expected) in cases {
        assert_eq!(raw.len(), expected_len);
        let pkt = ServerPacket::NewTongHandler(expected);
        let decoded = dispatcher.decode_s2c(&raw).expect("decode fixed_15");
        assert_eq!(decoded, pkt);
        let encoded = dispatcher.encode_s2c(&decoded).expect("encode fixed_15");
        assert_eq!(encoded.len(), expected_len);
        assert_eq!(encoded, raw);
    }

    let fixed_len_cases: [(u8, usize); 15] = [
        (S2cNewTongHandler::SUB_0D, 42),
        (S2cNewTongHandler::SUB_12, 6),
        (S2cNewTongHandler::SUB_14, 38),
        (S2cNewTongHandler::SUB_17, 38),
        (S2cNewTongHandler::SUB_1A, 42),
        (S2cNewTongHandler::SUB_1D, 6),
        (S2cNewTongHandler::SUB_20, 38),
        (S2cNewTongHandler::SUB_24, 6),
        (S2cNewTongHandler::SUB_26, 46),
        (S2cNewTongHandler::SUB_27, 42),
        (S2cNewTongHandler::SUB_29, 70),
        (S2cNewTongHandler::SUB_2B, 6),
        (S2cNewTongHandler::SUB_2C, 6),
        (S2cNewTongHandler::SUB_2D, 41),
        (S2cNewTongHandler::SUB_33, 10),
    ];

    for (sub_cmd, expected_total) in fixed_len_cases {
        if expected_total > 6 {
            let short_body = vec![0u8; expected_total - 6 - 1];
            let short_raw = build_s2c_0x62(sub_cmd, &short_body);
            assert!(
                matches!(
                    dispatcher.decode_s2c(&short_raw),
                    Err(ProtocolError::LengthMismatch { .. })
                ),
                "sub {sub_cmd:#x} short frame should fail with LengthMismatch"
            );
        }
        let long_body = vec![0u8; expected_total - 6 + 1];
        let long_raw = build_s2c_0x62(sub_cmd, &long_body);
        assert!(
            matches!(
                dispatcher.decode_s2c(&long_raw),
                Err(ProtocolError::LengthMismatch { .. })
            ),
            "sub {sub_cmd:#x} long frame should fail with LengthMismatch"
        );
    }
}

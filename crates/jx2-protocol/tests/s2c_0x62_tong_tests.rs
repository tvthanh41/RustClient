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

fn build_tong_summary_frame(sub_cmd: u8, info_seed: u8, duties: &[[u8; 44]]) -> Vec<u8> {
    let mut body = Vec::with_capacity(95 + duties.len() * 44);
    body.extend(std::iter::repeat_n(info_seed, 93));
    body.extend_from_slice(&(duties.len() as u16).to_le_bytes());
    for duty in duties {
        body.extend_from_slice(duty);
    }
    build_s2c_0x62(sub_cmd, &body)
}

fn build_valid_s2c_0x62_frame(sub_cmd: u8) -> Vec<u8> {
    match sub_cmd {
        0x01 => build_s2c_0x62(0x01, &[1, 2, 0]),
        0x02 => build_tong_summary_frame(0x02, 0x11, &[[0x22; 44], [0x33; 44]]),
        0x03 => {
            let mut body = Vec::with_capacity(140 + 44);
            body.push(2);
            body.extend_from_slice(&10u32.to_le_bytes());
            body.extend_from_slice(&20u32.to_le_bytes());
            body.extend_from_slice(&30u32.to_le_bytes());
            body.extend(std::iter::repeat_n(0x44, 93));
            body.extend_from_slice(&fixed_cstr("InitName", 32));
            body.extend_from_slice(&1u16.to_le_bytes());
            body.extend_from_slice(&[0x55; 44]);
            build_s2c_0x62(0x03, &body)
        }
        0x04 | 0x13 | 0x22 | 0x23 => build_s2c_0x62(sub_cmd, &[]),
        0x21 => build_s2c_0x62(0x21, &[0x99]),
        0x05 => {
            let mut body = vec![0u8; 12];
            body[0] = 1;
            body[10..12].copy_from_slice(&0u16.to_le_bytes());
            build_s2c_0x62(0x05, &body)
        }
        0x06 => {
            let mut body = Vec::new();
            let text = b"Rule";
            body.extend_from_slice(&((text.len() + 5) as u16).to_le_bytes());
            body.extend_from_slice(&[1, 2, 3, 4, 5]);
            body.extend_from_slice(text);
            build_s2c_0x62(0x06, &body)
        }
        0x07 => {
            let mut body = Vec::new();
            body.extend_from_slice(&[0u8; 7]);
            body.push(0);
            build_s2c_0x62(0x07, &body)
        }
        0x08 => {
            let mut body = vec![10];
            body.extend_from_slice(&42u32.to_le_bytes());
            build_s2c_0x62(0x08, &body)
        }
        0x09 => build_tong_summary_frame(0x09, 0x66, &[[0x77; 44]]),
        0x0a => {
            let mut body = vec![1];
            body.extend_from_slice(&fixed_cstr("Recruit", 32));
            build_s2c_0x62(0x0a, &body)
        }
        0x0b => build_s2c_0x62(0x0b, &fixed_cstr("Kicked", 32)),
        0x0c | 0x0f | 0x11 | 0x12 | 0x15 | 0x16 | 0x18 | 0x1b | 0x1d | 0x24 | 0x2b | 0x2c => {
            build_s2c_0x62(sub_cmd, &[])
        }
        0x0d => {
            let mut body = 123u32.to_le_bytes().to_vec();
            body.extend_from_slice(&fixed_cstr("Sub0d", 32));
            build_s2c_0x62(0x0d, &body)
        }
        0x0e => build_s2c_0x62(0x0e, &fixed_cstr("Demise", 32)),
        0x10 => {
            let mut body = vec![0xab; 44];
            body.push(3);
            build_s2c_0x62(0x10, &body)
        }
        0x14 => build_s2c_0x62(0x14, &fixed_cstr("Name14", 32)),
        0x17 => build_s2c_0x62(0x17, &fixed_cstr("Title17", 32)),
        0x19 => build_s2c_0x62(0x19, &[0xcd; 44]),
        0x1a => {
            let mut body = 7u32.to_le_bytes().to_vec();
            body.extend_from_slice(&fixed_cstr("Duty1a", 32));
            build_s2c_0x62(0x1a, &body)
        }
        0x1c => {
            let mut body = vec![0u8; 4];
            body.extend_from_slice(&fixed_cstr("Sender", 32));
            let msg = b"hi";
            body.extend_from_slice(&(msg.len() as u16).to_le_bytes());
            body.extend_from_slice(msg);
            build_s2c_0x62(0x1c, &body)
        }
        0x1e => {
            let mut body = 0x1e00u32.to_le_bytes().to_vec();
            body.extend(std::iter::repeat_n(0xef, 324));
            build_s2c_0x62(0x1e, &body)
        }
        0x1f => {
            let mut body = 0x1f00u32.to_le_bytes().to_vec();
            body.extend(std::iter::repeat_n(0xfe, 228));
            build_s2c_0x62(0x1f, &body)
        }
        0x20 => build_s2c_0x62(0x20, &fixed_cstr("Name20", 32)),
        0x25 => {
            let mut body = 777u32.to_le_bytes().to_vec();
            body.extend_from_slice(&fixed_cstr("TextA25", 129));
            body.extend_from_slice(&fixed_cstr("TextB25", 32));
            body.extend_from_slice(&2u32.to_le_bytes());
            body.extend_from_slice(&fixed_cstr("EntryOne", 32));
            body.extend_from_slice(&fixed_cstr("EntryTwo", 32));
            build_s2c_0x62(0x25, &body)
        }
        0x26 => {
            let mut body = 11u32.to_le_bytes().to_vec();
            body.extend_from_slice(&fixed_cstr("Name26", 32));
            body.extend_from_slice(&22u32.to_le_bytes());
            build_s2c_0x62(0x26, &body)
        }
        0x27 => {
            let mut body = fixed_cstr("Name27", 32);
            body.extend_from_slice(&33u32.to_le_bytes());
            build_s2c_0x62(0x27, &body)
        }
        0x28 => {
            let mut body = fixed_cstr("GuildName", 32);
            body.extend_from_slice(&fixed_cstr("Master", 32));
            body.extend_from_slice(&[0u8; 37]);
            build_s2c_0x62(0x28, &body)
        }
        0x29 => {
            let mut body = fixed_cstr("First", 32);
            body.extend_from_slice(&fixed_cstr("Second", 32));
            build_s2c_0x62(0x29, &body)
        }
        0x2a | 0x2e | 0x31 | 0x33 => build_s2c_0x62(sub_cmd, &99u32.to_le_bytes()),
        0x2d => {
            let mut body = fixed_cstr("Name2d", 32);
            body.extend_from_slice(&[1, 2, 3]);
            build_s2c_0x62(0x2d, &body)
        }
        0x2f => build_s2c_0x62(0x2f, &[4]),
        0x30 => {
            let mut body = 5u32.to_le_bytes().to_vec();
            body.extend_from_slice(&6u32.to_le_bytes());
            build_s2c_0x62(0x30, &body)
        }
        0x32 => {
            let mut body = fixed_cstr("LiveMem", 32);
            body.extend_from_slice(&88u32.to_le_bytes());
            build_s2c_0x62(0x32, &body)
        }
        0x34 => {
            let mut body = vec![0u8; 4 + 20 * 260];
            body[..4].copy_from_slice(&0u32.to_le_bytes());
            build_s2c_0x62(0x34, &body)
        }
        0x35 => {
            let mut body = 100u32.to_le_bytes().to_vec();
            body.extend_from_slice(&fixed_cstr("EventMsg", 256));
            build_s2c_0x62(0x35, &body)
        }
        0x36 => {
            let mut body = Vec::with_capacity(20);
            for v in [1u32, 2, 3, 4, 5] {
                body.extend_from_slice(&v.to_le_bytes());
            }
            build_s2c_0x62(0x36, &body)
        }
        other => panic!("unexpected sub_cmd {other:#x}"),
    }
}

#[test]
fn test_s2c_0x62_all_54_subcommands_classify_and_roundtrip() {
    assert!(
        std::mem::size_of::<ServerPacket>() <= 64,
        "ServerPacket grew above 64 bytes: {}",
        std::mem::size_of::<ServerPacket>()
    );

    let mut dispatcher = ProtocolDispatcher::new();
    for sub_cmd in 0x01u8..=0x36 {
        let raw = build_valid_s2c_0x62_frame(sub_cmd);
        let decoded = dispatcher
            .decode_s2c(&raw)
            .unwrap_or_else(|e| panic!("sub {sub_cmd:#x} failed to decode: {e}"));
        assert!(
            !matches!(
                decoded,
                ServerPacket::NewTongHandler(S2cNewTongHandler::UnknownSub { .. })
            ),
            "sub {sub_cmd:#x} decoded as UnknownSub"
        );
        let reencoded = dispatcher
            .encode_s2c(&decoded)
            .unwrap_or_else(|e| panic!("sub {sub_cmd:#x} failed to encode: {e}"));
        assert_eq!(reencoded, raw, "sub {sub_cmd:#x} wire bytes mismatch");
    }
}

#[test]
fn test_s2c_0x62_unknown_and_out_of_range_subs_fallback() {
    let mut dispatcher = ProtocolDispatcher::new();
    for (sub_cmd, payload) in [(0x00u8, vec![0x11, 0x22]), (0x37u8, vec![0xaa, 0xbb, 0xcc])] {
        let raw = build_s2c_0x62(sub_cmd, &payload);
        let decoded = dispatcher.decode_s2c(&raw).expect("decode unknown sub");
        assert_eq!(
            decoded,
            ServerPacket::NewTongHandler(S2cNewTongHandler::UnknownSub { sub_cmd, payload })
        );
        assert_eq!(
            dispatcher.encode_s2c(&decoded).expect("encode unknown sub"),
            raw
        );
    }
}

#[test]
fn test_s2c_0x62_rejects_truncated_and_mismatched_lengths() {
    let mut dispatcher = ProtocolDispatcher::new();
    let fixed_len_cases: [(u8, usize); 24] = [
        (0x0a, 39),
        (0x0e, 38),
        (0x18, 6),
        (0x30, 14),
        (0x36, 26),
        (0x0d, 42),
        (0x10, 51),
        (0x12, 6),
        (0x14, 38),
        (0x17, 38),
        (0x19, 50),
        (0x1a, 42),
        (0x1d, 6),
        (0x1e, 334),
        (0x1f, 238),
        (0x20, 38),
        (0x24, 6),
        (0x26, 46),
        (0x27, 42),
        (0x29, 70),
        (0x2b, 6),
        (0x2c, 6),
        (0x2d, 41),
        (0x33, 10),
    ];

    for (sub_cmd, expected_total) in fixed_len_cases {
        if expected_total > 6 {
            let short_raw = build_s2c_0x62(sub_cmd, &vec![0u8; expected_total - 6 - 1]);
            assert!(
                matches!(
                    dispatcher.decode_s2c(&short_raw),
                    Err(ProtocolError::LengthMismatch { .. })
                ),
                "sub {sub_cmd:#x} truncated frame should fail with LengthMismatch"
            );
        }
        let long_raw = build_s2c_0x62(sub_cmd, &vec![0u8; expected_total - 6 + 1]);
        assert!(
            matches!(
                dispatcher.decode_s2c(&long_raw),
                Err(ProtocolError::LengthMismatch { .. })
            ),
            "sub {sub_cmd:#x} oversized frame should fail with LengthMismatch"
        );
    }

    // Variable subs 0x02 & 0x09: empty count == 0 accepted, truncated/mismatched rejected.
    for sub_cmd in [0x02u8, 0x09u8] {
        let empty = build_tong_summary_frame(sub_cmd, 0x01, &[]);
        assert!(dispatcher.decode_s2c(&empty).is_ok());

        let short = build_s2c_0x62(sub_cmd, &[0u8; 94]);
        assert!(matches!(
            dispatcher.decode_s2c(&short),
            Err(ProtocolError::LengthMismatch { .. })
        ));

        let mut mismatch = vec![0u8; 95];
        mismatch[93..95].copy_from_slice(&1u16.to_le_bytes());
        let bad = build_s2c_0x62(sub_cmd, &mismatch);
        assert!(matches!(
            dispatcher.decode_s2c(&bad),
            Err(ProtocolError::LengthMismatch { .. })
        ));
    }

    // Variable sub 0x03: empty count == 0 accepted, truncated/mismatched rejected.
    let mut empty_03 = vec![0u8; 140];
    empty_03[138..140].copy_from_slice(&0u16.to_le_bytes());
    assert!(dispatcher
        .decode_s2c(&build_s2c_0x62(0x03, &empty_03))
        .is_ok());
    assert!(matches!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x03, &[0u8; 139])),
        Err(ProtocolError::LengthMismatch { .. })
    ));
    let mut bad_03 = vec![0u8; 140];
    bad_03[138..140].copy_from_slice(&1u16.to_le_bytes());
    assert!(matches!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x03, &bad_03)),
        Err(ProtocolError::LengthMismatch { .. })
    ));

    // Variable sub 0x25: empty count == 0 accepted, truncated/mismatched rejected.
    let mut empty_25 = vec![0u8; 169];
    empty_25[165..169].copy_from_slice(&0u32.to_le_bytes());
    assert!(dispatcher
        .decode_s2c(&build_s2c_0x62(0x25, &empty_25))
        .is_ok());
    assert!(matches!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x25, &[0u8; 168])),
        Err(ProtocolError::LengthMismatch { .. })
    ));
    let mut bad_25 = vec![0u8; 169];
    bad_25[165..169].copy_from_slice(&2u32.to_le_bytes());
    assert!(matches!(
        dispatcher.decode_s2c(&build_s2c_0x62(0x25, &bad_25)),
        Err(ProtocolError::LengthMismatch { .. })
    ));
}

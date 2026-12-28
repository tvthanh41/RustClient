use jx2_protocol::{
    split_s2c_tcp_frame, validate_c2s_frame, C2sActCdkGetAward, C2sActiveCode, C2sBaGuaSuit,
    C2sCleanEnhance2Room, C2sCollectionOper, C2sComposeSilingMountBegin,
    C2sComposeSilingMountCancel, C2sCountDownChoice, C2sDisassembleLeftPearl,
    C2sGestConventionOperation, C2sGestConventionRankOp, C2sIdentifyItem, C2sIdentifyLeftPearl,
    C2sInteractiveApply, C2sInteractiveClean, C2sInteractiveReply, C2sItemBeset, C2sItemCompose,
    C2sItemEnhance2, C2sLingShiCompose, C2sMailOperation, C2sNewTongHandler, C2sOpcode,
    C2sQuenchLeftPearl, C2sStoneEpurate, C2sStuffEpurate, C2sSwordCollectorClean,
    C2sSwordCollectorUpgrade, C2sTongChatSend, C2sTongCreatePayload, C2sTongSub0bPayload,
    C2sTongSub1cPayload, C2sViewEquip, ClientPacket, DecodePacket, EncodePacket, PacketLengthSpec,
    PacketReader, PacketWriter, ProtocolDispatcher, ProtocolError, S2cAntiAddictionSync,
    S2cAttributeSetSync, S2cGTaskNotify, S2cNotifyBig, S2cNpcBattleStateSync, S2cOpcode,
    S2cPlayerAttr2Sync, S2cPlayerFactionSync, S2cPlayerPkSubCmd, S2cPlayerPkSync,
    S2cPlayerSaveBlobSync, S2cServerGateMessageSync, S2cSubsystemDataSync, S2cTongBaseRefresh,
    S2cUiNoticeSync, ServerPacket,
};

const ENTER_WORLD_FRAME1: &[u8] = include_bytes!("fixtures/enter_world_frame1.bin");
const ENTER_WORLD_FRAME3: &[u8] = include_bytes!("fixtures/enter_world_frame3.bin");

fn roundtrip_s2c(pkt: &ServerPacket) -> ServerPacket {
    let mut disp = ProtocolDispatcher::new();
    let bytes = disp.encode_s2c(pkt).expect("encode_s2c");
    disp.decode_s2c(&bytes).expect("decode_s2c")
}

fn roundtrip_c2s(pkt: &ClientPacket) -> ClientPacket {
    let mut disp = ProtocolDispatcher::new();
    let bytes = disp.encode_c2s(pkt).expect("encode_c2s");
    validate_c2s_frame(&bytes).expect("encoded C2S frame must validate against opcode spec");
    disp.decode_c2s(&bytes).expect("decode_c2s")
}

#[test]
fn c2s_unverified_slots_validate_and_dispatch_as_raw_unknown() {
    let mut disp = ProtocolDispatcher::new();

    for op in [0x2fu8, 0x4e, 0x56, 0x70, 0x73] {
        let frame = vec![op, 7, 0, 0, 0, 0xaa, 0xbb, 0xcc];
        validate_c2s_frame(&frame).expect("variable u16 unverified C2S frame should validate");
        let decoded = disp.decode_c2s(&frame).expect("decode_c2s");
        assert!(
            matches!(decoded, ClientPacket::RawUnknown { opcode, .. } if opcode == op),
            "opcode 0x{op:02x} should decode as RawUnknown"
        );
    }

    for op in [0x66u8, 0x67, 0x68, 0x6a, 0x72] {
        let frame = [op, 7, 0, 0, 0, 0xaa, 0xbb, 0xcc];
        validate_c2s_frame(&frame).expect("variable u32 C2S frame should validate");
        assert!(matches!(
            validate_c2s_frame(&[op, 4, 0, 0, 0]),
            Err(ProtocolError::LengthMismatch {
                opcode,
                expected: 6,
                actual: 5,
            }) if opcode == op
        ));
        assert!(matches!(
            validate_c2s_frame(&[op, 0x05, 0x00, 0x01, 0x00, 0x00]),
            Err(ProtocolError::PacketTooLarge {
                actual: 65542,
                max: 65536,
            })
        ));
    }

    for (op, len) in [(0x4fu8, 9usize), (0x5d, 1), (0x5e, 33)] {
        assert_eq!(
            C2sOpcode::try_from(op).unwrap().length_spec(),
            PacketLengthSpec::Fixed(len)
        );
        let good = vec![op; len];
        assert!(matches!(
            disp.decode_c2s(&good).unwrap(),
            ClientPacket::RawUnknown { opcode, .. } if opcode == op
        ));
        let bad = vec![op; len + 1];
        assert!(matches!(
            disp.decode_c2s(&bad),
            Err(ProtocolError::LengthMismatch { opcode, .. }) if opcode == op
        ));
    }
}

#[test]
fn s2c_player_pk_sync_preserves_raw_fields_and_parses_all_subcmds() {
    let cases = [
        S2cPlayerPkSync::normal_mode(2, 5),
        S2cPlayerPkSync::invite_spar(0x01, 0x1234_5678),
        S2cPlayerPkSync::enmity(1, 0x00ab_cdef, Some("Khai".to_string())),
        S2cPlayerPkSync::enmity(2, 0x0011_2233, None),
        S2cPlayerPkSync::exercise(true, 0xdead_beef, Some("Spar".to_string())),
        S2cPlayerPkSync::exercise(false, 0x0000_0042, None),
        S2cPlayerPkSync::pk_value(17),
    ];

    for raw in cases {
        // Public fields `sub_cmd` + `payload` remain directly readable and intact.
        let sub_tag = raw.sub_cmd;
        assert!(!raw.payload.is_empty());

        let parsed_method = raw.parse_sub_cmd().expect("parse_sub_cmd");
        let parsed_fn = S2cPlayerPkSubCmd::parse(sub_tag, &raw.payload).expect("parse fn");
        assert_eq!(parsed_method, parsed_fn);
        assert_eq!(S2cPlayerPkSync::from_sub_cmd(&parsed_method), raw);

        let rt = roundtrip_s2c(&ServerPacket::PlayerPkSync(raw.clone()));
        assert_eq!(rt, ServerPacket::PlayerPkSync(raw));
    }

    // Unknown sub_cmd fallback preserves payload verbatim.
    let unknown = S2cPlayerPkSync {
        sub_cmd: 0x09,
        payload: vec![1, 2, 3],
    };
    assert_eq!(
        unknown.parse_sub_cmd().unwrap(),
        S2cPlayerPkSubCmd::Unknown {
            sub_cmd: 0x09,
            payload: vec![1, 2, 3],
        }
    );

    // Malformed lengths reject cleanly.
    assert!(matches!(
        S2cPlayerPkSubCmd::parse(1, &[0x01, 0x02]),
        Err(ProtocolError::LengthMismatch { .. })
    ));
    assert!(matches!(
        S2cPlayerPkSubCmd::parse(2, &[0x01, 0x02]),
        Err(ProtocolError::LengthMismatch {
            expected: 5,
            actual: 2,
            ..
        })
    ));
    assert!(matches!(
        S2cPlayerPkSubCmd::parse(2, &[0x01; 6]),
        Err(ProtocolError::LengthMismatch {
            expected: 5,
            actual: 6,
            ..
        })
    ));
    assert!(matches!(
        S2cPlayerPkSubCmd::parse(5, &[]),
        Err(ProtocolError::LengthMismatch { .. })
    ));
}

#[test]
fn new_s2c_packets_roundtrip_and_validate_lengths() {
    let blob = [0x5au8; 1024];
    let blob_pkt = S2cPlayerSaveBlobSync::new(2, 12, blob);
    assert_eq!(blob_pkt.active_slice(), &[0x5au8; 12]);
    assert_eq!(
        S2cPlayerSaveBlobSync::new(0, 9999, blob)
            .active_slice()
            .len(),
        1024
    );

    let gtask = S2cGTaskNotify {
        param_a: 3,
        param_b: 7,
        param_c: 0x1234,
        param_d: 0x89ab_cdef,
    };
    let gtask_via_attr2 = S2cPlayerAttr2Sync {
        sub_type: S2cGTaskNotify::SUB_TYPE,
        val1: 0x1234_0703u32 as i32,
        val2: 0x89ab_cdefu32 as i32,
    };
    assert_eq!(S2cGTaskNotify::from_attr2(&gtask_via_attr2), gtask);

    let entry = [0x33u8; 68];
    let packets = vec![
        ServerPacket::PlayerFactionSync(S2cPlayerFactionSync::new(4)),
        ServerPacket::NpcBattleStateSync(S2cNpcBattleStateSync::new(0x0102_0304, 1)),
        ServerPacket::NotifyBig(S2cNotifyBig {
            data_16: *b"0123456789abcdef",
            param1: 0x1122_3344,
            param2: 0x5566,
            reserved_17: [0x01, 0x02],
        }),
        ServerPacket::AttributeSetSync(S2cAttributeSetSync::new(42, 0x101, -99)),
        ServerPacket::TongBaseRefresh(S2cTongBaseRefresh),
        ServerPacket::ServerGateMessageSync(Box::new(S2cServerGateMessageSync::Sub0 {
            prefix_17: [0x11; 17],
            b1: 2,
            b2: 3,
            w3: 0x4455,
            tail: vec![0x99],
        })),
        ServerPacket::ServerGateMessageSync(Box::new(S2cServerGateMessageSync::Sub1 {
            value: 1,
            tail: vec![],
        })),
        ServerPacket::ServerGateMessageSync(Box::new(S2cServerGateMessageSync::Sub2 {
            value: 2,
            tail: vec![0x0a],
        })),
        ServerPacket::ServerGateMessageSync(Box::new(S2cServerGateMessageSync::Sub3 {
            value: 0xff,
            tail: vec![],
        })),
        ServerPacket::ServerGateMessageSync(Box::new(S2cServerGateMessageSync::Unknown {
            sub_cmd: -1,
            payload: vec![0x12, 0x34],
        })),
        ServerPacket::ServerGateMessageSync(Box::new(S2cServerGateMessageSync::Unknown {
            sub_cmd: 9,
            payload: vec![],
        })),
        ServerPacket::AntiAddictionSync(S2cAntiAddictionSync::new(1, 3600, 7200)),
        ServerPacket::PlayerSaveBlobSync(Box::new(blob_pkt)),
        ServerPacket::SubsystemDataSync(Box::new(S2cSubsystemDataSync {
            subsystem_id: 2,
            entry_count: 1,
            entries: vec![entry],
            tail: vec![0xab, 0xcd],
        })),
        ServerPacket::UiNoticeSync(S2cUiNoticeSync {
            text: "NoticeBanner".to_string(),
            param1: 100,
            param2: 200,
        }),
        ServerPacket::GTaskNotify(gtask),
    ];

    for pkt in packets {
        assert_eq!(roundtrip_s2c(&pkt), pkt);
    }

    // S2C 0x80 sub 1..=3 requires at least 7 bytes even though Unknown allows 6 bytes.
    let short_gate_sub1 = [S2cOpcode::ServerGateMessageSync as u8, 5, 0, 0, 0, 1];
    assert!(matches!(
        ProtocolDispatcher::new().decode_s2c(&short_gate_sub1),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x80,
            expected: 7,
            actual: 6,
        })
    ));

    // S2cSubsystemDataSync rejects mismatched entry_count on encode.
    let mut bad_subsys_writer = PacketWriter::new();
    assert!(matches!(
        S2cSubsystemDataSync {
            subsystem_id: 1,
            entry_count: 2,
            entries: vec![entry],
            tail: vec![],
        }
        .encode(&mut bad_subsys_writer),
        Err(ProtocolError::InvalidField(_))
    ));

    // Wrong fixed lengths must error on decode.
    let mut disp = ProtocolDispatcher::new();
    for (op, good_len) in [
        (S2cOpcode::PlayerFactionSync as u8, 2),
        (S2cOpcode::NpcBattleStateSync as u8, 6),
        (S2cOpcode::NotifyBig as u8, 25),
        (S2cOpcode::AttributeSetSync as u8, 13),
        (S2cOpcode::TongBaseRefresh as u8, 1),
        (S2cOpcode::AntiAddictionSync as u8, 13),
        (S2cOpcode::UiNoticeSync as u8, 41),
    ] {
        let bad = vec![op; good_len + 1];
        assert!(
            disp.decode_s2c(&bad).is_err(),
            "op 0x{op:02x} oversized must fail"
        );
    }
}

#[test]
fn live_enter_world_frames_decode_all_newly_typed_opcodes_without_unknowns() {
    let mut disp = ProtocolDispatcher::new();

    let f1 = split_s2c_tcp_frame(ENTER_WORLD_FRAME1);
    assert_eq!(f1.error, None);
    let mut save_blob_count = 0usize;
    for raw in f1.packets {
        let pkt = disp.decode_s2c(raw).expect("frame1 subpacket decode");
        if matches!(pkt, ServerPacket::PlayerSaveBlobSync(_)) {
            save_blob_count += 1;
            let reencoded = disp.encode_s2c(&pkt).expect("re-encode save blob");
            assert_eq!(reencoded.as_ref(), raw);
        }
    }
    assert_eq!(save_blob_count, 5);

    let f3 = split_s2c_tcp_frame(ENTER_WORLD_FRAME3);
    assert_eq!(f3.error, None);
    let mut saw_battle_state = false;
    let mut saw_tong_refresh = false;
    let mut saw_gate_sub3 = false;
    let mut saw_subsystem = false;
    let mut saw_ui_notice = false;

    for raw in f3.packets {
        let pkt = disp.decode_s2c(raw).expect("frame3 subpacket decode");
        match &pkt {
            ServerPacket::NpcBattleStateSync(_) => saw_battle_state = true,
            ServerPacket::TongBaseRefresh(_) => saw_tong_refresh = true,
            ServerPacket::ServerGateMessageSync(gate)
                if matches!(gate.as_ref(), S2cServerGateMessageSync::Sub3 { .. }) =>
            {
                saw_gate_sub3 = true
            }
            ServerPacket::SubsystemDataSync(_) => saw_subsystem = true,
            ServerPacket::UiNoticeSync(_) => saw_ui_notice = true,
            _ => {}
        }
        if matches!(
            pkt,
            ServerPacket::NpcBattleStateSync(_)
                | ServerPacket::TongBaseRefresh(_)
                | ServerPacket::ServerGateMessageSync(_)
                | ServerPacket::SubsystemDataSync(_)
                | ServerPacket::UiNoticeSync(_)
        ) {
            let reencoded = disp.encode_s2c(&pkt).expect("re-encode frame3 new packet");
            assert_eq!(
                reencoded.as_ref(),
                raw,
                "exact wire roundtrip for opcode 0x{:02x}",
                raw[0]
            );
        }
    }

    assert!(saw_battle_state);
    assert!(saw_tong_refresh);
    assert!(saw_gate_sub3);
    assert!(saw_subsystem);
    assert!(saw_ui_notice);
    assert_eq!(disp.stats().unknown_s2c_opcodes, 0);
}

#[test]
fn new_c2s_packets_roundtrip_and_validate_lengths() {
    let packets = vec![
        ClientPacket::ItemBeset(C2sItemBeset {
            param1: 1,
            param2: 2,
            param3: 3,
            param4: 4,
        }),
        ClientPacket::IdentifyItem(C2sIdentifyItem { item_id: 9001 }),
        ClientPacket::ItemCompose(C2sItemCompose {
            param_lo: 12,
            param_hi: 34,
        }),
        ClientPacket::ItemEnhance2(C2sItemEnhance2 { param: 5 }),
        ClientPacket::CleanEnhance2Room(C2sCleanEnhance2Room {
            param1: 1,
            param2: 0x2233,
        }),
        ClientPacket::StoneEpurate(C2sStoneEpurate {
            param1: 10,
            param2: 20,
            param3: 30,
        }),
        ClientPacket::StuffEpurate(C2sStuffEpurate {
            param1: 1,
            param2: 2,
            param3: 3,
        }),
        ClientPacket::ViewEquip(C2sViewEquip {
            target_npc_id: 0x0012_3456,
        }),
        ClientPacket::InteractiveApply(C2sInteractiveApply {
            kind: -1,
            target_id: 777,
        }),
        ClientPacket::InteractiveReply(C2sInteractiveReply {
            reply: 1,
            target_id: 888,
        }),
        ClientPacket::InteractiveClean(C2sInteractiveClean),
        ClientPacket::LingShiCompose(Box::new(C2sLingShiCompose {
            item_ids: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
        })),
        ClientPacket::CountDownChoice(C2sCountDownChoice {
            choice: 2,
            param: 99,
        }),
        ClientPacket::BaGuaSuit(Box::new(C2sBaGuaSuit::Sub0 {
            param: 7,
            padding: [0u8; 60],
        })),
        ClientPacket::BaGuaSuit(Box::new(C2sBaGuaSuit::Sub1 {
            padding: [0x11u8; 64],
        })),
        ClientPacket::BaGuaSuit(Box::new(C2sBaGuaSuit::Sub2 {
            reserved_02: 0,
            params: [1, 2, 3, 4],
            reserved_16: 0,
            item_ids: [10; 10],
        })),
        ClientPacket::BaGuaSuit(Box::new(C2sBaGuaSuit::Unknown {
            sub_cmd: 9,
            payload: [0xaa; 64],
        })),
        ClientPacket::SwordCollectorUpgrade(C2sSwordCollectorUpgrade),
        ClientPacket::SwordCollectorClean(C2sSwordCollectorClean),
        ClientPacket::GestConventionOperation(C2sGestConventionOperation { op: 3, param: 44 }),
        ClientPacket::GestConventionRankOp(C2sGestConventionRankOp {
            op: 1,
            param1: 2,
            param2: 3,
            param3: 4,
        }),
        ClientPacket::ComposeSilingMountBegin(C2sComposeSilingMountBegin),
        ClientPacket::ComposeSilingMountCancel(C2sComposeSilingMountCancel),
        ClientPacket::CollectionOper(Box::new(C2sCollectionOper {
            sub_cmd: 2,
            mode: 1,
            target_id: 555,
            extra_flag: 0,
            tail_32: [0u8; 32],
        })),
        ClientPacket::MailOperation(Box::new(C2sMailOperation::SendRaw {
            data: vec![1, 2, 3, 4, 5],
        })),
        ClientPacket::MailOperation(Box::new(C2sMailOperation::Action {
            sub_cmd: 4,
            target_name: "MailUser".to_string(),
            param1: 10,
            param2: 20,
        })),
        ClientPacket::MailOperation(Box::new(C2sMailOperation::Unknown {
            sub_cmd: 12,
            payload: vec![0xde, 0xad],
        })),
        ClientPacket::IdentifyLeftPearl(C2sIdentifyLeftPearl { item_id: 111 }),
        ClientPacket::QuenchLeftPearl(C2sQuenchLeftPearl { item_id: 222 }),
        ClientPacket::DisassembleLeftPearl(C2sDisassembleLeftPearl {
            item_ids: vec![101, 102, 103],
        }),
        ClientPacket::ActCdkGetAward(C2sActCdkGetAward { param: 12345 }),
        ClientPacket::ActiveCode(C2sActiveCode {
            code: "VIP-2026-CODE".to_string(),
        }),
    ];

    for pkt in packets {
        assert_eq!(roundtrip_c2s(&pkt), pkt);
    }

    // C2sMailOperation::Action rejects invalid sub_cmd on encode.
    let mut mail_writer = PacketWriter::new();
    assert!(matches!(
        C2sMailOperation::Action {
            sub_cmd: 1,
            target_name: "MailUser".to_string(),
            param1: 0,
            param2: 0,
        }
        .encode(&mut mail_writer),
        Err(ProtocolError::InvalidSubOpcode {
            opcode: 0x69,
            sub_opcode: 1,
        })
    ));

    // Invalid fixed lengths reject cleanly.
    let mut disp = ProtocolDispatcher::new();
    for (op, good_len) in [
        (C2sOpcode::ItemBeset as u8, 17),
        (C2sOpcode::ViewEquip as u8, 5),
        (C2sOpcode::BaGuaSuit as u8, 66),
        (C2sOpcode::CollectionOper as u8, 40),
        (C2sOpcode::ActiveCode as u8, 33),
    ] {
        let bad = vec![op; good_len - 1];
        assert!(
            disp.decode_c2s(&bad).is_err(),
            "op 0x{op:02x} truncated must fail"
        );
    }

    // Truncated C2sDisassembleLeftPearl claiming 2 items in a 10-byte frame must fail.
    let mut bad_pearl = PacketWriter::new();
    bad_pearl.write_u8(C2sOpcode::DisassembleLeftPearl as u8);
    bad_pearl.write_u32_le(9);
    bad_pearl.write_u32_le(2);
    bad_pearl.write_u8(0);
    let mut r = PacketReader::new(bad_pearl.as_slice());
    assert!(matches!(
        C2sDisassembleLeftPearl::decode(&mut r),
        Err(ProtocolError::LengthMismatch { .. })
    ));
}

#[test]
fn c2s_new_tong_handler_all_20_new_sub_commands_roundtrip() {
    let variants = vec![
        C2sNewTongHandler::CreateTong(Box::new(C2sTongCreatePayload {
            tong_name: "ThienLong".to_string(),
            faction_or_title: "ThieuLam".to_string(),
            declaration: "Unity".to_string(),
        })),
        C2sNewTongHandler::QueryTongInfoList {
            param1: 1,
            param2: 2,
        },
        C2sNewTongHandler::ApplyAddTong { param: 0x1122_3344 },
        C2sNewTongHandler::AgreeAddTong {
            param1: 10,
            param2: 20,
        },
        C2sNewTongHandler::AppointMember(Box::new(C2sTongSub0bPayload {
            name_a: "Alice".to_string(),
            name_b: "Bob".to_string(),
            str_a: "RoleA".to_string(),
            str_b: "RoleB".to_string(),
            param1: 1,
            param2: 2,
            param3: 3,
            param4: 4,
        })),
        C2sNewTongHandler::MasterDemise {
            target_name: "CharC".to_string(),
            param: 55,
        },
        C2sNewTongHandler::SetDutyAgent {
            target_name: "CharF".to_string(),
            param: 66,
        },
        C2sNewTongHandler::RemoveDutyAgent,
        C2sNewTongHandler::DismissTong,
        C2sNewTongHandler::QueryBaseByHash {
            tong_hash: 0xabcd_1234,
        },
        C2sNewTongHandler::PutResToTong {
            entries: vec![(1, 100), (2, 200)],
        },
        C2sNewTongHandler::GetResFromTong {
            entries: vec![(3, 300)],
        },
        C2sNewTongHandler::TransResTongToCity {
            entries: vec![(4, 400), (5, 500)],
        },
        C2sNewTongHandler::TransResCityToTong {
            entries: vec![(6, 600)],
        },
        C2sNewTongHandler::QueryCompList {
            flag: 1,
            param: 777,
        },
        C2sNewTongHandler::QueryCityList {
            param1: 12,
            param2: 34,
        },
        C2sNewTongHandler::ViewTongInfo { param: 888 },
        C2sNewTongHandler::ModifyMemberTitle(Box::new(C2sTongSub1cPayload {
            str_a: "Left".to_string(),
            str_b: "Right".to_string(),
            param1: 11,
            param2: 22,
        })),
        C2sNewTongHandler::QueryTotemMaterial,
        C2sNewTongHandler::TotemButtonClick { param: 999 },
    ];

    for v in variants {
        let pkt = ClientPacket::NewTongHandler(v);
        assert_eq!(roundtrip_c2s(&pkt), pkt);
    }

    // PutResToTong with 0 entries or >2 entries must fail encode.
    let mut w = PacketWriter::new();
    assert!(C2sNewTongHandler::PutResToTong { entries: vec![] }
        .encode(&mut w)
        .is_err());
    assert!(C2sNewTongHandler::PutResToTong {
        entries: vec![(1, 1), (2, 2), (3, 3)],
    }
    .encode(&mut w)
    .is_err());
}

#[test]
fn c2s_0x48_all_31_sub_commands_covered() {
    let mut sub_opcodes = [
        C2sNewTongHandler::CREATE_TONG_SUB,
        C2sNewTongHandler::QUERY_TONG_INFO_LIST_SUB,
        C2sNewTongHandler::QUERY_MEMBER_LIST_SUB,
        C2sNewTongHandler::QUERY_RULE_SUB,
        C2sNewTongHandler::QUERY_NOTICE_SUB,
        C2sNewTongHandler::FETCH_RELAY_LIST_SUB,
        C2sNewTongHandler::APPLY_ADD_TONG_SUB,
        C2sNewTongHandler::AGREE_ADD_TONG_SUB,
        C2sNewTongHandler::KICK_MEMBER_SUB,
        C2sNewTongHandler::LEAVE_GUILD_SUB,
        C2sNewTongHandler::APPOINT_MEMBER_SUB,
        C2sNewTongHandler::MASTER_DEMISE_SUB,
        C2sNewTongHandler::UPDATE_RULE_SUB,
        C2sNewTongHandler::POST_NOTICE_SUB,
        C2sNewTongHandler::SET_DUTY_AGENT_SUB,
        C2sNewTongHandler::REMOVE_DUTY_AGENT_SUB,
        C2sNewTongHandler::DISMISS_TONG_SUB,
        C2sTongChatSend::SUB_OPCODE,
        C2sNewTongHandler::QUERY_BASE_BY_HASH_SUB,
        C2sNewTongHandler::PUT_RES_TO_TONG_SUB,
        C2sNewTongHandler::GET_RES_FROM_TONG_SUB,
        C2sNewTongHandler::TRANS_RES_TONG_TO_CITY_SUB,
        C2sNewTongHandler::TRANS_RES_CITY_TO_TONG_SUB,
        C2sNewTongHandler::QUERY_COMP_LIST_SUB,
        C2sNewTongHandler::QUERY_CITY_LIST_SUB,
        C2sNewTongHandler::VIEW_TONG_INFO_SUB,
        C2sNewTongHandler::REFRESH_BASE_INFO_SUB,
        C2sNewTongHandler::MODIFY_MEMBER_TITLE_SUB,
        C2sNewTongHandler::QUERY_ALL_EVENTS_SUB,
        C2sNewTongHandler::QUERY_TOTEM_MATERIAL_SUB,
        C2sNewTongHandler::TOTEM_BUTTON_CLICK_SUB,
    ];
    sub_opcodes.sort_unstable();
    assert_eq!(sub_opcodes.as_slice(), (0x01..=0x1f).collect::<Vec<_>>());
}

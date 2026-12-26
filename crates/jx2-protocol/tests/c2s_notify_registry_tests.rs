use jx2_protocol::{
    C2sNotify, C2sNotifyEnvelope, C2sNotifySubKind, C2sNotifySubOpcode, C2sNpcRequest,
    C2sObjStateRequest, C2sRepairItem, C2sSellItem, C2sUseItem, ClientPacket, DecodePacket,
    PacketReader, ProtocolDispatcher, ProtocolError,
};

#[test]
fn test_c2s_notify_registry_all_111_slots_and_counts() {
    let all: Vec<C2sNotifySubOpcode> = C2sNotifySubOpcode::all().collect();
    assert_eq!(all.len(), 111);
    assert_eq!(all.len(), C2sNotifySubOpcode::COUNT);

    for (expected_raw, sub) in (0..=C2sNotifySubOpcode::MAX_RAW).zip(all.iter().copied()) {
        assert_eq!(sub.raw(), expected_raw);
        let parsed = C2sNotifySubOpcode::try_from(expected_raw).expect("valid sub-opcode");
        assert_eq!(parsed, sub);
    }

    assert_eq!(
        C2sNotifySubOpcode::try_from(0x6f),
        Err(ProtocolError::InvalidSubOpcode {
            opcode: 0x26,
            sub_opcode: 0x6f,
        })
    );
    assert_eq!(
        C2sNotifySubOpcode::try_from(0xff),
        Err(ProtocolError::InvalidSubOpcode {
            opcode: 0x26,
            sub_opcode: 0xff,
        })
    );

    let mut server_noop = Vec::new();
    let mut dedicated = Vec::new();
    let mut mapped = Vec::new();
    let mut active_unwired = Vec::new();
    let mut active_total = 0usize;

    for sub in all {
        if sub.is_active() {
            active_total += 1;
        }
        match sub.kind() {
            C2sNotifySubKind::ServerNoOp => server_noop.push(sub.raw()),
            C2sNotifySubKind::DedicatedStruct => dedicated.push(sub.raw()),
            C2sNotifySubKind::MappedNotify => mapped.push(sub.raw()),
            C2sNotifySubKind::ActiveUnwired => active_unwired.push(sub.raw()),
        }
    }

    assert_eq!(server_noop, vec![0x09, 0x0a, 0x0b, 0x13]);
    assert_eq!(
        dedicated,
        vec![0x00, 0x02, 0x04, 0x08, 0x0c, 0x10, 0x11, 0x12]
    );
    assert_eq!(mapped.len(), 23);
    assert!(mapped.contains(&C2sNotify::SUB_IB_SHOP_REQUEST_PAGE));
    assert!(mapped.contains(&C2sNotify::SUB_IB_SHOP_REQUEST_SORTS));
    assert_eq!(active_unwired.len(), 76);
    assert_eq!(active_total, 107);
}

#[test]
fn test_c2s_notify_centralized_and_verified_builders_roundtrip() {
    let mut dispatcher = ProtocolDispatcher::new();
    let cases: [(C2sNotify, u8, u32); 16] = [
        (C2sNotify::level_up(), 0x06, 0),
        (C2sNotify::request_obj_sync(0x0102_0304), 0x08, 0x0102_0304),
        (C2sNotify::stat_resync(), 0x0e, 0),
        (C2sNotify::enhance_normal(0x1111_2222), 0x0f, 0x1111_2222),
        (C2sNotify::life_skill_op(0x0001_002a), 0x26, 0x0001_002a),
        (C2sNotify::enhance_mode_1(0x2222_3333), 0x2b, 0x2222_3333),
        (C2sNotify::enhance_mode_2(0x3333_4444), 0x2c, 0x3333_4444),
        (C2sNotify::enhance_neg_1(0x4444_5555), 0x2d, 0x4444_5555),
        (C2sNotify::enhance_neg_3(0x5555_6666), 0x48, 0x5555_6666),
        (C2sNotify::enhance_neg_4(0x6666_7777), 0x49, 0x6666_7777),
        (C2sNotify::enhance_mode_3(0x7777_8888), 0x4c, 0x7777_8888),
        (C2sNotify::equip_recycle(0x8888_9999), 0x4d, 0x8888_9999),
        (C2sNotify::battlefield_score_refresh(), 0x50, 0),
        (C2sNotify::charm_query(0xabcd, 0x1234), 0x65, 0xabcd_1234),
        (C2sNotify::fight_team_notify(0x99aa_bbcc), 0x68, 0x99aa_bbcc),
        (
            C2sNotify::wanted_boss_notify(0xddee_ff00),
            0x6a,
            0xddee_ff00,
        ),
    ];

    for (pkt, expected_sub, expected_param) in cases {
        assert_eq!(pkt.sub_opcode, expected_sub);
        assert_eq!(pkt.param, expected_param);
        assert!(pkt.sub_opcode_enum().is_ok());

        let wire = dispatcher
            .encode_c2s(&ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)))
            .expect("encode C2sNotify");
        assert_eq!(wire.len(), 6);
        let p = expected_param.to_le_bytes();
        assert_eq!(&wire[..], &[0x26, expected_sub, p[0], p[1], p[2], p[3]]);

        let decoded = dispatcher.decode_c2s(&wire).expect("decode C2sNotify");
        let expected_decoded = if expected_sub == C2sObjStateRequest::SUB_OPCODE {
            ClientPacket::ObjStateRequest(C2sObjStateRequest {
                obj_id: expected_param,
            })
        } else {
            ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt))
        };
        assert_eq!(decoded, expected_decoded);
    }

    assert_eq!(
        dispatcher.decode_c2s(&[0x26, 0x06, 0, 0, 0]),
        Err(ProtocolError::UnexpectedEof {
            expected: 6,
            actual: 5,
        })
    );
    assert_eq!(
        C2sNotify::decode(&mut PacketReader::new(&[0x25, 0x06, 0, 0, 0, 0])),
        Err(ProtocolError::UnknownC2sOpcode(0x25))
    );
}

#[test]
fn test_c2s_notify_all_77_active_unwired_roundtrip_and_dedicated_structs_preserved() {
    let mut dispatcher = ProtocolDispatcher::new();
    let active_unwired: Vec<C2sNotifySubOpcode> = C2sNotifySubOpcode::all()
        .filter(|sub| sub.kind() == C2sNotifySubKind::ActiveUnwired)
        .collect();
    assert_eq!(active_unwired.len(), 76);

    let param = 0x1122_3344u32;
    for sub in active_unwired {
        let pkt = C2sNotify::from_sub(sub, param);
        let wire = dispatcher
            .encode_c2s(&ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt)))
            .expect("encode active unwired");
        assert_eq!(wire.len(), 6);
        assert_eq!(&wire[..], &[0x26, sub.raw(), 0x44, 0x33, 0x22, 0x11]);

        let decoded = dispatcher.decode_c2s(&wire).expect("decode active unwired");
        assert_eq!(
            decoded,
            ClientPacket::Notify(C2sNotifyEnvelope::Standard(pkt))
        );
    }

    let dedicated_cases = [
        (C2sNpcRequest::SUB_OPCODE, "NpcRequest"),
        (C2sObjStateRequest::SUB_OPCODE, "ObjStateRequest"),
        (C2sUseItem::SUB_OPCODE, "UseItem"),
        (C2sSellItem::SUB_OPCODE, "SellItem"),
        (C2sRepairItem::SUB_NORMAL, "RepairItem"),
        (C2sRepairItem::SUB_SPECIAL_MODE_1, "RepairItem"),
        (C2sRepairItem::SUB_SPECIAL_MODE_2_OR_4, "RepairItem"),
        (C2sRepairItem::SUB_SPECIAL_MODE_3, "RepairItem"),
    ];
    for (sub_raw, expected_variant) in dedicated_cases {
        let sub = C2sNotifySubOpcode::try_from(sub_raw).expect("valid dedicated sub");
        assert_eq!(sub.kind(), C2sNotifySubKind::DedicatedStruct);

        let wire = [0x26, sub_raw, 0x01, 0x02, 0x00, 0x01];
        let decoded = dispatcher
            .decode_c2s(&wire)
            .expect("decode dedicated struct");
        match (expected_variant, decoded) {
            ("NpcRequest", ClientPacket::NpcRequest(_))
            | ("ObjStateRequest", ClientPacket::ObjStateRequest(_))
            | ("UseItem", ClientPacket::UseItem(_))
            | ("SellItem", ClientPacket::SellItem(_))
            | ("RepairItem", ClientPacket::RepairItem(_)) => {}
            other => panic!("unexpected decode for sub 0x{sub_raw:02x}: {other:?}"),
        }
    }
}

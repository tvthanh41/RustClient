use jx2_protocol::{
    DecodePacket, PacketReader, ProtocolDispatcher, ProtocolError, S2cNotifyBig,
    S2cNpcBattleStateSync, S2cPlayerCharmSync, S2cPlayerRebornSync, S2cPlayerSaveBlobSync,
    S2cServerGateMessageSync, S2cSubsystemDataSync, S2cSubsystemRecord, S2cUiNoticeSync,
    ServerPacket,
};

fn assert_roundtrip(dispatcher: &mut ProtocolDispatcher, pkt: &ServerPacket) -> Vec<u8> {
    let raw = dispatcher.encode_s2c(pkt).expect("encode_s2c");
    let decoded = dispatcher.decode_s2c(&raw).expect("decode_s2c");
    assert_eq!(&decoded, pkt);
    raw.to_vec()
}

fn assert_fixed_len_mismatch<T: DecodePacket + std::fmt::Debug>(opcode: u8, expected: usize) {
    for actual in [expected - 1, expected + 1] {
        let mut frame = vec![0u8; actual];
        frame[0] = opcode;
        let err = T::decode(&mut PacketReader::new(&frame))
            .expect_err("expected LengthMismatch for non-exact fixed frame");
        assert!(
            matches!(
                err,
                ProtocolError::LengthMismatch {
                    opcode: op,
                    expected: exp,
                    actual: act,
                } if op == opcode && exp == expected && act == actual
            ),
            "opcode 0x{opcode:02x} actual {actual}: got {err:?}"
        );
    }
}

fn var_frame(opcode: u8, declared_total_len: usize, actual_buf_len: usize, sub: u8) -> Vec<u8> {
    let mut frame = vec![0u8; actual_buf_len];
    frame[0] = opcode;
    if actual_buf_len >= 5 {
        let wlen = (declared_total_len as u32).saturating_sub(1);
        frame[1..5].copy_from_slice(&wlen.to_le_bytes());
    }
    if actual_buf_len >= 6 {
        frame[5] = sub;
    }
    frame
}

#[test]
fn test_opaque_tail_eight_opcodes_roundtrip_via_dispatcher() {
    let mut dispatcher = ProtocolDispatcher::new();

    // 0x4c
    assert_roundtrip(
        &mut dispatcher,
        &ServerPacket::NpcBattleStateSync(S2cNpcBattleStateSync::new(0x1122_3344, 1)),
    );

    // 0x55
    assert_roundtrip(
        &mut dispatcher,
        &ServerPacket::NotifyBig(S2cNotifyBig {
            data_16: [0x10; 16],
            param1: 0xdead_beef,
            param2: 0x1234,
            reserved_17: [0xaa, 0xbb],
        }),
    );

    // 0x80 Sub0..=Sub3
    let gate_packets = [
        ServerPacket::ServerGateMessageSync(Box::new(S2cServerGateMessageSync::Sub0 {
            prefix_17: [7u8; 17],
            b1: 1,
            b2: 2,
            w3: 0x0304,
            tail: vec![9, 10],
        })),
        ServerPacket::ServerGateMessageSync(Box::new(S2cServerGateMessageSync::Sub1 {
            value: 11,
            tail: vec![1],
        })),
        ServerPacket::ServerGateMessageSync(Box::new(S2cServerGateMessageSync::Sub2 {
            value: 22,
            tail: Vec::new(),
        })),
        ServerPacket::ServerGateMessageSync(Box::new(S2cServerGateMessageSync::Sub3 {
            value: 0xff,
            tail: vec![2, 3],
        })),
    ];
    for pkt in &gate_packets {
        assert_roundtrip(&mut dispatcher, pkt);
    }

    // 0x87 non-zero 62-byte tail
    let mut reborn_tail = [0u8; 62];
    for (i, b) in reborn_tail.iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(3).wrapping_add(1);
    }
    assert_roundtrip(
        &mut dispatcher,
        &ServerPacket::PlayerRebornSync(Box::new(S2cPlayerRebornSync {
            reborn_hi: 5,
            cultural_hi: 2,
            tail: reborn_tail,
        })),
    );

    // 0x92 1024-byte data
    let mut save_data = [0u8; 1024];
    save_data[..4].copy_from_slice(b"SAVE");
    save_data[1023] = 0x7f;
    assert_roundtrip(
        &mut dispatcher,
        &ServerPacket::PlayerSaveBlobSync(Box::new(S2cPlayerSaveBlobSync::new(2, 4, save_data))),
    );

    // 0x9b typed 68-byte record
    let mut rec_name = [0u8; 66];
    rec_name[0..4].copy_from_slice(b"Test");
    let rec = S2cSubsystemRecord {
        name: rec_name,
        kind_or_tag: 0x1234,
    };
    let raw_rec = rec.to_raw();
    assert_eq!(S2cSubsystemRecord::from_raw(&raw_rec), rec);
    assert_eq!(&raw_rec[66..68], &0x1234u16.to_le_bytes());
    let sub_pkt = S2cSubsystemDataSync {
        subsystem_id: 3,
        entry_count: 1,
        entries: vec![raw_rec],
        tail: vec![0x55],
    };
    assert_eq!(sub_pkt.decoded_records(), vec![rec]);
    let sub_raw = assert_roundtrip(
        &mut dispatcher,
        &ServerPacket::SubsystemDataSync(Box::new(sub_pkt.clone())),
    );
    match dispatcher.decode_s2c(&sub_raw).expect("decode 0x9b") {
        ServerPacket::SubsystemDataSync(decoded) => {
            let records = decoded.decoded_records();
            assert_eq!(records.len(), 1);
            assert_eq!(&records[0].name[0..4], b"Test");
            assert_eq!(records[0].kind_or_tag, 0x1234);
        }
        other => panic!("expected SubsystemDataSync, got {other:?}"),
    }

    // 0x9d
    assert_roundtrip(
        &mut dispatcher,
        &ServerPacket::UiNoticeSync(S2cUiNoticeSync {
            text: "Notice".to_string(),
            param1: 123,
            param2: 456,
        }),
    );

    // 0xa4 exact wire offsets
    let charm_pkt = S2cPlayerCharmSync {
        values: [0x0102_0304, 0x0506_0708, 0x090a_0b0c],
        reserved: [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88],
        charm: 0x1234_5678,
        tail_value: 0x0000_03e7,
    };
    let charm_raw = assert_roundtrip(&mut dispatcher, &ServerPacket::PlayerCharmSync(charm_pkt));
    assert_eq!(charm_raw.len(), 29);
    assert_eq!(charm_raw[0], 0xa4);
    assert_eq!(&charm_raw[0x01..0x05], &0x0102_0304i32.to_le_bytes());
    assert_eq!(&charm_raw[0x05..0x09], &0x0506_0708i32.to_le_bytes());
    assert_eq!(&charm_raw[0x09..0x0d], &0x090a_0b0ci32.to_le_bytes());
    assert_eq!(&charm_raw[0x0d..0x15], &charm_pkt.reserved);
    assert_eq!(&charm_raw[0x15..0x19], &0x1234_5678i32.to_le_bytes());
    assert_eq!(&charm_raw[0x19..0x1d], &0x0000_03e7i32.to_le_bytes());
}

#[test]
fn test_opaque_tail_rejects_malformed_lengths() {
    assert_fixed_len_mismatch::<S2cNpcBattleStateSync>(S2cNpcBattleStateSync::OPCODE, 6);
    assert_fixed_len_mismatch::<S2cNotifyBig>(S2cNotifyBig::OPCODE, 25);
    assert_fixed_len_mismatch::<S2cPlayerRebornSync>(S2cPlayerRebornSync::OPCODE, 65);
    assert_fixed_len_mismatch::<S2cPlayerSaveBlobSync>(S2cPlayerSaveBlobSync::OPCODE, 1028);
    assert_fixed_len_mismatch::<S2cUiNoticeSync>(S2cUiNoticeSync::OPCODE, 41);
    assert_fixed_len_mismatch::<S2cPlayerCharmSync>(S2cPlayerCharmSync::OPCODE, 29);

    // 0x80: buffer shorter than declared total_len -> UnexpectedEof
    let trunc_80 = var_frame(S2cServerGateMessageSync::OPCODE, 27, 10, 0);
    assert!(matches!(
        S2cServerGateMessageSync::decode(&mut PacketReader::new(&trunc_80)),
        Err(ProtocolError::UnexpectedEof { .. })
    ));

    // 0x80: undersized wLength (< 6) -> LengthMismatch
    let short_80 = var_frame(S2cServerGateMessageSync::OPCODE, 5, 5, 0);
    assert!(matches!(
        S2cServerGateMessageSync::decode(&mut PacketReader::new(&short_80)),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x80,
            expected: 6,
            actual: 5,
        })
    ));

    // 0x80: Sub0 total_len < 27 -> LengthMismatch
    let short_sub0 = var_frame(S2cServerGateMessageSync::OPCODE, 26, 26, 0);
    assert!(matches!(
        S2cServerGateMessageSync::decode(&mut PacketReader::new(&short_sub0)),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x80,
            expected: 27,
            actual: 26,
        })
    ));

    // 0x80: Sub1..=3 total_len < 7 -> LengthMismatch
    for sub in 1..=3u8 {
        let short_sub = var_frame(S2cServerGateMessageSync::OPCODE, 6, 6, sub);
        assert!(matches!(
            S2cServerGateMessageSync::decode(&mut PacketReader::new(&short_sub)),
            Err(ProtocolError::LengthMismatch {
                opcode: 0x80,
                expected: 7,
                actual: 6,
            })
        ));
    }

    // 0x9b: buffer shorter than declared total_len -> UnexpectedEof
    let trunc_9b = var_frame(S2cSubsystemDataSync::OPCODE, 75, 10, 0);
    assert!(matches!(
        S2cSubsystemDataSync::decode(&mut PacketReader::new(&trunc_9b)),
        Err(ProtocolError::UnexpectedEof { .. })
    ));

    // 0x9b: undersized wLength (< 7) -> LengthMismatch
    let short_9b = var_frame(S2cSubsystemDataSync::OPCODE, 6, 6, 0);
    assert!(matches!(
        S2cSubsystemDataSync::decode(&mut PacketReader::new(&short_9b)),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x9b,
            expected: 7,
            actual: 6,
        })
    ));
}

use jx2_protocol::{
    validate_s2c_frame, PacketWriter, ProtocolDispatcher, ProtocolError, S2cMailOperation,
    ServerPacket,
};

#[test]
fn s2c_0xa6_mail_subs_roundtrip_and_length_errors() {
    assert!(std::mem::size_of::<ServerPacket>() <= 64);

    let packets = [
        S2cMailOperation::SendResult {
            recipient: "VoHien".to_owned(),
            result: 0,
            mail_guid_lo: 0x1122_3344,
            mail_guid_hi: 0x5566_7788,
        },
        S2cMailOperation::MailBodyRaw {
            payload: vec![0x01, 0x00, 0x00, 0x00, b'A', 0x00, 0xff, 0x7f],
        },
        S2cMailOperation::MailListRaw {
            payload: vec![0x01, 0x00, 0x00, 0x00, b'S', 0x00, 0xde, 0xad],
        },
        S2cMailOperation::NewMailAnnounce {
            sender: "BangChu".to_owned(),
        },
        S2cMailOperation::TakeOutAttachmentResult {
            item_or_sender: "LinhThach".to_owned(),
            result: 0,
            mail_guid_lo: 99,
            mail_guid_hi: 7,
        },
        S2cMailOperation::DeleteMailResult {
            info: "deleted".to_owned(),
            result: 3,
            mail_guid_lo: 42,
            mail_guid_hi: 0,
        },
        S2cMailOperation::NoOp {
            sub_cmd: 4,
            payload: vec![0xaa, 0xbb, 0xcc],
        },
        S2cMailOperation::NoOp {
            sub_cmd: 6,
            payload: Vec::new(),
        },
        S2cMailOperation::NoOp {
            sub_cmd: 7,
            payload: vec![0x00, 0x11, 0x22, 0x33, 0x44],
        },
        S2cMailOperation::NoOp {
            sub_cmd: 9,
            payload: vec![0x5a; 32],
        },
    ];

    let mut dispatcher = ProtocolDispatcher::new();
    for op in packets {
        let packet = ServerPacket::MailOperation(Box::new(op.clone()));
        assert_eq!(packet.opcode(), 0xa6);

        let encoded = dispatcher
            .encode_s2c(&packet)
            .unwrap_or_else(|e| panic!("encode failed for {op:?}: {e}"));
        assert_eq!(encoded[0], 0xa6);
        let w_len = u32::from_le_bytes(encoded[1..5].try_into().unwrap()) as usize;
        assert_eq!(w_len + 1, encoded.len());
        assert_eq!(encoded[5], op.sub_cmd());
        assert_eq!(validate_s2c_frame(&encoded), Ok(encoded.len()));

        match op {
            S2cMailOperation::SendResult { .. }
            | S2cMailOperation::TakeOutAttachmentResult { .. }
            | S2cMailOperation::DeleteMailResult { .. } => {
                assert_eq!(encoded.len(), 50);
            }
            _ => {}
        }

        let decoded = dispatcher
            .decode_s2c(&encoded)
            .unwrap_or_else(|e| panic!("decode failed for {op:?}: {e}"));
        assert_eq!(decoded, packet);
    }

    let embedded_nul = encode_raw_0xa6(5, b"AnhHung\x00IgnoredTail");
    assert_eq!(
        dispatcher.decode_s2c(&embedded_nul).unwrap(),
        ServerPacket::MailOperation(Box::new(S2cMailOperation::NewMailAnnounce {
            sender: "AnhHung".to_owned(),
        }))
    );

    for sub_cmd in [1u8, 8, 10] {
        let short = encode_raw_0xa6(sub_cmd, &[0u8; 43]);
        assert_eq!(short.len(), 49);
        assert_eq!(
            dispatcher.decode_s2c(&short),
            Err(ProtocolError::LengthMismatch {
                opcode: 0xa6,
                expected: 50,
                actual: 49,
            })
        );
    }

    let short_list = encode_raw_0xa6(3, &[0u8; 3]);
    assert_eq!(short_list.len(), 9);
    assert_eq!(
        dispatcher.decode_s2c(&short_list),
        Err(ProtocolError::LengthMismatch {
            opcode: 0xa6,
            expected: 10,
            actual: 9,
        })
    );

    let short_announce = encode_raw_0xa6(5, &[]);
    assert_eq!(short_announce.len(), 6);
    assert_eq!(
        dispatcher.decode_s2c(&short_announce),
        Err(ProtocolError::LengthMismatch {
            opcode: 0xa6,
            expected: 7,
            actual: 6,
        })
    );

    let oversized = ServerPacket::MailOperation(Box::new(S2cMailOperation::NoOp {
        sub_cmd: 4,
        payload: vec![0u8; 4096 - 6 + 1],
    }));
    assert!(matches!(
        dispatcher.encode_s2c(&oversized),
        Err(ProtocolError::PacketTooLarge { .. })
    ));
}

fn encode_raw_0xa6(sub_cmd: u8, tail: &[u8]) -> Vec<u8> {
    let mut writer = PacketWriter::new();
    writer.write_u8(0xa6);
    writer.write_u32_le((5 + tail.len()) as u32);
    writer.write_u8(sub_cmd);
    writer.write_bytes(tail);
    writer.into_bytes_mut().to_vec()
}

use jx2_protocol::{
    DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter, ProtocolDispatcher,
    ProtocolError, S2cOpcode, S2cPlayerAttrSync, S2cSkillModifierRecord, ServerPacket,
};

#[test]
fn s2c_0x32_subtype_3_decodes_learned_skill_delta() {
    let skill_id: u16 = 26;
    let base_level: u16 = 6;
    let mut raw = [0u8; 6];
    raw[0] = 0x32;
    raw[1] = 3;
    raw[2..4].copy_from_slice(&skill_id.to_le_bytes());
    raw[4..6].copy_from_slice(&base_level.to_le_bytes());

    let mut dispatcher = ProtocolDispatcher::new();
    let pkt = dispatcher
        .decode_s2c(&raw)
        .expect("0x32 subtype 3 frame should decode");

    match pkt {
        ServerPacket::PlayerAttrSync(sync) => {
            assert_eq!(sync.attr_id, 3);
            assert_eq!(sync.learned_skill_delta(), Some((26, 6)));
        }
        other => panic!("unexpected packet variant: {other:?}"),
    }
}

#[test]
fn s2c_0x32_non_3_subtypes_return_none() {
    for attr_id in [0u8, 1, 2, 4, 0xff] {
        let sync = S2cPlayerAttrSync {
            attr_id,
            value: 0x0006_001a,
        };
        assert_eq!(sync.learned_skill_delta(), None);
    }
}

#[test]
fn s2c_0x6e_roundtrips_14_bytes_with_negative_signed_fields() {
    let record = S2cSkillModifierRecord {
        skill_id: 26,
        field_0: 0x1234,
        timing_adjust: -15,
        field_4: 7,
        field_6: -42,
        field_2: 0xabcd,
        completion_byte: 3,
        field_c: 0x00ef,
    };
    assert_eq!(record.opcode(), 0x6e);
    assert_eq!(S2cOpcode::SkillModifierSync as u8, 0x6e);
    assert!(!record.is_all_zero());

    let mut writer = PacketWriter::new();
    let pkt = ServerPacket::SkillModifierSync(record);
    assert_eq!(pkt.opcode(), 0x6e);
    pkt.encode(&mut writer).expect("encode 0x6e");
    let wire = writer.as_slice();
    let expected_wire: [u8; 14] = [
        0x6e, // +0: opcode
        0x1a, 0x00, // +1..+3: skill_id = 26 (i16 LE)
        0x34, 0x12, // +3..+5: field_0 = 0x1234 (u16 LE)
        0xf1, 0xff, // +5..+7: timing_adjust = -15 (i16 LE)
        0x07, // +7: field_4 = 7 (u8)
        0xd6, // +8: field_6 = -42 (i8)
        0xcd, 0xab, // +9..+11: field_2 = 0xabcd (u16 LE)
        0x03, // +11 (+0xb): completion_byte = 3 (u8)
        0xef, 0x00, // +12..+14 (+0xc..+0xe): field_c = 0x00ef (u16 LE)
    ];
    assert_eq!(wire.len(), S2cSkillModifierRecord::PACKET_SIZE);
    assert_eq!(wire, &expected_wire);

    let mut dispatcher = ProtocolDispatcher::new();
    let decoded_from_literal = dispatcher
        .decode_s2c(&expected_wire)
        .expect("decode hand-constructed 0x6e literal");
    assert_eq!(
        decoded_from_literal,
        ServerPacket::SkillModifierSync(record)
    );

    let decoded = dispatcher.decode_s2c(wire).expect("decode 0x6e");
    assert_eq!(decoded, ServerPacket::SkillModifierSync(record));

    let mut rewriter = PacketWriter::new();
    decoded.encode(&mut rewriter).expect("re-encode 0x6e");
    assert_eq!(rewriter.as_slice(), &expected_wire);
}

#[test]
fn s2c_0x6e_short_frame_fails() {
    let short_wire = [0x6eu8; 13];
    let mut dispatcher = ProtocolDispatcher::new();
    let err = dispatcher
        .decode_s2c(&short_wire)
        .expect_err("13-byte 0x6e frame must fail");
    assert!(matches!(
        err,
        ProtocolError::UnexpectedEof {
            expected: 14,
            actual: 13
        }
    ));

    let mut reader = PacketReader::new(&short_wire);
    assert!(S2cSkillModifierRecord::decode(&mut reader).is_err());
}

#[test]
fn s2c_0x6e_is_all_zero_checks_seven_modifier_fields() {
    let clear = S2cSkillModifierRecord {
        skill_id: 26,
        field_0: 0,
        timing_adjust: 0,
        field_4: 0,
        field_6: 0,
        field_2: 0,
        completion_byte: 0,
        field_c: 0,
    };
    assert!(clear.is_all_zero());

    let variants = [
        S2cSkillModifierRecord {
            field_0: 1,
            ..clear
        },
        S2cSkillModifierRecord {
            timing_adjust: -1,
            ..clear
        },
        S2cSkillModifierRecord {
            field_4: 1,
            ..clear
        },
        S2cSkillModifierRecord {
            field_6: -1,
            ..clear
        },
        S2cSkillModifierRecord {
            field_2: 1,
            ..clear
        },
        S2cSkillModifierRecord {
            completion_byte: 1,
            ..clear
        },
        S2cSkillModifierRecord {
            field_c: 1,
            ..clear
        },
    ];
    for variant in variants {
        assert!(!variant.is_all_zero());
    }
}

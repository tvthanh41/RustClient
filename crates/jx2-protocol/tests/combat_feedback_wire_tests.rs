use jx2_protocol::{
    C2sTradeCmd, C2sTradeMoneySync, ClientPacket, DecodePacket, EncodePacket, PacketReader,
    PacketWriter, ProtocolDispatcher, ProtocolError, S2cCombatFeedback, S2cOpcode, ServerPacket,
};

#[test]
fn three_overhead_feedback_opcodes_decode_ten_bytes() {
    let mut dispatcher = ProtocolDispatcher::new();

    // 1. 0x35 (CombatFeedbackHit) & 0x36 (CombatFeedbackPopup) decode 10-byte frames and preserve raw_kind.
    for (op, expected_enum, target_dw_id, amount, raw_kind) in [
        (
            0x35u8,
            S2cOpcode::CombatFeedbackHit,
            0x1122_3344u32,
            420i32,
            0u8,
        ),
        (
            0x36u8,
            S2cOpcode::CombatFeedbackPopup,
            0x5566_7788u32,
            1337i32,
            3u8,
        ),
    ] {
        assert_eq!(S2cOpcode::try_from(op).unwrap(), expected_enum);

        let mut frame = [0u8; S2cCombatFeedback::PACKET_SIZE];
        frame[0] = op;
        frame[1..5].copy_from_slice(&target_dw_id.to_le_bytes());
        frame[5..9].copy_from_slice(&amount.to_le_bytes());
        frame[9] = raw_kind;

        let decoded = dispatcher.decode_s2c(&frame).unwrap();
        let expected = S2cCombatFeedback {
            opcode: op,
            target_dw_id,
            amount,
            raw_kind,
        };
        assert_eq!(decoded, ServerPacket::CombatFeedback(expected));
        assert_eq!(expected.effective_kind(), raw_kind);

        let mut writer = PacketWriter::new();
        expected.encode(&mut writer).unwrap();
        assert_eq!(writer.as_slice(), &frame);
    }

    // 2. 0x37 (CombatFeedbackExp) preserves trailing byte 0xa6 losslessly while returning effective_kind() == 5.
    let exp_target = 0xdead_beefu32;
    let exp_amount = 9876i32;
    let mut exp_frame = [0u8; S2cCombatFeedback::PACKET_SIZE];
    exp_frame[0] = 0x37;
    exp_frame[1..5].copy_from_slice(&exp_target.to_le_bytes());
    exp_frame[5..9].copy_from_slice(&exp_amount.to_le_bytes());
    exp_frame[9] = 0xa6;

    let decoded_exp = dispatcher.decode_s2c(&exp_frame).unwrap();
    let expected_exp = S2cCombatFeedback {
        opcode: 0x37,
        target_dw_id: exp_target,
        amount: exp_amount,
        raw_kind: 0xa6,
    };
    assert_eq!(decoded_exp, ServerPacket::CombatFeedback(expected_exp));
    assert_eq!(expected_exp.raw_kind, 0xa6);
    assert_eq!(expected_exp.effective_kind(), 5);

    let re_encoded = dispatcher.encode_s2c(&decoded_exp).unwrap();
    assert_eq!(re_encoded.as_ref(), &exp_frame);
    assert_eq!(re_encoded[9], 0xa6);

    // 3. Short and long frames fail for all three opcodes.
    for op in [0x35u8, 0x36, 0x37] {
        let short = [op; 9];
        assert_eq!(
            dispatcher.decode_s2c(&short),
            Err(ProtocolError::UnexpectedEof {
                expected: 10,
                actual: 9,
            })
        );

        let long = [op; 11];
        assert_eq!(
            dispatcher.decode_s2c(&long),
            Err(ProtocolError::LengthMismatch {
                opcode: op,
                expected: 10,
                actual: 11,
            })
        );
    }

    // 4. Invalid opcode fails on both encode and decode.
    let invalid = S2cCombatFeedback {
        opcode: 0x38,
        target_dw_id: 1,
        amount: 2,
        raw_kind: 0,
    };
    let mut w = PacketWriter::new();
    assert_eq!(
        invalid.encode(&mut w),
        Err(ProtocolError::UnknownS2cOpcode(0x38))
    );
    let mut r = PacketReader::new(&[0x38, 0, 0, 0, 1, 0, 0, 0, 2, 0]);
    assert_eq!(
        S2cCombatFeedback::decode(&mut r),
        Err(ProtocolError::UnknownS2cOpcode(0x38))
    );

    // 5. C2sTradeMoneySync (0x38) still round-trips cleanly.
    let money = C2sTradeMoneySync::new(250_000);
    let mut money_writer = PacketWriter::new();
    money.encode(&mut money_writer).unwrap();
    let money_bytes = money_writer.as_slice();
    assert_eq!(money_bytes.len(), C2sTradeMoneySync::PACKET_SIZE);
    assert_eq!(money_bytes[0], 0x38);
    assert_eq!(
        dispatcher.decode_c2s(money_bytes).unwrap(),
        ClientPacket::Trade(C2sTradeCmd::MoneySync(money))
    );
}

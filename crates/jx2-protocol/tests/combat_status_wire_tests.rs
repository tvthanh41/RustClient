use jx2_protocol::{
    CombatStatusPayload, EncodePacket, PacketWriter, ProtocolDispatcher, ProtocolError,
    S2cCombatStatus, S2cOpcode, ServerPacket,
};

#[test]
fn combat_status_0x4d_short_roundtrips_active_and_inactive_via_dispatcher() {
    let mut dispatcher = ProtocolDispatcher::new();

    // active = true, status_id = 0x96, duration_ticks = 37
    let active_pkt = S2cCombatStatus {
        status_id: 0x0096,
        active: true,
        duration_ticks: 37,
        payload: CombatStatusPayload::None,
    };
    let mut writer = PacketWriter::new();
    active_pkt.encode(&mut writer).unwrap();
    let raw = writer.as_slice();
    assert_eq!(raw, &[0x4d, 0x96, 0x80, 37, 0, 0, 0]);
    assert_eq!(
        dispatcher.decode_s2c(raw).unwrap(),
        ServerPacket::CombatStatus(active_pkt)
    );

    // active = false, status_id = 0x96, duration_ticks = -1
    let inactive_pkt = S2cCombatStatus {
        status_id: 0x0096,
        active: false,
        duration_ticks: -1,
        payload: CombatStatusPayload::None,
    };
    let mut writer = PacketWriter::new();
    inactive_pkt.encode(&mut writer).unwrap();
    let raw = writer.as_slice();
    assert_eq!(raw, &[0x4d, 0x96, 0x00, 0xff, 0xff, 0xff, 0xff]);
    assert_eq!(
        dispatcher.decode_s2c(raw).unwrap(),
        ServerPacket::CombatStatus(inactive_pkt)
    );
}

#[test]
fn combat_status_0x81_param_roundtrips_bit_for_bit_via_dispatcher() {
    let mut dispatcher = ProtocolDispatcher::new();
    let pkt = S2cCombatStatus {
        status_id: 0x0096,
        active: true,
        duration_ticks: -1,
        payload: CombatStatusPayload::Param {
            word_7: 0x1234,
            word_9: 0xabcd,
        },
    };
    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).unwrap();
    let raw = writer.as_slice();
    assert_eq!(
        raw,
        &[0x81, 0x96, 0x80, 0xff, 0xff, 0xff, 0xff, 0x34, 0x12, 0xcd, 0xab]
    );
    assert_eq!(
        dispatcher.decode_s2c(raw).unwrap(),
        ServerPacket::CombatStatus(pkt)
    );
}

#[test]
fn combat_status_0x82_tail_roundtrips_opaque_bytes_via_dispatcher() {
    let mut dispatcher = ProtocolDispatcher::new();
    let mut tail = [0u8; 32];
    for (i, b) in tail.iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(7).wrapping_add(3);
    }
    let pkt = S2cCombatStatus {
        status_id: 0x0096,
        active: false,
        duration_ticks: 180,
        payload: CombatStatusPayload::Tail {
            word_7: 0x5678,
            bytes: tail,
        },
    };
    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).unwrap();
    let raw = writer.as_slice();
    assert_eq!(raw.len(), 41);
    assert_eq!(raw[0], S2cOpcode::CombatStatusWithTail as u8);
    assert_eq!(&raw[1..9], &[0x96, 0x00, 180, 0, 0, 0, 0x78, 0x56]);
    assert_eq!(&raw[9..41], &tail);
    assert_eq!(
        dispatcher.decode_s2c(raw).unwrap(),
        ServerPacket::CombatStatus(pkt)
    );
}

#[test]
fn combat_status_rejects_malformed_lengths() {
    let mut dispatcher = ProtocolDispatcher::new();

    // 0x4d expects 7 bytes
    assert_eq!(
        dispatcher.decode_s2c(&[0x4d, 0x96, 0x80, 1, 0, 0]),
        Err(ProtocolError::UnexpectedEof {
            expected: 7,
            actual: 6,
        })
    );
    assert_eq!(
        dispatcher.decode_s2c(&[0x4d, 0x96, 0x80, 1, 0, 0, 0, 0xff]),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x4d,
            expected: 7,
            actual: 8,
        })
    );

    // 0x81 expects 11 bytes
    assert_eq!(
        dispatcher.decode_s2c(&[0x81, 0x96, 0x80, 1, 0, 0, 0, 0, 0, 0]),
        Err(ProtocolError::UnexpectedEof {
            expected: 11,
            actual: 10,
        })
    );
    assert_eq!(
        dispatcher.decode_s2c(&[0x81, 0x96, 0x80, 1, 0, 0, 0, 0, 0, 0, 0, 0]),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x81,
            expected: 11,
            actual: 12,
        })
    );

    // 0x82 expects 41 bytes
    let mut short_tail = [0u8; 40];
    short_tail[0] = 0x82;
    assert_eq!(
        dispatcher.decode_s2c(&short_tail),
        Err(ProtocolError::UnexpectedEof {
            expected: 41,
            actual: 40,
        })
    );
    let mut long_tail = [0u8; 42];
    long_tail[0] = 0x82;
    assert_eq!(
        dispatcher.decode_s2c(&long_tail),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x82,
            expected: 41,
            actual: 42,
        })
    );
}

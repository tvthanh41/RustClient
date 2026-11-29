use jx2_protocol::{
    validate_s2c_frame, ProtocolDispatcher, ProtocolError, S2cGTaskStateSync, S2cOpcode,
    S2cSyncTaskValue, ServerPacket,
};

#[test]
fn sync_task_value_round_trips_nine_bytes() {
    let mut dispatcher = ProtocolDispatcher::new();
    let frame = [0x50, 0x34, 0x12, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff];

    let packet = dispatcher.decode_s2c(&frame).expect("decode 0x50");
    assert_eq!(
        packet,
        ServerPacket::SyncTaskValue(S2cSyncTaskValue {
            task_id: 0x1234,
            value: -1,
        })
    );

    let encoded = dispatcher.encode_s2c(&packet).expect("encode 0x50");
    assert_eq!(encoded.as_ref(), &frame);

    let truncated = [0x50, 0x34, 0x12, 0x00, 0x00, 0xff];
    assert_eq!(
        dispatcher.decode_s2c(&truncated),
        Err(ProtocolError::UnexpectedEof {
            expected: 9,
            actual: 6,
        })
    );

    assert_eq!(
        S2cOpcode::try_from(0x50).unwrap().name(),
        "S2C_SyncTaskValue"
    );
}

#[test]
fn gtask_state_sync_splits_packed_fields() {
    let mut dispatcher = ProtocolDispatcher::new();
    let frame = [0x33, 0x18, 0x02, 0x00, 0x01, 0x00, 0x05, 0x00, 0x00, 0x00];

    let packet = dispatcher.decode_s2c(&frame).expect("decode 0x33/0x18");
    assert_eq!(
        packet,
        ServerPacket::GTaskStateSync(S2cGTaskStateSync {
            category: 2,
            state_flag: 1,
            slot_id: 5,
        })
    );

    let encoded = dispatcher.encode_s2c(&packet).expect("encode 0x33/0x18");
    assert_eq!(encoded.as_ref(), &frame);

    let other_sub = [0x33, 0x17, 1, 2, 3, 0, 4, 0, 0, 0];
    let other_packet = dispatcher.decode_s2c(&other_sub).expect("decode 0x33/0x17");
    assert!(matches!(other_packet, ServerPacket::PlayerAttr2Sync(_)));
}

#[test]
fn task_progress_frames_validate_and_stay_raw() {
    let mut dispatcher = ProtocolDispatcher::new();

    let mut frame_51 = Vec::new();
    let tail_51: &[u8] = b"\x21\x00wolf 1/5\0";
    let total_51 = 5 + tail_51.len();
    frame_51.push(0x51);
    frame_51.extend_from_slice(&((total_51 - 1) as u32).to_le_bytes());
    frame_51.extend_from_slice(tail_51);

    assert_eq!(validate_s2c_frame(&frame_51), Ok(total_51));
    assert!(matches!(
        dispatcher.decode_s2c(&frame_51),
        Ok(ServerPacket::RawUnknown { opcode: 0x51, .. })
    ));

    let mut frame_98 = Vec::new();
    let tail_98: &[u8] = b"\x21\x00\x01\x00\x05\x00wolf\0";
    let total_98 = 5 + tail_98.len();
    frame_98.push(0x98);
    frame_98.extend_from_slice(&((total_98 - 1) as u32).to_le_bytes());
    frame_98.extend_from_slice(tail_98);

    assert_eq!(validate_s2c_frame(&frame_98), Ok(total_98));
    assert!(matches!(
        dispatcher.decode_s2c(&frame_98),
        Ok(ServerPacket::RawUnknown { opcode: 0x98, .. })
    ));
}

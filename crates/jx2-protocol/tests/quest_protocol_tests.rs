use jx2_protocol::{
    validate_c2s_frame, validate_s2c_frame, C2sNotify, C2sNotifyEnvelope, C2sRandomTaskCallBack,
    ClientPacket, ProtocolDispatcher, ProtocolError, S2cGTaskNotify, S2cGTaskStateSync, S2cOpcode,
    S2cSyncTaskValue, S2cTaskProgressPacked, S2cTaskProgressText, ServerPacket,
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

    let gtask_sub = [0x33, 0x17, 1, 2, 3, 0, 4, 0, 0, 0];
    let gtask_packet = dispatcher.decode_s2c(&gtask_sub).expect("decode 0x33/0x17");
    assert_eq!(
        gtask_packet,
        ServerPacket::GTaskNotify(S2cGTaskNotify {
            param_a: 1,
            param_b: 2,
            param_c: 3,
            param_d: 4,
        })
    );

    let other_sub = [0x33, 0x19, 1, 2, 3, 0, 4, 0, 0, 0];
    let other_packet = dispatcher.decode_s2c(&other_sub).expect("decode 0x33/0x19");
    assert!(matches!(other_packet, ServerPacket::PlayerAttr2Sync(_)));
}

#[test]
fn task_progress_frames_decode_typed_and_round_trip() {
    let mut dispatcher = ProtocolDispatcher::new();

    let mut frame_51 = Vec::new();
    let tail_51: &[u8] = b"\x21\x00wolf 1/5\0";
    let total_51 = 5 + tail_51.len();
    frame_51.push(0x51);
    frame_51.extend_from_slice(&((total_51 - 1) as u32).to_le_bytes());
    frame_51.extend_from_slice(tail_51);

    assert_eq!(validate_s2c_frame(&frame_51), Ok(total_51));
    let pkt_51 = dispatcher.decode_s2c(&frame_51).expect("decode 0x51");
    assert_eq!(
        pkt_51,
        ServerPacket::TaskProgressText(S2cTaskProgressText {
            msg_id: 0x0021,
            text: "wolf 1/5".to_string(),
        })
    );
    let reencoded_51 = dispatcher.encode_s2c(&pkt_51).expect("encode 0x51");
    assert_eq!(reencoded_51.as_ref(), frame_51.as_slice());

    let mut frame_98 = Vec::new();
    let tail_98: &[u8] = b"\x21\x00\x01\x00\x05\x00wolf\0";
    let total_98 = 5 + tail_98.len();
    frame_98.push(0x98);
    frame_98.extend_from_slice(&((total_98 - 1) as u32).to_le_bytes());
    frame_98.extend_from_slice(tail_98);

    assert_eq!(validate_s2c_frame(&frame_98), Ok(total_98));
    let pkt_98 = dispatcher.decode_s2c(&frame_98).expect("decode 0x98");
    assert_eq!(
        pkt_98,
        ServerPacket::TaskProgressPacked(S2cTaskProgressPacked {
            msg_id: 0x0021,
            cur_val: 1,
            max_val: 5,
            target_name: "wolf".to_string(),
        })
    );
    let reencoded_98 = dispatcher.encode_s2c(&pkt_98).expect("encode 0x98");
    assert_eq!(reencoded_98.as_ref(), frame_98.as_slice());
}

#[test]
fn cancel_gtask_encodes_six_byte_notify_sub_0x33() {
    let mut dispatcher = ProtocolDispatcher::new();
    let notify = C2sNotify::cancel_gtask(0x0102);
    assert_eq!(notify.sub_opcode, 0x33);
    assert_eq!(notify.param, (0x0102u32 << 16) | 0x002a);

    let pkt = ClientPacket::Notify(C2sNotifyEnvelope::Standard(notify));
    let encoded = dispatcher.encode_c2s(&pkt).expect("encode C2S 0x26/0x33");
    assert_eq!(encoded.as_ref(), &[0x26, 0x33, 0x2a, 0x00, 0x02, 0x01]);
    assert_eq!(validate_c2s_frame(&encoded), Ok(6));

    let decoded = dispatcher
        .decode_c2s(&encoded)
        .expect("decode C2S 0x26/0x33");
    assert_eq!(decoded, pkt);
}

#[test]
fn random_task_callback_round_trips_nine_bytes() {
    let mut dispatcher = ProtocolDispatcher::new();
    let frame = [0x4a, 0x78, 0x56, 0x34, 0x12, 0x09, 0x00, 0x00, 0x00];
    assert_eq!(validate_c2s_frame(&frame), Ok(9));

    let decoded = dispatcher.decode_c2s(&frame).expect("decode C2S 0x4a");
    assert_eq!(
        decoded,
        ClientPacket::RandomTaskCallBack(C2sRandomTaskCallBack::new(0x1234_5678, 9))
    );

    let encoded = dispatcher.encode_c2s(&decoded).expect("encode C2S 0x4a");
    assert_eq!(encoded.as_ref(), &frame);
}

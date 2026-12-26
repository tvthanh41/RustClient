use jx2_protocol::{
    C2sNotify, C2sNotifyEnvelope, C2sObjStateRequest, ClientPacket, DecodePacket, EncodePacket,
    GamePacket, PacketReader, PacketWriter, ProtocolDispatcher, ProtocolError, S2cObjAddSync,
    S2cObjRemove, S2cObjSyncData, S2cObjSyncPayload, S2cObjSyncState, S2cOpcode, ServerPacket,
};

fn build_obj_wire(opcode: u8, payload: &S2cObjSyncPayload, tail: &[u8]) -> Vec<u8> {
    let total_len = 33 + tail.len();
    let mut wire = Vec::with_capacity(total_len);
    wire.push(opcode);
    wire.extend_from_slice(&((total_len - 1) as u32).to_le_bytes());
    wire.push(payload.dir);
    wire.extend_from_slice(&payload.obj_id.to_le_bytes());
    wire.extend_from_slice(&payload.data_id.to_le_bytes());
    wire.extend_from_slice(&payload.map_x.to_le_bytes());
    wire.extend_from_slice(&payload.map_y.to_le_bytes());
    wire.extend_from_slice(&payload.param1.to_le_bytes());
    wire.extend_from_slice(&payload.param0.to_le_bytes());
    wire.push(payload.state);
    wire.push(payload.color_or_flag);
    wire.push(u8::from(payload.sound_flag) | (u8::from(payload.have_name) << 1));
    wire.extend_from_slice(tail);
    wire
}

fn sample_payload(raw_name: Vec<u8>) -> S2cObjSyncPayload {
    S2cObjSyncPayload {
        dir: 0x1a,
        obj_id: 0x1234_5678,
        data_id: 42,
        map_x: 51_200,
        map_y: -102_400,
        param1: 9001,
        param0: 2500,
        state: 3,
        color_or_flag: 0x07,
        sound_flag: true,
        have_name: !raw_name.is_empty(),
        raw_name,
    }
}

#[test]
fn server_packet_size_stays_within_64_bytes() {
    assert!(std::mem::size_of::<ServerPacket>() <= 64);
}

#[test]
fn s2c_obj_add_sync_empty_80b_and_clamped_names() {
    // Empty name -> exact 33B wire layout
    let empty_payload = sample_payload(Vec::new());
    let expected_empty_wire = build_obj_wire(0x2c, &empty_payload, &[]);
    assert_eq!(expected_empty_wire.len(), 33);

    let pkt = S2cObjAddSync(empty_payload.clone());
    assert_eq!(pkt.opcode(), S2cOpcode::ObjAddSync as u8);
    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).expect("encode empty 0x2c");
    let encoded = writer.freeze();
    assert_eq!(encoded.as_ref(), expected_empty_wire.as_slice());

    let mut reader = PacketReader::new(&encoded);
    let decoded = S2cObjAddSync::decode(&mut reader).expect("decode empty 0x2c");
    assert_eq!(decoded, pkt);
    assert!(reader.is_empty());

    // Exact 80B name -> 113B round-trip
    let name_80 = vec![b'A'; 80];
    let payload_80 = sample_payload(name_80.clone());
    let pkt_80 = S2cObjAddSync(payload_80);
    let mut writer_80 = PacketWriter::new();
    pkt_80.encode(&mut writer_80).expect("encode 80B 0x2c");
    let encoded_80 = writer_80.freeze();
    assert_eq!(encoded_80.len(), 113);

    let mut reader_80 = PacketReader::new(&encoded_80);
    let decoded_80 = S2cObjAddSync::decode(&mut reader_80).expect("decode 80B 0x2c");
    assert_eq!(decoded_80, pkt_80);
    assert_eq!(decoded_80.0.raw_name, name_80);

    // >80B name on wire is clamped to 80 bytes
    let long_tail = vec![b'Z'; 96];
    let long_wire = build_obj_wire(0x2c, &empty_payload, &long_tail);
    assert_eq!(long_wire.len(), 129);
    let mut reader_long = PacketReader::new(&long_wire);
    let decoded_long = S2cObjAddSync::decode(&mut reader_long).expect("decode >80B 0x2c");
    assert_eq!(decoded_long.0.raw_name, vec![b'Z'; 80]);

    // NUL-terminated name trims at first 0x00
    let nul_tail = b"Silver\0trailing_junk".to_vec();
    let nul_wire = build_obj_wire(0x2c, &empty_payload, &nul_tail);
    let mut reader_nul = PacketReader::new(&nul_wire);
    let decoded_nul = S2cObjAddSync::decode(&mut reader_nul).expect("decode nul 0x2c");
    assert_eq!(decoded_nul.0.raw_name, b"Silver");
}

#[test]
fn s2c_obj_add_sync_rejects_invalid_lengths() {
    let payload = sample_payload(Vec::new());

    // <33B declared in wLength (total_len = 32)
    let mut too_short = vec![0x2cu8; 32];
    too_short[1..5].copy_from_slice(&31u32.to_le_bytes());
    let mut reader_short = PacketReader::new(&too_short);
    assert_eq!(
        S2cObjAddSync::decode(&mut reader_short),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x2c,
            expected: 33,
            actual: 32,
        })
    );

    // Declared total_len > actual buffer
    let mut truncated = build_obj_wire(0x2c, &payload, b"abcd");
    truncated.pop();
    let mut reader_trunc = PacketReader::new(&truncated);
    assert_eq!(
        S2cObjAddSync::decode(&mut reader_trunc),
        Err(ProtocolError::UnexpectedEof {
            expected: 32,
            actual: 31,
        })
    );

    // Actual buffer > declared total_len
    let mut overlong = build_obj_wire(0x2c, &payload, b"ab");
    overlong.push(0x99);
    let mut reader_over = PacketReader::new(&overlong);
    assert_eq!(
        S2cObjAddSync::decode(&mut reader_over),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x2c,
            expected: 35,
            actual: 36,
        })
    );

    // >2048B declared in wLength
    let mut too_large = vec![0x2cu8; 33];
    too_large[1..5].copy_from_slice(&2048u32.to_le_bytes()); // total_len = 2049 > 2048
    let mut reader_large = PacketReader::new(&too_large);
    assert_eq!(
        S2cObjAddSync::decode(&mut reader_large),
        Err(ProtocolError::PacketTooLarge {
            actual: 2049,
            max: 2048,
        })
    );
}

#[test]
fn s2c_obj_sync_state_roundtrip_and_wrong_length() {
    let pkt = S2cObjSyncState {
        state: 2,
        obj_id: 0xdead_beef,
    };
    assert_eq!(pkt.opcode(), S2cOpcode::ObjSyncState as u8);

    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).expect("encode 0x2d");
    let encoded = writer.freeze();
    assert_eq!(encoded.as_ref(), &[0x2d, 0x02, 0xef, 0xbe, 0xad, 0xde]);

    let mut reader = PacketReader::new(&encoded);
    let decoded = S2cObjSyncState::decode(&mut reader).expect("decode 0x2d");
    assert_eq!(decoded, pkt);
    assert!(reader.is_empty());

    // Wrong length: 5B and 7B
    for bad_len in [5usize, 7usize] {
        let bad = vec![0x2du8; bad_len];
        let mut r = PacketReader::new(&bad);
        assert_eq!(
            S2cObjSyncState::decode(&mut r),
            Err(ProtocolError::LengthMismatch {
                opcode: 0x2d,
                expected: 6,
                actual: bad_len,
            })
        );
    }
}

#[test]
fn s2c_obj_sync_data_roundtrip() {
    let payload = sample_payload(b"B\xe9ch B\xe3o".to_vec());
    let expected_wire = build_obj_wire(0x2e, &payload, &payload.raw_name);
    let pkt = S2cObjSyncData(payload);
    assert_eq!(pkt.opcode(), S2cOpcode::ObjSyncData as u8);

    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).expect("encode 0x2e");
    let encoded = writer.freeze();
    assert_eq!(encoded.as_ref(), expected_wire.as_slice());

    let mut reader = PacketReader::new(&encoded);
    let decoded = S2cObjSyncData::decode(&mut reader).expect("decode 0x2e");
    assert_eq!(decoded, pkt);
    assert!(reader.is_empty());
}

#[test]
fn s2c_obj_remove_roundtrip_and_wrong_length() {
    let pkt = S2cObjRemove {
        obj_id: 0x0102_0304,
        pad: 0x01,
    };
    assert_eq!(pkt.opcode(), S2cOpcode::ObjRemove as u8);

    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).expect("encode 0x2f");
    let encoded = writer.freeze();
    assert_eq!(encoded.as_ref(), &[0x2f, 0x04, 0x03, 0x02, 0x01, 0x01]);

    let mut reader = PacketReader::new(&encoded);
    let decoded = S2cObjRemove::decode(&mut reader).expect("decode 0x2f");
    assert_eq!(decoded, pkt);
    assert!(reader.is_empty());

    let bad = vec![0x2fu8; 5];
    let mut r = PacketReader::new(&bad);
    assert_eq!(
        S2cObjRemove::decode(&mut r),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x2f,
            expected: 6,
            actual: 5,
        })
    );
}

#[test]
fn c2s_notify_pick_obj_encodes_and_dispatches() {
    let obj_id = 0x89ab_cdef;
    let expected_wire = [0x26, 0x03, 0xef, 0xcd, 0xab, 0x89];

    let notify = C2sNotify::pick_obj(obj_id);
    assert_eq!(notify.sub_opcode, C2sNotify::SUB_PICK_OBJ);
    assert_eq!(notify.param, obj_id);

    let env = C2sNotifyEnvelope::pick_obj(obj_id);
    assert_eq!(env, C2sNotifyEnvelope::Standard(notify));

    let mut dispatcher = ProtocolDispatcher::new();
    let pkt = ClientPacket::Notify(env);
    let encoded = dispatcher.encode_c2s(&pkt).expect("encode pick_obj");
    assert_eq!(encoded.as_ref(), &expected_wire);

    let decoded = dispatcher
        .decode_c2s(&expected_wire)
        .expect("decode pick_obj");
    assert_eq!(decoded, pkt);
}

#[test]
fn dispatcher_roundtrips_all_s2c_obj_packets() {
    let mut dispatcher = ProtocolDispatcher::new();

    let packets = [
        ServerPacket::ObjAddSync(Box::new(S2cObjAddSync(sample_payload(
            b"ItemDrop".to_vec(),
        )))),
        ServerPacket::ObjSyncState(S2cObjSyncState {
            state: 1,
            obj_id: 777,
        }),
        ServerPacket::ObjSyncData(Box::new(S2cObjSyncData(sample_payload(
            b"RefreshedObj".to_vec(),
        )))),
        ServerPacket::ObjRemove(S2cObjRemove {
            obj_id: 777,
            pad: 1,
        }),
    ];

    for pkt in packets {
        let encoded = dispatcher.encode_s2c(&pkt).expect("encode s2c obj");
        assert_eq!(encoded[0], pkt.opcode());
        let decoded = dispatcher.decode_s2c(&encoded).expect("decode s2c obj");
        assert_eq!(decoded, pkt);
    }

    assert_eq!(dispatcher.stats().unknown_s2c_opcodes, 0);
    assert_eq!(dispatcher.stats().error_count, 0);
}

#[test]
fn c2s_obj_state_request_round_trips_and_rejects_bad_frames() {
    let mut dispatcher = ProtocolDispatcher::new();

    let pkt = ClientPacket::ObjStateRequest(C2sObjStateRequest {
        obj_id: 0x0102_0304,
    });
    let encoded = dispatcher.encode_c2s(&pkt).expect("encode 0x26/0x08");
    assert_eq!(encoded.as_ref(), &[0x26, 0x08, 0x04, 0x03, 0x02, 0x01]);
    let decoded = dispatcher.decode_c2s(&encoded).expect("decode 0x26/0x08");
    assert_eq!(decoded, pkt);

    let zero_pkt = ClientPacket::ObjStateRequest(C2sObjStateRequest { obj_id: 0 });
    let zero_encoded = dispatcher
        .encode_c2s(&zero_pkt)
        .expect("encode 0x26/0x08 with obj_id 0");
    assert_eq!(zero_encoded.as_ref(), &[0x26, 0x08, 0x00, 0x00, 0x00, 0x00]);
    let zero_decoded = dispatcher
        .decode_c2s(&zero_encoded)
        .expect("decode 0x26/0x08 with obj_id 0");
    assert_eq!(zero_decoded, zero_pkt);

    assert_eq!(
        dispatcher.decode_c2s(&[0x26, 0x08, 0x04, 0x03, 0x02]),
        Err(ProtocolError::UnexpectedEof {
            expected: 6,
            actual: 5,
        })
    );
    assert_eq!(
        dispatcher.decode_c2s(&[0x26, 0x08, 0x04, 0x03, 0x02, 0x01, 0x00]),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x26,
            expected: 6,
            actual: 7,
        })
    );

    let wrong_sub = [0x26, 0x09, 0x04, 0x03, 0x02, 0x01];
    let mut r_sub = PacketReader::new(&wrong_sub);
    assert_eq!(
        C2sObjStateRequest::decode(&mut r_sub),
        Err(ProtocolError::InvalidSubOpcode {
            opcode: 0x26,
            sub_opcode: 0x09,
        })
    );

    let short = [0x26, 0x08, 0x04, 0x03, 0x02];
    let mut r_short = PacketReader::new(&short);
    assert_eq!(
        C2sObjStateRequest::decode(&mut r_short),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x26,
            expected: 6,
            actual: 5,
        })
    );
}

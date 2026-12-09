use jx2_protocol::{
    validate_s2c_frame, ProtocolDispatcher, S2cOpcode, S2cSystemMessageFormat2,
    S2cSystemMessageParam, S2cSystemMessageText, S2cTaskProgressPacked, S2cTaskProgressText,
    ServerPacket,
};

#[test]
fn s2c_0x5d_system_message_text_roundtrip() {
    let mut frame = vec![0u8; 135];
    frame[0] = 0x5d;
    frame[7..15].copy_from_slice(b"Xin chao");

    let mut dispatcher = ProtocolDispatcher::new();
    let pkt = dispatcher.decode_s2c(&frame).expect("decode 0x5d");
    assert_eq!(
        pkt,
        ServerPacket::SystemMessageText(S2cSystemMessageText {
            text: "Xin chao".to_string(),
        })
    );

    let encoded = dispatcher.encode_s2c(&pkt).expect("encode 0x5d");
    assert_eq!(encoded.as_ref(), frame.as_slice());
}

#[test]
fn s2c_0x66_system_message_param_roundtrip_and_length_check() {
    let mut frame = vec![0u8; 135];
    frame[0] = 0x66;
    frame[5..7].copy_from_slice(&(-3i16).to_le_bytes());
    frame[7..15].copy_from_slice(b"Thongbao");

    let mut dispatcher = ProtocolDispatcher::new();
    let pkt = dispatcher.decode_s2c(&frame).expect("decode 0x66");
    assert_eq!(
        pkt,
        ServerPacket::SystemMessageParam(S2cSystemMessageParam {
            param: -3,
            text: "Thongbao".to_string(),
        })
    );

    let encoded = dispatcher.encode_s2c(&pkt).expect("encode 0x66");
    assert_eq!(encoded.as_ref(), frame.as_slice());

    let short_frame = vec![0x66u8; 134];
    assert!(dispatcher.decode_s2c(&short_frame).is_err());
}

#[test]
fn s2c_0x64_system_message_format2_roundtrip() {
    let mut dispatcher = ProtocolDispatcher::new();

    let frame_two = [0x64, 10, 0, 0, 0, 0xdc, 0x05, b'A', 0, b'B', 0];
    let pkt_two = dispatcher.decode_s2c(&frame_two).expect("decode 0x64 two");
    assert_eq!(
        pkt_two,
        ServerPacket::SystemMessageFormat2(S2cSystemMessageFormat2 {
            msg_id: 1500,
            arg1: "A".to_string(),
            arg2: "B".to_string(),
        })
    );
    let encoded_two = dispatcher.encode_s2c(&pkt_two).expect("encode 0x64 two");
    assert_eq!(encoded_two.as_ref(), &frame_two);

    let frame_one = [0x64, 8, 0, 0, 0, 0xdc, 0x05, b'A', 0];
    let pkt_one = dispatcher.decode_s2c(&frame_one).expect("decode 0x64 one");
    assert_eq!(
        pkt_one,
        ServerPacket::SystemMessageFormat2(S2cSystemMessageFormat2 {
            msg_id: 1500,
            arg1: "A".to_string(),
            arg2: String::new(),
        })
    );
    let encoded_one = dispatcher.encode_s2c(&pkt_one).expect("encode 0x64 one");
    let redecoded_one = dispatcher
        .decode_s2c(&encoded_one)
        .expect("redecode 0x64 one");
    assert_eq!(redecoded_one, pkt_one);
}

#[test]
fn s2c_0x51_and_0x98_real_pcap_and_packed_decode() {
    let mut dispatcher = ProtocolDispatcher::new();

    let frame_51 = [0x51, 7, 0, 0, 0, 0xdc, 0x05, 0];
    let pkt_51 = dispatcher.decode_s2c(&frame_51).expect("decode 0x51");
    assert_eq!(
        pkt_51,
        ServerPacket::TaskProgressText(S2cTaskProgressText::new(1500, ""))
    );

    let frame_98 = [0x98, 12, 0, 0, 0, 0x21, 0, 3, 0, 9, 0, b'x', 0];
    let pkt_98 = dispatcher.decode_s2c(&frame_98).expect("decode 0x98");
    assert_eq!(
        pkt_98,
        ServerPacket::TaskProgressPacked(S2cTaskProgressPacked {
            msg_id: 0x21,
            cur_val: 3,
            max_val: 9,
            target_name: "x".to_string(),
        })
    );
}

#[test]
fn s2c_0x5d_opcode_table_and_frame_validation() {
    assert_eq!(S2cOpcode::try_from(0x5d), Ok(S2cOpcode::SystemMessageText));
    assert_eq!(validate_s2c_frame(&[0x5d; 135]), Ok(135));
}

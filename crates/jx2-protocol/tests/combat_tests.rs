use jx2_protocol::{
    validate_c2s_frame, C2sPkCommand, C2sSetQuickBar, DecodePacket, EncodePacket, GamePacket,
    PacketReader, PacketWriter, ProtocolError,
};

#[test]
fn test_pk_switch_mode() {
    let cmd = C2sPkCommand::switch_mode(2, 5); // Mode = 2 (Đồ sát), sub_flag = 5
    assert_eq!(cmd.opcode(), 0x2b);
    assert_eq!(cmd.sub_cmd(), 0);
    assert_eq!(cmd.packet_size(), 7);

    let mut writer = PacketWriter::new();
    cmd.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 7);
    assert_eq!(bytes[0], 0x2b);
    assert_eq!(u16::from_le_bytes([bytes[1], bytes[2]]), 6); // wLength
    assert_eq!(u16::from_le_bytes([bytes[3], bytes[4]]), 0); // reserved
    assert_eq!(bytes[5], 0); // btSubCmd = 0
    let expected_packed = (2 & 0x0f) | ((5 & 0x0f) << 4);
    assert_eq!(bytes[6], expected_packed);
    assert_eq!(validate_c2s_frame(&bytes), Ok(7));

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sPkCommand::decode(&mut reader).unwrap();
    assert_eq!(decoded, cmd);
    assert!(reader.is_empty());
}

#[test]
fn test_pk_apply_enmity() {
    let cmd = C2sPkCommand::apply_enmity(12345, true);
    assert_eq!(cmd.opcode(), 0x2b);
    assert_eq!(cmd.sub_cmd(), 2);
    assert_eq!(cmd.packet_size(), 11);

    let mut writer = PacketWriter::new();
    cmd.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 11);
    assert_eq!(bytes[0], 0x2b);
    assert_eq!(u16::from_le_bytes([bytes[1], bytes[2]]), 10); // wLength
    assert_eq!(u16::from_le_bytes([bytes[3], bytes[4]]), 0); // reserved
    assert_eq!(bytes[5], 2); // btSubCmd = 2
    assert_eq!(&bytes[6..10], &12345i32.to_le_bytes());
    assert_eq!(bytes[10], 1); // spar_flag = true
    assert_eq!(validate_c2s_frame(&bytes), Ok(11));

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sPkCommand::decode(&mut reader).unwrap();
    assert_eq!(decoded, cmd);
    assert!(reader.is_empty());

    // Test spar_flag = false
    let cmd_false = C2sPkCommand::apply_enmity(67890, false);
    let mut writer = PacketWriter::new();
    cmd_false.encode(&mut writer).unwrap();
    let false_bytes = writer.freeze();
    let mut reader = PacketReader::new(&false_bytes);
    let decoded_false = C2sPkCommand::decode(&mut reader).unwrap();
    assert_eq!(decoded_false, cmd_false);
}

#[test]
fn test_pk_exercise() {
    let cmd = C2sPkCommand::exercise(9999, 123);
    assert_eq!(cmd.opcode(), 0x2b);
    assert_eq!(cmd.sub_cmd(), 6);
    assert_eq!(cmd.packet_size(), 14);

    let mut writer = PacketWriter::new();
    cmd.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 14);
    assert_eq!(bytes[0], 0x2b);
    assert_eq!(u16::from_le_bytes([bytes[1], bytes[2]]), 13); // wLength
    assert_eq!(u16::from_le_bytes([bytes[3], bytes[4]]), 0); // reserved
    assert_eq!(bytes[5], 6); // btSubCmd = 6
    assert_eq!(&bytes[6..10], &9999i32.to_le_bytes());
    assert_eq!(&bytes[10..14], &123i32.to_le_bytes()); // param2 = +0x0a
    assert_eq!(validate_c2s_frame(&bytes), Ok(14));

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sPkCommand::decode(&mut reader).unwrap();
    assert_eq!(decoded, cmd);
    assert!(reader.is_empty());
}

#[test]
fn test_pk_invalid_subcmd() {
    // opcode | wLength=9 | reserved=0 | sub_cmd=3 (invalid)
    let bytes = vec![0x2bu8, 9, 0, 0, 0, 3, 0, 0, 0, 0];
    let mut reader = PacketReader::new(&bytes);
    assert_eq!(
        C2sPkCommand::decode(&mut reader),
        Err(ProtocolError::InvalidSubOpcode {
            opcode: 0x2b,
            sub_opcode: 3
        })
    );
}

// TODO(FEAT-12-OBJECTS-MISSILES): Ground object/missile S2C tests will live alongside FEAT-12 codecs.

#[test]
fn test_set_quick_bar_roundtrip_and_size() {
    let packet = C2sSetQuickBar::new(3, 1, 4, 0, 1024);
    assert_eq!(packet.opcode(), 0x29);
    assert_eq!(C2sSetQuickBar::PACKET_SIZE, 9);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 9);
    assert_eq!(bytes[0], 0x29);
    assert_eq!(&bytes[1..5], &packet.packed_slot().to_le_bytes());
    assert_eq!(&bytes[5..9], &1024i32.to_le_bytes());

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sSetQuickBar::decode(&mut reader).unwrap();
    assert_eq!(decoded, packet);
    assert!(reader.is_empty());
}

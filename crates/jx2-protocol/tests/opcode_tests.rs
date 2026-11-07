use jx2_protocol::{
    inspect_c2s_frame_len, inspect_s2c_frame_len, validate_c2s_frame, validate_s2c_frame,
    C2sOpcode, PacketLengthSpec, ProtocolError, S2cOpcode,
};

#[test]
fn test_c2s_all_71_opcodes_mapped() {
    let expected_c2s_raw: &[u8] = &[
        0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x2b, 0x2c, 0x2d, 0x2e,
        0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x3b, 0x3c,
        0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45,
        0x46, 0x47, 0x48, 0x49, 0x4a, 0x4b, 0x4c, 0x4d,
        0x50, 0x51, 0x52, 0x53, 0x54, 0x55,
        0x57, 0x58, 0x59, 0x5a, 0x5b, 0x5c,
        0x5f, 0x60, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x6b, 0x6c, 0x6d, 0x6e, 0x6f,
    ];

    assert_eq!(expected_c2s_raw.len(), 71);

    for &raw in expected_c2s_raw {
        let op = C2sOpcode::try_from(raw).expect("Opcode should be registered");
        assert_eq!(u8::from(op), raw);
        assert!(!op.name().is_empty());
    }
}

#[test]
fn test_unknown_c2s_and_s2c_opcodes() {
    assert_eq!(C2sOpcode::try_from(0x00), Err(ProtocolError::UnknownC2sOpcode(0x00)));
    assert_eq!(C2sOpcode::try_from(0x22), Err(ProtocolError::UnknownC2sOpcode(0x22)));
    assert_eq!(C2sOpcode::try_from(0x2f), Err(ProtocolError::UnknownC2sOpcode(0x2f)));
    assert_eq!(C2sOpcode::try_from(0x70), Err(ProtocolError::UnknownC2sOpcode(0x70)));
    assert_eq!(C2sOpcode::try_from(0xff), Err(ProtocolError::UnknownC2sOpcode(0xff)));

    assert_eq!(S2cOpcode::try_from(0x00), Err(ProtocolError::UnknownS2cOpcode(0x00)));
    assert_eq!(S2cOpcode::try_from(0xff), Err(ProtocolError::UnknownS2cOpcode(0xff)));
}

#[test]
fn test_empty_packet_validation() {
    assert_eq!(validate_c2s_frame(&[]), Err(ProtocolError::EmptyPacket));
    assert_eq!(validate_s2c_frame(&[]), Err(ProtocolError::EmptyPacket));
    assert_eq!(inspect_c2s_frame_len(&[]), Err(ProtocolError::EmptyPacket));
    assert_eq!(inspect_s2c_frame_len(&[]), Err(ProtocolError::EmptyPacket));
}

#[test]
fn test_fixed_size_c2s_validation() {
    // C2S_NpcCommandSync = 0x23, fixed 26 bytes
    let valid_packet = vec![0x23u8; 26];
    assert_eq!(validate_c2s_frame(&valid_packet), Ok(26));
    assert_eq!(inspect_c2s_frame_len(&valid_packet), Ok(26));

    // Too short
    let short_packet = vec![0x23u8; 25];
    assert_eq!(
        validate_c2s_frame(&short_packet),
        Err(ProtocolError::UnexpectedEof { expected: 26, actual: 25 })
    );

    // Too long
    let long_packet = vec![0x23u8; 27];
    assert_eq!(
        validate_c2s_frame(&long_packet),
        Err(ProtocolError::LengthMismatch { opcode: 0x23, expected: 26, actual: 27 })
    );
    // inspect_c2s_frame_len returns expected size even if buffer has more bytes
    assert_eq!(inspect_c2s_frame_len(&long_packet), Ok(26));
}

#[test]
fn test_fixed_size_s2c_validation() {
    // S2C_CurPlayerSync = 0x22, fixed 14 bytes
    let valid_packet = vec![0x22u8; 14];
    assert_eq!(validate_s2c_frame(&valid_packet), Ok(14));

    // S2C_PlayerNormalSync = 0x23, fixed 273 bytes
    let valid_normal = vec![0x23u8; 273];
    assert_eq!(validate_s2c_frame(&valid_normal), Ok(273));

    // S2C_PingResponse = 0xe6, fixed 5 bytes
    let valid_ping = vec![0xe6u8; 5];
    assert_eq!(validate_s2c_frame(&valid_ping), Ok(5));
}

#[test]
fn test_variable_u16_validation_formula() {
    // Kingsoft binary logic at VA 0x0067b834:
    // opcode at offset 0
    // wLength (u16 LE) at offset 1..=2
    // expected_total_len = wLength + 1
    // Total buffer size must match expected_total_len!

    // Test C2S_DynChannelMsg (0x4b)
    // Suppose payload total_len = 50. Then wLength = 49 (0x0031).
    let mut packet = vec![0u8; 50];
    packet[0] = 0x4b;
    let w_len: u16 = 49;
    packet[1..3].copy_from_slice(&w_len.to_le_bytes());

    assert_eq!(validate_c2s_frame(&packet), Ok(50));
    assert_eq!(inspect_c2s_frame_len(&packet), Ok(50));

    // Header incomplete (< 3 bytes)
    assert_eq!(
        validate_c2s_frame(&[0x4b, 0x10]),
        Err(ProtocolError::UnexpectedEof { expected: 3, actual: 2 })
    );

    // Mismatched total len
    let mut bad_packet = vec![0u8; 40];
    bad_packet[0] = 0x4b;
    let w_len_large: u16 = 80;
    bad_packet[1..3].copy_from_slice(&w_len_large.to_le_bytes());
    // total_len = 81, actual = 40
    assert_eq!(
        validate_c2s_frame(&bad_packet),
        Err(ProtocolError::UnexpectedEof { expected: 81, actual: 40 })
    );
}

#[test]
fn test_variable_s2c_item_sync() {
    // S2C_ItemSync = 0x31 (min 97, variable)
    // wLength = 119 -> total_len = 120
    let mut packet = vec![0u8; 120];
    packet[0] = 0x31;
    let w_len: u16 = 119;
    packet[1..3].copy_from_slice(&w_len.to_le_bytes());

    assert_eq!(validate_s2c_frame(&packet), Ok(120));
    assert_eq!(inspect_s2c_frame_len(&packet), Ok(120));

    // Too small for min_size (97)
    let mut tiny_packet = vec![0u8; 50];
    tiny_packet[0] = 0x31;
    let w_len_tiny: u16 = 49; // total_len = 50 < min 97
    tiny_packet[1..3].copy_from_slice(&w_len_tiny.to_le_bytes());

    assert_eq!(
        validate_s2c_frame(&tiny_packet),
        Err(ProtocolError::LengthMismatch { opcode: 0x31, expected: 97, actual: 50 })
    );
}

#[test]
fn test_opcode_specs() {
    assert_eq!(C2sOpcode::NpcCommandSync.length_spec(), PacketLengthSpec::Fixed(26));
    assert_eq!(C2sOpcode::NpcImmedCommandSync.length_spec(), PacketLengthSpec::Fixed(18));
    assert_eq!(C2sOpcode::PlayerMoveItem.length_spec(), PacketLengthSpec::Fixed(7));
    assert_eq!(C2sOpcode::PlayerAddProperty.length_spec(), PacketLengthSpec::Fixed(11));
    assert_eq!(C2sOpcode::Team.length_spec(), PacketLengthSpec::Fixed(10));
    assert_eq!(
        C2sOpcode::Pk.length_spec(),
        PacketLengthSpec::VariableU16AtOffset1 {
            min_size: 7,
            max_size: 14
        }
    );
    assert_eq!(C2sOpcode::SetQuickBar.length_spec(), PacketLengthSpec::Fixed(9));
    assert_eq!(C2sOpcode::Notify.length_spec(), PacketLengthSpec::Fixed(6));
    assert_eq!(C2sOpcode::NotifyBig.length_spec(), PacketLengthSpec::Fixed(10));
    assert_eq!(
        C2sOpcode::PlayerSelectResult.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 { min_size: 18, max_size: 4096 }
    );

    assert_eq!(S2cOpcode::CurPlayerSync.length_spec(), PacketLengthSpec::Fixed(14));
    assert_eq!(S2cOpcode::PlayerNormalSync.length_spec(), PacketLengthSpec::Fixed(273));
    assert_eq!(S2cOpcode::SkillLevelSync.length_spec(), PacketLengthSpec::Fixed(7));
    assert_eq!(S2cOpcode::SkillExpSync.length_spec(), PacketLengthSpec::Fixed(9));
    assert_eq!(S2cOpcode::ObjAddSync.length_spec(), PacketLengthSpec::Fixed(21));
    assert_eq!(
        S2cOpcode::NpcCommandSync.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 { min_size: 23, max_size: 31 }
    );
    assert_eq!(S2cOpcode::NpcMinSync.length_spec(), PacketLengthSpec::Fixed(9));
    assert_eq!(S2cOpcode::NpcMedSync.length_spec(), PacketLengthSpec::Fixed(21));
    assert_eq!(S2cOpcode::PingResponse.length_spec(), PacketLengthSpec::Fixed(5));
}


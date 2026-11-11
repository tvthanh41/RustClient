use jx2_protocol::{
    DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter, ProtocolError,
};

#[test]
fn test_unaligned_primitives_roundtrip() {
    let mut writer = PacketWriter::new();

    // Byte opcode at +0x00
    writer.write_u8(0x23);

    // Unaligned u16 at +0x01
    writer.write_u16_le(0x1234);

    // Unaligned u32 at +0x03
    writer.write_u32_le(0x89abcdef);

    // Unaligned i32 at +0x07
    writer.write_i32_le(-987654);

    // Unaligned i64 at +0x0b
    writer.write_i64_le(-1234567890123456789i64);

    // Unaligned u64 at +0x13
    writer.write_u64_le(0xfedcba9876543210u64);

    // Unaligned f32 at +0x1b
    writer.write_f32_le(123.456f32);

    // Unaligned fixed array at +0x1f
    let sample_arr = [10u8, 20, 30, 40, 50];
    writer.write_fixed_array(sample_arr);

    // Coordinates (i32, i32) and (u16, u16)
    writer.write_pos_i32(1580, 3240);
    writer.write_pos_u16(512, 1024);

    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 1 + 2 + 4 + 4 + 8 + 8 + 4 + 5 + 8 + 4);

    let mut reader = PacketReader::new(&bytes);
    assert_eq!(reader.read_u8().unwrap(), 0x23);
    assert_eq!(reader.read_u16_le().unwrap(), 0x1234);
    assert_eq!(reader.read_u32_le().unwrap(), 0x89abcdef);
    assert_eq!(reader.read_i32_le().unwrap(), -987654);
    assert_eq!(reader.read_i64_le().unwrap(), -1234567890123456789i64);
    assert_eq!(reader.read_u64_le().unwrap(), 0xfedcba9876543210u64);
    let f = reader.read_f32_le().unwrap();
    assert!((f - 123.456f32).abs() < 1e-4);
    assert_eq!(reader.read_fixed_array::<5>().unwrap(), sample_arr);
    assert_eq!(reader.read_pos_i32().unwrap(), (1580, 3240));
    assert_eq!(reader.read_pos_u16().unwrap(), (512, 1024));
    assert!(reader.is_empty());
}

#[test]
fn test_fixed_tcvn3_vietnamese_roundtrip() {
    let mut writer = PacketWriter::new();

    // Fixed 32 bytes for Name
    let original_name = "Võ Lâm Truyền Kỳ 2";
    writer.write_fixed_tcvn3_str(original_name, 32);

    // Fixed 32 bytes for Title
    let original_title = "Thành Đô";
    writer.write_fixed_tcvn3_str(original_title, 32);

    // Fixed 32 bytes for TongName
    let original_tong = "Đường Môn";
    writer.write_fixed_tcvn3_str(original_tong, 32);

    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 96);

    let mut reader = PacketReader::new(&bytes);
    let decoded_name = reader.read_fixed_tcvn3_str(32).unwrap();
    let decoded_title = reader.read_fixed_tcvn3_str(32).unwrap();
    let decoded_tong = reader.read_fixed_tcvn3_str(32).unwrap();

    assert_eq!(decoded_name, original_name);
    assert_eq!(decoded_title, original_title);
    assert_eq!(decoded_tong, original_tong);
    assert!(reader.is_empty());
}

#[test]
fn test_fixed_tcvn3_zero_padding_and_truncation() {
    let mut writer = PacketWriter::new();

    // Field length 10, write short string "Biện Kinh" (9 bytes TCVN3)
    // TCVN3 for "Biện Kinh" is: B(1) + i(1) + ện(1: 0xD6) + n(1) + ' '(1) + K(1) + i(1) + n(1) + h(1) = 9 bytes.
    // field_len = 10, max_content = 9, so fits with 1 null at the end!
    writer.write_fixed_tcvn3_str("Biện Kinh", 10);

    // Field length 5, write text that exceeds: "Tương Dương"
    // Must be truncated to 4 bytes + 1 null byte!
    writer.write_fixed_tcvn3_str("Tương Dương", 5);

    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 15);

    // Verify trailing byte of each field is 0x00
    assert_eq!(bytes[9], 0x00);
    assert_eq!(bytes[14], 0x00);

    let mut reader = PacketReader::new(&bytes);
    let bk = reader.read_fixed_tcvn3_str(10).unwrap();
    assert_eq!(bk, "Biện Kinh");

    let td_trunc = reader.read_fixed_tcvn3_str(5).unwrap();
    // First 4 characters of Tương Dương in TCVN3: T + ư + ơ + n
    assert_eq!(td_trunc, "Tươn");
}

#[test]
fn test_read_fixed_str_without_null_terminator() {
    // Edge case: 8 bytes completely filled without 0x00
    let raw = b"ABCDEFGH";
    let mut reader = PacketReader::new(raw);
    let s = reader.read_fixed_tcvn3_str(8).unwrap();
    assert_eq!(s, "ABCDEFGH");
    assert!(reader.is_empty());
}

#[test]
fn test_variable_tcvn3_str() {
    let mut writer = PacketWriter::new();
    writer.write_u8(0x28); // Opcode
    writer.write_variable_tcvn3_str("Tương Dương - Biện Kinh");

    let bytes = writer.freeze();
    let mut reader = PacketReader::new(&bytes);
    assert_eq!(reader.read_u8().unwrap(), 0x28);
    let content = reader.read_remaining_tcvn3_str().unwrap();
    assert_eq!(content, "Tương Dương - Biện Kinh");
}

#[test]
fn test_finish_with_u16_len_at_offset1() {
    let mut writer = PacketWriter::new();
    writer.write_u8(0x55); // Opcode
    writer.write_u16_le(0); // Placeholder for wLength
    writer.write_u32_le(0x12345678);
    writer.write_fixed_tcvn3_str("Thông báo hệ thống", 32);

    let bytes = writer.finish_with_u16_len_at_offset1().unwrap();

    let total_len = bytes.len();
    assert_eq!(total_len, 1 + 2 + 4 + 32); // 39 bytes
    let expected_w_len = (total_len - 1) as u16; // 38

    let actual_w_len = u16::from_le_bytes([bytes[1], bytes[2]]);
    assert_eq!(actual_w_len, expected_w_len);
}

#[test]
fn test_reader_unexpected_eof() {
    let data = [1u8, 2, 3];
    let mut reader = PacketReader::new(&data);
    assert_eq!(reader.read_u8().unwrap(), 1);
    assert_eq!(
        reader.read_u32_le(),
        Err(ProtocolError::UnexpectedEof {
            expected: 4,
            actual: 2
        })
    );
}

#[derive(Debug, PartialEq, Eq)]
struct TestSyncPacket {
    player_id: u32,
    pos: (i32, i32),
    name: String,
}

impl GamePacket for TestSyncPacket {
    fn opcode(&self) -> u8 {
        0x23
    }
}

impl EncodePacket for TestSyncPacket {
    fn encode(&self, writer: &mut PacketWriter) -> Result<(), ProtocolError> {
        writer.write_u8(self.opcode());
        writer.write_u32_le(self.player_id);
        writer.write_pos_i32(self.pos.0, self.pos.1);
        writer.write_fixed_tcvn3_str(&self.name, 32);
        Ok(())
    }
}

impl DecodePacket for TestSyncPacket {
    fn decode(reader: &mut PacketReader<'_>) -> Result<Self, ProtocolError> {
        let op = reader.read_u8()?;
        if op != 0x23 {
            return Err(ProtocolError::LengthMismatch {
                opcode: op,
                expected: 0x23,
                actual: op as usize,
            });
        }
        let player_id = reader.read_u32_le()?;
        let pos = reader.read_pos_i32()?;
        let name = reader.read_fixed_tcvn3_str(32)?;
        Ok(Self {
            player_id,
            pos,
            name,
        })
    }
}

#[test]
fn test_packet_trait_encode_decode() {
    let packet = TestSyncPacket {
        player_id: 998877,
        pos: (1600, 3200),
        name: "Võ Đang Chưởng Môn".to_string(),
    };

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();

    let bytes = writer.freeze();
    let mut reader = PacketReader::new(&bytes);
    let decoded = TestSyncPacket::decode(&mut reader).unwrap();

    assert_eq!(decoded, packet);
    assert!(reader.is_empty());
}

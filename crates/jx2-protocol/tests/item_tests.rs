use jx2_protocol::{
    validate_c2s_frame, C2sPlayerBuyCmd, C2sPlayerMoveItem, C2sTradeApplyStart, C2sTradeCmd,
    C2sTradeGetItem, C2sTradeMoneySync, C2sTradePutItem, C2sTradeReplyStart, C2sTradeStateChange,
    DecodePacket, EncodePacket, GamePacket, ItemGridCoord, PacketReader, PacketWriter, ProtocolError,
    S2cItemSync, S2cOpenSaleBoxSync, S2cPlayerMoveItemSync,
};

#[test]
fn test_item_sync_roundtrip_fixed_97_bytes() {
    let mut item = S2cItemSync::new(
        100501,
        1, // Genre = Trang bị
        2, // Detail = Áo
        305,
        80, // Đẳng cấp 80
        2,  // Hệ Thổ
        ItemGridCoord::new(1, 4, 2),
    );
    item.luck = 15;
    item.magic_level = [10, 20, 30];
    item.magic_value = [150, 300, 450];
    item.bit_flags = 0x01 | 0x04; // Khóa + Giám định
    item.enhance = 7;             // +7
    item.cur_durability = 85;
    item.max_durability = 100;
    item.stack_count = 1;
    item.max_stack_count = 1;
    item.expire_time = 1750000000;
    item.price = 50000;
    item.generator_param = [0x5a; 28];
    item.random_seed = 0x12345678;
    item.extra_param = [1, 2, 3, 4, 5, 6];

    assert_eq!(item.opcode(), 0x31);

    let mut writer = PacketWriter::new();
    item.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    // Exact 97 bytes
    assert_eq!(bytes.len(), 97);
    assert_eq!(bytes[0], 0x31);
    // u32 wLength = 96 (0x60) at +0x01..+0x05
    assert_eq!(&bytes[1..5], &96u32.to_le_bytes());
    assert_eq!(&bytes[5..9], &100501u32.to_le_bytes());
    assert_eq!(bytes[9], 1);
    assert_eq!(bytes[10], 2);
    assert_eq!(&bytes[11..13], &305u16.to_le_bytes());
    assert_eq!(&bytes[13..17], &80u32.to_le_bytes());
    assert_eq!(bytes[17], 2); // Series
    assert_eq!(&bytes[18..22], &15u32.to_le_bytes()); // Luck
    assert_eq!(bytes[0x26], 7); // Enhance +7
    assert_eq!(bytes[0x5e], 1); // Room
    assert_eq!(bytes[0x5f], 4); // X
    assert_eq!(bytes[0x60], 2); // Y

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cItemSync::decode(&mut reader).unwrap();
    assert_eq!(decoded, item);
    assert!(reader.is_empty());
}

#[test]
fn test_item_sync_with_custom_str() {
    let mut item = S2cItemSync::new(
        200999,
        3,
        1,
        1001,
        99,
        0,
        ItemGridCoord::new(0, 1, 0), // Trang bị trên người
    );
    item.custom_str = "Huyen Tinh Thanh Lenh".to_string();

    let mut writer = PacketWriter::new();
    item.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    let custom_bytes_len = jx2_data::utf8_to_tcvn3(&item.custom_str).len();
    assert_eq!(bytes.len(), 97 + custom_bytes_len);

    let w_len = u32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]) as usize;
    assert_eq!(w_len + 1, 97 + custom_bytes_len);

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cItemSync::decode(&mut reader).unwrap();
    assert_eq!(decoded.item_id, item.item_id);
    assert_eq!(decoded.custom_str, item.custom_str);
    assert!(reader.is_empty());

    // Test buffer with declared total_len < 97 bytes
    let tiny_bytes = vec![0x31u8, 50, 0, 0, 0];
    let mut reader_tiny = PacketReader::new(&tiny_bytes);
    assert_eq!(
        S2cItemSync::decode(&mut reader_tiny),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x31,
            expected: 97,
            actual: 51,
        })
    );

    // Non-zero upper bytes in u32 wLength (+0x03..+0x05) must fail PacketTooLarge
    let mut bad_upper = bytes.to_vec();
    bad_upper[3] = 1;
    assert!(matches!(
        S2cItemSync::decode(&mut PacketReader::new(&bad_upper)),
        Err(ProtocolError::PacketTooLarge { .. })
    ));
}

#[test]
fn test_item_move_roundtrip_7_bytes() {
    let move_cmd = C2sPlayerMoveItem::new(
        ItemGridCoord::new(1, 2, 3), // F4 bag, ô (2, 3)
        ItemGridCoord::new(0, 5, 0), // Trang bị vũ khí
    );
    assert_eq!(move_cmd.opcode(), 0x25);
    assert_eq!(C2sPlayerMoveItem::PACKET_SIZE, 7);

    let mut writer = PacketWriter::new();
    move_cmd.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 7);
    assert_eq!(bytes[0], 0x25);
    assert_eq!(bytes[1], 1); // from_room
    assert_eq!(bytes[2], 2); // from_x
    assert_eq!(bytes[3], 3); // from_y
    assert_eq!(bytes[4], 0); // to_room
    assert_eq!(bytes[5], 5); // to_x
    assert_eq!(bytes[6], 0); // to_y

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sPlayerMoveItem::decode(&mut reader).unwrap();
    assert_eq!(decoded, move_cmd);
    assert!(reader.is_empty());
}

#[test]
fn test_player_move_item_sync_9_bytes() {
    let packet = S2cPlayerMoveItemSync::new(0x01020304, 88888);
    assert_eq!(packet.opcode(), 0x38);
    assert_eq!(S2cPlayerMoveItemSync::PACKET_SIZE, 9);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 9);
    assert_eq!(bytes[0], 0x38);
    assert_eq!(&bytes[1..5], &0x01020304i32.to_le_bytes());
    assert_eq!(&bytes[5..9], &88888u32.to_le_bytes());

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cPlayerMoveItemSync::decode(&mut reader).unwrap();
    assert_eq!(decoded, packet);
    assert!(reader.is_empty());
}

#[test]
fn test_player_buy_cmd_7_bytes() {
    let buy_cmd = C2sPlayerBuyCmd::new([0x01, 0x02, 0x03], 5, 257);
    assert_eq!(buy_cmd.opcode(), 0x27);
    assert_eq!(C2sPlayerBuyCmd::PACKET_SIZE, 7);

    let mut writer = PacketWriter::new();
    buy_cmd.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 7);
    assert_eq!(bytes[0], 0x27);
    assert_eq!(&bytes[1..4], &[0x01, 0x02, 0x03]);
    assert_eq!(bytes[4], 5);
    assert_eq!(&bytes[5..7], &257u16.to_le_bytes());

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sPlayerBuyCmd::decode(&mut reader).unwrap();
    assert_eq!(decoded, buy_cmd);
    assert!(reader.is_empty());
}

#[test]
fn test_open_sale_box_sync_21_bytes() {
    let packet = S2cOpenSaleBoxSync::new(101, 100, 2, 50);
    assert_eq!(packet.opcode(), 0x43);
    assert_eq!(S2cOpenSaleBoxSync::PACKET_SIZE, 21);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 21);
    assert_eq!(bytes[0], 0x43);
    assert_eq!(&bytes[1..5], &101u32.to_le_bytes());
    assert_eq!(&bytes[5..9], &100u32.to_le_bytes());
    assert_eq!(&bytes[9..13], &2u32.to_le_bytes());
    assert_eq!(&bytes[13..17], &50u32.to_le_bytes());
    assert_eq!(&bytes[17..21], &0u32.to_le_bytes());

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cOpenSaleBoxSync::decode(&mut reader).unwrap();
    assert_eq!(decoded, packet);
    assert!(reader.is_empty());
}

#[test]
fn test_trade_all_commands_roundtrip() {
    // 1. C2sTradeApplyStart (0x34, 5 bytes: opcode + u32 target_player_id)
    let apply = C2sTradeApplyStart::new(1234);
    assert_eq!(apply.opcode(), 0x34);
    assert_eq!(C2sTradeApplyStart::PACKET_SIZE, 5);
    let mut writer = PacketWriter::new();
    apply.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 5);
    assert_eq!(validate_c2s_frame(&bytes), Ok(5));
    let mut reader = PacketReader::new(&bytes);
    assert_eq!(C2sTradeApplyStart::decode(&mut reader).unwrap(), apply);

    // 2. C2sTradeReplyStart (0x35, 6 bytes: opcode + u8 accept + u32 target_player_id)
    let reply = C2sTradeReplyStart::new(true, 1234);
    assert_eq!(reply.opcode(), 0x35);
    assert_eq!(C2sTradeReplyStart::PACKET_SIZE, 6);
    let mut writer = PacketWriter::new();
    reply.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 6);
    assert_eq!(validate_c2s_frame(&bytes), Ok(6));
    let mut reader = PacketReader::new(&bytes);
    assert_eq!(C2sTradeReplyStart::decode(&mut reader).unwrap(), reply);

    // 3. C2sTradePutItem (0x36, 6 bytes: opcode + room/src_x/src_y/dst_x/dst_y)
    let put_item = C2sTradePutItem::new(1, 2, 3, 4, 5);
    assert_eq!(put_item.opcode(), 0x36);
    assert_eq!(C2sTradePutItem::PACKET_SIZE, 6);
    let mut writer = PacketWriter::new();
    put_item.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 6);
    assert_eq!(validate_c2s_frame(&bytes), Ok(6));
    let mut reader = PacketReader::new(&bytes);
    assert_eq!(C2sTradePutItem::decode(&mut reader).unwrap(), put_item);

    // 4. C2sTradeGetItem (0x37, 3 bytes: opcode + u8 x + u8 y)
    let get_item = C2sTradeGetItem::new(1, 2);
    assert_eq!(get_item.opcode(), 0x37);
    assert_eq!(C2sTradeGetItem::PACKET_SIZE, 3);
    let mut writer = PacketWriter::new();
    get_item.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 3);
    assert_eq!(validate_c2s_frame(&bytes), Ok(3));
    let mut reader = PacketReader::new(&bytes);
    assert_eq!(C2sTradeGetItem::decode(&mut reader).unwrap(), get_item);

    // 5. C2sTradeMoneySync (0x38, 5 bytes: opcode + i32 money)
    let money = C2sTradeMoneySync::new(1000000);
    assert_eq!(money.opcode(), 0x38);
    assert_eq!(C2sTradeMoneySync::PACKET_SIZE, 5);
    let mut writer = PacketWriter::new();
    money.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 5);
    assert_eq!(validate_c2s_frame(&bytes), Ok(5));
    let mut reader = PacketReader::new(&bytes);
    assert_eq!(C2sTradeMoneySync::decode(&mut reader).unwrap(), money);

    // 6. C2sTradeStateChange (0x39, 2 bytes: opcode + u8 new_state)
    let state = C2sTradeStateChange::new(1); // Locked
    assert_eq!(state.opcode(), 0x39);
    assert_eq!(C2sTradeStateChange::PACKET_SIZE, 2);
    let mut writer = PacketWriter::new();
    state.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 2);
    assert_eq!(validate_c2s_frame(&bytes), Ok(2));
    let mut reader = PacketReader::new(&bytes);
    assert_eq!(C2sTradeStateChange::decode(&mut reader).unwrap(), state);

    // 7. C2sTradeCmd enum
    let cmd = C2sTradeCmd::ApplyStart(apply);
    assert_eq!(cmd.opcode(), 0x34);
    let mut writer = PacketWriter::new();
    cmd.encode(&mut writer).unwrap();
    assert_eq!(writer.freeze().len(), 5);
}


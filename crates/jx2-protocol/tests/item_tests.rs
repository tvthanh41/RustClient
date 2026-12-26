use jx2_protocol::{
    box_password_md5_hex, validate_c2s_frame, validate_s2c_frame, C2sBoxOperation, C2sPlayerBuyCmd,
    C2sPlayerMoveItem, C2sRepairItem, C2sSellItem, C2sSeparateItem, C2sTradeApplyStart,
    C2sTradeCmd, C2sTradeGetItem, C2sTradeMoneySync, C2sTradePutItem, C2sTradeReplyStart,
    C2sTradeStateChange, C2sUseItem, DecodePacket, EncodePacket, GamePacket, ItemGridCoord,
    PacketReader, PacketWriter, ProtocolDispatcher, ProtocolError, S2cBoxOperationSync,
    S2cIdentifyItemSync, S2cItemCountSync, S2cItemDurabilitySync, S2cItemMoved, S2cItemSync,
    S2cOpenSaleSync, S2cOpenStoreBoxSync, S2cQuickBarSync, ServerPacket,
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
    item.enhance = 7; // +7
    item.cur_durability = 85;
    item.max_durability = 100;
    item.lingqi = 12;
    item.max_lingqi = 24;
    item.expire_time = 1750000000;
    item.price = 50000;
    item.timeout_flag = 1;
    item.generator_param = [0x5a; 28];
    item.expiration_timeout = 0x1234_5678;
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
    assert_eq!(&bytes[0x27..0x29], &100u16.to_le_bytes()); // max_durability
    assert_eq!(&bytes[0x29..0x2b], &85u16.to_le_bytes()); // cur_durability
    assert_eq!(&bytes[0x2b..0x2d], &12u16.to_le_bytes()); // lingqi
    assert_eq!(&bytes[0x2d..0x2f], &24u16.to_le_bytes()); // max_lingqi
    assert_eq!(bytes[0x37], 1); // timeout_flag
    assert_eq!(&bytes[0x54..0x58], &0x1234_5678u32.to_le_bytes()); // expiration_timeout
    assert_eq!(bytes[0x5e], 1); // Room
    assert_eq!(bytes[0x5f], 4); // X
    assert_eq!(bytes[0x60], 2); // Y

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cItemSync::decode(&mut reader).unwrap();
    assert_eq!(decoded, item);
    assert!(reader.is_empty());
}

#[test]
fn item_sync_preserves_raw_tail() {
    let mut raw = [0u8; 100];
    raw[0..5].copy_from_slice(&[0x31, 0x63, 0, 0, 0]);
    raw[5..9].copy_from_slice(&[0x78, 0x56, 0x34, 0x12]);
    raw[0x5e..0x61].copy_from_slice(&[1, 4, 2]);
    raw[0x61..0x64].copy_from_slice(&[0xfd, 0x00, 0x81]);

    let mut reader = PacketReader::new(&raw);
    let decoded = S2cItemSync::decode(&mut reader).unwrap();
    assert_eq!(decoded.item_id, 0x1234_5678);
    assert_eq!(decoded.coord, ItemGridCoord::new(1, 4, 2));
    assert_eq!(decoded.custom_tail, vec![0xfd, 0x00, 0x81]);
    assert!(reader.is_empty());

    let mut writer = PacketWriter::new();
    decoded.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.as_ref(), &raw);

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
    let move_cmd = C2sPlayerMoveItem::new(ItemGridCoord::new(1, 2, 3), ItemGridCoord::new(0, 5, 0));
    assert_eq!(move_cmd.opcode(), 0x25);
    assert_eq!(C2sPlayerMoveItem::PACKET_SIZE, 7);

    let mut writer = PacketWriter::new();
    move_cmd.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 7);
    assert_eq!(bytes[0], 0x25);
    assert_eq!(bytes[1], 1);
    assert_eq!(bytes[2], 2);
    assert_eq!(bytes[3], 3);
    assert_eq!(bytes[4], 0);
    assert_eq!(bytes[5], 5);
    assert_eq!(bytes[6], 0);

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sPlayerMoveItem::decode(&mut reader).unwrap();
    assert_eq!(decoded, move_cmd);
    assert!(reader.is_empty());
}

#[test]
fn quickbar_sync_preserves_reserved_bits() {
    let raw = [0x38, 0xa9, 0x2a, 0, 0x80, 0x78, 0x56, 0x34, 0x12];
    let mut dispatcher = ProtocolDispatcher::new();
    let pkt = dispatcher.decode_s2c(&raw).unwrap();

    let packet = match pkt {
        ServerPacket::QuickBarSync(p) => p,
        other => panic!("unexpected packet variant: {other:?}"),
    };
    assert_eq!(packet.opcode(), 0x38);
    assert_eq!(S2cQuickBarSync::PACKET_SIZE, 9);
    assert_eq!(packet.packed_slot, 0x8000_2aa9);
    assert_eq!(packet.raw_value, 0x1234_5678);
    assert_eq!(packet.column(), 1);
    assert_eq!(packet.page(), 1);
    assert_eq!(packet.entry_type(), 5);
    assert_eq!(packet.parameter(), 42);

    let encoded = dispatcher
        .encode_s2c(&ServerPacket::QuickBarSync(packet))
        .unwrap();
    assert_eq!(encoded.as_ref(), &raw);
}

#[test]
fn test_player_buy_cmd_7_bytes() {
    let buy_cmd = C2sPlayerBuyCmd::new(0x01, 0x02, 0x03, 5, 257).unwrap();
    assert_eq!(buy_cmd.opcode(), 0x27);
    assert_eq!(C2sPlayerBuyCmd::PACKET_SIZE, 7);

    let mut writer = PacketWriter::new();
    buy_cmd.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 7);
    assert_eq!(bytes[0], 0x27);
    assert_eq!(bytes[1], 0x01); // dest_y
    assert_eq!(bytes[2], 0x02); // dest_x
    assert_eq!(bytes[3], 0x03); // dest_room
    assert_eq!(bytes[4], 5); // buy_idx
    assert_eq!(&bytes[5..7], &257u16.to_le_bytes());

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sPlayerBuyCmd::decode(&mut reader).unwrap();
    assert_eq!(decoded, buy_cmd);
    assert!(reader.is_empty());

    // Boundary counts 1 and 1000 succeed; 0 and 1001 are rejected on new, encode, and decode.
    assert!(C2sPlayerBuyCmd::for_bag(0, 1).is_ok());
    assert!(C2sPlayerBuyCmd::for_bag(0, 1000).is_ok());
    assert!(matches!(
        C2sPlayerBuyCmd::for_bag(0, 0),
        Err(ProtocolError::InvalidField(_))
    ));
    assert!(matches!(
        C2sPlayerBuyCmd::for_bag(0, 1001),
        Err(ProtocolError::InvalidField(_))
    ));

    let invalid_zero = C2sPlayerBuyCmd {
        dest_y: 0,
        dest_x: 0,
        dest_room: 2,
        buy_idx: 1,
        count: 0,
    };
    let mut w = PacketWriter::new();
    assert!(matches!(
        invalid_zero.encode(&mut w),
        Err(ProtocolError::InvalidField(_))
    ));

    let raw_over = [0x27u8, 0, 0, 2, 1, 0xe9, 0x03]; // count = 1001
    assert!(matches!(
        C2sPlayerBuyCmd::decode(&mut PacketReader::new(&raw_over)),
        Err(ProtocolError::InvalidField(_))
    ));
}

#[test]
fn test_identify_item_sync_21_bytes() {
    let packet = S2cIdentifyItemSync::new(
        101,
        0x1234_5678,
        [1, 2, 3, 4, 5, 6],
        [10, 20, 30, 40, 50, 60],
    );
    assert_eq!(packet.opcode(), 0x43);
    assert_eq!(S2cIdentifyItemSync::PACKET_SIZE, 21);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 21);
    assert_eq!(bytes[0], 0x43);
    assert_eq!(&bytes[1..5], &101u32.to_le_bytes());
    assert_eq!(&bytes[5..9], &0x1234_5678u32.to_le_bytes());
    assert_eq!(&bytes[9..15], &[1, 2, 3, 4, 5, 6]);
    assert_eq!(&bytes[15..21], &[10, 20, 30, 40, 50, 60]);
    assert_eq!(validate_s2c_frame(&bytes), Ok(21));

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cIdentifyItemSync::decode(&mut reader).unwrap();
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

#[test]
fn test_item_moved_roundtrip() {
    let packet = S2cItemMoved::new(0x1234_5678, ItemGridCoord::new(2, 4, 7));
    assert_eq!(packet.opcode(), 0x33);
    assert_eq!(S2cItemMoved::SUB_TYPE, 0x0b);
    assert_eq!(S2cItemMoved::PACKET_SIZE, 10);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 10);
    assert_eq!(bytes[0], 0x33);
    assert_eq!(bytes[1], 0x0b);
    assert_eq!(&bytes[2..6], &0x1234_5678u32.to_le_bytes());
    assert_eq!(&bytes[6..10], &[2, 4, 7, 0]);
    assert_eq!(validate_s2c_frame(&bytes), Ok(10));

    let mut reader = PacketReader::new(&bytes);
    assert_eq!(S2cItemMoved::decode(&mut reader).unwrap(), packet);
    assert!(reader.is_empty());
}

#[test]
fn test_separate_item_roundtrip() {
    let packet = C2sSeparateItem::new(ItemGridCoord::new(1, 3, 2), 25);
    assert_eq!(packet.opcode(), 0x40);
    assert_eq!(C2sSeparateItem::PACKET_SIZE, 6);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 6);
    assert_eq!(bytes[0], 0x40);
    assert_eq!(&bytes[1..4], &[1, 3, 2]);
    assert_eq!(&bytes[4..6], &25u16.to_le_bytes());
    assert_eq!(validate_c2s_frame(&bytes), Ok(6));

    let mut reader = PacketReader::new(&bytes);
    assert_eq!(C2sSeparateItem::decode(&mut reader).unwrap(), packet);
    assert!(reader.is_empty());
}

#[test]
fn test_item_count_sync_roundtrip() {
    let packet = S2cItemCountSync::new(1024, 50);
    assert_eq!(packet.opcode(), 0x3b);
    assert_eq!(S2cItemCountSync::PACKET_SIZE, 7);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 7);
    assert_eq!(bytes[0], 0x3b);
    assert_eq!(&bytes[1..5], &1024u32.to_le_bytes());
    assert_eq!(&bytes[5..7], &50u16.to_le_bytes());
    assert_eq!(validate_s2c_frame(&bytes), Ok(7));

    let mut reader = PacketReader::new(&bytes);
    assert_eq!(S2cItemCountSync::decode(&mut reader).unwrap(), packet);
    assert!(reader.is_empty());
}

#[test]
fn test_item_durability_sync_roundtrip() {
    let packet = S2cItemDurabilitySync::new(2050, 85, 100);
    assert_eq!(packet.opcode(), 0x44);
    assert_eq!(S2cItemDurabilitySync::PACKET_SIZE, 9);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 9);
    assert_eq!(bytes[0], 0x44);
    assert_eq!(&bytes[1..5], &2050u32.to_le_bytes());
    assert_eq!(&bytes[5..7], &85i16.to_le_bytes());
    assert_eq!(&bytes[7..9], &100i16.to_le_bytes());
    assert_eq!(validate_s2c_frame(&bytes), Ok(9));

    let mut reader = PacketReader::new(&bytes);
    assert_eq!(S2cItemDurabilitySync::decode(&mut reader).unwrap(), packet);
    assert!(reader.is_empty());
}

#[test]
fn test_storage_and_merchant_codecs_roundtrip() {
    // 1. S2cOpenSaleSync (0x32 sub 0x00, 6 B)
    let open_sale = S2cOpenSaleSync::with_default_rate(42);
    assert_eq!(open_sale.price_rate, 100);
    let mut w = PacketWriter::new();
    open_sale.encode(&mut w).unwrap();
    let b = w.freeze();
    assert_eq!(b.as_ref(), &[0x32, 0x00, 42, 0, 100, 0]);
    assert_eq!(validate_s2c_frame(&b), Ok(6));
    assert_eq!(
        S2cOpenSaleSync::decode(&mut PacketReader::new(&b)).unwrap(),
        open_sale
    );

    // 2. S2cOpenStoreBoxSync (0x32 sub 0x0e, 6 B)
    let open_box = S2cOpenStoreBoxSync::new(0x0000_020e);
    let mut w = PacketWriter::new();
    open_box.encode(&mut w).unwrap();
    let b = w.freeze();
    assert_eq!(b.len(), 6);
    assert_eq!(&b[..2], &[0x32, 0x0e]);
    assert_eq!(&b[2..6], &0x0000_020eu32.to_le_bytes());
    assert_eq!(validate_s2c_frame(&b), Ok(6));
    assert_eq!(
        S2cOpenStoreBoxSync::decode(&mut PacketReader::new(&b)).unwrap(),
        open_box
    );

    // 3. S2cBoxOperationSync (0x4b, 10 B)
    let box_sync = S2cBoxOperationSync::new(4, 0x020f, 0);
    let mut w = PacketWriter::new();
    box_sync.encode(&mut w).unwrap();
    let b = w.freeze();
    assert_eq!(b.len(), 10);
    assert_eq!(b[0], 0x4b);
    assert_eq!(b[1], 4);
    assert_eq!(&b[2..6], &0x020fu32.to_le_bytes());
    assert_eq!(&b[6..10], &0u32.to_le_bytes());
    assert_eq!(validate_s2c_frame(&b), Ok(10));
    assert_eq!(
        S2cBoxOperationSync::decode(&mut PacketReader::new(&b)).unwrap(),
        box_sync
    );

    // 4. C2sBoxOperation (0x3c, 130 B) + uppercase 32-char MD5 hex padded to 64 B
    assert_eq!(
        box_password_md5_hex("123"),
        "202CB962AC59075B964B07152D234B70"
    );
    let set_pw = C2sBoxOperation::set_password("123").unwrap();
    let mut w = PacketWriter::new();
    set_pw.encode(&mut w).unwrap();
    let b = w.freeze();
    assert_eq!(b.len(), 130);
    assert_eq!(b[0], 0x3c);
    assert_eq!(b[1], C2sBoxOperation::OP_SET_PASSWORD);
    assert_eq!(&b[2..34], b"202CB962AC59075B964B07152D234B70");
    assert!(b[34..66].iter().all(|&byte| byte == 0));
    assert_eq!(&b[66..98], b"202CB962AC59075B964B07152D234B70");
    assert!(b[98..130].iter().all(|&byte| byte == 0));
    assert_eq!(validate_c2s_frame(&b), Ok(130));
    assert_eq!(
        C2sBoxOperation::decode(&mut PacketReader::new(&b)).unwrap(),
        set_pw
    );

    let lock_op = C2sBoxOperation::lock("123", 0x0200).unwrap();
    assert_eq!(lock_op.op_code, C2sBoxOperation::OP_LOCK);
    assert_eq!(&lock_op.new_password_or_mask[..4], &0x0200u32.to_le_bytes());
    assert!(lock_op.new_password_or_mask[4..].iter().all(|&x| x == 0));

    let prep = C2sBoxOperation::prepare_force_unlock(true);
    assert_eq!(prep.op_code, C2sBoxOperation::OP_PREPARE_FORCE_UNLOCK);
    assert_eq!(&prep.old_password_md5[..4], &1u32.to_le_bytes());

    assert!(matches!(
        C2sBoxOperation::set_password("12"),
        Err(ProtocolError::InvalidField(_))
    ));
    assert!(matches!(
        C2sBoxOperation::set_password("123456789"),
        Err(ProtocolError::InvalidField(_))
    ));
    assert!(matches!(
        C2sBoxOperation::new(9, [0; 64], [0; 64]),
        Err(ProtocolError::InvalidSubOpcode {
            opcode: 0x3c,
            sub_opcode: 9
        })
    ));

    // 5. C2sSellItem (0x26/0x04, 6 B)
    let sell = C2sSellItem::new(0x1122_3344);
    let mut w = PacketWriter::new();
    sell.encode(&mut w).unwrap();
    let b = w.freeze();
    assert_eq!(b.as_ref(), &[0x26, 0x04, 0x44, 0x33, 0x22, 0x11]);
    assert_eq!(validate_c2s_frame(&b), Ok(6));
    assert_eq!(
        C2sSellItem::decode(&mut PacketReader::new(&b)).unwrap(),
        sell
    );

    // 6. C2sRepairItem (0x26/0x0c, 0x10, 0x11, 0x12, 6 B)
    for (repair, expected_sub, expected_flag) in [
        (C2sRepairItem::normal(2, 3, 4).unwrap(), 0x0c, 0),
        (C2sRepairItem::special_mode1(1, 0, 5).unwrap(), 0x10, 0),
        (C2sRepairItem::special_mode2(2, 1, 2).unwrap(), 0x11, 0),
        (C2sRepairItem::special_mode3(2, 1, 2).unwrap(), 0x12, 0),
        (C2sRepairItem::special_mode4(1, 2, 0).unwrap(), 0x11, 1),
    ] {
        let mut w = PacketWriter::new();
        repair.encode(&mut w).unwrap();
        let b = w.freeze();
        assert_eq!(b.len(), 6);
        assert_eq!(b[0], 0x26);
        assert_eq!(b[1], expected_sub);
        assert_eq!(b[5], expected_flag);
        assert_eq!(validate_c2s_frame(&b), Ok(6));
        assert_eq!(
            C2sRepairItem::decode(&mut PacketReader::new(&b)).unwrap(),
            repair
        );
    }
    assert!(matches!(
        C2sRepairItem::normal(25, 0, 0),
        Err(ProtocolError::InvalidField(_))
    ));
    assert!(matches!(
        C2sRepairItem::new(0x11, 0, 0, 2, 2),
        Err(ProtocolError::InvalidField(_))
    ));

    // 7. C2sUseItem (0x26/0x02, 6 B)
    let use_item = C2sUseItem::new(2, 0, 0).unwrap();
    let mut w = PacketWriter::new();
    use_item.encode(&mut w).unwrap();
    let b = w.freeze();
    assert_eq!(b.as_ref(), &[0x26, 0x02, 0x02, 0x00, 0x00, 0x7f]);
    assert_eq!(validate_c2s_frame(&b), Ok(6));
    assert_eq!(
        C2sUseItem::decode(&mut PacketReader::new(&b)).unwrap(),
        use_item
    );

    // Non-default trailing byte is preserved on decode and re-encode.
    let custom_trailing = [0x26, 0x02, 2, 1, 3, 0x42];
    let decoded_custom = C2sUseItem::decode(&mut PacketReader::new(&custom_trailing)).unwrap();
    assert_eq!(decoded_custom.coord, ItemGridCoord::new(2, 1, 3));
    assert_eq!(decoded_custom.trailing, 0x42);
    let mut w = PacketWriter::new();
    decoded_custom.encode(&mut w).unwrap();
    assert_eq!(w.freeze().as_ref(), &custom_trailing);

    // Validation failures on new, encode, and decode.
    assert!(matches!(
        C2sUseItem::new(25, 0, 0),
        Err(ProtocolError::InvalidField(_))
    ));
    let invalid_room_pkt = C2sUseItem {
        coord: ItemGridCoord::new(25, 0, 0),
        trailing: C2sUseItem::TRAILING_BYTE,
    };
    let mut w = PacketWriter::new();
    assert!(matches!(
        invalid_room_pkt.encode(&mut w),
        Err(ProtocolError::InvalidField(_))
    ));
    let bad_room_wire = [0x26, 0x02, 25, 0, 0, 0x7f];
    assert!(matches!(
        C2sUseItem::decode(&mut PacketReader::new(&bad_room_wire)),
        Err(ProtocolError::InvalidField(_))
    ));
    let bad_sub_wire = [0x26, 0x03, 2, 0, 0, 0x7f];
    assert!(matches!(
        C2sUseItem::decode(&mut PacketReader::new(&bad_sub_wire)),
        Err(ProtocolError::InvalidSubOpcode {
            opcode: 0x26,
            sub_opcode: 0x03
        })
    ));
}

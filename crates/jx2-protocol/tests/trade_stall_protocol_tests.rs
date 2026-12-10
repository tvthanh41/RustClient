use jx2_protocol::{
    inspect_c2s_frame_len, inspect_s2c_frame_len, validate_c2s_frame, validate_s2c_frame,
    AntiAddictionState, C2sExchangeMoney, C2sOpcode, C2sStallBuy, C2sStallMarkPrice,
    C2sStallSetSellAdv, C2sStallSetSellState, C2sStallViewStall, C2sTradePutItem,
    C2sTradeStateChange, ClientPacket, DecodePacket, EncodePacket, ItemGridCoord, PacketLengthSpec,
    PacketReader, PacketWriter, ProtocolDispatcher, ProtocolError, RoleSex, S2cBagSilverSync,
    S2cExchangeMoney, S2cItemSync, S2cOpcode, S2cOpenUiSync, S2cPlayerNormalSync, S2cStallAdvSync,
    S2cStallRestoreSync, S2cStorageSilverSync, S2cSystemMessageId, S2cTradeApplySync,
    S2cTradeMoneySync, S2cTradeStartSync, S2cTradeStateSync, ServerPacket, StallItemPrice,
};

#[test]
fn player_normal_sync_silver_and_anti_addiction_offsets() {
    let pkt = S2cPlayerNormalSync {
        player_id: 0x1020_3040,
        sex: u8::from(RoleSex::Male),
        figure: 1,
        level: 50,
        camp: 2,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 0,
        exp_high: 0,
        stat_15: 0,
        stat_17: 0,
        stat_19: 0,
        stat_1b: 0,
        stat_1d: 0,
        field_1f: 100,
        life: 100,
        field_27: 0,
        mana: 50,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags: 0,
        bag_silver: 123_456_789,
        storage_silver: 987_654_321,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: "TestPlayer".to_string(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState {
            kind: 1,
            value_lo: 10_800,
            value_hi: 18_000,
        },
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    };

    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher
        .encode_s2c(&ServerPacket::PlayerNormalSync(Box::new(pkt.clone())))
        .unwrap();
    assert_eq!(bytes.len(), 273);
    assert_eq!(
        i32::from_le_bytes(bytes[0x3f..0x43].try_into().unwrap()),
        123_456_789
    );
    assert_eq!(
        i32::from_le_bytes(bytes[0x43..0x47].try_into().unwrap()),
        987_654_321
    );
    assert_eq!(bytes[0xf0], 1);
    assert_eq!(
        u32::from_le_bytes(bytes[0xf1..0xf5].try_into().unwrap()),
        10_800
    );
    assert_eq!(
        u32::from_le_bytes(bytes[0xf5..0xf9].try_into().unwrap()),
        18_000
    );

    let decoded = dispatcher.decode_s2c(&bytes).unwrap();
    let ServerPacket::PlayerNormalSync(decoded) = decoded else {
        panic!("expected PlayerNormalSync");
    };
    assert_eq!(decoded.bag_silver, 123_456_789);
    assert_eq!(decoded.storage_silver, 987_654_321);
    assert_eq!(
        decoded.anti_addiction,
        AntiAddictionState {
            kind: 1,
            value_lo: 10_800,
            value_hi: 18_000,
        }
    );
    assert_eq!(*decoded, pkt);
}

#[test]
fn trade_s2c_back_to_back_stream_framing_zero_desync() {
    let expected_packets = vec![
        ServerPacket::SystemMessageId(S2cSystemMessageId::new(0x044e)),
        ServerPacket::TradeStateSync(S2cTradeStateSync::new(
            S2cTradeStateSync::STATE_PARTNER_LOCKED,
        )),
        ServerPacket::TradeMoneySync(S2cTradeMoneySync::new(1_250_000)),
        ServerPacket::TradeStartSync(S2cTradeStartSync::new(75, 0xCAFE_BABE)),
        ServerPacket::TradeApplySync(S2cTradeApplySync::new(0xDEAD_BEEF)),
    ];
    let expected_sizes = [3usize, 2, 5, 6, 5];

    let mut dispatcher = ProtocolDispatcher::new();
    let mut stream = Vec::new();
    for (pkt, &expected_len) in expected_packets.iter().zip(&expected_sizes) {
        let encoded = dispatcher.encode_s2c(pkt).unwrap();
        assert_eq!(encoded.len(), expected_len);
        assert_eq!(validate_s2c_frame(&encoded), Ok(expected_len));
        stream.extend_from_slice(&encoded);
    }
    assert_eq!(stream.len(), 21);

    let mut offset = 0usize;
    let mut decoded_packets = Vec::new();
    while offset < stream.len() {
        let frame_len = inspect_s2c_frame_len(&stream[offset..]).unwrap();
        let frame = &stream[offset..offset + frame_len];
        decoded_packets.push(dispatcher.decode_s2c(frame).unwrap());
        offset += frame_len;
    }
    assert_eq!(offset, stream.len());
    assert_eq!(decoded_packets, expected_packets);
    assert_eq!(dispatcher.stats().error_count, 0);
}

#[test]
fn trade_c2s_state_change_constants_and_put_item_layout() {
    assert_eq!(C2sTradeStateChange::STATE_CANCEL, 0);
    assert_eq!(C2sTradeStateChange::STATE_LOCK, 1);
    assert_eq!(C2sTradeStateChange::STATE_CONFIRM, 2);

    let put = C2sTradePutItem::new(2, 1, 4, 0, 2);
    let mut w = PacketWriter::new();
    put.encode(&mut w).unwrap();
    let bytes = w.freeze();
    assert_eq!(&bytes[..], &[0x36, 2, 1, 4, 0, 2]);
    assert_eq!(validate_c2s_frame(&bytes), Ok(6));
}

#[test]
fn silver_and_open_ui_subcodes_and_exchange_money_roundtrip() {
    let mut dispatcher = ProtocolDispatcher::new();

    // S2C 0x32/0x02 BagSilverSync
    let bag_pkt = ServerPacket::BagSilverSync(S2cBagSilverSync::new(2_000_000_000));
    let bag_bytes = dispatcher.encode_s2c(&bag_pkt).unwrap();
    assert_eq!(bag_bytes.len(), 6);
    assert_eq!(bag_bytes[0], 0x32);
    assert_eq!(bag_bytes[1], 0x02);
    assert_eq!(dispatcher.decode_s2c(&bag_bytes).unwrap(), bag_pkt);
    let mut reader = PacketReader::new(&bag_bytes);
    assert_eq!(
        S2cBagSilverSync::decode(&mut reader).unwrap(),
        S2cBagSilverSync::new(2_000_000_000)
    );

    // S2C 0x32/0x21 StorageSilverSync
    let storage_pkt = ServerPacket::StorageSilverSync(S2cStorageSilverSync::new(500_000));
    let storage_bytes = dispatcher.encode_s2c(&storage_pkt).unwrap();
    assert_eq!(storage_bytes.len(), 6);
    assert_eq!(storage_bytes[0], 0x32);
    assert_eq!(storage_bytes[1], 0x21);
    assert_eq!(dispatcher.decode_s2c(&storage_bytes).unwrap(), storage_pkt);
    let mut reader = PacketReader::new(&storage_bytes);
    assert_eq!(
        S2cStorageSilverSync::decode(&mut reader).unwrap(),
        S2cStorageSilverSync::new(500_000)
    );

    // S2C 0x32/0x07 OpenUiSync(0x000e, 0x0001) -> [0x32, 0x07, 0x0e, 0x00, 0x01, 0x00]
    let open_ui = S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_STALL, 0x0001);
    let open_pkt = ServerPacket::OpenUiSync(open_ui);
    let open_bytes = dispatcher.encode_s2c(&open_pkt).unwrap();
    assert_eq!(&open_bytes[..], &[0x32, 0x07, 0x0e, 0x00, 0x01, 0x00]);
    assert_eq!(dispatcher.decode_s2c(&open_bytes).unwrap(), open_pkt);
    let mut reader = PacketReader::new(&open_bytes);
    assert_eq!(S2cOpenUiSync::decode(&mut reader).unwrap(), open_ui);

    // S2C 0x32/0x07 OpenUiSync(UI_ID_SKILL = 0x0001, param = 0/1/2)
    for param in [0u16, 1, 2] {
        let skill_ui = S2cOpenUiSync::new(S2cOpenUiSync::UI_ID_SKILL, param);
        let skill_pkt = ServerPacket::OpenUiSync(skill_ui);
        let skill_bytes = dispatcher.encode_s2c(&skill_pkt).unwrap();
        assert_eq!(
            &skill_bytes[..],
            &[0x32, 0x07, 0x01, 0x00, param as u8, (param >> 8) as u8]
        );
        assert_eq!(dispatcher.decode_s2c(&skill_bytes).unwrap(), skill_pkt);
        let mut reader = PacketReader::new(&skill_bytes);
        assert_eq!(S2cOpenUiSync::decode(&mut reader).unwrap(), skill_ui);
    }

    // C2S 0x3b ExchangeMoney & S2C 0x4a ExchangeMoneySync
    let c2s_ex = ClientPacket::ExchangeMoney(C2sExchangeMoney::new(2, 3, 250_000));
    let c2s_ex_bytes = dispatcher.encode_c2s(&c2s_ex).unwrap();
    assert_eq!(c2s_ex_bytes.len(), 7);
    assert_eq!(validate_c2s_frame(&c2s_ex_bytes), Ok(7));
    assert_eq!(dispatcher.decode_c2s(&c2s_ex_bytes).unwrap(), c2s_ex);

    let s2c_ex = ServerPacket::ExchangeMoney(S2cExchangeMoney::new(2, 3, 250_000));
    let s2c_ex_bytes = dispatcher.encode_s2c(&s2c_ex).unwrap();
    assert_eq!(s2c_ex_bytes.len(), 7);
    assert_eq!(validate_s2c_frame(&s2c_ex_bytes), Ok(7));
    assert_eq!(dispatcher.decode_s2c(&s2c_ex_bytes).unwrap(), s2c_ex);
}

#[test]
fn stall_c2s_and_s2c_roundtrips_and_framing() {
    assert_eq!(
        C2sOpcode::StallMarkPrice.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 17,
            max_size: 65,
        }
    );
    assert_eq!(
        S2cOpcode::StallAdvSync.length_spec(),
        PacketLengthSpec::Fixed(37)
    );
    assert_eq!(
        S2cOpcode::StallRestoreSync.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 41,
            max_size: 321,
        }
    );

    let mut dispatcher = ProtocolDispatcher::new();

    // C2S 0x41 StallSetSellAdv (33 B)
    let adv_c2s = ClientPacket::StallSetSellAdv(C2sStallSetSellAdv::new("Cửa hiệu Tiêu Phong"));
    let adv_bytes = dispatcher.encode_c2s(&adv_c2s).unwrap();
    assert_eq!(adv_bytes.len(), 33);
    assert_eq!(validate_c2s_frame(&adv_bytes), Ok(33));
    assert_eq!(dispatcher.decode_c2s(&adv_bytes).unwrap(), adv_c2s);

    // C2S 0x42 StallMarkPrice (1..=7 items, VariableU32AtOffset1)
    let mark_items = vec![
        StallItemPrice::new(1001, 50_000),
        StallItemPrice::new(1002, 120_500),
        StallItemPrice::new(1003, 999_999),
    ];
    let mark_c2s =
        ClientPacket::StallMarkPrice(C2sStallMarkPrice::new(mark_items.clone()).unwrap());
    let mark_bytes = dispatcher.encode_c2s(&mark_c2s).unwrap();
    let expected_total_len = 9 + mark_items.len() * 8;
    assert_eq!(mark_bytes.len(), expected_total_len);
    let w_len = u32::from_le_bytes(mark_bytes[1..5].try_into().unwrap());
    assert_eq!(w_len as usize, expected_total_len - 1);
    assert_eq!(w_len >> 16, 0, "upper 16 bits of wLen must be 0");
    assert_eq!(validate_c2s_frame(&mark_bytes), Ok(expected_total_len));
    assert_eq!(inspect_c2s_frame_len(&mark_bytes), Ok(expected_total_len));
    assert_eq!(dispatcher.decode_c2s(&mark_bytes).unwrap(), mark_c2s);

    // Max 7 items (65 B)
    let seven_items: Vec<_> = (1..=7)
        .map(|i| StallItemPrice::new(i, i * 10_000))
        .collect();
    let mark_7 = ClientPacket::StallMarkPrice(C2sStallMarkPrice::new(seven_items).unwrap());
    let mark_7_bytes = dispatcher.encode_c2s(&mark_7).unwrap();
    assert_eq!(mark_7_bytes.len(), 65);
    assert_eq!(dispatcher.decode_c2s(&mark_7_bytes).unwrap(), mark_7);

    // C2S 0x43 StallSetSellState (5 B)
    let state_c2s = ClientPacket::StallSetSellState(C2sStallSetSellState::new(1));
    let state_bytes = dispatcher.encode_c2s(&state_c2s).unwrap();
    assert_eq!(state_bytes.len(), 5);
    assert_eq!(dispatcher.decode_c2s(&state_bytes).unwrap(), state_c2s);

    // C2S 0x44 StallViewStall (5 B)
    let view_c2s = ClientPacket::StallViewStall(C2sStallViewStall::new(0x1122_3344));
    let view_bytes = dispatcher.encode_c2s(&view_c2s).unwrap();
    assert_eq!(view_bytes.len(), 5);
    assert_eq!(dispatcher.decode_c2s(&view_bytes).unwrap(), view_c2s);

    // C2S 0x45 StallBuy (13 B)
    let buy_c2s = ClientPacket::StallBuy(C2sStallBuy::new(0x1122_3344, 555, 75_000));
    let buy_bytes = dispatcher.encode_c2s(&buy_c2s).unwrap();
    assert_eq!(buy_bytes.len(), 13);
    assert_eq!(dispatcher.decode_c2s(&buy_bytes).unwrap(), buy_c2s);

    // S2C 0x59 StallAdvSync (37 B)
    let adv_s2c = ServerPacket::StallAdvSync(S2cStallAdvSync::new(0x5566_7788, "Bán đồ VIP"));
    let adv_s2c_bytes = dispatcher.encode_s2c(&adv_s2c).unwrap();
    assert_eq!(adv_s2c_bytes.len(), 37);
    assert_eq!(validate_s2c_frame(&adv_s2c_bytes), Ok(37));
    assert_eq!(dispatcher.decode_s2c(&adv_s2c_bytes).unwrap(), adv_s2c);

    // S2C 0x5b StallRestoreSync (0 items -> 41 B, and 35 items -> 321 B)
    let restore_empty =
        ServerPacket::StallRestoreSync(S2cStallRestoreSync::new("Sạp trống", vec![]).unwrap());
    let restore_empty_bytes = dispatcher.encode_s2c(&restore_empty).unwrap();
    assert_eq!(restore_empty_bytes.len(), 41);
    assert_eq!(
        dispatcher.decode_s2c(&restore_empty_bytes).unwrap(),
        restore_empty
    );

    let full_items: Vec<_> = (1..=35)
        .map(|i| StallItemPrice::new(2000 + i, i * 1_000))
        .collect();
    let restore_full =
        ServerPacket::StallRestoreSync(S2cStallRestoreSync::new("Đủ 35 món", full_items).unwrap());
    let restore_full_bytes = dispatcher.encode_s2c(&restore_full).unwrap();
    assert_eq!(restore_full_bytes.len(), 321);
    assert_eq!(
        u32::from_le_bytes(restore_full_bytes[1..5].try_into().unwrap()),
        320
    );
    assert_eq!(
        dispatcher.decode_s2c(&restore_full_bytes).unwrap(),
        restore_full
    );

    // S2C 0x31 ItemSync Room 9 with price at +0x33
    let mut item_sync = S2cItemSync::new(777, 0, 1, 2, 10, 0, ItemGridCoord::new(9, 2, 3));
    item_sync.price = 450_000;
    let item_bytes = dispatcher
        .encode_s2c(&ServerPacket::ItemSync(Box::new(item_sync.clone())))
        .unwrap();
    assert_eq!(
        u32::from_le_bytes(item_bytes[0x33..0x37].try_into().unwrap()),
        450_000
    );
    let ServerPacket::ItemSync(decoded_item) = dispatcher.decode_s2c(&item_bytes).unwrap() else {
        panic!("expected ItemSync");
    };
    assert_eq!(decoded_item.coord, ItemGridCoord::new(9, 2, 3));
    assert_eq!(decoded_item.price, 450_000);
}

#[test]
fn stall_and_trade_rejections() {
    let mut dispatcher = ProtocolDispatcher::new();

    // C2sStallMarkPrice rejects count == 0 and count > 7 at constructor & encode
    assert_eq!(
        C2sStallMarkPrice::new(vec![]),
        Err(ProtocolError::InvalidField(
            "C2sStallMarkPrice item count must be in 1..=7"
        ))
    );
    let too_many_c2s: Vec<_> = (1..=8).map(|i| StallItemPrice::new(i, 100)).collect();
    assert_eq!(
        C2sStallMarkPrice::new(too_many_c2s.clone()),
        Err(ProtocolError::InvalidField(
            "C2sStallMarkPrice item count must be in 1..=7"
        ))
    );
    let mut w = PacketWriter::new();
    assert_eq!(
        C2sStallMarkPrice { items: vec![] }.encode(&mut w),
        Err(ProtocolError::InvalidField(
            "C2sStallMarkPrice item count must be in 1..=7"
        ))
    );
    assert_eq!(
        C2sStallMarkPrice {
            items: too_many_c2s
        }
        .encode(&mut w),
        Err(ProtocolError::InvalidField(
            "C2sStallMarkPrice item count must be in 1..=7"
        ))
    );

    // Wire C2S 0x42 with count == 0 (total_len = 9 < min_size 17)
    let mut raw_zero = vec![0u8; 9];
    raw_zero[0] = 0x42;
    raw_zero[1..5].copy_from_slice(&8u32.to_le_bytes());
    assert_eq!(
        dispatcher.decode_c2s(&raw_zero),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x42,
            expected: 17,
            actual: 9,
        })
    );

    // Wire C2S 0x42 with total_len == 17 but count field == 0
    let mut raw_zero_count_17 = vec![0u8; 17];
    raw_zero_count_17[0] = 0x42;
    raw_zero_count_17[1..5].copy_from_slice(&16u32.to_le_bytes());
    assert_eq!(
        dispatcher.decode_c2s(&raw_zero_count_17),
        Err(ProtocolError::InvalidField(
            "C2sStallMarkPrice item count must be in 1..=7"
        ))
    );

    // Wire C2S 0x42 with count == 8 (total_len = 73 > max 65)
    let mut raw_eight = vec![0u8; 73];
    raw_eight[0] = 0x42;
    raw_eight[1..5].copy_from_slice(&72u32.to_le_bytes());
    raw_eight[5..9].copy_from_slice(&8u32.to_le_bytes());
    assert_eq!(
        dispatcher.decode_c2s(&raw_eight),
        Err(ProtocolError::PacketTooLarge {
            actual: 73,
            max: 65,
        })
    );

    // Wire C2S 0x42 with non-zero upper 16 bits in wLen
    let mut raw_bad_upper = vec![0u8; 17];
    raw_bad_upper[0] = 0x42;
    raw_bad_upper[1..5].copy_from_slice(&0x0001_0010u32.to_le_bytes());
    assert_eq!(
        dispatcher.decode_c2s(&raw_bad_upper),
        Err(ProtocolError::PacketTooLarge {
            actual: 0x0001_0011,
            max: 65,
        })
    );

    // S2cStallRestoreSync rejects count > 35 at constructor, encode, and wire decode
    let too_many_s2c: Vec<_> = (1..=36).map(|i| StallItemPrice::new(i, 100)).collect();
    assert_eq!(
        S2cStallRestoreSync::new("x", too_many_s2c.clone()),
        Err(ProtocolError::InvalidField(
            "S2cStallRestoreSync item count must be <= 35"
        ))
    );
    assert_eq!(
        S2cStallRestoreSync {
            adv: "x".to_string(),
            items: too_many_s2c
        }
        .encode(&mut w),
        Err(ProtocolError::InvalidField(
            "S2cStallRestoreSync item count must be <= 35"
        ))
    );
    let mut raw_restore_36 = vec![0u8; 329];
    raw_restore_36[0] = 0x5b;
    raw_restore_36[1..5].copy_from_slice(&328u32.to_le_bytes());
    raw_restore_36[37..41].copy_from_slice(&36u32.to_le_bytes());
    assert_eq!(
        dispatcher.decode_s2c(&raw_restore_36),
        Err(ProtocolError::PacketTooLarge {
            actual: 329,
            max: 321,
        })
    );

    // Wire S2C 0x5b with valid frame length (41 B) but count == 36
    let mut raw_restore_bad_count = vec![0u8; 41];
    raw_restore_bad_count[0] = 0x5b;
    raw_restore_bad_count[1..5].copy_from_slice(&40u32.to_le_bytes());
    raw_restore_bad_count[37..41].copy_from_slice(&36u32.to_le_bytes());
    assert_eq!(
        dispatcher.decode_s2c(&raw_restore_bad_count),
        Err(ProtocolError::InvalidField(
            "S2cStallRestoreSync item count must be <= 35"
        ))
    );

    // Old wrong S2C 0x42 length (10 B instead of 3 B) is rejected
    assert_eq!(
        dispatcher.decode_s2c(&[0x42u8; 10]),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x42,
            expected: 3,
            actual: 10,
        })
    );
}

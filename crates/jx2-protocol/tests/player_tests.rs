use jx2_protocol::{
    decode_sex_and_series, encode_sex_and_series, validate_s2c_frame, C2sPlayerAddProperty,
    DecodePacket, EncodePacket, FiveElementsSeries, GamePacket, PacketReader, PacketWriter,
    ProtocolDispatcher, ProtocolError, RoleSex, S2cPlayerAttr2Sync, S2cPlayerAttrSync,
    S2cPlayerNormalSync, S2cSyncWorld, ServerPacket,
};

#[test]
fn test_sex_and_series_bitfield() {
    for (sex, sex_name) in [(RoleSex::Male, "Male"), (RoleSex::Female, "Female")] {
        for series in [
            FiveElementsSeries::Metal,
            FiveElementsSeries::Wood,
            FiveElementsSeries::Water,
            FiveElementsSeries::Fire,
            FiveElementsSeries::Earth,
        ] {
            let encoded = encode_sex_and_series(sex, series);
            let (dec_sex, dec_series) = decode_sex_and_series(encoded);
            assert_eq!(dec_sex, sex, "Failed for {}", sex_name);
            assert_eq!(dec_series, series, "Failed for {}", sex_name);
        }
    }
}

#[test]
fn s2c_0x22_syncworld_decodes_subworld_region_weather() {
    let mut raw = Vec::with_capacity(14);
    raw.push(0x22);
    raw.extend_from_slice(&0x0000_00C8u32.to_le_bytes()); // subworld_id = 200 (BianJing)
    raw.extend_from_slice(&0x000D_000Au32.to_le_bytes()); // region_id = packed (x=13, y=10)
    raw.push(2); // weather
    raw.extend_from_slice(&[0x11, 0x22, 0x33, 0x44]); // reserved

    assert_eq!(validate_s2c_frame(&raw), Ok(14));

    let mut dispatcher = ProtocolDispatcher::new();
    let dispatched = dispatcher.decode_s2c(&raw).unwrap();
    let expected = S2cSyncWorld {
        subworld_id: 200,
        region_id: 0x000D_000A,
        weather: 2,
        reserved: [0x11, 0x22, 0x33, 0x44],
    };
    assert_eq!(dispatched, ServerPacket::SyncWorld(expected));

    let reencoded = dispatcher.encode_s2c(&dispatched).unwrap();
    assert_eq!(reencoded.as_ref(), raw.as_slice());

    let mut reader = PacketReader::new(&raw[..13]);
    assert_eq!(
        S2cSyncWorld::decode(&mut reader),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x22,
            expected: 14,
            actual: 13,
        })
    );
}

#[test]
fn test_player_normal_sync_273_bytes_roundtrip() {
    let packet = S2cPlayerNormalSync {
        player_id: 778899,
        sex: RoleSex::Male,
        series: FiveElementsSeries::Fire,
        level: 99,
        raw_09: 0x11,
        camp: 0x22,
        raw_0b: 0x33,
        raw_0c: 0x44,
        exp: 987_654_321_012_345i64, // 64-bit exp
        stat_15: 45,
        stat_17: 150,
        stat_19: 120,
        stat_1b: 180,
        stat_1d: 200,
        field_1f: 110,
        life: 250,
        field_27: 220,
        mana: 280,
        field_2f: 300,
        field_31: 210,
        field_33: 42,
        map_x: 1580,
        map_y: 3240,
        sub_world_id: 101,
        money: 5_000_000,
        save_money: 10_000_000,
        tong_name: "Thiếu Lâm Tự".to_string(),
        tong_title: "Phương Trượng".to_string(),
        tong_field: 99999,
        tong_flag: 1,
        title: "Võ Lâm Minh Chủ".to_string(),
        name: "Tiêu Phong".to_string(),
        nick_name: "Kiều Phong".to_string(),
        extended_fields: [0x5a; 37],
    };

    assert_eq!(packet.opcode(), 0x23);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(
        bytes.len(),
        273,
        "S2C_PlayerNormalSync must be exactly 273 bytes (0x111)"
    );

    // Verify wLength at +0x01 is 272 (0x0110)
    let w_len = u16::from_le_bytes([bytes[1], bytes[2]]);
    assert_eq!(w_len, 272);

    // Verify 64-bit exp at +0x0d
    let exp_bytes = &bytes[0x0d..0x15];
    let exp_val = i64::from_le_bytes(exp_bytes.try_into().unwrap());
    assert_eq!(exp_val, 987_654_321_012_345i64);

    // Verify the client's +0x0a camp and +0x23 life offsets.
    assert_eq!(bytes[0x0a], 0x22);
    assert_eq!(
        u32::from_le_bytes(bytes[0x23..0x27].try_into().unwrap()),
        250
    );
    assert_eq!(
        u32::from_le_bytes(bytes[0x2b..0x2f].try_into().unwrap()),
        280
    );

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cPlayerNormalSync::decode(&mut reader).unwrap();

    assert_eq!(decoded.player_id, packet.player_id);
    assert_eq!(decoded.sex, packet.sex);
    assert_eq!(decoded.series, packet.series);
    assert_eq!(decoded.level, packet.level);
    assert_eq!(decoded.exp, packet.exp);
    assert_eq!(decoded.stat_15, packet.stat_15);
    assert_eq!(decoded.stat_17, packet.stat_17);
    assert_eq!(decoded.life, packet.life);
    assert_eq!(decoded.mana, packet.mana);
    assert_eq!(decoded.camp, packet.camp);
    assert_eq!(decoded.map_x, packet.map_x);
    assert_eq!(decoded.map_y, packet.map_y);
    assert_eq!(decoded.sub_world_id, packet.sub_world_id);
    assert_eq!(decoded.money, packet.money);
    assert_eq!(decoded.save_money, packet.save_money);
    assert_eq!(decoded.tong_name, packet.tong_name);
    assert_eq!(decoded.tong_title, packet.tong_title);
    assert_eq!(decoded.title, packet.title);
    assert_eq!(decoded.name, packet.name);
    assert_eq!(decoded.nick_name, packet.nick_name);
    assert_eq!(decoded.extended_fields, packet.extended_fields);
    assert_eq!(decoded, packet);
    assert!(reader.is_empty());
}

#[test]
fn test_player_attr_sync_6_bytes() {
    let packet = S2cPlayerAttrSync {
        attr_id: 0x20, // Sinh lực (Life)
        value: 12500,
    };

    assert_eq!(packet.opcode(), 0x32);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 6, "S2C_PlayerAttrSync must be 6 bytes");
    assert_eq!(bytes[0], 0x32);
    assert_eq!(bytes[1], 0x20);

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cPlayerAttrSync::decode(&mut reader).unwrap();
    assert_eq!(decoded, packet);
    assert!(reader.is_empty());
}

#[test]
fn test_player_attr2_sync_10_bytes() {
    let packet = S2cPlayerAttr2Sync {
        sub_type: 1, // Current / Max
        val1: 8500,  // CurLife
        val2: 12500, // MaxLife
    };

    assert_eq!(packet.opcode(), 0x33);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 10, "S2C_PlayerAttr2Sync must be 10 bytes");
    assert_eq!(bytes[0], 0x33);
    assert_eq!(bytes[1], 1);

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cPlayerAttr2Sync::decode(&mut reader).unwrap();
    assert_eq!(decoded, packet);
    assert!(reader.is_empty());
}

#[test]
fn test_player_add_property_11_bytes() {
    let packet = C2sPlayerAddProperty::new(10, 5, 15, 0, 20).unwrap();
    assert_eq!(packet.opcode(), 0x28);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 11, "C2S_PlayerAddProperty must be 11 bytes");
    assert_eq!(bytes[0], 0x28);

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sPlayerAddProperty::decode(&mut reader).unwrap();
    assert_eq!(decoded, packet);
    assert!(reader.is_empty());

    // Validation boundary tests
    assert!(C2sPlayerAddProperty::new(-1, 0, 0, 0, 0).is_err());
    assert!(C2sPlayerAddProperty::new(1000, 0, 0, 0, 0).is_err());
    assert!(C2sPlayerAddProperty::new(0, 999, 0, 0, 0).is_ok());
    assert!(C2sPlayerAddProperty::new(0, 0, 0, 0, 0).is_ok());
}

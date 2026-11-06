use jx2_protocol::{
    decode_sex_and_series, encode_sex_and_series, C2sPlayerAddProperty, DecodePacket, EncodePacket,
    FiveElementsSeries, GamePacket, PacketReader, PacketWriter, RoleSex, S2cCurPlayerSync,
    S2cPlayerAttr2Sync, S2cPlayerAttrSync, S2cPlayerNormalSync,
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
fn test_cur_player_sync_14_bytes() {
    let packet = S2cCurPlayerSync {
        player_id: 123456,
        status_param: 0x8899aabb,
        camp_flag: 2,
        reserved: [1, 2, 3, 4],
    };

    assert_eq!(packet.opcode(), 0x22);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 14, "S2C_CurPlayerSync must be exactly 14 bytes");
    assert_eq!(bytes[0], 0x22);

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cCurPlayerSync::decode(&mut reader).unwrap();
    assert_eq!(decoded, packet);
    assert!(reader.is_empty());
}

#[test]
fn test_player_normal_sync_273_bytes_roundtrip() {
    let packet = S2cPlayerNormalSync {
        player_id: 778899,
        sex: RoleSex::Male,
        series: FiveElementsSeries::Fire,
        level: 99,
        raw_09_0c: [0x11, 0x22, 0x33, 0x44],
        exp: 987_654_321_012_345i64, // 64-bit exp
        remain_point: 45,
        base_strength: 150,
        base_dexterity: 120,
        base_vitality: 180,
        base_energy: 200,
        base_insight: 110,
        cur_strength: 250,
        cur_dexterity: 220,
        cur_vitality: 280,
        cur_energy: 300,
        cur_insight: 210,
        pk_value: 0,
        cur_pk: 1,
        fight_mode: 1,
        camp: 3,
        tong_rank: 5,
        reserved_33: [0xaa, 0xbb],
        map_x: 1580,
        map_y: 3240,
        sub_world_id: 101,
        money: 5_000_000,
        save_money: 10_000_000,
        tong_name: "Thiếu Lâm Tự".to_string(),
        tong_title: "Phương Trượng".to_string(),
        tong_camp: 1,
        repute: 99999,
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

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cPlayerNormalSync::decode(&mut reader).unwrap();

    assert_eq!(decoded.player_id, packet.player_id);
    assert_eq!(decoded.sex, packet.sex);
    assert_eq!(decoded.series, packet.series);
    assert_eq!(decoded.level, packet.level);
    assert_eq!(decoded.exp, packet.exp);
    assert_eq!(decoded.remain_point, packet.remain_point);
    assert_eq!(decoded.base_strength, packet.base_strength);
    assert_eq!(decoded.cur_strength, packet.cur_strength);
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

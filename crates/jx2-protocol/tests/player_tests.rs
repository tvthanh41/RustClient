use jx2_protocol::{
    validate_c2s_frame, validate_s2c_frame, AntiAddictionState, C2sNotify, C2sPlayerAddProperty,
    C2sSetMoodPhrase, ClientPacket, DecodePacket, EncodePacket, GamePacket, PacketReader,
    PacketWriter, ProtocolDispatcher, ProtocolError, RoleSex, S2cNpcNicknameSync,
    S2cPlayerAttr2Sync, S2cPlayerAttrSync, S2cPlayerCharmSync, S2cPlayerNormalSync,
    S2cPlayerRebornSync, S2cSyncWorld, ServerPacket,
};

/// AC-4: the wire sex convention is `1 = male`, `2 = female` (name builder
/// `cmp ecx,1; sete dl` at `0x0049aab3..0x0049aabd`; the `FUN_00495660` body-template
/// factory stamps `npc+0xa9 = 1` for male templates and `2` for female ones).
/// `from_wire` returns `None` for `0` and every other value.
#[test]
fn role_sex_wire_values_are_1_and_2() {
    assert_eq!(u8::from(RoleSex::Male), 1);
    assert_eq!(u8::from(RoleSex::Female), 2);
    assert_eq!(RoleSex::from_wire(1), Some(RoleSex::Male));
    assert_eq!(RoleSex::from_wire(2), Some(RoleSex::Female));
    assert_eq!(RoleSex::from_wire(0), None);
    for value in 3..=255u8 {
        assert_eq!(RoleSex::from_wire(value), None, "value {value}");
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
fn player_normal_sync_identity_offsets() {
    // AC-1: the identity header bytes land at their exact wire offsets from
    // `FUN_004e2a90` (`z_unpacked.exe`): `+0x07` sex, `+0x08` figure, `+0x09` level,
    // `+0x0a` camp — three distinct bytes, not a packed sex/series byte.
    let packet = S2cPlayerNormalSync {
        player_id: 0xA1B2_C3D4,
        sex: 1,    // male wire value
        figure: 3, // STR_G_WOMAN_AMORETTO template index
        level: 87,
        camp: 5,
        raw_0b: 0x0B,
        aux_0c: 0x0C,
        exp_low: 0,
        exp_high: 0,
        stat_15: 0,
        stat_17: 0,
        stat_19: 0,
        stat_1b: 0,
        stat_1d: 0,
        field_1f: 0,
        life: 0,
        field_27: 0,
        mana: 0,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        // `+0x3d` state-flags word (Task-11-05-13): one-hot player state, not a
        // subworld selector. Distinctive bit pattern proves the exact offset.
        state_flags: 0x2A55,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: String::new(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    };

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 273);
    assert_eq!(bytes[0], 0x23);

    assert_eq!(bytes[0x07], 1, "sex must stay at +0x07");
    assert_eq!(bytes[0x08], 3, "figure must stay at +0x08");
    assert_eq!(bytes[0x09], 87, "level must stay at +0x09");
    assert_eq!(bytes[0x0a], 5, "camp must stay at +0x0a");
    assert_eq!(
        u16::from_le_bytes([bytes[0x3d], bytes[0x3e]]),
        0x2A55,
        "state_flags must stay at +0x3d"
    );

    // Round-trip through the dispatcher keeps every identity byte raw.
    let mut dispatcher = ProtocolDispatcher::new();
    let decoded = dispatcher.decode_s2c(&bytes).unwrap();
    let ServerPacket::PlayerNormalSync(decoded) = decoded else {
        panic!("expected PlayerNormalSync");
    };
    assert_eq!(decoded.player_id, packet.player_id);
    assert_eq!(decoded.sex, 1);
    assert_eq!(decoded.figure, 3);
    assert_eq!(decoded.level, 87);
    assert_eq!(decoded.camp, 5);
    assert_eq!(decoded.state_flags, 0x2A55);

    // Re-encode the decoded packet: the bytes must be identical (lossless raw fields).
    let reencoded = dispatcher
        .encode_s2c(&ServerPacket::PlayerNormalSync(decoded))
        .unwrap();
    assert_eq!(reencoded.as_ref(), &bytes[..]);
}

/// AC-1 (Task-11-05-13): the `+0x3d` state-flags word encodes/decodes at its exact
/// wire offset and the 273-byte frame is byte-identical (`FUN_004e2a90`
/// `VA 0x004e2daa..0x004e2dbc`, `FUN_0064e624` `VA 0x0064907a`).
#[test]
fn player_normal_sync_state_flags_offsets() {
    let mut packet = S2cPlayerNormalSync {
        player_id: 4242,
        sex: 1,
        figure: 0,
        level: 1,
        camp: 0,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 0,
        exp_high: 0,
        stat_15: 0,
        stat_17: 0,
        stat_19: 0,
        stat_1b: 0,
        stat_1d: 0,
        field_1f: 0,
        life: 0,
        field_27: 0,
        mana: 0,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags: 0x5A5A,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: String::new(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    };

    for flags in [0x0000u16, 0x0001, 0x1000, 0x5A5A, 0xFFFF] {
        packet.state_flags = flags;
        let mut writer = PacketWriter::new();
        packet.encode(&mut writer).unwrap();
        let bytes = writer.freeze();
        assert_eq!(bytes.len(), 273, "0x23 frame stays 273 bytes");
        assert_eq!(
            u16::from_le_bytes([bytes[0x3d], bytes[0x3e]]),
            flags,
            "+0x3d must carry the state-flags word"
        );
        let mut reader = PacketReader::new(&bytes);
        let decoded = S2cPlayerNormalSync::decode(&mut reader).unwrap();
        assert_eq!(decoded.state_flags, flags);
        // Full-packet round-trip stays byte-identical.
        let mut rewrite = PacketWriter::new();
        decoded.encode(&mut rewrite).unwrap();
        assert_eq!(rewrite.freeze().as_ref(), &bytes[..]);
    }
}

#[test]
fn player_normal_sync_roundtrip_identity() {
    // AC-2: round-trip preserves sex/figure/level/camp/raw_0b/aux_0c and no `series`
    // field remains on the packet struct (the compiler enforces its removal; this test
    // asserts the wire keeps all identity bytes intact).
    let packet = S2cPlayerNormalSync {
        player_id: 778899,
        sex: 2, // female wire value
        figure: 1,
        level: 99,
        camp: 0x22,
        raw_0b: 0x33,
        aux_0c: 0x44,
        exp_low: 0x30F6_FE79,  // low dword of legacy 987_654_321_012_345
        exp_high: 0x0003_8244, // high dword of legacy 987_654_321_012_345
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
        attr_11_raw: 210,
        field_33: 42,
        map_x: 1580,
        map_y: 3240,
        state_flags: 101,
        bag_silver: 5_000_000,
        storage_silver: 10_000_000,
        tong_name: "Thiếu Lâm Tự".to_string(),
        tong_title: "Phương Trượng".to_string(),
        tong_field: 99999,
        tong_flag: 1,
        stall_name: "Sạp hàng".to_string(),
        name: "Tiêu Phong".to_string(),
        secondary_name: "Kiều Phong".to_string(),
        feature_flags: 0b1010_1101,
        player_word_ee: 0xBEEF,
        anti_addiction: AntiAddictionState {
            kind: 1,
            value_lo: 0x1234_5678,
            value_hi: 0x9ABC_DEF0,
        },
        stat_f9: 0x0F9,
        stat_fd: 0x0FD,
        stat_101: 0x101,
        stat_105: 0x105,
        stat_109: 0x109,
        tong_name_id: 0x10D,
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

    // Verify the identity header bytes on the wire.
    assert_eq!(bytes[0x07], 2, "raw sex byte must be preserved");
    assert_eq!(bytes[0x08], 1, "raw figure byte must be preserved");
    assert_eq!(bytes[0x09], 99, "raw level byte must be preserved");

    // Verify the split exp dwords at +0x0d (low) and +0x11 (high).
    let exp_lo = u32::from_le_bytes(bytes[0x0d..0x11].try_into().unwrap());
    let exp_hi = u32::from_le_bytes(bytes[0x11..0x15].try_into().unwrap());
    assert_eq!(exp_lo, 0x30F6_FE79);
    assert_eq!(exp_hi, 0x0003_8244);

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
    assert_eq!(decoded.figure, packet.figure);
    assert_eq!(decoded.level, packet.level);
    assert_eq!(decoded.camp, packet.camp);
    assert_eq!(decoded.raw_0b, packet.raw_0b);
    assert_eq!(decoded.aux_0c, packet.aux_0c);
    assert_eq!(decoded.exp_low, packet.exp_low);
    assert_eq!(decoded.exp_high, packet.exp_high);
    assert_eq!(decoded.stat_15, packet.stat_15);
    assert_eq!(decoded.stat_17, packet.stat_17);
    assert_eq!(decoded.life, packet.life);
    assert_eq!(decoded.mana, packet.mana);
    assert_eq!(decoded.map_x, packet.map_x);
    assert_eq!(decoded.map_y, packet.map_y);
    assert_eq!(decoded.state_flags, packet.state_flags);
    assert_eq!(decoded.bag_silver, packet.bag_silver);
    assert_eq!(decoded.storage_silver, packet.storage_silver);
    assert_eq!(decoded.tong_name, packet.tong_name);
    assert_eq!(decoded.tong_title, packet.tong_title);
    assert_eq!(decoded.stall_name, packet.stall_name);
    assert_eq!(decoded.name, packet.name);
    assert_eq!(decoded.secondary_name, packet.secondary_name);
    assert_eq!(decoded.feature_flags, packet.feature_flags);
    assert_eq!(decoded.player_word_ee, packet.player_word_ee);
    assert_eq!(decoded.anti_addiction, packet.anti_addiction);
    assert_eq!(decoded.stat_f9, packet.stat_f9);
    assert_eq!(decoded.stat_fd, packet.stat_fd);
    assert_eq!(decoded.stat_101, packet.stat_101);
    assert_eq!(decoded.stat_105, packet.stat_105);
    assert_eq!(decoded.stat_109, packet.stat_109);
    assert_eq!(decoded.tong_name_id, packet.tong_name_id);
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
    let packet = C2sPlayerAddProperty::new(10, 5, 15, 25, 20).unwrap();
    assert_eq!(packet.opcode(), 0x28);

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 11, "C2S_PlayerAddProperty must be 11 bytes");
    assert_eq!(bytes[0], 0x28);
    assert_eq!(&bytes[1..11], &[10, 0, 5, 0, 15, 0, 25, 0, 20, 0]);

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sPlayerAddProperty::decode(&mut reader).unwrap();
    assert_eq!(decoded.add_strength, 10);
    assert_eq!(decoded.add_dexterity, 5);
    assert_eq!(decoded.add_energy, 15);
    assert_eq!(decoded.add_vitality, 25);
    assert_eq!(decoded.add_insight, 20);
    assert_eq!(decoded, packet);
    assert!(reader.is_empty());

    // Validation boundary tests
    assert!(C2sPlayerAddProperty::new(-1, 0, 0, 0, 0).is_err());
    assert!(C2sPlayerAddProperty::new(1000, 0, 0, 0, 0).is_ok());
    assert!(C2sPlayerAddProperty::new(0, 999, 0, 0, 0).is_ok());
    assert!(C2sPlayerAddProperty::new(0, 0, 0, 0, 0).is_ok());
}

/// AC-1: the `0x23` tail lands at its exact wire offsets from `FUN_004e2a90`
/// (`z_unpacked.exe`): `+0x3f/+0x43` are the raw attribute-2/3 payload dwords pushed
/// onto `player+0x200` (U-1, **not** money), and `+0xec..+0x110` carries the named tail
/// (global feature-flag word, `player+0x6660` word, the `player+0x65f0` money-candidate
/// block (U-6), the stat dwords written into `KNpc+0x38cc/38d4/38d8`, and the
/// `KNpc+0x264` tong-name id). The packet still encodes to exactly 273 bytes.
#[test]
fn player_normal_sync_tail_offsets() {
    let packet = S2cPlayerNormalSync {
        player_id: 1,
        sex: 1,
        figure: 0,
        level: 1,
        camp: 0,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 0,
        exp_high: 0,
        stat_15: 0,
        stat_17: 0,
        stat_19: 0,
        stat_1b: 0,
        stat_1d: 0,
        field_1f: 0,
        life: 0,
        field_27: 0,
        mana: 0,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags: 0,
        bag_silver: 0xAABB_CCDDu32 as i32,
        storage_silver: 0x1122_3344,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: String::new(),
        secondary_name: String::new(),
        feature_flags: 0xF7, // bits 0,1,2,4,5,6,7 — the seven client-consumed global booleans
        player_word_ee: 0x5EE,
        anti_addiction: AntiAddictionState {
            kind: 0x77,
            value_lo: 0x0F1F1F1F,
            value_hi: 0x0F5F5F5F,
        },
        stat_f9: 0x0F9F9F9F,
        stat_fd: 0x0FDFDFDF,
        stat_101: 0x1010_1010,
        stat_105: 0x1050_5050,
        stat_109: 0x1090_9090,
        tong_name_id: 0x10D0_D0D0,
    };

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 273, "field remap must not resize the packet");

    let dword_at = |offset: usize| -> u32 {
        u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
    };

    // +0x3f / +0x43: bag_silver and storage_silver.
    assert_eq!(dword_at(0x3f), 0xAABB_CCDD, "bag_silver must stay at +0x3f");
    assert_eq!(
        dword_at(0x43),
        0x1122_3344,
        "storage_silver must stay at +0x43"
    );

    // +0xec..+0x110: the named tail (37 bytes, exactly the old extended_fields blob).
    assert_eq!(u16::from_le_bytes([bytes[0xec], bytes[0xed]]), 0xF7);
    assert_eq!(u16::from_le_bytes([bytes[0xee], bytes[0xef]]), 0x5EE);
    assert_eq!(bytes[0xf0], 0x77, "anti_addiction.kind must stay at +0xf0");
    assert_eq!(dword_at(0xf1), 0x0F1F_1F1F);
    assert_eq!(dword_at(0xf5), 0x0F5F_5F5F);
    assert_eq!(dword_at(0xf9), 0x0F9F_9F9F);
    assert_eq!(dword_at(0xfd), 0x0FDF_DFDF);
    assert_eq!(dword_at(0x101), 0x1010_1010);
    assert_eq!(dword_at(0x105), 0x1050_5050);
    assert_eq!(dword_at(0x109), 0x1090_9090);
    assert_eq!(dword_at(0x10d), 0x10D0_D0D0);
    assert_eq!(
        bytes.len(),
        273,
        "0x23 frame ends exactly at +0x110 (273 bytes)"
    );

    // A fully zeroed tail must decode without rejecting the frame (requirement 9).
    let mut zeroed = vec![0u8; 273];
    zeroed[0] = 0x23;
    zeroed[1..3].copy_from_slice(&272u16.to_le_bytes());
    let mut reader = PacketReader::new(&zeroed);
    assert!(S2cPlayerNormalSync::decode(&mut reader).is_ok());
}

/// AC-2: encode→decode preserves every raw tail field, **including both overwritten
/// stat dwords** (`+0xfd`/`+0x101` and `+0x105`/`+0x109`), so a decode→encode cycle is
/// byte-identical (requirement 8).
#[test]
fn player_normal_sync_tail_roundtrip() {
    let packet = S2cPlayerNormalSync {
        player_id: 0xDEAD_BEEF,
        sex: 2,
        figure: 2,
        level: 77,
        camp: 9,
        raw_0b: 0x11,
        aux_0c: 0x22,
        exp_low: 123_456_789,
        exp_high: 0,
        stat_15: 10,
        stat_17: 20,
        stat_19: 30,
        stat_1b: 40,
        stat_1d: 50,
        field_1f: 1000,
        life: 900,
        field_27: 800,
        mana: 700,
        field_2f: 600,
        attr_11_raw: 500,
        field_33: 400,
        map_x: 1234,
        map_y: 5678,
        state_flags: 7,
        bag_silver: 0x0102_0304,
        storage_silver: 0x0506_0708,
        tong_name: "Tông".to_string(),
        tong_title: "Trưởng".to_string(),
        tong_field: 3,
        tong_flag: 1,
        stall_name: "Sạp bán đồ".to_string(),
        name: "Người chơi".to_string(),
        secondary_name: "Biệt danh".to_string(),
        feature_flags: 0xFFFF,
        player_word_ee: 0x1234,
        anti_addiction: AntiAddictionState {
            kind: 0xAB,
            value_lo: u32::MAX,
            value_hi: u32::MAX - 1,
        },
        stat_f9: 0x0102_0304,
        stat_fd: 0x1111_1111,
        stat_101: 0x2222_2222,
        stat_105: 0x3333_3333,
        stat_109: 0x4444_4444,
        tong_name_id: 0x5555_5555,
    };

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cPlayerNormalSync::decode(&mut reader).unwrap();
    assert!(reader.is_empty());

    // Both overwritten stat dwords must survive the decode (raw fidelity), and a
    // re-encode of the decoded packet must reproduce the exact wire bytes.
    assert_eq!(decoded.stat_fd, 0x1111_1111);
    assert_eq!(decoded.stat_101, 0x2222_2222);
    assert_eq!(decoded.stat_105, 0x3333_3333);
    assert_eq!(decoded.stat_109, 0x4444_4444);
    assert_eq!(decoded.anti_addiction.kind, 0xAB);
    assert_eq!(decoded.anti_addiction.value_lo, u32::MAX);
    assert_eq!(decoded.anti_addiction.value_hi, u32::MAX - 1);
    assert_eq!(decoded.feature_flags, 0xFFFF);

    let mut writer2 = PacketWriter::new();
    decoded.encode(&mut writer2).unwrap();
    assert_eq!(writer2.freeze(), bytes);
}

/// AC-1 (Task-11-05-03): the `0x23` string blocks land at their exact wire offsets from
/// `FUN_004e2a90` (`z_unpacked.exe`): `+0x8c..+0xac` is the **stall name** (`strcpy` ->
/// `KNpc+0x1ec`, copied length at `npc+0x20c`, `VA 0x004e2eb9..0x004e2ee6`),
/// `+0xac..+0xcc` the display name (`strcpy` -> `KNpc+0x84`, copied length at
/// `npc+0xa4`, `VA 0x004e2b8f..0x004e2bc3`) and `+0xcc..+0xec` the **secondary name**
/// (`FUN_004abc00` -> `KNpc+0x2ac`, `VA 0x004e2eec..0x004e2ef8`). `0x23` carries no
/// title: the struct has no `title`/`nick_name` field (compiler-enforced) and `+0x8c`
/// must never be presented as one (review MEDIUM-2, `Task-11-05-03`).
#[test]
fn player_normal_sync_string_slots() {
    let packet = S2cPlayerNormalSync {
        player_id: 0x5150_5150,
        sex: 1,
        figure: 1,
        level: 60,
        camp: 3,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 0,
        exp_high: 0,
        stat_15: 0,
        stat_17: 0,
        stat_19: 0,
        stat_1b: 0,
        stat_1d: 0,
        field_1f: 0,
        life: 100,
        field_27: 0,
        mana: 50,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags: 0,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: "StallName".to_string(), // 9 ASCII bytes at +0x8c
        name: "DisplayName".to_string(),     // 11 ASCII bytes at +0xac
        secondary_name: "SecondaryName".to_string(), // 13 ASCII bytes at +0xcc
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    };

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(
        bytes.len(),
        273,
        "string-slot rename must not resize the frame"
    );

    // +0x8c..+0xac: stall name (NUL-terminated, zero-padded to 32 bytes).
    assert_eq!(
        &bytes[0x8c..0x8c + 9],
        b"StallName",
        "+0x8c must carry the stall name"
    );
    assert_eq!(bytes[0x8c + 9], 0, "stall name must be NUL-terminated");
    assert!(bytes[0x8c + 10..0xac].iter().all(|&b| b == 0));

    // +0xac..+0xcc: display name.
    assert_eq!(
        &bytes[0xac..0xac + 11],
        b"DisplayName",
        "+0xac must carry the display name"
    );
    assert_eq!(bytes[0xac + 11], 0, "name must be NUL-terminated");
    assert!(bytes[0xac + 12..0xcc].iter().all(|&b| b == 0));

    // +0xcc..+0xec: secondary name.
    assert_eq!(
        &bytes[0xcc..0xcc + 13],
        b"SecondaryName",
        "+0xcc must carry the secondary name"
    );
    assert_eq!(bytes[0xcc + 13], 0, "secondary name must be NUL-terminated");
    assert!(bytes[0xcc + 14..0xec].iter().all(|&b| b == 0));

    // No string data leaks into the tail that follows (+0xec feature flags).
    assert_eq!(bytes[0xec], 0);
    assert_eq!(bytes[0xed], 0);

    let mut dispatcher = ProtocolDispatcher::new();
    let decoded = dispatcher.decode_s2c(&bytes).unwrap();
    let ServerPacket::PlayerNormalSync(decoded) = decoded else {
        panic!("expected PlayerNormalSync");
    };
    assert_eq!(decoded.stall_name, "StallName");
    assert_eq!(decoded.name, "DisplayName");
    assert_eq!(decoded.secondary_name, "SecondaryName");

    // Requirement 4: a zeroed 32-byte field decodes to an empty string.
    let mut zeroed = vec![0u8; 273];
    zeroed[0] = 0x23;
    zeroed[1..3].copy_from_slice(&272u16.to_le_bytes());
    let mut reader = PacketReader::new(&zeroed);
    let empty = S2cPlayerNormalSync::decode(&mut reader).unwrap();
    assert_eq!(empty.stall_name, "");
    assert_eq!(empty.name, "");
    assert_eq!(empty.secondary_name, "");
}

/// AC-4 (Task-11-05-03): encode -> decode preserves all three string slots, including
/// TCVN3-mapped Vietnamese text and a full 31-byte (max encodable) name, and a
/// decode -> re-encode cycle is byte-identical.
#[test]
fn player_normal_sync_string_roundtrip() {
    let packet = S2cPlayerNormalSync {
        player_id: 0xCAFE_BABE,
        sex: 2,
        figure: 2,
        level: 88,
        camp: 1,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 77_000,
        exp_high: 0,
        stat_15: 0,
        stat_17: 0,
        stat_19: 0,
        stat_1b: 0,
        stat_1d: 0,
        field_1f: 300,
        life: 150,
        field_27: 0,
        mana: 120,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags: 0,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: "Thiếu Lâm".to_string(),
        tong_title: "Đệ tử".to_string(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: "Sạp thuốc Bắc".to_string(),
        name: "Võ Đang Đệ Tử".to_string(),
        secondary_name: "Kiều Phong".to_string(),
        feature_flags: 0x0102,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    };

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 273);

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cPlayerNormalSync::decode(&mut reader).unwrap();
    assert!(reader.is_empty());
    assert_eq!(decoded.stall_name, packet.stall_name);
    assert_eq!(decoded.name, packet.name);
    assert_eq!(decoded.secondary_name, packet.secondary_name);

    let mut writer2 = PacketWriter::new();
    decoded.encode(&mut writer2).unwrap();
    assert_eq!(
        writer2.freeze(),
        bytes,
        "string round-trip must be lossless"
    );

    // A 31-byte name is the longest encodable fixed string (field_len - 1); it must
    // decode in full and re-encode identically.
    let long_name = "ABCDEFGHIJKLMNOPQRSTUVWXYZ01234"; // 31 ASCII bytes
    let mut long_packet = packet.clone();
    long_packet.name = long_name.to_string();
    let mut writer3 = PacketWriter::new();
    long_packet.encode(&mut writer3).unwrap();
    let long_bytes = writer3.freeze();
    assert_eq!(&long_bytes[0xac..0xac + 31], long_name.as_bytes());
    assert_eq!(
        long_bytes[0xac + 31],
        0,
        "31-byte name keeps its NUL terminator"
    );
    let mut reader2 = PacketReader::new(&long_bytes);
    let long_decoded = S2cPlayerNormalSync::decode(&mut reader2).unwrap();
    assert_eq!(long_decoded.name, long_name);
    let mut writer4 = PacketWriter::new();
    long_decoded.encode(&mut writer4).unwrap();
    assert_eq!(writer4.freeze(), long_bytes);
}

/// AC-1 (Task-11-05-07 LOW-1): `+0x31` is `attr_11_raw` (applied as attribute
/// `0x11`, `VA 0x004e2d8f..0x004e2d99`) and `+0x0c` is `aux_0c` (forwarded to
/// `FUN_0053cdc0` and stored at `KNpc+0x210`, `VA 0x004e2dc4..0x004e2de0`);
/// `raw_0b` remains documented as never read by `FUN_004e2a90`. The rename
/// changes no wire byte: the frame stays exactly 273 bytes.
#[test]
fn player_normal_sync_low_field_names() {
    let packet = S2cPlayerNormalSync {
        player_id: 0x0707_0707,
        sex: 1,
        figure: 0,
        level: 10,
        camp: 1,
        raw_0b: 0x0B,
        aux_0c: 0x0C,
        exp_low: 0,
        exp_high: 0,
        stat_15: 0,
        stat_17: 0,
        stat_19: 0,
        stat_1b: 0,
        stat_1d: 0,
        field_1f: 0,
        life: 0,
        field_27: 0,
        mana: 0,
        field_2f: 0,
        attr_11_raw: 0xABCD,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags: 0,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: String::new(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    };

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 273, "LOW-1 rename must not resize the frame");

    // `+0x0c` carries the aux byte; `+0x0b` stays raw and unread.
    assert_eq!(bytes[0x0b], 0x0B, "raw_0b must stay at +0x0b");
    assert_eq!(bytes[0x0c], 0x0C, "aux_0c must stay at +0x0c");
    // `+0x31` carries attribute 0x11 as one little-endian word.
    assert_eq!(
        u16::from_le_bytes([bytes[0x31], bytes[0x32]]),
        0xABCD,
        "attr_11_raw must stay at +0x31"
    );

    // Decode round-trip preserves both raw fields and the frame is byte-identical.
    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cPlayerNormalSync::decode(&mut reader).unwrap();
    assert_eq!(decoded.aux_0c, 0x0C);
    assert_eq!(decoded.attr_11_raw, 0xABCD);
    assert_eq!(decoded.raw_0b, 0x0B);
    let mut writer2 = PacketWriter::new();
    decoded.encode(&mut writer2).unwrap();
    assert_eq!(writer2.freeze(), bytes);
}

/// AC-2 (Task-11-05-07 LOW-2): `exp` is two independent `u32` dwords —
/// `exp_low` at `+0x0d` (`-> KNpc+0x38a0`, `VA 0x004e2c5e`) then `exp_high` at
/// `+0x11` (`-> KNpc+0x38a4`, `VA 0x004e2c67`). Order is low dword first; the
/// 8 wire bytes are unchanged by the split.
#[test]
fn player_normal_sync_exp_split_offsets() {
    let packet = S2cPlayerNormalSync {
        player_id: 0x0E07_0E07,
        sex: 2,
        figure: 1,
        level: 20,
        camp: 2,
        raw_0b: 0,
        aux_0c: 0,
        exp_low: 0xAABB_CCDD,
        exp_high: 0x1122_3344,
        stat_15: 0,
        stat_17: 0,
        stat_19: 0,
        stat_1b: 0,
        stat_1d: 0,
        field_1f: 0,
        life: 0,
        field_27: 0,
        mana: 0,
        field_2f: 0,
        attr_11_raw: 0,
        field_33: 0,
        map_x: 0,
        map_y: 0,
        state_flags: 0,
        bag_silver: 0,
        storage_silver: 0,
        tong_name: String::new(),
        tong_title: String::new(),
        tong_field: 0,
        tong_flag: 0,
        stall_name: String::new(),
        name: String::new(),
        secondary_name: String::new(),
        feature_flags: 0,
        player_word_ee: 0,
        anti_addiction: AntiAddictionState::default(),
        stat_f9: 0,
        stat_fd: 0,
        stat_101: 0,
        stat_105: 0,
        stat_109: 0,
        tong_name_id: 0,
    };

    let mut writer = PacketWriter::new();
    packet.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 273, "exp split must not resize the frame");

    // Low dword first at +0x0d, high dword second at +0x11.
    assert_eq!(
        u32::from_le_bytes(bytes[0x0d..0x11].try_into().unwrap()),
        0xAABB_CCDD,
        "exp_low must stay at +0x0d"
    );
    assert_eq!(
        u32::from_le_bytes(bytes[0x11..0x15].try_into().unwrap()),
        0x1122_3344,
        "exp_high must stay at +0x11"
    );

    // A decode -> encode cycle is byte-identical (wire compatibility).
    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cPlayerNormalSync::decode(&mut reader).unwrap();
    assert!(reader.is_empty());
    assert_eq!(decoded.exp_low, 0xAABB_CCDD);
    assert_eq!(decoded.exp_high, 0x1122_3344);
    let mut writer2 = PacketWriter::new();
    decoded.encode(&mut writer2).unwrap();
    assert_eq!(writer2.freeze(), bytes);
}

#[test]
fn player_normal_sync_accepts_zero_w_len_and_checks_fixed_273_bytes() {
    assert_eq!(S2cPlayerNormalSync::PACKET_SIZE, 273);

    let mut raw = vec![0u8; S2cPlayerNormalSync::PACKET_SIZE];
    raw[0] = 0x23;
    raw[1..3].copy_from_slice(&0u16.to_le_bytes());
    raw[0x03..0x07].copy_from_slice(&0x0000_B52Eu32.to_le_bytes());
    raw[0x35..0x39].copy_from_slice(&37_813i32.to_le_bytes());
    raw[0x39..0x3d].copy_from_slice(&90_639i32.to_le_bytes());
    raw[0xac..0xac + 7].copy_from_slice(b"testabc");

    let mut reader = PacketReader::new(&raw);
    let pkt = S2cPlayerNormalSync::decode(&mut reader).unwrap();
    assert!(reader.is_empty());
    assert_eq!(pkt.player_id, 0x0000_B52E);
    assert_eq!(pkt.map_x, 37_813);
    assert_eq!(pkt.map_y, 90_639);
    assert_eq!(pkt.name, "testabc");

    // Non-272 live capture w_len (0x748b = 29835) also decodes cleanly.
    raw[1..3].copy_from_slice(&[0x8b, 0x74]);
    let mut reader_live = PacketReader::new(&raw);
    let pkt_live = S2cPlayerNormalSync::decode(&mut reader_live).unwrap();
    assert_eq!(pkt_live.player_id, 0x0000_B52E);

    let mut short_reader = PacketReader::new(&raw[..272]);
    assert_eq!(
        S2cPlayerNormalSync::decode(&mut short_reader),
        Err(ProtocolError::UnexpectedEof {
            expected: 273,
            actual: 272,
        })
    );

    let mut long = raw.clone();
    long.push(0xFF);
    let mut long_reader = PacketReader::new(&long);
    assert_eq!(
        S2cPlayerNormalSync::decode(&mut long_reader),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x23,
            expected: 273,
            actual: 274,
        })
    );
}

#[test]
fn c2s_0x46_set_mood_phrase_and_0x26_0x0d_select_title_round_trip() {
    let mut dispatcher = ProtocolDispatcher::new();

    let mood = C2sSetMoodPhrase::new("Thiên Hạ");
    let pkt = ClientPacket::SetMoodPhrase(mood.clone());
    let wire = dispatcher.encode_c2s(&pkt).unwrap().to_vec();
    assert_eq!(wire[0], 0x46);
    assert_eq!(
        u32::from_le_bytes([wire[1], wire[2], wire[3], wire[4]]) as usize + 1,
        wire.len()
    );
    assert_eq!(validate_c2s_frame(&wire), Ok(wire.len()));
    assert_eq!(dispatcher.decode_c2s(&wire).unwrap(), pkt);
    assert_eq!(mood.nickname, "Thiên Hạ");

    // Empty nickname encodes minimum 6-byte VariableU32AtOffset1 frame (wLength = 5).
    let empty_wire = dispatcher
        .encode_c2s(&ClientPacket::SetMoodPhrase(C2sSetMoodPhrase::new("")))
        .unwrap()
        .to_vec();
    assert_eq!(empty_wire, vec![0x46, 0x05, 0x00, 0x00, 0x00, 0x00]);
    assert_eq!(validate_c2s_frame(&empty_wire), Ok(6));

    // Over-long (> 31 TCVN3 bytes) nickname is rejected.
    let too_long = C2sSetMoodPhrase::new("a".repeat(32));
    let mut w = PacketWriter::new();
    assert!(matches!(
        too_long.encode(&mut w),
        Err(ProtocolError::PacketTooLarge { max: 37, .. })
    ));

    // C2S 0x26 sub=0x0d: [0x26, 0x0d, genre:u16_le, detail:u16_le]
    let sel = C2sNotify::select_title(3, 0x1234);
    let mut sw = PacketWriter::new();
    sel.encode(&mut sw).unwrap();
    let sbytes = sw.freeze();
    assert_eq!(sbytes.as_ref(), &[0x26, 0x0d, 0x03, 0x00, 0x34, 0x12]);
    let mut sr = PacketReader::new(&sbytes);
    assert_eq!(C2sNotify::decode(&mut sr).unwrap(), sel);
}

#[test]
fn s2c_0x5e_0x87_0xa4_and_title_0x32_0x33_round_trip() {
    let mut dispatcher = ProtocolDispatcher::new();

    // S2C 0x5e: [0x5e, wLen:u32 (n+8), npc_dw_id:u32, nick_nul[n]]
    let nick_pkt = ServerPacket::NpcNicknameSync(S2cNpcNicknameSync::new(0x1020_3040, "Vô Song"));
    let nick_wire = dispatcher.encode_s2c(&nick_pkt).unwrap().to_vec();
    assert_eq!(nick_wire[0], 0x5e);
    assert_eq!(
        u32::from_le_bytes([nick_wire[1], nick_wire[2], nick_wire[3], nick_wire[4]]) as usize + 1,
        nick_wire.len()
    );
    assert_eq!(
        &nick_wire[5..9],
        &0x1020_3040u32.to_le_bytes(),
        "npc_dw_id at +0x05..+0x09"
    );
    assert_eq!(validate_s2c_frame(&nick_wire), Ok(nick_wire.len()));
    assert_eq!(dispatcher.decode_s2c(&nick_wire).unwrap(), nick_pkt);

    // S2C 0x87: Fixed 65 B, reborn_hi at +1, cultural_hi at +2
    let reborn_pkt = ServerPacket::PlayerRebornSync(Box::new(S2cPlayerRebornSync::new(2, 4)));
    let reborn_wire = dispatcher.encode_s2c(&reborn_pkt).unwrap().to_vec();
    assert_eq!(reborn_wire.len(), 65);
    assert_eq!(reborn_wire[0], 0x87);
    assert_eq!(reborn_wire[1], 2);
    assert_eq!(reborn_wire[2], 4);
    assert_eq!(validate_s2c_frame(&reborn_wire), Ok(65));
    assert_eq!(dispatcher.decode_s2c(&reborn_wire).unwrap(), reborn_pkt);

    // S2C 0xa4: Fixed 29 B, charm at +0x15..+0x19
    let charm_pkt = ServerPacket::PlayerCharmSync(S2cPlayerCharmSync::new(4321));
    let charm_wire = dispatcher.encode_s2c(&charm_pkt).unwrap().to_vec();
    assert_eq!(charm_wire.len(), 29);
    assert_eq!(charm_wire[0], 0xa4);
    assert_eq!(
        i32::from_le_bytes([
            charm_wire[0x15],
            charm_wire[0x16],
            charm_wire[0x17],
            charm_wire[0x18]
        ]),
        4321
    );
    assert_eq!(validate_s2c_frame(&charm_wire), Ok(29));
    assert_eq!(dispatcher.decode_s2c(&charm_wire).unwrap(), charm_pkt);

    // S2C 0x32 sub=0x0f/0x10 & S2C 0x33 sub=0x00
    let add_title = S2cPlayerAttrSync::add_title(2, 0x0506);
    assert_eq!(add_title.title_delta(), Some((true, 2, 0x0506)));
    let add_wire = dispatcher
        .encode_s2c(&ServerPacket::PlayerAttrSync(add_title.clone()))
        .unwrap();
    assert_eq!(add_wire.as_ref(), &[0x32, 0x0f, 0x02, 0x00, 0x06, 0x05]);
    assert_eq!(
        dispatcher.decode_s2c(&add_wire).unwrap(),
        ServerPacket::PlayerAttrSync(add_title)
    );

    let rem_title = S2cPlayerAttrSync::remove_title(2, 0x0506);
    assert_eq!(rem_title.title_delta(), Some((false, 2, 0x0506)));

    let active_title = S2cPlayerAttr2Sync::active_title(0x1122_3344, 0xff, 0xffff);
    assert_eq!(
        active_title.active_title_sync(),
        Some((0x1122_3344, 0xff, 0xffff))
    );
    let active_wire = dispatcher
        .encode_s2c(&ServerPacket::PlayerAttr2Sync(active_title.clone()))
        .unwrap();
    assert_eq!(
        active_wire.as_ref(),
        &[0x33, 0x00, 0x44, 0x33, 0x22, 0x11, 0xff, 0x00, 0xff, 0xff]
    );
    assert_eq!(
        dispatcher.decode_s2c(&active_wire).unwrap(),
        ServerPacket::PlayerAttr2Sync(active_title)
    );
}

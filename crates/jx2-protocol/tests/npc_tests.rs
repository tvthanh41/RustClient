use jx2_protocol::{
    initial_doing_from_state_byte, validate_c2s_frame, validate_s2c_frame, C2sNpcCommandSync,
    C2sNpcImmedCommandSync, C2sNpcRequest, C2sOpcode, ClientPacket, DecodePacket, EncodePacket,
    GamePacket, NpcCommandKind, NpcMinFlags, NpcNormalEquipRaw, PackedNpcPosition,
    PacketLengthSpec, PacketReader, PacketWriter, ProtocolDispatcher, ProtocolError,
    S2cNpcCommandSync, S2cNpcDeathSync, S2cNpcMedSync, S2cNpcMinSync, S2cNpcNormalSync,
    S2cNpcPlayerSync, S2cNpcPosMinSync, S2cNpcRemoveSync, S2cNpcSecondarySync,
    S2cNpcSyncWithoutPos, ServerPacket,
};

#[test]
fn packed_npc_position_24bit_roundtrip() {
    let pos = PackedNpcPosition {
        mps_x: 0x0054_3210,
        mps_y: 0x0089_ABCD,
        life_percent: 85,
        dir: 48,
        flag_bit30: true,
    };

    let (dw1, dw2) = pos.pack();
    // Exact packer layout from SO2GameSvrD (VA 0x006493ac):
    // dw1 = (mps_x & 0xFFFFFF) | ((mps_y & 0xFF) << 24)
    // dw2 = ((mps_y >> 8) & 0xFFFF) | (life << 16) | ((dir & 0x3F) << 24) | (bit30 << 30)
    assert_eq!(dw1, 0xCD54_3210);
    assert_eq!(dw2, (1 << 30) | (48 << 24) | (85 << 16) | 0x89AB);

    let unpacked = PackedNpcPosition::unpack(dw1, dw2);
    assert_eq!(unpacked, pos);

    // Boundary values: max 24-bit coordinates (0x00FF_FFFF), zero, max dir 0x3F
    let max_pos = PackedNpcPosition {
        mps_x: 0x00FF_FFFF,
        mps_y: 0x00FF_FFFF,
        life_percent: 100,
        dir: 0x3F,
        flag_bit30: true,
    };
    let (m_dw1, m_dw2) = max_pos.pack();
    assert_eq!(PackedNpcPosition::unpack(m_dw1, m_dw2), max_pos);

    let zero_pos = PackedNpcPosition {
        mps_x: 0,
        mps_y: 0,
        life_percent: 0,
        dir: 0,
        flag_bit30: false,
    };
    let (z_dw1, z_dw2) = zero_pos.pack();
    assert_eq!(z_dw1, 0);
    assert_eq!(z_dw2, 0);
    assert_eq!(PackedNpcPosition::unpack(z_dw1, z_dw2), zero_pos);

    // Non-6-bit dir bits are masked to 0x3F per client disassembly (VA 0x004e315d)
    let over_dir = PackedNpcPosition {
        mps_x: 1000,
        mps_y: 2000,
        life_percent: 50,
        dir: 0xFF,
        flag_bit30: false,
    };
    let (odw1, odw2) = over_dir.pack();
    assert_eq!(PackedNpcPosition::unpack(odw1, odw2).dir, 0x3F);
}

#[test]
fn test_s2c_npc_command_sync_23_and_31_bytes() {
    // 1. Variant 23 bytes (walk/run/stand)
    let move_cmd = S2cNpcCommandSync {
        npc_id: 1024,
        cmd_kind: NpcCommandKind::MoveTo,
        param_x: 1600,
        param_y: 3200,
        param_z: 0,
        extra: 5,
        skill_params: None,
    };
    assert_eq!(move_cmd.opcode(), 0x26);

    let mut writer1 = PacketWriter::new();
    move_cmd.encode(&mut writer1).unwrap();
    let bytes1 = writer1.freeze();
    assert_eq!(bytes1.len(), 23, "Move command must be 23 bytes");
    assert_eq!(bytes1[0], 0x26);

    let mut reader1 = PacketReader::new(&bytes1);
    let dec1 = S2cNpcCommandSync::decode(&mut reader1).unwrap();
    assert_eq!(dec1, move_cmd);
    assert!(reader1.is_empty());

    // 2. Variant 31 bytes (skill)
    let skill_cmd = S2cNpcCommandSync {
        npc_id: 2048,
        cmd_kind: NpcCommandKind::Attack,
        param_x: 1650,
        param_y: 3250,
        param_z: 10,
        extra: 1,
        skill_params: Some((99, 10)),
    };

    let mut writer2 = PacketWriter::new();
    skill_cmd.encode(&mut writer2).unwrap();
    let bytes2 = writer2.freeze();
    assert_eq!(bytes2.len(), 31, "Skill command must be 31 bytes");

    let mut reader2 = PacketReader::new(&bytes2);
    let dec2 = S2cNpcCommandSync::decode(&mut reader2).unwrap();
    assert_eq!(dec2, skill_cmd);
    assert!(reader2.is_empty());
}

#[test]
fn test_c2s_npc_commands() {
    // C2S_NpcCommandSync = 26 bytes, wLength = 25
    let c2s_cmd = C2sNpcCommandSync::new(NpcCommandKind::Attack, 1580, 3240, 0, 101, 202);
    assert_eq!(c2s_cmd.opcode(), 0x23);
    assert_eq!(c2s_cmd.w_length(), 25);
    assert_eq!(c2s_cmd.wire_size(), 26);

    let mut writer1 = PacketWriter::new();
    c2s_cmd.encode(&mut writer1).unwrap();
    let bytes1 = writer1.freeze();
    assert_eq!(bytes1.len(), 26, "C2S_NpcCommandSync must be 26 bytes");
    assert_eq!(u16::from_le_bytes([bytes1[1], bytes1[2]]), 25); // wLength
    assert_eq!(u16::from_le_bytes([bytes1[3], bytes1[4]]), 0); // reserved
    assert_eq!(bytes1[5], 3); // DoSkill
    assert_eq!(validate_c2s_frame(&bytes1), Ok(26));

    let mut reader1 = PacketReader::new(&bytes1);
    let dec1 = C2sNpcCommandSync::decode(&mut reader1).unwrap();
    assert_eq!(dec1, c2s_cmd);
    assert!(reader1.is_empty());

    // Non-Attack (MoveTo) emits 18 bytes, wLength = 17, omitting param4/param5 (VA 0x00507987..0x005079a2)
    let move_cmd = C2sNpcCommandSync::new(NpcCommandKind::MoveTo, 1580, 3240, 0, 101, 202);
    assert_eq!(move_cmd.w_length(), 17);
    assert_eq!(move_cmd.wire_size(), 18);

    let mut move_writer = PacketWriter::new();
    move_cmd.encode(&mut move_writer).unwrap();
    let move_bytes = move_writer.freeze();
    assert_eq!(move_bytes.len(), 18);
    assert_eq!(u16::from_le_bytes([move_bytes[1], move_bytes[2]]), 17);
    assert_eq!(move_bytes[5], 2);
    assert_eq!(validate_c2s_frame(&move_bytes), Ok(18));

    let mut move_reader = PacketReader::new(&move_bytes);
    let dec_move = C2sNpcCommandSync::decode(&mut move_reader).unwrap();
    assert_eq!(dec_move.cmd_kind, NpcCommandKind::MoveTo);
    assert_eq!(dec_move.param_x, 1580);
    assert_eq!(dec_move.param_y, 3240);
    assert_eq!(dec_move.param_z, 0);
    assert_eq!(dec_move.param4, 0);
    assert_eq!(dec_move.param5, 0);
    assert!(move_reader.is_empty());

    // Dạng ngắn 18 byte: header 6 + 3 i32, không có param4/param5
    let mut short = vec![0u8; 18];
    short[0] = 0x23;
    short[1..3].copy_from_slice(&17u16.to_le_bytes()); // wLength
    short[5] = 0; // cmd_kind
    let mut reader_short = PacketReader::new(&short);
    let dec_short = C2sNpcCommandSync::decode(&mut reader_short).unwrap();
    assert_eq!(dec_short.reserved, 0);
    assert_eq!(dec_short.param4, 0);
    assert_eq!(dec_short.param5, 0);
    assert!(reader_short.is_empty());

    // C2S_NpcImmedCommandSync = 18 bytes
    let c2s_immed = C2sNpcImmedCommandSync {
        npc_id: 3002,
        cmd_kind: NpcCommandKind::Idle,
        param_x: 1580,
        param_y: 3240,
        param_z: 0,
    };
    assert_eq!(c2s_immed.opcode(), 0x24);

    let mut writer2 = PacketWriter::new();
    c2s_immed.encode(&mut writer2).unwrap();
    let bytes2 = writer2.freeze();
    assert_eq!(bytes2.len(), 18, "C2S_NpcImmedCommandSync must be 18 bytes");

    let mut reader2 = PacketReader::new(&bytes2);
    let dec2 = C2sNpcImmedCommandSync::decode(&mut reader2).unwrap();
    assert_eq!(dec2, c2s_immed);
}

#[test]
fn s2c_0x6d_min_sync_decodes_life_dir_flags_without_position() {
    let flags = NpcMinFlags {
        bit14: true,
        bit15: false,
        value3: 0b101,
        flag2: 0b10,
        camp_raw: 0x35, // low bit is 1, matching bit 1 of flag2 (bit 20 in wire word)
        bit28: true,
        bit29: false,
        bit30: true,
    };
    let pkt = S2cNpcMinSync {
        id: 4001,
        life_percent: 77,
        dir: 31,
        flags,
    };
    assert_eq!(pkt.opcode(), 0x6d);

    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 9, "S2C_NpcMinSync must be 9 bytes");

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cNpcMinSync::decode(&mut reader).unwrap();
    assert_eq!(decoded, pkt);

    // Verify all bits 14..=30 are preserved individually even from an opaque raw wire word
    let raw_word: u32 = (65u32) // life_percent
        | (19u32 << 8) // dir
        | (1 << 14) // bit14
        | (1 << 15) // bit15
        | (6 << 16) // value3
        | (0b11 << 19) // flag2 (bit 19=1, bit 20=1)
        | (0xA5 << 20) // camp_raw (bit 20=1, ...)
        | (1 << 28)
        | (1 << 29)
        | (1 << 30);
    let mut raw = vec![0x6d];
    raw.extend_from_slice(&999u32.to_le_bytes());
    raw.extend_from_slice(&raw_word.to_le_bytes());
    let mut raw_reader = PacketReader::new(&raw);
    let decoded_raw = S2cNpcMinSync::decode(&mut raw_reader).unwrap();
    assert_eq!(decoded_raw.life_percent, 65);
    assert_eq!(decoded_raw.dir, 19);
    assert!(decoded_raw.flags.bit14);
    assert!(decoded_raw.flags.bit15);
    assert_eq!(decoded_raw.flags.value3, 6);
    assert_eq!(decoded_raw.flags.flag2, 0b11);
    assert_eq!(decoded_raw.flags.camp_raw, 0xA5);
    assert!(decoded_raw.flags.bit28);
    assert!(decoded_raw.flags.bit29);
    assert!(decoded_raw.flags.bit30);
    assert_eq!(
        decoded_raw
            .flags
            .pack_word(decoded_raw.life_percent, decoded_raw.dir),
        raw_word
    );

    // Inconsistent bit-20 overlap (flag2 = 0b01 -> bit1=0 vs camp_raw = 0x01 -> bit0=1) must fail try_pack_word & encode
    let bad_flags = NpcMinFlags {
        flag2: 0b01,
        camp_raw: 0x01,
        ..NpcMinFlags::default()
    };
    assert!(!bad_flags.is_consistent());
    assert_eq!(
        bad_flags.try_pack_word(77, 12),
        Err(ProtocolError::InvalidField(
            "NpcMinFlags bit-20 overlap or bit-width invariant violated"
        ))
    );
    let bad_pkt = S2cNpcMinSync {
        id: 4001,
        life_percent: 77,
        dir: 12,
        flags: bad_flags,
    };
    assert_eq!(
        bad_pkt.encode(&mut PacketWriter::new()),
        Err(ProtocolError::InvalidField(
            "NpcMinFlags bit-20 overlap or bit-width invariant violated"
        ))
    );

    // Wrong length must return LengthMismatch
    let mut short_reader = PacketReader::new(&bytes[..8]);
    assert_eq!(
        S2cNpcMinSync::decode(&mut short_reader),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x6d,
            expected: 9,
            actual: 8,
        })
    );
}

#[test]
fn s2c_0x7e_npc_med_sync_decodes_21_bytes() {
    let med_pkt = S2cNpcMedSync {
        id: 4002,
        mps_x: 0x0011_2233,
        life_percent: 82,
        mps_y: 0x0044_5566,
        dir: 45,
        related_id: 9001,
        word_param: 145,
        byte_param1: 20,
        byte_param2: 0x03,
    };
    assert_eq!(med_pkt.opcode(), 0x7e);

    let mut writer = PacketWriter::new();
    med_pkt.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 21, "S2C_NpcMedSync must be 21 bytes");
    // Verify +0x05/+0x09 bit packing (24-bit coords + 8-bit life_percent/dir in MSB)
    assert_eq!(bytes[8], 82);
    assert_eq!(bytes[12], 45);

    let mut reader = PacketReader::new(&bytes);
    assert_eq!(S2cNpcMedSync::decode(&mut reader).unwrap(), med_pkt);

    let mut short_reader = PacketReader::new(&bytes[..20]);
    assert_eq!(
        S2cNpcMedSync::decode(&mut short_reader),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x7e,
            expected: 21,
            actual: 20,
        })
    );
}

#[test]
fn s2c_0x27_secondary_sync_skips_padding_and_decodes_id_and_params() {
    let sec_pkt = S2cNpcSecondarySync {
        id: 0x5566_7788,
        // `0x0e` = forced position move. `0x17` is NOT a valid state: the client dispatcher only
        // handles `cmd_state 1..=0x14` (`0x0049d299 cmp [ebp-0x894],0x13`).
        cmd_state: 0x0e,
        param1: 158_400,
        param2: 324_200,
        param3: 18, // unused by state 0x0e
        flag: 1,
    };
    assert_eq!(sec_pkt.opcode(), 0x27);

    let mut writer = PacketWriter::new();
    sec_pkt.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 23, "S2C_NpcSecondarySync must be 23 bytes");
    // Verify exact wire ordering: +0x01..+0x04 padding (server never writes them), +0x05 id.
    assert_eq!(&bytes[1..5], &[0u8; 4], "padding must be emitted as zeros");
    assert_eq!(&bytes[5..9], &0x5566_7788u32.to_le_bytes());
    assert_eq!(bytes[9], 0x0e);
    assert_eq!(&bytes[10..14], &158_400i32.to_le_bytes());
    assert_eq!(&bytes[14..18], &324_200i32.to_le_bytes());
    assert_eq!(&bytes[18..22], &18i32.to_le_bytes());
    assert_eq!(bytes[22], 1);

    let mut reader = PacketReader::new(&bytes);
    let dec = S2cNpcSecondarySync::decode(&mut reader).unwrap();
    assert_eq!(dec, sec_pkt);

    // Arbitrary padding bytes on the wire (the shipped server leaves them uninitialised) must be
    // consumed and ignored rather than treated as a length/header.
    let mut padded = bytes.to_vec();
    padded[1..5].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
    assert_eq!(
        S2cNpcSecondarySync::decode(&mut PacketReader::new(&padded)).unwrap(),
        sec_pkt
    );

    let mut short_reader = PacketReader::new(&bytes[..22]);
    assert_eq!(
        S2cNpcSecondarySync::decode(&mut short_reader),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x27,
            expected: 23,
            actual: 22,
        })
    );
}

#[test]
fn s2c_0x25_npc_pos_min_sync_decodes_17_bytes() {
    let pos_min = S2cNpcPosMinSync {
        id: 10023,
        position: PackedNpcPosition {
            mps_x: 52_000,
            mps_y: 104_000,
            life_percent: 92,
            dir: 15,
            flag_bit30: false,
        },
        flags1: 0x2015,
        flags2: 0x0007,
    };
    assert_eq!(pos_min.opcode(), 0x25);

    let mut writer = PacketWriter::new();
    pos_min.encode(&mut writer).unwrap();
    let bytes = writer.freeze();
    assert_eq!(bytes.len(), 17, "S2C_NpcPosMinSync must be 17 bytes");
    assert_eq!(validate_s2c_frame(&bytes), Ok(17));

    let mut reader = PacketReader::new(&bytes);
    assert_eq!(S2cNpcPosMinSync::decode(&mut reader).unwrap(), pos_min);

    let mut wrong_len = PacketReader::new(&bytes[..16]);
    assert_eq!(
        S2cNpcPosMinSync::decode(&mut wrong_len),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x25,
            expected: 17,
            actual: 16,
        })
    );
}

#[test]
fn s2c_0x24_npc_normal_sync_decodes_setting_kind_series_name_title() {
    let name_str = "Độc Cô Cầu Bại";
    let title_str = "Kiếm Ma";

    let equip = NpcNormalEquipRaw {
        slots_19_21: [101, 102, 103, 104, 105],
        packed_23: (5u16 << 11) | 0x02AB,
        param_25: 107,
        equip_byte_27: 9,
        equip_word_28: 208,
        equip_word_2a: 210,
        equip_word_2c: 212,
        extra_slots: [11, 22, 33, 44, 55, 66],
    };
    assert_eq!(equip.mantle_primary(), 0x02AB);
    assert_eq!(equip.mantle_sub(), 5);

    let normal_pkt = S2cNpcNormalSync {
        id: 6001,
        position: PackedNpcPosition {
            mps_x: 160_000,
            mps_y: 320_000,
            life_percent: 100,
            dir: 32,
            flag_bit30: true,
        },
        npc_setting_idx: (125u32 << 16) | 80u32,
        kind: 1,   // kind_normal / monster
        series: 2, // Water
        equipment: equip,
        state_flags: 0x1000,
        state_byte: 1,
        stats_3d_41: [10, 20, 30, 40, 50],
        camp: 3,
        command_params: [100, 200, 300, 400, 500],
        aux_flags_57_5d: [1, 2, 3, 4, 5, 6, 7],
        linked_npc_ids: [7001, 7002, 0, 0, 0],
        master_id: 5555,
        tong_banner_raw: 0x0102_0304,
        tong_name_id: 8888,
        tong_name: "Cái Bang".to_string(),
        tong_title: "Đệ Tử".to_string(),
        tong_figure: 4,
        tong_flag: 1,
        mount_aura_byte_c3: 2,
        mount_aura_flag_c4: 1,
        mount_aura_word_c5: 320,
        aux_c7: 0xCAFE_0001,
        secondary_name: "Hộ Vệ".to_string(),
        stall_name: "Quầy Thuốc".to_string(),
        title: title_str.to_string(),
        name: name_str.to_string(),
    };
    assert_eq!(normal_pkt.opcode(), 0x24);
    assert_eq!(initial_doing_from_state_byte(0), Some(1));
    assert_eq!(
        initial_doing_from_state_byte(normal_pkt.state_byte),
        Some(2)
    );
    assert_eq!(initial_doing_from_state_byte(8), None);
    // Entry 27 is the raw `SendCommand` command id 30 (VA 0x0087526C = 1E 00 00 00). It is NOT an
    // `NpcDoing` value (0..=28) and must never be fed straight into `NpcDoing::from_u8`, which
    // would silently collapse it to `Stand`. Tracked as TODO(FEAT-11-05I).
    assert_eq!(initial_doing_from_state_byte(27), Some(30));
    assert_eq!(initial_doing_from_state_byte(29), None);

    let mut writer = PacketWriter::new();
    normal_pkt.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    let expected_name_len = jx2_data::utf8_to_tcvn3(name_str).len();
    assert_eq!(
        bytes.len(),
        300 + expected_name_len,
        "Total length must be 300 + strlen(name) including null terminator"
    );
    let w_len = u32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]) as usize;
    assert_eq!(w_len + 1, bytes.len());

    // Check key offsets directly against z_unpacked.exe (VA 0x004e3050..0x004e3b50)
    assert_eq!(&bytes[0x05..0x09], &normal_pkt.id.to_le_bytes());
    assert_eq!(
        &bytes[0x13..0x17],
        &normal_pkt.npc_setting_idx.to_le_bytes()
    );
    assert_eq!(bytes[0x17], normal_pkt.kind);
    assert_eq!(bytes[0x18] as i8, normal_pkt.series);
    assert_eq!(&bytes[0x19..0x1b], &101i16.to_le_bytes());
    assert_eq!(&bytes[0x25..0x27], &107i16.to_le_bytes());
    assert_eq!(bytes[0x27], 9);
    assert_eq!(&bytes[0x28..0x2a], &208i16.to_le_bytes());
    assert_eq!(&bytes[0x2a..0x2c], &210i16.to_le_bytes());
    assert_eq!(&bytes[0x2c..0x2e], &212i16.to_le_bytes());
    assert_eq!(&bytes[0x2e..0x30], &11u16.to_le_bytes());
    assert_eq!(&bytes[0x3a..0x3c], &0x1000u16.to_le_bytes());
    assert_eq!(bytes[0x3c], 1);
    assert_eq!(bytes[0x42], 3);
    assert_eq!(&bytes[0x43..0x47], &100i32.to_le_bytes());
    assert_eq!(&bytes[0x76..0x7a], &0x0102_0304u32.to_le_bytes());
    assert_eq!(&bytes[0x7a..0x7e], &8888u32.to_le_bytes());
    assert_eq!(&bytes[0xbe..0xc2], &4u32.to_le_bytes());
    assert_eq!(bytes[0xc2], 1);
    assert_eq!(&bytes[0xc5..0xc7], &320u16.to_le_bytes());
    assert_eq!(&bytes[0xc7..0xcb], &0xCAFE_0001u32.to_le_bytes());

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cNpcNormalSync::decode(&mut reader).unwrap();
    assert_eq!(decoded, normal_pkt);
    assert!(reader.is_empty());

    // Empty name boundary (name_len == 0): total_len == 300, trailing NUL trimmed
    let empty_name_pkt = S2cNpcNormalSync {
        name: String::new(),
        ..normal_pkt
    };
    let mut w_empty = PacketWriter::new();
    empty_name_pkt.encode(&mut w_empty).unwrap();
    let b_empty = w_empty.freeze();
    assert_eq!(b_empty.len(), 300);
    assert_eq!(
        S2cNpcNormalSync::decode(&mut PacketReader::new(&b_empty)).unwrap(),
        empty_name_pkt
    );

    // Overrun w_len must be rejected with UnexpectedEof
    let mut overrun = b_empty.to_vec();
    overrun[1..5].copy_from_slice(&400u32.to_le_bytes());
    assert!(matches!(
        S2cNpcNormalSync::decode(&mut PacketReader::new(&overrun)),
        Err(ProtocolError::UnexpectedEof { .. })
    ));

    // Non-zero upper bytes in u32 w_len must trigger PacketTooLarge, matching client framer 0x40eb38
    let mut non_zero_upper = b_empty.to_vec();
    non_zero_upper[3] = 0x01;
    assert_eq!(
        S2cNpcNormalSync::decode(&mut PacketReader::new(&non_zero_upper)),
        Err(ProtocolError::PacketTooLarge {
            actual: 0x0001_0000 + 300,
            max: S2cNpcNormalSync::MAX_PACKET_SIZE,
        })
    );

    // Too small w_len (< 299 -> total_len < 300) must return LengthMismatch
    let mut too_small = vec![0x24u8, 0, 0, 0, 0];
    too_small[1..5].copy_from_slice(&298u32.to_le_bytes());
    too_small.resize(299, 0);
    assert_eq!(
        S2cNpcNormalSync::decode(&mut PacketReader::new(&too_small)),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x24,
            expected: 300,
            actual: 299,
        })
    );
}

#[test]
fn s2c_entity_packets_decode_exact_wire_layouts() {
    let mut dispatcher = ProtocolDispatcher::new();

    // 1. 0x24 S2cNpcNormalSync raw wire vector
    let mut raw_24 = vec![0u8; 305]; // 0x12b (299) + "Npc01\0" (6) = 305
    raw_24[0] = 0x24;
    raw_24[1..5].copy_from_slice(&304u32.to_le_bytes());
    raw_24[0x05..0x09].copy_from_slice(&0x0000_2710u32.to_le_bytes());
    let pos_24 = PackedNpcPosition {
        mps_x: 0x0003_2000,
        mps_y: 0x0004_5000,
        life_percent: 100,
        dir: 21,
        flag_bit30: false,
    };
    let (dw1_24, dw2_24) = pos_24.pack();
    raw_24[0x09..0x0d].copy_from_slice(&dw1_24.to_le_bytes());
    raw_24[0x0d..0x11].copy_from_slice(&dw2_24.to_le_bytes());
    raw_24[0x13..0x17].copy_from_slice(&0x0064_0032u32.to_le_bytes());
    raw_24[0x17] = 1;
    raw_24[0x18] = (-1i8) as u8;
    raw_24[0x19..0x1b].copy_from_slice(&77i16.to_le_bytes());
    raw_24[0x27] = 5;
    raw_24[0x28..0x2a].copy_from_slice(&88i16.to_le_bytes());
    raw_24[0x2a..0x2c].copy_from_slice(&99i16.to_le_bytes());
    raw_24[0x2c..0x2e].copy_from_slice(&111i16.to_le_bytes());
    raw_24[0x2e..0x30].copy_from_slice(&222u16.to_le_bytes());
    raw_24[0x3a..0x3c].copy_from_slice(&0x1000u16.to_le_bytes());
    raw_24[0x3c] = 13;
    raw_24[0x42] = 5;
    raw_24[0x43..0x47].copy_from_slice(&123i32.to_le_bytes());
    raw_24[0x7e..0x84].copy_from_slice(b"Guild\0");
    raw_24[0x9e..0xa5].copy_from_slice(b"Leader\0");
    raw_24[0xeb..0xf1].copy_from_slice(b"Stall\0");
    raw_24[0x10b..0x110].copy_from_slice(b"Title");
    raw_24[0x12b..0x131].copy_from_slice(b"Npc01\0");
    assert_eq!(validate_s2c_frame(&raw_24), Ok(305));
    match dispatcher.decode_s2c(&raw_24).unwrap() {
        ServerPacket::NpcNormalSync(p) => {
            assert_eq!(p.id, 0x2710);
            assert_eq!(p.position, pos_24);
            assert_eq!(p.npc_setting_idx, 0x0064_0032);
            assert_eq!(p.kind, 1);
            assert_eq!(p.series, -1);
            assert_eq!(p.equipment.slots_19_21[0], 77);
            assert_eq!(p.equipment.equip_byte_27, 5);
            assert_eq!(p.equipment.equip_word_28, 88);
            assert_eq!(p.equipment.equip_word_2a, 99);
            assert_eq!(p.equipment.equip_word_2c, 111);
            assert_eq!(p.equipment.extra_slots[0], 222);
            assert_eq!(p.state_flags, 0x1000);
            assert_eq!(p.state_byte, 13);
            assert_eq!(initial_doing_from_state_byte(p.state_byte), Some(14));
            assert_eq!(p.camp, 5);
            assert_eq!(p.command_params[0], 123);
            assert_eq!(p.tong_name, "Guild");
            assert_eq!(p.tong_title, "Leader");
            assert_eq!(p.stall_name, "Stall");
            assert_eq!(p.title, "Title");
            assert_eq!(p.name, "Npc01");
        }
        other => panic!("Expected NpcNormalSync, got {other:?}"),
    }

    // 2. 0x25 S2cNpcPosMinSync (17B)
    let mut raw_25 = vec![0u8; 17];
    raw_25[0] = 0x25;
    raw_25[1..5].copy_from_slice(&888u32.to_le_bytes());
    raw_25[5..9].copy_from_slice(&dw1_24.to_le_bytes());
    raw_25[9..13].copy_from_slice(&dw2_24.to_le_bytes());
    raw_25[13..15].copy_from_slice(&0x3105u16.to_le_bytes());
    raw_25[15..17].copy_from_slice(&0x0002u16.to_le_bytes());
    assert_eq!(validate_s2c_frame(&raw_25), Ok(17));
    match dispatcher.decode_s2c(&raw_25).unwrap() {
        ServerPacket::NpcPosMinSync(p) => {
            assert_eq!(p.id, 888);
            assert_eq!(p.position, pos_24);
            assert_eq!(p.flags1, 0x3105);
            assert_eq!(p.flags2, 2);
        }
        other => panic!("Expected NpcPosMinSync, got {other:?}"),
    }

    // 3. 0x27 S2cNpcSecondarySync (23B: +0x01..+0x04 padding, id at +0x05)
    let mut raw_27 = vec![0u8; 23];
    raw_27[0] = 0x27;
    // Padding: never written by the server packer, never read by the client handler.
    raw_27[1..5].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
    raw_27[5..9].copy_from_slice(&4444u32.to_le_bytes());
    raw_27[9] = 0x0e; // forced position move (0x17 is out of the 1..=0x14 dispatch range)
    raw_27[10..14].copy_from_slice(&12i32.to_le_bytes());
    raw_27[22] = 1;
    assert_eq!(validate_s2c_frame(&raw_27), Ok(23));
    match dispatcher.decode_s2c(&raw_27).unwrap() {
        ServerPacket::NpcSecondarySync(p) => {
            assert_eq!(p.id, 4444);
            assert_eq!(p.cmd_state, 0x0e);
            assert_eq!(p.param1, 12);
            assert_eq!(p.flag, 1);
        }
        other => panic!("Expected NpcSecondarySync, got {other:?}"),
    }

    // 4. 0x29 S2cNpcRemoveSync (9B wire: [0x29, id:u32, pad:4B])
    let mut raw_29 = vec![0u8; 9];
    raw_29[0] = 0x29;
    raw_29[1..5].copy_from_slice(&7777u32.to_le_bytes());
    raw_29[5..9].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]); // ignored pad bytes on wire
    assert_eq!(validate_s2c_frame(&raw_29), Ok(9));
    assert_eq!(
        dispatcher.decode_s2c(&raw_29).unwrap(),
        ServerPacket::NpcRemoveSync(S2cNpcRemoveSync { id: 7777 })
    );
    let mut short_29 = PacketReader::new(&raw_29[..5]);
    assert_eq!(
        S2cNpcRemoveSync::decode(&mut short_29),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x29,
            expected: 9,
            actual: 5,
        })
    );

    // 5. 0x2a S2cNpcDeathSync (9B)
    let mut raw_2a = vec![0u8; 9];
    raw_2a[0] = 0x2a;
    raw_2a[1..5].copy_from_slice(&8888u32.to_le_bytes());
    raw_2a[5..9].copy_from_slice(&42u32.to_le_bytes());
    assert_eq!(validate_s2c_frame(&raw_2a), Ok(9));
    assert_eq!(
        dispatcher.decode_s2c(&raw_2a).unwrap(),
        ServerPacket::NpcDeathSync(S2cNpcDeathSync {
            id: 8888,
            param: 42
        })
    );
    assert_eq!(
        S2cNpcDeathSync::decode(&mut PacketReader::new(&raw_2a[..6])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x2a,
            expected: 9,
            actual: 6,
        })
    );

    // 6. 0x40 S2cNpcSyncWithoutPos (25B, true per-axis 24-bit coords + life + duration_s)
    let mut raw_40 = vec![0u8; 25];
    raw_40[0] = 0x40;
    raw_40[1..5].copy_from_slice(&5002u32.to_le_bytes());
    raw_40[5..9].copy_from_slice(&0x0010_0005u32.to_le_bytes());
    raw_40[9..13].copy_from_slice(&((0x0012_3456u32) | (75u32 << 24)).to_le_bytes());
    raw_40[13..17].copy_from_slice(&((0x0065_4321u32) | (10u32 << 24)).to_le_bytes());
    raw_40[17..25].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(validate_s2c_frame(&raw_40), Ok(25));
    assert_eq!(
        dispatcher.decode_s2c(&raw_40).unwrap(),
        ServerPacket::NpcSyncWithoutPos(S2cNpcSyncWithoutPos {
            id: 5002,
            npc_setting_idx: 0x0010_0005,
            mps_x: 0x0012_3456,
            mps_y: 0x0065_4321,
            life_percent: 75,
            duration_s: 10,
            state_raw: [1, 2, 3, 4, 5, 6, 7, 8],
        })
    );
    assert_eq!(
        S2cNpcSyncWithoutPos::decode(&mut PacketReader::new(&raw_40[..24])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x40,
            expected: 25,
            actual: 24,
        })
    );

    // 7. 0x6d S2cNpcMinSync (9B)
    let min_flags = NpcMinFlags {
        bit14: true,
        bit30: true,
        camp_raw: 2,
        ..NpcMinFlags::default()
    };
    let mut raw_6d = vec![0u8; 9];
    raw_6d[0] = 0x6d;
    raw_6d[1..5].copy_from_slice(&3333u32.to_le_bytes());
    raw_6d[5..9].copy_from_slice(&min_flags.pack_word(55, 12).to_le_bytes());
    assert_eq!(validate_s2c_frame(&raw_6d), Ok(9));
    assert_eq!(
        dispatcher.decode_s2c(&raw_6d).unwrap(),
        ServerPacket::NpcMinSync(S2cNpcMinSync {
            id: 3333,
            life_percent: 55,
            dir: 12,
            flags: min_flags,
        })
    );

    // 8. 0x7e S2cNpcMedSync (21B)
    let mut raw_7e = vec![0u8; 21];
    raw_7e[0] = 0x7e;
    raw_7e[1..5].copy_from_slice(&4445u32.to_le_bytes());
    raw_7e[5..9].copy_from_slice(&(0x0002_1000u32 | (67u32 << 24)).to_le_bytes());
    raw_7e[9..13].copy_from_slice(&(0x0003_2000u32 | (29u32 << 24)).to_le_bytes());
    raw_7e[13..17].copy_from_slice(&1001u32.to_le_bytes());
    raw_7e[17..19].copy_from_slice(&320u16.to_le_bytes());
    raw_7e[19] = 10;
    raw_7e[20] = 1;
    assert_eq!(validate_s2c_frame(&raw_7e), Ok(21));
    assert_eq!(
        dispatcher.decode_s2c(&raw_7e).unwrap(),
        ServerPacket::NpcMedSync(S2cNpcMedSync {
            id: 4445,
            mps_x: 0x0002_1000,
            life_percent: 67,
            mps_y: 0x0003_2000,
            dir: 29,
            related_id: 1001,
            word_param: 320,
            byte_param1: 10,
            byte_param2: 1,
        })
    );
}

#[test]
fn c2s_npc_request_encodes_0x26_sub0_six_bytes() {
    let req = C2sNpcRequest::new(0x1234_5678).unwrap();
    let pkt = ClientPacket::NpcRequest(req);
    assert_eq!(pkt.opcode(), 0x26);
    assert_eq!(C2sNpcRequest::PACKET_SIZE, 6);
    assert_eq!(C2sNpcRequest::SUB_OPCODE, 0x00);

    let mut dispatcher = ProtocolDispatcher::new();
    let bytes = dispatcher.encode_c2s(&pkt).unwrap();
    assert_eq!(bytes.len(), 6);
    assert_eq!(&bytes[..], &[0x26, 0x00, 0x78, 0x56, 0x34, 0x12]);
    assert_eq!(validate_c2s_frame(&bytes), Ok(6));
    assert_eq!(dispatcher.decode_c2s(&bytes).unwrap(), pkt);

    // Converts cleanly to standard C2sNotify
    let notify = req.to_notify();
    assert_eq!(notify.sub_opcode, 0x00);
    assert_eq!(notify.param, 0x1234_5678);

    // Reject id == 0 on construction and direct struct encoding
    assert_eq!(
        C2sNpcRequest::new(0),
        Err(ProtocolError::InvalidField(
            "C2sNpcRequest::id must be non-zero"
        ))
    );
    assert_eq!(
        dispatcher.encode_c2s(&ClientPacket::NpcRequest(C2sNpcRequest { id: 0 })),
        Err(ProtocolError::InvalidField(
            "C2sNpcRequest::id must be non-zero"
        ))
    );

    // Invariant: C2sOpcode::CleanEnhance2Room (0x31) remains untouched at Fixed(4)
    assert_eq!(C2sOpcode::CleanEnhance2Room as u8, 0x31);
    assert_eq!(
        C2sOpcode::CleanEnhance2Room.length_spec(),
        PacketLengthSpec::Fixed(4)
    );
}

#[test]
fn s2c_0x58_npc_player_sync_77b_roundtrip() {
    let pkt = S2cNpcPlayerSync {
        dw_id: 0x1122_3344,
        field_05: -12,
        field_09: 345,
        mps_x: 1024,
        mps_y: 2048,
        reserved_15: [0xA5; 16],
        has_extra: 1,
        extra_id: 0x5566_7788,
        name: "RemoteHero".to_string(),
    };
    assert_eq!(pkt.opcode(), 0x58);
    assert_eq!(S2cNpcPlayerSync::PACKET_SIZE, 77);

    let mut dispatcher = ProtocolDispatcher::new();
    let wrapped = ServerPacket::NpcPlayerSync(Box::new(pkt.clone()));
    let bytes = dispatcher.encode_s2c(&wrapped).unwrap();
    assert_eq!(bytes.len(), 77);
    assert_eq!(bytes[0], 0x58);
    assert_eq!(&bytes[0x01..0x05], &0x1122_3344u32.to_le_bytes());
    assert_eq!(&bytes[0x05..0x09], &(-12i32).to_le_bytes());
    assert_eq!(&bytes[0x09..0x0d], &345i32.to_le_bytes());
    assert_eq!(&bytes[0x0d..0x11], &1024i32.to_le_bytes());
    assert_eq!(&bytes[0x11..0x15], &2048i32.to_le_bytes());
    assert_eq!(&bytes[0x15..0x25], &[0xA5; 16]);
    assert_eq!(&bytes[0x25..0x29], &1u32.to_le_bytes());
    assert_eq!(&bytes[0x29..0x2d], &0x5566_7788u32.to_le_bytes());
    assert_eq!(&bytes[0x2d..0x37], b"RemoteHero");
    assert_eq!(bytes[0x4c], 0);
    assert_eq!(validate_s2c_frame(&bytes), Ok(77));

    assert_eq!(dispatcher.decode_s2c(&bytes).unwrap(), wrapped);

    let mut short_reader = PacketReader::new(&bytes[..76]);
    assert_eq!(
        S2cNpcPlayerSync::decode(&mut short_reader),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x58,
            expected: 77,
            actual: 76,
        })
    );
}

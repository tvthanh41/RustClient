use jx2_protocol::{
    validate_c2s_frame, C2sNpcCommandSync, C2sNpcImmedCommandSync, DecodePacket, EncodePacket,
    GamePacket, NpcCommandKind, PacketReader, PacketWriter, PackedNpcPosition, S2cNpcCommandSync,
    S2cNpcMedSync, S2cNpcMinSync, S2cNpcNormalSync, S2cNpcSecondarySync, S2cNpcSyncWithoutPos,
};

#[test]
fn test_packed_npc_position_bitfield() {
    let pos = PackedNpcPosition {
        map_x: 0x0054_3210,
        off_x: 180 << 10,
        map_y: 0x89ab,
        life_percent: 85,
        dir: 48,
    };

    let raw_x = pos.pack_map_x();
    let raw_y = pos.pack_map_y_life_dir();

    let unpacked = PackedNpcPosition::unpack(raw_x, raw_y);
    assert_eq!(unpacked.map_x, pos.map_x);
    assert_eq!(unpacked.off_x, pos.off_x);
    assert_eq!(unpacked.map_y, pos.map_y);
    assert_eq!(unpacked.life_percent, pos.life_percent);
    assert_eq!(unpacked.dir, pos.dir);

    // Boundary edge cases
    let edge_pos = PackedNpcPosition {
        map_x: 0x00FF_FFFF,
        off_x: 0xFF << 10,
        map_y: 0xFFFF,
        life_percent: 100,
        dir: 63,
    };
    let edge_unpacked = PackedNpcPosition::unpack(edge_pos.pack_map_x(), edge_pos.pack_map_y_life_dir());
    assert_eq!(edge_unpacked, edge_pos);
}

#[test]
fn test_s2c_npc_command_sync_23_and_31_bytes() {
    // 1. Variant 23 bytes (walk/run/stand)
    let move_cmd = S2cNpcCommandSync {
        npc_id: 1024,
        cmd_kind: NpcCommandKind::WalkOrRun,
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
        cmd_kind: NpcCommandKind::DoSkill,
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
    let c2s_cmd = C2sNpcCommandSync::new(NpcCommandKind::DoSkill, 1580, 3240, 0, 101, 202);
    assert_eq!(c2s_cmd.opcode(), 0x23);
    assert_eq!(c2s_cmd.w_length(), 25);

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
        cmd_kind: NpcCommandKind::Stand,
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
fn test_npc_min_and_med_sync() {
    // S2C_NpcMinSync = 9 bytes
    let min_pkt = S2cNpcMinSync {
        npc_id: 4001,
        packed_life_dir_state: 0x12345678,
    };
    assert_eq!(min_pkt.opcode(), 0x6d);

    let mut writer1 = PacketWriter::new();
    min_pkt.encode(&mut writer1).unwrap();
    let bytes1 = writer1.freeze();
    assert_eq!(bytes1.len(), 9, "S2C_NpcMinSync must be 9 bytes");

    let mut reader1 = PacketReader::new(&bytes1);
    let dec1 = S2cNpcMinSync::decode(&mut reader1).unwrap();
    assert_eq!(dec1, min_pkt);

    // S2C_NpcMedSync = 21 bytes
    let med_pkt = S2cNpcMedSync {
        npc_id: 4002,
        packed_map_x: 0x00112233,
        packed_map_y_life: 0x44556677,
        state_flags: [1, 2, 3, 4, 5, 6, 7, 8],
    };
    assert_eq!(med_pkt.opcode(), 0x7e);

    let mut writer2 = PacketWriter::new();
    med_pkt.encode(&mut writer2).unwrap();
    let bytes2 = writer2.freeze();
    assert_eq!(bytes2.len(), 21, "S2C_NpcMedSync must be 21 bytes");

    let mut reader2 = PacketReader::new(&bytes2);
    let dec2 = S2cNpcMedSync::decode(&mut reader2).unwrap();
    assert_eq!(dec2, med_pkt);
}

#[test]
fn test_npc_secondary_and_sync_without_pos() {
    // S2C_NpcSecondarySync = 23 bytes
    let sec_pkt = S2cNpcSecondarySync {
        npc_id: 5001,
        payload: [0xaa; 18],
    };
    assert_eq!(sec_pkt.opcode(), 0x27);

    let mut writer1 = PacketWriter::new();
    sec_pkt.encode(&mut writer1).unwrap();
    let bytes1 = writer1.freeze();
    assert_eq!(bytes1.len(), 23, "S2C_NpcSecondarySync must be 23 bytes");

    let mut reader1 = PacketReader::new(&bytes1);
    let dec1 = S2cNpcSecondarySync::decode(&mut reader1).unwrap();
    assert_eq!(dec1, sec_pkt);

    // S2C_NpcSyncWithoutPos = 25 bytes
    let wpos_pkt = S2cNpcSyncWithoutPos {
        npc_id: 5002,
        payload: [0xbb; 20],
    };
    assert_eq!(wpos_pkt.opcode(), 0x40);

    let mut writer2 = PacketWriter::new();
    wpos_pkt.encode(&mut writer2).unwrap();
    let bytes2 = writer2.freeze();
    assert_eq!(bytes2.len(), 25, "S2C_NpcSyncWithoutPos must be 25 bytes");

    let mut reader2 = PacketReader::new(&bytes2);
    let dec2 = S2cNpcSyncWithoutPos::decode(&mut reader2).unwrap();
    assert_eq!(dec2, wpos_pkt);
}

#[test]
fn test_npc_normal_sync_variable_length() {
    let name_str = "Độc Cô Cầu Bại";
    let title_str = "Kiếm Ma";

    let normal_pkt = S2cNpcNormalSync {
        npc_id: 6001,
        position: PackedNpcPosition {
            map_x: 1600,
            off_x: 128 << 10,
            map_y: 3200,
            life_percent: 100,
            dir: 32,
        },
        state_flags: 0x1234_5678_9abc_def0,
        camp_and_flag: 1,
        appearance_data: [0x77; 241],
        title: title_str.to_string(),
        name: name_str.to_string(),
    };
    assert_eq!(normal_pkt.opcode(), 0x24);

    let mut writer = PacketWriter::new();
    normal_pkt.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    let expected_name_len = jx2_data::utf8_to_tcvn3(name_str).len();
    assert_eq!(
        bytes.len(),
        300 + expected_name_len,
        "Total length must be 300 + strlen(name) including null terminator"
    );

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cNpcNormalSync::decode(&mut reader).unwrap();

    assert_eq!(decoded.npc_id, normal_pkt.npc_id);
    assert_eq!(decoded.position, normal_pkt.position);
    assert_eq!(decoded.state_flags, normal_pkt.state_flags);
    assert_eq!(decoded.camp_and_flag, normal_pkt.camp_and_flag);
    assert_eq!(decoded.appearance_data, normal_pkt.appearance_data);
    assert_eq!(decoded.title, normal_pkt.title);
    assert_eq!(decoded.name, normal_pkt.name);
    assert_eq!(decoded, normal_pkt);
    assert!(reader.is_empty());
}

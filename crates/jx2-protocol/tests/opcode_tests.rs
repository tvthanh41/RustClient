use jx2_protocol::opcode::{s2c_spec_for_opcode, G_N_PROTOCOL_SIZE};
use jx2_protocol::{
    inspect_c2s_frame_len, inspect_s2c_frame_len, validate_c2s_frame, validate_s2c_frame,
    C2sCatchLifeSkill, C2sNotify, C2sNotifyEnvelope, C2sOpcode, ClientPacket, PacketLengthSpec,
    ProtocolDispatcher, ProtocolError, S2cBookPracticeSync, S2cLifeSkillLearnSync,
    S2cLifeSkillNotifySync, S2cLifeSkillRecipeAdd, S2cLifeSkillRecipeRemove, S2cLifeSkillSync,
    S2cLifeSkillUpdateSync, S2cOpcode, ServerPacket,
};

#[test]
fn test_c2s_all_71_opcodes_mapped() {
    let expected_c2s_raw: &[u8] = &[
        0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x2b, 0x2c, 0x2d, 0x2e, 0x30, 0x31, 0x32,
        0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x3b, 0x3c, 0x3d, 0x3e, 0x3f, 0x40, 0x41,
        0x42, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x4b, 0x4c, 0x4d, 0x50, 0x51, 0x52,
        0x53, 0x54, 0x55, 0x57, 0x58, 0x59, 0x5a, 0x5b, 0x5c, 0x5f, 0x60, 0x61, 0x62, 0x63, 0x64,
        0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x6b, 0x6c, 0x6d, 0x6e, 0x6f,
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
    assert_eq!(
        C2sOpcode::try_from(0x00),
        Err(ProtocolError::UnknownC2sOpcode(0x00))
    );
    assert_eq!(C2sOpcode::try_from(0x20), Ok(C2sOpcode::SyncTime));
    assert_eq!(
        C2sOpcode::try_from(0x21),
        Err(ProtocolError::UnknownC2sOpcode(0x21))
    );
    assert_eq!(C2sOpcode::try_from(0x22), Ok(C2sOpcode::SyncEnd));
    assert_eq!(C2sOpcode::try_from(0x2f), Ok(C2sOpcode::Unverified0x2f));
    assert_eq!(C2sOpcode::try_from(0x4e), Ok(C2sOpcode::Unverified0x4e));
    assert_eq!(C2sOpcode::try_from(0x4f), Ok(C2sOpcode::PingEcho));
    assert_eq!(C2sOpcode::PingEcho.name(), "C2S_PingEcho");
    assert_eq!(C2sOpcode::try_from(0x56), Ok(C2sOpcode::Unverified0x56));
    assert_eq!(C2sOpcode::try_from(0x5d), Ok(C2sOpcode::Unverified0x5d));
    assert_eq!(C2sOpcode::try_from(0x5e), Ok(C2sOpcode::Unverified0x5e));
    assert_eq!(C2sOpcode::try_from(0x70), Ok(C2sOpcode::Unverified0x70));
    assert_eq!(C2sOpcode::try_from(0x72), Ok(C2sOpcode::FriendRelation));
    assert_eq!(C2sOpcode::FriendRelation.name(), "C2S_FriendRelation");
    assert_eq!(C2sOpcode::try_from(0x73), Ok(C2sOpcode::Unverified0x73));
    assert_eq!(
        C2sOpcode::try_from(0xff),
        Err(ProtocolError::UnknownC2sOpcode(0xff))
    );

    assert_eq!(
        S2cOpcode::try_from(0x00),
        Err(ProtocolError::UnknownS2cOpcode(0x00))
    );
    assert_eq!(
        S2cOpcode::try_from(0xff),
        Err(ProtocolError::UnknownS2cOpcode(0xff))
    );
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
    // C2S_Notify = 0x26, fixed 6 bytes
    let valid_packet = vec![0x26u8; 6];
    assert_eq!(validate_c2s_frame(&valid_packet), Ok(6));
    assert_eq!(inspect_c2s_frame_len(&valid_packet), Ok(6));

    // Too short
    let short_packet = vec![0x26u8; 5];
    assert_eq!(
        validate_c2s_frame(&short_packet),
        Err(ProtocolError::UnexpectedEof {
            expected: 6,
            actual: 5
        })
    );

    // Too long
    let long_packet = vec![0x26u8; 7];
    assert_eq!(
        validate_c2s_frame(&long_packet),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x26,
            expected: 6,
            actual: 7
        })
    );
    // inspect_c2s_frame_len returns expected size even if buffer has more bytes
    assert_eq!(inspect_c2s_frame_len(&long_packet), Ok(6));
}

#[test]
fn test_variable_c2s_npc_command_sync_validation() {
    // C2S_NpcCommandSync = 0x23: g_nProtocolSize = -1, wLength at +0x01.
    let mut full = vec![0u8; 26];
    full[0] = 0x23;
    full[1..3].copy_from_slice(&25u16.to_le_bytes());
    assert_eq!(validate_c2s_frame(&full), Ok(26));
    assert_eq!(inspect_c2s_frame_len(&full), Ok(26));

    // 18-byte dạng ngắn (header 6 + 3 i32), wLength = 17
    let mut short = vec![0u8; 18];
    short[0] = 0x23;
    short[1..3].copy_from_slice(&17u16.to_le_bytes());
    assert_eq!(validate_c2s_frame(&short), Ok(18));

    // wLength lệch so với buffer thực tế
    let mut bad = vec![0u8; 26];
    bad[0] = 0x23;
    bad[1..3].copy_from_slice(&24u16.to_le_bytes());
    assert_eq!(
        validate_c2s_frame(&bad),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x23,
            expected: 25,
            actual: 26
        })
    );
}

#[test]
fn test_fixed_size_s2c_validation() {
    // S2C_SyncTime = 0x20 (9B), S2C_SyncEnd = 0x21 (1B)
    assert_eq!(validate_s2c_frame(&[0x20u8; 9]), Ok(9));
    assert_eq!(validate_s2c_frame(&[0x21u8; 1]), Ok(1));

    // S2C_SyncWorld = 0x22, fixed 14 bytes
    let valid_packet = vec![0x22u8; 14];
    assert_eq!(validate_s2c_frame(&valid_packet), Ok(14));

    // S2C_PlayerNormalSync = 0x23, fixed 273 bytes
    let valid_normal = vec![0x23u8; 273];
    assert_eq!(validate_s2c_frame(&valid_normal), Ok(273));

    // S2C entity fixed-length opcodes verified against z_unpacked.exe (VA 0x008F758C)
    assert_eq!(validate_s2c_frame(&[0x25u8; 17]), Ok(17));
    assert_eq!(validate_s2c_frame(&[0x27u8; 23]), Ok(23));
    assert_eq!(validate_s2c_frame(&[0x29u8; 9]), Ok(9));
    assert_eq!(validate_s2c_frame(&[0x2au8; 9]), Ok(9));
    assert_eq!(validate_s2c_frame(&[0x40u8; 25]), Ok(25));
    assert_eq!(validate_s2c_frame(&[0x6du8; 9]), Ok(9));
    assert_eq!(validate_s2c_frame(&[0x7eu8; 21]), Ok(21));
    // TASK-11-04-01: custom-camp packets (size table 0x008F77AC/0x008F77B0)
    assert_eq!(validate_s2c_frame(&[0x88u8; 13]), Ok(13));
    assert_eq!(validate_s2c_frame(&[0x89u8; 9]), Ok(9));
    // TASK-11-04-02: corrected fixed sizes (z_unpacked.exe 0x008F774C/54/58).
    assert_eq!(validate_s2c_frame(&[0x70u8; 13]), Ok(13));
    assert_eq!(validate_s2c_frame(&[0x72u8; 9]), Ok(9));
    assert_eq!(validate_s2c_frame(&[0x73u8; 9]), Ok(9));

    // 0xe6 is outside the valid S2C range (0x20..=0xac) and must be rejected.
    assert!(S2cOpcode::try_from(0xe6).is_err());
    assert!(s2c_spec_for_opcode(0xe6).is_none());
    assert_eq!(
        validate_s2c_frame(&[0xe6u8; 5]),
        Err(ProtocolError::UnknownS2cOpcode(0xe6))
    );
}

#[test]
fn test_variable_u16_validation_formula() {
    // Kingsoft binary logic at VA 0x0067b834:
    // opcode at offset 0
    // wLength (u16 LE) at offset 1..=2
    // expected_total_len = wLength + 1
    // Total buffer size must match expected_total_len!

    // Test C2S_Unverified0x4e (0x4e, VariableU16AtOffset1 { min_size: 3, max_size: 65535 })
    // Note: C2S_SetMoodPhrase (0x46) was fixed to VariableU32AtOffset1 { min_size: 6, max_size: 37 }
    // per z_unpacked.exe 0x0050b650 / SO2GameSvrD 0x0066a186.
    // Suppose payload total_len = 50. Then wLength = 49 (0x0031).
    let mut packet = vec![0u8; 50];
    packet[0] = 0x4e;
    let w_len: u16 = 49;
    packet[1..3].copy_from_slice(&w_len.to_le_bytes());

    assert_eq!(validate_c2s_frame(&packet), Ok(50));
    assert_eq!(inspect_c2s_frame_len(&packet), Ok(50));

    // Header incomplete (< 3 bytes)
    assert_eq!(
        validate_c2s_frame(&[0x4e, 0x10]),
        Err(ProtocolError::UnexpectedEof {
            expected: 3,
            actual: 2
        })
    );

    // Mismatched total len
    let mut bad_packet = vec![0u8; 40];
    bad_packet[0] = 0x4e;
    let w_len_large: u16 = 80;
    bad_packet[1..3].copy_from_slice(&w_len_large.to_le_bytes());
    // total_len = 81, actual = 40
    assert_eq!(
        validate_c2s_frame(&bad_packet),
        Err(ProtocolError::UnexpectedEof {
            expected: 81,
            actual: 40
        })
    );

    // Verify C2S_GamePlugAnti (0x49, exact 8-byte VariableU16AtOffset1 with wLength = 7)
    assert_eq!(
        C2sOpcode::GamePlugAnti.length_spec(),
        PacketLengthSpec::VariableU16AtOffset1 {
            min_size: 8,
            max_size: 8,
        }
    );
    assert_eq!(validate_c2s_frame(&[0x49, 7, 0, 0, 0, 0, 1, 0]), Ok(8));
    assert_eq!(
        validate_c2s_frame(&[0x49, 6, 0, 0, 0, 0, 0]),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x49,
            expected: 8,
            actual: 7,
        })
    );
    assert_eq!(
        validate_c2s_frame(&[0x49, 8, 0, 0, 0, 0, 0, 0, 0]),
        Err(ProtocolError::PacketTooLarge { actual: 9, max: 8 })
    );

    // Verify C2S_SetMoodPhrase (0x46, VariableU32AtOffset1 { min_size: 6, max_size: 37 })
    assert_eq!(
        C2sOpcode::SetMoodPhrase.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 6,
            max_size: 37,
        }
    );
    let mut mood_pkt = vec![0u8; 10];
    mood_pkt[0] = 0x46;
    mood_pkt[1..5].copy_from_slice(&9u32.to_le_bytes());
    assert_eq!(validate_c2s_frame(&mood_pkt), Ok(10));
    assert_eq!(inspect_c2s_frame_len(&mood_pkt), Ok(10));
}

#[test]
fn test_variable_s2c_item_sync() {
    // S2C_ItemSync = 0x31 (min 97, variable u32 length at +0x01..+0x05)
    // wLength = 119 -> total_len = 120
    let mut packet = vec![0u8; 120];
    packet[0] = 0x31;
    let w_len: u32 = 119;
    packet[1..5].copy_from_slice(&w_len.to_le_bytes());

    assert_eq!(validate_s2c_frame(&packet), Ok(120));
    assert_eq!(inspect_s2c_frame_len(&packet), Ok(120));

    // Too small for min_size (97)
    let mut tiny_packet = vec![0u8; 50];
    tiny_packet[0] = 0x31;
    let w_len_tiny: u32 = 49; // total_len = 50 < min 97
    tiny_packet[1..5].copy_from_slice(&w_len_tiny.to_le_bytes());

    assert_eq!(
        validate_s2c_frame(&tiny_packet),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x31,
            expected: 97,
            actual: 50
        })
    );

    // Non-zero upper length byte at +0x03 must be read as u32 (0x0001_0077 + 1 > max 512)
    let mut non_zero_upper = packet.clone();
    non_zero_upper[3] = 0x01;
    assert_eq!(
        validate_s2c_frame(&non_zero_upper),
        Err(ProtocolError::PacketTooLarge {
            actual: 0x0001_0077 + 1,
            max: 512,
        })
    );
}

#[test]
fn test_opcode_specs() {
    assert_eq!(
        C2sOpcode::NpcCommandSync.length_spec(),
        PacketLengthSpec::VariableU16AtOffset1 {
            min_size: 18,
            max_size: 26
        }
    );
    assert_eq!(
        C2sOpcode::NpcImmedCommandSync.length_spec(),
        PacketLengthSpec::Fixed(18)
    );
    assert_eq!(
        C2sOpcode::PlayerMoveItem.length_spec(),
        PacketLengthSpec::Fixed(7)
    );
    assert_eq!(
        C2sOpcode::PlayerAddProperty.length_spec(),
        PacketLengthSpec::Fixed(11)
    );
    assert_eq!(C2sOpcode::Team.length_spec(), PacketLengthSpec::Fixed(10));
    assert_eq!(
        C2sOpcode::Pk.length_spec(),
        PacketLengthSpec::VariableU16AtOffset1 {
            min_size: 7,
            max_size: 14
        }
    );
    assert_eq!(
        C2sOpcode::SetQuickBar.length_spec(),
        PacketLengthSpec::Fixed(9)
    );
    assert_eq!(C2sOpcode::Notify.length_spec(), PacketLengthSpec::Fixed(6));
    assert_eq!(
        C2sOpcode::NotifyBig.length_spec(),
        PacketLengthSpec::Fixed(10)
    );
    assert_eq!(
        C2sOpcode::PlayerSelectResult.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 18,
            max_size: 4096
        }
    );

    assert_eq!(
        C2sOpcode::SyncTime.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(C2sOpcode::SyncTime.name(), "C2S_SyncTime");
    assert_eq!(C2sOpcode::SyncEnd.length_spec(), PacketLengthSpec::Fixed(1));
    assert_eq!(C2sOpcode::SyncEnd.name(), "C2S_SyncEnd");

    assert_eq!(
        S2cOpcode::SyncTime.length_spec(),
        PacketLengthSpec::Fixed(9)
    );
    assert_eq!(S2cOpcode::SyncEnd.length_spec(), PacketLengthSpec::Fixed(1));
    assert_eq!(S2cOpcode::SyncEnd.name(), "S2C_SyncEnd");
    assert_eq!(
        S2cOpcode::SyncWorld.length_spec(),
        PacketLengthSpec::Fixed(14)
    );
    assert_eq!(
        S2cOpcode::PlayerNormalSync.length_spec(),
        PacketLengthSpec::Fixed(273)
    );
    assert_eq!(
        S2cOpcode::NpcNormalSync.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 300,
            max_size: 2048
        }
    );
    assert_eq!(
        S2cOpcode::NpcPosMinSync.length_spec(),
        PacketLengthSpec::Fixed(17)
    );
    assert_eq!(
        S2cOpcode::NpcSecondarySync.length_spec(),
        PacketLengthSpec::Fixed(23)
    );
    assert_eq!(
        S2cOpcode::PlayerShowChat.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 14,
            max_size: 2048
        }
    );
    assert_eq!(
        S2cOpcode::NpcRemoveSync.length_spec(),
        PacketLengthSpec::Fixed(9)
    );
    assert_eq!(
        S2cOpcode::NpcDeathSync.length_spec(),
        PacketLengthSpec::Fixed(9)
    );
    assert_eq!(
        S2cOpcode::ItemSync.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 97,
            max_size: 512
        }
    );
    assert_eq!(
        S2cOpcode::TeamSync.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 6,
            max_size: 1024
        }
    );
    assert_eq!(
        S2cOpcode::SystemMessageId.length_spec(),
        PacketLengthSpec::Fixed(3)
    );
    assert_eq!(
        S2cOpcode::IdentifyItemSync.length_spec(),
        PacketLengthSpec::Fixed(21)
    );
    assert_eq!(
        S2cOpcode::BoxOperationSync.length_spec(),
        PacketLengthSpec::Fixed(10)
    );
    assert_eq!(
        S2cOpcode::TradeStartSync.length_spec(),
        PacketLengthSpec::Fixed(6)
    );
    assert_eq!(
        S2cOpcode::TradeApplySync.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(
        S2cOpcode::TradeStateSync.length_spec(),
        PacketLengthSpec::Fixed(2)
    );
    assert_eq!(
        S2cOpcode::TradeMoneySync.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(
        S2cOpcode::ExchangeMoneySync.length_spec(),
        PacketLengthSpec::Fixed(7)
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
    assert_eq!(
        S2cOpcode::NotifyBig.length_spec(),
        PacketLengthSpec::Fixed(25)
    );
    assert_eq!(
        S2cOpcode::ItemCountSync.length_spec(),
        PacketLengthSpec::Fixed(7)
    );
    assert_eq!(
        S2cOpcode::ItemDurabilitySync.length_spec(),
        PacketLengthSpec::Fixed(9)
    );
    assert_eq!(
        S2cOpcode::NpcCommandSync.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 23,
            max_size: 31
        }
    );
    assert_eq!(
        S2cOpcode::NpcSyncWithoutPos.length_spec(),
        PacketLengthSpec::Fixed(25)
    );
    assert_eq!(
        S2cOpcode::NpcMinSync.length_spec(),
        PacketLengthSpec::Fixed(9)
    );
    assert_eq!(
        S2cOpcode::NpcMedSync.length_spec(),
        PacketLengthSpec::Fixed(21)
    );
    assert_eq!(
        S2cOpcode::CustomCampPairSync.length_spec(),
        PacketLengthSpec::Fixed(13)
    );
    assert_eq!(
        S2cOpcode::NpcCustomCampSync.length_spec(),
        PacketLengthSpec::Fixed(9)
    );
    // TASK-11-04-02: corrected 0x70..=0x74 specs (z_unpacked.exe 0x008F774C..0x008F775C).
    assert_eq!(
        S2cOpcode::AttributeSetSync.length_spec(),
        PacketLengthSpec::Fixed(13)
    );
    assert_eq!(
        S2cOpcode::IbShopPageSync.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 9,
            max_size: 4096
        }
    );
    assert_eq!(
        S2cOpcode::Unverified0x72.length_spec(),
        PacketLengthSpec::Fixed(9)
    );
    assert_eq!(
        S2cOpcode::Unverified0x73.length_spec(),
        PacketLengthSpec::Fixed(9)
    );
    assert_eq!(
        S2cOpcode::IbShopSortListSync.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 6,
            max_size: 4096
        }
    );
    assert!(S2cOpcode::try_from(0xe6).is_err());
    assert!(s2c_spec_for_opcode(0xe6).is_none());
    assert_eq!(C2sOpcode::CleanEnhance2Room as u8, 0x31);
    assert_eq!(
        C2sOpcode::CleanEnhance2Room.length_spec(),
        PacketLengthSpec::Fixed(4)
    );
}

/// Các giá trị lấy trực tiếp từ `g_nProtocolSize` của SO2GameSvrD đang chạy
/// (`data_sha256 = 8c1fa440845e02ca312c8fc49a5f71773c287546c907f4bd676b0cd67479492f`).
#[test]
fn test_runtime_g_nprotocolsize_fixed_values() {
    assert_eq!(
        C2sOpcode::ItemBeset.length_spec(),
        PacketLengthSpec::Fixed(17)
    );
    assert_eq!(
        C2sOpcode::IdentifyItem.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(
        C2sOpcode::ItemCompose.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(
        C2sOpcode::ItemEnhance2.length_spec(),
        PacketLengthSpec::Fixed(2)
    );
    assert_eq!(
        C2sOpcode::ViewEquip.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(
        C2sOpcode::ExchangeMoney.length_spec(),
        PacketLengthSpec::Fixed(7)
    );
    assert_eq!(
        C2sOpcode::BoxOperation.length_spec(),
        PacketLengthSpec::Fixed(130)
    );
    assert_eq!(
        C2sOpcode::InteractiveClean.length_spec(),
        PacketLengthSpec::Fixed(1)
    );
    assert_eq!(
        C2sOpcode::SeparateItem.length_spec(),
        PacketLengthSpec::Fixed(6)
    );
    assert_eq!(
        C2sOpcode::StallSetSellAdv.length_spec(),
        PacketLengthSpec::Fixed(33)
    );
    assert_eq!(
        C2sOpcode::StallMarkPrice.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 17,
            max_size: 65,
        }
    );
    assert_eq!(
        C2sOpcode::StallSetSellState.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(
        C2sOpcode::StallViewStall.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(
        C2sOpcode::StallBuy.length_spec(),
        PacketLengthSpec::Fixed(13)
    );
    assert_eq!(
        C2sOpcode::RandomTaskCallBack.length_spec(),
        PacketLengthSpec::Fixed(9)
    );
    assert_eq!(
        C2sOpcode::CommonInputNumber.length_spec(),
        PacketLengthSpec::Fixed(9)
    );
    assert_eq!(
        C2sOpcode::LingShiCompose.length_spec(),
        PacketLengthSpec::Fixed(41)
    );
    assert_eq!(
        C2sOpcode::CatchLifeSkill.length_spec(),
        PacketLengthSpec::Fixed(9)
    );
    assert_eq!(
        C2sOpcode::RollAItem.length_spec(),
        PacketLengthSpec::Fixed(10)
    );
    assert_eq!(
        C2sOpcode::ItemLockOp.length_spec(),
        PacketLengthSpec::Fixed(130)
    );
    assert_eq!(
        C2sOpcode::BaGuaSuit.length_spec(),
        PacketLengthSpec::Fixed(66)
    );
    assert_eq!(
        C2sOpcode::SwordCollectorUpgrade.length_spec(),
        PacketLengthSpec::Fixed(1)
    );
    assert_eq!(
        C2sOpcode::SwordCollectorClean.length_spec(),
        PacketLengthSpec::Fixed(1)
    );
    assert_eq!(
        C2sOpcode::GestConventionOperation.length_spec(),
        PacketLengthSpec::Fixed(6)
    );
    assert_eq!(
        C2sOpcode::GestConventionRankOp.length_spec(),
        PacketLengthSpec::Fixed(10)
    );
    assert_eq!(
        C2sOpcode::QueryPlayerPos.length_spec(),
        PacketLengthSpec::Fixed(33)
    );
    assert_eq!(
        C2sOpcode::GetNewbieGift.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(
        C2sOpcode::ComposeSilingMountBegin.length_spec(),
        PacketLengthSpec::Fixed(1)
    );
    assert_eq!(
        C2sOpcode::ComposeSilingMountCancel.length_spec(),
        PacketLengthSpec::Fixed(1)
    );
    assert_eq!(
        C2sOpcode::OnNotifyString.length_spec(),
        PacketLengthSpec::Fixed(38)
    );
    assert_eq!(
        C2sOpcode::CollectionOper.length_spec(),
        PacketLengthSpec::Fixed(40)
    );
    assert_eq!(
        C2sOpcode::IdentifyLeftPearl.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(
        C2sOpcode::QuenchLeftPearl.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(
        C2sOpcode::ActCdkGetAward.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(
        C2sOpcode::ActiveCode.length_spec(),
        PacketLengthSpec::Fixed(33)
    );
    // TASK-11-04-01: S2C custom-camp fixed sizes (z_unpacked.exe 0x008F77AC/0x008F77B0).
    assert_eq!(
        S2cOpcode::CustomCampPairSync.length_spec(),
        PacketLengthSpec::Fixed(13)
    );
    assert_eq!(
        S2cOpcode::NpcCustomCampSync.length_spec(),
        PacketLengthSpec::Fixed(9)
    );

    // z_unpacked.exe 0x0050c0a0..0x0050c254: u32 wLength at +0x01, sub 0x00..=0x0e span 6..=134 B.
    assert_eq!(
        C2sOpcode::MasterPrentice.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 6,
            max_size: 134,
        }
    );
    assert_eq!(
        S2cOpcode::FriendRelationSync.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 6,
            max_size: 65536,
        }
    );
    assert_eq!(
        S2cOpcode::MasterPrenticeSync.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 6,
            max_size: 65536,
        }
    );

    let var_u32 = PacketLengthSpec::VariableU32AtOffset1 {
        min_size: 6,
        max_size: 65536,
    };
    assert_eq!(C2sOpcode::SyncRequire.length_spec(), var_u32);
    assert_eq!(C2sOpcode::AgentRequire.length_spec(), var_u32);
    assert_eq!(C2sOpcode::FightTeamNotify.length_spec(), var_u32);
    assert_eq!(C2sOpcode::WantedBossHandler.length_spec(), var_u32);
    assert_eq!(C2sOpcode::FriendRelation.length_spec(), var_u32);
    assert_eq!(
        C2sOpcode::MailOperation.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 6,
            max_size: 4096,
        }
    );
    assert_eq!(
        C2sOpcode::DisassembleLeftPearl.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 10,
            max_size: 4096,
        }
    );
}

#[test]
fn test_c2s_missing_opcodes_use_runtime_table() {
    // 0x20 = 5, 0x21 = 97, 0x22 = 1
    assert_eq!(validate_c2s_frame(&[0x20; 5]), Ok(5));
    assert_eq!(
        validate_c2s_frame(&[0x20; 4]),
        Err(ProtocolError::UnexpectedEof {
            expected: 5,
            actual: 4
        })
    );
    assert_eq!(validate_c2s_frame(&[0x21; 97]), Ok(97));
    assert_eq!(validate_c2s_frame(&[0x22]), Ok(1));

    // Các opcode fixed chưa có enum
    assert_eq!(validate_c2s_frame(&[0x4F; 9]), Ok(9));
    assert_eq!(validate_c2s_frame(&[0x5D]), Ok(1));
    assert_eq!(validate_c2s_frame(&[0x5E; 33]), Ok(33));

    // 0x2F = -1: wLength = 9 -> tổng 10 byte
    let mut p = vec![0u8; 10];
    p[0] = 0x2F;
    p[1..3].copy_from_slice(&9u16.to_le_bytes());
    assert_eq!(validate_c2s_frame(&p), Ok(10));
    assert_eq!(inspect_c2s_frame_len(&p), Ok(10));

    // 0x70..0x73 = -1
    let mut q = vec![0u8; 5];
    q[0] = 0x70;
    q[1..3].copy_from_slice(&4u16.to_le_bytes());
    assert_eq!(validate_c2s_frame(&q), Ok(5));

    // Ngoài bảng 0x20..=0x73 vẫn bị từ chối
    assert_eq!(
        validate_c2s_frame(&[0x99]),
        Err(ProtocolError::UnknownC2sOpcode(0x99))
    );
}

#[test]
fn test_runtime_table_matches_known_specs() {
    for opcode in 0x23u8..=0x6F {
        let Ok(op) = C2sOpcode::try_from(opcode) else {
            continue;
        };
        let table = G_N_PROTOCOL_SIZE[(opcode - 0x1F) as usize];
        match op.length_spec() {
            PacketLengthSpec::Fixed(n) => {
                assert_eq!(table, n as i32, "opcode {opcode:#04x}: table != Fixed")
            }
            PacketLengthSpec::VariableU16AtOffset1 { .. }
            | PacketLengthSpec::VariableU32AtOffset1 { .. } => {
                assert_eq!(table, -1, "opcode {opcode:#04x}: table != -1")
            }
            other => panic!("opcode {opcode:#04x}: unexpected spec {other:?}"),
        }
    }
}

#[test]
fn object_missile_frames_are_tracked_not_misdecoded() {
    assert_eq!(S2cOpcode::MissileSync.name(), "S2C_MissileSync");
    assert_eq!(S2cOpcode::ObjAddSync.name(), "S2C_ObjAddSync");
    assert_eq!(S2cOpcode::ObjSyncState.name(), "S2C_ObjSyncState");
    assert_eq!(S2cOpcode::ObjSyncData.name(), "S2C_ObjSyncData");
    assert_eq!(S2cOpcode::ObjRemove.name(), "S2C_ObjRemove");

    assert_eq!(
        S2cOpcode::MissileSync.length_spec(),
        PacketLengthSpec::Fixed(21)
    );
    assert_eq!(
        S2cOpcode::ObjAddSync.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 33,
            max_size: 2048
        }
    );
    assert_eq!(
        S2cOpcode::ObjSyncState.length_spec(),
        PacketLengthSpec::Fixed(6)
    );
    assert_eq!(
        S2cOpcode::ObjSyncData.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 33,
            max_size: 2048
        }
    );
    assert_eq!(
        S2cOpcode::ObjRemove.length_spec(),
        PacketLengthSpec::Fixed(6)
    );

    // Old legacy wrong sizes must be rejected by framing validation
    assert_eq!(
        validate_s2c_frame(&[0x2d; 10]),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x2d,
            expected: 6,
            actual: 10,
        })
    );
    let mut too_short_obj_add = vec![0x2cu8; 6];
    too_short_obj_add[1..5].copy_from_slice(&5u32.to_le_bytes()); // total_len = 6 < min_size 33
    assert_eq!(
        validate_s2c_frame(&too_short_obj_add),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x2c,
            expected: 33,
            actual: 6,
        })
    );

    let mut dispatcher = ProtocolDispatcher::new();

    // 0x2b MissileSync (21B) -> decoded as ServerPacket::MissileSync
    let mut missile = vec![0u8; 21];
    missile[0] = 0x2b;
    missile[1] = 1; // MissileSyncPhase::Fly
    assert!(matches!(
        dispatcher.decode_s2c(&missile).unwrap(),
        ServerPacket::MissileSync(_)
    ));

    // 0x2c ObjAddSync (40B variable, u32 w_len = 39 at +0x01) -> ObjAddSync
    let mut obj_add = vec![0x2cu8; 40];
    obj_add[1..5].copy_from_slice(&39u32.to_le_bytes());
    assert!(matches!(
        dispatcher.decode_s2c(&obj_add).unwrap(),
        ServerPacket::ObjAddSync(_)
    ));

    // 0x2d ObjSyncState (6B) -> ObjSyncState
    let obj_state = vec![0x2du8; 6];
    assert!(matches!(
        dispatcher.decode_s2c(&obj_state).unwrap(),
        ServerPacket::ObjSyncState(_)
    ));

    // 0x2e ObjSyncData (40B variable, u32 w_len = 39 at +0x01) -> ObjSyncData
    let mut obj_data = vec![0x2eu8; 40];
    obj_data[1..5].copy_from_slice(&39u32.to_le_bytes());
    assert!(matches!(
        dispatcher.decode_s2c(&obj_data).unwrap(),
        ServerPacket::ObjSyncData(_)
    ));

    // 0x2f ObjRemove (6B) -> ObjRemove
    let obj_remove = vec![0x2fu8; 6];
    assert!(matches!(
        dispatcher.decode_s2c(&obj_remove).unwrap(),
        ServerPacket::ObjRemove(_)
    ));

    assert_eq!(dispatcher.stats().unknown_s2c_opcodes, 0);
    assert_eq!(dispatcher.stats().error_count, 0);
}

#[test]
fn test_s2c_unverified_0x70_0x74_corrections() {
    // TASK-11-04-02: 0x70..=0x74 map to neutral variants (z_unpacked.exe 0x008F774C..0x008F775C).
    assert_eq!(S2cOpcode::try_from(0x70), Ok(S2cOpcode::AttributeSetSync));
    assert_eq!(S2cOpcode::try_from(0x71), Ok(S2cOpcode::IbShopPageSync));
    assert_eq!(S2cOpcode::try_from(0x72), Ok(S2cOpcode::Unverified0x72));
    assert_eq!(S2cOpcode::try_from(0x73), Ok(S2cOpcode::Unverified0x73));
    assert_eq!(S2cOpcode::try_from(0x74), Ok(S2cOpcode::IbShopSortListSync));
    assert_eq!(S2cOpcode::AttributeSetSync.name(), "S2C_AttributeSetSync");
    assert_eq!(S2cOpcode::IbShopPageSync.name(), "S2C_IbShopPageSync");
    assert_eq!(S2cOpcode::Unverified0x72.name(), "S2C_Unverified0x72");
    assert_eq!(S2cOpcode::Unverified0x73.name(), "S2C_Unverified0x73");
    assert_eq!(
        S2cOpcode::IbShopSortListSync.name(),
        "S2C_IbShopSortListSync"
    );

    // Fixed sizes from the size table.
    assert_eq!(validate_s2c_frame(&[0x70u8; 13]), Ok(13));
    assert_eq!(validate_s2c_frame(&[0x72u8; 9]), Ok(9));
    assert_eq!(validate_s2c_frame(&[0x73u8; 9]), Ok(9));
    // A 9-byte 0x70 frame is rejected (expected 13).
    assert_eq!(
        validate_s2c_frame(&[0x70u8; 9]),
        Err(ProtocolError::UnexpectedEof {
            expected: 13,
            actual: 9
        })
    );

    // Variable 0x71: total_len = u32 at +0x01 + 1; min 9 covers +0x07/+0x08 reads.
    let mut p71 = vec![0u8; 9];
    p71[0] = 0x71;
    p71[1..5].copy_from_slice(&8u32.to_le_bytes());
    assert_eq!(validate_s2c_frame(&p71), Ok(9));
    assert_eq!(inspect_s2c_frame_len(&p71), Ok(9));
    // wLength 7 -> total 8 < min 9 is rejected.
    let mut short71 = vec![0u8; 8];
    short71[0] = 0x71;
    short71[1..5].copy_from_slice(&7u32.to_le_bytes());
    assert_eq!(
        validate_s2c_frame(&short71),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x71,
            expected: 9,
            actual: 8,
        })
    );

    // Variable 0x74: min 6 covers the +0x05 read.
    let mut p74 = vec![0u8; 6];
    p74[0] = 0x74;
    p74[1..5].copy_from_slice(&5u32.to_le_bytes());
    assert_eq!(validate_s2c_frame(&p74), Ok(6));
    let mut short74 = vec![0u8; 5];
    short74[0] = 0x74;
    short74[1..5].copy_from_slice(&4u32.to_le_bytes());
    assert_eq!(
        validate_s2c_frame(&short74),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x74,
            expected: 6,
            actual: 5,
        })
    );
}

#[test]
fn test_s2c_custom_camp_opcodes_0x88_0x89() {
    // TASK-11-04-01: 0x88/0x89 map to the new variants (z_unpacked.exe slots +0x220/+0x224).
    assert_eq!(S2cOpcode::try_from(0x88), Ok(S2cOpcode::CustomCampPairSync));
    assert_eq!(S2cOpcode::try_from(0x89), Ok(S2cOpcode::NpcCustomCampSync));
    assert_eq!(u8::from(S2cOpcode::CustomCampPairSync), 0x88);
    assert_eq!(u8::from(S2cOpcode::NpcCustomCampSync), 0x89);
    assert_eq!(
        S2cOpcode::CustomCampPairSync.name(),
        "S2C_CustomCampPairSync"
    );
    assert_eq!(S2cOpcode::NpcCustomCampSync.name(), "S2C_NpcCustomCampSync");
    assert_eq!(
        S2cOpcode::CustomCampPairSync.length_spec(),
        PacketLengthSpec::Fixed(13)
    );
    assert_eq!(
        S2cOpcode::NpcCustomCampSync.length_spec(),
        PacketLengthSpec::Fixed(9)
    );
}

#[test]
fn test_s2c_npc_tag_value_0x34_and_tong_0x65_specs() {
    // TASK-11-04-03: 0x34 (variable min 9) and 0x65 (fixed 78) replace the old 0x34/0x65 stubs.
    assert_eq!(S2cOpcode::try_from(0x34), Ok(S2cOpcode::NpcTagValueSync));
    assert_eq!(S2cOpcode::try_from(0x65), Ok(S2cOpcode::NpcTongSync));
    assert_eq!(u8::from(S2cOpcode::NpcTagValueSync), 0x34);
    assert_eq!(u8::from(S2cOpcode::NpcTongSync), 0x65);
    assert_eq!(S2cOpcode::NpcTagValueSync.name(), "S2C_NpcTagValueSync");
    assert_eq!(S2cOpcode::NpcTongSync.name(), "S2C_NpcTongSync");
    assert_eq!(
        S2cOpcode::NpcTagValueSync.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 9,
            max_size: 4096,
        }
    );
    assert_eq!(
        S2cOpcode::NpcTongSync.length_spec(),
        PacketLengthSpec::Fixed(78)
    );

    // Valid 9B (0 pairs, wLength = 8) and 17B (2 pairs, wLength = 16) 0x34 frames.
    let mut f34_9 = vec![0u8; 9];
    f34_9[0] = 0x34;
    f34_9[1..5].copy_from_slice(&8u32.to_le_bytes());
    assert_eq!(validate_s2c_frame(&f34_9), Ok(9));
    assert_eq!(inspect_s2c_frame_len(&f34_9), Ok(9));

    let mut f34_17 = vec![0u8; 17];
    f34_17[0] = 0x34;
    f34_17[1..5].copy_from_slice(&16u32.to_le_bytes());
    assert_eq!(validate_s2c_frame(&f34_17), Ok(17));
    assert_eq!(inspect_s2c_frame_len(&f34_17), Ok(17));

    // Old 6B 0x34 frame (wLength = 5) is rejected (min_size is 9).
    let mut old_f34 = vec![0u8; 6];
    old_f34[0] = 0x34;
    old_f34[1..5].copy_from_slice(&5u32.to_le_bytes());
    assert_eq!(
        validate_s2c_frame(&old_f34),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x34,
            expected: 9,
            actual: 6,
        })
    );

    // Valid 78B 0x65 frame; old 18B 0x65 frame is rejected.
    assert_eq!(validate_s2c_frame(&[0x65u8; 78]), Ok(78));
    assert_eq!(inspect_s2c_frame_len(&[0x65u8; 78]), Ok(78));
    assert_eq!(
        validate_s2c_frame(&[0x65u8; 18]),
        Err(ProtocolError::UnexpectedEof {
            expected: 78,
            actual: 18,
        })
    );
}

#[test]
fn test_s2c_player_pk_sync_0x3a_spec() {
    // TASK-11-04-04: 0x3a S2C_PlayerPkSync (variable u32 at +0x01, min 6, max 1024).
    assert_eq!(S2cOpcode::try_from(0x3a), Ok(S2cOpcode::PlayerPkSync));
    assert_eq!(u8::from(S2cOpcode::PlayerPkSync), 0x3a);
    assert_eq!(S2cOpcode::PlayerPkSync.name(), "S2C_PlayerPkSync");
    assert_eq!(
        S2cOpcode::PlayerPkSync.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 6,
            max_size: 1024,
        }
    );

    // Valid 7B (subtype 1, wLength = 6) and 11B (subtype 4, wLength = 10) frames.
    let mut f3a_7 = vec![0u8; 7];
    f3a_7[0] = 0x3a;
    f3a_7[1..5].copy_from_slice(&6u32.to_le_bytes());
    f3a_7[5] = 1;
    assert_eq!(validate_s2c_frame(&f3a_7), Ok(7));
    assert_eq!(inspect_s2c_frame_len(&f3a_7), Ok(7));

    let mut f3a_11 = vec![0u8; 11];
    f3a_11[0] = 0x3a;
    f3a_11[1..5].copy_from_slice(&10u32.to_le_bytes());
    f3a_11[5] = 4;
    assert_eq!(validate_s2c_frame(&f3a_11), Ok(11));
    assert_eq!(inspect_s2c_frame_len(&f3a_11), Ok(11));

    // Reject 5B frame (wLength = 4 -> total 5 < min_size 6).
    let mut short_f3a = vec![0u8; 5];
    short_f3a[0] = 0x3a;
    short_f3a[1..5].copy_from_slice(&4u32.to_le_bytes());
    assert_eq!(
        validate_s2c_frame(&short_f3a),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x3a,
            expected: 6,
            actual: 5,
        })
    );
}

#[test]
fn test_life_skill_and_book_practice_round_trip() {
    let mut dispatcher = ProtocolDispatcher::new();

    assert_eq!(S2cOpcode::try_from(0x4f), Ok(S2cOpcode::LifeSkillSync));
    assert_eq!(S2cOpcode::LifeSkillSync.name(), "S2C_LifeSkillSync");
    assert_eq!(
        S2cOpcode::LifeSkillSync.length_spec(),
        PacketLengthSpec::Fixed(15)
    );
    assert_eq!(S2cOpcode::try_from(0x69), Ok(S2cOpcode::LifeSkillRecipeAdd));
    assert_eq!(
        S2cOpcode::LifeSkillRecipeAdd.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(
        S2cOpcode::try_from(0x6a),
        Ok(S2cOpcode::LifeSkillRecipeRemove)
    );
    assert_eq!(
        S2cOpcode::LifeSkillRecipeRemove.length_spec(),
        PacketLengthSpec::Fixed(5)
    );

    let s4f = ServerPacket::LifeSkillSync(S2cLifeSkillSync::new(1, 7, 12, 60, 450, 1));
    let raw_4f = dispatcher.encode_s2c(&s4f).expect("encode 0x4f").to_vec();
    assert_eq!(
        raw_4f,
        vec![0x4f, 1, 7, 12, 60, 0xc2, 0x01, 0x00, 0x00, 1, 0, 0, 0, 0, 0]
    );
    assert_eq!(dispatcher.decode_s2c(&raw_4f).expect("decode 0x4f"), s4f);

    let s69 = ServerPacket::LifeSkillRecipeAdd(S2cLifeSkillRecipeAdd::new(0x1234_5678));
    let raw_69 = dispatcher.encode_s2c(&s69).expect("encode 0x69").to_vec();
    assert_eq!(raw_69, vec![0x69, 0x78, 0x56, 0x34, 0x12]);
    assert_eq!(dispatcher.decode_s2c(&raw_69).expect("decode 0x69"), s69);

    let s6a = ServerPacket::LifeSkillRecipeRemove(S2cLifeSkillRecipeRemove::new(0x0000_0401));
    let raw_6a = dispatcher.encode_s2c(&s6a).expect("encode 0x6a").to_vec();
    assert_eq!(raw_6a, vec![0x6a, 0x01, 0x04, 0x00, 0x00]);
    assert_eq!(dispatcher.decode_s2c(&raw_6a).expect("decode 0x6a"), s6a);

    let s32_0a = ServerPacket::LifeSkillLearnSync(S2cLifeSkillLearnSync::new(1, 9));
    let raw_32_0a = dispatcher
        .encode_s2c(&s32_0a)
        .expect("encode 0x32/0x0a")
        .to_vec();
    assert_eq!(raw_32_0a, vec![0x32, 0x0a, 1, 9, 0, 0]);
    assert_eq!(
        dispatcher.decode_s2c(&raw_32_0a).expect("decode 0x32/0x0a"),
        s32_0a
    );

    let s32_0b = ServerPacket::LifeSkillUpdateSync(S2cLifeSkillUpdateSync::new(9, 1, 35));
    let raw_32_0b = dispatcher
        .encode_s2c(&s32_0b)
        .expect("encode 0x32/0x0b")
        .to_vec();
    assert_eq!(raw_32_0b, vec![0x32, 0x0b, 9, 1, 35, 0]);
    assert_eq!(
        dispatcher.decode_s2c(&raw_32_0b).expect("decode 0x32/0x0b"),
        s32_0b
    );

    let s32_0c = ServerPacket::LifeSkillNotifySync(S2cLifeSkillNotifySync::new(2, 513));
    let raw_32_0c = dispatcher
        .encode_s2c(&s32_0c)
        .expect("encode 0x32/0x0c")
        .to_vec();
    assert_eq!(raw_32_0c, vec![0x32, 0x0c, 0, 2, 1, 2]);
    assert_eq!(
        dispatcher.decode_s2c(&raw_32_0c).expect("decode 0x32/0x0c"),
        s32_0c
    );

    let s32_11 = ServerPacket::BookPracticeSync(S2cBookPracticeSync::new(9001));
    let raw_32_11 = dispatcher
        .encode_s2c(&s32_11)
        .expect("encode 0x32/0x11")
        .to_vec();
    assert_eq!(raw_32_11, vec![0x32, 0x11, 0x29, 0x23, 0x00, 0x00]);
    assert_eq!(
        dispatcher.decode_s2c(&raw_32_11).expect("decode 0x32/0x11"),
        s32_11
    );

    let c51 = ClientPacket::CatchLifeSkill(C2sCatchLifeSkill::catch(12));
    let raw_51 = dispatcher.encode_c2s(&c51).expect("encode 0x51").to_vec();
    assert_eq!(raw_51, vec![0x51, 1, 0, 0, 0, 12, 0, 0, 0]);
    assert_eq!(dispatcher.decode_c2s(&raw_51).expect("decode 0x51"), c51);

    let c26_14 = ClientPacket::Notify(C2sNotifyEnvelope::Standard(C2sNotify::book_add_point(
        0x0b, 2, 1,
    )));
    let raw_26_14 = dispatcher
        .encode_c2s(&c26_14)
        .expect("encode 0x26/0x14")
        .to_vec();
    assert_eq!(raw_26_14, vec![0x26, 0x14, 1, 0, 2, 0x0b]);
    assert_eq!(
        dispatcher.decode_c2s(&raw_26_14).expect("decode 0x26/0x14"),
        c26_14
    );
}

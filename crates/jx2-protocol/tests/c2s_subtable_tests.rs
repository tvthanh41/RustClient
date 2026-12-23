use jx2_protocol::{
    C2sMasterPrentice, C2sNotifyBig, C2sNotifyEnvelope, ClientPacket, ProtocolDispatcher,
};

#[test]
fn test_c2s_notify_big_all_7_newly_named_subs_roundtrip() {
    let mut dispatcher = ProtocolDispatcher::new();
    let cases = [
        (
            C2sNotifyBig::notify_sub02(0x0102_0304, 0x0506_0708),
            C2sNotifyBig::SUB_NOTIFY_02,
            0x02u8,
            0x0102_0304u32,
            0x0506_0708u32,
        ),
        (
            C2sNotifyBig::notify_sub04(0x1112_1314, 0x1516_1718),
            C2sNotifyBig::SUB_NOTIFY_04,
            0x04,
            0x1112_1314,
            0x1516_1718,
        ),
        (
            C2sNotifyBig::notify_sub05(0x2122_2324, 0x2526_2728),
            C2sNotifyBig::SUB_NOTIFY_05,
            0x05,
            0x2122_2324,
            0x2526_2728,
        ),
        (
            C2sNotifyBig::daily_reg_award(0x3132_3334, 0x3536_3738),
            C2sNotifyBig::SUB_DAILY_REG_AWARD,
            0x06,
            0x3132_3334,
            0x3536_3738,
        ),
        (
            C2sNotifyBig::common_enhance(0x0d, 0x4546_4748),
            C2sNotifyBig::SUB_COMMON_ENHANCE,
            0x07,
            0x0d,
            0x4546_4748,
        ),
        (
            C2sNotifyBig::get_invite_award(0x5152_5354, 0x5556_5758),
            C2sNotifyBig::SUB_GET_INVITE_AWARD,
            0x08,
            0x5152_5354,
            0x5556_5758,
        ),
        (
            C2sNotifyBig::monthly_goals_task_award(0x6162_6364, 0x6566_6768),
            C2sNotifyBig::SUB_MONTHLY_GOALS_TASK_AWARD,
            0x09,
            0x6162_6364,
            0x6566_6768,
        ),
    ];

    for (pkt, const_sub, expected_sub, p1, p2) in cases {
        assert_eq!(const_sub, expected_sub);
        assert_eq!(pkt.sub_opcode, expected_sub);
        let wrapped = ClientPacket::Notify(C2sNotifyEnvelope::Big(pkt));
        let wire = dispatcher.encode_c2s(&wrapped).unwrap();
        assert_eq!(wire.len(), 10);
        assert_eq!(wire[0], 0x55);
        assert_eq!(wire[1], expected_sub);
        assert_eq!(&wire[2..6], &p1.to_le_bytes());
        assert_eq!(&wire[6..10], &p2.to_le_bytes());
        assert_eq!(dispatcher.decode_c2s(&wire).unwrap(), wrapped);
    }

    assert_eq!(C2sNotifyBig::SUB_IB_SHOP_BUY, 0x00);
    assert_eq!(C2sNotifyBig::say_select(0, 1).sub_opcode, 0x01);
    assert_eq!(C2sNotifyBig::SUB_EQUIP_SHOP_EXCHANGE, 0x03);
}

#[test]
fn test_c2s_master_prentice_all_15_named_builders_roundtrip() {
    let mut dispatcher = ProtocolDispatcher::new();
    let cases = [
        (C2sMasterPrentice::relay_00(0x1122_3344), 0x00u8, 10usize),
        (C2sMasterPrentice::relay_01(0x5566_7788, 1), 0x01, 11),
        (C2sMasterPrentice::relay_02("Sư Phụ"), 0x02, 38),
        (C2sMasterPrentice::relay_03(), 0x03, 6),
        (C2sMasterPrentice::relay_04(0x2233_4455), 0x04, 10),
        (C2sMasterPrentice::relay_05(), 0x05, 6),
        (
            C2sMasterPrentice::change_words("Hành hiệp trượng nghĩa!"),
            0x06,
            134,
        ),
        (C2sMasterPrentice::master_transfer("Đệ Tử"), 0x07, 38),
        (C2sMasterPrentice::master_lalala("Bằng Hữu"), 0x08, 38),
        (C2sMasterPrentice::prentice_transfer("Kiếm Khách"), 0x09, 38),
        (C2sMasterPrentice::relay_0a("Tiểu Long", 7), 0x0a, 42),
        (C2sMasterPrentice::server_no_op(99), 0x0b, 10),
        (C2sMasterPrentice::relay_0c("Tiểu Long", 8), 0x0c, 42),
        (C2sMasterPrentice::relay_0d("Tiểu Long", 9), 0x0d, 42),
        (C2sMasterPrentice::query_tree(), 0x0e, 6),
    ];

    for (pkt, expected_sub, expected_len) in cases {
        assert_eq!(pkt.sub_cmd(), expected_sub);
        let wrapped = ClientPacket::MasterPrentice(pkt);
        let wire = dispatcher.encode_c2s(&wrapped).unwrap();
        assert_eq!(wire.len(), expected_len);
        assert_eq!(wire[0], 0x57);
        assert_eq!(
            u32::from_le_bytes([wire[1], wire[2], wire[3], wire[4]]) as usize + 1,
            expected_len
        );
        assert_eq!(wire[5], expected_sub);
        assert_eq!(dispatcher.decode_c2s(&wire).unwrap(), wrapped);
    }
}

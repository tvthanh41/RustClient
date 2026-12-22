use jx2_protocol::{
    C2sCollectionOper, C2sNotify, C2sNotifyBig, DecodePacket, EncodePacket, PacketReader,
    PacketWriter, ProtocolDispatcher, S2cPlayerAttrSync, S2cPlayerCharmSync, ServerPacket,
};

fn encode_bytes<T: EncodePacket>(pkt: &T) -> Vec<u8> {
    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).expect("encode packet");
    writer.as_slice().to_vec()
}

fn decode_bytes<T: DecodePacket>(bytes: &[u8]) -> T {
    let mut reader = PacketReader::new(bytes);
    T::decode(&mut reader).expect("decode packet")
}

#[test]
fn momentum_attr_sync_extracts_sub_0x32_and_ignores_others() {
    let pkt = S2cPlayerAttrSync {
        attr_id: S2cPlayerAttrSync::SUB_MOMENTUM,
        value: 120,
    };
    assert_eq!(pkt.momentum_value(), Some(120));

    let raw = encode_bytes(&pkt);
    assert_eq!(raw.len(), 6);
    assert_eq!(raw[0], 0x32);
    assert_eq!(raw[1], 0x32);

    let mut dispatcher = ProtocolDispatcher::new();
    match dispatcher.decode_s2c(&raw).expect("dispatch s2c") {
        ServerPacket::PlayerAttrSync(decoded) => {
            assert_eq!(decoded, pkt);
            assert_eq!(decoded.momentum_value(), Some(120));
        }
        other => panic!("expected PlayerAttrSync, got {other:?}"),
    }

    let negative = S2cPlayerAttrSync {
        attr_id: S2cPlayerAttrSync::SUB_MOMENTUM,
        value: -5,
    };
    assert_eq!(negative.momentum_value(), Some(0));

    let other_attr = S2cPlayerAttrSync {
        attr_id: 0x31,
        value: 120,
    };
    assert_eq!(other_attr.momentum_value(), None);
}

#[test]
fn charm_sync_clamps_categories_total_and_rank_boundaries() {
    let mut head = [0u8; 20];
    let raw_cats = [123i32, -5, 200_000_000, 0, 99_999_999];
    for (i, val) in raw_cats.into_iter().enumerate() {
        head[i * 4..(i + 1) * 4].copy_from_slice(&val.to_le_bytes());
    }

    let cases = [
        (-10i32, 0u32, (-1i32).to_le_bytes(), 0u32),
        (200_000_000, 99_999_999, 12_345i32.to_le_bytes(), 9_999),
        (55, 55, 7i32.to_le_bytes(), 7),
    ];

    for (charm, expected_total, tail, expected_rank) in cases {
        let pkt = S2cPlayerCharmSync { head, charm, tail };
        assert_eq!(pkt.categories(), [123, 0, 99_999_999, 0, 99_999_999]);
        assert_eq!(pkt.total(), expected_total);
        assert_eq!(pkt.rank(), expected_rank);

        let raw = encode_bytes(&pkt);
        assert_eq!(raw.len(), S2cPlayerCharmSync::PACKET_SIZE);
        assert_eq!(raw.len(), 29);

        let decoded: S2cPlayerCharmSync = decode_bytes(&raw);
        assert_eq!(decoded, pkt);
        assert_eq!(decoded.categories(), [123, 0, 99_999_999, 0, 99_999_999]);
        assert_eq!(decoded.total(), expected_total);
        assert_eq!(decoded.rank(), expected_rank);
    }
}

#[test]
fn collection_oper_builders_round_trip_40_bytes() {
    let tail_12 = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];

    let collect_mode1 = C2sCollectionOper::collect(1, 0x1122_3344, 7, Some(tail_12));
    assert_eq!(collect_mode1.sub_cmd, C2sCollectionOper::SUB_COLLECT);
    assert_eq!(&collect_mode1.tail_32[..12], &tail_12);
    assert_eq!(&collect_mode1.tail_32[12..], &[0u8; 20]);

    let collect_mode0 = C2sCollectionOper::collect(0, 0x1122_3344, 7, Some(tail_12));
    assert_eq!(collect_mode0.tail_32, [0u8; 32]);

    let withdraw_mode1 = C2sCollectionOper::withdraw(1, 0x5566_7788, Some(tail_12));
    assert_eq!(withdraw_mode1.sub_cmd, C2sCollectionOper::SUB_WITHDRAW);
    assert_eq!(withdraw_mode1.extra_flag, 0);
    assert_eq!(&withdraw_mode1.tail_32[..12], &tail_12);
    assert_eq!(&withdraw_mode1.tail_32[12..], &[0u8; 20]);

    let withdraw_mode0 = C2sCollectionOper::withdraw(0, 0x5566_7788, Some(tail_12));
    assert_eq!(withdraw_mode0.tail_32, [0u8; 32]);

    let exhibit = C2sCollectionOper::exhibit(2, 0x99aa_bbcc);
    assert_eq!(exhibit.sub_cmd, C2sCollectionOper::SUB_EXHIBIT);
    assert_eq!(exhibit.extra_flag, 0);
    assert_eq!(exhibit.tail_32, [0u8; 32]);

    let long_name = "ABCDEFGHIJKLMNOPQRSTUVWXYZ012345678";
    assert_eq!(long_name.len(), 35);
    let rename = C2sCollectionOper::rename(3, 0xdead_beef, long_name);
    assert_eq!(rename.sub_cmd, C2sCollectionOper::SUB_RENAME);
    assert_eq!(rename.extra_flag, 0);
    assert_eq!(&rename.tail_32[..31], &long_name.as_bytes()[..31]);
    assert_eq!(rename.tail_32[31], 0);

    for pkt in [
        collect_mode1,
        collect_mode0,
        withdraw_mode1,
        withdraw_mode0,
        exhibit,
        rename,
    ] {
        let raw = encode_bytes(&pkt);
        assert_eq!(raw.len(), C2sCollectionOper::PACKET_SIZE);
        assert_eq!(raw.len(), 40);
        let decoded: C2sCollectionOper = decode_bytes(&raw);
        assert_eq!(decoded, pkt);
    }
}

#[test]
fn notify_progression_sub_opcodes_round_trip() {
    let meridian = C2sNotify::new(C2sNotify::SUB_MERIDIAN_NODE_ACTION, (3 << 16) | 7);
    let meridian_raw = encode_bytes(&meridian);
    assert_eq!(meridian_raw.len(), 6);
    assert_eq!(&meridian_raw[..2], &[0x26, 0x65]);
    assert_eq!(decode_bytes::<C2sNotify>(&meridian_raw), meridian);

    let charm = C2sNotify::new(C2sNotify::SUB_CHARM_ACTION, 0x59);
    let charm_raw = encode_bytes(&charm);
    assert_eq!(charm_raw.len(), 6);
    assert_eq!(&charm_raw[..2], &[0x26, 0x33]);
    assert_eq!(decode_bytes::<C2sNotify>(&charm_raw), charm);

    let fair = C2sNotifyBig::new(C2sNotifyBig::SUB_FAIR_ACTION, 1, 2);
    let fair_raw = encode_bytes(&fair);
    assert_eq!(fair_raw.len(), 10);
    assert_eq!(&fair_raw[..2], &[0x55, 0x06]);
    assert_eq!(decode_bytes::<C2sNotifyBig>(&fair_raw), fair);
}

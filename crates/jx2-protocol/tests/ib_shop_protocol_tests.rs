use jx2_protocol::{
    split_s2c_tcp_frame, DecodePacket, EncodePacket, IbShopWireComponent, PacketReader,
    PacketWriter, ProtocolDispatcher, ProtocolError, S2cIbShopPageEntry, S2cIbShopPageSync,
    S2cIbShopSortEntry, S2cIbShopSortListSync, S2cOpenIbShopSync, ServerPacket,
};

#[test]
fn test_s2c_ib_shop_sort_list_roundtrip_and_burst_demux() {
    let pkt = S2cIbShopSortListSync {
        sorts: vec![
            S2cIbShopSortEntry {
                page_count: 3,
                name: "Hot".to_string(),
                desc: "Top".to_string(),
            },
            S2cIbShopSortEntry {
                page_count: 1,
                name: "VIP".to_string(),
                desc: String::new(),
            },
        ],
    };

    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 29);
    assert_eq!(&bytes[..6], &[0x74, 28, 0, 0, 0, 0x02]);
    assert_eq!(
        &bytes[6..19],
        &[0x0d, 3, 0, 0, 0, b'H', b'o', b't', 0, b'T', b'o', b'p', 0]
    );

    let mut burst = bytes.to_vec();
    burst.push(0x21); // SyncEnd
    let split = split_s2c_tcp_frame(&burst);
    assert_eq!(split.error, None);
    assert_eq!(split.unconsumed_offset, 30);
    assert_eq!(split.packets.len(), 2);
    assert_eq!(
        ProtocolDispatcher::new()
            .decode_s2c(split.packets[0])
            .unwrap(),
        ServerPacket::IbShopSortListSync(pkt)
    );

    let empty = S2cIbShopSortListSync { sorts: vec![] };
    let mut empty_writer = PacketWriter::new();
    empty.encode(&mut empty_writer).unwrap();
    let empty_bytes = empty_writer.freeze();
    assert_eq!(&empty_bytes[..], &[0x74, 5, 0, 0, 0, 0]);
    assert_eq!(
        S2cIbShopSortListSync::decode(&mut PacketReader::new(&empty_bytes)).unwrap(),
        empty
    );

    let gbk_frame: &[u8] = &[
        0x74, 16, 0, 0, 0, 1, 0x0b, 1, 0, 0, 0, 0xd3, 0xf9, 0xb8, 0xf3, 0, 0,
    ];
    let gbk_decoded = S2cIbShopSortListSync::decode(&mut PacketReader::new(gbk_frame)).unwrap();
    assert_eq!(gbk_decoded.sorts.len(), 1);
    assert_eq!(gbk_decoded.sorts[0].page_count, 1);
    assert_eq!(gbk_decoded.sorts[0].name, "御阁");
    assert_eq!(gbk_decoded.sorts[0].desc, "");
}

#[test]
fn test_s2c_ib_shop_sort_list_rejects_malformed_entry_len_and_truncation() {
    let entry_len_too_small: &[u8] = &[0x74, 11, 0, 0, 0, 1, 6, 0, 0, 0, 0, 0];
    assert!(matches!(
        S2cIbShopSortListSync::decode(&mut PacketReader::new(entry_len_too_small)),
        Err(ProtocolError::InvalidField(_))
    ));

    let missing_name_nul: &[u8] = &[0x74, 12, 0, 0, 0, 1, 7, 1, 0, 0, 0, b'A', b'B'];
    assert!(matches!(
        S2cIbShopSortListSync::decode(&mut PacketReader::new(missing_name_nul)),
        Err(ProtocolError::InvalidField(_))
    ));

    let missing_desc_nul: &[u8] = &[0x74, 12, 0, 0, 0, 1, 7, 1, 0, 0, 0, b'A', 0];
    assert!(matches!(
        S2cIbShopSortListSync::decode(&mut PacketReader::new(missing_desc_nul)),
        Err(ProtocolError::InvalidField(_))
    ));

    let truncated_payload: &[u8] = &[0x74, 16, 0, 0, 0, 1, 0x0b, 1, 0, 0];
    assert!(matches!(
        S2cIbShopSortListSync::decode(&mut PacketReader::new(truncated_payload)),
        Err(ProtocolError::UnexpectedEof { .. })
    ));

    let entry_overflow: &[u8] = &[0x74, 9, 0, 0, 0, 1, 10, 1, 0, 0];
    assert!(matches!(
        S2cIbShopSortListSync::decode(&mut PacketReader::new(entry_overflow)),
        Err(ProtocolError::UnexpectedEof { .. })
    ));
}

#[test]
fn test_s2c_open_ib_shop_sync_0x32_0x24_roundtrip_and_dispatch() {
    let pkt = S2cOpenIbShopSync::new(0);
    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(&bytes[..], &[0x32, 0x24, 0, 0, 0, 0]);
    assert_eq!(
        ProtocolDispatcher::new().decode_s2c(&bytes).unwrap(),
        ServerPacket::OpenIbShopSync(S2cOpenIbShopSync { raw_value: 0 })
    );

    let wrong_sub: &[u8] = &[0x32, 0x25, 0, 0, 0, 0];
    assert_eq!(
        S2cOpenIbShopSync::decode(&mut PacketReader::new(wrong_sub)),
        Err(ProtocolError::InvalidSubOpcode {
            opcode: 0x32,
            sub_opcode: 0x25,
        })
    );

    let wrong_len: &[u8] = &[0x32, 0x24, 0, 0, 0];
    assert_eq!(
        S2cOpenIbShopSync::decode(&mut PacketReader::new(wrong_len)),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x32,
            expected: 6,
            actual: 5,
        })
    );
}

#[test]
fn test_s2c_ib_shop_page_sync_roundtrip_and_burst_demux() {
    let pkt = S2cIbShopPageSync {
        is_append: false,
        page: 0,
        sort: 1,
        entries: vec![S2cIbShopPageEntry {
            label_type: 2,
            flag_b: 1,
            name: "Pill".to_string(),
            desc: "HP".to_string(),
            wants: vec![IbShopWireComponent::Currency {
                kind: 10,
                count: 250,
            }],
            gives: vec![IbShopWireComponent::Item {
                genre: 2,
                detail: 1,
                particular: 300,
                count: 1,
                param: 7,
                time_limit: 30,
                exp_mul: 2,
                jinjuan_mul: 3,
            }],
        }],
    };

    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 92);
    assert_eq!(&bytes[..5], &[0x71, 91, 0, 0, 0]);

    let mut burst = bytes.to_vec();
    burst.push(0x21); // SyncEnd
    let split = split_s2c_tcp_frame(&burst);
    assert_eq!(split.error, None);
    assert_eq!(split.unconsumed_offset, 93);
    assert_eq!(split.packets.len(), 2);
    assert_eq!(
        ProtocolDispatcher::new()
            .decode_s2c(split.packets[0])
            .unwrap(),
        ServerPacket::IbShopPageSync(pkt)
    );

    let empty = S2cIbShopPageSync {
        is_append: false,
        page: 2,
        sort: 1,
        entries: vec![],
    };
    let mut empty_writer = PacketWriter::new();
    empty.encode(&mut empty_writer).unwrap();
    let empty_bytes = empty_writer.freeze();
    assert_eq!(&empty_bytes[..], &[0x71, 8, 0, 0, 0, 0, 0, 2, 1]);
    assert_eq!(
        S2cIbShopPageSync::decode(&mut PacketReader::new(&empty_bytes)).unwrap(),
        empty
    );

    let mut gbk_frame = vec![0x71, 33, 0, 0, 0, 0, 1, 0, 0, 0x19, 0, 3, 0, 0];
    gbk_frame.extend_from_slice(&[0u8; 14]);
    gbk_frame.extend_from_slice(&[0xd3, 0xf9, 0xb8, 0xf3, 0, 0]);
    assert_eq!(gbk_frame.len(), 34);
    let gbk_decoded = S2cIbShopPageSync::decode(&mut PacketReader::new(&gbk_frame)).unwrap();
    assert_eq!(gbk_decoded.entries.len(), 1);
    assert_eq!(gbk_decoded.entries[0].name, "御阁");
    assert_eq!(gbk_decoded.entries[0].desc, "");
}

#[test]
fn test_s2c_ib_shop_page_sync_tolerates_server_padded_type3_rec_len() {
    let mut frame = vec![0x71, 71, 0, 0, 0, 1, 2, 1, 2, 0x23, 0, 3, 1, 0];
    frame.extend_from_slice(&[0u8; 14]);
    frame.extend_from_slice(b"Pill\0HP\0");
    frame.extend_from_slice(&[0u8; 8]);
    frame.extend_from_slice(&[0x1c, 1, 10, 0, 0, 0, 0]);
    frame.extend_from_slice(&250u32.to_le_bytes());
    frame.extend_from_slice(&[0u8; 17]);
    assert_eq!(frame.len(), 72);

    let decoded = S2cIbShopPageSync::decode(&mut PacketReader::new(&frame)).unwrap();
    assert!(decoded.is_append);
    assert_eq!(decoded.entries.len(), 1);
    assert_eq!(decoded.entries[0].name, "Pill");
    assert_eq!(decoded.entries[0].desc, "HP");
    assert_eq!(
        decoded.entries[0].wants,
        vec![IbShopWireComponent::Currency {
            kind: 10,
            count: 250,
        }]
    );
}

#[test]
fn test_s2c_ib_shop_page_sync_rejects_short_records_and_invalid_currency() {
    let rec_len_too_small: &[u8] = &[0x71, 10, 0, 0, 0, 0, 1, 0, 0, 2, 0];
    assert!(matches!(
        S2cIbShopPageSync::decode(&mut PacketReader::new(rec_len_too_small)),
        Err(ProtocolError::InvalidField(_))
    ));

    let mut short_type3 = vec![0x71, 28, 0, 0, 0, 0, 1, 0, 0, 0x14, 0, 3];
    short_type3.extend_from_slice(&[0u8; 17]);
    assert_eq!(short_type3.len(), 29);
    assert!(matches!(
        S2cIbShopPageSync::decode(&mut PacketReader::new(&short_type3)),
        Err(ProtocolError::InvalidField(_))
    ));

    let mut short_type6 = vec![0x71, 35, 0, 0, 0, 0, 1, 0, 0, 0x1b, 0, 6];
    short_type6.extend_from_slice(&[0u8; 24]);
    assert_eq!(short_type6.len(), 36);
    assert!(matches!(
        S2cIbShopPageSync::decode(&mut PacketReader::new(&short_type6)),
        Err(ProtocolError::InvalidField(_))
    ));

    let mut short_type10 = vec![0x71, 35, 0, 0, 0, 0, 1, 0, 0, 0x1b, 1, 10];
    short_type10.extend_from_slice(&[0u8; 24]);
    assert_eq!(short_type10.len(), 36);
    assert!(matches!(
        S2cIbShopPageSync::decode(&mut PacketReader::new(&short_type10)),
        Err(ProtocolError::InvalidField(_))
    ));

    let truncated: &[u8] = &[0x71, 19, 0, 0, 0, 0, 1, 0, 0, 0x15];
    assert!(matches!(
        S2cIbShopPageSync::decode(&mut PacketReader::new(truncated)),
        Err(ProtocolError::UnexpectedEof { .. })
    ));

    let invalid_currency = S2cIbShopPageSync {
        is_append: false,
        page: 0,
        sort: 0,
        entries: vec![S2cIbShopPageEntry {
            label_type: 0,
            flag_b: 0,
            name: String::new(),
            desc: String::new(),
            wants: vec![IbShopWireComponent::Currency { kind: 5, count: 1 }],
            gives: vec![],
        }],
    };
    let mut writer = PacketWriter::new();
    assert!(matches!(
        invalid_currency.encode(&mut writer),
        Err(ProtocolError::InvalidField(_))
    ));
}

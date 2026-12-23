use jx2_protocol::{
    split_s2c_tcp_frame, DecodePacket, EncodePacket, PacketReader, PacketWriter,
    ProtocolDispatcher, ProtocolError, S2cIbShopSortEntry, S2cIbShopSortListSync,
    S2cOpenIbShopSync, ServerPacket,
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

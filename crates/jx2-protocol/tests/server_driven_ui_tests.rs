use jx2_protocol::{
    DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter, ProtocolDispatcher,
    ProtocolError, S2cBattleReportSync, S2cOpenUiSync, ServerPacket,
};

#[test]
fn open_ui_sync_authoritative_ids_0x00_to_0x15() {
    let ids = [
        S2cOpenUiSync::UI_ID_INLAY,
        S2cOpenUiSync::UI_ID_SKILL,
        S2cOpenUiSync::UI_ID_YAOSHI_COMPOSE,
        S2cOpenUiSync::UI_ID_MATERIAL_EPURATE,
        S2cOpenUiSync::UI_ID_ITEM_ENHANCE_0,
        S2cOpenUiSync::UI_ID_MYSTIC_EXTRACT,
        S2cOpenUiSync::UI_ID_BATTLEFIELD,
        S2cOpenUiSync::UI_ID_ITEM_ENHANCE_1,
        S2cOpenUiSync::UI_ID_ITEM_ENHANCE_2,
        S2cOpenUiSync::UI_ID_BAGUA_DISPERSE,
        S2cOpenUiSync::UI_ID_ARENA,
        S2cOpenUiSync::UI_ID_LUCKY_ENHANCE,
        S2cOpenUiSync::UI_ID_SWORD_COLLECTOR,
        S2cOpenUiSync::UI_ID_NOOP_0D,
        S2cOpenUiSync::UI_ID_STALL,
        S2cOpenUiSync::UI_ID_OFFLINE_TRADE,
        S2cOpenUiSync::UI_ID_MOUNT_COMPOSE,
        S2cOpenUiSync::UI_ID_NOOP_11,
        S2cOpenUiSync::UI_ID_ITEM_ENHANCE_3,
        S2cOpenUiSync::UI_ID_ITEM_ENHANCE_4,
        S2cOpenUiSync::UI_ID_KNIFE_STONE,
        S2cOpenUiSync::UI_ID_ITEM_ENHANCE_5,
    ];
    for (i, &id) in ids.iter().enumerate() {
        assert_eq!(id, i as u16);
    }
    assert_eq!(S2cOpenUiSync::UI_ID_MAX, 0x0015);
    assert!(S2cOpenUiSync::is_authoritative_ui_id(0x0000));
    assert!(S2cOpenUiSync::is_authoritative_ui_id(0x0015));
    assert!(!S2cOpenUiSync::is_authoritative_ui_id(0x0016));
    assert!(!S2cOpenUiSync::is_authoritative_ui_id(0x0018));
    assert!(!S2cOpenUiSync::is_authoritative_ui_id(1001));
}

#[test]
fn battle_report_sync_0x7a_roundtrip_and_bounds() {
    let pkt = S2cBattleReportSync::new(vec![0x01, 0x00, 0xfe, 0x00]);
    assert_eq!(pkt.opcode(), 0x7a);
    let mut w = PacketWriter::new();
    pkt.encode(&mut w).unwrap();
    let bytes = w.freeze();
    assert_eq!(bytes[0], 0x7a);
    assert_eq!(&bytes[1..5], &8u32.to_le_bytes());
    assert_eq!(&bytes[5..], &[0x01, 0x00, 0xfe, 0x00]);
    assert_eq!(
        S2cBattleReportSync::decode(&mut PacketReader::new(&bytes)).unwrap(),
        pkt
    );
    let disp_bytes = ProtocolDispatcher::new()
        .encode_s2c(&ServerPacket::BattleReportSync(pkt))
        .unwrap();
    assert_eq!(disp_bytes, bytes);

    // Exact max boundary (total_len == 4096) succeeds.
    let max_pkt = S2cBattleReportSync::new(vec![0xab; 4091]);
    let mut max_w = PacketWriter::new();
    max_pkt.encode(&mut max_w).unwrap();
    let max_bytes = max_w.freeze();
    assert_eq!(max_bytes.len(), S2cBattleReportSync::MAX_PACKET_SIZE);
    assert_eq!(
        S2cBattleReportSync::decode(&mut PacketReader::new(&max_bytes)).unwrap(),
        max_pkt
    );

    // Empty payload (total_len = 5 < 6) rejected on both encode and decode.
    assert_eq!(
        S2cBattleReportSync::new(vec![]).encode(&mut PacketWriter::new()),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x7a,
            expected: 6,
            actual: 5
        })
    );
    assert_eq!(
        S2cBattleReportSync::decode(&mut PacketReader::new(&[0x7a, 4, 0, 0, 0])),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x7a,
            expected: 6,
            actual: 5
        })
    );

    // Oversized payload (total_len = 4097 > 4096) rejected on both encode and decode.
    assert_eq!(
        S2cBattleReportSync::new(vec![0xcd; 4092]).encode(&mut PacketWriter::new()),
        Err(ProtocolError::PacketTooLarge {
            actual: 4097,
            max: 4096
        })
    );
    assert_eq!(
        S2cBattleReportSync::decode(&mut PacketReader::new(&[0x7a, 0x00, 0x10, 0x00, 0x00])),
        Err(ProtocolError::PacketTooLarge {
            actual: 4097,
            max: 4096
        })
    );
}

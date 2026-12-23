use jx2_protocol::{
    DecodePacket, EncodePacket, GamePacket, PacketReader, PacketWriter, PlayerShowChatDialogView,
    ProtocolDispatcher, ProtocolError, S2cBattleReportSync, S2cOpenUiSync, S2cPlayerShowChat,
    ServerPacket,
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

#[test]
fn show_chat_talk_dw_param_callback_and_str_ids() {
    let plain = S2cPlayerShowChat::with_raw_bytes(0, 0x1234_5678, 0, 2, 0, b"A|B".to_vec());
    assert_eq!(
        plain.as_dialog_view(),
        Some(PlayerShowChatDialogView::Talk {
            pages: vec!["A".into(), "B".into()],
            str_ids: Vec::new(),
            dw_param: 0x1234_5678,
            b_str_id: 0,
            b_callback: 0,
        })
    );
    let by_id =
        S2cPlayerShowChat::with_raw_bytes(0, 0x1234_5678, 1, 2, 0x0001, b"1001|2002\0".to_vec());
    assert_eq!(
        by_id.as_dialog_view(),
        Some(PlayerShowChatDialogView::Talk {
            pages: vec!["1001".into(), "2002".into()],
            str_ids: vec![1001, 2002],
            dw_param: 0x1234_5678,
            b_str_id: 1,
            b_callback: 1,
        })
    );
}

#[test]
fn show_chat_say_binary_str_id_roundtrip() {
    let raw = [42u32.to_le_bytes().as_slice(), b"Opt A|Opt B|Extra\0"].concat();
    let pkt = S2cPlayerShowChat::with_raw_bytes(1, 0x00aa_bbcc, 1, 2, 0, raw);
    let mut disp = ProtocolDispatcher::new();
    let wire = disp
        .encode_s2c(&ServerPacket::PlayerShowChat(pkt.clone()))
        .unwrap();
    let ServerPacket::PlayerShowChat(dec) = disp.decode_s2c(&wire).unwrap() else {
        panic!("expected PlayerShowChat")
    };
    assert_eq!(dec, pkt);
    assert_eq!(
        dec.as_dialog_view(),
        Some(PlayerShowChatDialogView::Say {
            dialog_param: 0x00aa_bbcc,
            str_id: 42,
            question: String::new(),
            options: vec!["Opt A".into(), "Opt B".into()],
        })
    );
    let short = S2cPlayerShowChat::with_raw_bytes(1, 0x11, 1, 2, 0, vec![0x2a, 0x00]);
    assert_eq!(
        short.as_dialog_view(),
        Some(PlayerShowChatDialogView::Say {
            dialog_param: 0x11,
            str_id: 0,
            question: String::new(),
            options: Vec::new(),
        })
    );
}

use jx2_protocol::{
    inspect_c2s_frame_len, inspect_s2c_frame_len, C2sCommonInputNumber, C2sCommonInputString,
    C2sNotifyBig, C2sNotifyEnvelope, C2sNpcCommandSync, C2sOpcode, C2sPlayerSelectResult,
    ClientPacket, DecodePacket, EncodePacket, GamePacket, PacketLengthSpec, PacketReader,
    PacketWriter, PlayerShowChatDialogView, ProtocolDispatcher, ProtocolError,
    S2cCommonInputPrompt, S2cCountDownDialog, S2cOpcode, S2cPlayerShowChat, ServerPacket,
};

#[test]
fn test_npc_talk_command_18_bytes() {
    let talk = C2sNpcCommandSync::talk(0x1020_3040);
    let mut dispatcher = ProtocolDispatcher::new();
    let encoded = dispatcher
        .encode_c2s(&ClientPacket::NpcCommandSync(talk.clone()))
        .unwrap();

    assert_eq!(encoded.len(), 18);
    assert_eq!(
        &encoded[..],
        &[
            0x23, // opcode
            17, 0x00, // wLength = 17
            0x00, 0x00, // reserved
            0x04, // cmd = Target/Talk
            0x40, 0x30, 0x20, 0x10, // npc_dw_id LE
            0x00, 0x00, 0x00, 0x00, // param_y = 0
            0x00, 0x00, 0x00, 0x00, // param_z = 0
        ]
    );

    let decoded = dispatcher.decode_c2s(&encoded).unwrap();
    assert_eq!(decoded, ClientPacket::NpcCommandSync(talk));
}

#[test]
fn test_player_show_chat_talk_and_say_views_plus_say_select() {
    // msg_type = 0: Talk with flag2 page count, flag1 b_str_id, reserved & 0xff b_callback
    let talk_pkt = S2cPlayerShowChat {
        msg_type: 0,
        color: 0x0000_0001,
        flag1: 0x02,
        flag2: 2,
        reserved: 0x1201,
        msg: "Page 1|Page 2|Ignored trailing".to_owned(),
        raw_msg_bytes: b"Page 1|Page 2|Ignored trailing\0".as_slice().into(),
    };
    let mut dispatcher = ProtocolDispatcher::new();
    let talk_bytes = dispatcher
        .encode_s2c(&ServerPacket::PlayerShowChat(talk_pkt.clone()))
        .unwrap();
    let ServerPacket::PlayerShowChat(decoded_talk) = dispatcher.decode_s2c(&talk_bytes).unwrap()
    else {
        panic!("expected PlayerShowChat");
    };
    assert_eq!(decoded_talk, talk_pkt);
    assert_eq!(
        decoded_talk.as_dialog_view(),
        Some(PlayerShowChatDialogView::Talk {
            pages: vec!["Page 1".to_owned(), "Page 2".to_owned()],
            str_ids: vec![0, 0],
            dw_param: 0x0000_0001,
            b_str_id: 0x02,
            b_callback: 0x01,
        })
    );

    // msg_type = 1: Say with flag2 option count and dialog_param = color
    let say_pkt = S2cPlayerShowChat {
        msg_type: 1,
        color: 0xdead_beef,
        flag1: 0,
        flag2: 2,
        reserved: 0,
        msg: "What do you want?|Option A|Option B|Extra".to_owned(),
        raw_msg_bytes: Box::default(),
    };
    let say_bytes = dispatcher
        .encode_s2c(&ServerPacket::PlayerShowChat(say_pkt.clone()))
        .unwrap();
    let ServerPacket::PlayerShowChat(decoded_say) = dispatcher.decode_s2c(&say_bytes).unwrap()
    else {
        panic!("expected PlayerShowChat");
    };
    assert_eq!(
        decoded_say.as_dialog_view(),
        Some(PlayerShowChatDialogView::Say {
            dialog_param: 0xdead_beef,
            str_id: 0,
            question: "What do you want?".to_owned(),
            options: vec!["Option A".to_owned(), "Option B".to_owned()],
        })
    );

    // Non-dialogue msg_type returns None
    let sys_chat = S2cPlayerShowChat::new(9, 0xffff_ffff, "System notice");
    assert_eq!(sys_chat.as_dialog_view(), None);
    let type_8_chat = S2cPlayerShowChat {
        msg_type: 8,
        msg: "Open('nvnHall', 0)".to_string(),
        ..sys_chat
    };
    assert_eq!(type_8_chat.as_dialog_view(), None);

    // C2sNotifyBig::say_select (0x55 sub 0x01, 10 bytes)
    let reply = C2sNotifyBig::say_select(1, 0xdead_beef);
    let reply_bytes = dispatcher
        .encode_c2s(&ClientPacket::Notify(C2sNotifyEnvelope::Big(reply)))
        .unwrap();
    assert_eq!(
        &reply_bytes[..],
        &[
            0x55, 0x01, // opcode + sub_opcode
            0x01, 0x00, 0x00, 0x00, // select_index = 1
            0xef, 0xbe, 0xad, 0xde, // dialog_param = 0xdead_beef
        ]
    );
    assert_eq!(
        dispatcher.decode_c2s(&reply_bytes).unwrap(),
        ClientPacket::Notify(C2sNotifyEnvelope::Big(reply))
    );
}

#[test]
fn test_countdown_dialog_0x7c_and_player_select_result_0x65() {
    assert_eq!(
        S2cOpcode::CountDownDialog.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 12,
            max_size: 4096,
        }
    );

    let dialog = S2cCountDownDialog::new(
        15,
        0x1122_3344,
        "Choose quickly",
        vec![
            "Accept".to_owned(),
            "Decline".to_owned(),
            "Later".to_owned(),
            "OverflowIgnored".to_owned(),
        ],
    );
    let mut dispatcher = ProtocolDispatcher::new();
    let encoded = dispatcher
        .encode_s2c(&ServerPacket::CountDownDialog(dialog))
        .unwrap();

    assert_eq!(encoded[0], 0x7c);
    let w_len = u32::from_le_bytes([encoded[1], encoded[2], encoded[3], encoded[4]]) as usize;
    assert_eq!(w_len + 1, encoded.len());
    assert_eq!(u16::from_le_bytes([encoded[5], encoded[6]]), 15);
    assert_eq!(
        u32::from_le_bytes([encoded[7], encoded[8], encoded[9], encoded[10]]),
        0x1122_3344
    );
    assert_eq!(*encoded.last().unwrap(), 0);

    let ServerPacket::CountDownDialog(decoded) = dispatcher.decode_s2c(&encoded).unwrap() else {
        panic!("expected CountDownDialog");
    };
    assert_eq!(decoded.duration_or_flag, 15);
    assert_eq!(decoded.callback_id, 0x1122_3344);
    assert_eq!(decoded.question, "Choose quickly");
    assert_eq!(
        decoded.options,
        vec![
            "Accept".to_owned(),
            "Decline".to_owned(),
            "Later".to_owned()
        ]
    );

    // Extended reply C2S 0x65
    let select = C2sPlayerSelectResult::new(2, 0x1122_3344, 0x5566_7788, 0, b"cb\0".to_vec());
    let select_bytes = dispatcher
        .encode_c2s(&ClientPacket::PlayerSelectResult(select.clone()))
        .unwrap();
    assert_eq!(
        dispatcher.decode_c2s(&select_bytes).unwrap(),
        ClientPacket::PlayerSelectResult(select)
    );
}

#[test]
fn test_common_input_prompt_0x6c_78_bytes() {
    assert_eq!(
        S2cOpcode::CommonInputPrompt.length_spec(),
        PacketLengthSpec::Fixed(78)
    );

    let mut prompt = S2cCommonInputPrompt::new(1, 0xaabb_ccdd, "Enter amount", 1, 999);
    prompt.extra_reserved = [0x5a; 32];
    assert!(prompt.is_number());

    let mut dispatcher = ProtocolDispatcher::new();
    let encoded = dispatcher
        .encode_s2c(&ServerPacket::CommonInputPrompt(Box::new(prompt.clone())))
        .unwrap();
    assert_eq!(encoded.len(), 78);
    assert_eq!(encoded[0], 0x6c);
    assert_eq!(encoded[1], 1);
    assert_eq!(
        u32::from_le_bytes([encoded[2], encoded[3], encoded[4], encoded[5]]),
        0xaabb_ccdd
    );
    assert_eq!(&encoded[6..18], b"Enter amount");
    assert!(encoded[18..38].iter().all(|&b| b == 0));
    assert_eq!(
        i32::from_le_bytes([encoded[38], encoded[39], encoded[40], encoded[41]]),
        1
    );
    assert_eq!(
        i32::from_le_bytes([encoded[42], encoded[43], encoded[44], encoded[45]]),
        999
    );
    assert_eq!(&encoded[46..78], &[0x5a; 32]);

    let decoded = dispatcher.decode_s2c(&encoded).unwrap();
    assert_eq!(decoded, ServerPacket::CommonInputPrompt(Box::new(prompt)));
}

#[test]
fn test_common_input_string_0x4c_and_number_0x4d() {
    assert_eq!(
        C2sOpcode::CommonInputString.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 12,
            max_size: 267,
        }
    );
    assert_eq!(
        C2sOpcode::CommonInputNumber.length_spec(),
        PacketLengthSpec::Fixed(9)
    );

    let mut dispatcher = ProtocolDispatcher::new();

    // Empty string -> 12 bytes (min_size)
    let empty_str = C2sCommonInputString::new(0x0102_0304, "");
    let empty_bytes = dispatcher
        .encode_c2s(&ClientPacket::CommonInputString(empty_str.clone()))
        .unwrap();
    assert_eq!(empty_bytes.len(), 12);
    assert_eq!(
        &empty_bytes[..],
        &[
            0x4c, // opcode
            11, 0, 0, 0, // wLength = 10 + 1
            0x04, 0x03, 0x02, 0x01, // callback_id LE
            1, 0,    // len_with_nul = 1
            0x00, // NUL
        ]
    );
    assert_eq!(
        dispatcher.decode_c2s(&empty_bytes).unwrap(),
        ClientPacket::CommonInputString(empty_str)
    );

    // Max 255-byte string -> 267 bytes (max_size)
    let max_text = "A".repeat(255);
    let max_str = C2sCommonInputString::new(42, max_text);
    let max_bytes = dispatcher
        .encode_c2s(&ClientPacket::CommonInputString(max_str.clone()))
        .unwrap();
    assert_eq!(max_bytes.len(), 267);
    assert_eq!(
        u32::from_le_bytes([max_bytes[1], max_bytes[2], max_bytes[3], max_bytes[4]]),
        266
    );
    assert_eq!(u16::from_le_bytes([max_bytes[9], max_bytes[10]]), 256);
    assert_eq!(
        dispatcher.decode_c2s(&max_bytes).unwrap(),
        ClientPacket::CommonInputString(max_str)
    );

    // >255 bytes rejected
    let too_long = C2sCommonInputString::new(42, "A".repeat(256));
    let mut writer = PacketWriter::new();
    assert!(matches!(
        too_long.encode(&mut writer),
        Err(ProtocolError::PacketTooLarge {
            actual: 268,
            max: 267
        })
    ));

    // C2S 0x4d CommonInputNumber (9 B)
    let num = C2sCommonInputNumber::new(0x5566_7788, -12345);
    assert_eq!(num.opcode(), 0x4d);
    let num_bytes = dispatcher
        .encode_c2s(&ClientPacket::CommonInputNumber(num))
        .unwrap();
    assert_eq!(num_bytes.len(), 9);
    assert_eq!(num_bytes[0], 0x4d);
    assert_eq!(&num_bytes[1..5], &0x5566_7788u32.to_le_bytes());
    assert_eq!(&num_bytes[5..9], &(-12345i32).to_le_bytes());
    assert_eq!(
        dispatcher.decode_c2s(&num_bytes).unwrap(),
        ClientPacket::CommonInputNumber(num)
    );

    // Direct PacketReader decode check
    let mut reader = PacketReader::new(&num_bytes);
    assert_eq!(C2sCommonInputNumber::decode(&mut reader).unwrap(), num);
    assert!(reader.is_empty());
}

#[test]
fn test_back_to_back_tcp_stream_framing() {
    let mut dispatcher = ProtocolDispatcher::new();

    // S2C concatenated stream: 0x6c (78 B) + 0x7c (variable) + 0x28 (variable)
    let p1 =
        ServerPacket::CommonInputPrompt(Box::new(S2cCommonInputPrompt::new(0, 10, "Name", 1, 16)));
    let p2 = ServerPacket::CountDownDialog(S2cCountDownDialog::new(
        30,
        20,
        "Confirm?",
        vec!["Yes".to_owned(), "No".to_owned()],
    ));
    let p3 = ServerPacket::PlayerShowChat(S2cPlayerShowChat::new(0, 0, "Hello"));

    let mut s2c_stream = Vec::new();
    s2c_stream.extend_from_slice(&dispatcher.encode_s2c(&p1).unwrap());
    s2c_stream.extend_from_slice(&dispatcher.encode_s2c(&p2).unwrap());
    s2c_stream.extend_from_slice(&dispatcher.encode_s2c(&p3).unwrap());

    let mut decoded_s2c = Vec::new();
    let mut offset = 0;
    while offset < s2c_stream.len() {
        let len = inspect_s2c_frame_len(&s2c_stream[offset..]).unwrap();
        decoded_s2c.push(
            dispatcher
                .decode_s2c(&s2c_stream[offset..offset + len])
                .unwrap(),
        );
        offset += len;
    }
    assert_eq!(decoded_s2c, vec![p1, p2, p3]);

    // C2S concatenated stream: 0x4c (variable) + 0x4d (9 B) + 0x55 (10 B) + 0x23 (18 B)
    let c1 = ClientPacket::CommonInputString(C2sCommonInputString::new(10, "Hero"));
    let c2 = ClientPacket::CommonInputNumber(C2sCommonInputNumber::new(11, 500));
    let c3 = ClientPacket::Notify(C2sNotifyEnvelope::Big(C2sNotifyBig::say_select(0, 99)));
    let c4 = ClientPacket::NpcCommandSync(C2sNpcCommandSync::talk(777));

    let mut c2s_stream = Vec::new();
    c2s_stream.extend_from_slice(&dispatcher.encode_c2s(&c1).unwrap());
    c2s_stream.extend_from_slice(&dispatcher.encode_c2s(&c2).unwrap());
    c2s_stream.extend_from_slice(&dispatcher.encode_c2s(&c3).unwrap());
    c2s_stream.extend_from_slice(&dispatcher.encode_c2s(&c4).unwrap());

    let mut decoded_c2s = Vec::new();
    let mut c2s_offset = 0;
    while c2s_offset < c2s_stream.len() {
        let len = inspect_c2s_frame_len(&c2s_stream[c2s_offset..]).unwrap();
        decoded_c2s.push(
            dispatcher
                .decode_c2s(&c2s_stream[c2s_offset..c2s_offset + len])
                .unwrap(),
        );
        c2s_offset += len;
    }
    assert_eq!(decoded_c2s, vec![c1, c2, c3, c4]);
}

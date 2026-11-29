use jx2_protocol::{
    validate_c2s_frame, C2sExtendChat, C2sTongChatSend, ClientPacket, EncodePacket, PacketWriter,
    ProtocolDispatcher, ProtocolError, S2cChatChannel, S2cDynChannelSync, S2cNewTongHandler,
    ServerPacket,
};

fn parse_hex(hex: &str) -> Vec<u8> {
    hex.split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).expect("valid hex byte"))
        .collect()
}

fn encode_s2c(pkt: &ServerPacket) -> Vec<u8> {
    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).expect("encode s2c");
    writer.as_slice().to_vec()
}

fn encode_c2s(pkt: &ClientPacket) -> Vec<u8> {
    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).expect("encode c2s");
    writer.as_slice().to_vec()
}

#[test]
fn chat_fixtures_round_trip_byte_exact() {
    let mut dispatcher = ProtocolDispatcher::new();

    // 1. S2C 0x3d sub 3 — NotifyChannelID
    let f1 = parse_hex(
        "3d 2b 00 00 00 03 4e 65 61 72 62 79 00 00 00 00 \
         00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 \
         00 00 00 00 00 00 01 00 00 00 00 00",
    );
    let p1 = dispatcher.decode_s2c(&f1).expect("decode f1");
    assert_eq!(
        p1,
        ServerPacket::ChatChannel(S2cChatChannel::NotifyChannelId {
            channel_name: "Nearby".to_string(),
            channel_id: 1,
            cost: 0,
            flag: 0,
        })
    );
    assert_eq!(encode_s2c(&p1), f1);

    // 2. S2C 0x3d sub 8 — ChannelMessageArrival
    let f2 = parse_hex(
        "3d 33 00 00 00 08 ff ff ff ff 50 6c 61 79 65 72 \
         41 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 \
         00 00 00 00 00 00 00 00 00 00 01 00 00 00 05 48 \
         65 6c 6c 6f",
    );
    let p2 = dispatcher.decode_s2c(&f2).expect("decode f2");
    assert_eq!(
        p2,
        ServerPacket::ChatChannel(S2cChatChannel::ChannelMessage {
            sender: "PlayerA".to_string(),
            channel_id: 1,
            message: "Hello".to_string(),
        })
    );
    assert_eq!(encode_s2c(&p2), f2);

    // 3. S2C 0x3d sub 7 — MSNMessageArrival Whisper
    let f3 = parse_hex(
        "3d 2c 00 00 00 07 ff ff ff ff 50 6c 61 79 65 72 \
         42 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 \
         00 00 00 00 00 00 00 00 00 00 02 48 69",
    );
    let p3 = dispatcher.decode_s2c(&f3).expect("decode f3");
    assert_eq!(
        p3,
        ServerPacket::ChatChannel(S2cChatChannel::Whisper {
            sender: "PlayerB".to_string(),
            message: "Hi".to_string(),
        })
    );
    assert_eq!(encode_s2c(&p3), f3);

    // 4. S2C 0x67 sub 3 — DynChannel Say
    let f4 = parse_hex(
        "67 2c 00 00 00 00 03 07 00 50 6c 61 79 65 72 41 \
         00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 \
         00 00 00 00 00 00 00 00 00 02 00 59 6f",
    );
    let p4 = dispatcher.decode_s2c(&f4).expect("decode f4");
    assert_eq!(
        p4,
        ServerPacket::DynChannelSync(S2cDynChannelSync::Say {
            channel_id: 7,
            sender: "PlayerA".to_string(),
            message: "Yo".to_string(),
        })
    );
    assert_eq!(encode_s2c(&p4), f4);

    // 5. C2S 0x71 sub 8 — Standard Channel Send
    let f5 = parse_hex("71 16 00 00 00 08 ff ff ff ff 01 01 00 00 00 00 05 00 48 65 6c 6c 6f");
    let p5 = dispatcher.decode_c2s(&f5).expect("decode f5");
    assert_eq!(
        p5,
        ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
            channel_id: 1,
            cost: 0,
            flag: 0,
            message: "Hello".to_string(),
        })
    );
    assert_eq!(encode_c2s(&p5), f5);

    // 6. C2S 0x71 sub 7 — Whisper Send
    let f6 = parse_hex(
        "71 2c 00 00 00 07 ff ff ff ff 50 6c 61 79 65 72 \
         42 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 \
         00 00 00 00 00 00 00 00 00 00 02 48 69",
    );
    let p6 = dispatcher.decode_c2s(&f6).expect("decode f6");
    assert_eq!(
        p6,
        ClientPacket::ExtendChat(C2sExtendChat::Whisper {
            target: "PlayerB".to_string(),
            message: "Hi".to_string(),
        })
    );
    assert_eq!(encode_c2s(&p6), f6);

    // 7. C2S 0x71 sub 0x0a — DynChannel Say
    let f7 = parse_hex("71 0c 00 00 00 0a 02 07 00 02 00 59 6f");
    let p7 = dispatcher.decode_c2s(&f7).expect("decode f7");
    assert_eq!(
        p7,
        ClientPacket::ExtendChat(C2sExtendChat::DynChannelSay {
            channel_id: 7,
            message: "Yo".to_string(),
        })
    );
    assert_eq!(encode_c2s(&p7), f7);

    // 8. C2S 0x48 sub 0x12 — Tong Chat Send
    let f8 = parse_hex("48 0d 00 00 00 12 00 00 00 00 02 00 48 69");
    let p8 = dispatcher.decode_c2s(&f8).expect("decode f8");
    assert_eq!(
        p8,
        ClientPacket::TongChatSend(C2sTongChatSend {
            sub_channel: 0,
            message: "Hi".to_string(),
        })
    );
    assert_eq!(encode_c2s(&p8), f8);

    // Additional S2C & C2S chat sub-commands
    let extra_s2c = [
        ServerPacket::ChatChannel(S2cChatChannel::ChannelReceipt {
            status: 1,
            channel_id: 3,
            message: "Ok".to_string(),
        }),
        ServerPacket::ChatChannel(S2cChatChannel::WhisperReceipt {
            status: 2,
            target: "PlayerB".to_string(),
            message: "Hey".to_string(),
        }),
        ServerPacket::ChatChannel(S2cChatChannel::OfflineForwardStatus {
            mode: 1,
            target: "PlayerB".to_string(),
        }),
        ServerPacket::DynChannelSync(S2cDynChannelSync::Open {
            channel_id: 7,
            flag: 2,
            channel_name: "GuildHall".to_string(),
        }),
        ServerPacket::DynChannelSync(S2cDynChannelSync::Close { channel_id: 7 }),
        ServerPacket::NewTongHandler(S2cNewTongHandler::ChatArrival {
            reserved: [0x01, 0x02, 0x03, 0x04],
            sender: "PlayerA".to_string(),
            message: "TongMsg".to_string(),
        }),
    ];
    for pkt in &extra_s2c {
        let bytes = encode_s2c(pkt);
        let decoded = dispatcher.decode_s2c(&bytes).expect("decode extra s2c");
        assert_eq!(&decoded, pkt);
        assert_eq!(encode_s2c(&decoded), bytes);
    }

    let extra_c2s = [
        ClientPacket::ExtendChat(C2sExtendChat::SubscribeChannel {
            channel_name: "Nearby".to_string(),
        }),
        ClientPacket::ExtendChat(C2sExtendChat::ChannelCostToggle {
            channel_id: 1,
            param: 0,
        }),
    ];
    for pkt in &extra_c2s {
        let bytes = encode_c2s(pkt);
        let decoded = dispatcher.decode_c2s(&bytes).expect("decode extra c2s");
        assert_eq!(&decoded, pkt);
        assert_eq!(encode_c2s(&decoded), bytes);
    }
}

#[test]
fn chat_boundary_rejections() {
    let mut dispatcher = ProtocolDispatcher::new();

    // C2sTongChatSend rejects 65-byte message on encode and decode.
    let long_msg = "a".repeat(65);
    let err = encode_c2s_err(&ClientPacket::TongChatSend(C2sTongChatSend {
        sub_channel: 0,
        message: long_msg.clone(),
    }));
    assert_eq!(
        err,
        ProtocolError::PacketTooLarge {
            actual: 65,
            max: 64
        }
    );

    let mut raw_tong_65 = vec![0u8; 12 + 65];
    raw_tong_65[0] = 0x48;
    raw_tong_65[1..5].copy_from_slice(&((11 + 65) as u32).to_le_bytes());
    raw_tong_65[5] = 0x12;
    raw_tong_65[10..12].copy_from_slice(&65u16.to_le_bytes());
    raw_tong_65[12..].copy_from_slice(long_msg.as_bytes());
    assert_eq!(
        dispatcher.decode_c2s(&raw_tong_65),
        Err(ProtocolError::PacketTooLarge {
            actual: 65,
            max: 64
        })
    );

    // C2sTongChatSend rejects < 12 B frame.
    let mut short_tong = vec![0u8; 11];
    short_tong[0] = 0x48;
    short_tong[1..5].copy_from_slice(&10u32.to_le_bytes());
    short_tong[5] = 0x12;
    assert_eq!(
        dispatcher.decode_c2s(&short_tong),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x48,
            expected: 12,
            actual: 11,
        })
    );

    // validate_c2s_frame rejects non-zero upper 16 bits on 0x48 and 0x4b.
    for opcode in [0x48u8, 0x4b] {
        let mut frame = vec![0u8; 14];
        frame[0] = opcode;
        frame[1..5].copy_from_slice(&0x0001_000du32.to_le_bytes());
        assert_eq!(
            validate_c2s_frame(&frame),
            Err(ProtocolError::PacketTooLarge {
                actual: 0x0001_000d + 1,
                max: 65536,
            })
        );
    }

    // S2C 0x3d sub 12 rejects name_len == 0 and name_len == 32.
    let mut sub12_zero = vec![0u8; 9];
    sub12_zero[0] = 0x3d;
    sub12_zero[1..5].copy_from_slice(&8u32.to_le_bytes());
    sub12_zero[5] = 12;
    sub12_zero[6] = 0; // name_len == 0
    sub12_zero[7] = 1;
    assert_eq!(
        dispatcher.decode_s2c(&sub12_zero),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x3d,
            expected: 1,
            actual: 0,
        })
    );

    let mut sub12_32 = vec![0u8; 8 + 32];
    sub12_32[0] = 0x3d;
    sub12_32[1..5].copy_from_slice(&((7 + 32) as u32).to_le_bytes());
    sub12_32[5] = 12;
    sub12_32[6] = 32; // name_len == 32
    sub12_32[7] = 1;
    assert_eq!(
        dispatcher.decode_s2c(&sub12_32),
        Err(ProtocolError::LengthMismatch {
            opcode: 0x3d,
            expected: 31,
            actual: 32,
        })
    );

    // C2sExtendChat Whisper and ChannelSay reject > 255 B encoded message.
    let msg_256 = "b".repeat(256);
    assert_eq!(
        encode_c2s_err(&ClientPacket::ExtendChat(C2sExtendChat::Whisper {
            target: "PlayerB".to_string(),
            message: msg_256.clone(),
        })),
        ProtocolError::PacketTooLarge {
            actual: 256,
            max: 255
        }
    );
    assert_eq!(
        encode_c2s_err(&ClientPacket::ExtendChat(C2sExtendChat::ChannelSay {
            channel_id: 1,
            cost: 0,
            flag: 0,
            message: msg_256,
        })),
        ProtocolError::PacketTooLarge {
            actual: 256,
            max: 255
        }
    );
}

#[test]
fn player_show_chat_0x28_stays_distinct_from_chat_channel() {
    let mut dispatcher = ProtocolDispatcher::new();
    let msg = b"System notice\0";
    let total_len = 14 + msg.len();
    let mut frame = vec![0u8; total_len];
    frame[0] = 0x28;
    frame[1..5].copy_from_slice(&((total_len - 1) as u32).to_le_bytes());
    frame[5] = 9;
    frame[14..].copy_from_slice(msg);

    let pkt = dispatcher.decode_s2c(&frame).expect("decode 0x28");
    assert!(matches!(pkt, ServerPacket::PlayerShowChat(_)));
    assert!(!matches!(pkt, ServerPacket::ChatChannel(_)));
}

fn encode_c2s_err(pkt: &ClientPacket) -> ProtocolError {
    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).expect_err("expected encode error")
}

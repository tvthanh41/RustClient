use jx2_protocol::{
    C2sNotifyEnvelope, C2sOpcode, C2sPlayerSelectResult, C2sTeamCmd, DecodePacket, EncodePacket,
    GamePacket, PacketReader, PacketWriter, ProtocolError, S2cPlayerShowChat, S2cTeamSync,
    TeamSubCmd,
};

#[test]
fn test_player_show_chat_roundtrip() {
    let chat = S2cPlayerShowChat::new(
        1,          // Thế giới
        0xffff00ff, // Tím
        "Hệ thống: Chào mừng đại hiệp bước vào giang hồ!",
    );
    assert_eq!(chat.opcode(), 0x28);

    let mut writer = PacketWriter::new();
    chat.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    let msg_bytes = jx2_data::utf8_to_tcvn3(&chat.msg);
    let expected_len = S2cPlayerShowChat::HEADER_SIZE + msg_bytes.len();
    assert_eq!(bytes.len(), expected_len);
    assert_eq!(bytes[0], 0x28);

    let w_len = u16::from_le_bytes([bytes[1], bytes[2]]) as usize;
    assert_eq!(w_len + 1, expected_len);
    assert_eq!(bytes[3], 1); // Channel
    assert_eq!(&bytes[6..10], &0xffff00ffu32.to_le_bytes()); // Color

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cPlayerShowChat::decode(&mut reader).unwrap();
    assert_eq!(decoded.channel, chat.channel);
    assert_eq!(decoded.color, chat.color);
    assert_eq!(decoded.msg, chat.msg);
    assert!(reader.is_empty());

    // Test empty message
    let empty_chat = S2cPlayerShowChat::new(0, 0xffffffff, "");
    let mut writer = PacketWriter::new();
    empty_chat.encode(&mut writer).unwrap();
    let empty_bytes = writer.freeze();
    assert_eq!(empty_bytes.len(), 14);
    let mut reader = PacketReader::new(&empty_bytes);
    let decoded_empty = S2cPlayerShowChat::decode(&mut reader).unwrap();
    assert_eq!(decoded_empty.msg, "");
}

#[test]
fn test_team_command_all_subcmds() {
    for raw_sub in 0..=12u8 {
        let sub = TeamSubCmd::try_from(raw_sub).expect("Valid subcmd 0..=12");
        let cmd = C2sTeamCmd::new(sub, 5001 + raw_sub as i32, 1);
        assert_eq!(cmd.opcode(), 0x2a);
        assert_eq!(C2sTeamCmd::PACKET_SIZE, 10);

        let mut writer = PacketWriter::new();
        cmd.encode(&mut writer).unwrap();
        let bytes = writer.freeze();

        assert_eq!(bytes.len(), 10);
        assert_eq!(bytes[0], 0x2a);
        assert_eq!(bytes[1], raw_sub);
        assert_eq!(&bytes[2..6], &(5001 + raw_sub as i32).to_le_bytes());
        assert_eq!(&bytes[6..10], &1i32.to_le_bytes());

        let mut reader = PacketReader::new(&bytes);
        let decoded = C2sTeamCmd::decode(&mut reader).unwrap();
        assert_eq!(decoded, cmd);
        assert!(reader.is_empty());
    }

    // Test invalid subcmd (> 12)
    let invalid_bytes = vec![0x2au8, 13, 0, 0, 0, 0, 0, 0, 0, 0];
    let mut reader = PacketReader::new(&invalid_bytes);
    assert_eq!(
        C2sTeamCmd::decode(&mut reader),
        Err(ProtocolError::InvalidSubOpcode {
            opcode: 0x2a,
            sub_opcode: 13,
        })
    );
}

#[test]
fn test_team_helpers() {
    let create = C2sTeamCmd::create_team();
    assert_eq!(create.sub_cmd, TeamSubCmd::CreateTeam);

    let invite = C2sTeamCmd::invite_player(12345);
    assert_eq!(invite.sub_cmd, TeamSubCmd::InviteJoin);
    assert_eq!(invite.param1, 12345);

    let apply = C2sTeamCmd::apply_to_team(67890);
    assert_eq!(apply.sub_cmd, TeamSubCmd::ApplyJoin);
    assert_eq!(apply.param1, 67890);

    let reply = C2sTeamCmd::reply_invite(12345, true);
    assert_eq!(reply.sub_cmd, TeamSubCmd::ReplyInvite);
    assert_eq!(reply.param2, 1);

    let leave = C2sTeamCmd::leave_team();
    assert_eq!(leave.sub_cmd, TeamSubCmd::LeaveTeam);
}

#[test]
fn test_team_sync_roundtrip() {
    let payload = vec![0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08];
    let sync = S2cTeamSync::new(1, 4, 0, 2, payload.clone());
    assert_eq!(sync.opcode(), 0x39);

    let mut writer = PacketWriter::new();
    sync.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 7 + payload.len());
    assert_eq!(bytes[0], 0x39);
    assert_eq!(bytes[3], 1); // team_state
    assert_eq!(bytes[4], 4); // member_count
    assert_eq!(bytes[5], 0); // leader_idx
    assert_eq!(bytes[6], 2); // pickup_mode
    assert_eq!(&bytes[7..], &payload[..]);

    let mut reader = PacketReader::new(&bytes);
    let decoded = S2cTeamSync::decode(&mut reader).unwrap();
    assert_eq!(decoded, sync);
    assert!(reader.is_empty());
}

#[test]
fn test_player_select_result_6_bytes() {
    let select = C2sPlayerSelectResult::new(2, 987654);
    assert_eq!(select.opcode(), 0x65);
    assert_eq!(C2sPlayerSelectResult::PACKET_SIZE, 6);

    let mut writer = PacketWriter::new();
    select.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 6);
    assert_eq!(bytes[0], 0x65);
    assert_eq!(bytes[1], 2);
    assert_eq!(&bytes[2..6], &987654u32.to_le_bytes());

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sPlayerSelectResult::decode(&mut reader).unwrap();
    assert_eq!(decoded, select);
    assert!(reader.is_empty());
}

#[test]
fn test_notify_envelope_small_and_big() {
    // 1. Standard Notify (0x26)
    let payload_small = vec![0x11, 0x22, 0x33];
    let notify = C2sNotifyEnvelope::standard(5, payload_small.clone());
    assert_eq!(notify.opcode(), C2sOpcode::Notify as u8);

    let mut writer = PacketWriter::new();
    notify.encode(&mut writer).unwrap();
    let bytes = writer.freeze();

    assert_eq!(bytes.len(), 2 + payload_small.len());
    assert_eq!(bytes[0], 0x26);
    assert_eq!(bytes[1], 5);
    assert_eq!(&bytes[2..], &payload_small[..]);

    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sNotifyEnvelope::decode(&mut reader).unwrap();
    assert_eq!(decoded, notify);
    assert!(reader.is_empty());

    // 2. NotifyBig (0x55)
    let payload_big = vec![0xaa; 120];
    let notify_big = C2sNotifyEnvelope::big(18, payload_big.clone());
    assert_eq!(notify_big.opcode(), C2sOpcode::NotifyBig as u8);

    let mut writer = PacketWriter::new();
    notify_big.encode(&mut writer).unwrap();
    let bytes_big = writer.freeze();

    assert_eq!(bytes_big.len(), 4 + payload_big.len());
    assert_eq!(bytes_big[0], 0x55);
    let w_len = u16::from_le_bytes([bytes_big[1], bytes_big[2]]) as usize;
    assert_eq!(w_len + 1, 4 + payload_big.len());
    assert_eq!(bytes_big[3], 18);
    assert_eq!(&bytes_big[4..], &payload_big[..]);

    let mut reader = PacketReader::new(&bytes_big);
    let decoded_big = C2sNotifyEnvelope::decode(&mut reader).unwrap();
    assert_eq!(decoded_big, notify_big);
    assert!(reader.is_empty());
}


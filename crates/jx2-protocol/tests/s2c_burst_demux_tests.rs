use jx2_protocol::{
    split_s2c_tcp_frame, DecodePacket, PacketReader, ProtocolError, S2cPlayerNormalSync,
};

const ENTER_WORLD_FRAME1: &[u8] = include_bytes!("fixtures/enter_world_frame1.bin");
const ENTER_WORLD_FRAME2: &[u8] = include_bytes!("fixtures/enter_world_frame2.bin");
const ENTER_WORLD_FRAME3: &[u8] = include_bytes!("fixtures/enter_world_frame3.bin");

#[test]
fn splits_enter_world_frame1_all_41_subpackets() {
    assert_eq!(ENTER_WORLD_FRAME1.len(), 6464);

    let split = split_s2c_tcp_frame(ENTER_WORLD_FRAME1);
    assert_eq!(split.error, None);
    assert_eq!(split.unconsumed_offset, 6464);
    assert_eq!(split.packets.len(), 41);

    assert_eq!(split.packets[0][0], 0x22);
    assert_eq!(split.packets[0].len(), 14);

    assert_eq!(split.packets[1][0], 0x23);
    assert_eq!(split.packets[1].len(), 273);

    let item_syncs: Vec<&&[u8]> = split.packets.iter().filter(|p| p[0] == 0x31).collect();
    assert_eq!(item_syncs.len(), 7);
    assert!(item_syncs.iter().all(|p| p.len() == 97));

    let mut reader = PacketReader::new(split.packets[1]);
    let player = S2cPlayerNormalSync::decode(&mut reader)
        .expect("subpacket #2 (S2C 0x23) should decode as S2cPlayerNormalSync");
    assert_eq!(player.player_id, 0x0000_b52e);
}

#[test]
fn splits_enter_world_frame2_sync_end() {
    assert_eq!(ENTER_WORLD_FRAME2, &[0x21]);

    let split = split_s2c_tcp_frame(ENTER_WORLD_FRAME2);
    assert_eq!(split.error, None);
    assert_eq!(split.unconsumed_offset, 1);
    assert_eq!(split.packets, vec![&[0x21u8][..]]);
}

#[test]
fn splits_enter_world_frame3_all_55_subpackets() {
    assert_eq!(ENTER_WORLD_FRAME3.len(), 626);

    let split = split_s2c_tcp_frame(ENTER_WORLD_FRAME3);
    assert_eq!(split.error, None);
    assert_eq!(split.unconsumed_offset, 626);
    assert_eq!(split.packets.len(), 55);
}

#[test]
fn opcode_0x3c_breaks_cleanly_leaving_trailing_bytes() {
    let mut frame = vec![0x21];
    frame.push(0x3c);
    frame.extend_from_slice(&[0xaa; 22]);
    frame.extend_from_slice(&[0x21, 0x21]);

    let split = split_s2c_tcp_frame(&frame);
    assert_eq!(split.error, None);
    assert_eq!(split.unconsumed_offset, 24);
    assert_eq!(split.packets.len(), 2);
    assert_eq!(split.packets[0], &[0x21]);
    assert_eq!(split.packets[1].len(), 23);
    assert_eq!(split.packets[1][0], 0x3c);
}

#[test]
fn opcode_0x8a_breaks_cleanly_leaving_trailing_bytes() {
    let mut frame = vec![0x21];
    frame.push(0x8a);
    frame.extend_from_slice(&[0xbb; 9]);
    frame.extend_from_slice(&[0x21, 0x21]);

    let split = split_s2c_tcp_frame(&frame);
    assert_eq!(split.error, None);
    assert_eq!(split.unconsumed_offset, 11);
    assert_eq!(split.packets.len(), 2);
    assert_eq!(split.packets[0], &[0x21]);
    assert_eq!(split.packets[1].len(), 10);
    assert_eq!(split.packets[1][0], 0x8a);
}

#[test]
fn truncated_0x3c_and_0x8a_report_unexpected_eof() {
    let mut frame_3c = vec![0x21, 0x3c];
    frame_3c.extend_from_slice(&[0u8; 9]); // 10 of 23 bytes
    let split_3c = split_s2c_tcp_frame(&frame_3c);
    assert_eq!(split_3c.packets, vec![&[0x21u8][..]]);
    assert_eq!(split_3c.unconsumed_offset, 1);
    assert_eq!(
        split_3c.error,
        Some(ProtocolError::UnexpectedEof {
            expected: 23,
            actual: 10,
        })
    );

    let mut frame_8a = vec![0x21, 0x8a];
    frame_8a.extend_from_slice(&[0u8; 4]); // 5 of 10 bytes
    let split_8a = split_s2c_tcp_frame(&frame_8a);
    assert_eq!(split_8a.packets, vec![&[0x21u8][..]]);
    assert_eq!(split_8a.unconsumed_offset, 1);
    assert_eq!(
        split_8a.error,
        Some(ProtocolError::UnexpectedEof {
            expected: 10,
            actual: 5,
        })
    );
}

#[test]
fn truncated_fixed_tail_preserves_prior_packets() {
    let mut frame = vec![0x21];
    frame.extend_from_slice(&[0x22, 0x01, 0x02, 0x03, 0x04]); // 5 of 14 bytes

    let split = split_s2c_tcp_frame(&frame);
    assert_eq!(split.packets, vec![&[0x21u8][..]]);
    assert_eq!(split.unconsumed_offset, 1);
    assert_eq!(
        split.error,
        Some(ProtocolError::UnexpectedEof {
            expected: 14,
            actual: 5,
        })
    );
}

#[test]
fn truncated_variable_header_and_body_preserve_prior_packets() {
    let header_truncated = [0x21, 0x31, 0x10, 0x00]; // 3 of 5 header bytes
    let split_hdr = split_s2c_tcp_frame(&header_truncated);
    assert_eq!(split_hdr.packets, vec![&[0x21u8][..]]);
    assert_eq!(split_hdr.unconsumed_offset, 1);
    assert_eq!(
        split_hdr.error,
        Some(ProtocolError::UnexpectedEof {
            expected: 5,
            actual: 3,
        })
    );

    let mut body_truncated = vec![0x21, 0x31];
    body_truncated.extend_from_slice(&20u32.to_le_bytes()); // total_len = 21
    body_truncated.extend_from_slice(&[0u8; 5]); // only 10 bytes available
    let split_body = split_s2c_tcp_frame(&body_truncated);
    assert_eq!(split_body.packets, vec![&[0x21u8][..]]);
    assert_eq!(split_body.unconsumed_offset, 1);
    assert_eq!(
        split_body.error,
        Some(ProtocolError::UnexpectedEof {
            expected: 21,
            actual: 10,
        })
    );
}

#[test]
fn variable_packet_with_w_len_below_4_returns_length_mismatch() {
    for w_len in 0u32..4 {
        let mut frame = vec![0x21, 0x31];
        frame.extend_from_slice(&w_len.to_le_bytes());
        frame.extend_from_slice(&[0u8; 8]);

        let split = split_s2c_tcp_frame(&frame);
        assert_eq!(split.packets, vec![&[0x21u8][..]]);
        assert_eq!(split.unconsumed_offset, 1);
        assert_eq!(
            split.error,
            Some(ProtocolError::LengthMismatch {
                opcode: 0x31,
                expected: 5,
                actual: (w_len + 1) as usize,
            })
        );
    }
}

#[test]
fn unknown_opcode_and_empty_frame_behavior() {
    let empty = split_s2c_tcp_frame(&[]);
    assert!(empty.packets.is_empty());
    assert_eq!(empty.unconsumed_offset, 0);
    assert_eq!(empty.error, None);

    let unknown = split_s2c_tcp_frame(&[0x21, 0xe6, 0x00, 0x00, 0x00, 0x00]);
    assert_eq!(unknown.packets, vec![&[0x21u8][..]]);
    assert_eq!(unknown.unconsumed_offset, 1);
    assert_eq!(unknown.error, Some(ProtocolError::UnknownS2cOpcode(0xe6)));
}

use jx2_protocol::{
    C2sNpcCommandSync, DecodePacket, DecodedAttackCommand, EncodePacket, NpcCommandKind,
    PacketReader, PacketWriter, S2cNpcCommandSync, WireAttackTarget,
};

fn roundtrip_c2s(pkt: &C2sNpcCommandSync) -> (Vec<u8>, C2sNpcCommandSync) {
    let mut writer = PacketWriter::new();
    pkt.encode(&mut writer).expect("encode C2sNpcCommandSync");
    let bytes = writer.into_bytes_mut().to_vec();
    let mut reader = PacketReader::new(&bytes);
    let decoded = C2sNpcCommandSync::decode(&mut reader).expect("decode C2sNpcCommandSync");
    assert_eq!(reader.remaining(), 0);
    (bytes, decoded)
}

#[test]
fn c2s_attack_roundtrips_all_three_target_forms_in_26_bytes() {
    let cases = [
        (
            WireAttackTarget::EntityId(0x1234_5678),
            -1_i32,
            0x1234_5678_i32,
        ),
        (
            WireAttackTarget::GroundMps {
                x: 51_200,
                y: 102_400,
            },
            51_200_i32,
            102_400_i32,
        ),
        (WireAttackTarget::CursorToken(42), -2_i32, 42_i32),
    ];

    for (target, expected_x, expected_y) in cases {
        let pkt = C2sNpcCommandSync::attack(0x012B, 10, target, 0x0102_0304, -55);
        assert_eq!(pkt.wire_size(), 26);
        assert_eq!(pkt.w_length(), 25);

        let (bytes, decoded) = roundtrip_c2s(&pkt);
        assert_eq!(bytes.len(), 26);
        assert_eq!(bytes[0], 0x23);
        assert_eq!(u16::from_le_bytes([bytes[1], bytes[2]]), 25);
        assert_eq!(bytes[5], 3);
        assert_eq!(
            i32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]),
            expected_x
        );
        assert_eq!(
            i32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]),
            expected_y
        );
        assert_eq!(
            i32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]),
            (10_i32 << 16) | 0x012B
        );
        assert_eq!(decoded, pkt);
        assert_eq!(
            decoded.decode_attack(),
            Some(DecodedAttackCommand {
                cmd_kind: NpcCommandKind::Attack,
                skill_id: 0x012B,
                skill_level: 10,
                target,
                param4: 0x0102_0304,
                param5: -55,
            })
        );
    }
}

#[test]
fn c2s_non_attack_keeps_18_bytes_and_returns_none_from_decode_attack() {
    let move_pkt = C2sNpcCommandSync::new(NpcCommandKind::MoveTo, 1000, 2000, 0, 0, 0);
    assert_eq!(move_pkt.wire_size(), 18);
    assert_eq!(move_pkt.w_length(), 17);
    assert_eq!(move_pkt.decode_attack(), None);
}

#[test]
fn s2c_decode_attack_handles_attack_attack2_and_local_walk_rewrite() {
    let attack = S2cNpcCommandSync {
        npc_id: 9001,
        cmd_kind: NpcCommandKind::Attack,
        param_x: -1,
        param_y: 77,
        param_z: (12 << 16) | 305,
        extra: 0,
        skill_params: Some((0x1122_3344, 99)),
    };
    assert_eq!(
        attack.decode_attack(),
        Some(DecodedAttackCommand {
            cmd_kind: NpcCommandKind::Attack,
            skill_id: 305,
            skill_level: 12,
            target: WireAttackTarget::EntityId(77),
            param4: 0x1122_3344,
            param5: 99,
        })
    );

    let attack2 = S2cNpcCommandSync {
        npc_id: 9002,
        cmd_kind: NpcCommandKind::Attack2,
        param_x: 32_000,
        param_y: 64_000,
        param_z: (5 << 16) | 412,
        extra: 1,
        skill_params: Some((10, 20)),
    };
    assert_eq!(
        attack2.decode_attack(),
        Some(DecodedAttackCommand {
            cmd_kind: NpcCommandKind::Attack2,
            skill_id: 412,
            skill_level: 5,
            target: WireAttackTarget::GroundMps {
                x: 32_000,
                y: 64_000,
            },
            param4: 10,
            param5: 20,
        })
    );

    // Local Walk (`0x05`) with `param_x == -1` stores level in bits 24..31 (0x0049eced).
    let local_walk_attack = S2cNpcCommandSync {
        npc_id: 9003,
        cmd_kind: NpcCommandKind::Walk,
        param_x: -1,
        param_y: 555,
        param_z: (9 << 24) | 188,
        extra: 0,
        skill_params: None,
    };
    assert_eq!(
        local_walk_attack.decode_attack(),
        Some(DecodedAttackCommand {
            cmd_kind: NpcCommandKind::Walk,
            skill_id: 188,
            skill_level: 9,
            target: WireAttackTarget::EntityId(555),
            param4: 0,
            param5: 0,
        })
    );

    // Normal Walk (`param_x != -1`) and non-attack commands must return None.
    let normal_walk = S2cNpcCommandSync {
        npc_id: 9004,
        cmd_kind: NpcCommandKind::Walk,
        param_x: 12_345,
        param_y: 67_890,
        param_z: 0,
        extra: 0,
        skill_params: None,
    };
    assert_eq!(normal_walk.decode_attack(), None);

    let idle = S2cNpcCommandSync {
        npc_id: 9005,
        cmd_kind: NpcCommandKind::Idle,
        param_x: -1,
        param_y: 0,
        param_z: 0,
        extra: 0,
        skill_params: None,
    };
    assert_eq!(idle.decode_attack(), None);
}

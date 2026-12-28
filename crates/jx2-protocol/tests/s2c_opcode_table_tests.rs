use jx2_protocol::opcode::{s2c_protocol_size, s2c_spec_for_opcode, G_N_S2C_PROTOCOL_SIZE};
use jx2_protocol::{
    inspect_s2c_frame_len, validate_s2c_frame, PacketLengthSpec, ProtocolDispatcher, ProtocolError,
    S2cActiveOpaquePacket, S2cInteractiveCleanSync, S2cInteractiveRequest, S2cOpcode,
    S2cSpecialCaseFrame, S2cUnusedNullSlot, ServerPacket,
};

#[test]
fn s2c_protocol_size_table_covers_all_141_opcodes() {
    assert_eq!(G_N_S2C_PROTOCOL_SIZE.len(), 141);

    for opcode in 0x00u8..=0x1f {
        assert_eq!(s2c_protocol_size(opcode), None);
        assert_eq!(s2c_spec_for_opcode(opcode), None);
    }

    for opcode in 0x20u8..=0xac {
        let raw_size = s2c_protocol_size(opcode)
            .unwrap_or_else(|| panic!("opcode {opcode:#04x} missing from G_N_S2C_PROTOCOL_SIZE"));
        assert!(
            raw_size == -1 || raw_size > 0,
            "opcode {opcode:#04x} has invalid table size {raw_size}"
        );
        let spec = s2c_spec_for_opcode(opcode)
            .unwrap_or_else(|| panic!("opcode {opcode:#04x} failed to resolve spec"));
        match raw_size {
            -1 => assert!(
                matches!(spec, PacketLengthSpec::VariableU32AtOffset1 { .. }),
                "opcode {opcode:#04x}: expected VariableU32AtOffset1, got {spec:?}"
            ),
            sz => assert_eq!(
                spec,
                PacketLengthSpec::Fixed(sz as usize),
                "opcode {opcode:#04x}: fixed size mismatch"
            ),
        }
    }

    for opcode in 0xadu8..=0xff {
        assert_eq!(s2c_protocol_size(opcode), None);
        assert_eq!(s2c_spec_for_opcode(opcode), None);
        assert!(S2cOpcode::try_from(opcode).is_err());
    }
}

#[test]
fn every_s2c_opcode_variant_agrees_with_size_table_and_preserves_custom_bounds() {
    for opcode in 0x00u8..=0xff {
        let Ok(variant) = S2cOpcode::try_from(opcode) else {
            continue;
        };
        assert!(
            (0x20..=0xac).contains(&opcode),
            "S2cOpcode::{variant:?} ({opcode:#04x}) is outside 0x20..=0xac"
        );
        let table_size = G_N_S2C_PROTOCOL_SIZE[(opcode - 0x20) as usize];
        let variant_spec = variant.length_spec();
        assert_eq!(
            s2c_spec_for_opcode(opcode),
            Some(variant_spec),
            "s2c_spec_for_opcode must prefer S2cOpcode::length_spec for {opcode:#04x}"
        );
        match variant_spec {
            PacketLengthSpec::Fixed(n) => assert_eq!(
                table_size, n as i32,
                "S2cOpcode::{variant:?} ({opcode:#04x}): Fixed({n}) != table {table_size}"
            ),
            PacketLengthSpec::VariableU32AtOffset1 { .. } => assert_eq!(
                table_size, -1,
                "S2cOpcode::{variant:?} ({opcode:#04x}): VariableU32AtOffset1 != table {table_size}"
            ),
            other => panic!("S2cOpcode::{variant:?} ({opcode:#04x}): unexpected spec {other:?}"),
        }
    }

    // Known variable variants must retain their tighter min/max bounds over the table fallback.
    assert_eq!(
        s2c_spec_for_opcode(0x24),
        Some(PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 300,
            max_size: 2048,
        })
    );
    assert_eq!(
        s2c_spec_for_opcode(0x31),
        Some(PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 97,
            max_size: 512,
        })
    );
    assert_eq!(
        s2c_spec_for_opcode(0x62),
        Some(PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 6,
            max_size: 8192,
        })
    );
}

#[test]
fn eight_remediated_s2c_opcodes_match_z_unpacked_evidence() {
    let var_default = PacketLengthSpec::VariableU32AtOffset1 {
        min_size: 5,
        max_size: 65536,
    };

    assert_eq!(S2cOpcode::try_from(0x60), Ok(S2cOpcode::SyncFrame));
    assert_eq!(S2cOpcode::SyncFrame.name(), "S2C_SyncFrame");

    assert_eq!(
        S2cOpcode::PlayerFactionSync.length_spec(),
        PacketLengthSpec::Fixed(2)
    );
    assert_eq!(
        S2cOpcode::SyncFrame.length_spec(),
        PacketLengthSpec::Fixed(5)
    );
    assert_eq!(S2cOpcode::Unverified0x61.length_spec(), var_default);
    assert_eq!(S2cOpcode::Unverified0x63.length_spec(), var_default);
    assert_eq!(
        S2cOpcode::SystemMessageFormat2.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 9,
            max_size: 4096,
        }
    );
    assert_eq!(
        S2cOpcode::SystemMessageParam.length_spec(),
        PacketLengthSpec::Fixed(135)
    );
    assert_eq!(
        S2cOpcode::Unverified0x68.length_spec(),
        PacketLengthSpec::Fixed(2)
    );
    assert_eq!(
        S2cOpcode::LifeSkillRecipeAdd.length_spec(),
        PacketLengthSpec::Fixed(5)
    );

    // Frame validation accepts the corrected sizes.
    assert_eq!(validate_s2c_frame(&[0x41; 2]), Ok(2));
    assert_eq!(validate_s2c_frame(&[0x60; 5]), Ok(5));
    assert_eq!(validate_s2c_frame(&[0x66; 135]), Ok(135));
    assert_eq!(validate_s2c_frame(&[0x68; 2]), Ok(2));
    assert_eq!(validate_s2c_frame(&[0x69; 5]), Ok(5));

    for &op in &[0x61u8, 0x63, 0x64] {
        let mut frame = vec![0u8; 12];
        frame[0] = op;
        frame[1..5].copy_from_slice(&11u32.to_le_bytes());
        assert_eq!(validate_s2c_frame(&frame), Ok(12));
        assert_eq!(inspect_s2c_frame_len(&frame), Ok(12));
    }

    // Fabricated 0xe6 PingResponse is removed and rejected.
    assert_eq!(
        S2cOpcode::try_from(0xe6),
        Err(ProtocolError::UnknownS2cOpcode(0xe6))
    );
    assert_eq!(
        validate_s2c_frame(&[0xe6; 5]),
        Err(ProtocolError::UnknownS2cOpcode(0xe6))
    );
}

#[test]
fn table_only_s2c_opcodes_validate_and_dispatch_as_raw_unknown() {
    let mut dispatcher = ProtocolDispatcher::new();

    // Fixed-length opcodes observed in live capture / z_unpacked.exe
    for &(op, len) in &[
        (0x30u8, 7usize),
        (0x3c, 23),
        (0x4e, 6),
        (0x52, 6),
        (0x54, 9),
        (0x56, 1),
        (0x5f, 7),
        (0xac, 101),
    ] {
        assert_eq!(s2c_spec_for_opcode(op), Some(PacketLengthSpec::Fixed(len)));
        let mut raw = vec![0xabu8; len];
        raw[0] = op;
        assert_eq!(validate_s2c_frame(&raw), Ok(len));
        assert_eq!(inspect_s2c_frame_len(&raw), Ok(len));
        let expected = match op {
            0x3c => ServerPacket::SpecialCaseFrame(S2cSpecialCaseFrame {
                opcode: op,
                payload: raw[1..].to_vec(),
            }),
            0x52 => ServerPacket::InteractiveRequest(S2cInteractiveRequest {
                action_id: 0xab,
                requester_id: 0xabab_abab,
            }),
            0x54 => ServerPacket::InteractiveCleanSync(S2cInteractiveCleanSync {
                id1: 0xabab_abab,
                id2: 0xabab_abab,
            }),
            _ => ServerPacket::ActiveOpaque(S2cActiveOpaquePacket {
                opcode: op,
                is_variable: false,
                payload: raw[1..].to_vec(),
            }),
        };
        assert_eq!(dispatcher.decode_s2c(&raw).unwrap(), expected);
    }

    // Variable table-only opcodes (e.g. 0x3f, 0x6f) use u32 wLength at +0x01 (+1)
    for &op in &[0x3fu8, 0x6f] {
        let mut raw = vec![0u8; 9];
        raw[0] = op;
        raw[1..5].copy_from_slice(&8u32.to_le_bytes());
        assert_eq!(validate_s2c_frame(&raw), Ok(9));
        assert_eq!(inspect_s2c_frame_len(&raw), Ok(9));
        assert_eq!(
            dispatcher.decode_s2c(&raw).unwrap(),
            ServerPacket::UnusedNullSlot(S2cUnusedNullSlot {
                opcode: op,
                payload: raw[5..].to_vec(),
            })
        );
    }

    assert_eq!(dispatcher.stats().unknown_s2c_opcodes, 0);
    assert_eq!(dispatcher.stats().error_count, 0);

    assert_eq!(dispatcher.decode_s2c(&[]), Err(ProtocolError::EmptyPacket));
    assert_eq!(
        dispatcher.decode_s2c(&[0xe6; 5]),
        Err(ProtocolError::UnknownS2cOpcode(0xe6))
    );
    assert_eq!(dispatcher.stats().error_count, 2);
}

#[test]
fn sync_frame_0x60_round_trips_as_typed_packet() {
    let mut dispatcher = ProtocolDispatcher::new();
    let packet = ServerPacket::SyncFrame { frame: 0x0102_0304 };
    let frame = dispatcher.encode_s2c(&packet).expect("encode").to_vec();
    assert_eq!(frame, vec![0x60, 0x04, 0x03, 0x02, 0x01]);
    assert_eq!(dispatcher.decode_s2c(&frame).expect("decode"), packet);
}

#[test]
fn life_skill_recipe_opcodes_match_evidence_sizes() {
    assert_eq!(S2cOpcode::try_from(0x69), Ok(S2cOpcode::LifeSkillRecipeAdd));
    assert_eq!(
        S2cOpcode::LifeSkillRecipeAdd.name(),
        "S2C_LifeSkillRecipeAdd"
    );
    assert_eq!(
        S2cOpcode::try_from(0x6a),
        Ok(S2cOpcode::LifeSkillRecipeRemove)
    );
    assert_eq!(
        S2cOpcode::LifeSkillRecipeRemove.name(),
        "S2C_LifeSkillRecipeRemove"
    );
}

#[test]
fn all_141_s2c_slots_have_typed_opcode_variants() {
    for op in 0x20u8..=0xac {
        let v = S2cOpcode::try_from(op).unwrap_or_else(|e| panic!("opcode {op:#04x}: {e}"));
        assert_eq!(u8::from(v), op);
        assert!(!v.name().is_empty(), "opcode {op:#04x} has empty name");
    }

    assert_eq!(
        S2cOpcode::try_from(0x1f),
        Err(ProtocolError::UnknownS2cOpcode(0x1f))
    );
    assert_eq!(
        S2cOpcode::try_from(0xad),
        Err(ProtocolError::UnknownS2cOpcode(0xad))
    );

    let var_default = PacketLengthSpec::VariableU32AtOffset1 {
        min_size: 5,
        max_size: 65536,
    };

    for (op, expected) in [
        (0x3f, S2cOpcode::UnusedNullSlot0x3f),
        (0x5a, S2cOpcode::UnusedNullSlot0x5a),
        (0x6f, S2cOpcode::UnusedNullSlot0x6f),
    ] {
        assert_eq!(S2cOpcode::try_from(op), Ok(expected));
        assert_eq!(expected.length_spec(), var_default);
    }

    assert_eq!(S2cOpcode::try_from(0x6b), Ok(S2cOpcode::BinaryNoOp0x6b));
    assert_eq!(
        S2cOpcode::BinaryNoOp0x6b.length_spec(),
        PacketLengthSpec::Fixed(11)
    );

    assert_eq!(S2cOpcode::try_from(0x3c), Ok(S2cOpcode::SpecialCase0x3c));
    assert_eq!(
        S2cOpcode::SpecialCase0x3c.length_spec(),
        PacketLengthSpec::Fixed(23)
    );
    assert_eq!(S2cOpcode::try_from(0x8a), Ok(S2cOpcode::SpecialCase0x8a));
    assert_eq!(
        S2cOpcode::SpecialCase0x8a.length_spec(),
        PacketLengthSpec::Fixed(10)
    );

    assert_eq!(S2cOpcode::try_from(0x7b), Ok(S2cOpcode::TimerStateSync0x7b));
    assert_eq!(
        S2cOpcode::TimerStateSync0x7b.length_spec(),
        PacketLengthSpec::Fixed(1)
    );
    assert_eq!(S2cOpcode::try_from(0x97), Ok(S2cOpcode::TimerStateSync0x97));
    assert_eq!(
        S2cOpcode::TimerStateSync0x97.length_spec(),
        PacketLengthSpec::Fixed(1)
    );

    for (op, expected, size) in [
        (0x52, S2cOpcode::InteractiveRequest, 6),
        (0x53, S2cOpcode::InteractiveResponse, 11),
        (0x54, S2cOpcode::InteractiveCleanSync, 9),
        (0x7d, S2cOpcode::InteractiveFlagSync, 9),
    ] {
        assert_eq!(S2cOpcode::try_from(op), Ok(expected));
        assert_eq!(expected.length_spec(), PacketLengthSpec::Fixed(size));
    }

    assert_eq!(S2cOpcode::try_from(0xa6), Ok(S2cOpcode::MailOperation));
    assert_eq!(
        S2cOpcode::MailOperation.length_spec(),
        PacketLengthSpec::VariableU32AtOffset1 {
            min_size: 6,
            max_size: 4096,
        }
    );
}

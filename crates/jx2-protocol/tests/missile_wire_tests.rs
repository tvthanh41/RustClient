use jx2_protocol::{
    MissileSyncPhase, ProtocolDispatcher, ProtocolError, S2cMissileRemove, S2cMissileStateSync,
    S2cMissileSync, S2cOpcode, ServerPacket,
};

#[test]
fn missile_dispatcher_checks_phase_size_and_wire_id() {
    let mut dispatcher = ProtocolDispatcher::new();

    for (phase, phase_byte) in [
        (MissileSyncPhase::Fly, 1u8),
        (MissileSyncPhase::Collision, 2u8),
        (MissileSyncPhase::Vanish, 3u8),
    ] {
        let pkt = S2cMissileSync {
            phase,
            skill_level: 7,
            skill_id: 0x0245,
            mps_x: 51_200,
            mps_y: -102_400,
            missile_id: 0x1122_3344,
            launcher_dw_id: 0x5566_7788,
        };

        let mut expected_wire = Vec::with_capacity(21);
        expected_wire.push(S2cOpcode::MissileSync as u8);
        expected_wire.push(phase_byte);
        expected_wire.push(7);
        expected_wire.extend_from_slice(&0x0245u16.to_le_bytes());
        expected_wire.extend_from_slice(&51_200i32.to_le_bytes());
        expected_wire.extend_from_slice(&(-102_400i32).to_le_bytes());
        expected_wire.extend_from_slice(&0x1122_3344u32.to_le_bytes());
        expected_wire.extend_from_slice(&0x5566_7788u32.to_le_bytes());
        assert_eq!(expected_wire.len(), 21);

        let encoded = dispatcher
            .encode_s2c(&ServerPacket::MissileSync(pkt))
            .expect("encode S2cMissileSync");
        assert_eq!(encoded.as_ref(), expected_wire.as_slice());

        let decoded = dispatcher
            .decode_s2c(&expected_wire)
            .expect("decode S2cMissileSync");
        assert_eq!(decoded, ServerPacket::MissileSync(pkt));
    }

    let remove_pkt = S2cMissileRemove {
        missile_id: 0xdead_beef,
    };
    let mut expected_remove_wire = vec![S2cOpcode::MissileRemove as u8];
    expected_remove_wire.extend_from_slice(&0xdead_beefu32.to_le_bytes());
    assert_eq!(expected_remove_wire.len(), 5);

    let encoded_remove = dispatcher
        .encode_s2c(&ServerPacket::MissileRemove(remove_pkt))
        .expect("encode S2cMissileRemove");
    assert_eq!(encoded_remove.as_ref(), expected_remove_wire.as_slice());

    let decoded_remove = dispatcher
        .decode_s2c(&expected_remove_wire)
        .expect("decode S2cMissileRemove");
    assert_eq!(decoded_remove, ServerPacket::MissileRemove(remove_pkt));

    // Reject invalid phase bytes (0 and 4)
    for bad_phase in [0u8, 4u8] {
        let mut bad_frame = vec![0u8; 21];
        bad_frame[0] = 0x2b;
        bad_frame[1] = bad_phase;
        assert_eq!(
            dispatcher.decode_s2c(&bad_frame),
            Err(ProtocolError::InvalidField("invalid missile sync phase"))
        );
    }

    // Reject truncated frames for 0x2b and 0x75
    let mut truncated_sync = vec![0u8; 20];
    truncated_sync[0] = 0x2b;
    truncated_sync[1] = 1;
    assert_eq!(
        dispatcher.decode_s2c(&truncated_sync),
        Err(ProtocolError::UnexpectedEof {
            expected: 21,
            actual: 20,
        })
    );

    let truncated_remove = vec![0x75u8; 4];
    assert_eq!(
        dispatcher.decode_s2c(&truncated_remove),
        Err(ProtocolError::UnexpectedEof {
            expected: 5,
            actual: 4,
        })
    );

    let state_pkt = S2cMissileStateSync {
        param1: 0x0142,
        param2: 3,
    };
    let mut expected_state_wire = vec![S2cOpcode::MissileStateSync as u8];
    expected_state_wire.extend_from_slice(&0x0142u16.to_le_bytes());
    expected_state_wire.push(3);
    assert_eq!(expected_state_wire.len(), 4);

    let encoded_state = dispatcher
        .encode_s2c(&ServerPacket::MissileStateSync(state_pkt))
        .expect("encode S2cMissileStateSync");
    assert_eq!(encoded_state.as_ref(), expected_state_wire.as_slice());

    let decoded_state = dispatcher
        .decode_s2c(&expected_state_wire)
        .expect("decode S2cMissileStateSync");
    assert_eq!(decoded_state, ServerPacket::MissileStateSync(state_pkt));

    let truncated_state = vec![0x76u8; 3];
    assert_eq!(
        dispatcher.decode_s2c(&truncated_state),
        Err(ProtocolError::UnexpectedEof {
            expected: 4,
            actual: 3,
        })
    );

    // 0x2c..=0x2f dispatch to typed ground object packets
    let mut obj_add = vec![0x2cu8; 40];
    obj_add[1..5].copy_from_slice(&39u32.to_le_bytes());
    assert!(matches!(
        dispatcher.decode_s2c(&obj_add).unwrap(),
        ServerPacket::ObjAddSync(_)
    ));

    let obj_state = vec![0x2du8; 6];
    assert!(matches!(
        dispatcher.decode_s2c(&obj_state).unwrap(),
        ServerPacket::ObjSyncState(_)
    ));

    let mut obj_data = vec![0x2eu8; 40];
    obj_data[1..5].copy_from_slice(&39u32.to_le_bytes());
    assert!(matches!(
        dispatcher.decode_s2c(&obj_data).unwrap(),
        ServerPacket::ObjSyncData(_)
    ));

    let obj_remove = vec![0x2fu8; 6];
    assert!(matches!(
        dispatcher.decode_s2c(&obj_remove).unwrap(),
        ServerPacket::ObjRemove(_)
    ));
}

use jx2_nav::{
    MoveBlockReason, MoveEmitRequest, MovementCommandEmitter, DUPLICATE_TARGET_TOLERANCE_MPS,
    MOVE_CMD_DEBOUNCE_TICKS,
};
use jx2_protocol::{EncodePacket, NpcCommandKind, PacketWriter};

fn make_request(
    target_mps: (i32, i32),
    running: bool,
    loop_rate: u64,
    doing_blocked: bool,
    immobilized: bool,
    is_moving: bool,
) -> MoveEmitRequest {
    MoveEmitRequest {
        npc_id: 0x1122_3344,
        target_mps,
        running,
        loop_rate,
        doing_blocked,
        immobilized,
        is_moving,
    }
}

#[test]
fn first_emission_at_tick_zero_succeeds_and_encodes_18_byte_c2s_0x24() {
    let mut emitter = MovementCommandEmitter::new();
    assert_eq!(emitter.last_sent_tick(), None);
    assert_eq!(emitter.last_target_mps(), None);
    assert!(!emitter.is_debounced(0));
    assert!(!emitter.is_debounced(1));

    // Walk at loop_rate == 0
    let walk_pkt = emitter
        .try_emit_move_to(make_request((1234, -5678), false, 0, false, false, false))
        .expect("first emission at tick 0 must not be falsely debounced");

    assert_eq!(walk_pkt.npc_id, 0x1122_3344);
    assert_eq!(walk_pkt.cmd_kind, NpcCommandKind::MoveTo);
    assert_eq!(walk_pkt.param_x, 1234);
    assert_eq!(walk_pkt.param_y, -5678);
    assert_eq!(walk_pkt.param_z, 0);
    assert_eq!(emitter.last_sent_tick(), Some(0));
    assert_eq!(emitter.last_target_mps(), Some((1234, -5678)));

    let mut writer = PacketWriter::new();
    walk_pkt.encode(&mut writer).expect("encode walk packet");
    let wire = writer.freeze();
    assert_eq!(wire.len(), 18);
    assert_eq!(wire[0], 0x24);
    assert_eq!(
        u32::from_le_bytes(wire[1..5].try_into().unwrap()),
        0x1122_3344
    );
    assert_eq!(wire[5], 2); // NpcCommandKind::MoveTo
    assert_eq!(i32::from_le_bytes(wire[6..10].try_into().unwrap()), 1234);
    assert_eq!(i32::from_le_bytes(wire[10..14].try_into().unwrap()), -5678);
    assert_eq!(i32::from_le_bytes(wire[14..18].try_into().unwrap()), 0);

    // Run at loop_rate == 2
    let run_pkt = emitter
        .try_emit_move_to(make_request((2000, 3000), true, 2, false, false, false))
        .expect("run emission at tick 2 succeeds");
    assert_eq!(run_pkt.param_z, 1);

    let mut run_writer = PacketWriter::new();
    run_pkt.encode(&mut run_writer).expect("encode run packet");
    let run_wire = run_writer.freeze();
    assert_eq!(run_wire.len(), 18);
    assert_eq!(run_wire[0], 0x24);
    assert_eq!(run_wire[5], 2);
    assert_eq!(i32::from_le_bytes(run_wire[14..18].try_into().unwrap()), 1);
}

#[test]
fn doing_blocked_and_immobilized_suppress_without_advancing_state() {
    let mut emitter = MovementCommandEmitter::new();

    // doing_blocked takes precedence over immobilized, debounce, and duplicate target
    let err = emitter
        .try_emit_move_to(make_request((100, 200), false, 5, true, true, true))
        .unwrap_err();
    assert_eq!(err, MoveBlockReason::BlockedDoingState);
    assert_eq!(emitter.last_sent_tick(), None);
    assert_eq!(emitter.last_target_mps(), None);

    // immobilized suppresses without advancing state
    let err = emitter
        .try_emit_move_to(make_request((100, 200), false, 5, false, true, true))
        .unwrap_err();
    assert_eq!(err, MoveBlockReason::Immobilized);
    assert_eq!(emitter.last_sent_tick(), None);
    assert_eq!(emitter.last_target_mps(), None);

    // Emit once at tick 5, then verify blocked states do not overwrite last_sent_tick/last_target_mps
    emitter
        .try_emit_move_to(make_request((100, 200), false, 5, false, false, false))
        .expect("initial emit succeeds");

    let err_doing = emitter
        .try_emit_move_to(make_request((500, 600), true, 10, true, false, false))
        .unwrap_err();
    assert_eq!(err_doing, MoveBlockReason::BlockedDoingState);
    assert_eq!(emitter.last_sent_tick(), Some(5));
    assert_eq!(emitter.last_target_mps(), Some((100, 200)));

    let err_immob = emitter
        .try_emit_move_to(make_request((500, 600), true, 10, false, true, false))
        .unwrap_err();
    assert_eq!(err_immob, MoveBlockReason::Immobilized);
    assert_eq!(emitter.last_sent_tick(), Some(5));
    assert_eq!(emitter.last_target_mps(), Some((100, 200)));
}

#[test]
fn two_tick_debounce_enforced_after_emission() {
    assert_eq!(MOVE_CMD_DEBOUNCE_TICKS, 2);
    let mut emitter = MovementCommandEmitter::new();

    let t = 10;
    emitter
        .try_emit_move_to(make_request((100, 100), false, t, false, false, false))
        .expect("emit at tick T succeeds");

    assert!(emitter.is_debounced(t));
    assert!(emitter.is_debounced(t + 1));
    assert!(!emitter.is_debounced(t + 2));

    assert_eq!(
        emitter
            .try_emit_move_to(make_request((200, 200), false, t, false, false, false))
            .unwrap_err(),
        MoveBlockReason::Debounced
    );
    assert_eq!(
        emitter
            .try_emit_move_to(make_request((200, 200), false, t + 1, false, false, false))
            .unwrap_err(),
        MoveBlockReason::Debounced
    );

    let pkt = emitter
        .try_emit_move_to(make_request((200, 200), true, t + 2, false, false, false))
        .expect("emit at tick T + 2 succeeds");
    assert_eq!((pkt.param_x, pkt.param_y, pkt.param_z), (200, 200, 1));
    assert_eq!(emitter.last_sent_tick(), Some(t + 2));
}

#[test]
fn duplicate_target_suppressed_within_tolerance_only_while_moving() {
    assert_eq!(DUPLICATE_TARGET_TOLERANCE_MPS, 4);
    let mut emitter = MovementCommandEmitter::new();

    let t = 20;
    emitter
        .try_emit_move_to(make_request((1000, 2000), true, t, false, false, false))
        .expect("initial emit succeeds");

    // Exact same target while moving -> DuplicateTarget
    assert_eq!(
        emitter
            .try_emit_move_to(make_request((1000, 2000), true, t + 2, false, false, true))
            .unwrap_err(),
        MoveBlockReason::DuplicateTarget
    );

    // Boundary (+4, -4) and (-4, +4) while moving -> DuplicateTarget
    assert_eq!(
        emitter
            .try_emit_move_to(make_request((1004, 1996), true, t + 2, false, false, true))
            .unwrap_err(),
        MoveBlockReason::DuplicateTarget
    );
    assert_eq!(
        emitter
            .try_emit_move_to(make_request((996, 2004), true, t + 2, false, false, true))
            .unwrap_err(),
        MoveBlockReason::DuplicateTarget
    );

    // Rejected duplicate target did not advance last_sent_tick
    assert_eq!(emitter.last_sent_tick(), Some(t));

    // Outside tolerance on X (+5, 0) while moving -> succeeds
    let pkt_x = emitter
        .try_emit_move_to(make_request((1005, 2000), true, t + 2, false, false, true))
        .expect("delta (+5, 0) exceeds tolerance and succeeds");
    assert_eq!((pkt_x.param_x, pkt_x.param_y), (1005, 2000));
    assert_eq!(emitter.last_sent_tick(), Some(t + 2));
    assert_eq!(emitter.last_target_mps(), Some((1005, 2000)));

    // Outside tolerance on Y (0, -5) while moving -> succeeds at t + 4
    let pkt_y = emitter
        .try_emit_move_to(make_request((1005, 1995), true, t + 4, false, false, true))
        .expect("delta (0, -5) exceeds tolerance and succeeds");
    assert_eq!((pkt_y.param_x, pkt_y.param_y), (1005, 1995));

    // When is_moving == false, re-emitting the exact same target succeeds at t + 6
    let pkt_idle = emitter
        .try_emit_move_to(make_request(
            (1005, 1995),
            false,
            t + 6,
            false,
            false,
            false,
        ))
        .expect("same target while not moving succeeds");
    assert_eq!(
        (pkt_idle.param_x, pkt_idle.param_y, pkt_idle.param_z),
        (1005, 1995, 0)
    );
}

#[test]
fn reset_clears_debounce_and_duplicate_target_state() {
    let mut emitter = MovementCommandEmitter::new();

    emitter
        .try_emit_move_to(make_request((500, 600), true, 42, false, false, true))
        .expect("initial emit succeeds");
    assert_eq!(emitter.last_sent_tick(), Some(42));
    assert_eq!(emitter.last_target_mps(), Some((500, 600)));

    assert_eq!(
        emitter
            .try_emit_move_to(make_request((500, 600), true, 42, false, false, true))
            .unwrap_err(),
        MoveBlockReason::Debounced
    );

    emitter.reset();
    assert_eq!(emitter.last_sent_tick(), None);
    assert_eq!(emitter.last_target_mps(), None);
    assert!(!emitter.is_debounced(42));

    let pkt = emitter
        .try_emit_move_to(make_request((500, 600), true, 42, false, false, true))
        .expect("re-emission at same tick and target succeeds after reset");
    assert_eq!((pkt.param_x, pkt.param_y, pkt.param_z), (500, 600, 1));
}

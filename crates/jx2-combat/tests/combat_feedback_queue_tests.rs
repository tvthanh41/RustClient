use jx2_combat::feedback::lifetime_ticks;
use jx2_combat::{OverheadFeedbackQueue, OVERHEAD_KIND_LIFETIMES, OVERHEAD_RING_CAPACITY};

#[test]
fn lifetime_table_and_fallback_match_legacy_values() {
    assert_eq!(OVERHEAD_RING_CAPACITY, 20);
    assert_eq!(OVERHEAD_KIND_LIFETIMES, [8, 28, 8, 7, 28, 54]);
    for (idx, &expected) in OVERHEAD_KIND_LIFETIMES.iter().enumerate() {
        assert_eq!(lifetime_ticks(idx as u8), expected);
        assert_eq!(OverheadFeedbackQueue::lifetime_ticks(idx as u8), expected);
    }
    assert_eq!(lifetime_ticks(6), 54);
    assert_eq!(lifetime_ticks(11), 54);
    assert_eq!(lifetime_ticks(255), 54);
}

#[test]
fn ignores_non_positive_amounts() {
    let mut queue = OverheadFeedbackQueue::new();
    queue.push(0, 0, 10);
    queue.push(-1, 1, 10);
    queue.push(i32::MIN, 5, 10);
    assert!(queue.active_entries(10).is_empty());

    // A subsequent positive push still lands in slot 0 with +15 offset.
    queue.push(42, 0, 10);
    let views = queue.active_entries(10);
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].slot_index, 0);
    assert_eq!(views[0].horizontal_offset, 15);
    assert_eq!(views[0].amount, 42);
}

#[test]
fn wraps_20_slots_and_retains_latest_20_with_even_odd_offsets() {
    let mut queue = OverheadFeedbackQueue::new();
    for i in 1..=21 {
        queue.push(i * 10, 0, 100);
    }

    let views = queue.active_entries(100);
    assert_eq!(views.len(), OVERHEAD_RING_CAPACITY);

    // Slot 0 was overwritten by the 21st push (amount = 210); slots 1..20 hold 20..200.
    assert_eq!(views[0].slot_index, 0);
    assert_eq!(views[0].amount, 210);
    assert_eq!(views[0].horizontal_offset, 15);

    for (idx, view) in views.iter().enumerate() {
        assert_eq!(view.slot_index, idx);
        let expected_offset = if idx % 2 == 0 { 15 } else { -15 };
        assert_eq!(view.horizontal_offset, expected_offset);
        if idx > 0 {
            assert_eq!(view.amount, (idx as i32 + 1) * 10);
        }
    }
}

#[test]
fn kinds_0_and_3_expire_at_8_and_7_ticks_and_kind_11_persists_through_minus_14() {
    let mut queue = OverheadFeedbackQueue::new();
    queue.push(100, 0, 50); // lifetime 8 -> expires at 58
    queue.push(200, 3, 50); // lifetime 7 -> expires at 57
    queue.push(300, 11, 50); // lifetime 54 -> persists while remaining > -15 (expires at 50 + 54 + 15 = 119)

    // At tick 56: kind 0 has 2 left, kind 3 has 1 left, kind 11 has 48 left.
    let at_56 = queue.active_entries(56);
    assert_eq!(at_56.len(), 3);
    assert_eq!(at_56[0].remaining_ticks, 2);
    assert_eq!(at_56[1].remaining_ticks, 1);
    assert_eq!(at_56[2].remaining_ticks, 48);

    // At tick 57: kind 3 reaches 0 -> expired; kind 0 has 1 left.
    let at_57 = queue.active_entries(57);
    assert_eq!(at_57.len(), 2);
    assert_eq!(at_57[0].kind, 0);
    assert_eq!(at_57[0].remaining_ticks, 1);
    assert_eq!(at_57[1].kind, 11);

    // At tick 58: kind 0 reaches 0 -> expired; only kind 11 remains.
    let at_58 = queue.active_entries(58);
    assert_eq!(at_58.len(), 1);
    assert_eq!(at_58[0].kind, 11);

    // At tick 118: kind 11 has remaining = 54 - 68 = -14 (> -15), still active.
    let at_118 = queue.active_entries(118);
    assert_eq!(at_118.len(), 1);
    assert_eq!(at_118[0].remaining_ticks, -14);

    // At tick 119: kind 11 has remaining = 54 - 69 = -15 (not > -15), expired.
    assert!(queue.active_entries(119).is_empty());

    // Large tick delta does not overflow/wrap u64 -> i32.
    assert!(queue.active_entries(u64::MAX).is_empty());
    assert!(queue.active_entries(50 + (1u64 << 32)).is_empty());
}

#[test]
fn repeated_active_entries_calls_at_same_tick_are_identical_and_read_only() {
    let mut queue = OverheadFeedbackQueue::new();
    queue.push(123, 2, 10);
    queue.push(456, 5, 11);

    let first = queue.active_entries(12);
    let second = queue.active_entries(12);
    assert_eq!(first, second);
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].remaining_ticks, 6);
    assert_eq!(first[1].remaining_ticks, 53);
}

#[test]
fn formats_aliases_for_kinds_0_to_5_and_empty_for_kind_6_and_above() {
    let mut queue = OverheadFeedbackQueue::new();
    queue.push(12, 0, 1);
    queue.push(34, 1, 1);
    queue.push(56, 2, 1);
    queue.push(78, 3, 1);
    queue.push(90, 4, 1);
    queue.push(450, 5, 1);
    queue.push(99, 6, 1);
    queue.push(88, 11, 1);

    let views = queue.active_entries(1);
    assert_eq!(views.len(), 8);
    assert_eq!(views[0].aliases, vec!["(red1)", "(red2)"]);
    assert_eq!(views[1].aliases, vec!["(green3)", "(green4)"]);
    assert_eq!(views[2].aliases, vec!["(white5)", "(white6)"]);
    assert_eq!(views[3].aliases, vec!["(yellow7)", "(yellow8)"]);
    assert_eq!(views[4].aliases, vec!["(blue9)", "(blue0)"]);
    assert_eq!(
        views[5].aliases,
        vec!["(exp)", "(exp4)", "(exp5)", "(exp0)"]
    );
    assert!(views[6].aliases.is_empty());
    assert!(views[7].aliases.is_empty());
}

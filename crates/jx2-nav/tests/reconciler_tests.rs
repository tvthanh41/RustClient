use jx2_nav::{
    ReconcileConfig, ReconcileEvent, VisualPositionReconciler, DEFAULT_RECONCILE_HALF_LIFE_MS,
    DEFAULT_RECONCILE_MAX_OFFSET_MPS, DEFAULT_RECONCILE_SNAP_EPSILON_MPS,
};

#[test]
fn smooth_drift_stores_delta_and_decays_by_half_life() {
    let mut reconciler = VisualPositionReconciler::new();
    assert!(reconciler.is_empty());
    assert_eq!(reconciler.config(), ReconcileConfig::default());

    reconciler.apply_event(ReconcileEvent::smooth_drift(10, (1000, 2000), (960, 2080)));
    assert_eq!(reconciler.active_offset_count(), 1);
    assert_eq!(reconciler.offset(10), (40.0, -80.0));
    assert_eq!(reconciler.visual_mps(10, (960, 2080)), (1000.0, 2000.0));

    // One half-life (120 ms) halves the offset.
    reconciler.advance(DEFAULT_RECONCILE_HALF_LIFE_MS);
    let (ox1, oy1) = reconciler.offset(10);
    assert!((ox1 - 20.0).abs() < 1e-4, "expected ~20.0, got {ox1}");
    assert!((oy1 + 40.0).abs() < 1e-4, "expected ~-40.0, got {oy1}");

    // Another 120 ms (240 ms total) quarters the original offset.
    reconciler.advance(DEFAULT_RECONCILE_HALF_LIFE_MS);
    let (ox2, oy2) = reconciler.offset(10);
    assert!((ox2 - 10.0).abs() < 1e-4, "expected ~10.0, got {ox2}");
    assert!((oy2 + 20.0).abs() < 1e-4, "expected ~-20.0, got {oy2}");

    // Fresh reconciler advancing 240 ms in a single step matches quartering.
    let mut single_step = VisualPositionReconciler::new();
    single_step.apply_event(ReconcileEvent::smooth_drift(10, (1000, 2000), (960, 2080)));
    single_step.advance(240.0);
    let (sx, sy) = single_step.offset(10);
    assert!((sx - 10.0).abs() < 1e-4, "expected ~10.0, got {sx}");
    assert!((sy + 20.0).abs() < 1e-4, "expected ~-20.0, got {sy}");
}

#[test]
fn residual_below_snap_epsilon_zeros_axis_and_prunes_entry() {
    let mut reconciler = VisualPositionReconciler::new();

    // Zero X offset stays 0.0, while Y = 10.0 remains active.
    reconciler.apply_event(ReconcileEvent::smooth_drift(1, (100, 100), (100, 90)));
    assert_eq!(reconciler.offset(1), (0.0, 10.0));

    // Advance enough half-lives for Y = 10.0 to drop below 0.5 (10 / 2^5 = 0.3125 < 0.5).
    reconciler.advance(DEFAULT_RECONCILE_HALF_LIFE_MS * 5.0);
    assert_eq!(reconciler.offset(1), (0.0, 0.0));
    assert_eq!(reconciler.active_offset_count(), 0);
    assert!(reconciler.is_empty());

    // Strict `< snap_epsilon_mps` (0.5) boundary check:
    // 1.0 after exactly 1 half-life is 0.5 (not < 0.5), so it stays active.
    reconciler.apply_event(ReconcileEvent::smooth_drift(2, (100, 100), (99, 100)));
    assert_eq!(reconciler.active_offset_count(), 1);
    reconciler.advance(DEFAULT_RECONCILE_HALF_LIFE_MS);
    assert_eq!(reconciler.offset(2), (0.5, 0.0));
    assert_eq!(reconciler.active_offset_count(), 1);

    // Advancing slightly further drops the offset strictly below 0.5, snapping to 0.0 and pruning.
    reconciler.advance(1.0);
    assert_eq!(reconciler.offset(2), (0.0, 0.0));
    assert_eq!(reconciler.active_offset_count(), 0);
    assert_eq!(
        reconciler.config().snap_epsilon_mps,
        DEFAULT_RECONCILE_SNAP_EPSILON_MPS
    );
}

#[test]
fn advance_snaps_single_axis_below_epsilon_while_retaining_sibling_axis() {
    let mut reconciler = VisualPositionReconciler::new();
    reconciler.apply_event(ReconcileEvent::smooth_drift(1, (101, 110), (100, 100)));
    assert_eq!(reconciler.offset(1), (1.0, 10.0));

    // After 240 ms (2 half-lives): X = 0.25 < 0.5 -> 0.0, Y = 2.5 >= 0.5 -> 2.5.
    reconciler.advance(240.0);
    let (ox, oy) = reconciler.offset(1);
    assert_eq!(ox, 0.0);
    assert!((oy - 2.5).abs() < 1e-4, "expected ~2.5, got {oy}");
    assert_eq!(reconciler.active_offset_count(), 1);
}

#[test]
fn apply_event_snaps_below_epsilon_and_prunes_zero_offsets() {
    let mut reconciler = VisualPositionReconciler::new();

    // Zero-delta SmoothDrift is not inserted.
    reconciler.apply_event(ReconcileEvent::smooth_drift(1, (100, 100), (100, 100)));
    assert_eq!(reconciler.active_offset_count(), 0);
    assert!(reconciler.is_empty());

    // Cancelling SmoothDrift prunes the entry back to empty.
    reconciler.apply_event(ReconcileEvent::smooth_drift(1, (110, 100), (100, 100)));
    assert_eq!(reconciler.offset(1), (10.0, 0.0));
    assert_eq!(reconciler.active_offset_count(), 1);
    reconciler.apply_event(ReconcileEvent::smooth_drift(1, (100, 100), (110, 100)));
    assert_eq!(reconciler.offset(1), (0.0, 0.0));
    assert_eq!(reconciler.active_offset_count(), 0);
    assert!(reconciler.is_empty());

    // Custom snap_epsilon_mps snaps non-zero deltas < eps on apply_event.
    let mut custom = VisualPositionReconciler::with_config(ReconcileConfig {
        snap_epsilon_mps: 1.5,
        ..ReconcileConfig::default()
    });
    // X = 1.0 (< 1.5) snaps to 0.0, Y = 10.0 remains active.
    custom.apply_event(ReconcileEvent::smooth_drift(2, (101, 100), (100, 90)));
    assert_eq!(custom.offset(2), (0.0, 10.0));
    assert_eq!(custom.active_offset_count(), 1);

    // Both X = 1.0 and Y = -1.0 are < 1.5, so entry is snapped to zero and not inserted.
    custom.apply_event(ReconcileEvent::smooth_drift(3, (101, 99), (100, 100)));
    assert_eq!(custom.offset(3), (0.0, 0.0));
    assert_eq!(custom.active_offset_count(), 1);
}

#[test]
fn repeated_smooth_drift_clamps_to_max_offset_without_overflow() {
    let mut reconciler = VisualPositionReconciler::new();

    for _ in 0..10 {
        reconciler.apply_event(ReconcileEvent::smooth_drift(7, (200, 0), (0, 200)));
    }
    let (ox, oy) = reconciler.offset(7);
    assert_eq!(ox, DEFAULT_RECONCILE_MAX_OFFSET_MPS);
    assert_eq!(oy, -DEFAULT_RECONCILE_MAX_OFFSET_MPS);

    // Opposite drift reduces clamped offset cleanly.
    reconciler.apply_event(ReconcileEvent::smooth_drift(7, (0, 100), (100, 0)));
    assert_eq!(reconciler.offset(7), (300.0, -300.0));
}

#[test]
fn hard_snap_zeros_only_target_entity() {
    let mut reconciler = VisualPositionReconciler::new();
    reconciler.apply_events([
        ReconcileEvent::smooth_drift(1, (100, 100), (80, 90)),
        ReconcileEvent::smooth_drift(2, (500, 500), (470, 520)),
    ]);
    assert_eq!(reconciler.active_offset_count(), 2);

    reconciler.apply_event(ReconcileEvent::hard_snap(1, (100, 100), (2000, 2000)));
    assert_eq!(reconciler.offset(1), (0.0, 0.0));
    assert_eq!(reconciler.offset(2), (30.0, -20.0));
    assert_eq!(reconciler.active_offset_count(), 1);
}

#[test]
fn remove_and_clear_all_drop_expected_entities() {
    let mut reconciler = VisualPositionReconciler::new();
    reconciler.apply_events([
        ReconcileEvent::smooth_drift(1, (10, 10), (0, 0)),
        ReconcileEvent::smooth_drift(2, (20, 20), (0, 0)),
        ReconcileEvent::smooth_drift(3, (30, 30), (0, 0)),
    ]);
    assert_eq!(reconciler.active_offset_count(), 3);

    reconciler.apply_event(ReconcileEvent::remove(2));
    assert_eq!(reconciler.offset(2), (0.0, 0.0));
    assert_eq!(reconciler.active_offset_count(), 2);

    reconciler.remove_entity(1);
    assert_eq!(reconciler.offset(1), (0.0, 0.0));
    assert_eq!(reconciler.active_offset_count(), 1);

    reconciler.apply_event(ReconcileEvent::clear_all());
    assert!(reconciler.is_empty());
    assert_eq!(reconciler.offset(3), (0.0, 0.0));

    // Direct clear_all() method also clears all entries.
    reconciler.apply_event(ReconcileEvent::smooth_drift(4, (40, 40), (0, 0)));
    assert_eq!(reconciler.active_offset_count(), 1);
    reconciler.clear_all();
    assert!(reconciler.is_empty());
}

#[test]
fn edge_guards_handle_non_positive_and_non_finite_values() {
    let mut reconciler = VisualPositionReconciler::new();
    reconciler.apply_event(ReconcileEvent::smooth_drift(1, (100, 100), (50, 150)));
    assert_eq!(reconciler.offset(1), (50.0, -50.0));

    // Non-positive and non-finite dt_ms are no-ops.
    for bad_dt in [0.0, -10.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        reconciler.advance(bad_dt);
        assert_eq!(
            reconciler.offset(1),
            (50.0, -50.0),
            "dt={bad_dt} must be a no-op"
        );
    }

    // Non-positive or non-finite half_life_ms clears all offsets cleanly without NaN.
    for bad_hl in [0.0, -5.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut r = VisualPositionReconciler::with_config(ReconcileConfig {
            half_life_ms: bad_hl,
            ..ReconcileConfig::default()
        });
        r.apply_event(ReconcileEvent::smooth_drift(9, (100, 100), (50, 50)));
        assert_eq!(r.active_offset_count(), 1);
        r.advance(16.0);
        assert!(r.is_empty(), "half_life={bad_hl} must clear offsets");
        assert_eq!(r.offset(9), (0.0, 0.0));
    }

    // Non-positive or non-finite snap_epsilon_mps falls back to 0.0 (no snapping).
    for bad_eps in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut r = VisualPositionReconciler::with_config(ReconcileConfig {
            snap_epsilon_mps: bad_eps,
            ..ReconcileConfig::default()
        });
        r.apply_event(ReconcileEvent::smooth_drift(10, (101, 100), (100, 100)));
        r.advance(240.0); // 1.0 * 0.25 = 0.25; retained when snap_epsilon falls back to 0.0
        let (ox, oy) = r.offset(10);
        assert!(
            (ox - 0.25).abs() < 1e-4 && oy == 0.0,
            "snap_epsilon={bad_eps} must disable snapping, got ({ox}, {oy})"
        );
        assert_eq!(r.active_offset_count(), 1);
    }

    // Non-positive or non-finite max_offset_mps disables clamping.
    for bad_max in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut r = VisualPositionReconciler::with_config(ReconcileConfig {
            max_offset_mps: bad_max,
            ..ReconcileConfig::default()
        });
        r.apply_event(ReconcileEvent::smooth_drift(11, (500, 0), (0, 500)));
        assert_eq!(
            r.offset(11),
            (500.0, -500.0),
            "max_offset={bad_max} must disable clamping"
        );
    }
}

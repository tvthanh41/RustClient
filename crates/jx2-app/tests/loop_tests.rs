use std::time::{Duration, Instant};

use jx2_app::game_loop::{GameLoop, LOGIC_TPS};
use jx2_app::timer::RollingCounter;

#[test]
fn test_dual_rate_simulation_at_60fps() {
    let mut game_loop = GameLoop::new(60);
    let mut total_tick_calls = 0;
    let mut total_render_calls = 0;

    let frame_duration = Duration::from_nanos(1_000_000_000 / 60); // ~16.666 ms
    let start_instant = Instant::now();
    let num_frames = 10_000;

    for i in 0..num_frames {
        let simulated_now = start_instant + frame_duration * i;
        game_loop.step_simulated(
            frame_duration,
            simulated_now,
            || {
                total_tick_calls += 1;
            },
            |alpha| {
                total_render_calls += 1;
                assert!(
                    (0.0..1.0).contains(&alpha),
                    "Alpha must be within [0.0, 1.0), got {}",
                    alpha
                );
            },
        );
    }

    assert_eq!(total_render_calls, num_frames);
    assert_eq!(game_loop.total_frames(), num_frames as u64);
    assert_eq!(game_loop.total_ticks(), total_tick_calls as u64);

    // Total simulated time: 10,000 * (1/60) = 166.6666 seconds.
    // Expected ticks at 18 TPS: 166.6666 * 18 = 3000 ticks.
    let expected_ticks = 3000;
    let diff = (total_tick_calls as i64 - expected_ticks as i64).abs();
    assert!(
        diff <= 2,
        "Total tick calls ({}) diverged from expected ({}) by {}",
        total_tick_calls,
        expected_ticks,
        diff
    );

    let actual_tps = total_tick_calls as f64 / (num_frames as f64 * (1.0 / 60.0));
    assert!(
        (actual_tps - LOGIC_TPS as f64).abs() < 0.1,
        "Simulated TPS {} not within 18.0 +- 0.1",
        actual_tps
    );
}

#[test]
fn test_dual_rate_simulation_at_144fps() {
    let mut game_loop = GameLoop::new(144);
    let mut total_tick_calls = 0;
    let mut total_render_calls = 0;

    let frame_duration = Duration::from_nanos(1_000_000_000 / 144); // ~6.944 ms
    let start_instant = Instant::now();
    let num_frames = 14_400; // Exactly 100 seconds of simulation

    for i in 0..num_frames {
        let simulated_now = start_instant + frame_duration * i;
        game_loop.step_simulated(
            frame_duration,
            simulated_now,
            || {
                total_tick_calls += 1;
            },
            |alpha| {
                total_render_calls += 1;
                assert!(
                    (0.0..1.0).contains(&alpha),
                    "Alpha must be within [0.0, 1.0), got {}",
                    alpha
                );
            },
        );
    }

    assert_eq!(total_render_calls, num_frames);

    // 100 seconds * 18 ticks/sec = 1800 ticks
    let expected_ticks = 1800;
    let diff = (total_tick_calls as i64 - expected_ticks as i64).abs();
    assert!(
        diff <= 2,
        "Total tick calls ({}) diverged from expected ({})",
        total_tick_calls,
        expected_ticks
    );
}

#[test]
fn test_spiral_of_death_protection() {
    let mut game_loop = GameLoop::new(60);
    let mut tick_count = 0;
    let mut render_count = 0;

    let start = Instant::now();
    // Simulate a massive 2000ms freeze (e.g. window dragging or debugger pause)
    let freeze_duration = Duration::from_millis(2000);

    game_loop.step_simulated(
        freeze_duration,
        start + freeze_duration,
        || {
            tick_count += 1;
        },
        |_alpha| {
            render_count += 1;
        },
    );

    assert_eq!(render_count, 1);
    // Spiral of death protection should clamp logic ticks to exactly max_ticks_per_frame (5)
    assert_eq!(
        tick_count, 5,
        "Spiral of Death protection failed: executed {} ticks instead of 5",
        tick_count
    );
    // Accumulator should be cleared after protection triggers
    assert_eq!(game_loop.accumulator(), Duration::ZERO);
}

#[test]
fn test_rolling_counter_accuracy() {
    let mut counter = RollingCounter::new(Duration::from_secs(1));
    let base = Instant::now();

    // Record 60 events evenly spaced over 1 second (1000ms / 60 ≈ 16.6ms)
    let step = Duration::from_millis(16);
    for i in 0..60 {
        counter.record(base + step * i);
    }

    let end = base + step * 59;
    assert_eq!(counter.count(end), 60);

    let rate = counter.rate(end);
    // Rate should be approximately 60 events/sec
    assert!((rate - 62.0).abs() < 5.0, "Rate was {}", rate);

    // Advance time by 1.5 seconds, all old events should be purged
    let future = end + Duration::from_millis(1500);
    assert_eq!(counter.count(future), 0);
    assert_eq!(counter.rate(future), 0.0);
}

#[test]
fn test_interpolation_alpha_monotonicity_within_tick() {
    let mut game_loop = GameLoop::new(120);
    let base = Instant::now();

    // Take 5 small frames of 10ms each (10ms < 55.55ms)
    // No ticks should trigger until total exceeds 55.55ms
    let step = Duration::from_millis(10);
    let mut prev_alpha = 0.0;

    for i in 1..=5 {
        game_loop.step_simulated(
            step,
            base + step * i,
            || {
                panic!("Tick should not trigger before 55.55ms");
            },
            |alpha| {
                assert!(
                    alpha > prev_alpha,
                    "Alpha should monotonically increase within tick: prev {}, curr {}",
                    prev_alpha,
                    alpha
                );
                prev_alpha = alpha;
            },
        );
    }

    // Now advance by 10ms more (total 60ms >= 55.55ms) -> 1 tick triggers, and alpha wraps
    let mut tick_triggered = false;
    game_loop.step_simulated(
        step,
        base + step * 6,
        || {
            tick_triggered = true;
        },
        |alpha| {
            // Alpha should wrap back to (60ms - 55.55ms)/55.55ms ≈ 4.45ms / 55.55ms ≈ 0.08
            assert!(
                alpha < prev_alpha,
                "Alpha should wrap after tick: prev {}, curr {}",
                prev_alpha,
                alpha
            );
        },
    );
    assert!(tick_triggered, "Tick should have triggered at 60ms");
}

#[test]
fn test_step_info_exposes_frame_delta() {
    let mut loop_under_test = GameLoop::new(60);
    let base = Instant::now();
    let cases = [
        (Duration::ZERO, 0u32, 0.0f32, true),
        (Duration::from_millis(16), 0u32, 0.288f32, false),
        (Duration::from_millis(50), 1u32, 0.188f32, false),
        (Duration::from_millis(2000), 5u32, 0.0f32, true),
    ];

    let mut elapsed = Duration::ZERO;
    for (delta, expected_ticks, expected_alpha, exact_alpha) in cases {
        elapsed += delta;
        let now = base + elapsed;
        let info = loop_under_test.update_simulated(delta, now);
        assert_eq!(info.frame_delta, delta);
        assert_eq!(info.ticks, expected_ticks);
        if exact_alpha {
            assert_eq!(info.alpha, expected_alpha);
        } else {
            assert!(
                (info.alpha - expected_alpha).abs() < 1e-4,
                "delta {:?}: expected alpha ~{}, got {}",
                delta,
                expected_alpha,
                info.alpha
            );
        }
    }
}

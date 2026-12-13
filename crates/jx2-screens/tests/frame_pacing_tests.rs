use std::time::{Duration, Instant};

use jx2_screens::frame_pacing::{frame_interval_for_paint_fps, FramePacer};

#[test]
fn frame_interval_matches_app_config_bounds() {
    assert_eq!(frame_interval_for_paint_fps(0), None);
    assert_eq!(
        frame_interval_for_paint_fps(60),
        Some(Duration::from_secs_f64(1.0 / 60.0))
    );
    assert_eq!(
        frame_interval_for_paint_fps(100),
        Some(Duration::from_secs_f64(1.0 / 100.0))
    );
    assert_eq!(
        frame_interval_for_paint_fps(10),
        frame_interval_for_paint_fps(15)
    );
    assert_eq!(
        frame_interval_for_paint_fps(500),
        frame_interval_for_paint_fps(360)
    );
}

#[test]
fn poll_redraw_paces_non_zero_paint_fps_by_deadline() {
    let t0 = Instant::now();
    let interval = frame_interval_for_paint_fps(60).expect("60 FPS has finite interval");
    let mut pacer = FramePacer::new(60, t0);

    let (should_redraw, deadline) = pacer.poll_redraw(t0);
    assert!(should_redraw);
    assert_eq!(deadline, t0 + interval);

    let before_deadline = t0 + Duration::from_millis(5);
    let (should_redraw_early, early_deadline) = pacer.poll_redraw(before_deadline);
    assert!(!should_redraw_early);
    assert_eq!(early_deadline, deadline);

    let (should_redraw_due, next_deadline) = pacer.poll_redraw(deadline);
    assert!(should_redraw_due);
    assert_eq!(next_deadline, deadline + interval);
}

#[test]
fn poll_redraw_keeps_zero_paint_fps_uncapped() {
    let t0 = Instant::now();
    let mut pacer = FramePacer::new(0, t0);

    let (should_redraw, deadline) = pacer.poll_redraw(t0);
    assert!(should_redraw);
    assert_eq!(deadline, t0);

    let t1 = t0 + Duration::from_micros(250);
    let (should_redraw_next, deadline_next) = pacer.poll_redraw(t1);
    assert!(should_redraw_next);
    assert_eq!(deadline_next, t1);
}

#[test]
fn discrete_input_wakes_immediately_while_cursor_moved_coalesces() {
    let t0 = Instant::now();
    let interval = frame_interval_for_paint_fps(60).expect("60 FPS has finite interval");
    let mut pacer = FramePacer::new(60, t0);

    let (first, deadline) = pacer.poll_redraw(t0);
    assert!(first);

    // CursorMoved does not bypass frame pacing even when redraw/consumed is true.
    pacer.note_input_event(true, true);
    let t_move = t0 + Duration::from_millis(2);
    let (after_move, move_deadline) = pacer.poll_redraw(t_move);
    assert!(!after_move);
    assert_eq!(move_deadline, deadline);

    // Non-CursorMoved discrete input with redraw/consumed wakes immediately.
    pacer.note_input_event(false, true);
    let t_click = t0 + Duration::from_millis(4);
    let (after_click, click_deadline) = pacer.poll_redraw(t_click);
    assert!(after_click);
    assert_eq!(click_deadline, t_click + interval);

    // Pending discrete flag is cleared after poll_redraw consumes it.
    let (after_consumed, consumed_deadline) = pacer.poll_redraw(t_click + Duration::from_millis(1));
    assert!(!after_consumed);
    assert_eq!(consumed_deadline, click_deadline);
}

#[test]
fn late_polls_keep_phase_and_stalls_rebase() {
    let t0 = Instant::now();
    let interval = Duration::from_millis(10);
    assert_eq!(frame_interval_for_paint_fps(100), Some(interval));

    // Sub-interval lateness holds the 10, 20, 30 ms cadence phase without drift.
    let mut pacer = FramePacer::new(100, t0);
    assert_eq!(
        pacer.poll_redraw(t0),
        (true, t0 + Duration::from_millis(10))
    );
    assert_eq!(
        pacer.poll_redraw(t0 + Duration::from_millis(12)),
        (true, t0 + Duration::from_millis(20))
    );
    assert_eq!(
        pacer.poll_redraw(t0 + Duration::from_millis(21)),
        (true, t0 + Duration::from_millis(30))
    );
    // Polling again at the same instant does not trigger a second redraw.
    assert_eq!(
        pacer.poll_redraw(t0 + Duration::from_millis(21)),
        (false, t0 + Duration::from_millis(30))
    );

    // Exact 1-interval lateness (due at 10 ms, polled at 20 ms) rebases to 30 ms.
    let mut exact_late = FramePacer::new(100, t0);
    assert_eq!(
        exact_late.poll_redraw(t0),
        (true, t0 + Duration::from_millis(10))
    );
    assert_eq!(
        exact_late.poll_redraw(t0 + Duration::from_millis(20)),
        (true, t0 + Duration::from_millis(30))
    );
    assert_eq!(
        exact_late.poll_redraw(t0 + Duration::from_millis(20)),
        (false, t0 + Duration::from_millis(30))
    );

    // Multi-interval stall rebases from now + interval and does not emit burst catch-up frames.
    assert_eq!(
        exact_late.poll_redraw(t0 + Duration::from_millis(85)),
        (true, t0 + Duration::from_millis(95))
    );
    assert_eq!(
        exact_late.poll_redraw(t0 + Duration::from_millis(85)),
        (false, t0 + Duration::from_millis(95))
    );

    // When both the timer is due and discrete input is pending, due-timer phase wins and clears the flag.
    let mut tie = FramePacer::new(100, t0);
    assert_eq!(tie.poll_redraw(t0), (true, t0 + Duration::from_millis(10)));
    tie.note_input_event(false, true);
    assert_eq!(
        tie.poll_redraw(t0 + Duration::from_millis(12)),
        (true, t0 + Duration::from_millis(20))
    );
    assert_eq!(
        tie.poll_redraw(t0 + Duration::from_millis(13)),
        (false, t0 + Duration::from_millis(20))
    );
}

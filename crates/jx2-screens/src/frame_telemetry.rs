use std::time::{Duration, Instant};

use jx2_render::GraphicsContext;

pub const SUMMARY_INTERVAL: Duration = Duration::from_secs(5);
pub const MAX_P95_SAMPLES: usize = 4096;
pub const P95_RESOLUTION_US: u64 = 1;

/// Adapter and surface capabilities captured once when a windowed `GraphicsContext` is created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowGraphicsInfo {
    pub adapter_name: String,
    pub backend: wgpu::Backend,
    pub device_type: wgpu::DeviceType,
    pub driver: String,
    pub driver_info: String,
    pub supported_present_modes: Vec<wgpu::PresentMode>,
    pub configured_present_mode: wgpu::PresentMode,
    pub surface_width: u32,
    pub surface_height: u32,
    pub texture_format: wgpu::TextureFormat,
    pub paint_fps: u32,
}

impl WindowGraphicsInfo {
    #[must_use]
    pub fn from_context(ctx: &GraphicsContext, paint_fps: u32) -> Option<Self> {
        let (Some(surface), Some(surface_config)) = (&ctx.surface, &ctx.surface_config) else {
            return None;
        };
        let adapter_info = ctx.adapter.get_info();
        let caps = surface.get_capabilities(&ctx.adapter);
        Some(Self {
            adapter_name: adapter_info.name,
            backend: adapter_info.backend,
            device_type: adapter_info.device_type,
            driver: adapter_info.driver,
            driver_info: adapter_info.driver_info,
            supported_present_modes: caps.present_modes,
            configured_present_mode: surface_config.present_mode,
            surface_width: surface_config.width,
            surface_height: surface_config.height,
            texture_format: surface_config.format,
            paint_fps,
        })
    }

    pub fn log_window_graphics_config(&self) {
        tracing::info!(
            adapter_name = %self.adapter_name,
            backend = ?self.backend,
            device_type = ?self.device_type,
            driver = %self.driver,
            driver_info = %self.driver_info,
            supported_present_modes = ?self.supported_present_modes,
            configured_present_mode = ?self.configured_present_mode,
            surface_width = self.surface_width,
            surface_height = self.surface_height,
            texture_format = ?self.texture_format,
            paint_fps = self.paint_fps,
            "window graphics configuration"
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameKind {
    Normal,
    LoginPreview,
}

/// CPU wall durations for each stage of a presented `RedrawRequested` frame.
/// Includes any driver/queue blocking on the calling thread and does not measure GPU execution time.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FrameStageDurations {
    pub tick: Duration,
    pub draw_list: Duration,
    pub atlas_sync: Duration,
    pub surface_acquire: Duration,
    pub paperdoll: Duration,
    pub world_record: Duration,
    pub ui_record: Duration,
    pub preview_render: Duration,
    pub submit: Duration,
    pub present: Duration,
    pub total: Duration,
}

#[derive(Debug)]
struct FrameBucket {
    sample_count: u64,
    tick_us: u128,
    draw_list_us: u128,
    atlas_sync_us: u128,
    surface_acquire_us: u128,
    paperdoll_us: u128,
    world_record_us: u128,
    ui_record_us: u128,
    preview_render_us: u128,
    submit_us: u128,
    present_us: u128,
    total_us: u128,
    total_max_us: u64,
    total_samples_us: Vec<u64>,
}

impl FrameBucket {
    fn new() -> Self {
        Self {
            sample_count: 0,
            tick_us: 0,
            draw_list_us: 0,
            atlas_sync_us: 0,
            surface_acquire_us: 0,
            paperdoll_us: 0,
            world_record_us: 0,
            ui_record_us: 0,
            preview_render_us: 0,
            submit_us: 0,
            present_us: 0,
            total_us: 0,
            total_max_us: 0,
            total_samples_us: Vec::with_capacity(MAX_P95_SAMPLES),
        }
    }

    fn record(&mut self, stages: FrameStageDurations) {
        self.sample_count += 1;
        self.tick_us += stages.tick.as_micros();
        self.draw_list_us += stages.draw_list.as_micros();
        self.atlas_sync_us += stages.atlas_sync.as_micros();
        self.surface_acquire_us += stages.surface_acquire.as_micros();
        self.paperdoll_us += stages.paperdoll.as_micros();
        self.world_record_us += stages.world_record.as_micros();
        self.ui_record_us += stages.ui_record.as_micros();
        self.preview_render_us += stages.preview_render.as_micros();
        self.submit_us += stages.submit.as_micros();
        self.present_us += stages.present.as_micros();
        let total_us_u128 = stages.total.as_micros();
        self.total_us += total_us_u128;
        let total_us = total_us_u128.min(u64::MAX as u128) as u64;
        self.total_max_us = self.total_max_us.max(total_us);
        if self.total_samples_us.len() < MAX_P95_SAMPLES {
            self.total_samples_us.push(total_us);
        }
    }

    fn p95_ms(&mut self) -> f64 {
        let n = self.total_samples_us.len();
        if n == 0 {
            return 0.0;
        }
        self.total_samples_us.sort_unstable();
        let idx = (n * 95).div_ceil(100).saturating_sub(1);
        self.total_samples_us[idx] as f64 / 1_000.0
    }

    fn emit(&mut self, kind: FrameKind, elapsed_secs: f64, skipped_acquisitions: u64) {
        let count = self.sample_count;
        let fps = if elapsed_secs > 0.0 {
            count as f64 / elapsed_secs
        } else {
            0.0
        };
        let p95_samples = self.total_samples_us.len();
        let total_p95_ms = self.p95_ms();
        let total_max_ms = self.total_max_us as f64 / 1_000.0;
        tracing::info!(
            frame_kind = ?kind,
            window_s = format_args!("{elapsed_secs:.2}"),
            fps = format_args!("{fps:.2}"),
            sample_count = count,
            p95_samples,
            p95_sample_cap = MAX_P95_SAMPLES,
            p95_resolution_us = P95_RESOLUTION_US,
            skipped_acquisitions,
            tick_ms = format_args!("{:.3}", mean_ms(self.tick_us, count)),
            draw_list_ms = format_args!("{:.3}", mean_ms(self.draw_list_us, count)),
            atlas_sync_ms = format_args!("{:.3}", mean_ms(self.atlas_sync_us, count)),
            surface_acquire_ms = format_args!("{:.3}", mean_ms(self.surface_acquire_us, count)),
            paperdoll_ms = format_args!("{:.3}", mean_ms(self.paperdoll_us, count)),
            world_record_ms = format_args!("{:.3}", mean_ms(self.world_record_us, count)),
            ui_record_ms = format_args!("{:.3}", mean_ms(self.ui_record_us, count)),
            preview_render_ms = format_args!("{:.3}", mean_ms(self.preview_render_us, count)),
            submit_ms = format_args!("{:.3}", mean_ms(self.submit_us, count)),
            present_ms = format_args!("{:.3}", mean_ms(self.present_us, count)),
            total_mean_ms = format_args!("{:.3}", mean_ms(self.total_us, count)),
            total_p95_ms = format_args!("{total_p95_ms:.3}"),
            total_max_ms = format_args!("{total_max_ms:.3}"),
            "frame stage summary (cpu)"
        );
    }

    fn clear(&mut self) {
        self.sample_count = 0;
        self.tick_us = 0;
        self.draw_list_us = 0;
        self.atlas_sync_us = 0;
        self.surface_acquire_us = 0;
        self.paperdoll_us = 0;
        self.world_record_us = 0;
        self.ui_record_us = 0;
        self.preview_render_us = 0;
        self.submit_us = 0;
        self.present_us = 0;
        self.total_us = 0;
        self.total_max_us = 0;
        self.total_samples_us.clear();
    }
}

fn mean_ms(sum_us: u128, count: u64) -> f64 {
    if count == 0 {
        0.0
    } else {
        (sum_us as f64 / count as f64) / 1_000.0
    }
}

/// Aggregates presented frame stage CPU timings over 5-second windows with bounded p95 storage.
#[derive(Debug)]
pub struct FrameTelemetry {
    window_start: Instant,
    normal: FrameBucket,
    login_preview: FrameBucket,
    skipped_acquisitions: u64,
}

impl FrameTelemetry {
    #[must_use]
    pub fn new(now: Instant) -> Self {
        Self {
            window_start: now,
            normal: FrameBucket::new(),
            login_preview: FrameBucket::new(),
            skipped_acquisitions: 0,
        }
    }

    pub fn record_presented(
        &mut self,
        _now: Instant,
        kind: FrameKind,
        stages: FrameStageDurations,
    ) {
        match kind {
            FrameKind::Normal => self.normal.record(stages),
            FrameKind::LoginPreview => self.login_preview.record(stages),
        }
    }

    pub fn record_skipped_acquisition(&mut self, _now: Instant) {
        self.skipped_acquisitions += 1;
    }

    pub fn maybe_emit_summary(&mut self, now: Instant) -> bool {
        let elapsed = now.saturating_duration_since(self.window_start);
        if elapsed < SUMMARY_INTERVAL {
            return false;
        }
        let has_normal = self.normal.sample_count > 0;
        let has_preview = self.login_preview.sample_count > 0;
        let has_skipped = self.skipped_acquisitions > 0;
        if !has_normal && !has_preview && !has_skipped {
            return false;
        }

        let elapsed_secs = elapsed.as_secs_f64();
        let skipped = self.skipped_acquisitions;
        if has_normal {
            self.normal.emit(FrameKind::Normal, elapsed_secs, skipped);
        }
        if has_preview {
            self.login_preview
                .emit(FrameKind::LoginPreview, elapsed_secs, skipped);
        }
        if !has_normal && !has_preview {
            tracing::info!(
                frame_kind = "None",
                window_s = format_args!("{elapsed_secs:.2}"),
                fps = format_args!("{:.2}", 0.0),
                sample_count = 0u64,
                p95_samples = 0usize,
                p95_sample_cap = MAX_P95_SAMPLES,
                p95_resolution_us = P95_RESOLUTION_US,
                skipped_acquisitions = skipped,
                tick_ms = format_args!("{:.3}", 0.0),
                draw_list_ms = format_args!("{:.3}", 0.0),
                atlas_sync_ms = format_args!("{:.3}", 0.0),
                surface_acquire_ms = format_args!("{:.3}", 0.0),
                paperdoll_ms = format_args!("{:.3}", 0.0),
                world_record_ms = format_args!("{:.3}", 0.0),
                ui_record_ms = format_args!("{:.3}", 0.0),
                preview_render_ms = format_args!("{:.3}", 0.0),
                submit_ms = format_args!("{:.3}", 0.0),
                present_ms = format_args!("{:.3}", 0.0),
                total_mean_ms = format_args!("{:.3}", 0.0),
                total_p95_ms = format_args!("{:.3}", 0.0),
                total_max_ms = format_args!("{:.3}", 0.0),
                "frame stage summary (cpu)"
            );
        }

        self.normal.clear();
        self.login_preview.clear();
        self.skipped_acquisitions = 0;
        self.window_start = now;
        true
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    use tracing_subscriber::fmt::writer::{BoxMakeWriter, MakeWriter};

    use super::*;
    use crate::diagnostics::{build_log_filter, build_subscriber};

    #[derive(Clone, Default)]
    struct Capture(Arc<Mutex<Vec<u8>>>);

    impl Write for Capture {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for Capture {
        type Writer = Capture;

        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    fn capture_logs(f: impl FnOnce()) -> String {
        let capture = Capture::default();
        let subscriber = build_subscriber(
            BoxMakeWriter::new(capture.clone()),
            build_log_filter(None, None, None).targets,
        );
        tracing::subscriber::with_default(subscriber, f);
        let bytes = capture.0.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn nearest_rank_p95_and_sample_cap_stay_allocation_free() {
        let t0 = Instant::now();
        let mut telemetry = FrameTelemetry::new(t0);
        let initial_cap = telemetry.normal.total_samples_us.capacity();
        assert_eq!(initial_cap, MAX_P95_SAMPLES);

        for i in 1..=(MAX_P95_SAMPLES as u64 + 25) {
            telemetry.record_presented(
                t0 + Duration::from_millis(1),
                FrameKind::Normal,
                FrameStageDurations {
                    total: Duration::from_micros(i * 10),
                    ..Default::default()
                },
            );
        }
        assert_eq!(telemetry.normal.total_samples_us.len(), MAX_P95_SAMPLES);
        assert_eq!(
            telemetry.normal.total_samples_us.capacity(),
            MAX_P95_SAMPLES
        );
        // Nearest-rank p95 over 10..=40960 us (4096 samples): idx = ceil(4096*95/100)-1 = 3891 -> 3892 * 10 = 38920 us.
        let expected_idx = (MAX_P95_SAMPLES * 95).div_ceil(100).saturating_sub(1);
        assert_eq!(expected_idx, 3891);
        let p95 = telemetry.normal.p95_ms();
        assert!((p95 - 38.920).abs() < 1e-6, "got {p95}");
    }

    #[test]
    fn emits_nothing_before_interval_or_when_all_counts_zero() {
        let t0 = Instant::now();
        let mut telemetry = FrameTelemetry::new(t0);

        let log = capture_logs(|| {
            assert!(!telemetry.maybe_emit_summary(t0 + SUMMARY_INTERVAL));

            telemetry.record_presented(
                t0 + Duration::from_secs(1),
                FrameKind::Normal,
                FrameStageDurations {
                    total: Duration::from_millis(4),
                    ..Default::default()
                },
            );
            assert!(!telemetry.maybe_emit_summary(t0 + SUMMARY_INTERVAL - Duration::from_millis(1)));
        });
        assert!(log.is_empty(), "expected no output, got: {log}");
    }

    #[test]
    fn emits_separate_normal_and_login_preview_lines_and_resets_window() {
        let t0 = Instant::now();
        let mut telemetry = FrameTelemetry::new(t0);

        let log = capture_logs(|| {
            telemetry.record_presented(
                t0 + Duration::from_secs(1),
                FrameKind::Normal,
                FrameStageDurations {
                    tick: Duration::from_millis(1),
                    draw_list: Duration::from_millis(2),
                    atlas_sync: Duration::from_millis(1),
                    surface_acquire: Duration::from_millis(1),
                    paperdoll: Duration::from_millis(2),
                    world_record: Duration::from_millis(3),
                    ui_record: Duration::from_millis(1),
                    preview_render: Duration::ZERO,
                    submit: Duration::from_millis(1),
                    present: Duration::from_millis(2),
                    total: Duration::from_millis(14),
                },
            );
            telemetry.record_presented(
                t0 + Duration::from_secs(2),
                FrameKind::LoginPreview,
                FrameStageDurations {
                    ui_record: Duration::from_millis(3),
                    preview_render: Duration::from_millis(5),
                    total: Duration::from_millis(9),
                    ..Default::default()
                },
            );
            telemetry.record_skipped_acquisition(t0 + Duration::from_secs(3));

            let emit_at = t0 + SUMMARY_INTERVAL;
            assert!(telemetry.maybe_emit_summary(emit_at));
            // Immediate second call must not re-emit because counters and window_start reset.
            assert!(!telemetry.maybe_emit_summary(emit_at));
            assert!(!telemetry.maybe_emit_summary(emit_at + Duration::from_secs(4)));
        });

        let lines: Vec<_> = log.lines().collect();
        assert_eq!(lines.len(), 2, "expected 2 summary lines, got:\n{log}");
        assert!(lines[0].contains("frame_kind=Normal"));
        assert!(lines[0].contains("sample_count=1"));
        assert!(lines[0].contains("skipped_acquisitions=1"));
        assert!(lines[0].contains("paperdoll_ms=2.000"));
        assert!(lines[0].contains("total_mean_ms=14.000"));
        assert!(lines[1].contains("frame_kind=LoginPreview"));
        assert!(lines[1].contains("sample_count=1"));
        assert!(lines[1].contains("preview_render_ms=5.000"));
        assert!(lines[1].contains("submit_ms=0.000"));
    }

    #[test]
    fn skipped_only_window_emits_without_div_by_zero() {
        let t0 = Instant::now();
        let mut telemetry = FrameTelemetry::new(t0);

        let log = capture_logs(|| {
            telemetry.record_skipped_acquisition(t0 + Duration::from_secs(1));
            telemetry.record_skipped_acquisition(t0 + Duration::from_secs(2));
            assert!(telemetry.maybe_emit_summary(t0 + SUMMARY_INTERVAL));
            assert!(!telemetry.maybe_emit_summary(t0 + SUMMARY_INTERVAL * 2));
        });

        let lines: Vec<_> = log.lines().collect();
        assert_eq!(lines.len(), 1, "expected 1 summary line, got:\n{log}");
        assert!(lines[0].contains("sample_count=0"));
        assert!(lines[0].contains("skipped_acquisitions=2"));
        assert!(lines[0].contains("fps=0.00"));
        assert!(lines[0].contains("total_mean_ms=0.000"));
    }
}

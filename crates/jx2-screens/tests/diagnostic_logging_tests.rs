use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

use jx2_app::GameSession;
use jx2_screens::diagnostics::{build_log_filter, build_subscriber, BufferedLogWriter};
use jx2_screens::frame_telemetry::{
    format_window_title, FrameKind, FrameStageDurations, FrameTelemetry, WindowGraphicsInfo,
    SUMMARY_INTERVAL, TITLE_UPDATE_INTERVAL,
};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};
use jx2_world::{WorldSimulation, NPC_FIXTURE_ARCHIVE_PRECEDENCE};
use tracing_subscriber::fmt::writer::{BoxMakeWriter, MakeWriter};

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Capture {
    type Writer = Capture;
    fn make_writer(&'a self) -> Capture {
        self.clone()
    }
}

fn session() -> GameSession {
    let root = Path::new(r"D:\Games\Volam\Client-2021-Offline-Original");
    assert!(
        root.exists(),
        "real client folder missing: {}",
        root.display()
    );
    let mut vfs = VirtualFileSystem::new(root, FindFileMode::PakFirst);
    for pak in ["update_c.pak"]
        .into_iter()
        .chain(NPC_FIXTURE_ARCHIVE_PRECEDENCE.iter().copied())
    {
        vfs.add_package(
            PakArchive::open(root.join("data").join(pak))
                .unwrap_or_else(|e| panic!("cannot open {pak}: {e}")),
        );
    }
    GameSession::new(WorldSimulation::new(Arc::new(vfs)).expect("WorldSimulation must initialize"))
}

#[test]
fn unknown_s2c_opcode_warns_once_per_session_and_names_the_opcode() {
    let capture = Capture::default();
    let sub = build_subscriber(
        BoxMakeWriter::new(capture.clone()),
        build_log_filter(Some("warn"), None, None).targets,
    );
    let mut session = session();
    let frame = [0xff, 1, 2, 3, 4, 5, 6];
    tracing::subscriber::with_default(sub, || {
        for _ in 0..2 {
            let summary = session.feed_tcp_frame(&frame);
            assert_eq!(
                (
                    summary.packets_split,
                    summary.packets_failed,
                    summary.unconsumed_bytes
                ),
                (0, 0, frame.len())
            );
        }
    });
    let log = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    let warns: Vec<_> = log.lines().filter(|l| l.contains("WARN")).collect();
    assert_eq!(warns.len(), 1, "log was: {log}");
    assert!(warns[0].contains("0xff"), "{}", warns[0]);
}

#[test]
fn buffered_log_writer_buffers_info_and_flushes_on_warn_error_and_drop() {
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let log_path =
        std::env::temp_dir().join(format!("jx2_buffered_log_{}_{id}.log", std::process::id()));
    let _ = fs::remove_file(&log_path);

    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .expect("open temp log file");
    let sub = build_subscriber(
        BoxMakeWriter::new(BufferedLogWriter::new(file)),
        build_log_filter(Some("debug"), None, None).targets,
    );

    tracing::subscriber::with_default(sub, || {
        tracing::info!("buffered_info_before_warn");
        tracing::debug!("buffered_debug_before_warn");
        let mid_info = fs::read_to_string(&log_path).expect("read log after info/debug");
        assert!(
            mid_info.is_empty(),
            "INFO/DEBUG lines should stay buffered before WARN/ERROR/Drop, got: {mid_info}"
        );

        tracing::warn!("flushes_on_warn");
        let after_warn = fs::read_to_string(&log_path).expect("read log after warn");
        assert!(after_warn.contains("buffered_info_before_warn"));
        assert!(after_warn.contains("buffered_debug_before_warn"));
        assert!(after_warn.contains("flushes_on_warn"));

        tracing::info!("buffered_info_before_error");
        let before_error = fs::read_to_string(&log_path).expect("read log before error");
        assert!(!before_error.contains("buffered_info_before_error"));

        tracing::error!("flushes_on_error");
        let after_error = fs::read_to_string(&log_path).expect("read log after error");
        assert!(after_error.contains("buffered_info_before_error"));
        assert!(after_error.contains("flushes_on_error"));

        tracing::info!("buffered_info_until_drop");
        let before_drop = fs::read_to_string(&log_path).expect("read log before drop");
        assert!(!before_drop.contains("buffered_info_until_drop"));
    });

    let after_drop = fs::read_to_string(&log_path).expect("read log after drop");
    assert!(
        after_drop.contains("buffered_info_until_drop"),
        "Buffered INFO line must be flushed on Drop, got: {after_drop}"
    );
    let _ = fs::remove_file(&log_path);
}

#[test]
fn title_fps_and_frame_dt_reach_buffered_client_log_on_summary_flush() {
    let log_path = std::env::temp_dir().join(format!("jx2_telemetry_{}.log", std::process::id()));
    let file = fs::File::create(&log_path).expect("open temp log file");
    let writer = BufferedLogWriter::new(file);
    let flusher = writer.clone();
    let sub = build_subscriber(
        BoxMakeWriter::new(writer),
        build_log_filter(None, None, None).targets,
    );
    let t0 = Instant::now();
    let mut telemetry = FrameTelemetry::new(t0);

    tracing::subscriber::with_default(sub, || {
        for i in 0..30 {
            telemetry.record_presented(
                t0 + Duration::from_millis(i * 33),
                FrameKind::Normal,
                FrameStageDurations {
                    total: Duration::from_millis(2),
                    ..Default::default()
                },
            );
        }
        let sample = telemetry
            .poll_title_fps(t0 + TITLE_UPDATE_INTERVAL)
            .expect("title sample");
        assert!(
            format_window_title("Võ Lâm Truyền Kỳ 2 - Rust Client", &sample).contains("30.0 FPS")
        );
        assert!(fs::read_to_string(&log_path)
            .expect("read buffered log")
            .is_empty());

        assert!(telemetry.maybe_emit_summary(t0 + SUMMARY_INTERVAL));
        flusher.flush();
        let log = fs::read_to_string(&log_path).expect("read flushed log");
        let fps_line = log
            .lines()
            .find(|line| line.contains("client fps"))
            .expect("client fps log line");
        assert!(fps_line.contains("fps=30.0"));
        assert!(fps_line.contains("frame_ms=33.00"));
        assert!(fps_line.contains("cpu_mean_ms=2.00"));
        let summary_line = log
            .lines()
            .find(|line| line.contains("frame stage summary (cpu)"))
            .expect("frame summary log line");
        assert!(summary_line.contains("frame_dt_mean_ms=33.000"));
        assert!(summary_line.contains("frame_dt_p95_ms=33.000"));
        assert!(summary_line.contains("frame_dt_max_ms=33.000"));
    });

    drop(flusher);
    let _ = fs::remove_file(&log_path);
}

#[test]
fn window_config_reaches_client_log() {
    let capture = Capture::default();
    let sub = build_subscriber(
        BoxMakeWriter::new(capture.clone()),
        build_log_filter(None, None, None).targets,
    );
    let info = WindowGraphicsInfo {
        adapter_name: "AMD Radeon RX 9060 XT".to_string(),
        backend: wgpu::Backend::Dx12,
        device_type: wgpu::DeviceType::DiscreteGpu,
        driver: "AMD".to_string(),
        driver_info: "32.0.32015.7029".to_string(),
        supported_present_modes: vec![wgpu::PresentMode::Fifo, wgpu::PresentMode::Mailbox],
        configured_present_mode: wgpu::PresentMode::Mailbox,
        surface_width: 1024,
        surface_height: 768,
        texture_format: wgpu::TextureFormat::Bgra8Unorm,
        paint_fps: 100,
    };

    tracing::subscriber::with_default(sub, || {
        info.log_window_graphics_config();
    });

    let log = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    let lines: Vec<_> = log.lines().collect();
    assert_eq!(
        lines.len(),
        1,
        "expected 1 graphics config line, got:\n{log}"
    );
    assert!(lines[0].contains("INFO"));
    assert!(lines[0].contains("AMD Radeon RX 9060 XT"));
    assert!(lines[0].contains("backend=Dx12"));
    assert!(lines[0].contains("device_type=DiscreteGpu"));
    assert!(lines[0].contains("configured_present_mode=Mailbox"));
    assert!(lines[0].contains("surface_width=1024"));
    assert!(lines[0].contains("surface_height=768"));
    assert!(lines[0].contains("texture_format=Bgra8Unorm"));
    assert!(lines[0].contains("paint_fps=100"));
}

#[test]
fn frame_summary_counts_only_presented_frames() {
    let capture = Capture::default();
    let sub = build_subscriber(
        BoxMakeWriter::new(capture.clone()),
        build_log_filter(None, None, None).targets,
    );
    let t0 = Instant::now();
    let mut telemetry = FrameTelemetry::new(t0);

    tracing::subscriber::with_default(sub, || {
        for total_ms in [4u64, 6, 8] {
            telemetry.record_presented(
                t0 + Duration::from_secs(1),
                FrameKind::Normal,
                FrameStageDurations {
                    tick: Duration::from_millis(1),
                    world_record: Duration::from_millis(2),
                    ui_record: Duration::from_millis(1),
                    submit: Duration::from_millis(1),
                    present: Duration::from_millis(1),
                    total: Duration::from_millis(total_ms),
                    ..Default::default()
                },
            );
        }
        telemetry.record_presented(
            t0 + Duration::from_secs(2),
            FrameKind::LoginPreview,
            FrameStageDurations {
                ui_record: Duration::from_millis(3),
                preview_render: Duration::from_millis(5),
                total: Duration::from_millis(12),
                ..Default::default()
            },
        );
        telemetry.record_skipped_acquisition(t0 + Duration::from_secs(3));
        telemetry.record_skipped_acquisition(t0 + Duration::from_secs(4));

        // Before 5s elapsed: emits nothing.
        assert!(!telemetry.maybe_emit_summary(t0 + Duration::from_secs(4)));
        assert!(telemetry.maybe_emit_summary(t0 + SUMMARY_INTERVAL));

        // Second window with only skipped acquisitions: emits without div-by-zero.
        let t1 = t0 + SUMMARY_INTERVAL;
        telemetry.record_skipped_acquisition(t1 + Duration::from_secs(1));
        assert!(telemetry.maybe_emit_summary(t1 + SUMMARY_INTERVAL));
    });

    let log = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    let lines: Vec<_> = log.lines().collect();
    assert_eq!(lines.len(), 3, "expected 3 summary lines, got:\n{log}");

    assert!(lines[0].contains("frame_kind=Normal"));
    assert!(lines[0].contains("sample_count=3"));
    assert!(lines[0].contains("fps=0.60"));
    assert!(lines[0].contains("skipped_acquisitions=2"));
    assert!(lines[0].contains("p95_samples=3"));
    assert!(lines[0].contains("p95_sample_cap=4096"));
    assert!(lines[0].contains("p95_resolution_us=1"));
    assert!(lines[0].contains("total_mean_ms=6.000"));
    assert!(lines[0].contains("total_p95_ms=8.000"));
    assert!(lines[0].contains("total_max_ms=8.000"));

    assert!(lines[1].contains("frame_kind=LoginPreview"));
    assert!(lines[1].contains("sample_count=1"));
    assert!(lines[1].contains("fps=0.20"));
    assert!(lines[1].contains("skipped_acquisitions=2"));
    assert!(lines[1].contains("preview_render_ms=5.000"));
    assert!(lines[1].contains("submit_ms=0.000"));

    assert!(lines[2].contains("sample_count=0"));
    assert!(lines[2].contains("fps=0.00"));
    assert!(lines[2].contains("skipped_acquisitions=1"));
}

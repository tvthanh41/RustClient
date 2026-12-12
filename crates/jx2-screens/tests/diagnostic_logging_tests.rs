use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
};

use jx2_app::GameSession;
use jx2_screens::diagnostics::{build_log_filter, build_subscriber, BufferedLogWriter};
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
        build_log_filter(None, None, None).targets,
    );
    let mut session = session();
    tracing::subscriber::with_default(sub, || {
        for _ in 0..2 {
            let summary = session.feed_tcp_frame(&[0x30u8, 1, 2, 3, 4, 5, 6]);
            assert_eq!((summary.packets_split, summary.packets_failed), (1, 0));
        }
    });
    let log = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    let warns: Vec<_> = log.lines().filter(|l| l.contains("WARN")).collect();
    assert_eq!(warns.len(), 1, "log was: {log}");
    assert!(warns[0].contains("0x30"), "{}", warns[0]);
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

use std::{
    io::Write,
    path::Path,
    sync::{Arc, Mutex},
};

use jx2_app::GameSession;
use jx2_screens::diagnostics::{build_log_filter, build_subscriber};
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

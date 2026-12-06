use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_screens::host::open_legacy_sprite_source;
use jx2_vfs::{hash_virtual_path, MAGIC_PACK, PAK_HEADER_SIZE};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(name: &str) -> Self {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "jx2_screens_bootstrap_{name}_{}_{seq}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_minimal_pak(path: &Path, virtual_path: &str, payload: &[u8]) {
    let hash = hash_virtual_path(virtual_path);
    let u_size = payload.len() as u32;
    let data_offset = PAK_HEADER_SIZE as u32;
    let index_offset = data_offset + u_size;
    let mut buf = Vec::new();
    buf.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    buf.extend_from_slice(&1u32.to_le_bytes());
    buf.extend_from_slice(&index_offset.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&[0u8; 12]);
    buf.extend_from_slice(payload);
    buf.extend_from_slice(&hash.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&u_size.to_le_bytes());
    buf.extend_from_slice(&u_size.to_le_bytes());
    fs::write(path, buf).expect("write minimal pak");
}

#[test]
fn open_legacy_sprite_source_matches_mixed_case_paks() {
    let temp = TempDirGuard::new("mixed_case_pak");
    let data_dir = temp.path().join("Data");
    fs::create_dir_all(&data_dir).expect("create Data dir");
    write_minimal_pak(&data_dir.join("Ui.pak"), r"\ui\dummy.txt", b"ok");

    let source = open_legacy_sprite_source(&data_dir).expect("open mixed-case pak source");
    assert!(
        source.is_some(),
        "expected Ui.pak in Data dir to resolve via case-insensitive lookup"
    );

    let empty_dir = temp.path().join("Empty");
    fs::create_dir_all(&empty_dir).expect("create Empty dir");
    assert!(
        open_legacy_sprite_source(&empty_dir)
            .expect("empty dir should not error")
            .is_none(),
        "expected None when no legacy PAKs are present"
    );
}

#[test]
fn jx2_client_binary_rejects_unknown_cli_flag_cleanly() {
    let temp = TempDirGuard::new("unknown_cli_flag");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_jx2-client"))
        .current_dir(temp.path())
        .env("JX2_CLIENT_DIR", temp.path())
        .arg("--invalid-flag")
        .output()
        .expect("run jx2-client with invalid flag");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("jx2-client"),
        "expected stderr to mention jx2-client, got: {stderr}"
    );
    assert!(
        !temp.path().join("logs").exists(),
        "expected logs directory not to be created on CLI parse failure"
    );
}

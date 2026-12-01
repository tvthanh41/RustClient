use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use jx2_vfs::{MAGIC_PACK, PAK_HEADER_SIZE};

const PACKAGE_INI: &str = "[Package]\nPath=data\n6=base.pak\n2=patch.pak\n";

struct TestProfile(PathBuf);

impl TestProfile {
    fn new() -> Self {
        static NEXT_PROFILE: AtomicUsize = AtomicUsize::new(0);
        let sequence = NEXT_PROFILE.fetch_add(1, Ordering::Relaxed);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "pak hash audit - thử nghiệm - {} - {now} - {sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn with_packages(patch_compression: u32) -> Self {
        let profile = Self::new();
        fs::write(profile.0.join("package.ini"), PACKAGE_INI).unwrap();
        let data_dir = profile.0.join("data");
        fs::create_dir(&data_dir).unwrap();
        write_pak(
            &data_dir.join("patch.pak"),
            &[(0x11, b"UPD", patch_compression)],
        );
        write_pak(
            &data_dir.join("base.pak"),
            &[(0x11, b"BASE!", 0), (0x22, b"ONLY", 0)],
        );
        profile
    }

    fn audit(&self, operands: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_pak_hash_audit"))
            .arg(&self.0)
            .args(operands)
            .output()
            .unwrap()
    }
}

impl Drop for TestProfile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_pak(path: &Path, entries: &[(u32, &[u8], u32)]) {
    let data_offset = PAK_HEADER_SIZE as u32;
    let payload_size: u32 = entries.iter().map(|(_, bytes, _)| bytes.len() as u32).sum();
    let index_offset = data_offset + payload_size;

    let mut archive = Vec::new();
    archive.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    archive.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    archive.extend_from_slice(&index_offset.to_le_bytes());
    archive.extend_from_slice(&data_offset.to_le_bytes());
    archive.extend_from_slice(&[0; 16]);

    let mut index = Vec::new();
    for &(hash, payload, compression) in entries {
        let offset = archive.len() as u32;
        let size = payload.len() as u32;
        archive.extend_from_slice(payload);
        index.extend_from_slice(&hash.to_le_bytes());
        index.extend_from_slice(&offset.to_le_bytes());
        index.extend_from_slice(&size.to_le_bytes());
        index.extend_from_slice(&(size | compression).to_le_bytes());
    }
    archive.extend(index);
    fs::write(path, archive).unwrap();
}

#[test]
fn pak_hash_audit_reports_selected_duplicate_base_only_and_missing() {
    let profile = TestProfile::with_packages(0);
    let output = profile.audit(&["0X11", "22", "0x33"]);

    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "0x00000011 selected patch.pak offset=32 size=3",
            "0x00000011 shadowed base.pak offset=32 size=5",
            "0x00000011 read=ok bytes=3",
            "0x00000022 selected base.pak offset=37 size=4",
            "0x00000022 read=ok bytes=4",
            "0x00000033 missing",
        ]
    );
}

#[test]
fn pak_hash_audit_rejects_a_late_invalid_operand() {
    let profile = TestProfile::with_packages(0);
    let output = profile.audit(&["11", "0xGG"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("Usage: pak_hash_audit"));
}

#[test]
fn pak_hash_audit_reports_unreadable_selected_entry() {
    let profile = TestProfile::with_packages(0x4000_0000);
    let output = profile.audit(&["11", "22"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "0x00000011 selected patch.pak offset=32 size=3",
            "0x00000011 shadowed base.pak offset=32 size=5",
            "0x00000011 read=error",
            "0x00000022 selected base.pak offset=37 size=4",
            "0x00000022 read=ok bytes=4",
        ]
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("0x00000011 patch.pak"), "{stderr}");
}

#[test]
fn pak_hash_audit_rejects_unmounted_profiles() {
    let profile = TestProfile::new();
    let missing_ini = profile.audit(&["11"]);
    assert_eq!(missing_ini.status.code(), Some(1));
    assert!(missing_ini.stdout.is_empty());
    assert!(String::from_utf8(missing_ini.stderr)
        .unwrap()
        .contains("Missing package.ini"));

    fs::write(
        profile.0.join("package.ini"),
        "[Package]\nPath=data\n0=missing.pak\n",
    )
    .unwrap();
    let no_mounts = profile.audit(&["11"]);
    assert_eq!(no_mounts.status.code(), Some(1));
    assert!(no_mounts.stdout.is_empty());
    assert!(String::from_utf8(no_mounts.stderr)
        .unwrap()
        .contains("No mounted archives"));
}

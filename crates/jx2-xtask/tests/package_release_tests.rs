use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use jx2_vfs::{hash_virtual_path, VfsError, MAGIC_PACK, PAK_HEADER_SIZE};
use jx2_xtask::{
    install_side_by_side, package_release, sha256_hex, verify_client_install,
    MAX_RELEASE_BINARY_BYTES,
};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "jx2_xtask_test_{label}_{}_{seq}",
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

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_minimal_pak(path: &Path, virtual_path: &str, payload: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create pak parent dir");
    }

    let data_offset = PAK_HEADER_SIZE as u32;
    let index_offset = data_offset + payload.len() as u32;
    let mut bytes = Vec::with_capacity(PAK_HEADER_SIZE + payload.len() + 16);

    bytes.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&index_offset.to_le_bytes());
    bytes.extend_from_slice(&data_offset.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.resize(PAK_HEADER_SIZE, 0);

    bytes.extend_from_slice(payload);

    bytes.extend_from_slice(&hash_virtual_path(virtual_path).to_le_bytes());
    bytes.extend_from_slice(&data_offset.to_le_bytes());
    bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());

    fs::write(path, bytes).expect("write minimal pak");
}

#[test]
fn sha256_matches_fips_180_4_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}

#[test]
fn package_release_stages_binary_readme_and_sha256sums_and_enforces_size_limit() {
    let tmp = TempDir::new("package");
    let src_bin = tmp.path().join("jx2-client.exe");
    let bin_bytes = b"MZ-dummy-jx2-client-binary";
    fs::write(&src_bin, bin_bytes).expect("write dummy binary");

    let out_root = tmp.path().join("dist");
    let report = package_release("x86_64-pc-windows-msvc", &src_bin, &out_root)
        .expect("package_release should succeed");

    assert_eq!(report.out_dir, out_root.join("x86_64-pc-windows-msvc"));
    assert_eq!(report.staged_binary, report.out_dir.join("jx2-client.exe"));
    assert_eq!(report.binary_bytes, bin_bytes.len() as u64);
    assert_eq!(report.binary_sha256, sha256_hex(bin_bytes));
    assert_eq!(report.checksums_path, report.out_dir.join("SHA256SUMS.txt"));
    assert_eq!(
        fs::read(&report.staged_binary).expect("read staged binary"),
        bin_bytes
    );

    let readme_path = report.out_dir.join("README.txt");
    let readme = fs::read_to_string(&readme_path).expect("read README.txt");
    assert!(readme.contains("JX2_CLIENT_DIR"));
    assert!(readme.contains("BISHOP_ADDR"));
    assert!(readme.contains("License: MIT OR Apache-2.0"));

    let checksums = fs::read_to_string(&report.checksums_path).expect("read SHA256SUMS.txt");
    assert!(checksums.contains(&format!("{}  jx2-client.exe\n", report.binary_sha256)));
    assert!(checksums.contains(&format!("{}  README.txt\n", sha256_hex(readme.as_bytes()))));

    let audit_bin = tmp.path().join("PAK_HASH_AUDIT.exe");
    fs::write(&audit_bin, b"audit").expect("write audit bin");
    let audit_err = package_release("x86_64-pc-windows-msvc", &audit_bin, &out_root)
        .expect_err("pak_hash_audit must be rejected");
    assert!(audit_err.to_ascii_lowercase().contains("pak_hash_audit"));

    let oversized_bin = tmp.path().join("oversized.exe");
    let file = File::create(&oversized_bin).expect("create oversized bin");
    file.set_len(MAX_RELEASE_BINARY_BYTES + 1)
        .expect("extend oversized bin");
    let size_err = package_release("x86_64-pc-windows-msvc", &oversized_bin, &out_root)
        .expect_err("oversized binary must be rejected");
    assert!(size_err.contains("exceeding"));
}

#[test]
fn verify_client_install_validates_temp_client_and_real_client_read_only() {
    let tmp = TempDir::new("verify");
    let client_dir = tmp.path();

    fs::write(
        client_dir.join("EopiVip.ini"),
        "[Package]\r\nPath=\\data\r\n0=font.pak\r\n1=ui.pak\r\n",
    )
    .expect("write EopiVip.ini");
    write_minimal_pak(
        &client_dir.join("data").join("font.pak"),
        "\\font\\a.fnt",
        b"font",
    );
    write_minimal_pak(
        &client_dir.join("data").join("ui.pak"),
        "\\ui\\login.ini",
        b"ui",
    );

    let report = verify_client_install(client_dir).expect("temp client install should verify");
    assert_eq!(report.package_ini_name, "EopiVip.ini");
    assert_eq!(report.package_count, 2);
    assert_eq!(report.package_names, vec!["font.pak", "ui.pak"]);

    let missing_ui = TempDir::new("verify_missing_ui");
    fs::write(
        missing_ui.path().join("package.ini"),
        "[Package]\nPath=\\data\n0=font.pak\n",
    )
    .expect("write package.ini");
    write_minimal_pak(
        &missing_ui.path().join("data").join("font.pak"),
        "\\font\\a.fnt",
        b"font",
    );
    let err =
        verify_client_install(missing_ui.path()).expect_err("missing ui.pak/shiina.pak must fail");
    assert!(err.contains("shiina.pak"));

    let real_client_dir = std::env::var_os("JX2_CLIENT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Games\Volam\Client-2021-Offline-Original"));
    if real_client_dir.is_dir() {
        let real_report =
            verify_client_install(&real_client_dir).expect("real client install should verify");
        assert!(real_report.package_count > 0);
        assert!(real_report
            .package_names
            .iter()
            .any(|name| name.eq_ignore_ascii_case("font.pak")));
    }
}

#[test]
fn install_side_by_side_never_overwrites_legacy_z_exe() {
    let tmp = TempDir::new("side_by_side");
    let client_dir = tmp.path().join("client");
    fs::create_dir_all(&client_dir).expect("create client dir");

    let legacy_z = client_dir.join("z.exe");
    let sentinel = b"LEGACY-Z-EXE-SENTINEL-BYTES";
    fs::write(&legacy_z, sentinel).expect("write sentinel z.exe");

    let new_bin = tmp.path().join("staged-jx2-client.exe");
    let new_bytes = b"NEW-RUST-JX2-CLIENT-BYTES";
    fs::write(&new_bin, new_bytes).expect("write new client binary");

    let empty_target_err = install_side_by_side(&new_bin, &client_dir, "   ")
        .expect_err("whitespace target must be rejected");
    assert!(
        empty_target_err.contains("target"),
        "expected error mentioning target, got: {empty_target_err}"
    );

    let dest = install_side_by_side(&new_bin, &client_dir, "x86_64-pc-windows-msvc")
        .expect("side-by-side install should succeed");

    assert_eq!(dest, client_dir.join("jx2-client.exe"));
    assert_eq!(fs::read(&dest).expect("read installed binary"), new_bytes);
    assert_eq!(
        fs::read(&legacy_z).expect("read sentinel z.exe"),
        sentinel,
        "legacy z.exe must remain untouched"
    );
}

#[test]
fn verify_client_install_rejects_corrupt_listed_pak() {
    let tmp = TempDir::new("verify_corrupt_pak");
    let client_dir = tmp.path();

    fs::write(
        client_dir.join("EopiVip.ini"),
        "[Package]\r\nPath=\\data\r\n0=font.pak\r\n1=ui.pak\r\n2=maps.pak\r\n",
    )
    .expect("write EopiVip.ini");
    write_minimal_pak(
        &client_dir.join("data").join("font.pak"),
        "\\font\\a.fnt",
        b"font",
    );
    write_minimal_pak(
        &client_dir.join("data").join("ui.pak"),
        "\\ui\\login.ini",
        b"ui",
    );
    let corrupt_bytes = b"NOT_A_VALID_PAK_HEADER";
    fs::write(client_dir.join("data").join("maps.pak"), corrupt_bytes)
        .expect("write corrupt maps.pak");

    let err = verify_client_install(client_dir)
        .expect_err("corrupt listed maps.pak must cause verify_client_install to fail");
    let expected_vfs_err = VfsError::HeaderTooSmall(corrupt_bytes.len()).to_string();
    assert!(
        err.contains("failed to initialize VFS")
            && err.contains("EopiVip.ini")
            && err.contains(&expected_vfs_err),
        "expected VFS strict-init error with '{expected_vfs_err}', got: {err}"
    );
}

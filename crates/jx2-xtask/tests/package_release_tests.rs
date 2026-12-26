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

fn stage_dummy(label: &str, target: &str, bin_name: &str) -> (TempDir, jx2_xtask::PackageReport) {
    let tmp = TempDir::new(label);
    let src_bin = tmp.path().join(bin_name);
    fs::write(&src_bin, b"ELF-OR-MACHO-DUMMY-BINARY").expect("write dummy binary");
    let report = package_release(target, &src_bin, &tmp.path().join("dist"))
        .expect("package_release should succeed");
    (tmp, report)
}

#[test]
fn package_release_stages_macos_app_bundle_with_info_plist() {
    let (_tmp, report) = stage_dummy("macos_app", "aarch64-apple-darwin", "jx2-client");
    assert!(report.out_dir.join("jx2-client").is_file());
    let readme = fs::read_to_string(report.out_dir.join("README.txt")).expect("read README.txt");
    assert!(!report.out_dir.join("AppDir").exists());

    let contents = report.out_dir.join("JX2Client.app").join("Contents");
    assert!(contents.join("Resources").is_dir());
    let macos_bin = contents.join("MacOS").join("jx2-client");
    assert_eq!(
        fs::read(&macos_bin).expect("read macos bin"),
        b"ELF-OR-MACHO-DUMMY-BINARY"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&macos_bin)
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755);
    }

    let plist = fs::read_to_string(contents.join("Info.plist")).expect("read Info.plist");
    let version = format!("<string>{}</string>", env!("CARGO_PKG_VERSION"));
    for expected in [
        "<key>CFBundleIdentifier</key><string>com.jx2.rustclient</string>",
        "<string>JX2Client</string>",
        "<string>JX2 Client</string>",
        "<string>jx2-client</string>",
        "<string>APPL</string>",
        version.as_str(),
        "<true/>",
        "<string>10.15</string>",
        "<string>NSApplication</string>",
    ] {
        assert!(plist.contains(expected), "Info.plist missing '{expected}'");
    }

    let checksums = fs::read_to_string(&report.checksums_path).expect("read SHA256SUMS.txt");
    assert!(!checksums.contains('\\'));
    let actual: Vec<&str> = checksums.lines().collect();
    assert_eq!(
        actual,
        vec![
            format!("{}  jx2-client", report.binary_sha256),
            format!("{}  README.txt", sha256_hex(readme.as_bytes())),
            format!(
                "{}  JX2Client.app/Contents/MacOS/jx2-client",
                report.binary_sha256
            ),
            format!(
                "{}  JX2Client.app/Contents/Info.plist",
                sha256_hex(plist.as_bytes())
            ),
        ]
    );
}

#[test]
fn package_release_stages_linux_appdir_desktop_and_apprun() {
    let (_tmp, report) = stage_dummy("linux_appdir", "x86_64-unknown-linux-gnu", "jx2-client");
    assert!(report.out_dir.join("jx2-client").is_file());
    let readme = fs::read_to_string(report.out_dir.join("README.txt")).expect("read README.txt");
    assert!(!report.out_dir.join("JX2Client.app").exists());

    let appdir = report.out_dir.join("AppDir");
    let app_bin = appdir.join("usr").join("bin").join("jx2-client");
    assert_eq!(
        fs::read(&app_bin).expect("read AppDir bin"),
        b"ELF-OR-MACHO-DUMMY-BINARY"
    );
    let desktop = fs::read_to_string(appdir.join("jx2-client.desktop")).expect("read desktop");
    for expected in [
        "[Desktop Entry]",
        "Type=Application",
        "Name=JX2 Client",
        "Exec=jx2-client",
        "Icon=jx2-client",
        "Terminal=false",
        "Categories=Game;",
    ] {
        assert!(
            desktop.contains(expected),
            "desktop entry missing '{expected}'"
        );
    }

    let apprun_path = appdir.join("AppRun");
    let apprun = fs::read_to_string(&apprun_path).expect("read AppRun");
    assert!(apprun.starts_with("#!/bin/sh\n"));
    assert!(apprun.contains("exec \"$HERE/usr/bin/jx2-client\" \"$@\""));
    assert!(!apprun.contains('\r'));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for path in [&apprun_path, &app_bin] {
            let mode = fs::metadata(path).expect("metadata").permissions().mode();
            assert_eq!(mode & 0o777, 0o755);
        }
    }

    let checksums = fs::read_to_string(&report.checksums_path).expect("read SHA256SUMS.txt");
    assert!(!checksums.contains('\\'));
    let actual: Vec<&str> = checksums.lines().collect();
    assert_eq!(
        actual,
        vec![
            format!("{}  jx2-client", report.binary_sha256),
            format!("{}  README.txt", sha256_hex(readme.as_bytes())),
            format!("{}  AppDir/usr/bin/jx2-client", report.binary_sha256),
            format!(
                "{}  AppDir/jx2-client.desktop",
                sha256_hex(desktop.as_bytes())
            ),
            format!("{}  AppDir/AppRun", sha256_hex(apprun.as_bytes())),
        ]
    );
}

#[test]
fn package_release_keeps_flat_layout_for_windows_target() {
    let (_tmp, report) = stage_dummy("windows_flat", "x86_64-pc-windows-msvc", "jx2-client.exe");
    assert!(report.out_dir.join("jx2-client.exe").is_file());
    assert!(report.out_dir.join("README.txt").is_file());
    assert!(report.checksums_path.is_file());
    assert!(!report.out_dir.join("JX2Client.app").exists());
    assert!(!report.out_dir.join("AppDir").exists());
    let checksums = fs::read_to_string(&report.checksums_path).expect("read SHA256SUMS.txt");
    assert_eq!(checksums.lines().count(), 2);
}

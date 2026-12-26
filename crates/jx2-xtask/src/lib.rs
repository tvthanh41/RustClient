//! Cross-platform release packager and read-only client-install verifier.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use jx2_vfs::{resolve_package_ini, FindFileMode, VfsConfig, VirtualFileSystem};

pub const MAX_RELEASE_BINARY_BYTES: u64 = 15 * 1024 * 1024;
pub const PROTECTED_LEGACY_FILES: &[&str] = &[
    "z.exe",
    "jxq.exe",
    "so2game.exe",
    "autovl2.exe",
    "config.exe",
];

const README_FILENAME: &str = "README.txt";
const CHECKSUMS_FILENAME: &str = "SHA256SUMS.txt";

/// Result of staging a release bundle under `out_dir`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageReport {
    pub out_dir: PathBuf,
    pub staged_binary: PathBuf,
    pub binary_bytes: u64,
    pub binary_sha256: String,
    pub checksums_path: PathBuf,
}

/// Read-only verification summary for an existing client installation directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallVerifyReport {
    pub package_ini_name: String,
    pub package_count: usize,
    pub package_names: Vec<String>,
}

/// Returns the platform-appropriate client binary filename for a target triple.
pub fn binary_filename_for_target(target: &str) -> &'static str {
    if target.contains("windows") {
        "jx2-client.exe"
    } else {
        "jx2-client"
    }
}

/// Computes the lowercase hex FIPS 180-4 SHA-256 digest of `data`.
pub fn sha256_hex(data: &[u8]) -> String {
    const H0: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h = H0;
    let bit_len = (data.len() as u64) * 8;
    let mut msg = Vec::with_capacity((data.len() + 9 + 63) & !63);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut out = String::with_capacity(64);
    for word in h {
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

/// Validates that `bin_path` is an eligible release client binary within the 15 MB budget.
pub fn validate_release_binary(bin_path: &Path) -> Result<u64, String> {
    if !bin_path.is_file() {
        return Err(format!(
            "release binary '{}' does not exist or is not a regular file",
            bin_path.display()
        ));
    }

    if bin_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .is_some_and(|stem| stem.eq_ignore_ascii_case("pak_hash_audit"))
    {
        return Err(format!(
            "refusing to package internal audit tool '{}'",
            bin_path.display()
        ));
    }

    let len = fs::metadata(bin_path)
        .map_err(|e| format!("failed to read metadata for '{}': {e}", bin_path.display()))?
        .len();

    if len > MAX_RELEASE_BINARY_BYTES {
        return Err(format!(
            "release binary '{}' is {len} bytes, exceeding the {MAX_RELEASE_BINARY_BYTES}-byte (< 15 MB) budget",
            bin_path.display()
        ));
    }

    Ok(len)
}

/// Stages a release bundle under `out_root/<target>/` with flat drop-in files, platform bundle artifacts (macOS `.app` or Linux `AppDir`), and `SHA256SUMS.txt`.
pub fn package_release(
    target: &str,
    bin_path: &Path,
    out_root: &Path,
) -> Result<PackageReport, String> {
    if target.trim().is_empty() {
        return Err("target triple must not be empty".to_string());
    }

    let binary_bytes = validate_release_binary(bin_path)?;
    let out_dir = out_root.join(target);
    fs::create_dir_all(&out_dir)
        .map_err(|e| format!("failed to create staging dir '{}': {e}", out_dir.display()))?;

    let bin_name = binary_filename_for_target(target);
    let staged_binary = out_dir.join(bin_name);
    fs::copy(bin_path, &staged_binary).map_err(|e| {
        format!(
            "failed to copy '{}' to '{}': {e}",
            bin_path.display(),
            staged_binary.display()
        )
    })?;
    set_executable_permissions(&staged_binary)?;

    let readme_content = build_readme_text(target, bin_name);
    let readme_path = out_dir.join(README_FILENAME);
    fs::write(&readme_path, readme_content.as_bytes())
        .map_err(|e| format!("failed to write '{}': {e}", readme_path.display()))?;

    let staged_bytes = fs::read(&staged_binary)
        .map_err(|e| format!("failed to read '{}': {e}", staged_binary.display()))?;
    let binary_sha256 = sha256_hex(&staged_bytes);
    let readme_sha256 = sha256_hex(readme_content.as_bytes());

    // See docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md §8
    let extra_artifacts = if target.contains("apple-darwin") {
        stage_macos_app(&out_dir, &staged_binary, &binary_sha256)?
    } else if target.contains("linux") {
        stage_linux_appdir(&out_dir, &staged_binary, &binary_sha256)?
    } else {
        Vec::new()
    };
    let mut checksums_content =
        format!("{binary_sha256}  {bin_name}\n{readme_sha256}  {README_FILENAME}\n");
    for (rel_path, digest) in &extra_artifacts {
        let _ = writeln!(&mut checksums_content, "{digest}  {rel_path}");
    }
    let checksums_path = out_dir.join(CHECKSUMS_FILENAME);
    write_artifact(&checksums_path, checksums_content.as_bytes())?;

    Ok(PackageReport {
        out_dir,
        staged_binary,
        binary_bytes,
        binary_sha256,
        checksums_path,
    })
}

/// Validates an existing client directory strictly read-only via `jx2-vfs`.
pub fn verify_client_install(client_dir: &Path) -> Result<InstallVerifyReport, String> {
    if !client_dir.is_dir() {
        return Err(format!(
            "client directory '{}' does not exist or is not a directory",
            client_dir.display()
        ));
    }

    let (_ini_path, package_ini_name) = resolve_package_ini(client_dir).ok_or_else(|| {
        format!(
            "no package INI (EopiVip.ini / EoPiVIP.ini / package.ini) found in '{}'",
            client_dir.display()
        )
    })?;

    let vfs = VirtualFileSystem::init_strict(VfsConfig {
        root_dir: client_dir.to_path_buf(),
        package_ini_name: package_ini_name.clone(),
        find_mode: FindFileMode::PakFirst,
    })
    .map_err(|e| {
        format!(
            "failed to initialize VFS from '{}' ({package_ini_name}): {e}",
            client_dir.display()
        )
    })?;

    let package_count = vfs.package_count();
    if package_count == 0 {
        return Err(format!(
            "no valid PAK archives mounted from '{}' ({package_ini_name})",
            client_dir.display()
        ));
    }

    let package_names = vfs.package_names();
    let lower_names: Vec<String> = package_names
        .iter()
        .map(|name| name.to_ascii_lowercase())
        .collect();

    if !lower_names.iter().any(|name| name == "font.pak") {
        return Err(format!(
            "required archive 'font.pak' not mounted from '{}' ({package_ini_name}); mounted: {}",
            client_dir.display(),
            package_names.join(", ")
        ));
    }

    if !lower_names
        .iter()
        .any(|name| name == "shiina.pak" || name == "ui.pak")
    {
        return Err(format!(
            "required archive 'shiina.pak' or 'ui.pak' not mounted from '{}' ({package_ini_name}); mounted: {}",
            client_dir.display(),
            package_names.join(", ")
        ));
    }

    Ok(InstallVerifyReport {
        package_ini_name,
        package_count,
        package_names,
    })
}

/// Copies only `jx2-client[.exe]` alongside legacy files in `client_dir`, never overwriting protected binaries.
pub fn install_side_by_side(
    bin_path: &Path,
    client_dir: &Path,
    target: &str,
) -> Result<PathBuf, String> {
    if target.trim().is_empty() {
        return Err("target triple must not be empty".to_string());
    }

    if !client_dir.is_dir() {
        return Err(format!(
            "client directory '{}' does not exist or is not a directory",
            client_dir.display()
        ));
    }

    validate_release_binary(bin_path)?;

    let dest_name = binary_filename_for_target(target);
    assert!(
        !PROTECTED_LEGACY_FILES
            .iter()
            .any(|protected| protected.eq_ignore_ascii_case(dest_name)),
        "destination '{dest_name}' collides with protected legacy file"
    );

    let dest_path = client_dir.join(dest_name);
    fs::copy(bin_path, &dest_path).map_err(|e| {
        format!(
            "failed to copy '{}' to '{}': {e}",
            bin_path.display(),
            dest_path.display()
        )
    })?;
    set_executable_permissions(&dest_path)?;

    Ok(dest_path)
}

fn build_readme_text(target: &str, bin_name: &str) -> String {
    format!(
        "JX2 Rust Client ({target})\n\
         ========================================\n\
         \n\
         Usage:\n\
         1. Zero-config drop-in (recommended):\n\
            Copy `{bin_name}` directly into your JX2 client directory alongside `data/`\n\
            and `EopiVip.ini` (or `package.ini`). All legacy files remain untouched\n\
            (side-by-side install). Double-click `{bin_name}` or launch from any working\n\
            directory.\n\
         \n\
         2. Optional environment overrides:\n\
            - JX2_CLIENT_DIR : Override path to the client install root directory.\n\
            - JX2_DATA_DIR   : Override path to the `data/` directory (or install root).\n\
            - BISHOP_ADDR    : Override login server socket address (e.g. 127.0.0.1:32489);\n\
                               falls back to settings/connectings.ini and config.ini.\n\
         \n\
         Logs:\n\
         - Written to `<install_root>/logs/jx2-client.log` when writable.\n\
         \n\
         License: MIT OR Apache-2.0\n"
    )
}

type Artifacts = Vec<(&'static str, String)>;
const LINUX_DESKTOP_ENTRY: &str = "\
[Desktop Entry]\n\
Type=Application\n\
Name=JX2 Client\n\
Comment=Vo Lam Truyen Ky 2 Rust Client\n\
Exec=jx2-client\n\
Icon=jx2-client\n\
Terminal=false\n\
Categories=Game;\n";

// LF-only script so staging on Windows still produces a valid Unix AppRun.
const LINUX_APPRUN: &str = "\
#!/bin/sh\n\
HERE=\"$(dirname \"$(readlink -f \"$0\")\")\"\n\
exec \"$HERE/usr/bin/jx2-client\" \"$@\"\n";

fn copy_executable(src: &Path, dst: &Path) -> Result<(), String> {
    fs::copy(src, dst).map_err(|e| {
        format!(
            "failed to copy '{}' to '{}': {e}",
            src.display(),
            dst.display()
        )
    })?;
    set_executable_permissions(dst)
}
fn write_artifact(path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|e| format!("failed to write '{}': {e}", path.display()))
}

fn build_macos_info_plist() -> String {
    let v = env!("CARGO_PKG_VERSION");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\"><dict>\n\
         <key>CFBundleIdentifier</key><string>com.jx2.rustclient</string>\n\
         <key>CFBundleName</key><string>JX2Client</string>\n\
         <key>CFBundleDisplayName</key><string>JX2 Client</string>\n\
         <key>CFBundleExecutable</key><string>jx2-client</string>\n\
         <key>CFBundlePackageType</key><string>APPL</string>\n\
         <key>CFBundleShortVersionString</key><string>{v}</string>\n\
         <key>CFBundleVersion</key><string>{v}</string>\n\
         <key>NSHighResolutionCapable</key><true/>\n\
         <key>LSMinimumSystemVersion</key><string>10.15</string>\n\
         <key>NSPrincipalClass</key><string>NSApplication</string>\n\
         </dict></plist>\n"
    )
}

fn stage_macos_app(out_dir: &Path, bin: &Path, sha: &str) -> Result<Artifacts, String> {
    let contents = out_dir.join("JX2Client.app").join("Contents");
    let macos_dir = contents.join("MacOS");
    for dir in [&macos_dir, &contents.join("Resources")] {
        fs::create_dir_all(dir)
            .map_err(|e| format!("failed to create '{}': {e}", dir.display()))?;
    }
    copy_executable(bin, &macos_dir.join("jx2-client"))?;
    let plist = build_macos_info_plist();
    write_artifact(&contents.join("Info.plist"), plist.as_bytes())?;
    Ok(vec![
        ("JX2Client.app/Contents/MacOS/jx2-client", sha.to_string()),
        (
            "JX2Client.app/Contents/Info.plist",
            sha256_hex(plist.as_bytes()),
        ),
    ])
}

fn stage_linux_appdir(out_dir: &Path, bin: &Path, sha: &str) -> Result<Artifacts, String> {
    let appdir = out_dir.join("AppDir");
    let usr_bin = appdir.join("usr").join("bin");
    fs::create_dir_all(&usr_bin)
        .map_err(|e| format!("failed to create '{}': {e}", usr_bin.display()))?;
    copy_executable(bin, &usr_bin.join("jx2-client"))?;
    write_artifact(
        &appdir.join("jx2-client.desktop"),
        LINUX_DESKTOP_ENTRY.as_bytes(),
    )?;
    let apprun = appdir.join("AppRun");
    write_artifact(&apprun, LINUX_APPRUN.as_bytes())?;
    set_executable_permissions(&apprun)?;
    Ok(vec![
        ("AppDir/usr/bin/jx2-client", sha.to_string()),
        (
            "AppDir/jx2-client.desktop",
            sha256_hex(LINUX_DESKTOP_ENTRY.as_bytes()),
        ),
        ("AppDir/AppRun", sha256_hex(LINUX_APPRUN.as_bytes())),
    ])
}

#[cfg(unix)]
fn set_executable_permissions(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let mut perms = fs::metadata(path)
        .map_err(|e| format!("failed to read permissions for '{}': {e}", path.display()))?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms)
        .map_err(|e| format!("failed to set 0o755 on '{}': {e}", path.display()))
}

#[cfg(not(unix))]
fn set_executable_permissions(_path: &Path) -> Result<(), String> {
    Ok(())
}

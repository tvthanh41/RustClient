use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::ExitCode;

use jx2_vfs::{FindFileMode, VfsConfig, VirtualFileSystem};

fn main() -> ExitCode {
    let Some((root_dir, hashes)) = parse_args() else {
        eprintln!("Usage: pak_hash_audit <client-root> <hex-hash> [<hex-hash> ...]");
        return ExitCode::from(2);
    };

    let package_ini = root_dir.join("package.ini");
    if !package_ini.is_file() {
        eprintln!("Missing package.ini: {}", package_ini.display());
        return ExitCode::FAILURE;
    }

    let vfs = match VirtualFileSystem::init(VfsConfig {
        root_dir,
        find_mode: FindFileMode::PakFirst,
        ..VfsConfig::default()
    }) {
        Ok(vfs) => vfs,
        Err(error) => {
            eprintln!("Failed to load profile {}: {error}", package_ini.display());
            return ExitCode::FAILURE;
        }
    };
    if vfs.packages().is_empty() {
        eprintln!("No mounted archives for {}", package_ini.display());
        return ExitCode::FAILURE;
    }

    let mut exit_code = ExitCode::SUCCESS;
    for hash in hashes {
        if !report_hash(&vfs, hash) {
            exit_code = ExitCode::FAILURE;
        }
    }
    exit_code
}

fn parse_args() -> Option<(PathBuf, Vec<u32>)> {
    let mut args = std::env::args_os().skip(1);
    let root_dir = PathBuf::from(args.next()?);
    let hashes = args
        .map(|arg| parse_hash(&arg))
        .collect::<Option<Vec<_>>>()?;
    (!hashes.is_empty()).then_some((root_dir, hashes))
}

fn parse_hash(arg: &OsStr) -> Option<u32> {
    let arg = arg.to_str()?;
    let digits = arg
        .strip_prefix("0x")
        .or_else(|| arg.strip_prefix("0X"))
        .unwrap_or(arg);
    if !(1..=8).contains(&digits.len()) || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

fn report_hash(vfs: &VirtualFileSystem, hash: u32) -> bool {
    let mut selected_archive = None;
    for archive in vfs.packages() {
        let Some(entry) = archive.find_entry(hash) else {
            continue;
        };
        let name = archive.source_name().unwrap_or("<unknown>");
        let priority = if selected_archive.is_none() {
            selected_archive = Some(name);
            "selected"
        } else {
            "shadowed"
        };
        println!(
            "{hash:#010x} {priority} {name} offset={} size={}",
            entry.offset, entry.uncompressed_size
        );
    }

    let Some(name) = selected_archive else {
        println!("{hash:#010x} missing");
        return true;
    };
    match vfs.read_file_by_hash(hash) {
        Ok(bytes) => {
            println!("{hash:#010x} read=ok bytes={}", bytes.len());
            true
        }
        Err(error) => {
            println!("{hash:#010x} read=error");
            eprintln!("{hash:#010x} {name}: {error}");
            false
        }
    }
}

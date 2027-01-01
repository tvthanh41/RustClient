use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use jx2_screens::diagnostics::*;
use jx2_screens::host::open_legacy_sprite_source;
use jx2_vfs::{hash_virtual_path, MAGIC_PACK, PAK_HEADER_SIZE};
use tracing::Level;
use tracing_subscriber::fmt::writer::BoxMakeWriter;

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
fn package_ini_pak_resolution_follows_slot_order_and_case() {
    let temp = TempDirGuard::new("package_ini_order");
    let data_dir = temp.path().join("Data");
    fs::create_dir_all(&data_dir).expect("create Data dir");
    fs::write(
        temp.path().join("EopiVip.ini"),
        "[Package]\nPath=\\data\n15=updatep_c.pak\n0=ui.pak\n",
    )
    .expect("write EopiVip.ini");
    write_minimal_pak(&data_dir.join("UI.PAK"), r"\ui\a.txt", b"a");
    write_minimal_pak(&data_dir.join("UpdateP_c.pak"), r"\ui\b.txt", b"b");

    let source = open_legacy_sprite_source(&data_dir)
        .expect("open")
        .expect("some");
    let borrowed = source.borrow();
    let names: Vec<_> = borrowed
        .archives()
        .iter()
        .map(|a| a.source_name())
        .collect();
    assert_eq!(names, vec![Some("UI.PAK"), Some("UpdateP_c.pak")]);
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

#[test]
fn log_filter_precedence_is_cli_then_jx2_then_rust_log() {
    let cli = build_log_filter(Some("warn"), Some("debug"), Some("trace"));
    assert_eq!(cli.source, "--log-level");

    let jx2 = build_log_filter(None, Some("debug"), Some("trace"));
    assert_eq!(jx2.source, "JX2_LOG");

    let rust = build_log_filter(None, None, Some("trace"));
    assert_eq!(rust.source, "RUST_LOG");

    let default = build_log_filter(None, Some("  "), None);
    assert_eq!(default.source, "default");
    assert!(default.directives.starts_with("info,wgpu=warn"));
}

#[test]
fn log_filter_bare_level_keeps_noisy_targets_warn_and_invalid_falls_back() {
    let debug = build_log_filter(Some("debug"), None, None);
    assert!(debug
        .targets
        .would_enable("jx2_screens::host", &Level::DEBUG));
    assert!(!debug
        .targets
        .would_enable("wgpu_core::device", &Level::INFO));

    let invalid = build_log_filter(Some("a=nope"), None, None);
    assert!(invalid.invalid.is_some());
    assert_eq!(invalid.source, "default");
}

#[test]
fn format_utc_stamp_matches_known_epochs() {
    assert_eq!(format_utc_stamp(0), "19700101-000000");
    assert_eq!(format_utc_stamp(951_782_400 + 3661), "20000229-010101");
    assert_eq!(format_utc_stamp(1_700_000_000), "20231114-221320");
    assert_eq!(format_utc_stamp(4_102_444_800), "21000101-000000");
}

#[test]
fn rotate_logs_renames_nonempty_and_keeps_newest_ten() {
    let temp = TempDirGuard::new("rotate_logs");
    let dir = temp.path();
    let live = dir.join("jx2-client.log");
    fs::write(&live, "x").expect("write live log");
    for nn in 0..12 {
        fs::write(
            dir.join(format!("jx2-client-20200101-0000{nn:02}.log")),
            "old",
        )
        .expect("write rotated log");
    }

    rotate_logs(&live, "20261209-010203", 10).expect("rotate logs");
    assert!(!live.exists());
    assert!(dir.join("jx2-client-20261209-010203.log").exists());

    let remaining: Vec<String> = fs::read_dir(dir)
        .expect("read dir")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with("jx2-client-") && n.ends_with(".log"))
        .collect();
    assert_eq!(remaining.len(), 10);
    for gone in ["000000", "000001", "000002"] {
        assert!(!dir.join(format!("jx2-client-20200101-{gone}.log")).exists());
    }

    fs::write(&live, "").expect("write empty live log");
    rotate_logs(&live, "20261209-020304", 10).expect("rotate empty log");
    assert!(live.exists());
    assert!(!dir.join("jx2-client-20261209-020304.log").exists());

    assert_eq!(
        resolve_log_path(Some(Path::new("a/b.log")), dir),
        PathBuf::from("a/b.log")
    );
    assert_eq!(resolve_log_path(None, dir), dir.join("jx2-client.log"));
}

#[test]
fn file_log_keeps_game_info_and_drops_gpu_info_noise() {
    let temp = TempDirGuard::new("file_log_filter");
    let log_path = temp.path().join("jx2-client.log");
    let file = fs::File::create(&log_path).expect("create log file");
    let subscriber = build_subscriber(
        BoxMakeWriter::new(Mutex::new(file)),
        build_log_filter(None, None, None).targets,
    );

    tracing::subscriber::with_default(subscriber, || {
        tracing::info!("mine");
        tracing::info!(target: "wgpu_core::device", "noisy");
        tracing::warn!(target: "wgpu_core::device", "loud");
    });

    let content = fs::read_to_string(&log_path).expect("read filtered log");
    assert!(content.contains("mine"));
    assert!(!content.contains("noisy"));
    assert!(content.contains("loud"));
}

fn build_synthetic_asf(cell: u16) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"ASF\0");
    bytes.extend_from_slice(&4u32.to_le_bytes()); // data_size
    bytes.extend_from_slice(&1u32.to_le_bytes()); // glyph_count
    bytes.extend_from_slice(&cell.to_le_bytes());
    bytes.extend_from_slice(&cell.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes()); // offset[0]
    bytes.resize(bytes.len() + 4, 0);
    bytes
}

fn build_font_pak_bytes(entries: &[(u32, u16)]) -> Vec<u8> {
    let mut sorted: Vec<_> = entries
        .iter()
        .map(|&(h, c)| (h, build_synthetic_asf(c)))
        .collect();
    sorted.sort_by_key(|(hash, _)| *hash);
    let data_offset = PAK_HEADER_SIZE as u32;
    let mut payloads = Vec::new();
    let mut index = Vec::with_capacity(sorted.len());
    for (hash, data) in sorted {
        let offset = data_offset + payloads.len() as u32;
        let size = data.len() as u32;
        payloads.extend_from_slice(&data);
        index.push((hash, offset, size));
    }
    let index_offset = data_offset + payloads.len() as u32;
    let mut buf = Vec::with_capacity(index_offset as usize + index.len() * 16);
    buf.extend_from_slice(&MAGIC_PACK.to_le_bytes());
    buf.extend_from_slice(&(index.len() as u32).to_le_bytes());
    buf.extend_from_slice(&index_offset.to_le_bytes());
    buf.extend_from_slice(&data_offset.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&[0u8; 12]);
    buf.extend_from_slice(&payloads);
    for (hash, offset, size) in index {
        buf.extend_from_slice(&hash.to_le_bytes());
        buf.extend_from_slice(&offset.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
    }
    buf
}

#[test]
fn startup_fonts_covers_full_printable_ascii_range() {
    use jx2_text::{AdvanceMode, AsfMeasurer, TextMeasurer};

    let fonts = jx2_screens::host::startup_fonts().expect("startup fonts");
    let font = fonts.by_height(12).expect("12-pixel startup font");
    for code in 32u8..=126 {
        assert!(
            !font.is_blank(u16::from(code)),
            "missing offset for {:?}",
            char::from(code)
        );
    }

    let space = font.glyph(u16::from(b' ')).unwrap().unwrap();
    assert!(space.is_empty());
    assert_eq!(
        AsfMeasurer::new(font, AdvanceMode::InkFit).advance(u32::from(' ')),
        5.0
    );
}

#[test]
fn load_runtime_fonts_from_vfs_prefers_vfs_and_falls_back_to_startup_fonts() {
    let hashes = jx2_text::font::FONT_HASHES;
    let pak_bytes = build_font_pak_bytes(&[(hashes[0], 16), (hashes[1], 12), (hashes[2], 14)]);
    let pak = jx2_vfs::PakArchive::from_bytes(pak_bytes).expect("valid font pak");
    let mut populated_vfs = jx2_vfs::Vfs::new(".", jx2_vfs::FindFileMode::PakFirst);
    populated_vfs.add_package(pak);

    let loaded = jx2_screens::host::load_runtime_fonts_from_vfs(Some(&populated_vfs), None)
        .expect("load runtime fonts from populated vfs");
    let heights: Vec<u16> = loaded
        .fonts()
        .iter()
        .map(|f| f.header().cell_height)
        .collect();
    assert_eq!(heights, vec![12, 14, 16]);

    let empty_vfs = jx2_vfs::Vfs::new(".", jx2_vfs::FindFileMode::PakFirst);
    let fallback_empty = jx2_screens::host::load_runtime_fonts_from_vfs(Some(&empty_vfs), None)
        .expect("fallback from empty vfs");
    let fallback_empty_heights: Vec<u16> = fallback_empty
        .fonts()
        .iter()
        .map(|f| f.header().cell_height)
        .collect();
    assert_eq!(fallback_empty_heights, vec![12]);

    let fallback_none =
        jx2_screens::host::load_runtime_fonts_from_vfs(None, None).expect("fallback from none");
    let fallback_none_heights: Vec<u16> = fallback_none
        .fonts()
        .iter()
        .map(|f| f.header().cell_height)
        .collect();
    assert_eq!(fallback_none_heights, vec![12]);
}

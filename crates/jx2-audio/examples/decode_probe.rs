//! Ví dụ/kiểm chứng: quét toàn bộ `sound.pak` để đo khả năng giải mã thực tế (AC-2 — Task-09-01).
//!
//! ```powershell
//! cargo run -p jx2-audio --example decode_probe --release
//! ```
//!
//! Kết quả dùng để đối chiếu với bảng định dạng trong
//! `docs/tasks/FEAT-09/RE-FINDINGS.md` §4.5 (876 entry: 644 nén aPLib, 232 raw).

use std::{collections::BTreeMap, path::PathBuf, time::Instant};

use jx2_audio::{decode, decode::probe};

const DEFAULT_DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| DEFAULT_DATA_DIR.to_string()),
    );
    let pak_path = data_dir.join("sound.pak");
    if !pak_path.exists() {
        eprintln!("Không tìm thấy: {}", pak_path.display());
        return Ok(());
    }

    let pak = jx2_vfs::PakArchive::open(&pak_path)?;
    let total = pak.entries().len();
    println!("== {} — {total} entry ==", pak_path.display());

    let started = Instant::now();
    let mut ok = 0usize;
    let mut fail = 0usize;
    let mut formats: BTreeMap<(u16, u16, u32, u16), usize> = BTreeMap::new();
    let mut unusual = 0usize;
    let mut failures: Vec<(u32, String)> = Vec::new();

    for entry in pak.entries() {
        let label = format!("{:08x}", entry.hash);
        let bytes = match pak.read_file_by_hash(entry.hash) {
            Ok(bytes) => bytes,
            Err(err) => {
                fail += 1;
                failures.push((entry.hash, format!("VFS: {err}")));
                continue;
            }
        };

        if let Some(info) = probe::inspect_wav(&bytes) {
            *formats
                .entry((
                    info.format_tag,
                    info.channels,
                    info.sample_rate,
                    info.bits_per_sample,
                ))
                .or_default() += 1;
            if info.is_unusual() {
                unusual += 1;
            }
        }

        match decode::decode_bytes(bytes, &label) {
            Ok(audio) => {
                ok += 1;
                if ok <= 3 {
                    println!(
                        "  mẫu OK {label}: {} Hz, {} frame, {:?}",
                        audio.info.sample_rate, audio.info.frames, audio.info.duration
                    );
                }
            }
            Err(err) => {
                fail += 1;
                failures.push((entry.hash, err.to_string()));
            }
        }
    }

    let elapsed = started.elapsed();
    println!("\n--- Kết quả ---");
    println!("Tổng entry      : {total}");
    println!("Giải mã OK      : {ok}");
    println!("Thất bại        : {fail}");
    println!("Định dạng lạ    : {unusual}");
    println!("Thời gian quét  : {elapsed:?}");

    println!("\n--- Phân bố định dạng WAV (tag, kênh, Hz, bit) ---");
    for ((tag, ch, rate, bits), count) in &formats {
        println!("  tag=0x{tag:04X} ch={ch} rate={rate} bits={bits} -> {count}");
    }

    if !failures.is_empty() {
        println!("\n--- Danh sách lỗi (hash, lý do) ---");
        for (hash, reason) in &failures {
            println!("  {hash:08x}  {reason}");
        }
    }

    let threshold = total.saturating_sub(6);
    if ok < threshold {
        eprintln!(
            "\nCẢNH BÁO: số entry giải mã được ({ok}) thấp hơn ngưỡng kỳ vọng ({threshold})."
        );
    }
    Ok(())
}

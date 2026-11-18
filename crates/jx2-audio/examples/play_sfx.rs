//! Ví dụ: phát 30 tiếng UI/Game theo `\settings\sound_list.txt` (Task-09-02, AC-8).
//!
//! ```powershell
//! cargo run -p jx2-audio --example play_sfx
//! ```
//!
//! Tham số tuỳ chọn: thư mục `data` của client gốc.

use std::{path::PathBuf, sync::Arc, thread, time::Duration};

use jx2_audio::{bank::parse_sound_list, AudioEngine, PlayOutcome, SfxParams};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

const DEFAULT_DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| DEFAULT_DATA_DIR.to_string()),
    );
    if !data_dir.join("sound.pak").exists() {
        eprintln!("Không tìm thấy sound.pak trong {}", data_dir.display());
        return Ok(());
    }

    let mut vfs = VirtualFileSystem::new(&data_dir, FindFileMode::PakFirst);
    for pak in ["sound.pak", "settings.pak"] {
        let path = data_dir.join(pak);
        if path.exists() {
            vfs.load_package(&path)?;
        }
    }
    let vfs = Arc::new(vfs);

    let mut audio = AudioEngine::new(Arc::clone(&vfs))?;
    println!("== Thiết bị đã mở ==");

    // 1) Nạp trước toàn bộ bảng âm thanh UI/Game (tương đương preload của bản gốc).
    let (selected, report) = audio.preload_sound_list()?;
    println!(
        "Preload: chọn {selected} dòng, OK {}/{selected} (cache {} clip, ~{} KB)",
        report.success_count(),
        audio.bank().len(),
        audio.bank().estimated_bytes() / 1024
    );
    for (name, err) in &report.failed {
        println!("  LỖI {name}: {err}");
    }

    // 2) Phát lần lượt mọi tiếng trong bảng (dùng byte gốc để các tên CJK/GBK vẫn đúng hash).
    let raw = vfs.read(jx2_audio::SOUND_LIST_PATH)?;
    for (idx, entry) in parse_sound_list(&raw).iter().enumerate() {
        let outcome = audio.play_sfx_raw(&entry.raw_name)?;
        println!(
            "[{:02}] {:<28} {} -> {outcome:?}",
            idx + 1,
            entry.section,
            entry.display
        );
        thread::sleep(Duration::from_millis(350));
    }

    // 3) Minh hoạ giới hạn 3 voice/tên: bấm liên tiếp 4 lần cùng một tiếng.
    let click = r"\sound\sound_i001.wav";
    println!("\n== 4 lần bấm liên tiếp {click} ==");
    for attempt in 1..=4 {
        let outcome = audio.play_sfx(click)?;
        println!("  lần {attempt}: {outcome:?}");
        assert!(
            !matches!(outcome, PlayOutcome::SkippedVoiceLimit) || attempt == 4,
            "chỉ lần thứ 4 mới được vượt giới hạn 3 voice"
        );
    }
    thread::sleep(Duration::from_millis(600));
    audio.stop_all_sfx();

    // 4) Minh hoạ pan: cùng một tiếng phát lệch trái/phải.
    println!("\n== Pan trái/phải ==");
    for (label, pan) in [("trái", -1.0f32), ("giữa", 0.0), ("phải", 1.0)] {
        let outcome = audio.play_sfx_with(
            r"\sound\sound_i003.wav",
            SfxParams {
                gain: 0.9,
                pan,
                looping: false,
            },
        )?;
        println!("  {label:<5} pan={pan:+.1} -> {outcome:?}");
        thread::sleep(Duration::from_millis(450));
    }

    println!(
        "\nThống kê cache: hits={} misses={} loads={} evictions={} failures={}",
        audio.bank().stats().hits,
        audio.bank().stats().misses,
        audio.bank().stats().loads,
        audio.bank().stats().evictions,
        audio.bank().stats().failures,
    );
    Ok(())
}

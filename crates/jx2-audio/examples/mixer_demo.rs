//! Ví dụ: Mixer 4 bus + ramp + crossfade + lưu cấu hình (Task-09-03, AC-9).
//!
//! ```powershell
//! cargo run -p jx2-audio --example mixer_demo
//! ```
//!
//! Trình diễn: phát `Music150.mp3` → hạ âm lượng nhạc có ramp → crossfade sang `mpemei.mp3`
//! → mute/unmute → ghi `audio.ini` vào thư mục tạm.

use std::{path::PathBuf, sync::Arc, thread, time::Duration};

use jx2_audio::{AudioEngine, Bus, DEFAULT_CROSSFADE};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

const DEFAULT_DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";
const FRAME: Duration = Duration::from_millis(16);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| DEFAULT_DATA_DIR.to_string()),
    );
    if !data_dir.join("music.pak").exists() {
        eprintln!("Không tìm thấy music.pak trong {}", data_dir.display());
        return Ok(());
    }

    let mut vfs = VirtualFileSystem::new(&data_dir, FindFileMode::PakFirst);
    vfs.load_package(data_dir.join("music.pak"))?;

    // Thư mục tạm cho `audio.ini` để không đụng dữ liệu client gốc.
    let config_root = std::env::temp_dir().join("jx2_audio_mixer_demo");
    let _ = std::fs::remove_dir_all(&config_root);

    let mut audio = AudioEngine::new(Arc::new(vfs))?.with_config_root(&config_root)?;
    let cfg = audio.mixer_config();
    println!(
        "Mặc định: Master={} Music={} Sfx={} Ambient={}",
        cfg.master, cfg.music, cfg.sfx, cfg.ambient
    );

    audio.play_music(r"\music\Music150.mp3")?;
    run_frames(&mut audio, 60);
    println!(
        "Đang phát Music150.mp3 — Music gain = {:.3}",
        audio.mixer().gain(Bus::Music)
    );

    // 1) Hạ âm lượng nhạc 100 → 30 (có ramp 40 ms).
    println!("\n== Ramp Music 100 → 30 ==");
    audio.set_volume(Bus::Music, 100);
    run_frames(&mut audio, 20);
    audio.set_volume(Bus::Music, 30);
    for step in 0..6 {
        run_frames(&mut audio, 1);
        println!(
            "  frame {step}: gain = {:.4} (đích {:.4})",
            audio.mixer().gain(Bus::Music),
            audio.mixer().target(Bus::Music)
        );
    }
    run_frames(&mut audio, 20);

    // 2) Crossfade sang bài khác trong 1,5 s.
    println!("\n== Crossfade Music150 → mpemei (1,5 s) ==");
    audio.crossfade_music(r"\music\mpemei.mp3", DEFAULT_CROSSFADE)?;
    for step in 0..=6 {
        run_frames(&mut audio, 16); // ~256 ms mỗi bước
        println!(
            "  {:>4} ms: crossfading = {}, bài = {:?}",
            step * 256,
            audio.music().is_crossfading(),
            audio.music().current_path()
        );
    }
    run_frames(&mut audio, 30);
    println!("Sau crossfade: đang phát = {}", audio.is_music_playing());

    // 3) Mute / unmute (giữ nguyên slider).
    println!("\n== Mute/unmute Music ==");
    audio.set_muted(Bus::Music, true);
    run_frames(&mut audio, 30);
    println!(
        "  mute: gain = {:.3}, slider vẫn = {}",
        audio.mixer().gain(Bus::Music),
        audio.volume(Bus::Music)
    );
    audio.set_muted(Bus::Music, false);
    run_frames(&mut audio, 30);
    println!("  unmute: gain = {:.3}", audio.mixer().gain(Bus::Music));

    // 4) Lưu cấu hình.
    let written = audio.save_config()?;
    let ini = jx2_audio::config::config_path(&config_root);
    println!("\nĐã ghi cấu hình: {written} → {}", ini.display());
    if let Ok(text) = std::fs::read_to_string(&ini) {
        print!("{text}");
    }

    run_frames(&mut audio, 30);
    audio.stop_music();
    println!("Kết thúc.");
    Ok(())
}

/// Chạy `n` frame giả lập 16 ms, đúng như vòng lặp game sẽ gọi `AudioEngine::update`.
fn run_frames(audio: &mut AudioEngine, n: usize) {
    for _ in 0..n {
        audio.update(FRAME);
        thread::sleep(FRAME);
    }
}

//! Ví dụ: dạo một vòng trong bản đồ — nhạc theo map + tiếng quái không gian hoá (Task-09-04).
//!
//! ```powershell
//! cargo run -p jx2-audio --example audio_walkthrough
//! ```

use std::{path::PathBuf, sync::Arc, thread, time::Duration};

use jx2_audio::{
    spatial::DEFAULT_MAX_DISTANCE, AudioEngine, PlayOutcome, DEFAULT_CROSSFADE, MUSIC_LIST_PATH,
};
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
    for pak in ["music.pak", "sound.pak", "settings.pak"] {
        let path = data_dir.join(pak);
        if path.exists() {
            vfs.load_package(&path)?;
        }
    }

    let mut audio = AudioEngine::new(Arc::new(vfs))?;
    audio.preload_sound_list()?;

    let table = audio.music_table()?;
    println!(
        "Bảng nhạc: {} bài, {} bản đồ (nguồn: {MUSIC_LIST_PATH})",
        table.list_len(),
        table.map_len()
    );

    // Nhân vật đứng ở gốc toạ độ; vào bản đồ 152 (Minh Giáo).
    audio.set_listener(0.0, 0.0);
    match audio.play_music_for_map(152)? {
        Some(path) => println!("Bản đồ 152 → {path}"),
        None => println!("Bản đồ 152 không có nhạc"),
    }
    run(&mut audio, 40);

    // Dạo quanh: nguồn âm ở 4 khoảng cách/hướng, max = 5000.
    println!("\n== Thử tiếng quái quanh người nghe (max = {DEFAULT_MAX_DISTANCE}) ==");
    let monster = r"\sound\sound_i005.wav";
    for (label, x, y) in [
        ("bên trái 200", -200.0f32, 0.0f32),
        ("bên phải 200", 200.0, 0.0),
        ("giữa 0", 0.0, 0.0),
        ("xa 4000", 4000.0, 0.0),
        ("ngoài tầm 5500", 5500.0, 0.0),
    ] {
        let outcome: PlayOutcome = audio.play_sfx_at(monster, x, y)?;
        let what = match outcome {
            PlayOutcome::Played { voice } => format!("phát (voice {voice})"),
            PlayOutcome::SkippedSilent => "bỏ qua (im lặng)".to_string(),
            PlayOutcome::SkippedVoiceLimit => "bỏ qua (hết voice)".to_string(),
            PlayOutcome::SkippedOutOfRange => "bỏ qua (ngoài tầm nghe)".to_string(),
        };
        println!("  {label:<16} → {what}");
        run(&mut audio, 25);
    }

    // Đổi bản đồ ⇒ crossfade nhạc.
    println!("\n== Chuyển sang bản đồ 303 (Nga Mi) ==");
    if let Some(path) = audio.play_music_for_map(303)? {
        println!("  nhạc mới: {path}");
    }
    for step in 0..=5 {
        run(&mut audio, 16);
        println!(
            "  {:>4} ms: crossfading = {}",
            step * 256,
            audio.music().is_crossfading()
        );
    }
    run(&mut audio, 30);

    // Đổi âm lượng để thấy mixer có tác dụng.
    println!("\n== Hạ nhạc nền xuống 25, SFX 60 ==");
    audio.set_volume(jx2_audio::Bus::Music, 25);
    audio.set_volume(jx2_audio::Bus::Sfx, 60);
    run(&mut audio, 30);
    println!(
        "  gain Music = {:.3}, gain SFX (bus) = {:.3}",
        audio.mixer().gain(jx2_audio::Bus::Music),
        audio.sfx().bus_gain()
    );

    audio.stop_all_sfx();
    audio.stop_music();
    run(&mut audio, 5);
    println!("\nKết thúc. Crossfade mặc định = {:?}", DEFAULT_CROSSFADE);
    Ok(())
}

fn run(audio: &mut AudioEngine, frames: usize) {
    for _ in 0..frames {
        audio.update(FRAME);
        thread::sleep(FRAME);
    }
}

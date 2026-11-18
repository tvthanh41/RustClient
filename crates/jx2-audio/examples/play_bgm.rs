//! Ví dụ: phát nhạc nền trực tiếp từ `music.pak` (FEAT-09 / Task-09-01).
//!
//! ```powershell
//! cargo run -p jx2-audio --example play_bgm
//! cargo run -p jx2-audio --example play_bgm -- "D:\Games\Volam\Client-2021-Offline-Original\data" "\music\mpemei.mp3"
//! ```
//!
//! Tham số (tuỳ chọn):
//! 1. Thư mục `data` của client gốc.
//! 2. Đường dẫn ảo của bài nhạc (mặc định `\music\Music150.mp3` — bản đồ 200 "Biện Kinh").

use std::{path::PathBuf, sync::Arc, thread, time::Duration};

use jx2_audio::AudioEngine;
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

const DEFAULT_DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";
const DEFAULT_TRACK: &str = r"\music\Music150.mp3";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let data_dir = PathBuf::from(args.next().unwrap_or_else(|| DEFAULT_DATA_DIR.to_string()));
    let track = args.next().unwrap_or_else(|| DEFAULT_TRACK.to_string());

    let music_pak = data_dir.join("music.pak");
    if !music_pak.exists() {
        eprintln!("Không tìm thấy: {}", music_pak.display());
        return Ok(());
    }

    let mut vfs = VirtualFileSystem::new(&data_dir, FindFileMode::PakFirst);
    vfs.load_package(&music_pak)?;
    // Nạp thêm sound.pak để sau này dùng cho SFX (không bắt buộc cho ví dụ này).
    let sound_pak = data_dir.join("sound.pak");
    if sound_pak.exists() {
        if let Ok(pak) = PakArchive::open(&sound_pak) {
            vfs.add_package(pak);
        }
    }

    let mut audio = AudioEngine::new(Arc::new(vfs))?;
    audio.set_music_volume(0.8);

    println!("Đang phát {track} (lặp vô hạn, 8 giây)…");
    audio.play_music(&track)?;
    println!("is_music_playing = {}", audio.is_music_playing());

    thread::sleep(Duration::from_secs(8));

    audio.stop_music();
    thread::sleep(Duration::from_millis(120));
    println!(
        "Sau khi dừng: is_music_playing = {}",
        audio.is_music_playing()
    );
    Ok(())
}

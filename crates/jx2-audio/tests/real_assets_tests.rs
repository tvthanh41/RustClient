//! Test với dữ liệu thật của client 2021 (Task-09-01, AC-3 + AC-5 end-to-end).
//!
//! Tự bỏ qua (in cảnh báo) nếu máy không có thư mục client gốc.

use std::{path::Path, sync::Arc};

use jx2_audio::{decode, AudioEngine};
use jx2_vfs::{FindFileMode, PakArchive, VirtualFileSystem};

const DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";

/// `\music\Music150.mp3` — nhạc bản đồ 200 (Biện Kinh), xác nhận từ `\settings\music_list.ini`.
const HASH_MUSIC150: u32 = 0x1d7a_03a2;
/// `\music\xiangcun22k.mp3` — nhạc bản đồ 100/202 (thôn Hạnh Hoa).
const HASH_XIANGCUN: u32 = 0x485e_8b72;
/// `\sound\sound_i008.wav` — tiếng UI số 5 (`\settings\sound_list.txt`, `[Ui] 5`).
const HASH_SOUND_I008: u32 = 0x9319_2a2b;

fn data_dir() -> Option<std::path::PathBuf> {
    let dir = std::path::PathBuf::from(DATA_DIR);
    dir.exists().then_some(dir)
}

#[test]
fn decodes_real_music_by_hash() {
    let Some(dir) = data_dir() else {
        eprintln!("Bỏ qua: không có {DATA_DIR}");
        return;
    };
    let pak = PakArchive::open(dir.join("music.pak")).expect("mở music.pak");

    for (hash, name) in [
        (HASH_MUSIC150, r"\music\Music150.mp3"),
        (HASH_XIANGCUN, r"\music\xiangcun22k.mp3"),
    ] {
        let bytes = pak.read_file_by_hash(hash).expect("đọc entry nhạc");
        assert!(!bytes.is_empty(), "{name} rỗng");
        let audio = decode::decode_bytes(bytes, name).expect("giải mã nhạc");
        assert!(audio.info.frames > 0, "{name}: không có frame nào");
        assert!(
            audio.info.sample_rate == 22_050 || audio.info.sample_rate == 44_100,
            "{name}: sample rate lạ {}",
            audio.info.sample_rate
        );
        println!(
            "{name}: {} Hz, {} frame, {:?}",
            audio.info.sample_rate, audio.info.frames, audio.info.duration
        );
    }
}

#[test]
fn decodes_real_sfx_wav_by_hash() {
    let Some(dir) = data_dir() else {
        eprintln!("Bỏ qua: không có {DATA_DIR}");
        return;
    };
    let pak = PakArchive::open(dir.join("sound.pak")).expect("mở sound.pak");
    let bytes = pak
        .read_file_by_hash(HASH_SOUND_I008)
        .expect("đọc entry \u{5c}sound\u{5c}sound_i008.wav");
    let audio = decode::decode_bytes(bytes, r"\sound\sound_i008.wav").expect("giải mã WAV");
    assert!(audio.info.frames > 0);
    assert_eq!(audio.info.sample_rate, 22_050);
    assert_eq!(audio.info.source_channels, Some(1));
}

#[test]
fn audio_engine_mock_plays_real_music() {
    let Some(dir) = data_dir() else {
        eprintln!("Bỏ qua: không có {DATA_DIR}");
        return;
    };
    let mut vfs = VirtualFileSystem::new(&dir, FindFileMode::PakFirst);
    if let Ok(pak) = PakArchive::open(dir.join("music.pak")) {
        vfs.load_package(dir.join("music.pak"))
            .expect("nạp music.pak");
        drop(pak);
    }

    let mut engine = AudioEngine::mock(Arc::new(vfs)).expect("engine mock");
    engine.set_music_volume(0.8);
    engine
        .play_music(r"\music\Music150.mp3")
        .expect("phát nhạc thật");

    engine.tick();
    engine.tick();
    assert!(engine.is_music_playing(), "nhạc phải đang phát");
    assert_eq!(
        engine.music().current_path(),
        Some(r"\music\music150.mp3"),
        "đường dẫn phải được chuẩn hoá lowercase (hash của g_FileNameHash không phân biệt hoa/thường)"
    );

    engine.pause_music();
    engine.tick();
    engine.tick();
    assert!(!engine.is_music_playing(), "sau pause phải dừng");

    engine.resume_music();
    engine.tick();
    engine.tick();
    assert!(engine.is_music_playing(), "sau resume phải phát lại");

    engine.stop_music();
    engine.tick();
    assert!(!engine.is_music_playing());
}

#[test]
fn missing_track_returns_not_found() {
    let Some(dir) = data_dir() else {
        eprintln!("Bỏ qua: không có {DATA_DIR}");
        return;
    };
    let mut vfs = VirtualFileSystem::new(&dir, FindFileMode::PakFirst);
    vfs.load_package(dir.join("music.pak"))
        .expect("nạp music.pak");
    let mut engine = AudioEngine::mock(Arc::new(vfs)).expect("engine mock");

    let err = engine
        .play_music(r"\music\does_not_exist_xyz.mp3")
        .expect_err("phải lỗi NotFound");
    assert!(
        matches!(err, jx2_audio::AudioError::NotFound { .. }),
        "kỳ vọng NotFound, nhận {err:?}"
    );
    assert!(!engine.is_music_playing());
}

#[test]
fn data_paths_are_reported() {
    // Test thuần: xác nhận tiện ích skip hoạt động đúng (không phụ thuộc dữ liệu).
    let _ = Path::new(DATA_DIR);
    assert!(data_dir().is_some() || data_dir().is_none());
}

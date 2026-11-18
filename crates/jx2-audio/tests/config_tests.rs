//! Test lưu/đọc cấu hình âm lượng (`UserData\audio.ini`) — Task-09-03.
//!
//! Dùng thư mục tạm riêng cho mỗi test để không đụng dữ liệu thật.

use std::{fs, path::PathBuf, sync::Arc, time::Duration};

use jx2_audio::{config, AudioEngine, Bus, MixerConfig};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

/// Tạo thư mục tạm duy nhất cho một test.
fn temp_root(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "jx2_audio_cfg_{}_{}_{}",
        tag,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&dir).expect("tạo thư mục tạm");
    dir
}

fn empty_vfs() -> Arc<VirtualFileSystem> {
    Arc::new(VirtualFileSystem::new(
        PathBuf::from("."),
        FindFileMode::PakFirst,
    ))
}

fn engine(root: &PathBuf) -> AudioEngine {
    AudioEngine::mock(empty_vfs())
        .expect("engine mock")
        .with_config_root(root)
        .expect("nạp cấu hình")
}

#[test]
fn persists_and_reloads_volume() {
    let root = temp_root("roundtrip");

    {
        let mut audio = engine(&root);
        audio.set_volume(Bus::Music, 33);
        audio.set_volume(Bus::Sfx, 12);
        audio.set_muted(Bus::Ambient, true);
        assert!(audio.save_config().expect("ghi"), "phải có thay đổi để ghi");
    }

    let ini = fs::read_to_string(config::config_path(&root)).expect("tệp phải tồn tại");
    assert!(ini.contains("Music=33"), "nội dung INI: {ini}");
    assert!(ini.contains("Ambient=1"), "nội dung INI: {ini}");

    let audio = engine(&root);
    assert_eq!(audio.volume(Bus::Music), 33);
    assert_eq!(audio.volume(Bus::Sfx), 12);
    assert!(audio.is_muted(Bus::Ambient));
    assert_eq!(
        audio.volume(Bus::Ambient),
        MixerConfig::default().ambient,
        "mute giữ slider"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn atomic_write_leaves_no_temp_file() {
    let root = temp_root("atomic");
    let mut audio = engine(&root);
    audio.set_volume(Bus::Master, 66);
    audio.save_config().expect("ghi");

    let tmp = config::config_path(&root).with_extension("ini.tmp");
    assert!(!tmp.exists(), "không được để lại tệp .tmp");
    assert!(config::config_path(&root).exists());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn corrupted_file_falls_back_to_defaults() {
    let root = temp_root("corrupt");
    let path = config::config_path(&root);
    fs::create_dir_all(path.parent().unwrap()).expect("tạo UserData");
    fs::write(&path, "\u{0}\u{1}##### rác không phải ini").expect("ghi rác");

    let audio = engine(&root);
    assert_eq!(audio.mixer_config(), MixerConfig::default());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn out_of_range_values_are_clamped_on_load() {
    let root = temp_root("clamp");
    let path = config::config_path(&root);
    fs::create_dir_all(path.parent().unwrap()).expect("tạo UserData");
    fs::write(&path, "[Volume]\r\nMaster=999\r\nMusic=abc\r\nSfx=5\r\n").expect("ghi");

    let audio = engine(&root);
    assert_eq!(audio.volume(Bus::Master), 100);
    assert_eq!(audio.volume(Bus::Music), MixerConfig::default().music);
    assert_eq!(audio.volume(Bus::Sfx), 5);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn engine_writes_only_after_debounce() {
    let root = temp_root("debounce");
    let mut audio = engine(&root);

    // 60 frame × 16 ms ≈ 0,96 s kéo slider ⇒ chưa được ghi.
    for i in 0..60u32 {
        audio.set_volume(Bus::Music, (i % 100) as u8);
        audio.update(Duration::from_millis(16));
    }
    assert!(
        !config::config_path(&root).exists(),
        "chưa được ghi khi còn đang đổi"
    );

    // Im lặng thêm > 1 s ⇒ ghi đúng một lần.
    audio.update(Duration::from_secs(1));
    assert!(config::config_path(&root).exists(), "phải ghi sau debounce");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn drop_flushes_pending_changes() {
    let root = temp_root("drop");
    {
        let mut audio = engine(&root);
        audio.set_volume(Bus::Ambient, 7);
        // Không gọi save_config: `Drop` phải ghi nốt.
    }
    let text = fs::read_to_string(config::config_path(&root)).expect("Drop phải ghi tệp");
    assert!(text.contains("Ambient=7"), "nội dung: {text}");

    let _ = fs::remove_dir_all(&root);
}

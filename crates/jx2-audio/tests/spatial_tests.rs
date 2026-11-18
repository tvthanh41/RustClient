//! Test không gian hoá 2D qua `AudioEngine` (Task-09-04, AC-2..AC-5).

use std::{path::Path, sync::Arc};

use jx2_audio::{spatial, AudioEngine, Listener, PlayOutcome, SpatialConfig};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

const DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";
const PAN_RADIUS: f32 = 320.0;

fn engine() -> Option<AudioEngine> {
    let dir = std::path::PathBuf::from(DATA_DIR);
    if !dir.exists() {
        eprintln!("Bỏ qua: không có {DATA_DIR}");
        return None;
    }
    let mut vfs = VirtualFileSystem::new(&dir, FindFileMode::PakFirst);
    let path = dir.join("sound.pak");
    if path.exists() {
        vfs.load_package(&path).expect("nạp sound.pak");
    }
    Some(AudioEngine::mock(Arc::new(vfs)).expect("engine mock"))
}

#[test]
fn panning_matches_emitter_side() {
    let cfg = SpatialConfig::default();
    let listener = Listener::new(0.0, 0.0);

    let left = spatial::compute(listener, -PAN_RADIUS, 0.0, &cfg);
    assert!((left.pan + 1.0).abs() < 1e-6);
    assert!(
        (left.left - left.gain).abs() < 1e-5,
        "tai trái phải bằng gain tổng"
    );
    assert!(left.right < 1e-6);

    let right = spatial::compute(listener, PAN_RADIUS, 0.0, &cfg);
    assert!((right.pan - 1.0).abs() < 1e-6);
    assert!((right.right - right.gain).abs() < 1e-5);
    assert!(right.left < 1e-6);

    // Ở đúng bán kính pan, khoảng cách = 320 ⇒ gain còn `1 - 320/800 = 0.6`.
    assert!((left.gain - 0.6).abs() < 1e-5, "gain = {}", left.gain);

    let center = spatial::compute(listener, 0.0, 0.0, &cfg);
    assert!((center.left - center.right).abs() < 1e-6);
}

#[test]
fn source_trong_tam_nghe_duoc() {
    let Some(mut audio) = engine() else { return };
    audio.set_listener(1000.0, 500.0);
    let outcome = audio
        .play_sfx_at(r"\sound\sound_i001.wav", 1000.0, 500.0)
        .expect("phát");
    assert!(matches!(outcome, PlayOutcome::Played { .. }));
    assert_eq!(audio.sfx().active_voices(), 1);
}

#[test]
fn out_of_range_does_not_allocate_voice() {
    let Some(mut audio) = engine() else { return };
    audio.set_listener(0.0, 0.0);

    let before = audio.bank().stats();
    let outcome = audio
        .play_sfx_at(r"\sound\sound_i001.wav", 5_000.0, 5_000.0)
        .expect("không lỗi");
    assert_eq!(outcome, PlayOutcome::SkippedOutOfRange);
    assert_eq!(audio.sfx().active_voices(), 0, "không được cấp voice");
    assert_eq!(
        audio.bank().stats().loads,
        before.loads,
        "không được nạp clip khi đã cull"
    );
}

#[test]
fn ui_sfx_is_not_spatial_and_never_culled() {
    let Some(mut audio) = engine() else { return };
    audio.set_listener(0.0, 0.0);
    // `play_sfx` (không toạ độ) luôn phát, kể cả khi "người nghe" ở rất xa nguồn.
    let outcome = audio.play_sfx(r"\sound\sound_i001.wav").expect("phát");
    assert!(matches!(outcome, PlayOutcome::Played { .. }));
}

#[test]
fn nan_listener_is_safe() {
    let config = SpatialConfig {
        max_distance: 800.0,
        ..Default::default()
    };
    let g = spatial::compute(Listener::new(f32::NAN, 0.0), 0.0, 0.0, &config);
    assert!(g.culled);

    let Some(mut audio) = engine() else { return };
    audio.set_listener(f32::NAN, 0.0);
    let outcome = audio
        .play_sfx_at(r"\sound\sound_i001.wav", 0.0, 0.0)
        .expect("không panic");
    assert_eq!(outcome, PlayOutcome::SkippedOutOfRange);
}

#[test]
fn spatial_config_can_be_overridden() {
    let Some(mut audio) = engine() else { return };
    audio.set_spatial_config(SpatialConfig {
        max_distance: 50.0,
        pan_radius: 10.0,
        ..Default::default()
    });
    audio.set_listener(0.0, 0.0);
    let outcome = audio
        .play_sfx_at(r"\sound\sound_i001.wav", 100.0, 0.0)
        .expect("không lỗi");
    assert_eq!(
        outcome,
        PlayOutcome::SkippedOutOfRange,
        "cấu hình chặt hơn ⇒ cull"
    );
}

#[test]
fn missing_file_still_reports_not_found() {
    let Some(mut audio) = engine() else { return };
    audio.set_listener(0.0, 0.0);
    let err = audio
        .play_sfx_at(r"\sound\khong_ton_tai_xyz.wav", 0.0, 0.0)
        .expect_err("phải NotFound");
    assert!(matches!(err, jx2_audio::AudioError::NotFound { .. }));
}

#[test]
fn config_defaults_are_documented_values() {
    let config = SpatialConfig::default();
    assert!((config.max_distance - 800.0).abs() < f32::EPSILON);
    assert!((config.pan_radius - 320.0).abs() < f32::EPSILON);
    assert_eq!(config.rolloff, jx2_audio::Rolloff::Linear);
}

#[test]
fn ambient_config_has_infinite_range() {
    let config = SpatialConfig::ambient();
    assert!(config.max_distance.is_infinite());
    let g = spatial::compute(Listener::new(0.0, 0.0), 50_000.0, 0.0, &config);
    assert!(!g.culled);
}

#[test]
fn data_dir_helper_is_stable() {
    // Test thuần: nhánh "không có dữ liệu" vẫn tạo được engine với VFS rỗng.
    let vfs = Arc::new(VirtualFileSystem::new(
        Path::new("."),
        FindFileMode::PakFirst,
    ));
    let engine = AudioEngine::mock(vfs).expect("engine mock");
    assert_eq!(engine.listener(), Listener::default());
}

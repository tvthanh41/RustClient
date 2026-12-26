//! Test không gian hoá 2D qua `AudioEngine` (Task-09-04, AC-2..AC-5).

use std::{path::Path, sync::Arc, time::Duration};

use jx2_audio::{spatial, AudioEngine, Bus, Listener, PlayOutcome, SpatialConfig};
use jx2_vfs::{hash_bytes, FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK};

const DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";
const PAN_RADIUS: f32 = 2000.0;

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

    // At pan radius, distance = 2000 => gain = 1 - 2000/5000 = 0.6.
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
        max_distance: 5000.0,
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
    assert!((config.max_distance - 5000.0).abs() < f32::EPSILON);
    assert!((config.pan_radius - 2000.0).abs() < f32::EPSILON);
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

/// Build a tiny valid PCM16 mono WAV buffer with `frames` samples.
fn tiny_wav(sample_rate: u32, frames: usize) -> Vec<u8> {
    let data = vec![0u8; frames * 2];
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + data.len()) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    out
}

/// Build an uncompressed in-memory `PACK` archive from `(hash, payload)` pairs.
fn build_pack(mut items: Vec<(u32, Vec<u8>)>) -> PakArchive {
    items.sort_by_key(|(hash, _)| *hash);

    let header_size = 32usize;
    let mut out = vec![0u8; header_size];
    let mut index_records = Vec::with_capacity(items.len());

    for (hash, data) in &items {
        let offset = out.len() as u32;
        let len = data.len() as u32;
        out.extend_from_slice(data);
        index_records.push((*hash, offset, len));
    }

    let index_offset = out.len() as u32;
    for (hash, offset, len) in index_records {
        out.extend_from_slice(&hash.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
    }

    out[0..4].copy_from_slice(&MAGIC_PACK.to_le_bytes());
    out[4..8].copy_from_slice(&(items.len() as u32).to_le_bytes());
    out[8..12].copy_from_slice(&index_offset.to_le_bytes());
    out[12..16].copy_from_slice(&(header_size as u32).to_le_bytes());

    PakArchive::from_bytes(out).expect("valid synthetic PACK")
}

fn synthetic_engine() -> AudioEngine {
    let mut vfs = VirtualFileSystem::new(Path::new("."), FindFileMode::PakFirst);
    let pak = build_pack(vec![(hash_bytes(br"\Sound\loop.wav"), tiny_wav(8000, 8))]);
    vfs.add_package(pak);
    AudioEngine::mock(Arc::new(vfs)).expect("synthetic mock engine")
}

#[test]
fn legacy_5000_2000_mps_spatial_math() {
    let cfg = SpatialConfig::default();
    let listener = Listener::new(0.0, 0.0);

    let right_edge = spatial::compute(listener, 2000.0, 0.0, &cfg);
    assert!((right_edge.pan - 1.0).abs() < 1e-6);
    assert!((right_edge.gain - 0.6).abs() < 1e-5);
    assert!(!right_edge.culled);

    let left_edge = spatial::compute(listener, -2000.0, 0.0, &cfg);
    assert!((left_edge.pan + 1.0).abs() < 1e-6);
    assert!((left_edge.gain - 0.6).abs() < 1e-5);

    let mid = spatial::compute(listener, 1000.0, 0.0, &cfg);
    assert!((mid.pan - 0.5).abs() < 1e-6);
    assert!((mid.gain - 0.8).abs() < 1e-5);

    let out = spatial::compute(listener, 5000.0, 0.0, &cfg);
    assert!(out.culled && out.gain == 0.0);
}

#[test]
fn set_listener_updates_active_looping_voice_pan_and_gain() {
    let mut audio = synthetic_engine();
    audio.set_volume(Bus::Sfx, 100);
    audio.set_volume(Bus::Master, 100);
    audio.update(Duration::from_secs(1));
    audio.set_listener(0.0, 0.0);

    let PlayOutcome::Played { voice } = audio
        .play_sfx_at_raw_with(br"\Sound\loop.wav", 1000.0, 0.0, true)
        .expect("play looping spatial sfx")
    else {
        panic!("expected PlayOutcome::Played");
    };

    let state = audio
        .backend_mut()
        .active_sfx_voices()
        .into_iter()
        .find(|v| v.id == voice)
        .expect("active voice");
    assert!((state.pan - 0.5).abs() < 1e-5);
    assert!((state.gain - 0.8).abs() < 1e-5);

    audio.set_listener(1000.0, 0.0);
    let state = audio
        .backend_mut()
        .active_sfx_voices()
        .into_iter()
        .find(|v| v.id == voice)
        .expect("active voice at emitter");
    assert!(state.pan.abs() < 1e-5);
    assert!((state.gain - 1.0).abs() < 1e-5);

    audio.set_listener(3000.0, 0.0);
    let state = audio
        .backend_mut()
        .active_sfx_voices()
        .into_iter()
        .find(|v| v.id == voice)
        .expect("active voice on left");
    assert!((state.pan + 1.0).abs() < 1e-5);
    assert!((state.gain - 0.6).abs() < 1e-5);

    audio.set_listener(7000.0, 0.0);
    let state = audio
        .backend_mut()
        .active_sfx_voices()
        .into_iter()
        .find(|v| v.id == voice)
        .expect("muted voice remains active");
    assert_eq!(state.gain, 0.0);
    assert_eq!(audio.sfx().active_voices(), 1);

    audio.set_listener(1000.0, 0.0);
    let state = audio
        .backend_mut()
        .active_sfx_voices()
        .into_iter()
        .find(|v| v.id == voice)
        .expect("resumed voice");
    assert!((state.gain - 1.0).abs() < 1e-5);
}

#[test]
fn update_voice_position_recomputes_pan_and_stop_sfx_voice_releases() {
    let mut audio = synthetic_engine();
    audio.set_volume(Bus::Sfx, 100);
    audio.set_volume(Bus::Master, 100);
    audio.update(Duration::from_secs(1));
    audio.set_listener(0.0, 0.0);

    let PlayOutcome::Played { voice: pos_voice } = audio
        .play_sfx_at_raw_with(br"\Sound\loop.wav", 0.0, 0.0, true)
        .expect("play spatial voice")
    else {
        panic!("expected PlayOutcome::Played for pos_voice");
    };
    let PlayOutcome::Played { voice: ui_voice } = audio
        .play_sfx_raw(br"\Sound\loop.wav")
        .expect("play non-spatial voice")
    else {
        panic!("expected PlayOutcome::Played for ui_voice");
    };

    assert!(audio.update_voice_position(pos_voice, 1000.0, 0.0));
    let state = audio
        .backend_mut()
        .active_sfx_voices()
        .into_iter()
        .find(|v| v.id == pos_voice)
        .expect("active pos_voice");
    assert!((state.pan - 0.5).abs() < 1e-5);
    assert!((state.gain - 0.8).abs() < 1e-5);

    assert!(!audio.update_voice_position(ui_voice, 1000.0, 0.0));
    assert!(!audio.update_voice_position(9999, 1000.0, 0.0));

    assert!(audio.stop_sfx_voice(pos_voice));
    assert_eq!(audio.sfx().active_voices(), 1);
    assert!(!audio.stop_sfx_voice(pos_voice));
}

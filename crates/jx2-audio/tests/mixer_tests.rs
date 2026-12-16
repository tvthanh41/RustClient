//! Test tích hợp Mixer + crossfade qua `AudioEngine` (Task-09-03).
//!
//! Dùng backend mock nên **không cần thiết bị âm thanh**; các test cần dữ liệu thật thì tự bỏ qua.

use std::{path::PathBuf, sync::Arc, time::Duration};

use jx2_audio::{slider_to_gain, AudioEngine, Bus, MixerConfig, PlayOutcome, DEFAULT_CROSSFADE};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

const DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";

fn engine_with_data() -> Option<AudioEngine> {
    let dir = PathBuf::from(DATA_DIR);
    if !dir.exists() {
        eprintln!("Bỏ qua: không có {DATA_DIR}");
        return None;
    }
    let mut vfs = VirtualFileSystem::new(&dir, FindFileMode::PakFirst);
    for pak in ["music.pak", "sound.pak", "settings.pak"] {
        let path = dir.join(pak);
        if path.exists() {
            vfs.load_package(&path).expect("nạp pak");
        }
    }
    Some(AudioEngine::mock(Arc::new(vfs)).expect("engine mock"))
}

#[test]
fn master_scales_all_buses() {
    let Some(mut audio) = engine_with_data() else {
        return;
    };

    audio.set_volume(Bus::Master, 100);
    audio.set_volume(Bus::Music, 100);
    audio.update(Duration::from_millis(200));
    assert!((audio.mixer().effective(Bus::Music) - 1.0).abs() < 1e-4);

    audio.set_volume(Bus::Master, 50);
    audio.update(Duration::from_millis(200));
    assert!(
        (audio.mixer().effective(Bus::Music) - 0.25).abs() < 1e-4,
        "master 50 ⇒ gain 0.25, thực tế {}",
        audio.mixer().effective(Bus::Music)
    );
}

#[test]
fn volume_ramps_over_frames() {
    let Some(mut audio) = engine_with_data() else {
        return;
    };
    audio.set_volume(Bus::Music, 100);
    audio.update(Duration::from_millis(200));
    let start = audio.mixer().gain(Bus::Music);
    assert!((start - 1.0).abs() < 1e-4);

    audio.set_volume(Bus::Music, 0);
    // Ramp mặc định 40 ms; mỗi frame 4 ms ⇒ 10 frame là xong.
    let mut previous = start;
    for _ in 0..10 {
        audio.update(Duration::from_millis(4));
        let now = audio.mixer().gain(Bus::Music);
        assert!(now <= previous + 1e-6, "phải giảm đơn điệu");
        previous = now;
    }
    assert!((audio.mixer().gain(Bus::Music) - 0.0).abs() < 1e-6);
}

#[test]
fn muted_sfx_bus_skips_playback() {
    let Some(mut audio) = engine_with_data() else {
        return;
    };
    audio.set_volume(Bus::Sfx, 85);
    audio.set_muted(Bus::Sfx, true);
    audio.update(Duration::from_millis(300));

    let outcome = audio.play_sfx(r"\sound\sound_i001.wav").expect("không lỗi");
    assert_eq!(outcome, PlayOutcome::SkippedSilent, "bus tắt ⇒ không phát");
    assert_eq!(audio.sfx().active_voices(), 0);

    audio.set_muted(Bus::Sfx, false);
    audio.update(Duration::from_millis(300));
    let outcome = audio.play_sfx(r"\sound\sound_i001.wav").expect("không lỗi");
    assert!(matches!(outcome, PlayOutcome::Played { .. }));
}

#[test]
fn sfx_bus_gain_scales_running_voice() {
    let Some(mut audio) = engine_with_data() else {
        return;
    };
    audio.set_volume(Bus::Master, 100);
    audio.set_volume(Bus::Sfx, 100);
    audio.update(Duration::from_millis(200));

    audio.play_sfx(r"\sound\sound_i001.wav").expect("phát");
    assert_eq!(audio.sfx().active_voices(), 1);
    assert!((audio.sfx().bus_gain() - 1.0).abs() < 1e-4);

    audio.set_volume(Bus::Sfx, 50);
    audio.update(Duration::from_millis(200));
    assert!(
        (audio.sfx().bus_gain() - 0.25).abs() < 1e-4,
        "bus 50 ⇒ gain 0.25, thực tế {}",
        audio.sfx().bus_gain()
    );
}

#[test]
fn crossfade_between_two_real_tracks() {
    let Some(mut audio) = engine_with_data() else {
        return;
    };

    audio
        .play_music(r"\music\Music150.mp3")
        .expect("phát bài 1");
    audio.update(Duration::from_millis(50));
    assert!(audio.is_music_playing());
    let first_slot = audio.music().active_slot();

    audio
        .crossfade_music(r"\music\mpemei.mp3", DEFAULT_CROSSFADE)
        .expect("crossfade");
    assert!(audio.music().is_crossfading());
    assert_ne!(audio.music().active_slot(), first_slot, "phải đổi slot");

    // 1,5 s chia 100 frame 15 ms.
    for _ in 0..100 {
        audio.update(Duration::from_millis(15));
    }
    assert!(!audio.music().is_crossfading(), "phải xong sau 1,5 s");
    assert!(audio.is_music_playing());
    assert_eq!(
        audio.music().current_path(),
        Some(r"\music\mpemei.mp3"),
        "đường dẫn hiện tại là bài mới"
    );
}

#[test]
fn zero_duration_crossfade_switches_instantly() {
    let Some(mut audio) = engine_with_data() else {
        return;
    };
    audio.play_music(r"\music\Music150.mp3").expect("bài 1");
    audio.update(Duration::from_millis(50));
    audio
        .crossfade_music(r"\music\mpemei.mp3", Duration::ZERO)
        .expect("crossfade 0");
    assert!(!audio.music().is_crossfading());
}

#[test]
fn defaults_match_documented_values() {
    let Some(audio) = engine_with_data() else {
        return;
    };
    assert_eq!(audio.mixer_config(), MixerConfig::default());
    assert_eq!(audio.volume(Bus::Master), 100);
    assert_eq!(audio.volume(Bus::Music), 70);
    assert_eq!(audio.volume(Bus::Sfx), 85);
    assert_eq!(audio.volume(Bus::Ambient), 60);
    assert!((audio.mixer().gain(Bus::Music) - slider_to_gain(70)).abs() < 1e-4);
}

#[test]
fn volume_values_are_clamped() {
    let Some(mut audio) = engine_with_data() else {
        return;
    };
    audio.set_volume(Bus::Music, 255);
    assert_eq!(audio.volume(Bus::Music), 100);
    audio.set_volume(Bus::Sfx, 0);
    assert_eq!(audio.volume(Bus::Sfx), 0);
}

#[test]
fn ambient_bus_drives_ambient_playback_and_gain() {
    let Some(mut audio) = engine_with_data() else {
        return;
    };
    audio.set_volume(Bus::Master, 100);
    audio.set_volume(Bus::Ambient, 50);
    audio.update(Duration::from_millis(200));
    assert!((audio.ambient_bus_gain() - 0.25).abs() < 1e-4);

    audio
        .play_ambient(r"\sound\sound_i001.wav")
        .expect("play ambient");
    audio.update(Duration::from_millis(32));
    assert!(audio.is_ambient_playing());

    audio.set_muted(Bus::Ambient, true);
    audio.update(Duration::from_millis(200));
    assert!((audio.ambient_bus_gain() - 0.0).abs() < 1e-6);

    audio.stop_ambient();
    audio.update(Duration::from_millis(32));
    assert!(!audio.is_ambient_playing());
}

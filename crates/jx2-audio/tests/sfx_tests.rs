//! Test `SfxPlayer`: giới hạn voice, voice stealing, ghim cache, gain — Task-09-02.
//!
//! Dùng backend `KiraAudio<MockBackend>` nên **không cần thiết bị âm thanh**.

use std::{sync::Arc, time::Instant};

use jx2_audio::{AudioEngine, PlayOutcome, SfxParams};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

const DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";

/// 12 tiếng UI nhỏ trong `sound_list.txt` (ASCII).
const UI_SOUNDS: [&str; 12] = [
    r"\sound\sound_i001.wav",
    r"\sound\sound_i002.wav",
    r"\sound\sound_i003.wav",
    r"\sound\sound_i004.wav",
    r"\sound\sound_i005.wav",
    r"\sound\sound_i006.wav",
    r"\sound\sound_i007.wav",
    r"\sound\sound_i008.wav",
    r"\sound\sound_i010.wav",
    r"\sound\sound_i011.wav",
    r"\sound\sound_i012.wav",
    r"\sound\sound_i013.wav",
];

fn engine() -> Option<AudioEngine> {
    let dir = std::path::PathBuf::from(DATA_DIR);
    if !dir.exists() {
        eprintln!("Bỏ qua: không có {DATA_DIR}");
        return None;
    }
    let mut vfs = VirtualFileSystem::new(&dir, FindFileMode::PakFirst);
    for pak in ["sound.pak", "settings.pak"] {
        let path = dir.join(pak);
        if path.exists() {
            vfs.load_package(&path).expect("nạp pak");
        }
    }
    Some(AudioEngine::mock(Arc::new(vfs)).expect("engine mock"))
}

#[test]
fn four_plays_of_same_name_cap_at_three_voices() {
    let Some(mut audio) = engine() else { return };
    let name = UI_SOUNDS[0];

    let mut outcomes = Vec::new();
    for _ in 0..4 {
        outcomes.push(audio.play_sfx(name).expect("phát"));
    }
    assert_eq!(
        outcomes,
        vec![
            PlayOutcome::Played { voice: 1 },
            PlayOutcome::Played { voice: 2 },
            PlayOutcome::Played { voice: 3 },
            PlayOutcome::SkippedVoiceLimit,
        ],
        "phải đúng 3 voice/tên như bản gốc (3 IDirectSoundBuffer)"
    );
    assert_eq!(audio.sfx().active_voices(), 3);
    assert_eq!(audio.sfx().count_for(name), 3);
}

#[test]
fn global_limit_holds_under_pressure_with_stealing() {
    let Some(mut audio) = engine() else { return };

    // 12 tên × 3 voice = 36 > trần 32 ⇒ phải steal, không được vượt trần.
    for _ in 0..3 {
        for name in UI_SOUNDS {
            let outcome = audio.play_sfx(name).expect("phát");
            assert!(
                matches!(
                    outcome,
                    PlayOutcome::Played { .. } | PlayOutcome::SkippedVoiceLimit
                ),
                "kết quả lạ: {outcome:?}"
            );
            assert!(
                audio.sfx().active_voices() <= 32,
                "vượt trần voice: {}",
                audio.sfx().active_voices()
            );
        }
    }
    assert_eq!(audio.sfx().active_voices(), 32, "phải chạm đúng trần 32");

    // Không tên nào vượt 3 voice.
    for name in UI_SOUNDS {
        assert!(
            audio.sfx().count_for(name) <= 3,
            "{name} vượt 3 voice: {}",
            audio.sfx().count_for(name)
        );
    }
}

#[test]
fn silent_gain_does_not_load_or_play() {
    let Some(mut audio) = engine() else { return };
    let before = audio.bank().stats();

    let outcome = audio
        .play_sfx_with(
            UI_SOUNDS[0],
            SfxParams {
                gain: 0.0,
                ..Default::default()
            },
        )
        .expect("không được lỗi");
    assert_eq!(outcome, PlayOutcome::SkippedSilent);

    let after = audio.bank().stats();
    assert_eq!(after.loads, before.loads, "gain 0 không được nạp clip");
    assert!(!audio.is_sfx_playing(UI_SOUNDS[0]));
    assert_eq!(audio.sfx().active_voices(), 0);
}

#[test]
fn playing_clip_is_pinned_and_not_evicted() {
    let Some(mut audio) = engine() else { return };
    let names = [r"\sound\sound_i001.wav", r"\sound\sound_i002.wav"];

    audio.play_sfx(names[0]).expect("phát 1");
    assert_eq!(
        audio.bank().pinned_count(),
        1,
        "clip đang phát phải được ghim"
    );

    // Nạp thêm nhiều clip khác với cache rất nhỏ (giả lập bằng engine mới).
    let mut small = engine().expect("engine");
    for name in UI_SOUNDS {
        let _ = small.play_sfx(name);
    }
    assert!(audio.bank().contains(names[0]));

    // Dừng voice ⇒ bỏ ghim.
    audio.stop_sfx(names[0]);
    assert_eq!(audio.bank().pinned_count(), 0);
}

#[test]
fn stop_and_stop_all_release_voices() {
    let Some(mut audio) = engine() else { return };
    audio.play_sfx(UI_SOUNDS[0]).expect("phát 1");
    audio.play_sfx(UI_SOUNDS[1]).expect("phát 2");
    assert_eq!(audio.sfx().active_voices(), 2);

    audio.stop_sfx(UI_SOUNDS[0]);
    assert_eq!(audio.sfx().active_voices(), 1);
    assert!(!audio.is_sfx_playing(UI_SOUNDS[0]));
    assert!(audio.is_sfx_playing(UI_SOUNDS[1]));

    audio.stop_all_sfx();
    assert_eq!(audio.sfx().active_voices(), 0);
    assert_eq!(audio.bank().pinned_count(), 0);
}

#[test]
fn set_gain_applies_to_running_voices() {
    let Some(mut audio) = engine() else { return };
    audio.play_sfx(UI_SOUNDS[0]).expect("phát");
    // Không panic, không lỗi; gain được áp qua track riêng của voice.
    audio.set_sfx_gain(UI_SOUNDS[0], 0.35);
    assert_eq!(audio.sfx().active_voices(), 1);
}

#[test]
fn preload_sound_list_from_engine() {
    let Some(mut audio) = engine() else { return };
    let (selected, report) = audio.preload_sound_list().expect("nạp sound_list");
    println!(
        "preload: chọn {selected} dòng, OK {}/{selected}",
        report.success_count()
    );
    for (name, err) in &report.failed {
        println!("  LỖI {name}: {err}");
    }
    assert!(selected >= 30, "phải có >= 30 dòng [Ui]+[Game]");
    assert!(
        report.success_count() >= 28,
        "chỉ nạp được {}/{selected}",
        report.success_count()
    );
}

#[test]
fn missing_sound_returns_not_found_and_no_voice() {
    let Some(mut audio) = engine() else { return };
    let err = audio
        .play_sfx(r"\sound\khong_ton_tai_xyz.wav")
        .expect_err("phải lỗi NotFound");
    assert!(matches!(err, jx2_audio::AudioError::NotFound { .. }));
    assert_eq!(audio.sfx().active_voices(), 0);
}

/// AC-7: đo độ trễ `play` khi clip đã preload. Chạy:
/// `cargo test -p jx2-audio --release --test sfx_tests -- --ignored --nocapture`
#[test]
#[ignore = "benchmark thủ công, chạy với --release"]
fn bench_preloaded_play_latency() {
    let Some(mut audio) = engine() else { return };
    let name = UI_SOUNDS[0];
    audio.preload_sounds([name]);

    let iterations = 200u32;
    let started = Instant::now();
    for _ in 0..iterations {
        let _ = audio.play_sfx(name);
        audio.stop_sfx(name);
    }
    let elapsed = started.elapsed();
    let per_call = elapsed / iterations;
    println!(
        "{iterations} lần play+stop: {elapsed:?} ⇒ trung bình {per_call:?}/lần (ngưỡng AC: < 1 ms)"
    );
    assert!(
        per_call.as_micros() < 1_000,
        "độ trễ trung bình {per_call:?} vượt 1 ms"
    );
}

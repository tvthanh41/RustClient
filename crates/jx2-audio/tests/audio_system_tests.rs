//! Test end-to-end `AudioSystem` (= `AudioEngine`) với backend mock (Task-09-04, AC-8/AC-9).

use std::{path::PathBuf, sync::Arc, time::Duration};

use jx2_audio::{AudioEngine, AudioSystem, PlayOutcome};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

const DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";

fn engine() -> Option<AudioSystem> {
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

/// Nhích `n` frame 16 ms.
fn frames(audio: &mut AudioEngine, n: usize) {
    for _ in 0..n {
        audio.update(Duration::from_millis(16));
    }
}

#[test]
fn end_to_end_spatial_sfx_and_map_music() {
    let Some(mut audio) = engine() else { return };
    audio.set_listener(0.0, 0.0);

    // 4 hướng quanh người nghe — mỗi hướng một tiếng khác nhau (giới hạn 3 voice/tên).
    let sounds = [
        (r"\sound\sound_i002.wav", "trái", -200.0f32, 0.0f32),
        (r"\sound\sound_i003.wav", "phải", 200.0, 0.0),
        (r"\sound\sound_i004.wav", "trước", 0.0, -200.0),
        (r"\sound\sound_i005.wav", "sau", 0.0, 200.0),
    ];
    for (name, label, x, y) in sounds {
        let outcome = audio
            .play_sfx_at(name, x, y)
            .unwrap_or_else(|err| panic!("{label}: {err}"));
        assert!(
            matches!(outcome, PlayOutcome::Played { .. }),
            "{label}: {outcome:?}"
        );
    }
    assert_eq!(audio.sfx().active_voices(), 4);

    // Nhạc theo bản đồ 152 (Minh Giáo).
    let path = audio
        .play_music_for_map(152)
        .expect("không lỗi")
        .expect("map 152 có nhạc");
    assert_eq!(path, r"\music\mpmingjiao.mp3");
    frames(&mut audio, 10);
    assert!(audio.is_music_playing());

    audio.stop_music();
    frames(&mut audio, 2);
    assert!(!audio.is_music_playing());
}

#[test]
fn same_map_music_does_not_restart() {
    let Some(mut audio) = engine() else { return };
    audio.set_listener(0.0, 0.0);

    audio.play_music_for_map(152).expect("lần 1");
    frames(&mut audio, 5);
    let slot = audio.music().active_slot();

    // Gọi lại cùng bản đồ ⇒ không được crossfade/khởi động lại.
    let path = audio.play_music_for_map(152).expect("lần 2");
    assert_eq!(path.as_deref(), Some(r"\music\mpmingjiao.mp3"));
    assert!(!audio.music().is_crossfading(), "không được crossfade lại");
    assert_eq!(audio.music().active_slot(), slot, "không được đổi slot");
    assert!(audio.is_music_playing());
}

#[test]
fn different_map_crossfades() {
    let Some(mut audio) = engine() else { return };
    audio.play_music_for_map(152).expect("map 152");
    frames(&mut audio, 5);

    let path = audio.play_music_for_map(303).expect("map 303");
    assert_eq!(path.as_deref(), Some(r"\music\piaoyi44k.mp3"));
    assert!(audio.music().is_crossfading(), "phải crossfade khi đổi bài");

    frames(&mut audio, 100); // 1,6 s > 1,5 s
    assert!(!audio.music().is_crossfading());
    assert!(audio.is_music_playing());
}

#[test]
fn unknown_map_keeps_current_music() {
    let Some(mut audio) = engine() else { return };
    audio.play_music_for_map(152).expect("map 152");
    frames(&mut audio, 5);
    let before = audio.music().current_path().map(str::to_string);

    let result = audio.play_music_for_map(9_999).expect("không lỗi");
    assert!(result.is_none());
    assert_eq!(audio.music().current_path().map(str::to_string), before);
    assert!(!audio.music().is_crossfading());
}

#[test]
fn music_table_is_lazy_and_reused() {
    let Some(mut audio) = engine() else { return };
    let list_len = audio.music_table().expect("nạp bảng").list_len();
    assert!(list_len >= 50);
    // Gọi lại: không nạp lại (cùng dữ liệu).
    assert_eq!(audio.music_table().expect("bảng").list_len(), list_len);
}

#[test]
fn api_surface_is_callable() {
    let Some(mut audio) = engine() else { return };

    // Nhạc
    audio.set_volume(jx2_audio::Bus::Music, 55);
    assert_eq!(audio.volume(jx2_audio::Bus::Music), 55);
    audio.set_muted(jx2_audio::Bus::Sfx, false);
    assert!(!audio.is_muted(jx2_audio::Bus::Sfx));
    audio.set_listener(10.0, 20.0);
    assert_eq!(audio.listener().x, 10.0);
    let _ = audio.spatial_config();
    audio.set_spatial_config(jx2_audio::SpatialConfig::default());

    // SFX
    let _ = audio.play_sfx(r"\sound\sound_i003.wav");
    let _ = audio.play_sfx_with(
        r"\sound\sound_i003.wav",
        jx2_audio::SfxParams::default(),
    );
    let _ = audio.play_sfx_at(r"\sound\sound_i003.wav", 0.0, 0.0);
    let _ = audio.is_sfx_playing(r"\sound\sound_i003.wav");
    audio.set_sfx_gain(r"\sound\sound_i003.wav", 0.5);
    audio.stop_sfx(r"\sound\sound_i003.wav");
    audio.stop_all_sfx();

    // Bus / cấu hình
    audio.set_master_volume(0.9);
    audio.set_music_volume(0.6);
    let _ = audio.save_config().expect("không lỗi");
    let _ = audio.bank();
    let _ = audio.sfx();
    let _ = audio.music();
    audio.tick();
    frames(&mut audio, 2);
}

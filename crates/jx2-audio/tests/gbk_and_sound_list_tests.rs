use std::{path::PathBuf, sync::Arc, time::Duration};

use jx2_audio::{
    AudioEngine, AudioError, NpcActionSoundTable, PlayOutcome, SoundListTable, TitleMusicConfig,
    NPC_ACTION_SOUND_TABLE_HASH, NPC_ACTION_SOUND_TABLE_RAW_PATH,
};
use jx2_vfs::{hash_bytes, FindFileMode, PakArchive, VirtualFileSystem, MAGIC_PACK};

const DATA_DIR: &str = r"D:\Games\Volam\Client-2021-Offline-Original\data";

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

fn frames(audio: &mut AudioEngine, count: usize) {
    for _ in 0..count {
        audio.update(Duration::from_millis(16));
    }
}

#[test]
fn gbk_bgm_plays_dedups_and_crossfades_via_play_music_for_map() {
    // Raw GBK bytes: "music\011-野花.mp3" and "music\012-背景.mp3"
    let track_a_raw = b"music\\011-\xd2\xb0\xbb\xa8.mp3";
    let track_a_norm = b"\\music\\011-\xd2\xb0\xbb\xa8.mp3";
    let track_b_raw = b"music\\012-\xb1\xb3\xbe\xb0.mp3";
    let track_b_norm = b"\\music\\012-\xb1\xb3\xbe\xb0.mp3";

    let mut music_list = Vec::new();
    music_list.extend_from_slice(b"[LIST]\r\nMusic_011=");
    music_list.extend_from_slice(track_a_raw);
    music_list.extend_from_slice(b"\r\nMusic_012=");
    music_list.extend_from_slice(track_b_raw);
    music_list.extend_from_slice(b"\r\n[MAP]\r\nMap_701=11\r\nMap_702=12\r\nMap_703=11\r\n");

    let pak = build_pack(vec![
        (hash_bytes(b"\\settings\\music_list.ini"), music_list),
        (hash_bytes(track_a_norm), tiny_wav(8_000, 1_600)),
        (hash_bytes(track_b_norm), tiny_wav(8_000, 1_600)),
    ]);

    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);
    let mut audio = AudioEngine::mock(Arc::new(vfs)).expect("mock engine");

    let first = audio
        .play_music_for_map(701)
        .expect("play map 701")
        .expect("map 701 entry");
    assert!(!first.is_empty());
    assert_eq!(audio.current_music_hash(), Some(hash_bytes(track_a_norm)));
    frames(&mut audio, 4);
    assert!(audio.is_music_playing());
    let slot_before = audio.music().active_slot();

    // Same map -> skips restart and does not crossfade.
    audio.play_music_for_map(701).expect("repeat map 701");
    assert!(!audio.music().is_crossfading());
    assert_eq!(audio.music().active_slot(), slot_before);

    // Different map sharing the exact same GBK track -> also skips restart.
    audio.play_music_for_map(703).expect("shared track map 703");
    assert!(!audio.music().is_crossfading());
    assert_eq!(audio.music().active_slot(), slot_before);

    // Different GBK track -> crossfades and updates active hash.
    audio.play_music_for_map(702).expect("crossfade map 702");
    assert!(audio.music().is_crossfading());
    assert_eq!(audio.current_music_hash(), Some(hash_bytes(track_b_norm)));
    assert_ne!(audio.music().active_slot(), slot_before);

    frames(&mut audio, 100);
    assert!(!audio.music().is_crossfading());
    assert!(audio.is_music_playing());

    // Direct play_music_raw accepts non-leading-backslash raw GBK and updates active hash.
    audio
        .play_music_raw(track_a_raw, true)
        .expect("direct raw play");
    assert_eq!(audio.current_music_hash(), Some(hash_bytes(track_a_norm)));
}

#[test]
fn title_music_config_parses_just_launched_raw_gbk_paths() {
    let ini_raw_path = b"\\ui\\\xd4\xd3\xbb\xe2.ini";
    assert_eq!(hash_bytes(ini_raw_path), 0x7a1d_b3e6);

    let track_0 = b"\\music\\\xd4\xbd\xd3\xef\xc8\xfd\xc9\xfa\xc8\xfd\xca\xc0.mp3";
    // Omit leading `\` on TitleMusic_1 to verify normalization.
    let track_1_unnormalized = b"music\\\xd4\xbd\xd3\xef\xbd\xa3\xcf\xc0\xc7\xe9\xd4\xb5.mp3";
    let track_1_norm = b"\\music\\\xd4\xbd\xd3\xef\xbd\xa3\xcf\xc0\xc7\xe9\xd4\xb5.mp3";

    let mut ini = Vec::new();
    ini.extend_from_slice(b"[JustLaunched]\r\n;comment\r\nTitleMusicCount=2\r\nTitleMusic_0=");
    ini.extend_from_slice(track_0);
    ini.extend_from_slice(b"\r\nTitleMusic_1=");
    ini.extend_from_slice(track_1_unnormalized);
    ini.extend_from_slice(b"\r\nTitleMusic_2=\r\n[LevelUpTips]\r\nTitleMusic_0=\\ignored.mp3\r\n");

    let pak = build_pack(vec![
        (hash_bytes(ini_raw_path), ini),
        (hash_bytes(track_0), tiny_wav(8_000, 1_600)),
        (hash_bytes(track_1_norm), tiny_wav(8_000, 1_600)),
    ]);

    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);
    let vfs = Arc::new(vfs);

    let cfg = TitleMusicConfig::load_from_vfs(&vfs).expect("load TitleMusicConfig");
    assert_eq!(cfg.tracks(), &[track_0.to_vec(), track_1_norm.to_vec()]);

    let mut audio = AudioEngine::mock(vfs).expect("mock engine");
    audio
        .play_music_raw(&cfg.tracks()[1], true)
        .expect("play GBK title track");
    assert_eq!(audio.current_music_hash(), Some(hash_bytes(track_1_norm)));
    frames(&mut audio, 4);
    assert!(audio.is_music_playing());
}

#[test]
fn sound_list_table_resolves_ui_and_game_and_plays_via_play_sfx_raw() {
    let ui_gbk = b"\\Sound\\IB\\\xc9\xcf\xcb\xf8.wav";
    let game_ascii = b"\\Sound\\sound_i013.wav";

    let mut sound_list = Vec::new();
    sound_list.extend_from_slice(b"[Ui]\r\n0=\\Sound\\sound_i001.wav\r\n9=");
    sound_list.extend_from_slice(ui_gbk);
    sound_list.extend_from_slice(b"\r\n[Game]\r\n0=\\Sound\\sound_i003.wav\r\n13=");
    sound_list.extend_from_slice(game_ascii);
    sound_list.extend_from_slice(b"\r\n");

    let pak = build_pack(vec![
        (hash_bytes(b"\\settings\\sound_list.txt"), sound_list),
        (hash_bytes(ui_gbk), tiny_wav(8_000, 800)),
        (hash_bytes(game_ascii), tiny_wav(8_000, 800)),
    ]);

    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);
    let vfs = Arc::new(vfs);

    let table = SoundListTable::load_from_vfs(&vfs).expect("load SoundListTable");
    assert_eq!(table.ui_raw(0), Some(&b"\\Sound\\sound_i001.wav"[..]));
    assert_eq!(table.ui_raw(9), Some(&ui_gbk[..]));
    assert_eq!(table.ui_raw(16), None);
    assert_eq!(table.game_raw(0), Some(&b"\\Sound\\sound_i003.wav"[..]));
    assert_eq!(table.game_raw(13), Some(&game_ascii[..]));
    assert_eq!(table.game_raw(14), None);

    let mut audio = AudioEngine::mock(vfs).expect("mock engine");
    let ui_out = audio
        .play_sfx_raw(table.ui_raw(9).expect("ui 9"))
        .expect("play ui GBK sfx");
    let game_out = audio
        .play_sfx_raw(table.game_raw(13).expect("game 13"))
        .expect("play game sfx");
    assert!(matches!(ui_out, PlayOutcome::Played { .. }));
    assert!(matches!(game_out, PlayOutcome::Played { .. }));
    assert_eq!(audio.sfx().active_voices(), 2);
    assert_eq!(audio.sfx().bank().pinned_count(), 2);
}

#[test]
fn audio_engine_update_unpins_sfx_voices_after_playback_finishes() {
    let sfx_raw = b"\\Sound\\IB\\\xc9\xcf\xcb\xf8.wav";
    // 8 samples at 48_000 Hz finishes within a small number of MockBackend ticks.
    let pak = build_pack(vec![(hash_bytes(sfx_raw), tiny_wav(48_000, 8))]);

    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);

    let mut audio = AudioEngine::mock(Arc::new(vfs)).expect("mock engine");
    let outcome = audio.play_sfx_raw(sfx_raw).expect("play sfx");
    assert!(matches!(outcome, PlayOutcome::Played { .. }));
    assert_eq!(audio.sfx().active_voices(), 1);
    assert_eq!(audio.sfx().bank().pinned_count(), 1);

    frames(&mut audio, 64);

    assert_eq!(
        audio.sfx().active_voices(),
        0,
        "finished voice must be released during AudioEngine::update"
    );
    assert_eq!(
        audio.sfx().bank().pinned_count(),
        0,
        "finished SFX clip must be unpinned during AudioEngine::update"
    );
}

#[test]
fn real_data_sound_list_and_gbk_music_integration() {
    let dir = PathBuf::from(DATA_DIR);
    if !dir.exists() {
        eprintln!("Skipping real PAK check: missing {DATA_DIR}");
        return;
    }

    let mut vfs = VirtualFileSystem::new(&dir, FindFileMode::PakFirst);
    for pak in ["music.pak", "sound.pak", "settings.pak", "ui.pak"] {
        let path = dir.join(pak);
        if path.exists() {
            vfs.load_package(&path).expect("load pak");
        }
    }
    let vfs = Arc::new(vfs);

    let table = SoundListTable::load_from_vfs(&vfs).expect("load real sound_list.txt");
    let ui_9 = table.ui_raw(9).expect("[Ui] 9 GBK entry");
    let game_13 = table.game_raw(13).expect("[Game] 13 entry");

    let mut audio = AudioEngine::mock(Arc::clone(&vfs)).expect("mock engine");
    assert!(matches!(
        audio.play_sfx_raw(ui_9).expect("play real GBK UI sfx"),
        PlayOutcome::Played { .. }
    ));
    assert!(matches!(
        audio.play_sfx_raw(game_13).expect("play real Game sfx"),
        PlayOutcome::Played { .. }
    ));

    // Also verify TitleMusicConfig if present in loaded PAKs.
    if vfs.contains_hash(0x7a1d_b3e6) {
        let title_cfg = TitleMusicConfig::load_from_vfs(&vfs).expect("load real \\ui\\杂烩.ini");
        assert!(!title_cfg.tracks().is_empty());
        audio
            .play_music_raw(&title_cfg.tracks()[0], true)
            .expect("play real title GBK music");
        frames(&mut audio, 4);
        assert!(audio.is_music_playing());
    }

    // Verify real `\settings\music\人物动作声音表.txt` loads and resolves playable `\Sound\...` entries.
    if vfs.contains_hash(NPC_ACTION_SOUND_TABLE_HASH) {
        let npc_sounds =
            NpcActionSoundTable::load_from_vfs(&vfs).expect("load real 人物动作声音表.txt");
        assert!(
            npc_sounds.len() >= 4,
            "expected at least 4 player body rows"
        );
        let mut playable_found = false;
        for row_idx in 0..npc_sounds.len() {
            for action_idx in 0..15 {
                if let Some(raw_path) = npc_sounds.action_sound_raw(row_idx, action_idx) {
                    assert!(raw_path.starts_with(b"\\Sound\\"));
                    if vfs.contains_hash(hash_bytes(&raw_path)) {
                        let outcome = audio
                            .play_sfx_at_raw_with(&raw_path, 0.0, 0.0, false)
                            .expect("play real NPC action sfx");
                        assert!(matches!(outcome, PlayOutcome::Played { .. }));
                        playable_found = true;
                        break;
                    }
                }
            }
            if playable_found {
                break;
            }
        }
        assert!(
            playable_found,
            "expected at least one playable action sound in sound.pak"
        );
    }
}

#[test]
fn npc_action_sound_table_parses_gbk_rows_and_prepends_sound_prefix() {
    assert_eq!(
        hash_bytes(NPC_ACTION_SOUND_TABLE_RAW_PATH),
        NPC_ACTION_SOUND_TABLE_HASH
    );

    // Header row + 2 data rows (col 0 = label, cols 1..=15 = LogicalAction 0..=14).
    let mut tsv = Vec::new();
    tsv.extend_from_slice(
        b"Name\tStand\tStand1\tFightStand\tWalk\tRun\tAtk1\tAtk2\tAtk3\tMagic\tHurt\tDeath\tSit\tJump\tRideWalk\tRideRun\r\n",
    );
    // Row 0: action 3 (Walk) has GBK relative path, action 14 (RideRun) has leading `\`.
    tsv.extend_from_slice(b"BodyMale\t\t\t\t");
    tsv.extend_from_slice(b"\xbd\xc5\xb2\xbd\\walk.wav"); // `脚步\walk.wav`
    tsv.extend_from_slice(b"\t\t\t\t\t\t\t\t\t\t\t\\horse\\run.wav\r\n");
    // Row 1: already prefixed with `\Sound\`.
    tsv.extend_from_slice(b"NpcWolf\t\\Sound\\npc\\wolf_idle.wav\r\n");

    let pak = build_pack(vec![(NPC_ACTION_SOUND_TABLE_HASH, tsv)]);
    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);

    let table = NpcActionSoundTable::load_from_vfs(&vfs).expect("load synthetic table");
    assert_eq!(table.len(), 2);
    assert!(!table.is_empty());

    assert_eq!(table.action_sound_raw(0, 0), None);
    assert_eq!(
        table.action_sound_raw(0, 3),
        Some(b"\\Sound\\\xbd\xc5\xb2\xbd\\walk.wav".to_vec())
    );
    assert_eq!(
        table.action_sound_raw(0, 14),
        Some(b"\\Sound\\horse\\run.wav".to_vec())
    );
    assert_eq!(table.action_sound_raw(0, 15), None);
    assert_eq!(
        table.action_sound_raw(1, 0),
        Some(b"\\Sound\\npc\\wolf_idle.wav".to_vec())
    );
    assert_eq!(table.action_sound_raw(2, 0), None);

    // Missing table returns AudioError::NotFound.
    let empty_vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    let err = NpcActionSoundTable::load_from_vfs(&empty_vfs).expect_err("missing table");
    assert!(matches!(err, AudioError::NotFound { .. }));
}

#[test]
fn play_sfx_at_raw_with_supports_spatial_looping_and_culling() {
    let sfx_raw = b"\\Sound\\\xbd\xc5\xb2\xbd\\step.wav";
    // 8 samples at 48_000 Hz finishes quickly if non-looping, stays alive if looping.
    let pak = build_pack(vec![(hash_bytes(sfx_raw), tiny_wav(48_000, 8))]);

    let mut vfs = VirtualFileSystem::new(".", FindFileMode::PakFirst);
    vfs.add_package(pak);

    let mut audio = AudioEngine::mock(Arc::new(vfs)).expect("mock engine");
    audio.set_listener(100.0, 100.0);

    // Out-of-range looping call is culled without allocating a voice.
    let culled = audio
        .play_sfx_at_raw_with(sfx_raw, 5_000.0, 5_000.0, true)
        .expect("out-of-range spatial call");
    assert_eq!(culled, PlayOutcome::SkippedOutOfRange);
    assert_eq!(audio.sfx().active_voices(), 0);

    // In-range looping call stays active past clip duration until explicitly stopped.
    let looping_out = audio
        .play_sfx_at_raw_with(sfx_raw, 120.0, 100.0, true)
        .expect("in-range looping spatial call");
    assert!(matches!(looping_out, PlayOutcome::Played { .. }));
    assert_eq!(audio.sfx().active_voices(), 1);
    frames(&mut audio, 64);
    assert_eq!(
        audio.sfx().active_voices(),
        1,
        "looping spatial SFX must stay active past clip duration"
    );
    assert_eq!(audio.sfx().bank().pinned_count(), 1);

    audio.stop_sfx_raw(sfx_raw);
    assert_eq!(audio.sfx().active_voices(), 0);
    assert_eq!(audio.sfx().bank().pinned_count(), 0);

    // Delegated play_sfx_at_raw (looping = false) still finishes and unpins naturally.
    let oneshot_out = audio
        .play_sfx_at_raw(sfx_raw, 120.0, 100.0)
        .expect("in-range one-shot spatial call");
    assert!(matches!(oneshot_out, PlayOutcome::Played { .. }));
    assert_eq!(audio.sfx().active_voices(), 1);
    frames(&mut audio, 64);
    assert_eq!(
        audio.sfx().active_voices(),
        0,
        "one-shot spatial SFX must finish naturally"
    );
    assert_eq!(audio.sfx().bank().pinned_count(), 0);
}

# jx2-audio

Phân hệ âm thanh của client **Võ Lâm Truyền Kỳ 2** bản Rust — tái tạo `sound.dll` của Kingsoft
(`CreateSoundShell`/`ISoundShell`) bằng `kira` + `cpal` đa nền tảng.

> **Bằng chứng RE:** [`docs/tasks/FEAT-09/RE-FINDINGS.md`](../../docs/tasks/FEAT-09/RE-FINDINGS.md)
> (SHA-256 `sound.dll`, địa chỉ hàm, 12 slot `ISoundShell`, định dạng dữ liệu PAK/WAV/MP3/AIFF).

## Đối chiếu bản gốc → Rust

| `sound.dll` (2005–2021) | `jx2-audio` |
| :--- | :--- |
| Export `CreateSoundShell` → `ISoundShell` 12 slot | `AudioEngine` (+ alias `AudioSystem`) |
| `PlayMusic(file, loop)` / `StopMusic` / `SetMusicVolume` / `IsMusicPlaying` | `play_music` / `stop_music` / `set_volume(Bus::Music, 0..100)` / `is_music_playing` |
| `PlaySfx(name, pan, volume, loop)` | `play_sfx` / `play_sfx_with` / `play_sfx_at` |
| `StopSfx` / `SetSfxVolume` / `IsSfxPlaying` / `StopAllSfx` | `stop_sfx` / `set_sfx_gain` / `is_sfx_playing` / `stop_all_sfx` |
| `KObjCache` (cache theo tên, 3 buffer/tên) | `SoundBank` (LRU có ghim) + `VoiceLimiter` (3 voice/tên, trần 32) |
| `KMp3Music` (MP3 decoder nhúng) | `symphonia` (MP3/WAV/AIFF) qua `kira` |
| DirectSound 8, 22.050 Hz/16-bit/stereo | `kira` + `cpal` (WASAPI/ALSA/CoreAudio), mix `f32` |
| Không có crossfade / không có nơi lưu volume | `Crossfade` + `UserData\audio.ini` (**cải tiến**) |
| Không có không gian hoá (client tự tính) | `spatial::compute` (**thiết kế riêng**, xem giới hạn) |

## Cấu trúc

```
src/
├── lib.rs        # AudioEngine — facade duy nhất cho game
├── backend.rs    # trait AudioBackend + KiraAudio (thiết bị thật) và MockBackend (test)
├── decode/       # giải mã WAV/MP3/AIFF từ byte trong PAK; probe header để chẩn đoán
├── bank.rs       # SoundBank: cache LRU có ghim, preload sound_list.txt (byte-level, GBK)
├── voice.rs      # VoiceLimiter: 3 voice/tên + trần 32 + bất biến total == Σ per_name
├── sfx.rs        # SfxPlayer: phát/dừng/đổi gain, voice stealing
├── bgm.rs        # MusicPlayer: 2 slot + crossfade
├── mixer.rs      # Mixer 4 bus, thang 0..100, ramp, mute
├── fade.rs       # Fade/Crossfade tuyến tính (tổng gain = 1)
├── config.rs     # đọc/ghi UserData\audio.ini (atomic, debounce 1 s)
├── spatial.rs    # không gian hoá 2D: pan constant-power + suy giảm theo khoảng cách
└── map_music.rs  # \settings\music_list.ini → map → nhạc
```

## Cách dùng

```rust
use std::{sync::Arc, time::Duration};
use jx2_audio::{AudioEngine, Bus, DEFAULT_CROSSFADE};
use jx2_vfs::{FindFileMode, VirtualFileSystem};

let data = std::path::Path::new(r"D:\Games\Volam\Client-2021-Offline-Original\data");
let mut vfs = VirtualFileSystem::new(data, FindFileMode::PakFirst);
for pak in ["music.pak", "sound.pak", "settings.pak"] {
    vfs.load_package(data.join(pak))?;
}

let mut audio = AudioEngine::new(Arc::new(vfs))?
    .with_config_root(r"D:\Games\Volam\Client-2021-Offline-Original")?;

audio.preload_sound_list()?;          // 30 tiếng UI/Game
audio.set_listener(1234.0, 567.0);    // nhân vật chính
audio.play_music_for_map(152)?;       // nhạc Minh Giáo, crossfade 1,5 s khi đổi bài
audio.play_sfx_at(r"\sound\sound_i008.wav", 1300.0, 600.0)?;
audio.set_volume(Bus::Music, 70);     // thang 0..100 như UI gốc

// Trong vòng lặp game (mỗi frame):
audio.update(Duration::from_millis(16));
```

Chạy thử:

```powershell
cargo run -p jx2-audio --example play_bgm          # nhạc nền
cargo run -p jx2-audio --example play_sfx          # 30 tiếng UI/Game + pan
cargo run -p jx2-audio --example mixer_demo        # ramp, crossfade, mute, ghi INI
cargo run -p jx2-audio --example audio_walkthrough # map→nhạc + SFX không gian
cargo run -p jx2-audio --example decode_probe --release   # quét toàn bộ sound.pak
```

## Tham số mặc định

| Tham số | Giá trị | Nguồn |
| :--- | ---: | :--- |
| Voice / tên | **3** | 3 `IDirectSoundBuffer` của bản gốc |
| Trần voice toàn cục | **32** | thiết kế hiện đại (bản gốc không có) |
| Cache SFX | **128** clip | thiết kế (bản gốc cache không giới hạn) |
| Âm lượng | **0..100** | `ui.pak` `ScrollMusic`/`ScrollSound` (`Min=0`, `Max=100`) |
| Ramp âm lượng | **40 ms** | chống click (cải tiến) |
| Crossfade nhạc | **1,5 s** | cải tiến (bản gốc cắt ngang) |
| `max_distance` (2D) | **800** đơn vị map | thiết kế (`inferred`) |
| `pan_radius` (2D) | **320** đơn vị map | thiết kế (`inferred`) |
| Cấu hình âm lượng | `UserData\audio.ini` | thiết kế (RE không tìm thấy nơi lưu gốc) |

## Giới hạn đã biết

1. **Công thức không gian hoá là của bản Rust**, không phải hành vi gốc: `sound.dll` chỉ nhận
   `pan`/`volume`; công thức khoảng cách nằm trong `z.exe` (bị Enigma) nên **chưa đối chứng**.
   Kế hoạch kiểm chứng (Frida hook `PlaySfx`) ghi ở `docs/tasks/FEAT-09/Task-09-04.md` §7.
2. **Crossfade, mixer 4 bus, ramp, lưu `audio.ini`** đều là cải tiến — bản gốc không có.
3. **Không có emitter lặp cập nhật mỗi frame**: `play_sfx_at` áp pan/gain **một lần** lúc phát.
   Ambient/soundscape động (nếu cần) phải thêm vòng cập nhật riêng.
4. **`Ambient` bus chưa có nguồn phát** — dành cho FEAT-09 mở rộng / FEAT-06 (thời tiết).
5. **Binding Lua chưa có** (thuộc FEAT-18); UI slider chưa nối (thuộc FEAT-15) — API đã sẵn.
6. Test chạy **không cần thiết bị âm thanh** (backend `MockBackend`), trừ các example phát thật.

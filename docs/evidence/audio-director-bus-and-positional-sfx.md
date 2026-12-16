# Evidence: Audio Director, Bus Model, UI SFX Slots & Positional SFX (`R-16B`)

- **Status:** Observed + Derived
- **Created:** `2026-12-16`
- **Research Task:** [`R-16B`](../tasks/RESEARCH/R-16B.md)
- **Confidence:** `observed` (disassembly, byte-scan, PAK census, and Rust workspace source audit); `derived` for task boundary assignments (`TASK-09-05`, `TASK-15-47`)
- **Binaries / Assets analyzed:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` B — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\sound.dll` — `95,744` B — SHA-256 `39e1ed7c3acef598e30686f24642b160b9ebaa3fb7ba73bd93bf92cfcc5cc7a2`
  - Shipped PAK assets (`EOPI`):
    - `settings.pak`: `\settings\sound_list.txt` (`0xdc56e8d3`), `\settings\music_list.ini` (`0xb5e0487a`)
    - `ui.pak` / `shiina.pak`: `\ui\第三版\系统菜单.ini` (`0xa6e77a63`), `\ui\杂烩.ini` (`0x7a1db3e6`)
- **Reproduce:**
  ```powershell
  $exe = "C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe"
  $snd = "D:\Games\Volam\Client-2021-Offline-Original\sound.dll"
  objdump -d -M intel --start-address=0x005e3cb0 --stop-address=0x005e5300 $exe
  objdump -d -M intel --start-address=0x0045d7e0 --stop-address=0x0045d940 $exe
  objdump -d -M intel --start-address=0x004672e0 --stop-address=0x004673b0 $exe
  objdump -d -M intel --start-address=0x006ff800 --stop-address=0x00701100 $exe
  objdump -d -M intel --start-address=0x0071a0c0 --stop-address=0x0071a110 $exe
  objdump -d -M intel --start-address=0x00658630 --stop-address=0x00658760 $exe
  objdump -d -M intel --start-address=0x10002d80 --stop-address=0x10003140 $snd
  ```
- **Used by:** `R-16B`, `TASK-09-05`, `TASK-15-47-01`, `TASK-15-47-02`, `TASK-15-47-03`

---

## 1. Claim-by-Claim Verdict Summary (`R-16B`)

| # | Claim | Verdict | Key Evidence Anchors |
| :-: | :--- | :---: | :--- |
| 1 | `AudioDirector::on_weather_changed` and `play_game_audio_events` (`crates/jx2-screens/src/audio_director.rs:118-148`) are never invoked from `host.rs:11585-11587` (`TODO(FEAT-23-STAGE2)`). | **Confirmed** | `host.rs:11581-11588` calls only `tick`, `play_missile_events`, `play_skill_audio_events`, `play_npc_action_audio_events`; `audio_director.rs:118` carries `// TODO(FEAT-23-STAGE2)`; `0` production callers outside the unit test `weather_ambient_and_game_audio_events_drive_director` (`audio_director.rs:841-901`). `RenderFrame::weather` (`render_bridge.rs:1319`) and `RenderFrame::game_audio_events` (`render_bridge.rs:1623-1688`) are already populated. Legacy `[Game] 0..13` in `\settings\sound_list.txt` is loaded at `0x4bb00f` and played via `0x4bb0f9..0x4bb118`. Adjacent orphan: `crates/jx2-app/src/news_and_sysmsg.rs:175-200, 214, 260-263` (`ShowChatSideEffect::PlayMusic`/`PlaySound` for `S2C 0x28` `msg_type 6/7`, and `DoScriptAction::PlaySound`). |
| 2 | `flare_sounds` parsed from weather configuration is never used to trigger thunder/lightning SFX. | **Partially Confirmed** | Rust: `WeatherAudioEntry::flare_sounds`/`flare_time_ms` (`crates/jx2-audio/src/ambient.rs:14-19`) have `0` production readers (`on_weather_changed` reads only `rain_sound`, `audio_director.rs:128-133`); duplicate parser `crates/jx2-render/src/fx.rs:1012-1142` also ignores `flare_time` (`append_weather_particles` `world_renderer.rs:2019-2064` reads only `particle_num`/`down_speed`/`wind_speed`/`len_rate`). Legacy: `KWeatherRain::ReadInfoFromIniFile` (`z_unpacked.exe:0x5e3f84..0x5e4251`) parses `RainSound` (`+0x74`), `FlareSound1..3` (`+0xc4/+0x114/+0x164`), `FlareTime` (`+0x50`), and `Breath` (`0x5e4290..0x5e47bf`) ramps `m_nSoundVolume` (`+0x1b4`), **but** byte-scanning `0x5e3cb0..0x5e5300` proves `+0x74/+0xc4/+0x114/+0x164/+0x1b4` are never passed to `g_pSoundShell` (`PlaySound` `0x5e3dd0..0x5e3e12`); `+0x74/+0xc4/+0x114/+0x164` are referenced only in the constructor and `ReadInfoFromIniFile`. `\settings\weather\weather.ini` has `0` hits across all 15 shipped 2021 PAKs. Engine/server-driven INI support remains valid when an INI is supplied on disk or via a custom PAK. |
| 3 | `options.rs:497-502` `adjust_volume` sets both `Bus::Master` and `Bus::Sfx`, causing `(v/100)^4`. | **Confirmed** (plus worse wiring bug) | `OptionsScreen::adjust_volume` (`options.rs:497-502`) writes `self.draft_sfx_volume = self.draft_volume`; `mixer.rs:139-142` `slider_to_gain = (v/100)^2` and `mixer.rs:217-223` `effective(bus) = gain(bus) * gain(Master)` produce `(v/100)^4` when both buses carry the same slider value. Worse: `bind_legacy_options_widgets` (`options.rs:804-815`) routes legacy `BtnSoundDown`/`BtnSoundUp` to `SCRIPT_OPT_VOL_DEC`/`SCRIPT_OPT_VOL_INC` (`adjust_volume`) instead of the orphaned `adjust_sfx_volume` (`options.rs:475-479`), attenuating `Music` and `Ambient` too. Coincidental bug-locking test at `crates/jx2-screens/tests/system_huds_parity_tests.rs:263-318`: initial `sfx: 60` and `80 - 20 == 60` masked the overwrite. `crates/jx2-screens/tests/options_tests.rs:740-754` locks `BtnSoundDown` mutating `VolLabel` (`VOLUME: 50`). Legacy `KUiOptions` (`0x6ff800..0x701100`) uses independent `GOI_OPTION_SETTING` `0x36` sub-op `2` (Music) and `3` (SFX -> `ds:0xa64e38 = vol == 0 ? -10000 : vol * 30 - 3000`) with no Master bus. |
| 4 | No `Bus::Ambient` volume slider exists in the audio/options UI. | **Partially Confirmed** | Confirmed in Rust: `options.rs` has no Ambient control; `mixer.rs:31, 66, 82` defines `Bus::Ambient`; `config.rs:51, 66, 69` persists Ambient; `lib.rs:384-438` routes ambient playback/effective gain. **Refuted as a legacy UI parity gap:** legacy `\ui\第三版\系统菜单.ini` (`0xa6e77a63`) and `KUiOptions` (`0x6ffc28..0x6ffcc9`) contain **only 2 audio sliders**: `ScrollMusic`/`BtnMusicDown`/`BtnMusicUp` and `ScrollSound`/`BtnSoundDown`/`BtnSoundUp`. `Bus::Master` and `Bus::Ambient` are Rust-modern buses. |
| 5 | Positional SFX use static 2D pan (no Z/3D distance attenuation, and looping SFX never update their pan/volume after start). | **Partially Confirmed** (3D/Z legacy sub-claim **Refuted**) | Rust confirmed: `spatial.rs:66-71, 115-163` computes 2D `(x, y)` with inferred `800`/`320` MPS defaults; `backend.rs:112-167, 365-366` applies pan once at play; `sfx.rs:46-60, 261-276` has no pan update and `lib.rs:511-513, 544-594` `set_listener` only stores the listener; `audio_director.rs:44-45, 219-222, 281-284, 315-321` discards `PlayOutcome::Played { voice }` and never tracks live loop positions. Legacy **refuted** as 3D/Z: `z_unpacked.exe:0x45d7f3..0x45d935` and `0x4672f0..0x4673a1` read `(x, y, z)` via `GetMpsPos` (`0x406b80 -> 0x4c0af0 + 0x36d310 -> 0x4ddf60`), **ignore `z`**, compute pure 2D Euclidean distance (`0x422de0`), `pan = clamp((emitter_x - listener_x) * 5, -10000, 10000)` -> **`pan_radius = 2000.0` MPS**, `factor = max(0.0, (5000 - dist_2d) / 5000.0)` -> **`max_distance = 5000.0` MPS** (`0x1388` at `0x45d85d`, `5000.0` double at `0x864908`), and `vol_db = max(-10000, int((base_vol < 0 ? base_vol : -1) / factor))`. `sound.dll` concrete `ISoundShell` vtable `0x1000f780` (`CreateSoundShell` `0x10003030`, ctor `0x100030e0`) only calls 2D `IDirectSoundBuffer` `SetVolume`/`SetPan`/`Play` with `0` DirectSound3D references (the `3D` byte hit at `sound.dll` offset `0x1733f` is inside a frequency float lookup table). Rust's `800`/`320` defaults are 6.25x off legacy. |
| 6 | `SfxName::Hover` is a no-op (`crates/jx2-screens/src/audio_director.rs:360`). | **Confirmed** (with slot-swap bug) | Legacy `KWndButton` (`0x71a0e7..0x71a0f9`) checks `NoOverSound` (`[esi+0x194] & 0x8 == 0`) and calls `UiSoundPlay(2)` (`0x64e4a0`, `[Ui] 2 = \Sound\sound_i002.wav`), while 100+ UI click/panel actions call `UiSoundPlay(0)` (`[Ui] 0 = \Sound\sound_i001.wav`) or `UiSoundPlay(1)` (`\Sound\sound_i014.wav`). Rust maps `Click -> [Ui] 2` (`UI_CLICK_SFX_INDEX = 2`) and `Hover -> {}` (`audio_director.rs:355-360`) despite `ButtonInteraction::update_hover` (`crates/jx2-ui/src/interaction.rs:280-282`) already gating `SfxName::Hover` on `no_over_sound`. |
| 7 | The title screen plays only `tracks().first()` (`crates/jx2-screens/src/audio_director.rs:91`). | **Confirmed** | `enter_title_screen` (`audio_director.rs:83-94`) plays `self.title_music.tracks().first()` only. Legacy `z_unpacked.exe:0x658680..0x658760` reads `\ui\杂烩.ini` (`0x7a1db3e6`) `[JustLaunched]` `TitleMusicCount` (`2`), computes `rand() % TitleMusicCount` (`0x6586d3..0x6586e9`), formats `TitleMusic_%d`, stops current music (`+0x20`), and calls `ISoundShell::PlayMusic(path, /*loop=*/1)`. Tracks: `ui.pak`: `\music\越语三生三世.mp3`, `\music\越语剑侠情缘.mp3`; `shiina.pak`: `\music\eopi1.mp3`, `\music\eopi2.mp3`; the Chinese comment confirms random pick on entry and looping until game start. Shipped `\settings\music_list.ini` `[MAP]` has `0` multi-ID rows, so `MusicTable::parse` single-`u32` per map matches shipped data. |

---

## 2. Legacy Binary Contracts

### 2.1 `sound.dll` `ISoundShell` vtable (`0x1000f780`) — 2D DirectSound only

| Contract | Anchor | Observed Behavior |
| :--- | :--- | :--- |
| Export entry | `sound.dll 0x10003030` (`CreateSoundShell`) | Allocates the concrete shell via ctor `0x100030e0` (`KSoundShell`, `0x1a4` B) and returns the 12-method `ISoundShell` vtable at `0x1000f780`. |
| Vtable slots | `0x1000f780`: `[0]=0x10002da0`, `[1]=0x10002e00`, `[2]=0x10002e60` (`PlaySfx`), `[3]=0x10002ea0` (`StopSfx`), `[4]=0x10002ed0` (`SetSfxVolume`), `[5]=0x10002f00` (`IsSfxPlaying`), `[6]=0x10002f20` (`StopAllSfx`), `[7]=0x10002f50` (`PlayMusic`), `[8]=0x10002f80` (`StopMusic`), `[9]=0x10002fa0` (`SetMusicVolume`), `[10]=0x10002fc0` (`IsMusicPlaying`), `[11]=0x10002ff0` (dtor) | Interface accepts only `pan` (`-10000..10000`) and `volume` (`-10000..0`); no world coordinates or listener transform cross the DLL boundary. |
| Playback implementation | `sound.dll` `PlaySfx` / `IDirectSoundBuffer` calls | Concrete `KSoundShell` invokes 2D `IDirectSoundBuffer::SetVolume`, `SetPan`, and `Play` only. `0` DirectSound3D references (`DSBCAPS_CTRL3D` absent). The `3D` byte hit at `sound.dll` file offset `0x1733f` lies inside a frequency float lookup table, not DirectSound3D. |

### 2.2 `KWeatherRain` weather audio & thunder flares (legacy stripped audio)

| Symbol / Anchor | VA | Observed Behavior |
| :--- | :--- | :--- |
| `KWeatherRain::ReadInfoFromIniFile` | `z_unpacked.exe:0x5e3f84..0x5e4251` | Parses `RainSound` into field `+0x74`, `FlareSound1..3` into `+0xc4/+0x114/+0x164`, and `FlareTime` into `+0x50`. |
| `KWeatherRain::Breath` | `z_unpacked.exe:0x5e4290..0x5e47bf` | Ramps `m_nSoundVolume` at `+0x1b4` over the weather lifetime. |
| `KWeatherRain::PlaySound` | `z_unpacked.exe:0x5e3dd0..0x5e3e12` | Contains the only weather sound hook; byte-scanning `0x5e3cb0..0x5e5300` proves `+0x74/+0xc4/+0x114/+0x164/+0x1b4` are never passed to `g_pSoundShell`, and `+0x74/+0xc4/+0x114/+0x164` are referenced only in the constructor and `ReadInfoFromIniFile`. |
| PAK census | All 15 shipped 2021 PAKs | `\settings\weather\weather.ini` has `0` hits across all 15 shipped PAKs. |

**Verdict nuance:** legacy weather audio is stripped/dead (no `g_pSoundShell` call and no shipped `weather.ini`), so absent thunder flares are not a strict legacy-parity regression. Engine/server-driven `weather.ini` support remains valid when an INI is supplied on disk or in a custom PAK, and `TASK-15-47` implements the already-parsed `flare_sounds`/`flare_time_ms` timer as a no-op when the table is absent/empty.

### 2.3 Skill & NPC positional SFX — 2D MPS pan and linear rolloff (no Z / 3D)

| Contract | Anchor | Observed Formula / Value |
| :--- | :--- | :--- |
| Position read | `GetMpsPos` `0x406b80 -> 0x4c0af0 + 0x36d310 -> 0x4ddf60` | Reads `(x, y, z)` world MPS coordinates for emitter and listener. |
| Skill & NPC callers | `z_unpacked.exe:0x45d7f3..0x45d935` (skill SFX), `0x4672f0..0x4673a1` (NPC/missile SFX), `0x45d817..0x467380` (full spatial math) | Both call sites ignore `z` and compute pure 2D Euclidean distance via `0x422de0`: `dist_2d = sqrt((ex - lx)^2 + (ey - ly)^2)`. |
| Pan | `0x45d7f3..0x45d935` / `0x4672f0..0x4673a1` | `pan = clamp((emitter_x - listener_x) * 5, -10000, 10000)` -> **`pan_radius = 2000.0` MPS** (full left/right at ±2000 MPS). |
| Distance attenuation | `0x45d85d` (`0x1388` = 5000), `0x864908` (`5000.0` double) | `factor = max(0.0, (5000 - dist_2d) / 5000.0)` -> **`max_distance = 5000.0` MPS**, linear rolloff to 0 at 5000 MPS. |
| Volume conversion | `0x45d7f3..0x45d935` / `0x4672f0..0x4673a1` | `vol_db = max(-10000, int((base_vol < 0 ? base_vol : -1) / factor))` (DirectSound 1/100 dB units, silence `-10000`). |
| `sound.dll` boundary | `sound.dll 0x1000f780` | Only 2D `SetVolume`/`SetPan`/`Play`; zero DirectSound3D calls. |

**Rust calibration gap:** `crates/jx2-audio/src/spatial.rs:16-20` uses `DEFAULT_MAX_DISTANCE = 800.0` and `DEFAULT_PAN_RADIUS = 320.0` (both 6.25x smaller than legacy `5000.0`/`2000.0` MPS). Note that `2000/5000 == 320/800 == 0.4`, so the normalized pan-to-max ratio is unchanged, but the absolute world-space audible radius is 6.25x too tight. `TASK-09-05` calibrates the defaults and keeps 2D-only `(x, y)` math (do **not** add Z/3D rolloff).

### 2.4 `KUiOptions` 2-slider volume model (no Master bus)

| Contract | Anchor | Observed Behavior |
| :--- | :--- | :--- |
| Legacy options screen | `ui.pak` / `shiina.pak`: `\ui\第三版\系统菜单.ini` (`0xa6e77a63`) | Contains **only 2 audio sliders**: `ScrollMusic`/`BtnMusicDown`/`BtnMusicUp` and `ScrollSound`/`BtnSoundDown`/`BtnSoundUp`. |
| Volume handlers | `KUiOptions` `z_unpacked.exe:0x6ff800..0x701100`; scroll/handler block `0x6ffc28..0x6ffcc9`, `0x6ff910..0x6ffaaf`, `0x7004c0..0x700564` | Calls `GOI_OPTION_SETTING` `0x36` with sub-op `2` (Music) and sub-op `3` (SFX). |
| SFX DirectSound volume | `0x7004c0..0x700564` -> `ds:0xa64e38` | `ds:0xa64e38 = vol == 0 ? -10000 : vol * 30 - 3000` (0..100 slider -> `-3000..0` in 1/100 dB; 0 -> `-10000` silence). No Master bus exists in legacy. |
| Rust mismatch | `options.rs:497-502`, `mixer.rs:31, 66, 82, 139-142, 217-223` | Rust adds modern `Bus::Master` and `Bus::Ambient`; `adjust_volume` erroneously copies `draft_volume` into `draft_sfx_volume`, and legacy `BtnSoundDown`/`BtnSoundUp` are wired to `adjust_volume` instead of `adjust_sfx_volume`. |

### 2.5 UI sound default table (`0x00ba3080`) and `KWndButton` hover slot

| Contract | Anchor | Observed Behavior |
| :--- | :--- | :--- |
| `[Ui]` table loader | `z_unpacked.exe 0x0064e290` -> `0x00ba3080..0x00ba3580` | Loads `\settings\sound_list.txt` (`0xdc56e8d3`) `[Ui]` slots `0..=15` as 16 × 80-byte path entries. Defaults embedded in `z_unpacked.exe`: `sound_i001/002/012/014/018..022.wav`. |
| Slot semantics | `0x00ba3080` slots `0..=15` | `0 = \Sound\sound_i001.wav` (UI click/action), `1 = \Sound\sound_i014.wav` (open window/enter screen), `2 = \Sound\sound_i002.wav` (button hover), `3 = \Sound\sound_i012.wav` (pick/place item on bar), `4 = \Sound\sound_i018.wav` (select stat/attr), `5 = \Sound\sound_i019.wav` (friend online), `6 = \Sound\sound_i020.wav` (friend msg), `7 = \Sound\sound_i021.wav` (system msg), `8 = \Sound\sound_i022.wav` (click NPC/target), `9..=15 = \Sound\IB\*.wav` (GBK CJK IB shop sounds). |
| `KWndButton` hover | `z_unpacked.exe 0x71a0e7..0x71a0f9`, `UiSoundPlay` `0x64e4a0` | Checks `NoOverSound` (`[esi+0x194] & 0x8 == 0`) then calls `UiSoundPlay(2)` -> `[Ui] 2 = \Sound\sound_i002.wav`. |
| UI click / panel actions | 100+ call sites | Call `UiSoundPlay(0)` -> `[Ui] 0 = \Sound\sound_i001.wav` (primary UI click/action) or `UiSoundPlay(1)` -> `[Ui] 1 = \Sound\sound_i014.wav` (open window/enter screen). |
| Rust slot swap | `audio_director.rs:20-22, 352-368` | Maps `SfxName::Click -> [Ui] 2` (`UI_CLICK_SFX_INDEX = 2`) and `SfxName::Hover -> {}` no-op, despite `ButtonInteraction::update_hover` (`crates/jx2-ui/src/interaction.rs:280-282`) already gating `SfxName::Hover` on `no_over_sound`. |

### 2.6 `TitleMusic` random selection & `[Game]` / `[MAP]` data

| Contract | Anchor | Observed Behavior |
| :--- | :--- | :--- |
| Title BGM INI | `z_unpacked.exe 0x0065867f`, `0x658680..0x658760`; `\ui\杂烩.ini` (`0x7a1db3e6`) | Reads `[JustLaunched]` `TitleMusicCount` (`2`) and `TitleMusic_%d`. |
| Random pick & loop | `z_unpacked.exe 0x6586d3..0x6586e9`, `0x6586d3..0x65875c` | Computes `rand() % TitleMusicCount`, formats `TitleMusic_%d`, stops current music (`+0x20`), and calls `ISoundShell::PlayMusic(path, /*loop=*/1)`. Chinese comment confirms random pick on entry, looping until game start. |
| Shipped tracks | `ui.pak` / `shiina.pak` | `ui.pak`: `\music\越语三生三世.mp3`, `\music\越语剑侠情缘.mp3`; `shiina.pak`: `\music\eopi1.mp3`, `\music\eopi2.mp3`. |
| Rust current behavior | `audio_director.rs:83-94` | `enter_title_screen` plays `self.title_music.tracks().first()` only; other tracks are unreachable. |
| `[Game]` table | `z_unpacked.exe 0x004bafd0`, `0x4bb00f`, `0x4bb0f9..0x4bb118`; `\settings\sound_list.txt` (`0xdc56e8d3`) | Loads `[Game] 0..=13`: `0..=8` ground drops (`sound_i003..011.wav`), `9` level-up (`sound_i016.wav`), `10` learn skill (`sound_i017.wav`), `11` open storage (`sound_i023.wav`), `12` close storage (`sound_i024.wav`), `13` use item (`sound_i013.wav`). Rust `WorldAudioDirector::play_game_audio_events` (`audio_director.rs:138-148`) handles `GroundDrop`, `LevelUp`, `LearnSkill` but has `0` production callers. |
| `[MAP]` music table | `\settings\music_list.ini` (`0xb5e0487a`), `MusicTable::parse` (`crates/jx2-audio/src/map_music.rs`) | Shipped `[MAP]` has `0` multi-ID rows; single `u32` per map matches shipped data (no playlist support needed). |

---

## 3. Rust Audit & Bug Inventory

### 3.1 `crates/jx2-audio` (owned by `TASK-09-05`)

| Defect / Gap | Anchor | Detail |
| :--- | :--- | :--- |
| Spatial defaults 6.25x too tight | `src/spatial.rs:16-20` (`DEFAULT_MAX_DISTANCE = 800.0`, `DEFAULT_PAN_RADIUS = 320.0`) | Legacy uses `5000.0` / `2000.0` MPS (`0x45d85d`, `0x864908`). `spatial_tests.rs:9, 43-44, 91, 137-138` asserts the old `320`/`800` defaults and must be updated. |
| No live pan update | `src/backend.rs:112-167` (`AudioBackend`), `:365-366` (`play_sfx_impl`), `:176-183` (`KiraVoice`) | Pan is applied once via `StaticSoundData::panning` at play; `StaticSoundHandle::set_panning` (kira 0.12.6) is never called. No `set_sfx_pan` method exists. |
| No live positional gain/pan tracking | `src/sfx.rs:46-60` (`ActiveVoice`/`SfxPlayer`), `:261-276` (`set_gain`), `src/lib.rs:511-513` (`set_listener`), `:544-594` (`play_sfx_at*`) | `ActiveVoice` stores only `hash`, `name`, `base_gain`; no `emitter_pos` or spatial gain. `set_listener` only assigns `self.listener`; active voices never update gain or pan when listener or emitter moves. |
| No per-voice stop / position update API | `src/sfx.rs:222-256`, `src/lib.rs:481-499` | Only path-based `stop_sfx`/`stop_sfx_raw` and `set_sfx_gain(name)` exist; no `stop_sfx_voice(id)` or `update_voice_position(id, x, y)`. |
| Duplicate weather parser ignores `flare_time` | `crates/jx2-render/src/fx.rs:1012-1142` (`WeatherConfig`/`WeatherTable`), `crates/jx2-screens/src/world_renderer.rs:2019-2064` | `WeatherConfig::flare_time` is parsed (`fx.rs:1121-1124`) but never read by `append_weather_particles` (visual weather scope is `R-15A`). |
| Weather audio table parsed but flares unread | `src/ambient.rs:14-19` (`WeatherAudioEntry`), `crates/jx2-screens/src/audio_director.rs:119-135` | `flare_sounds`/`flare_time_ms` have `0` production readers; `on_weather_changed` only plays `rain_sound`. |

### 3.2 `crates/jx2-screens` (owned by `TASK-15-47`)

| Defect / Gap | Anchor | Detail |
| :--- | :--- | :--- |
| Weather & game audio events orphaned | `src/host.rs:11581-11588`, `src/audio_director.rs:118-148` | `host.rs` per-frame audio block omits `audio.on_weather_changed(frame.weather)` and `audio.play_game_audio_events(&frame.game_audio_events)`; `audio_director.rs:118` holds `// TODO(FEAT-23-STAGE2)`. |
| Master/Sfx coupling in options | `src/options.rs:497-502` (`adjust_volume`) | Sets `draft_sfx_volume = draft_volume`, yielding `(v/100)^4` when `Bus::Master` and `Bus::Sfx` share the value (`mixer.rs:139-142, 217-223`). |
| Legacy `BtnSoundDown`/`BtnSoundUp` miswired | `src/options.rs:804-815`, `src/host.rs:11023-11030` | Bound to `SCRIPT_OPT_VOL_DEC`/`SCRIPT_OPT_VOL_INC` -> `adjust_volume` (Master + Sfx) instead of orphaned `adjust_sfx_volume` (`options.rs:475-479`). |
| No `Bus::Ambient` options control | `src/options.rs:204-353, 475-555, 587-601`, `src/host.rs:11023-11030` | `SettingsSink`/`LiveSettingsSink`/`OptionsScreen` have no `ambient_volume()`/`adjust_ambient_volume`/`set_ambient_volume` or `AmbientDownBtn`/`AmbientUpBtn`/`AmbientLabel` fallback controls in `OPTIONS_INI`. |
| Looping voices discard `VoiceId` | `src/audio_director.rs:44-45, 219-222, 281-284, 301-312, 315-321` | `active_persist_loops`/`active_npc_loops` store only `Vec<u8>` path; `PlayOutcome::Played { .. }` drops `voice`; moving loops cannot update pan/gain and shared-path stops use path-wide `stop_sfx_raw`. |
| UI hover/click slot swap | `src/audio_director.rs:20-22, 352-368` | `SfxName::Click` plays `[Ui] 2` (`sound_i002.wav`) and `SfxName::Hover` is `{}`; legacy `KWndButton` hover uses `[Ui] 2`, click uses `[Ui] 0` (`sound_i001.wav`). |
| Title screen plays track 0 only | `src/audio_director.rs:83-94` | `self.title_music.tracks().first()` ignores remaining `TitleMusic_%d` entries; legacy picks `rand() % TitleMusicCount` with `looping = true`. |

### 3.3 Other crates & test bugs

| Defect / Gap | Anchor | Detail |
| :--- | :--- | :--- |
| Adjacent app audio side-effect orphan | `crates/jx2-app/src/news_and_sysmsg.rs:175-200, 214, 260-263` | `ShowChatSideEffect::PlayMusic`/`PlaySound` (`S2C 0x28` `msg_type 6/7`) and `DoScriptAction::PlaySound` are classified/parsed but have `0` production consumers (`#[allow(dead_code)] // TODO(FEAT-23-STAGE2)`). Not owned by `TASK-15-47` (screen/wire dispatch scope is `TASK-05-15`/`TASK-16-07`). |
| UI hover gate already present | `crates/jx2-ui/src/interaction.rs:280-282` | `ButtonInteraction::update_hover` already calls `sfx.play(&SfxName::Hover)` only when `!spec.no_over_sound` (matching `NoOverSound`), so wiring `SfxName::Hover` in `DirectorUiSfxSink` is sufficient. |
| Coincidental bug-locking test | `crates/jx2-screens/tests/system_huds_parity_tests.rs:263-318` (`options_master_bus_is_independent_and_save_failure_skips_bus_mutation`) | `FailingBusSink { music: 70, sfx: 60 }`, `master_volume() = 80`; `adjust_volume(-20)` sets `draft_volume = 60` and the buggy copy sets `draft_sfx_volume = 60`, which coincidentally equals the initial `sfx: 60`, so `assert_eq!(opts.sfx_volume(), 60)` passes despite the bug. Must use non-coincidental `sfx: 55`. |
| Legacy `BtnSoundDown` test locks bug | `crates/jx2-screens/tests/options_tests.rs:740-754` (`legacy_btn_default_mode_resets_draft`) | Clicks `BtnSoundDown` on `LEGACY_OPTIONS_HASH` and asserts `VolLabel == "VOLUME: 50"` (from initial Master `60`), locking the miswiring of `BtnSoundDown` to Master. After fix, `BtnSoundDown` adjusts `Sfx` and `VolLabel` stays `VOLUME: 60`. |
| Sibling UI SFX assertions | `crates/jx2-screens/tests/live_audio_seam_tests.rs:306, 320, 458`; `crates/jx2-screens/tests/playable_runtime_e2e_tests.rs:1050` | Assert `sound_i002.wav` after UI click and `active_voices() == 2` after shared-path persist stop; both must be updated for `[Ui] 0` click mapping and per-voice `stop_sfx_voice` semantics (`active_voices() == 1` after stopping one shared-path owner). |

---

## 4. Gap → Output Task Mapping

| Workspace Gap | Anchor | Output Task |
| :--- | :--- | :--- |
| Calibrate `DEFAULT_MAX_DISTANCE = 5000.0`, `DEFAULT_PAN_RADIUS = 2000.0` (2D MPS, no Z/3D) | `crates/jx2-audio/src/spatial.rs:16-20`; `tests/spatial_tests.rs:9, 43-44, 91, 137-138` | `TASK-09-05` (`FEAT-09`) |
| Add `AudioBackend::set_sfx_pan` + `KiraVoice.pan` + `SfxVoiceState.pan` | `crates/jx2-audio/src/backend.rs:77-84, 112-167, 176-183, 353-416` | `TASK-09-05` (`FEAT-09`) |
| Track `emitter_pos`/`spatial_gain` on `ActiveVoice`; add `update_voice_position` / `stop_sfx_voice`; live `set_listener` recompute | `crates/jx2-audio/src/sfx.rs:46-60, 87-101, 210-220, 261-276`; `lib.rs:511-513, 538-595` | `TASK-09-05` (`FEAT-09`) |
| Wire `on_weather_changed`/`play_game_audio_events` in `host.rs`; thunder flare timer in `WorldAudioDirector` | `crates/jx2-screens/src/host.rs:11581-11588`; `audio_director.rs:118-148, 315-321` | `TASK-15-47` (`FEAT-15`) |
| Fix `adjust_volume` Master/Sfx coupling; rewire `BtnSoundDown`/`BtnSoundUp` to `adjust_sfx_volume`; add Ambient fallback controls/sink | `crates/jx2-screens/src/options.rs:204-353, 475-555, 587-601, 804-815`; `host.rs:11023-11030` | `TASK-15-47` (`FEAT-15`) |
| Track looping `VoiceId`; update pan/gain on move; stop per voice; fix UI `Hover -> [Ui] 2`, `Click -> [Ui] 0`; random multi-track TitleMusic | `crates/jx2-screens/src/audio_director.rs:20-22, 44-45, 83-94, 219-284, 301-368` | `TASK-15-47` (`FEAT-15`) |
| Update coincidental/legacy tests and host wiring tests | `tests/system_huds_parity_tests.rs:263-318`; `tests/options_tests.rs:740-754`; `tests/live_audio_seam_tests.rs:306, 320, 458`; `tests/playable_runtime_e2e_tests.rs:1050` | `TASK-15-47` (`FEAT-15`) |

---

## 5. Used by

- [`R-16B`](../tasks/RESEARCH/R-16B.md) — Stage 4 evidence validation
- [`TASK-09-05`](../tasks/FEAT-09/Task-09-05.md) — Positional SFX legacy calibration & live looping voice pan/volume updates (`FEAT-09`)
- [`TASK-15-47`](../tasks/FEAT-15/Task-15-47.md) — Audio director weather/game events, UI hover/click SFX, title track selection & options bus independence (`FEAT-15`)

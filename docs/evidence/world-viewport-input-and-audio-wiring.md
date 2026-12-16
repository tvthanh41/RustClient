# World Viewport Input Arbitration and Live Audio Wiring

- **Subject:** Legacy world viewport mouse input dispatch (`Mouse_Action`, `Mouse_Force1`, left-hold move, `Mouse_Menu` `Ctrl+Right-click`), live audio BGM/SFX routing (`sound.dll`, `\ui\ui3\提示.ini`, `\settings\music_list.ini`, `\settings\sound_list.txt`), quest `906`/`907` visual-vs-audio clarification, and Rust shared `AudioEngine` defects/ownership
- **Binary / artifact:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` (`19,681,280` bytes, `SHA-256 = 83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`, REA `ev_ca83732577de2fbb32d96004257aff27a3515d7b313e23254b28b33261f28752`)
  - `D:\Games\Volam\Client-2021-Offline-Original\sound.dll` (`SHA-256 = 39e1ed7c3acef598e30686f24642b160b9ebaa3fb7ba73bd93bf92cfcc5cc7a2`, REA `ev_aa6a92ada9679c9708b17a7f77eb589d14a02100c12a882f027d8f9df8884eb1`)
  - `D:\Games\Volam\Client-2021-Offline-Original\data\shiina.pak` (`EOPI` magic; `\settings\music_list.ini` hash `0xb5e0487a`, `8,337` B, `464` lines; `\settings\sound_list.txt` hash `0xdc56e8d3`, `1,601` B, `58` lines)
  - `D:\Games\Volam\Jx2_2017_Research\extracted_ui\file_0197_0x7a1db3e6.dat` (`\ui\ui3\提示.ini`, `[JustLaunched]` `TitleMusic_*`)
- **Date:** 2026-12-06
- **Confidence:** `observed` (disassembly, PE export table, live EOPI PAK extraction, live Rust crate audit)
- **Used by:** TASK-21-02, TASK-21-06, TASK-21-08, TASK-21-09, TASK-21-11
- **Reproduce:**
  - REA `inspect_with_objdump` (`file_headers` on `sound.dll`)
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x00642c40 --stop-address=0x006431e0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x00558b90 --stop-address=0x00559190 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x004bafd0 --stop-address=0x004bb1c0 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - `C:\msys64\ucrt64\bin\objdump.exe -d -M intel --start-address=0x0064e290 --stop-address=0x0064e470 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe`
  - Python EOPI PAK extraction (`jx2_hasher.py` + `decompress_jx2`) on `shiina.pak` for `\settings\music_list.ini` and `\settings\sound_list.txt`.

---

## 1. World Viewport Mouse Arbitration (Q4)

### 1.1 Legacy Handlers (`z_unpacked.exe` `0x00642c40..0x006431e0`)

`KCoreShell` vtable at VA `0x00860d84` exposes: `+0x0c` (`0x00417780`, `OperationRequest` / pending obj), `+0x18` (`0x0040e7e0`, `FindSelectNPC`), `+0x1c` (`0x0040e8e0`, `FindSelectObj`), `+0x24` (`0x0040ea60`, `FindSelect...`), `+0x28` (`0x0041cea0`, `GetNPCRelation`), `+0x30` (`0x0040ae60`, `ProcessInput` move/talk/stop), `+0x34` (`0x0040c4b0`, `OperationRequest` combat/skill).

1. **Left-click (`Mouse_Action`, VA `0x00642c40..0x00642f0f`):**
   - `0x00642c79`: cancels auto-walk/pending command (`vtable +0x30`, op `0x11`).
   - `0x00642c82..0x00642cc9`: if cursor holds a picked item (`type == 0xc`, `id == -1`), drops it (`vtable +0x0c`, op `0xe`).
   - `0x00642cf7..0x00642d7d`: queries left-skill target flags (`vtable +0x34`, op `0xf`, arg `-1`), checks stall/priority flag (`op 0x25`), calls `FindSelectNPC(x, y, filter=0x40, stall=1)` (`0x00642d1f`), then `FindSelectNPC(x, y, filter=0x63fff, check_flag=(flags & 0x30)!=0)` (`0x00642d5a`).
   - If an NPC/Player is picked (`0x00642d85`): calls `GetNPCRelation(picked_id)` (`vtable +0x28`):
     - `relation & 0x0c != 0` (**hostile/attackable**, `0x00642d9a -> 0x00642e19`): executes left-skill attack (`vtable +0x34`, op `0x2`, `target_id`, `1`).
     - `relation & 0x40 != 0` (**friendly/dialoger NPC**, `0x00642d9e -> 0x00642dd2`): 2-second throttle (`cmp ecx, 2` at `0x00642dc9`), then talks to NPC (`vtable +0x30`, op `0x6`, `npc_id`).
     - `relation & 0x01 != 0` (**friendly player / stall**, `0x00642df2 -> 0x00642e0f`): opens player stall (`0x006fb980`) if stalling (`test eax, 0x400`).
   - If NO NPC is picked (`0x00642e32`):
     - Calls `FindSelectObj(x, y)` (`vtable +0x1c`, `0x00642e3a..0x00642e55`).
     - If a ground `KObj` is picked (`0x00642e5f`): sets pending pickup target (`vtable +0x0c`, op `0x8`, `0`, `obj_id`).
     - Else (`0x00642e74..0x00642ef5`): clears pending `KObj` (`op 0x8, 0, 0`), checks blocked state (`vtable +0x30`, op `0x5`), and dispatches click-to-move (`vtable +0x30`, op `0x2`, `cursor_x`, `cursor_y`).
2. **Left-hold / continuous move (VA `0x006430b0..0x006430f1`):**
   - While left mouse button is held on walkable ground (`arg == 1`), re-issues `vtable +0x30(0x2, cursor_x, cursor_y)`.
3. **Normal Right-click (`Mouse_Force1`, VA `0x00642f10..0x006430ad`):**
   - `0x00642f42..0x00642f5b`: stops pending auto-walk (`op 0x11`) and checks blocked state (`op 0x5`).
   - `0x00642f8c`: queries right-skill target flags (`vtable +0x34`, op `0xf`, arg `-2`).
   - `0x00642fb1..0x00643011`: calls `FindSelectNPC` (`0x40`, then `0x63fff`).
   - If NPC picked (`0x00643013`): casts right-skill on target (`vtable +0x34`, op `0x2`, `target_id`, `0`).
   - Else if secondary target hit (`0x0064303b`, `vtable +0x24`): casts with `op 0x3`.
   - Else (`0x00643087`): casts right-skill at ground screen coords (`vtable +0x34`, op `0x1`, `cursor_x`, `cursor_y`).
4. **`Ctrl + Right-click` (`Mouse_Menu`, VA `0x00643100..0x0064319c`):**
   - Calls `FindSelectNPC(x, y, filter=0x63d, ...)` (`0x0064314c`); if picked entity has `kind == 5` (`Player`, `0x00643168`), opens player social context menu (`0x0064ebd0`).

### 1.2 Rust Viewport Arbitration Contract (`crates/jx2-screens/src/host.rs`)

- **Current gap:** `host.rs:5146-5209` only routes Left-click to stalling player body / stall banner / friendly NPC (`try_click_world_npc`) and `Ctrl + Right-click` to `PlayerSocialMenuState`. Normal Left-click drops enemies, ground objects, and walkable ground; normal Right-click does nothing; `ScriptHostCommand::ZoomIn`/`ZoomOut` (`host.rs:5963-5968`) are no-ops.
- **Required priority order (after UI modal & `shell.is_input_consumed_at(pointer)` gate):**
  1. `MouseDown Left`:
     1. World stall banner (`hit_world_stall_banner`) or stalling player body (`stall_state > 0`) -> open buyer stall (preserved).
     2. World entity hit under cursor (screen-space bounds via single `world.camera` + `visual_entity_mps`):
        - Hostile/attackable (`evaluate_relation` -> `Enemy`): select target + `CombatAction::MouseAction` (left-skill cast or chase if out-of-range).
        - Friendly/Dialoger NPC: `try_click_world_npc` (select + talk/approach `< 1024` MPS, preserved).
        - Friendly/neutral Player: select target.
     3. Ground object (`KObj`) hit under cursor -> `GameSession::request_pick_obj(obj_id)` (walk to `<= 200` MPS and emit `C2S 0x26/0x03`).
     4. Walkable ground fallback -> cancel pending talk/pickup/chase, set `left_world_move_held = true`, dispatch `CombatAction::MouseAction` (`request_click_move(&world.camera, ScreenCoord)`).
  2. `MouseMove` / `tick` while `left_world_move_held`: re-issue `request_click_move` (debounced) to current cursor; clear `left_world_move_held` on `MouseUp Left`, modal open, or world exit. Also update `hovered_world_target` (`Entity(dw_id)` / `GroundObject(obj_id)` / `None`).
  3. `MouseDown Right` (`!modifiers.control`):
     - Hit-test world entity under cursor -> dispatch `CombatAction::MouseForce1` with `cursor_target_dw_id = picked_dw_id` (triggering out-of-range chase when `CastRejection::OutOfRange`) or `None` for ground-targeted cast at `ScreenCoord`.
  4. `MouseDown Right` (`modifiers.control`): preserved `PlayerSocialMenuState` opening on non-local `NpcKind::Player`.
  5. `MouseWheel` (when not consumed by a UI scrollable widget) and `ScriptHostCommand::ZoomIn`/`ZoomOut`: step `CameraController` zoom clamped to `[MIN_ZOOM, MAX_ZOOM]`.

---

## 2. Live Audio Playback, Tables & Shared Ownership (Q5)

### 2.1 Legacy `sound.dll` & Data Tables (Verified)

- `sound.dll` exports `CreateSoundShell` at VA `0x10003030` (allocates `0x1a4`-byte `KSoundShell` via `0x100030e0`). `z_unpacked.exe` binds `g_pSound` at `ds:0x9bcbb0` via `KCoreShell::SetRepresentShell`/init (`0x0040ae32`).
- **Title / Login / RoleSelect BGM (`\ui\ui3\提示.ini`, hash `0x7a1db3e6`, `z_unpacked.exe` strings `0x0088cb18`/`0x0088cb28`):**
  - `[JustLaunched]` defines `TitleMusicCount=2`, `TitleMusic_0=\music\越语三生三世.mp3`, `TitleMusic_1=\music\越语剑侠情缘.mp3` (GBK CJK paths; loops until game world entry).
- **Per-map BGM (`\settings\music_list.ini`, VA `0x008771e0`, `shiina.pak`, `8,337` B, `464` lines):**
  - `KMusic::Init` (`0x00558b90..0x00558cd4`) reads `\UserData\uiCommon.ini` `[Options] option_04` (default `0x59` = 89).
  - `KMusic::LoadMapMusic` (`0x00558ce0..0x00558f65`) looks up `[MAP] Map_%03d` (up to 4 IDs) and `[LIST] Music_%03d` (raw GBK paths, e.g., `Music_001=music\xiong22k.mp3`, `Music_012=music\011-野花-背景音乐.mp3`). Note: `settings\music\musiclist.txt` has **0 hits** across `z_unpacked.exe` (ASCII + UTF-16LE).
  - `KMusic::ChangeMapMusic(map_id)` (`0x00558f70..0x00559065`): skips if `map_id <= 0`, `g_pSound == null`, or `map_id == current_map_id`; if `IsPlaying()` (`vtable +0x28`) and the resolved track path equals the currently playing track (`strcmp == 0` at `0x00558fec`), **does NOT restart** the track; otherwise stops (`+0x20`), sets volume (`+0x24`), and plays looping (`+0x1c`, `loop = 1`).
- **UI & Game SFX (`\settings\sound_list.txt`, VAs `0x00873d70` & `0x0088bfd0`, `shiina.pak`, `1,601` B, `58` lines):**
  - `[Ui]` section (`0..=15`, loaded by `0x0064e290` into 16x80B array at `0x00ba3080..0x00ba3580`; defaults `sound_i001/002/012/014/018..022.wav` also embedded in `z_unpacked.exe`):
    - `0 = \Sound\sound_i001.wav` (exit/quit), `1 = \Sound\sound_i014.wav` (open window/enter screen), `2 = \Sound\sound_i002.wav` (UI click), `3 = \Sound\sound_i012.wav` (pick/place item on bar), `4 = \Sound\sound_i018.wav` (select stat/attr), `5 = \Sound\sound_i019.wav` (friend online), `6 = \Sound\sound_i020.wav` (friend msg), `7 = \Sound\sound_i021.wav` (system msg), `8 = \Sound\sound_i022.wav` (click NPC/target), `9..=15 = \Sound\IB\*.wav` (GBK CJK IB shop sounds).
  - `[Game]` section (`0..=13`, loaded by `0x004bafd0` — 14 slots, played by `0x004bb0d0`):
    - `0..=8 = \Sound\sound_i003..011.wav` (item/equip/weapon/money ground drops), `9 = \Sound\sound_i016.wav` (level up), `10 = \Sound\sound_i017.wav` (learn skill), `11 = \Sound\sound_i023.wav` (open storage), `12 = \Sound\sound_i024.wav` (close storage), `13 = \Sound\sound_i013.wav` (use item/potion).
  - Note: `settings\soundlist.txt` has **0 hits** across `z_unpacked.exe` (ASCII + UTF-16LE).
- **Quest `906`/`907` verification (Anti-Confusion Catch):**
  - Verified across `docs/evidence/quest-markers-and-crossmap-seam.md`, `crates/jx2-world/src/entity.rs:241-245`, `\settings\sound_list.txt`, and `z_unpacked.exe`: IDs `906` (`\Image\effect\sfx\其他\接任务状态.3e`) and `907` (`\Image\effect\sfx\其他\完成任务状态.3e`) are **visual `.3e` overhead particle effects**, NOT audio WAVs. No separate quest accept/turn-in WAV entry exists in `\settings\sound_list.txt` (`[Ui]` or `[Game]`); quest UI interactions use standard `[Ui]` click/window SFX (`2`/`1`) and `[Game]` level/system cues.
- **Combat & Missile Spatial SFX:**
  - `WorldRenderBridge` already emits one-shot `RenderFrame.missile_audio_events: Vec<MissileAudioEvent>` (`crates/jx2-world/src/render_bridge.rs:137`) containing `(def_id, phase, sound_index, sound_raw)` with **0 consumers** in `jx2-screens`.

### 2.2 Live Rust `jx2-audio` & `jx2-screens` Defects to Fix

1. **Lossy UTF-8 BGM bug (`crates/jx2-audio/src/lib.rs:517-537`):** `AudioEngine::play_music_for_map` passes `entry.path` (`String::from_utf8_lossy`) instead of hashing `entry.raw_path` (`&[u8]`), breaking every GBK CJK track (such as `Music_012=music\011-野花-背景音乐.mp3` and `\music\越语三生三世.mp3`). Fix by adding raw-byte `play_music_raw(&[u8], loop_flag)` / `BgmPlayer::play_raw` hashing `raw_bytes` directly via `jx2_vfs::hash_bytes`.
2. **Orphaned SFX voice unpinning (`crates/jx2-audio/src/lib.rs:330-338`):** `AudioEngine::update(dt)` updates mixer fades and BGM, but never calls `self.sfx.update(self.backend.as_mut())`, leaving finished SFX clips pinned in `SoundBank` until the next `play_sfx`. Fix inside `AudioEngine::update(dt)`.
3. **Exclusive ownership lock-out (`crates/jx2-screens/src/main.rs:212-222` & `options.rs:177`):** `AudioEngine` is moved by value into `LiveSettingsSink`, leaving `ScreenHost` unable to call `play_music`, `play_sfx`, `set_listener`, or `update(dt)`. Fix by wrapping the single engine in `pub type SharedAudioEngine = Rc<RefCell<AudioEngine>>` shared between `LiveSettingsSink` and `ScreenHost` (preserving headless `AudioEngine::mock` fallback).


## Addendum (2026-12-06): Verified Rust Audio, UI `SfxSink` & Viewport Picking Seams

- **Used by:** TASK-21-02, TASK-21-09, TASK-21-10, TASK-21-13, TASK-21-14, TASK-21-15, TASK-21-18
- **Confidence:** `observed` (direct inspection of `crates/jx2-audio`, `crates/jx2-ui`, and `crates/jx2-screens`)
- **`jx2-audio` verified APIs:**
  - Types are `MusicPlayer` (`bgm.rs`), `SfxPlayer` (`sfx.rs`), and `MusicTable` / `MusicEntry` (`map_music.rs`).
  - `AudioEngine::play_sfx_raw(&mut self, raw_name: &[u8]) -> Result<PlayOutcome, AudioError>` (`lib.rs:384`) and `AudioEngine::play_sfx_at_raw(&mut self, raw_name: &[u8], x: f32, y: f32) -> Result<PlayOutcome, AudioError>` (`lib.rs:471`) already exist.
  - `AudioEngine::play_music_for_map` must preserve crossfading via `crossfade_music_raw` when music is already playing (`audio_system_tests::different_map_crossfades`).
  - `self.sfx.update(self.backend.as_mut())` must run in `AudioEngine::update` after `self.backend.tick()` so finished voices prune and unpin in the same frame.
- **`jx2-ui` / `jx2-screens` audio hooks:**
  - `DawnUiShell` (`crates/jx2-ui/src/shell/mod.rs:643,748,837`) currently hardcodes `&mut crate::audio::NoopSfx`; adding a `SfxSink` field and `set_sfx_sink` (re-attached when `self.shell` is replaced on `GameTransportEvent::Connected` and `return_to_login_from_world`) centralizes button click/hover SFX.
  - `LiveSettingsSink::new` has 5 test call sites (`tests/options_model_tests.rs:75,121,155`, `tests/options_tests.rs:185,409`).
- **Viewport picking & overhead overlays (`jx2-screens`):**
  - Stall banner hit-testing is `pick_world_stall_banner` (`crates/jx2-screens/src/host/player_interact.rs:61`), which reads `StallBannerHitBox` from `jx2_world::build_overhead_with_offset` (`crates/jx2-world/src/nameplate.rs:392`).
  - `DrawList` uses `jx2_ui::render::draw_list::append_solid_box` and `DrawItem::Quad` / `DrawItem::Text` with `draw_list.stats` increments.
  - Synthetic `WidgetId::new(u32::MAX, N)` tags `0..=10` are already allocated in `host.rs`; new overhead tags must start at `11+`.


## Addendum (2026-12-06 — Title Music INI Path Correction)

- **Confidence:** `observed` (`z_unpacked.exe` at `0x0065867f`, `ui.pak`, and `jx2_vfs::hash_bytes`)
- **Correction to §2.1 (`L77`):** The `[JustLaunched]` INI file at hash `0x7a1d_b3e6` (`ui.pak` offset `287955`, `1,808` B) is **`\ui\杂烩.ini`** (`b"\\ui\\\xd4\xd3\xbb\xe2.ini"`), NOT `\ui\ui3\提示.ini` (`jx2_vfs::hash_bytes` of `\ui\ui3\提示.ini` is `0x8df7_bf5a`, absent from client PAKs).
- `z_unpacked.exe` at `0x0065867f` passes VA `0x0088a6f0` (`\ui\杂烩.ini`) directly to `ds:0x85f198` (`Shiina.dll!g_OpenIniFile`) and reads `[JustLaunched]` `TitleMusicCount` / `TitleMusic_%d`. `TitleMusicConfig::load_from_vfs` must hash `b"\\ui\\\xd4\xd3\xbb\xe2.ini"` directly (`0x7a1d_b3e6`).

---

## Addendum (2026-12-16) — R-16B UI Hover/Click Slot Clarification & TitleMusic Random Selection

- **Confidence:** `observed` (`z_unpacked.exe` `0x71a0e7..0x71a0f9`, `0x64e4a0`, `0x00ba3080`, `0x6586d3..0x65875c`, and workspace audit)
- **UI Hover/Click slot clarification (`§2.1`):**
  - `[Ui] 2 = \Sound\sound_i002.wav` is the **button hover** SFX, not click: `KWndButton` at `z_unpacked.exe:0x71a0e7..0x71a0f9` checks `NoOverSound` (`[esi+0x194] & 0x8 == 0`) and calls `UiSoundPlay(2)` (`0x64e4a0`).
  - `[Ui] 0 = \Sound\sound_i001.wav` is the primary **UI click/action** SFX (`UiSoundPlay(0)`, 100+ UI call sites); `[Ui] 1 = \Sound\sound_i014.wav` is open-window/enter-screen (`UiSoundPlay(1)`).
  - Rust currently swaps these slots (`crates/jx2-screens/src/audio_director.rs:22, 355-360`: `Click -> [Ui] 2`, `Hover -> no-op`); `TASK-15-47` corrects `Hover -> [Ui] 2` and `Click -> [Ui] 0`.
- **TitleMusic random selection (`§2.1`):** `z_unpacked.exe:0x658680..0x658760` reads `\ui\杂烩.ini` (`0x7a1db3e6`) `[JustLaunched]` `TitleMusicCount` (`2`), computes `rand() % TitleMusicCount` (`0x6586d3..0x6586e9`), formats `TitleMusic_%d`, stops current music (`+0x20`), and calls `ISoundShell::PlayMusic(path, /*loop=*/1)` rather than always playing track 0 (`TASK-15-47`). Shipped `\settings\music_list.ini` `[MAP]` has `0` multi-ID rows (`MusicTable::parse` single `u32` per map matches shipped data).
- **Full R-16B evidence:** [`audio-director-bus-and-positional-sfx.md`](audio-director-bus-and-positional-sfx.md) (covers Claims 1–7, `KWeatherRain` stripped audio, legacy 2-slider `KUiOptions`, 2D-only `5000`/`2000` MPS spatial math, `TASK-09-05`, `TASK-15-47`).

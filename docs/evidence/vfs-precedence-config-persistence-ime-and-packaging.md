# Evidence: VFS Precedence, Config/UserData Persistence, IME & Cross-Platform Packaging (R-18B)

- **Status:** Observed + Derived
- **Created:** 2026-12-16
- **Research Task:** [R-18B](../tasks/RESEARCH/R-18B.md)
- **Binaries / Assets analyzed:**
  - `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — `19,681,280` bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`
  - `D:\Games\Volam\Client-2021-Offline-Original\Shiina.dll` — `2,185,728` bytes — SHA-256 `4ed822383bcaf499f9daa996e7a16720d8702374e8665488179670d4e3365d92`
  - `D:\Games\Volam\Client-2021-Offline-Original\represent3.dll` — `1,379,840` bytes — SHA-256 `e34acfbed01f7801c82d46fa181baaec08e185a476dac16b949414acb218cd4a`
  - `D:\Games\Volam\Client-2021-Offline-Original\EopiVip.ini` — `251` bytes, 16 slots (`0=shiina.pak` .. `15=UpdateP_c.pak`)
  - `D:\Games\Volam\Client-2021-Offline-Original\package.ini` — `254` bytes, 16 slots (`0=thuong1.pak` .. `15=eopi.pak`)
  - `D:\Games\Volam\Client-2021-Offline-Original\config.ini` — `481` bytes
  - `D:\Games\Volam\Client-2021-Offline-Original\UserData\uiCommon.ini` — `594` bytes
  - `D:\Games\Volam\Client-2021-Offline-Original\UserData\DefaultConfig.ini` — `55` bytes
  - `D:\Games\Volam\Client-2021-Offline-Original\UserData\0R0S*\UiConfig.ini` — `47,188` bytes across 8 role folders; 8 sections observed: `[Main]`, `[Player]`, `[QuickBar]`, `[ScriptAuto]`, `[ShortSkill]`, `[AutoMove]`, `[IbLastPay]`, `[UIMaster]`
  - PAK `\settings\game_setting.ini` (`settings_c.pak` / `shiina.pak`) — `141` bytes
- **Confidence:** Observed — `Shiina.dll` `0x100c3e20..0x100c3f77` and `z_unpacked.exe` `0x641fa0` / `0x714530..0x714640` disassembly, shipped 2021 INI files, and `0`-hit sweeps across `z_unpacked.exe`, `represent3.dll`, and `crates/`. Derived — Rust seam audit (`main.rs`, `host.rs`, `sprites.rs`, `vfs.rs`, `config.rs`, `options.rs`, `login.rs`, `input.rs`, `context.rs`, `arena.rs`, `xtask/lib.rs`).
- **Reproduce:** See §10.
- **Used by:** [R-18B](../tasks/RESEARCH/R-18B.md), [TASK-01-05-01](../tasks/FEAT-01/Task-01-05-01.md), [TASK-01-05-02](../tasks/FEAT-01/Task-01-05-02.md), [TASK-01-05-03](../tasks/FEAT-01/Task-01-05-03.md), [TASK-03-04-01](../tasks/FEAT-03/Task-03-04-01.md), [TASK-03-04-02](../tasks/FEAT-03/Task-03-04-02.md), [TASK-03-04-03](../tasks/FEAT-03/Task-03-04-03.md), [TASK-03-04-04](../tasks/FEAT-03/Task-03-04-04.md), [TASK-03-04-05](../tasks/FEAT-03/Task-03-04-05.md), [TASK-02-04-01](../tasks/FEAT-02/Task-02-04-01.md), [TASK-02-04-02](../tasks/FEAT-02/Task-02-04-02.md), [TASK-02-04-03](../tasks/FEAT-02/Task-02-04-03.md), [TASK-19-08](../tasks/FEAT-19/Task-19-08.md)

---

## 1. Executive Summary & Claim-by-Claim Verdict Summary

| # | Claim | Verdict | Evidence Anchor / Counter-Evidence |
| :-: | :--- | :--- | :--- |
| 1 | `main.rs:494` mounts `PakFirst` instead of `DiskFirst` | **Confirmed** | Legacy `Shiina.dll` `g_OpenFile` (`0x100c3f3f..0x100c3f77`) reads `.bss` `ds:0x101fbcdc` (`g_nFindFileMode`, default `0`) -> search order `[1 (Disk), 2 (Pak)]` (`DiskFirst`); `z_unpacked.exe` never calls `g_SetFindFileMode`. Rust `crates/jx2-screens/src/main.rs:494` (`load_world_bootstrap`) hardcodes `FindFileMode::PakFirst`, overriding `VfsConfig::default()` (`DiskFirst`) and blocking loose-file overrides (`crates/jx2-world/src/visual_resources.rs:338`). |
| 2 | `open_legacy_sprite_source` (`host.rs:2215-2241`) hardcodes PAK order and ignores `EopiVip.ini`/`package.ini` | **Confirmed** | Both `crates/jx2-screens/src/host.rs:2215-2242` (`LEGACY_CLIENT_PAKS`, 9 PAKs) and `crates/jx2-ui/src/render/sprites.rs:64-73` (`PakSpriteSource::PAK_NAMES`, 8 PAKs in a conflicting order) ignore `EopiVip.ini` (`update_c2.pak`, `UpdateP_c.pak`) and `package.ini` (`thuong1..3.pak`, `eopi.pak`), despite `InstallRoot::package_ini()` (`install_root.rs:131`) and private `vfs.rs:424-459` `parse_package_ini_content()` already existing. |
| 3 | `read_file_by_hash` ignores loose files on disk | **Confirmed** | `crates/jx2-vfs/src/vfs.rs:326-343` (`read_file_by_hash` and `contains_hash`) scan `&self.packages` only, ignoring `root_dir` and `find_mode` across 18+ production callers (`jx2-audio`, `jx2-combat`, `jx2-render`). |
| 4 | `resolve_case_insensitive_child` skips non-UTF8 GBK filenames on Linux | **Confirmed** | `crates/jx2-vfs/src/vfs.rs:371-385` uses `entry.file_name().into_string()` (returns `Err` on raw GBK bytes on Unix); `settings/npcres/` ships 6 non-ASCII files (`client-startup-and-install-layout.md` §3). |
| 5 | `UiConfig.ini` unimplemented (`combat_input.rs:116` defaults); window positions, chat filters, Options toggles unpersisted | **Partially Confirmed** | `[ScriptAuto]` IS persisted to `UserData/shortcuts.ini` (and audio to `UserData/audio.ini`), NOT per-role `UserData/<role_dir>/UiConfig.ini`; `crates/jx2-screens/src/host.rs:3736` passes empty `ShortcutProfile::new()`. Real 2021 `UserData/uiCommon.ini` persists `[Login]` (`LastSelRegion0..6`, `LastSelServer0..6`, `LastSelName0..6`, `SelServerRegion`, `LastGameServer`) and `[Options]` (`option_00..option_10`), and real `UserData/<role_dir>/UiConfig.ini` persists `[Main]` (`Scheme`), `[Player]` (`ShowLife`/`ShowName`/`PK`/`RightSkillId`/`RightSkillLevel`/`LeftSkillId`/`LeftSkillLevel`), `[QuickBar]` (`CurLine`/`bar1..bar3`), `[ScriptAuto]`, `[ShortSkill]`, `[AutoMove]`, `[IbLastPay]`, `[UIMaster]`. **Counter-evidence:** legacy `UiConfig.ini` does NOT persist arbitrary window positions or chat filters; per-role `UiConfig.ini` + `uiCommon.ini` are the real legacy persistence targets. |
| 6 | `AppConfig::to_ini_string` lowercases keys in `HashMap` order and drops unknown `[Client]` keys (`config.rs:135-273`) | **Confirmed** | Live smoking gun in `Client-2021-Offline-Original\config.ini` (`[server]`, `[timeambient]`, `[dumper]`, `[login]` already lowercased/scrambled); unknown `[Client]` keys dropped by `if sec_name.eq_ignore_ascii_case("client") { continue; }` (`config.rs:262-265`). |
| 7 | `vsync` is never read from config | **Partially Confirmed (Codebase Confirmed; Non-Legacy Config Key)** | `AppConfig.vsync` (`config.rs:78,95`) has `0` parse/serialize/read sites; `main.rs:228` passes `RenderConfig::default()` (`RenderConfig::from_ini_bytes` has `0` production callers); `select_present_mode` (`context.rs:422-428`) ignores `vsync`. **Legacy counter-evidence:** `z_unpacked.exe`, `represent3.dll`, and legacy `config.ini` have `0` `VSync` references (`VSync` is a modern Rust setting). |
| 8 | `PrintScreen`/`cap_path` screenshot capture is stubbed | **Confirmed** | `AppConfig.cap_path` has `0` readers; `crates/jx2-screens/src/host/arena.rs:412-416` only increments `print_screen_requests`; surface usage (`context.rs:171`) lacks `COPY_SRC`. Legacy `PrintScreen` (`0x641fa0 -> 0x714580(1, 80)`) creates `CapPath` (default `screenshot\`), formats `%Y-%m-%d_%H-%M-%S` (`0x71455d`), and writes `.jpg` (quality `80`; `.bmp` if type `0`). |
| 9 | `game_setting.ini` is unreferenced in `crates/**/src/**/*.rs` | **Refuted as Legacy Client Parity Defect** | Codebase `0` hits confirmed; HOWEVER shipped `\settings\game_setting.ini` (`settings_c.pak` / `shiina.pak`, `141` B) contains ONLY `[ServerConfig]` static C++ server pool limits (`MaxSubWorldCount=400`, `MaxPlayerCount=1800`, `MaxNpcCount=60000`, `MaxItemCount=300000`, `MaxObjCount=20000`, `MaxMissileCount=50000`) and has `0` code xrefs in `z_unpacked.exe` (`0x00860456`). Rust uses dynamic `SlotMap`/`HashMap`. No task needed. |
| 10 | No `WindowEvent::Ime` handling exists for Vietnamese Telex/VNI or CJK input | **Partially Confirmed (Refuted as phrased — Plumbing Exists, Activation Missing)** | `WindowEvent::Ime(Commit/Preedit)` IS already wired end-to-end (`crates/jx2-app/src/input.rs:327` -> `host.rs:4157` -> `EditInteraction` + `crates/jx2-ui/src/render/draw_list.rs:498`). **HOWEVER**, IME is completely dead at runtime because `window.set_ime_allowed(true)` has **0 calls anywhere in `crates/`** (`winit 0.30` disables IME by default), plus `set_ime_cursor_area`, `set_ime_purpose`, and `Ime::Disabled` preedit clearing (`input.rs:338`) are missing. |
| 11 | No macOS `.app` bundle or Linux `.desktop`/AppImage packaging exists (`jx2-xtask/src/lib.rs:160-208`) | **Confirmed** | `package_release` stages only flat `dist/<target>/{jx2-client[.exe], README.txt, SHA256SUMS.txt}`; `.app`/`Info.plist` and `.desktop`/AppDir were intentionally deferred in FEAT-19. |

---

## 2. Legacy VFS Precedence & Package INI Resolution (Claims 1–2)

### 2.1 `Shiina.dll` `g_OpenFile` (`0x100c3e20` / `0x100c3f10`)

- `Shiina.dll` `g_OpenFile` entry `0x100c3f10` dispatches through the lookup block `0x100c3f3f..0x100c3f77`.
- The block reads `.bss` global `ds:0x101fbcdc` (`g_nFindFileMode`), whose default value is `0`.
- `g_nFindFileMode == 0` builds lookup order `[1 (Disk), 2 (Pak)]` (`DiskFirst`); non-zero flips to `[2 (Pak), 1 (Disk)]` (`PakFirst`).
- `z_unpacked.exe` has **no call** to `g_SetFindFileMode` (default `DiskFirst` applies for the entire legacy session).
- `crates/jx2-vfs/src/vfs.rs` already models this correctly: `FindFileMode::default() == DiskFirst`, `VfsConfig::default().find_mode == DiskFirst`, and `VirtualFileSystem::default()` uses `FindFileMode::DiskFirst`.
- **Rust divergence:** `crates/jx2-screens/src/main.rs:494` (`load_world_bootstrap`) explicitly passes `find_mode: FindFileMode::PakFirst`, overriding the default and blocking loose-file overrides on disk for every world VFS lookup (including `crates/jx2-world/src/visual_resources.rs:338` `check_disk = vfs.find_mode() == FindFileMode::DiskFirst || vfs.package_count() == 0`).
- **Note:** `jx2-vfs` `init_strict` used by `jx2-xtask verify-install` and `pak_hash_audit` intentionally audits PAK contents with `PakFirst`; those are verification tools, not runtime client mounts, and must not be changed.

### 2.2 Package INI Slot Tables (2021 Shipped Client)

`EopiVip.ini` (`251` B, 16 slots) — legacy repack precedence (`slot 0` = highest priority):

| Slot | PAK | Slot | PAK |
| ---: | :--- | ---: | :--- |
| 0 | `shiina.pak` | 8 | `ui.pak` |
| 1 | `font.pak` | 9 | `image.pak` |
| 2 | `update.pak` | 10 | `uimage.pak` |
| 3 | `update_c.pak` | 11 | `spr.pak` |
| 4 | `update_c2.pak` | 12 | `sound.pak` |
| 5 | `settings.pak` | 13 | `script.pak` |
| 6 | `maps.pak` | 14 | `music.pak` |
| 7 | `resource.pak` | 15 | `UpdateP_c.pak` |

`package.ini` (`254` B, 16 slots) — original/alternate package list:

| Slot | PAK | Slot | PAK |
| ---: | :--- | ---: | :--- |
| 0 | `thuong1.pak` | 8 | `UImage.pak` |
| 1 | `thuong2.pak` | 9 | `Spr.pak` |
| 2 | `update_c.pak` | 10 | `sound.pak` |
| 3 | `settings_c.pak` | 11 | `script_c.pak` |
| 4 | `maps_c.pak` | 12 | `music.pak` |
| 5 | `resource.pak` | 13 | `font.pak` |
| 6 | `Ui.pak` | 14 | `thuong3.pak` |
| 7 | `image.pak` | 15 | `eopi.pak` |

- `VirtualFileSystem::load_package_ini` already parses `[Package] Path=` and numeric slots via `parse_package_ini_content` (`crates/jx2-vfs/src/vfs.rs:424-459`), sorts slots ascending, and loads in slot order (`slot 0` wins).
- `InstallRoot::package_ini()` (`crates/jx2-screens/src/install_root.rs:131-133`) resolves `PACKAGE_INI_CANDIDATES` (`EopiVip.ini`, `EoPiVIP.ini`, `package.ini`).
- **Rust divergence:** `crates/jx2-screens/src/host.rs:2215-2242` (`open_legacy_sprite_source`) uses `LEGACY_CLIENT_PAKS: [&str; 9]` (`shiina`, `update`, `update_c`, `maps`, `resource`, `ui`, `image`, `uimage`, `spr`), omitting `update_c2.pak`, `UpdateP_c.pak`, `font.pak`, `settings.pak`, `sound.pak`, `script.pak`, `music.pak` and ignoring `EopiVip.ini`/`package.ini` entirely. `crates/jx2-ui/src/render/sprites.rs:64-73` (`PakSpriteSource::PAK_NAMES`) hardcodes 8 PAKs in a different order (`shiina`, `update`, `update_c`, `uimage`, `image`, `spr`, `ui`, `resource`), and `from_data_dir` uses that order.

---

## 3. Loose-Disk Hash Lookup & Unix GBK Filename Resolution (Claims 3–4)

### 3.1 `read_file_by_hash` / `contains_hash` (`crates/jx2-vfs/src/vfs.rs:326-343`)

- Both methods iterate `&self.packages` only and never consult `self.root_dir` or `self.find_mode`.
- Production callers include `jx2-audio` (`bank.rs:419`, `bgm.rs:118`, `map_music.rs:238`, `npc_sound.rs:63`), `jx2-combat` (`skill_def.rs:529,544,573,1104`), `jx2-render` (`npcres.rs:1522-1523,1996,2010`), and others (18+ sites).
- Consequence: a loose file on disk with the same virtual path cannot override a PAK entry when callers look up by precomputed 32-bit hash; `DiskFirst` vs `PakFirst` precedence is not honored for hash-based reads.

### 3.2 `resolve_case_insensitive_child` (`crates/jx2-vfs/src/vfs.rs:371-385`)

- Current implementation iterates `fs::read_dir(dir)` and calls `entry.file_name().into_string()`, which returns `Err` for any non-UTF-8 filename bytes (e.g. raw GBK filenames on Linux/Unix) and skips them.
- `settings/npcres/` ships 6 non-ASCII loose `.txt` files (3 UTF-8 Chinese, 3 Latin-1 mojibake copies; see `client-startup-and-install-layout.md` §3).
- Fix requires decoding non-UTF-8 `OsStr` bytes via `OsStrExt::as_bytes()` on Unix and decoding with `encoding_rs::GBK` alongside UTF-8 case-folded comparison (`jx2-vfs` currently does not declare `encoding_rs`; workspace already uses `encoding_rs = "0.8"` in `jx2-text`/`jx2-render`).

---

## 4. Legacy Config & UserData Persistence (Claims 5–7)

### 4.1 Live `config.ini` Smoking Gun (Claim 6)

`D:\Games\Volam\Client-2021-Offline-Original\config.ini` (`481` B) observed on disk:

```ini
[Client]
FullScreen=0
PaintFps=100
Width=1024
Height=768
PrerenderGround=1
DynamicLight=1
CapPath=screenshot
Represent=3

[server]
gameservport=32489
errorreportaddress=https://t.me/NhieKute

[timeambient]
forenoon=0,255,255,255
midnight=0,120,150,180
morning=0,225,225,225
noon=0,255,255,255
dusk=0,215,215,215
dawn=0,150,160,190
evening=0,120,120,120

[dumper]
gamename=Jx2Test
version=20121130

[login]
remember_account=0
last_realm_id=region_0_0
last_sel_0=region_0_0
account=
```

- `crates/jx2-app/src/config.rs` `parse_ini_str` lowercases both section names and keys (`to_ascii_lowercase()`), stores them in `HashMap<String, HashMap<String, String>>`, and `to_ini_string` iterates in arbitrary `HashMap` order while skipping `[client]` (`if sec_name.eq_ignore_ascii_case("client") { continue; }`, `config.rs:262-265`).
- Result: saving `config.ini` through `AppConfig` drops unknown `[Client]` keys (e.g. `CanOpenUrlWhenExit`) and scrambles section/key casing and order — visible in the shipped 2021 `config.ini`.

### 4.2 Real `UserData/uiCommon.ini` (`594` B) & `UserData/DefaultConfig.ini` (`55` B)

`uiCommon.ini` sections observed:

```ini
[Login]
LastSelRegion0=0
LastSelServer0=0
LastSelName0=Shiina Eopi
LastSelRegion1=-1
LastSelServer1=-1
LastSelName1=
... (slots 2..6) ...
SelServerRegion=0
LastGameServer=Shiina Eopi

[Options]
option_00=0
option_01=1
option_02=0
option_03=1
option_04=0
option_05=0
option_06=1
option_07=1
option_08=1
option_09=0
option_10=1
```

`DefaultConfig.ini` sections observed: `[EquipShop] LimitRoute=1`, `[Activity] AutoShow=1`.

### 4.3 Real Per-Role `UserData/0R0S*/UiConfig.ini` (`47,188` B across 8 role folders)

All 8 sections observed across role folders:

| Section | Observed Keys |
| :--- | :--- |
| `[Main]` | `Scheme=µÚÈý°æ` (GBK bytes for `第三版`) |
| `[Player]` | `ShowLife=8`, `ShowName=16`, `PK=0,0`, `RightSkillId=0`, `RightSkillLevel=0`, `LeftSkillId=1886`, `LeftSkillLevel=7` |
| `[QuickBar]` | `CurLine=0`, `bar1=0`, `bar2=0`, `bar3=0` |
| `[ScriptAuto]` | `Version=5`, `0=AddCommand("LButton", "", "Mouse_Action()")`, ... (hotkey bindings) |
| `[ShortSkill]` | `ShortcutSkill_0=...`, `ShortcutSkill_1=...`, ... |
| `[AutoMove]` | `option_1=512`, `option_2=512`, `option_3=0` |
| `[IbLastPay]` | `Count=1`, `00_BuyCount=1`, `00_SeizingCount=...`, `00_Genre=...`, ... |
| `[UIMaster]` | `ChkOpenRecive=1` |

- **Counter-evidence for Claim 5:** legacy `UiConfig.ini` does NOT persist arbitrary window positions or chat filters. Real persistence targets are `UserData/uiCommon.ini` (`[Login]`, `[Options]`) and per-role `UserData/<role_dir>/UiConfig.ini` (`[Main]`, `[Player]`, `[QuickBar]`, `[ScriptAuto]`, plus `[ShortSkill]`, `[AutoMove]`, `[IbLastPay]`, `[UIMaster]`).
- **Rust state:** `crates/jx2-app/src/combat_input.rs:116` (`ShortcutProfile::sampled_default`) is documented as the sampled `UiConfig.ini` shortcut profile; `host.rs:3736` passes `ShortcutProfile::new()`. `[ScriptAuto]` is persisted to `UserData/shortcuts.ini` (`host.rs:3738,3870`, `main.rs:327`) and audio to `UserData/audio.ini` (`jx2-audio/src/config.rs:7`), not to per-role `UiConfig.ini`. `OptionsScreen` toggles (`options.rs:347-353`: `hide_near_player`, `allow_exchange`, `light_switch`, `show_outfits`, `show_enhance`, `game_help`, `show_help`) are not persisted. `LoginScreen` persists `[login]` keys into `config.ini` (`login.rs:694-719`), not `uiCommon.ini`.
- **Addendum (2026-12-17):** `host.rs:3736` intentionally stays `CombatInputRouter::new(ShortcutProfile::new())` per commit `5cd3809`. In live code, `host.rs:5190` runs `ItemScreenController::handle_input` (`crates/jx2-ui/src/item_screen.rs:1848-1885`) before `host.rs:6292`'s `ShortcutRuntime` (`world.shortcuts.trigger_key`), and `item_screen.rs:1852` handles `CombatAction::OpenScreen(3 | 4)` without focused-edit, modal, or `[ScriptAuto]` checks (`EditInteraction::handle_key` in `crates/jx2-ui/src/widgets/edit.rs:764` does not consume `F3`/`F4`). Switching to `sampled_default()` breaks `world_hotkeys_toggle_screens_display_flags_and_respect_focused_edit` and creates two sources of truth for F3/F4; `ShortcutRuntime` must remain the single source of truth.

### 4.4 `VSync` (Claim 7)

- Codebase: `AppConfig.vsync` (`config.rs:78,95`) has `0` parse/serialize/read sites; `main.rs:228` passes `RenderConfig::default()`; `RenderConfig::from_ini_bytes` (`context.rs:35`) has `0` production callers; `select_present_mode` (`context.rs:422-428`) always prefers `Mailbox`/`AutoVsync`.
- Legacy counter-evidence: `z_unpacked.exe`, `represent3.dll`, and legacy `config.ini` have `0` `VSync` references — `VSync` is a modern Rust setting, not a legacy parity key.

---

## 5. Legacy `PrintScreen` / `CapPath` Screenshot Contract (Claim 8)

- Legacy `ScriptHostCommand::PrintScreen` handler `0x641fa0` calls `0x714580(1, 80)`.
- Helper block `0x714530..0x714640`:
  - Reads `CapPath` from `config.ini` `[Client]` (default `screenshot\`), creates the directory if absent.
  - Formats timestamp with `%Y-%m-%d_%H-%M-%S` at `0x71455d`.
  - Writes `.jpg` at quality `80` (writes `.bmp` when type parameter is `0`).
- Rust state: `AppConfig.cap_path` (`config.rs:75`) has `0` readers; `crates/jx2-screens/src/host/arena.rs:412-416` only increments `print_screen_requests` (`// TODO(FEAT-23-STAGE2): forward screenshot capture request to renderer.`); `GraphicsContext` surface usage (`context.rs:171`) is `RENDER_ATTACHMENT` only (no `COPY_SRC`).

---

## 6. `game_setting.ini` Server-Only Refutation (Claim 9)

- Shipped PAK file `\settings\game_setting.ini` (`settings_c.pak` / `shiina.pak`, `141` B) contains ONLY:

```ini
[ServerConfig]
MaxSubWorldCount=400
MaxPlayerCount=1800
MaxNpcCount=60000
MaxItemCount=300000
MaxObjCount=20000
MaxMissileCount=50000
```

- These are static C++ server pool limits; `z_unpacked.exe` has **0 code xrefs** to `\settings\game_setting.ini` (`0x00860456`).
- Rust uses dynamic `SlotMap`/`HashMap` containers with no fixed pool limits; `crates/**/src/**/*.rs` has `0` references.
- **Verdict:** Refuted as a legacy client parity defect — no implementation task needed.

---

## 7. IME Support Audit (Claim 10)

- Already plumbed end-to-end:
  - `crates/jx2-app/src/input.rs:327-339`: `WindowEvent::Ime(Ime::Commit(text))` -> `InputEvent::ImeCommit(text)`; `Ime::Preedit(text, cursor)` -> `InputEvent::ImePreedit(text, cursor)`.
  - `crates/jx2-screens/src/host.rs:4157` (`handle_window_event`) forwards events to `handle_input`.
  - `crates/jx2-ui/src/event/mod.rs:114-115` maps `ImeCommit` -> `TextInput` and `ImePreedit` -> `UiEvent::ImePreedit`; `EditInteraction` (`crates/jx2-ui/src/widgets/edit.rs:511`) and `draw_list.rs:498-499` render active preedit with 1 px underline.
- **Runtime activation gap:** `window.set_ime_allowed(true)` has **0 calls anywhere in `crates/`** (`git grep -n "set_ime" crates/` returns 0). `winit 0.30` disables IME by default, so IME events are never generated at runtime. Also missing:
  - `set_ime_cursor_area(LogicalPosition, LogicalSize)` to place the candidate window at the focused edit caret.
  - `set_ime_purpose(ImePurpose::Password | ImePurpose::Normal)` for password fields.
  - `WindowEvent::Ime(Ime::Disabled)` handling in `input.rs:338` (`_ => None` currently leaves stale preedit text).

---

## 8. Cross-Platform Packaging Audit (Claim 11)

- `crates/jx2-xtask/src/lib.rs:160-208` (`package_release`) stages only:
  - `dist/<target>/jx2-client[.exe]`
  - `dist/<target>/README.txt`
  - `dist/<target>/SHA256SUMS.txt`
- No macOS `JX2Client.app/Contents/{Info.plist, MacOS/jx2-client, Resources/}` and no Linux `AppDir/{jx2-client.desktop, AppRun}` are produced.
- `.github/workflows/release-matrix.yml:85-96` uploads `dist/${{ matrix.target }}/`; no bundle/desktop artifacts exist to upload.
- `.app`/`Info.plist` and `.desktop`/AppDir were intentionally deferred in FEAT-19 (`cross-platform-build-and-packaging.md`).

---

## 9. Output Tasks & `Used by` Mapping

| Task | Feature | Claims Addressed | Scope |
| :--- | :--- | :--- | :--- |
| [TASK-01-05-01](../tasks/FEAT-01/Task-01-05-01.md) | FEAT-01 | 2, 4 | Public `parse_package_ini_content` + `resolve_pak_paths_from_ini` in `jx2-vfs`; Unix GBK filename matching in `resolve_case_insensitive_child` (`encoding_rs`). |
| [TASK-01-05-02](../tasks/FEAT-01/Task-01-05-02.md) | FEAT-01 | 3 | Lazy loose-disk hash index (`OnceLock<HashMap<u32, PathBuf>>`) for `read_file_by_hash` / `contains_hash` honoring `DiskFirst`/`PakFirst`. |
| [TASK-01-05-03](../tasks/FEAT-01/Task-01-05-03.md) | FEAT-01 | 1, 2 | `DiskFirst` mount in `load_world_bootstrap`; wire `resolve_pak_paths_from_ini` into `PakSpriteSource::from_data_dir` (remove `PAK_NAMES`) and `open_legacy_sprite_source`. |
| [TASK-03-04-01](../tasks/FEAT-03/Task-03-04-01.md) | FEAT-03 | 6 | Lossless case/order-preserving `AppConfig` INI parser/serializer preserving unknown `[Client]` keys (`CanOpenUrlWhenExit`). |
| [TASK-03-04-02](../tasks/FEAT-03/Task-03-04-02.md) | FEAT-03 | 5 | `UiCommonConfig` (`UserData/uiCommon.ini`) and `RoleUiConfig` (`UserData/<role_dir>/UiConfig.ini`) atomic INI persistence in `jx2-app`. |
| [TASK-03-04-03](../tasks/FEAT-03/Task-03-04-03.md) | FEAT-03 | 5 | Wire `UserData/uiCommon.ini` `[Options]` (`option_00..option_06`) persistence into `InstallRoot`, `OptionsScreen`, `ScreenHost`, and `main.rs`. |
| [TASK-03-04-04](../tasks/FEAT-03/Task-03-04-04.md) | FEAT-03 | 5 | Wire `UserData/uiCommon.ini` `[Login]` recent-server slot persistence into `LoginScreen` and `ScreenHost`. |
| [TASK-03-04-05](../tasks/FEAT-03/Task-03-04-05.md) | FEAT-03 | 5 | Wire per-role `UiConfig.ini` `[ScriptAuto]` persistence (with `shortcuts.ini` fallback) in `ScreenHost`. |
| [TASK-02-04-01](../tasks/FEAT-02/Task-02-04-01.md) | FEAT-02 | 10 | Wire `winit` runtime IME activation (`set_ime_allowed`/`set_ime_purpose`/`set_ime_cursor_area`) and clear stale preedit on `Ime::Disabled`. |
| [TASK-02-04-02](../tasks/FEAT-02/Task-02-04-02.md) | FEAT-02 | 7 | Parse/serialize `[Client]` `VSync` in `AppConfig` and wire `RenderConfig::vsync` into `select_present_mode` via `main.rs`. |
| [TASK-02-04-03](../tasks/FEAT-02/Task-02-04-03.md) | FEAT-02 | 8 | Enable `COPY_SRC` surface readback on `GraphicsContext` and implement `PrintScreen`/`CapPath` PNG screenshot capture (`%Y-%m-%d_%H-%M-%S.png`). |
| [TASK-19-08](../tasks/FEAT-19/Task-19-08.md) | FEAT-19 | 11 | Add macOS `.app` (`Info.plist`) and Linux `AppDir` (`.desktop` + `AppRun`) staging to `jx2-xtask::package_release` and CI artifact upload. |

---

## 10. Reproduce Commands

```powershell
# Shiina.dll g_OpenFile DiskFirst default
objdump -d -M intel --start-address=0x100c3e20 --stop-address=0x100c3f80 D:\Games\Volam\Client-2021-Offline-Original\Shiina.dll

# z_unpacked.exe PrintScreen / screenshot helper
objdump -d -M intel --start-address=0x00641fa0 --stop-address=0x00642020 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe
objdump -d -M intel --start-address=0x00714530 --stop-address=0x00714640 C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe

# Real 2021 INI schemas
Get-Content D:\Games\Volam\Client-2021-Offline-Original\EopiVip.ini
Get-Content D:\Games\Volam\Client-2021-Offline-Original\package.ini
Get-Content D:\Games\Volam\Client-2021-Offline-Original\config.ini
Get-Content D:\Games\Volam\Client-2021-Offline-Original\UserData\uiCommon.ini
Get-Content D:\Games\Volam\Client-2021-Offline-Original\UserData\DefaultConfig.ini
Get-ChildItem D:\Games\Volam\Client-2021-Offline-Original\UserData -Recurse -Filter UiConfig.ini |
  ForEach-Object { Get-Content $_.FullName | Select-String '^\[' }

# Zero-hit sweeps
git grep -n "set_ime" crates/
git grep -n -i "vsync" crates/
git grep -n "game_setting" crates/
git grep -n "cap_path\|CapPath" crates/
```

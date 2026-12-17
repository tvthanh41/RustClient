# Evidence: Legacy Client Startup Sequence, Install Layout, Case Sensitivity & Realm Config

- **Binary:** `C:\Users\Thanh\AppData\Local\Temp\z_unpacked.exe` — 19,681,280 bytes — SHA-256 `83ba1862e3d9adc0651ed794b7f22f1baa4a55e207c362abce6e1ccb8ec5421e`; `D:\Games\Volam\Client-2021-Offline-Original\config.ini` (609 B, SHA-256 `8be4db426114b7de67bc134be8baa1d388002a0e7edb5672044ecdd49113e577`); `package.ini` (254 B, SHA-256 `98f4fe4aa56e55a601529c5ded3d18b6259567150192d3d4a0dca5f5e780ad04`); `EopiVip.ini` (251 B, SHA-256 `3b61152f65699c73b0e781fc4ccfa94046b617c288de44d73eb919b8beedcd83`); `settings\connectings.ini` (325 B, SHA-256 `a672dc6fdfeaef4a70188a5bb4fedc4e80253cea2e77084f510175eceaf13594`)
- **Date:** 2026-12-06
- **Confidence:** observed for `z_unpacked.exe` disassembly (`objdump`), REA `open_binary`/`inspect_pe_imports` (`ev_511bb89e4457e4eb613b3815fe78d5e21b52673b1417d2df10d0bb5204706855`), client directory/INI contents, and Rust `crates/` source audit; derived for the unified Rust `InstallRoot` precedence contract.
- **Reproduce:** REA `open_binary` + `inspect_pe_imports` on `z_unpacked.exe` (fallback to `C:\msys64\ucrt64\bin\objdump.EXE -d -M intel --start-address=0x004015a0 --stop-address=0x00402020` and `--start-address=0x00403050 --stop-address=0x00403190` + Python byte scan because REA `search_strings` exceeded the MCP stdio deadline on the 19.6 MB binary); `git grep -n` across `crates/*/src/`.
- **Used by:** [TASK-19-01](../tasks/FEAT-19/Task-19-01.md), [TASK-19-02](../tasks/FEAT-19/Task-19-02.md), [TASK-19-03](../tasks/FEAT-19/Task-19-03.md), [TASK-19-04](../tasks/FEAT-19/Task-19-04.md), [TASK-19-06](../tasks/FEAT-19/Task-19-06.md)

## 1. Legacy `z_unpacked.exe` Startup Sequence (`WinMain` & `KClientApp::Init`) (Q1)

PE32 x86 GUI binary (`Subsystem = 2`, `IMAGE_SUBSYSTEM_WINDOWS_GUI`; `ImageBase = 0x00400000`; sections `.text` VA `0x00401000` raw `0x1000`, `.rdata` VA `0x0085f000` raw `0x45f000`, so `file_offset = VA - 0x00400000` for code/rdata).

| Step | VA range | Observed legacy behavior | String / symbol VA |
| ---: | :--- | :--- | :--- |
| 1 | `0x004015a5` -> `0x004017b0..0x004017e9` | Calls `LoadLibraryA("Dumper.dll")` (`ds:0x85f318`), resolves `InitDumper` (`ds:0x85f31c`), invokes `InitDumper()` if present. On exit (`0x00401752` -> `0x004017f0`), invokes `UnInitDumper()` and `FreeLibrary`. | `0x0085fdf0` `Dumper.dll`, `0x0085fdfc` `InitDumper`, `0x0085fe08` `UnInitDumper` |
| 2 | `0x004015f5` -> `0x004030f0..0x00403165` | Formats `Global\SO2CLIENT{9512B571-C11B-4AED-A37A-7AA98546069F}` (`0x008601f0` `"Global\\%s"`) and calls `CreateEventA(NULL, TRUE, TRUE, name)` (`ds:0x85f320`). Does **not** check `ERROR_ALREADY_EXISTS` — allows multiple simultaneous client instances (multi-boxing). | `0x0085fe18` `SO2CLIENT{9512B571-C11B-4AED-A37A-7AA98546069F}` |
| 3 | `0x00401605` -> `0x00403070..0x004030ee` | Calls `OpenEventA(0x1f0003, FALSE, "Global\\Autoupdate.exe")` (`ds:0x85f324`). If non-null, shows `MessageBoxA("AutoUpdate is running! please waiting update done!")` and exits cleanly. | `0x0085fe48` `Autoupdate.exe`, `0x0085fe58` message |
| 4 | `0x00401637..0x004016b8` | Initializes `KGLog` under `logs\Sword2` and logs `[Client][Version:Mar 28 2021 22:36:45] begin start up...`. | `0x0085fe8c` `logs`, `0x0085fe94` `Sword2`, `0x0085feb4` banner |
| 5 | `0x004019e0..0x00401a94` | `KClientApp::Init`: calls `GetModuleFileNameA(hInstance, buf, 0x104)` (`ds:0x85f30c`), truncates at last `\` (`0x004031c0`), calls `Engine.dll` `g_SetRootPath(exe_dir, 0)` (`ds:0x85f1a0`) and `g_SetFilePath("\\")` (`ds:0x85f19c`). **All relative paths are exe-dir-relative, NOT CWD-relative.** | — |
| 6 | `0x00401aa9..0x00401e28` | Opens `\config.ini` (`0x0085fee4`); shows `MessageBoxA("Can't find setting file 'config.ini'!")` on failure. Reads `[MultiLanguage] SelectedLanguage` -> `MultiLanguage_%d` -> `RedirectRootPath`; if set, redirects root path and re-opens `\config.ini`. | `0x0085fee4` `\config.ini`, `0x0085ff70` `RedirectRootPath` |
| 7 | `0x00401e45..0x00401f10` | Reads `[Client] enable_debug_console` (`0x0085ffd0`) to optionally allocate `"Debug Window"`, and `[Client] enable_client_log` (`0x00860000`). | `0x0085ffd0`, `0x00860000` |
| 8 | `0x00401f1b..0x00401f40` | Calls `Engine.dll` `g_LoadPackageFiles("\\EoPiVIP.ini", "Package", 0)` (`ds:0x85f188`; repack patched `\package.ini` to `\EoPiVIP.ini` — `package.ini` has 0 hits in `z_unpacked.exe`). Fails with `Can't load package list file!`. | `0x0086001c` `Package`, `0x00860024` `\EoPiVIP.ini` |
| 9 | `0x004016ef` -> `0x00401752` | Runs main loop; on exit, tears down `KClientApp`, closes `KGLog`, and calls `UnInitDumper()`. | — |

- **Command-line arguments (Q1c):** `WinMain` (`0x004015a0..0x004017a9`) never reads `lpCmdLine` (`[ebp+0x10]`). `So2Game.exe` (`.NET` launcher `Jx2ShiinaClient`) launches `z.exe` directly (UTF-16LE string `"z.exe"` with Vietnamese error `"Không thể chạy game: "`). `launcher.cfg` has only `[Config] vmas=101`; `app.ini` and `session.ini` are VNG antivirus/café telemetry process lists (0 references in `z_unpacked.exe`).
- **Crash reporting (Q1e):** `Dumper.dll` (`137,160` B, SHA-256 `04738a544c71dd68...`) reads `config.ini` `[dumper]` (`GameName=Jx2Test`, `Version=20121130`), writes `logs\Dumper\YYYY_MM_DD\Dumper_*.log` and `minidump\*.xml`, and spawns `dumpreport.exe` (`dumpreport.cfg` -> `http://dumpinfo.xoyo.com/...`, dead upstream).
- **Rust `main.rs` gap:** `crates/jx2-screens/src/main.rs:94,167,207` currently hardcodes `PathBuf::from("config.ini")` and `config_root = PathBuf::from(".")` (CWD-relative). Double-clicking the binary or launching from outside the install directory fails to locate `config.ini`, `UserData/`, or `data/`.
- **Unified Rust `InstallRoot` precedence (contract for TASK-19-02/03):**
  1. `JX2_CLIENT_DIR` env var (when set and non-empty).
  2. `JX2_DATA_DIR` env var (parent directory if leaf is `data`/`Data` and parent holds a package INI or `config.ini`; otherwise the env path itself).
  3. Executable parent directory (`std::env::current_exe().ok()?.parent()`), when it contains any case-insensitive package INI (`EopiVip.ini`, `EoPiVIP.ini`, `package.ini`), `config.ini`, or `data/` directory.
  4. Current working directory (`.`), fallback.

## 2. Install-Layout Contract & Legacy-Only Exclusions (Q2)

| Path (relative to `InstallRoot`) | Mode | Rust production caller | Notes |
| :--- | :--- | :--- | :--- |
| `config.ini` | Read + Write | `jx2-screens/src/main.rs` (`AppConfig::from_file_or_default`), `jx2-screens/src/options.rs` (`LiveSettingsSink`) | Preserves existing filename casing on write; falls back to `AppConfig::default()` if absent. |
| `EopiVip.ini` / `EoPiVIP.ini` / `package.ini` | Read | `jx2-screens/src/main.rs` (`resolve_world_package_ini`), `jx2-vfs/src/vfs.rs` (`Vfs::init`) | Precedence: `EopiVip.ini` -> `EoPiVIP.ini` -> `package.ini` (case-insensitive). |
| `data/*.pak` (15 PAKs on disk) | Read | `jx2-vfs/src/vfs.rs` (`load_package_ini`), `jx2-screens/src/host.rs` (`open_legacy_sprite_source`), `jx2-text/src/font/mod.rs` (`FontSet::load_from_dir`) | `font.pak`, `shiina.pak`, `ui.pak`, `uimage.pak`, `image.pak`, `spr.pak`, `resource.pak`, `settings.pak`, `settings_c.pak`, `maps.pak`, `script.pak`, `sound.pak`, `music.pak`, `update.pak`, `update_c.pak`. |
| `settings/connectings.ini` | Read | Planned (`TASK-19-02` -> `TASK-19-03` `main.rs`) | Legacy server list (`[Region_0] 0_Title`, `0_Address`); paired with `config.ini` `[Server] GameServPort` (default `32489`). |
| `settings/` (loose overrides) | Read | `jx2-vfs/src/vfs.rs` (`resolve_disk_path`, fallback when `PakFirst`) | Optional loose files overriding PAK entries. |
| `UserData/audio.ini` | Read + Write | `jx2-audio/src/config.rs:35` (`AudioEngine::with_config_root`) | Created on demand when audio settings change. |
| `UserData/shortcuts.ini` | Read + Write | `jx2-screens/src/main.rs:207`, `jx2-screens/src/host.rs:1500,1603` | `[ScriptAuto]` persistence; atomic `.tmp` + rename. |
| `logs/jx2-client.log` | Write | Planned (`TASK-19-04` `main.rs` panic hook + tracing) | Created on demand; startup must not fail if read-only. |
| `screenshot/` (`[Client] CapPath`) | Write (config key) | `jx2-app/src/config.rs:71` (`cap_path`) | Parsed/preserved in `config.ini`; screenshot capture not yet wired. |

- **Legacy-only files NOT required by the Rust client:** `z.exe`, `jxq.exe`, `So2Game.exe`, `autovl2.exe`, `config.exe`, `cfeapplt.exe`, `curl.exe`, `dumpreport.exe`, `dumpreport.cfg`, `dump.dll`, `dumper.dll`, `Engine.dll`, `Shiina.dll`, `represent3.dll`, `localization.dll`, `lualibdll.dll`, `heaven.dll`, `rainbow.dll`, `sound.dll`, `data.dll`, `updatedll.dll`, `vautologs.dll`, `mfc71.dll`, `msvcm90.dll`, `msvcp71.dll`, `msvcp90.dll`, `msvcr71.dll`, `msvcr90.dll`, `msvcr120.dll`, `microsoft.vc90.crt.manifest`, `VMP.dat`, `vnetchecker.dat`, `jx2.torrent`, `launcher.cfg`, `app.ini`, `session.ini`, `stmenu.cfg`, `update.cfg`, `versionlist.ini`, `minidump/`.
- **Zero-configuration definition:** Dropping `jx2-client[.exe]` into any directory containing `data/` + a package INI (`EopiVip.ini` or `package.ini`) + optional `config.ini`/`settings/connectings.ini` launches directly from any CWD without environment variables or legacy DLLs.

## 3. Case Sensitivity, Path Separators & Filename Encoding Audit (Q3, Q4)

On-disk casing in `D:\Games\Volam\Client-2021-Offline-Original\data\`: **all 15 `.pak` files are lowercase** (`ui.pak`, `uimage.pak`, `spr.pak`, `font.pak`, `shiina.pak`, ...). However, `package.ini` lists `Path=\data`, `6=Ui.pak`, `8=UImage.pak`, `9=Spr.pak`, and `EopiVip.ini` lists `Path=\data`, `15=UpdateP_c.pak`.

| Defect ID | File:line | Current code | Failure on case-sensitive Unix (Linux/macOS) | Owning task |
| :--- | :--- | :--- | :--- | :--- |
| **CS-1** | `crates/jx2-vfs/src/vfs.rs:74` | `vfs.root_dir.join(&config.package_ini_name)` | Fails if on-disk casing differs (`Package.ini`, `EoPiVIP.ini` vs `EopiVip.ini`). | `TASK-19-01` |
| **CS-2** | `crates/jx2-vfs/src/vfs.rs:104-110` | `self.root_dir.join(clean_rel)` and `data_dir.join(&pak_name)` | Backslashes in nested `Path=` not split; `Ui.pak`, `UImage.pak`, `Spr.pak` silently skipped when on-disk files are lowercase `ui.pak`, `uimage.pak`, `spr.pak`. | `TASK-19-01` |
| **CS-3** | `crates/jx2-text/src/font/mod.rs:107` | `data_dir.join("font.pak")` | Fails if on-disk file is `Font.pak`. | `TASK-19-01` |
| **CS-4** | `crates/jx2-ui/src/render/sprites.rs:79` | `data_dir.join(name)` | Skips `Ui.pak`/`UImage.pak`/`Spr.pak` if capitalized on disk. | `TASK-19-01` |
| **CS-5** | `crates/jx2-audio/src/config.rs:35` | `root.join("UserData").join("audio.ini")` | Creates duplicate `UserData/` alongside existing `userdata/` on write. | `TASK-19-01` |
| **CS-6** | `crates/jx2-screens/src/host.rs:1125` | `data_dir.join(name)` (`open_legacy_sprite_source`) | Skips differently-cased PAKs on disk. | `TASK-19-03` |
| **CS-7** | `crates/jx2-screens/src/main.rs:94,167,207,269,275,293` | CWD-relative `config.ini`/`UserData/shortcuts.ini` + exact-case `font.pak`/`shiina.pak`/`ui.pak`/`EopiVip.ini` | Breaks when launched outside install root or with different directory/file casing. | `TASK-19-02`, `TASK-19-03` |

- **Non-ASCII filename audit (Q4):** `settings/npcres/` contains 6 loose `.txt` files: 3 valid UTF-8 Chinese (`武器图形类型表.txt`, `无坐骑行为关联表.txt`, `有坐骑行为关联表.txt`) and 3 Latin-1 mojibake copies (`ÎäÆ÷Í¼ÐÎÀàÐÍ±í.txt`, etc.). `UserData/` contains ASCII-only directory names (`0R0S54a97146l6ed9265ed`, `a2398465930`, `Temp`). Production `crates/*/src/` has **zero** `.to_str().unwrap()` calls on paths (`jx2-vfs/src/vfs.rs:355` uses `if let Ok(name) = entry.file_name().into_string()`, safely skipping non-UTF-8 entries; `jx2-vfs/src/pak.rs:111` uses `to_string_lossy()` for display name only; `jx2-vfs/src/bin/pak_hash_audit.rs:54` uses `to_str()?` on CLI hex hash args only).

## 4. Runtime Network & Realm Defaults (Q11)

- `settings\connectings.ini` (`325` B, SHA-256 `a672dc6fdfeaef4a...`) defines `[Region_0] 0_Title=Shiina Eopi`, `0_Address=192.168.45.130`, and `[TopServers] 0_Title=<color=green>Localhost (Offline)`, `0_Server=0,0`.
- `config.ini` `[Server] GameServPort=32489` (`z_unpacked.exe` xref `0x0062a3be` reads `GameServPort` from `\Config.ini` and `settings\connectings.ini` at `0x00629b88..0x0062a463`).
- `git grep connectings.ini crates/` returns **0 hits**: FEAT-15 built `RealmEntry` + `ScreenHost::with_login` but `crates/jx2-screens/src/main.rs:168-176` only reads `BISHOP_ADDR` env (default `127.0.0.1:32489`).
- **Contract (`TASK-19-02` -> `TASK-19-03`):** Precedence for login realms:
  1. If `BISHOP_ADDR` env is set and valid `SocketAddr`, prepend/use it as primary realm (`"LOCAL REALM"` or `"ENV BISHOP"`).
  2. Parse `<install_root>/settings/connectings.ini` (via VFS or case-insensitive disk lookup) with port from `config.ini` `[Server] GameServPort` (default `32489`) to populate `Vec<RealmEntry>` (stripping `<color=...>` tags from display titles).
  3. If neither yields a valid realm, fall back to `127.0.0.1:<GameServPort>` (`"LOCAL REALM"`).

## Addendum (2026-12-06)

- **Single source of truth for package INI resolution:** `PACKAGE_INI_CANDIDATES` (`["EopiVip.ini", "EoPiVIP.ini", "package.ini"]`) and `resolve_package_ini` live once in `jx2-vfs` (`TASK-19-01`) and are reused by both `jx2-screens` (`InstallRoot`, `TASK-19-02`) and `jx2-xtask` (`verify-install`, `TASK-19-06`).
- **`settings/connectings.ini` parsing details:** `TASK-19-02` reads the loose disk file via `InstallRoot::connectings_ini_path()` using `std::fs::read` + `String::from_utf8_lossy` (safe against legacy non-UTF-8 bytes in titles) rather than adding an extra VFS mount, and tolerates sparse/mismatched `Count=` values (observed in `Client-2021-Offline-Original/settings/connectings.ini`, which declares `[Region_0] Count=2` while only defining `0_Title` and `0_Address`).

---

## Addendum (2026-12-16) — R-18B Shiina.dll DiskFirst Default (`0x100c3f3f`) & Package INI Precedence

See [`docs/evidence/vfs-precedence-config-persistence-ime-and-packaging.md`](vfs-precedence-config-persistence-ime-and-packaging.md) §2–§3 for full anchors.

- Legacy `Shiina.dll` `g_OpenFile` (`0x100c3e20` / `0x100c3f10`; lookup block `0x100c3f3f..0x100c3f77`) reads `.bss` `ds:0x101fbcdc` (`g_nFindFileMode`, default `0`) -> search order `[1 (Disk), 2 (Pak)]` (`DiskFirst`); `z_unpacked.exe` never calls `g_SetFindFileMode`. Rust `main.rs:494` (`load_world_bootstrap`) hardcodes `FindFileMode::PakFirst`, which overrides `VfsConfig::default()` (`DiskFirst`).
- Shipped package INIs list 16 numeric slots each (`EopiVip.ini`: `0=shiina.pak` .. `4=update_c2.pak` .. `15=UpdateP_c.pak`; `package.ini`: `0=thuong1.pak` .. `15=eopi.pak`). `host.rs:2215-2242` (`LEGACY_CLIENT_PAKS`, 9 PAKs) and `sprites.rs:64-73` (`PakSpriteSource::PAK_NAMES`, 8 PAKs in conflicting order) ignore both INIs; `TASK-01-05-01` + `TASK-01-05-03` wire package-INI PAK resolution.
- `vfs.rs:326-343` (`read_file_by_hash`/`contains_hash`) ignores loose disk files, and `vfs.rs:371-385` (`resolve_case_insensitive_child`) skips non-UTF-8 GBK directory entries on Unix (the 6 non-ASCII files in `settings/npcres/` noted in §3 are affected).

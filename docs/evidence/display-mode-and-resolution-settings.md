# Evidence: Display Mode, Fullscreen Lockout & Resolution Settings (`config.ini`, `0xa6e77a63`, `AppWindow`)

- **Artifacts:**
  - `D:\Games\Volam\Client-2021-Offline-Original\config.ini` (`[Client]` `FullScreen=1`, `Width=800`, `Height=600`)
  - `D:\Games\Volam\Client-2021-Offline-Original\data\shiina.pak` (`0xa6e77a63` `KUiOptions` / `系统菜单.ini`)
  - `D:\Games\Volam\Client-2021-Offline-Original\logs\jx2-client.log`
- **Date:** 2026-12-08
- **Confidence:** `observed` (live client `config.ini` + log + PAK INI extraction + Rust source inspection)
- **Reproduce:** Inspect `D:\Games\Volam\Client-2021-Offline-Original\config.ini`, `logs\jx2-client.log`, `shiina.pak:0xa6e77a63`, and `crates/jx2-app/src/{config.rs, window.rs}` + `crates/jx2-screens/src/{main.rs, options.rs, host.rs}`.
- **Used by:** [TASK-22-29A](../tasks/FEAT-22/Task-22-29A.md), [TASK-22-29B](../tasks/FEAT-22/Task-22-29B.md)

---

## 1. Live Client Startup State

- `D:\Games\Volam\Client-2021-Offline-Original\config.ini` (`[Client]`): `FullScreen=1`, `Width=800`, `Height=600`, `PaintFps=100`, `PrerenderGround=1`, `DynamicLight=1`, `CapPath=screenshot`, `Represent=3`.
- `jx2-client.log` on every launch: `Window 'Võ Lâm Truyền Kỳ 2 - Rust Client' initialized: 2560x1440 (Physical), scale_factor: 1.00`.

---

## 2. Broken Links in Windowing & Options Pipeline

1. **Startup & runtime windowing (`crates/jx2-app/src/{config.rs, window.rs}`, `crates/jx2-screens/src/main.rs`):**
   - `AppConfig::parse_ini_str` (`config.rs:156-162`) parses `FullScreen=1` as `WindowMode::ExclusiveFullscreen`.
   - `AppWindow::build_attributes` (`window.rs:23-48`) maps **both** `WindowMode::Borderless` and `WindowMode::ExclusiveFullscreen` to `Some(Fullscreen::Borderless(None))`, forcing native desktop resolution (`2560x1440`) and ignoring `Width`/`Height`.
   - `AppWindow::set_fullscreen` (`window.rs:107-118`) only toggles fullscreen; **`request_inner_size` is called 0 times across the entire workspace**, so changing resolution at runtime is impossible.
   - `AppWindow::build_attributes` uses `LogicalSize(config.width, config.height)` while `main.rs` (`129-131`) and `UiTree::select_resolution_variants` (`crates/jx2-ui/src/tree/mod.rs:631-636`) operate on `PhysicalSize`, causing HiDPI scaling mismatches.
   - Windows `winit 0.30.13` (`platform_impl/windows/window.rs:721,834-843`) dispatches `SetWindowPlacement` on `set_fullscreen(None)` restoring the startup saved rect, so exiting fullscreen + applying a new windowed resolution must request the inner size after fullscreen exit completes.
   - No pre-world exit from fullscreen: `F2` (`Open([[options]])`) only dispatches when `self.world.is_some()` (`host.rs:4791-4799`), there is no `Alt+Enter` toggle, and `main.rs` rejects CLI flags other than `--preview-ui`.
   - `DawnUiShell::resize` (`crates/jx2-ui/src/shell/mod.rs:418-433`) clamps root sizes to the new viewport but does not clamp non-`AutoAglin` root `x`/`y`, leaving windows off-screen when shrinking from 1440p to 800×600/1024×768.
2. **Options UI & `SettingsSink` (`0xa6e77a63`, `crates/jx2-screens/src/{options.rs, host.rs}`):**
   - `shiina.pak:0xa6e77a63` defines `[BtnWindowMode]`, `[BtnFullScreenMode]`, `[BtnResolution]` (`WndText`, static `$Text=Độ phân giải 1024x768`), `[BtnPopMenu]`, `[BtnDefaultMode]`, `[BtnOk]`, `[BtnCancel]`, and `[Resolutions]`: `Count=4`, `Name_0=800x600`, `Name_1=1024x768`, `Name_2=1280x960`, `Name_3=1920x1080` (whereas `config.rs:24-27` currently defines `1280x720` instead of `1280x960`).
   - `bind_legacy_options_widgets` (`options.rs:496-514`) explicitly disables `"BtnResolution"`, `"BtnPopMenu"`, and `"BtnDefaultMode"` with no script bindings.
   - `OptionsScreen` (`options.rs:257-372`) has no `draft_resolution: (u32, u32)` and never updates `BtnResolution` `$Text`.
   - `SettingsSink` / `LiveSettingsSink` (`options.rs:167-253`) only passes `(WindowMode, u8)` — never applying or saving `(width, height)` to `config.ini`.
3. **Already working:** `WindowEvent::Resized` in `main.rs:416-441` already resizes `GraphicsContext` (`wgpu::Surface`), `UiRenderer`, `WorldGpuRenderer`, `RolePreviewRenderer`, `InputPipeline`, `DawnUiShell`, and `WorldCamera`.

# TASK-22-29A: Implement runtime display mode & resolution switching (`AppWindow`, `PhysicalSize`, `Alt+Enter`/`--windowed`, `DawnUiShell::resize` clamp)

- **Status:** `[ ]` Planned
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — Resolution & Fullscreen Lockout, Layer A)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 2.0h — stop and re-plan before exceeding 3.0h
- **Depends on:** `TASK-22-22-01` (must be Completed)
- **Evidence:** [docs/evidence/display-mode-and-resolution-settings.md](../../evidence/display-mode-and-resolution-settings.md) — §§1–3 (`config.ini`, `AppWindow`, `DawnUiShell::resize`, Windows `winit 0.30.13` `set_fullscreen(None)` ordering)

## Goal
Allow the window to resize to any configured resolution at startup and runtime (`PhysicalSize` + `request_inner_size` + Windows post-fullscreen-exit resize ordering), add `Alt+Enter` fullscreen toggle and `--windowed` / `--resolution WxH` CLI overrides so users are never trapped in fullscreen, and clamp off-screen UI windows when shrinking the viewport.

## STOP — report back, do not improvise, if:
- Selecting `Fullscreen::Exclusive(video_mode)` on Windows fails or flickers unexpectedly on multi-monitor setups; if no monitor `video_mode` matches `(width, height)`, fall back cleanly to `Fullscreen::Borderless(None)` and log the fallback.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-app/src/{config.rs, window.rs}`, `crates/jx2-ui/src/shell/mod.rs` (`DawnUiShell::resize` `~line 409-441`), and `crates/jx2-screens/src/main.rs` (`ArchivePreview::from_args`, `init_window`, `window_event`).

## Steps
### Step 1 — `crates/jx2-app/src/{config.rs, window.rs}`, add legacy resolution presets & `AppWindow::apply_display_settings`
1. In `config.rs`: add `pub const RESOLUTION_1280X960: (u32, u32) = (1280, 960);` and `pub const LEGACY_RESOLUTIONS: [(u32, u32); 4] = [(800, 600), (1024, 768), (1280, 960), (1920, 1080)];` matching `0xa6e77a63[Resolutions]`.
2. In `window.rs`:
   - Switch `build_attributes` (`~line 24-25`) from `LogicalSize` to `PhysicalSize::new(config.width, config.height)` so HiDPI scaling never breaks exact legacy resolution variants.
   - Add `pub fn apply_display_settings(&mut self, mode: WindowMode, width: u32, height: u32)` (and track `pending_windowed_size: Option<(u32, u32)>` + `pub fn flush_pending_resize(&mut self)`):
     - Updates `self.config.mode = mode`, `self.config.width = width`, `self.config.height = height`.
     - For `WindowMode::Windowed`: if currently fullscreen, calls `self.inner.set_fullscreen(None)` and stores `pending_windowed_size = Some((width, height))` (plus calls `request_inner_size(PhysicalSize::new(width, height))`), and `flush_pending_resize` re-applies `request_inner_size` once fullscreen exit settles so Windows `SetWindowPlacement` does not clobber the requested size.
     - For `WindowMode::Borderless`: calls `self.inner.set_fullscreen(Some(Fullscreen::Borderless(None)))`.
     - For `WindowMode::ExclusiveFullscreen`: looks for a matching `VideoModeHandle` on `self.inner.current_monitor()` (`size() == PhysicalSize(width, height)`), using `Fullscreen::Exclusive(mode)` if found or falling back to `Fullscreen::Borderless(None)`.

Run: `cargo test -p jx2-app --lib --test config_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-ui/src/shell/mod.rs`, clamp non-`AutoAglin` window coordinates on viewport shrink
1. In `DawnUiShell::resize` (`~line 418-433`), after clamping root `width`/`height` to the new viewport, clamp non-`AutoAglin` root `x` into `0..=(viewport_w - width).max(0)` and `y` into `0..=(viewport_h - height).max(0)` so shrinking from `2560x1440` to `800x600`/`1024x768` never orphans dragged panels off-screen.
2. Add a unit test in `crates/jx2-ui/tests/shell_tests.rs` verifying a dragged window at `(2200, 1200)` in `2560x1440` is clamped fully inside `1024x768` after `DawnUiShell::resize((1024, 768))`.

Run: `cargo test -p jx2-ui --lib --test shell_tests`
Expect: all tests pass, 0 failed.

### Step 3 — `crates/jx2-screens/src/main.rs`, add `--windowed`/`--resolution` CLI flags, `Alt+Enter` toggle, and pending resize flush
1. Extend CLI parsing in `main.rs` (`~line 82-104`) to accept optional `--windowed` and `--resolution <W>x<H>` (e.g. `--resolution 1024x768`) overriding `AppConfig` on launch without breaking `--preview-ui`.
2. Handle `Alt+Enter` (`KeyboardInput` press with `ModifiersState::ALT` + `KeyCode::Enter`) in `main.rs` across ALL screens (ServerSelect, Login, RoleSelect, World) to toggle `Windowed <-> Borderless` via `apply_display_settings` (persisting to `config.ini` or keeping session toggle consistent).
3. Call `app_window.flush_pending_resize()` after `WindowEvent::Resized` / `AboutToWait` so Windows fullscreen-exit resizes reliably land on the exact requested `PhysicalSize`.

Run: `cargo check -p jx2-screens --bin jx2-client`
Expect: compiles cleanly with 0 warnings.

## Do NOT touch
- `KUiOptions` UI widgets (`BtnResolution`, `BtnPopMenu`, `BtnDefaultMode`) and `SettingsSink` signature (owned by `TASK-22-29B`)

## Done when
- [ ] `AppWindow::apply_display_settings` switches between `Windowed` (`PhysicalSize` via `request_inner_size`), `Borderless`, and `ExclusiveFullscreen`, with Windows post-fullscreen-exit resize recovery
- [ ] `Alt+Enter` toggles Windowed/Fullscreen on all screens (including Login/ServerSelect), and `--windowed` / `--resolution WxH` CLI flags work
- [ ] `DawnUiShell::resize` clamps dragged non-`AutoAglin` windows inside the shrunken viewport
- [ ] Scoped tests pass: `cargo test -p jx2-app --lib --test config_tests`; `cargo test -p jx2-ui --lib --test shell_tests`
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-app --lib --test config_tests -- -D warnings`; `cargo clippy -p jx2-ui --lib --test shell_tests -- -D warnings`; `cargo clippy -p jx2-screens --bin jx2-client -- -D warnings`; `cargo fmt -p jx2-app -p jx2-ui -p jx2-screens -- --check`
- [ ] No field/state is written but never read

## Log (one line per work session, maximum 5)

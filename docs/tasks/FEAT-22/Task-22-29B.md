# TASK-22-29B: Enable `KUiOptions` resolution selector (`BtnResolution`/`BtnPopMenu`/`[Resolutions]`), `BtnDefaultMode`, and `config.ini` resolution persistence

- **Status:** `[ ]` Planned
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Client Playtest Remediation — Resolution & Fullscreen Lockout, Layer B)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 2.0h — stop and re-plan before exceeding 3.0h
- **Depends on:** `TASK-22-29A` (must be Completed)
- **Evidence:** [docs/evidence/display-mode-and-resolution-settings.md](../../evidence/display-mode-and-resolution-settings.md) — §2.2 (`0xa6e77a63[Resolutions]`, `options.rs`, `host.rs`)

## Goal
Enable and wire `BtnResolution`, `BtnPopMenu`, and `BtnDefaultMode` in `KUiOptions` (`0xa6e77a63`) and synthetic Options UI, extend `SettingsSink` / `LiveSettingsSink` to apply and persist `(width, height)` alongside `WindowMode` to `config.ini`, and call `AppWindow::apply_display_settings` from `main.rs`.

## STOP — report back, do not improvise, if:
- Any test in `crates/jx2-screens/tests/pak_skin_atlas_tests.rs` (`~line 1357-1485`) asserts `"BtnResolution"`, `"BtnPopMenu"`, or `"BtnDefaultMode"` are disabled — update those assertions to verify they are enabled and bound!

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/options.rs` (`SettingsSink`, `LiveSettingsSink`, `OptionsScreen`, `bind_legacy_options_widgets`, `OPTIONS_INI`), `crates/jx2-screens/src/host.rs` (`handle_system_and_options_actions` `~line 8677-8804`), and `crates/jx2-screens/src/main.rs` (`~line 245-251`).

## Steps
### Step 1 — `crates/jx2-screens/src/options.rs`, extend `SettingsSink` / `LiveSettingsSink` & `OptionsScreen` with resolution state
1. On `SettingsSink`:
   - Add `fn resolution(&self) -> (u32, u32);`
   - Update `fn apply_and_save(&mut self, mode: WindowMode, resolution: (u32, u32), master_volume: u8) -> Result<(), String>;`
2. On `LiveSettingsSink<F>`:
   - Change `apply_window: F` bound to `FnMut(WindowMode, (u32, u32))`.
   - In `apply_and_save`: snapshot previous `(mode, width, height, volume)`, set `self.config.mode = mode`, `self.config.width = resolution.0`, `self.config.height = resolution.1`, persist `config.ini` + audio, roll back all fields on save failure, and invoke `(self.apply_window)(mode, resolution)` on success.
3. On `OptionsScreen`:
   - Add `draft_resolution: (u32, u32)` and `resolutions: Vec<(u32, u32)>` (parsed from `[Resolutions]` `Count` / `Name_0..` in `0xa6e77a63` via `parse_resolution_str`, falling back to `LEGACY_RESOLUTIONS`: `800x600`, `1024x768`, `1280x960`, `1920x1080`).
   - Initialize `draft_resolution = sink.resolution()` in `open_from`.
   - In `bind_legacy_options_widgets` (`~line 496-514`): instead of disabling `"BtnResolution"`, `"BtnPopMenu"`, and `"BtnDefaultMode"`, promote `"BtnResolution"` to clickable (`WndPureTextBtn` / `WndButton` with `INTERACTIVE`), bind `"BtnResolution"` & `"BtnPopMenu"` to `"OptResNext()"` (cycling through `resolutions` — or selecting from popup), and bind `"BtnDefaultMode"` to `"OptDefault()"` (resetting draft to `WindowMode::Windowed`, `(1024, 768)`, volume `100`).
   - In `sync_widgets`: update `"BtnResolution"` `$Text` to `format!("Độ phân giải {}x{}", w, h)` (and update synthetic `OPTIONS_INI` resolution label/button).

Run: `cargo test -p jx2-screens --lib --test options_model_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-screens/src/{host.rs, main.rs}`, wire `OptResNext()` / `OptDefault()` and `apply_display_settings`
1. In `host.rs` (`handle_system_and_options_actions` `~line 8677-8804`): handle `"OptResNext()"` (cycle `draft_resolution` through `resolutions` + `sync_widgets`) and `"OptDefault()"` (reset draft mode/resolution/volume + `sync_widgets`), and pass `self.options.draft_resolution` into `sink.apply_and_save` on `"OptApply()"`.
2. In `main.rs` (`~line 245-251`): pass `move |mode, (w, h)| win_ref.borrow_mut().apply_display_settings(mode, w, h)` to `LiveSettingsSink::new`.
3. Update `crates/jx2-screens/tests/options_model_tests.rs` and `crates/jx2-screens/tests/pak_skin_atlas_tests.rs` (`~line 1357-1485`) to verify:
   - `"BtnResolution"`, `"BtnPopMenu"`, and `"BtnDefaultMode"` are enabled and interactive in legacy `0xa6e77a63`.
   - Clicking `BtnResolution` / `BtnPopMenu` cycles `800x600 -> 1024x768 -> 1280x960 -> 1920x1080` and updates `BtnResolution` `$Text`.
   - Clicking `BtnOk` persists `FullScreen`, `Width`, `Height` to `config.ini` and invokes `apply_window(mode, (w, h))`; clicking `BtnCancel` discards draft changes; save failure rolls back `config.width`/`height`.

Run: `cargo test -p jx2-screens --test options_model_tests --test pak_skin_atlas_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `AppWindow::apply_display_settings` and `DawnUiShell::resize` (completed in `TASK-22-29A`)

## Done when
- [ ] `KUiOptions` enables `BtnResolution`, `BtnPopMenu`, and `BtnDefaultMode`, renders live `draft_resolution` in `BtnResolution`, and applies/persists `(WindowMode, (width, height))` to `config.ini`
- [ ] `main.rs` invokes `AppWindow::apply_display_settings(mode, w, h)` on Options Apply
- [ ] Scoped tests pass: `cargo test -p jx2-screens --lib --test options_model_tests --test pak_skin_atlas_tests`
- [ ] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --bin jx2-client --test options_model_tests --test pak_skin_atlas_tests -- -D warnings`; `cargo fmt -p jx2-screens -- --check`
- [ ] No field/state is written but never read

## Log (one line per work session, maximum 5)

# TASK-22-17A: Load and open `KUiSystemStatus` (`0x3c92c2b5`) and `KUiGatherProgress` (`0xcef6b2cb`)

- **Status:** `[x]` Completed
- **Severity:** `MEDIUM`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 4 `T4-06`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1h — stop and re-plan before exceeding 2h
- **Depends on:** `TASK-22-16` (must be Completed)
- **Evidence:** [docs/evidence/minimap-radar-and-world-hud-assembly.md](../../evidence/minimap-radar-and-world-hud-assembly.md) — §3 and Addendum §4 (`0x3c92c2b5` top-right `660,2`; `0xcef6b2cb` `[ProgressBar]`)

## Goal
Create `crates/jx2-screens/src/host/world_huds.rs` to load and open top-right `KUiSystemStatus` (`0x3c92c2b5`, binding `txtGameTitle`) and `KUiGatherProgress` (`0xcef6b2cb`, kept hidden until a gather/cast timer is wired, with a unit-tested progress bar overlay helper).

## STOP — report back, do not improvise, if:
- Either `0x3c92c2b5` or `0xcef6b2cb` fails to parse from `ui.pak` / `update_c.pak`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/host.rs` (`ensure_persistent_hud_open`, `bind_legacy_screen_widgets`, `draw_list`).

## Steps
### Step 1 — `crates/jx2-screens/src/host/world_huds.rs` & `host.rs`, wire `KUiSystemStatus` & `KUiGatherProgress`
Create `crates/jx2-screens/src/host/world_huds.rs`:
1. Constants:
   - `pub const LEGACY_SYSTEM_STATUS_HASH: u32 = 0x3c92_c2b5;`
   - `pub const LEGACY_GATHER_PROGRESS_HASH: u32 = 0xcef6_b2cb;`
2. `KUiSystemStatus` (`0x3c92c2b5`, top-right `Left=660, Top=2`, `AutoAglin=1`):
   - Open on world entry in `ensure_persistent_hud_open`.
   - In `sync_system_status_hud(screen, realm_name: Option<&str>)`: set `txtGameTitle` `$Text` to `realm_name.unwrap_or("VLTK2")`.
3. `KUiGatherProgress` (`0xcef6b2cb`, `[Main]` + `[Main_01..03]` `AutoAglin=1`):
   - Load and keep root widget `WidgetFlags::HIDDEN` by default (`// TODO(FEAT-22-17A): show when GameSession exposes gather/cast progress timer`).
   - Implement `pub fn draw_gather_progress_overlay(screen: &OpenScreen, progress_0_to_1: f32, label: &str, part: &mut DrawList)` rendering the right-to-left `ShadowColor` mask on `[ProgressBar]` and `label` on `[TxtDiscrib]`.

### Step 2 — `crates/jx2-screens/tests/world_huds_tests.rs`, add tests
Create `crates/jx2-screens/tests/world_huds_tests.rs` verifying:
- `0x3c92c2b5` opens on world entry at top-right (`Left >= 660`) and displays active realm name (or `"VLTK2"`).
- `0xcef6b2cb` is hidden by default when no gather timer is active, and `draw_gather_progress_overlay` emits the expected mask quad at `0.5` progress.

Run: `cargo test -p jx2-screens --test world_huds_tests --test pak_skin_atlas_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `KUiInteractiveBar` (`0xf9a4d907`) (owned by `TASK-22-17B`)
- `ScreenLayer::Hud` (owned by `TASK-22-19`)

## Done when
- [x] `KUiSystemStatus` (`0x3c92c2b5`) opens top-right with `txtGameTitle` bound and `KUiGatherProgress` (`0xcef6b2cb`) stays hidden with tested overlay helper
- [x] `world_huds_tests` passes (production caller: `ScreenHost::ensure_persistent_hud_open` & `tick`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test world_huds_tests --test pak_skin_atlas_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test world_huds_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-08: Completed and approved (loaded and opened KUiSystemStatus 0x3c92c2b5 with txtGameTitle bound and KUiGatherProgress 0xcef6b2cb hidden-by-default with draw_gather_progress_overlay; 47 scoped tests + clippy + fmt green).

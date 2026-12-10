# TASK-22-43B: Wire `NpcDoing::Ride` (`0x19`) mount channel timer and `KUiGatherProgress` (`0xcef6b2cb`) progress bar

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, `U-4-1` resolution + `TODO(FEAT-22-17A)` in `world_huds.rs`)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** TASK-22-42B (must be Completed), TASK-22-43 (must be Completed)
- **Evidence:** [docs/evidence/mount-sync-skillbar-and-cast-gates.md](../../evidence/mount-sync-skillbar-and-cast-gates.md) — Addendum (2026-12-09) §1

## Goal
Implement the `NpcDoing::Ride` (`0x19`) mount channel timer (`1` tick in city/dismount, `90` ticks default on field) in `GameSession` and wire the orphaned `draw_gather_progress_overlay` in `ScreenHost` to display `KUiGatherProgress` (`0xcef6b2cb`) with `"Thú cưỡi({pct}%)"`.

## STOP — report back, do not improvise, if:
- Any test in `jx2-world` explicitly matches `NpcDoing::Special4` by name (add a `pub const RIDE: Self = Self::Special4;` alias or rename cleanly after checking `git grep -n "Special4"`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "draw_gather_progress_overlay\|Special4" -- crates/` confirms `draw_gather_progress_overlay` has zero callers outside tests/def.

## Steps
### Step 1 — `crates/jx2-world/src/fsm.rs` & `crates/jx2-app/src/game_session.rs`, symbols `NpcDoing`, `GameSession::toggle_mount`, `GameSession::gather_progress` *(new)*
- Alias `pub const RIDE: Self = Self::Special4;` (or rename if clean across `crates/`) for state `25` (`0x19`, `0x004a4cf5`).
- In `GameSession`: store `mount_channel: Option<(u32, u32)>` (`cur_ticks`, `max_ticks`):
  - When `toggle_mount` emits `IMMED_CMD_MOUNT` / `IMMED_CMD_DISMOUNT`, start `mount_channel` with `cur_ticks = 0` and `max_ticks = 1` (dismount or `entity_flags & 0x8 != 0` city/peace) or `90` (`9000 / (100 + 0)` ticks on field mount, `0x004a4c5a..0x004a4cc8`).
  - Advance `cur_ticks += 1` per simulation tick (`step_tick`), clearing `mount_channel` when `cur_ticks >= max_ticks`, on movement/attack/death/disconnect, or when `S2C 0x34` tag `0x1e` flips riding state.
  - Add `pub fn gather_progress(&self) -> Option<(f32, String)>` returning `Some((cur as f32 / max as f32, format!("Thú cưỡi({}%)", (cur * 100) / max)))` (`0x004ab9fd..0x004aba5b`).

### Step 2 — `crates/jx2-screens/src/host/world_huds.rs` & `crates/jx2-screens/src/host.rs`, symbols `bind_legacy_gather_progress_widgets`, `draw_gather_progress_overlay`, `draw_ui`
- Remove `TODO(FEAT-22-17A)` in `bind_legacy_gather_progress_widgets` (keep initially hidden on open until active).
- In `ScreenHost::tick` / `draw_ui`: toggle `LEGACY_GATHER_PROGRESS_HASH` root `WidgetFlags::HIDDEN` from `world.session.gather_progress().is_none()`, and call `world_huds::draw_gather_progress_overlay(screen, pct, &label, part)` when visible (`0x0067c510`).

### Step 3 — `crates/jx2-world/tests/world_mode_sync_tests.rs` & `crates/jx2-screens/tests/world_overlays_seam_tests.rs` (596 lines)
Add tests verifying: `toggle_mount` in field starts a 90-tick `"Thú cưỡi(0%)"` -> `"Thú cưỡi(100%)"` progress bar, movement/S2C `0x34 tag 0x1e` clears it, and `ScreenHost` hides/shows `KUiGatherProgress` (`0xcef6b2cb`) and emits `"Thú cưỡi(...)"` text + `ProgressBar` mask quad.

Run: `cargo test -p jx2-world --test world_mode_sync_tests && cargo test -p jx2-app --test combat_session_tests && cargo test -p jx2-screens --test world_overlays_seam_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-combat/` (owned by TASK-22-44A/44B).

## Done when
- [x] `GameSession::toggle_mount` drives a 90-tick field / 1-tick city/dismount channel cancelled by move/attack/death/`S2C 0x34 tag 0x1e`.
- [x] `draw_gather_progress_overlay` is wired in `host.rs` showing `"Thú cưỡi({pct}%)"` on `KUiGatherProgress` (`0xcef6b2cb`) and `TODO(FEAT-22-17A)` is removed.
- [x] Scoped tests pass: `cargo test -p jx2-world --lib --test world_mode_sync_tests`, `cargo test -p jx2-app --lib --test combat_session_tests`, and `cargo test -p jx2-screens --lib --test world_overlays_seam_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world -p jx2-app -p jx2-screens --lib --test world_mode_sync_tests --test world_overlays_seam_tests -- -D warnings` and `cargo fmt -p jx2-world -p jx2-app -p jx2-screens -- --check`.

## Log
- 2026-12-10: Completed (`NpcDoing::RIDE` alias, `GameSession` 90/1-tick `MountChannel` + `gather_progress`, `ScreenHost` `KUiGatherProgress` wiring, and scoped tests/clippy/fmt).

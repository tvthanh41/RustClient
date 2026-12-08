# TASK-22-15B: Bind `RenderFrame::local_statuses` buff/debuff icons and timers on `KUiRoleStatus`

- **Status:** `[x]` Completed
- **Severity:** `HIGH`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 4 `T4-04`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Depends on:** `TASK-22-15A` (must be Completed)
- **Evidence:** [docs/evidence/minimap-radar-and-world-hud-assembly.md](../../evidence/minimap-radar-and-world-hud-assembly.md) — Addendum §3 (`z_unpacked.exe VA 0x0067de80..0x0067e2b5` `status_id -> StatusPic` & time format)

## Goal
Render up to 20 active local player buff/debuff icons and remaining-time labels on `KUiRoleStatus` (`0x96211aae`) from `RenderFrame::local_statuses` using the verified `z_unpacked.exe` `StatusPic{id}` / `CustomStatePic` mapping and timer formatting.

## STOP — report back, do not improvise, if:
- `LocalStatusDescriptor` (`crates/jx2-world/src/render_bridge.rs:147-152`) lacks `status_id` or `remaining_seconds`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/host/role_status_hud.rs` and `crates/jx2-world/src/render_bridge.rs:147-152`.

## Steps
### Step 1 — `crates/jx2-screens/src/host/role_status_hud.rs`, add status icon & timer overlay rendering
1. Add `pub fn format_status_remaining_time(sec: i32) -> String` matching `z_unpacked.exe VA 0x0067dfd6..0x0067e0ab`:
   - `sec < 0` -> `"N/A"`
   - `sec / 3600 > 0` -> `format!(" {}h", sec / 3600)`
   - `(sec % 3600) / 60 > 10` -> `format!(" {}m", (sec % 3600) / 60)`
   - else -> `format!("{}:{:02}", (sec % 3600) / 60, sec % 60)`
2. Extract `StatusPicOffset` (`X=290, Y=-48` fallback), `StatusPic0..19` base slot positions `(Left, Top, Width, Height)`, `StatusPic0..153` sprite paths, and `[CustomStatePic]` `Image_0..7` sprite paths from `0x96211aae` widgets.
3. In `draw_legacy_role_status_overlay`: iterate `session.render_frame().local_statuses.iter().take(20).enumerate()`:
   - Resolve sprite path: `status_id <= 153` -> `StatusPic{status_id}` `Image` prop; `154..=163` -> `[CustomStatePic]` `Image_{status_id - 154}` (fallback `Image_0` if index >= count); ignore out-of-range `status_id` safely.
   - Compute icon rect at `root_origin + slot_pos[k] + StatusPicOffset` (`20x20`).
   - Emit icon quad (guarded by `sprite_exists` so missing PAK sprites never fail `pak_skin_atlas_tests`) and emit `format_status_remaining_time(st.remaining_seconds)` centered below at `(icon.x - 1, icon.y + icon.h + 8)` (`font: 12`, color `[255, 255, 255]`, border `Some([9, 9, 9])`).

### Step 2 — `crates/jx2-screens/tests/role_status_hud_tests.rs`, add buff icon & timer tests
Add tests verifying:
- `format_status_remaining_time`: `-1 -> "N/A"`, `7200 -> " 2h"`, `900 -> " 15m"`, `195 -> "3:15"`, `5 -> "0:05"`.
- Active `local_statuses` (`status_id = 0` and `status_id = 154`) emit icon quads at `slot_pos[0/1] + StatusPicOffset` and timer text below each icon; empty `local_statuses` emits 0 buff quads.

Run: `cargo test -p jx2-screens --test role_status_hud_tests --test pak_skin_atlas_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `KUiSkillBar` (`0xbf32c1af`) (owned by `TASK-22-16`)
- `ScreenLayer::Hud` (owned by `TASK-22-19`)

## Done when
- [x] Active `local_statuses` render up to 20 icons (`0..=153` -> `StatusPic{id}`, `154..=163` -> `CustomStatePic`) and `z_unpacked.exe`-exact timer strings at `slot_pos + StatusPicOffset`
- [x] Buff icon & timer tests pass in `role_status_hud_tests` (production caller: `ScreenHost::draw_list` -> `draw_legacy_role_status_overlay`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test role_status_hud_tests --test pak_skin_atlas_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test role_status_hud_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-08: Completed and approved (bound RenderFrame::local_statuses up to 20 buff/debuff icons and z_unpacked.exe-exact timers on KUiRoleStatus; 48 scoped tests + clippy + fmt green).

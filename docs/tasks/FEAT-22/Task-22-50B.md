# TASK-22-50B: Bind all 13 live F3 Tab 1 fields, `TitleList` selection (`C2S 0x26/0x0d`), and `EditNickName` commit (`C2S 0x46`)

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, `U-F3T-1` UI completion: full F3 Tab 1 live parity)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** TASK-22-50A (must be Completed)
- **Evidence:** [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — Addendum 5 (2026-12-09) §1

## Goal
Expose all 13 synced fields through `GameSession::local_player_base_info()`, bind them onto F3 Tab 1 (`0xc75537f6`), and wire `TitleList` selection (`C2S 0x26 sub=0x0d`) and `EditNickName` commit (`C2S 0x46`).

## STOP — report back, do not improvise, if:
- `TitleList` popup list widget overlap or `WndEdit` input focus inside `TabPage_1` conflicts with `DawnUiShell` F3 focus/Esc handling.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `TASK-22-50A` symbols (`reputation`, `charm`, `reborn`, `title.txt` table, `C2sSetMoodPhrase`, `C2sNotify::select_title`) exist.

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, symbols `LocalPlayerBaseInfo`, `local_player_base_info`, `select_player_title`, `set_player_nickname`
- Extend `LocalPlayerBaseInfo` with: `school_points` (`task 0x150`), `cultural` (`0..4` -> `0x009a13a8` string), `reborn` (`0..=10`), `realm_stars` (`task 0xdb6`), `military_rank` (`abs(task 0x2c0 as i8)` -> `0x009a8da8` string), `merit` (`task 0x2bd.abs()`), `true_qi` (`task(0xb76) + task(0xb83..=0xb86)`), `school_prestige` (`task 0xe13`), `charm`, `reputation`, `nickname`, `titles: Vec<(u32, String)>` (including `"<Hiển thị biệt hiệu>"` `0x00ff_ffff`), `active_title_id: u32`.
- Add `select_player_title(&mut self, packed_id: u32)` emitting `C2S 0x26 sub=0x0d` (`(0xff, 0xffff)` for `0x00ff_ffff`) and `set_player_nickname(&mut self, text: &str)` emitting `C2S 0x46` (`SetMoodPhrase`).

### Step 2 — `crates/jx2-ui/src/item_screen.rs` & `crates/jx2-screens/src/host.rs`, symbols `bind_legacy_f3_widgets`, `draw_f3_overlay`, `set_f3_tab`
- Bind all 13 `TabPage_1` fields (`Id`, `Level`, `Cultural`, `Reputation` `"{n} Sao"`, `FactionContri`, `WinCount`, `LoseCount`, `State`, `PKValue`, `FactionPrestige`, `txtCharm`, `Tong`, `TongTitle`, `Name`, `Faction`).
- Enable `TabPage_1_EditNickName` as `WndEdit` (`0x007872e0` refresh on Tab 1 open; Enter or leaving Tab 1 commits `set_player_nickname`) and `TabPage_1_TitleList` dropdown click -> `select_player_title` (`0x00787521`).

### Step 3 — `crates/jx2-screens/tests/f3_secondary_tabs_tests.rs` (401+ lines)
Feed `S2C 0x50` tasks (`0x150`, `0x602`, `0xdb6`, `0x2c0`, `0x2bd`, `0xb76`, `0xb83..=0xb86`, `0xe13`), `S2C 0x87`, `S2C 0xa4`, `S2C 0x34` `0x1c`/`0x1d`, and `S2C 0x32/0x0f`; verify all 13 Tab 1 fields render exact Vietnamese strings/values and editing nickname / picking a title emits `C2S 0x46` and `C2S 0x26 sub=0x0d`.

Run: `cargo test -p jx2-app --lib && cargo test -p jx2-ui --lib && cargo test -p jx2-screens --test f3_secondary_tabs_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- F3 Tabs 2..4 protocols & bindings (owned by TASK-22-51A..51C).

## Done when
- [x] All 13 Tab 1 fields display live synced values from `GameSession::local_player_base_info()`.
- [x] `TitleList` emits `C2S 0x26/0x0d` and `EditNickName` emits `C2S 0x46`.
- [x] Scoped tests pass: `cargo test -p jx2-app --lib`, `cargo test -p jx2-ui --lib`, and `cargo test -p jx2-screens --lib --test f3_secondary_tabs_tests --test f3_character_sheet_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app -p jx2-ui -p jx2-screens --lib --test f3_secondary_tabs_tests -- -D warnings` and `cargo fmt -p jx2-app -p jx2-ui -p jx2-screens -- --check`.

## Log
- 2026-12-10: Completed via auto-task-runner (`exec-12` `gemini-4-hydrogen-medium`, escalated `fix-12-1` `gemini-4-hydrogen-high`, `review-12-2` `gemini-4-neon-high` APPROVED).

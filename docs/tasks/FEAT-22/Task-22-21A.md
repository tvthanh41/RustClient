# TASK-22-21A: Gate legacy Chat `[GUILD]` chip and relocate `[TabButtons]` inside Chat root above `channel_tab_rects`

- **Status:** `[x]` Completed
- **Severity:** `MEDIUM`
- **Complexity:** `[Complexity: Medium]`
- **Origin:** Planned (FEAT-22, Live Audit Track 5 `T5-06`, `T5-07`)
- **Branch:** `feat/FEAT-22-live-client-playability-remediation`
- **Estimate:** 1h — stop and re-plan before exceeding 2h
- **Depends on:** `TASK-22-20A` (must be Completed — sequences shared edits to `pak_skin_atlas_tests.rs`)
- **Evidence:** [docs/evidence/f3-attribute-pad-and-hud-zorder.md](../../evidence/f3-attribute-pad-and-hud-zorder.md) — §5 (Chat `[GUILD]` chip & `[TabButtons]` `StartX=15, StartY=120, XOffset=55`)

## Goal
Hide the synthetic `[GUILD]` chip on `LEGACY_CHAT_PANEL_HASH` (where `BtnBangPai` already toggles Guild), relocate legacy `filter_tab_rects` to `(root.x + 15 + idx * 55, root.y + 120, 52, 19)` cleanly above existing `channel_tab_rects` (`root.y + 150`), and update `pak_skin_atlas_tests.rs:4534-4557`.

## STOP — report back, do not improvise, if:
- Relocated `filter_tab_rects` (`y + 120..139`) overlaps `channel_tab_rects` (`y + 150..169`) or `ChatRoom_List` (`y + 0..120`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Inspect `crates/jx2-screens/src/host/chat.rs` (`channel_tab_rects` `~415-475`, `filter_tab_rects` `~518-544, 831-847`, `guild_toggle_chip_rect` `~1040-1058`, `BtnBangPai` `~200`), `crates/jx2-screens/src/host.rs` (`hit_filter_tab` `~2249`), and `crates/jx2-screens/tests/pak_skin_atlas_tests.rs:4534-4557`.

## Steps
### Step 1 — `crates/jx2-screens/src/host/chat.rs`, gate `[GUILD]` chip & relocate legacy `filter_tab_rects`
1. In `guild_toggle_chip_rect` (`~lines 1040-1058`): return `None` when `is_legacy` (`LEGACY_CHAT_PANEL_HASH` already binds `BtnBangPai` -> `SCRIPT_CHAT_TOGGLE_GUILD`), preserving the `[GUILD]` chip on synthetic `CHAT_PANEL_HASH` for `guild_screen_tests` & `screen_layout_geometry_tests`.
2. In `filter_tab_rects` (`~lines 518-544`): when `is_legacy`, compute each tab rect at `(root.x + 15 + idx * 55, root.y + 120, 52, 19)` clipped to `root` (and render using `LEGACY_TAB_BUTTON_SPR_HASH` in `~lines 831-847`), explicitly preserving `channel_tab_rects` at `root.y + 150` (`chat.rs:417`) so the two rows never collide. Ensure `hit_filter_tab` (`host.rs:2249`) uses the same `filter_tab_rects` geometry.

### Step 2 — Update `pak_skin_atlas_tests.rs:4534-4557` & create `crates/jx2-screens/tests/chat_legacy_layout_tests.rs`
1. In `crates/jx2-screens/tests/pak_skin_atlas_tests.rs:4534-4557` (do NOT append new tests there): click `BtnBangPai` instead of searching for `"[GUILD]"` on `LEGACY_CHAT_PANEL_HASH`.
2. Create `crates/jx2-screens/tests/chat_legacy_layout_tests.rs` verifying:
   - `LEGACY_CHAT_PANEL_HASH` emits 0 `"[GUILD]"` chip texts while synthetic `CHAT_PANEL_HASH` still emits `"[GUILD]"`.
   - Legacy `filter_tab_rects` sit at `y = root.y + 120..139` (strictly inside `root` and strictly above `channel_tab_rects` at `root.y + 150`), and clicking a relocated filter tab switches the active filter.

Run: `cargo test -p jx2-screens --test chat_legacy_layout_tests --test chat_commands_links_news_tests --test guild_screen_tests --test screen_layout_geometry_tests --test pak_skin_atlas_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- Quickbar item icons in `host/skill_screen.rs` (owned by `TASK-22-21B`)
- `channel_tab_rects` at `root.y + 150` (preserve intact)

## Done when
- [x] Legacy Chat hides `[GUILD]` chip, places `filter_tab_rects` at `(root.x + 15 + idx * 55, root.y + 120, 52, 19)` above `channel_tab_rects`, and synthetic Chat `[GUILD]` tests remain green
- [x] `chat_legacy_layout_tests` passes (production caller: `ScreenHost::draw_list` & `hit_filter_tab` -> `filter_tab_rects` / `guild_toggle_chip_rect`)
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test chat_legacy_layout_tests --test chat_commands_links_news_tests --test guild_screen_tests --test screen_layout_geometry_tests --test pak_skin_atlas_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test chat_legacy_layout_tests --test guild_screen_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-08: Gated legacy Chat `[GUILD]` chip, relocated legacy `filter_tab_rects` (`y+120..139`) and `status_banner` (`y+100..116`), added `chat_legacy_layout_tests.rs`, updated `pak_skin_atlas_tests.rs`; scoped tests, clippy, fmt, and Neon-High review approved.

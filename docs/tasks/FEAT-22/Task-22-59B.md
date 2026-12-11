# TASK-22-59B: Render socketed yếu quyết, ObjSkill, ListArticle, scrolling, tooltips, and book_level_up progress on F5 Mật tịch / Phó Mật tịch

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, F5 `Mật tịch` socketed `yếu quyết` UI rendering)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-22-59A (must be Completed)
- **Evidence:** [docs/evidence/f5-book-appendices-and-subbook.md](../../evidence/f5-book-appendices-and-subbook.md) — §3–§4

## Goal
Render socketed `yếu quyết` icons (`ImgKey_0..2`) and rich-text descriptions (`TxtDescrib_0..2`), book `ObjSkill` icon/level/click/tooltip, `BtnUp`/`BtnDown`/wheel scrolling for 4th appendix, `TxtDescrib` hover tooltips, Tab 3 `ListArticle`, and `book_level_up` progress on F5 Tabs 2 and 3.

## STOP — report back, do not improvise, if:
- `TabPage_{2,3}_ImgKey_{0..2}`, `TabPage_{2,3}_TxtDescrib_{0..2}`, `TabPage_{2,3}_ObjSkill`, or `TabPage_3_ListArticle` are stripped or renamed by `bind_legacy_f5_widgets`.
- Existing assertions in `crates/jx2-screens/tests/skill_screen_tests.rs` hardcode `"Mức luyện: Cấp 5"` and need updating to match legacy `"Mức luyện: {cur}/{next}"`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TASK-22-59A` (`GameSession::equipped_book_view`) is Completed.

## Steps
### Step 1 — `crates/jx2-screens/src/host/skill_screen.rs` & `crates/jx2-screens/src/host.rs`, symbols `SkillUiState`, `bind_legacy_f5_widgets`, `handle_legacy_f5_click`, `resolve_hovered_skill`
1. Add `book_scroll_offset: [usize; 2]` (Tabs 2 & 3) to `SkillUiState`; bind `TabPage_{2,3}_BtnUp` / `TabPage_{2,3}_BtnDown` scripts and mouse-wheel scrolling over the appendix/article region (`0..=max_scroll`).
2. Wire `TabPage_{2,3}_ObjSkill` left-click (`0x0078560e`) to open `KUiSelectSkillLevel` (`0xbf2403f6`) when the book's skill is learned and active (`skill_type != 3`), and include `TabPage_{2,3}_ObjSkill` in `resolve_hovered_skill`.

### Step 2 — `crates/jx2-screens/src/host/skill_screen.rs`, symbols `draw_legacy_f5_book_tab`, `draw_f5_overlay`
1. Call `session.equipped_book_view(slot_idx)`.
2. **Appendix mode** (Tab 2 always, Tab 3 when `sub_book_article` is `None`/empty): keep `ImgKeyBack_0..2` visible and `ListArticle` hidden; for visible slots `i = 0..3`, draw `appendices[scroll + i]` `.spr` icon at `TabPage_{tab}_ImgKey_{i}` and rich-text formatted description at `TabPage_{tab}_TxtDescrib_{i}` (multi-line wrapped & clipped).
3. **Sub-Book Article mode** (Tab 3 when `sub_book_article` is non-empty, `0x007859f0`): hide `ImgKeyBack_0..2`, `ImgKey_0..2`, and `TxtDescrib_0..2`; render `'$'`-split lines into `TabPage_3_ListArticle` at `scroll_offset`.
4. Draw `TabPage_{tab}_ObjSkill` (book skill `.spr` icon + effective level badge when `book_skill_id > 0`).
5. Format `TxtProgress` as `Mức luyện: {practice}/{next}` and `Progress` ratio as `practice / next` when `next > 0` (`book_level_up.txt`, fallback to `book_level / 100` when `next == 0` and level `>= 100`).
6. When pointer hovers a populated `TabPage_{tab}_TxtDescrib_{i}`, draw a `KMouseOver`-style unclipped rich-text tooltip (`0x00784b10`).

### Step 3 — `crates/jx2-screens/tests/f5_book_appendix_tests.rs` *(new)* & `crates/jx2-screens/tests/skill_screen_tests.rs`
Test: 0, 1, 3, and 4 socketed `yếu quyết` on Tab 2 (`ImgKey_0..2` icons, `TxtDescrib_0..2` text, `BtnDown` scrolling to reveal the 4th, `BtnUp` back); Tab 3 article mode (`ListArticle` shown, `ImgKeyBack_0..2` hidden) vs appendix mode; `ObjSkill` icon/hover/`0xbf2403f6` click; `TxtDescrib` hover tooltip; and `book_level_up` progress ratio. Update `skill_screen_tests.rs` `TxtProgress` assertion if it checked the old `"Cấp 5"` string.

Run: `cargo test -p jx2-screens --test f5_book_appendix_tests --test skill_screen_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-world/**`, `crates/jx2-screens/src/world_renderer.rs`, `host.rs` map-change MPS/camera logic (`TASK-22-60B`).

## Done when
- [x] F5 Tab 2 (`Mật tịch`) and Tab 3 (`Phó Mật tịch`) render socketed `yếu quyết` icons + formatted descriptions, `ObjSkill`, scrolling, `TxtDescrib` tooltips, Tab 3 `ListArticle`, and `book_level_up` progress.
- [x] `f5_book_appendix_tests` passes (production caller: `draw_f5_overlay -> draw_legacy_f5_book_tab -> GameSession::equipped_book_view`).
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test f5_book_appendix_tests --test skill_screen_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test f5_book_appendix_tests --test skill_screen_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`.
- [x] Sweep: `ImgKey_` / `TxtDescrib_` in `crates/jx2-screens/src/host/skill_screen.rs` are actively drawn by `draw_legacy_f5_book_tab`.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: Completed and reviewed (1 fix iteration); scoped tests, clippy, and fmt passed.

# TASK-22-45B: Wire `KUiSkillBar` L/R slot clicks and implement `KUiSkillTree` (`0x49ed0636`) selector popup

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Issue #5: cannot click bottom-left L/R skill slots to pick a skill)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-22-45A (must be Completed)
- **Evidence:** [docs/evidence/mount-sync-skillbar-and-cast-gates.md](../../evidence/mount-sync-skillbar-and-cast-gates.md) — §2

## Goal
Make `ImediaLeftSkill` and `ImediaRightSkill` on `KUiSkillBar` (`0xbf32c1af`) clickable, load `\ui\第三版\技能选择树.ini` (`0x49ed0636`), and implement the 6-per-row `KUiSkillTree` popup filtered to Left-usable or Right-usable skills.

## STOP — report back, do not improvise, if:
- `0x49ed0636` INI keys (`LeftBtnPos`, `RightBtnPos`, `BtnSize`) are absent in any loaded PAK archive.
- Clicking `ImediaLeftSkill`/`ImediaRightSkill` is intercepted by an overlapping HUD root (`KUiPlayerBar` / `Chat`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `TASK-22-45A` symbols (`select_left_skill`, `select_right_skill`, `left_skill_candidates`, `right_skill_candidates`, `OpenTarget::{LeftSkill, RightSkill}`) exist.

## Steps
### Step 1 — `crates/jx2-screens/src/host/skill_screen.rs`, symbols `bind_legacy_skill_bar_widgets`, `SkillBarSelectorState` *(new)*
- Define `pub const LEGACY_SKILL_TREE_POPUP_HASH: u32 = 0x49ed_0636;`, `SCRIPT_SKILLBAR_LEFT = "Open([[leftskill]])"`, `SCRIPT_SKILLBAR_RIGHT = "Open([[rightskill]])"`.
- In `bind_legacy_skill_bar_widgets`: set `ImediaLeftSkill` and `ImediaRightSkill` to `WndClass::WndButton` (or `WndObjectBox` with `WidgetFlags::INTERACTIVE`, `WidgetFlags::DUMMY` removed) and attach `SCRIPT_SKILLBAR_LEFT` / `SCRIPT_SKILLBAR_RIGHT` (`0x0067b8f0..0x0067b944`).
- Add `SkillBarSelectorMode { Left, Right }` + `SkillBarSelectorState` holding parsed `0x49ed0636` layout metrics (`left_btn_pos`, `right_btn_pos`, `btn_size` default `(40, 40)`), `active: Option<SkillBarSelectorMode>`, and hit-rect computation (`6` per row above-left of `(anchor_x + vw - 800, anchor_y + vh - 600)`, matching `0x00703b00..0x007044a0`).
- Add `draw_skill_tree_popup_overlay` drawing the backdrop + `6`-column skill icon grid (plus level text) from `session.left_skill_candidates()` or `session.right_skill_candidates()`, and `skill_tree_popup_skill_at(point) -> Option<(u16, u8)>`.

### Step 2 — `crates/jx2-screens/src/host.rs`, symbols `load_legacy_world_layouts`, `LegacyF5Assets`, `handle_input`, `draw_ui`
- Load `LEGACY_SKILL_TREE_POPUP_HASH` (`0x49ed0636`) in `load_legacy_world_layouts` / `LegacyF5Assets` (optional config source).
- Route `OpenTarget::LeftSkill` / `OpenTarget::RightSkill` (`0x0064b4b3` / `0x0064b4e4`) to toggle `SkillBarSelectorState` (`Left` / `Right`).
- When `SkillBarSelectorState` is open:
  - Left-click inside a cell calls `select_left_skill` or `select_right_skill` and closes popup (`0x00703df3..0x00703e4d`).
  - Right-click, left-click outside popup (unless clicking the other slot), or `Esc` closes popup (`0x00703e50`).
- Draw `draw_skill_tree_popup_overlay` above persistent HUDs.

### Step 3 — `crates/jx2-screens/tests/skill_bar_hud_tests.rs` (390 lines)
Add tests (using real PAK `0xbf32c1af` and `0x49ed0636` when present, plus synthetic fallback):
- Clicking `ImediaLeftSkill` opens Left selector showing weapon default normal attack + `CastInLeftKey=1` skills (and excluding Right-only `ID 105`/`113` and Passive `ID 103`).
- Clicking `ImediaRightSkill` opens Right selector showing both `ID 107` (`L+R`) and `ID 105`/`113` (`R-only`), excluding `Type == -1` normal attacks and `Type == 3` passives.
- Clicking a skill in Left vs Right selector updates `session.left_skill` vs `session.right_skill` independently, renders separate icons on `KUiSkillBar`, and dismisses the popup; right-click or `Esc` dismisses without changing selection.

Run: `cargo test -p jx2-screens --test skill_bar_hud_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- F5 skill screen (`0xc6f24499`) and level-picker popup (`0xbf2403f6`) (owned by TASK-22-46A..48).

## Done when
- [x] Clicking `ImediaLeftSkill` / `ImediaRightSkill` opens the `KUiSkillTree` (`0x49ed0636`) selector popup anchored above-left of the legacy anchor.
- [x] Left popup shows only `[player+0x669c]` normal attack + `CastInLeftKey == 1` skills; Right popup shows all learned active skills (`Type ∉ {-1, 0, 3, 6, 25}`).
- [x] Selecting a skill updates `left_skill` / `right_skill` independently and updates `KUiSkillBar` L/R icons.
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test skill_bar_hud_tests --test world_overlays_seam_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test skill_bar_hud_tests --test world_overlays_seam_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`.

## Log
- 2026-12-10: Completed via auto-task-runner (`exec-3-r` / `fix-3-1` `gemini-4-hydrogen-high`, `review-3-2` `gemini-4-neon-high` APPROVED).

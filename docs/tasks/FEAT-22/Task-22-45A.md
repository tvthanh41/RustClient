# TASK-22-45A: Split `GameSession` `left_skill` / `right_skill`, add L/R skill filters, and wire `OpenTarget::{LeftSkill, RightSkill}`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Issue #5: separate Left/Right active skills & L+R vs R-only rules)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** TASK-22-44B (must be Completed)
- **Evidence:** [docs/evidence/mount-sync-skillbar-and-cast-gates.md](../../evidence/mount-sync-skillbar-and-cast-gates.md) — §2

## Goal
Split `GameSession::selected_skill` into distinct `left_skill` and `right_skill` slots, compute weapon-matched default Left normal attacks (`0x00503e22` / `0x005041df`), route `MouseAction` to `left_skill` and `MouseForce1` to `right_skill`, expose `left_skill_candidates` / `right_skill_candidates`, and add `OpenTarget::{LeftSkill, RightSkill}`.

## STOP — report back, do not improvise, if:
- Any test outside `skill_bar_hud_tests.rs` or `combat_session_tests.rs` mutates `session.selected_skill` directly (grep first and preserve or migrate cleanly).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "selected_skill" -- crates/` lists every caller and test referencing `selected_skill`.

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, symbols `GameSession`, `select_left_skill`, `select_right_skill`, `left_skill_candidates`, `right_skill_candidates`, `try_auto_select_default_skill`, `handle_combat_action`
1. Replace `pub selected_skill: Option<(u16, u8)>` with `pub left_skill: Option<(u16, u8)>` and `pub right_skill: Option<(u16, u8)>` (providing a `pub fn selected_right_skill(&self)` or keeping `select_skill` delegating to `select_right_skill` for QuickBar/shortcut compatibility per `0x006792b0`).
2. Add `pub fn default_normal_attack_skill(&self) -> u16` reading equipped weapon slot `2`'s `detail_type` and calling `self.sim.world.skills.default_normal_skill_for_weapon(...)`.
3. Add `pub fn left_skill_candidates(&self) -> Vec<(u16, u8)>` (`0x0051a510`: slot 0 = `(default_normal_attack_skill(), 1)`, followed by learned skills where `skills.is_left_selectable(id)`) and `pub fn right_skill_candidates(&self) -> Vec<(u16, u8)>` (`0x0051a270`: learned skills where `skills.is_right_selectable(id)`).
4. Add `pub fn select_left_skill(&mut self, skill_id: u16, level: Option<u8>) -> bool` (accepts `default_normal_attack_skill()` even if not in `local_skills` or learned `is_left_selectable` skills) and `pub fn select_right_skill(&mut self, skill_id: u16, level: Option<u8>) -> bool` (accepts learned `is_right_selectable` or active skills).
5. Update `try_auto_select_default_skill` and weapon equip/unequip sync (`ItemRoom::Equip` slot `2`, `0x00503e22`/`0x005041df`) to set `left_skill` to the weapon's default normal attack (if unset or previous default normal attack) and `right_skill` to the first learned `is_right_selectable` skill if unset.
6. In `handle_combat_action`: `MouseAction` (left-click on target) uses `self.left_skill`; `MouseForce1` (right-click) uses `self.right_skill`; `ShortcutSkill` updates `right_skill` (or `left_skill` if `is_left_selectable` / matching legacy).

### Step 2 — `crates/jx2-screens/src/script_bridge.rs`, symbols `OpenTarget`, `OPEN_TARGETS`
Add `OpenTarget::LeftSkill` and `OpenTarget::RightSkill` mapped from `"leftskill"` and `"rightskill"`, and handle them in `crates/jx2-screens/src/host.rs` (initially toggling stub state ready for `TASK-22-45B`). Update `crates/jx2-screens/src/host/skill_screen.rs` `draw_legacy_skill_bar_overlay` (`~1379`) to read `session.left_skill` for `ImediaLeftSkill` / `LeftUseLevelNum` and `session.right_skill` for `ImediaRightSkill` / `RightUseLevelNum`.

### Step 3 — `crates/jx2-app/tests/combat_session_tests.rs` (631 lines) & `crates/jx2-screens/tests/script_bridge_tests.rs` & `crates/jx2-screens/tests/skill_bar_hud_tests.rs` (390 lines)
Update `skill_bar_hud_tests.rs` `session.selected_skill = ...` references to `left_skill` / `right_skill`; test `left_skill_candidates` vs `right_skill_candidates` filtering (`CastInLeftKey`, weapon swap `ID 1 <-> ID 2`), and `"leftskill"`/`"rightskill"` `classify_open_target`.

Run: `cargo test -p jx2-app --test combat_session_tests && cargo test -p jx2-screens --test script_bridge_tests --test skill_bar_hud_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `KUiSkillTree` (`0x49ed0636`) popup loading and click grid (owned by TASK-22-45B).

## Done when
- [x] `GameSession` stores separate `left_skill` and `right_skill` routed to `MouseAction` and `MouseForce1`.
- [x] `left_skill_candidates` includes weapon default normal attack + `CastInLeftKey == 1`; `right_skill_candidates` includes all learned active skills (`Type ∉ {-1, 0, 3, 6, 25}`).
- [x] `classify_open_target("leftskill")` / `("rightskill")` resolve to `OpenTarget::{LeftSkill, RightSkill}`.
- [x] Scoped tests pass: `cargo test -p jx2-app --lib --test combat_session_tests --test combat_input_routing_tests --test combat_quickbar_tests` and `cargo test -p jx2-screens --lib --test script_bridge_tests --test skill_bar_hud_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app -p jx2-screens --lib --test combat_session_tests --test script_bridge_tests --test skill_bar_hud_tests -- -D warnings` and `cargo fmt -p jx2-app -p jx2-screens -- --check`.

## Log
- 2026-12-10: Completed via auto-task-runner (`exec-2` `gemini-4-hydrogen-medium`, escalated `fix-2-1` `gemini-4-hydrogen-high`, `review-2-2` `gemini-4-neon-high` APPROVED).

# TASK-22-46C: Wire skill hover tooltips into F5, `KUiSkillBar`, `KUiSkillTree`, and QuickBar

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Issue #3 sub-issue #2: skill hover description missing in UI)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** TASK-22-46A (must be Completed), TASK-22-46B (must be Completed)
- **Evidence:** [docs/evidence/f5-skill-tree-tooltip-and-level-picker.md](../../evidence/f5-skill-tree-tooltip-and-level-picker.md) — §3

## Goal
Track the hovered skill slot on `MouseMove` across F5 `SkillBox_*`/`SkillBox_Jump`, `KUiSkillBar` L/R slots, `KUiSkillTree` selector popup, and QuickBar skill slots (`entry_type == 4`), and render the rich-text tooltip via `format_skill_tooltip`.

## STOP — report back, do not improvise, if:
- `place_tooltip` or the rich-text tooltip renderer used by `item_link_tooltip` / `party_hud_tooltip` in `crates/jx2-screens/src/host.rs` has a private API that needs extraction rather than reuse.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "place_tooltip\|item_link_tooltip" -- crates/jx2-screens/src/` locates the existing rich-text tooltip drawing helper in `host.rs`.

## Steps
### Step 1 — `crates/jx2-screens/src/host/skill_screen.rs`, symbols `SkillHoverTarget`, `SkillUiState`, `draw_skill_tooltip_overlay`
- Add `SkillHoverTarget { skill_id: u16, level: u8, show_next_level: bool, anchor_rect: RectI }` and `pub hovered_skill: Option<SkillHoverTarget>` on `SkillUiState`.
- Add hit-test helper `resolve_hovered_skill(shell, world, logical_pt) -> Option<SkillHoverTarget>` checking (in top-most order):
  1. `SkillBarSelectorState` (`KUiSkillTree` popup cell => `(skill_id, level, show_next_level: false)`).
  2. F5 (`LEGACY_F5_FRAME_HASH`) visible `SkillBox_*` / `SkillBox_Jump` (`level = local_skills.base_level(id).unwrap_or(0)`, `show_next_level: true` matching `0x006d665f`).
  3. QuickBar (`LEGACY_QUICKBAR_HASH`) slots where `entry_type == 4` (`level = chosen_sub_param_or_base`, `show_next_level: false`).
  4. `KUiSkillBar` (`LEGACY_SKILL_BAR_HASH`) `ImediaLeftSkill` / `ImediaRightSkill` (`level`, `show_next_level: false`).
- Add `draw_skill_tooltip_overlay(world, hovered, viewport, part, metrics)` calling `format_skill_tooltip`, placing the box with `place_tooltip` within `viewport`, and rendering rich-text lines (`<color=...>`) cleanly above HUDs.

### Step 2 — `crates/jx2-screens/src/host.rs`, symbols `handle_input` (`MouseMove`), `draw_ui`
- Update `world.skill_ui.hovered_skill` on every `InputEvent::MouseMove` in world mode; clear `hovered_skill = None` when cursor leaves all skill slots or when F5/popup closes.
- Invoke `draw_skill_tooltip_overlay` in the top tooltip pass in `draw_ui` (skipping if an item tooltip is already active at cursor).

### Step 3 — `crates/jx2-screens/tests/skill_screen_tests.rs` (1,188 lines) & `crates/jx2-screens/tests/skill_bar_hud_tests.rs` (390 lines)
- In `skill_screen_tests.rs`: move cursor over an F5 learned `SkillBox_*` and an unlearned `SkillBox_*`, render `DrawList`, and assert tooltip text includes skill name, `Luyện đến: cấp ...` + `Cấp kế tiếp` for learned, and `Chưa lĩnh hội được` for unlearned, then clears when cursor moves away.
- In `skill_bar_hud_tests.rs`: hover `ImediaLeftSkill` / `ImediaRightSkill` and verify tooltip text matches the active slot's skill.

Run: `cargo test -p jx2-screens --test skill_screen_tests --test skill_bar_hud_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-combat/src/data/skill_tooltip.rs` (owned by TASK-22-46B).

## Done when
- [x] Hovering F5 `SkillBox_*`, `KUiSkillBar` L/R, `KUiSkillTree`, or QuickBar skill slots renders rich-text skill tooltips and clears on leave.
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib --test skill_screen_tests --test skill_bar_hud_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --lib --test skill_screen_tests --test skill_bar_hud_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`.

## Log
- 2026-12-10: Completed via auto-task-runner (`exec-5` `gemini-4-hydrogen-medium`, escalated `fix-5-1` `gemini-4-hydrogen-high`, `review-5-2` `gemini-4-neon-high` APPROVED).

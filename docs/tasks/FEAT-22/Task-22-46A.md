# TASK-22-46A: Gate F5 `+` learn buttons on `S2C 0x32/0x07` `learn_mode` and render skill levels at `[UseLevelLabelBtn]`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, Live Playtest Issue #3 sub-issues #1 & #3: F5 missing skill levels and always showing `+`)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-22-45B (must be Completed)
- **Evidence:** [docs/evidence/f5-skill-tree-tooltip-and-level-picker.md](../../evidence/f5-skill-tree-tooltip-and-level-picker.md) — §1, §2

## Goal
Decode `S2C 0x32` sub `0x07` `UI_ID_SKILL = 0x0001` (`param = 0/1/2`) to drive F5 `learn_mode`, hide `+` buttons unless opened in Master NPC learn mode with INI eligibility satisfied, and render all learned skill level numbers at `[UseLevelLabelBtn]` coordinates so `+` never occludes them.

## STOP — report back, do not improvise, if:
- `skill_screen_tests.rs` tests assert `+` buttons are visible when F5 is opened via the `F5` hotkey without `S2C 0x32/0x07 param=2` (update those tests to set `learn_mode` explicitly via `S2C 0x32/0x07`, and report if any non-learn test breaks).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `git grep -n "legacy_f5_learn_boxes" -- crates/jx2-screens/src/` locates every caller of the F5 learn-box list.

## Steps
### Step 1 — `crates/jx2-protocol/src/item.rs` & `crates/jx2-app/src/game_session.rs`, symbols `S2cOpenUiSync`, `GameSession`
- Add `pub const UI_ID_SKILL: u16 = 0x0001;` to `S2cOpenUiSync` (`0x004e7ef1..0x004e7f15`).
- In `GameSession` (`ServerPacket::OpenUiSync` handler `~3590`): queue a pending skill UI request when `p.ui_id == S2cOpenUiSync::UI_ID_SKILL` (`param == 0` => close F5; `param == 1` => open F5 normal `learn_mode = false`; `param == 2` => open F5 learn mode `learn_mode = true`), exposed via `pub fn take_pending_skill_ui_sync(&mut self) -> Option<PendingSkillUiCommand>`.

### Step 2 — `crates/jx2-screens/src/host/skill_screen.rs` & `crates/jx2-screens/src/host.rs`, symbols `SkillUiState`, `bind_legacy_f5_widgets`, `legacy_f5_learn_boxes`, `draw_f5_overlay`
1. Add `pub learn_mode: bool` to `SkillUiState` (default `false`). Clear `learn_mode = false` on normal `Open([[skills]])` / `F5` toggle, F5 close, or tab switch (`0x007055ad`, `0x006d3982`). Drain `take_pending_skill_ui_sync` in `ScreenHost::poll_network` / `tick` to open/close F5 and set `learn_mode`.
2. In `bind_legacy_f5_widgets`: bind `BGBtn_10` alongside `BGBtn_11`, and locate `[UseLevelLabelBtn]` template size (`default 37x15`).
3. Gate `legacy_f5_learn_boxes` (both draw and click hit-test) strictly on `learn_mode == true` AND INI eligibility (`PlayerLevel`, `LevelInterval` with `skill_type == 15 && base_level == 1 => PlayerLevel + 1`, `TopLearnableLevel`, and `LeadLine` / learned prereq, `0x006d666a..0x006d67ab`). Draw `LearnSkill_Image` (`SkillLearn.spr`) when `level == 0` or `LevelUpSkill_Image` (`SkillLevelUp.spr`) when `level > 0` (with solid `+` fallback when sprite is missing).
4. In `draw_f5_overlay`, render learned skill levels (`> 0`) for **all** `SkillBox_*` widgets (route skills including right-side `SkillBox_11..13`, plus `SkillBox_Jump`) at `[UseLevelLabelBtn]` position (`x = box.x - label_w / 2 + 6`, `y = box.y + box.height - label_h - 4`, `0x006d5fe3..0x006d600f`), color `[255, 255, 0]` (`0x00ffff00`), so `+` at `x+16, y+16` never covers the level number. When `learn_mode == true`, disable clicking `SkillBox_*` for drag/level-picker (`0x006d6fde`).

### Step 3 — `crates/jx2-protocol/tests/trade_stall_protocol_tests.rs`, `crates/jx2-app/tests/combat_session_tests.rs`, `crates/jx2-screens/tests/skill_screen_tests.rs` (1,188 lines)
Test `S2cOpenUiSync::UI_ID_SKILL` `param = 0/1/2` decode + `GameSession` pending event, F5 opened via hotkey (`learn_mode == false` => 0 `+` boxes, all learned `SkillBox_*` levels visible at `[UseLevelLabelBtn]` offset), and F5 opened via `S2C 0x32/0x07 ui_id=1, param=2` (`learn_mode == true` => eligible `+` boxes shown without covering level numbers, cleared on close).

Run: `cargo test -p jx2-protocol --test trade_stall_protocol_tests && cargo test -p jx2-app --test combat_session_tests && cargo test -p jx2-screens --test skill_screen_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-combat/src/data/skill_tooltip.rs` (owned by TASK-22-46B).
- F5 tabs `1..3` (`WidgetFlags::DISABLED` on `BtnInfoPad_1..3` is owned by TASK-22-48).

## Done when
- [x] Normal `F5` open hides all `+` learn buttons; only `S2C 0x32/0x07` (`ui_id = 1, param = 2`) enables `learn_mode`.
- [x] All learned `SkillBox_*` (main tree, right-side `SkillBox_11..13`, `SkillBox_Jump`) display their level at `[UseLevelLabelBtn]` coordinates without collision with `+`.
- [x] Scoped tests pass: `cargo test -p jx2-protocol --lib --test trade_stall_protocol_tests`, `cargo test -p jx2-app --lib --test combat_session_tests`, and `cargo test -p jx2-screens --lib --test skill_screen_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-protocol -p jx2-app -p jx2-screens --lib --test trade_stall_protocol_tests --test combat_session_tests --test skill_screen_tests -- -D warnings` and `cargo fmt -p jx2-protocol -p jx2-app -p jx2-screens -- --check`.

## Log
- 2026-12-10: Completed via auto-task-runner (`exec-4` `gemini-4-hydrogen-high`, `review-4-1` `gemini-4-neon-high` APPROVED).

# TASK-23-01B: [SUBAGENT-01] Complete cast validation, skill chaining, procedural scripts & F5/QuickBar UI

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 4h — stop and re-plan before exceeding 6h
- **Depends on:** TASK-23-01A
- **Evidence:** [docs/evidence/parity-audit-ui-screens-and-widgets.md](../../evidence/parity-audit-ui-screens-and-widgets.md) §2; [docs/evidence/parity-audit-gameplay-configs-and-lua.md](../../evidence/parity-audit-gameplay-configs-and-lua.md) §1–3

## Goal
Complete remaining skill/missile/F5 runtime gaps: implement full `validate_cast` costs & trap target (`type == 3`), `MissleStopWhenMove` (`U-22-72-2`), `NextSkillID`/`SubSkill1..2ID` chaining, procedural `GetSkillLevelData` evaluator, and F5/QuickBar UI parity (`BGBtn_10/11`, `BtnMainExpand`/`SubBar`/`BarLock`, `KUiBookAppendix`).

## STOP — report back, do not improvise, if:
- `MissleStopWhenMove` (`KSkill::GetAttr(9)`) requires modifying `jx2-world/src/world.rs` directly without using the trait/callback exposed by `jx2-combat`.
- A shipped `GetSkillLevelData` Lua script uses OS/C callbacks outside math/level expressions.

## Pre-flight
1. `git status` clean; `TASK-23-01A` is Completed.
2. Inspect `crates/jx2-combat/src/validator.rs` and `crates/jx2-screens/src/host/skill_screen.rs`.

## Steps
### Step 1 — `crates/jx2-combat/src/{data/skill_def.rs,data/skill_level.rs,validator.rs,missile/engine.rs}`
1. Parse `MissleStopWhenMove` (`U-22-72-2`), `EffectRadius`, `Series`, `PoisonFlag` in `skill_def.rs` and consume `missle_relative_pos_type`, `damage_range_w/h`, `damage_num_limit` in `missile/engine.rs`.
2. Add procedural `GetSkillLevelData` expression evaluator in `skill_level.rs` (removing `UnsupportedSkillScript` failure for shipped skills).
3. Enforce `target_type == 3` (Trap) and non-mana/reagent costs (`gas`, `spirit`, `momentum`, `lingli`, `tianzi`, `love_degree`, `%` mana) in `validator.rs`, plus `NextSkillID`/`SubSkill1..2ID` chain resolver.

Run: `cargo test -p jx2-combat --test combat_validator_tests --test skill_level_parser_tests --test missile_lifecycle_tests`
Expect: all combat validator, skill level, and missile tests pass.

### Step 2 — `crates/jx2-screens/src/host/skill_screen.rs` & `crates/jx2-screens/tests/skill_screen_parity_tests.rs`
1. Wire disconnected `BGBtn_10` / `BGBtn_11` buttons on F5 frame, `BtnHelp` -> `OpenTarget::Help`, and Tab 1 `KUiLifeSkillPad` recipe opener click to `OpenTarget::Crafting`.
2. Enable QuickBar `BtnMainExpand`, `SubBar`/`SubBarImg`, `BarPageNum`, `BarLock`/`BarUnlock`, and add standalone `KUiBookAppendix` view; add tests in `crates/jx2-screens/tests/skill_screen_parity_tests.rs`.

Run: `cargo test -p jx2-screens --test skill_screen_parity_tests`
Expect: F5, QuickBar expand/lock, and BookAppendix tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-world/src/world.rs` (owned by `SUBAGENT-03`), `crates/jx2-screens/src/host.rs`, `crates/jx2-ui/**`.

## Done when
- [x] Procedural `GetSkillLevelData` scripts, `target_type == 3` traps, reagent/resource costs, and `NextSkillID`/`SubSkill1..2ID` resolve in `jx2-combat`
- [x] F5 `BGBtn_10`/`11`, QuickBar `BtnMainExpand`/`SubBar`/`BarLock`, and `KUiBookAppendix` work interactively in `skill_screen.rs`
- [x] Test `skill_screen_parity_tests` passes in `crates/jx2-screens/tests/skill_screen_parity_tests.rs`
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib`, `cargo test -p jx2-combat --test combat_validator_tests --test skill_level_parser_tests`, `cargo test -p jx2-screens --test skill_screen_parity_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat -p jx2-screens --lib --test combat_validator_tests --test skill_level_parser_tests --test skill_screen_parity_tests -- -D warnings` and `cargo fmt -p jx2-combat -p jx2-screens -- --check`
- [x] Sweep: `UnsupportedSkillScript` no longer fails on valid PAK skill scripts

## Log (one line per work session, maximum 5)
- 2026-12-15: Completed via Swarm (`exec-5-r` / `fix-5-1` `gemini-4-hydrogen-high`, `review-5-2` `gemini-4-neon-high` APPROVED).

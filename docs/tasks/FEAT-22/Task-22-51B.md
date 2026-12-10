# TASK-22-51B: Wire F3 Tab 2 Pet (`KPlayerTask` + `pets.txt`) and Tab 4 Marriage (`S2C 0x3e` + `KPlayerTask`) read-only sync & gating

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, `U-F3T-2` & `U-F3T-4` live sync + gating)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** TASK-22-50B (must be Completed), TASK-22-51A (must be Completed)
- **Evidence:** [docs/evidence/f3-pet-master-marriage-protocols.md](../../evidence/f3-pet-master-marriage-protocols.md) — §1, §3

## Goal
Route `S2C 0x3e` relations (`"Phối ngẫu"` spouse entry) + Marriage `KPlayerTask` (`2015..2017, 2023`) + Pet `KPlayerTask` (`2861..2912, 1535, 2560`, `\settings\player\pet\pets.txt`, skill `0x75c5`) into `GameSession`, gating `BtnInfoPad_4` live and binding read-only Pet & Marriage views in F3 Tabs 2 & 4.

## STOP — report back, do not improvise, if:
- `\settings\player\pet\pets.txt` is missing or encrypted in a PAK archive (check plaintext `settings.pak` / `shiina.pak` first and degrade template lookup cleanly to ID if absent).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `TASK-22-51A` `S2cFriendRelationSync` (`0x3e`) exists and `QuestStore` stores `S2C 0x50` task IDs.

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, symbols `GameSession::pet_summary`, `GameSession::marriage_info` *(new)*
- Store friend/relation map updated by `S2C 0x3e` (`sub 0x04/0x09/0x00/0x01/0x0a/0x0c`), exposing the `"Phối ngẫu"` spouse entry (`name`, `online`, `friendliness`).
- Add `GameSession::marriage_info(&self) -> Option<MarriageInfoView>` when a spouse exists: reads spouse entry, player name/sex, `task(2015)` / `task(2023)` (`"{cur}/{max}"`), `task(2016)` (`year=v/600, month=(v%600)/40, day=(v%600)%40`), `task(2017)` portrait index `1..4`, and `local_skills.base_level(865..=869)`.
- Add `GameSession::pet_summary(&self) -> PetRosterView` decoding `task(2560)/100`, `task(1535)/100`, `task(2912)` active slot, and slots `0..4` (`2861+4*s..=2864+4*s` 4×`u32_le` name, `2882+4*s..=2885+4*s` assist skills, `2902+s` stats, `2907+s` `lo16` template ID & lock bit `>> 16 & 2`) + `pets.txt` lookup + skill `0x75c5`.

### Step 2 — `crates/jx2-ui/src/item_screen.rs` & `crates/jx2-screens/src/host.rs`, symbols `set_f3_tab`, `draw_f3_overlay`
- Gate `BtnInfoPad_4` visible iff `session.marriage_info().is_some()` (compacting visible tab buttons left per `0x00706ba1` when hidden), and render `MarriageInfoView` on Tab 4 (`MaleName`, `FemaleName`, `TxtDate`, `TxtValue`, `SkillBox0..4` levels).
- Render `PetRosterView` on Tab 2 (pet names, stats, active/locked status, innate/assist skills) when `pets.len() > 0`.

### Step 3 — `crates/jx2-app/tests/quest_state_projection_tests.rs` (665 lines) & `crates/jx2-screens/tests/f3_secondary_tabs_tests.rs`
Test `S2C 0x3e` `"Phối ngẫu"` + tasks `2015..2017, 2023` enabling `BtnInfoPad_4` and rendering spouse/date/Đồng tâm on Tab 4, and Pet tasks `2861..2912, 1535, 2560` rendering pet roster/lock badge on Tab 2.

Run: `cargo test -p jx2-app --test quest_state_projection_tests && cargo test -p jx2-screens --test f3_secondary_tabs_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- Tab 3 Master/Prentice sync (`S2C 0x7f` / `C2S 0x57`, owned by TASK-22-51C).
- Interactive Pet mutation buttons (`C2S 0x26` / `0x63` — deferred to gameplay polish).

## Done when
- [x] `S2C 0x3e` `"Phối ngẫu"` + Marriage tasks (`2015..2017, 2023`) gate `BtnInfoPad_4` and render Tab 4 live.
- [x] Pet tasks (`2861..2912, 1535, 2560`) + skill `0x75c5` render Tab 2 live.
- [x] Scoped tests pass: `cargo test -p jx2-app --lib --test quest_state_projection_tests`, `cargo test -p jx2-ui --lib`, and `cargo test -p jx2-screens --lib --test f3_secondary_tabs_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app -p jx2-ui -p jx2-screens --lib --test quest_state_projection_tests --test f3_secondary_tabs_tests -- -D warnings` and `cargo fmt -p jx2-app -p jx2-ui -p jx2-screens -- --check`.

## Log
- 2026-12-10: Completed via auto-task-runner (`exec-14` `gemini-4-hydrogen-medium`, escalated `fix-14-1` `gemini-4-hydrogen-high`, `review-14-2` `gemini-4-neon-high` APPROVED).

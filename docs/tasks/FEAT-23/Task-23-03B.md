# TASK-23-03B: [SUBAGENT-03] Wire F3 tabs/buttons, Pets, Meridian, LeftPearl, Parade, Collection & RoleStatus HUD

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 5h — stop and re-plan before exceeding 7h
- **Depends on:** TASK-23-03A
- **Evidence:** [docs/evidence/parity-audit-ui-screens-and-widgets.md](../../evidence/parity-audit-ui-screens-and-widgets.md) §1–2; [docs/evidence/parity-audit-stubs-todos-and-unknowns.md](../../evidence/parity-audit-stubs-todos-and-unknowns.md) §1, §3.2

## Goal
Make F3 tabs 0–4 fully interactive (`LevelUpBtn`, `LevelUpFairBtn`, `btnLeftPearl`, Tab 2 Pet buttons + `C2S 0x63` rename, Tab 3 Master/Prentice `C2S 0x57` actions, Title selection `C2S 0x26/0x0d`), implement `KUiMeridian`/`KUiLeftPearl*`/`KUiParadeItem`/`KUiCollection*` in `host/`, wire `KUiRoleStatus` rank & EXP% (`TODO(FEAT-22-15A)`), and fix `LOW-22-04`.

## STOP — report back, do not improvise, if:
- `meridian_*.txt` or `left_pearl_*.txt` column indices diverge from `crates/jx2-screens/src/host/{meridian,left_pearl}.rs` expectations.
- `item_screen.rs` F3 tab geometry change causes regressions in `item_screen_geometry_tests`.

## Pre-flight
1. `git status` clean; `TASK-23-03A` is Completed.
2. Confirm `host/{meridian,left_pearl,parade_item,collection}.rs` stubs exist from `TASK-23-00C`.

## Steps
### Step 1 — `crates/jx2-ui/src/item_screen.rs` & `crates/jx2-screens/src/host/role_status_hud.rs`
1. Wire F3 Tab 0 `LevelUpBtn`, `LevelUpFairBtn`, `btnLeftPearl`, `AttributePad2`; Tab 1 `TitleList` click -> `C2S 0x26/0x0d`; Tab 2 `KUiPlayerPetPad` 7 action buttons (`C2S 0x26/0x3f..=0x42,0x67` + `0x63` rename); Tab 3 `KUiMasterPrentice` `CreateTask` & `ChangeWords` (`C2S 0x57`).
2. Fix `LOW-22-04`: `BtnInfoPad_3`/`BtnInfoPad_4` label clipping (`item_screen.rs`) and F4 `TxtWeight` real carry weight vs `0/60` slots + `txtLowYinPiao`.
3. Wire `KUiRoleStatus` `BtnRank` & `Ico-Exp`/`Exp` fill bar from `LevelExpTable` (`role_status_hud.rs`, removing `TODO(FEAT-22-15A)`).

Run: `cargo test -p jx2-ui --test item_screen_geometry_tests --test render_real_tests`
Expect: F3/F4 layout and geometry tests pass.

### Step 2 — `crates/jx2-screens/src/host/{meridian.rs,left_pearl.rs,parade_item.rs,collection.rs}` & `crates/jx2-screens/tests/character_progression_parity_tests.rs`
1. Implement `KUiMeridian` (`\settings\player\meridian\*.txt`, `J` hotkey), `KUiLeftPearlMain`/`Bag`/`Filter` (`C2S 0x6b..0x6d`), `KUiParadeItem` (`C2S 0x3a ViewEquip`), and `KUiCollectionFrame`/`Collect`/`Exhibit` (`C2S 0x64`).
2. Add end-to-end tests in `crates/jx2-screens/tests/character_progression_parity_tests.rs`.

Run: `cargo test -p jx2-screens --test character_progression_parity_tests`
Expect: all Meridian, LeftPearl, Parade, Collection, Pet, and RoleStatus tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-ui/src/` outside `item_screen.rs`, `crates/jx2-screens/src/host.rs`, `crates/jx2-protocol/**`.

## Done when
- [x] F3 Tab 0 buttons, Tab 1 Title select, Tab 2 Pet controls, Tab 3 Master/Prentice edits, and `KUiRoleStatus` rank/EXP% are live
- [x] `KUiMeridian`, `KUiLeftPearl*`, `KUiParadeItem`, `KUiCollection*` open and bind cleanly; `LOW-22-04` and `TODO(FEAT-22-15A)` resolved
- [x] Test `character_progression_parity_tests` passes in `crates/jx2-screens/tests/character_progression_parity_tests.rs`
- [x] Scoped tests pass: `cargo test -p jx2-ui --test item_screen_geometry_tests`, `cargo test -p jx2-screens --test character_progression_parity_tests`, `cargo test -p jx2-screens --lib`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-ui -p jx2-screens --lib --test character_progression_parity_tests -- -D warnings` and `cargo fmt -p jx2-ui -p jx2-screens -- --check`
- [x] Sweep: `TODO(FEAT-22-15A)` in `crates/` returns 0 hits

## Log (one line per work session, maximum 5)
- 2026-12-16: Completed via Swarm (`exec-9-r` / `fix-9-1` `gemini-4-hydrogen-high`, `review-9-2` `gemini-4-neon-high` APPROVED).

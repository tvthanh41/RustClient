# TASK-22-51C: Wire F3 Tab 3 Master/Prentice (`S2C 0x7f` lineage sync, `C2S 0x57 sub=0x0e` request, `flags & 4` gating)

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, `U-F3T-3` live sync + gating)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** TASK-22-51B (must be Completed)
- **Evidence:** [docs/evidence/f3-pet-master-marriage-protocols.md](../../evidence/f3-pet-master-marriage-protocols.md) — §2

## Goal
Route `S2C 0x7f` (`sub 0x15..0x18`) into `GameSession`, send `C2S 0x57 sub=0x0e` once when opening F3 if lineage is unsynced (`0x004174bf`), gate `BtnInfoPad_3` on `flags & 4`, and bind Tab 3 (`KUiMasterPrentice`, `0xe88e6ea9`) read-only lineage/words/task fields.

## STOP — report back, do not improvise, if:
- `f3_secondary_tabs_tests.rs` opens Tab 3 without feeding `S2C 0x7f` `flags & 4` (update the test to feed `S2C 0x7f sub=0x15` with `flags = 4` before clicking `BtnInfoPad_3`, matching `0x00706afc`).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `TASK-22-51A` (`S2cMasterPrenticeSync`, `C2sMasterPrentice`) and `TASK-22-51B` (`BtnInfoPad_*` gating/compaction) exist.

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, symbols `MasterPrenticeState`, `GameSession::master_prentice_view`, `GameSession::request_master_prentice_sync` *(new)*
- Store `master_prentice: Option<MasterPrenticeState>` populated from `S2C 0x7f` (`sub 0x15` full tree + `words` + `root_name` + `flags`, `sub 0x16` pending list, `sub 0x17` incremental updates, `sub 0x18` control).
- Expose `is_master_prentice_enabled(&self) -> bool` (`flags & 4 != 0`), `request_master_prentice_sync(&mut self)` (emits `C2S 0x57 sub=0x0e` 6 B once if unsynced), and `master_prentice_view(&self) -> Option<MasterPrenticeView>`.

### Step 2 — `crates/jx2-ui/src/item_screen.rs` & `crates/jx2-screens/src/host.rs`, symbols `set_f3_tab`, `draw_f3_overlay`
- When opening F3 (`0x00706afc`), check `is_master_prentice_enabled()`: if false, call `request_master_prentice_sync()` once and hide/compact `BtnInfoPad_3` alongside `BtnInfoPad_4` until `S2C 0x7f` enables `flags & 4`.
- When `active_f3_tab == 3` and `master_prentice_view()` is `Some`, render `ListContent` lineage members, `EditMasterWords` (`words`), and task/point labels.

### Step 3 — `crates/jx2-screens/tests/f3_secondary_tabs_tests.rs`
Test: unsynced opening of F3 emits `C2S 0x57 sub=0x0e` and hides `BtnInfoPad_3`; receiving `S2C 0x7f sub=0x15` with `flags = 4` enables `BtnInfoPad_3`, switches to Tab 3, and renders the synced master words and lineage roster.

Run: `cargo test -p jx2-app --lib && cargo test -p jx2-ui --lib && cargo test -p jx2-screens --test f3_secondary_tabs_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- Interactive Master/Prentice actions (`BtnGetTask`/`BtnCreateTask`/`BtnConfirmChangeWords` — deferred to gameplay polish).

## Done when
- [x] `S2C 0x7f` lineage state drives `BtnInfoPad_3` gating (`flags & 4`) and renders Tab 3 roster + master words.
- [x] Opening F3 while unsynced emits `C2S 0x57 sub=0x0e` once.
- [x] Scoped tests pass: `cargo test -p jx2-app --lib`, `cargo test -p jx2-ui --lib`, and `cargo test -p jx2-screens --lib --test f3_secondary_tabs_tests --test f3_character_sheet_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app -p jx2-ui -p jx2-screens --lib --test f3_secondary_tabs_tests -- -D warnings` and `cargo fmt -p jx2-app -p jx2-ui -p jx2-screens -- --check`.

## Log
- 2026-12-10: Completed via auto-task-runner (`exec-15` / `fix-15-1` `gemini-4-hydrogen-high`, `review-15-2` `gemini-4-neon-high` APPROVED).

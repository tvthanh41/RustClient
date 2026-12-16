# TASK-23-06B: [SUBAGENT-06] Complete Options, InteractiveBar, Help/Alerts/Login UX & `LOW-22-01/02/05/06`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 4h — stop and re-plan before exceeding 6h
- **Depends on:** TASK-23-06A
- **Evidence:** [docs/evidence/parity-audit-ui-screens-and-widgets.md](../../evidence/parity-audit-ui-screens-and-widgets.md) §1–2; [docs/evidence/parity-audit-stubs-todos-and-unknowns.md](../../evidence/parity-audit-stubs-todos-and-unknowns.md) §2, §3.2

## Goal
Finish all system, login, options, and auxiliary HUD UI parity: wire `KUiOptions` 7 disabled toggles + separate Music/SFX buses + resolution dropdown, `KUiInteractiveBar` 6 unwired buttons (`TODO(FEAT-22-17B)`) + `ImgEnergyProcess`, `KUiHelper`/`KUiTrusteeship`/`KUiCarryAlert`/`KUiEquipmentRepairAlert`/`KUiKeyboard`, and resolve `LOW-22-01`, `LOW-22-02`, `LOW-22-05`, `LOW-22-06`.

## STOP — report back, do not improvise, if:
- `LOW-22-05` deduplication across `visual_resources.rs` (owned by `SUBAGENT-03`) cannot live in `jx2-render::material` without editing `visual_resources.rs` — defer `visual_resources.rs` caller swap if needed and note it.
- Any `KUiInteractiveBar` button (`BntJiaoHu3/5/6/8/9/10`) lacks its `OpenTarget` hook from `TASK-23-00C`.

## Pre-flight
1. `git status` clean; `TASK-23-06A` is Completed.
2. Confirm `host/help.rs` and `host/alerts.rs` stubs exist from `TASK-23-00C`.

## Steps
### Step 1 — `crates/jx2-screens/src/{login.rs,connect_info.rs,role_select.rs,role_preview.rs,options.rs}`
1. Fix `LOW-22-01` (`LastSelList` capped to 7 recent realms; empty disconnect reason banner fixed) and wire `KUiKeyboard` (`login.rs`), `KUiSelServer` scrollbar/paging, `KUiConnectInfo` unlock/continue links (`connect_info.rs`), and `LOW-22-02` (`ImgBg` `.jpg`, `VirtualBtn` double-click, `ImgHover`, `Transfer` button, `KUiNewPlayer` city/appearance params in `role_select.rs`).
2. Wire `KUiOptions` 7 disabled toggles (`BtnHideNearPlayer`, `BtnAllowExchange`, `BtnLightSwitch`, `BtnShowOutfits`, `BtnShowEnhance`, `BtnGameHelp`, `BtnHelp`), split Music vs. SFX audio sliders (`Bus::Music` vs `Bus::Sfx`), resolution dropdown, and `KUiESCDlg` `Trusteeship` (`options.rs`).
3. Deduplicate `.mtl` subset hash helper (`LOW-22-05`) between `world_renderer.rs` and `role_preview.rs` via `jx2-render`, and add missing `npcres_tests.rs` cases (`LOW-22-06`).

Run: `cargo test -p jx2-render --test npcres_tests` & `cargo test -p jx2-screens --lib`
Expect: login, role select, options, and npcres tests pass.

### Step 2 — `crates/jx2-screens/src/host/{world_huds.rs,help.rs,alerts.rs}` & `crates/jx2-screens/tests/system_huds_parity_tests.rs`
1. Wire `BntJiaoHu3/5/6/8/9/10` on `KUiInteractiveBar` (removing `TODO(FEAT-22-17B)` and fixing orphaned `BntJiaoHu8`) + `ImgEnergyProcess` bar sync (`host/world_huds.rs`).
2. Implement `KUiHelper`/`KUiHelper2`/`KUiTrusteeship` (`host/help.rs`) and `KUiCarryAlert`/`KUiEquipmentRepairAlert`/`KUiFollowInfo*` (`host/alerts.rs`), plus tests in `crates/jx2-screens/tests/system_huds_parity_tests.rs`.

Run: `cargo test -p jx2-screens --test system_huds_parity_tests`
Expect: InteractiveBar, Options, Help, and Alert HUD tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-world/src/visual_resources.rs` (owned by `SUBAGENT-03`), `crates/jx2-screens/src/host.rs`, `crates/jx2-app/src/game_session.rs`.

## Done when
- [x] `KUiOptions` toggles & split Music/SFX sliders, `KUiInteractiveBar` all 10 buttons + `ImgEnergyProcess`, `KUiHelper`/`Trusteeship`/`Alerts`/`Keyboard`, and `LOW-22-01/02/05/06` are resolved
- [x] `TODO(FEAT-22-17B)` removed cleanly from `host/world_huds.rs`
- [x] Test `system_huds_parity_tests` passes in `crates/jx2-screens/tests/system_huds_parity_tests.rs`
- [x] Scoped tests pass: `cargo test -p jx2-screens --lib`, `cargo test -p jx2-screens --test system_huds_parity_tests`, `cargo test -p jx2-render --test npcres_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens -p jx2-render --lib --test system_huds_parity_tests --test npcres_tests -- -D warnings` and `cargo fmt -p jx2-screens -p jx2-render -- --check`
- [x] Sweep: `TODO(FEAT-22-17B)` in `crates/` returns 0 hits

## Log (one line per work session, maximum 5)
- 2026-12-16: Completed via Swarm (`exec-15` `gemini-4-hydrogen-medium`, escalated `fix-15-1`/`fix-15-2` `gemini-4-hydrogen-high`, `review-15-3` `gemini-4-neon-high` APPROVED).

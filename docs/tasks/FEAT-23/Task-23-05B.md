# TASK-23-05B: [SUBAGENT-05] Implement PvP/Battlefield/Arena/Bounty UIs & complete `jx2-script` Lua VM/bindings

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 5h — stop and re-plan before exceeding 7h
- **Depends on:** TASK-23-05A
- **Evidence:** [docs/evidence/parity-audit-ui-screens-and-widgets.md](../../evidence/parity-audit-ui-screens-and-widgets.md) §1; [docs/evidence/parity-audit-gameplay-configs-and-lua.md](../../evidence/parity-audit-gameplay-configs-and-lua.md) §4

## Goal
Implement the Battlefield, PvP/3v3/NvN/FightTeam/GestConvention, and Bounty/DailyGuide/Dice screens in `host/{battlefield,arena,bounty}.rs`, and upgrade `jx2-script` (`vm.rs`, `compat.rs`, `runtime.rs`, `actions.rs`, `shortcut.rs`) with Lua 4.0 `%upvalue`/tag methods, missing `KLuaScript` globals/stubs, and active handlers for the 11 no-op `ScriptHostCommand`s.

## STOP — report back, do not improvise, if:
- Any `KUiBattle*`/`KUiXvX*`/`KUiKiller*` action needs a C2S packet not added to `jx2-protocol` in `TASK-23-00A`.
- Lua 4.0 `%upvalue` transpilation in `compat.rs` breaks any existing `vm_compat_tests` or `vm_sandbox_tests`.

## Pre-flight
1. `git status` clean; `TASK-23-05A` is Completed.
2. Confirm `host/{battlefield,arena,bounty}.rs` stubs exist from `TASK-23-00C`.

## Steps
### Step 1 — `crates/jx2-script/src/{vm.rs,compat.rs,runtime.rs,actions.rs,shortcut.rs}` & `crates/jx2-app/src/automation.rs`
1. Add Lua 4.0 `%upvalue` rewrite & `newtag`/`settag`/`settagmethod`/`gettagmethod` support (`compat.rs`, `vm.rs`), and keep `Include` scoped to safe VFS scripts.
2. Replace the 10 runtime stubs (`runtime.rs:484-503`: `GetRecentPlayerName`, `GetCurrentChannelName`, `SetEmote`, `ShowWindow`, `SetChatFontSize`, `Set*TextColor`, `ShowTopScore`) with real state mutations and add priority `KLuaScript` globals (`TabFile_*`, `IniFile_*`, `Say`, `Talk`, `GetPos`, `PlaySFX`, `OpenUi`, `AddLocalNews`).
3. Route the 11 `ScriptHostCommand` variants (`MoveTo`, `TurnTo`, `SwitchScreen`, `SetFullWindow`, `WeaponEffectActive`, `PrintScreen`, `HoldCursor`, `SwitchPrivateMsgMode`, `SayEmote`, `MouseAction`, `Set3D`) and `automation.rs` auto-buff/auto-pickup hooks.

Run: `cargo test -p jx2-script --test vm_compat_tests --test vm_sandbox_tests --test shortcut_runtime_tests --test shortcut_registry_tests`
Expect: all Lua VM and shortcut tests pass.

### Step 2 — `crates/jx2-screens/src/host/{battlefield.rs,arena.rs,bounty.rs}` & `crates/jx2-script/tests/lua_parity_tests.rs`
1. Implement `KUiBattleInfoFrame`/`RankInfo`/`PlayerInfo`/`KUiTopScore` (`host/battlefield.rs`), `KUiXvX*`/`KUiNVNHall`/`KUiNvn*`/`KUiFightTeam*`/`KUiGestConvention*` (`host/arena.rs`, `C2S 0x5b/0x5c/0x68`), and `KUiKillerAllTask`/`CreateTask`/`OwnTask`/`KUiDailyGuide`/`KUiMonthlyGoals`/`KUiDice*` (`host/bounty.rs`, `C2S 0x6a/0x52`).
2. Add comprehensive tests in `crates/jx2-script/tests/lua_parity_tests.rs`.

Run: `cargo test -p jx2-script --test lua_parity_tests` & `cargo test -p jx2-screens --lib`
Expect: all Lua 4.0, host command, and PvP/bounty UI tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/{host.rs,script_bridge.rs}`, `crates/jx2-app/src/game_session.rs`, `crates/jx2-protocol/**`.

## Done when
- [x] Lua 4.0 `%upvalue`/tag methods, `runtime.rs` 10 stubs, `TabFile_*`/`IniFile_*`, and 11 `ScriptHostCommand` handlers execute end-to-end
- [x] `host/{battlefield,arena,bounty}.rs` screens load, project state, and emit `C2S 0x5b/0x5c/0x68/0x6a/0x52`
- [x] Test `lua_parity_tests` passes in `crates/jx2-script/tests/lua_parity_tests.rs`
- [x] Scoped tests pass: `cargo test -p jx2-script --lib`, `cargo test -p jx2-script --test lua_parity_tests --test vm_compat_tests --test shortcut_runtime_tests`, `cargo test -p jx2-screens --lib`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-script -p jx2-app -p jx2-screens --lib -- -D warnings` and `cargo fmt -p jx2-script -p jx2-app -p jx2-screens -- --check`
- [x] Sweep: `UnsupportedLua4Upvalue` no longer blocks `ktabfile.lua`

## Log (one line per work session, maximum 5)
- 2026-12-16: Completed via Swarm (`exec-13-r` / `fix-13-2` `gemini-4-hydrogen-high`, `review-13-3` `gemini-4-neon-high` APPROVED).

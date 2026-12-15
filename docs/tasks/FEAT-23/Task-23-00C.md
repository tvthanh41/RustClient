# TASK-23-00C: [SUBAGENT-00] Wire Stage 1 extension hooks in `game_session.rs`, `host.rs` & `script_bridge.rs`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 4h — stop and re-plan before exceeding 6h
- **Depends on:** TASK-23-00A, TASK-23-00B
- **Evidence:** [docs/evidence/parity-audit-protocol-and-opcodes.md](../../evidence/parity-audit-protocol-and-opcodes.md) §3; [docs/evidence/parity-audit-stubs-todos-and-unknowns.md](../../evidence/parity-audit-stubs-todos-and-unknowns.md) §2

## Goal
Partition `crates/jx2-screens/src/host.rs` with pre-declared Stage 1 submodules and routing traits (`game_session.rs`, `host.rs`, `script_bridge.rs`) so all 6 Stage 1 subagents can implement features in parallel without ever editing those three shared hub files; also wire `S2C 0x60` server clock, `S2C 0x66` param display, and unblock `/auto mp`.

## STOP — report back, do not improvise, if:
- Any Stage 1 workstream needs a callback signature in `host.rs` or `game_session.rs` not provided by the extension traits added here.
- Unblocking `/auto mp` reveals a missing mana-consumption field in `AutomationConfig`.

## Pre-flight
1. `git status` clean; `TASK-23-00A` and `TASK-23-00B` are Completed.
2. Confirm `crates/jx2-screens/src/host/` exists and compiles.

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, `GameSession` dispatch & clock hooks
1. Consume `S2C 0x60 SyncFrame` (`frame`) into `GameSession::server_frame` (and `S2C 0x20` `server_tick`), and format `S2C 0x66 SystemMessageParam.param` into `SystemMessageEvent`.
2. Dispatch `S2C 0x32/0x07` (`OpenUiSync`) by generic `ui_id` to an extensible UI-open queue, and route `S2C 0x41/0x4c/0x55/0x70/0x78/0x80/0x8d/0x92/0x9b/0x9d` plus new C2S senders onto `GameSession` extension trait helpers.

Run: `cargo test -p jx2-app --test session_burst_handshake_tests`
Expect: all handshake/session tests pass.

### Step 2 — `crates/jx2-screens/src/script_bridge.rs`, `OpenTarget` / `SwitchTarget` / `/auto mp`
1. Remove the stale `AUTO_MP_UNAVAILABLE_BANNER` block (`script_bridge.rs:358,393`) and wire `/auto mp` directly to `AutomationConfig` using `LocalVitalSync` (`U-18-2` closed).
2. Expand `OpenTarget` & `SwitchTarget` enums to cover all Stage 1 targets (`meridian`, `friend`, `mail`, `enhance`, `crafting`, `ibshop`, `parade`, `collection`, `battlefield`, `topscore`, `3v3`, `XvxRank`, `help`, `pk`, `showplayermana`, etc.).

Run: `cargo test -p jx2-screens --lib`
Expect: `script_bridge` unit tests pass.

### Step 3 — `crates/jx2-screens/src/host.rs` & `crates/jx2-screens/tests/parity_hooks_tests.rs`
1. Declare and mount Stage 1 submodules (`enhance`, `crafting`, `ib_shop`, `meridian`, `left_pearl`, `parade_item`, `collection`, `friends`, `mail`, `battlefield`, `arena`, `bounty`, `help`, `alerts`) with empty compile-clean trait/struct stubs in `crates/jx2-screens/src/host/<mod>.rs`.
2. Route `OpenTarget`/`SwitchTarget`, `S2C 0x60` shichen clock (`TODO(FEAT-22-14B)`), `UiAction`s, and `ScriptHostCommand` dispatches to the owning `host::<mod>` handlers.
3. Add hook smoke tests in `crates/jx2-screens/tests/parity_hooks_tests.rs`.

Run: `cargo test -p jx2-screens --test parity_hooks_tests`
Expect: all hook routing and `/auto mp` tests pass, 0 failed.

## Do NOT touch
- Any Stage 1 crate internals (`jx2-combat`, `jx2-item`, `jx2-world`, `jx2-social`, `jx2-quest`, `jx2-nav`, `jx2-script`, `jx2-render`, `jx2-audio`).

## Done when
- [x] All 14 new `host/*.rs` submodule stubs compile and are dispatched from `host.rs` without needing future `host.rs` edits
- [x] `S2C 0x60` server clock replaces `sim_elapsed_ms` fallback (`TODO(FEAT-22-14B)` removed) and `/auto mp` executes live (`AUTO_MP_UNAVAILABLE_BANNER` removed)
- [x] Test `parity_hooks_tests` passes in `crates/jx2-screens/tests/parity_hooks_tests.rs`
- [x] Scoped tests pass: `cargo test -p jx2-app --lib`, `cargo test -p jx2-screens --lib`, `cargo test -p jx2-screens --test parity_hooks_tests`, `cargo test -p jx2-app --test automation_hooks_tests --test session_burst_handshake_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app -p jx2-screens --lib --test parity_hooks_tests -- -D warnings` and `cargo fmt -p jx2-app -p jx2-screens -- --check`
- [x] Sweep: `AUTO_MP_UNAVAILABLE_BANNER` and `TODO(FEAT-22-14B)` in `crates/` return 0 hits

## Log (one line per work session, maximum 5)
- 2026-12-15: Completed via Swarm (`exec-3b` / `fix-3-1` `gemini-4-hydrogen-high`, `review-3-2` `gemini-4-neon-high` APPROVED).

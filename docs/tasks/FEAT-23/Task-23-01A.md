# TASK-23-01A: [SUBAGENT-01] Wire PK protocol (`0x2b`/`0x3a`), modifier attrs & equipment cooldown/speed reductions

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-23)
- **Branch:** feat/FEAT-23-full-legacy-parity
- **Estimate:** 3h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-23-00C
- **Evidence:** [docs/evidence/parity-audit-protocol-and-opcodes.md](../../evidence/parity-audit-protocol-and-opcodes.md) §4–5; [docs/evidence/parity-audit-gameplay-configs-and-lua.md](../../evidence/parity-audit-gameplay-configs-and-lua.md) §2–3

## Goal
Eliminate protocol and attribute gaps in combat: wire orphaned `C2S 0x2b Pk`, handle `S2C 0x3a sub 2` and spar target ID (`sub 4`), consume unread `S2C 0x6e`/`0x81`/`0x82` fields, and implement equipment cooldown reductions (`TODO(FEAT-13-04-EQUIP)`) and secondary speed modifiers (`TODO(FEAT-22-92-U1)`).

## STOP — report back, do not improvise, if:
- `C2S 0x2b` PK mode transitions require modifying `crates/jx2-world/src/sync.rs` (owned by `SUBAGENT-03`).
- `S2C 0x3a sub 2` semantics differ from `0x0053c520` in `z_unpacked.exe`.

## Pre-flight
1. `git status` clean; `TASK-23-00C` is Completed.
2. Verify `jx2-protocol` exposes typed `S2cPlayerPkSync` (`TASK-23-00A`).

## Steps
### Step 1 — `crates/jx2-world/src/{pk.rs,action_duration.rs,player_effect.rs}`
1. Handle typed `S2C 0x3a sub 2` and store spar target NPC ID from `sub 4`; expose `build_pk_mode_packet` caller for `C2S 0x2b` (`pk.rs`).
2. Consume `ankylose_speed_rate` in `action_duration.rs` (`U-22-92-2`) and wire status-attached `.3e` effect triggers + debounce in `player_effect.rs:43` (`TODO(FEAT-13-COMBAT)`).

Run: `cargo test -p jx2-world --test world_pk_sync_tests --test world_action_duration_tests`
Expect: PK sync and action duration tests pass.

### Step 2 — `crates/jx2-combat/src/{cooldown.rs,status.rs,roster.rs,missile/engine.rs}`
1. Implement `attr 0x16f` instant cooldown reset and `attr 0x14d..0x152` equipment cooldown reduction aggregation in `cooldown.rs` (removing `TODO(FEAT-13-04-EQUIP)`).
2. Wire `SkillModifierSync` (`0x6e`) remaining fields in `roster.rs`, `CombatStatus` `word_9`/`dword_7`/tail in `status.rs`, and secondary speed modifiers `attr[0x97]/[0x98]/[0xa2]/[0x153..=0x157]` in `missile/engine.rs` (removing `TODO(FEAT-22-92-U1)`).

Run: `cargo test -p jx2-combat --test combat_cooldown_tests --test missile_engine_tests`
Expect: cooldown and missile speed scaling tests pass.

## Do NOT touch
- `crates/jx2-protocol/**`, `crates/jx2-app/**`, `crates/jx2-world/src/sync.rs`, `crates/jx2-world/src/entity.rs`, `crates/jx2-screens/src/host.rs`.

## Done when
- [x] `C2S 0x2b` PK mode/spar/enmity packet builder has active production caller via `pk.rs` & `S2C 0x3a sub 2`/spar target ID are stored
- [x] `TODO(FEAT-13-04-EQUIP)` and `TODO(FEAT-22-92-U1)` removed with unit tests verifying `0x16f`, `0x14d..0x152`, and `0x97/0x98/0xa2/0x153..0x157`
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib`, `cargo test -p jx2-combat --test combat_cooldown_tests --test missile_engine_tests`, `cargo test -p jx2-world --test world_pk_sync_tests --test world_action_duration_tests --test combat_status_sync_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat -p jx2-world --lib --test combat_cooldown_tests --test missile_engine_tests --test world_pk_sync_tests -- -D warnings` and `cargo fmt -p jx2-combat -p jx2-world -- --check`
- [x] Sweep: `TODO(FEAT-13-04-EQUIP)` and `TODO(FEAT-22-92-U1)` in `crates/` return 0 hits

## Log (one line per work session, maximum 5)
- 2026-12-15: Completed via Swarm (`exec-4` `gemini-4-hydrogen-medium`, escalated `fix-4-1` `gemini-4-hydrogen-high`, `review-4-2` `gemini-4-neon-high` APPROVED).

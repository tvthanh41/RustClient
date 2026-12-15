# TASK-22-98A: Fix Basic-Attack / Empty `BurstTime` Rapid-Click Exploit & Release-Frame Cooldown Truncation

- **Status:** `[x]` Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1h — stop and re-plan before exceeding 2h
- **Priority:** `CRITICAL`
- **Complexity:** `[Complexity: Low]` (`Neon - Low`)
- **Feature:** FEAT-22 — Live Client Playability & Legacy Parity Remediation
- **Depends on:** [TASK-22-92B](Task-22-92B.md)
- **Evidence:** [`docs/evidence/left-click-auto-attack-and-burst-time-gate.md`](../../evidence/left-click-auto-attack-and-burst-time-gate.md) (§1, §3)

## Context & Problem Statement

Players can rapid-click basic/starter left-click skills to deal continuous damage with virtually no attack delay (`~18 attacks/sec`), a critical combat exploit. Two defects in the local cast-timing and cooldown path cause this:

1. **Empty `BurstTime` collapses to `1` tick (`crates/jx2-app/src/game_session.rs:7402-7407`):** In canonical `Client-2021-Offline-Original` (`shiina.pak` under `EopiVip.ini`: `40` `CastInLeftKey == 1` skills have empty `BurstTime`, of which `39` — including starter `(chiêu)` martial sub-skills `483..486, 488` such as `Thái Tổ Trường Quyền`, `Trung Bình Kiếm Pháp`, `Khai Sơn Côn Pháp` — also have no Lua `skill_burst_time`; `update_c.pak` under `package.ini` has `35` empty rows). `SkillTable::parse_raw_bytes` parses empty `BurstTime` as `0`, so `.or_else(|| combat_row.map(|r| r.burst_time))` yields `Some(0)`, bypassing `.unwrap_or(17)` and clamping via `.max(1)` to `base_burst_time = 1` tick (`55.5 ms`).
2. **Release-frame cooldown overwrite truncates `scaled_ankylose` (`crates/jx2-world/src/world.rs:2671-2680`):** `GameSession::request_cast` (`7545-7552`) already records `action_offset = total_frames` (`release_frame + scaled_ankylose`) at cast entry, matching legacy `KNpc::DoAttack` (`0x004a3b73 -> 0x0051a7b0`). When `WorldState::step_entity_tick` reaches `cast.release_frame`, it overwrites the local player's cooldown with `action_offset = 0`, stripping `scaled_ankylose` ticks from the cooldown deadline.

## Scope & Files to Modify

- `crates/jx2-app/src/game_session.rs` (`GameSession::request_cast`, lines `7402-7407`)
- `crates/jx2-world/src/world.rs` (`WorldState::step_entity_tick`, lines `2671-2680`)
- `crates/jx2-app/tests/combat_cast_stages_tests.rs` (unit/integration tests)
- `crates/jx2-world/tests/combat_cast_fsm_tests.rs` (unit test for release-frame cooldown preservation)

## Concrete Implementation Contract

### 1. Filter non-positive `BurstTime` before `.unwrap_or(17)` in `GameSession::request_cast`
In `crates/jx2-app/src/game_session.rs` (`GameSession::request_cast`):
```rust
let base_burst_time = level_data
    .as_ref()
    .and_then(|d| d.attr_value("skill_burst_time"))
    .filter(|&v| v > 0)
    .or_else(|| combat_row.map(|r| r.burst_time).filter(|&v| v > 0))
    .unwrap_or(17);
```
- When `skill_burst_time` is absent or `<= 0` AND `combat_row.burst_time` is `0` (empty `BurstTime` in `skills.txt`), `base_burst_time` falls back to `17` ticks (`scaled_burst = 18` at `attack_speed = 100`), matching default normal attack cadence and blocking rapid-click spam via both FSM `NpcDoing::Attack` duration (`18` ticks) and `CombatCooldowns` (`deadline = loop_rate + total_frames + cooldown_delay_ticks`).
- Positive `skill_burst_time` (e.g. Lua override on skill `46`) and positive `combat_row.burst_time` (e.g. `IDs 1..17` with `17`, and `126`, `127`, `130` with `28` in `shiina.pak`) continue to take precedence unchanged.

### 2. Remove redundant release-frame cooldown overwrite in `WorldState::step_entity_tick`
In `crates/jx2-world/src/world.rs` (`WorldState::step_entity_tick`, `NpcDoing::Attack` branch):
- Remove the `if Some(key) == self.local_player { self.cooldowns.record_cooldown(...); }` block at lines `2671-2680` that overwrote cooldowns with `action_offset = 0` upon hitting `cast.release_frame`.
- Keep deferred `skill_type == 7` leap cooldown recording on `Special3` completion (`world.rs:2469`) untouched.
- Update any existing `combat_cast_fsm_tests.rs` assertion that explicitly expected `step_entity_tick` to write a cooldown on release frame (verify why it existed; only update if it tested the legacy-divergent overwrite itself, and add a test verifying entry-recorded `total_frames` cooldown is NOT shortened at `release_frame`).

## Required Tests (Allowed + Blocked / Boundary Paths)

1. **`crates/jx2-app/tests/combat_cast_stages_tests.rs`:**
   - **Blocked path (rapid-click exploit regression):** For a left-click skill with `burst_time == 0` (empty `BurstTime` in `skills.txt`, e.g., starter skill `483` or fixture skill with `burst_time = 0`, `ankylose_time = 0`, `cooldown = 0`):
     - First `request_cast` at tick `T` returns `CastDecision::Admitted`, emits 1 `C2sNpcCommandSync::attack`, and sets `total_frames == 18` (at `attack_speed = 100`).
     - Immediate repeated `request_cast` calls at ticks `T`, `T + 1`, ..., `T + 17` are **rejected** (`CastRejection::OnCooldown` / FSM gate) and emit **0** additional packets.
   - **Allowed path (after full interval):** Once ticks advance to `T + 18` (animation + cooldown complete), `request_cast` is `Admitted` again and emits the 2nd attack packet.
   - **Ankylose boundary path:** For a skill with `burst_time = 10`, `ankylose_time = 8`, `cooldown = 0` (`release_frame = 10`, `total_frames = 18` at `attack_speed = 100`), verify that stepping past `release_frame` (`T + 10`) does **not** shorten the cooldown deadline — casts at `T + 11..T + 17` remain blocked until `T + 18`.
2. **`crates/jx2-world/tests/combat_cast_fsm_tests.rs`:**
   - Verify `step_entity_tick` crossing `release_frame` preserves an entry-recorded cooldown deadline (`T + release_frame + scaled_ankylose`) instead of overwriting it with `T + release_frame`.

## Out of Scope / STOP Conditions

- **Do NOT** implement continuous left-click auto-attack loop in this task — that is scoped to `TASK-22-98B`.
- **Do NOT** alter `SkillTable::parse_raw_bytes` to mutate `0` into `17` globally (skills with `Type == 7 | 14` or non-attack rows inspect raw `combat_row.burst_time`).
- **STOP** and ask if any existing `combat_cast_fsm_tests.rs` test relies on `world.rs:2672` for non-`request_cast` unit harness paths without a clean migration path.

## Done When

- `cargo test -p jx2-app --test combat_cast_stages_tests` passes (0 failures).
- `cargo test -p jx2-world --test combat_cast_fsm_tests` passes (0 failures).
- `cargo clippy -p jx2-app -p jx2-world --tests -- -D warnings` passes cleanly.

## Log

- `2026-12-15`: Completed `TASK-22-98A` (`exec-1` `gemini-4-neon-low`, `fix-1-1` `gemini-4-neon-high`, `review-1-2` `gemini-4-neon-high` APPROVED). Filtered non-positive `BurstTime` before `.unwrap_or(17)` in `GameSession::request_cast` and `apply_attack_cast_state`, removed redundant release-frame cooldown overwrite in `WorldState::step_entity_tick`, and verified with `combat_cast_stages_tests` (10/10) and `combat_cast_fsm_tests` (15/15).

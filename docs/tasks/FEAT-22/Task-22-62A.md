# TASK-22-62A: Parse `BurstSpeed`/`AnkyloseSpeed` and implement 3-phase `Special1..Special3` leap trajectory in `jx2-combat` and `jx2-world`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 5h
- **Depends on:** [TASK-22-60B](Task-22-60B.md) (must be Completed)
- **Evidence:** [docs/evidence/khinh-cong-leap-trajectory.md](../../evidence/khinh-cong-leap-trajectory.md) (§1–§3, §5)

## Goal
Parse `BurstSpeed` and `AnkyloseSpeed` from `skills.txt` and implement legacy 3-phase `Special1 -> Special2 -> Special3` leap movement with `JumpMoveStep` (`<= 31` MPS sub-steps and `BarrierResult::is_jumpable()`) for `skill_type == 7 | 14` in `jx2-world`.

## STOP — report back, do not improvise, if:
- `skills.txt` column indices for `BurstSpeed` / `AnkyloseSpeed` do not match `44` / `46` (verify against header names `"BurstSpeed"` / `"AnkyloseSpeed"`).
- `step_entity_fsm` (`crates/jx2-world/src/world.rs`) has a hidden invariant preventing `Special1..=Special3` from chaining inside `step_entity_fsm`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Read `crates/jx2-combat/src/data/skill_def.rs` `SkillCombatRow` parser and `crates/jx2-world/src/world.rs` `step_entity_fsm` (`~line 1895`).

## Steps
### Step 1 — `crates/jx2-combat/src/data/skill_def.rs`, symbol `SkillCombatRow`
Add `pub burst_speed: i32` and `pub ankylose_speed: i32` (default `0`), parsed from columns `BurstSpeed` (col 44) and `AnkyloseSpeed` (col 46).

Run: `cargo test -p jx2-combat --lib`
Expect: `jx2-combat` unit tests pass.

### Step 2 — `crates/jx2-world/src/entity.rs`, symbols `LeapTrajectoryState`, `WorldEntity`, `NpcCommand`
Add `LeapTrajectoryState` (`skill_id: u16, skill_level: u8, skill_type: i32, dir64: u8, speed: i32, up_frames: u16, mid_frames: u16, down_frames: u16, target_mps: (i32, i32)`) and `pub leap: Option<LeapTrajectoryState>` on `WorldEntity`. Add `NpcCommand::Leap { skill_id: u16, skill_level: u8, skill_type: i32, target_x: i32, target_y: i32, up_frames: i32, down_frames: i32, speed: i32 }` implementing `0x004aa380..0x004aa613` (`threshold = (up_frames - 5) * speed + (down_frames - 5) * speed`; if `dist <= threshold`, `mid_frames = 0` and `up = down = dist / (2 * speed) + 5`, else `mid_frames = (dist - threshold) / speed + 1`), setting `doing = NpcDoing::Special1`, `total_frames = up_frames`, `cur_frame = 0`, and facing `dir64`.

### Step 3 — `crates/jx2-world/src/world.rs`, symbol `WorldState::step_entity_fsm`
Implement 3-phase leap stepping (`0x004a61d0..0x004a6524`, `0x004a5a00..0x004a5b20`):
- `NpcDoing::Special1`: hold `cur_frame < 5`; when `cur_frame >= 5`, advance `speed` MPS along `dir64` in sub-steps `<= 31` checking `ObstacleGrid::query_barrier(...).is_jumpable()` (stopping phase early if blocked); on completion (`cur_frame >= total_frames`) transition to `Special2` (`total_frames = mid_frames`) if `mid_frames > 0`, else `Special3` (`total_frames = down_frames`).
- `NpcDoing::Special2`: advance every tick by `speed` along `dir64`; on completion transition to `Special3` (`total_frames = down_frames`).
- `NpcDoing::Special3`: on entry (`0x004a47b5..0x004a47ea`), if `skill_type == 14` snap to `target_mps` when jumpable; advance while `cur_frame <= total_frames.saturating_sub(5)`; on completion clear `entity.leap = None` and transition to `Stand`.

### Step 4 — `crates/jx2-world/src/sync.rs`, symbol `WorldSyncHandler::on_npc_command_sync`
1. When `cmd_kind` is attack/cast (`0x03 | 0x19`) and `skills.get(skill_id)` has `skill_type == 7 | 14`, dispatch `NpcCommand::Leap` using `SkillCombatRow::{burst_time, ankylose_time, burst_speed}` (and update `active_cast`) instead of stationary `NpcCommand::Attack`.
2. When `cmd_kind == 0x07` (`Jump`), dispatch `NpcCommand::Jump { target_mps_x: p.param_x, target_mps_y: p.param_y }` instead of `NpcCommand::Action { doing: NpcDoing::Jump, frames: None }`.

### Step 5 — NEW `crates/jx2-world/tests/leap_skill_tests.rs`
Test `compute_leap_trajectory` (`dist <= threshold` vs `dist > threshold`), Skill `20` (`BurstTime=8, BurstSpeed=30, AnkyloseTime=8`) advancing `Special1 -> Special2 -> Special3 -> Stand` in the cast direction across jumpable obstacles and stopping on solid walls, `skill_type == 14` teleport on `Special3`, and `S2C 0x26` `cmd_kind = 0x19` / `0x07` remote leap/jump movement.

Run: `cargo test -p jx2-world --test leap_skill_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-app/src/game_session.rs` `request_cast` (owned by `TASK-22-62B`).
- `crates/jx2-world/src/render_bridge.rs` & `visual_action.rs` (owned by `TASK-22-62B`).

## Done when
- [x] `SkillCombatRow` parses `burst_speed` and `ankylose_speed` (`crates/jx2-combat/src/data/skill_def.rs`).
- [x] `WorldState::step_entity_fsm` executes 3-phase `Special1 -> Special2 -> Special3 -> Stand` horizontal sub-stepping with `BarrierResult::is_jumpable()` (`crates/jx2-world/src/world.rs`).
- [x] `on_npc_command_sync` routes `skill_type == 7 | 14` to `NpcCommand::Leap` and `cmd_kind == 0x07` to `NpcCommand::Jump` (production callers: `WorldSyncHandler::on_npc_command_sync`, `WorldState::step_entity_fsm`).
- [x] `leap_skill_tests` passes, verifying position displacement along `dir64` and barrier stop.
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test skill_level_parser_tests` and `cargo test -p jx2-world --lib --test leap_skill_tests --test fsm_and_movement_tests --test combat_cast_fsm_tests --test world_npc_doing_sync_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat --lib --test skill_level_parser_tests -- -D warnings`, `cargo clippy -p jx2-world --lib --test leap_skill_tests --test fsm_and_movement_tests --test combat_cast_fsm_tests --test world_npc_doing_sync_tests -- -D warnings`, and `cargo fmt -p jx2-combat -p jx2-world -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Parsed `BurstSpeed`/`AnkyloseSpeed` in `SkillCombatRow`, added `LeapTrajectoryState`/`compute_leap_trajectory`/`NpcCommand::Leap` and `jump_move_step` 3-phase `Special1..Special3` stepping with `on_npc_command_sync` routing for `skill_type == 7 | 14` and `0x07` Jump; tests 62 passed (19 jx2-combat + 43 jx2-world); clippy/fmt clean.
- 2026-12-11: 4 Neon — fix iteration 1: cleared stale `entity.leap` in `reset_to_on_stand`, `on_npc_normal_sync`, and `WorldState::sync_world` with regression test, and updated `step_entity_fsm`/`can_change_doing_for_entity` doc comments; tests 63 passed (19 jx2-combat + 44 jx2-world); clippy/fmt clean.

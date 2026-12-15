# TASK-22-99A: Parse `FollowingSkill*` Columns, Fix `BurstSpeed` Scaling, and Preserve `TargetType == 1` Hostile Chase & Wire Target

- **Status:** `[x]` Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 2.5h
- **Priority:** `CRITICAL`
- **Complexity:** `[Complexity: Medium]` (`Neon - Medium`)
- **Feature:** FEAT-22 — Live Client Playability & Legacy Parity Remediation
- **Depends on:** [TASK-22-98B](Task-22-98B.md)
- **Evidence:** [`docs/evidence/rush-skill-type20-and-following-skill-chain.md`](../../evidence/rush-skill-type20-and-following-skill-chain.md) (§1, §2, §3, §4, §5)

## Context & Problem Statement

Using `[Bí Điển] Hỗn Độn Trấn Nhạc Chưởng` (`ID = 30235`, `Type = 20`, `TargetType = 1`, `UseRange = 600`, `BurstTime = 54`, `BurstSpeed = -100`, `FollowingSkillID = 993`) exposed three data/targeting/timing defects at the `jx2-combat` and `jx2-app` seam:

1. `SkillCombatRow` parses `FollowingSkillID` (`89`) but does not parse `FollowingSkillBurstMode` (`GetParam(0x14)`) or `FollowingSkillTargetType` (`GetParam(0x15)`).
2. `GameSession::request_cast_inner` (`crates/jx2-app/src/game_session.rs:7609-7616`) ignores `combat_row.burst_speed` and `combat_row.ankylose_speed` (defaulting to `100` whenever Lua omits `skill_burst_speed_percent`), and `compute_scaled_burst_or_ankylose` (`crates/jx2-combat/src/missile/engine.rs:1127-1129`) returns hardcoded `1.0` for negative `skill_speed_percent` instead of `(-skill_speed_percent) / 100.0` (`0x0059d3c4..0x0059d3e3`). As a result, `30235`'s `BurstSpeed = -100` gets scaled by `cast_speed` and `993`'s `BurstSpeed = 200` is ignored (`18` ticks instead of `9`).
3. When right-clicking a hostile target with a `TargetType == 1` skill (`30235`), `cast_targeted_or_chase` sends `CastTarget::Entity` directly into `validate_cast`, which rewrites `Entity -> GroundMps` and clamps out-of-range casts into empty air instead of chasing (`0x0040c7a4..0x0040c862`), and sends frozen `WireAttackTarget::GroundMps` instead of `WireAttackTarget::EntityId` (`-1, target_dw_id`) for live server resolution (`0x6a1eac`).

## Scope & Files to Modify

- `crates/jx2-combat/src/data/skill_def.rs` (`SkillCombatRow`, `SkillColumnIndices`, `SkillTable::parse_raw_bytes`)
- `crates/jx2-combat/src/missile/engine.rs` (`compute_scaled_burst_or_ankylose`)
- `crates/jx2-app/src/game_session.rs` (`cast_targeted_or_chase`, `check_pending_chase_attack`, `request_cast_inner`)
- `crates/jx2-combat/tests/combat_validator_tests.rs` (preserve `KSkill::CanCast` `TargetType == 1` parity; no regression)
- `crates/jx2-app/tests/combat_cast_stages_tests.rs` & `crates/jx2-app/tests/combat_input_routing_tests.rs`

## Concrete Implementation Contract

### 1. Parse `FollowingSkillBurstMode` & `FollowingSkillTargetType` (`jx2-combat`)
In `crates/jx2-combat/src/data/skill_def.rs`:
- Add fields to `SkillCombatRow` (defaulting to `0`):
  - `pub following_skill_burst_mode: i32` (column `"FollowingSkillBurstMode"`, `0x883fe0`)
  - `pub following_skill_target_type: i32` (column `"FollowingSkillTargetType"`, `0x883ff8`)
- Wire both column names in `SkillColumnIndices::from_header` and populate them in `SkillTable::parse_raw_bytes` using `parse_cell_i32(&cells, idx, 0)`.

### 2. Negative `BurstSpeed` negation & `combat_row` fallback (`jx2-combat` + `jx2-app`)
- In `crates/jx2-combat/src/missile/engine.rs` (`compute_scaled_burst_or_ankylose`):
  - For `skill_speed_percent < 0` (when `normalized_type != 0`), compute `f_rate = (f64::from(skill_speed_percent.saturating_neg()) / 100.0) as f32` (do not add `cast_speed`), matching `z_unpacked.exe 0x0059d3c4..0x0059d3e3`.
- In `crates/jx2-app/src/game_session.rs` (`request_cast_inner`):
  - Resolve `burst_speed_pct` as: Lua `"skill_burst_speed_percent"` -> `combat_row.burst_speed` (when `!= 0`) -> `100` (matching `0x0059b211` default `0x64` when empty/0 in `skills.txt`).
  - Resolve `ankylose_speed_pct` as: Lua `"skill_ankylose_speed_percent"` -> `combat_row.ankylose_speed` (when `!= 0`) -> `100`.
  - Keep `skill_type == 7 | 14` leap speed reading raw `combat_row.burst_speed` unchanged.

### 3. `TargetType == 1` hostile entity right-click chase & `EntityId` wire target (`jx2-app`)
Match `OperationRequest(2)` (`0x0040c7a4..0x0040c862`) + chase loop (`0x0058fd00..0x0058ffdb`) without breaking `validate_cast` (`KSkill::CanCast` `0x00598309` parity):
- In `crates/jx2-app/src/game_session.rs`:
  - In `cast_targeted_or_chase` (and `check_pending_chase_attack`): before admitting a `TargetType == 1` cast against a live **hostile** entity (`skill_type != 8`), check `mps_distance(actor_pos, target_pos) > max_range_mps` (`max_range_mps > 0`). If out of range, enter/continue `PendingChaseAttack` (`chasing = true`) instead of letting `validate_cast` clamp to an empty ground coordinate.
  - When a `TargetType == 1` cast targeting a live **hostile** entity is admitted within `max_range_mps`, preserve `WireAttackTarget::EntityId(target_dw_id)` on `C2sNpcCommandSync::attack` (and `entity.last_attack_target` / `ActiveCastState::target`), while resolving `(target_x, target_y)` to the target's live MPS for local facing (`NpcCommand::Attack`).
  - Direct ground clicks (`CastTarget::GroundMps`) and non-hostile clicks continue to normalize/clamp via `validate_cast` unchanged (`combat_validator_tests.rs:474-512` stays green).

## Required Tests (Allowed + Blocked / Boundary Paths)

1. **`crates/jx2-combat/src/data/skill_def.rs` unit test:** Parses `FollowingSkillID`, `FollowingSkillBurstMode`, and `FollowingSkillTargetType` (including empty/missing columns defaulting to `0`).
2. **`crates/jx2-combat/src/missile/engine.rs` unit test:** `compute_scaled_burst_or_ankylose` with `skill_speed_percent = -100` ignores `cast_speed = 50` (`scaled = 54` for `base = 54`), `-200` yields `27` for `base = 54`, and `+200` yields `9` for `base = 18` at `cast_speed = 0`.
3. **`crates/jx2-app/tests/combat_input_routing_tests.rs`:**
   - Out-of-range (`dist = 750 > 600`) right-click on a hostile mob with a `TargetType == 1, UseRange == 600` skill (`30235`) enters `PendingChaseAttack` and emits `MoveTo` instead of clamping and firing into empty ground.
   - Once chased within `<= 600` MPS (or clicked initially within `<= 600` MPS), emits `C2sNpcCommandSync::attack` with `WireAttackTarget::EntityId(target_dw_id)` (not `GroundMps`).
   - Direct ground right-click beyond `600` MPS still clamps to `600` MPS and emits `WireAttackTarget::GroundMps`.
4. **`crates/jx2-app/tests/combat_cast_stages_tests.rs`:** Verify `combat_row.burst_speed = -100` (`30235`) produces `total_frames = 54` regardless of `cast_speed`, and `combat_row.burst_speed = 200` (`993`) produces `total_frames = 9` and `burst_speed_rate = 200`.

## Out of Scope / STOP Conditions

- **Do NOT** implement `Type == 20` per-tick rush movement (`TASK-22-99B`) or `FollowingSkillID` chaining (`TASK-22-99C`).
- **Do NOT** change `validate_cast` for `TargetType == 1` in a way that breaks `combat_validator_tests::normalizes_target_types_and_self_fallbacks`.
- **STOP** and re-plan if any existing `TargetType == 1` test in `jx2-app` asserts out-of-range hostile entity clicks must clamp instead of chasing.

## Done When

- `cargo test -p jx2-combat --lib` passes (0 failures).
- `cargo test -p jx2-combat --test combat_validator_tests` passes (0 failures).
- `cargo test -p jx2-app --test combat_input_routing_tests --test combat_cast_stages_tests` passes (0 failures).
- `cargo clippy -p jx2-combat -p jx2-app --tests -- -D warnings` passes cleanly.

## Log

- `2026-12-15`: Completed via `auto-task-runner` (`exec-1` Hydrogen-Medium, `fix-1-1` Hydrogen-High, `review-1-2` Neon-High). Scoped tests, clippy, and fmt passed.

# TASK-22-99B: Implement `Type == 20` (`KSkill::OnRush`) Per-Tick Dash Movement, Early-Stop Release & Entry Cooldown Parity

- **Status:** `[x]` Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 3.5h
- **Priority:** `CRITICAL`
- **Complexity:** `[Complexity: High]` (`Neon - High`)
- **Feature:** FEAT-22 — Live Client Playability & Legacy Parity Remediation
- **Depends on:** [TASK-22-99A](Task-22-99A.md)
- **Evidence:** [`docs/evidence/rush-skill-type20-and-following-skill-chain.md`](../../evidence/rush-skill-type20-and-following-skill-chain.md) (§1, §2, §5)

## Context & Problem Statement

All `29` `Type == 20` (`0x14`) rush/dash skills in `skills.txt` — including `[Bí Điển] Hỗn Độn Trấn Nhạc Chưởng` (`ID = 30235`, `BurstTime = 54`, `skill_param1 = 100` MPS/tick) — currently execute as stationary `NpcCommand::Attack` casts in `jx2-world`. The caster does not move locally for the full 54-tick (`3.0 s`) attack window while the server rushes at `100` MPS/tick (`~6` ticks / `0.33 s`), stops at `dist < 64` MPS, and snaps `cur_frame` to `release_frame`. This causes severe client/server position desync (`> 400` MPS `S2C 0x25` hard snaps) and wrong entry cooldown (`action_offset = 54` instead of `0`).

## Scope & Files to Modify

- `crates/jx2-world/src/entity.rs` (add `RushState` on `WorldEntity`)
- `crates/jx2-world/src/world.rs` (`step_entity_fsm` `NpcDoing::Attack` rush stepping, `end_rush_and_snap_to_release`, and rush cleanup on state cancel/snap)
- `crates/jx2-world/src/sync.rs` (`apply_attack_cast_state` for remote/synced `Type == 20` casts and accurate `ankylose_time`-based `total_frames`)
- `crates/jx2-app/src/game_session.rs` (`request_cast_inner`: attach `RushState` from `skill_param1` and record entry cooldown with `action_offset = 0` for `skill_type == 17 | 20`)
- `crates/jx2-world/tests/combat_cast_fsm_tests.rs` & `crates/jx2-app/tests/combat_cast_stages_tests.rs`

## Concrete Implementation Contract

### 1. Add `RushState` on `WorldEntity` (`crates/jx2-world/src/entity.rs`)
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RushState {
    pub speed_mps_per_tick: i32,
    pub allow_pass_target: bool,
    pub target_mps: (i32, i32),
}
```
- Store `pub rush: Option<RushState>` on `WorldEntity` (default `None`).
- Clear `entity.rush = None` whenever an entity leaves `NpcDoing::Attack` (e.g., `Stand`, `Death`, `Corpse`, `Hurt`, `Knockdown`, `halt_local_movement` on authoritative snap, or `Attack` completion).

### 2. Per-tick `KSkill::OnRush` & `EndRushAndSnapToRelease` (`crates/jx2-world/src/world.rs`)
Match `z_unpacked.exe 0x0059c660..0x0059c902` & `0x004ac150..0x004ac238` (server `0x6a9a50..0x6a9de0` & `0x5ce32c`):
- Inside `WorldState::step_entity_fsm` (`NpcDoing::Attack` branch), when `entity.rush` is `Some(rush)` and `active_cast.is_some_and(|c| !c.released)`:
  1. If `entity.immobilize_root || (entity.attr_c2 & 1) != 0` (legacy `attr[0xa8] & 2`): call `end_rush_and_snap_to_release(key)` and do not move.
  2. Otherwise, advance along `entity.dir` (captured at `Attack` entry) using `jump_move_step` (reuse `advance_leap_step` / `jump_move_step` obstacle + subworld check):
     - Run `rush.speed_mps_per_tick / 31` full `31`-MPS substeps, followed by one remainder substep of `rush.speed_mps_per_tick % 31` MPS (if `> 0`).
     - Refresh `target_mps` from live entity position when `active_cast.target` is `WireAttackTarget::EntityId(dw_id)` and that target exists; otherwise use `rush.target_mps`.
     - After each substep, if `!rush.allow_pass_target`:
       - If the substep was obstacle-blocked OR `mps_distance(cur_mps, target_mps) < 64`: call `end_rush_and_snap_to_release(key)` and break out of the substep loop immediately.
  3. **`end_rush_and_snap_to_release(key)` (`0x004ac150..0x004ac238`):**
     - Clear `entity.rush = None`.
     - Set `entity.cur_frame = cast.release_frame` (so the release check on the same tick transitions `Attack -> Cast` and fires `CastReleaseEvent` / end SFX, and if `release_frame == total_frames` as on `30235`, completes cleanly).
     - For `Some(key) == self.local_player`, refresh cooldown via `self.cooldowns.record_cooldown(cast.skill_id, self.current_tick, cast.total_frames.saturating_sub(cast.release_frame), cast.cooldown_delay_ticks, 0, timing_adjust)`.
- **Order invariant:** Run the rush step **before** the `entity.cur_frame >= cast.release_frame` check so arrival on tick `N` snaps `cur_frame = release_frame` and triggers release on tick `N` (matching `0x004a6ad3 -> 0x004a6b2a -> 0x004a3e50`).

### 3. Attach `RushState` & `action_offset = 0` on local and synced casts (`jx2-app` + `jx2-world`)
- In `crates/jx2-app/src/game_session.rs` (`request_cast_inner`):
  - For `skill_type == Some(20)`: read `param1 = level_data.as_ref().and_then(|d| d.attr_value("skill_param1")).unwrap_or(0)`. If `param1 != 0`, set `entity.rush = Some(RushState { speed_mps_per_tick: param1.abs(), allow_pass_target: param1 < 0, target_mps: (target_x, target_y) })`.
  - For `matches!(skill_type, Some(17 | 20))`: record entry cooldown with **`action_offset = 0`** instead of `total_frames` (`0x004a3b32..0x004a3b71`, server `0x5b9961..0x5b99bc`).
  - Also exclude `skill_type == 20` from `retain_continue` auto-repeat in `cast_targeted_or_chase`? Check: keep `retain_continue` governed by `continue_attack && !is_leap && hostile` (only `7 | 14` are excluded; `30235` is right-click single-shot unless Shift is held, and `216`-tick cooldown gates any repeat).
- In `crates/jx2-world/src/sync.rs` (`apply_attack_cast_state`):
  - Compute `ankylose_frames` from `combat_row.ankylose_time` (scaled by `action_rate` when `> 0`) instead of hardcoded `+ 4` when `combat_row` is `Some` (so `30235` and `993` with `AnkyloseTime == 0` have `total_frames == release_frame`).
  - When `skill_type == 20`, attach `RushState` on synced entities if `skill_param1` is available or non-zero (for remote player/NPC `Type == 20` visuals; default `0` if script unavailable in `WorldState`, without erroring).

## Required Tests (Allowed + Blocked / Boundary Paths)

1. **`crates/jx2-world/tests/combat_cast_fsm_tests.rs`:**
   - **Normal arrival (`30235` profile):** Entity starts `560` MPS from target with `speed = 100`, `allow_pass_target = false`, `release_frame = 54`, `total_frames = 54`, `cooldown = 216`. Advances `~100` MPS/tick in `31`-MPS substeps and stops within `< 64` MPS of target by tick `6` (not tick `54`), snapping `cur_frame` to `54`, emitting `CastReleaseEvent`, and keeping local cooldown deadline at `current_tick + 216`.
   - **Barrier block:** Obstacle in path stops the rush early and invokes `end_rush_and_snap_to_release` when `allow_pass_target == false`.
   - **Pass-through (`skill_param1 < 0`):** `allow_pass_target == true` does NOT stop at `< 64` MPS and continues rushing through target until `cur_frame >= release_frame`.
   - **Rooted (`immobilize_root = true`):** Immediately ends rush without moving and snaps to `release_frame`.
2. **`crates/jx2-app/tests/combat_cast_stages_tests.rs`:**
   - Local cast of `Type == 20` (`30235`, `skill_param1 = 100`, `BurstTime = 54`, `cooldown = 216`) records entry cooldown with `action_offset = 0` (`deadline = start_tick + 216`, not `start_tick + 270`), attaches `RushState`, and advances local entity toward target on tick steps.

## Out of Scope / STOP Conditions

- **Do NOT** implement `FollowingSkillID` chaining (`TASK-22-99C`) or `skill_param2` periodic AoE (`U-22-99-1`).
- **STOP** and re-plan if `jump_move_step` in `crates/jx2-world/src/movement.rs` clamps speed differently than `<= 31` MPS or fails to report obstacle blocking cleanly when `obstacle_grid` is `None`.

## Done When

- `cargo test -p jx2-world --test combat_cast_fsm_tests` passes (0 failures).
- `cargo test -p jx2-app --test combat_cast_stages_tests` passes (0 failures).
- `cargo clippy -p jx2-world -p jx2-app --tests -- -D warnings` passes cleanly.

## Log

- `2026-12-15`: Completed via `auto-task-runner` (`exec-2` Hydrogen-High, `review-2-1` Neon-High). Scoped tests, clippy, and fmt passed.

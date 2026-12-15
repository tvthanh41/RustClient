# TASK-22-99C: Implement `FollowingSkillID` Automatic Cast Chaining (`KNpc::OnAttack` `0x004a691d`) for Animation, `.3e` VFX & Missiles

- **Status:** `[x]` Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 3.5h
- **Priority:** `CRITICAL`
- **Complexity:** `[Complexity: High]` (`Neon - High`)
- **Feature:** FEAT-22 — Live Client Playability & Legacy Parity Remediation
- **Depends on:** [TASK-22-99B](Task-22-99B.md)
- **Evidence:** [`docs/evidence/rush-skill-type20-and-following-skill-chain.md`](../../evidence/rush-skill-type20-and-following-skill-chain.md) (§1, §3, §5)

## Context & Problem Statement

In `[Bí Điển] Hỗn Độn Trấn Nhạc Chưởng`, skill `30235` is only the dash preamble (`MissleID = 0`, empty VFX/sound, `AniBurstSkillNotOnHorse = 舍身诀(刀)` which does not exist for female player bodies `FM_SEX`/`FM_EFF`). All visible martial animation (`六合拳法`, present for all 4 player bodies), `.3e` VFX (`秘籍\mj007_a(混沌五岳拳).3e`), and client missiles (`5× MissleID = 105`) belong to **`FollowingSkillID = 993` (`Trấn Nhạc Chưởng Pháp`)**.

In legacy `KNpc::OnAttack` (`z_unpacked.exe 0x004a691d..0x004a6a3c`, server `0x5bedb2..0x5beecd`), finishing an `Attack`/`Cast` whose skill has `FollowingSkillID > 0` and `FollowingSkillBurstMode ∈ {0, 1}` immediately chains into `DoAttack` for `FollowingSkillID` at the same skill level without sending any extra C2S packet. In Rust (`crates/jx2-world/src/world.rs:2671-2728`), completing `Attack`/`Cast` unconditionally transitions to `NpcDoing::Stand` and drops `active_cast`, so `993` never plays.

## Scope & Files to Modify

- `crates/jx2-world/src/entity.rs` (add `following_chain_depth: u8` on `ActiveCastState` to prevent infinite loops)
- `crates/jx2-world/src/world.rs` (`step_entity_fsm` `Attack`/`Cast` completion hook calling `try_chain_following_skill`)
- `crates/jx2-world/tests/combat_cast_fsm_tests.rs` (unit/integration tests for `30235 -> 993` rush + follow-up chain, VFX, missiles, and cycle/mode guards)
- `crates/jx2-app/tests/combat_cast_stages_tests.rs` (end-to-end `GameSession` test confirming 1 C2S packet for `30235`, 0 extra C2S packets for `993`, dash arrival, and `993` animation/VFX/missile state)

## Concrete Implementation Contract

### 1. Chain depth guard (`crates/jx2-world/src/entity.rs`)
- Add `pub chain_depth: u8` to `ActiveCastState` (initialized to `0` on primary casts in `game_session.rs` and `sync.rs`).
- Cap chaining at `const MAX_FOLLOWING_CHAIN_DEPTH: u8 = 4;` in `crates/jx2-world/src/world.rs`.

### 2. `try_chain_following_skill` on `Attack`/`Cast` completion (`crates/jx2-world/src/world.rs`)
Match `z_unpacked.exe 0x004a691d..0x004a6a3c` & `SO2GameSvrD 0x5bedb2..0x5beecd`:
- Whenever `step_entity_fsm` completes an `active_cast` (`entity.cur_frame >= cast.total_frames`, in either the `NpcDoing::Attack` or `NpcDoing::Cast` branch):
  1. Look up `parent_row = self.skills.combat_row(cast.skill_id)`.
  2. Check:
     - `parent_row.following_skill_id > 0`
     - `matches!(parent_row.following_skill_burst_mode, 0 | 1)`
     - `cast.chain_depth < MAX_FOLLOWING_CHAIN_DEPTH`
     - `let Some(follow_def) = self.skills.get(following_id)` and `let Some(follow_row) = self.skills.combat_row(following_id)`
  3. Resolve target per `parent_row.following_skill_target_type`:
     - `0`: `WireAttackTarget::GroundMps { x: caster_mps.x, y: caster_mps.y }` — **preserve `entity.dir` unchanged** (matching `SO2GameSvrD 0x5b9b76..0x5b9b94`, which skips facing rotation when target == caster).
     - non-zero: preserve `cast.target` (and update `entity.dir` toward target if different from caster).
  4. Compute timing for `following_id` using `compute_scaled_burst_or_ankylose` and `compute_burst_speed_rate`:
     - `base_burst_time`: `follow_row.burst_time` (fallback `17` if `<= 0`).
     - `base_ankylose_time`: `follow_row.ankylose_time.max(0)`.
     - `burst_speed_pct`: `if follow_row.burst_speed != 0 { follow_row.burst_speed } else { 100 }`.
     - `ankylose_speed_pct`: `if follow_row.ankylose_speed != 0 { follow_row.ankylose_speed } else { 100 }`.
     - Use entity's `attack_speed` (fallback `100` if `<= 0`) and `cast_speed`.
     - `release_frame = scaled_burst.max(1) as u32`; `total_frames = release_frame.saturating_add(scaled_ankylose.max(0) as u32)`.
  5. Transition entity directly into the chained cast (NO C2S packet emitted):
     - Clear `self.presented_burst_casts.remove(&key)` and `self.spawned_burst_missiles.remove(&key)` so `993`'s VFX and missiles spawn cleanly.
     - Allocate a fresh `cast_seq = entity.allocate_cast_seq()` (so `WorldRenderBridge` detects the new `(skill_id=993, stage=0, cast_seq)` clip `六合拳法`).
     - Set `entity.doing = NpcDoing::Attack`, `entity.cur_frame = 0`, `entity.total_frames = total_frames`, `entity.last_skill_id = following_id`, `entity.last_skill_level = cast.skill_level`, `entity.last_attack_target = Some(follow_target)`, `entity.burst_speed_rate = follow_burst_speed_rate`, `entity.rush = None`.
     - Set `entity.active_cast = Some(ActiveCastState { skill_id: following_id, skill_level: cast.skill_level, target: follow_target, release_frame, total_frames, released: false, cooldown_delay_ticks: 0, cast_seq, chain_depth: cast.chain_depth + 1 })`.
     - Immediately invoke `self.spawn_cast_burst_effects(key, following_id, cast_seq)` and `self.queue_cast_start_missile_spawn(key)` (or allow tick `0` of `NpcDoing::Attack` to trigger them without double-spawning — pick one single trigger point and verify with tests that `LauncherBurstSFX_1` and missiles spawn **exactly once**).
- Note on `WorldRenderBridge` (`crates/jx2-world/src/render_bridge.rs:2006-2077`): verify no changes are needed because `active_cast.skill_id` (`993`) and new `cast_seq` already drive `resolve_skill_ani_name` (`六合拳法`) and `WorldState::skill_effects` (`秘籍\mj007_a(混沌五岳拳).3e`). If any render-bridge guard blocks re-triggering on `Attack -> Attack` skill swap, fix that guard and add a unit test in `render_bridge.rs`.

## Required Tests (Allowed + Blocked / Boundary Paths)

1. **`crates/jx2-world/tests/combat_cast_fsm_tests.rs`:**
   - **Full `30235 -> 993` rush + follow-up chain:** Entity casts `30235` (`Type=20`, `BurstTime=54`, `BurstSpeed=-100`, `FollowingSkillID=993`, `BurstMode=0`, `TargetType=0`, `skill_param1=100`) toward target `560` MPS away; skill `993` has `Type=1`, `BurstTime=18`, `BurstSpeed=200`, `MissleID=105`, `MissleWaitTime=6`, `MissleNum=5`, `LauncherBurstSFX_1 = 秘籍\mj007_a(混沌五岳拳).3e`.
     - After `6` ticks, rush stops `< 64` MPS from target and transitions into `993`: `entity.doing == NpcDoing::Attack`, `entity.last_skill_id == 993`, `entity.active_cast.unwrap().skill_id == 993`, `entity.burst_speed_rate == 200`, `entity.total_frames == 9`, `entity.dir` preserved facing target.
     - `world.skill_effects()` contains exactly 1 `秘籍\mj007_a(混沌五岳拳).3e` entry.
     - Stepping through `993`'s ticks spawns `MissleID = 105` missiles (with `MissleWaitTime = 6` scaled by `200%` -> `3` ticks) and returns to `NpcDoing::Stand` at tick `9` of `993`.
   - **Blocked mode (`FollowingSkillBurstMode = 2`):** Does NOT chain into `FollowingSkillID`; transitions to `NpcDoing::Stand`.
   - **Cycle guard (`A -> B -> A`):** Stops after `MAX_FOLLOWING_CHAIN_DEPTH` (`4`) transitions and returns to `NpcDoing::Stand` without infinite recursion.
2. **`crates/jx2-app/tests/combat_cast_stages_tests.rs`:**
   - Right-clicking a hostile mob within `600` MPS with `30235` emits **exactly 1** `C2sNpcCommandSync::attack` packet (for `30235` with `EntityId(mob)`), rushes to `< 64` MPS, automatically chains into `993` locally with **0** extra C2S packets, and spawns `993`'s `.3e` VFX and missiles.

## Out of Scope / STOP Conditions

- **Do NOT** emit a second `C2S 0x23` packet for `FollowingSkillID` (`993`) — `SO2GameSvrD` chains `993` autonomously on the server (`0x5beeb1`).
- **Do NOT** alter `skill_res.txt` or fabricate `舍身诀(刀).ani` for female bodies (legacy client itself omits it for `FM_SEX`/`FM_EFF`).
- **STOP** and re-plan if `WorldRenderBridge` drops `Attack -> Attack` clip transitions when `cast_seq` increments on the same `NpcDoing::Attack` state and requires invasive `render_bridge.rs` refactoring.

## Done When

- `cargo test -p jx2-world --test combat_cast_fsm_tests` passes (0 failures).
- `cargo test -p jx2-app --test combat_cast_stages_tests` passes (0 failures).
- `cargo clippy -p jx2-world -p jx2-app --tests -- -D warnings` passes cleanly.

## Log

- `2026-12-15`: Completed via `auto-task-runner` (`exec-3` Hydrogen-High, `review-3-1` Neon-High). Scoped tests, clippy, and fmt passed.

# TASK-22-62B: Wire local Khinh công leap dispatch in `GameSession` and `Special1..Special3` Skill 20 animations in `WorldRenderBridge`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3.5h
- **Depends on:** [TASK-22-61](Task-22-61.md), [TASK-22-62A](Task-22-62A.md) (must be Completed)
- **Evidence:** [docs/evidence/khinh-cong-leap-trajectory.md](../../evidence/khinh-cong-leap-trajectory.md) (§4, §5)

## Goal
Dispatch `NpcCommand::Leap` when casting `skill_type == 7 | 14` (Khinh công) locally in `GameSession::request_cast` and map `NpcDoing::Special1 | Special2 | Special3` with `active_cast` to `skill_res.txt` stage 0 (`AniBurst*`), airborne hold, and stage 1 (`AniEnd*`) animations in `WorldRenderBridge`.

## STOP — report back, do not improvise, if:
- `VisualRequestKey` (`crates/jx2-world/src/render_bridge.rs`) or `NpcVisualAction` tests break because non-leap `Special1..=Special3` (without `active_cast`) lost their fallback clip.
- `GameSession::request_cast` cooldown timing for `skill_type == 7` conflicts with `combat_cast_stages_tests`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TASK-22-62A` `NpcCommand::Leap` and `SkillCombatRow::burst_speed` are present.

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, symbol `GameSession::request_cast`
When `self.sim.world.skills.get(admitted.skill_id)` has `skill_type == 7 | 14`, build `NpcCommand::Leap { skill_id: admitted.skill_id, skill_level: admitted.skill_level, skill_type, target_x, target_y, up_frames: combat_row.map_or(8, |r| r.burst_time), down_frames: combat_row.map_or(8, |r| r.ankylose_time), speed: combat_row.map_or(30, |r| r.burst_speed) }` instead of `NpcCommand::Attack`. Keep outbound `C2sNpcCommandSync::attack(admitted.skill_id, admitted.skill_level, wire_target, 0, 0)` and `entity.active_cast` assignment intact, and start `cooldown` on `Special3` completion (or immediately if `burst_speed <= 0`).

Run: `cargo test -p jx2-app --lib`
Expect: `jx2-app` unit tests pass.

### Step 2 — `crates/jx2-world/src/render_bridge.rs` & `crates/jx2-world/src/visual_action.rs`
In `resolve_entity_skill_visual` (`crates/jx2-world/src/render_bridge.rs:976-1079`):
1. Extend the `matches!(entity.doing, ...)` guard to include `NpcDoing::Special1 | NpcDoing::Special2 | NpcDoing::Special3` when `entity.active_cast.is_some()`.
2. Map `NpcDoing::Special1` -> `(0, burst_clip)` (`AniBurstSkillOnHorse`/`AniBurstSkillNotOnHorse`, `0x004a1753`); `NpcDoing::Special2` -> hold `burst_clip` (`cast_stage = 0`, avoiding clip reset on `0x004a17b1`); `NpcDoing::Special3` -> `(1, end_clip.or(burst_clip))` (`AniEndSkill*`, `0x004a17c9`).
3. Ensure `VisualRequestKey::from_entity` differentiates `Special1..=Special3` when `active_cast` is `Some` (`cast_stage` transitions `0 -> 1` cleanly when entering `Special3`).
4. Update `action_mapping` doc/note in `crates/jx2-world/src/visual_action.rs:111-119` so `Special1..=Special3` remain valid in `full_action_inventory()` when `active_cast` is `None`.

### Step 3 — NEW `crates/jx2-app/tests/leap_cast_session_tests.rs` & `crates/jx2-world/tests/leap_skill_tests.rs`
1. In `crates/jx2-app/tests/leap_cast_session_tests.rs`: cast Skill `20` ("Khinh công") to `CastTarget::GroundMps` via `GameSession::request_cast`, step ticks via `step_and_render`, and assert the local player advances smoothly toward the cast target in `Special1 -> Special2 -> Special3 -> Stand` while emitting `C2S 0x23` `GroundMps`.
2. In `crates/jx2-world/tests/leap_skill_tests.rs`: verify `WorldRenderBridge` resolves Skill `20` `Special1` (`轻功-跃起`), holds through `Special2`, and switches to `Special3` (`Khinh công-Lạc Địa`) without restarting mid-air.

Run: `cargo test -p jx2-world --test leap_skill_tests` and `cargo test -p jx2-app --test leap_cast_session_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-world/src/sync.rs` `on_npc_pos_min_sync` snap threshold (`400` MPS) unless needed — keep `TASK-22-53` stationary camera-shake invariant untouched.
- `crates/jx2-screens/src/world_renderer.rs` (owned by `TASK-22-63B`).

## Done when
- [x] `GameSession::request_cast` issues `NpcCommand::Leap` for `skill_type == 7 | 14` (`crates/jx2-app/src/game_session.rs`).
- [x] `WorldRenderBridge::resolve_entity_skill_visual` resolves `Special1` stage 0, `Special2` hold, and `Special3` stage 1 clips (`crates/jx2-world/src/render_bridge.rs`).
- [x] Tests in `leap_cast_session_tests` and `leap_skill_tests` pass (production caller: `GameSession::request_cast -> WorldState::send_command -> step_entity_fsm -> WorldRenderBridge::collect_scene`).
- [x] Scoped tests pass: `cargo test -p jx2-world --lib --test leap_skill_tests --test render_bridge_tests --test world_visual_animation_tests` and `cargo test -p jx2-app --lib --test leap_cast_session_tests --test combat_cast_stages_tests --test combat_quickbar_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world --lib --test leap_skill_tests --test render_bridge_tests --test world_visual_animation_tests -- -D warnings`, `cargo clippy -p jx2-app --lib --test leap_cast_session_tests --test combat_cast_stages_tests --test combat_quickbar_tests -- -D warnings`, and `cargo fmt -p jx2-world -p jx2-app -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — wired local `skill_type == 7 | 14` `NpcCommand::Leap` dispatch & deferred cooldown in `GameSession::request_cast`, mapped `Special1..=Special3` Skill 20 animations in `WorldRenderBridge` & `visual_action`, updated `combat_cast_stages_tests` to non-leap Skill 330, and added `leap_cast_session_tests` + `leap_skill_tests` render seam; 57 scoped tests passed (32 jx2-world, 25 jx2-app); clippy/fmt clean.

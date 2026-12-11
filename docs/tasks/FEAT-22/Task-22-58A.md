# TASK-22-58A: Fix missile terminal SFX lifecycle, phase-local clock, cast-start MissileWaitTime, and empty-FlySFX fallback

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, `Tuý Quyền` / active missile VFX remediation)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-22-57D (must be Completed)
- **Evidence:** [docs/evidence/skill-animation-and-3e-sfx-rendering.md](../../evidence/skill-animation-and-3e-sfx-rendering.md) — Addendum (2026-12-11) §1

## Goal
Emit missile `CollisionSFX`/`VanishSFX` as bounded one-shot effects at phase entry with a phase-local clock (`t = 0`), spawn missiles from cast start with `MissileWaitTime - 1` instead of double-waiting `BurstTime + MissileWaitTime`, and stop drawing yellow fallback squares when `FlySFX` is empty.

## STOP — report back, do not improvise, if:
- Any existing `missile_lifecycle_tests.rs` or `missile_simulation_tests.rs` test asserts that `step_tick` delays missile spawn until `release_frame` (`BurstTime`) and requires a behavioral trade-off beyond updating missile-spawn timing tests.
- `ActiveMissile` lacks the fields needed to avoid duplicate terminal SFX emission across repeated ticks or `S2C 0x35` syncs.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `crates/jx2-world/src/world.rs` already has `ActiveSkillEffect` and `DEFAULT_ONE_SHOT_SKILL_EFFECT_LIFETIME_TICKS`.

## Steps
### Step 1 — `crates/jx2-combat/src/missile/engine.rs`, symbols `ActiveMissile`, `MissileEngine::step_tick`, `MissileEngine::apply_s2c_sync`
1. Add `pub phase_start_tick: u64` and `pub terminal_sfx_emitted_phase: Option<MissilePhase>` (or return `Vec<MissilePhaseSfxEvent>`) to `ActiveMissile` / `MissileEngine`:
   - Initialize `phase_start_tick = current_tick` on `spawn` and update it on every transition (`Wait -> Fly`, `Fly -> Collision`, `Collision -> Vanish`) and on repeated `Collision` in `apply_s2c_sync` (`0x0045d01a`).
   - Emit a `MissilePhaseSfxEvent { skill_id, def_id, phase, world_mps, height, crit }` whenever a missile enters `MissilePhase::Collision` or `MissilePhase::Vanish` (from either `step_tick` or `apply_s2c_sync`), without emitting twice for the same `(missile_key, phase)`.

Run: `cargo test -p jx2-combat --lib`
Expect: lib tests pass.

### Step 2 — `crates/jx2-world/src/world.rs`, symbols `WorldState::step_entity_fsm`, `WorldState::spawn_pending_missiles`, `WorldState::step_single_tick`
1. Spawn non-`MissleID == 0` missiles at cast start (`NpcDoing::Attack` burst entry, `0x004a3e03` / `0x0059a84f`) with `wait_ticks = row.missile_wait_time.saturating_sub(1)` instead of waiting until `release_frame = BurstTime` (keep `LauncherEndSFX` and `MissleID == 0` `TargetSFX` at `release_frame`).
2. Consume `MissilePhaseSfxEvent`s after `missiles.step_tick` (and in `sync.rs::on_missile_sync`) to push a detached one-shot `ActiveSkillEffect` (`start_tick = self.current_tick`, `wait_ticks = 0`, `looping = false`, `crit`) from `MissileResourceEntry::{collision_sfx, vanish_sfx}` when non-empty.

Run: `cargo test -p jx2-world --lib`
Expect: lib tests pass.

### Step 3 — `crates/jx2-world/src/render_bridge.rs` (`collect_missiles`) & `crates/jx2-screens/src/world_renderer.rs` (`append_missile_sprites`, `evaluate_3e_emitter_quads`)
1. In `collect_missiles`: compute `elapsed_ms = world.current_tick.saturating_sub(m.phase_start_tick) as f32 * SIMULATION_TICK_MS`.
2. In `append_missile_sprites`: if `trim_ascii_ws(&missile.sfx_raw).is_empty()`, skip emitting any quad (no yellow 24×24 fallback square for empty `FlySFX` such as Missile `68`/`61`).
3. In `evaluate_3e_emitter_quads`: when `!looping && effect.duration_ms > 0 && elapsed_ms > effect.duration_ms as f32`, return `Some(0)` so expired one-shot `.3e` effects stop drawing cleanly instead of freezing on their last keyframe.

### Step 4 — `crates/jx2-combat/tests/missile_lifecycle_tests.rs`, `crates/jx2-world/tests/{missile_presentation_tests.rs, missile_simulation_tests.rs}`, `crates/jx2-screens/tests/skill_vfx_gpu_tests.rs`
Test: `Tuý Quyền` (ID `112`, Missile `68`, empty `Fly`, `Vanish = 丐帮\308_a2(醉拳).3e`) spawns Missile `68` at cast start with `wait_ticks = 17` (not `19 + 18`), emits zero yellow `Fly` fallback quads, spawns `308_a2(醉拳).3e` into `skill_effects` at `elapsed_ms = 0.0` upon `Vanish`, and stops rendering once `elapsed_ms > duration_ms`.

Run: `cargo test -p jx2-combat --test missile_lifecycle_tests && cargo test -p jx2-world --test missile_presentation_tests --test missile_simulation_tests && cargo test -p jx2-screens --test skill_vfx_gpu_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `S2C 0x27` `cmd_state=0x0b` / `persist_sfx` (`TASK-22-58B`), 3D `.3e` emitter types `1..=6` (`TASK-22-58C`), `WorldState::sync_world` (`TASK-22-60A`).

## Done when
- [x] `CollisionSFX` / `VanishSFX` spawn detached one-shot `ActiveSkillEffect`s at `elapsed_ms = 0.0`, `Fly` uses `phase_start_tick`, empty `sfx_raw` emits no colored square, and `MissileWaitTime` starts from cast entry (`0x0059a84f`).
- [x] Tests for `ID=112` (`Missile 68`, `308_a2(醉拳).3e`) pass (production caller: `WorldState::step_single_tick -> MissileEngine::step_tick -> WorldRenderBridge::collect_skill_effects -> WorldGpuRenderer::render_world`).
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test missile_lifecycle_tests`, `cargo test -p jx2-world --lib --test missile_presentation_tests --test missile_simulation_tests`, `cargo test -p jx2-screens --lib --test skill_vfx_gpu_tests --test world_gpu_composite_tests`, and `cargo test -p jx2-app --test combat_cast_stages_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat -p jx2-world -p jx2-screens --lib --test missile_lifecycle_tests --test missile_presentation_tests --test missile_simulation_tests --test skill_vfx_gpu_tests -- -D warnings` and `cargo fmt -p jx2-combat -p jx2-world -p jx2-screens -- --check`.
- [x] Sweep: `m.age` in `collect_missiles` (`crates/jx2-world/src/render_bridge.rs`) returns 0 hits for `elapsed_ms` calculation.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: Completed and reviewed (1 fix iteration); scoped tests, clippy, and fmt passed.

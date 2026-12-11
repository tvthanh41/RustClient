# TASK-22-67B: Implement `MisslesForm 0..=4` multi-missile spawning, Lua `SKILL_LEVEL_MISSLE_ATTRIB` overrides, piercing persistence, and chained child skills

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** [TASK-22-67A](Task-22-67A.md) (must be Completed)
- **Evidence:** [docs/evidence/skill-missile-spawn-collision-and-3e-parity.md](../../evidence/skill-missile-spawn-collision-and-3e-parity.md) — §2–§3 (`0x005999f0..0x0059a635`, `0x005e9f00..0x005ea2c5`, `0x005993c0`)

## Goal
Implement all 5 `MisslesForm` (`0..=4`) multi-missile spawn patterns, apply Lua `SKILL_LEVEL_MISSLE_ATTRIB` overrides, preserve piercing/ground-AoE missiles when `vanish_after_collide == 0`, and spawn chained `OnCollision`/`OnVanish` child skills.

## STOP — report back, do not improvise, if:
- Any `MisslesForm` variant (`0..=4`) relies on a `skills.txt` column not yet parsed in `TASK-22-67A`.
- Chained child skills create an unbounded recursive spawn loop in synthetic tests without a depth/cycle cap.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TASK-22-67A` fields on `SkillCombatRow`, `ActiveMissile`, and `spawn_pending_missiles`.

## Steps
### Step 1 — `crates/jx2-combat/src/missile/engine.rs`, symbols `ActiveMissile`, `MissileSpawnParams`, `MissileEngine::step_tick`
1. Add `vanish_after_collide: bool`, `damage_interval: i32`, `collide_skill_id: u16`, `vanish_skill_id: u16`, and `last_damage_tick: Option<i32>` to `ActiveMissile` (plus override fields on `MissileSpawnParams` consumed from `SkillLevelData::missile_attribs`).
2. In `MissileEngine::step_tick`:
   - When `phase == Fly` and a hit occurs, if `!missile.vanish_after_collide`, emit `Collision` SFX/chained-skill trigger (subject to `damage_interval` cooldown) and keep the missile alive in `Fly` (`0x005e9fe0..0x005ea220`) rather than killing it on first contact.
   - Emit chained skill requests `(skill_id, skill_level, launcher_dw_id, dir, spatial)` on `Collision` (`collide_skill_id > 0`) and `Vanish` (`vanish_skill_id > 0`) (`0x005e9f4b..0x005e9f7d`, `0x005ea290..0x005ea2c5`).

Run: `cargo test -p jx2-combat --test missile_engine_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-world/src/world.rs`, symbols `spawn_pending_missiles`, `step_single_tick`
1. Apply cached `SkillLevelData::missile_attribs` overrides (`missle_life_time`, `missle_speed`, `missle_collide_range_w/h`, `missle_vanish_after_collide`, `missle_collide_skill_id`, `missle_vanish_skill_id`, `missle_damage_interval`) when building `MissileSpawnParams` (`0x0059a37e..0x0059a635`).
2. Implement all 5 `MisslesForm` (`0..=4`) multi-missile patterns (`0x005999f0..0x0059a26c`) using `missile_num.max(1)` and `missle_generate_data` / `missle_generate_order`: `0` Wall/Line, `1` Line-forward, `2` Spread/Fan/Cone, `3` Circle/Ring, `4` Grid/Rect.
3. Consume chained child-skill spawn events emitted by `MissileEngine::step_tick` (`0x005993c0`, bounded against infinite self-recursion).

Run: `cargo test -p jx2-world --test missile_simulation_tests`
Expect: all tests pass, 0 failed.

### Step 3 — NEW `crates/jx2-world/tests/missile_forms_and_chains_tests.rs`
1. Test all 5 `MisslesForm` patterns (`0..=4`) with `MissleNum > 1` verifying distinct spawn positions/directions.
2. Test Lua `SKILL_LEVEL_MISSLE_ATTRIB` overrides (`life_time`, `vanish_after_collide = 0` piercing persistence, `collide_skill_id` / `vanish_skill_id` chained spawn).

Run: `cargo test -p jx2-world --test missile_forms_and_chains_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/world_renderer.rs` or `crates/jx2-render/src/fx.rs` (owned by `TASK-22-67C`).
- `crates/jx2-protocol/` (owned by `TASK-22-67D`).

## Done when
- [x] `MisslesForm 0..=4` spawns `MissleNum` missiles with legacy spatial/angular offsets (`crates/jx2-world/src/world.rs`).
- [x] Lua `SKILL_LEVEL_MISSLE_ATTRIB` overrides, `vanish_after_collide == 0` persistence, and chained `OnCollision`/`OnVanish` skills execute end-to-end.
- [x] NEW `missile_forms_and_chains_tests` passes (production caller: `WorldState::step_single_tick -> spawn_pending_missiles -> MissileEngine::step_tick`).
- [x] Scoped tests pass: `cargo test -p jx2-combat --test missile_engine_tests --test missile_lifecycle_tests` and `cargo test -p jx2-world --test missile_forms_and_chains_tests --test missile_simulation_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat --test missile_engine_tests --test missile_lifecycle_tests -p jx2-world --test missile_forms_and_chains_tests --test missile_simulation_tests -- -D warnings` and `cargo fmt -p jx2-combat -p jx2-world -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Implemented MisslesForm 0..=4 multi-missile spawning, Lua SKILL_LEVEL_MISSLE_ATTRIB overrides, piercing vanish_after_collide==0 with damage_interval, bounded OnCollision/OnVanish chained child skills, and missile_forms_and_chains_tests; tests 25 passed; clippy/fmt clean
- 2026-12-11: 4 Neon — fix iteration 1: inverted missle_vanish_after_collide polarity + evidence addendum, removed Forms 0/1/2 param1 fallback, aligned generate orders 3/4/6 with 0x0059bf10, emitted TargetSFX on piercing hits, fixed test dir comments; tests 55 passed

# TASK-22-72A: Implement `KMissle::InitFly` re-tracking, `OnFly` / `Type == 4` periodic child skills, and full Lua `SkillMissileOverrides`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** [TASK-22-67B](Task-22-67B.md) (Completed)
- **Evidence:** [docs/evidence/skill-vfx-systemic-remediation-audit.md](../../evidence/skill-vfx-systemic-remediation-audit.md) — §1, §2 (Defect 1: `0x005e7d50..0x005e84d5`, `0x005e8a20..0x005e8b42`, `0x0059a368..0x0059a635`), §3

## Goal
Implement legacy `KMissle::InitFly` (`Wait -> Fly` target/launcher re-tracking, `move_kind == 0` target snap, and mounted `Type == 0` `+35` height), periodic `OnFly` (`missle_fly_timing_skill_id` `0x4b` / `missle_fly_timing_cycle` `0x4c`) and `Type == 4` child-skill emission, and wire all remaining already-parsed Lua `SkillMissileOverrides` into `MissileSpawnParams`.

## STOP — report back, do not improvise, if:
- Any existing `wait_ticks` / `lifetime` expiry test in `missile_engine_tests.rs`, `missile_lifecycle_tests.rs`, or `missile_simulation_tests.rs` fails — do **not** alter `wait_ticks` or `lifetime` tick counts (`engine.rs:242-253, 439-467` matches legacy 1:1 per Evidence §3).
- `skill_def.rs` lacks a parsed field needed for `GetAttr(9)` (follow-launcher) — record it as an unknown rather than guessing a column.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Read `crates/jx2-combat/src/missile/engine.rs` (`ActiveMissile`, `MissileSpawnParams`, `spawn`, `step_tick`), `crates/jx2-combat/src/data/skill_level.rs:60-154`, and `crates/jx2-world/src/world.rs:3028-3150`.

## Steps
### Step 1 — `crates/jx2-combat/src/missile/engine.rs` & `crates/jx2-combat/src/lib.rs`, `SkillMissileOverrides`
Add and re-export `SkillMissileOverrides` in `jx2-combat` (removing the `pub(crate)` duplicate in `world.rs:3119`):
```rust
/// Lua `SKILL_LEVEL_MISSLE_ATTRIB` & `skill_valid_object` overrides (`0x0059a368..0x0059a635`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SkillMissileOverrides {
    pub life_time_override: Option<i32>,
    pub height_override: Option<i32>,
    pub speed_override: Option<i32>,
    pub z_speed_override: Option<i32>,
    pub z_acceleration_override: Option<i32>,
    pub collid_range_w_override: Option<i32>,
    pub collid_range_h_override: Option<i32>,
    pub param1_override: Option<i32>,
    pub param2_override: Option<i32>,
    pub move_kind_override: Option<i32>,
    pub valid_object_override: Option<i32>,
    pub vanish_after_collide: Option<bool>,
    pub damage_interval: i32,
    pub collide_skill_id: u16,
    pub vanish_skill_id: u16,
    /// `missle_fly_timing_skill_id` (`0x4b`) & `missle_fly_timing_cycle` (`0x4c`) (`0x005e8a75..0x005e8ab2`).
    pub onfly_skill_id: u16,
    pub onfly_interval: i32,
}
```
Implement `SkillMissileOverrides::from_level_data(level_data: Option<&SkillLevelData>) -> Self` reading the keys already parsed in `crates/jx2-combat/src/data/skill_level.rs:61, 129-154` (keeping `missle_vanish_after_collide` polarity `<= 0` vanishes / `> 0` pierces).

### Step 2 — `crates/jx2-combat/src/missile/engine.rs`, `ActiveMissile`, `MissileSpawnParams`, `spawn`, `step_tick`
1. Add `param2: i32`, `onfly_skill_id: u16`, `onfly_interval: i32`, `missle_reference_frame: i32`, `follow_launcher: bool`, `initial_launcher_mps: (i32, i32)`, `launcher_mounted: bool` to `ActiveMissile` and `MissileSpawnParams` (plus `overrides` fields applied in `spawn()` for `height`, `z_speed`, `z_acceleration`, `param1`, `param2`, `move_kind`, `valid_object`, `onfly_skill_id`, `onfly_interval`).
2. In `step_tick`, on `MissilePhase::Wait` -> `MissilePhase::Fly` (`KMissle::InitFly`, `0x005e7d50..0x005e84d5`):
   - Apply `missle_reference_frame == 3` (`0x005e7d9a..0x005e7e8e`) or `follow_launcher` when `target_dw_id.is_none()` (`0x005e817e..0x005e82ad`) by shifting `missile.spatial` by `(cur_launcher_mps - initial_launcher_mps)`.
   - When `target_dw_id == Some(tid)`: if `entity_mps_fn(tid)` is `None`, transition to `MissilePhase::Vanish` (`0x005e7f68`); if `move_kind == 0`, snap `missile.spatial` to live target MPS (`0x005e7fb2..0x005e8023`); if `move_kind == 1 | 3`, recompute `missile.dir` toward live target MPS when distinct (`0x005e8028..0x005e8091`).
   - If `missile.missile_type == 0 && missile.launcher_mounted`, add `35` to `missile.height` (`0x005e8498..0x005e84d5`).
   - Move `move_kind == 2` `+32 & 63` reversal (`0x005e82ad..0x005e82df`) into `InitFly` (called immediately in `spawn()` when `wait_ticks == 0`, and on `Wait -> Fly` when `wait_ticks > 0`).
3. In `MissilePhase::Fly` (`0x005e8a20..0x005e8b42`), after movement/collision:
   - Emit `MissileChainedSkillEvent` (`chain_depth + 1`) when `onfly_skill_id > 0 && onfly_interval > 0 && age % onfly_interval == 0`.
   - When `missile_type == 4 && param1 > 0 && age % param1 == 0`, unpack `skill_id = ((param2 >> 16) & 0xffff) as u16` and `skill_level = (param2 & 0xffff) as u8`, emitting `MissileChainedSkillEvent` (`chain_depth + 1`) if `skill_id > 0`.

Run: `cargo test -p jx2-combat --lib --test missile_engine_tests --test missile_lifecycle_tests`
Expect: all pass, 0 failed.

### Step 3 — `crates/jx2-world/src/world.rs` & `crates/jx2-world/src/sync.rs`
1. In `WorldState::spawn_skill_missiles` (`world.rs:3028-3115`), replace `world.rs`'s local `SkillMissileOverrides` with `jx2_combat::SkillMissileOverrides::from_level_data`, and populate `missle_reference_frame`, `initial_launcher_mps`, `launcher_mounted` (from `ENTITY_FLAG_RIDE_HORSE`), and the new `MissileSpawnParams` fields. Update `sync.rs:1363` (`MissileSpawnParams` struct literal) so `jx2-world` compiles cleanly.
2. Verify `WorldState::consume_chained_skill_events` (`world.rs:3010-3025`) spawns `OnFly` and `Type == 4` child skills within `MAX_MISSILE_CHAIN_DEPTH`.

### Step 4 — Tests in `crates/jx2-combat/tests/missile_engine_tests.rs` & new `crates/jx2-world/tests/missile_vfx_remediation_tests.rs`
1. `init_fly_move_kind_0_snaps_to_moving_target_and_vanishes_if_target_missing`
2. `init_fly_move_kind_1_recomputes_dir_toward_moving_target`
3. `onfly_periodic_skill_and_type_4_child_spawner_respect_chain_depth`
4. `lua_missile_height_param_and_valid_object_overrides_apply_at_spawn`

Run: `cargo test -p jx2-world --lib --test missile_simulation_tests --test missile_vfx_remediation_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- `wait_ticks` / `lifetime` expiry tick math in `crates/jx2-combat/src/missile/engine.rs` (matches legacy `0x0059a849`, `0x005e7d0c`, `0x005e85d0`).
- `crates/jx2-world/src/relation.rs` and `WorldSyncHandler::on_missile_sync` (`TASK-22-72B`).
- `crates/jx2-world/src/sync.rs` `on_npc_med_sync` (`S2C 0x7e`, `TASK-22-72C`).
- `crates/jx2-world/tests/missile_simulation_tests.rs` (1,305 lines, near ~1,500 cap — read/run only).

## Done when
- [x] `init_fly_move_kind_0_snaps_to_moving_target_and_vanishes_if_target_missing` & `init_fly_move_kind_1_recomputes_dir_toward_moving_target` pass (production caller: `WorldState::step_tick -> MissileEngine::step_tick`).
- [x] `onfly_periodic_skill_and_type_4_child_spawner_respect_chain_depth` & `lua_missile_height_param_and_valid_object_overrides_apply_at_spawn` pass (production caller: `WorldState::spawn_skill_missiles` & `WorldState::consume_chained_skill_events`).
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test missile_engine_tests --test missile_lifecycle_tests` and `cargo test -p jx2-world --lib --test missile_simulation_tests --test missile_vfx_remediation_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat --lib --test missile_engine_tests --test missile_lifecycle_tests -- -D warnings`, `cargo clippy -p jx2-world --lib --test missile_simulation_tests --test missile_vfx_remediation_tests -- -D warnings`, and `cargo fmt -p jx2-combat -p jx2-world -- --check`.
- [x] Sweep: `struct SkillMissileOverrides` in `crates/` returns only `crates/jx2-combat/src/missile/engine.rs`.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Implemented `KMissle::InitFly` re-tracking/mounted `+35` height, periodic `OnFly`/`Type == 4` child skills, and full `SkillMissileOverrides` in `jx2-combat`/`jx2-world`; tests 52 passed (23 `jx2-combat` + 29 `jx2-world`); clippy/fmt/sweep clean.
- 2026-12-12: 4 Neon — fix iteration 1: silent forced InitFly abort, U-22-72-2 addendum/comment, drain_chained_skill_events doc, Type == 4 level > 0 guard; tests 59 passed

# TASK-22-67A: Implement `MissleReferenceFrame` origin, rotated `CollidRangeW×H` cross-region collision, hit snap, and missile `dir` propagation

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** None
- **Evidence:** [docs/evidence/skill-missile-spawn-collision-and-3e-parity.md](../../evidence/skill-missile-spawn-collision-and-3e-parity.md) — §1–§3 (`0x0059b010`, `0x005998a2..0x005998de`, `0x005e8cf0..0x005e9484`, `0x0045d51a`)

## Goal
Fix `Lục Hợp Quyền Pháp` (`skill_id = 110`, Missile `67`) and `1,313+` target-origin/AoE skills by honoring `MissleReferenceFrame == 1`, scanning the rotated `CollidRangeW × CollidRangeH` cell box across loaded neighbor regions with `ValidObject` filtering, snapping to the hit NPC, and propagating missile `dir` + `move_kind` to terminal `.3e` SFX.

## STOP — report back, do not improvise, if:
- `EntityOccupancyQuery` / `SubWorldMap` cannot translate out-of-region `(cell_x, cell_y)` offsets into adjacent loaded region cells cleanly without adding circular crate dependencies.
- `SkillTable` fails to parse `MissleReferenceFrame` or `CollidRangeW`/`CollidRangeH` on real `skills.txt`/`missles.txt` headers due to unexpected column aliases.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `SkillCombatRow` (`crates/jx2-combat/src/data/skill_def.rs`), `ActiveMissile` / `MissilePhaseSfxEvent` / `MissileOccupancyQuery` (`crates/jx2-combat/src/missile/engine.rs`), and `WorldMissileOccupancy` / `spawn_pending_missiles` (`crates/jx2-world/src/world.rs`).

## Steps
### Step 1 — `crates/jx2-combat/src/data/skill_def.rs`, symbols `SkillCombatRow`, `HeaderColumns`, `SkillTable::parse_raw_bytes`
1. Parse `MissleReferenceFrame`, `MissleGenerateOrder`, `MissleRelativePosType`, `MissleGenerateData`, `NextSkillID`, `NextSkillWaitTime`, `FollowingSkillID`, `SubSkill1ID`, and `SubSkill2ID` from `skills.txt` into `SkillCombatRow` (defaulting safely to `0` when absent in minimal synthetic fixtures).

Run: `cargo test -p jx2-combat --lib`
Expect: all unit tests pass, 0 failed.

### Step 2 — `crates/jx2-combat/src/missile/engine.rs`, symbols `ActiveMissile`, `MissilePhaseSfxEvent`, `MissileOccupancyQuery`, `MissileEngine`
1. Store `collid_range_w: u16`, `collid_range_h: u16`, and `valid_object: u32` on `ActiveMissile` (populated from `MissileDef` + `MissileSpawnParams` in `MissileEngine::spawn`).
2. Add `dir: u8` and `move_kind: i32` to `MissilePhaseSfxEvent`.
3. Update `MissileOccupancyQuery` to return `Option<MapCellCoord>` (or `find_hit_cell(&self, missile: &ActiveMissile) -> Option<MapCellCoord>`) so `MissileEngine::step_tick` snaps `missile.spatial` to the hit entity cell (`z_unpacked.exe 0x005e9403..0x005e9471`) before emitting `MissilePhase::Collision` and `MissilePhaseSfxEvent`.

Run: `cargo test -p jx2-combat --test missile_engine_tests --test missile_lifecycle_tests`
Expect: all tests pass, 0 failed.

### Step 3 — `crates/jx2-world/src/world.rs`, symbols `WorldMissileOccupancy`, `spawn_pending_missiles`, `consume_missile_phase_sfx_events`, `ActiveSkillEffect`
1. In `spawn_pending_missiles`, when `combat_row.missle_reference_frame == 1`, compute initial spawn `spatial` from the target entity's current `spatial` (for `WireAttackTarget::Entity`) or ground target `mps` (for `Ground`), falling back to `caster.spatial` only when no target position is available (`0x005998c9`).
2. Implement `WorldMissileOccupancy` (`0x005e8cf0..0x005e9484`): scan `dx ∈ [-W/2, (W+(W&1))/2)`, `dy ∈ [-H/2, (H+(H&1))/2)` rotated by `missile.dir` when `missile.move_kind != 0`, normalize across region boundaries into loaded neighbor regions, filter candidate entities by `valid_object` (skipping launcher), and return the hit entity's `spatial` for snap.
3. Add `dir_override: Option<u8>` and `rotate_by_dir: bool` on `ActiveSkillEffect`, populated from `MissilePhaseSfxEvent` (`move_kind != 0`), and forward them in `crates/jx2-world/src/render_bridge.rs` (`collect_skill_effects`).
4. Add real-PAK / world simulation tests in `crates/jx2-world/tests/missile_simulation_tests.rs` verifying `Lục Hợp Quyền Pháp` (`skill_id = 110`, Missile `67`) cast at a monster `180` MPS away spawns Missile `67` at the target (`MissleReferenceFrame == 1`), collides via `9×9` `CollidRange`, snaps to the monster, and emits `丐帮\306_c(六合拳法).3e`.

Run: `cargo test -p jx2-world --test missile_simulation_tests --test missile_presentation_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `MisslesForm 0..=4` multi-missile patterns, Lua `SKILL_LEVEL_MISSLE_ATTRIB` overrides, and chained skills (owned by `TASK-22-67B`).
- `.3e` renderer transforms / `world_renderer.rs` (owned by `TASK-22-67C`).

## Done when
- [x] `MissleReferenceFrame == 1` spawns missiles at target coordinates (`crates/jx2-world/src/world.rs`).
- [x] `CollidRangeW × CollidRangeH` rotated cross-region scan, `ValidObject` filter, and hit-NPC snap work across region boundaries (`crates/jx2-combat/src/missile/engine.rs`, `crates/jx2-world/src/world.rs`).
- [x] Test for `Lục Hợp Quyền Pháp` (`110`, Missile `67`) passes and spawns `306_c(六合拳法).3e` (production caller: `WorldState::step_single_tick -> spawn_pending_missiles -> MissileEngine::step_tick -> consume_missile_phase_sfx_events`).
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test missile_engine_tests --test missile_lifecycle_tests` and `cargo test -p jx2-world --test missile_simulation_tests --test missile_presentation_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat --lib --test missile_engine_tests --test missile_lifecycle_tests -p jx2-world --test missile_simulation_tests --test missile_presentation_tests -- -D warnings` and `cargo fmt -p jx2-combat -p jx2-world -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: 4 Neon — Parsed missile origin/chain columns in `SkillCombatRow`, added `CollidRangeW×H`/`ValidObject`/`dir`/`move_kind` & hit-snap in `MissileEngine`, implemented `MissleReferenceFrame == 1` target spawn, rotated cross-region collision scan with `ValidObject` filtering, and `dir_override`/`rotate_by_dir` forwarding with Skill 110 / Missile 67 real-PAK tests; tests 37 passed; clippy/fmt clean

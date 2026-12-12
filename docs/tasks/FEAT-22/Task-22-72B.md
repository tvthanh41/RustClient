# TASK-22-72B: Fix non-local missile collision relations and `S2C 0x2b` dir, overrides, and drop diagnostics

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3h — stop and re-plan before exceeding 4.5h
- **Depends on:** [TASK-22-72A](Task-22-72A.md) (must be Completed)
- **Evidence:** [docs/evidence/skill-vfx-systemic-remediation-audit.md](../../evidence/skill-vfx-systemic-remediation-audit.md) — §1, §2 (Defects 2 & 3), §3, §4 & Addendum (2026-12-12, `U-22-72-1` closed: collision-only)

## Goal
Ensure missiles launched by non-local entities spawned via `S2C 0x7e`/`S2C 0x40`/direct `WorldState::spawn*` (or unbound local players) evaluate deterministic pairwise relations instead of collapsing to `ConservativeUnknown -> false`, and pass resolved `dir`, `SkillMissileOverrides`, `tracing::debug!` drop diagnostics, and immediate `consume_chained_skill_events()` in `S2C 0x2b` (`on_missile_sync`).

## STOP — report back, do not improvise, if:
- Any existing `relation.rs` unit or integration test for local-viewer nameplate colors/targeting changes behavior — keep `evaluate_verified_prefix_with_lookup` untouched for UI/targeting callers and add a dedicated missile pairwise fallback helper.
- Any change would relax `is_valid_skill_level` or `launcher_exists` gates in `S2C 0x2b` — keep legacy parity with `0x0046d118..0x0046d154` and `0x0059a2e5..0x0059a2f6`, and do not add any empty-ground fallback for `AutoExplode == 0` missiles (`U-22-72-1` closed as collision-only).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation` with `TASK-22-72A` committed.
2. Read `crates/jx2-world/src/world.rs` (`WorldMissileOccupancy::entity_matches_valid_mask`, `194..241`), `crates/jx2-world/src/relation.rs` (`553..640`), `crates/jx2-world/src/sync.rs` (`350..380`, `887..920`, `1323`, `1404..1430`), and `crates/jx2-combat/src/missile/engine.rs` (`apply_s2c_sync`, `334..409`).

## Steps
### Step 1 — `crates/jx2-world/src/sync.rs`, `crates/jx2-world/src/relation.rs`, `crates/jx2-world/src/world.rs` (Non-local missile collision)
1. In `crates/jx2-world/src/sync.rs`, call `world.mark_counterpart_verified_absent(key)` when `S2C 0x24` updates a provisional entity (`887..893`, when `Some(key) != world.local_player`), and on newly spawned non-local entities in `S2C 0x7e` (`1323`) and `S2C 0x40` (`1404..1430`).
2. In `crates/jx2-world/src/relation.rs`, add a dedicated pairwise relation fallback helper:
```rust
/// Pairwise missile-collision relation when `viewer` lacks a `ViewerCounterpartView`
/// (`S2C 0x7e`/`0x40`/direct spawn or unbound local player) (`0x005e8cf0..0x005e9484`).
pub(crate) fn evaluate_missile_pairwise_relation(
    launcher: Option<&WorldEntity>,
    candidate: &WorldEntity,
    ctx: &RelationContext,
    resolve_entity: impl Fn(EntityKey) -> Option<&WorldEntity>,
    custom_table: &CustomCampRelationTable,
    local_pk_view: LocalPkRelationView,
) -> RelationOutcome
```
Evaluate using `ViewerCounterpartView::VerifiedAbsent` only after `evaluate_verified_prefix_with_lookup` returns `ConservativeUnknown` because `ViewerCounterpartView::Unavailable` (still returning `ConservativeUnknown` when `launcher.is_none()` or Kind `4/7/13/14` linked/master is absent). Call it from `WorldMissileOccupancy::entity_matches_valid_mask` (`world.rs:211-240`).

Run: `cargo test -p jx2-world --lib`
Expect: all unit tests pass, 0 failed.

### Step 2 — `crates/jx2-combat/src/missile/engine.rs` & `crates/jx2-world/src/sync.rs` (`S2C 0x2b`)
1. Update `MissileEngine::apply_s2c_sync` signature to accept `dir: u8` and `overrides: &SkillMissileOverrides`:
```rust
pub fn apply_s2c_sync(
    &mut self,
    sync: &S2cMissileSync,
    table: &MissileTable,
    skills: &SkillTable,
    launcher_exists: bool,
    dir: u8,
    overrides: &SkillMissileOverrides,
    now_tick: u64,
) -> Option<MissileKey>
```
Forward `dir` and every field of `overrides` into `MissileSpawnParams` instead of hardcoding `dir: 0` and `..Default::default()`. Update existing call sites in `crates/jx2-combat/tests/missile_engine_tests.rs` (8 calls) and `crates/jx2-combat/tests/missile_lifecycle_tests.rs` (7 calls).
2. In `WorldSyncHandler::on_missile_sync` (`sync.rs:350-379`):
   - Resolve `dir`: `dir64_from_delta(p.mps_x - launcher_mps.x, p.mps_y - launcher_mps.y)` when non-zero, else `launcher.dir`, else `0`.
   - Resolve `overrides = world.resolve_skill_missile_overrides(p.skill_id, p.skill_level)`.
   - Add `tracing::debug!` logs for all 4 silent drop reasons (`local_player.is_none()`, `!is_valid_skill_level`, `!is_region_loaded`, `synced.is_none()`), logging `missile_id`, `skill_id`, `skill_level`, `launcher_dw_id`, `phase`, `region`.
   - Call `world.consume_chained_skill_events()` immediately after `world.consume_missile_phase_sfx_events(current_tick)`.

Run: `cargo test -p jx2-combat --lib --test missile_engine_tests --test missile_lifecycle_tests`
Expect: all pass, 0 failed.

### Step 3 — Tests in `crates/jx2-world/tests/missile_vfx_remediation_tests.rs`
1. `non_local_provisional_and_direct_spawn_missiles_collide_per_valid_object` (including Skill `110` emitting `306_c` on hostile collision and not on empty ground)
2. `s2c_0x2b_preserves_launcher_dir_and_lua_missile_overrides`
3. `s2c_0x2b_phase2_collision_emits_collision_sfx_and_chained_skill_events` (verifies `Type == 1` `S2C 0x2b` `phase == 2` collision emits `CollisionSFX` and immediately runs `consume_chained_skill_events()`)

Run: `cargo test -p jx2-world --lib --test missile_simulation_tests --test missile_vfx_remediation_tests --test network_sync_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- `NpcDoing::Special1..=Special3` leap phase (`world.rs:2353-2439`, excluded per Evidence §3).
- `crates/jx2-world/src/sync.rs` `on_npc_med_sync` missile spawn (`S2C 0x7e`, owned by `TASK-22-72C`).
- `crates/jx2-world/tests/network_sync_tests.rs` (3,539 lines) and `missile_simulation_tests.rs` (1,305 lines) — read/run only.

## Done when
- [x] `non_local_provisional_and_direct_spawn_missiles_collide_per_valid_object` passes (production caller: `WorldState::step_tick -> WorldMissileOccupancy::entity_matches_valid_mask`).
- [x] `s2c_0x2b_preserves_launcher_dir_and_lua_missile_overrides` & `s2c_0x2b_phase2_collision_emits_collision_sfx_and_chained_skill_events` pass (production caller: `WorldSyncHandler::on_missile_sync -> MissileEngine::apply_s2c_sync`).
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test missile_engine_tests --test missile_lifecycle_tests` and `cargo test -p jx2-world --lib --test missile_simulation_tests --test missile_vfx_remediation_tests --test network_sync_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat --lib --test missile_engine_tests --test missile_lifecycle_tests -- -D warnings`, `cargo clippy -p jx2-world --lib --test missile_simulation_tests --test missile_vfx_remediation_tests -- -D warnings`, and `cargo fmt -p jx2-combat -p jx2-world -- --check`.
- [x] Sweep: `apply_s2c_sync` in `crates/` shows all callers pass resolved `dir` and `overrides`.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Added `evaluate_missile_pairwise_relation` fallback and `mark_counterpart_verified_absent` on `0x24`/`0x7e`/`0x40`, wired resolved `dir`, `SkillMissileOverrides`, `tracing::debug!` drop logs, and immediate `consume_chained_skill_events()` into `apply_s2c_sync`/`on_missile_sync`, and added 3 remediation tests; 97 passed, 0 failed; clippy/fmt clean.
- 2026-12-12: 4 Neon — fix iteration 1: removed `mark_counterpart_verified_absent` from `S2C 0x7e`/`0x40` (kept `0x24` duplicate-update path), added `S2C 0x7e` pairwise-fallback collision check, and ran sibling visibility/relation/missile test targets; tests 148 passed, 0 failed; clippy/fmt clean.

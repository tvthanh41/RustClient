# TASK-22-92A: Add Legacy Speed-Rate Math and Scale Missile `wait_ticks` by `burst_speed_rate`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22) — missing `Lục Hợp Quyền Pháp` (`110`) on-hit `306_c(六合拳法).3e` VFX when target dies before unscaled tick 12
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 3h
- **Complexity:** `[Complexity: Medium]` (`Neon - Medium`)
- **Depends on:** [TASK-22-72B](Task-22-72B.md) (must be Completed)
- **Evidence:** [docs/evidence/missile-wait-time-attack-speed-scaling.md](../../evidence/missile-wait-time-attack-speed-scaling.md) — sections §2.1, §2.2, §2.3, §3, §4

## Goal
Implement legacy burst/ankylose speed-rate and missile wait-time scaling helpers in `jx2-combat`, store `burst_speed_rate` (`[KNpc+0x3424]`) on `WorldEntity`, and scale spawned missile `wait_ticks` in `WorldState::spawn_skill_missiles`. This keeps missile collision ticks synchronized with server attack/cast speed so fast kills still trigger `CollisionSFX`.

## STOP — report back, do not improvise, if:
- `WorldState::spawn_skill_missiles` or `apply_attack_cast_state` differs materially from the anchors below.
- Scaling `wait_ticks` breaks an existing `missile_simulation_tests` or `missile_forms_and_chains_tests` expectation where `burst_speed_rate` was not initialized to `100`.
- Secondary speed modifiers (`U-22-92-1`: `attr[0x97]`, `attr[0x98]`, `attr[0xa2]`, `attr[0x153..=0x157]`, `0x0048bac0`) are required; keep them at `0` with `// TODO(FEAT-22-92-U1)`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `cargo test -p jx2-world --test missile_simulation_tests real_pak_luc_hop_quyen_phap_110_spawns_missile_67_at_target_collides_and_emits_306_c` passes before edits.

## Steps

### Step 1 — `crates/jx2-combat/src/missile/engine.rs` & `lib.rs`, speed-scaling helpers
Add and re-export the three pure legacy helpers (matching `z_unpacked.exe 0x0059ad42..0x0059ad77`, `0x0059ce90..0x0059d4f0`, `0x004a3995..0x004a3a65`, `0x0059db60`, `0x0059a7d8..0x0059a84d`; `compute_scaled_burst_or_ankylose` and `compute_burst_speed_rate` are intentionally exposed public API for `TASK-22-92B`):

```rust
/// Computes speed-scaled burst or ankylose frame count (`KSkill::GetScaledBurstOrAnkylose`,
/// `z_unpacked.exe 0x0059ce90..0x0059d4f0`, normalizing raw `skills.txt` `Type` via `0x0059ad42..0x0059ad77`).
/// `skill_speed_percent` defaults to `100` (`0x0059b209..0x0059b273`); secondary modifiers (`U-22-92-1`) deferred.
#[must_use]
pub fn compute_scaled_burst_or_ankylose(
    base_time: i32,
    skill_type: i32,
    style1: i32,
    is_ankylose: bool,
    skill_speed_percent: i32,
    attack_speed: i32,
    cast_speed: i32,
) -> i32 {
    if base_time <= 0 {
        return 0;
    }
    // TODO(FEAT-22-92-U1): fold attr[0x97]/attr[0x98]/attr[0xa2]/attr[0x153..=0x157] & 0x0048bac0.
    let normalized_type = if skill_type == -1 { 0 } else { skill_type % 100 };
    let mut f_rate: f32 = if normalized_type == 0 {
        ((f64::from(attack_speed) / 100.0) * (f64::from(base_time) / 18.0)) as f32
    } else if !is_ankylose && skill_speed_percent >= 0 {
        (f64::from(skill_speed_percent.saturating_add(cast_speed)) / 100.0) as f32
    } else if is_ankylose && skill_speed_percent >= 0 {
        (f64::from(skill_speed_percent) / 100.0) as f32
    } else {
        1.0
    };
    if f64::from(f_rate) < 0.050_000_000_745_058_06 {
        f_rate = 0.05;
    }
    if matches!(style1, 3 | 7) {
        f_rate = 1.0;
    }
    let raw = (f64::from(base_time) / f64::from(f_rate)) as f32;
    let trunc = raw as i32;
    if raw > trunc as f32 { trunc.saturating_add(1) } else { trunc }
}

/// Converts `(base_time, scaled_time)` to `[KNpc+0x3424]` percentage rate (`KNpc::DoAttack`, `0x004a3995..0x004a3a65`).
#[must_use]
pub fn compute_burst_speed_rate(base_time: i32, scaled_time: i32) -> i32 {
    if base_time <= 0 || scaled_time <= 0 {
        return 100;
    }
    ((f64::from(base_time) / f64::from(scaled_time)) * 100.0) as i32
}

/// Scales raw missile wait ticks by `[KNpc+0x3424] / 100.0` (`KSkill::CreateMissle`, `0x0059a7d8..0x0059a84d`).
/// The post-scale `if > 1 { - 1 }` adjustment remains in `MissileEngine::spawn`.
#[must_use]
pub fn scale_missile_wait_time(raw_wait: i32, burst_speed_rate: i32) -> i32 {
    if raw_wait < 0 {
        return 0;
    }
    let f_speed = (f64::from(burst_speed_rate) / 100.0) as f32;
    if f_speed > 0.0 { (f64::from(raw_wait) / f64::from(f_speed)) as i32 } else { 0 }
}
```

Re-export all three functions from `crates/jx2-combat/src/missile/mod.rs` and `crates/jx2-combat/src/lib.rs`.
Run: `cargo test -p jx2-combat --lib` — Expect: builds cleanly and all unit tests pass.

### Step 2 — `crates/jx2-world/src/entity.rs`, struct `WorldEntity`
Add `/// Legacy [KNpc+0x3424] (m_nBurstSpeedRate, 100 = 1.0x). See docs/evidence/missile-wait-time-attack-speed-scaling.md §2.2.` and `pub burst_speed_rate: i32,` to `WorldEntity`, and initialize `burst_speed_rate: 100` in all 3 production struct literals (`sync.rs`: `on_player_normal_sync`, `spawn_provisional_entity`; `world.rs`: `spawn_entity_from_template`) and all 10 `jx2-world` test struct literals (`world.rs::test_entity`, `combat_cast_fsm_tests.rs`, `damage_tag_sync_tests.rs`, `fsm_and_movement_tests.rs`, `movement_obstacle_tests.rs`, `world_overhead_color_tests.rs`, `world_player_visual_tests.rs`, `world_tick_guard_tests.rs`, `world_visual_transform_tests.rs`, `relation_common/mod.rs`).
Run: `cargo test -p jx2-world --no-run` — Expect: compiles cleanly across all `jx2-world` targets.

### Step 3 — `crates/jx2-world/src/sync.rs`, symbol `apply_attack_cast_state`
Inside `if let Some(entity) = world.get_mut(key)` (reusing existing `let action_rate = ((decoded.param4 >> 16) & 0xff) * 10;` which is `i32`), store:
```rust
entity.burst_speed_rate = if action_rate > 0 { action_rate } else { 100 };
```

### Step 4 — `crates/jx2-world/src/world.rs`, symbol `WorldState::spawn_skill_missiles`
Compute `launcher_burst_rate` (retaining `100` for `NpcKind::Kind14`, `0x0059db6c`) and pass scaled `wait_ticks` to `self.missiles.spawn(...)`:
```rust
let launcher_burst_rate = launcher_entity.map_or(100, |e| {
    if e.kind == NpcKind::Kind14 || e.burst_speed_rate <= 0 {
        100
    } else {
        e.burst_speed_rate
    }
});
// inside MissileSpawnParams:
wait_ticks: jx2_combat::scale_missile_wait_time(base_wait.saturating_add(extra_wait), launcher_burst_rate),
```

### Step 5 — Tests in `crates/jx2-combat/tests/missile_engine_tests.rs` and `crates/jx2-world/tests/missile_simulation_tests.rs`
- `missile_engine_tests.rs`: unit tests for `compute_scaled_burst_or_ankylose` (`skill_type != 0` with `cast_speed = 0 / 40`, `skill_type == 0` and `skill_type == -1` normalized to `0` with `attack_speed`, `style1 == 3 | 7` unscaled gate, `0.05` floor, `base_time <= 0`), `compute_burst_speed_rate`, and `scale_missile_wait_time` (`< 0`, `0` rate, `100` identity, `138` -> `8`).
- `missile_simulation_tests.rs`: add `missile_wait_ticks_scales_with_launcher_burst_speed_rate` verifying that a launcher with `burst_speed_rate = 138` (or remote `S2C 0x26` `param4 = 14 << 16` -> `140`) produces `wait_ticks = 7` (`scale_missile_wait_time(12, 138) == 8`, minus 1 in `MissileEngine::spawn`), transitions `Wait -> Fly` on tick 7, and collides on tick 8 before the target enters `NpcDoing::Death` on tick 9, emitting `CollisionSFX`.

## Do NOT touch
- `crates/jx2-app/src/game_session.rs` (owned by `TASK-22-92B`).
- `crates/jx2-world/src/relation.rs` (`0x20` dead-enemy relation mask is legacy-accurate).
- `WorldEntity::ankylose_speed_rate` (`U-22-92-2`) and `S2C 0x34` secondary speed tags (`U-22-92-1`).

## Done when
- [x] `compute_scaled_burst_or_ankylose(18, 1, 0, false, 100, 100, 40) == 13`, `compute_burst_speed_rate(18, 13) == 138`, and `scale_missile_wait_time(12, 138) == 8`.
- [x] Test `missile_wait_ticks_scales_with_launcher_burst_speed_rate` passes (production caller: `WorldState::spawn_skill_missiles -> scale_missile_wait_time -> MissileEngine::spawn`).
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test missile_engine_tests --test missile_lifecycle_tests`, `cargo test -p jx2-world --no-run`, and `cargo test -p jx2-world --lib --test missile_simulation_tests --test missile_forms_and_chains_tests --test missile_vfx_remediation_tests --test combat_cast_fsm_tests --test network_sync_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat -p jx2-world --lib --test missile_engine_tests --test missile_simulation_tests -- -D warnings`, `cargo check -p jx2-app --tests`, and `cargo fmt -p jx2-combat -p jx2-world -- --check`.
- [x] Sweep: `wait_ticks: base_wait` in `crates/` returns 0 hits, and every `WorldEntity {` struct literal initializes `burst_speed_rate: 100`.
- [x] No field/state is written without a production reader (`burst_speed_rate` read in `WorldState::spawn_skill_missiles`; `compute_scaled_burst_or_ankylose` / `compute_burst_speed_rate` are public API for `TASK-22-92B`).

## Log (one line per work session, maximum 5)
- 2026-12-14: Architect — created task from `docs/evidence/missile-wait-time-attack-speed-scaling.md`.
- 2026-12-14: Review — normalized `skill_type == -1 | % 100`, dropped unread `ankylose_speed_rate` (`U-22-92-2`), enumerated all `WorldEntity` struct literals, removed redundant `as i32`, and added compile/sweep gates.
- 2026-12-14: 4 Neon — added legacy speed-rate/wait-scaling helpers in `jx2-combat`, added `WorldEntity::burst_speed_rate` (`100` default) wired in `sync.rs` and `WorldState::spawn_skill_missiles`, and added unit/simulation tests; 122 passed; clippy/fmt/check clean.

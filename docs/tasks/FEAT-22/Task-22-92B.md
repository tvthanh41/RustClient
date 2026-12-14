# TASK-22-92B: Compute Local Cast Speed Rates in `GameSession::request_cast` and Verify Skill `110` On-Hit VFX

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22) — local player `request_cast` uses unscaled `BurstTime`/`AnkyloseTime` and leaves `burst_speed_rate = 100`, dropping Skill `110` `306_c(六合拳法).3e` on 1-hit kills
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 1.5h — stop and re-plan before exceeding 3h
- **Complexity:** `[Complexity: Medium]` (`Neon - Medium`)
- **Depends on:** [TASK-22-92A](Task-22-92A.md) (must be Completed)
- **Evidence:** [docs/evidence/missile-wait-time-attack-speed-scaling.md](../../evidence/missile-wait-time-attack-speed-scaling.md) — sections §1, §2.2, §2.3, §3, §4

## Goal
Compute `burst_speed_rate` and speed-scaled `release_frame` / `total_frames` in `GameSession::request_cast` from the local player's synced `attack_speed` (`S2C 0x34` `0x1f`) and `cast_speed` (`S2C 0x34` `0x42`) plus resolved `skill_burst_speed_percent` / `skill_ankylose_speed_percent`, and add an end-to-end regression test reproducing Skill `110` (`Lục Hợp Quyền Pháp`) hitting a target that dies at tick 9.

## STOP — report back, do not improvise, if:
- `GameSession::request_cast` no longer resolves `combat_row` / `skill_type` / `local_key` at the anchor below.
- Any existing `combat_cast_stages_tests` or `combat_session_tests` test breaks on `skill_type == -1` (normalized to `0` basic attack) or `request_cast_resolves_cooldown_delay_ticks_and_enforces_on_cooldown` because its expectation assumed unscaled `BurstTime` / `AnkyloseTime`.
- Any existing test sets `attack_speed == 0` with `skill_type == 0`: `CombatAttrSync::default()` has `attack_speed = 0`, whereas live `S2C 0x34` `0x1f` sends `100` (`enter_world.pcap` F3); guard with `if attack_speed_raw > 0 { attack_speed_raw } else { 100 }` and document why in the test if synthetic `0` would otherwise hit the `0.05` floor (`20x` duration).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. `TASK-22-92A` is Completed and `cargo test -p jx2-app --test combat_cast_stages_tests` passes before edits.

## Steps

### Step 1 — `crates/jx2-app/src/game_session.rs`, symbol `GameSession::request_cast`
Resolve `skill_def` (`skill_type`, `style1`), optional `SkillLevelData` via `self.sim.resolve_skill_level(...)` (`skill_burst_speed_percent` / `skill_ankylose_speed_percent` defaulting to `100`, `skill_burst_time` / `skill_ankylose_time` falling back to `combat_row`), and the local player's `combat_attrs` (`attack_speed`, `cast_speed`). Compute:

```rust
let skill_def = self.sim.world.skills.get(admitted.skill_id);
let skill_type = skill_def.map(|def| def.skill_type);
let style1 = skill_def.map_or(0, |def| def.style1);
let level_data = self
    .sim
    .resolve_skill_level(admitted.skill_id, admitted.skill_level)
    .and_then(Result::ok);
let base_burst_time = level_data
    .as_ref()
    .and_then(|d| d.attr_value("skill_burst_time"))
    .or_else(|| combat_row.map(|r| r.burst_time))
    .unwrap_or(17)
    .max(1);
let base_ankylose_time = level_data
    .as_ref()
    .and_then(|d| d.attr_value("skill_ankylose_time"))
    .or_else(|| combat_row.map(|r| r.ankylose_time))
    .unwrap_or(0)
    .max(0);
let burst_speed_pct = level_data
    .as_ref()
    .and_then(|d| d.attr_value("skill_burst_speed_percent"))
    .unwrap_or(100);
let ankylose_speed_pct = level_data
    .as_ref()
    .and_then(|d| d.attr_value("skill_ankylose_speed_percent"))
    .unwrap_or(100);

let (attack_speed_raw, cast_speed) = self
    .sim
    .world
    .local_player
    .and_then(|k| self.sim.world.get(k))
    .map_or((100, 0), |e| {
        (e.stat_sync.combat_attrs.attack_speed, e.stat_sync.combat_attrs.cast_speed)
    });
let attack_speed = if attack_speed_raw > 0 { attack_speed_raw } else { 100 };

// Legacy `KNpc::DoAttack` (`0x004a3995..0x004a3b16`) & `KSkill::GetScaledBurstOrAnkylose` (`0x0059ce90`).
let scaled_burst = jx2_combat::compute_scaled_burst_or_ankylose(
    base_burst_time,
    skill_type.unwrap_or(1),
    style1,
    false,
    burst_speed_pct,
    attack_speed,
    cast_speed,
)
.max(1);
let scaled_ankylose = jx2_combat::compute_scaled_burst_or_ankylose(
    base_ankylose_time,
    skill_type.unwrap_or(1),
    style1,
    true,
    ankylose_speed_pct,
    attack_speed,
    cast_speed,
)
.max(0);
let burst_speed_rate = jx2_combat::compute_burst_speed_rate(base_burst_time, scaled_burst);
let release_frame = scaled_burst as u32;
let total_frames = release_frame.saturating_add(scaled_ankylose as u32);
```

When mutating `entity` after `send_command(local_key, cmd)` succeeds (right before `entity.active_cast = Some(...)`), write:
```rust
entity.burst_speed_rate = burst_speed_rate;
```

Run: `cargo test -p jx2-app --test combat_cast_stages_tests` — Expect: all existing cast-stage tests pass.

### Step 2 — `crates/jx2-app/tests/combat_cast_stages_tests.rs`, end-to-end regression tests
Using the file's `real_vfs()` + `configure_items` + gloves (`detail == 0` in `ROOM_EQUIP` slot `2`, matching `request_cast_records_immediate_cooldown_and_id_107_uses_burst_plus_zero_ankylose`), `local_skills.apply_learned_level(110, 1)`, and a hostile NPC at `(ACTIVE_MPS.0 + 32, ACTIVE_MPS.1)` (`kind = 0`, `camp = 2`), add two tests:
1. `luc_hop_110_with_cast_speed_emits_collision_sfx_before_tick9_death`:
   - Feed `ServerPacket::NpcTagValueSync(jx2_protocol::npc::S2cNpcTagValueSync { npc_id: LOCAL_PLAYER_ID, pairs: vec![(0x42, 40)] })` (`cast_speed = 40`).
   - Call `session.request_cast(110, CastTarget::Entity(HOSTILE_NEAR_ID))`; assert `entity.burst_speed_rate == 138` and `active_cast.release_frame == 13`.
   - Step 8 ticks via `session.update_simulated(TICK_DURATION, now, &camera)`. Assert Missile `67` collided on tick 8 and `session.sim.world.skill_effects()` contains an entry where `jx2_data::encoding::decode_text(&fx.raw_sfx_path) == "丐帮\\306_c(六合拳法).3e"`.
   - Before tick 9, feed `ServerPacket::NpcCommandSync(S2cNpcCommandSync { npc_id: HOSTILE_NEAR_ID, cmd_kind: NpcCommandKind::Death, param_x: 0, param_y: 0, param_z: 0, extra: 0, skill_params: None })`, then step 6 more ticks (through tick 14) confirming the `306_c` effect was emitted.
2. `cast_speed_zero_keeps_unscaled_release_frame_and_wait_ticks` (boundary/control test):
   - Same setup with `cast_speed = 0`; assert `entity.burst_speed_rate == 100` and `active_cast.release_frame == 18`.
   - Step 8 ticks; assert Missile `67` is still in `jx2_combat::MissilePhase::Wait` (`wait_ticks == 11`) with no `306_c` effect. Feed `NpcCommandKind::Death` before tick 9 and step through tick 14; assert zero `306_c` `CollisionSFX` effects were emitted.

## Do NOT touch
- `crates/jx2-combat/` or `crates/jx2-world/` (completed in `TASK-22-92A`; `ankylose_speed_rate` deferred to `U-22-92-2`).
- `crates/jx2-screens/` or `crates/jx2-render/` (`.3e` rendering for `306_c` is already verified by `real_pak_306_c_renders_visible_orange_pixels`).

## Done when
- [x] `GameSession::request_cast` sets `burst_speed_rate = 138` and `release_frame = 13` for Skill `110` at `cast_speed = 40`, and `100` / `18` at `cast_speed = 0`.
- [x] Test `luc_hop_110_with_cast_speed_emits_collision_sfx_before_tick9_death` passes (production caller: `GameSession::request_cast -> WorldState::step_entity_fsm -> WorldState::queue_cast_start_missile_spawn -> WorldState::spawn_pending_missiles -> WorldState::spawn_skill_missiles -> MissileEngine::spawn`).
- [x] Test `cast_speed_zero_keeps_unscaled_release_frame_and_wait_ticks` passes.
- [x] Scoped tests pass: `cargo test -p jx2-app --lib --test combat_cast_stages_tests --test combat_session_tests --test combat_cast_validation_tests --test combat_cast_wire_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app --lib --test combat_cast_stages_tests --test combat_session_tests -- -D warnings` and `cargo fmt -p jx2-app -- --check`.
- [x] Sweep: `compute_scaled_burst_or_ankylose` and `compute_burst_speed_rate` in `crates/jx2-app/src` match `GameSession::request_cast`.
- [x] No field/state is written without a production reader.

## Log (one line per work session, maximum 5)
- 2026-12-14: Architect — created task from `docs/evidence/missile-wait-time-attack-speed-scaling.md`.
- 2026-12-14: Review — switched to `self.sim.resolve_skill_level`, dropped unread `ankylose_speed_rate` (`U-22-92-2`), aligned tests to `real_vfs()` + `S2cNpcTagValueSync` / `NpcCommandKind::Death`, and added sweep/caller chain gates.
- 2026-12-14: 4 Neon — wired `compute_scaled_burst_or_ankylose`/`compute_burst_speed_rate` in `GameSession::request_cast` and added Skill `110` cast-speed regression tests; post-`TASK-22-72-01` (`5b3f8ea`) scoped tests 35/35 passed (`lib` 10, `combat_cast_stages_tests` 8, `combat_session_tests` 9, `combat_cast_validation_tests` 7, `combat_cast_wire_tests` 1); clippy/fmt clean.

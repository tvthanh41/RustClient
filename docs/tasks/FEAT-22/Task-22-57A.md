# TASK-22-57A: Implement `TargetType`/`ValidObject` normalization, ground-range clamping, and active `skill_supported` alignment

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** TASK-22-56A, TASK-22-56B
- **Evidence:** [docs/evidence/right-click-cast-target-clamp-and-fsm-gates.md](../../evidence/right-click-cast-target-clamp-and-fsm-gates.md) — §1–§2, §5 (`RC-1`, `RC-2`, `RC-5`, `RC-7`)

## Goal
Align `validate_cast` and `check_cast` with legacy `KSkill::CanCast` (`0x0059819c..0x00598931` / server `0x006a1d14..0x006a2556`): normalize `TargetType` (`0/1/2`) and `ValidObject & 0x2` self-fallbacks, clamp out-of-range `GroundMps` targets along the ray instead of rejecting `OutOfRange`, and admit all active right-selectable skill types.

## STOP — report back, do not improvise, if:
- Any downstream test outside `combat_validator_tests.rs` or `combat_cast_validation_tests.rs` depends on `GroundMps` returning `OutOfRange`.
- A literal anchor in `validator.rs` or `game_session.rs` has moved or changed signature.

## Pre-flight
1. `git status` clean; on branch `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `SkillCombatRow` already has `damage_type` and `valid_object` from `TASK-22-56A`.

## Steps
### Step 1 — `crates/jx2-combat/src/data/skill_def.rs`, `SkillCombatRow`, `HeaderColumns`, `parse_raw_bytes`
Add `pub target_type: i32` (`TargetType`, default `2`) and `pub ankylose_time: i32` (`AnkyloseTime`, default `0`) to `SkillCombatRow` and parse them from `skills.txt`:
```rust
/// Col 13 (`TargetType`): 0=Entity, 1=Ground, 2=EntityOrGround, 3=Trap (`0x0059819c`).
pub target_type: i32,
/// Col 45 (`AnkyloseTime`): post-release recovery frames (`0x004a3e96`).
pub ankylose_time: i32,
```
Run: `cargo test -p jx2-combat --lib`
Expect: lib tests pass.

### Step 2 — `crates/jx2-combat/src/validator.rs`, `CastRejection`, `CastSnapshot`, `validate_cast`
1. Add `CastRejection::RequiresEntityTarget` (`legacy_message()` -> `Some("Chỉ có thể sử dụng võ công này với người!")`, `0x0091fea8`).
2. Add `pub target_type: i32` (default `2`), `pub valid_object: u32` (default `0`), and `pub actor_dw_id: Option<u32>` (default `None`) to `CastSnapshot`.
3. Before target/range checks in `validate_cast`, normalize `target` (`0x0059819c..0x0059860a` / svr `0x006a1d14..0x006a2187`):
   - `target_type == 0`: if `GroundMps`, rewrite to `Entity(self_id)` when `(valid_object & 0x2) != 0`, else reject `RequiresEntityTarget`; if `Entity` fails `target_alive`/`relation_allows_attack` and `(valid_object & 0x2) != 0`, rewrite to `Entity(self_id)` (`target_mps = Some(actor_mps)`).
   - `target_type == 1`: if `Entity` has `target_mps = Some((tx, ty))` and `target_alive`, rewrite to `GroundMps { x: tx, y: ty }`.
   - `target_type == 2`: if `Entity` fails `relation_allows_attack` and `(valid_object & 0x2) != 0`, rewrite to `Entity(self_id)`.
4. Replace `GroundMps` `OutOfRange` rejection with legacy `f32` ray clamp (`0x00598867..0x00598931` / svr `0x006a2441..0x006a2556`):
```rust
CastTarget::GroundMps { x, y } if distance_mps > snap.max_range_mps && snap.max_range_mps > 0 => {
    let dx = (x - snap.actor_mps.0) as f32;
    let dy = (y - snap.actor_mps.1) as f32;
    let scale = (snap.max_range_mps as f32) / (distance_mps as f32);
    let clamped_x = snap.actor_mps.0 + (dx * scale).trunc() as i32;
    let clamped_y = snap.actor_mps.1 + (dy * scale).trunc() as i32;
    normalized_target = CastTarget::GroundMps { x: clamped_x, y: clamped_y };
    distance_mps = snap.max_range_mps;
}
```
Keep `OutOfRange` rejection for `CastTarget::Entity(_)`. Return `AdmittedCast { target: normalized_target, distance_mps, .. }`.

Run: `cargo test -p jx2-combat --lib`
Expect: lib tests pass.

### Step 3 — `crates/jx2-app/src/game_session.rs` (`check_cast`) & `crates/jx2-screens/src/host.rs` (`push_cast_rejection_notice`)
1. In `check_cast`: align `skill_supported` with active skill types (`skill_def.is_some_and(|def| !matches!(def.skill_type % 100, 0 | 3 | 6 | 25 | 50))`); populate `target_type`, `valid_object` (using resolved `skill_valid_object` when present, else `combat_row.valid_object`), and `actor_dw_id` in `CastSnapshot`.
2. In `push_cast_rejection_notice`: emit `tracing::debug!(?reason, "cast rejected without legacy notice")` when `reason.legacy_message()` is `None`.

### Step 4 — `crates/jx2-combat/tests/combat_validator_tests.rs` & `crates/jx2-app/tests/combat_cast_validation_tests.rs`
1. Update `rejects_out_of_range_for_entity_and_ground` in `combat_validator_tests.rs` to assert `GroundMps` clamps along the ray while `Entity` still returns `OutOfRange`, and add tests for `TargetType` `0/1/2` normalization.
2. In `combat_cast_validation_tests.rs`, add tests for `ID = 107` (`UseRange = 96`, `TargetType = 2`) ground click at `(500, 0)` clamping to `(96, 0)` in `C2S 0x23`, `ID = 105` (`TargetType = 0, ValidObject = 2`) self-rewrite, `ID = 112` (`TargetType = 1`) entity->ground rewrite, and `Type = 10` active skill admission.

Run: `cargo test -p jx2-combat --test combat_validator_tests` and `cargo test -p jx2-app --test combat_cast_validation_tests`
Expect: all tests pass.

## Do NOT touch
- `fsm.rs` / `request_cast` ordering (`TASK-22-57B`), `PendingChaseAttack` / `world_picking.rs` (`TASK-22-57C`), `chat.rs` (`TASK-22-57D`).

## Done when
- [x] `GroundMps` beyond `max_range_mps` clamps along the ray (`ID=107` `(500, 0)` -> `(96, 0)`) and `TargetType` `0/1/2` + active `Type % 100` match `0x0059819c..0x00598931`
- [x] Tests in `combat_validator_tests.rs` and `combat_cast_validation_tests.rs` pass (caller: `GameSession::request_cast -> GameSession::check_cast -> validate_cast`)
- [x] Scoped tests pass: `cargo test -p jx2-combat --lib --test combat_validator_tests`, `cargo test -p jx2-app --lib --test combat_cast_validation_tests --test combat_session_tests --test combat_cast_stages_tests`, `cargo test -p jx2-screens --test viewport_right_and_zoom_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-combat --lib --test combat_validator_tests -- -D warnings`, `cargo clippy -p jx2-app --lib --test combat_cast_validation_tests -- -D warnings`, `cargo fmt -p jx2-combat -p jx2-app -p jx2-screens -- --check`
- [x] Sweep: `matches!(type_mod, -1..=2)` in `crates/jx2-app/` returns 0 hits
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-10: Implemented `TargetType`/`ValidObject` normalization, `f32` ground-range ray clamping, active `skill_supported` alignment, and updated `cross_map_nav_session_tests`; scoped tests/clippy/fmt and `Neon - High` review passed.

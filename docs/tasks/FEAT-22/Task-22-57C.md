# TASK-22-57C: Fix `PendingChaseAttack` retry/approach margin and right-click entity picking fallback

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** TASK-22-57B
- **Evidence:** [docs/evidence/right-click-cast-target-clamp-and-fsm-gates.md](../../evidence/right-click-cast-target-clamp-and-fsm-gates.md) — §4, §5 (`RC-2`, `RC-4`)

## Goal
Retain `PendingChaseAttack` across transient busy/cooldown rejections and approach within `max(40, range * 2 / 3)` (`0x00510820`) before casting, and add `TargetType`/`ValidObject`-aware right-click entity picking so friendly/neutral NPCs under the cursor do not silently fail `TargetType = 2` skills like `Bá Vương Quyền`.

## STOP — report back, do not improvise, if:
- Any existing `click_to_move_tests` or `combat_input_routing_tests` asserts `pending_chase_attack` is cleared on arrival even when `request_cast` is rejected.
- `pick_world_entity` left-click selection semantics would be altered (keep left-click `pick_world_entity` unchanged!).

## Pre-flight
1. `git status` clean; on branch `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TASK-22-57B` is Completed and `SkillCombatRow` exposes `target_type` and `valid_object`.

## Steps
### Step 1 — `crates/jx2-app/src/game_session.rs`, `cast_targeted_or_chase`, `check_pending_chase_attack`
1. In `cast_targeted_or_chase`: store `range_mps: max_range_mps.max(1)` (remove `.max(50)`).
2. In `check_pending_chase_attack` (`0x0058fd00..0x0058ffdb`, `0x00510820`):
```rust
let approach_range = if chase.range_mps <= 40 {
    chase.range_mps
} else {
    ((chase.range_mps * 2) / 3).max(40).min(chase.range_mps)
};
let approach_sq = i64::from(approach_range).saturating_mul(i64::from(approach_range));
if dist_sq > approach_sq {
    let _ = self.issue_move_command((target_pos.x, target_pos.y), false);
    true
} else {
    let _ = self.sim.world.send_command(local_key, NpcCommand::Stand);
    match self.request_cast(chase.skill_id, CastTarget::Entity(chase.target_dw_id)) {
        CastDecision::Rejected(
            CastRejection::OnCooldown { .. }
            | CastRejection::ActorUnavailable
            | CastRejection::OutOfRange { .. },
        ) => true, // Retain pending_chase_attack across transient busy/cooldown/range states.
        _ => {
            self.pending_chase_attack = None;
            true
        }
    }
}
```
Run: `cargo test -p jx2-app --lib --test combat_input_routing_tests --test click_to_move_tests`
Expect: tests pass.

### Step 2 — `crates/jx2-screens/src/world_picking.rs` (`pick_world_entity_for_right_skill`) & `crates/jx2-screens/src/host.rs` (`MouseDown::Right`)
1. Add `pub fn pick_world_entity_for_right_skill(session: &GameSession, camera: &IsometricCamera, pointer: PointI) -> Option<u32>`:
   - Call `pick_world_entity(session, camera, pointer)?;` (or iterate visible entities checking relation).
   - If the active `right_skill` has `target_type == 2` (`EntityOrGround`, e.g. `Bá Vương Quyền` `ID = 107`) and `(valid_object & 0x2) == 0`, return `Some(dw_id)` **only** when the picked entity is hostile (`evaluate_relation` -> `RelationOutcome::Raw(RelationRaw(0x8))`); if non-hostile, prefer any overlapping hostile entity at `pointer`, else return `None` so `MouseForce1` falls back to clamped `GroundMps`.
2. In `crates/jx2-screens/src/host.rs` (`MouseButton::Right` arm, `~line 7725`), call `world_picking::pick_world_entity_for_right_skill(&world.session, &world.camera, pointer)`.

Run: `cargo test -p jx2-screens --lib --test viewport_right_and_zoom_tests`
Expect: tests pass.

### Step 3 — Tests in `crates/jx2-app/tests/combat_input_routing_tests.rs` & `crates/jx2-screens/tests/viewport_right_and_zoom_tests.rs`
1. In `combat_input_routing_tests.rs`: test `PendingChaseAttack` arriving while `OnCooldown` / `Attack` busy retains chase and casts automatically once ready, and melee `96`-MPS chase approaches within `64` MPS before firing.
2. In `viewport_right_and_zoom_tests.rs`: test right-clicking a friendly/neutral NPC with `ID = 107` (`TargetType = 2`) bound to RMB falls back to clamped ground cast and emits `C2S 0x23` instead of silent `DisallowedRelation`.

Run: `cargo test -p jx2-app --test combat_input_routing_tests` and `cargo test -p jx2-screens --test viewport_right_and_zoom_tests`
Expect: all tests pass.

## Do NOT touch
- `crates/jx2-screens/src/host/chat.rs` (`TASK-22-57D`), left-click `pick_world_entity` behavior (`MouseAction` / NPC talk).

## Done when
- [x] `check_pending_chase_attack` retains chase on transient `OnCooldown`/`ActorUnavailable`/`OutOfRange` and uses `(range * 2 / 3).max(40)`; `MouseDown::Right` uses `pick_world_entity_for_right_skill`
- [x] Tests in `combat_input_routing_tests.rs` and `viewport_right_and_zoom_tests.rs` pass (caller: `host.rs MouseDown::Right -> pick_world_entity_for_right_skill -> handle_combat_action(MouseForce1) -> check_pending_chase_attack`)
- [x] Scoped tests pass: `cargo test -p jx2-app --lib --test combat_input_routing_tests --test click_to_move_tests --test combat_cast_stages_tests`, `cargo test -p jx2-screens --lib --test viewport_right_and_zoom_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-app --lib --test combat_input_routing_tests -- -D warnings`, `cargo clippy -p jx2-screens --lib --test viewport_right_and_zoom_tests -- -D warnings`, `cargo fmt -p jx2-app -p jx2-screens -- --check`
- [x] Sweep: `max_range_mps.max(50)` in `crates/jx2-app/` returns 0 hits
- [x] No field/state is written but never read

## Log (one line per work session, maximum 5)
- 2026-12-10: Added `PendingChaseAttack` transient-rejection retention (`halt_walk_run`), `(range * 2 / 3).max(40)` approach margin, and `pick_world_entity_for_right_skill` RMB fallback with overlapping friendly/hostile & `TargetType = 0` tests; `Neon - High` re-review approved.

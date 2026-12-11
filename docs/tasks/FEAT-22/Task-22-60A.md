# TASK-22-60A: Preserve and detach local player across S2C 0x22 (SyncWorld) in jx2-world, fix same-cell re-attach, and stop S2C 0x23 effective-stat stomp

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22, map-change Lv1 appearance reset & F3 `-` attack stats remediation)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.5h — stop and re-plan before exceeding 5h
- **Depends on:** TASK-22-58B (must be Completed)
- **Evidence:** [docs/evidence/map-transition-local-player-lifecycle.md](../../evidence/map-transition-local-player-lifecycle.md) — §1–§4

## Goal
Align `WorldState::sync_world` with `z_unpacked.exe` (`0x00494430` / `0x0055444c`): preserve the local player entity (`equipment`, `effective_damage`, `combat_attrs`, `stat_sync.effective`) across map transitions while removing non-local entities and detaching `region_slot = None`, fix same-cell re-attachment, and prevent `S2C 0x23` from overwriting `S2C 0x34` effective stats.

## STOP — report back, do not improvise, if:
- Any test outside the 7 `jx2-world` test files listed in Evidence §4 relies on `sync_world` deleting `local_player`.
- Preserving local persistent buff `skill_effects` across `sync_world` conflicts with an existing `missile_presentation_tests` invariant.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TASK-22-58B` is Completed so `WorldState::skill_effects` has `persist_owner`.

## Steps
### Step 1 — `crates/jx2-world/src/world.rs`, symbols `WorldState::sync_world`, `WorldState::apply_position`
1. In `sync_world`:
   - If `self.local_player` exists, remove all **other** entities from `self.entities`, `self.by_dw_id`, `self.verified_absent_counterparts`, and `self.presented_burst_casts` (`0x00494430` / `0x00409ec0`); keep `self.local_player` and `self.local_counterpart`.
   - On the preserved local player: set `region_slot = None` (`0x0055444c`), reset transient map state (`doing = NpcDoing::Stand`, `target_mps = None`, `active_cast = None`, `cur_frame = 0`, `total_frames = 0`, `knockback_speed = 0`, `last_attack_target = None`, `local_path_finder.reset()`, `overhead_feedback.clear()`).
   - Keep local player's persistent buff `skill_effects` (`persist_owner` matching local `dw_id`); clear all other `skill_effects`, `missiles`, `cast_release_events`, `pending_missile_spawns`, `ground_objects`, `selected_entity`, `obstacle_grid`.
   - Call `self.subworld.reset(subworld_id, weather)` and `self.subworld.recenter_window(center)` **without** calling `self.relink_entities()` (prevents linking old-map coords if `(rx, ry)` overlaps).
2. In `apply_position`: also enter the `new_reg.add_entity` + `entity.region_slot = Some(slot)` block when `entity.region_slot.is_none()` (fixes detached same-region/same-cell re-attach).

Run: `cargo test -p jx2-world --lib`
Expect: lib tests pass.

### Step 2 — `crates/jx2-world/src/sync.rs`, symbols `WorldSyncHandler::on_player_normal_sync`, `apply_player_fields`
1. In `on_player_normal_sync`: when `world.local_player` is `Some(old_key)` with `entity.dw_id != p.player_id` (role switch), call `world.unbind_local_player_counterpart(true)` AND `world.remove_entity(old_key)` so no stale entity leaks.
2. In `apply_player_fields`: only seed `entity.stat_sync.effective = initial_stats` when `entity.stat_sync.effective == [0; 5]` (preserving `S2C 0x34` `0x34..0x38` effective stats across `0x23`).

### Step 3 — Update 7 `jx2-world` tests (Evidence §4) & add `crates/jx2-world/tests/map_change_local_player_tests.rs` *(new)*
1. Update `spatial_region_tests.rs`, `combat_learned_skill_sync_tests.rs`, `combat_status_sync_tests.rs`, `render_bridge_tests.rs` (local-player preservation with `region_slot == None` across `sync_world`, full clear on `unbind`/role-switch/`ItemSessionReset`), and `world_relation_social_tests.rs`, `world_pk_sync_tests.rs`, `world_relation_pk_tests.rs` (use `unbind_local_player_counterpart(false)` for detached-sync tests).
2. In `map_change_local_player_tests.rs`: test `equipment.ids`, `effective_damage`, `stat_sync.combat_attrs`, `stat_sync.effective`, `VisualRequestKey`, and same-cell re-attach survive `S2C 0x22` (including duplicate `0x22`) -> `S2C 0x23` and `S2C 0x22` -> `S2C 0x25`, while different-ID `0x23` and `ItemSessionReset` still reset cleanly.

Run: `cargo test -p jx2-world --test map_change_local_player_tests --test spatial_region_tests --test combat_learned_skill_sync_tests --test combat_status_sync_tests --test render_bridge_tests --test world_relation_social_tests --test world_pk_sync_tests --test world_relation_pk_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-app/src/game_session.rs` and `crates/jx2-screens/src/host.rs` (`TASK-22-60B`).

## Done when
- [x] `sync_world` preserves `local_player` (`equipment`, `effective_damage`, `stat_sync.effective`, `combat_attrs`) with `region_slot == None`, same-cell re-attach links cleanly, and `apply_player_fields` preserves synced `effective` stats.
- [x] `map_change_local_player_tests` passes (production caller: `WorldSyncHandler::on_sync_world -> WorldState::sync_world -> WorldSyncHandler::on_player_normal_sync -> WorldRenderBridge::reconcile_active_entities`).
- [x] Scoped tests pass: `cargo test -p jx2-world --lib --test map_change_local_player_tests --test spatial_region_tests --test combat_learned_skill_sync_tests --test combat_status_sync_tests --test render_bridge_tests --test world_relation_social_tests --test world_pk_sync_tests --test world_relation_pk_tests --test world_visual_assembly_tests --test network_sync_tests --test damage_tag_sync_tests`.
- [x] Scoped lint & format clean: `cargo clippy -p jx2-world --lib --test map_change_local_player_tests --test spatial_region_tests --test render_bridge_tests -- -D warnings` and `cargo fmt -p jx2-world -- --check`.
- [x] Sweep: `self.entities.clear()` in `WorldState::sync_world` (`crates/jx2-world/src/world.rs`) returns 0 hits.
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-11: Completed and reviewed (1 fix iteration; also updated `world_relation_mode_tests.rs` & `world_visibility_tests.rs` detached-sync tests and cleared `spawned_burst_missiles` in `sync_world`); scoped tests, clippy, and fmt passed.

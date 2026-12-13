# TASK-22-86B: Reuse `RenderFrame`, active-entity keys, borrowed NPC visual keys and conservative overhead culling

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 3.0h — stop and re-plan before exceeding 4.5h
- **Depends on:** [TASK-22-85](Task-22-85.md), [TASK-22-86A](Task-22-86A.md) (must both be Completed)
- **Evidence:** [docs/evidence/post-task22-83-frame-perf-bottlenecks.md](../../evidence/post-task22-83-frame-perf-bottlenecks.md) — `§2 B-2` and 2026-12-13 Addendum (`Allocation and UI scope (B-2, B-3)`).

## Goal
Eliminate per-frame `RenderFrame`, pose, active-entity, and normal-NPC key heap churn on warmed frames and skip `build_overhead_with_offset` only for entities whose overlays are provably outside the viewport.

## STOP — report back, do not improvise, if:
- Frame reuse invalidates a live snapshot while `world_renderer`, `world_overlays`, or `role_status_hud` borrows `last_render_frame`, or breaks callers expecting owned `RenderFrame` returns.
- Viewport pre-culling risks discarding any visible foot selection ring, HP bar, chat bubble, stall banner, or quest marker. Keep uncertain cases on the full path.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`; `TASK-22-85` and `TASK-22-86A` `[x] Completed` in `INDEX.md`.
2. Inspect `crates/jx2-world/src/{world,visual_transform,render_bridge,tick,nameplate}.rs`, `crates/jx2-app/src/game_session.rs`, and `crates/jx2-screens/src/{host,world_overlays}.rs`.

## Steps
### Step 1 — `crates/jx2-world/src/{world.rs,visual_transform.rs}`, symbols `collect_active_entity_keys_into`, pooled transform helpers
1. In `world.rs`, add `pub fn collect_active_entity_keys_into(&self, seen: &mut HashSet<EntityKey>, out: &mut Vec<EntityKey>)` (clears both, deduplicates active regions, sorts by `dw_id`, keeps `active_entities()` intact).
2. In `visual_transform.rs`, add `apply_paperdoll_world_transform_with_poses_pooled` and `apply_normal_npc_world_transform_with_pose_pooled` accepting `scratch: &mut PoseEvalScratch` and `pose_pool: &mut Vec<SkeletalPose>` (popping from `pose_pool` or allocating only when empty), preserving body/mount pose reuse, zero-bone local sockets, and identity bind poses.

Run: `cargo test -p jx2-world --lib --test world_visual_transform_tests`
Expect: all pass, 0 failed.

### Step 2 — `crates/jx2-world/src/render_bridge.rs`, symbols `WorldRenderBridge`, `collect_scene_reconciled_into`
1. Add scratch fields on `WorldRenderBridge` (`pose_scratch`, `pose_pool`, `active_seen_scratch`, `active_keys_scratch_ordered`). Add `collect_scene_reconciled_into(..., out: &mut RenderFrame)` (first draining `out.scene` poses into `pose_pool`, then clearing and refilling `overlays`, `local_statuses`, `missiles`, `missile_audio_events`, `skill_audio_events`, `npc_action_audio_events`, `combat_feedback`, `skill_effects` via `&mut Vec<...>` output buffers in `collect_missiles`, `collect_skill_audio_events`, `collect_skill_effects`, and local status collection; keep `collect_scene_reconciled` as an owned wrapper).
2. In `reconcile_active_entities_slice`, compare borrowed `display_type: &str` (`templates.res_type_override(&entity.title).unwrap_or(entity.npc_res_type.as_str())`) + `LogicalAction` against cached `instance.request_key` and `self.failures` before allocating an owned `VisualRequestKey::NormalNpc` string on miss/update. Preserve player equipment diagnostics, skill transitions, and retry rules.
3. Before `build_overhead_with_offset` in `collect_scene_reconciled_into`, run a conservative screen-bounds check projecting **both** `foot = (visual_mps.0, visual_mps.1, entity.map_z)` (selection ring in `world_overlays.rs:247-280`) and `head = (visual_mps.0, visual_mps.1, entity.map_z + entity.stature_offset)` with zoom- and content-aware horizontal/vertical margins (keeping uncertain/long-bubble cases unculled). Never gate overheads on `EntityVisibility.model` or visual load success, and never cull audio, combat feedback, or effect anchors.

Run: `cargo test -p jx2-world --lib --test render_bridge_tests --test render_bridge_cache_tests`
Expect: all pass, 0 failed.

### Step 3 — `crates/jx2-world/src/tick.rs`, `crates/jx2-app/src/game_session.rs`, `crates/jx2-screens/src/host.rs`, symbols `render_snapshot_with_offsets_into`, `collect_render_frame_into`, `ScreenHost::tick_with`
1. Add `WorldSimulation::render_snapshot_with_offsets_into(..., out: &mut RenderFrame)` using `collect_active_entity_keys_into` and clearing ready audio events once (keep `render_snapshot` / `render_snapshot_with_offsets`).
2. Add `GameSession::collect_render_frame_into(..., out: &mut RenderFrame)` (keep `collect_render_frame`).
3. In `ScreenHost::tick_with`, `let mut frame = world.last_render_frame.take().unwrap_or_default();` → pass `&mut frame` to `collect_render_frame_into`, dispatch audio events once, then store `world.last_render_frame = Some(frame)`.

Run: `cargo test -p jx2-world --test tick_tests && cargo test -p jx2-app --test game_loop_world_integration_tests`
Expect: all pass, 0 failed.

### Step 4 — `crates/jx2-world/tests/render_frame_reuse_tests.rs` (new) & `crates/jx2-screens/tests/world_overlays_seam_tests.rs`
1. Create `render_frame_reuse_tests.rs` with `snapshot_reuses_independent_poses_and_resets_events` (different parts across warm frames, zero-bone sockets, missing subset slots, stable `bone_palette` capacity, correct transforms, no stale events/statuses/feedback) and `active_region_change_preserves_order_and_overhead_edges` (focus shift without respawning, `dw_id` order, borrowed-key cache hits & invalidation, visible edge labels with missing model, far-offscreen rejection).
2. Add `partial_overlays_survive_zoom_and_offset` in `world_overlays_seam_tests.rs` verifying foot-ring, HP bar, chat bubble, and nameplate emission near viewport edges across zoom and reconciliation offsets.

Run: `cargo test -p jx2-world --test render_frame_reuse_tests && cargo test -p jx2-screens --test world_overlays_seam_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- `crates/jx2-render/src/text/renderer.rs`, `crates/jx2-ui/src/render/renderer.rs`, `minimap.rs`, `role_status_hud.rs` (`TASK-22-86C`), or `world_renderer.rs` / `entity_pipeline.rs` (`TASK-22-87A`/`B`).

## Done when
- [x] `snapshot_reuses_independent_poses_and_resets_events`, `active_region_change_preserves_order_and_overhead_edges`, and `partial_overlays_survive_zoom_and_offset` pass (production caller: `ScreenHost::tick_with -> GameSession::collect_render_frame_into -> WorldSimulation::render_snapshot_with_offsets_into -> WorldRenderBridge::collect_scene_reconciled_into`).
- [x] Scoped tests pass: `cargo test -p jx2-world --lib --test render_frame_reuse_tests --test render_bridge_tests --test render_bridge_cache_tests --test world_visual_transform_tests --test tick_tests --test world_overhead_tests --test position_reconciliation_tests --test spatial_region_tests`, `cargo test -p jx2-app --lib --test game_loop_world_integration_tests`, and `cargo test -p jx2-screens --lib --test world_overlays_seam_tests --test world_tick_and_map_tests --test live_audio_seam_tests`
- [x] Scoped lint & format clean: `cargo clippy` with the same package/target flags plus `-- -D warnings`, and `cargo fmt -p jx2-world -p jx2-app -p jx2-screens -- --check`
- [x] Sweep: `rg -n 'active_entities\(|build_overhead_with_offset\(' crates/jx2-world/src/tick.rs crates/jx2-world/src/render_bridge.rs` returns 0 hits in the `*_into` path; all new scratch fields have readers.

## Log (one line per work session, maximum 5)
- 2026-12-13 — Split from `TASK-22-86`; specified `EntityKey` scratch ownership, `collect_*_into` sub-buffers, and foot+head overhead culling.
- 2026-12-13: 4 Neon — Implemented RenderFrame/pose/active-key reuse, borrowed NormalNpc visual key lookup, conservative foot+head overhead culling, and reuse/edge-overlay seam tests; tests 171 passed; clippy/fmt clean
- 2026-12-13: 4 Neon — fix iteration 1: guard collect_active_entity_keys_into seen insertion with live-entity check and tighten bottom-edge HP bar quad assertions; tests 27 passed

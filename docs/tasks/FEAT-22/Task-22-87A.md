# TASK-22-87A: Budget synchronous entity visual and texture loads per frame with near-first prioritization

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4.0h
- **Depends on:** [TASK-22-83](Task-22-83.md), [TASK-22-86C](Task-22-86C.md) (must both be Completed)
- **Evidence:** [docs/evidence/post-task22-83-frame-perf-bottlenecks.md](../../evidence/post-task22-83-frame-perf-bottlenecks.md) — `§2 B-1` and 2026-12-13 Addenda (`Asset loading and draw order (B-1, B-4)` & `Source line corrections`).

## Goal
Cap synchronous per-snapshot visual builds/uncached clip loads and per-frame entity texture decode/mipmap uploads using near-first prioritization while converging all visible demand within cache capacity.

## STOP — report back, do not improvise, if:
- Deferring visual loads displays stale equipment for a modified entity or leaves persistent missing textures after demand settles within cache capacity.
- Counting player clip switches in `load_attempts_total()` breaks the existing `render_bridge_cache_tests` contract.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`; `TASK-22-83` and `TASK-22-86C` `[x] Completed` in `INDEX.md`.
2. Record cold and warm timings of a repeatable crowded scene via `TASK-22-85` telemetry. Inspect `crates/jx2-screens/src/world_renderer.rs` and `crates/jx2-world/src/{render_bridge,tick,player_visual}.rs`.

## Steps
### Step 1 — `crates/jx2-screens/src/world_renderer.rs`, symbols `DEFAULT_ENTITY_TEX_LOAD_BUDGET_PER_FRAME`, `WorldGpuRenderer::set_entity_texture_load_budget`, `record_world`
1. Add `pub const DEFAULT_ENTITY_TEX_LOAD_BUDGET_PER_FRAME: usize = 8;` and `pub fn set_entity_texture_load_budget(&mut self, limit: usize)` (clamped `.max(1)`).
2. In `record_world`, collect unseen distinct texture hashes across `frame.scene.items()` (matching `push_subset_draws`'s per-slot fallback to `mesh_item.texture_hash` when a slot is `None` or `subset_texture_hashes.is_empty()`), prioritize by squared MPS distance from `inputs.camera` focus `(focus_x, focus_y)` to `mesh_item.world_transform[3][0..2]` (tie-broken by `entry.insert_order`), deduplicate keeping nearest priority, skip resident (`tex_cache`) and `missing_textures`, and stop after `budget` distinct uncached attempts (including failures; 1 attempt = diffuse + optional opacity + mip upload). Deferred hashes stay out of `missing_textures`, use the fallback texture key, and retry on subsequent frames.

Run: `cargo test -p jx2-screens --test world_gpu_composite_tests --test world_cache_eviction_tests`
Expect: all pass, 0 failed.

### Step 2 — `crates/jx2-world/src/{render_bridge.rs,tick.rs,player_visual.rs}`, symbols `DEFAULT_VISUAL_LOAD_BUDGET_PER_SNAPSHOT`, `reconcile_active_entities_slice`
1. Add `pub const DEFAULT_VISUAL_LOAD_BUDGET_PER_SNAPSHOT: usize = 6;` and `pub fn set_visual_load_budget(&mut self, limit: usize)` (clamped `.max(1)`). Thread `camera: Option<&IsometricCamera>` and `reconciler: Option<&VisualPositionReconciler>` into `reconcile_active_entities_slice` from `tick.rs` (`render_snapshot`, `render_snapshot_with_offsets`, `render_snapshot_with_offsets_into`) and `render_bridge.rs::collect_scene_inner` (`collect_scene`, `collect_scene_with_offsets`), passing `None, None` from `advance_visuals`.
2. Perform cleanup, visibility checks, exact cache hits, `NormalNpc` in-memory clip switches, and failure-cap checks unbudgeted first. Then sort remaining load-eligible entities deterministically by `(is_local_desc, in_frustum_desc, dist_sq_mps_asc, dw_id_asc)` via `is_entity_in_viewport_frustum` (falling back to `dw_id` order when `camera` is `None`) using stateless per-snapshot re-derivation.
3. Enforce the snapshot budget on full builds and player clip switches whose target `.ani` is not yet cached in `VisualAssetCache` (cached `.ani` switches are free). Keep snapshot budget counting separate from `load_attempts_total()` so `render_bridge_cache_tests` (`:937,961,988`) remains valid. When an entity with changed body/mount/equipment is deferred, evict its stale `self.visuals` entry without incrementing `self.failures`.

Run: `cargo test -p jx2-world --lib --test render_bridge_cache_tests --test render_bridge_tests --test position_reconciliation_tests`
Expect: all pass, 0 failed.

### Step 3 — `crates/jx2-world/tests/render_bridge_cache_tests.rs` & `crates/jx2-screens/tests/render_frame_perf_tests.rs`
1. Add `snapshot_prioritizes_current_visual_requests` (`render_bridge_cache_tests.rs`) and `record_world_defers_then_resolves_masked_textures` (`render_frame_perf_tests.rs`) checking exact attempt counts, near-first selection, duplicate hashes, real failures vs deferrals, changed/removed entities, convergence with 0 warm loads, and fallback + final masked pixel readback.
2. Record cold/warm `U-1` comparison in `docs/evidence/post-task22-83-frame-perf-bottlenecks.md`, distinguishing attempt budgets from wall-clock guarantees.

Run: `cargo test -p jx2-world --test render_bridge_cache_tests snapshot_prioritizes_current_visual_requests && cargo test -p jx2-screens --test render_frame_perf_tests record_world_defers_then_resolves_masked_textures`
Expect: both pass, 0 failed.

## Do NOT touch
- `EntityRenderPipeline::record_scene_queues` (`TASK-22-87B`), `EntityTextureCache` mipmap filter/`ClampToEdge` (`TASK-22-82`/`83`), `FramePacer`/`FrameTelemetry` (`TASK-22-85`), `prepare_entity_durations`, terrain streaming, VFX loading, or preview rendering.

## Done when
- [x] `snapshot_prioritizes_current_visual_requests` and `record_world_defers_then_resolves_masked_textures` pass (production callers: `WorldSimulation::render_snapshot_with_offsets_into -> reconcile_active_entities_slice`, `WorldGpuRenderer::record_world`).
- [x] Cold/warm `U-1` delta recorded in `post-task22-83-frame-perf-bottlenecks.md`; warm steady-state repeats perform 0 new loads.
- [x] Scoped tests pass: `cargo test -p jx2-world --lib --test render_bridge_cache_tests --test render_bridge_tests --test render_frame_reuse_tests --test tick_tests --test world_visual_assembly_tests --test position_reconciliation_tests` and `cargo test -p jx2-screens --lib --test render_frame_perf_tests --test world_gpu_composite_tests --test world_cache_eviction_tests --test frame_alloc_and_morph_tests`
- [x] Scoped lint, downstream check & format clean: `cargo clippy` with the same package/target flags plus `-- -D warnings`, `cargo check -p jx2-app --tests`, and `cargo fmt -p jx2-world -p jx2-screens -- --check`
- [x] Sweep: `rg -n 'set_entity_texture_load_budget|set_visual_load_budget|reconcile_active_entities_slice' crates/` confirms all callers pass expected camera/reconciler context and every new counter/field has a reader.

## Log (one line per work session, maximum 5)
- 2026-12-13 — Split B-1 from `TASK-22-87`; added explicit budget defaults/setters, stale-visual eviction, and `load_attempts_total()` isolation.
- 2026-12-13: 4 Neon — Budgeted near-first entity texture loads (DEFAULT_ENTITY_TEX_LOAD_BUDGET_PER_FRAME=8) and visual loads/uncached player clip switches (DEFAULT_VISUAL_LOAD_BUDGET_PER_SNAPSHOT=6) with stale-visual eviction, seam tests, and U-1 telemetry; tests 134 passed (66 jx2-world, 68 jx2-screens); clippy/fmt clean
- 2026-12-14: 4 Neon — fix iteration 1: added `NpcResRegistry::resolve_player_action_with_clip_override` to eliminate unbudgeted VFS `.mtl` reads/parses in `player_clip_switch_is_cached` and `switch_player_visual_action_inner`, and discriminated `dw_id_asc` tie-breaking with `budget = 1` in `snapshot_prioritizes_current_visual_requests`; tests 123 passed

# TASK-22-86A: Add reusable skeletal pose scratch/pool and `Arc` subset texture hashes in `jx2-render`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.0h — stop and re-plan before exceeding 3.5h
- **Depends on:** [TASK-22-79](Task-22-79.md) (must be Completed)
- **Evidence:** [docs/evidence/post-task22-83-frame-perf-bottlenecks.md](../../evidence/post-task22-83-frame-perf-bottlenecks.md) — `§2 B-2` and 2026-12-13 Addenda (`Allocation and UI scope (B-2, B-3)` & `Source line corrections`).

## Goal
Eliminate per-mesh pose traversal allocations and per-item `subset_texture_hashes` cloning in `jx2-render` by exposing `PoseEvalScratch`, pooled `SkeletalPose` queue draining, and shared `Arc<[Option<u32>]>`.

## STOP — report back, do not improvise, if:
- Reusing `SkeletalPose` buffers changes bone palette ordering, zero-bone socket matrices, or identity bind poses compared to `Model3D::evaluate_pose`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`; `TASK-22-79` `[x] Completed` in `INDEX.md`.
2. Inspect `crates/jx2-render/src/{model,scene_queue,lib}.rs` and `rg -n 'subset_texture_hashes|evaluate_pose|default_bind_pose' crates/`.

## Steps
### Step 1 — `crates/jx2-render/src/{model.rs,lib.rs}`, symbols `PoseEvalScratch`, `Model3D::evaluate_pose_into`, `Model3D::default_bind_pose_into`, `Model3D::subset_texture_hashes`
1. Add `#[derive(Default, Debug)] pub struct PoseEvalScratch { states: Vec<BoneAnimState> }` (re-exported in `lib.rs`). Refactor `evaluate_pose` so `states` holds `BoneAnimState::Resolved(Option<[[f32; 4]; 4]>)` without allocating a separate `resolved` `Vec`.
2. Add `pub fn evaluate_pose_into(&self, anim: &AnimationClip, time_ms: f32, looping: bool, scratch: &mut PoseEvalScratch, out: &mut SkeletalPose)` and `pub fn default_bind_pose_into(&self, out: &mut SkeletalPose)` that clear and refill `out.bone_palette` and `out.socket_matrices` (preserving existing zero-bone socket transforms and identity bind poses). Keep `evaluate_pose` and `default_bind_pose` as thin wrappers.
3. Change `Model3D::subset_texture_hashes` to `Arc<[Option<u32>]>` and update `with_subset_texture_hashes(mut self, hashes: impl Into<Arc<[Option<u32>]>>)`.

Run: `cargo test -p jx2-render --lib`
Expect: all unit tests pass, 0 failed.

### Step 2 — `crates/jx2-render/src/scene_queue.rs`, symbols `SceneMeshItem`, `SceneQueue::drain_poses_into`, `push_model_pooled`, `push_paperdoll_with_poses_pooled`
1. Change `SceneMeshItem::subset_texture_hashes` to `Arc<[Option<u32>]>` and clone via `Arc::clone` in `push_model_with_pose` (preserving all existing push methods).
2. Add `pub fn drain_poses_into(&mut self, pool: &mut Vec<SkeletalPose>)` that drains `SceneItem::Mesh(m)` poses in **reverse** item order (so subsequent `pool.pop()` calls match part capacities in FIFO order), then clears `self.items` and resets `next_insert_order = 0` and `is_sorted = true`.
3. Add `push_model_pooled` / `push_paperdoll_with_poses_pooled` helpers (or a `push_model_with_pose` accepting an already-populated `SkeletalPose`) so callers can push recycled poses without `SkeletalPose` reallocations.

Run: `cargo test -p jx2-render --lib`
Expect: all unit tests pass, 0 failed.

### Step 3 — Update affected test literals & add `model_tests` / `scene_pipeline_tests` coverage
1. Update `subset_texture_hashes` literals/assertions in `crates/jx2-render/tests/entity_cache_eviction_tests.rs`, `crates/jx2-render/tests/entity_pipeline_cache_tests.rs` (in-place edit only, file >1,500 lines), `crates/jx2-render/tests/scene_pipeline_tests.rs`, and `crates/jx2-world/tests/visual_texture_hash_tests.rs` (use `.as_ref()` or `Arc::from([...])`).
2. Add `evaluate_pose_into_matches_owned_and_reuses_buffers` in `crates/jx2-render/tests/model_tests.rs` (covering animated bones, zero-bone meshes with sockets, bind pose, and `capacity()` stability across calls).
3. Add `scene_queue_drain_poses_preserves_capacity_and_order` in `crates/jx2-render/tests/scene_pipeline_tests.rs` (verifying `Arc::ptr_eq` on `subset_texture_hashes`, reverse-drain FIFO capacity preservation, and queue reset).

Run: `cargo test -p jx2-render --lib --test model_tests --test scene_pipeline_tests --test entity_cache_eviction_tests --test entity_pipeline_cache_tests`
Expect: all pass, 0 failed.

## Do NOT touch
- `WorldRenderBridge`, `GameSession`, `ScreenHost`, `UiRenderer`, or `EntityRenderPipeline::record_scene_queues` (owned by `TASK-22-86B`/`C` and `TASK-22-87B`).

## Done when
- [x] `evaluate_pose_into_matches_owned_and_reuses_buffers` and `scene_queue_drain_poses_preserves_capacity_and_order` pass; `PoseEvalScratch` has no `resolved` `Vec`, and `SceneMeshItem::subset_texture_hashes` uses `Arc<[Option<u32>]>` (production callers wired in `TASK-22-86B`).
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test model_tests --test scene_pipeline_tests --test entity_cache_eviction_tests --test entity_pipeline_cache_tests` and `cargo test -p jx2-world --test visual_texture_hash_tests`
- [x] Scoped lint, downstream check & format clean: `cargo clippy -p jx2-render --lib --test model_tests --test scene_pipeline_tests --test entity_cache_eviction_tests --test entity_pipeline_cache_tests -- -D warnings`, `cargo check -p jx2-world -p jx2-screens --tests`, and `cargo fmt -p jx2-render -p jx2-world -- --check`
- [x] Sweep: `rg -n 'subset_texture_hashes' crates/` shows `Arc<[Option<u32>]>` on `Model3D` and `SceneMeshItem` with no `.to_vec()`/`Vec` cloning per queued mesh.

## Log (one line per work session, maximum 5)
- 2026-12-13 — Split from `TASK-22-86`; removed redundant `resolved` `Vec` and listed all 4 `Arc<[Option<u32>]>` test sites.
- 2026-12-13: 4 Neon — Added `PoseEvalScratch`, `evaluate_pose_into`/`default_bind_pose_into`, pooled `SceneQueue` pose draining/pushing, and `Arc<[Option<u32>]>` `subset_texture_hashes`; tests 117 passed; clippy/fmt clean.
- 2026-12-13: 4 Neon — fix iteration 1: guard `evaluate_pose_into` `bone_map` fast path with clip pointer equality + name-lookup fallback, share static `OnceLock` empty `subset_texture_hashes` `Arc`; tests 114 passed

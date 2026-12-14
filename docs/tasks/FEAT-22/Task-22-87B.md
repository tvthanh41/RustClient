# TASK-22-87B: Partition `EntityRenderPipeline` draws once per frame and eliminate redundant pass binds

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.0h — stop and re-plan before exceeding 3.5h
- **Depends on:** [TASK-22-87A](Task-22-87A.md) (must be Completed)
- **Evidence:** [docs/evidence/post-task22-83-frame-perf-bottlenecks.md](../../evidence/post-task22-83-frame-perf-bottlenecks.md) — `§2 B-4` and 2026-12-13 Addenda (`Asset loading and draw order (B-1, B-4)` & `Source line corrections`).

## Goal
Classify `prepared_draws_scratch` once per frame in `EntityRenderPipeline::record_scene_queues`, resolve subset bind groups before the render pass, and elide redundant VB/IB/group-1 binds with pixel parity.

## STOP — report back, do not improvise, if:
- Any optimization reorders coplanar opaque draws, transparent ties, sprites, or trails, or retains stale `wgpu::BindGroup` handles across cache invalidation.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`; `TASK-22-87A` `[x] Completed` in `INDEX.md`.
2. Inspect `EntityRenderPipeline::{record_scene_queue,record_scene_queues}` and `EntityPipelineCacheStats` in `crates/jx2-render/src/entity_pipeline.rs` (`~342..358`, `~1720..2229`).

## Steps
### Step 1 — `crates/jx2-render/src/entity_pipeline.rs`, symbols `EntityRenderPipeline`, `record_scene_queues` (phase partitioning & pre-pass resolution)
1. Add reusable `phase_draws_scratch: [Vec<usize>; 5]` and `resolved_subset_bind_groups_scratch: Vec<wgpu::BindGroup>` on `EntityRenderPipeline`.
2. Clear and populate `phase_draws_scratch` in one pass over `prepared_draws_scratch` (`[Ground, WorldEntity(opaque), WorldEntity(transparent), SkyOverlay, NoDepth]`), preserving exact within-phase draw order and ties.
3. After `sync_model_bind_group_cache_generations()` and `ensure_model_bind_group`, populate `resolved_subset_bind_groups_scratch` (parallel to `prepared_subsets_scratch`) before creating the `wgpu::RenderPass`, and `.clear()` it immediately after `drop(rpass)` so eviction/invalidation cannot leave stale handles.

Run: `cargo test -p jx2-render --lib --test entity_pipeline_cache_tests`
Expect: all pass, 0 failed.

### Step 2 — `crates/jx2-render/src/entity_pipeline.rs`, symbols `record_scene_queues`, `EntityPipelineCacheStats` (state tracking & counters)
1. Track `BoundVertexBuffer` (`Sprite | Morph | Static(wgpu::Buffer)`) and `BoundIndexBuffer` (`Sprite | Static(wgpu::Buffer)`) inside the pass, comparing `wgpu::Buffer` by value (`==`, never `std::ptr::eq`, since `MeshGpuCache` clones handles) and preserving `*base_vertex` on morph draws.
2. Track `last_group1: Option<(u64, u32, TextureWrapMode, u32)>` (`cache_id`, `effective_tex_key`, `wrap_mode`, `model_offset`); skip `set_bind_group(1, ...)` only when all four match on a skinned draw, and reset `last_group1 = None` on every Sprite/Trail pipeline transition (incompatible `group 0` layout disturbs `group 1`).
3. Add `last_frame_phase_classifications`, `last_frame_pipeline_binds`, `last_frame_group0_binds`, `last_frame_group1_binds`, `last_frame_vb_binds`, and `last_frame_ib_binds` (`usize`) to `EntityPipelineCacheStats` (updated in `record_scene_queues` and returned by `cache_stats()`).

Run: `cargo test -p jx2-render --test shader_parity_tests --test entity_cache_eviction_tests --test entity_mipmap_tests`
Expect: all pass, 0 failed.

### Step 3 — `crates/jx2-render/tests/scene_pipeline_tests.rs` & matched `U-1` comparison
1. Add `phase_dispatch_preserves_pixels_and_reuses_bindings` verifying `last_frame_phase_classifications == prepared_draws`, reduced VB/IB/group-1 binds across matching subsets, coplanar opaque draws, transparent ties, Sprite↔Skinned layout resets, shared textures with distinct `model_offset`s, and exact pixel parity.
2. Record matched warmed frame-time comparison (`U-1`) in `docs/evidence/post-task22-83-frame-perf-bottlenecks.md`.

Run: `cargo test -p jx2-render --test scene_pipeline_tests phase_dispatch_preserves_pixels_and_reuses_bindings`
Expect: passes, 0 failed.

## Do NOT touch
- `render_models_inner` (preview path), `WorldGpuRenderer` texture budgets (`TASK-22-87A`), `EntityTextureCache` mipmaps/samplers, or `FramePacer`/`FrameTelemetry`.

## Done when
- [x] `phase_dispatch_preserves_pixels_and_reuses_bindings` passes (production callers: `WorldGpuRenderer::record_world -> EntityRenderPipeline::record_scene_queue -> record_scene_queues`), confirming single classification per draw, pre-pass subset bind resolution, reduced redundant binds, and pixel parity.
- [x] Matched `U-1` warm comparison appended to `post-task22-83-frame-perf-bottlenecks.md`; all new `EntityPipelineCacheStats` counters are read in tests/stats.
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test scene_pipeline_tests --test entity_pipeline_cache_tests --test shader_parity_tests --test entity_cache_eviction_tests --test entity_mipmap_tests`
- [x] Scoped lint, downstream check & format clean: `cargo clippy -p jx2-render --lib --test scene_pipeline_tests --test entity_pipeline_cache_tests --test shader_parity_tests --test entity_cache_eviction_tests --test entity_mipmap_tests -- -D warnings`, `cargo check -p jx2-screens --tests`, and `cargo fmt -p jx2-render -- --check`
- [x] Sweep: `rg -n 'model_bind_groups\[' crates/jx2-render/src/entity_pipeline.rs` returns 0 hits inside the `wgpu::RenderPass` loop.

## Log (one line per work session, maximum 5)
- 2026-12-13 — Split B-4 draw-dispatch from `TASK-22-87`; specified `wgpu::Buffer` `==` comparison, Sprite `group 1` invalidation, and dispatch stats.
- 2026-12-14: 4 Neon — Partitioned `record_scene_queues` draws once via `phase_draws_scratch`, pre-resolved subset bind groups before `begin_render_pass`, added VB/IB/group-1 bind elision with Sprite layout reset and `EntityPipelineCacheStats` dispatch counters, added `phase_dispatch_preserves_pixels_and_reuses_bindings`, and recorded matched `U-1` comparison; tests 110 passed; clippy/fmt clean.

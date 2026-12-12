# TASK-22-68A: Add `MeshId`, persistent `MeshGpuCache`, dynamic uniform slabs, and BindGroup cache in `EntityRenderPipeline`

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 4h — stop and re-plan before exceeding 6h
- **Depends on:** [TASK-22-66A](Task-22-66A.md) (must be Completed)
- **Evidence:** [docs/evidence/render-and-frame-performance-audit.md](../../evidence/render-and-frame-performance-audit.md) — §1 Item #1 (`EntityRenderPipeline` per-frame GPU buffer & BindGroup churn)

## Goal
Eliminate ~740+ per-frame GPU buffer creations and ~250–450 BindGroup allocations in `EntityRenderPipeline` by caching static mesh VBs/IBs by `MeshId`, packing per-frame uniforms into two growable dynamic-offset slab buffers, caching group-1 BindGroups per texture, and batching consecutive sprites.

## STOP — report back, do not improvise, if:
- `min_uniform_buffer_offset_alignment` on the active `wgpu::Adapter` exceeds `256` bytes and breaks dynamic-offset alignment assumptions (query `device.limits().min_uniform_buffer_offset_alignment` dynamically).
- Changing group-1 `BindGroupLayout` to `has_dynamic_offset: true` breaks `RolePreviewRenderer` or `scene_pipeline_tests` without updating `render_models_inner`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `MeshFile` (`crates/jx2-render/src/mesh.rs`) and `EntityRenderPipeline::{render_scene_queue, render_models_inner, build_subset_draws, prepare_trail_draw}` (`crates/jx2-render/src/entity_pipeline.rs`).

## Steps
### Step 1 — `crates/jx2-render/src/mesh.rs`, symbol `MeshFile`
1. Add a monotonic `MeshId(u64)` (generated via `AtomicU64` on `MeshFile::parse` and any `MeshFile` constructor/helper; cloned `MeshFile` keeps its `MeshId` unless mutated by `.3e` vertex morphing, which mints or invalidates appropriately).

Run: `cargo test -p jx2-render --test mesh_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-render/src/entity_pipeline.rs`, symbols `EntityRenderPipeline`, `render_scene_queue`, `render_models_inner`, `build_subset_draws`, `prepare_trail_draw`
1. Add `MeshGpuCache` keyed by `MeshId` storing immutable `(vertex_buffer, index_buffer)` (with bounded LRU/generation eviction so evicted meshes never leak GPU memory).
2. Switch group-1 uniform bindings (`model_buffer`, `bone_buffer`) to `has_dynamic_offset: true` backed by two persistent growable GPU slab buffers (`model_slab`, `bone_slab`, aligned to `device.limits().min_uniform_buffer_offset_alignment.max(256)`), with a single shared identity bone-palette slot at offset `0` for `0`-bone static meshes and `.3e` quads; upload each frame's uniforms in 2 `queue.write_buffer` calls.
3. Cache group-1 BindGroups keyed by `(tex_hash, slab_generations)` (invalidated only if a slab reallocates), passing dynamic offsets in `set_bind_group(1, bg, &[model_off, bone_off])`.
4. Keep persistent `scene_buffer`, `unlit_scene_buffer`, `sprite_camera_buffer`, static quad `sprite_index_buffer`, and a growable `sprite_vertex_buffer`, batching consecutive `SceneItem::Sprite` items sharing `(tex_hash, blend_mode, depth_test)`.
5. Track last bound pipeline and group-0 bind group in `render_scene_queue` and `render_models_inner` to skip redundant `set_pipeline`/`set_bind_group(0)` calls.

Run: `cargo test -p jx2-render --test scene_pipeline_tests`
Expect: all tests pass, 0 failed.

### Step 3 — NEW `crates/jx2-render/tests/entity_pipeline_cache_tests.rs`
1. Verify repeated `render_scene_queue` frames reuse cached `MeshGpuCache` VBs/IBs and BindGroups with zero growth after warmup, handle slab reallocation cleanly, batch identical consecutive sprites, and produce identical pixel output to uncached rendering.

Run: `cargo test -p jx2-render --test entity_pipeline_cache_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-render/src/terrain.rs` or `crates/jx2-ui/src/render/renderer.rs` (owned by `TASK-22-68B`).

## Done when
- [x] `MeshId` and `MeshGpuCache` eliminate per-frame static VB/IB creation (`crates/jx2-render/src/mesh.rs`, `entity_pipeline.rs`).
- [x] Dynamic uniform slabs, texture-keyed BindGroup cache, persistent scene/sprite buffers, and redundant state elision are wired in both `render_scene_queue` and `render_models_inner`.
- [x] NEW `entity_pipeline_cache_tests` passes (production caller: `WorldGpuRenderer::render_world -> EntityRenderPipeline::render_scene_queue`).
- [x] Scoped tests pass: `cargo test -p jx2-render --lib --test entity_pipeline_cache_tests --test scene_pipeline_tests --test mesh_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --lib --test entity_pipeline_cache_tests --test scene_pipeline_tests --test mesh_tests -- -D warnings` and `cargo fmt -p jx2-render -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Added monotonic `MeshId`, bounded LRU `MeshGpuCache`, dynamic-offset `model_slab`/`bone_slab` (with shared identity slot 0), texture-keyed group-1/sprite BindGroup caches, persistent scene/sprite buffers with consecutive sprite batching, pipeline/group-0 state tracking, and `entity_pipeline_cache_tests`; tests 93 passed; clippy/fmt clean.
- 2026-12-12: 4 Neon — fix iteration 1: assigned `MeshId::UNCACHED` to per-frame `.3e` Type 3/4 sphere/cylinder meshes in `world_renderer.rs` (keeping `MeshId::next()` for persistent `unit_quad_mesh`), added cache non-eviction test in `world_gpu_composite_tests.rs`, and ran full scoped test/clippy/fmt across `jx2-render`, `jx2-screens`, and `jx2-world`; tests 123 passed

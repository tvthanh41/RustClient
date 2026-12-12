# TASK-22-68B: Add single-encoder pass-recording APIs, `TerrainRenderer` BindGroup cache, and growable terrain VB

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2.5h — stop and re-plan before exceeding 4h
- **Depends on:** [TASK-22-68A](Task-22-68A.md) (must be Completed)
- **Evidence:** [docs/evidence/render-and-frame-performance-audit.md](../../evidence/render-and-frame-performance-audit.md) — §1 Item #5 (`4–6` `CommandEncoder` submits/frame & per-frame `TerrainRenderer` BindGroup creation)

## Goal
Expose shared-`CommandEncoder` pass-recording methods on `TerrainRenderer`, `EntityRenderPipeline`, and `UiRenderer`, cache `TerrainRenderer`'s atlas BindGroup by generation, and allow growable `u32`-indexed terrain vertex buffers so multi-pass worlds record into one command buffer.

## STOP — report back, do not improvise, if:
- `TerrainRenderer` shaders or vertex buffer stride require modifying `TerrainVertex` layout in `crates/jx2-render/src/terrain.rs`.

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `TerrainRenderer::render_batch` (`crates/jx2-render/src/terrain.rs`), `EntityRenderPipeline::render_scene_queue` (`crates/jx2-render/src/entity_pipeline.rs`), and `UiRenderer::draw` (`crates/jx2-ui/src/render/renderer.rs`).

## Steps
### Step 1 — `crates/jx2-render/src/terrain.rs`, symbol `TerrainRenderer`
1. Cache the terrain texture `BindGroup` keyed by atlas texture generation / pointer instead of calling `device.create_bind_group` on every `render_batch`.
2. Allow the terrain vertex/index buffers to grow dynamically with `u32` indices so large visible batches fit without splitting into multiple encoder submits.
3. Add `record_batch` taking `&mut wgpu::CommandEncoder`, `view: &wgpu::TextureView`, `load_op: wgpu::LoadOp<wgpu::Color>`, and writing/recording the pass without submitting; keep `render_batch` as a thin wrapper that creates an encoder and calls `queue.submit`.

Run: `cargo test -p jx2-render --test terrain_tests`
Expect: all tests pass, 0 failed.

### Step 2 — `crates/jx2-render/src/entity_pipeline.rs`, symbol `EntityRenderPipeline`
1. Add `record_scene_queue` (performing buffer writes upfront + recording the render pass onto a caller-supplied `&mut wgpu::CommandEncoder` with configurable `LoadOp`), keeping `render_scene_queue` as a thin wrapper for existing callers/tests.

Run: `cargo test -p jx2-render --test entity_pipeline_cache_tests --test scene_pipeline_tests`
Expect: all tests pass, 0 failed.

### Step 3 — `crates/jx2-ui/src/render/renderer.rs`, symbol `UiRenderer`
1. Add `record_draw` taking `&mut wgpu::CommandEncoder` (staging vertex/index/uniform writes and recording the UI pass without submitting), keeping `UiRenderer::draw` as a thin wrapper.

Run: `cargo test -p jx2-ui --test render_real_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/src/world_renderer.rs` or `main.rs` (owned by `TASK-22-68C`).

## Done when
- [x] `TerrainRenderer::record_batch`, `EntityRenderPipeline::record_scene_queue`, and `UiRenderer::record_draw` record into a shared `CommandEncoder` while keeping existing submit wrappers intact.
- [x] `TerrainRenderer` caches its BindGroup and grows `u32`-indexed buffers without per-chunk submits.
- [x] Scoped tests pass: `cargo test -p jx2-render --test terrain_tests --test entity_pipeline_cache_tests --test scene_pipeline_tests` and `cargo test -p jx2-ui --test render_real_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-render --test terrain_tests --test entity_pipeline_cache_tests -p jx2-ui --test render_real_tests -- -D warnings` and `cargo fmt -p jx2-render -p jx2-ui -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Added `TerrainTextureAtlas::gpu_generation`, `TerrainRenderer` generation-keyed BindGroup cache + growable `u32`-indexed VB/IB + `record_batch`, `EntityRenderPipeline::record_scene_queue`, and `UiRenderer::record_draw` with submit wrappers and headless GPU tests; tests 27 passed; clippy/fmt clean.

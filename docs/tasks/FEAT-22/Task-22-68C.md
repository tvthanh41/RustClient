# TASK-22-68C: Wire single-encoder single-submit world + UI frame rendering and remove standalone clear pass

- **Status:** [x] Completed
- **Origin:** Planned (FEAT-22)
- **Branch:** feat/FEAT-22-live-client-playability-remediation
- **Estimate:** 2h — stop and re-plan before exceeding 3h
- **Depends on:** [TASK-22-67C](Task-22-67C.md), [TASK-22-68B](Task-22-68B.md) (must be Completed)
- **Evidence:** [docs/evidence/render-and-frame-performance-audit.md](../../evidence/render-and-frame-performance-audit.md) — §1 Item #5 (`4–6` `queue.submit()` calls/frame & `clear_color_target` submit)

## Goal
Record Terrain, Entity, and UI render passes into a single `wgpu::CommandEncoder` with a single `queue.submit()` per frame, and replace the dedicated `clear_color_target` submission with `LoadOp::Clear` on the first pass.

## STOP — report back, do not improvise, if:
- `wgpu` surface swapchain presentation or `RolePreviewRenderer` / F3 offscreen paperdoll requires ordering constraints that prevent sharing the main frame encoder for F3 offscreen updates (if F3 offscreen uses a separate target, recording it into the same `CommandEncoder` before the UI pass is valid; report if any texture barrier issue arises).

## Pre-flight
1. `git status` clean; on `feat/FEAT-22-live-client-playability-remediation`.
2. Confirm `WorldGpuRenderer::render_world` (`crates/jx2-screens/src/world_renderer.rs`) and `RedrawRequested` (`crates/jx2-screens/src/main.rs`).

## Steps
### Step 1 — `crates/jx2-screens/src/world_renderer.rs`, symbol `WorldGpuRenderer::render_world`
1. Add `record_world(&mut self, encoder: &mut wgpu::CommandEncoder, ...)` calling `TerrainRenderer::record_batch` with `LoadOp::Clear(clear_color)` (eliminating `clear_color_target`) followed by `EntityRenderPipeline::record_scene_queue` with `LoadOp::Load`. When terrain is skipped/empty, pass `LoadOp::Clear(clear_color)` to `record_scene_queue`.
2. Keep `render_world` as a thin wrapper creating one encoder and calling `queue.submit([encoder.finish()])` for headless tests.

### Step 2 — `crates/jx2-screens/src/main.rs`, symbol `RedrawRequested` (and `update_f3_paperdoll` if applicable)
1. Create one `CommandEncoder` per `RedrawRequested` frame, record `world_renderer.record_world(...)` (or clear on UI pass when no world is active) + `ui_renderer.record_draw(...)`, and submit once (`queue.submit(Some(encoder.finish()))`).

### Step 3 — NEW `crates/jx2-screens/tests/render_frame_perf_tests.rs`
1. Add a headless GPU composite test verifying `WorldGpuRenderer::record_world` + `UiRenderer::record_draw` on a single `CommandEncoder` produces identical rendered output (terrain + entities + UI) to the legacy multi-submit path without invoking `clear_color_target`.

Run: `cargo test -p jx2-screens --test render_frame_perf_tests --test world_gpu_composite_tests`
Expect: all tests pass, 0 failed.

## Do NOT touch
- `crates/jx2-screens/tests/world_gpu_composite_tests.rs` (> 1,500 lines — run only, do not append).
- `compose_scene_queue` / `.3e` procedural mesh caching (owned by `TASK-22-71A`).

## Done when
- [x] Live frame rendering uses one `CommandEncoder` and one `queue.submit()` without `clear_color_target` (`crates/jx2-screens/src/world_renderer.rs`, `main.rs`).
- [x] NEW `render_frame_perf_tests` passes (production caller: `ActiveWindow::window_event(RedrawRequested) -> WorldGpuRenderer::record_world + UiRenderer::record_draw`).
- [x] Scoped tests pass: `cargo test -p jx2-screens --test render_frame_perf_tests --test world_gpu_composite_tests`
- [x] Scoped lint & format clean: `cargo clippy -p jx2-screens --test render_frame_perf_tests --test world_gpu_composite_tests -- -D warnings` and `cargo fmt -p jx2-screens -- --check`
- [x] No field/state is written but never read.

## Log (one line per work session, maximum 5)
- 2026-12-12: 4 Neon — Added WorldGpuRenderer::record_world with LoadOp::Clear (eliminating clear_color_target), wired single-encoder single-submit world + UI rendering in main.rs RedrawRequested, and added headless composite parity tests in render_frame_perf_tests.rs; tests 11 passed; clippy/fmt clean.
